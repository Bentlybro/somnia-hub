//! Streaming download with resume (HTTP Range), SHA-256, progress/speed/ETA, cancel and retry.
use crate::error::{AppError, Result};
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RemoteInfo {
    pub size: Option<u64>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub accepts_ranges: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub bytes_per_sec: f64,
    pub eta_secs: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct DownloadOptions {
    pub expected_sha256: Option<String>,
    pub retries: u32,
    /// Only https is allowed unless this is set (tests use a loopback http server).
    pub allow_insecure_loopback: bool,
}
impl Default for DownloadOptions {
    fn default() -> Self {
        Self { expected_sha256: None, retries: 3, allow_insecure_loopback: false }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadResult {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
}

pub fn build_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("SomniaHub/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()?)
}

fn check_url(url: &str, opts: &DownloadOptions) -> Result<()> {
    let u = reqwest::Url::parse(url).map_err(|e| AppError::Other(format!("bad url: {e}")))?;
    let loopback = matches!(u.host_str(), Some("127.0.0.1") | Some("localhost") | Some("[::1]"));
    match u.scheme() {
        "https" => Ok(()),
        "http" if opts.allow_insecure_loopback && loopback => Ok(()),
        s => Err(AppError::Other(format!("scheme not allowed: {s}"))),
    }
}

pub async fn probe(client: &reqwest::Client, url: &str, opts: &DownloadOptions) -> Result<RemoteInfo> {
    check_url(url, opts)?;
    let r = client.head(url).send().await?.error_for_status()?;
    let h = r.headers();
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).map(str::to_string);
    Ok(RemoteInfo {
        size: get("content-length").and_then(|s| s.parse().ok()),
        etag: get("etag"),
        last_modified: get("last-modified"),
        accepts_ranges: get("accept-ranges").map(|v| v.eq_ignore_ascii_case("bytes")).unwrap_or(false),
    })
}

pub fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

async fn hash_file(path: &Path) -> Result<(Sha256, u64)> {
    let mut f = tokio::fs::File::open(path).await?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut n_total = 0;
    loop {
        let n = f.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        n_total += n as u64;
    }
    Ok((h, n_total))
}

/// Download `url` to `dest` (via `dest.part`, renamed on success). Resumes an existing `.part`.
pub async fn download(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    opts: &DownloadOptions,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(Progress),
) -> Result<DownloadResult> {
    check_url(url, opts)?;
    if cancel.is_cancelled() {
        return Err(AppError::Cancelled);
    }
    if let Some(p) = dest.parent() {
        tokio::fs::create_dir_all(p).await?;
    }
    let part = part_path(dest);
    let mut attempt = 0;
    loop {
        match attempt_once(client, url, &part, cancel, &mut on_progress).await {
            Ok((size, hasher)) => {
                let sha = hex::encode(hasher.finalize());
                if let Some(exp) = &opts.expected_sha256
                    && !exp.eq_ignore_ascii_case(&sha) {
                        let _ = tokio::fs::remove_file(&part).await;
                        return Err(AppError::Integrity(format!("sha256 mismatch: expected {exp}, got {sha}")));
                    }
                let _ = tokio::fs::remove_file(dest).await;
                tokio::fs::rename(&part, dest).await?;
                return Ok(DownloadResult { path: dest.to_path_buf(), size, sha256: sha });
            }
            Err(AppError::Cancelled) => return Err(AppError::Cancelled),
            Err(e @ (AppError::Http(_) | AppError::Io(_))) if attempt < opts.retries => {
                attempt += 1;
                tracing::warn!("download attempt {attempt} failed: {e}; retrying");
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => return Err(AppError::Cancelled),
                    _ = tokio::time::sleep(Duration::from_millis(500 * 2u64.pow(attempt))) => {}
                }
            }
            Err(e) => return Err(e),
        }
    }
}

async fn attempt_once(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    cancel: &CancellationToken,
    on_progress: &mut impl FnMut(Progress),
) -> Result<(u64, Sha256)> {
    let existing = match tokio::fs::metadata(part).await {
        Ok(m) => m.len(),
        Err(_) => 0,
    };
    let mut req = client.get(url);
    if existing > 0 {
        req = req.header("Range", format!("bytes={existing}-"));
    }
    let resp = req.send().await?;
    let status = resp.status();
    if status.as_u16() == 416 {
        // Stale or invalid .part: start over from zero.
        let _ = tokio::fs::remove_file(part).await;
        return Box::pin(attempt_once(client, url, part, cancel, on_progress)).await;
    }
    let resp = resp.error_for_status()?;
    let resumed = existing > 0 && resp.status().as_u16() == 206;
    let mut hasher;
    let mut downloaded;
    let mut file;
    if resumed {
        let (h, n) = hash_file(part).await?;
        hasher = h;
        downloaded = n;
        file = tokio::fs::OpenOptions::new().write(true).open(part).await?;
        file.seek(std::io::SeekFrom::Start(downloaded)).await?;
    } else {
        hasher = Sha256::new();
        downloaded = 0;
        file = tokio::fs::File::create(part).await?;
    }
    let total = resp.content_length().map(|l| l + downloaded);
    let start = Instant::now();
    let start_bytes = downloaded;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut stream = resp.bytes_stream();
    loop {
        let chunk = tokio::select! {
            biased;
            _ = cancel.cancelled() => { file.flush().await?; return Err(AppError::Cancelled); }
            c = stream.next() => c,
        };
        let Some(chunk) = chunk else { break };
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        if last_emit.elapsed() >= Duration::from_millis(100) {
            last_emit = Instant::now();
            on_progress(progress(downloaded, total, start_bytes, start));
        }
    }
    file.flush().await?;
    if cancel.is_cancelled() {
        return Err(AppError::Cancelled);
    }
    if let Some(t) = total
        && downloaded != t {
            return Err(AppError::Io(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "truncated body")));
        }
    on_progress(progress(downloaded, total, start_bytes, start));
    Ok((downloaded, hasher))
}

fn progress(downloaded: u64, total: Option<u64>, start_bytes: u64, start: Instant) -> Progress {
    let secs = start.elapsed().as_secs_f64().max(0.001);
    let bps = (downloaded - start_bytes) as f64 / secs;
    let eta = total.filter(|_| bps > 1.0).map(|t| (t.saturating_sub(downloaded) as f64 / bps) as u64);
    Progress { downloaded, total, bytes_per_sec: bps, eta_secs: eta }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::net::TcpListener;

    /// Minimal loopback HTTP server: GET with optional Range, HEAD. `cut_first` closes the first GET early.
    async fn serve(body: Vec<u8>, cut_first: bool) -> String {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            let mut first = true;
            loop {
                let (mut s, _) = l.accept().await.unwrap();
                let body = body.clone();
                let cut = cut_first && std::mem::replace(&mut first, false);
                tokio::spawn(async move {
                    let (r, mut w) = s.split();
                    let mut r = BufReader::new(r);
                    let mut line = String::new();
                    r.read_line(&mut line).await.unwrap();
                    let method = line.split(' ').next().unwrap().to_string();
                    let mut range = None;
                    loop {
                        let mut h = String::new();
                        r.read_line(&mut h).await.unwrap();
                        if h.trim().is_empty() { break; }
                        if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
                            range = v.trim().trim_end_matches('-').parse::<usize>().ok();
                        }
                    }
                    let (status, slice) = match range {
                        Some(o) if o < body.len() => ("206 Partial Content", &body[o..]),
                        _ => ("200 OK", &body[..]),
                    };
                    let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: \"abc\"\r\nConnection: close\r\n\r\n", slice.len());
                    w.write_all(head.as_bytes()).await.unwrap();
                    if method == "GET" {
                        let n = if cut { slice.len() / 2 } else { slice.len() };
                        w.write_all(&slice[..n]).await.unwrap();
                    }
                });
            }
        });
        format!("http://{addr}/f.bin")
    }

    fn opts() -> DownloadOptions {
        DownloadOptions { allow_insecure_loopback: true, retries: 2, ..Default::default() }
    }

    #[tokio::test]
    async fn downloads_and_verifies_hash() {
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let url = serve(body.clone(), false).await;
        let t = tempfile::tempdir().unwrap();
        let dest = t.path().join("f.bin");
        let sha = hex::encode(Sha256::digest(&body));
        let o = DownloadOptions { expected_sha256: Some(sha.clone()), ..opts() };
        let c = build_client().unwrap();
        let info = probe(&c, &url, &o).await.unwrap();
        assert_eq!(info.size, Some(200_000));
        assert!(info.accepts_ranges);
        assert_eq!(info.etag.as_deref(), Some("\"abc\""));
        let r = download(&c, &url, &dest, &o, &CancellationToken::new(), |_| {}).await.unwrap();
        assert_eq!(r.sha256, sha);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn resumes_after_truncated_response() {
        let body: Vec<u8> = (0..300_000u32).map(|i| (i % 253) as u8).collect();
        let url = serve(body.clone(), true).await;
        let t = tempfile::tempdir().unwrap();
        let dest = t.path().join("f.bin");
        let c = build_client().unwrap();
        let r = download(&c, &url, &dest, &opts(), &CancellationToken::new(), |_| {}).await.unwrap();
        assert_eq!(r.size, 300_000);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }

    #[tokio::test]
    async fn hash_mismatch_deletes_part_and_dest_untouched() {
        let url = serve(vec![1; 1000], false).await;
        let t = tempfile::tempdir().unwrap();
        let dest = t.path().join("f.bin");
        let o = DownloadOptions { expected_sha256: Some("00".repeat(32)), retries: 0, allow_insecure_loopback: true };
        let e = download(&build_client().unwrap(), &url, &dest, &o, &CancellationToken::new(), |_| {}).await;
        assert!(matches!(e, Err(AppError::Integrity(_))));
        assert!(!dest.exists() && !part_path(&dest).exists());
    }

    #[tokio::test]
    async fn rejects_plain_http_non_loopback_and_cancel() {
        let c = build_client().unwrap();
        let t = tempfile::tempdir().unwrap();
        let e = download(&c, "http://example.com/x", &t.path().join("x"), &DownloadOptions::default(), &CancellationToken::new(), |_| {}).await;
        assert!(e.is_err());
        let url = serve(vec![0; 10], false).await;
        let tok = CancellationToken::new();
        tok.cancel();
        let e = download(&c, &url, &t.path().join("y"), &opts(), &tok, |_| {}).await;
        assert!(matches!(e, Err(AppError::Cancelled)));
    }
}

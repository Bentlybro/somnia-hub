//! Unity Editor installation through the official Unity CLI (`unity install`). The app never
//! downloads editors itself; it plans (dry run), runs the CLI, relays its progress, and the caller
//! verifies the result by re-listing installed editors.
use crate::error::{AppError, Result};
use crate::unity::UnityVersion;
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Available {
    pub version: String,
    pub alias: Option<String>,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Plan {
    pub already_installed: bool,
    pub download_size: Option<u64>,
    pub total_download_size: Option<u64>,
    pub modules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Progress { pct: Option<f64>, phase: Option<String> },
    Result { success: Option<bool> },
    Other,
}

pub fn check_args(version: &str, changeset: Option<&str>) -> Result<()> {
    if UnityVersion::parse(version).is_none() {
        return Err(AppError::Other("bad_version".into()));
    }
    if let Some(c) = changeset
        && !(c.len() == 12 && c.chars().all(|x| x.is_ascii_hexdigit()))
    {
        return Err(AppError::Other("bad_changeset".into()));
    }
    Ok(())
}

pub fn parse_available(json: &str) -> Result<Vec<Available>> {
    let v: Value = serde_json::from_str(json)?;
    if v["success"] != Value::Bool(true) {
        return Err(AppError::Other("unity cli reported failure".into()));
    }
    let mut out: Vec<Available> = v["data"]["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|i| {
                    Some(Available {
                        version: i["version"].as_str()?.to_string(),
                        alias: i["alias"].as_str().filter(|s| !s.is_empty()).map(String::from),
                        installed: i.get("location").is_some(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| match (UnityVersion::parse(&b.version), UnityVersion::parse(&a.version)) {
        (Some(x), Some(y)) => x.cmp(&y),
        _ => b.version.cmp(&a.version),
    });
    Ok(out)
}

pub fn parse_plan(json: &str) -> Result<Plan> {
    let v: Value = serde_json::from_str(json)?;
    if v["success"] != Value::Bool(true) {
        let msg = v["errors"][0]["message"].as_str().unwrap_or("unity cli reported failure");
        return Err(AppError::Other(msg.to_string()));
    }
    let d = &v["data"];
    Ok(Plan {
        already_installed: d["alreadyInstalled"].as_bool().unwrap_or(false),
        download_size: d["editor"]["downloadSize"].as_u64(),
        total_download_size: d["totalDownloadSize"].as_u64(),
        modules: d["modules"].as_array().map(|m| m.iter().filter_map(|x| x["id"].as_str().or(x.as_str()).map(String::from)).collect()).unwrap_or_default(),
    })
}

/// One stdout line from `unity install --json`. Only the machine fields are read (`msg` is localized).
pub fn parse_line(line: &str) -> Line {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return Line::Other };
    match v["type"].as_str() {
        Some("progress") => Line::Progress { pct: v["pct"].as_f64(), phase: v["phase"].as_str().map(String::from) },
        Some("result") => Line::Result { success: v["success"].as_bool() },
        _ => Line::Other,
    }
}

async fn run_json(cli: &Path, args: &[&str]) -> Result<String> {
    let out = tokio::time::timeout(std::time::Duration::from_secs(90), tokio::process::Command::new(cli).args(args).kill_on_drop(true).output())
        .await
        .map_err(|_| AppError::Other("unity cli timed out".into()))??;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub async fn available(cli: &Path) -> Result<Vec<Available>> {
    parse_available(&run_json(cli, &["editors", "--json"]).await?)
}

pub async fn plan(cli: &Path, version: &str, changeset: Option<&str>) -> Result<Plan> {
    check_args(version, changeset)?;
    let mut a = vec!["install", version, "--dry-run", "--json", "-y", "--accept-eula"];
    if let Some(c) = changeset {
        a.extend(["-c", c]);
    }
    parse_plan(&run_json(cli, &a).await?)
}

/// Run the install; `on_progress(pct, phase)` is called for each progress line. Cancelling kills the whole process tree.
pub async fn install(cli: &Path, version: &str, changeset: Option<&str>, cancel: &CancellationToken, mut on_progress: impl FnMut(Option<f64>, Option<String>)) -> Result<()> {
    check_args(version, changeset)?;
    let mut cmd = tokio::process::Command::new(cli);
    cmd.args(["install", version, "--json", "-y", "--accept-eula"]);
    if let Some(c) = changeset {
        cmd.args(["-c", c]);
    }
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).kill_on_drop(true).spawn()?;
    let mut lines = BufReader::new(child.stdout.take().ok_or_else(|| AppError::Other("no stdout".into()))?).lines();
    let mut failed = false;
    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                if let Some(pid) = child.id() {
                    let _ = tokio::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).output().await;
                }
                let _ = child.kill().await;
                return Err(AppError::Cancelled);
            }
            l = lines.next_line() => match l? {
                Some(l) => match parse_line(&l) {
                    Line::Progress { pct, phase } => on_progress(pct, phase),
                    Line::Result { success: Some(false) } => failed = true,
                    _ => {}
                },
                None => break,
            }
        }
    }
    let status = child.wait().await?;
    if failed || !status.success() {
        return Err(AppError::Other(format!("unity install failed (exit {})", status.code().unwrap_or(-1))));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_are_validated() {
        assert!(check_args("6000.3.28f1", Some("8f082d2fe476")).is_ok());
        assert!(check_args("6000.3.28f1", None).is_ok());
        assert!(check_args("latest", None).is_err());
        assert!(check_args("6000.3.28f1", Some("zz; rm")).is_err());
        assert!(check_args("6000.3.28f1", Some("8f082d2fe47")).is_err());
    }

    #[test]
    fn parses_available_sorted_with_installed_flag() {
        let j = r#"{"success":true,"data":{"items":[{"version":"6000.0.85f2","alias":"6.0.85f2"},{"version":"6000.3.28f1","alias":"","location":"C:\\x\\Unity.exe"},{"version":"2022.3.22f1","alias":"","location":"C:\\y"}]}}"#;
        let a = parse_available(j).unwrap();
        assert_eq!(a.iter().map(|x| x.version.as_str()).collect::<Vec<_>>(), ["6000.3.28f1", "6000.0.85f2", "2022.3.22f1"]);
        assert!(a[0].installed && !a[1].installed && a[1].alias.as_deref() == Some("6.0.85f2") && a[0].alias.is_none());
    }

    #[test]
    fn parses_real_dry_run_plan() {
        let j = r#"{"success":true,"command":"install","data":{"alreadyInstalled":false,"editor":{"version":"6000.3.30f1","architecture":"x86_64","downloadSize":4207776656,"checksum":"md5-x"},"modules":[],"totalDownloadSize":4207776656},"errors":[],"warnings":[]}"#;
        let p = parse_plan(j).unwrap();
        assert_eq!((p.already_installed, p.download_size), (false, Some(4207776656)));
        assert!(parse_plan(r#"{"success":false,"errors":[{"message":"nope"}]}"#).is_err());
    }

    #[test]
    fn parses_progress_lines_and_ignores_noise() {
        assert_eq!(parse_line(r#"{"type":"progress","pct":42.5,"phase":"download","msg":"ダウンロード中"}"#), Line::Progress { pct: Some(42.5), phase: Some("download".into()) });
        assert_eq!(parse_line(r#"{"type":"result","success":false}"#), Line::Result { success: Some(false) });
        assert_eq!(parse_line("not json"), Line::Other);
        assert_eq!(parse_line(r#"{"type":"log"}"#), Line::Other);
    }
}

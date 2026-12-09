//! Private-registry credentials, stored where Unity itself reads them: `~/.upmconfig.toml`
//! (`[npmAuth."<registry url>"]` with `token` or `_auth`). Editing is line-based so every
//! other section/comment in the file is preserved byte for byte. Secrets are never logged and
//! never returned to the UI (only url + kind are listed).
use crate::error::{AppError, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct AuthEntry {
    pub url: String,
    /// "token" | "basic"
    pub kind: String,
    pub always_auth: bool,
}

pub enum Credential {
    Token(String),
    Basic { user: String, password: String },
}

pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join(".upmconfig.toml"))
}

fn norm(url: &str) -> String {
    url.trim().trim_end_matches('/').to_ascii_lowercase()
}

/// Header line `[npmAuth."url"]` -> url.
fn header_url(line: &str) -> Option<String> {
    let t = line.trim();
    let inner = t.strip_prefix("[npmAuth.\"")?.strip_suffix("\"]")?;
    Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
}

fn toml_str(v: &str) -> Result<String> {
    if v.is_empty() || v.chars().any(|c| c.is_control()) {
        return Err(AppError::Other("bad_credential".into()));
    }
    Ok(format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"")))
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).map(|x| x.replace("\\\"", "\"").replace("\\\\", "\\")).unwrap_or_else(|| v.to_string())
}

/// Split into (leading lines before first section, sections). A section is its header line plus body.
fn split(text: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut head = vec![];
    let mut secs: Vec<Vec<String>> = vec![];
    for l in text.lines() {
        if l.trim_start().starts_with('[') {
            secs.push(vec![l.to_string()]);
        } else if let Some(s) = secs.last_mut() {
            s.push(l.to_string());
        } else {
            head.push(l.to_string());
        }
    }
    (head, secs)
}

fn join(head: Vec<String>, secs: Vec<Vec<String>>) -> String {
    let mut out = head;
    for s in secs {
        out.extend(s);
    }
    let mut t = out.join("\r\n");
    if !t.is_empty() {
        t.push_str("\r\n");
    }
    t
}

fn read(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.into()),
    }
}

fn write(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("toml.tmp");
    // this file holds credentials: never leave a partial copy behind when the write or the rename fails
    let r = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

fn field(body: &[String], key: &str) -> Option<String> {
    body.iter().skip(1).find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| unquote(v))
    })
}

pub fn list(path: &Path) -> Result<Vec<AuthEntry>> {
    let (_, secs) = split(&read(path)?);
    Ok(secs
        .iter()
        .filter_map(|s| {
            let url = header_url(&s[0])?;
            let kind = if field(s, "token").is_some() { "token" } else if field(s, "_auth").is_some() { "basic" } else { return None };
            let always_auth = field(s, "alwaysAuth").as_deref() == Some("true");
            Some(AuthEntry { url, kind: kind.into(), always_auth })
        })
        .collect())
}

/// `Authorization` header value for requests to `registry`, if credentials are stored for it.
pub fn header_for(path: &Path, registry: &str) -> Option<String> {
    let (_, secs) = split(&read(path).ok()?);
    let want = norm(registry);
    secs.iter().find(|s| header_url(&s[0]).map(|u| norm(&u)) == Some(want.clone())).and_then(|s| {
        if let Some(t) = field(s, "token") {
            Some(format!("Bearer {t}"))
        } else {
            field(s, "_auth").map(|a| format!("Basic {a}"))
        }
    })
}

pub fn set(path: &Path, url: &str, cred: &Credential) -> Result<()> {
    let u = reqwest::Url::parse(url.trim()).map_err(|_| AppError::Other("bad_url".into()))?;
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return Err(AppError::Other("bad_url".into()));
    }
    let url = url.trim().trim_end_matches('/').to_string();
    if url.contains('"') || url.chars().any(|c| c.is_control()) {
        return Err(AppError::Other("bad_url".into()));
    }
    let secret_line = match cred {
        Credential::Token(t) => format!("token = {}", toml_str(t.trim())?),
        Credential::Basic { user, password } => {
            if user.contains(':') {
                return Err(AppError::Other("bad_credential".into()));
            }
            use base64::Engine;
            let enc = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"));
            if user.is_empty() || password.is_empty() {
                return Err(AppError::Other("bad_credential".into()));
            }
            format!("_auth = \"{enc}\"")
        }
    };
    let (head, mut secs) = split(&read(path)?);
    let want = norm(&url);
    secs.retain(|s| header_url(&s[0]).map(|u| norm(&u)) != Some(want.clone()));
    secs.push(vec![format!("[npmAuth.\"{url}\"]"), secret_line, "alwaysAuth = true".into(), String::new()]);
    write(path, &join(head, secs))
}

pub fn remove(path: &Path, url: &str) -> Result<()> {
    let (head, mut secs) = split(&read(path)?);
    let want = norm(url);
    let before = secs.len();
    secs.retain(|s| header_url(&s[0]).map(|u| norm(&u)) != Some(want.clone()));
    if secs.len() == before {
        return Err(AppError::NotFound(url.to_string()));
    }
    write(path, &join(head, secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join(".upmconfig.toml");
        (d, f)
    }

    #[test]
    fn set_list_header_remove_roundtrip() {
        let (_d, f) = p();
        std::fs::write(&f, "# mine\r\n[other]\r\nx = 1\r\n").unwrap();
        set(&f, "https://reg.example.com/", &Credential::Token("abc\"d".into())).unwrap();
        set(&f, "https://basic.example.com", &Credential::Basic { user: "u".into(), password: "p".into() }).unwrap();
        let l = list(&f).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], AuthEntry { url: "https://reg.example.com".into(), kind: "token".into(), always_auth: true });
        assert_eq!(l[1].kind, "basic");
        assert_eq!(header_for(&f, "https://REG.example.com").as_deref(), Some("Bearer abc\"d"));
        assert_eq!(header_for(&f, "https://basic.example.com/").as_deref(), Some("Basic dTpw"));
        assert!(header_for(&f, "https://none.example.com").is_none());
        // overwrite keeps one entry
        set(&f, "https://reg.example.com", &Credential::Token("new".into())).unwrap();
        assert_eq!(list(&f).unwrap().len(), 2);
        assert_eq!(header_for(&f, "https://reg.example.com").as_deref(), Some("Bearer new"));
        remove(&f, "https://reg.example.com").unwrap();
        assert!(matches!(remove(&f, "https://reg.example.com"), Err(AppError::NotFound(_))));
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.contains("# mine") && t.contains("[other]") && t.contains("x = 1"));
        assert!(!t.contains("new"));
    }

    #[test]
    fn rejects_bad_input() {
        let (_d, f) = p();
        assert!(set(&f, "http://insecure.example", &Credential::Token("t".into())).is_err());
        assert!(set(&f, "https://ok.example", &Credential::Token("".into())).is_err());
        assert!(set(&f, "https://ok.example", &Credential::Token("a\nb".into())).is_err());
        assert!(set(&f, "https://ok.example", &Credential::Basic { user: "a:b".into(), password: "p".into() }).is_err());
        assert!(!f.exists());
    }
}

#[cfg(test)]
mod secret_hygiene {
    use super::*;

    #[test]
    fn listing_never_returns_secrets_and_urls_with_userinfo_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join(".upmconfig.toml");
        set(&f, "https://reg.example.com", &Credential::Token("tok-SECRET-123".into())).unwrap();
        set(&f, "https://other.example.com", &Credential::Basic { user: "bob".into(), password: "pw-SECRET-456".into() }).unwrap();
        let shown = format!("{:?}", list(&f).unwrap());
        assert!(!shown.contains("SECRET"), "{shown}");
        assert!(set(&f, "https://u:p@bad.example.com", &Credential::Token("x".into())).is_err());
        assert!(header_for(&f, "https://reg.example.com").unwrap().contains("tok-SECRET-123"));
    }
}

//! Read-only project health checks. Each finding has a stable `code` (the UI localizes it),
//! an optional `detail`, and at most one safe `fix` the user can apply explicitly.
use crate::projects;
use crate::upm;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Finding {
    pub code: &'static str,
    /// error | warn | info
    pub severity: &'static str,
    pub detail: Option<String>,
    /// Identifier passed back to `fix_diagnostic`; only set when the fix is safe and reversible enough.
    pub fix: Option<&'static str>,
}

pub struct Ctx {
    pub open: bool,
    pub required_unity: Option<String>,
    pub editor_installed: bool,
    pub sdk_release_known: bool,
    pub git_available: bool,
}

fn f(code: &'static str, severity: &'static str, detail: Option<String>, fix: Option<&'static str>) -> Finding {
    Finding { code, severity, detail, fix }
}

pub fn diagnose(p: &Path, ctx: &Ctx) -> Vec<Finding> {
    let mut out = vec![];
    if !p.is_dir() {
        return vec![f("path_missing", "error", Some(p.display().to_string()), None)];
    }
    let insp = projects::inspect(p);
    if !insp.is_unity_project {
        return vec![f("not_unity_project", "error", None, None)];
    }
    if let Some(e) = &insp.manifest_error {
        out.push(f("manifest_invalid", "error", Some(e.clone()), None));
    }
    if !ctx.editor_installed {
        out.push(f("editor_missing", "warn", ctx.required_unity.clone(), None));
    }
    if ctx.open {
        out.push(f("project_open", "info", None, None));
    } else if insp.lockfile_present {
        out.push(f("stale_lock", "warn", None, Some("remove_lock")));
    }
    if !p.join("Library").is_dir() {
        out.push(f("no_library", "info", None, None));
    }
    if !p.join("Packages/packages-lock.json").is_file() {
        out.push(f("no_lockfile", "info", None, None));
    }
    if insp.is_sdk_project {
        let missing: Vec<_> = projects::FINGERPRINT_FILES.iter().filter(|x| !p.join(x).is_file()).map(|s| s.to_string()).collect();
        if !missing.is_empty() {
            out.push(f("sdk_files_missing", "warn", Some(missing.join(", ")), None));
        } else if !ctx.sdk_release_known {
            out.push(f("sdk_release_unknown", "info", None, None));
        }
    }
    if let Ok(m) = upm::read_manifest(p) {
        let v = upm::view(&m);
        for r in &v.scoped_registries {
            if !r.url.starts_with("https://") {
                out.push(f("registry_insecure", "warn", Some(format!("{}: {}", r.name, r.url)), None));
            }
        }
        let git: Vec<_> = v.dependencies.iter().filter(|d| d.source == "git").map(|d| d.name.clone()).collect();
        if !git.is_empty() && !ctx.git_available {
            out.push(f("git_missing", "warn", Some(git.join(", ")), None));
        }
    }
    out
}

/// Remove `Temp/UnityLockfile`. Only call when no Unity process has the project open.
pub fn remove_stale_lock(p: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(p.join("Temp/UnityLockfile")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

pub fn git_available() -> bool {
    std::process::Command::new("git").arg("--version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ctx() -> Ctx {
        Ctx { open: false, required_unity: Some("6000.0.1f1".into()), editor_installed: true, sdk_release_known: true, git_available: true }
    }
    fn mk(manifest: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("Assets")).unwrap();
        std::fs::create_dir_all(d.path().join("ProjectSettings")).unwrap();
        std::fs::create_dir_all(d.path().join("Packages")).unwrap();
        std::fs::write(d.path().join("ProjectSettings/ProjectVersion.txt"), "m_EditorVersion: 6000.0.1f1\n").unwrap();
        std::fs::write(d.path().join("Packages/manifest.json"), manifest).unwrap();
        d
    }
    fn codes(v: &[Finding]) -> Vec<&'static str> {
        v.iter().map(|x| x.code).collect()
    }

    #[test]
    fn healthy_has_only_info() {
        let d = mk(r#"{"dependencies":{}}"#);
        std::fs::create_dir_all(d.path().join("Library")).unwrap();
        std::fs::write(d.path().join("Packages/packages-lock.json"), "{}").unwrap();
        assert!(diagnose(d.path(), &ctx()).is_empty());
    }
    #[test]
    fn detects_problems_and_stale_lock_fix() {
        let d = mk(r#"{"dependencies":{"com.x.g":"https://github.com/x/y.git"},"scopedRegistries":[{"name":"a","url":"http://a.example","scopes":["com.a"]}]}"#);
        std::fs::create_dir_all(d.path().join("Temp")).unwrap();
        std::fs::write(d.path().join("Temp/UnityLockfile"), "").unwrap();
        let mut c = ctx();
        c.git_available = false;
        c.editor_installed = false;
        let r = diagnose(d.path(), &c);
        let k = codes(&r);
        for want in ["editor_missing", "stale_lock", "registry_insecure", "git_missing"] {
            assert!(k.contains(&want), "{want} in {k:?}");
        }
        assert_eq!(r.iter().find(|x| x.code == "stale_lock").unwrap().fix, Some("remove_lock"));
        remove_stale_lock(d.path()).unwrap();
        assert!(!codes(&diagnose(d.path(), &c)).contains(&"stale_lock"));
    }
    #[test]
    fn open_project_gets_no_lock_fix_and_bad_manifest_is_error() {
        let d = mk("{ not json");
        std::fs::create_dir_all(d.path().join("Temp")).unwrap();
        std::fs::write(d.path().join("Temp/UnityLockfile"), "").unwrap();
        let mut c = ctx();
        c.open = true;
        let r = diagnose(d.path(), &c);
        assert!(codes(&r).contains(&"project_open") && !codes(&r).contains(&"stale_lock"));
        assert_eq!(r.iter().find(|x| x.code == "manifest_invalid").unwrap().severity, "error");
    }
}

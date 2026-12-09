//! Inspecting Unity projects on disk (read-only) and scanning folders for projects.
use crate::error::{AppError, Result};
use crate::unity;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const SDK_MARKER: &str = "Assets/Plugins/SomniumSpace/SomniumSpace.SDK.dll";
pub const FINGERPRINT_FILES: &[&str] = &[
    "Assets/Plugins/SomniumSpace/SomniumSpace.SDK.dll",
    "Assets/Plugins/SomniumSpace/SomniumSpace.Common.dll",
    "Assets/Plugins/SomniumSpace/Bridge/SomniumSpace.Bridge.dll",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProjectInspect {
    pub path: PathBuf,
    pub is_unity_project: bool,
    pub unity_version: Option<String>,
    pub direct_packages: Option<usize>,
    pub is_sdk_project: bool,
    pub sdk_fingerprint: Option<String>,
    pub last_modified: Option<i64>,
    /// `Temp/UnityLockfile` present: a Unity Editor probably has the project open.
    pub lockfile_present: bool,
    pub manifest_error: Option<String>,
}

/// A directory is a Unity project when it has `Assets/` and `ProjectSettings/ProjectVersion.txt`.
pub fn is_unity_project(p: &Path) -> bool {
    p.join("Assets").is_dir() && p.join("ProjectSettings/ProjectVersion.txt").is_file()
}

pub fn inspect(path: &Path) -> ProjectInspect {
    let mut r = ProjectInspect {
        path: path.to_path_buf(),
        is_unity_project: is_unity_project(path),
        unity_version: None,
        direct_packages: None,
        is_sdk_project: false,
        sdk_fingerprint: None,
        last_modified: None,
        lockfile_present: path.join("Temp/UnityLockfile").exists(),
        manifest_error: None,
    };
    if !r.is_unity_project {
        return r;
    }
    let pv = path.join("ProjectSettings/ProjectVersion.txt");
    r.unity_version = std::fs::read_to_string(&pv).ok().and_then(|t| unity::parse_project_version(&t));
    r.last_modified = std::fs::metadata(&pv).and_then(|m| m.modified()).ok().and_then(unix_secs);
    match std::fs::read_to_string(path.join("Packages/manifest.json")) {
        Ok(t) => match serde_json::from_str::<serde_json::Value>(&t) {
            Ok(v) => r.direct_packages = v.get("dependencies").and_then(|d| d.as_object()).map(|d| d.len()),
            Err(e) => r.manifest_error = Some(e.to_string()),
        },
        Err(e) => r.manifest_error = Some(e.to_string()),
    }
    r.is_sdk_project = path.join(SDK_MARKER).is_file();
    if r.is_sdk_project {
        r.sdk_fingerprint = sdk_fingerprint(path).ok();
    }
    r
}

pub fn unix_secs(t: std::time::SystemTime) -> Option<i64> {
    t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

/// SHA-256 over the marker DLLs (names + bytes) identifying an SDK release independent of file versions.
pub fn sdk_fingerprint(project: &Path) -> Result<String> {
    let mut h = Sha256::new();
    for f in FINGERPRINT_FILES {
        let p = project.join(f);
        if !p.is_file() {
            continue;
        }
        h.update(f.as_bytes());
        h.update(std::fs::read(&p)?);
    }
    Ok(hex::encode(h.finalize()))
}

/// Find Unity projects under `root` up to `max_depth` (root itself = depth 0). Does not descend into projects,
/// `Library`, `node_modules`, `.git`, or hidden folders.
pub fn scan_for_projects(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, max: usize, out: &mut Vec<PathBuf>) {
        if is_unity_project(dir) {
            out.push(dir.to_path_buf());
            return;
        }
        if depth >= max {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "Library" | "target" | "$RECYCLE.BIN") {
                continue;
            }
            if e.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                walk(&e.path(), depth + 1, max, out);
            }
        }
    }
    let mut out = vec![];
    walk(root, 0, max_depth, &mut out);
    out.sort();
    out
}

/// Total size of regular files below `path` (symlinks not followed). Cooperative: checks `cancel` per entry.
pub fn dir_size(path: &Path, cancel: &tokio_util::sync::CancellationToken) -> Result<u64> {
    let mut total = 0u64;
    for e in walkdir::WalkDir::new(path).follow_links(false) {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        if let Ok(e) = e
            && e.file_type().is_file() {
                total += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
    }
    Ok(total)
}

/// Does `Unity.exe` have this project open? Lock file + process check is done by the caller (sysinfo-free here).
pub fn lockfile_present(path: &Path) -> bool {
    path.join("Temp/UnityLockfile").exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_util::sync::CancellationToken;

    fn mk_project(root: &Path, with_sdk: bool) {
        std::fs::create_dir_all(root.join("Assets")).unwrap();
        std::fs::create_dir_all(root.join("ProjectSettings")).unwrap();
        std::fs::create_dir_all(root.join("Packages")).unwrap();
        std::fs::write(root.join("ProjectSettings/ProjectVersion.txt"), "m_EditorVersion: 6000.3.28f1\n").unwrap();
        std::fs::write(root.join("Packages/manifest.json"), r#"{"dependencies":{"a":"1","b":"2"},"x":1}"#).unwrap();
        if with_sdk {
            let d = root.join("Assets/Plugins/SomniumSpace");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("SomniumSpace.SDK.dll"), b"dll-bytes").unwrap();
        }
    }

    #[test]
    fn inspect_valid_sdk_and_broken() {
        let t = tempfile::tempdir().unwrap();
        mk_project(t.path(), true);
        let r = inspect(t.path());
        assert!(r.is_unity_project && r.is_sdk_project && !r.lockfile_present);
        assert_eq!((r.unity_version.as_deref(), r.direct_packages), (Some("6000.3.28f1"), Some(2)));
        assert_eq!(r.sdk_fingerprint, inspect(t.path()).sdk_fingerprint);
        std::fs::write(t.path().join("Packages/manifest.json"), "{oops").unwrap();
        assert!(inspect(t.path()).manifest_error.is_some());
        std::fs::create_dir_all(t.path().join("Temp")).unwrap();
        std::fs::write(t.path().join("Temp/UnityLockfile"), b"").unwrap();
        assert!(inspect(t.path()).lockfile_present);
        let e = tempfile::tempdir().unwrap();
        assert!(!inspect(e.path()).is_unity_project);
    }

    #[test]
    fn scan_finds_nested_but_not_inside_projects() {
        let t = tempfile::tempdir().unwrap();
        mk_project(&t.path().join("a"), false);
        mk_project(&t.path().join("group/b"), false);
        mk_project(&t.path().join("a/Assets/inner"), false); // inside project a: ignored
        mk_project(&t.path().join("x/y/z/deep"), false); // depth 4 > limit 3
        let found = scan_for_projects(t.path(), 3);
        assert_eq!(found, vec![t.path().join("a"), t.path().join("group/b")]);
    }

    #[test]
    fn dir_size_counts_and_cancels() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("a"), [0u8; 10]).unwrap();
        std::fs::create_dir(t.path().join("d")).unwrap();
        std::fs::write(t.path().join("d/b"), [0u8; 5]).unwrap();
        assert_eq!(dir_size(t.path(), &CancellationToken::new()).unwrap(), 15);
        let c = CancellationToken::new();
        c.cancel();
        assert!(matches!(dir_size(t.path(), &c), Err(AppError::Cancelled)));
    }
}

//! Unity Editor discovery (Unity CLI JSON, Hub config, disk scan) and version helpers.
//! Hub 3 headless CLI is deliberately NOT used (deprecated since Hub 3.18; Hub 4+ refuses it).
use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnityVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub stage: char, // a, b, f, p, c
    pub build: u32,
}

impl UnityVersion {
    /// Parses `6000.3.28f1`, `2022.3.22f1`, `7000.0.0a23`. Trailing text (`(8f082d2fe476)`) is ignored.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.split_whitespace().next()?;
        let mut it = s.splitn(3, '.');
        let major = it.next()?.parse().ok()?;
        let minor = it.next()?.parse().ok()?;
        let rest = it.next()?;
        let idx = rest.find(|c: char| c.is_ascii_alphabetic())?;
        let patch = rest[..idx].parse().ok()?;
        let stage = rest[idx..].chars().next()?;
        if !matches!(stage, 'a' | 'b' | 'f' | 'p' | 'c') {
            return None;
        }
        let build = rest[idx + 1..].parse().ok()?;
        Some(Self { major, minor, patch, stage, build })
    }
    pub fn stream(&self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}

impl std::fmt::Display for UnityVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}{}{}", self.major, self.minor, self.patch, self.stage, self.build)
    }
}

impl PartialOrd for UnityVersion {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for UnityVersion {
    fn cmp(&self, o: &Self) -> Ordering {
        let rank = |c: char| match c { 'a' => 0, 'b' => 1, 'f' | 'c' => 2, 'p' => 3, _ => 0 };
        (self.major, self.minor, self.patch, rank(self.stage), self.build)
            .cmp(&(o.major, o.minor, o.patch, rank(o.stage), o.build))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorSource {
    UnityCli,
    DiskScan,
    Manual,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnityEditor {
    pub version: String,
    pub path: PathBuf, // Unity.exe
    pub modules: Vec<String>,
    pub architecture: Option<String>,
    pub source: EditorSource,
}

/// `ProjectSettings/ProjectVersion.txt` -> editor version string.
pub fn parse_project_version(txt: &str) -> Option<String> {
    txt.lines()
        .find_map(|l| l.strip_prefix("m_EditorVersion:"))
        .map(|v| v.trim().to_string())
        .filter(|v| UnityVersion::parse(v).is_some())
}

#[derive(Deserialize)]
struct CliEnvelope {
    success: bool,
    data: Option<CliData>,
}
#[derive(Deserialize)]
struct CliData {
    #[serde(default)]
    items: Vec<CliItem>,
}
#[derive(Deserialize)]
struct CliItem {
    version: String,
    architecture: Option<String>,
    location: Option<String>,
    #[serde(default, rename = "moduleNames")]
    module_names: Vec<String>,
}

/// Parse `unity editors --json`. Items without `location` are installable releases, not installed. Unknown fields ignored.
pub fn parse_cli_editors(json: &str) -> Result<Vec<UnityEditor>> {
    let env: CliEnvelope = serde_json::from_str(json)?;
    if !env.success {
        return Err(AppError::Other("unity cli reported failure".into()));
    }
    Ok(env
        .data
        .map(|d| d.items)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| {
            Some(UnityEditor {
                version: i.version,
                path: PathBuf::from(i.location?),
                modules: i.module_names,
                architecture: i.architecture,
                source: EditorSource::UnityCli,
            })
        })
        .collect())
}

/// Scan `<root>/<version>/Editor/Unity.exe`.
pub fn scan_editors_dir(root: &Path) -> Vec<UnityEditor> {
    let Ok(rd) = std::fs::read_dir(root) else { return vec![] };
    let mut v: Vec<UnityEditor> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            UnityVersion::parse(&name)?;
            let exe = e.path().join("Editor").join(editor_exe_name());
            exe.is_file().then(|| UnityEditor {
                version: name,
                path: exe,
                modules: vec![],
                architecture: None,
                source: EditorSource::DiskScan,
            })
        })
        .collect();
    v.sort_by(|a, b| UnityVersion::parse(&b.version).cmp(&UnityVersion::parse(&a.version)));
    v
}

pub fn editor_exe_name() -> &'static str {
    if cfg!(windows) { "Unity.exe" } else { "Unity" }
}

/// Merge discovery results; earlier sources win on duplicate version.
pub fn merge_editors(lists: Vec<Vec<UnityEditor>>) -> Vec<UnityEditor> {
    let mut out: Vec<UnityEditor> = vec![];
    for e in lists.into_iter().flatten() {
        if !out.iter().any(|x| x.version == e.version) {
            out.push(e);
        }
    }
    out.sort_by(|a, b| UnityVersion::parse(&b.version).cmp(&UnityVersion::parse(&a.version)));
    out
}

/// Locate the Unity CLI: Hub's `cli-install.json` pointer, default per-user location, then PATH.
pub fn find_unity_cli() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    if let Some(p) = appdata.map(|a| a.join("UnityHub").join("cli-install.json"))
        && let Ok(t) = std::fs::read_to_string(p)
            && let Some(path) = serde_json::from_str::<serde_json::Value>(&t).ok().and_then(|v| v["path"].as_str().map(PathBuf::from))
                && path.is_file() {
                    return Some(path);
                }
    if let Some(p) = local.map(|l| l.join("Unity").join("bin").join("unity.exe"))
        && p.is_file() {
            return Some(p);
        }
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).map(|d| d.join(if cfg!(windows) { "unity.exe" } else { "unity" })).find(|p| p.is_file())
    })
}

/// Run `unity editors --json` with a timeout.
pub async fn discover_via_cli(cli: &Path) -> Result<Vec<UnityEditor>> {
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        tokio::process::Command::new(cli).args(["editors", "--json"]).kill_on_drop(true).output(),
    )
    .await
    .map_err(|_| AppError::Other("unity cli timed out".into()))??;
    parse_cli_editors(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parse_and_order() {
        let a = UnityVersion::parse("6000.3.28f1").unwrap();
        assert_eq!((a.major, a.minor, a.patch, a.stage, a.build), (6000, 3, 28, 'f', 1));
        assert_eq!(UnityVersion::parse("6000.3.28f1 (8f082d2fe476)").unwrap(), a);
        assert!(UnityVersion::parse("6000.3.30f1").unwrap() > a);
        assert!(UnityVersion::parse("7000.0.0a23").unwrap() > a);
        assert!(UnityVersion::parse("6000.3.28b2").unwrap() < a);
        for bad in ["", "6000", "6000.3", "abc", "6000.3.28x1", "6000.3.f1"] {
            assert!(UnityVersion::parse(bad).is_none(), "{bad}");
        }
        assert_eq!(a.to_string(), "6000.3.28f1");
    }

    #[test]
    fn project_version_txt() {
        let t = "m_EditorVersion: 6000.3.28f1\nm_EditorVersionWithRevision: 6000.3.28f1 (8f082d2fe476)\n";
        assert_eq!(parse_project_version(t).as_deref(), Some("6000.3.28f1"));
        assert_eq!(parse_project_version("garbage"), None);
    }

    // Fixture taken from a real `unity editors --json` run on 2026-12-08 (trimmed).
    const CLI_JSON: &str = r#"{"success":true,"command":"editors","data":{"items":[
      {"version":"6000.3.30f1","alias":"6.3.30f1","architecture":"x86_64","default":false},
      {"version":"6000.3.5f2","alias":"6.3.5f2","architecture":"x86_64","location":"C:\\Program Files\\Unity\\Hub\\Editor\\6000.3.5f2\\Editor\\Unity.exe","modules":"","moduleNames":[],"upgradeTo":"6000.3.30f1","default":false},
      {"version":"2022.3.22f1","alias":"","architecture":"x86_64","location":"C:\\Program Files\\Unity\\Hub\\Editor\\2022.3.22f1\\Editor\\Unity.exe","modules":"Android, iOS","moduleNames":["Android","iOS"],"default":false}
    ],"total":3,"nextPage":null,"partial":false},"errors":[],"warnings":[],"notifications":[{"code":"X","extra":1}]}"#;

    #[test]
    fn cli_json_only_installed() {
        let v = parse_cli_editors(CLI_JSON).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].modules, vec!["Android", "iOS"]);
        assert!(parse_cli_editors(r#"{"success":false}"#).is_err());
        assert!(parse_cli_editors("not json").is_err());
    }

    #[test]
    fn disk_scan_and_merge() {
        let t = tempfile::tempdir().unwrap();
        for v in ["2022.3.22f1", "6000.3.5f2", "notaversion"] {
            let d = t.path().join(v).join("Editor");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(editor_exe_name()), b"").unwrap();
        }
        std::fs::create_dir_all(t.path().join("6000.0.1f1/Editor")).unwrap(); // no exe -> ignored
        let s = scan_editors_dir(t.path());
        assert_eq!(s.iter().map(|e| e.version.as_str()).collect::<Vec<_>>(), ["6000.3.5f2", "2022.3.22f1"]);
        let m = merge_editors(vec![parse_cli_editors(CLI_JSON).unwrap(), s]);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].source, EditorSource::UnityCli);
    }
}

/// Normalise a path for comparison: forward slashes, lowercase, no `\?\` prefix, no trailing slash.
pub fn norm_path(p: &str) -> String {
    let p = p.strip_prefix(r"\\?\").unwrap_or(p).replace('\\', "/").to_lowercase();
    p.trim_end_matches('/').to_string()
}

/// Project paths of running Unity Editors, taken from the `-projectPath` argument of `Unity.exe`
/// processes (AssetImportWorker helpers included; they share the project path).
pub fn running_project_paths() -> Vec<String> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System, UpdateKind};
    let mut sys = System::new_with_specifics(RefreshKind::nothing());
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always));
    let mut out = vec![];
    for p in sys.processes().values() {
        if !p.name().to_string_lossy().eq_ignore_ascii_case(editor_exe_name()) {
            continue;
        }
        let args: Vec<String> = p.cmd().iter().map(|a| a.to_string_lossy().to_string()).collect();
        if let Some(i) = args.iter().position(|a| a.eq_ignore_ascii_case("-projectpath"))
            && let Some(v) = args.get(i + 1) {
                out.push(norm_path(v));
            }
    }
    out.sort();
    out.dedup();
    out
}

pub fn is_project_open(project: &std::path::Path, running: &[String]) -> bool {
    let me = norm_path(&project.to_string_lossy());
    running.contains(&me)
}

#[cfg(test)]
mod running_tests {
    use super::*;
    #[test]
    fn path_matching_ignores_slash_case_and_prefix() {
        let running = vec![norm_path("E:/Avaters/Proj/")];
        assert!(is_project_open(std::path::Path::new(r"\\?\e:\avaters\proj"), &running));
        assert!(!is_project_open(std::path::Path::new(r"E:\avaters\proj2"), &running));
        assert!(!is_project_open(std::path::Path::new(r"E:\avaters"), &running));
    }
}

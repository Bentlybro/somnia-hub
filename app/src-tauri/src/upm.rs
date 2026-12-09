//! UPM (Unity Package Manager) support: edit `Packages/manifest.json` in place and talk to
//! npm-style registries. Never touches `packages-lock.json` (Unity owns it) and keeps every
//! manifest key and its order, including keys this app does not know.
use crate::error::{AppError, Result};
use crate::settings::atomic_write;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub const UNITY_REGISTRY: &str = "https://packages.unity.com";

pub fn manifest_path(project: &Path) -> PathBuf {
    project.join("Packages").join("manifest.json")
}

pub fn read_manifest(project: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(manifest_path(project))?;
    let v: Value = serde_json::from_str(&text)?;
    if !v.is_object() {
        return Err(AppError::Other("manifest.json is not an object".into()));
    }
    Ok(v)
}

fn write_manifest(project: &Path, v: &Value) -> Result<()> {
    let mut s = serde_json::to_string_pretty(v)?; // 2-space indent, like Unity
    s.push('\n');
    atomic_write(&manifest_path(project), s.as_bytes())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Dep {
    pub name: String,
    pub version: String,
    /// registry | git | local | builtin-like (com.unity.modules.*)
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scoped {
    pub name: String,
    pub url: String,
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManifestView {
    pub dependencies: Vec<Dep>,
    pub scoped_registries: Vec<Scoped>,
}

fn classify(version: &str, name: &str) -> &'static str {
    if name.starts_with("com.unity.modules.") {
        "builtin"
    } else if version.starts_with("file:") {
        "local"
    } else if version.contains("://") || version.starts_with("git@") || version.contains(".git") {
        "git"
    } else {
        "registry"
    }
}

pub fn view(m: &Value) -> ManifestView {
    let dependencies = m
        .get("dependencies")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .map(|(k, v)| {
                    let version = v.as_str().unwrap_or_default().to_string();
                    Dep { source: classify(&version, k).into(), name: k.clone(), version }
                })
                .collect()
        })
        .unwrap_or_default();
    let scoped_registries = m
        .get("scopedRegistries")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|r| {
                    Some(Scoped {
                        name: r.get("name")?.as_str()?.to_string(),
                        url: r.get("url")?.as_str()?.to_string(),
                        scopes: r
                            .get("scopes")
                            .and_then(Value::as_array)
                            .map(|s| s.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                            .unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    ManifestView { dependencies, scoped_registries }
}

/// UPM package names: lowercase letters, digits, `.`, `-`, `_`; reverse-DNS style.
pub fn valid_package_name(n: &str) -> bool {
    n.len() <= 214
        && n.contains('.')
        && !n.starts_with('.')
        && !n.ends_with('.')
        && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

fn valid_version(v: &str) -> bool {
    !v.trim().is_empty() && v.len() < 300 && !v.contains(['\n', '\r', '\0'])
}

fn deps_mut(m: &mut Value) -> Result<&mut Map<String, Value>> {
    let obj = m.as_object_mut().ok_or_else(|| AppError::Other("manifest is not an object".into()))?;
    let d = obj.entry("dependencies").or_insert_with(|| json!({}));
    d.as_object_mut().ok_or_else(|| AppError::Other("dependencies is not an object".into()))
}

pub fn set_dependency(project: &Path, name: &str, version: &str) -> Result<()> {
    if !valid_package_name(name) {
        return Err(AppError::Other("bad_package_name".into()));
    }
    if !valid_version(version) {
        return Err(AppError::Other("bad_version".into()));
    }
    let mut m = read_manifest(project)?;
    deps_mut(&mut m)?.insert(name.to_string(), Value::String(version.trim().to_string()));
    write_manifest(project, &m)
}

pub fn remove_dependency(project: &Path, name: &str) -> Result<()> {
    let mut m = read_manifest(project)?;
    if deps_mut(&mut m)?.shift_remove(name).is_none() {
        return Err(AppError::NotFound(name.to_string()));
    }
    write_manifest(project, &m)
}

pub fn save_scoped_registry(project: &Path, reg: &Scoped) -> Result<()> {
    let u = reqwest::Url::parse(&reg.url).map_err(|_| AppError::Other("bad_url".into()))?;
    if u.scheme() != "https" || reg.name.trim().is_empty() {
        return Err(AppError::Other("bad_url".into()));
    }
    let scopes: Vec<&str> = reg.scopes.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if scopes.is_empty() || !scopes.iter().all(|s| valid_package_name(s) || s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))) {
        return Err(AppError::Other("bad_scopes".into()));
    }
    let mut m = read_manifest(project)?;
    let obj = m.as_object_mut().unwrap();
    let arr = obj.entry("scopedRegistries").or_insert_with(|| json!([]));
    let arr = arr.as_array_mut().ok_or_else(|| AppError::Other("scopedRegistries is not an array".into()))?;
    let pos = arr.iter().position(|r| r.get("name").and_then(Value::as_str) == Some(reg.name.as_str()));
    // Update in place so unknown per-registry keys survive.
    let entry = match pos {
        Some(i) => &mut arr[i],
        None => {
            arr.push(json!({}));
            arr.last_mut().unwrap()
        }
    };
    let e = entry.as_object_mut().ok_or_else(|| AppError::Other("registry entry is not an object".into()))?;
    e.insert("name".into(), json!(reg.name.trim()));
    e.insert("url".into(), json!(reg.url.trim()));
    e.insert("scopes".into(), json!(scopes));
    write_manifest(project, &m)
}

pub fn remove_scoped_registry(project: &Path, name: &str) -> Result<()> {
    let mut m = read_manifest(project)?;
    let obj = m.as_object_mut().unwrap();
    let Some(arr) = obj.get_mut("scopedRegistries").and_then(Value::as_array_mut) else {
        return Err(AppError::NotFound(name.to_string()));
    };
    let before = arr.len();
    arr.retain(|r| r.get("name").and_then(Value::as_str) != Some(name));
    if arr.len() == before {
        return Err(AppError::NotFound(name.to_string()));
    }
    if arr.is_empty() {
        obj.shift_remove("scopedRegistries");
    }
    write_manifest(project, &m)
}

// ---------- registry client ----------

#[derive(Debug, Clone, Serialize)]
pub struct PackageInfo {
    pub name: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub latest: Option<String>,
    /// Newest first, as published (npm order is not semver; we sort numerically below).
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    /// false when the registry has no search endpoint (e.g. packages.unity.com).
    pub supported: bool,
    pub items: Vec<PackageInfo>,
}

fn ver_key(v: &str) -> (Vec<u64>, bool, String) {
    let (core, pre) = v.split_once('-').map(|(a, b)| (a, Some(b))).unwrap_or((v, None));
    let nums = core.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    (nums, pre.is_none(), pre.unwrap_or("").to_string())
}

fn registry_base(url: &str) -> Result<String> {
    let u = reqwest::Url::parse(url).map_err(|_| AppError::Other("bad_url".into()))?;
    let loopback = matches!(u.host_str(), Some("127.0.0.1") | Some("localhost"));
    if u.scheme() != "https" && !(cfg!(test) && loopback) {
        return Err(AppError::Other("bad_url".into()));
    }
    Ok(url.trim_end_matches('/').to_string())
}

pub fn parse_packument(name: &str, v: &Value) -> PackageInfo {
    let latest_tag = v.pointer("/dist-tags/latest").and_then(Value::as_str).map(String::from);
    let mut versions: Vec<String> =
        v.get("versions").and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    versions.sort_by_key(|s| std::cmp::Reverse(ver_key(s)));
    let latest = latest_tag.or_else(|| versions.first().cloned());
    let meta = latest.as_ref().and_then(|l| v.pointer(&format!("/versions/{}", l.replace('~', "~0").replace('/', "~1"))));
    let s = |k: &str| {
        meta.and_then(|m| m.get(k)).or_else(|| v.get(k)).and_then(Value::as_str).filter(|x| !x.is_empty()).map(String::from)
    };
    PackageInfo { name: name.to_string(), display_name: s("displayName"), description: s("description"), latest, versions }
}

pub async fn lookup(client: &reqwest::Client, registry: &str, name: &str) -> Result<PackageInfo> {
    if !valid_package_name(name) {
        return Err(AppError::Other("bad_package_name".into()));
    }
    let base = registry_base(registry)?;
    let r = client.get(format!("{base}/{name}")).header("Accept", "application/json").send().await?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::NotFound(name.to_string()));
    }
    let v: Value = r.error_for_status()?.json().await?;
    Ok(parse_packument(name, &v))
}

pub async fn search(client: &reqwest::Client, registry: &str, text: &str) -> Result<SearchResult> {
    let base = registry_base(registry)?;
    let r = client.get(format!("{base}/-/v1/search")).query(&[("text", text), ("size", "40")]).send().await?;
    if matches!(r.status().as_u16(), 404 | 405 | 501) {
        return Ok(SearchResult { supported: false, items: vec![] });
    }
    let v: Value = r.error_for_status()?.json().await?;
    let items = v
        .get("objects")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|o| o.get("package"))
                .filter_map(|p| {
                    let name = p.get("name")?.as_str()?.to_string();
                    let ver = p.get("version").and_then(Value::as_str).map(String::from);
                    Some(PackageInfo {
                        name,
                        display_name: p.get("displayName").and_then(Value::as_str).map(String::from),
                        description: p.get("description").and_then(Value::as_str).map(String::from),
                        versions: ver.iter().cloned().collect(),
                        latest: ver,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SearchResult { supported: true, items })
}


// ---------- manifest snapshots (cheap undo for package changes) ----------

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub file: String,
    pub created_at: i64,
    pub dependencies: usize,
}

fn snap_dir(root: &Path, project_id: &str) -> PathBuf {
    root.join("manifest-snapshots").join(project_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>())
}

/// Save the current manifest.json before a change. Keeps the newest `keep` snapshots.
pub fn snapshot(project: &Path, root: &Path, project_id: &str, now: i64, keep: usize) -> Result<()> {
    let src = manifest_path(project);
    if !src.is_file() {
        return Ok(());
    }
    let dir = snap_dir(root, project_id);
    std::fs::create_dir_all(&dir)?;
    let ts = crate::backup::fmt_ts(now);
    let mut n = 0;
    let mut name = format!("{ts}-{n:02}.json");
    while dir.join(&name).exists() {
        n += 1;
        name = format!("{ts}-{n:02}.json");
    }
    atomic_write(&dir.join(name), &std::fs::read(&src)?)?;
    let mut all = list_snapshot_files(&dir);
    all.sort();
    while all.len() > keep.max(1) {
        let _ = std::fs::remove_file(dir.join(all.remove(0)));
    }
    Ok(())
}

fn list_snapshot_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".json")).collect())
        .unwrap_or_default()
}

/// Newest first.
pub fn list_snapshots(root: &Path, project_id: &str) -> Vec<Snapshot> {
    let dir = snap_dir(root, project_id);
    let mut v: Vec<Snapshot> = list_snapshot_files(&dir)
        .into_iter()
        .map(|file| {
            let p = dir.join(&file);
            let created_at = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(crate::projects::unix_secs).unwrap_or(0);
            let dependencies = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|m| view(&m).dependencies.len()).unwrap_or(0);
            Snapshot { file, created_at, dependencies }
        })
        .collect();
    v.sort_by(|a, b| b.file.cmp(&a.file));
    v
}

/// Restore a snapshot as manifest.json (after snapshotting the current one, so a restore is undoable too).
/// `file` must be a plain snapshot file name. The lock file is Unity's and is left alone.
pub fn restore_snapshot(project: &Path, root: &Path, project_id: &str, file: &str, now: i64, keep: usize) -> Result<()> {
    if file.contains(['/', '\\', ':']) || !file.ends_with(".json") {
        return Err(AppError::UnsafePath(file.to_string()));
    }
    let src = snap_dir(root, project_id).join(file);
    let text = std::fs::read_to_string(&src).map_err(|_| AppError::NotFound(file.to_string()))?;
    serde_json::from_str::<Value>(&text)?; // must still be valid JSON
    snapshot(project, root, project_id, now, keep)?;
    atomic_write(&manifest_path(project), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proj(manifest: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("Packages")).unwrap();
        std::fs::write(manifest_path(d.path()), manifest).unwrap();
        d
    }
    const M: &str = r#"{
  "zeta": {"keep": [1, 2]},
  "dependencies": {
    "com.unity.ugui": "2.0.0",
    "com.unity.modules.ai": "1.0.0",
    "com.x.git": "https://github.com/x/y.git?path=/p#v1"
  },
  "scopedRegistries": [
    {"name": "OpenUPM", "url": "https://package.openupm.com", "scopes": ["com.a"], "extra": true}
  ],
  "testables": ["com.a"]
}"#;

    #[test]
    fn edit_preserves_unknown_keys_and_order() {
        let d = proj(M);
        set_dependency(d.path(), "com.b.pkg", "1.2.3").unwrap();
        remove_dependency(d.path(), "com.unity.ugui").unwrap();
        let v = read_manifest(d.path()).unwrap();
        let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["zeta", "dependencies", "scopedRegistries", "testables"]);
        assert_eq!(v["zeta"]["keep"][1], 2);
        assert_eq!(v["dependencies"]["com.b.pkg"], "1.2.3");
        assert!(v["dependencies"].get("com.unity.ugui").is_none());
        assert_eq!(v["scopedRegistries"][0]["extra"], true);
    }

    #[test]
    fn classify_and_view() {
        let v = view(&serde_json::from_str(M).unwrap());
        let src: Vec<_> = v.dependencies.iter().map(|d| d.source.as_str()).collect();
        assert_eq!(src, ["registry", "builtin", "git"]);
        assert_eq!(v.scoped_registries[0].scopes, ["com.a"]);
    }

    #[test]
    fn scoped_registry_update_keeps_extra_and_remove_cleans() {
        let d = proj(M);
        save_scoped_registry(d.path(), &Scoped { name: "OpenUPM".into(), url: "https://package.openupm.com".into(), scopes: vec!["com.a".into(), "com.b".into()] }).unwrap();
        let v = read_manifest(d.path()).unwrap();
        assert_eq!(v["scopedRegistries"][0]["extra"], true);
        assert_eq!(v["scopedRegistries"][0]["scopes"].as_array().unwrap().len(), 2);
        remove_scoped_registry(d.path(), "OpenUPM").unwrap();
        assert!(read_manifest(d.path()).unwrap().get("scopedRegistries").is_none());
        assert!(matches!(remove_scoped_registry(d.path(), "OpenUPM"), Err(AppError::NotFound(_))));
    }

    #[test]
    fn rejects_bad_input() {
        let d = proj(M);
        assert!(set_dependency(d.path(), "Bad Name", "1.0.0").is_err());
        assert!(set_dependency(d.path(), "com.ok.pkg", "").is_err());
        assert!(save_scoped_registry(d.path(), &Scoped { name: "x".into(), url: "http://insecure.example".into(), scopes: vec!["com.a".into()] }).is_err());
        assert!(save_scoped_registry(d.path(), &Scoped { name: "x".into(), url: "https://ok.example".into(), scopes: vec![] }).is_err());
        // untouched on failure
        assert_eq!(std::fs::read_to_string(manifest_path(d.path())).unwrap(), M);
    }

    #[test]
    fn packument_parse_sorts_numerically() {
        let v = json!({"dist-tags":{"latest":"1.10.0"},"versions":{"1.2.0":{},"1.10.0":{"displayName":"Pkg","description":"d"},"1.9.0":{},"2.0.0-pre.1":{}}});
        let p = parse_packument("com.a.b", &v);
        assert_eq!(p.versions, ["2.0.0-pre.1", "1.10.0", "1.9.0", "1.2.0"]);
        assert_eq!(p.latest.as_deref(), Some("1.10.0"));
        assert_eq!(p.display_name.as_deref(), Some("Pkg"));
    }

    #[test]
    fn snapshots_roundtrip_prune_and_reject_bad_names() {
        let d = proj(M);
        let root = tempfile::tempdir().unwrap();
        snapshot(d.path(), root.path(), "id-1", 1_000, 2).unwrap();
        set_dependency(d.path(), "com.b.pkg", "1.0.0").unwrap();
        snapshot(d.path(), root.path(), "id-1", 1_000, 2).unwrap(); // same second -> distinct name
        snapshot(d.path(), root.path(), "id-1", 2_000, 2).unwrap();
        let l = list_snapshots(root.path(), "id-1");
        assert_eq!(l.len(), 2); // pruned to newest 2
        let oldest = l.last().unwrap().file.clone();
        restore_snapshot(d.path(), root.path(), "id-1", &oldest, 3_000, 5).unwrap();
        assert!(read_manifest(d.path()).unwrap()["dependencies"].get("com.b.pkg").is_some());
        assert!(restore_snapshot(d.path(), root.path(), "id-1", "../x.json", 3_000, 5).is_err());
    }
}

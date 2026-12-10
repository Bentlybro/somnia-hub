//! The paid Asset Store plug-ins Somnium Space supports.
//!
//! The app never touches the account token. A file Unity downloaded into the Asset Store cache proves ownership
//! by itself (only an owner can get it); its gzip header carries the store's metadata, so the asset is identified
//! by id, not by file name. On request, a signed-in Editor can also be asked what the account has bought
//! (`assetstore_probe.cs`).

use std::io::Read;
use std::path::{Path, PathBuf};

pub struct Asset {
    pub id: &'static str,
    pub name: &'static str,
    pub publisher: &'static str,
    /// The folder under `Assets/` that the package unpacks into.
    pub folder: &'static str,
}

/// https://somniumspace.com/en/documentation/getting-started/optional-plug-ins (docs/RESEARCH.md R2, R11)
pub const SUPPORTED: [Asset; 2] = [
    Asset { id: "16743", name: "Dynamic Bone", publisher: "Will Hong", folder: "DynamicBone" },
    Asset { id: "242307", name: "Magica Cloth 2", publisher: "Magica Soft", folder: "MagicaCloth2" },
];

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub path: PathBuf,
    pub version: String,
}

pub fn asset(id: &str) -> Option<&'static Asset> {
    SUPPORTED.iter().find(|a| a.id == id)
}

pub fn store_url(a: &Asset) -> String {
    format!("https://assetstore.unity.com/packages/slug/{}", a.id)
}

/// Where Unity keeps downloaded Asset Store packages.
pub fn cache_root() -> Option<PathBuf> {
    match std::env::var_os("ASSETSTORE_CACHE_PATH") {
        Some(p) if !p.is_empty() => Some(PathBuf::from(p)),
        _ => std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Unity").join("Asset Store-5.x")),
    }
}

/// `(asset id, version)` from the JSON in the gzip header's extra field. `None` for any other file.
pub fn read_meta(file: &Path) -> Option<(String, String)> {
    let mut f = std::fs::File::open(file).ok()?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head).ok()?;
    // gzip magic, deflate, and the FEXTRA flag
    if head[..3] != [0x1f, 0x8b, 8] || head[3] & 4 == 0 {
        return None;
    }
    let mut extra = vec![0; u16::from_le_bytes([head[10], head[11]]) as usize];
    f.read_exact(&mut extra).ok()?;
    // one subfield: "A$", length, JSON
    let json = extra.strip_prefix(b"A$")?.get(2..)?;
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    Some((v["id"].as_str()?.to_string(), v["version"].as_str().unwrap_or("").to_string()))
}

/// The downloaded package of `a` anywhere under the cache (`<publisher>/<category>/<name>.unitypackage`).
pub fn find(root: &Path, a: &Asset) -> Option<Download> {
    walkdir::WalkDir::new(root)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("unitypackage")))
        .find_map(|e| match read_meta(e.path()) {
            Some((id, version)) if id == a.id => Some(Download { path: e.into_path(), version }),
            _ => None,
        })
}

/// The Editor script that asks the signed-in account (run in the app's own throwaway project).
pub const PROBE: &str = include_str!("assetstore_probe.cs");

/// Write the throwaway project the ownership check runs in. The script is always refreshed.
pub fn write_probe_project(dir: &Path, unity: &str) -> std::io::Result<()> {
    for d in ["Assets/Editor", "Packages", "ProjectSettings"] {
        std::fs::create_dir_all(dir.join(d))?;
    }
    std::fs::write(dir.join("Assets/Editor/SomniaOwnership.cs"), PROBE)?;
    std::fs::write(dir.join("Packages/manifest.json"), r#"{"dependencies":{"com.unity.modules.unitywebrequest":"1.0.0","com.unity.modules.jsonserialize":"1.0.0"}}"#)?;
    std::fs::write(dir.join("ProjectSettings/ProjectVersion.txt"), format!("m_EditorVersion: {unity}\n"))
}

/// The probe's answer: one `<id> true|false` line per asset, or `error <code>`.
pub fn parse_ownership(text: &str) -> Result<Vec<(&'static str, bool)>, String> {
    if let Some(e) = text.lines().find_map(|l| l.strip_prefix("error ")) {
        return Err(e.trim().to_string());
    }
    let found: Vec<_> = text.lines().filter_map(|l| l.trim().split_once(' ')).filter_map(|(id, v)| Some((asset(id)?.id, v.parse().ok()?))).collect();
    if found.len() == SUPPORTED.len() { Ok(found) } else { Err("incomplete".into()) }
}

pub fn installed(project: &Path, a: &Asset) -> bool {
    project.join("Assets").join(a.folder).is_dir()
}

/// Undo a failed import. Only call when `installed` was false before it.
pub fn remove_import(project: &Path, a: &Asset) -> std::io::Result<()> {
    let assets = project.join("Assets");
    let _ = std::fs::remove_file(assets.join(format!("{}.meta", a.folder)));
    match std::fs::remove_dir_all(assets.join(a.folder)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
pub(crate) fn fake_package(file: &Path, id: &str, version: &str) {
    let json = format!(r#"{{"id":"{id}","version":"{version}"}}"#);
    let mut b = vec![0x1f, 0x8b, 8, 4, 0, 0, 0, 0, 0, 0];
    b.extend((json.len() as u16 + 4).to_le_bytes());
    b.extend(b"A$");
    b.extend((json.len() as u16).to_le_bytes());
    b.extend(json.as_bytes());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, b).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_download_by_store_id_not_by_name() {
        let t = tempfile::tempdir().unwrap();
        fake_package(&t.path().join("Will Hong/Editor ExtensionsAnimation/renamed.unitypackage"), "16743", "1.3.4");
        fake_package(&t.path().join("Someone/Tools/Magica Cloth 2.unitypackage"), "1", "9.0");
        std::fs::write(t.path().join("Someone/Tools/broken.unitypackage"), b"not a package").unwrap();
        assert_eq!(find(t.path(), asset("16743").unwrap()).unwrap().version, "1.3.4");
        assert_eq!(find(t.path(), asset("242307").unwrap()), None);
        assert_eq!(find(&t.path().join("missing"), asset("16743").unwrap()), None);
    }

    #[test]
    fn ownership_answers_need_every_asset() {
        assert_eq!(parse_ownership("16743 true\r\n242307 false\r\n"), Ok(vec![("16743", true), ("242307", false)]));
        assert_eq!(parse_ownership("16743 true\nerror store_refused\n"), Err("store_refused".into()));
        assert_eq!(parse_ownership("16743 true\n"), Err("incomplete".into()));
    }

    #[test]
    fn rollback_removes_only_the_imported_folder() {
        let t = tempfile::tempdir().unwrap();
        let a = asset("16743").unwrap();
        std::fs::create_dir_all(t.path().join("Assets/DynamicBone/Scripts")).unwrap();
        std::fs::write(t.path().join("Assets/DynamicBone.meta"), "m").unwrap();
        std::fs::write(t.path().join("Assets/mine.cs"), "x").unwrap();
        assert!(installed(t.path(), a));
        remove_import(t.path(), a).unwrap();
        assert!(!installed(t.path(), a) && !t.path().join("Assets/DynamicBone.meta").exists());
        assert!(t.path().join("Assets/mine.cs").exists());
        remove_import(t.path(), a).unwrap(); // nothing left is fine
    }
}

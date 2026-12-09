//! App paths and JSON settings (atomic writes).
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data: PathBuf,
    pub cache: PathBuf,
    pub logs: PathBuf,
}

impl AppPaths {
    pub fn under(root: &Path) -> Self {
        Self { data: root.join("data"), cache: root.join("cache"), logs: root.join("logs") }
    }
    pub fn ensure(&self) -> Result<()> {
        for p in [&self.data, &self.cache, &self.logs] {
            std::fs::create_dir_all(p)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub language: String, // "auto" | "ja" | "en"
    pub theme: String,    // "system" | "light" | "dark"
    pub default_project_dir: Option<PathBuf>,
    pub backup_dir: Option<PathBuf>,
    pub unity_cli_path: Option<PathBuf>,
    pub extra_editor_dirs: Vec<PathBuf>,
    pub backup_exclude_library: bool,
    pub backup_keep_count: u32,
    pub max_concurrent_downloads: u32,
    pub show_prerelease: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            theme: "system".into(),
            default_project_dir: None,
            backup_dir: None,
            unity_cli_path: None,
            extra_editor_dirs: vec![],
            backup_exclude_library: true,
            backup_keep_count: 5,
            max_concurrent_downloads: 2,
            show_prerelease: false,
        }
    }
}

/// Write `bytes` to `path` atomically (temp file in same dir, then rename).
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(())
}

impl Settings {
    /// Missing or corrupt files fall back to defaults (corrupt file is kept as `.bad`).
    pub fn load(path: &Path) -> Settings {
        match std::fs::read_to_string(path) {
            Ok(t) => serde_json::from_str(&t).unwrap_or_else(|e| {
                tracing::warn!("settings corrupt ({e}); using defaults");
                let _ = std::fs::rename(path, path.with_extension("json.bad"));
                Settings::default()
            }),
            Err(_) => Settings::default(),
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        atomic_write(path, serde_json::to_string_pretty(self)?.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_defaults_and_corrupt() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("settings.json");
        assert_eq!(Settings::load(&p), Settings::default());
        let s = Settings { language: "ja".into(), backup_keep_count: 9, ..Default::default() };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        std::fs::write(&p, "{ not json").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        assert!(t.path().join("settings.json.bad").exists());
        std::fs::write(&p, r#"{"language":"en","future_key":1}"#).unwrap();
        assert_eq!(Settings::load(&p).language, "en");
    }
}

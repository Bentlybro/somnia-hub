//! SDK Provider: official Somnium SDK project ZIP. Release is derived from the ZIP's top folder name only.
use crate::download::RemoteInfo;
use crate::error::{AppError, Result};
use std::path::Path;

pub const OFFICIAL_ZIP_URL: &str = "https://imprt.somnium.space/SDK/Current/SomniumSpaceSDK.zip";
const TOP_PREFIX: &str = "SomniumSpaceSDK_";

/// `SomniumSpaceSDK_3.2.1/Assets/...` -> `3.2.1`.
pub fn release_from_top_dir(name: &str) -> Option<String> {
    let v = name.trim_end_matches('/').strip_prefix(TOP_PREFIX)?;
    let ok = !v.is_empty() && v.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    ok.then(|| v.to_string())
}

/// Read the release from a local ZIP (first entry's top-level folder).
pub fn release_from_zip(zip: &Path) -> Result<Option<String>> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(zip)?))?;
    if z.is_empty() {
        return Err(AppError::UnsafeArchive("empty zip".into()));
    }
    let name = z.by_index_raw(0)?.name().to_string();
    Ok(name.split('/').next().and_then(release_from_top_dir))
}

/// Cache file name keyed by validators so a changed upstream file is re-downloaded.
pub fn cache_name(info: &RemoteInfo) -> String {
    let key: String = format!("{}-{}", info.etag.clone().unwrap_or_default(), info.last_modified.clone().unwrap_or_default())
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    format!("sdk-{}-{}.zip", info.size.unwrap_or(0), if key.is_empty() { "nokey".into() } else { key })
}

#[derive(Debug, Clone, serde::Serialize, PartialEq)]
pub enum UpdateState {
    /// Same validators as the copy we installed/cached.
    UpToDate,
    /// Remote validators differ from what we last saw.
    Changed,
    /// Nothing recorded to compare against.
    Unknown,
}

pub fn compare(last_seen: Option<&RemoteInfo>, now: &RemoteInfo) -> UpdateState {
    match last_seen {
        None => UpdateState::Unknown,
        Some(p) if p.etag == now.etag && p.last_modified == now.last_modified && p.size == now.size => UpdateState::UpToDate,
        Some(_) => UpdateState::Changed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_parsing() {
        assert_eq!(release_from_top_dir("SomniumSpaceSDK_3.2.1/").as_deref(), Some("3.2.1"));
        for bad in ["SomniumSpaceSDK_", "SomniumSpaceSDK_3..1", "Other_3.2.1", "SomniumSpaceSDK_3.2.x"] {
            assert_eq!(release_from_top_dir(bad), None, "{bad}");
        }
    }
    #[test]
    fn update_compare_and_cache_key() {
        let a = RemoteInfo { size: Some(5), etag: Some("\"x\"".into()), last_modified: Some("d".into()), accepts_ranges: true };
        let mut b = a.clone();
        assert_eq!(compare(Some(&a), &b), UpdateState::UpToDate);
        assert_eq!(compare(None, &b), UpdateState::Unknown);
        b.etag = Some("\"y\"".into());
        assert_eq!(compare(Some(&a), &b), UpdateState::Changed);
        assert_ne!(cache_name(&a), cache_name(&b));
        assert!(cache_name(&a).starts_with("sdk-5-"));
    }
}

//! Project folder operations: validated names, cancellable recursive copy, rename/move.
use crate::error::{AppError, Result};
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

/// A single folder name (no separators, drive colons, reserved names or trailing dot/space).
pub fn checked_name(name: &str) -> Result<String> {
    let n = name.trim();
    crate::security::join_within(Path::new("x"), n).map_err(|_| AppError::Other("bad_name".into()))?;
    if n.is_empty() || n.contains(['/', '\\']) || n.len() > 120 {
        return Err(AppError::Other("bad_name".into()));
    }
    Ok(n.to_string())
}

fn is_within(inner: &Path, outer: &Path) -> bool {
    let (i, o) = (dunce::canonicalize(inner).unwrap_or_else(|_| inner.to_path_buf()), dunce::canonicalize(outer).unwrap_or_else(|_| outer.to_path_buf()));
    i.starts_with(o)
}

/// Copy `src` to a new `dst` (must not exist or be empty). Symlinks are skipped. On error or cancel the
/// partial copy is removed. Returns the number of skipped symlinks.
pub fn copy_dir(src: &Path, dst: &Path, cancel: &CancellationToken, mut on_progress: impl FnMut(u64, u64)) -> Result<u64> {
    if !src.is_dir() {
        return Err(AppError::NotFound(src.display().to_string()));
    }
    if is_within(dst, src) {
        return Err(AppError::Other("dest_inside_source".into()));
    }
    if dst.exists() && std::fs::read_dir(dst)?.next().is_some() {
        return Err(AppError::Conflict("dest_exists".into()));
    }
    let existed = dst.exists();
    let r = copy_inner(src, dst, cancel, &mut on_progress);
    if r.is_err() {
        let _ = std::fs::remove_dir_all(dst);
        if existed {
            let _ = std::fs::create_dir_all(dst);
        }
    }
    r
}

fn copy_inner(src: &Path, dst: &Path, cancel: &CancellationToken, on_progress: &mut impl FnMut(u64, u64)) -> Result<u64> {
    let total: u64 = walkdir::WalkDir::new(src).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.metadata().map(|m| m.len()).unwrap_or(0)).sum();
    let (mut done, mut skipped) = (0u64, 0u64);
    std::fs::create_dir_all(dst)?;
    for e in walkdir::WalkDir::new(src).follow_links(false).min_depth(1) {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let e = e.map_err(|e| AppError::Other(e.to_string()))?;
        let rel = e.path().strip_prefix(src).map_err(|e| AppError::Other(e.to_string()))?;
        let target: PathBuf = dst.join(rel);
        let ft = e.file_type();
        if ft.is_symlink() {
            skipped += 1;
        } else if ft.is_dir() {
            std::fs::create_dir_all(&target)?;
        } else if ft.is_file() {
            std::fs::copy(e.path(), &target)?;
            done += e.metadata().map(|m| m.len()).unwrap_or(0);
            on_progress(done, total);
        }
    }
    on_progress(total, total);
    Ok(skipped)
}

/// Rename/move within one volume. Refuses to overwrite.
pub fn move_dir(src: &Path, dst: &Path) -> Result<()> {
    if dst.exists() {
        return Err(AppError::Conflict("dest_exists".into()));
    }
    if is_within(dst, src) {
        return Err(AppError::Other("dest_inside_source".into()));
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(src, dst)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(checked_name("My Project").is_ok());
        for bad in ["", "  ", "a/b", "a\\b", "..", "C:x", "con", "x."] {
            assert!(checked_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn copy_is_complete_and_refuses_bad_targets() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(src.join("a/b")).unwrap();
        std::fs::write(src.join("a/b/f.bin"), vec![7u8; 5000]).unwrap();
        std::fs::write(src.join("t.txt"), "hi").unwrap();
        let dst = d.path().join("dst");
        let mut last = (0, 0);
        copy_dir(&src, &dst, &CancellationToken::new(), |a, b| last = (a, b)).unwrap();
        assert_eq!(last, (5002, 5002));
        assert_eq!(std::fs::read(dst.join("a/b/f.bin")).unwrap().len(), 5000);
        assert!(matches!(copy_dir(&src, &dst, &CancellationToken::new(), |_, _| {}), Err(AppError::Conflict(_))));
        assert!(copy_dir(&src, &src.join("inner"), &CancellationToken::new(), |_, _| {}).is_err());
    }

    #[test]
    fn cancelled_copy_leaves_nothing() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("f"), "x").unwrap();
        let c = CancellationToken::new();
        c.cancel();
        let dst = d.path().join("dst");
        assert!(matches!(copy_dir(&src, &dst, &c, |_, _| {}), Err(AppError::Cancelled)));
        assert!(!dst.exists());
    }

    #[test]
    fn move_refuses_overwrite() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("a")).unwrap();
        std::fs::create_dir_all(d.path().join("b")).unwrap();
        assert!(matches!(move_dir(&d.path().join("a"), &d.path().join("b")), Err(AppError::Conflict(_))));
        move_dir(&d.path().join("a"), &d.path().join("c")).unwrap();
        assert!(d.path().join("c").is_dir() && !d.path().join("a").exists());
    }
}

//! Abnormal project states: nothing may panic, nothing may be written to a broken project, messages must be actionable.
use somnia_hub::pkgmgr::{self, Op};
use somnia_hub::service::{self, AppState};
use somnia_hub::settings::{AppPaths, Settings};
use somnia_hub::tasks::TaskHub;
use somnia_hub::{db, error::AppError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn state(dir: &Path, rt: &tokio::runtime::Runtime) -> Arc<AppState> {
    let paths = AppPaths::under(&dir.join("data"));
    paths.ensure().unwrap();
    let settings = Settings::load(&paths.data.join("settings.json"));
    Arc::new(AppState { settings: Mutex::new(settings), db: Mutex::new(db::Db::open(&paths.data.join("t.db")).unwrap()), paths, tasks: TaskHub::default(), last_sdk_remote: Mutex::new(None), rt: rt.handle().clone() })
}

fn make_project(p: &Path, manifest: &str) {
    for d in ["Assets", "ProjectSettings", "Packages"] {
        std::fs::create_dir_all(p.join(d)).unwrap();
    }
    std::fs::write(p.join("ProjectSettings/ProjectVersion.txt"), "m_EditorVersion: 6000.3.28f1\n").unwrap();
    std::fs::write(p.join("Packages/manifest.json"), manifest).unwrap();
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap()
}

#[test]
fn add_project_rejects_missing_and_non_unity_and_dedups_odd_paths() {
    let dir = tempfile::tempdir().unwrap();
    let rt = rt();
    let st = state(dir.path(), &rt);
    assert!(matches!(service::add_project(&st, dir.path().join("nope").to_string_lossy().into()), Err(AppError::NotFound(_))));
    let plain = dir.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert!(service::add_project(&st, plain.to_string_lossy().into()).is_err());
    // a file, not a folder
    let f = dir.path().join("f.txt");
    std::fs::write(&f, "x").unwrap();
    assert!(service::add_project(&st, f.to_string_lossy().into()).is_err());

    for name in ["日本語 プロジェクト", "with space", &"長い".repeat(40)] {
        let p = dir.path().join(name);
        make_project(&p, "{\"dependencies\":{}}");
        let a = service::add_project(&st, p.to_string_lossy().into()).unwrap();
        // same project again via a different spelling (trailing separator, ./ segment) must not duplicate
        let again = format!("{}{}.{}", p.to_string_lossy(), std::path::MAIN_SEPARATOR, "");
        let b = service::add_project(&st, again).unwrap();
        assert_eq!(a.id, b.id, "duplicate registration for {name}");
    }
    let n = rt.block_on(service::list_projects(&st)).unwrap().len();
    assert_eq!(n, 3);
}

#[test]
fn externally_deleted_or_moved_project_is_listed_but_operations_fail_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let rt = rt();
    let st = state(dir.path(), &rt);
    let p = dir.path().join("P");
    make_project(&p, "{\"dependencies\":{}}");
    let row = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    let moved = dir.path().join("P2");
    std::fs::rename(&p, &moved).unwrap();
    let list = rt.block_on(service::list_projects(&st)).unwrap();
    assert_eq!(list.len(), 1, "a missing project must stay listed so the user can relocate or unregister it");
    assert!(service::pk_load(&st, row.id.clone()).is_err());
    assert!(service::reveal_project(&st, row.id.clone()).is_err());
    assert!(rt.block_on(service::launch_project(&st, row.id.clone())).is_err());
    assert!(service::backup_project(&st, row.id.clone(), None).is_err());
    assert!(rt.block_on(service::pk_resolve(&st, row.id.clone())).is_err());
    // unregister works, files (the moved copy) untouched
    assert!(service::remove_project(&st, row.id).unwrap());
    assert!(moved.join("Packages/manifest.json").exists());
}

#[test]
fn corrupt_manifest_is_reported_and_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let rt = rt();
    let st = state(dir.path(), &rt);
    let p = dir.path().join("Bad");
    let junk = "{ \"dependencies\": { \"com.unity.ugui\": \"2.0.0\", ";
    make_project(&p, junk);
    let row = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    assert!(service::pk_load(&st, row.id.clone()).is_err());
    // the apply path is a task in the UI; at the pkgmgr level it must refuse and leave bytes alone
    assert!(pkgmgr::apply(&p, &[Op::Remove { name: "com.unity.ugui".into() }], "whatever").is_err());
    assert_eq!(std::fs::read_to_string(p.join("Packages/manifest.json")).unwrap(), junk);
    // empty / wrong-typed manifests too
    for bad in ["", "[]", "{\"dependencies\": 5}", "null"] {
        std::fs::write(p.join("Packages/manifest.json"), bad).unwrap();
        let _ = pkgmgr::load(&p); // must not panic
        assert!(pkgmgr::apply(&p, &[Op::Remove { name: "a.b".into() }], "h").is_err(), "apply on {bad:?}");
        assert_eq!(std::fs::read_to_string(p.join("Packages/manifest.json")).unwrap(), bad);
    }
}

#[test]
fn unicode_space_and_long_paths_survive_apply_and_rollback() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("日本語 フォルダ").join("a b c").join("x".repeat(60));
    let p: PathBuf = base.join("プロジェクト 1");
    let manifest = "{\n  \"dependencies\": {\n    \"com.unity.ugui\": \"2.0.0\"\n  }\n}\n";
    make_project(&p, manifest);
    let pk = pkgmgr::load(&p).unwrap();
    let cp = pkgmgr::apply(&p, &[Op::Set { name: "com.example.a".into(), version: "1.0.0".into() }], &pk.manifest_hash).unwrap();
    assert!(std::fs::read_to_string(p.join("Packages/manifest.json")).unwrap().contains("com.example.a"));
    pkgmgr::rollback(&p, &cp).unwrap();
    assert_eq!(std::fs::read_to_string(p.join("Packages/manifest.json")).unwrap(), manifest);
    // no temp files left behind
    let left: Vec<_> = std::fs::read_dir(p.join("Packages")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(left, ["manifest.json"], "stray files: {left:?}");
}

#[test]
fn concurrent_applies_on_one_project_do_not_corrupt_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("C");
    make_project(&p, "{\n  \"dependencies\": {}\n}\n");
    let h = pkgmgr::load(&p).unwrap().manifest_hash;
    let mut ok = 0;
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..8)
            .map(|i| {
                let (p, h) = (p.clone(), h.clone());
                sc.spawn(move || pkgmgr::apply(&p, &[Op::Set { name: format!("com.example.p{i}"), version: "1.0.0".into() }], &h).is_ok())
            })
            .collect();
        for t in hs {
            if t.join().unwrap() {
                ok += 1;
            }
        }
    });
    // all racers used the same expected hash: at most one may win, the manifest must still parse
    assert!(ok >= 1, "someone should win");
    assert!(ok <= 1, "stale-hash applies must be rejected, but {ok} succeeded (lost update)");
    assert!(pkgmgr::load(&p).is_ok());
}

fn deny_write(dir: &Path, on: bool) {
    let user = std::env::var("USERNAME").unwrap();
    let args: Vec<String> = if on { vec![dir.to_string_lossy().into(), "/deny".into(), format!("{user}:(WD,AD,DC)")] } else { vec![dir.to_string_lossy().into(), "/remove:d".into(), user] };
    let out = std::process::Command::new("icacls").args(&args).output().unwrap();
    assert!(out.status.success(), "icacls: {}", String::from_utf8_lossy(&out.stdout));
}

/// Write failure (folder not writable): apply must fail, leave manifest bytes unchanged and leave no temp files.
#[cfg(windows)]
#[test]
fn write_failure_in_packages_folder_fails_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Ro");
    let manifest = "{\n  \"dependencies\": {}\n}\n";
    make_project(&p, manifest);
    let h = pkgmgr::load(&p).unwrap().manifest_hash;
    let packages = p.join("Packages");
    deny_write(&packages, true);
    let r = pkgmgr::apply(&p, &[Op::Set { name: "com.example.a".into(), version: "1.0.0".into() }], &h);
    deny_write(&packages, false);
    assert!(r.is_err(), "apply must report the failure");
    assert_eq!(std::fs::read_to_string(packages.join("manifest.json")).unwrap(), manifest);
    let names: Vec<_> = std::fs::read_dir(&packages).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(names, ["manifest.json"], "stray files {names:?}");
    // and it works again once the folder is writable
    assert!(pkgmgr::apply(&p, &[Op::Set { name: "com.example.a".into(), version: "1.0.0".into() }], &h).is_ok());
}

/// A read-only manifest.json (e.g. checked out read-only) must also fail without corrupting anything.
#[cfg(windows)]
#[test]
fn read_only_manifest_fails_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Ro2");
    let manifest = "{\n  \"dependencies\": {}\n}\n";
    make_project(&p, manifest);
    let h = pkgmgr::load(&p).unwrap().manifest_hash;
    let f = p.join("Packages/manifest.json");
    let mut perm = std::fs::metadata(&f).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&f, perm.clone()).unwrap();
    let r = pkgmgr::apply(&p, &[Op::Set { name: "com.example.a".into(), version: "1.0.0".into() }], &h);
    println!("read-only manifest -> {:?}", r.as_ref().map(|_| ()));
    #[allow(clippy::permissions_set_readonly_false)] // Windows-only test: clearing the read-only attribute
    perm.set_readonly(false);
    std::fs::set_permissions(&f, perm).unwrap();
    let after = std::fs::read_to_string(&f).unwrap();
    // either refused (manifest untouched) or replaced atomically with valid JSON; never half-written
    assert!(serde_json::from_str::<serde_json::Value>(&after).is_ok());
    if r.is_err() {
        assert_eq!(after, manifest);
    }
}

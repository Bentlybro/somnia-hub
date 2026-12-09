//! App-wide registries and pins: validation, persistence across a "restart", and independence from projects.
use somnia_hub::service::{self, AppState};
use somnia_hub::settings::{AppPaths, RegistryEntry, Settings};
use somnia_hub::tasks::TaskHub;
use somnia_hub::{db, error::AppError};
use std::sync::{Arc, Mutex};

fn state(dir: &std::path::Path, rt: &tokio::runtime::Runtime) -> Arc<AppState> {
    let paths = AppPaths::under(&dir.join("data"));
    paths.ensure().unwrap();
    let settings = Settings::load(&paths.data.join("settings.json"));
    Arc::new(AppState { settings: Mutex::new(settings), db: Mutex::new(db::Db::open(&paths.data.join("t.db")).unwrap()), paths, tasks: TaskHub::default(), last_sdk_remote: Mutex::new(None), rt: rt.handle().clone() })
}

fn entry(name: &str, url: &str, scopes: &[&str]) -> RegistryEntry {
    RegistryEntry { name: name.into(), url: url.into(), scopes: scopes.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

#[test]
fn registries_validate_persist_and_never_touch_projects() {
    let dir = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // a project with its own manifest that must stay byte-identical
    let proj = dir.path().join("P");
    for d in ["Assets", "ProjectSettings", "Packages"] {
        std::fs::create_dir_all(proj.join(d)).unwrap();
    }
    std::fs::write(proj.join("ProjectSettings/ProjectVersion.txt"), "m_EditorVersion: 6000.3.28f1\n").unwrap();
    let manifest = "{\n  \"dependencies\": {}\n}\n";
    std::fs::write(proj.join("Packages/manifest.json"), manifest).unwrap();

    let st = state(dir.path(), &rt);
    service::add_project(&st, proj.to_string_lossy().into()).unwrap();
    // OpenUPM is there from the start; saving the same URL again is a duplicate, removing it sticks
    let first = service::registries_list(&st);
    assert_eq!((first.len(), first[0].name.as_str(), first[0].scopes.as_slice()), (1, "OpenUPM", ["com.openupm".to_string()].as_slice()));
    assert!(matches!(service::registry_save(&st, entry("OpenUPM", "https://package.openupm.com", &["com.openupm"]), None), Err(AppError::Conflict(_))));
    service::registry_remove(&st, "https://package.openupm.com").unwrap();
    assert!(service::registries_list(&state(dir.path(), &rt)).is_empty(), "a removed default must not come back after a restart");
    service::registry_save(&st, entry("OpenUPM", "https://package.openupm.com", &["com.openupm"]), None).unwrap();
    // invalid input is rejected and nothing is stored
    assert!(service::registry_save(&st, entry("x", "http://insecure.example", &["com.a"]), None).is_err());
    assert!(service::registry_save(&st, entry("x", "https://ok.example", &[]), None).is_err());
    assert!(service::registry_save(&st, entry("", "https://ok.example", &["com.a"]), None).is_err());
    // duplicate URL (trailing slash / case ignored)
    let dup = service::registry_save(&st, entry("Again", "https://Package.OpenUPM.com/", &["com.b"]), None);
    assert!(matches!(dup, Err(AppError::Conflict(_))));
    // edit in place, then disable
    service::registry_save(&st, entry("OpenUPM2", "https://package.openupm.com", &["com.openupm", "jp.x"]), Some("https://package.openupm.com".into())).unwrap();
    let mut e = service::registries_list(&st)[0].clone();
    e.enabled = false;
    service::registry_save(&st, e, Some("https://package.openupm.com".into())).unwrap();
    service::pk_set_pin(&st, "pid-1", "com.unity.ugui", true).unwrap();

    // "restart": a fresh AppState on the same data dir sees everything
    let st2 = state(dir.path(), &rt);
    let list = service::registries_list(&st2);
    assert_eq!((list.len(), list[0].name.as_str(), list[0].enabled, list[0].scopes.len()), (1, "OpenUPM2", false, 2));
    assert_eq!(service::pk_pins(&st2, "pid-1"), ["com.unity.ugui"]);
    service::pk_set_pin(&st2, "pid-1", "com.unity.ugui", false).unwrap();
    assert!(service::pk_pins(&st2, "pid-1").is_empty());

    // registering / editing / removing app registries never writes any project manifest
    assert_eq!(std::fs::read_to_string(proj.join("Packages/manifest.json")).unwrap(), manifest);
    service::registry_remove(&st2, "https://package.openupm.com").unwrap();
    assert!(service::registries_list(&st2).is_empty());
    assert!(matches!(service::registry_remove(&st2, "https://nope.example"), Err(AppError::NotFound(_))));
    assert_eq!(std::fs::read_to_string(proj.join("Packages/manifest.json")).unwrap(), manifest);
}

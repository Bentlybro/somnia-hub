//! REAL Unity + REAL registry test of the package manager core (ignored by default).
//! Run: SOMNIA_UNITY_EDITOR=<Unity.exe> SOMNIA_PKG_DIR=<empty work dir> cargo test --test real_pkg -- --ignored --nocapture
use somnia_hub::pkgmgr::{self, Op, State};
use somnia_hub::upm;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

fn env(k: &str) -> PathBuf {
    PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")))
}

fn make_project(dir: &Path, unity: &str) {
    std::fs::create_dir_all(dir.join("Packages")).unwrap();
    std::fs::create_dir_all(dir.join("Assets")).unwrap();
    std::fs::create_dir_all(dir.join("ProjectSettings")).unwrap();
    std::fs::write(dir.join("Packages/manifest.json"), "{\n  \"dependencies\": {\n    \"com.unity.ugui\": \"2.0.0\"\n  }\n}\n").unwrap();
    std::fs::write(dir.join("ProjectSettings/ProjectVersion.txt"), format!("m_EditorVersion: {unity}\n")).unwrap();
}

async fn resolve(editor: &Path, p: &Path, tag: &str) -> pkgmgr::ResolveReport {
    let log = p.parent().unwrap().join(format!("{tag}.log"));
    let t = std::time::Instant::now();
    let rep = pkgmgr::resolve_with_unity(editor, p, &log, CancellationToken::new(), Duration::from_secs(900), |s| println!("  stage {s:?}")).await.unwrap();
    println!("  [{tag}] unity exit={:?} timed_out={} errors={:?} in {:?}", rep.exit_code, rep.timed_out, rep.errors, t.elapsed());
    rep
}

async fn versions(name: &str) -> Vec<String> {
    let c = reqwest::Client::new();
    upm::lookup(&c, upm::UNITY_REGISTRY, name, None).await.unwrap().versions.into_iter().filter(|v| !pkgmgr::is_prerelease(v)).collect()
}

#[tokio::test]
#[ignore]
async fn real_install_update_downgrade_remove_and_rollback() {
    let editor = env("SOMNIA_UNITY_EDITOR");
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("MinA");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, std::env::var("SOMNIA_UNITY_VERSION").as_deref().unwrap_or("6000.3.28f1"));
    let vs = versions("com.unity.timeline").await;
    let (new, old) = (vs[0].clone(), vs[1].clone());
    println!("timeline versions: new={new} old={old}");

    // 0. fresh project: no lock -> everything pending
    let pk = pkgmgr::load(&p).unwrap();
    assert!(!pk.lock_present && pk.rows.iter().all(|r| r.state == State::Pending));

    // 1. install OLD: manifest edit alone must NOT count as installed
    let ops = [Op::Set { name: "com.unity.timeline".into(), version: old.clone() }];
    let cp = pkgmgr::apply(&p, &ops, &pk.manifest_hash).unwrap();
    assert_eq!(pkgmgr::unresolved_after(&p, &ops).unwrap(), ["com.unity.timeline"], "manifest-only edit must be reported as unresolved");
    let rep = resolve(&editor, &p, "install").await;
    assert_eq!(rep.exit_code, Some(0), "{:?}", rep.errors);
    assert!(pkgmgr::unresolved_after(&p, &ops).unwrap().is_empty(), "lock must now contain timeline");
    let pk = pkgmgr::load(&p).unwrap();
    let r = pk.rows.iter().find(|r| r.name == "com.unity.timeline").unwrap();
    assert_eq!((r.state, r.resolved.as_deref()), (State::Resolved, Some(old.as_str())));
    assert!(p.join("Library/PackageCache").read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("com.unity.timeline@")));
    let _ = cp;

    // 2. update to NEW
    let ops = [Op::Set { name: "com.unity.timeline".into(), version: new.clone() }];
    pkgmgr::apply(&p, &ops, &pk.manifest_hash).unwrap();
    assert_eq!(resolve(&editor, &p, "update").await.exit_code, Some(0));
    let pk = pkgmgr::load(&p).unwrap();
    assert_eq!(pk.rows.iter().find(|r| r.name == "com.unity.timeline").unwrap().resolved.as_deref(), Some(new.as_str()));

    // 3. downgrade back
    let ops = [Op::Set { name: "com.unity.timeline".into(), version: old.clone() }];
    pkgmgr::apply(&p, &ops, &pk.manifest_hash).unwrap();
    assert_eq!(resolve(&editor, &p, "downgrade").await.exit_code, Some(0));
    let pk = pkgmgr::load(&p).unwrap();
    assert_eq!(pk.rows.iter().find(|r| r.name == "com.unity.timeline").unwrap().resolved.as_deref(), Some(old.as_str()));

    // 4. invalid package: Unity cannot resolve -> detect it and roll back
    let before = pkgmgr::checkpoint(&p).unwrap();
    let bad = [Op::Set { name: "com.does.not.exist.zzz".into(), version: "1.0.0".into() }];
    let cp = pkgmgr::apply(&p, &bad, &pk.manifest_hash).unwrap();
    let rep = resolve(&editor, &p, "bad").await;
    let left = pkgmgr::unresolved_after(&p, &bad).unwrap();
    println!("  bad package: unresolved={left:?} errors={:?}", rep.errors);
    assert_eq!(left, ["com.does.not.exist.zzz"], "a package Unity could not resolve must not look installed");
    pkgmgr::rollback(&p, &cp).unwrap();
    let after = pkgmgr::checkpoint(&p).unwrap();
    assert_eq!(after.manifest, before.manifest);
    assert_eq!(after.lock, before.lock);

    // 5. uninstall
    let pk = pkgmgr::load(&p).unwrap();
    let ops = [Op::Remove { name: "com.unity.timeline".into() }];
    pkgmgr::apply(&p, &ops, &pk.manifest_hash).unwrap();
    assert_eq!(resolve(&editor, &p, "remove").await.exit_code, Some(0));
    let pk = pkgmgr::load(&p).unwrap();
    assert!(pk.rows.iter().all(|r| r.name != "com.unity.timeline"), "removed package must leave the lock");
    assert!(pk.rows.iter().find(|r| r.name == "com.unity.ugui").is_some_and(|r| r.state == State::Resolved));
}

// ------------------------------------------------------------------------------------------------
// Through the app's service layer (the same calls the UI makes), with the real Unity editor.

use somnia_hub::service::{self, AppState};
use somnia_hub::tasks::{TaskHub, TaskState};
use somnia_hub::{db, settings};
use std::sync::{Arc, Mutex};

fn app_state(dir: &Path, rt: &tokio::runtime::Runtime) -> Arc<AppState> {
    let paths = settings::AppPaths::under(&dir.join("appdata"));
    paths.ensure().unwrap();
    let s = settings::Settings { language: "en".into(), unity_cli_path: None, ..Default::default() };
    Arc::new(AppState { settings: Mutex::new(s), db: Mutex::new(db::Db::open(&paths.data.join("t.db")).unwrap()), paths, tasks: TaskHub::default(), last_sdk_remote: Mutex::new(None), rt: rt.handle().clone() })
}

async fn wait_task(st: &Arc<AppState>, id: &str) -> (TaskState, Option<String>) {
    for _ in 0..2400 {
        if let Some(t) = st.tasks.snapshot().into_iter().find(|t| t.id == id)
            && t.state != TaskState::Running
        {
            return (t.state, t.error.map(|e| e.message));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("task did not finish");
}

#[test]
#[ignore]
fn real_service_flow_apply_rollback_conflict_independence_and_open_guard() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let (pb, pc) = (work.join("SvcB"), work.join("SvcC"));
    for p in [&pb, &pc] {
        let _ = std::fs::remove_dir_all(p);
        make_project(p, std::env::var("SOMNIA_UNITY_VERSION").as_deref().unwrap_or("6000.3.28f1"));
    }
    let st = app_state(&work, &rt);
    let (rb, rc) = (service::add_project(&st, pb.to_string_lossy().into()).unwrap(), service::add_project(&st, pc.to_string_lossy().into()).unwrap());
    let c_before = std::fs::read(pc.join("Packages/manifest.json")).unwrap();
    let vs = rt.block_on(versions("com.unity.timeline"));
    let (new, old) = (vs[0].clone(), vs[1].clone());

    rt.block_on(async {
        // 1. install through the service: task runs Unity batch mode and verifies via the lock
        let h = service::pk_load(&st, rb.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, rb.id.clone(), vec![Op::Set { name: "com.unity.timeline".into(), version: old.clone() }], h, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        assert_eq!((state, err), (TaskState::Done, None));
        let pk = service::pk_load(&st, rb.id.clone()).unwrap();
        let r = pk.rows.iter().find(|r| r.name == "com.unity.timeline").unwrap();
        assert_eq!((r.state, r.resolved.as_deref()), (State::Resolved, Some(old.as_str())));
        println!("service install OK ({old})");

        // 2. stale hash (someone edited manifest.json after the UI loaded it) -> nothing written
        let stale = pk.manifest_hash.clone();
        std::fs::write(pb.join("Packages/manifest.json"), std::fs::read_to_string(pb.join("Packages/manifest.json")).unwrap().replace("\n}", "\n}\n")).unwrap();
        let id = service::pk_apply(&st, rb.id.clone(), vec![Op::Set { name: "com.unity.timeline".into(), version: new.clone() }], stale, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        assert_eq!(state, TaskState::Failed);
        assert!(err.unwrap().contains("manifest_changed"));

        // 3. impossible package: Unity cannot resolve -> whole change rolled back (manifest AND lock)
        let before = pkgmgr::checkpoint(&pb).unwrap();
        let h = service::pk_load(&st, rb.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, rb.id.clone(), vec![Op::Set { name: "com.does.not.exist.zzz".into(), version: "1.0.0".into() }, Op::Set { name: "com.unity.timeline".into(), version: new.clone() }], h, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        println!("bad apply -> {state:?} {err:?}");
        assert_eq!(state, TaskState::Failed);
        assert!(err.unwrap().contains("resolve_failed"));
        let after = pkgmgr::checkpoint(&pb).unwrap();
        assert_eq!(after.manifest, before.manifest, "manifest rolled back");
        assert_eq!(after.lock, before.lock, "lock rolled back");

        // 4. update then 'bulk' (two ops at once)
        let h = service::pk_load(&st, rb.id.clone()).unwrap().manifest_hash;
        let ops = vec![Op::Set { name: "com.unity.timeline".into(), version: new.clone() }, Op::Set { name: "com.unity.editorcoroutines".into(), version: "1.0.0".into() }];
        let id = service::pk_apply(&st, rb.id.clone(), ops, h, true).await.unwrap();
        assert_eq!(wait_task(&st, &id).await.0, TaskState::Done);
        let pk = service::pk_load(&st, rb.id.clone()).unwrap();
        assert!(pk.rows.iter().filter(|r| r.state == State::Resolved && (r.name == "com.unity.timeline" || r.name == "com.unity.editorcoroutines")).count() == 2);

        // 5. reinstall (remove -> resolve -> add -> resolve)
        let id = service::pk_reinstall(&st, rb.id.clone(), "com.unity.timeline".into()).await.unwrap();
        assert_eq!(wait_task(&st, &id).await.0, TaskState::Done, "reinstall");
        let pk = service::pk_load(&st, rb.id.clone()).unwrap();
        assert_eq!(pk.rows.iter().find(|r| r.name == "com.unity.timeline").unwrap().resolved.as_deref(), Some(new.as_str()));

        // 6. project C was never touched by any of this
        assert_eq!(std::fs::read(pc.join("Packages/manifest.json")).unwrap(), c_before, "independent project unchanged");
        assert!(!pc.join("Packages/packages-lock.json").exists());
        let _ = rc;
    });
}

#[test]
#[ignore]
fn real_operations_are_refused_while_unity_has_the_project_open() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let editor = env("SOMNIA_UNITY_EDITOR");
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcOpen");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, std::env::var("SOMNIA_UNITY_VERSION").as_deref().unwrap_or("6000.3.28f1"));
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    // headless but *running* editor holding the project (no -quit)
    let mut child = std::process::Command::new(&editor).args(["-batchmode", "-nographics", "-projectPath"]).arg(&p).arg("-logFile").arg(work.join("open.log")).spawn().unwrap();
    let pnorm = somnia_hub::unity::norm_path(&p.to_string_lossy());
    let mut seen = false;
    for _ in 0..120 {
        if somnia_hub::unity::running_project_paths().contains(&pnorm) {
            seen = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
    let before = std::fs::read(p.join("Packages/manifest.json")).unwrap();
    let res = rt.block_on(service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: "com.unity.timeline".into(), version: "1.8.12".into() }], h, true));
    let _ = std::process::Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).output();
    let _ = child.wait();
    assert!(seen, "running Unity was detected");
    assert!(matches!(res, Err(somnia_hub::error::AppError::Conflict(ref m)) if m == "project_open"), "{res:?}");
    assert_eq!(std::fs::read(p.join("Packages/manifest.json")).unwrap(), before, "manifest untouched while Unity is open");
}

#[test]
#[ignore]
fn real_unreachable_registry_fails_safely_and_rolls_back() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcNet");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, std::env::var("SOMNIA_UNITY_VERSION").as_deref().unwrap_or("6000.3.28f1"));
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    rt.block_on(async {
        // baseline resolved by Unity, so there is a lock to compare against
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: "com.unity.timeline".into(), version: "1.8.12".into() }], h, true).await.unwrap();
        assert_eq!(wait_task(&st, &id).await.0, TaskState::Done);
        let before = pkgmgr::checkpoint(&p).unwrap();
        // a registry nobody answers on (connection refused: simulates being offline)
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let ops = vec![Op::Registry(upm::Scoped { name: "Dead".into(), url: "https://127.0.0.1:9".into(), scopes: vec!["com.dead".into()] }), Op::Set { name: "com.dead.pkg".into(), version: "1.0.0".into() }];
        let t = std::time::Instant::now();
        let id = service::pk_apply(&st, r.id.clone(), ops, h, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        println!("unreachable registry -> {state:?} after {:?}: {err:?}", t.elapsed());
        assert_eq!(state, TaskState::Failed);
        let after = pkgmgr::checkpoint(&p).unwrap();
        assert_eq!(after.manifest, before.manifest, "manifest restored after failed resolve");
        assert_eq!(after.lock, before.lock, "lock restored");
    });
}

fn tree_hash(root: &Path) -> std::collections::BTreeMap<String, String> {
    use sha2::{Digest, Sha256};
    let mut m = std::collections::BTreeMap::new();
    for e in walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let rel = e.path().strip_prefix(root).unwrap().to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
        m.insert(rel, hex::encode(Sha256::digest(std::fs::read(e.path()).unwrap())));
    }
    m
}

/// The full Somnium SDK project (copy of the app-created TestRestored): a package update through the app
/// must change only manifest/lock, never assets, GUIDs (.meta) or ProjectVersion.
#[test]
#[ignore]
fn real_sdk_project_package_update_touches_only_package_files() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let src = env("SOMNIA_SDK_PROJECT");
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SdkCopy");
    let _ = std::fs::remove_dir_all(&p);
    for e in walkdir::WalkDir::new(&src).into_iter().flatten() {
        let rel = e.path().strip_prefix(&src).unwrap();
        if rel.starts_with("Library") || rel.starts_with("Temp") || rel.starts_with("Logs") {
            continue;
        }
        let to = p.join(rel);
        if e.file_type().is_dir() {
            std::fs::create_dir_all(&to).unwrap();
        } else {
            std::fs::copy(e.path(), &to).unwrap();
        }
    }
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    let before_assets = tree_hash(&p.join("Assets"));
    let before_ps = tree_hash(&p.join("ProjectSettings"));
    let pk = service::pk_load(&st, r.id.clone()).unwrap();
    let cur = pk.rows.iter().find(|r| r.name == "com.unity.ide.rider").unwrap().requested.clone().unwrap();
    let newer = rt.block_on(async {
        let vs = versions("com.unity.ide.rider").await;
        pkgmgr::newer(&cur, &vs, false).expect("a newer rider exists")
    });
    println!("SDK project: rider {cur} -> {newer}; editor requested by project: {:?}", service::pk_project_unity(&st, &r.id));
    rt.block_on(async {
        let id = service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: "com.unity.ide.rider".into(), version: newer.clone() }], pk.manifest_hash.clone(), true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        assert_eq!((state, err), (TaskState::Done, None));
    });
    let pk2 = service::pk_load(&st, r.id.clone()).unwrap();
    let rr = pk2.rows.iter().find(|r| r.name == "com.unity.ide.rider").unwrap();
    assert_eq!((rr.state, rr.resolved.as_deref()), (State::Resolved, Some(newer.as_str())));
    // every other SDK dependency is unchanged and resolved
    assert_eq!(pk2.rows.iter().filter(|r| r.direct && r.state == State::Pending).count(), 0);
    let after_assets = tree_hash(&p.join("Assets"));
    let changed: Vec<_> = before_assets.iter().filter(|(k, v)| after_assets.get(*k) != Some(v)).map(|(k, _)| k.clone()).collect();
    let added: Vec<_> = after_assets.keys().filter(|k| !before_assets.contains_key(*k)).cloned().collect();
    println!("Assets: {} files, changed={changed:?} added={}", before_assets.len(), added.len());
    assert!(changed.is_empty(), "existing assets / .meta GUIDs must be unchanged: {changed:?}");
    let after_ps = tree_hash(&p.join("ProjectSettings"));
    let ps_changed: Vec<_> = before_ps.iter().filter(|(k, v)| after_ps.get(*k) != Some(v)).map(|(k, _)| k.clone()).collect();
    println!("ProjectSettings changed by Unity itself: {ps_changed:?}");
    assert!(!ps_changed.contains(&"ProjectVersion.txt".to_string()));
}

#[test]
#[ignore]
fn real_git_tgz_and_local_sources_install_through_unity() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcSrc");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, std::env::var("SOMNIA_UNITY_VERSION").as_deref().unwrap_or("6000.3.28f1"));
    // local folder package + a .tgz of another one
    let lp = work.join("srcpkgs/local");
    std::fs::create_dir_all(&lp).unwrap();
    std::fs::write(lp.join("package.json"), r#"{"name":"com.test.localpkg","version":"0.1.0","displayName":"Local"}"#).unwrap();
    let tgz = work.join("srcpkgs/tarpkg.tgz");
    let enc = flate2::write::GzEncoder::new(std::fs::File::create(&tgz).unwrap(), flate2::Compression::default());
    let mut b = tar::Builder::new(enc);
    let data = br#"{"name":"com.test.tarpkg","version":"0.2.0","displayName":"Tar"}"#;
    let mut h = tar::Header::new_gnu();
    h.set_size(data.len() as u64);
    h.set_mode(0o644);
    h.set_cksum();
    b.append_data(&mut h, "package/package.json", &data[..]).unwrap();
    b.into_inner().unwrap().finish().unwrap();

    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    rt.block_on(async {
        for (input, local, name) in [
            (lp.to_string_lossy().to_string(), true, "com.test.localpkg"),
            (tgz.to_string_lossy().to_string(), true, "com.test.tarpkg"),
            ("https://github.com/mob-sakai/ParticleEffectForUGUI.git#4.15.1".to_string(), false, "com.coffee.ui-particle"),
            ("https://github.com/Cysharp/UniTask.git?path=src/UniTask/Assets/Plugins/UniTask#2.5.10".to_string(), false, "com.cysharp.unitask"),
        ] {
            let c = service::pk_inspect_source(input, local, None).await.unwrap();
            assert_eq!(c.manifest.name, name);
            let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
            let id = service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: name.into(), version: c.spec.clone() }], h, true).await.unwrap();
            let (state, err) = wait_task(&st, &id).await;
            println!("{name}: {state:?} {err:?}  spec={}", c.spec);
            assert_eq!((state, err), (TaskState::Done, None), "{name}");
            let row = service::pk_load(&st, r.id.clone()).unwrap().rows.into_iter().find(|x| x.name == name).unwrap();
            println!("   lock source={} resolved={:?} state={:?}", row.source, row.resolved, row.state);
            assert_eq!(row.state, State::Resolved);
        }
    });
}

#[test]
#[ignore]
fn real_liltoon_from_openupm() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcLil");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, "6000.3.28f1");
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    rt.block_on(async {
        let reg = "https://package.openupm.com";
        let c = reqwest::Client::new();
        let d = upm::lookup_detail(&c, reg, "jp.lilxyzw.liltoon", None).await.unwrap();
        let info = d.info.unwrap();
        println!("lilToon latest={:?} versions={} unity={:?} author={:?} repo={:?}", info.latest, info.versions.len(), d.versions.first().and_then(|v| v.unity.clone()), d.author, d.repository);
        let ver = info.latest.clone().unwrap();
        // the project already lists OpenUPM, for a different scope (the case that used to report "no such version")
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        pkgmgr::apply(&p, &[Op::Registry(upm::Scoped { name: "OpenUPM".into(), url: reg.into(), scopes: vec!["com.openupm".into()] })], &h).unwrap();
        let scoped = service::pk_load(&st, r.id.clone()).unwrap().scoped;
        let add = pkgmgr::registry_op(reg, "jp.lilxyzw.liltoon", &scoped, None).expect("the scope is missing");
        let (_, plan) = service::pk_plan(&st, r.id.clone(), vec![
            (Op::Registry(add), None),
            (Op::Set { name: "jp.lilxyzw.liltoon".into(), version: ver.clone() }, None),
        ]).await.unwrap();
        for ch in &plan.changes { println!("plan: {:?} {} {:?}->{:?} notes={:?}", ch.kind, ch.name, ch.from, ch.to, ch.notes.iter().map(|n| n.code).collect::<Vec<_>>()); }
        assert!(!plan.blocked());
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, r.id.clone(), plan.ops.clone(), h, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        println!("apply: {state:?} {err:?}");
        assert_eq!((state, err), (TaskState::Done, None));
        let row = service::pk_load(&st, r.id.clone()).unwrap().rows.into_iter().find(|x| x.name == "jp.lilxyzw.liltoon").unwrap();
        println!("lock: source={} resolved={:?} state={:?}", row.source, row.resolved, row.state);
        assert_eq!((row.state, row.resolved.as_deref()), (State::Resolved, Some(ver.as_str())));
    });
    println!("{}", std::fs::read_to_string(p.join("Packages/manifest.json")).unwrap());
}

/// Poiyomi names ThryEditor only in `vpmDependencies`; without it Unity cannot compile the shader's editor scripts.
#[test]
#[ignore]
fn real_poiyomi_brings_its_editor_package() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcPoi");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, "6000.3.28f1");
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    rt.block_on(async {
        let reg = "https://package.openupm.com";
        let add = pkgmgr::registry_op(reg, "com.poiyomi.toon", &[], None).unwrap();
        let (pk, plan) = service::pk_plan(&st, r.id.clone(), vec![
            (Op::Registry(add), None),
            (Op::Set { name: "com.poiyomi.toon".into(), version: "10.0.32".into() }, None),
        ]).await.unwrap();
        for ch in &plan.changes { println!("plan: {:?} {} {:?}->{:?} notes={:?}", ch.kind, ch.name, ch.from, ch.to, ch.notes.iter().map(|n| n.code).collect::<Vec<_>>()); }
        assert!(plan.ops.iter().any(|o| matches!(o, Op::Set { name, .. } if name == "com.poiyomi.thryeditor")));
        let id = service::pk_apply(&st, r.id.clone(), plan.ops.clone(), pk.manifest_hash, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        println!("apply: {state:?} {err:?}");
        assert_eq!((state, err), (TaskState::Done, None));
        for name in ["com.poiyomi.toon", "com.poiyomi.thryeditor"] {
            let row = service::pk_load(&st, r.id.clone()).unwrap().rows.into_iter().find(|x| x.name == name).unwrap();
            assert_eq!(row.state, State::Resolved, "{name}");
        }
    });
    println!("{}", std::fs::read_to_string(p.join("Packages/manifest.json")).unwrap());
}

fn local_pkg(root: &Path, name: &str, deps: &[(&str, &str)], unity: Option<&str>) -> String {
    let d = root.join(name);
    std::fs::create_dir_all(&d).unwrap();
    let deps: Vec<String> = deps.iter().map(|(n, v)| format!("\"{n}\": \"{v}\"")).collect();
    let u = unity.map(|u| format!(",\n  \"unity\": \"{u}\"")).unwrap_or_default();
    std::fs::write(d.join("package.json"), format!("{{\n  \"name\": \"{name}\",\n  \"version\": \"1.0.0\",\n  \"displayName\": \"{name}\",\n  \"dependencies\": {{ {} }}{u}\n}}\n", deps.join(", "))).unwrap();
    format!("file:{}", d.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"))
}

/// Missing dependency, dependency cycle and a too-new `unity` requirement, judged by real Unity.
/// Invariant under test: the tool never reports success unless the lock shows the package Resolved, and a failure restores manifest+lock.
#[test]
#[ignore]
fn real_dependency_edge_cases_never_report_false_success() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcDeps");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, std::env::var("SOMNIA_UNITY_VERSION").as_deref().unwrap_or("6000.3.28f1"));
    let src = work.join("SvcDeps-src");
    let _ = std::fs::remove_dir_all(&src);
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    let cases: Vec<(&str, Vec<(&str, String)>)> = vec![
        ("missing-dep", vec![("com.test.needs-missing", local_pkg(&src, "com.test.needs-missing", &[("com.test.does-not-exist", "1.0.0")], None))]),
        ("cycle", vec![("com.test.cyc-a", local_pkg(&src, "com.test.cyc-a", &[("com.test.cyc-b", "1.0.0")], None)), ("com.test.cyc-b", local_pkg(&src, "com.test.cyc-b", &[("com.test.cyc-a", "1.0.0")], None))]),
        ("too-new-unity", vec![("com.test.too-new", local_pkg(&src, "com.test.too-new", &[], Some("9999.1")))]),
    ];
    rt.block_on(async {
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: "com.unity.timeline".into(), version: "1.8.12".into() }], h, true).await.unwrap();
        assert_eq!(wait_task(&st, &id).await.0, TaskState::Done);
        for (label, pkgs) in cases {
            let before = pkgmgr::checkpoint(&p).unwrap();
            let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
            let ops: Vec<Op> = pkgs.iter().map(|(n, v)| Op::Set { name: n.to_string(), version: v.clone() }).collect();
            let id = service::pk_apply(&st, r.id.clone(), ops, h, true).await.unwrap();
            let (state, err) = wait_task(&st, &id).await;
            println!("[{label}] -> {state:?} {err:?}");
            if state == TaskState::Done {
                let pk = service::pk_load(&st, r.id.clone()).unwrap();
                for (n, _) in &pkgs {
                    let row = pk.rows.iter().find(|x| x.name == *n).expect("row");
                    assert_eq!(row.state, State::Resolved, "[{label}] reported Done but {n} is {:?}", row.state);
                }
                println!("[{label}] Unity accepted it and the lock agrees");
            } else {
                let after = pkgmgr::checkpoint(&p).unwrap();
                assert_eq!(after.manifest, before.manifest, "[{label}] manifest restored");
                assert_eq!(after.lock, before.lock, "[{label}] lock restored");
            }
            // return to baseline for the next case
            let pk = service::pk_load(&st, r.id.clone()).unwrap();
            if pkgs.iter().any(|(n, _)| pk.rows.iter().any(|x| x.name == *n)) {
                let ops: Vec<Op> = pkgs.iter().map(|(n, _)| Op::Remove { name: n.to_string() }).collect();
                let id = service::pk_apply(&st, r.id.clone(), ops, pk.manifest_hash, true).await.unwrap();
                assert_eq!(wait_task(&st, &id).await.0, TaskState::Done);
            }
        }
    });
}

/// Private GitHub repo (owner's own throwaway repo `somnia-hub-upm-test`) as a Git-URL package.
/// Credentials are whatever git on this machine already has; the app never sees or stores them.
#[test]
#[ignore]
fn real_private_github_repo_as_git_package() {
    // SAFETY: set before any thread is spawned by this test
    unsafe {
        std::env::set_var("GIT_TERMINAL_PROMPT", "0"); // never hang on a credential prompt
        std::env::set_var("GCM_INTERACTIVE", "never");
    }
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcPriv");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, std::env::var("SOMNIA_UNITY_VERSION").as_deref().unwrap_or("6000.3.28f1"));
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    let url = std::env::var("SOMNIA_PRIVATE_GIT").unwrap_or_else(|_| "https://github.com/Yumiiiiiiiiii/somnia-hub-upm-test.git#v1.0.0".into());
    rt.block_on(async {
        // the app cannot read a private repo anonymously: it must say so, not claim "not a UPM package" silently
        let e = service::pk_inspect_source(url.clone(), false, None).await;
        println!("anonymous inspect of private repo -> {:?}", e.as_ref().map(|c| c.manifest.name.clone()).map_err(|e| e.to_string()));
        assert!(matches!(&e, Err(somnia_hub::error::AppError::Other(m)) if m == "git_private_or_missing"), "must ask for the name with a private-repo hint, got {e:?}");
        // user supplies the name (as the UI offers for unverifiable hosts); Unity/git then use the machine's own git credentials
        let spec = pkgmgr::parse_git(&url).unwrap().to_manifest();
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: "com.somniahub.authtest".into(), version: spec }], h, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        println!("private git install -> {state:?} {err:?}");
        let before = pkgmgr::checkpoint(&p).unwrap();
        if state == TaskState::Done {
            let row = service::pk_load(&st, r.id.clone()).unwrap().rows.into_iter().find(|x| x.name == "com.somniahub.authtest").unwrap();
            println!("lock source={} resolved={:?} state={:?}", row.source, row.resolved, row.state);
            assert_eq!(row.state, State::Resolved);
        } else {
            // failure must have restored the project
            assert!(!String::from_utf8_lossy(&before.manifest).contains("authtest"), "manifest not rolled back");
        }
    });
}

/// A package made for a newer Unity than the project's: it must stay installed, with a warning, even though
/// the project then fails to compile; compile errors with a matching version still roll back.
#[test]
#[ignore]
fn real_newer_unity_package_installs_with_a_warning() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("Old");
    let _ = std::fs::remove_dir_all(&p);
    make_project(&p, &std::env::var("SOMNIA_UNITY_VERSION").unwrap());
    // a package whose script cannot compile and which claims no newer Unity
    let broken = work.join("broken-pkg");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("package.json"), r#"{"name":"com.somnia.broken","version":"1.0.0","unity":"2019.4"}"#).unwrap();
    std::fs::write(broken.join("Broken.cs"), "class Broken { NoSuchType x; }\n").unwrap();
    std::fs::write(broken.join("Broken.asmdef"), r#"{"name":"Somnia.Broken"}"#).unwrap();
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    rt.block_on(async {
        // declares unity 6000.0.16f1
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: "com.unity.behavior".into(), version: "1.0.7".into() }], h, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        let warning = st.tasks.snapshot().into_iter().find(|t| t.id == id).and_then(|t| t.warning);
        println!("newer package -> {state:?} {err:?} warning={warning:?}");
        assert_eq!(state, TaskState::Done);
        assert_eq!(warning.map(|w| w.0), Some("unity_mismatch_errors"));
        let row = pkgmgr::load(&p).unwrap().rows.into_iter().find(|r| r.name == "com.unity.behavior").unwrap();
        assert_eq!(row.resolved.as_deref(), Some("1.0.7"));

        // take it out again so the project compiles, then add the broken matching-version package
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let id = service::pk_apply(&st, r.id.clone(), vec![Op::Remove { name: "com.unity.behavior".into() }], h, true).await.unwrap();
        assert_eq!(wait_task(&st, &id).await.0, TaskState::Done);
        let before = pkgmgr::checkpoint(&p).unwrap();
        let h = service::pk_load(&st, r.id.clone()).unwrap().manifest_hash;
        let spec = format!("file:{}", broken.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"));
        let id = service::pk_apply(&st, r.id.clone(), vec![Op::Set { name: "com.somnia.broken".into(), version: spec }], h, true).await.unwrap();
        let (state, err) = wait_task(&st, &id).await;
        println!("broken matching package -> {state:?} {err:?}");
        assert_eq!(state, TaskState::Failed);
        assert_eq!(pkgmgr::checkpoint(&p).unwrap().manifest, before.manifest);
    });
}

/// Needs both plug-ins downloaded into this PC's Asset Store cache. `SOMNIA_ASSET_PROJECT` points the run at an
/// existing disposable project (e.g. a copy of the SDK); otherwise an empty one is made.
#[test]
#[ignore]
fn real_asset_store_import() {
    use somnia_hub::assetstore;
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = match std::env::var("SOMNIA_ASSET_PROJECT") {
        Ok(p) => PathBuf::from(p),
        Err(_) => {
            let p = work.join("SvcAsset");
            let _ = std::fs::remove_dir_all(&p);
            make_project(&p, "6000.3.28f1");
            // the built-in modules the plug-ins use; a project made by Unity Hub or the SDK has them
            std::fs::write(p.join("Packages/manifest.json"), r#"{"dependencies":{"com.unity.ugui":"2.0.0","com.unity.modules.animation":"1.0.0","com.unity.modules.physics":"1.0.0","com.unity.modules.imgui":"1.0.0","com.unity.modules.wind":"1.0.0","com.unity.modules.ui":"1.0.0","com.unity.modules.jsonserialize":"1.0.0"}}"#).unwrap();
            p
        }
    };
    for a in &assetstore::SUPPORTED {
        assetstore::remove_import(&p, a).unwrap();
    }
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    rt.block_on(async {
        for a in &assetstore::SUPPORTED {
            let d = assetstore::find(&assetstore::cache_root().unwrap(), a).unwrap_or_else(|| panic!("{} is not downloaded", a.name));
            // a truncated copy keeps the store header but cannot be imported: nothing may stay behind
            let bad = work.join("broken.unitypackage");
            std::fs::write(&bad, &std::fs::read(&d.path).unwrap()[..4096]).unwrap();
            let id = service::asset_import(&st, r.id.clone(), a, bad).await.unwrap();
            let (state, err) = wait_task(&st, &id).await;
            println!("{} truncated: {state:?} {err:?}", a.name);
            assert_eq!(state, TaskState::Failed);
            assert!(!assetstore::installed(&p, a));

            let t = std::time::Instant::now();
            let id = service::asset_import(&st, r.id.clone(), a, d.path.clone()).await.unwrap();
            let (state, err) = wait_task(&st, &id).await;
            println!("{} {}: {state:?} {err:?} in {:?}", a.name, d.version, t.elapsed());
            assert_eq!((state, err), (TaskState::Done, None));
            assert!(assetstore::installed(&p, a));
        }
    });
}

/// Needs Unity Hub running and signed in to an account that owns both plug-ins.
#[test]
#[ignore]
fn real_asset_ownership() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let work = env("SOMNIA_PKG_DIR");
    let p = work.join("SvcOwner");
    make_project(&p, "6000.3.28f1");
    let st = app_state(&work, &rt);
    let r = service::add_project(&st, p.to_string_lossy().into()).unwrap();
    let t = std::time::Instant::now();
    let owned = rt.block_on(service::asset_owned(&st, r.id)).unwrap();
    println!("owned={owned:?} in {:?}", t.elapsed());
    assert_eq!(owned, [("16743", true), ("242307", true)]);
}

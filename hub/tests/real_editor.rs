//! Real Unity CLI editor install through the app's service layer. Ignored by default.
//! SOMNIA_EDITOR_VERSION=6000.3.30f1  -> prints the dry-run plan (no install)
//! SOMNIA_EDITOR_INSTALL=1            -> then really installs (several GB) and waits for the task
use somnia_hub::{db, service, service::AppState, settings, tasks::{TaskHub, TaskState}};
use std::sync::{Arc, Mutex};

#[test]
#[ignore]
fn real_editor_plan_and_optional_install() {
    let version = std::env::var("SOMNIA_EDITOR_VERSION").expect("SOMNIA_EDITOR_VERSION");
    let dir = tempfile::tempdir().unwrap();
    let paths = settings::AppPaths::under(dir.path());
    paths.ensure().unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let st = Arc::new(AppState {
        settings: Mutex::new(settings::Settings::default()),
        db: Mutex::new(db::Db::open(&paths.data.join("t.db")).unwrap()),
        paths,
        tasks: TaskHub::default(),
        last_sdk_remote: Mutex::new(None),
        rt: rt.handle().clone(),
    });
    let plan = rt.block_on(service::plan_editor_install(&st, version.clone(), None)).expect("plan");
    println!("PLAN {plan:?}");
    if std::env::var("SOMNIA_EDITOR_INSTALL").ok().as_deref() != Some("1") {
        return;
    }
    assert!(!plan.already_installed, "refusing to reinstall an installed editor");
    let id = service::install_editor(&st, version.clone(), None).expect("start install");
    let mut last = String::new();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let t = st.tasks.snapshot().into_iter().find(|t| t.id == id).expect("task");
        let line = format!("{:?} pct={:?} detail={:?}", t.state, t.pct, t.detail);
        if line != last {
            println!("TASK {line}");
            last = line;
        }
        match t.state {
            TaskState::Running => continue,
            TaskState::Done => break,
            _ => panic!("install ended {:?}: {:?}", t.state, t.error),
        }
    }
    let eds = rt.block_on(service::list_editors(&st)).unwrap();
    assert!(eds.editors.iter().any(|e| e.version == version), "editor listed after install");
}

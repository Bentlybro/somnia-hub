#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use somnia_hub::{db, service::AppState, settings, tasks::TaskHub, ui};
use std::sync::{Arc, Mutex};

fn main() -> eframe::Result {
    let root = std::env::var_os("APPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("dev.somniahub.app");
    let paths = settings::AppPaths::under(&root);
    paths.ensure().expect("create app data folders");
    // single instance: an exclusive lock held for the life of the process (released by the OS on crash)
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(paths.data.join("instance.lock")).expect("open lock file");
    if lock.try_lock().is_err() && std::env::var_os("SOMNIA_SHOT_DIR").is_none() {
        eprintln!("Somnia Hub is already running.");
        return Ok(());
    }
    let _log_guard = init_logging(&paths.logs);
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("tokio runtime");
    let st = Arc::new(AppState {
        settings: Mutex::new(settings::Settings::load(&paths.data.join("settings.json"))),
        db: Mutex::new(db::Db::open(&paths.data.join("somnia-hub.db")).expect("open database")),
        paths,
        tasks: TaskHub::default(),
        last_sdk_remote: Mutex::new(None),
        rt: rt.handle().clone(),
    });
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1180.0, 760.0]).with_min_inner_size([860.0, 560.0]).with_title("Somnia Hub").with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("Somnia Hub", opts, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, st)))))
}

fn init_logging(dir: &std::path::Path) -> tracing_appender::non_blocking::WorkerGuard {
    let (w, guard) = tracing_appender::non_blocking(tracing_appender::rolling::daily(dir, "somnia-hub.log"));
    tracing_subscriber::fmt().with_writer(w).with_ansi(false).with_env_filter(tracing_subscriber::EnvFilter::from_default_env().add_directive("info".parse().unwrap())).init();
    guard
}

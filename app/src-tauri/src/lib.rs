pub mod backup;
pub mod commands;
pub mod db;
pub mod diagnostics;
pub mod download;
pub mod editor_install;
pub mod error;
pub mod fileops;
pub mod projects;
pub mod sdk;
pub mod sdk_update;
pub mod security;
pub mod settings;
pub mod tasks;
pub mod unity;
pub mod upm;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let paths = settings::AppPaths::under(&root);
            paths.ensure()?;
            let _guard = init_logging(&paths.logs);
            std::mem::forget(_guard); // keep the log writer alive for the whole process
            let settings = settings::Settings::load(&paths.data.join("settings.json"));
            let db = db::Db::open(&paths.data.join("somnia-hub.db"))?;
            app.manage(commands::AppState {
                paths,
                settings: std::sync::Mutex::new(settings),
                db: std::sync::Mutex::new(db),
                tasks: tasks::Tasks::default(),
                last_sdk_remote: std::sync::Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::list_editors,
            commands::list_projects,
            commands::add_project,
            commands::scan_folder,
            commands::remove_project,
            commands::set_project_favorite,
            commands::set_project_tags,
            commands::set_project_kind,
            commands::rename_project,
            commands::reveal_project,
            commands::launch_project,
            commands::sdk_status,
            commands::create_project_from_sdk,
            commands::cancel_task,
            commands::backup_project,
            commands::update_sdk,
            commands::upm_manifest,
            commands::editors_available,
            commands::plan_editor_install,
            commands::install_editor,
            commands::upm_list_snapshots,
            commands::upm_restore_snapshot,
            commands::rename_project_folder,
            commands::move_project,
            commands::copy_project,
            commands::delete_project,
            commands::diagnose_project,
            commands::fix_diagnostic,
            commands::upm_set_dependency,
            commands::upm_remove_dependency,
            commands::upm_save_registry,
            commands::upm_remove_registry,
            commands::upm_lookup,
            commands::upm_search,
            commands::list_backups,
            commands::delete_backup,
            commands::verify_backup,
            commands::restore_backup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn init_logging(dir: &std::path::Path) -> tracing_appender::non_blocking::WorkerGuard {
    let (w, guard) = tracing_appender::non_blocking(tracing_appender::rolling::daily(dir, "somnia-hub.log"));
    let _ = tracing_subscriber::fmt().with_writer(w).with_ansi(false).with_env_filter(tracing_subscriber::EnvFilter::new("info")).try_init();
    guard
}

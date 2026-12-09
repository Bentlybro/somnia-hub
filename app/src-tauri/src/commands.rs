//! Tauri command layer: thin wrappers over the service modules. The webview never touches the filesystem directly.
use crate::backup;
use crate::db::{Db, ProjectRow};
use crate::download::{self, DownloadOptions};
use crate::error::{AppError, Result};
use crate::settings::{AppPaths, Settings};
use crate::tasks::{TaskCtx, Tasks};
use crate::{projects, sdk, security, unity, upm};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, State};

pub struct AppState {
    pub paths: AppPaths,
    pub settings: Mutex<Settings>,
    pub db: Mutex<Db>,
    pub tasks: Tasks,
    pub last_sdk_remote: Mutex<Option<download::RemoteInfo>>,
}

fn now() -> i64 {
    projects::unix_secs(std::time::SystemTime::now()).unwrap_or(0)
}

fn settings_path(s: &AppState) -> PathBuf {
    s.paths.data.join("settings.json")
}

#[tauri::command]
pub fn get_settings(s: State<'_, AppState>) -> Settings {
    s.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_settings(s: State<'_, AppState>, settings: Settings) -> Result<()> {
    settings.save(&settings_path(&s))?;
    *s.settings.lock().unwrap() = settings;
    Ok(())
}

// ---------- Unity editors ----------

async fn discover_editors(settings: &Settings) -> Vec<unity::UnityEditor> {
    let mut lists = vec![];
    let cli = settings.unity_cli_path.clone().filter(|p| p.is_file()).or_else(unity::find_unity_cli);
    let mut roots: Vec<PathBuf> = settings.extra_editor_dirs.clone();
    if let Some(cli) = &cli {
        match unity::discover_via_cli(cli).await {
            Ok(v) => lists.push(v),
            Err(e) => tracing::warn!("unity cli discovery failed: {e}"),
        }
        if let Ok(Ok(out)) = tokio::time::timeout(std::time::Duration::from_secs(30), tokio::process::Command::new(cli).arg("install-path").kill_on_drop(true).output()).await
            && let Some(p) = String::from_utf8_lossy(&out.stdout).lines().find_map(|l| l.strip_prefix("path\t")) {
                roots.push(PathBuf::from(p.trim()));
            }
    }
    roots.push(PathBuf::from(r"C:\Program Files\Unity\Hub\Editor"));
    for r in roots {
        lists.push(unity::scan_editors_dir(&r));
    }
    unity::merge_editors(lists)
}

#[derive(Serialize)]
pub struct EditorsView {
    pub cli_path: Option<PathBuf>,
    pub editors: Vec<unity::UnityEditor>,
}

#[tauri::command]
pub async fn list_editors(s: State<'_, AppState>) -> Result<EditorsView> {
    let settings = s.settings.lock().unwrap().clone();
    let cli_path = settings.unity_cli_path.clone().filter(|p| p.is_file()).or_else(unity::find_unity_cli);
    Ok(EditorsView { cli_path, editors: discover_editors(&settings).await })
}

// ---------- Projects ----------

#[derive(Serialize)]
pub struct ProjectView {
    #[serde(flatten)]
    pub row: ProjectRow,
    pub inspect: projects::ProjectInspect,
    pub path_exists: bool,
    pub required_unity: Option<String>,
    pub editor_installed: bool,
    pub sdk_release_resolved: Option<String>,
    /// `open` (a Unity process has it), `stale_lock` (lock file but no process), `closed`.
    pub open_state: &'static str,
}

fn view(db: &Db, row: ProjectRow, editors: &[unity::UnityEditor], running: &[String]) -> ProjectView {
    let p = PathBuf::from(&row.path);
    let inspect = projects::inspect(&p);
    let required = row.unity_override.clone().or_else(|| inspect.unity_version.clone());
    let editor_installed = required.as_ref().map(|v| editors.iter().any(|e| &e.version == v)).unwrap_or(false);
    let sdk_release_resolved = row.sdk_release.clone().or_else(|| inspect.sdk_fingerprint.as_ref().and_then(|f| db.release_for_fingerprint(f).ok().flatten()));
    let open_state = if unity::is_project_open(&p, running) { "open" } else if inspect.lockfile_present { "stale_lock" } else { "closed" };
    ProjectView { path_exists: p.is_dir(), row, inspect, required_unity: required, editor_installed, sdk_release_resolved, open_state }
}

#[tauri::command]
pub async fn list_projects(s: State<'_, AppState>) -> Result<Vec<ProjectView>> {
    let settings = s.settings.lock().unwrap().clone();
    let editors = discover_editors(&settings).await;
    let rows = s.db.lock().unwrap().list_projects()?;
    let running = tokio::task::spawn_blocking(unity::running_project_paths).await.unwrap_or_default();
    let db = s.db.lock().unwrap();
    Ok(rows.into_iter().map(|r| view(&db, r, &editors, &running)).collect())
}

fn folder_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Project".into())
}

#[tauri::command]
pub fn add_project(s: State<'_, AppState>, path: String) -> Result<ProjectRow> {
    let p = dunce::canonicalize(&path).map_err(|_| AppError::NotFound(path.clone()))?;
    if !projects::is_unity_project(&p) {
        return Err(AppError::Other("not_a_unity_project".into()));
    }
    s.db.lock().unwrap().add_project(&p.to_string_lossy(), &folder_name(&p), now())
}

#[tauri::command]
pub async fn scan_folder(path: String) -> Result<Vec<PathBuf>> {
    let p = dunce::canonicalize(&path).map_err(|_| AppError::NotFound(path))?;
    tokio::task::spawn_blocking(move || projects::scan_for_projects(&p, 3)).await.map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
pub fn remove_project(s: State<'_, AppState>, id: String) -> Result<bool> {
    s.db.lock().unwrap().remove_project(&id)
}

#[tauri::command]
pub fn set_project_favorite(s: State<'_, AppState>, id: String, favorite: bool) -> Result<()> {
    s.db.lock().unwrap().set_favorite(&id, favorite)
}

#[tauri::command]
pub fn set_project_tags(s: State<'_, AppState>, id: String, tags: Vec<String>) -> Result<()> {
    let tags: Vec<String> = tags.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    s.db.lock().unwrap().set_tags(&id, &tags)
}

#[tauri::command]
pub fn set_project_kind(s: State<'_, AppState>, id: String, kind: String) -> Result<()> {
    if !["avatar", "world", "wearable", "general", "unknown"].contains(&kind.as_str()) {
        return Err(AppError::Other("bad_kind".into()));
    }
    s.db.lock().unwrap().set_kind(&id, &kind)
}

#[tauri::command]
pub fn rename_project(s: State<'_, AppState>, id: String, name: String) -> Result<()> {
    let name = name.trim();
    if name.is_empty() || name.len() > 120 {
        return Err(AppError::Other("bad_name".into()));
    }
    s.db.lock().unwrap().set_name(&id, name)
}

fn project_path(s: &AppState, id: &str) -> Result<(ProjectRow, PathBuf)> {
    let row = s.db.lock().unwrap().get(id)?.ok_or_else(|| AppError::NotFound(id.to_string()))?;
    let p = PathBuf::from(&row.path);
    Ok((row, p))
}

#[tauri::command]
pub fn reveal_project(s: State<'_, AppState>, id: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    if !p.is_dir() {
        return Err(AppError::NotFound(p.to_string_lossy().into()));
    }
    std::process::Command::new("explorer").arg(&p).spawn()?;
    Ok(())
}

/// Launch the project in its matching Editor. Refuses when a lock file shows it is already open or no editor matches.
#[tauri::command]
pub async fn launch_project(s: State<'_, AppState>, id: String) -> Result<()> {
    let (row, p) = project_path(&s, &id)?;
    let insp = projects::inspect(&p);
    if !insp.is_unity_project {
        return Err(AppError::Other("not_a_unity_project".into()));
    }
    let running = tokio::task::spawn_blocking(unity::running_project_paths).await.unwrap_or_default();
    if unity::is_project_open(&p, &running) {
        return Err(AppError::Conflict("project_open".into()));
    }
    let want = row.unity_override.clone().or(insp.unity_version.clone()).ok_or_else(|| AppError::Other("no_unity_version".into()))?;
    let settings = s.settings.lock().unwrap().clone();
    let editors = discover_editors(&settings).await;
    let ed = editors.iter().find(|e| e.version == want).ok_or_else(|| AppError::NotFound(format!("editor {want}")))?;
    std::process::Command::new(&ed.path).arg("-projectPath").arg(&p).spawn()?;
    s.db.lock().unwrap().touch_opened(&id, now())?;
    Ok(())
}

// ---------- SDK ----------

#[derive(Serialize)]
pub struct SdkStatus {
    pub url: &'static str,
    pub remote: Option<download::RemoteInfo>,
    pub update: sdk::UpdateState,
    pub cached_release: Option<String>,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn sdk_status(s: State<'_, AppState>) -> Result<SdkStatus> {
    let client = download::build_client()?;
    let opts = DownloadOptions::default();
    let last = s.last_sdk_remote.lock().unwrap().clone();
    match download::probe(&client, sdk::OFFICIAL_ZIP_URL, &opts).await {
        Ok(info) => {
            let update = sdk::compare(last.as_ref(), &info);
            let cached = s.paths.cache.join(sdk::cache_name(&info));
            let cached_release = if cached.is_file() { sdk::release_from_zip(&cached).ok().flatten() } else { None };
            Ok(SdkStatus { url: sdk::OFFICIAL_ZIP_URL, remote: Some(info), update, cached_release, error: None })
        }
        Err(e) => Ok(SdkStatus { url: sdk::OFFICIAL_ZIP_URL, remote: None, update: sdk::UpdateState::Unknown, cached_release: None, error: Some(e.to_string()) }),
    }
}

#[derive(serde::Deserialize)]
pub struct CreateProjectArgs {
    pub name: String,
    pub parent_dir: String,
    pub kind: String,
}

/// Download (or reuse the cached) official SDK ZIP, extract it safely into `<parent>/<name>`, register it.
#[tauri::command]
pub fn create_project_from_sdk(app: AppHandle, s: State<'_, AppState>, args: CreateProjectArgs) -> Result<String> {
    let name = args.name.trim().to_string();
    if name.is_empty() || name.len() > 100 || name.contains(['/', '\\', ':', '\0']) || name == "." || name == ".." {
        return Err(AppError::Other("bad_name".into()));
    }
    let parent = dunce::canonicalize(&args.parent_dir).map_err(|_| AppError::NotFound(args.parent_dir.clone()))?;
    let dest = security::join_within(&parent, &name)?;
    if dest.exists() && std::fs::read_dir(&dest).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(AppError::Conflict("destination_not_empty".into()));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let cancel = s.tasks.register(&id);
    let ctx = TaskCtx { app: app.clone(), id: id.clone(), kind: "sdk_create".into(), title: name.clone(), cancel };
    let cache_dir = s.paths.cache.clone();
    let kind = args.kind;
    let tid = id.clone();
    tauri::async_runtime::spawn(async move {
        let r = run_create(&ctx, &cache_dir, &dest, &name, &kind).await;
        if let Err(e) = &r {
            tracing::error!("create_project_from_sdk failed: {e}");
            if !matches!(e, AppError::Conflict(_)) {
                let _ = std::fs::remove_dir_all(&dest); // never leave a half-extracted project behind
            }
        }
        ctx.finish(&r);
        use tauri::Manager;
        app.state::<AppState>().tasks.finish(&tid);
    });
    Ok(id)
}

/// Probe the official server, download the SDK ZIP unless the cached copy matches, return its path and the probe.
/// Download progress is scaled to `0..=scale` percent.
async fn ensure_sdk_zip(ctx: &TaskCtx, cache_dir: &Path, scale: f64) -> Result<(PathBuf, download::RemoteInfo)> {
    let client = download::build_client()?;
    let opts = DownloadOptions::default();
    ctx.progress(None, Some("check".into()), None, None);
    let info = download::probe(&client, sdk::OFFICIAL_ZIP_URL, &opts).await?;
    let zip = cache_dir.join(sdk::cache_name(&info));
    let cached_ok = zip.is_file() && std::fs::metadata(&zip).map(|m| Some(m.len()) == info.size).unwrap_or(false);
    if !cached_ok {
        let c = ctx.clone();
        download::download(&client, sdk::OFFICIAL_ZIP_URL, &zip, &opts, &ctx.cancel, move |p| {
            let pct = p.total.map(|t| p.downloaded as f64 * scale / t.max(1) as f64);
            c.progress(pct, Some("download".into()), Some(p.bytes_per_sec), p.eta_secs);
        })
        .await?;
    }
    Ok((zip, info))
}

async fn run_create(ctx: &TaskCtx, cache_dir: &Path, dest: &Path, name: &str, kind: &str) -> Result<()> {
    use tauri::Manager;
    let (zip, info) = ensure_sdk_zip(ctx, cache_dir, 70.0).await?;
    let release = sdk::release_from_zip(&zip)?;
    let (zip2, dest2, cancel, c) = (zip.clone(), dest.to_path_buf(), ctx.cancel.clone(), ctx.clone());
    tokio::task::spawn_blocking(move || {
        security::safe_extract(&zip2, &dest2, true, &security::ExtractLimits::default(), &cancel, |d, t| {
            c.progress(Some(70.0 + d as f64 * 28.0 / t.max(1) as f64), Some("extract".into()), None, None);
        })
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))??;
    ctx.progress(Some(99.0), Some("register".into()), None, None);
    let insp = projects::inspect(dest);
    if !insp.is_unity_project {
        return Err(AppError::Integrity("extracted SDK is not a Unity project".into()));
    }
    let st = ctx.app.state::<AppState>();
    let db = st.db.lock().unwrap();
    let row = db.add_project(&dest.to_string_lossy(), name, now())?;
    db.set_kind(&row.id, if ["avatar", "world", "wearable", "general"].contains(&kind) { kind } else { "unknown" })?;
    if let Some(rel) = &release {
        db.set_sdk_release(&row.id, Some(rel))?;
        if let Some(fp) = &insp.sdk_fingerprint {
            db.record_fingerprint(fp, rel)?;
        }
    }
    *st.last_sdk_remote.lock().unwrap() = Some(info);
    Ok(())
}

#[tauri::command]
pub fn cancel_task(s: State<'_, AppState>, id: String) -> bool {
    s.tasks.cancel(&id)
}

// ---------- Backups ----------

fn backup_dir(s: &AppState) -> PathBuf {
    s.settings.lock().unwrap().backup_dir.clone().unwrap_or_else(|| s.paths.data.join("backups"))
}

/// Run `f` as a cancellable task; progress/finish events go to the UI. Returns the task id.
fn start_task<F, Fut>(app: &AppHandle, s: &AppState, kind: &str, title: String, f: F) -> String
where
    F: FnOnce(TaskCtx) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<()>> + Send + 'static,
{
    let id = uuid::Uuid::new_v4().to_string();
    let ctx = TaskCtx { app: app.clone(), id: id.clone(), kind: kind.into(), title, cancel: s.tasks.register(&id) };
    let app = app.clone();
    let tid = id.clone();
    tauri::async_runtime::spawn(async move {
        let r = f(ctx.clone()).await;
        if let Err(e) = &r {
            tracing::error!("task {} failed: {e}", ctx.kind);
        }
        ctx.finish(&r);
        use tauri::Manager;
        app.state::<AppState>().tasks.finish(&tid);
    });
    id
}

/// Progress callback that emits at most ~10 events per second.
fn throttled(ctx: &TaskCtx, detail: &'static str, scale: f64, offset: f64) -> impl FnMut(u64, u64) + Send + 'static {
    let ctx = ctx.clone();
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    move |done, total| {
        if last.elapsed() >= std::time::Duration::from_millis(100) || done >= total {
            last = std::time::Instant::now();
            ctx.progress(Some(offset + done as f64 * scale / total.max(1) as f64), Some(detail.into()), None, None);
        }
    }
}

#[tauri::command]
pub fn backup_project(app: AppHandle, s: State<'_, AppState>, id: String, reason: Option<String>) -> Result<String> {
    let (row, p) = project_path(&s, &id)?;
    if !p.is_dir() {
        return Err(AppError::NotFound(row.path));
    }
    let (dir, settings) = (backup_dir(&s), s.settings.lock().unwrap().clone());
    let unity_version = projects::inspect(&p).unity_version;
    let name = row.name.clone();
    let reason = reason.unwrap_or_else(|| "manual".into());
    Ok(start_task(&app, &s, "backup", name.clone(), move |ctx| async move {
        let cancel = ctx.cancel.clone();
        let c2 = ctx.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let opts = backup::BackupOptions { exclude_library: settings.backup_exclude_library, include_git: false };
            let args = backup::CreateArgs { project: &p, project_name: &name, dest_dir: &dir, opts, reason: &reason, unity_version, now: now() };
            backup::create_backup(&args, &cancel, throttled(&c2, "backup", 100.0, 0.0))?;
            backup::prune(&dir, &name, settings.backup_keep_count.max(1) as usize)?;
            Ok(())
        })
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
    }))
}

#[tauri::command]
pub async fn list_backups(s: State<'_, AppState>) -> Result<Vec<backup::BackupInfo>> {
    let dir = backup_dir(&s);
    tokio::task::spawn_blocking(move || backup::list_backups(&dir)).await.map_err(|e| AppError::Other(e.to_string()))
}

/// Only files directly inside the backup folder, named *.zip, may be touched.
fn checked_backup_path(s: &AppState, path: &str) -> Result<PathBuf> {
    let dir = dunce::canonicalize(backup_dir(s)).map_err(|_| AppError::NotFound("backup dir".into()))?;
    let p = dunce::canonicalize(path).map_err(|_| AppError::NotFound(path.to_string()))?;
    if p.parent() != Some(dir.as_path()) || p.extension().is_none_or(|e| e != "zip") || !p.is_file() {
        return Err(AppError::UnsafePath(path.to_string()));
    }
    Ok(p)
}

#[tauri::command]
pub fn delete_backup(s: State<'_, AppState>, path: String) -> Result<()> {
    Ok(std::fs::remove_file(checked_backup_path(&s, &path)?)?)
}

#[tauri::command]
pub fn verify_backup(app: AppHandle, s: State<'_, AppState>, path: String) -> Result<String> {
    let p = checked_backup_path(&s, &path)?;
    let title = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(start_task(&app, &s, "verify", title, move |ctx| async move {
        let c = ctx.cancel.clone();
        ctx.progress(None, Some("verify".into()), None, None);
        tokio::task::spawn_blocking(move || backup::verify_backup(&p, &c).map(|_| ())).await.map_err(|e| AppError::Other(e.to_string()))?
    }))
}

#[derive(serde::Deserialize)]
pub struct RestoreArgs {
    pub path: String,
    pub parent_dir: String,
    pub name: String,
}

#[tauri::command]
pub fn restore_backup(app: AppHandle, s: State<'_, AppState>, args: RestoreArgs) -> Result<String> {
    let zip = checked_backup_path(&s, &args.path)?;
    let name = args.name.trim().to_string();
    if name.is_empty() || name.len() > 100 || name.contains(['/', '\\', ':', '\0']) || name == "." || name == ".." {
        return Err(AppError::Other("bad_name".into()));
    }
    let parent = dunce::canonicalize(&args.parent_dir).map_err(|_| AppError::NotFound(args.parent_dir.clone()))?;
    let dest = security::join_within(&parent, &name)?;
    if dest.exists() && std::fs::read_dir(&dest).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(AppError::Conflict("destination_not_empty".into()));
    }
    Ok(start_task(&app, &s, "restore", name.clone(), move |ctx| async move {
        use tauri::Manager;
        let (cancel, c2, z, d) = (ctx.cancel.clone(), ctx.clone(), zip, dest.clone());
        tokio::task::spawn_blocking(move || backup::restore_backup(&z, &d, &cancel, throttled(&c2, "restore", 98.0, 0.0))).await.map_err(|e| AppError::Other(e.to_string()))??;
        let insp = projects::inspect(&dest);
        if !insp.is_unity_project {
            return Err(AppError::Integrity("restored folder is not a Unity project".into()));
        }
        let st = ctx.app.state::<AppState>();
        let db = st.db.lock().unwrap();
        let row = db.add_project(&dest.to_string_lossy(), &name, now())?;
        if let Some(rel) = insp.sdk_fingerprint.as_ref().and_then(|f| db.release_for_fingerprint(f).ok().flatten()) {
            db.set_sdk_release(&row.id, Some(&rel))?;
        }
        Ok(())
    }))
}

// ---------- UPM ----------

async fn ensure_closed(p: &std::path::Path) -> Result<()> {
    let running = tokio::task::spawn_blocking(unity::running_project_paths).await.unwrap_or_default();
    if unity::is_project_open(p, &running) {
        return Err(AppError::Conflict("project_open".into()));
    }
    Ok(())
}

#[tauri::command]
pub fn upm_manifest(s: State<'_, AppState>, id: String) -> Result<upm::ManifestView> {
    let (_, p) = project_path(&s, &id)?;
    Ok(upm::view(&upm::read_manifest(&p)?))
}

#[tauri::command]
pub async fn upm_set_dependency(s: State<'_, AppState>, id: String, name: String, version: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    ensure_closed(&p).await?;
    snapshot_manifest(&s, &id, &p)?;
    upm::set_dependency(&p, &name, &version)
}

#[tauri::command]
pub async fn upm_remove_dependency(s: State<'_, AppState>, id: String, name: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    ensure_closed(&p).await?;
    snapshot_manifest(&s, &id, &p)?;
    upm::remove_dependency(&p, &name)
}

#[tauri::command]
pub async fn upm_save_registry(s: State<'_, AppState>, id: String, registry: upm::Scoped) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    ensure_closed(&p).await?;
    snapshot_manifest(&s, &id, &p)?;
    upm::save_scoped_registry(&p, &registry)
}

#[tauri::command]
pub async fn upm_remove_registry(s: State<'_, AppState>, id: String, name: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    ensure_closed(&p).await?;
    snapshot_manifest(&s, &id, &p)?;
    upm::remove_scoped_registry(&p, &name)
}

#[tauri::command]
pub async fn upm_lookup(registry: String, name: String) -> Result<upm::PackageInfo> {
    upm::lookup(&download::build_client()?, &registry, &name).await
}

#[tauri::command]
pub async fn upm_search(registry: String, text: String) -> Result<upm::SearchResult> {
    upm::search(&download::build_client()?, &registry, text.trim()).await
}

// ---------- Diagnostics ----------

#[tauri::command]
pub async fn diagnose_project(s: State<'_, AppState>, id: String) -> Result<Vec<crate::diagnostics::Finding>> {
    let (row, p) = project_path(&s, &id)?;
    let settings = s.settings.lock().unwrap().clone();
    let editors = discover_editors(&settings).await;
    let running = tokio::task::spawn_blocking(unity::running_project_paths).await.unwrap_or_default();
    let git = tokio::task::spawn_blocking(crate::diagnostics::git_available).await.unwrap_or(false);
    let ctx = {
        let db = s.db.lock().unwrap();
        let v = view(&db, row, &editors, &running);
        crate::diagnostics::Ctx {
            open: v.open_state == "open",
            editor_installed: v.editor_installed,
            required_unity: v.required_unity.clone(),
            sdk_release_known: v.sdk_release_resolved.is_some(),
            git_available: git,
        }
    };
    Ok(tokio::task::spawn_blocking(move || crate::diagnostics::diagnose(&p, &ctx)).await.unwrap_or_default())
}

#[tauri::command]
pub async fn fix_diagnostic(s: State<'_, AppState>, id: String, fix: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    match fix.as_str() {
        "remove_lock" => {
            ensure_closed(&p).await?;
            Ok(crate::diagnostics::remove_stale_lock(&p)?)
        }
        _ => Err(AppError::Other("unknown_fix".into())),
    }
}

// ---------- Project file operations ----------

/// Rename the project's folder (same parent) and update the registry.
#[tauri::command]
pub async fn rename_project_folder(s: State<'_, AppState>, id: String, new_name: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    ensure_closed(&p).await?;
    let name = crate::fileops::checked_name(&new_name)?;
    let parent = p.parent().ok_or_else(|| AppError::Other("bad_path".into()))?;
    let dest = security::join_within(parent, &name)?;
    crate::fileops::move_dir(&p, &dest)?;
    let db = s.db.lock().unwrap();
    db.set_path(&id, &dest.to_string_lossy())?;
    db.set_name(&id, &name)
}

/// Move the project folder into `parent_dir` (same volume), keeping its folder name.
#[tauri::command]
pub async fn move_project(s: State<'_, AppState>, id: String, parent_dir: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    ensure_closed(&p).await?;
    let parent = dunce::canonicalize(&parent_dir).map_err(|_| AppError::NotFound(parent_dir.clone()))?;
    let dest = parent.join(p.file_name().ok_or_else(|| AppError::Other("bad_path".into()))?);
    crate::fileops::move_dir(&p, &dest).map_err(|e| match e {
        AppError::Io(io) if io.raw_os_error() == Some(17) => AppError::Other("cross_volume".into()), // ERROR_NOT_SAME_DEVICE
        e => e,
    })?;
    s.db.lock().unwrap().set_path(&id, &dest.to_string_lossy())
}

/// Copy the project folder to `parent_dir/name` as a background task and register the copy.
#[tauri::command]
pub fn copy_project(app: AppHandle, s: State<'_, AppState>, id: String, parent_dir: String, name: String) -> Result<String> {
    let (row, p) = project_path(&s, &id)?;
    let name = crate::fileops::checked_name(&name)?;
    let parent = dunce::canonicalize(&parent_dir).map_err(|_| AppError::NotFound(parent_dir.clone()))?;
    let dest = security::join_within(&parent, &name)?;
    Ok(start_task(&app, &s, "copy", name.clone(), move |ctx| async move {
        use tauri::Manager;
        let (cancel, c2, src, d) = (ctx.cancel.clone(), ctx.clone(), p, dest.clone());
        tokio::task::spawn_blocking(move || crate::fileops::copy_dir(&src, &d, &cancel, throttled(&c2, "copy", 98.0, 0.0))).await.map_err(|e| AppError::Other(e.to_string()))??;
        let st = ctx.app.state::<AppState>();
        let db = st.db.lock().unwrap();
        let new = db.add_project(&dest.to_string_lossy(), &name, now())?;
        db.set_kind(&new.id, &row.kind)?;
        db.set_tags(&new.id, &row.tags)?;
        db.set_sdk_release(&new.id, row.sdk_release.as_deref())?;
        Ok(())
    }))
}

/// Remove from the registry; with `with_files` the folder goes to the Recycle Bin (never deleted permanently).
#[tauri::command]
pub async fn delete_project(s: State<'_, AppState>, id: String, with_files: bool) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    if with_files && p.exists() {
        ensure_closed(&p).await?;
        if !projects::is_unity_project(&p) || p.parent().is_none() {
            return Err(AppError::Other("not_a_unity_project".into()));
        }
        let q = p.clone();
        tokio::task::spawn_blocking(move || trash::delete(&q)).await.map_err(|e| AppError::Other(e.to_string()))?.map_err(|e| AppError::Other(format!("trash_failed: {e}")))?;
    }
    s.db.lock().unwrap().remove_project(&id)?;
    Ok(())
}

fn snapshot_manifest(s: &AppState, id: &str, p: &Path) -> Result<()> {
    upm::snapshot(p, &backup_dir(s), id, now(), 30)
}

#[tauri::command]
pub fn upm_list_snapshots(s: State<'_, AppState>, id: String) -> Result<Vec<upm::Snapshot>> {
    Ok(upm::list_snapshots(&backup_dir(&s), &id))
}

#[tauri::command]
pub async fn upm_restore_snapshot(s: State<'_, AppState>, id: String, file: String) -> Result<()> {
    let (_, p) = project_path(&s, &id)?;
    ensure_closed(&p).await?;
    upm::restore_snapshot(&p, &backup_dir(&s), &id, &file, now(), 30)
}

// ---------- Unity Editor install (via the official Unity CLI) ----------

fn unity_cli(s: &AppState) -> Result<PathBuf> {
    let configured = s.settings.lock().unwrap().unity_cli_path.clone().filter(|p| p.is_file());
    configured.or_else(unity::find_unity_cli).ok_or_else(|| AppError::NotFound("unity_cli".into()))
}

#[tauri::command]
pub async fn editors_available(s: State<'_, AppState>) -> Result<Vec<crate::editor_install::Available>> {
    crate::editor_install::available(&unity_cli(&s)?).await
}

#[tauri::command]
pub async fn plan_editor_install(s: State<'_, AppState>, version: String, changeset: Option<String>) -> Result<crate::editor_install::Plan> {
    crate::editor_install::plan(&unity_cli(&s)?, &version, changeset.as_deref().filter(|c| !c.is_empty())).await
}

#[tauri::command]
pub fn install_editor(app: AppHandle, s: State<'_, AppState>, version: String, changeset: Option<String>) -> Result<String> {
    let cli = unity_cli(&s)?;
    let changeset = changeset.filter(|c| !c.is_empty());
    crate::editor_install::check_args(&version, changeset.as_deref())?;
    let v = version.clone();
    Ok(start_task(&app, &s, "editor_install", format!("Unity {version}"), move |ctx| async move {
        use tauri::Manager;
        let c2 = ctx.clone();
        let cancel = ctx.cancel.clone();
        crate::editor_install::install(&cli, &v, changeset.as_deref(), &cancel, move |pct, phase| {
            let phase = phase.map(|p| if p.to_lowercase().contains("download") { "download" } else { "install" }.to_string());
            c2.progress(pct, phase, None, None);
        })
        .await?;
        // Trust the editor list, not the CLI's exit code.
        let st = ctx.app.state::<AppState>();
        let settings = st.settings.lock().unwrap().clone();
        if !discover_editors(&settings).await.iter().any(|e| e.version == v) {
            return Err(AppError::Integrity(format!("editor {v} not found after install")));
        }
        Ok(())
    }))
}

// ---------- SDK repair / update ----------

/// Replace the SDK-owned folders of an SDK project with those of the current official release.
/// Order: download -> full backup -> extract only SDK folders to a staging dir -> swap with rollback -> verify.
#[tauri::command]
pub async fn update_sdk(app: AppHandle, s: State<'_, AppState>, id: String) -> Result<String> {
    let (row, p) = project_path(&s, &id)?;
    if !projects::inspect(&p).is_sdk_project {
        return Err(AppError::Other("not_an_sdk_project".into()));
    }
    ensure_closed(&p).await?;
    let (cache_dir, bdir, settings) = (s.paths.cache.clone(), backup_dir(&s), s.settings.lock().unwrap().clone());
    Ok(start_task(&app, &s, "sdk_update", row.name.clone(), move |ctx| async move {
        use tauri::Manager;
        let (zip, info) = ensure_sdk_zip(&ctx, &cache_dir, 30.0).await?;
        let release = sdk::release_from_zip(&zip)?;
        let unity_version = projects::inspect(&p).unity_version;
        let (c, cancel, pp, name, bd, st) = (ctx.clone(), ctx.cancel.clone(), p.clone(), row.name.clone(), bdir.clone(), settings.clone());
        tokio::task::spawn_blocking(move || -> Result<()> {
            let opts = backup::BackupOptions { exclude_library: st.backup_exclude_library, include_git: false };
            let args = backup::CreateArgs { project: &pp, project_name: &name, dest_dir: &bd, opts, reason: "before-sdk-update", unity_version, now: now() };
            backup::create_backup(&args, &cancel, throttled(&c, "backup", 30.0, 30.0))?;
            backup::prune(&bd, &name, st.backup_keep_count.max(1) as usize)?;
            Ok(())
        })
        .await
        .map_err(|e| AppError::Other(e.to_string()))??;
        ensure_closed(&p).await?; // the user may have launched Unity during the backup
        let root = p.parent().ok_or_else(|| AppError::Other("bad_path".into()))?.join(format!(".somnia-update-{}", ctx.id));
        let (c, cancel, z, r2, pp) = (ctx.clone(), ctx.cancel.clone(), zip.clone(), root.clone(), p.clone());
        let res = tokio::task::spawn_blocking(move || -> Result<String> {
            let limits = security::ExtractLimits { include: Some(crate::sdk_update::MANAGED.iter().map(|x| x.to_string()).collect()), ..Default::default() };
            let staging = r2.join("new");
            security::safe_extract(&z, &staging, true, &limits, &cancel, |d, t| c.progress(Some(60.0 + d as f64 * 30.0 / t.max(1) as f64), Some("extract".into()), None, None))?;
            c.progress(Some(92.0), Some("register".into()), None, None);
            crate::sdk_update::swap_managed(&pp, &staging, &r2.join("old"))?;
            projects::sdk_fingerprint(&pp)
        })
        .await
        .map_err(|e| AppError::Other(e.to_string()))?;
        let _ = std::fs::remove_dir_all(&root);
        let fp = res?;
        let stt = ctx.app.state::<AppState>();
        let db = stt.db.lock().unwrap();
        db.set_sdk_release(&row.id, release.as_deref())?;
        if let Some(rel) = &release {
            db.record_fingerprint(&fp, rel)?;
        }
        *stt.last_sdk_remote.lock().unwrap() = Some(info);
        Ok(())
    }))
}

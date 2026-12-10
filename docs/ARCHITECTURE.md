# Architecture (working name: Somnia Hub — independent, not affiliated with Somnium Space)
Stack (current, native): Rust · eframe/egui 0.38 GUI · rfd dialogs · tokio (background tasks) · reqwest rustls · rusqlite · zip · tracing. ja/en tables in `hub/src/i18n_data.rs`. (Legacy Tauri 2 + React prototype in `app/`, kept for reference.)
Layout: crate `hub/` = library `somnia_hub` (backend modules + `service.rs` + `ui/`) and binary `somnia-hub`. Backend modules (single crate; extract to workspace crates only when needed):
- `settings` (JSON, atomic write) · `db` (SQLite: projects, tags, backups, registries, downloads) · `logging` (tracing → file+ring buffer)
- `tasks` (Task Manager: id, kind, progress, cancel token, events `task:update`) — async-command pattern (ALCOM idea, own code)
- `download` (reqwest stream, Range resume, speed/ETA, SHA-256, retry, concurrency semaphore, atomic .part→final) · `cache` (content-addressed + ETag meta, size cap, strict-scope purge)
- `security` (path canonicalize/jail, safe unzip: zip-slip, symlink, size/ratio caps; URL allowlist/TLS only; keyring for tokens)
- `unity` (Editor discovery adapters: HubConfig, UnityCli, HubHeadless3, DiskScan, Manual; version parse; launch; lock/running detection; install via CLI w/ progress)
- `projects` (list, register, detect/scan, create-from-source, rename/move/copy/delete, ProjectVersion.txt/manifest parse, size, kind tag)
- `sdk` (SdkProvider trait; `OfficialZipProvider`: HEAD/ETag/Last-Modified/top-folder version, ranged listing, integrity check, repair=diff+backup, never overwrite Assets silently)
- `upm` (manifest edit preserving unknown keys, atomic; registry client: packument, /-/v1/search, capability probe; resolver is Unity's — lockfile read-only; Editor bridge via batch -executeMethod + tiny C# Editor package `unity-bridge/`; refuse edits while project open unless via bridge)
- `registry` (app-level registries, enable/disable, test, scopes conflicts, auth in OS keyring, import/export without secrets)
- `backup` (zip w/ exclusions Library/Temp/Logs/obj + .git optional, parallel, progress, verify, retention, restore to new dir, scheduler without polling loops → one timer)
- `diagnostics` (checks → {cause, impact, fix, autofix?})
- `i18n` frontend JSON ja/en. Compatibility DB `compat.json` (types/Somnium-compat labels: official / community-verified / unverified), shipped data file.
UI/service boundary: `service.rs` exposes plain functions over `Arc<AppState>`; async work runs on the tokio handle and returns results to the UI thread via an mpsc job queue polled each frame (`ui/mod.rs`); errors are `AppError{code,message_key,details}` localized in the UI.
Safety: per-project mutex; refuse writes when Unity lock present (`Temp/UnityLockfile` + process cwd match); backup-before-destructive; all FS access in Rust, no embedded web content.
UI: left nav (Projects, Packages, Repositories, Unity Editors, SDK Manager, Downloads, Backups, Settings); shared design system in `hub/src/ui/theme.rs` and `widgets.rs`; theme tokens (dark/light/system). taste-skill invoked before UI work.

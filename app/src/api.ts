import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Kind = "avatar" | "world" | "wearable" | "general" | "unknown";
export const KINDS: Kind[] = ["avatar", "world", "wearable", "general", "unknown"];

export interface Inspect {
  path: string; is_unity_project: boolean; unity_version: string | null; direct_packages: number | null;
  is_sdk_project: boolean; sdk_fingerprint: string | null; last_modified: number | null;
  lockfile_present: boolean; manifest_error: string | null;
}
export interface Project {
  id: string; path: string; name: string; kind: Kind; favorite: boolean; tags: string[];
  added_at: number; last_opened_at: number | null; unity_override: string | null; sdk_release: string | null;
  inspect: Inspect; path_exists: boolean; required_unity: string | null; editor_installed: boolean;
  sdk_release_resolved: string | null; open_state: "open" | "stale_lock" | "closed";
}
export interface Editor { version: string; path: string; modules: string[]; architecture: string | null; source: string }
export interface EditorsView { cli_path: string | null; editors: Editor[] }
export interface Remote { size: number | null; etag: string | null; last_modified: string | null; accepts_ranges: boolean }
export interface SdkStatus { url: string; remote: Remote | null; update: "UpToDate" | "Changed" | "Unknown"; cached_release: string | null; error: string | null }
export interface Settings {
  language: string; theme: string; default_project_dir: string | null; backup_dir: string | null;
  unity_cli_path: string | null; extra_editor_dirs: string[]; backup_exclude_library: boolean;
  backup_keep_count: number; max_concurrent_downloads: number; show_prerelease: boolean;
}
export interface TaskEvent {
  id: string; kind: string; title: string; state: "running" | "done" | "failed" | "cancelled";
  pct: number | null; detail: string | null; bytes_per_sec: number | null; eta_secs: number | null;
  error: { code: string; message: string } | null;
}
export interface BackupManifest { format: number; project_name: string; source_path: string; created_at: number; unity_version: string | null; file_count: number; source_bytes: number; excluded: string[]; skipped_symlinks: number; reason: string }
export interface BackupInfo { path: string; file_name: string; zip_bytes: number; manifest: BackupManifest | null }
export interface Dep { name: string; version: string; source: "registry" | "git" | "local" | "builtin" }
export interface Scoped { name: string; url: string; scopes: string[] }
export interface ManifestView { dependencies: Dep[]; scoped_registries: Scoped[] }
export interface PackageInfo { name: string; display_name: string | null; description: string | null; latest: string | null; versions: string[] }
export interface SearchResult { supported: boolean; items: PackageInfo[] }
export interface Finding { code: string; severity: "error" | "warn" | "info"; detail: string | null; fix: string | null }
export interface Snapshot { file: string; created_at: number; dependencies: number }
export interface AvailableEditor { version: string; alias: string | null; installed: boolean }
export interface InstallPlan { already_installed: boolean; download_size: number | null; total_download_size: number | null; modules: string[] }
export interface AppErr { code: string; message: string }

export const asErr = (e: unknown): AppErr =>
  typeof e === "object" && e && "code" in e ? (e as AppErr) : { code: "other", message: String(e) };

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  listEditors: () => invoke<EditorsView>("list_editors"),
  listProjects: () => invoke<Project[]>("list_projects"),
  addProject: (path: string) => invoke<unknown>("add_project", { path }),
  scanFolder: (path: string) => invoke<string[]>("scan_folder", { path }),
  removeProject: (id: string) => invoke<boolean>("remove_project", { id }),
  setFavorite: (id: string, favorite: boolean) => invoke<void>("set_project_favorite", { id, favorite }),
  setTags: (id: string, tags: string[]) => invoke<void>("set_project_tags", { id, tags }),
  setKind: (id: string, kind: Kind) => invoke<void>("set_project_kind", { id, kind }),
  rename: (id: string, name: string) => invoke<void>("rename_project", { id, name }),
  reveal: (id: string) => invoke<void>("reveal_project", { id }),
  launch: (id: string) => invoke<void>("launch_project", { id }),
  sdkStatus: () => invoke<SdkStatus>("sdk_status"),
  createFromSdk: (args: { name: string; parent_dir: string; kind: Kind }) => invoke<string>("create_project_from_sdk", { args }),
  backupProject: (id: string, reason?: string) => invoke<string>("backup_project", { id, reason }),
  listBackups: () => invoke<BackupInfo[]>("list_backups"),
  deleteBackup: (path: string) => invoke<void>("delete_backup", { path }),
  verifyBackup: (path: string) => invoke<string>("verify_backup", { path }),
  restoreBackup: (args: { path: string; parent_dir: string; name: string }) => invoke<string>("restore_backup", { args }),
  upmManifest: (id: string) => invoke<ManifestView>("upm_manifest", { id }),
  upmSetDependency: (id: string, name: string, version: string) => invoke<void>("upm_set_dependency", { id, name, version }),
  upmRemoveDependency: (id: string, name: string) => invoke<void>("upm_remove_dependency", { id, name }),
  upmSaveRegistry: (id: string, registry: Scoped) => invoke<void>("upm_save_registry", { id, registry }),
  upmRemoveRegistry: (id: string, name: string) => invoke<void>("upm_remove_registry", { id, name }),
  upmLookup: (registry: string, name: string) => invoke<PackageInfo>("upm_lookup", { registry, name }),
  upmSearch: (registry: string, text: string) => invoke<SearchResult>("upm_search", { registry, text }),
  diagnoseProject: (id: string) => invoke<Finding[]>("diagnose_project", { id }),
  fixDiagnostic: (id: string, fix: string) => invoke<void>("fix_diagnostic", { id, fix }),
  renameProjectFolder: (id: string, newName: string) => invoke<void>("rename_project_folder", { id, newName }),
  moveProject: (id: string, parentDir: string) => invoke<void>("move_project", { id, parentDir }),
  copyProject: (id: string, parentDir: string, name: string) => invoke<string>("copy_project", { id, parentDir, name }),
  deleteProject: (id: string, withFiles: boolean) => invoke<void>("delete_project", { id, withFiles }),
  upmListSnapshots: (id: string) => invoke<Snapshot[]>("upm_list_snapshots", { id }),
  upmRestoreSnapshot: (id: string, file: string) => invoke<void>("upm_restore_snapshot", { id, file }),
  editorsAvailable: () => invoke<AvailableEditor[]>("editors_available"),
  planEditorInstall: (version: string, changeset?: string) => invoke<InstallPlan>("plan_editor_install", { version, changeset }),
  installEditor: (version: string, changeset?: string) => invoke<string>("install_editor", { version, changeset }),
  updateSdk: (id: string) => invoke<string>("update_sdk", { id }),
  cancelTask: (id: string) => invoke<boolean>("cancel_task", { id }),
};

export const onTask = (f: (e: TaskEvent) => void) => listen<TaskEvent>("task:update", (ev) => f(ev.payload));

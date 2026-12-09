# Somnia Hub (working name)

Unity project manager for Somnium Space creators, in the spirit of ALCOM. Windows first, Japanese / English,
dark / light / system theme. **Independent project, not an official Somnium Space product.**

Native Rust app: eframe/egui GUI over a framework-independent Rust backend (crate `hub/`). The earlier Tauri + React
prototype is kept in `app/` for reference only.

## What it does
- **Projects**: register, scan folders, create from the official SDK, favorites/tags/kind, launch in the matching
  Editor (refuses when Unity already has the project open), copy / move / rename / move to Recycle Bin.
- **Unity Editors**: detects installed editors (Unity CLI, Hub folder, extra folders); installs editors through the
  official Unity CLI (shows the real download size first).
- **SDK Manager**: checks the official SDK ZIP (size, ETag, Last-Modified), downloads with resume, extracts safely,
  identifies the release a project contains, and updates/repairs only SDK-owned folders after a full backup.
- **Packages (UPM only)**: edits `Packages/manifest.json` (keeps unknown keys and order; never touches
  `packages-lock.json`), looks up packages in registries, searches registries that support it, scoped registries,
  Git/local dependencies, automatic manifest snapshots with restore.
- **Backups**: zip backup / verify / restore with a manifest, retention, exclusions (Library, Temp, Logs, obj, .git).
- **Diagnostics**: stale lock file, missing editor, bad manifest, missing SDK files, insecure registry, Git missing.

## What it deliberately does not do
- No VPM and no custom package resolver; Unity's own Package Manager does the resolving.
- No access to the Somnium Space Platform (login, upload) and no rehosting of the SDK.
- No telemetry, no stored credentials. See [docs/SECURITY.md](docs/SECURITY.md).

## Develop
```powershell
cd hub
cargo run --release                         # run the app
cargo test --lib                            # unit tests
cargo clippy --all-targets -- -D warnings
cargo build --release                       # target/release/somnia-hub.exe
# installer (per-user, unsigned; needs NSIS, e.g. the copy cached by Tauri):
cd installer; makensis -DVERSION=0.1.0 somnia-hub.nsi   # -> hub/dist/
```
UI screenshots: set `SOMNIA_SHOT_DIR` (and optionally `SOMNIA_SHOT_PAGES`, `SOMNIA_SHOT_LANG`, `SOMNIA_SHOT_THEME`).

## Docs
[ARCHITECTURE](docs/ARCHITECTURE.md) · [DECISIONS](docs/DECISIONS.md) · [RESEARCH](docs/RESEARCH.md) ·
[TASKS](docs/TASKS.md) · [PROGRESS](docs/PROGRESS.md) · [TEST_RESULTS](docs/TEST_RESULTS.md) ·
[SECURITY](docs/SECURITY.md) · [HANDOFF](docs/HANDOFF.md)

## Status and honesty notes
Test results distinguish mock/synthetic from real Unity/SDK runs in `docs/TEST_RESULTS.md`. Known gaps are listed
there (e.g. real Unity editor install run, private-registry auth, English UI screenshots).

## License
MIT (this project). ALCOM / vrc-get were used only as design references; no code or assets were copied
(vrc-get is MPL-2.0). Somnium SDK and Unity are their owners' property and are not redistributed.

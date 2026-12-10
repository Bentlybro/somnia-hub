# DECISIONS

## D1 (2026-12-08) SDK is a project ZIP, not UPM
Evidence R1. SDK Provider downloads official ZIP (Range/resume, ETag cache), derives version from top folder name. Never rehost.
## D2 No Somnium Platform access (ToS §7.1). App is a local project manager only.
## D3 ALCOM = design reference only (MPL-2.0). Original code; no ALCOM assets/branding.
## D4 Unity access via adapters: Hub-config read / Unity CLI / Hub-headless (3.x only) / disk scan / manual path. Hub 4+ CLI deprecated path not used.
## D5 Unity registry has no search endpoint (probe R5): honest limited search; OpenUPM & npm-style scoped registries use /-/v1/search.
## D6 Project DB: SQLite (rusqlite) in app data dir; settings JSON. Typed IPC via tauri-specta (evaluate), async-command progress/cancel channel pattern.
## D7 Required Unity for SDK 3.2.1 = 6000.3.28f1 (installed here: 6000.3.5f2, 2022.3.22f1 => mismatch warning must show; real-Unity tests need 6000.3.28f1 install = needs user approval/Hub login).
## D8 SDK release in a project = DLL fingerprint lookup (R9); no files written into user projects.
## D9 (2026-12-08) taste-skill applied selectively
Invoked /taste-skill:design-taste-frontend (v2.5.1). It targets company marketing sites (hero dealing, stock photography, gate.mjs pipeline) -> NOT applicable to a desktop tool. Applied: one design system (one button pair, one card style, one radius scale), contrast, keyboard/focus ring + skip link, hover/press layer, reduced-motion, no captions under visuals, no violet, plain copy (no slop words), equal content edges. Not applied: hero/section-per-screen/photography/effects/gate scripts. Re-invoke for every new screen and the final UI review (brief requirement).

## D10 — Native Rust GUI (egui/eframe) replaces Tauri + React (2026-12-09)
User request: rewrite natively in Rust. Toolkit chosen by the user: egui (eframe 0.38). The framework-independent
backend (backup, upm, sdk, fileops, ...) is reused unchanged in the `hub/` crate; only the UI layer was rewritten
(hub/src/ui, service.rs replaces Tauri commands). Fonts are loaded at runtime from the Windows font folder (no font
is redistributed). `app/` (Tauri; since 2026-12-10 kept locally only, not in the repository) is kept as the legacy reference until parity is signed off; its results in
TEST_RESULTS.md are labelled "Tauri build". Consequence: no WebView/CSP surface; release exe ~16 MiB (LTO, strip).

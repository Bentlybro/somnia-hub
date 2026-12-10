# CLAUDE.md — Somnium Space Project Manager (working name: "Somnia Hub")

Goal: ALCOM-like Unity project manager for Somnium Space creators (native Rust: eframe/egui, crate in hub/; legacy Tauri+React prototype kept locally in app/, not committed).
Full requirements: docs/TASKS.md (condensed from the original brief). Resume work from docs/HANDOFF.md. Screenshots of the native UI: SOMNIA_SHOT_DIR/SOMNIA_SHOT_PAGES/SOMNIA_SHOT_LANG/SOMNIA_SHOT_THEME env vars (hub/src/ui/shot.rs).

## Rules (from the brief)
- Implement, test, debug, build; don't stop at plans. No dummy data / dead buttons in finished UI.
- UPM = Unity Package Manager only (no VPM, no custom resolver). Never rewrite packages-lock.json; keep unknown manifest keys.
- UI work must invoke /taste-skill:design-taste-frontend (new screens, changes, final review) and be checked with screenshots.
- Research via imozuru skill when installed; record sources (URL, date, rationale) in docs/RESEARCH.md; reuse prior findings.
- Do NOT publish (GitHub Releases, MS Store), authenticate, elevate, or modify real user projects without explicit permission. Test only on dedicated test projects.
- Keep docs/PROGRESS.md, TASKS.md, HANDOFF.md current; save state before context exceeds ~50%.
- Distinguish mock-tested from real Unity/SDK-tested in docs/TEST_RESULTS.md.

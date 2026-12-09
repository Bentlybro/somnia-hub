# Tasks (status: [ ] todo [~] doing [x] done). Source: user brief (sections 5-17, 20 = completion criteria).
## P3 Foundation
[ ] cargo deps + module skeleton, AppError, logging, settings, SQLite migrations
[ ] task manager + events; download manager (Range/resume/hash/cancel/retry); cache manager
[ ] security: path jail, safe unzip (tests), URL/TLS policy, keyring
[ ] frontend: shell, router, design tokens, i18n ja/en, theme, common components, virtual list
## P4 Features
[ ] Unity discovery (this PC: 2022.3.22f1, 6000.3.5f2; Hub.exe not found) + launch + running detect + install via CLI/Hub
[ ] Projects: list/search/fav/tags/register/scan/drag-drop/rename/copy/move/remove/delete/open; info (version, size, last launch, kind)
[ ] SDK provider: check update, download ZIP, verify, create project, validate, register, launch
[x] UPM: lock-aware manager, registries (app + project), search, add/update/downgrade/remove/reinstall/bulk, plan+rollback, Unity batch resolve (see TEST_RESULTS 2026-12-09)
[ ] Backup/restore (+ pre-change hooks), Diagnostics + autofix
## P5 UI integration + screenshot review (taste-skill) · P6 tests (unit/integration/E2E/security) · P7 refactor · P8 release build (NSIS), README, licenses
## Test needs (real vs mock): real Unity 6000.3.28f1 NOT installed -> install needs user OK; until then UPM/Unity integration tested against 6000.3.5f2 / fixtures and labelled MOCK/PARTIAL.

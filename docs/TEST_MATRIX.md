# TEST_MATRIX
Legend: PASS-real = real Unity/registry/GitHub; PASS-mock = local mock server or temp dir; UNTESTED; N/A.

| Area | Case | Result |
|------|------|--------|
| Project | add missing path / non-Unity folder / a file | PASS-mock (robustness) |
| Project | Japanese, spaced, long (>80 chars) paths: add, dedup, apply, rollback | PASS-mock |
| Project | same project via different spelling is not duplicated | PASS-mock |
| Project | moved / externally deleted: stays listed, ops fail with error, unregister keeps files | PASS-mock |
| Project | permission-denied folder | UNTESTED (needs ACL change on test dir) |
| Project | create from SDK, launch, backup/restore, copy, rename, move | PASS-real earlier (TEST_RESULTS 2026-12-0x) |
| UPM | install/update/downgrade/remove, rollback on bad package, stale hash, open-guard, unreachable registry | PASS-real (Unity 6000.3.28f1) |
| UPM | Git (GitHub, `?path=`), local folder, .tgz | PASS-real |
| UPM | OpenUPM lilToon 2.4.1 incl. scoped registry | PASS-real |
| UPM | corrupt/empty/wrong-typed manifest: error, bytes untouched | PASS-mock |
| UPM | 8 racing applies, same stale hash | PASS-mock (after B1) |
| Registry HTTP | 401/403/404/429/500/503, bad JSON, empty body, closed socket, truncated body, slow server (timeout) | PASS-mock |
| Registry | token not in error text; userinfo/query URL refused | PASS-mock (after B2) |
| Registry | app registries persist across restart, never touch projects | PASS-mock |
| Registry | authenticated private registry with real credentials | UNTESTED (no credentials) |
| Deps | missing dependency: Unity fails with reason, manifest+lock restored | PASS-real |
| Deps | circular local packages; package requiring `unity` 9999.1 | PASS-real: Unity ACCEPTS both (lock Resolved); tool reports Done only because lock agrees |
| Deps | conflicting dependency versions, SDK conflict | UNTESTED with real Unity |
| Secrets | auth listing never returns token/password; userinfo URLs refused | PASS-mock |
| Processes | no Unity/VBCSCompiler left after real runs | PASS-real |
| Process | start time, idle CPU, memory, handles | measured, see PERFORMANCE_REPORT |
| GUI | egui_kittest GUI suite (9 tests) | PASS (in-process, not a real mouse) |
| GUI | real-mouse click-through of installed exe, DPI, dark/light at real scale | UNTESTED (computer-use not granted in this session) |
| Endurance | repeated apply/remove loops, 1000 projects, memory leak | UNTESTED |
| Disk full / write failure | UNTESTED |
| GUI real mouse | Projects list renders, manage button + tooltip, Manage project screen (13 packages, update badges, filters row) | PASS (installed exe, pre-B5 build) |
| GUI real mouse | Update formats.fbx 5.1.6->5.1.7 via plan dialog -> task page progress ("Unity importing") -> Done; manifest and lock on disk both 5.1.7, other packages unchanged | PASS-real |
| GUI real mouse | Banner + disabled actions when Unity has the project open (TestRestored) | PASS-real |
| GUI real mouse | Double-click on Apply | FAIL before B5; PASS-real after fix (new installed build) |
| GUI | dark/light, DPI scaling, narrow window, keyboard-only, restart persistence | UNTESTED by real mouse (kittest + older screenshots only) |
| GUI real mouse | Restart persistence: project list and the earlier fbx 5.1.7 state survive an app restart | PASS-real |
| GUI real | Language switch ja -> en applies immediately and persists across restart | PASS-real |
| GUI real | Theme Light persists across restart; Manage project screen in light theme readable (verified with direct screen capture `testdata/shots-light/live-light-manage.png`) | PASS-real |
| GUI real | Window at ~860 logical px (min) 1140x740 physical: header, filters, table lay out cleanly | PASS-real (`win-1140.png`) |
| GUI real | Window forced to 700x500 physical via Win32 (below the app's min size): header card columns wrap one char per line, buttons overlap | FAIL, below supported min size, see KNOWN_ISSUES |
| GUI real | Keyboard-only navigation, high-DPI other than 132%, Tab order | UNTESTED |
| Endurance (in-process GUI, kittest) | `endurance_navigation_does_not_leak_or_slow_down` (ignored; env ROUNDS/PACE_MS/PAGES): static pages 3000 rounds: +1.4 MB, no slowdown | PASS-mock |
| Endurance | all pages, unpaced, 1500-3000 rounds: RSS +30..85 MB and per-round time up to 5x | FINDING (harness fires navigations faster than background loads finish, so work piles up; not a user-reachable rate) |
| Endurance | all pages, paced 30 ms/page, 400 rounds (2800 navigations): +18 MB (~6 KB per navigation), no slowdown | PASS with caveat, see KNOWN_ISSUES |
| Write failure | Packages folder denied write (icacls): apply errors, manifest unchanged, no temp files, works after permission restored | PASS-mock (robustness) |
| Write failure | Read-only manifest.json: apply errors (PermissionDenied), file intact | PASS-mock |
| Disk full | UNTESTED: needs a size-limited volume (VHD mount needs elevation, not done) |
| Keyboard (kittest) | Tab reaches "New from SDK", Enter opens dialog, Escape closes | PASS-mock (in-process, not a real keyboard) |
| Auth registry (MOCK) | 401 without token; 200 with `Bearer good`; wrong token rejected; token NOT forwarded on a cross-origin redirect | PASS-mock (upm::http_cases) |
| Auth registry (REAL, GitHub Packages) | UNTESTED: needs a personal access token (read:packages) which this assistant must not create or enter; see DEBUG_REPORT |
| Private GitHub repo (REAL, owner's throwaway repo `Yumiiiiiiiiii/somnia-hub-upm-test`, private, tag v1.0.0) | Anonymous validation fails -> app asks for the package name with a private-repo hint (was a misleading "not found: package.json"); Unity then installed it as `source=git` through the machine's own git credentials, lock Resolved; the app never handled a credential | PASS-real (`real_private_github_repo_as_git_package`) |
| i18n after B8 restore | Installed new build; ja and en screenshots of Manage project (installed/add/registries) rendered by the release binary: no raw keys, no missing text, ja/en key parity | PASS (screenshots `testdata/shots-i18n/`; rendered in the headless shot mode, not clicked through the real window: Windows refused to bring the window to the foreground for the automation) |
| GUI real mouse, full flow on the installed exe | Add tab -> Git source -> private repo URL -> private-repo hint + name field -> name typed -> candidate card -> review dialog -> Apply -> Unity resolved (manifest, lock source=git, PackageCache entry) -> Git/local filter shows row -> trash -> review -> Apply -> manifest, lock and PackageCache entry all gone, no Unity process left | PASS-real (test project TestRestored) |
| GUI real mouse | Private repo add again on the newer build: review dialog shows the yellow unverified warning and Apply stays disabled until the acknowledge box is ticked; install OK; Git/local filter row aligned; removal OK (manifest + lock clean) | PASS-real |
| DPI scales | Key controls stay inside the 860x560 pt window at pixels_per_point 1.0, 1.25, 1.5, 2.0, 3.0 (English, Manage project) | PASS-mock after B11 fix; Windows system scale itself was not changed on this PC |
| Real process long-run | 5 min and 30 min idle samples of the installed exe: WS flat (352-353 MB), handles 945-962 without trend, CPU about 0.16 % | PASS (30 min; multi-hour NOT done) |
| GUI real window at the true minimum 860x560 pt (ja), Manage project / Installed | header, filter bar and update buttons all inside the window; package table is only ~1 row tall at this height (scrolls) | PASS-real after B11b; English and the Add/Registries tabs at 860 pt NOT re-checked on the real window |
| GUI real window 860x560 (en): Installed, Add, Registries | all content inside the window, text wraps | PASS-real after B11c |
| GUI headless 860x560: all six main pages | no named control past the right edge | PASS-mock |
| GUI real window 860x560 (ja): SDK Manager, Settings, Downloads | all content inside the window, text wraps (SDK URL row fits) | PASS-real |
| Windows display scale 125% / 150% / 175% (DPI 120/144/168; set via SPI_SETLOGICALDPIOVERRIDE, then restored to 100%), Manage project at the 860 pt minimum, ja | header, filter bar, update buttons, tabs all inside the window, no overlap | PASS-real (200% not reachable: this 1920x1080 display tops out at 175%) |
| OpenUPM end-to-end (real GUI, real network, real Unity 6000.3.28f1, TestRestored, 2026-12-09) | app registry via the "OpenUPM" preset (+ scope com.cysharp) -> connection test OK ("search API available") -> "use in this project" (review dialog) -> manifest scopedRegistries written -> Add tab: registry dropdown lists OpenUPM, search "unitask" returns real results -> detail panel -> add com.cysharp.unitask 2.5.11 -> Unity resolved: manifest + lock (source registry, url https://package.openupm.com) + Library/PackageCache all present -> Installed shows 2.5.11 -> removal of package and of the project registry leaves manifest/lock/PackageCache clean | PASS-real |
| OpenUPM second pass on the fixed build (B13/B14/B15): detail card scrolls into view, Latest filled automatically, registry removal asks first; package + registry removed, manifest/lock/PackageCache clean | PASS-real. NOTE: no automated regression test for these three (egui scroll/dialog flow was checked on the real window only) |
| OpenUPM registered by default (fresh settings: settings.json deleted, first start, 2026-12-09): Registries tab lists OpenUPM (scope com.openupm); Add tab dropdown offers "OpenUPM (app)" without any project change; searching and adding com.cysharp.unitask 2.5.11 shows a review with the registry (narrow scope com.cysharp.unitask) + the package; real Unity resolved it (manifest, lock source registry, PackageCache); package and registry removed, manifest/lock/PackageCache clean | PASS-real. Unit tests: default exists once, a removed default stays removed after restart, existing OpenUPM entry (any URL spelling) not duplicated, an older file with an empty list gets it once |

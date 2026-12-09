# DEBUG_REPORT — final (2026-12-09, updated after the UI review)

Scope: comprehensive debug / quality pass of Somnia Hub (native Rust, UPM manager). Labels: **PASS-real** = real Unity 6000.3.28f1 / real window / real network; **PASS-mock** = in-process, mock server or headless GUI harness; **UNTESTED**.

## Result
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo test`: 76 unit, 15 GUI (+1 ignored endurance), 7 robustness, 1 registries, all pass. 17 further tests are `#[ignore]` (real Unity / endurance; run by hand, see TEST_MATRIX).
- The installed exe (`%LOCALAPPDATA%\Programs\Somnia Hub`) is the final build (unsigned). Nothing was published, released, pushed or authenticated. No real user project was modified; all manifest work was on the test projects under `testdata/`.

## Bugs found and fixed (15 + 1 feature; details and regression tests in BUG_TRACKER)
| Area | IDs |
|---|---|
| Data safety / security | B1 lost update from racing applies; B2/B2b credentials accepted inside registry and auth URLs; B12 partial temp files left after a failed write (not reproduced, fixed by review) |
| Correctness | B3 plan blocked for a registry added in the same batch; B4 duplicate registry URL overwrote silently; B10 unverified Git source not flagged; B15 "Latest" not filled after install |
| GUI | B5 double-click fall-through; B9/B9b long Git spec; B11/B11b/B11c layout at the real 860 pt minimum (header overlap, cut-off filter bar, Add/Registries clipped; earlier "minimum size" checks had used a wider window); B13 detail card out of view; B14 registry removal without confirm |
| Process | B8 an obsolete generator script wiped `i18n_data.rs` (recovered, script disabled) |
| Feature | F1 OpenUPM registered by default (app list only; removal persists) |
| Open | B6 stray Unity launch after one click: **not reproduced**, cause unknown |

## UI final review (details: UI_REVIEW.md)
Done with the taste-skill principles adapted to a desktop tool (its website-only parts and checkers do not apply). Ten findings: **fixed** right edges of tables/cards, one source-pill style, no "Unknown" badge, monospace only for paths/versions (U1 in BUG_TRACKER), one primary action plus a `⋯` row menu per package row, vector nav icons and vector row icon buttons, settings controls for the Unity CLI path and extra editor folders; **removed** the dead `max_concurrent_downloads` setting (old settings files still load); **measured, no change** dark-theme muted contrast (5.3-7.6:1, AA needs 4.5) and the package toolbar at 860 pt (two rows, no overflow). Evidence: headless shots (dark/light, en/ja) and the real window; PASS-mock for the new GUI tests (row menu, settings controls). Checked afterwards on the real window (PASS-real): Unity CLI file picker, version submenu, light-theme icons, English at 860 pt. Still not covered: the extra-editor-folder picker, any visual regression suite.

## Verified
**PASS-real**: GUI update / add / remove end to end with manifest, lock and PackageCache checked; Unity-open guard; private GitHub repo as Git package (via the machine's own git credentials); missing, circular, too-new-Unity dependency cases; **OpenUPM end to end** (preset, connection test, search, add UniTask 2.5.11, Unity resolved, removal clean); ja/en, light/dark, restart persistence; layout at 860x560 on all main pages (ja, and en for Manage project) and at Windows scale 125/150/175 %; 5 min and 30 min idle process samples (memory flat 352 MB, CPU about 0.16 %).
**PASS-mock**: HTTP failure modes (401/403/404/429/5xx, bad JSON, truncated, dropped, slow), token never leaked and never forwarded cross-origin, broken/read-only/denied manifest writes, odd and long paths, concurrent applies, keyboard-only navigation, navigation endurance, headless layout at 5 DPI scales.

## Not verified (cannot be done without the owner or elevation)
- GitHub Packages with a real token (needs a token the owner creates; the app never handles one itself). GitHub Packages is also probably unusable for UPM because it needs `@owner/name` package names (not checked).
- Disk full for real (needs an elevated, size-limited volume).
- 200 % Windows scale (this display tops out at 175 %).
- Multi-hour run and idle run with a project open in Unity; cross-process manifest race (Unity writing at the same moment); non-GitHub Git hosts; mid-download disconnect on a real package.
- No automated regression tests for B13/B14/B15 (checked on the real window only).

## Left for the owner
- Delete the private test repo `Yumiiiiiiiii/somnia-hub-upm-test` on GitHub when it is no longer needed.
- The app-level registry list contains OpenUPM by default (intended).

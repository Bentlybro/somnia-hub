# UI_REVIEW (2026-12-09) — final review of the native UI

Method: the taste-skill principles applied to a desktop tool (one system, plain copy, equal edges, hierarchy, accessibility, no slop). The skill's website-only parts (hero, photographs, shaders, its Chrome checkers and gate) do not apply to an egui window and were not run. Evidence: headless screenshots (`SOMNIA_SHOT_*`, en, dark and light, 1180x760; `testdata/shots-final/`) plus the earlier real-window checks (ja/en, 860-1300 pt, 125-175 %). Review only: nothing was changed in this pass.

## What holds up
- One visual system in both themes: one teal accent, one radius, one button style, one badge style; dark and light have the same structure and readable contrast.
- Plain, noun-first copy, no slop; destructive and risky steps go through one review dialog with explicit warnings.
- Layout survives 860x560 and 125-175 % scale (after B11/B11b/B11c); keyboard-only dialog use was tested.

## Findings (ranked)
1. **Unequal right edges (rule: equal edges).** Tables and cards stop short of the page's right edge while the toolbar above them reaches it: Manage project table ends at x~1080 vs toolbar/header card at 1156; Unity Editors table ends ~985 vs its card 1156; SDK card ~1052 vs its button 1156; Settings card ~950. Each page has its own right edge. Fix: give tables and cards the full available width (or a shared max width used by every page).
2. **Source column is inconsistent.** "Built-in" is a filled pill, "Registry" is plain text; the pill also makes built-in rows taller than registry rows. Use one treatment (pill for all, or text for all) and one row height.
3. **Row actions are heavy.** Up to three controls per row (Update to X, Version..., trash) in 20+ rows; the trash sits on built-in packages too. Suggest: one primary per row (Update only when there is one), Version... and Remove in a row menu.
4. **Navigation icons are weak.** Small Unicode glyphs of uneven size and style; Manage project and Backups look nearly identical. The project list's three icon buttons (star, open, manage) rely on hover tooltips only. Use one consistent icon set with fixed size.
5. **Noise: "Unknown" type pill** on every project whose type cannot be read (2 of 3 here). Show nothing, or a muted dash, when unknown.
6. **Monospace used for plain values** ("Not set" in Settings, the Unity CLI label). Keep monospace for paths, versions and package names only.
7. **Muted text is on the low side in dark theme** (column headers, SDK card labels, helper text); check against 4.5:1 and lift the muted tone a step.
8. **Settings exposes only part of what the app stores.** `unity_cli_path`, `extra_editor_dirs`, `max_concurrent_downloads` exist in the settings file but have no UI (only `show_prerelease` is read). Either add the controls or drop the fields; users cannot add an editor folder from the UI today.
9. **Package toolbar density.** Two toolbar rows (search + 8-way segmented filter, then checkboxes + Check for updates + Update selected/all). Acceptable on a wide window, crowded at 860 pt (it wraps to 3-4 rows). Consider moving the two checkboxes into a filter popover.
10. **Pages are top-loaded with empty space below** (Editors, SDK, Settings, Backups). Fine for a tool; no action needed unless more content is added.

## Not covered
No automated UI regression for visual issues (only layout-containment tests); the Add and Registries tabs were reviewed on the real window earlier, not re-shot in this pass; screen-reader behaviour beyond the accesskit labels the tests rely on was not tested.

## Follow-up (same day): findings 1, 2, 5, 6 fixed
- **1 right edges**: striped tables (Manage project, Unity Editors) now stretch to the page's right edge via a spacer column learned from the previous frame (`widgets::stretch_begin/finish`); the SDK card no longer has an 820 pt cap, so it meets the header button's edge. Settings keeps its 720 pt form width (nothing sits on its right edge); Add/Registries keep 820 pt for form readability.
- **2 source column**: every source is a pill (registry neutral, others accent): one treatment, one row height.
- **5 unknown type**: no badge; a muted dash in the project list, nothing in the project header.
- **6 monospace**: "Not set" is plain muted text; monospace stays for paths.
- Verified on headless shots (en, dark and light, `testdata/shots-final/after-*`) and on the real window (ja, Manage project: table reaches the toolbar's right edge, uniform pills, no Unknown badge). clippy clean, all tests pass.
- Still open (design decisions): 3 row actions, 4 navigation icons, 7 dark muted contrast, 8 missing settings controls, 9 toolbar density at 860 pt.

## Follow-up 2: finding 3 (row actions) fixed
- Each package row now shows at most one obvious action ("Update to X") plus one `⋯` row menu holding "Version…" (submenu, scrollable, honours the pre-release filter) and "Remove" (red). Built-in rows keep only the menu. The trash icon and the in-row version combo box are gone.
- Remove still opens the review dialog (never removes at once). New GUI test `row_menu_holds_remove_and_goes_through_the_review_dialog` (mock-tested; the version submenu was not exercised by a test). New i18n key `pkg.rowMore` (ja/en). The menu button's accessible name is "More actions".
- clippy clean, all tests pass (75 unit, 14 GUI, 7 robustness, 1 registries); installed build updated.
- Still open: 4 nav icons, 7 dark muted contrast, 8 missing settings controls, 9 toolbar density.

## Follow-up 3: finding 8 (settings) fixed
- Settings has a new "Unity" card: Unity CLI path (Browse / "Use automatic", warns if the file is missing) and extra editor folders (add, remove, warns if a folder is missing). Changing either reloads the Unity Editors page at once. i18n ja/en added; GUI test `settings_has_unity_cli_and_editor_folder_controls` (mock). Not exercised: the native file/folder pickers (rfd dialogs) and a real extra editor folder.
- `max_concurrent_downloads` is stored but read nowhere, so no control was added (a dead setting would be a dead control). Either wire it into the downloader or remove the field: owner's call.
- Still open: 4 nav icons, 7 dark muted contrast, 9 toolbar density.

## Follow-up 4: `max_concurrent_downloads` removed
- The field was read nowhere in the native app, so it was deleted from `hub/src/settings.rs` (an old settings.json that still contains it loads fine: unit test `settings_file_with_a_removed_field_still_loads`). The legacy Tauri app in `app/` is untouched.

## Follow-up 5: findings 4 and 7
- **4 nav icons**: the six nav icons and the settings icon are now drawn as vectors (one 16 px box, 1.5 px stroke: tiles, editor window, cube, sliders, archive box, download tray, gear) instead of mixed font glyphs; Manage project and Backups are clearly different now. Checked on dark and light shots (`testdata/shots-final/nav-*`). Not changed: the project list's star/play/manage icon buttons (still glyphs with tooltips).
- **7 dark muted contrast**: measured, not an issue. Muted text is 6.1-7.6:1 on the dark panels and 5.3-6.2:1 on the light ones (WCAG AA needs 4.5:1). No change.
- Still open: 9 (package toolbar density at 860 pt), the project-list row icons.

## Follow-up 6: row icon buttons
- `widgets::icon_button` draws star (outline/filled, amber when favourite), play, manage list, check, restore, trash and close as vectors in the nav style; hover tint, disabled dimming, hand cursor. Its tooltip is now also the accessible name ("Favorite", "Restore…", "Remove"), where it used to be the symbol itself. Side effect: the project list's manage button is named "Manage project" like the nav item, so GUI tests pick the nav item with `query_all(..).next()`; tests for the star and restore buttons were updated to the new names.
- Verified on dark shots (Projects, Backups). clippy clean; 75 unit + 15 GUI + 7 robustness + 1 registries pass. GUI tests can time out when run under heavy CPU load (seen once during a parallel build), they pass on rerun.
- Still open: 9 (package toolbar density at 860 pt).

## Follow-up 7: finding 9 (package toolbar at 860 pt) — checked, no change
- Real window at about 860 pt wide (ja, Manage project): the toolbar is the same two tidy rows as at full width (search + filter control; checkboxes + Check for updates + Update selected/all). No overflow, no extra wrapping, the table fits. The "3-4 rows" in the first review was an estimate from the earlier wrapping fixes, not what the current build does, so nothing was moved into a popover (that would hide filter state for no gain).
- Not re-shot at 860 pt in English (longer labels); the layout-containment tests (`key_controls_stay_inside_the_minimum_window_at_every_dpi_scale`, `every_page_fits_the_minimum_window_width`) cover English at the minimum window.
- All ten findings are now fixed, measured as non-issues or recorded: see the follow-ups above. Window was resized for the check; the installed app is unchanged.

## Follow-up 8: leftover checks (2026-12-09, PASS-real unless noted)
- **Light theme icons**: shots of Projects and Backups (en, light): star, play, list, check, restore, trash, and the nav icons are clear and evenly sized.
- **Version submenu** (real window, about 860 pt, ja): the row menu opens with "Version…" and "Remove"; the submenu lists the registry versions in a scrolling list with the current one highlighted. No version was selected (that would edit the test project).
- **Unity CLI picker**: the native picker opens with the unity (*.exe) filter; choosing the real `unity.exe` shows the path with "Use automatic", and the Unity Editors page shows the new CLI path and still lists all four editors; "Use automatic" wrote `unity_cli_path: null` back to settings.json.
- **English at about 860 pt** (real window, Manage project): fits, no overflow, two toolbar rows. Language was set back to Auto afterwards (checked in settings.json).
- Not done: the extra-editor-folder picker (same dialog type, not exercised), a real extra editor folder, light theme on the real window.

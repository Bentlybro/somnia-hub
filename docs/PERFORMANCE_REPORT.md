# PERFORMANCE_REPORT
2026-12-09, release build, Windows 11, empty data dir, single run (no statistics).

| Metric | Value |
|--------|-------|
| Time to first window | ~450 ms |
| Idle CPU (10 s after 5 s settle) | 0 ms CPU time (no busy repaint, no polling while idle) |
| Working set at idle | 284 MB |
| Handles / threads | 890 / 78 |
| Residual Unity processes after run | none |

Not measured: package list with hundreds of rows, 1000 registered projects, endurance loops, leak trend. 284 MB for an empty app is high for egui; the cause (GPU backend / font atlas) is not investigated, so no optimisation was made.

## Endurance (in-process, 2026-12-09)
See TEST_MATRIX. Paced navigation: +18 MB over 2800 navigations, no per-round slowdown. Unpaced navigation shows queue build-up (up to 5x slower after 3000 rounds), an artifact of firing clicks faster than loads complete. Real exe: idle CPU 0 ms/10 s, handles 877-890 across restarts.

## Real process, 5 minutes on the Manage project screen (installed exe, 2026-12-09, `testdata/perf-sample.csv`)
Working set flat at 349 MB (no growth over 300 s); handles 947-954 (+7 within the run, flat at the end); threads 68-70; CPU time 609 ms over 300 s (about 0.2 %, no busy loop). The first-start figure of 284 MB rose to 349 MB after an hour of GUI use with Unity runs; not investigated. A multi-hour run was not done.

The 30-minute idle sample (testdata/perf-sample-30min.csv) was stopped at about 8.5 minutes and is NOT a valid idle measurement: the GUI was used for the OpenUPM test during it (CPU time rose to ~3.4 s). Only the earlier 5-minute idle sample stands. A real multi-hour/idle run is still open.

## Real process, 30 minutes idle (installed exe, 2026-12-09, `testdata/perf-idle-30min.csv`)
No interaction with the Hub during the run (Manage project page open, window not minimised). Working set 352-353 MB for the whole run (no growth); handles 945-962 (start 948, end 945, no upward trend); threads 67-68; CPU time 2.9 s over 1800 s = about 0.16 % of one core, linear (no spikes, no busy loop). The idle run is the stand-in for the earlier invalid sample. Still open: a multi-hour run and a run with a project open in Unity.

# DEBUG_PLAN
Cycle: baseline (build/clippy/tests) -> abnormal project states -> registry/HTTP failures + secret leakage -> process metrics -> fix with regression test -> repeat.
Done this round: baseline green (67 unit, 9 GUI); robustness suite (5); HTTP failure suite (4); release metrics; B1, B2 fixed.
Next: real-mouse GUI pass (needs computer-use grant), dependency edge cases on real Unity, endurance loop, disk-full / ACL tests, log masking review of diagnostics report.

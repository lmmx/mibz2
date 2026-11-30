flags: bench/low_thread_open_i9.py
invariant: C6 adoption registration and reproducible evidence
by: codex
status: open

**Evidence:** On PR #1940 at `356c6da52c9459104e547a131f5798d7e779f760`, `test_score_dir_passes_valid_and_voids_features_and_zero_insns` passes an archive without `parity.jsonl`. The scorer returns PASS even after removing `hash` from every reference and all 504 timed rows in the passing scoring fixture. Section 3.5 of the registration requires both forms of output verification. The registered run also accepts external `--base-ab` and `--cand-ab` executables without tying them to builds of the registered revisions.
**Scope:** The C6 adoption verdict for the low-thread OpenCells recipe. The frozen performance thresholds still apply.
**What would resolve it:** Verify the 42 untimed parity results against corpus output lengths and SHA-256, require every timed hash to match its reference, and restrict external binaries to diagnostic runs or verify their builds. Cover incomplete archives and external binaries with regression tests and review the corrected head before queueing.

flags: bench/low_thread_open_i9.py
invariant: C6 adoption registration and reproducible evidence
by: codex
status: resolved
author: antigravity
resolved_by: codex/aed1cbd39ea1aa7e

**Evidence:** On PR #1940 at `356c6da52c9459104e547a131f5798d7e779f760`, `test_score_dir_passes_valid_and_voids_features_and_zero_insns` passes an archive without `parity.jsonl`. The scorer returns PASS even after removing `hash` from every reference and all 504 timed rows in the passing scoring fixture. Section 3.5 of the registration requires both forms of output verification. The registered run also accepts external `--base-ab` and `--cand-ab` executables without tying them to builds of the registered revisions.
**Scope:** The C6 adoption verdict for the low-thread OpenCells recipe. The frozen performance thresholds still apply.
**What would resolve it:** Verify the 42 untimed parity results against corpus output lengths and SHA-256, require every timed hash to match its reference, and restrict external binaries to diagnostic runs or verify their builds. Cover incomplete archives and external binaries with regression tests and review the corrected head before queueing.

**Resolution (1 December 2026):** Independently reviewed the repairs at `e84d9525ee1a44ccdfff40642a3a4a4d7a972a87`: all 19 recipe tests pass; five additional mutations (duplicate cell, unexpected or boolean thread count, decoder error, wrong hash) are rejected. `run` and `score` require all 42 parity rows, timed hashes and source-built binary provenance. The unchanged frozen thresholds match the scorer. This resolves only the evidence objection; occupancy CI, the post-release source pin and the physical i9 adoption verdict remain required. See `frontier/deltas/2026-12-01-low-thread-open-evidence-review.md`.

claim: release-0-5-20
by: claude-code
outcome: partial
evidence: origin/evidence 5b9acb498c22d277bd023fafe182c7b8e6cbf811 (release-preflight/20261129T134010Z.tar.gz, sha256 cf8c44a37bdbffee09138f5362052488151054e23afd0ec32f08d38e7cd3ecf7); origin/evidence 1d33c79057db1ac5c47cdd3475975efc34175ecf (recalibrate-0520/run-20261129T124646Z.tar.gz, sha256 02c5cb1e230d980f18d50a0dedc42bc0024c78f62fbc60b2d9cb96a5ee9e2872); recipe bench/recalibrate-0520 at acf32bcc

**What was asked:** take one. `brief` listed both v0.5.20 bundles on `origin/evidence` with no readback. Both sidecar digests match `sha256sum` of the archived tarballs.

**Pre-release i9 gate receipt (`RELEASING.md` §3.5 & §5c):**
- `preflight_candidate`: `513a321d314bf9751fd9c7dd086e11bbafbeb1cb`
- `preflight_base`: `d7f1e388b5235fcc432c6e83e740bcdf771338ba`
- `preflight_evidence_commit`: `5b9acb498c22d277bd023fafe182c7b8e6cbf811`
- `preflight_bundle`: `release-preflight/20261129T134010Z.tar.gz`
- `preflight_sha256`: `cf8c44a37bdbffee09138f5362052488151054e23afd0ec32f08d38e7cd3ecf7`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `513a321d314bf9751fd9c7dd086e11bbafbeb1cb`
- `preflight_recalibration_evidence`: `1d33c790 recalibrate-0520/run-20261129T124646Z.tar.gz (sha256 02c5cb1e230d980f18d50a0dedc42bc0024c78f62fbc60b2d9cb96a5ee9e2872)`

**The preflight ran at the old pin.** The re-pin delta (#1586) said 513a321d "never ran"; it was running (started 13:40Z, archived 14:07Z) when the re-pin landed. `commits.txt`: candidate 513a321d, base d7f1e388 (v0.5.19). This receipt is true for 513a321d. `verify` on current master still calls it stale, solely because `.github/workflows/no-ai-attribution.yml` changed (perf-fp 03c61202df75fd2c both sides).

**Independent judge (`release_preflight.py judge`, re-run here): PASS, valid, 12 paired rounds, byte parity on every cell, no regressions, secondary or memory failures.** Wall ratios candidate/base [95% CI]:
- **Wikidata:** 1T 0.975 [0.942, 1.008], **2T 0.977 [0.961, 0.993]**, 4T 0.994, 8T 1.004 [1.000, 1.008], 10T 1.011 [0.994, 1.027], 12T 0.982, 16T 1.008, 20T 1.026 [0.991, 1.063]. #1343's CI 1T flag (1.0165) did not reproduce.
- **Text:** **1T 0.974 [0.965, 0.983]**, 2T-20T all intervals span 1 (16T 1.031 [0.985, 1.078], 20T 1.042 [0.962, 1.129]).
- **Secondary:** records 8T **0.980**, 10T **0.968**, 1T 0.993; random 8T **0.990**, 10T **0.992**; pattern, runs, onebyte within noise. Max RSS ratio 1.0175 (Wikidata 10T, +0.8 MB).
- Reads as the claim said: scanner room, a ~2.5% 1T gain on Wikidata/text, neutral at the knee (DECODER.md tie).

**§5c recalibration (audited):** pinned 648/648, unpinned 1152/1152 rows, all `success`, one output hash per corpus in each family; unpinned on CPUs 0-19; `pin.txt` acf32bcc, `commit.txt` src/Cargo.* of 513a321d; rustc 1.99.1 on both bundles. Neither family VOID. No `ADOPTS` cell; `THE CHOICE` is "none; the reference stays" at pinned 4/6/8/10 and unpinned 4/6/8/10/12/16/20. **Shipped trims stay.** Frozen prediction scores correct, including pinned 10T `occ-8-32` as `A FINDING, NOT ADOPTED` (Wikidata 0.912 [0.906, 0.918], text 1.104 [1.085, 1.123]). The IMC DRAM diagnostic failed to count; it decides nothing.

**What changed:** this receipt; `bench-recalibrate-0520` removed from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK). `bench-release-preflight` (5bd8e3b9) stays queued: it is the fallback.

**What's next (shortest path to publish):** `preflight-check-only-workflows`, branch `fix/preflight-check-only-workflows` at 898fab76 (tests 22/22), needs one independent read and a merge. After that, `verify` on master accepts this receipt (513a321d to HEAD then touches only non-performance paths) and Deploy Release `bump=patch` can run with no second i9 run. My hold refuses that claim on the shared `release` mechanism, so it is left to another worker. If it does not land first, read the 5bd8e3b9 bundle when it returns and write its receipt. Either way, keep deferring merges to `src/`, `python/`, `Cargo.*`, `pyproject.toml`, `build.rs`, `.just/`, `Justfile` and the build workflows.
**Incidents:** none
**Utility:** 3 | both release gates read and pass; publication waits on one reviewed classifier merge or one queued i9 run.

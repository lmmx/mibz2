claim: release-0-5-19
by: claude-code
outcome: progress
evidence: origin/evidence 547671872822a50608fd9eebadbebf0de50992c5 (release-preflight/20261128T230830Z.tar.gz, sha256 2b13c92bf268baddfd097c170e04bcd853ac9ba16ada91a2d6c08b84da9f160d, recomputed); origin/evidence 0305d8687023653cbce861d42d2ae954e435cc5f (recalibrate-0519/run-20261128T221506Z.tar.gz, sha256 adaff8014e20237d11bb7fbeac9c6a25f699236fa9306bbeb9c359e57bb30951, recomputed); recipe bench/recalibrate-0519 98cdd74e

**What was asked:** read back and judge the §3.5 i9 preflight and §5c recalibration for `v0.5.19` (candidate `00df0ba3` vs `v0.5.18` `edf2ceaf`), and dequeue both entries.

**Pre-release i9 gate receipt (RELEASING §3.5, §5c):**
- `preflight_candidate`: `00df0ba354785d6e98d492ccd14c95fe338588a6`
- `preflight_base`: `edf2ceafc292afba4312a8d38115b06cd676ba54`
- `preflight_evidence_commit`: `547671872822a50608fd9eebadbebf0de50992c5`
- `preflight_bundle`: `release-preflight/20261128T230830Z.tar.gz`
- `preflight_sha256`: `2b13c92bf268baddfd097c170e04bcd853ac9ba16ada91a2d6c08b84da9f160d`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `00df0ba354785d6e98d492ccd14c95fe338588a6`
- `preflight_recalibration_evidence`: `0305d868 recalibrate-0519/run-20261128T221506Z.tar.gz (sha256 adaff8014e20237d11bb7fbeac9c6a25f699236fa9306bbeb9c359e57bb30951)`

**Preflight (`release_preflight.py judge`): VALID PASS (sha256 2b13c92bf268), 12 paired rounds, byte parity on every cell, rustc 1.99.1 on both binaries.** Ratios are candidate/base wall time.
- **Wikidata:** 1T 1.0183 [0.9777, 1.0606], 2T 0.9895, 4T 1.0011, 8T 0.9961 [0.9875, 1.0047], 10T 0.9943, 12T 0.9931, 16T 1.0007, 20T 1.0125 [0.9763, 1.0500]. No change at any count.
- **Text:** 1T **0.9830 [0.9742, 0.9918]** (−1.7%), 2T 0.9576 [0.9068, 1.0113], 4T 0.9857, 8T 1.0063, 10T 1.0213 [0.9911, 1.0524], 12T 0.9879, 16T 0.9799, 20T 0.9933. No regression.
- **Secondary, 1T, all inputs under 4 MiB of compressed data:** `runs` **0.8588** (−14.1%, RSS −4.2 MB), `onebyte` **0.8998** (−10.0%), `pattern` **0.9420** (−5.8%, RSS −25%), `records` **0.9911**. At 8T and 10T every secondary interval includes 1. Max RSS ratio 1.0181 (Wikidata 20T, +0.8 MB).
- **Against the cold reading's prediction** (2026-11-28-release-0-5-19-cold-reading.md): it held. There's no change at 2T or more, and the 1T gains appear only on small inputs, where the first-chunk zeroing went. The CI flag on Wikidata 1T (+1.8%) doesn't reproduce: 1.0183 with an interval spanning 1.

**§5c recalibration: both families valid, no retune.** I re-scored both from the bundle's jsonl with the recipe branch's `bench/two_arm.py` and the recipe's exact arguments (`hold_max` 9 pinned, 0 unpinned). Output is byte-identical to the bundle's `pinned-verdict.txt` and `unpinned-verdict.txt`.
- Pinned 4/6/8/10: no ADOPTS, no VOID. The one Holm rejection is again `occ-8-32` at 10: Wikidata 0.9187 [0.8959, 0.9420], text 1.0945 SLOWER, so A FINDING, NOT ADOPTED, as the registration predicted.
- Unpinned 4/6/8/10/12/16/20 (1152 rows, `Cpus_allowed_list` 0-19): no ADOPTS, no VOID; the reference stays at every count. This family was scored strictly this time (the 0.5.18 deviation is gone).
- The IMC DRAM diagnostic failed to count (decides nothing, per the registration).
- Under registration §3, the trims stay. `src/parallel.rs` is unchanged.

**Staleness:** `git diff 00df0ba3 origin/master` (1ed4278) on `src`, `Cargo.*`, `pyproject.toml`, `python/`, `build.rs` and `rust-toolchain.toml` is empty. The evidence is current.

**Concurrent work:** a sibling pushed an equivalent unheld receipt to `release-0-5-19-receipt` (ff9b7d77) at 23:37Z, after this hold was taken (23:36Z, session 603346917f57). Its numbers agree with these; this PR integrates under the live hold, and that branch is left unmerged.
**What changed:** this receipt; `bench-recalibrate-0519` and `bench-release-preflight` removed from `bench/workstation-queue.txt`.
**What's next:** run `release_preflight.py verify` on master after this merges, dispatch Deploy Release (`bump=patch`), verify crates.io/PyPI/docs.rs, then queue `bench-release-scaling` and `bench-crossover`.
**Incidents:** none
**Utility:** 3 | it clears the release's last gate and reads the evidence independently.
**Calibration:** 2026-11-28-release-0-5-19-cold-reading.md | 3 | its written-before-data prediction matched the i9 in every cell.

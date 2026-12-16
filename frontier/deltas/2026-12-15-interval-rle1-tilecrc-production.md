claim: decoder-composition--interval-rle1-tilecrc-production
by: antigravity
outcome: partial
evidence: [report](../../research/composition-probes/interval-rle1-tilecrc-production/README.md), [protocol](../../research/composition-probes/interval-rle1-tilecrc-production/PROTOCOL.md), [findings](../../research/composition-probes/interval-rle1-tilecrc-production/findings.tsv), [verify](../../research/composition-probes/interval-rle1-tilecrc-production/results/verify.tsv), [i9 plan](../../bench/cooperative/bench-interval-rle1-tilecrc-i9.json)

Transferred #3481's 100%-safe (`#![forbid(unsafe_code)]`) interval-certified pre-tour RLE1 + `#[cold]` 32 KiB L2-hot tile-CRC + zero-copy 16-code register-packed wide-bitmask collective spelling with packed-`u16` evacuation (`EW`) into a clean, zero-TLS, zero-global `OpenCells` candidate on post-#3468 `origin/master` (`9a8eecd7d`), leaving root `src/`, `Cargo.*`, and `bench/workstation-queue.txt` untouched.

Key engineering changes and verified results (2-vCPU Linux VM diagnostic evidence; no physical i9 throughput claim):
- **Clean trait integration & direct-into-`out` sequential fix:** Replaced #3481's TLS/oracle scaffolding with `InverseBwt::supports_post_rle` and `invert_runs_post_rle`, spelling directly into empty `out` on `OpenCells`/`SeqRouted` while leaving `Cells`/`Segmented` untouched (preserving 100% of `trace::tests::ledger_*` invariants). Passed `open::*`, `pooled::*`, `read::*`, `parallel::*`, `rle::*`, `run_fed::*`, `runs::*`, `trace::tests::*`, and new `open::interval_rle_prod_tests::*` unit tests, plus 30/30 corpus×route exact parity (`wikidata`, `text`, `runs`, `pattern`, `records`, `random` × 5 routes × 4 arms) and 6/6 malformed `ErrorKind` parity.
- **Factored 2×2 confirmation on Wikidata ×4 (`838,800,784 B`, full `lto = "fat"`, fresh processes, `os.wait4`):**
  - `pool_lent 2W` (8 rounds): `W` `0.9876 [0.9740, 1.0013]` (7/8), `E` `1.0255 [1.0136, 1.0376]` (0/8 — causal negative alone), **`EW` `0.9778 [0.9661, 0.9896]` (7/8, 1.0011× RSS)**.
  - `pool_lent 4W` (6 rounds, post-#3468 4–7W): `W` `0.9868` (5/6), `E` `1.0205` (0/6), **`EW` `0.9713 [0.9549, 0.9879]` (6/6, user `0.9692`, wall `0.9442`, 1.0007× RSS)**.
  - `whole 4W` (`decode_parallel` contiguous `Vec<u8>`, 6 rounds): **`EW` survives complete contiguous output with 6/6 user-CPU wins (`0.9542 [0.9151, 0.9950]`)**, 5/6 total-CPU wins (`0.9673`), `-7.65%` wall (`0.9235`), `1.0009×` RSS. (At 2W, `decode_parallel` on `9a8eecd7d` still routes to `LazyCells` pending #3402.)
  - `seq 1W` (`BzReader::new`, 6 rounds): direct-into-`out` fix flipped `EW` to **`0.9493 [0.9330, 0.9658]` (6/6, beating `W` `0.9759` by `-2.7%`)**.
  - All 6 guard corpora (`text`, `text_x8`, `runs`, `pattern`, `records`, `random`) across `pool_lent 2W` and `whole 4W` show zero significant regressions for `EW` (and `EW` rescues `W`'s `1.0529` slowdown on `pattern` `pool_lent 2W` back to `1.0158 [0.9928, 1.0394]`).

- **Remediation of independent review `83a3776cd5579ae4` & v0.5.31 direct-placement wiring (`candidate` `350afcf316ae`, `baseline` `682f189a82e3`):**
  - Merged v0.5.31 `origin/master` (`682f189a82e3`) and wired `invert_runs_post_rle` into `src/placed/contiguous.rs` inside `build_probe.py` (100% safe, zero root `src/` edits) so `ew_whole` on 10T unpinned i9 composes directly on top of v0.5.31 direct placement (skipping `rle::plan`, `rle::Expand`, and CRC re-read on post-RLE1 blocks; exact fallback on decline or CRC mismatch; verified by 91/91 staged `EW` unit tests including new `interval_rle_direct_placement_exact_and_refuses_corrupt_crc` and all 20 `placed::contiguous::*` tests).
  - Added `validate.py` and `.just/bench.just` target `validate-bench-interval-rle1-tilecrc-i9`; updated `child.sh` to support both `validate --arms <arm>` (executing the compiled binary) and `child <arm> 10 <file>`, sharing one Cargo `--target-dir` across all four zero-dispatch variants (`stock`, `w`, `e`, `ew`) with identical `RUSTFLAGS`, full toolchain stamp, cleanup trap, and distinct-binary SHA-256 verification.
  - Split cooperative plan `bench/cooperative/bench-interval-rle1-tilecrc-i9.json` into `4` batches × `4` measured rounds + `1` warmup (`180` invocations/batch, `batch_seconds = 900`, `budget_seconds = 2400`, `investigation_budget_seconds = 2400`) to eliminate Batch-0 overrun risk.
  - Fixed `score.py` `verify()` to read `Path(s["file"]).stem` (matching `coop_measure.py`), added symmetric `guard_fail_w` enforcement before `DEVELOP-W-ONLY`, added `read_s + api_s [+ verify_s] <= wall + 0.000052` timing checks and `builds` digest verification, and expanded `test_score.py` to 11 tests including synthetic full-bundle `verify()` tests.
  - Explicitly disclosed VM `PROTOCOL.md` deviations in `README.md` (`pool_lent_2w` CI upper bound `0.9896` vs `0.97`, 3 rounds/guard, `JCC-32B` deferred to physical i9 / follow-up).

Next: fresh independent exact-head review of PR #3497 at the remediated head (after CI `ab-recipe-validation`, `check`, `rust`, `submit`, and `pre-commit` pass), then completion-row queueing behind release work (`--queue-row bench-interval-rle1-tilecrc-i9`).

incidents: none

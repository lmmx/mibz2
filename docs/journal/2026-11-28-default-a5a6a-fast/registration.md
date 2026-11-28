# Default `OpenCells` `A5 + A6a` (`Slot8` + lazy `thin[a]` + guarded `1008/1024` `OutQ16`): i9-10900K adoption run against its master parent (registration)

*Drafted 28 November 2026, before any workstation data, under the claim [`default-a5a6a-fast-build`](../../../frontier/claims/default-a5a6a-fast-build.toml). This is an adoption registration (RULES C6). It decides whether the safe-Rust default `OpenCells` `A6a` redesign merges into the shipped default decoder, so one independent review by an agent other than its author is required before its ready tag is set. C2 is never relaxed after the data is seen. The VM exploration numbers in [`docs/notebook/2026-11-28-default-a5a6a-dissection.md`](../../notebook/2026-11-28-default-a5a6a-dissection.md) are motivation and sizing only, not i9 adoption evidence.*

## 1. What is compared

- **Candidate:** the ready-tagged commit of this registration's PR — `BASE` plus the four files `src/open.rs`, `src/open/checks.rs`, `src/open/outq.rs`, and `src/runs.rs`, with `#![forbid(unsafe_code)]` preserved in `src/open.rs` and `src/open/outq.rs`, **zero new `unsafe`** anywhere, and **0 B extra per-worker heap**:
  1. Default `OutQ16` switched from unguarded `512/512` (`417,041` `push_slow` calls on Wikidata) to guarded `1008/1024` (`40,597` calls = `10.3x` fewer, `0` overflow chunks across all 233 Wikidata Open blocks).
  2. Split-borrowed stack-resident 8-byte `Slot8 { cur, end }` (`2 KiB`) and cold `OutQMeta`, hoisting `out.ptr`/`out.len()`, `slots`, and `m` in registers with zero stack reloads in the hot thin-run loop and `0` `vzeroupper` / `0` `ymm` in `push_slow`.
  3. Lazy `thin[a]` derivation (`thin[a] == meta.cap_thin[a] - ((slots[a].end - slots[a].cur) >> 1)`) at thick strips, epoch cuts, and end of Pass 1, eliminating all `14,386,581` random `thin[a] += w` read-modify-writes from the hot thin-run loop.
  4. Zero-hot-loop-instruction `Runs::injective` flag in `src/runs.rs`, dispatching `construct_first_slot8` / `process_chunk_slot8` with 256-record batch-hoisted `NO_MARK` / `NO_EPOCH` and outlined `#[cold] take_thick` (which unconditionally checks marked row `p` so `127`-record merges straddling `BATCH = 256` never miss `p`).
- **Control:** `BASE = a5b51da269c11b028a614dfd3faa82c3feb92b47`, `origin/master` when this registration was drafted (to be re-pinned before any ready tag if `master` moves).
- **Source isolation (VOID on mismatch):** the recipe refuses to run unless the checkout has no tracked modifications and the exact diff between `BASE` and `HEAD` under `src/`, `examples/`, `benches/`, `Cargo.toml`, `Cargo.lock`, and `build.rs` is `("src/open.rs", "src/open/checks.rs", "src/open/outq.rs", "src/runs.rs")`. Shallow (`--depth 1`) checkouts fetch `BASE` at depth 1 and record `shallow: true, ancestry_checked: null`; full checkouts additionally verify `git merge-base --is-ancestor BASE HEAD`. The control is built in a detached `git worktree` at `BASE` (kept alive until `finally:`) into an isolated `CARGO_TARGET_DIR`, and the candidate is built from `HEAD` into a separate isolated `CARGO_TARGET_DIR`.
- **Arms:**
  - `k = 1`: `ab`'s `mibz2-workers-lazy` — the production `OpenCells` worker path isolated at 1 worker (because `ab`'s `mibz2` at `threads = 1` runs single-threaded `Cells` and never invokes `OpenCells`).
  - `k >= 2` (`k = 6, 8, 10` on Wikidata; `k = 8` on guards): `ab`'s `mibz2` — the shipped multi-worker default decoder.

## 2. Correctness, identity, and environment prerequisites (VOID if any fails; never STOP)

- **Before this run:** green `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (default, `forward-anchor-lanes`, `mtf-fold`, `trace`), full unit & integration test suites, Miri (`0` UB, including `miri_slot8_default_a6a_parity_and_batch_straddle_mark`), and 28/28 `AB_SHA256=1` parity vs C `libbzip2`.
- **On the workstation, the run is VOID if any of these fails:**
  - **Exact output:** untimed `AB_SHA256=1` parity vs C `libbzip2` (`bz2.open`) on every cell in both arms before timing; size and 64-bit hash verified on every timed sample.
  - **Distinct binaries:** `base_ab.sha256 != cand_ab.sha256`, archived in `binaries.json`.
  - **Codegen identity & disassembly hygiene (`nm -C` / `objdump -dC`):** `cand_ab` contains `process_chunk_slot8`, `take_thick`, and `OutQMeta` `push_slow` with **0 `vzeroupper`** and **0 `ymm`** registers in each; `base_ab` contains no `process_chunk_slot8`. All disassemblies and counts are archived in `identity.json` and `*.asm`.
  - **Host & toolchain:** unrestricted 10-core / 20-CPU `i9-10900K`, no cgroup CPU quota (`check_no_quota` supporting both scalar and dict `ab env --facts` shapes, enforced live and on `score`), Rust `1.99.1`, zero ambient `RUSTFLAGS` / `CARGO_BUILD_RUSTFLAGS` / `CARGO_ENCODED_RUSTFLAGS` / `CARGO_PROFILE_RELEASE_*` overrides, clean tracked tree, and registered provenance (`smoke = false`, `rounds = 16`, `settle_s = "2"`, `prespin_ms = 100`, exact cell grid).

## 3. Grid

- **Pairing:** `ab run --arms <arm>,<arm>@<cand>`, fresh process per sample, `--settle 2` (2 s settle per i9 clock-mode verdict `d5658cfb`), `--max-busy 1.5`, `--prespin 100`, `--pin` on core 0's first CPU, `--machine-state` counters. **16 paired rounds** with alternating arm order (8 base-first, 8 cand-first).
- **Wikidata ×4** (`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`): `k = 1` (`mibz2-workers-lazy`) and `k = 6, 8, 10` (`mibz2`).
- **Guard corpora (`ab gen` at scale 4):** `text` (primary), plus `records`, `random`, `runs`, `pattern`, and `onebyte` (secondary), each at `k = 1` (`mibz2-workers-lazy`) and `k = 8` (`mibz2`).
- **Size:** 16 cells × 16 paired rounds = 512 timed processes (~20–25 minutes on i9-10900K, under `PERFORMANCE-POLICY.md` §4a's 30-minute threshold).
- **Prediction (not part of the rule):** `docs/notebook/2026-11-28-default-a5a6a-dissection.md` measured `-36.1%..-39.1%` on `A6a` and `-5.68%..-10.01%` 1W / `-7.32%..-8.43%` 8W whole-decoder Wikidata CPU on VM; on the worker-bound physical i9-10900K (`7de09bdf`), expected wall-time cut is `~5–8%` on `wikidata/1` (`ratio ~0.92–0.95`) and `~4–7%` on `wikidata/6,8,10` (`ratio ~0.93–0.96`), with flat guards (`0.985–1.015`) and zero per-worker heap change (`k = 1` RSS paired GM `~1.000x`).

## 4. Decision (frozen)

For every cell, the wall-time statistic is the paired geometric-mean ratio `cand / base` with its 95% t-interval (`mtf_fold.paired_ratio_ci`), and the memory statistic is the **paired geometric-mean peak-RSS ratio** with its 95% t-interval (per [`docs/notebook/2026-11-28-rss-bound-calibration.md`](../../notebook/2026-11-28-rss-bound-calibration.md) §5, never an uncalibrated ratio of arm medians). The verdict is **PASS** iff rules 1–4 all hold, otherwise **STOP**:

1. **Primary gain (claim `stop_test` + `PERFORMANCE-POLICY.md` §2 rule 1):**
   - `wikidata/1` (`mibz2-workers-lazy`) has 95% CI upper bound `<= 0.960` (`>= 4.0%` single-worker `OpenCells` cut), **and**
   - `wikidata/8` (`mibz2`) has 95% CI upper bound `< 1.000` (shipped 8-worker default faster beyond noise).
2. **No primary loss (`PERFORMANCE-POLICY.md` §2 rule 2):** no primary cell (`wikidata` at `1, 6, 8, 10`; `text` at `1, 8`) has 95% CI lower bound `> 1.000`.
3. **Zero guard regression & bounded secondary losses (claim `stop_test` + `PERFORMANCE-POLICY.md` §2 rule 3):**
   - Every guard cell (`text`, `records`, `random`, `runs`, `pattern`, `onebyte` at `1, 8`) has wall 95% CI lower bound `<= 1.020`.
   - Every secondary cell (`records`, `random`, `runs`, `pattern`, `onebyte` at `1, 8`) has point wall ratio `<= 1.050` (accepted and listed), or in `(1.050, 1.100]` only if a primary cell at the same thread count passes with gain `>= 2×` the secondary loss; `> 1.100` is STOP.
4. **Calibrated zero-heap peak-RSS bounds (`docs/notebook/2026-11-28-rss-bound-calibration.md` §5 + `PERFORMANCE-POLICY.md` §2 rule 4):**
   - **`k = 1` (all 7 corpora):** paired GM peak-RSS ratio `<= 1.005` **or** absolute median delta `<= +0.25 MiB` (`+256 KiB`).
   - **`k >= 4` primary (`wikidata/{6,8,10}`, `text/8`):** paired GM peak-RSS ratio `<= 1.030`.
   - **`k >= 4` secondary guards (`records/8`, `random/8`, `runs/8`, `pattern/8`, `onebyte/8`):** paired GM peak-RSS ratio `<= 1.050`.
   - **Hard ceiling:** every cell `<= 1.100`.

Position-stratified wall ratios, bootstrap medians, and `cycles_per_ref` are archived per cell as diagnostics and gate nothing.

## 5. What each outcome does

- **PASS:** the candidate PR integrates into `master` once CI (`test`, `miri`, `fuzz-smoke`, `bench` passing `PERFORMANCE-POLICY.md`), `no-ai-attribution`, and all exact-head gates are green (zero new `unsafe`, so no B5 unsafe-block review is triggered). Because it changes the default path, the next release runs `docs/RELEASING.md` §3.5's i9 pre-release regression gate.
- **STOP:** the PR is closed unmerged, the branch and ready tag are kept as record, and a scoped dead-end row is appended to `frontier/dead-ends.tsv` citing this registration and bundle. The unchanged implementation is never rerun.
- **VOID:** fix the failed prerequisite, re-verify `--smoke`, record why in a delta, and run at a new ready tag.

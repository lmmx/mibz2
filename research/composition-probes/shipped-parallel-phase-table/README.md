# T97: Full Shipped Parallel-Decoder Phase Table on Wikidata (i9 10-Thread Configuration)

- **Investigation:** `decoder-composition--shipped-parallel-phase-table`
- **Mechanism:** `shipped-parallel-10t-phase-attribution`
- **Programme:** `decoder-composition` (across `grothendieckian-synthesis`)
- **Recipe:** `just bench-shipped-parallel-phase-table` (`physical.sh` / `physical.py`)
- **Base commit:** `01f755059330939e6123cd03e259dd2d09336798`
- **Draws on:**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md` (09:54Z, 10:00Z, 10:01Z entries; swarm task T97)
  - `docs/journal/2026-12-08-exchange/0954-chatgpt.md`, `0954-claude.md`, `1000-chatgpt.md`, `1000-claude.md`, `1001-chatgpt.md`
  - `src/parallel.rs`, `src/open.rs`, `src/open/{endpoint,lanes,outq,mux}.rs`, `src/cells.rs`, `src/cells_lazy.rs`, `src/cells_lazy_induce.rs`, `src/trace.rs`
  - `research/synthesis/cells-phase-chain-splice/` (`#2946`, commit `94325fbdeb8111c7b07472704a0b18ee31e4355c`)
  - `research/synthesis/cells-phase-cut-attribution/` (`#2953`, commit `04e7e7814f2d868d5235babb77e0d2e45044aea2`)
  - `research/composition-probes/oracle-crossing-composition/timeline/findings.tsv`
  - `research/composition-probes/pool-thread-counters/readback.md`
- **Status:** Diagnostic only. Zero production `src/` edits, zero adoption claim, zero release-gate changes. **T5 (`bench-cells-step-counters`) is not T97:** T5 measures isolated `induce_cells` hardware PMU counters on `examples/rauzy.rs`, without the serial scanner, MTF/RLE2, `OpenCells`, `write_owned`, RLE1/CRC, or parallel pipeline waiting.

---

## Frozen Registration (written before any timing or i9 execution)

### 1. Question and Scope Correction

The 09:54Z–10:01Z steering entries paused the theory relay pending **T97**: a matched i9 phase table for the **shipped 10-thread parallel decoder** on Wikidata, answering:

1. **Which stage limits throughput at the shipped 10-thread configuration** — the serial Huffman scanner (`mibz2-scan`), the parallel workers (`mibz2-0..W-1`), or the in-order reader/delivery thread?
2. **Where do the worker cycles/time per decoded byte actually go** across:
   - run formation (MTF + RLE2),
   - slot / strip preparation,
   - induction,
   - emission (and, on `OpenCells`, edge wiring vs four-lane walk shown separately and combined),
   - RLE1 + CRC-32,
   - failed attempts before fallback, and
   - fallback inversion (`Segmented`)?
3. **Which inverse-BWT route runs on each Wikidata block**, what share of decoded bytes each route carries, and what do failed attempts cost before fallback?
4. **On the routes that `#2946` and `#2953` actually change**, how do those candidates move induction and full-decoder wall time at the matched 10-thread parallel configuration?

**Code-level routing correction before data (verified on `01f755059`):**
- The 09:54Z journal wrote *"From 8 workers the i9 plan runs `OpenCells` with `LazyCells` fallback."* On current `master` (`src/parallel.rs:550–594`, `3652–3695`; `src/open.rs:1300–1750`):
  - At unpinned 10 threads on the i9-10900K (`StreamDecoder::new(10, 40, Kernels::detect())`), `trimmed_here` selects `UNPINNED_FROM_TEN` = **8 workers, window 32**, running **`OpenCells` (`OpenCellsOf<false>`)**, 1 serial Huffman scanner, and 1 caller/reader thread. (Pinned 10T `--spread` selects 7 workers, window 28.)
  - `OpenCellsOf<false>` runs **`open::Kernel`** (open-return interval-exchange construction + four-lane walk) with **`Segmented`** fallback (`fallback: Segmented`, NOT `LazyCells`)!
  - Neither `#2946` (`splice_geo` / `lazy_splice`) nor `#2953` (`E1_phase_outer` / `L3_phase_outer`) modifies `open::Kernel` or `Segmented`; both modify `Cells` (`induce_cells`) and `LazyCells` (`induce_lazy`).
- Therefore:
  - The **baseline arm (`shipped_open`) keeps unmodified shipped routing** (`OpenCells` with `Segmented` fallback).
  - `#2946` and `#2953` are compared **only on diagnostic forced-kernel routes they actually change** (`LazyCells` and eager `Cells`, with exact shipped `LazyCells`/`Cells` admission and budget gates and `Segmented` fallback), explicitly labelled **`DIAGNOSTIC (forced-kernel; not shipped)`**.

### 2. Sound Existing Evidence Reused (Not Re-Measured Where Already Sound)

| Prior receipt / record | Scope & pin | What it already establishes | What T97 supplies that prior evidence lacks |
|---|---|---|---|
| Shipped 0.5.24 Wikidata x4 baseline (`#2828`, `docs/journal/2026-12-08-fully-paid-first-and-contention-is-general.md`) | i9-10900K, unpinned 10T, Wikidata x4 (`838,800,784` B) | Shipped 0.5.24 wall **158.8 ms** (~5.28 GB/s, **0.189 ns/B** wall); all-real oracle-harness control 160.6 ms. | No per-phase worker breakdown, no `OpenCells` Pass 1 / induction / wire / walk split, no route/fallback accounting, no `#2946`/`#2953` diagnostic comparison. |
| Serial-scanner timeline (`research/composition-probes/oracle-crossing-composition/timeline/findings.tsv`, `Ca0nLt`) | i9-10900K, unpinned 10T (8W), Wikidata x4, **construction + codes supplied** | Wall 150.43 ms untraced / 150.88 ms traced (overhead `0.9906×`); serial scanner **145.52 ms** (97.0% of wall, `0.173 ns/B`, `0.85 cyc/B` at 4.905 GHz); scanner slot-wait 0.14 ms; worker starvation 619.48 core-ms (608.25 while scanner scanned); reader wait 130.32 ms. | **Construction and Open codes+order were supplied (not real).** Real `OpenCells` Pass 1 + endpoint induction + wiring + four-lane walk were absent, so whether all-real 8 workers still starve behind the scanner and what each real worker phase costs is unmeasured. |
| Per-thread core counters (`research/composition-probes/pool-thread-counters/readback.md`, `5ba9b1e5`) | i9-10900K, Wikidata x4, **replayed walk cell** | Under concurrency (7.09 vs 3.70 active decoders), replayed invert DRAM stalls rise +92.6 core-ms; at matched ~3.7 active decoders, stream worker decode is 564.8 core-ms. | Replayed walk only; no real construction, no shipped 10T `OpenCells` sub-phase breakdown. |
| `#2946` (`research/synthesis/cells-phase-chain-splice/`) & `#2953` (`research/synthesis/cells-phase-cut-attribution/`) | 2-vCPU container + Callgrind, isolated `Cells` / `LazyCells` on Wikidata x1 | `#2946` `lazy_splice`: −13.94% Ir, 0.8816× container induce wall; `splice_geo`: −10.68% Ir, 0.9533×. `#2953` `E1_phase_outer`: −14.72% Ir, 0.9424× `slots+induce`; `L3_phase_outer`: −8.47% Ir, 0.9787× full. | Container-only, single-thread isolated inversion (no i9, no parallel pipeline, no scanner/MTF/RLE1/CRC/fallback, no `OpenCells` context). |
| T5 (`bench-cells-step-counters`, `f2c24636`) | i9-10900K, isolated `examples/rauzy.rs` `induce_cells` | PMU characterization of MONODROMY 1's `induce_cells` step alone. | **Not T97:** isolated step counters on `examples/rauzy.rs`, not the parallel decoder. |

### 3. Matched i9 Experiment Contract (`bench-shipped-parallel-phase-table`)

- **Workload:** Wikidata x4 = 4× concatenation of pinned `bench/wikidata.json` (`wikidata.bz2`, single SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, **11,854,933 B** compressed, **209,700,196 B** decoded, 431 blocks = 233 full + 198 small tail blocks; x4 = **47,419,732 B** compressed, **838,800,784 B** decoded, **1,724 blocks**). (`--smoke` runs Wikidata x1 on 2-vCPU VM with software perf events.)
- **Parallel configuration (matched across all arms):**
  - Unpinned 10 requested threads (`--threads 10`, inherited whole-machine affinity, `100 ms` prespin before timed decode, 4 MiB reader drain buffer matching `examples/ab.rs`).
  - On the i9-10900K, `BzReader::parallel(file, 10)` and `BzReader::parallel_lazy_as::<I>(file, 10)` both resolve via `trimmed_here` to **8 workers, window 32, 1 serial Huffman scanner (`mibz2-scan`), 1 reader thread**; every run logs the exact resolved worker count, window, affinity, and CPU model.
- **Arms (7 total; shipped vs diagnostic strictly separated):**

| Arm | Standing | Inverse-BWT kernel | Route family |
|---|---|---|---|
| `shipped_open` | **SHIPPED BASELINE** | Unmodified `OpenCells` (`OpenCellsOf<false>`, `Segmented` fallback) | Shipped 10T parallel |
| `diag_lazy_base` | **DIAGNOSTIC (forced-kernel; not shipped)** | Unmodified `LazyCells` (`Segmented` fallback) | Forced `LazyCells` |
| `diag_lazy_2946` | **DIAGNOSTIC (forced-kernel; not shipped)** | `#2946` `lazy_splice` (shipped `LazyCells` admission/budget + `Segmented` fallback) | Forced `LazyCells` |
| `diag_lazy_2953` | **DIAGNOSTIC (forced-kernel; not shipped)** | `#2953` `L3_phase_outer` (shipped `LazyCells` admission/budget + `Segmented` fallback) | Forced `LazyCells` |
| `diag_eager_base` | **DIAGNOSTIC (forced-kernel; not shipped)** | Unmodified eager `Cells` (`Segmented` fallback) | Forced eager `Cells` |
| `diag_eager_2946` | **DIAGNOSTIC (forced-kernel; not shipped)** | `#2946` `splice_geo` (shipped `Cells` admission/budget + `Segmented` fallback) | Forced eager `Cells` |
| `diag_eager_2953` | **DIAGNOSTIC (forced-kernel; not shipped)** | `#2953` `E1_phase_outer` (shipped `Cells` admission/budget + `Segmented` fallback) | Forced eager `Cells` |

- **Two paired binaries per arm per round (`uninst` vs `profile`):**
  1. `t97-uninst` (linked to unmodified `mibz2` without `trace`, zero phase hooks inside decode): measures **uninstrumented wall time** and whole-process `perf stat` (`cycles`, `instructions`, `ref-cycles`, `branch-misses`, `LLC-load-misses`, `task-clock`), yielding exact uninstrumented wall ms, GB/s, `ns/B`, effective clock `f_eff = 3.7 GHz * cycles/ref-cycles`, whole-decode `cycles/B`, `Ir/B`, `IPC`, `LLC-load-misses/B`, and max RSS.
  2. `t97-profile` (linked to `mibz2` with `trace` level 2 + thread-local `std::time::Instant` sub-phase hooks inside `InverseBwt`, SHA-256-verified against `src/open.rs` and `src/open/*.rs` and `#2953` `proto.rs` at build time, zero new `unsafe` code): measures every T97 phase column, per-block inverse route and decoded-byte share, failed-attempt cost before fallback, and full scanner/worker/reader waiting and occupancy data, also wrapped in `perf stat` so `profile/uninst` overhead is directly verified.
- **Schedule:** 1 warmup round + **8 measured paired rounds** (i9; `--smoke`: 1 warmup + 2 measured rounds on x1), arm order rotated by `round` and reversed on odd rounds; `uninst` before `profile` on even rounds, reversed on odd rounds; `0.5 s` settle between runs; hard cap 1800 s (`expect=15m`).

### 4. Phase Columns, Route Accounting, and Waiting Definitions

Every phase is reported in **summed core-ms**, **ns per decoded byte (`ns/B`)**, **effective-clock cycles per decoded byte (`cyc/B = ns/B * f_eff`)**, and **share (%)**:

- **Serial scanner (separate from workers):**
  - `scan_huffman`: `SlotGot -> Issued` minus any `InputWait -> InputGot` inside it (header, selectors, Huffman tables, Huffman symbol decode).
  - `scan_send`: `Issued -> Enqueued`.
  - `scan_wait_slot`: `SlotWait -> SlotGot` (window-full backpressure).
  - `scan_wait_input`: `InputWait -> InputGot`/`InputEnd`.
  - `scan_busy_share = (scan_huffman + scan_send) / wall`; `first_issue_ms`, `last_issue_ms`, `tail_after_last_issue_ms`.
- **Workers (summed across all `W` workers):**
  - `run_formation`: `DecodeStart -> InvertStart` (MTF + RLE2 + output buffer pop).
  - `slot_prep`: on `OpenCells`, accepted `within_cap` + Pass 1 (`Pass::take`, `OutQ16`, strip sort up to `OpenPass1End`); on `Cells`/`LazyCells`, `slots` / `slots_lazy` (accepted blocks).
  - `induction`: on `OpenCells`, `Kernel::induced` (endpoint elimination + `inline_words`); on `Cells`/`LazyCells`, `induce_cells` / `induce_lazy` (accepted blocks).
  - `wire`: on `OpenCells`, `wire_fwd_edges` / `wire_xor_edges` (0 on `Cells`/`LazyCells`). Reported explicitly alongside `emission` so `OpenCells` construction (`slot_prep + induction + wire`) and emission (`walk`) are both visible with zero ambiguity.
  - `emission`: on `OpenCells`, `lanes::walk` / `walk_slices` (plus `emission_with_wire = wire + emission` reported in summary); on `Cells`/`LazyCells`, `write_owned`.
  - `rle1_crc`: `InvertEnd -> DecodeEnd` (RLE1 expansion + block CRC-32).
  - `failed_attempt`: exact time spent inside `within_cap` when returning `false`, inside `Open::try_run_with` Pass 1 when returning `None` (cap overflow), or inside `Cells`/`LazyCells` `slots`+`induce` when returning `Refusal::Budget`/`Invalid`, **before falling back to `Segmented`**.
  - `fallback_invert`: exact time spent inside `Segmented::invert_runs` / `invert` / `invert_in_place` on refused, fallback, or column-route blocks.
  - `worker_other`: `DecodeEnd -> Ready` plus any unattributed invert residual (`InvertEnd - InvertStart - sum(inner)`).
- **Waiting and throughput-limiting metrics:**
  - `worker_wait_job`: total `JobLock -> JobGot` across all workers; also `worker_starve_before_last_issue` split into `while_scanner_scanning` vs `while_scanner_waiting`.
  - `active_workers_mean` and `active_workers_hist[0..=W]` over `[first_issue, wall_end]`.
  - `worker_sched_wait` (from Linux `/proc/thread-self/schedstat` via `trace` level 2).
  - `reader_wait` (`ReadWait -> Taken`) and `reader_consume`.
  - `median_issue_to_take_ms`, `median_take_to_ready_ms`, `median_ready_to_read_ms`.
- **Per-block inverse route table (exact block count, decoded bytes, `% of decoded bytes`, and failed-attempt time):**
  - `OpenCells`: `open_outright` (`1/64 <= r/n < 0.10`), `open_dense_noprescan` (`0.10 <= r/n < 0.15`), `open_dense_prescan` (`0.15 <= r/n < 0.21`), `fallback_seg_cap_prescan`, `fallback_seg_pass1_abort`, `fallback_seg_runs_direct`, `fallback_seg_column`.
  - `LazyCells` / `Cells` (diagnostic): `lazy_cells` / `eager_cells`, `fallback_seg_budget_abort`, `fallback_seg_runs_direct`, `fallback_seg_column`.

### 5. Frozen Validity Gates and Decision Rules (`physical.py score`)

1. **Validity (`VALID` vs `INVALID`):**
   - Exact decoded byte count (`838,800,784` on x4; `209,700,196` on x1 smoke) and identical output SHA-256 across all rounds, arms, and modes (0 parity mismatches).
   - Non-smoke i9 check: `shipped_open` resolved to 8 workers / window 32 (unpinned 10T), `perf stat` enabled `>= 99.9%` on hardware events.
   - Unattributed invert residual `|worker_invert_total - sum(inner)| / worker_invert_total <= 0.02` on every arm.
   - Instrumentation overhead `profile / uninst` median wall ratio reported for every arm; flagged `OVERHEAD-WARN` if `shipped_open` exceeds `1.05×`. All headline throughput and candidate speedup ratios use `uninst` wall only.
2. **Throughput-limiting stage on `shipped_open` (`LIMITING_STAGE`):**
   - `SCANNER-BOUND`: `scan_busy_share >= 0.85` AND `scan_wait_slot / wall <= 0.05` AND `worker_starve_while_scanner_scanning / (W * wall) >= 0.10`.
   - `WORKER-BOUND`: `scan_wait_slot / wall >= 0.10` AND `active_workers_mean >= 0.85 * W` AND `reader_wait / wall >= 0.50`.
   - `READER-BOUND`: `reader_consume / wall >= 0.80` AND `reader_wait / wall <= 0.10` AND `scan_wait_slot / wall >= 0.10`.
   - `MIXED / BALANCED`: otherwise.
3. **Diagnostic candidate comparisons (only on routes changed):**
   - `diag_lazy_2946` and `diag_lazy_2953` scored ONLY against `diag_lazy_base`.
   - `diag_eager_2946` and `diag_eager_2953` scored ONLY against `diag_eager_base`.
   - Paired per-round `uninst` wall ratio (median and 95% confidence interval), induction `ns/B` ratio, and whole-decode `cycles/B` ratio. Outcome per candidate: `FASTER` (CI upper `< 0.99`), `SLOWER` (CI lower `> 1.01`), or `UNRESOLVED / FLAT`.
4. **Single most promising operation to remove:**
   - Named mechanically from `shipped_open`: the wall-limiting stage (if `SCANNER-BOUND`, serial Huffman scanning; if `WORKER-BOUND`, the largest worker phase by `ns/B`), AND separately the largest worker phase inside `OpenCells` (the target for any parallel-scanner successor).

### 6. Effort Budget

One standalone research harness crate (`research/composition-probes/shipped-parallel-phase-table/harness/`), driver and scorer (`physical.py`, `physical.sh`, `test_physical.py`), `.just/bench.just` recipe + `bench/workstation-queue.txt` entry, local exactness + container smoke verification, exact-head PR, CI green, and one exact-pin i9 run queued through `run-signal.yml` (`ready/bench-shipped-parallel-phase-table`).

---

## Pre-i9 Local Verification & Exact 431-Block Route Census (Not i9 Timing Evidence)

Verified locally on pinned Wikidata x1 (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, **431 blocks**, **209,700,196 decoded bytes**):

- **Byte-exact parity:** 14/14 `(arm, mode)` pairs (`7` arms × `{uninst, profile}`) decoded all 431 blocks to the exact identical SHA-256 `863535e9b887547a...` (`209,700,196` B, 0 mismatches).
- **Exact block-to-trace matching:** `431/431` matched blocks (`0` unmatched) on all 7 arms; unattributed invert residual `0.013%–0.437%` (`0.048%` on `shipped_open`, well below the `2.0%` validity bound); `shipped_open` `profile/uninst` container overhead `1.0046×`.
- **Exact deterministic per-block inverse-route breakdown (invariant across hosts):**

| Arm family | Standing | Inverse route | Blocks | Decoded bytes | Share of decoded bytes | Failed attempts before fallback |
|---|---|---|---:|---:|---:|---:|
| `shipped_open` | **shipped** | `open_outright` (`1/64 <= r/n < 0.10`) | 198 | 178,191,582 | 84.9744% | 0 |
| `shipped_open` | **shipped** | `open_dense_noprescan` (`0.10 <= r/n < 0.15`) | 30 | 26,999,770 | 12.8754% | 0 |
| `shipped_open` | **shipped** | `open_dense_prescan` (`0.15 <= r/n < 0.21`) | 5 | 4,499,952 | 2.1459% | 0 |
| `shipped_open` | **shipped** | `fallback_seg_runs_direct` (small tail blocks) | 150 | 8,427 | 0.0040% | 0 |
| `shipped_open` | **shipped** | `fallback_seg_column` (`!takes_runs` tail blocks) | 48 | 465 | 0.0002% | 0 |
| `shipped_open` | **shipped** | **Total `OpenCells` / `Cells` / `LazyCells`** | **233 / 0 / 0** | **209,691,304 / 0 / 0** | **99.9958% / 0.0000% / 0.0000%** | **0** |
| `diag_lazy_{base,2946,2953}` | **diagnostic (forced-kernel)** | `lazy_cells` | 228 | 205,191,352 | 97.8499% | 0 |
| `diag_lazy_{base,2946,2953}` | **diagnostic (forced-kernel)** | `fallback_seg_runs_direct` (5 full + 150 tail) | 155 | 4,508,379 | 2.1499% | 0 |
| `diag_lazy_{base,2946,2953}` | **diagnostic (forced-kernel)** | `fallback_seg_column` | 48 | 465 | 0.0002% | 0 |
| `diag_eager_{base,2946,2953}` | **diagnostic (forced-kernel)** | `eager_cells` | 196 | 176,391,605 | 84.1161% | 0 |
| `diag_eager_{base,2946,2953}` | **diagnostic (forced-kernel)** | `fallback_seg_eager_budget` (aborted `induce` -> `Segmented`) | **2** | **1,799,977** | **0.8584%** | **2 blocks (non-zero wasted `slots`+`induce`)** |
| `diag_eager_{base,2946,2953}` | **diagnostic (forced-kernel)** | `fallback_seg_runs_direct` (35 full + 150 tail) | 185 | 31,508,149 | 15.0253% | 0 |
| `diag_eager_{base,2946,2953}` | **diagnostic (forced-kernel)** | `fallback_seg_column` | 48 | 465 | 0.0002% | 0 |

- **Physical i9 timing status (at registration):** Pending the queued `bench-shipped-parallel-phase-table` workstation run (`ready/bench-shipped-parallel-phase-table`). Container smoke timings (2-vCPU Xeon) are **not** i9 evidence and are intentionally excluded from verdicts.

---

## Result (Physical i9-10900K Readback — `run-20261209T114813Z`)

### 1. Bundle Integrity, Pin Verification, and Frozen Rescore

- **Evidence pin:** `origin/evidence:shipped-parallel-phase-table/run-20261209T114813Z.tar.gz` (evidence commit `4538dcaec94191d2a70c1d2638df945a9ac186bf`, size `44,637` B; receipts `origin/evidence:receipts/bench-shipped-parallel-phase-table/20261209T114808Z-0264cd3770be/{started,evidence,ended}.json`, `exit = 0`, `outcome = passed`, wall duration `11:48:08Z–11:51:29Z`).
- **Bundle SHA-256 verified:** `06aa0e7dc0b340aabd6b00f0e413d76c4a96a56e56d288491cfb45a1468895cc` (matches `.sha256` sidecar and `evidence.json`).
- **Code & harness pin verified:** Executed at `0264cd3770be89cc127e846781239d7a1106a0df` (PR `#2977`, zero diff to `master` in `research/composition-probes/shipped-parallel-phase-table/`); all four harness source SHA-256s in `manifest.json` (`build.rs` `37d833ccea91…`, `src/kernels.rs` `222d1f375709…`, `src/main.rs` `855b812cf39f…`, `src/metrics.rs` `451024ebf076…`) match `master` identically.
- **Host & toolchain:** `Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz` (`louis-3xs`, Linux `6.8.0-57-generic`, `20` online CPUs `0..19` inherited unpinned, `temp_c` `45.0–56.0 °C`), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, LLVM `23.1.1`.
- **Workload & exactness:** Wikidata ×4 (`corpus_single_sha256 = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `838,800,784` decoded bytes, `1,724` blocks). Pre-timing parity: `14/14` `(arm, mode)` pairs produced identical SHA-256 `306c3a7f3b3985e90bf1f13486207cf99423b092da32307279543190b83f4d47` and `hash64 = 0bb184f44d120804`, all resolving `10` requested threads → `8` workers, window `32`. Timed runs: `112/112` samples (`8` rounds × `7` arms × `2` modes) produced identical `hash64 = 0bb184f44d120804`, `838,800,784` decoded bytes, `1,724/1,724` matched blocks (`0` unmatched), and `100.0%` `perf` enabled across all `672` event readings (zero multiplexing).
- **Independent frozen rescore:** Re-running unmodified `physical.py score` on `(manifest.json, samples.jsonl)` reproduces `outcome.txt`, `report.md`, `phase_table.tsv`, `routes.tsv`, and `summary.json` **byte-identically** (`validity_errors = []`, `warnings = []`); `pytest research/composition-probes/shipped-parallel-phase-table/test_physical.py` passes `7/7`.

### 2. Primary Verdict (`shipped_open`): `VALID MIXED` (Co-Saturated Scanner + 8 Workers)

- **Headline:** `VALID MIXED shipped_open=170.34ms (4.924GB/s) scan_busy=93.2% active_w=7.47/8 largest_worker=worker_emission`
- **Co-saturation mechanism (within 3% of balance):**
  - **Serial scanner (`mibz2-scan`) floor:** `scan_huffman = 154.95 ms` (`0.18473 ns/B`, `0.909 eff cyc/B`) + `scan_send = 0.34 ms` = **`155.29 ms`** (`scan_busy_share = 93.23%` of `profile_wall_ms = 168.40 ms`; `scan_wait_slot = 2.51 ms` = `1.49%`; `scan_wait_input = 1.48 ms`; `first_issue = 1.79 ms`, `last_issue = 162.97 ms`, `tail_after_last_issue = 3.44 ms`).
  - **8-worker (`OpenCells`) compute floor:** `worker_busy_total = 1,207.58 core-ms` (`1.4397 ns/B` summed across 8 workers) → **`150.95 ms/worker`** wall-equivalent. Mean occupancy is **`7.475 / 8` (`93.4%`)**, with all `8/8` workers simultaneously busy **`81.13%`** of the wall interval (`active_workers_hist = [1.11%, 0.41%, 0.55%, 1.43%, 2.71%, 2.92%, 3.67%, 6.91%, 81.13%]`), `worker_sched_wait = 0.019 ms`, and `worker_wait_job = 79.26 core-ms` (`worker_starve_while_scanner_scanning = 64.21 core-ms` = **`4.77%`** of `8 × wall`, falsifying pure `SCANNER-BOUND` ≥ `10%`, while `scan_wait_slot / wall = 1.49%` falsifies pure `WORKER-BOUND` ≥ `10%`).
  - **Reader thread:** `reader_wait = 79.09 ms` (`47.0%` of wall), `reader_consume = 83.92 ms` (`49.8%` of wall; includes `BzReader::read` copy-out plus harness `hash64` update). Pipeline latencies: median `issue→take = 0.451 ms`, `take→ready = 1.031 ms`, `ready→read = 0.625 ms`.
  - **Contrast with supplied-construction oracle timeline (`Ca0nLt`):** With real `OpenCells` construction and four-lane walk restored, worker starvation collapses `7.8×` (from `619.48` to `79.26 core-ms`), proving that at shipped 10T (1 scanner + 8 workers + 1 reader) **both** the serial scanner (`155.3 ms`) and the 8 real workers (`151.0 ms/worker`) sit at the wall simultaneously. Removing only serial scanning hits a ~`151 ms` (`~5.55 GB/s`) worker floor; removing only worker work hits a ~`155 ms` (`~5.4 GB/s`) scanner floor. Moving materially toward `10 GB/s` (`83.9 ms` wall = `1.00 core-ns/B` across 10 cores) requires reducing **both**.
- **Single largest worker phase (`shipped_open`):** **`worker_emission` (`lanes::walk`)** at **`0.60630 ns/B`** (`508.56 core-ms`, `2.982 eff cyc/B`, **`42.11%`** of worker busy time; **`0.66338 ns/B` / `556.45 core-ms` / `46.08%`** including `wire` at `0.05709 ns/B`). All `OpenCells` construction combined (`slot_prep 0.19316 + induction 0.29962 + wire 0.05709 = 0.54987 ns/B`, `461.23 core-ms`, `38.20%`) is smaller than `lanes::walk` emission alone.

### 3. Complete Verified i9 Phase Table (7 Arms, Wikidata ×4, 8 Paired Rounds)

Scanner column is single-thread wall-equivalent (`ns/B`); worker columns are summed across all 8 workers (`ns/B` decoded; multiply by `eff_GHz` for `eff cyc/B` and by `838.800784` for `core-ms`).

| Arm | Standing | Uninst wall (ms) | GB/s | prof/uninst | RSS (MiB) | Resid | `eff GHz` | HW cyc/B* | HW Ir/B* | IPC* | LLC miss/B* | Scan Huff (ns/B) | Scan wait (ms) | Scan busy | RunForm (ns/B) | SlotPrep (ns/B) | Induce (ns/B) | Wire (ns/B) | Emit/Walk (ns/B) | RLE1/CRC (ns/B) | Failed (ns/B) | Fallback (ns/B) | Active W |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `shipped_open` | shipped | **170.34** | **4.924** | 1.0121× | 58.6 | 0.092% | 4.918 | 8.962 | 16.444 | 1.836 | 0.00364 | 0.1847 | 2.51 | 93.2% | 0.1724 | 0.1932 | 0.2996 | 0.0571 | **0.6063** | 0.1061 | 0.0000 | 0.0006 | 7.47/8 |
| `diag_lazy_base` | diag forced | 267.16 | 3.140 | 1.0271× | 185.3 | 0.268% | 4.910 | 14.216 | 25.999 | 1.828 | 0.00596 | 0.1922 | 101.26 | 59.4% | 0.1859 | 0.2513 | 1.4933 | 0.0000 | 0.3805 | 0.1096 | 0.0000 | 0.0819 | 7.79/8 |
| `diag_lazy_2946` | diag forced | 265.05 | 3.165 | 0.9965× | 189.4 | 0.482% | 4.800 | 14.023 | 24.597 | 1.764 | 0.00610 | 0.1921 | 92.72 | 61.3% | 0.1886 | 0.2478 | 1.4117 | 0.0000 | 0.3950 | 0.1100 | 0.0000 | 0.0872 | 7.80/8 |
| `diag_lazy_2953` | diag forced | 272.46 | 3.079 | 0.9997× | 191.5 | 0.074% | 4.861 | 14.439 | 25.328 | 1.754 | 0.00585 | 0.1916 | 101.94 | 59.3% | 0.1830 | 0.2106 | 1.5301 | 0.0000 | 0.3932 | 0.1089 | 0.0000 | 0.0826 | 7.79/8 |
| `diag_eager_base` | diag forced | 389.83 | 2.152 | 1.0017× | 159.7 | 0.011% | 4.833 | 20.430 | 20.190 | 0.990 | 0.01413 | 0.2300 | 187.35 | 50.0% | 0.2564 | 0.3998 | 1.0875 | 0.0000 | 0.3917 | 0.1789 | 0.0471 | 1.2459 | 7.85/8 |
| `diag_eager_2946` | diag forced | 387.21 | 2.166 | 1.0091× | 166.4 | 0.162% | 4.821 | 20.310 | 19.331 | 0.954 | 0.01434 | 0.2325 | 183.73 | 50.6% | 0.2557 | 0.4042 | 1.0625 | 0.0000 | 0.3949 | 0.1808 | 0.0464 | 1.2562 | 7.85/8 |
| `diag_eager_2953` | diag forced | 388.22 | 2.161 | 1.0112× | 164.8 | 0.179% | 4.815 | 20.174 | 19.206 | 0.952 | 0.01466 | 0.2316 | 185.86 | 50.2% | 0.2591 | 0.3847 | 1.0835 | 0.0000 | 0.3944 | 0.1812 | 0.0485 | 1.2599 | 7.84/8 |

*\*`perf stat` wraps the entire `t97-harness` process, including the `100 ms` single-thread prespin before timed decode (`harness/src/main.rs`), so `HW cyc/B`, `HW Ir/B`, `IPC`, and `LLC miss/B` are whole-process counters, not decode-only (unlike `Uninst wall` and the phase columns, which bracket timed decode only). `shipped_open` branch misses: `0.0615/B` (`3.770` MPKI).*

**`shipped_open` worker phase breakdown (`1,207.58 core-ms` total = `1.4397 ns/B`, `7.080 eff cyc/B`):**

| Worker phase | Core-ms | `ns/B` | `eff cyc/B` | `% of worker busy` |
|---|---:|---:|---:|---:|
| `worker_emission` (`lanes::walk`) | 508.56 | 0.6063 | 2.982 | **42.11%** |
| `worker_induction` (`Kernel::induced`) | 251.32 | 0.2996 | 1.474 | **20.81%** |
| `worker_slot_prep` (Pass 1 + strip sort) | 162.02 | 0.1932 | 0.950 | **13.42%** |
| `worker_run_formation` (MTF + RLE2) | 144.61 | 0.1724 | 0.848 | **11.97%** |
| `worker_rle1_crc` | 88.99 | 0.1061 | 0.522 | **7.37%** |
| `worker_wire` (`wire_fwd`/`wire_xor`) | 47.88 | 0.0571 | 0.281 | **3.97%** |
| `worker_other` (ready publish + `0.092%` residual) | 3.69 | 0.0044 | 0.022 | 0.31% |
| `worker_fallback_invert` (`Segmented` on 792 tiny tails) | 0.51 | 0.0006 | 0.003 | 0.04% |
| `worker_failed_attempt` | 0.00 | 0.0000 | 0.000 | 0.00% |

### 4. Per-Round Unpinned-10T Bimodal Spread on `shipped_open`

Unpinned `shipped_open` exhibited a clean bimodal split across the 8 rounds (`uninst` min `162.51` / med `170.34` / max `190.28 ms`; `profile` min `164.15` / med `168.40` / max `192.27 ms`, explaining the `profile/uninst` range `0.865×–1.174×` around median `1.0121×`):
- **Clean uncolocated cluster** (`uninst` r1/r2/r5/r6: `162.51–163.78 ms` = `5.12–5.16 GB/s`; `profile` r0/r3/r4/r6: `164.15–165.05 ms`, plus r1 `171.76 ms`): `scan_huffman = 153.68–154.56 ms`, `scan_wait_slot = 2.46–2.92 ms`, `active_workers_mean = 7.47–7.53 / 8`, `worker_wait_job = 70.8–76.8 core-ms`, `LLC-load-misses/B = 0.00399–0.00421`. Even in these clean fast rounds, scanner (`~154.4 ms`) and 8 workers (`~151 ms/worker`) remain co-saturated.
- **Slow scanner-colocated cluster** (`uninst` r0/r3/r4/r7: `176.91–190.28 ms`; `profile` r2/r5/r7: `183.63–192.27 ms`): `scan_huffman` jumps `+21–29 ms` (`175.24–183.03 ms`, even at full `4.917 GHz` turbo in `r2`), `scan_wait_slot` drops to `0.28–1.21 ms`, `worker_wait_job` jumps `4×` (`283.4–320.3 core-ms`), `active_workers_mean` drops to `6.24–6.40 / 8`, and `LLC-load-misses/B` falls ~28% (`0.00285–0.00296`) due to reduced worker concurrency — consistent with unpinned OS placement colocating `mibz2-scan` onto an SMT sibling with a worker or reader thread on 10C/20T.

### 5. Verified Wikidata ×4 Per-Block Route & Fallback Accounting (1,724 Blocks)

| Arm family | Standing | Route | Blocks | Decoded bytes | Share | SlotPrep (ms) | Induce (ms) | Wire (ms) | Emit (ms) | Failed (ms) | Fallback (ms) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `shipped_open` | shipped | `open_outright` | 792 | 712,766,328 | 84.9744% | 124.97 | 211.87 | 37.33 | 391.78 | 0.00 | 0.00 |
| `shipped_open` | shipped | `open_dense_noprescan` | 120 | 107,999,080 | 12.8754% | 27.70 | 34.95 | 8.84 | 95.69 | 0.00 | 0.00 |
| `shipped_open` | shipped | `open_dense_prescan` | 20 | 17,999,808 | 2.1459% | 9.41 | 4.44 | 1.68 | 20.88 | 0.00 | 0.00 |
| `shipped_open` | shipped | `fallback_seg_{runs_direct,column}` | 792 | 35,568 | 0.0042% | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.51 |
| `diag_lazy_base` | diag forced | `lazy_cells` | 912 | 820,765,408 | 97.8499% | 210.82 | 1252.61 | 0.00 | 319.13 | 0.00 | 0.00 |
| `diag_lazy_base` | diag forced | `fallback_seg_{runs_direct,column}` | 812 | 18,035,376 | 2.1501% | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 68.66 |
| `diag_eager_base` | diag forced | `eager_cells` | 784 | 705,566,420 | 84.1161% | 335.32 | 912.16 | 0.00 | 328.55 | 0.00 | 0.00 |
| `diag_eager_base` | diag forced | `fallback_seg_eager_budget` | 8 | 7,199,908 | 0.8584% | 0.00 | 0.00 | 0.00 | 0.00 | **39.50** | **48.15** |
| `diag_eager_base` | diag forced | `fallback_seg_{runs_direct,column}` | 932 | 126,034,456 | 15.0255% | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 997.15 |

### 6. Diagnostic Forced-Kernel Comparisons (`#2946` and `#2953`, ONLY on Routes Changed)

`#2946` and `#2953` touch **`0.0000%`** of shipped 10T Wikidata blocks (`OpenCells` runs on `99.9958%`, `Segmented` on `0.0042%`). Even on the diagnostic forced-kernel routes they do modify (`diag_lazy_base` is `1.57×` slower and `3.16×` higher RSS than `shipped_open`; `diag_eager_base` is `2.29×` slower and `2.73×` higher RSS with `3.88×` LLC misses/B and `IPC = 0.990`), neither candidate achieves `FASTER` on physical i9 10T:

| Candidate | Baseline (forced-kernel) | Frozen Verdict | Uninst wall ratio (median [95% CI]) | Induction `ns/B` ratio (median [95% CI]) | Whole cycles ratio (median [95% CI]) |
|---|---|---|---|---|---|
| `diag_lazy_2946` (`#2946` `lazy_splice`) | `diag_lazy_base` | **UNRESOLVED / FLAT** | `0.9971× [0.9811, 1.0090]` | `0.9429× [0.9365, 0.9570]` | `0.9895× [0.9774, 0.9995]` |
| `diag_lazy_2953` (`#2953` `L3_phase_outer`) | `diag_lazy_base` | **SLOWER** | `1.0198× [1.0128, 1.0305]` | `1.0270× [1.0160, 1.0416]` | `1.0191× [1.0013, 1.0364]` |
| `diag_eager_2946` (`#2946` `splice_geo`) | `diag_eager_base` | **UNRESOLVED / FLAT** | `0.9945× [0.9851, 1.0069]` | `0.9742× [0.9605, 0.9993]` | `1.0010× [0.9748, 1.0170]` |
| `diag_eager_2953` (`#2953` `E1_phase_outer`) | `diag_eager_base` | **UNRESOLVED / FLAT** | `0.9951× [0.9866, 1.0131]` | `0.9987× [0.9728, 1.0275]` | `0.9898× [0.9734, 1.0167]` |

Container Callgrind instruction wins (`#2946` `-13.94%` / `-10.68%` Ir; `#2953` `-8.47%` / `-14.72%` Ir) largely disappeared under 8-worker physical i9 memory/cache pressure (`#2946` `lazy_splice` retained `-5.7%` induction ns/B that washed out to `-0.29%` uninst wall; `#2953` `L3_phase_outer` regressed `+2.7%` induction ns/B and `+1.98%` uninst wall).

### 7. Scope and Downstream Context

- **Diagnostic only (RULES C1a):** Zero production `src/` changes, zero adoption claim, no new i9 run required.
- **Downstream follow-ons:** The steering journal (`docs/journal/2026-12-08-routing-and-spelling/README.md`, 9 Dec 17:25Z and 23:12Z entries) already incorporated T97's headline phase numbers into follow-on tasks (T99 walk split, T100 pass/traffic census, T107/T108 `OpenCells` `Endpoint::eliminate` dissection). This readback completes and archives the formal integrity audit, byte-identical frozen rescore, `findings.tsv`, per-round SMT-colocation diagnosis, and `#2946`/`#2953` diagnostic verdicts without altering the relay journal.


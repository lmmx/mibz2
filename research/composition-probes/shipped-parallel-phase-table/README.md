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

- **Physical i9 timing status:** Pending the queued `bench-shipped-parallel-phase-table` workstation run (`ready/bench-shipped-parallel-phase-table`). Container smoke timings (2-vCPU Xeon) are **not** i9 evidence and are intentionally excluded from verdicts.

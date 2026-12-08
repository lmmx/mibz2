# Pre-Data Registration: `decoder-composition--direct-mtf-fwd-dense-anchor-pool`

- **Investigation ID:** `decoder-composition--direct-mtf-fwd-dense-anchor-pool`
- **Entry Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Base commit (`origin/master`):** `b05c773c`
- **Draws on (provenance only):**
  - `docs/journal/2026-12-03-composition-transfer/results.md` (#2422 physical i9 verdicts)
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool` (#2391)
  - `research/composition-probes/direct-mtf-openlf-reverse-simd` (#2392)
- **Mechanisms:**
  1. `guard-clean-direct-mtf-fwd-zeroreplay`: Direct AVX2 `STEPS[32]` MTF -> Forward `Slot4` (`OutQ16`) with deferred `OutQ16` initialization (zero `out` touch on non-Open and thick-only blocks), `V2MaximalSink` delegation for `ColumnDirect` blocks, and exact `O(pos)` in-place **Zero-Replay `OutQ16 -> L` Linear Merge** for chimeric dense blocks (`0` Huffman replays, `0 B` extra heap).
  2. `dense-anchor-dual2inl-direct-mtf-composition`: Composing Mechanism 1 with `#2391`'s physical-i9-verified `CO-L1RC` (`A=32, K=12, InlLong / Dual2Inl`, `0 B` `bwt_out`, `0 B` `lanes` arena) and production's `mibz2::bwt::LazyCells` non-Open fallback, plus a separable `InverseBwt` adapter plugged into `mibz2::parallel::StreamDecoder::new_lazy_as` and a diagnostic ablation of `#2392`'s reverse `OpenLF` Wikidata regression.
  3. `bounded-lifo-zero-handover-pool`: High-concurrency zero-handover streaming pool replacing `#2391`'s `da:ov` scaling bottlenecks (`t + 2` thread oversubscription, `4*t` FIFO cold-slot L3 thrash, global `Mutex`/`HashMap`/`HashSet`/per-commit `Vec` allocations, uncapped concurrent `Segmented` walks) with core-budgeted workers, strictly bounded LIFO hot-slot recycling (`<= min(2*w, 16)` slots), fixed-slot ring commit, and a `<= 6` concurrent fallback-walk semaphore.

## 1. Question

Physical i9-10900K transfer screening (#2422, `composition-transfer/run-20261203T010743Z.tar.gz`) established four quantitative facts:
1. `#2391`'s dense-anchor `CO-L1RC` kernel (`V2_a32_k12_dual2inl` / `inllong`) transfers on physical i9 Wikidata (`0.928` at 1T, `0.946` at 4T, `0.962` at 8T, `0.969` at 10T vs matched `C2_co16_k12`; `-8.5%` 1T to `-16.9%` 10T vs stitched `C1_v2b`).
2. `#2392`'s Direct AVX2-MTF -> Forward control (`C3_fwd_dmtf_col1rc`) wins over `C1` across 1T–12T on Wikidata, yet actually trailed `#2391`'s `da:bar:C2_co16_k12` (`1150.1` vs `1141.1 ms` 1T) and regressed `records` (`1.10-1.11x`), `random` (`1.14-1.16x`), `runs` (`1.10x`), and `pattern` (`1.07-1.26x`) due to eager `OutQ16` zeroing before route selection, per-literal `ll_len >= max_len` checks in `flush_chunk_column_avx2`, and full-block Huffman replays on chimeric blocks.
3. `#2392`'s reverse `OpenLF` (`V1`/`V4`) regressed `+6.5%` / `+4.3%` on physical i9 Wikidata at 1T while remaining within `~1%` of `C3` on synthetic `open_low_rn` / `open_mid_rn` — yet `V4` beat `C3` at 10T (`248.9` vs `251.5 ms`) and 12T (`239.0` vs `246.4 ms`). Inspection identifies an irreversible `chunk0_dense` / `m > 256k` bailout trap on non-stationary BWT `L` prefixes plus missing `InlLong` and overlapping 16B `wire_lf_thin_narrow` stores.
4. `#2391`'s overlapping zero-handover pool (`da:ov`) beat shipped `BzReader` at 1T (`1058.8` vs `1288.9 ms`, `-17.9%`) and 4T (`290.4` vs `311.0 ms`, `-6.6%`), yet collapsed at 8T (`194.3` vs `180.2 ms`), 10T (`212.0` vs `178.6 ms`), and 12T (`220.9` vs `179.6 ms`), and lost `+47%` on `text-t1` (`56.4` vs `38.3 ms`) due to raw `Segmented` fallback (instead of `LazyCells`), `t + 2` oversubscription, `4*t` cold FIFO slots (`29-43 MiB`), `Mutex`/`HashMap` commit overhead, and uncapped concurrent fallback walks.

**Bounded question:** Does uniting Mechanisms 1 + 2 + 3:
- eliminate `#2392` `C3`'s `records`, `random`, `runs`, and `pattern` guard regressions AND `#2391`'s `text` deficit;
- reduce paid end-to-end decoder cost (both instructions/cache traffic and 1T/2T elapsed wall & CPU time) relative to BOTH `#2391` (`B0_da_v2`) and `#2392` (`B1_dm_c3`) and shipped `P0_ship`;
- isolate the exact causal shares of `#2392`'s reverse `OpenLF` regression on non-stationary Wikidata-shaped blocks (`D1_lf_repaired` vs `B2_dm_v4_lf` vs `V2_dmtf_v2_dual2inl`); and
- quantify the separable value of plugging `#2391`'s `V2_a32_k12` into `mibz2::parallel::StreamDecoder::new_lazy_as` (`P1_ship_v2kernel`) vs full zero-handover (`V3`/`V4`)?

## 2. Exact Semantics, Safety & Measurement Contract

- **Exactness oracle (Rule 0):** Full byte-exact output equality against `mibz2::decode` and Python `bz2` (SHA-256 + byte length) on every corpus and every arm; `13/13` malformed-input `ErrorKind` parity on sequential and bounded-LIFO parallel paths; exhaustive unit tests for the `O(pos)` in-place `OutQ16 -> L` linear merge (including `orig_ptr` inside thin run, `orig_ptr` inside thick strip, mid-block bailout, multi-epoch `OutQ16`, empty/1-byte/all-thick/all-thin blocks) and differential AVX2-vs-scalar MTF checks.
- **Safety:** `#![forbid(unsafe_code)]` on `open_core/*`, `pipeline.rs`, `pool.rs`, `stream_adapter.rs`, `lib.rs`. The only `unsafe` block is the existing `#2392`/`#2404`-repaired AVX2 `STEPS[32]` MTF loop in `direct_mtf.rs` (`#![deny(unsafe_op_in_unsafe_fn)]`, with bit-exact scalar fallback); zero new unsafe column or pool code.
- **No root or queue edits:** Zero changes to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Wall time vs CPU time distinction (PERFORMANCE-POLICY.md §2c):**
  - Every timed run records **both** elapsed wall time (`Instant`) and CPU time (`CLOCK_THREAD_CPUTIME_ID` at 1T, `CLOCK_PROCESS_CPUTIME_ID` at `t > 1`), reporting wall-derived throughput and CPU-derived throughput separately.
  - Because this environment is a 2-vCPU Xeon Haswell cloud VM (not the 10-core i9-10900K), VM multi-thread wall time is diagnostic only and never claimed as a physical i9 speedup; Callgrind (`D1=32K / L2=256K / L3=2M` 8W-i9 slice + `--branch-sim=yes`) models L2/L3 cache pressure, and any passing candidate receives an exact actionable §2c/#2397 physical i9 transfer screen specification.

## 3. Corpora & Arms

- **Primary Open & Mixed Corpora:** `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn` (exact `#2392` deterministic generator), plus `wikidata_mix_nonstat` (deterministic 16-block multi-regime JSON/BWT stream: 6 non-stationary Open blocks with dense `chunk 0` prefixes + 4 chimeric dense-tail blocks + 6 dense non-Open blocks, matching real Wikidata's ~54%/46% split).
- **Text & Secondary Guards:** `text`, `records`, `random`, `runs`, `pattern`, `onebyte` (deterministic generator matching `ab gen`), plus `open_low_rn_runts`.
- **Arms:**
  - `P0_ship`: shipped `mibz2::BzReader` (`new` at 1T, `parallel(t)` at `t > 1`)
  - `P1_ship_v2kernel`: `mibz2::parallel::StreamDecoder::new_lazy_as::<DenseAnchorOpenCells>` (separable `#2391` kernel inside production's scanner-worker pipeline, `LazyCells` fallback)
  - `B0_da_v2`: `#2391` `V2_a32_k12_dual2inl` (sequential at 1T; `#2391` `da:ov` overlapping pool at `t > 1`)
  - `B1_dm_c3`: `#2392` `C3_fwd_dmtf_col1rc` (sequential at 1T; `#2392` barrier pool at `t > 1`)
  - `B2_dm_v4_lf`: `#2392` `V4_lf_dmtf_co_k12_s32` (exact `#2392` OpenLF baseline)
  - `D1_lf_repaired`: diagnostic OpenLF arm removing `chunk0_dense` irreversible bailout, delegating `ColumnDirect` to `V2MaximalSink`, and adding `InlLong` inline fast-`LONG` spelling
  - `V1_dmtf_v2_inllong`: Mechanisms 1 + 2 (`InlLong` + `LazyCells` fallback, sequential 1T / bounded-LIFO pool `t > 1`)
  - `V2_dmtf_v2_dual2inl`: Mechanisms 1 + 2 (`Dual2Inl` + `LazyCells` fallback, sequential 1T / bounded-LIFO pool `t > 1`)

## 4. Frozen Decision Rules & Finite Budget

- **Rule 0 (Exactness & Safety):** 100% parity (SHA-256 + length) across all arms × corpora × builds (`default` and `JCC-32B`), `13/13` malformed `ErrorKind` parity, all unit & differential tests pass, `cargo clippy --release --all-targets -- -D warnings` clean. Any failure halts timing until fixed.
- **Rule 1 (Deterministic Cache, Branch & Heap Dissection — Callgrind `JCC-32B`, `D1=32K/L2=256K/L3=2M`):**
  - `V1`/`V2` must achieve `<= 0.97x` total `Ir` vs `B1_dm_c3` on at least 3/5 primary corpora AND `<= 1.00x` `Ir` vs `B0_da_v2` on `open_low_rn`/`open_mid_rn`/`wikidata_mix_nonstat` (proving Direct AVX2-MTF eliminates `v2.maximal` overhead without regressing dense-anchor spelling).
  - `V1`/`V2` must preserve `CO-L1RC` L3 write reduction (`0 B` `bwt_out`, `0 B` `lanes` arena) and achieve `0` Huffman replays across all 12 corpora.
  - `D1_lf_repaired` vs `B2_dm_v4_lf` vs `V1`/`V2` must decompose the `Ir`, `Bcm`, `D1mr`, `L2/L3` miss, and route-demotion deltas on `wikidata_mix_nonstat` and `open_mid_rn`.
- **Rule 2 (Paid 1T Paired Confirmation — `n = 11` interleaved rounds, pinned CPU 0, both `default` and `JCC-32B`, `COLD64M` 64 MiB LLC flush between arms):**
  - Validity: `IQR / median <= 0.06` (cells above 0.06 marked `INVALID`, never counted as wins).
  - Primary gain: `V2_dmtf_v2_dual2inl` or `V1_dmtf_v2_inllong` beats `B1_dm_c3` (`CI_hi < 1.00`) on `>= 4/5` primary corpora, beats `B0_da_v2` (`CI_hi < 1.00`) on `wikidata_mix_nonstat` and `text` (`<= 0.80x` on `text` via `LazyCells`!), and matches or beats `B0_da_v2` on Open corpora (`<= 1.01x` median).
- **Rule 3 (Guard Repair Gate — `n = 7` interleaved rounds, `COLD64M`, `default` & `JCC-32B`):**
  - On `records`, `random`, `runs`, `pattern`, `text`, `onebyte`, `open_low_rn_runts`: `V1`/`V2` must eliminate `#2392` `C3`'s regressions (`<= 1.02x` vs `B0_da_v2` and `<= 1.02x` vs `P0_ship` on `records`, `random`, `runs`, `pattern`, `text`, with `CI_lo <= 1.03x` on all `VALID` guard cells).
- **Rule 4 (2T Parallel & Pool Scaling Diagnostic — `n = 9` interleaved rounds, `COLD64M`, reporting elapsed wall AND process CPU separately):**
  - `V2` bounded-LIFO zero-handover pool beats `B1_dm_c3` barrier pool and `P0_ship` on `>= 4/5` primary corpora in steal-free process CPU and preserves/improves `B0_da_v2` `da:ov` pool heap/slot footprint (`<= 0.50x` live output slot memory at `t = 8..12` by construction: `min(2*w, 16)` vs `4*t`), with zero lock-allocation churn.
  - Measure `P1_ship_v2kernel` vs `P0_ship` at 1T and 2T to quantify the separable kernel value inside production's scanner-worker pipeline.
- **Finite Budget:** One bounded session (<= 90 minutes compute/wall total; <= 30 min Callgrind, <= 20 min paired timing). If an arm fails a rule, either diagnose and perform at most one substantiated architectural rescue (appending results, preserving failed arms) or record a scoped obstruction.

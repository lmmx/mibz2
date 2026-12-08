# Pre-Data Protocol: `decoder-composition--denser-anchor-quadspell-cycle-pool`

- **Investigation ID:** `decoder-composition--denser-anchor-quadspell-cycle-pool`
- **Programme:** `decoder-composition`
- **Base commit (`origin/master`):** `72af68ae94417d182cde4923c724e90744208127`
- **Mechanisms:**
  1. `denser-decoupled-cycle-anchors` (**M1**)
  2. `quad-inline-deferred-flush-cycle-spell` (**M2**)
  3. `zero-handover-overlapping-scanner-pool` (**M3**)
- **Draws on (provenance only):**
  - `research/composition-probes/cycle-ordered-slab-simd-open@72af68ae` (`CO-L1RC`, `A=16`, stateless-cut L1d slab SIMD RLE1+CRC32)
  - `research/composition-probes/wide-overlaid-pipelined-open@72af68ae` (`V2b_L16_S8_E2a_W4`: `Slot4` direct-offset OutQ16 + `OverlaidAos6`)
  - `research/composition-probes/parallel-fused-open-pipeline@72af68ae` (safe magic-indexed parallel block discovery)
- **Frozen date:** `2026-12-02` (prior to any measured timing or Callgrind run).

---

## 1. Research Question & Architectural Complementarities

`cycle-ordered-slab-simd-open` (`CO-L1RC`) eliminated `OpenCells`'s `900 KiB` `bwt_out`, `80 KiB` stitched `lanes` arena, 2-pass chunk permutation, and cold-L3 `unrle` + `crc32`, cutting 2 MiB L3 write misses `-64.5%..-91.0%` and full E2E CPU `-5.1%..-13.5%` vs `V2b_L16_S8_E2a_W4`. However, it left **three major cross-stage architectural bottlenecks** unexploited:

1. **M1 (`denser-decoupled-cycle-anchors`) — Breaking the stitched-slab `A > 16` wall:**
   - In stitched walk (`lanes.rs`, PR #2383), raising anchor count `A > 16` hits a hard `4 KiB * A` arena-explosion wall (`129–273 KiB`, `+17%` 2 MiB L3 `DLmw`).
   - Because `CO-L1RC` decouples slabs from anchors (1 single L1d slab for the whole block), raising `A` from `16` to `32`, `64`, or `128` costs only `~2 KiB` of metadata (zero extra slabs!), using a flat linked-run pool (`run_pool: Vec<TapeRun>` + `[u32; A]` head/tail pointers, zero per-anchor `Vec` allocs) and `O(1)` modular anchor-index resolution.
   - Expected effect: shrinks the exponential straggler tail (`H_A / A`) from `21.1%` (`A=16`) to `12.7%` (`A=32`), `7.4%` (`A=64`), and `4.2%` (`A=128`), keeping `K ∈ {8, 12, 16}` LFB chase lanes saturated across the entire block instead of decaying to `K = 1` for the final 15–20%.

2. **M2 (`quad-inline-deferred-flush-cycle-spell`) — Eliminating `CO-L1RC`'s `+27.6M..+42.8M` Phase B instruction tax:**
   - In `CO-L1RC`, Phase B `spell_cycle_fused` alone executes `54.1M Ir` (`open_low_rn`) and `92.2M Ir` (`open_mid_rn`) — more than `P1_v2b_w4`'s entire 4-lane chase+spell+stitch (`40.8M` / `80.8M`).
   - Unlike GPR-saturated `Walk::run::<4>`, decoupled Phase B has zero `edges`/`j` lanes so all 15 x86-64 GPRs are free.
   - M2 combines: (a) **deferred `total_bwt` accounting** (removing per-word `total_bwt += wl` and `total_bwt > n` checks from the inner loop; charging `total_bwt += cut` only inside `#[cold] flush_slab_simd` once per `16 KiB`), (b) **overrun-padded `SLAB + 4*INLINE` slab** with fixed-`[u8; 16]` safe writes (`#![forbid(unsafe_code)]`), and (c) **batched 1x / 2x-dual / 4x-quad inline spelling** using sign-bit OR (`((l0 | l1 | ...) as i8) >= 0`, since `LONG = 255` has bit 7 set while all inline lengths `1..=16` have bit 7 clear) to amortize `LONG` and flush checks across 2 or 4 words.

3. **M3 (`zero-handover-overlapping-scanner-pool`) — True overlapping zero-handover scanner-worker coupling:**
   - Prior `pipeline.rs::decode_parallel_sink` incurred a full-file pre-scan barrier (`run_finder(data)` before starting any worker) plus a per-window `std::thread::scope` thread spawn/join barrier every 16 blocks.
   - M3 replaces this with a persistent streaming worker pool fed by a chunked safe SWAR magic-boundary scanner (`parallel_bitstream_scan::finder::find_range` in `512 KiB` windows) over a bounded job queue + continuous ordered commit + bounded output-buffer recycling, with zero symbol handover, zero `900 KiB` `bwt_out`, and zero pre-scan/window barriers.

---

## 2. Exact Semantics, Controls & Measurement Contract

- **Exactness contract:** Byte-exact uncompressed output and exact malformed-input `ErrorKind` parity against `mibz2::BzReader` (13/13 malformed vectors + synthetic multi-cycle, periodic, corrupt-rho, RLE1 `c == count` boundary, multi-stream, false-magic, and chimeric Open-to-random blocks).
- **Safety contract:** `#![forbid(unsafe_code)]` across 100% of the decoder library (`src/lib.rs`, `src/open_core/*`, `src/pipeline.rs`, `src/stream_open.rs`, `src/fast_seg.rs`, `src/pool.rs`); `unsafe` strictly confined to `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` in the `src/main.rs` timing harness. Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Matched Controls (all charging full decode to `Vec<u8>` + exact stream CRC32):**
  - `C0_ship`: shipped `mibz2::BzReader` (1T) / `mibz2::BzReader::parallel` (`t=2`)
  - `C1_v2b`: matched chunk-streamed `V2b_L16_S8_E2a_W4` (`Slot4` + `OverlaidAos6` + 4-lane stitched walk)
  - `C2_co16`: matched `cycle-ordered-slab-simd-open` (`A=16, K=12, S=16K`, unbatched `spell_cycle_fused`)
  - `C2_co8`: matched `cycle-ordered-slab-simd-open` (`A=16, K=8, S=16K`)
- **Primary Corpora (4 Open-regime deterministic corpora, identical to `cycle-ordered-slab-simd-open`):**
  - `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`
- **Guard Corpora (7 non-Open & edge-case corpora):**
  - `text`, `runs`, `records`, `random`, `pattern`, `onebyte`, `open_low_rn_runts`
- **Builds & Cache Regimes:**
  - Both `default` (`-C target-cpu=native` / standard release) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=jcc+fused+jmp"`).
  - Both `WARM` and `COLD64M` (64 MiB LLC thrash buffer touched between timed repeats).
  - Single-thread CPU timing via `CLOCK_THREAD_CPUTIME_ID` pinned to CPU 0 (`taskset -c 0`), interleaved rotating round order (`n = 11` primary, `n = 7` guards); `VALID` cell requires both arms `IQR/median <= 0.08`.
  - Deterministic profiling via Valgrind Callgrind (`D1=32 KiB 8-way`, `L2=256 KiB 4-way`, `L3=2 MiB 16-way` 8W-slice) + `objdump -d` codegen audit + exact heap breakdown.

---

## 3. Frozen Decision Rules

- **Rule 0 (Exactness & Safety — HARD GATE):** 100% bit-exact SHA-256 parity across all corpora × arms in both `default` and `JCC-32B` builds; 13/13 malformed `ErrorKind` parity; `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, and `cargo test --release` all pass with zero warnings.
- **Rule 1 (Deterministic Instruction, Cache & Heap Gate):**
  - M2 cuts Phase B `p_spell_walk` `Ir` by `>= 15%` vs `C2_co16` on `>= 3/4` primary corpora, with `0 vzeroupper` and `0 memset` in hot chase/spell loops.
  - M1+M2 preserves `L3_2M DLmw <= 0.40x` of `C1_v2b`, `L2_256K DLmr <= 0.65x` of `C1_v2b`, and `walk_bwt_kib <= 1.02x` of `C2_co16` (`0 B` `bwt_out`, `0 B` `lanes` arena).
- **Rule 2 (Paid End-to-End CPU & Pool Gate):**
  - **Track A (isolated Walk+RLE1+CRC32, `JCC-32B COLD64M`, `n=11`):** Composed `M1+M2` achieves `<= 0.97x` vs matched `C2_co16` on `>= 3/4` primary corpora (and `<= 0.85x` vs stitched `A0_w4_stitch`).
  - **Track B (full 1T end-to-end, `JCC-32B COLD64M` & `default WARM`, `n=11`):** Composed `M1+M2` achieves `<= 0.92x` vs `C1_v2b` (`>= 3/4` primary corpora) and `<= 0.98x` vs `C2_co16` (`>= 3/4` primary corpora).
  - **Track C (M3 `t=2` overlapping scanner-worker pool vs `C0_ship` `BzReader::parallel(2)` and barrier pool):** Beats `C0_ship` on all 4 primary corpora and beats barrier-pooled `C1_v2b`/`C2_co16` on wall and/or total CPU (documenting 2-vCPU VM steal IQR honestly).
- **Rule 3 (Guard Panel, `COLD64M`, `default` + `JCC-32B`, `n=7`):** Zero `VALID` regressions with `CI_lo > 1.03x` vs `C1_v2b`.

---

## 4. Finite Effort & Compute Budget

- **Total wall-clock cap:** `60 minutes` from pre-data commit (hard stop before custody deadline `23:48:19Z`).
- **Stage 1 (Build + Screen + Dissection):** Scaffold standalone crate, pass Rule 0, run Track A factorial sweep (`A ∈ {16, 32, 64, 128}`, `K ∈ {8, 12, 16}`, `Spell ∈ {base, defer1, dual2, quad4}`), inspect `objdump` + Callgrind `L2_256K`/`L3_2M`, allow at most 1 bounded V2 refinement from diagnostic findings.
- **Stage 2 (Confirmation):** Full paired `n = 11` Track A & B (`default` + `JCC-32B`, `WARM` + `COLD64M`), `n = 7` 7-corpus guard panel, Track C `t = 2` overlapping pool benchmark, heap census, and `data/MANIFEST.sha256`.
- **Stage 3 (Publish & Depart):** Write `REPORT.md`, `findings.tsv`, delta `frontier/deltas/2026-12-02-denser-anchor-quadspell-cycle-pool.md`, pass `frontier.py check`, push branch, open PR, release hold, run `swarm.py depart`.

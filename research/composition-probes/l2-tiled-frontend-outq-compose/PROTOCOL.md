# Pre-Data Frozen Protocol: `decoder-composition--l2-tiled-frontend-outq-compose`

- **Investigation ID:** `decoder-composition--l2-tiled-frontend-outq-compose`
- **Programme:** `decoder-composition`
- **Base commit (`origin/master`):** `cf19d5d62a0558e5f946f142367d1971f27d6026`
- **Session ID:** `4ca9c4e052a9`
- **Mechanisms:**
  1. `l2-tiled-huff-mtf-outq-phase-decouple` (M1)
  2. `tile-batched-mtf-outq-scatter` (M2)
- **Provenance (`--draws-on`):**
  - `docs/journal/2026-12-03-composition-transfer/results.md` (`#2422` physical i9-10900K transfer screen, `1d0747fb`)
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool` (`#2391`)
  - `research/composition-probes/zero-outq-forward-dense-anchor` (`V6_priv_hot_outq`, `C2_defoutq`, `V6c_out_nomemset`)
  - `research/composition-probes/zero-handover-high-concurrency-pipeline` (L3-bounded zero-handover pool & `ColumnDirect` `text` bailout)
  - `research/fused-scan-mtf` (`fused_huff`, `V2MaximalSink`, `V4L2Scratch`)

---

## 1. Research Question & Physical Motivation

Physical i9-10900K measurements (`#2422`, `1d0747fb`) established that `#2391` (`denser-anchor` + `zero-handover` pool) transfers at **0.821×** shipped `BzReader` at 1T (`1,059 ms` vs `1,289 ms` on Wikidata ×4) and **0.931×** at 4T, while `#2392` recovered at 10T (`0.990×`) and won at 12T (`0.968×`) via lower L2/L3 write traffic under Comet Lake's 20 MiB shared L3 (`2.0 MiB/core` at 10 cores).

Inside `#2391` (`V2_a32_k12_dual2inl` + `zero-outq`), the front-end (`read_item_fused -> V2MaximalSink -> StreamOpenSink -> Slot4 OutQ16`) accounts for **~50% of 1T CPU**. Every `4 KiB` Huffman symbol chunk (`CHUNK_LEN = 4224`, ~100–220 callbacks per 900 KiB Wikidata block) interleaves three competing L1d working sets inside a `32 KiB` 8-way L1d cache:

1. `fused_huff`: `4..6 × 4 KiB` root Huffman LUTs (`16–24 KiB`) + `4 KiB` chunk = **`20–28 KiB`**,
2. `V2MaximalSink`: AVX2 bitmap prescan + `k < 32` MTF (`vzeroupper` transition every 4 KiB) + `v2.maximal` writes,
3. `StreamPass::push_runs`: `256` active `Slot4 OutQ16` byte-bucket write pointers (`256 × 64 B = 16 KiB` cache lines + `4 KiB` metadata = **`20 KiB`**).

Because `24 KiB + 20 KiB = 44 KiB > 32 KiB` L1d, interleaving Huffman and 256-way `Slot4 OutQ16` scatter every 4 KiB forces continuous L1d mutual eviction (~100–220×/block) plus repeated AVX2/scalar transitions. Conversely, fusing per-symbol AVX2 MTF directly into `Slot4 OutQ16` (`#2392` `flush_chunk_slot4_avx2`) failed due to YMM+OutQ register pressure (`+11.5M Ir`, `2× DLmr`).

**Question:** Does phase-decoupling Huffman LUT decoding (`16–24 KiB`) from AVX2 MTF and 256-way `Slot4 OutQ16` scatter (`20 KiB`) at L2-tile granularity (`T ∈ {16, 32, 64, 128} KiB` and whole-block `u8` staging), in both 2-phase (`Huff | MTF+OutQ`) and 3-phase (`Huff | AVX2 MTF | OutQ` + `V4L2Scratch` tile kernel) schedules, cut `D1mr`, `vzeroupper`/reload overhead, and paid 1T/`par2` CPU on real pinned `wikidata.bz2` while preserving L3-bounded parallel memory footprint and zero-replay `ColumnDirect` `text` + guard cleanliness?

---

## 2. Exact Controls & Candidate Arms

All library code under `research/composition-probes/l2-tiled-frontend-outq-compose/src/` enforces `#![forbid(unsafe_code)]` (reusing existing safe public entry points in `fused-scan-mtf`, `parallel-bitstream-scan`, and `mibz2`; `unsafe` confined strictly to `clock_gettime` in `src/main.rs`).

### Matched Controls
- `C0_ship`: Shipped `mibz2::BzReader` (1T and `BzReader::parallel(t)`).
- `C1_2391_orig`: Matched `#2391` (`V2_a32_k12_dual2inl`, `4 KiB` coupled `Huff -> MTF -> Slot4 OutQ16`, eager `out.resize`).
- `C2_defoutq`: Matched `zero-outq` deferred `Slot4 OutQ16` (`4 KiB` coupled, zero Non-Open `memset(0)`).
- `C3_priv_hot`: Matched `zero-outq` `V6_priv_hot_outq` (`4 KiB` coupled, persistent worker-private hot `OutQ16`, zero per-block `memset(0)`).

### Stage 1 Candidates (L2-Tile Phase Decoupling Sweep)
- **M1 (2-phase: `Huff` fills `T KiB` L2 tile -> `4 KiB` sub-tile `MTF -> Slot4 OutQ16`):**
  - `M1_t16_sub` (`T = 16 KiB`), `M1_t32_sub` (`T = 32 KiB`), `M1_t64_sub` (`T = 64 KiB`), `M1_t128_sub` (`T = 128 KiB`), `M1_whole_sub` (whole-block `u8` staging control).
- **M2 (3-phase: `Huff` fills `T KiB` tile -> uninterrupted `AVX2 MTF` across all sub-tiles -> uninterrupted `Slot4 OutQ16` scatter over tile's `maximal` runs, then clear):**
  - `M2_t32_3ph` (`T = 32 KiB`), `M2_t64_3ph` (`T = 64 KiB`), `M2_t128_3ph` (`T = 128 KiB`), `M2_whole_3ph` (whole-block 3-phase control).
  - `M2_v4l2_3ph`: Direct `fused_scan_mtf::l2_fused::read_item_v4_l2_with_scan` (`V4L2Scratch` register-pinned 16×4 KiB tile AVX2 MTF with stack-local `cnt: [u32; 256]`) -> `Slot4 OutQ16` scatter!
- **All M1/M2 arms** include calibrated prefix admission (`est_syms >= 0.42 * max_len` upfront zero-replay `ColumnDirect` bailout) so `text` and non-Open blocks never allocate or touch `OutQ16`.

### Stage 2 Composition & Targeted Rescue (Contingent on Stage 1 Callgrind + Timing)
- Compose the winning Stage 1 front-end arm with:
  - `priv_hot_outq` (`V6`) vs `out_nomemset` (`V6c`, `0 B` extra heap),
  - L3-bounded overlapping zero-handover pool (`workers + 1` threads, `ready_bytes_cap = 8 MiB`, `max_inflight = (workers + 6).clamp(6, 18)`, LIFO hot-buffer reuse, `<= 64 KiB` inline small-stream bypass),
  - Up to 2 targeted Stage-2 mechanistic refinements driven strictly by Stage 1 Callgrind attribution (e.g., tile-streamed `V4L2` callback eliminating whole-block `maximal` allocation, or `V2_a32_k12_inllong` guard pairing).

---

## 3. Corpora, Harness & Measurement Contract

- **Primary corpus:** Canonical pinned `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `11,854,933` compressed bytes, `209,700,196` decoded bytes, 12 streams, 431 blocks: 233 Open + 198 Non-Open).
- **Callgrind primary slice:** Canonical window `w00.bz2` (`37` real Wikidata blocks, `19,800,013` decoded bytes, built identically via `examples/windows`).
- **Guard corpora (`ab gen --scale 4`):** `text`, `records`, `random`, `runs`, `pattern`, `onebyte`.
- **Correctness & malformed suite:** `alpha258_patch`, `cross_chunk_run`, `multistream_4x`, `false_magic_8x`, and `13/13` malformed `.bz2` `ErrorKind` parity tests on both 1T and overlapping pool.
- **Timing methodology:**
  - Both `default` and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`) builds.
  - Rotating paired rounds (`n = 9` confirmation on primary `wikidata.bz2`, `n = 5..7` on guards), pinned CPU 0 for 1T, `WARM` and `COLD64M` (`64 MiB` cache scrub between runs).
  - Report steal-free `CLOCK_THREAD_CPUTIME_ID` (1T) / `CLOCK_PROCESS_CPUTIME_ID` (`par2`) AND `CLOCK_MONOTONIC` wall time separately, with median, IQR, 95% bootstrap CI of paired ratios, and win counts.

---

## 4. Frozen Decision Rules

- **Rule 0 (Exactness & Safety — Hard Gate):** `cargo test --release`, `cargo clippy --release --all-targets -- -D warnings`, `cargo fmt --check`, `#![forbid(unsafe_code)]` on 100% of library code, 100% SHA-256 parity on all corpora (`wikidata.bz2` + 6 guards + 4 synthetic), bit-for-bit `edges[..m]` and `counts` parity against `C2_defoutq` on all Open blocks of `wikidata.bz2`, and `13/13` malformed `ErrorKind` parity (1T + pool).
- **Rule 1 (Deterministic Callgrind & Memory Gate on `w00.bz2`):** Measure `L1d=32K/L2=256K` and `L3=2M` Callgrind (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`, `Bi`) and exact per-worker peak scratch heap. L1d thrashing hypothesis is **CONFIRMED** if phase-decoupling reduces `D1mr` by `>= 10%` on `w00.bz2` with `L3_2M (DLmr + DLmw)` growth `<= 5%`.
- **Rule 2 (Paid End-to-End CPU & Guard Gate on `wikidata.bz2` + 6 Guards):**
  - **PASS / TRANSFER-ELIGIBLE:** Disjoint CPU win (`95% CI upper <= 0.980x`, `>= 7/9` wins) vs matched `C2_defoutq` (or matched `C3_priv_hot` when composed with `priv_hot_outq`) on `wikidata.bz2` `1T COLD64M` in BOTH `default` and `JCC-32B`, `par2` process CPU `<= 0.990x` vs matched control, and `0/12` `VALID` guard regressions (`CI_lo > 1.030x` across 6 guards × 2 builds).
  - **PARTIAL:** Reproducible deterministic (`D1mr`/`Ir`/`L2`) or sub-2% CPU / `text` / `par2` improvement below the `<= 0.980x` bar -> report exact numbers and scoped mechanism.
  - **SCOPED OBSTRUCTION / STOP:** All tested tile sizes (`16..128 KiB`, whole-block) and 2-phase/3-phase/`V4L2` schedules fail to beat matched `C2_defoutq`/`C3_priv_hot` on `wikidata.bz2` -> document exact Callgrind causal mechanism and stop cleanly.
- **Rule 3 (Physical Validation Boundary):** 2-vCPU Haswell VM timings are diagnostic only and never establish physical i9-10900K wall-time transfer or production adoption. Any surviving candidate emits an exact `bench/cooperative/LIFECYCLE.md` schema-2 physical i9-10900K diagnostic specification as its next eligible action; zero edits to root `src/`, `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## 5. Finite Budget

- Maximum wall-clock research time: **3 hours** in this session.
- Maximum stages: **Stage 1 (mechanistic dissection + tile/phase sweep) + Stage 2 (composed winner + L3-bounded pool + up to 2 Callgrind-driven refinements)**.
- Zero workstation spend, queue mutations, or production code edits under this investigation.

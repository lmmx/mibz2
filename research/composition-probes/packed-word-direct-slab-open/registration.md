# Pre-Data Registration: `packed-word-direct-slab-open`

- **Investigation:** `decoder-composition--packed-word-direct-slab-open` (programme `decoder-composition`)
- **Session:** `b273cfe44f6c`
- **Base commit:** `bed8788dfcf4a598cba8d37fb10114876327a96e` (`origin/master`)
- **Branch:** `research/packed-word-direct-slab-open`
- **Mechanisms:**
  1. `packed-word16-zero-lens-batch4-spell` — Eliminates `lens: Vec<u8>` completely by packing word length `0..=15` (or `LONG = 0xFF`, spilling exact `len == 16` into `spelling`) into byte 15 of aligned `[u8; 16]` entries (`PackedWord16`) inside `OverlaidAos6`, composed with a 4-wide unrolled Phase-B spelling loop (`BatchSpell4`) that issues 4 independent `PackedWord16` loads per iteration, checks `(l0 | l1 | l2 | l3) < 16` in one branch, hoists a single 64-byte slice headroom check per 4 codes, and removes per-code `total_bwt` updates.
  2. `direct-out-zerocopy-quadfree-slab-rle-crc` — Eliminates `arena.slab` double-copying in `CO-L1RC` by spelling directly into L1d-hot `8–16 KiB` windows of `out`, applying the exact 2-line Stateless RLE1 Cut Theorem, scanning the L1d-hot window for any 4-identical-byte quad (`aaaa`), and on quad-free windows skipping `rle::unrle` and tail `copy_within` completely to run `mibz2::crc::update_with` (PCLMULQDQ) directly in-place on `out[win_start..win_start+cut]`. Quad-containing windows preserve the `0..first_quad` prefix in-place and expand only `first_quad..cut` through a `<= 16 KiB` L1d scratch via `mibz2::rle::unrle`.
- **Complementary composition:** Combines Mechanisms 1 & 2 with dense decoupled anchors (`S = 32, 64` at `0 B` extra slab memory in flat code-tape `CO-L1RC`), `Slot4 OutQ16`, `OverlaidAos6`, `ColumnDirect` zero-replay `text` bailout (`r/n >= 0.21` at chunk 0), and `SafeF4` parallel 48-bit magic scanning (`t = 1` and `t = 2`).
- **Provenance (`--draws-on`):**
  - `research/composition-probes/cycle-ordered-slab-simd-open@72af68ae94417d182cde4923c724e90744208127`
  - `research/composition-probes/wide-overlaid-pipelined-open@72af68ae94417d182cde4923c724e90744208127`
  - `research/composition-probes/openlf-decoupled-overlaid@72af68ae94417d182cde4923c724e90744208127`
  - `research/fused-scan-mtf@72af68ae94417d182cde4923c724e90744208127`

## 1. Research Question & Motivation

In `#2378` (`cycle-ordered-slab-simd-open`), Callgrind (`v2_callgrind_all.tsv`) showed that while `CO-L1RC` slashed 8W-slice `2 MiB` L3 write misses by `-64.5%..-91.0%` and beat `#2360`'s `V2b_L16_S8_E2a_W4` by `-5.1%..-13.5%` CPU, it still paid two major avoidable costs:
1. **Phase-B `spell_cycle_fused` consumed `27.56M–92.24M Ir` (`26%–29%` of the entire decoder, ~60 instructions/code)** because each code performed two separate bounds-checked loads (`lens[code]` + `inline16[code]`, touching two cache lines at `K = 1` serial), per-code `LONG` branches, per-code `slab[fill..fill+16]` bounds checks, per-code `total_bwt += wl`, and per-code `fill >= SLAB` branches.
2. **Slab-copy `p_rle_crc` rose `+12%..+21%` (`+2.26M..+2.89M Ir`)** because `spell_cycle_fused` copied every BWT byte into `arena.slab` and `rle::unrle` copied every byte a second time into `out` plus `slab.copy_within` on every overhang—even though real Wikidata blocks average only ~7 RLE1 runs per 900 KiB block (`> 88%` of 8–16 KiB windows are quad-free).
3. **Dense anchors (`S = 32, 64`) in flat code-tape cost `0 B` extra slab memory** (unlike stitched walks where `S * SLAB` balloons to `129–273 KiB`), relieving `K = 8..12` anchor starvation without rolling-drain complexity.

Can composing `PackedWord16 + BatchSpell4` + `DirectOutSlab` + dense anchors (`S = 32..64`) + `ColumnDirect` zero-replay `text` bailout + `SafeF4` in a 100% `#![forbid(unsafe_code)]` standalone decoder cut Phase-B `Ir`, RLE1/CRC `Ir`, L2/L3 misses, and paid end-to-end CPU cleanly below both `V2b_L16_S8_E2a_W4` and `S = 16` `CO-L1RC`?

## 2. Controls & Experimental Arms (Same Binary, Same Harness)

- **`C0_ship`**: shipped `mibz2::BzReader` (streaming `OpenCells` / `Segmented`; `mibz2::decode_parallel(2)` for `t = 2`).
- **`C1_v2b_w4`**: `#2360` `V2b_L16_S8_E2a_W4` (`Slot4 OutQ16` + `OverlaidAos6` + coupled 4-lane stitched walk + `bwt_out` + `unrle` + `crc`).
- **`C2_co12_s16_s8`**: `#2378` SOTA `CO-L1RC` (`K=12, S=16, SLAB=8 KiB`, separate `inline16` + `lens`, `arena.slab` -> `rle::unrle` -> `out`).
- **`A1_co12_s32_s8`** / **`A1b_co12_s64_s8`**: Dense-anchor ablation (`S = 32, 64`, `K = 12, SLAB = 8 KiB`, `0 B` extra slab heap).
- **`A2_pw16_b4_slab`**: `PackedWord16` (`15 B + len`, zero `lens`) + `BatchSpell4` into `arena.slab` (`K = 12, S = 16, SLAB = 8 KiB`; isolates Mechanism 1).
- **`A3_direct_out_s16`**: `DirectOutSlab` zero-copy quad-free RLE1+CRC32 with separate `inline16 + lens` (`K = 12, S = 16, W = 8 KiB`; isolates Mechanism 2).
- **`P1_full_k8_s32_w8`**: Full composition (`PackedWord16` + `BatchSpell4` + `DirectOutSlab` + `K = 8, S = 32, W = 8 KiB` + `ColumnDirect`).
- **`P2_full_k12_s32_w8`**: Full composition (`K = 12, S = 32, W = 8 KiB` + `ColumnDirect`).
- **`P3_full_k12_s32_w16`**: Full composition (`K = 12, S = 32, W = 16 KiB` + `ColumnDirect`).
- **`P4_full_k12_s64_w16`**: Full composition (`K = 12, S = 64, W = 16 KiB` + `ColumnDirect`).

## 3. Corpora & Measurement Contract

- **Primary Open panel (4 corpora, deterministic generator matching `#2378`):** `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`.
- **Guard panel (8 corpora):** `text`, `records`, `random`, `runs`, `pattern`, `onebyte`, `open_low_rn_runts`, plus `rle_dense_open` (sparse Open-routed corpus injected with dense RLE1 quads to stress `DirectOutSlab`'s quad-containing slow path).
- **Builds:** Dual release binaries (`opt-level = 3`, `codegen-units = 1`, `debug = "line-tables-only"`):
  1. `default` (`RUSTFLAGS=""`)
  2. `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`)
- **Timing discipline:** Pinned to CPU 0 (`taskset -c 0`), steal-free `CLOCK_THREAD_CPUTIME_ID`, paired rotating round order (`n = 11` for primary Track A & Track B; `n = 7` for guards and `t = 2` parallel wall), both `WARM` and `COLD64M` (`64 MiB` cache-eviction sweep between invocations). Bootstrap 95% CI on paired arm/control ratio; cell marked `VALID` iff `IQR/median <= 0.10` for both arms.
- **Deterministic hardware-independent counters:** Valgrind Callgrind simulating exact i9-10900K cache hierarchy (`L1d = 32 KiB 8-way`, `L2 = 256 KiB 4-way`, `L3_2M = 2 MiB 16-way` per-worker slice) + `objdump -d` instruction / `%rsp` spill / call / `vzeroupper` audits.

## 4. Frozen Decision Rules (Rules 0–3)

- **Rule 0 (Exactness & Safety — hard gate):**
  - `#![forbid(unsafe_code)]` across 100% of probe crate; `cargo fmt --check`; `cargo clippy --release --all-targets -- -D warnings` clean.
  - Exhaustive unit tests pass: binary ($n = 1..=8$) & ternary ($n = 1..=5$) BWT permutations (covering `len = 1..=15`, `len == 16` spill to `spelling`, `len > 16`, periodic cycles, `S = 16, 32, 64`); exhaustive `DirectOutSlab` RLE1 boundary/straddle/`c == count`/expansion/`RunUnfinished` tests; chimeric sparse-to-dense block; `alpha == 258`; multi-stream concatenation; 8-alignment false-magic stream; 13/13 malformed `ErrorKind` parity vs `mibz2::decode`.
  - `verify` passes with 0 byte/CRC32 mismatches across all 12 corpora x all arms on both `default` and `JCC-32B` binaries.
- **Rule 1 (Deterministic Work & Cache Traffic — Callgrind):**
  - Mechanism 1 (`A2_pw16_b4_slab`) cuts Phase-B `spell` `Ir` by `>= 35%` vs `C2_co12_s16_s8` on `4/4` primary corpora and reduces `lens` heap to `0 B`.
  - Mechanism 2 (`A3_direct_out_s16`) cuts `p_rle_crc` `Ir` by `>= 15%` vs `C2_co12_s16_s8` on `4/4` primary corpora while keeping `L3_2M DLmw <= 1.05x C2_co12_s16_s8`.
  - Best composed arm (`P*`) cuts total end-to-end `Ir` by `>= 8%` vs `C2_co12_s16_s8` on `4/4` primary corpora with `L3_2M DLmr <= 1.02x C2_co12_s16_s8`.
- **Rule 2 (Paid End-to-End CPU Timing):**
  - Track A (isolated Walk+RLE1+CRC32, `JCC-32B COLD64M`): best `P*` beats `C2_co12_s16_s8` disjointly (`CI_hi < 1.000`, `>= 9/11` wins) on `>= 3/4` primary corpora and achieves `<= 0.80x` vs `C1_v2b_w4` on `>= 3/4` primary corpora.
  - Track B (full end-to-end, `n = 11`): best `P*` beats `C2_co12_s16_s8` disjointly (`CI_hi < 1.000`) on `>= 3/4` primary corpora in `JCC-32B COLD64M` and beats `C1_v2b_w4` with `CI_hi <= 0.900` on `>= 3/4` primary corpora across both `default` and `JCC-32B`.
- **Rule 3 (Guards & Parallel Scaling):**
  - Zero `VALID` regressions with `CI_lo > 1.030` vs `C2_co12_s16_s8` across all 8 guard corpora (`COLD64M`, both builds), plus a disjoint win (`CI_hi <= 0.960`) on `text` from `ColumnDirect` zero-replay bailout.
  - Track C (`t = 2` parallel `SafeF4`): best `P*` beats `mibz2::decode_parallel(2)` across `4/4` primary Open corpora.

## 5. Scope & Budget

- **Compute & effort budget:** `<= 120` minutes wall time; at most 2 code iterations (V1 screen + `objdump`/Callgrind diagnosis -> V2 frozen confirmation); zero i9 workstation queue spend.
- **File scope:** Standalone crate and evidence under `research/composition-probes/packed-word-direct-slab-open/` plus one delta under `frontier/deltas/`. Zero edits to root `src/`, root `Cargo.toml`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

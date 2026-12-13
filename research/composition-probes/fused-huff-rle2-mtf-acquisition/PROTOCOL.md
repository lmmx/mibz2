# Protocol: Direct Zero-`syms` Composed Huffman + RLE2 + MTF Acquisition

- **Claim:** `decoder-composition--fused-huff-rle2-mtf-acquisition`
- **Mechanism:** `l1-chunk-fused-huff-rle2-mtf-runs`
- **Base commit (`origin/master`):** `ece864ec2f2e1cb136b04d94f495bb9ad0d90455`
- **Scope:** Local VM development investigation (2-vCPU Intel Xeon @ 2.30 GHz, AVX2/BMI1/BMI2/PCLMULQDQ) plus deterministic Callgrind i9-slice cache/branch simulation (`D1=32K/L2=256K/L3=2M`, `--branch-sim=yes`). Zero edits to production `src/`; all binaries built as isolated fat-LTO overlays in `target/fused-huff-rle2-mtf-acquisition/`. No physical i9-10900K wall-time claim is made from VM timings.

## Research Question

In PR #3097 (`2026-12-12-1607-physical-issue.md`), live scanning on the i9-10900K consumes 151.37 ms of 155.65 ms elapsed wall (97.3% serial scanner utilisation), starving workers of 173 worker-ms and collapsing Sentinel Tour's 14.97 ms supplied saving to 1.27 ms. Across both `BzReader` and `pooled.rs`, every run-route block currently executes five separate passes over three full-block intermediate buffers:
1. `Huff::decode_run` (10-bit `K<=3` LUT -> `chunk: [u8; 1042]`)
2. `Patches::flush` widening `chunk` -> `syms: Vec<u16>` (49.96 MB on Wikidata x1; 199.84 MB on x4)
3. `runs::takes_runs` + `runs::front_avx2` Pass 1 (`u16` AVX2 -> heap `lit`/`one: Vec<u64>`)
4. `runs::front_avx2` Pass 2 (`tzcnt` + `syms[q]` + 2-level AVX2 MTF -> `runs: Vec<u16>`, 30.3 MB x1 / 121.2 MB x4)
5. `OpenCells` Pass 1 (`open::maximal` re-merging runs cut at `CAP = 127`)

Can direct zero-`syms` composition of Huffman decoding, RLE2 run accumulation, and AVX2 MTF into `Runs` and `OpenCells` — comparing L1d micro-chunked `u8`-bitmap fusion (`F1`), direct register-fused collective action LUT (`F2a`), pre-bitmapped literal-packed collective LUT (`F2b`), and end-to-end entropy-to-Open `FoldSink` fusion (`F3`) — substantially reduce paid entropy-to-runs CPU, instruction count, L2/L3 traffic, and RSS across serial, `BzReader`, and `pooled.rs` (both Stock Open and `Flat+Tour`), while preserving 100% byte-exact output and exact malformed-input parity?

## Exactness & Malformed-Input Contract

Every arm must satisfy:
1. **Byte-for-byte output parity** (identical SHA-256 and byte length) against shipped unmodified `S0` (`origin/master` `ece864ec2f2e`) and Python `bz2` on:
   - Pinned `wikidata.bz2` (431 blocks, 11,854,933 B compressed -> 209,700,196 B decoded, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and `wikidata_x4.bz2` (1,724 blocks, 838,800,784 B decoded)
   - Guard corpora: `text.bz2` (7 blocks), `runs.bz2` (long RLE2 runs), `random.bz2` (incompressible, `alpha = 258`, `sym == 256` present, Column route), `records.bz2` (structured binary, `alpha = 258`, 31,256 occurrences of `sym == 256`, Runs route)
   - Synthetic edge-case suite: opening runs crossing chunk boundaries, runs > 127 crossing chunk boundaries, `sym == 256` at chunk boundary index 0 and last index, single-symbol blocks, 1-byte blocks, multi-stream concatenated inputs, `alpha = 258` with frequent `sym == 256`.
2. **Malformed-input parity:** Exact `ErrorKind` match against `S0` across:
   - `Empty`, `NotBz2`, `BadBlockMagic`, `Randomised`, `BadOrigPtr`, `NoSymbols`, `BadGroups`, `BadSelectors`, `BadSelector`, `BadCodeLen`, `SelectorOverrun`, `Truncated` (including mid-header, mid-selector, mid-table, mid-payload, and compound `RunTooLong`+`Truncated` / `BlockTooLong`+`Truncated` where Huffman errors must take precedence), `RunTooLong` (>= 22 consecutive run digits including across chunk boundaries), `BlockTooLong`, `BlockCrc`, `StreamCrc`.
3. **Full paid accounting:** Every timed and Callgrind-measured arm pays from raw compressed `&[u8]` through header parsing, selector MTF, Huffman table construction, entropy/RLE2/MTF, BWT inversion, RLE1, CRC verification, and final output delivery (plus F4 block-magic discovery and chain reconciliation in `pooled.rs`).
4. **Safety:** New unsafe code (only AVX2/BMI1/BMI2/LZCNT/POPCNT MTF/bitmap SIMD mirroring `src/runs.rs`) enforces `#![deny(unsafe_op_in_unsafe_fn)]` with explicit safety invariants and zero `vzeroupper` regressions.

## Competing Arms

- **`S0` (Control):** Shipped `origin/master` (`read_item_with_scratch` -> `syms: Vec<u16>` -> `runs::front_avx2` -> `OpenCells` / `Column`).
- **`F1` (L1d Micro-Chunked `u8`-Bitmap Fusion):** Unchanged 4 KiB 10-bit `K<=3` Huffman LUT staging into L1d `chunk: [u8; 1042]` -> immediate L1d `u8` AVX2 bitmap extraction (`16 x u64` stack bitmaps, 2 loads/64 syms, zero EOB check) + persistent `(f0, f1, tail, open_run)` AVX2 MTF -> `Runs` (with seamless L1d chunk-to-`ll` fallback for high-entropy Column blocks; zero `syms: Vec<u16>`).
- **`F2a` (Direct Register-Fused Collective Action LUT):** 10-bit `u64` LUT encoding collective `(pure_run | 1_lit | 2_lits)` actions applied directly to `(f0, f1, open_run, run_shift)` inside the Huffman loop (zero `chunk`, zero bitmaps, zero `syms`). Tests ILP overlap vs action-kind branch misprediction.
- **`F2b` (Pre-Bitmapped Literal-Packed Collective LUT, `B=10` and `B=11`):** `u64` LUT packing up to `K<=6` (or `K<=8`) symbols (`<= 3` literals) per lookup with precomputed `lit_mask` and `one_mask` accumulated directly into `u128` bit registers and sequential literal bytes into L1d `lits[]` (`0u8` in-band sentinel for `sym == 256`, zero `Patches`), eliminating Pass 1 bitmap construction completely and cutting LUT lookups by 5-13%.
- **`F3` (End-to-End Entropy-to-Open Direct `FoldSink` Fusion):** Composes the winning fused entropy front directly into `OpenCells` Pass 1 (`open::FoldSink` / maximal runs without `CAP=127` cut or `runs: Vec<u16>` materialisation), with automatic fallback to `Runs`/`Column` on non-Open blocks.
- **`F4` (Whole-Decoder Parallel Composition):** Evaluates winning fused front(s) inside:
  - `seq`: full single-thread decode across all 5 corpora (Stock Open and `Flat+Tour`).
  - `bz_w1` / `bz_w2`: `BzReader` Stock (`syms: Vec<u16>` handover) vs Fused-Scanner `BzReader` (`Runs` handover, zero worker `front_avx2`), measuring scanner CPU, worker CPU, total CPU, handover traffic, and RSS.
  - `pool_w1` / `pool_w2`: `pooled.rs` Stock vs Fused-Worker `pooled.rs` (zero `syms: Vec<u16>` per worker; both Stock Open and `Flat+Tour`, `window = 2*W` vs `4*W`), charging discovery, validation, reconciliation, CPU, wall, and peak RSS.

## Decision Rules (Frozen Before Measurement)

1. **Stage-level entropy-to-runs (`scan + front`):**
   - **PASS / PROMISING:** >= 10% reduction in paid `scan + front` CPU time AND >= 10% reduction in Callgrind `Ir` (or `DLmr`/`DLmw` L3 traffic) on `wikidata.bz2` with <= 1.02x regression on any guard corpus (`text`, `runs`, `random`, `records`) and 100% exactness/error parity.
   - **STOP (for an individual arm):** Arm is >= 1.00x `S0` on `wikidata.bz2` paid `scan + front` CPU and Callgrind `Ir` after at most one justified diagnostic refinement.
2. **Whole-decoder composition (`seq`, `BzReader`, `pooled.rs`):**
   - Quantify exact end-to-end CPU, wall, Callgrind `Ir`/`D1mr`/`DLmr`/`Bcm`, handover bytes, and peak RSS deltas across all routes; explicitly identify whether `F1`/`F2b`/`F3` improves the serial scanner ceiling (`BzReader`) or strictly wins when entropy executes in parallel workers (`pooled.rs` / parallel-discovery workers).
3. **Finite Budget:** <= 75 minutes wall time total for implementation, verification, paired benchmarking (n >= 7 alternating rounds per cell on `wikidata.bz2`, n >= 5 on `wikidata_x4.bz2`, plus deterministic Callgrind on `wikidata.bz2` and `text.bz2`), analysis, and clean PR/handoff.

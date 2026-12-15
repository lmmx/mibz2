claim: decoder-composition--pair32-collective-mtf-front
by: antigravity
outcome: done
evidence: 7e4a4e5f5, c7a2b1f99, 77bca54d5, 4990fce96, 3b1dfa7d8, be4ec3f2b; research/composition-probes/pair32-collective-mtf-front/{PROTOCOL.md,README.md,findings.tsv,pair32.rs,driver.rs,build.py}

**What was asked:** Test branchless 32B/64B `PAIR32` collective MTF front (Axis A) and zero-`SymBuf` L1d-resident `Huff -> Runs` fusion (Axis B) on post-#3399 compact `u8` handover to break the entropy-to-runs bottleneck.
**What I found:** **SCOPED STOP** on both mechanisms (100% Rule 0 exactness across 961/961 pairs, 5 corpora, `wikidata_x4` 838.8 MB, 13/13 malformed parity; zero workstation spend).
- **Axis A (`PAIR32` across 4 refinements `v1..v4`):** Under JCC-clean `driver_jcc32`, zero-spill single-test leaf `P32v4_64b_u8s` (64 KiB) regresses **`1.0706×`** `[1.0660, 1.0859]` (0/9, `65.15 vs 60.57 ms`) on `wikidata.bz2` and **`1.1031×`** (0/9) on `text.bz2`; `P32v4_32b_u8s` (32 KiB) regresses **`1.0905×`** (0/9). Callgrind proves the exact 3-term law: even at 0 stack spills (`Dw 48.51M vs 48.09M`) and `-19.7%..-37.9%` `Dr`, scalar pair bookkeeping exceeds vector savings (`+4.9%..+18.6% Ir`), `32–64 KiB` tables inflate front `D1mr` `1.78×..3.65×` (`895.7k -> 1.59M/3.27M`), and pair/parity branches add `+11.7%..+19.8% Bcm`.
- **Axis B (`F2_S0` zero-`SymBuf` AVX2 `1 KiB` fusion):** Cuts `wikidata.bz2` Callgrind `D1mr` `-36.2%` (front-only `-92.5%`), `D1mw` `-43.7%`, and `DLmw` `-44.4%`, yet regresses `stage` CPU **`1.0792×`** `[1.0652, 1.0864]` (0/9, `137.37 vs 126.86 ms`) and `seq` CPU **`1.0306×`** (1/5, `770.37 vs 734.55 ms`) because post-#3399 `u8` `SymBuf` (~55 KiB/blk) already fits in 256 KiB L2, so cache savings cannot offset chunk-boundary + aliasing overhead (`+15.8% Ir`, `+23.4% Dr`, `+8.4% Bcm`).
- **JCC-32B catch:** Under `default` builds, `S0_stock` shifted onto a 32B JCC boundary (`60.57 -> 79.60 ms`, `+31.4%`), fabricating a spurious `0.9366×` (9/9) win for `P32v4_32b_u8s` that reversed to `1.0905×` (0/9) under `jcc32`.
**What changed:** Added standalone verified probe crate and evidence under `research/composition-probes/pair32-collective-mtf-front/`; zero edits to root `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`.
**What's next:** Together with `#3195`, the entire `PAIR16`/`TRIPLE8`/`PAIR32` MTF-table family and post-#3399 `1 KiB` chunked `Huff -> front` draining via `&mut self` are closed. Future entropy-to-runs gains should target acquisition-time RLE2/symbol collapse inside the Huffman LUT or parallel multi-lane Huffman decoding (`#3196`), always gated on `jcc32`.
**Caveats:** Timings are 2-vCPU Xeon VM diagnostics paired with deterministic Callgrind (`D1=32 KiB`, `LL=2 MiB`), not i9-10900K measurements; however the Callgrind `Ir`, `D1mr`, and `Bcm` regressions are architectural and bound Comet Lake (32 KiB L1d) identically.
**Sensed:** Valgrind Memcheck caught an unaligned `_mm256_load_si256` `#GP` on `FusedPair32State::tail`, fixed via `#[repr(C, align(64))]` (`77bca54d5`).
**Incidents:** none
**Utility:** 2 | Closes two tempting post-#3399 entropy-front directions (`PAIR32` and `1 KiB` chunked `Huff -> front`) with exact Callgrind proofs and documents a +31% JCC-32B false-positive hazard.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** Using scientific controls (`S1_step32_cold`), `objdump`, Callgrind, and `jcc32` together to isolate every single cycle and catch a deceptive +31% JCC false positive. **Friction:** none.

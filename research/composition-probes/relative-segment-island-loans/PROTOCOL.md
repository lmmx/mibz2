# Protocol: Relative-Destination Multi-Anchor Segment Loans (`decoder-composition--relative-segment-island-loans`)

Frozen before any timed measurement on pin `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`.

## Research question

PR #3053 / #3090 (`island-loans-i9`) demonstrated a low-traffic physical evaluation destination (44.18 ms preregistered P, 28.89 ms / 0.4515 GB DRAM exploratory C on i9-10900K for 838.8 MB Wikidata ×4) by avoiding the dense pre-RLE1 buffer and dense `unrle` pass, but its supplied 301 MB intermediate island programme required 2.88 s of dense acquisition for ×1.

Can we bypass the 301 MB intermediate island programme altogether by **constructively separating spelling, output extent, CRC-32, and final placement** directly inside paid multi-anchor BWT inversion (`OpenCells` 4-lane forward anchors + hybrid `Segmented`/`Column` for non-Open blocks)?

Specifically:
1. **Universal 5-State RLE1 Coalescence Lemma:** Every independent anchor segment `s > 0` with unknown incoming RLE1 state `(prev_in, run_in) in {0..255} x {0..4}` admits a finite clean-boundary prefix `P_s` (typically 2 raw bytes) after which all 5 equivalence classes of incoming states coalesce to stateless `(0, 0)` entry for `raw[t_s..]`. Thus 99.99%+ of each segment can be RLE1-expanded and CRC-32'd **in-walk while hot in L1d (4 KiB slabs)** without replaying any bytes after global order or prior extents are learned.
2. **In-Walk L1d-Hot Zero-Count Fast-Path + Streaming PCLMULQDQ CRC-32 + GF(2) `crc32_combine`:** During `Walk::run<4>` (preserving 4-lane MLP and 4 KiB L1d slabs unchanged), each flushed 4 KiB slab is checked in L1d for any `aaaa` quartet:
   - If zero quartets (~80%+ of slabs): hold back only the trailing 1..3 equal bytes, update segment CRC directly on the L1d-hot slab, and write the final post-RLE1 bytes ONCE into the segment's relative buffer (zero expansion copy, zero slab permute, zero backward tail shift, zero separate pre-RLE1 buffer, zero post-expansion CRC pass).
   - If >=1 quartet: expand the L1d-hot slab via sparse RLE1 into a tiny L1d-hot buffer, update segment CRC, and write the post-RLE1 bytes ONCE.
   - At block completion, propagate the true RLE1 state across the `<= 16` tiny prefixes `P_s`, settle exact block output length `N_out`, and verify the exact block CRC-32 via algebraic GF(2) `crc32_combine` in O(K log N) (~2 us) **before** any gather or consumer read.
3. **Constructive Separation of Placement (`S1A` vs `S1B` vs `S2`):** Compare zero-copy ordered slice-loan delivery (`S1A` flat chunk-list, `S1B` 16 front-padded contiguous relative segment buffers) against exact-extent single-pass contiguous gather (`S2`), shipped `Open+lanes+unrle+crc` (`B0`), an ablation without the zero-count fast-path (`S1B_NOFAST`), and the `island-loans-i9` reference (`I9_C`, separating acquisition vs evaluation).

## Exactness contract (mandatory gate; zero tolerance)

1. `#![forbid(unsafe_code)]` for all new modules (`coalesce.rs`, `crc_combine.rs`, `rel_lanes.rs`, `driver.rs`); SIMD calls only via existing `mibz2::rle` and `mibz2::crc` (or safe portable/existing AVX2 quartet check; if any new SIMD unsafe is ever added, B5 applies — we aim for zero new unsafe by checking safe autovectorized u64/SWAR or existing crate kernels first).
2. Exhaustive unit & adversarial tests (`test_exact.rs`):
   - 5-state coalescence exactness against scalar `mibz2::rle::unrle_scalar` across all 5 incoming equivalence classes and all binary/ternary strings up to length 8, plus targeted adversarial seams (`aaaa`, `aaaaa`, `aaaabbbb`, `count=0`, `count=255`, `RunUnfinished` at seam and at block EOF, non-coalescing all-`a` segments, empty/1-byte segments).
   - Algebraic GF(2) `crc32_combine` exactness against `mibz2::crc::crc32` across 10,000 random multi-segment splits (lengths 0..100,000).
   - Full `rel_lanes` differential verification against `plain` BWT + `rle::unrle` + `crc32` on periodic multi-cycle blocks, short blocks, and malformed `RunUnfinished` blocks.
3. Full pinned Wikidata corpus (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 decoded bytes; and ×4 = 1,724 blocks, 838,800,784 decoded bytes):
   - Byte-for-byte SHA-256 match against `bz2.decompress` (`e965d4...` / exact byte comparison for every block).
   - Exact per-block CRC-32 and per-stream combined CRC-32 match.
   - Exact wrapping little-endian u64 fold match (`2207528678264994632` on ×4, matching `island-loans-i9/main.rs`).

## Measured arms & complete acquisition-to-delivery cost ledger

All arms decode from the same pre-scanned `Symbols` (plus we separately record `scan` wall time so the full end-to-end compressed-bytes-to-folded-output ledger is complete) through MTF/Runs, inversion/construction, RLE1, CRC-32, combined CRC, and ordered reader `fold`:

- `B0`: Shipped `mibz2` (`OpenCells` with `lanes` permute+shift + `Segmented`/`Column` -> `rle::unrle` -> `crc32` -> ordered `Loan` fold).
- `S1A`: Joint Relative-Destination `ChunkList` Slice-Loan (4-lane walk + 5-state coalescence + L1d-hot zero-count/sparse RLE1 + L1d-hot CRC + `crc32_combine` -> ordered chunk-slice carry-fold; hybrid `Segmented`/`Column` for non-Open blocks).
- `S1B`: Joint Relative-Destination `PerSegContig` 16-Piece Loan (16 reusable front-padded relative segment buffers; prefix spliced in-place when `<= 16` B -> <=16 contiguous ~56 KiB slices -> ordered carry-fold).
- `S2`: Joint Relative-Destination `PerSegContig` + Exact-Extent Single-Pass Contiguous Gather (same as `S1B`, then single linear scatter into exact-sized contiguous `Vec<u8>` -> contiguous fold).
- `S1B_NOFAST`: Ablation of `S1B` without the L1d-hot zero-count fast-path (always runs `rle::unrle` on each 4 KiB slab into L1d scratch).
- `I9_C`: `island-loans-i9` reference arm `C` on the exact same machine and corpus, reporting BOTH full paid acquisition (`Lap` + `Tape` + `Cursor::classify` + `Cursor::attach`) AND supplied evaluator-only time.

## Pairing, budget, and decision rules

- Platform: local 2-vCPU Xeon VM (`Intel Xeon @ 2.30GHz`, AVX2, BMI2, PCLMULQDQ). No i9-10900K timing claims inferred from VM wall times.
- Paired rounds: 1 warm round + 7 shuffled paired rounds across all arms on Wikidata ×1 (431 blocks, 209.7 MB; 1 worker and 2 workers), plus isolated 233-Open-block sub-stage dissection and 1 full ×4 parity/ledger check (1,724 blocks, 838.8 MB).
- Record for every arm: median & IQR wall ms, sub-stage breakdown (MTF/Runs, Open construction, walk+in-walk RLE1/CRC, seam+combine, gather, dense unrle, dense CRC, reader fold), exact logical memory traffic (bytes written & read across every stage), peak worker scratch/loan working set, slab zero-count hit rate, and coalescence prefix length distribution.
- **Decision rule (exploratory VM screen):**
  - **PASS (constructive opportunity):** Exact parity on all tests and all 431×4 blocks, AND `S1B` (or `S1A`) achieves a paired median reduction of >= 15% on post-construction time (walk + RLE1 + CRC + delivery) AND >= 5% on full MTF-to-delivery paid time vs `B0` on the 233 Open blocks (and net reduction on full 431-block Wikidata), with quantified memory-traffic reduction >= 2.0× on post-walk passes.
  - **PARTIAL / NEGATIVE:** Record exact measured ledger and identify which obligations disappeared vs which remained (e.g., if `S1B` saves post-walk traffic cleanly while MTF+Open construction dominates total paid time, quantify the exact remaining fraction and whether `S2` gather erases `S1B`'s advantage).
- Finite compute budget: <= 15 minutes total compile + test + benchmark runtime; no workstation queue dispatch in this investigation.

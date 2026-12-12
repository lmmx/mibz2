# Protocol: Collective Verification of Fragmented Decompression

Claim: `decoder-composition--striped-monoid-vpshufb-spliced-crc`
Mechanisms:
- `closed-96bit-striped-horner-monoid`
- `avx2-32way-vpshufb-register-crc`
- `register-spliced-zero-copy-4lane-crc`
- `fold-aligned-selector-and-cut-codesign`

## Research Question

PR #3103 (`research/composition-probes/deferred-placement/GEOMETRY.md`) showed that verifying
actual Priority-N decoder fragments on pinned Wikidata (431 blocks, 209,700,196 expanded bytes,
3,992,660 pieces, mean 52.5 B, 95.4% shorter than 128 B) through per-piece `mibz2::crc::update_with`
explodes CRC table lookups from 28,004 (whole-block) to 191,735,268 (and >= 145,190,052 even under
hindsight subset deferral retaining 50% early mass). Meanwhile, dead-end #120
(`code-keyed-rle1-crc-census`) showed that naive serial per-piece `crc_combine` (serial `clmul` +
Barrett reduction per piece) loses badly (3.78x slower than whole-block PCLMULQDQ).

Can four fundamentally distinct, non-overlapping verification mechanisms eliminate this
fragmentation cliff on actual decoder-derived pieces while charging all acquisition, metadata,
sorting, and memory traffic and preserving exact CRC-32/BZIP2 and `Fold` semantics?

1. **`closed-96bit-striped-horner-monoid` (M1)**:
   - Exploits the exact algebraic closure of polynomials of degree `< 96` in `F_2[x] / (P(x))`:
     `H'(x) = H_hi * (x^(8L+64) mod P) ^ H_lo * (x^(8L) mod P) ^ A(x)` preserves `deg(H') < 96`
     with **zero** per-piece Barrett reductions (2 `pclmulqdq` + 2 `pxor` per piece).
   - Breaks dead-end #120's serial carry chain by splitting logical order into `W = 8` independent
     stripes folded in lockstep (only 7 stripe joins + 1 Barrett reduction per block).
   - Uses a 4 KiB read-only L1-hot step table (`STEP_LO[0..256]` + `STEP_HI[0..256]`), requiring
     **zero** `suffix_dist` scatter array (saving ~32 MB vs absolute-suffix methods) and **zero**
     bucket read-modify-write traffic (saving ~128 MB vs bucketed deferred reduction).
   - Tested in three modes:
     - **M1a (Physical-order 2-stage)**: sequential zero-table PCLMULQDQ digest extraction over
       physical storage (`Storage::Row`, `Storage::Stable`, `Storage::Natural`), followed by
       logical-order 8-way striped degree-<96 Horner composition (all digest storage & indexing charged).
     - **M1b (Natural-order 1-stage fused)**: 8 stripes evaluate directly over pieces with no
       intermediate digest array.
     - **M1c (Pre-placement dual-order on #3102)**: compute physical digest array once per block,
       then verify both Original and Alternate logical orders without re-reading output bytes.

2. **`avx2-32way-vpshufb-register-crc` (M2)**:
   - Exploits `F_2`-linearity of the byte CRC map `F_2^8 -> F_2^32` decomposed into two 4-bit
     nibble maps pinned permanently in 8 YMM registers (`ymm8..ymm15`): **zero** memory table
     lookups and **zero** `pclmulqdq` for short fragments, exact down to 1-byte pieces.
   - Uses a fully charged `O(K)` per-block counting sort over piece lengths (`0..128`, 512 B L1d
     histogram) to form uniform-length 32-piece SIMD batches (eliminating length divergence),
     followed by in-register byte transposition, 32-way `vpshufb` evaluation, and M1 composition.
   - Includes a controlled piece-length crossover sweep (`L in {1..127}`) comparing pure-AVX2
     32-way `vpshufb` vs zero-table unreduced PCLMULQDQ vs `mibz2::crc::update` slicing-by-16.

3. **`register-spliced-zero-copy-4lane-crc` (M3)**:
   - Keeps the 4 x 128-bit PCLMULQDQ folding lanes `(x0, x1, x2, x3)` continuously alive across
     all 3,992,660 piece cuts without resetting lanes, without copying bytes into a staging ring,
     and without per-piece algebraic shifts.
   - Bridges misaligned cuts purely in a 16-byte carry register + rotating lane index `0..3`,
     emitting 0 table lookups and 1 Barrett reduction per block.
   - **M3-Fused**: fuses exact `#3102` `Fold` (`u64` 8-byte little-endian word sum with block-only
     tail reset) directly into the same 16-byte register splice (zero extra byte loads, zero
     separate 0..7 byte seam copy), compared head-to-head against separate `update_with` + `Fold`.

4. **`fold-aligned-selector-and-cut-codesign` (M4)**:
   - Reproduces Persistent III's untrimmed weighted-vertex relocation (`D = Psi^4 union I(aaaa)`
     disjoint chains, `2026-12-12-1652-inverse-relocation.md`), verifying 0 trimmed bytes and 0
     dropped pieces (recovering all 344 count-at-piece-start pieces and all 1,863 bytes lost in
     #3103), and measures exact pre-expansion CRC verification via algebraic run-polynomial
     injection `letter * R[count] mod P` at sparse count vertices.
   - Answers #3103 Question III on all 431 Wikidata blocks by evaluating header-only selector
     policies at the exact same 50% selector budget (Priority-N vs Contiguous-Half vs
     Best-Contiguous-Window vs Chunked-Window-16/64/256 vs 64B-Cut-Snapping), reporting both
     structural counts (early mass, piece count, `<128B` share, #3103 table lookups, hindsight DP
     lower bound) and actual measured verification wall time under B1, M1, M2, and M3.

## Pinned Inputs and Workloads

- **Corpus**: `corpora/wikidata.bz2`, SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks, 12 streams,
  209,700,196 expanded bytes).
- **Workload W1 (#3103 Priority-N)**: exact reproduction of `research/composition-probes/deferred-placement/priority.rs`
  (250,613/501,448 selectors, 185,062,748 internal links, 2,162,394 retained early pieces,
  3,992,660 total pieces including late gaps) under all three physical storage orders
  (`Storage::Natural`, `Storage::Stable`, `Storage::Row`).
- **Workload W2 (#3102 Deferred Placement)**: exact reproduction of `research/composition-probes/deferred-placement/layout.rs`
  and `selections.tsv` (233 changed blocks, 12,068 pieces in Row order, 198 trivial blocks),
  verified under **both** Original and Alternate logical orders (exact block CRCs + exact `Fold`).
- **Workload W3 (Persistent III Weighted Vertices)**: exact reproduction of `D = Psi^4 union I(aaaa)`
  accepted count vertices on Priority-N spans >= 32 raw bytes with zero boundary trimming (all
  2,162,434 spans retained, count-at-piece-start vertices intact).

## Baselines (All Run in Same Binary, Same Memory, Same Rounds)

- **B0 (`whole-block-clmul`)**: shipped `mibz2::crc::crc32` once per contiguous logical block
  (28,004 table lookups; theoretical bulk-CRC floor).
- **B1 (`per-piece-update-with`)**: shipped `mibz2::crc::update_with` per piece in logical order
  (191,735,268 table lookups on W1; exact #3103 baseline).
- **B2 (`serial-combine-clmul-barrett`)**: zero-table piece digest + serial left-to-right
  `s = mul_mod_P(s, x^(8*len)) ^ crc_i` with Barrett reduction per piece (dead-end #120 pattern).
- **B3 (`per-piece-update-with-plus-fold`)**: shipped `update_with` + `fold::Fold` per piece in
  logical order (#3102 baseline for fused verification+consumption).

## Correctness Contract (Hard Gate)

Every mechanism MUST pass:
1. Exhaustive unit tests against `mibz2::crc::update_bytewise` across lengths `0..=512`, all
   misalignments `0..16`, arbitrary multi-piece random partitions (including 0-byte and 1-byte
   pieces), and `fold::Fold` reference oracle.
2. Exact 431/431 block CRC-32/BZIP2 match and 12/12 stream combined-CRC match on W1 (all three
   storage layouts), W2 (both Original and Alternate orders, plus exact `Fold` match
   `folds[0] * 4 == 2207528678264994632` and all 233 distinct alternate folds), and W3 (431/431
   untrimmed weighted-vertex blocks).
3. Zero out-of-bounds memory reads in any SIMD kernel (strict slice-bounds invariants).

## Cost Accounting and Decision Rules (Frozen Before Measurement)

- **Hardware**: local 2-vCPU Intel Xeon @ 2.30 GHz VM (`pclmulqdq`, `sse4_1`, `ssse3`, `avx2`,
  no `vpclmulqdq`). Measurements are VM wall-time / CPU-time screens (not i9 workstation claims).
- **Charging rule**: Every arm is timed over the full 431-block pre-rendered corpus in memory
  across 7 interleaved rounds (after 1 warmup round), reporting median and IQR. All per-block
  setup work required by an arm (e.g. M1a physical-to-logical digest array allocation/writes,
  M2 length counting-sort + transposition, M3 pointer chasing in `Storage::Row`, M4 count-vertex
  run-poly evaluation) is strictly inside the timed region. Only the static read-only lookup
  tables (4 KiB for M1, 256 B for M2, 1 KiB for M4) are const/precomputed once per process.
- **Decision rules**:
  - **PASS (fragmentation cliff eliminated)** for an arm on W1 (`Storage::Row`, the hardest
    scattered layout): achieves `<= 0.35x` of B1 (`per-piece-update-with`) AND `<= 2.5x` of B0
    (`whole-block-clmul`), with 100% exact 431/431 CRC match.
  - **PASS (dual-order deferred verification)** on W2: M1c verifies both Original + Alternate
    orders faster than 1.25x a single B0 whole-block scan, with second-order marginal verification
    `< 0.02x` of B0.
  - **PASS (fused consumption+verification)** on W1/W2: M3-Fused beats separate B3
    (`update_with` + `Fold`) cleanly across all rounds on both W1 and W2.
  - **STOP / SCOPED FINDING** for any arm failing its bar: record exact measured slowdown/overhead
    breakdown and identify the hardware bottleneck (port contention, counting-sort overhead,
    cache misses on `Storage::Row`, or selector-policy mass-vs-fragmentation trade-off).
- **Budget**: local VM compilation and timed runs only; zero workstation queue submissions,
  zero changes to `src/` or production decoder behaviour.

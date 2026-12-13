# Prospective Protocol: Symbolic Grammar, Vertical Unreduced CLMUL, and Phase-Monoid Collective Verification

**Investigation:** `decoder-composition--symbolic-vertical-collective-crc`
**Mechanisms:**
- `memoized-pool-rle1-grammar-crc`
- `vertical-unreduced-clmul-collective`
- `phase-monoid-fused-crc-fold`

**Frozen before any timing measurement on real corpora.**

## 1. Question and Exact Contract

When a bzip2 decoder produces independently executable output pieces (out of order, stored by row, or split by partial selector disclosure), calling the shipped per-slice CRC (`mibz2::crc::update_with`) per piece destroys 4-lane PCLMULQDQ folding: on #3103's Priority-N partition of Wikidata (3,992,660 pieces, 95.4% shorter than 128 bytes), table lookups explode from 28,004 (whole blocks) to **191,735,268** (a 6,847× blowup). Under Persistent III's unweighted full-lap Priority-N partition (24,643,809 pieces, mean 8.51 bytes/piece), fragmentation is even more severe, and naive 32×32 GF(2) matrix composition (`Shifter`) incurs a long serial bit-loop per piece. Under #3102's two-order deferred-placement loan (12,068 pieces across 233 changed blocks), 163,436,346 relocated bytes shift modulo 8, breaking naive per-piece `Fold` and forcing ordered seam-carry traversal.

This investigation tests three **fundamentally different verification mechanisms** (not merely micro-tuning short-piece scalar CRC):

1. **`vertical-unreduced-clmul-collective` (4-Piece Vertical Unreduced 128-bit PCLMULQDQ + 2-Tier Unreduced Factorized Power Accumulation):**
   - Evaluates 4 independent short/medium pieces concurrently in lockstep using hardware `pclmulqdq` + branchless `pshufb` length-masking (zero 128-byte floor, zero CRC table lookups).
   - Leaves each piece as an unreduced 128-bit polynomial $Q_i(x)$ (degree $< 128$) and weights its two 64-bit halves directly by an unreduced 2-tier factorized power $W(D_i) = \text{clmul}(\text{POW\_LO}[D_i \bmod 256], \text{POW\_HI}[D_i / 256])$ (degree $\le 62$, so $63 + 62 = 125 < 128$ fits in a single `__m128i` with **zero overflow and zero per-piece Barrett reductions**).
   - Accumulates XOR products into 4 independent `__m128i` accumulators and performs **exactly one 128→32 Barrett reduction per block** (431 total vs 3.99M / 24.6M pieces).
   - Because polynomial XOR accumulation is commutative and associative, executes in **strict physical storage order `0..N`** (eliminating random memory scatter across 500 KB block buffers) as well as logical order.
2. **`memoized-pool-rle1-grammar-crc` (Pre-Expansion Symbolic Grammar CRC + Closed-Form O(1) RLE1 Run Action):**
   - Evaluates exact CRC-32/BZIP2 directly over the decoder's intermediate island program (`Tape` reused dictionary `pool` + `ops` + `Cursor` count edits, and Persistent III's weighted count vertices) **before** or **fused with** output materialisation.
   - Computes each unique reused dictionary excursion's `(crc_0, len)` once (compressing hashed bytes from 209.7 MB toward the 39.1 MB pool) and evaluates every RLE1 count edit $a^c$ ($c \in 0..256$) in O(1) via the exact closed-form run polynomial $R_c(x) = \sum_{k=0}^{c-1} x^{8k+32} \bmod P(x)$ (1 KiB constant table) without expanding $c$ bytes.
3. **`phase-monoid-fused-crc-fold` (Exact 8-Lane $\mathbb{Z}/2^{64}\mathbb{Z}$ Phase-Rotated `Fold` Monoid Fused with Pre-Placement CRC):**
   - Exploits exact distributivity of `u64` wrapping addition over byte-lane shifts: for any slice $S$ placed at logical offset $\text{pos} \equiv p \pmod 8$ inside $[0, N \mathbin{\&} \neg 7)$, its exact contribution to `Fold` depends only on its pre-placement 8-lane byte-residue sum $\Phi(S)_r = \sum_{j \equiv r \pmod 8} S[j]$ via $\sum_{r=0}^7 (\Phi(S)_r \ll (8((r+p) \bmod 8))) \pmod{2^{64}}$, with at most the final $N \bmod 8 \le 7$ bytes of the block handled unshifted.
   - Composes $\Phi$ across reused `Tape` pool excursions and RLE1 runs in O(1), enabling zero-re-read, zero-seam-carry verification + consumption of **both** Order 0 and Order 1 in #3102 from a single storage-order pass.

## 2. Exactness & Safety Invariants (Mandatory Pass Gate)

Every arm must satisfy all of the following before any timing comparison is accepted:
- **Exhaustive algebraic unit tests:**
  - All $256 \times 256 = 65,536$ RLE1 run pairs $(a, c)$ match `mibz2::crc::update_bytewise` exactly.
  - Zero-table `clmul` piece digest matches `update_bytewise` across all lengths $0..512$, arbitrary alignments, all-0 / all-0xFF / pseudorandom bytes, and non-zero initial states.
  - 2-tier unreduced factorized power accumulation matches `crc32` across arbitrary random partitions (1..500 pieces, lengths 0..200,000, including $D > 2\text{ MiB}$ fallback) in both logical and arbitrary physical permutations.
  - 8-lane `Fold` monoid matches `check.rs::reference` across all lengths $0..128$, all seam positions, all 8 phases, and block tails $N \bmod 8 \in 0..8$.
  - Malformed / corruption fidelity: flipping any single bit in any piece (first, middle, last, tiny 1-byte piece, RLE1 count byte, or swapped piece order) causes exact CRC mismatch in every arm.
- **Full-corpus exactness on pinned `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 12 streams, 209,700,196 expanded bytes):**
  - Exact block CRC match on all 431/431 blocks and all 12/12 stream combined CRCs.
  - Exact reproduction of #3103 `GEOMETRY.md` census (`431, 501448, 250613, 185062748, 125153425, 2162434`; 3,992,660 pieces; 191,735,268 lookups).
  - Exact reproduction of #3102 `check.rs` dual-order check (12,068 pieces in 233 changed blocks; 163,436,346 phase-shifted bytes; both Order 0 and Order 1 CRCs and exact `Fold` sums including `folds[0].wrapping_mul(4) == 2207528678264994632`).
  - Exact reproduction of Persistent III's full-lap weighted relocation partition (`24,643,809` pieces, `11,985` accepted count vertices, `344` counts at piece start) verified byte-for-byte and CRC-exact.
- **B5 memory safety:** All `unsafe` intrinsics isolated behind `#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]` (and `avx2` where used), guarded by runtime feature detection (`is_x86_feature_detected!`), with safe scalar fallbacks and explicit `// SAFETY:` proofs for every red-zone load (all buffers carry a verified $\ge 32$-byte trailing red zone).

## 3. Workloads and Paid Accounting Contract

All arms operate on identical decoder-derived pieces from `corpora/wikidata.bz2` (single-copy, 431 blocks, 209,700,196 expanded bytes), measured warm in-RAM on the 2-vCPU Haswell Xeon devbox (pinned single-threaded execution, interleaved rounds, median + IQR across $R = 7$ rounds after 1 warmup round). **Standing note:** devbox VM timings are a screen, not an i9-10900K target claim; hardware-independent algorithmic counts (table lookups, `pclmulqdq` ops, Barrett reductions, hashed bytes, memory traffic, and auxiliary memory bytes) are reported alongside wall times.

Every arm charges **100% of its own acquisition and auxiliary traffic**:
- `suffix_dist[]` reverse-order prefix scan from `(order, lengths)` is charged inside every physical-order / pre-digest arm that uses it.
- Pool excursion CRC/Fold memoization table construction and memory footprint are charged inside `grammar-pool-rle1-crc` and `phase-monoid-crc-fold`.
- Gather buffer writes and reads are charged inside `gather-then-whole-crc`.

### Workloads
- **W1 (#3103 Priority-N Half-Selector Partition):** 3,992,660 pieces stored in `Storage::Row`, mean 52.52 B/piece, 95.4% $< 128$ B.
- **W2 (#3102 Deferred-Placement Two-Order Loan + Island `Tape`/`Cursor`):** 431 blocks (233 changed, 12,068 pieces, mean 17.4 KB/piece, 163.4M phase-shifted bytes), stored once in `Storage::Row`, verified + folded in **both** Order 0 and Order 1.
- **W3 (Persistent III Full-Lap Weighted Relocation):** 24,643,809 pieces (all non-primary Priority-N selected links, mean 8.51 B/piece, 11,985 weighted count vertices), stored in descending-root physical order, verified in logical cycle order.

### Arms
- `C0: whole-block-shipped` — contiguous whole-block `crc::crc32` (+ contiguous `Fold` on W2). Lower-bound reference.
- `C1: per-piece-shipped` — `crc::update_with` per piece in logical order (+ `Fold::feed` on W2). #3103 / #3102 baseline.
- `C2: gather-then-whole` — copy pieces in logical order into a contiguous block buffer, then run whole-block `crc::crc32` (+ `Fold` on W2).
- `C3: weighted-shifter` — pre-compute piece CRCs + Persistent III's 32×32 GF(2) matrix `Shifter` sequential combine (W1 & W3).
- `A1a: vertical-clmul-logical` — 4-piece-vertical unreduced 128-bit PCLMULQDQ + 2-tier unreduced factorized power, traversing logical order (0 lookups, 1 Barrett/block).
- `A1b: vertical-clmul-physical` — same 4-piece-vertical unreduced 128-bit PCLMULQDQ, streaming strictly sequentially in physical storage order `0..N` (charges `suffix_dist` acquisition!).
- `A1c: pre-digest-collective` — physical-order zero-table piece digesting `(c_i, L_i)` (once) + zero-output-read unreduced collective suffix-power composition (charges digest + `suffix_dist` + compose; on W2 verifies BOTH Order 0 and Order 1 from one digest pass!).
- `A2a: grammar-pool-pre-expand` — pre-expansion symbolic CRC over `Tape` reused dictionary `pool` + `ops` + O(1) `RUN_POLY[256]` count edits (verifies CRC BEFORE materialising `out`!; charges pool memoization + op evaluation + RLE1 edits).
- `A2b: grammar-fused-render` — renders `out` from `Tape`+`Cursor` while fusing memoized pool excursion CRCs + O(1) `RUN_POLY` count edits (charges render + symbolic CRC together vs separate render + per-piece CRC and render + whole-block CRC).
- `A3: phase-monoid-crc-fold` — pre-placement 8-lane $\mathbb{Z}/2^{64}\mathbb{Z}$ `Fold` monoid fused with zero-table CRC (both direct physical-order SIMD and grammar-level memoized over `Tape` `pool`), verifying AND folding BOTH Order 0 and Order 1 on W2 with zero second-order output reads.

## 4. Frozen Decision Rules (Prospective)

- **D1 (W1 — Eliminating #3103's 191.7M lookup cliff):** `A1b` (`vertical-clmul-physical`) or `A1a` (`vertical-clmul-logical`) **PASSES** if it achieves 0 CRC table lookups, 431 Barrett reductions, $\ge 2.0\times$ wall speedup over `C1` (`per-piece-shipped`) with all acquisition charged, and $\le 2.5\times$ of `C0` (`whole-block-shipped`). We also measure whether physical-order streaming (`A1b`) beats logical-order traversal (`A1a`) and `C2` (`gather-then-whole`).
- **D2 (W2 — Pre-expansion Grammar Verification & Dual-Order Phase-Monoid Consumption):**
  - `A2a` (`grammar-pool-pre-expand`) **PASSES** if it verifies exact CRC on all 431 blocks *without materialising expanded bytes*, hashes $\le 25\%$ of expanded bytes into the pool memo, and achieves $\ge 1.2\times$ net speedup over `C1` (full memoization charged) — or cleanly quantifies the exact op-dispatch vs byte-hashing breakeven if `Tape` ops dominate!
  - `A3` (`phase-monoid-crc-fold`) **PASSES** if dual-order (Order 0 + Order 1) exact CRC + `Fold` beats two-pass `C1` + `Fold::feed` with zero Order-1 output byte reads.
- **D3 (W3 — Extreme Fragmentation Limit, 24.6M pieces at 8.51 B/piece):** `A1b` (`vertical-clmul-physical`) **PASSES** if it beats both `C1` and `C3` (`weighted-shifter`) by $\ge 3.0\times$ with all suffix-distance acquisition charged; we explicitly measure the per-piece descriptor/power floor at 8.51 B/piece to locate the physical fragmentation limit.

## 5. Finite Effort & Compute Budget

- Single bounded session (2-hour hold, single-machine local devbox CPU only; zero workstation queue submissions or paid i9 budget consumed).
- All source, tests, raw measurements, `findings.tsv`, `README.md`, and delta committed and integrated cleanly on `origin/master` (or handed off cleanly if blocked).

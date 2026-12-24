# R2 settle-algebra: CRC/RLE1 by word-level combination instead of per byte

Status: SKELETON (started 2026-12-24). Will be rewritten as work progresses.

## Question
Can the settle stage (RLE1 expansion + CRC-32 over post-RLE1 bytes) be done by word-level
combination (precompute CRC of each distinct dictionary word once, combine per visit with one
carry-less multiply by a precomputed power x^(8|B|)) cheaper than per-byte settle (CRC floor
10.09 ms; fused settle 14.50 ms pf), with exact RLE1 handling across word seams? Same algebra for a
copy decoder (CRC of copied segment from prefix CRCs).

## Plan
1. Read BRIEF, map/*, principal notes, R1 oracle-price-list.
2. Derive exact law: CRC linearity incl. init/xorout; RLE1 interaction with word seams.
3. Count on captured blocks (fit 47,120,194,85,5,41; held 359,367,305,321,399,387): visits by word
   class, long visits in RLE1-free words, combine ops.
4. Price vs per-byte settle at floor/measured prices (map/prices.md rows only).
5. Copy-decoder variant pricing.
6. Verdict + next step.

## Mechanism (exact)
(pending)

## Exactness
(pending)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)

---
## CHECKPOINT 1 (counts done on 233 blocks; pricing in progress)
- Exactness: word-level construction (per-distinct-word C_raw terms x position-indexed negative powers,
  two-level tables, unreduced 128-bit XOR accumulation, one reduction per 8 KiB tile, Horner across
  tiles; per-byte regions as C_raw terms) reproduces the stored block CRC on 233/233 blocks; the
  kernel-faithful 16-B aligned chunk fold (per-position constants, masked partial chunks) on 4/4.
- Corpus (233): long visits 1,708,133 (170.46M B); kept (inert, frame-free) 1,703,799 (168.94M B =
  0.8056 N); demoted non-inert 4,334, demoted by frame contact 0; distinct kept words 64,073 (6.79M B,
  4.0% of kept bytes, 26.6 visits each); gaps 1,176,966 (40.75M B, mean 34.6); kept->kept seams
  526,899; 16-B aligned chunks skippable 9,455,841 of 13,105,799 (72.15% of N); 8-B 76.63%.
  Tiles (8 KiB at visit boundaries) 25,368, with a frame 3,528. Raw: settle-algebra/out/all233*.

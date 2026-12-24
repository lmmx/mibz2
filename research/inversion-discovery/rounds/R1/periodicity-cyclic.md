# R1 periodicity-cyclic: periodic blocks and periodic stretches (inventor)

State: COMPLETE (2026-12-24). Build-free (Python + numpy on the shared captures, stdlib bz2 = real
libbzip2). Scripts and raw outputs: rounds/R1/periodicity-cyclic/. Verdicts: Q1 VIABLE (exact wrapper,
~0 ms on Wikidata); Q2 STOP at the cost bound (ceiling 0.98 ms against the 8.05 ms bar).

## Question
(1) Exact handling of periodic blocks T = u^k (psi has k cycles; bzip2's tie order): the construction any
new mechanism must use (decode one period, replicate), how the primary row and the cycles are identified
from runs alone, and at what cost; proof plus exhaustive synthetic check.
(2) On Wikidata: how much of T lies in periodic stretches or tandem repeats; whether the BWT exposes them
in run space (psi^q acting as a translation); whether emitting them by overlapping self-copy
(src = dst - q) can remove visits at a charged cost below the budgets.

## Mechanism (exact)
**Q1: the periodic-block wrapper.** Any mechanism M designed for single-cycle blocks runs inside it.
1. Check p < n first (bad origPtr, as today). Compute g = gcd of the MAXIMAL L-run widths, merging Open's
   255-cut records first (a 256-wide run is cut 255+1, so the record gcd is wrong), with an early exit at
   g = 1.
2. If g > 1, reduce: L'' has every maximal run width divided by g, p'' = p div g and n'' = n / g.
3. Run M on (L'', p''). M must expose closure, meaning the length c of p'''s psi''-cycle. A tour from the
   mark gets this free: it returns to the mark, and the rows emitted are compared with n''. A stitched or
   anchored mechanism counts rows over its segment chain before the chain returns to p''s segment (Open's
   lanes already order on-cycle segments first and park off-cycle chunks, src/open/lanes.rs:433).
4. Emit W^inf cut at n, where W is the c decoded bytes. For a valid block c = n'' and the output is W^g,
   one memcpy-doubling (`repeat_cycle`, src/bwt.rs:912). If c < n'' the block is malformed; the bytes are
   still exactly the reference walk's, or M routes the block to the plain walk.
5. RLE1 and CRC run over the whole replicated T. Never replicate post-RLE1 bytes: RLE1 state crosses the
   u|u seams.

**Q2: overlapping self-copy of tandem stretches (rejected).** During emission, a stretch T[i..j] with
period q (length >= 2q) would be produced after its first period by copying dst <- dst - q. The visits
whose return words lie wholly in [i+q, j] would be skipped. The chase would resume at the first visit
after j through one precomputed jump link (the row at the stretch end), and the hoped-for run-space
signal for that link was psi^q acting as a translation on the stretch's rows.

## Exactness
Q1 laws. Proofs are below; the exhaustive checks are in q1_periodic.py (output q1_output.txt: ALL CHECKS
PASSED).
- **A. Stretch law.** If L = stretch_k(L''), with every byte repeated k times, then F = stretch_k(F'') and
  psi(i) = k psi''(i div k) + (i mod k). Proof: the i-th occurrence of byte a in F'' becomes occurrences
  k i .. k i+k-1 in F, likewise in L, and the stable match pairs them copy by copy. Therefore the n-step
  walk of L from p reads the same bytes as the n-step walk of L'' from p div k.
- **B. Every cycle of the standard permutation of ANY string L has a primitive word.** Proof: the infinite
  word w(x) = F[x] F[psi x] ... is non-decreasing in x (F is sorted, and equal first bytes keep their
  order under psi). Suppose a cycle word were v^e with e >= 2 and |v| = d. Then x and y = psi^d(x) have
  w(x) = w(y). Equal words keep their order at every step, so x < psi^d x < psi^2d x < ... < psi^ed x = x
  (or the reverse), which is absurd.
- **C. Valid blocks.** Let T = u^k with u primitive and q = n/k. Equal rotations are contiguous in ANY
  sorted order and share their preceding byte, so L = stretch_k(BWT(u)) whatever the tie order. psi_u is
  one q-cycle, so by A psi has exactly k cycles of length q. BWT(u)'s run widths have gcd 1, because a gcd
  g' > 1 would give psi_u at least g' cycles by A. Hence **g = gcd(max run widths) = k = number of cycles,
  exactly**, so routing on g > 1 is exact for valid blocks. origPtr (the row of rotation 0) lies in the
  tie group [k r0, k r0 + k), where r0 is u's row in BWT(u). Every row of that group decodes to T, and
  p div k = r0.
  - Real libbzip2's offset of origPtr inside the group varies: k-1 in most cases, but 1906 of 3001 for
    (abcab)^3001 and 35 of 600 for ((xyz)^7 x)^600. **No mechanism may assume the offset.**
- **D. The construction equals the reference walk** (bzip2's decoder: n psi steps from p) for every
  string L and every p, malformed input included. The walk is periodic with period c, so its n bytes are
  W^inf cut at n.
- **E. A gcd test alone is insufficient on malformed input.**
  - 7,285 of the 8,190 binary L with n <= 12 have g = 1 but several cycles.
  - In 50,308 (L, p) pairs, c does not divide n'', so the output is W^inf cut at n, not a power.
  - An adversary can store the CRC of the walk's bytes, and libbzip2 then accepts the block. M must
    therefore reproduce the closure semantics (or route c < n'' to the walk) rather than assume one cycle.
  - On valid blocks psi'' is always a single cycle after step 2, so M's single-cycle analysis holds and
    only the closure compare is extra.
- **F. Only rows on p's cycle have a time.** On a periodic block (k > 1), the rows of the other k-1
  cycles are never visited. SA samples, phrase-end ranks, Phi or anchors defined on all rows are
  undefined there, and lanes placed off p's cycle do wasted work, until step 2 reduces the block. After
  the reduction every row of L'' has a unique time in [0, n'').
- **G. RLE1 seams.** For T = (aaxaa)^3, the seam 'aa|aa' forms a 4-run whose count byte 'x' (120) comes
  from the next copy. Decoding the whole T gives 253 bytes; decoding u then replicating gives 15, and the
  CRCs differ (q1_seam_output.txt). Replicating at the T level is exact by construction.
- **Checks run (all pass):**
  - every L over 2 symbols with n <= 12 (90,114 (L, p) pairs), over 3 symbols with n <= 8 (73,812) and
    over 4 symbols with n <= 6 (30,948);
  - every T over 2 symbols with n <= 14 (290 periodic), over 3 with n <= 9 (162) and over 4 with n <= 7
    (108);
  - 20 real libbzip2 blocks from bz2.compress. In each, origPtr lies in the tie group, construct then RLE1
    decode returns the input, and the bzip2 CRC equals the stored block CRC. The set includes RLE1 inputs
    (a^1000, (aaaaab)^2000, q^510000 -> T = (qqqq 251)^2000) and the two shipped src/read.rs vectors
    ((ab)^120 with origPtr 119, (ab)^64 with origPtr 63).

Q2 exactness: a self-copy is trivially exact on the bytes (T[d] = T[d-q] on a stretch). The open issue is
acquiring the stretch bounds and the resume row, which Counts and the budget show is not worth pricing.

## Counts
**Q1 census, all 233 Open blocks** (q2_aggregate.txt):
- no block has gcd > 1, so there are 0 periodic blocks (consistent with R0's single-cycle check);
- the gcd test reads at most 7 maximal runs per block before g = 1 (mean 1.59).

**Q2 sample:** 10 blocks: fit 1, 51, 106, 160, 216 and held-out 218, 272, 327, 380, 429 (n 8,999,881;
m 1,276,301). Periods q <= 512 come from the exact per-q agreement runs; q > 512 comes from an oracle
adjacent-row detector (|sa[x]-sa[x-1]| = d > 512 with lcp >= d). Raw outputs: q2_sample10.txt,
q2_aggregate.txt, q2_examples_b001.txt.

| quantity | value | per-block range |
|---|---:|---|
| T inside tandem stretches (exponent >= 2) | 9.68% | 7.2-11.1% |
| copyable destinations (dst in [i+q, j]) | 5.05% of T | 3.8-5.8% |
| copyable with copy length >= 8 / >= 16 / >= 32 / >= 64 | 1.87% / 0.0063% / 0.0004% / 0 | 1.1-2.2% at >= 8 |
| copyable bytes by period q <= 1, 2, 3-4, 5-8, 9-16, 17-32, > 32 | 158,597; 109,431; 15,874; 6,435; 164,143; 280; 0 | |
| long-period tail (q > 512) | 0 bytes | |
| copyable rows already in thick strips (no Open visit) | 86.0% | 77-90% |
| Open visits wholly inside a copy (any length) | 4.79% of m, mean word 1.05 B | 4.3-5.5% |
| visits wholly inside copies of >= 8 B / >= 16 B / >= 32 B | 0.068% / 0.0099% / 0.0004% | |
| removable bound: sum over maximal segments of max(0, s-1) (one jump replaces s visits), any length / >= 8 B / >= 16 B | 0.539% / 0.048% / 0.0074% of m | |
| run space: psi^q a unit translation (|row(d) - row(d-q)| = 1) | 238 / 454,760 = 0.052% | |
| run space: constant translation along a phase chain | 15 / 23,157 pairs | |
| run space: row(d) and row(d-q) in the same L-run | 18.3% | |
| context only, non-periodic copies at distance <= 512 and >= 16 B (the LZ77 obstruction, not this family) | 10.1% of visits | 4.5-19.0% |

What the stretches are (block 1): 'atat' (2,332 per block), 'value":{"value":{"' (q = 9, 2,120),
'\/\/', '00', '00:00:00', ']}]}', 'www', '1-01-0'. These are short template patterns, each recurring
thousands of times per block, so their phase rows interleave with every other occurrence and psi^q is not
a translation. Long patterns of this kind already sit in thick strips. q = 1 stretches are capped at
about 4 bytes, because RLE1 folds byte runs into 4 bytes plus a count before the BWT.

## Charged budget
Prices: hole pricer (holes-output.txt), par_fused x1 for the 233 blocks. Runs->Output is 180.85 ms;
Links->Output is 90.61 ms (= chase 38.07 + spell+check 60.59 - bar 8.05); the 3% bar is 8.052 ms; m is
26,567,581. Unit prices are i9 1T from docs/site/stages/index.md: pass 1 at 1.82 ns per mtf_run, wiring
0.39 ns/row, spelling+settle 3.59 ns/row.

**Q1 wrapper on Wikidata:**
- gcd early exit: 233 blocks x 1.59 runs x 1.82 ns = 0.0007 ms.
- closure compare: 1 compare per block for a tour, O(segments) for a stitched mechanism, already inside
  its stitch: ~0.
- reduction plus replicate: only on periodic blocks (0 on Wikidata). Where present they cost O(r) at
  1.82 ns/run plus (n - n/k) byte stores at the store floor (3.6 ms per 209.7 MB, 0.017 ns/B). The
  reduced decode costs 1/k of the full one, so a periodic block is cheaper than an aperiodic one.
- **Charged total ~0.001 ms.** No conditional allowance.

**Q2 ceiling.** Each removed visit is credited the WHOLE Runs->Output hole per visit, 180.85 / m =
6.807 ns. This is an over-generous credit: the Links->Output span is only 3.71 ns per visit before the
bar, and pass 1, elimination, CRC, stores and per-byte spelling do not shrink.
- **Conditional allowance, labelled:** stretch detection and the self-copy emission are taken as FREE,
  and each maximal copy segment pays one jump worth one visit.
- **Ceiling:** 0.539% x m = 143,214 visits x 6.807 ns = **0.975 ms** (0.488 ms at the 3.41 ns/m
  Links->Output credit).
- With copies >= 8 B (below that an instruction cannot beat Open's inline <= 16 B spelling): 0.087 ms.
- With zero-cost jumps (impossible, because the jump is the phrase-end rank, "the chase's own output"):
  all 4.79% of visits give 8.66 ms, barely at the bar while charging nothing else.
- **Best-case body over Links->Output:** 98.66 - 0.975 = 97.69 ms, against a budget of 90.61 ms. It fails
  even before any acquisition is charged.

## Verdict
- **Q1: VIABLE (exact, a contract rather than a speed-up).** Every candidate mechanism must:
  - reduce by g = gcd of the maximal run widths;
  - run on (L'', p div g);
  - expose closure c, and emit W^inf cut at n;
  - run RLE1 and CRC on the replicated T.
  Cost on Wikidata is ~0.001 ms. A candidate that assigns times or ranks to all rows must apply the
  reduction first (F), and must handle multi-cycle malformed input by closure (E).
- **Q2: STOP (cost bound), scoped to the 233 Wikidata Open blocks, tandem stretches with q <= 512 (none
  longer exist) and self-copy src = dst - q.**
  - Periodic stretches are ~5% of T, but the copies are short (99.9% of copyable bytes are in copies under 16 B).
  - 86% of their rows are already in thick strips, so Open does not visit them.
  - psi^q is a translation at 0.05% of them, so the BWT does not expose them in run space.
  - The saving ceiling, 0.98 ms, is 12% of the 3% bar, with acquisition free.
- **Single most informative next step:** reviewers adopt the Q1 contract (closure semantics plus the
  reduce-first rule) as a mandatory exactness item for every surviving candidate, using q1_periodic.py as
  the shared exhaustive replay. The family has no further lever on Wikidata. The repeat structure that
  does carry visits is the non-periodic one (10.1% of visits lie wholly inside distance-<= 512 copies of
  >= 16 B), which is the LZ77 phrase-end-rank obstruction (BRIEF section 4) and belongs to that family.

## Replay
    cd /home/user/mibz2/research/inversion-discovery/rounds/R1/periodicity-cyclic
    python3 q1_periodic.py      # ~5 s: laws A-E + libbzip2 end-to-end; ALL CHECKS PASSED (q1_output.txt)
    python3 q1_seam.py          # RLE1 seam counterexample (q1_seam_output.txt)
    python3 q2_stretches.py 1 51 106 160 216 218 272 327 380 429 > q2_sample10.txt    # ~30 s
    python3 q2_aggregate.py     # ~20 s: totals, per-segment bound, 233-block gcd census (q2_aggregate.txt)
    python3 q2_examples.py 1    # most common stretches on block 1 (q2_examples_b001.txt)
Inputs: shared captures (data/wikidata, loader tools/blocks.py), holes-output.txt; Python 3.13, numpy 2.5.

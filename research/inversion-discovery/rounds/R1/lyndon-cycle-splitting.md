# R1 — lyndon-cycle-splitting (Gessel–Reutenauer / extended-BWT cycle splitting, necklace dedup)

State: COMPLETE (2026-12-24). Inventor, round R1. Build-free: Python 3 + numpy on the shared captures; no
cargo, no corpus/capture rebuild. Scripts and raw outputs: rounds/R1/lyndon-cycle-splitting/. Source pins:
master 9792490c (BRIEF pins), captures as in MANIFEST.md (corpus SHA-256 82f65ace...).
**Verdict: STOP (scoped proof + counts).** Blind run-space splits never create a repeated necklace (0 bytes
in 80 configurations on 8 blocks). Informed splits need the phrase-end rank pair (psi^l(y), y) for every
duplicated segment, which is the BRIEF s4 central obstruction. The splits that interval co-travel gives for
free are Rauzy induction, which is Open's own elimination. The remaining non-Open corner, full-run thin
tunnels, is capped at 6.84 ms, below the 8.05 ms bar, with acquisition free.

## Question
Can a cheap run-space modification of the BWT standard permutation (psi / LF) split the single n-cycle into
many short cycles? The aim: their words would be necklace (conjugacy-class) representatives that repeat, so
identical necklaces are decoded once and T is recovered exactly by stitching at a few known rows. Or does
the Lyndon/necklace structure of the Wikidata blocks offer any repeated-cycle saving at all?

## Mechanism (exact algebra)
Notation: psi is the standard permutation of L, LF = psi^-1 (BRIEF s1); sa/isa are analysis oracles only.
Every modification of the permutation is psi' = sigma o psi for some permutation sigma of the L-rows. Its
moved rows are X = {x : sigma(x) != x}, with |X| = K.

- **T1 (cut-and-reconnect law).** psi'(LF(x)) = sigma(x). In text terms, position sa[x]-1 is followed by
  sa[sigma(x)] instead of sa[x]. The cycles of psi' are therefore the cyclic text cut at the K positions
  {sa[x] : x in X} into K segments. The segment that ends just before sa[y] continues with the segment
  that starts at sa[sigma(y)], and each cycle word is a concatenation of segments.
  - A transposition of two rows on one cycle splits it into [sa[i], sa[j]) and [sa[j], sa[i]).
  - A transposition of two rows on different cycles merges the cycles. So K/2 disjoint transpositions
    give at most K/2 + 1 cycles.
- **T2 (standard modifications are rearrangements).** psi' is a standard permutation (the
  Gessel–Reutenauer / extended-BWT case: cycles are primitive necklaces and rows are sorted by infinite
  word) iff sigma preserves the order of each letter's occurrences. Equivalently, psi' is the standard
  permutation of some L' with the same content as L.
  - Proof: psi' restricted to bucket c equals sigma o (psi restricted to bucket c), which is increasing
    iff sigma is increasing on the c-occurrences.
  - The cheapest such move is an adjacent swap at a run boundary (i, i+1) with L[i] != L[i+1]. In run
    space it is A^a B^b -> A^(a-1) B A B^(b-1): at most 2 more runs and K = 2.
- **T3 (identical necklaces in the standard case).** Cycles C != C' have equal necklaces iff they lie in a
  common k-group. A k-group means: for every rotation there are k adjacent rows with equal infinite words,
  and psi' maps each group onto the next as one contiguous translation (co-travel forever). This follows
  from row monotonicity, as in periodicity-cyclic Law B.
  - A decoder can skip duplicates only after certifying the group. Certification takes l interval steps,
    each checking both endpoints and the letter, i.e. a walk of the representative as an interval.
- **T4 (a duplicated segment needs a phrase-end rank).** Take a cycle that consists of the single segment
  [a, b). Its closing step is psi'(isa[b-1]) = sigma(isa[b]), and it must equal isa[a]. So
  sigma(isa[b]) = isa[a]: sigma contains the pair (psi^l(y), y) with y = isa[a] and l = b - a.
  - A multi-segment cycle needs sigma(isa[b_k]) = isa[a_(k+1)] for each of its segments.
  - Hence a constructor that *chooses* sigma so that cycles have prescribed (duplicated) content must know
    psi^l at the segment starts. These are BRIEF s4's ranks at phrase ends, "the chase's own output".
  - The only way to get such pairs without walking is interval co-travel (T5).
- **T5 (excision is induction).** Let G_0 be an L-run of width w with G_t = LF^t(G_0), each lying inside one
  L-run for t < l. Let sigma be the pointwise exchange of G_0 and G_l. Then:
  - psi' splits off w identical cycles, each of the shared context u = T[s_j - l .. s_j) (|u| = l), on
    rows G_l -> ... -> G_1;
  - the residual cycle is T with the w copies of u excised;
  - psi' on the residual rows equals the first-return (induced) map of psi on the complement of
    G_1..G_l.
  - Excision is therefore Rauzy induction, i.e. Open's elimination. Read in the circular word, that is the
    Schutzenberger–Melancon rewriting of the Lyndon tree
    (docs/journal/monodromy/2026-11-10-lyndon-literature.md, s0 and Theorem 5: steps are the tree's nodes
    above hinges, and no order that leaves the tree is cheaper than the right end).
  - The necklace dedup this yields is Open's dictionary, which already shares 85.9% of output bytes
    (stops-ledger s I, RS:4776).

Candidate decoders, all exact by T1:
- **A (blind):** sigma is computed from the runs alone (run-boundary swaps, in-run swaps, F-bucket
  swaps). The decoder decodes one copy per distinct cycle root, then stitches by psi = sigma^-1 o psi'
  from p for n steps.
- **B (informed):** sigma is built to make duplicated cycles; this needs T4's pairs.
- **C (co-travel excision):** T5 groups, thick or thin.

## Exactness
- **Laws.** T1–T5 are proved above.
  - grlib.py self-test, against brute force (walk every cycle, take primitive roots and canonical
    rotations): 6,000 cases (3,000 random columns with n <= 13 and sigma <= 3, plus one random
    non-standard transposition each), 0 mismatches.
  - T1 is checked with the oracle sa on every real configuration: it holds in 72/72 E1 configurations.
  - sigma o psi equals the standard permutation of the swapped L' (T2), asserted in every standard E1
    configuration.
  - T5 is checked on 1,461 disjoint thick strips over 8 blocks:
    - cycles equal the prediction 1 + sum w exactly;
    - duplicate cycles are 126,331, at least the predicted sum (w-1) = 125,716 (extra duplicates arise
      where different strips share u);
    - the residual rows are exactly the non-excised rows, and the residual walk visits them in text order;
    - psi' equals the first-return map of psi on residual rows (sampled, all equal).
- **Duplicate measure.** D is the number of distinct infinite words F[x] F[pi x] ... over all rows, found
  by prefix doubling with a stable-partition early exit (Fine–Wilf: 2 x max cycle length letters
  suffice). dedup = n - D is exactly the number of bytes a decoder walking one copy of each distinct cycle
  root avoids. It is valid for non-standard pi too, where cycles may be non-primitive.
- **Primary row.** T starts at p. In E3, p lies inside an excised copy on 3 of 8 blocks (47, 218, 399), so
  a split decoder must start mid-cycle, at p's offset in its cycle, and stitch by T1 from there.
- **Periodic blocks.** If T = u^k, psi has k cycles that form one necklace of multiplicity k, the only
  repeated necklace a bzip2 block carries natively. Any split decoder must first apply the periodicity-
  cyclic wrapper (reduce by g = gcd of the maximal run widths, decode, replicate at T level). Wikidata
  has 0 periodic blocks of 233 (periodicity-cyclic Q1).
- **Malformed input.** For a column with several psi-cycles, the reference walk emits W^inf cut at n from
  p's cycle (periodicity-cyclic Law E). A split decoder must not emit "all cycles": stitching must follow
  psi = sigma^-1 o psi' from p for exactly n steps, and bad origPtr is checked first.
- **RLE1 and CRC.** Cycles are not text-contiguous. RLE1 runs over the stitched pre-RLE1 T (seam law G of
  periodicity-cyclic), and CRC is computed over the post-RLE1 bytes, unchanged.

## Counts
All counts use 8 blocks: fit 1, 47, 120, 41 and held-out 218, 305, 387, 399 (B.split()). Each is a single
psi-cycle, asserted. Raw outputs: e1_b001.txt, e1_fit3.txt, e1_held4.txt, e2_8blocks.txt, e3_8blocks.txt,
e4_8blocks.txt. Summary: summary.txt (summarize.py).

**E1: blind and oracle-selected split families** (e1_split_families.py). K counts moved rows;
"largest" is the largest cycle as a fraction of n.

| family | selection | K (min-max) | cycles | largest / n | cycles <= 64 B (bytes) | dedup bytes | duplicate cycles |
|---|---|---:|---:|---:|---:|---:|---:|
| F1_all: every run boundary, greedy disjoint | blind | 39,410-113,800 | 14-29 | 0.401-0.945 | 79 (983 B) | 0 | 0 |
| F1 random 0.1% of boundaries | blind | 28-104 | 2-11 | 0.317-0.926 | 0 | 0 | 0 |
| F1 random 1% | blind | 400-1,056 | 5-19 | 0.351-0.886 | 15 (424 B) | 0 | 0 |
| F1 random 10% | blind | 3,926-11,582 | 12-48 | 0.286-0.987 | 110 (2,836 B) | 0 | 0 |
| F1_thick: thick/thick boundaries | blind | 560-2,414 | 9-18 | 0.344-0.905 | 56 (1,298 B) | 0 | 0 |
| F1_thin: thin/thin boundaries | blind | 35,870-106,602 | 14-35 | 0.347-0.937 | 116 (1,976 B) | 0 | 0 |
| F1_lcp32: boundaries with lcp >= 32 | ORACLE | 4,404-12,634 | 9-32 | 0.406-0.935 | 6 (313 B) | 0 | 0 |
| F1_per: boundaries isolating a period | ORACLE | 0-10 | 1-6 | ~1.000 | 19 (101 B) | 0 | 0 |
| N1: in-run swap (h, h+1) at each thick-run head | blind, non-standard | 2,826-6,896 | 20-90 | 0.282-0.886 | 66 (2,289 B) | 0 | 0 |

**E3: "a few transpositions at known rows"** (e3_excision_fbucket.py). Every F-bucket boundary is
transposed, 83-95 transpositions per block:
- cycles 5-11 per block;
- largest cycle 0.338-0.688 n;
- dedup 0 bytes.

So blind splitting behaves like random cut-and-reconnect. A uniform random permutation of n = 900,000 has
E[cycles] = H_n = 14.29 and E[largest]/n = 0.624 (Golomb–Dickman). F1_all gives a mean of 20.25 cycles
and a largest cycle of 0.550 n; its excess is the short periodic cycles. It yields neither many short
cycles nor a single repeated necklace (80 configurations, 0 bytes). As a parallel split it is also
useless, since a giant cycle of 0.28-0.99 n remains.

**E3: T5 excision of thick strips** (200 disjoint strips per block, 61 on block 47; 1,461 in total).

| strips | mean w | mean l | excised rows | dedup bytes | excised rows already unvisited by Open | Open visits removed | cuts added |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,461 | 66-159 | 16-71 | 2,645,145 | 2,617,283 | 98.04% | 51,790 | 254,354 (4.91 per removed visit) |

The dedup is real and exact, but it is Open's strip saving: 98% of the excised rows are thick rows that
Open never visits.

**E4: T5 on co-travel groups, per class** (e4_thin_excision_ceiling.py; union of rows, no double count):
- **Thin groups (w 2-16, l >= 2):** 105,469 groups. Removable Open visits are 0.519 m (0.238-0.596 m per
  block). Naive chain-following costs 37.9M interval steps = 5.26 n (0.41-28.6 n per block), plus 955,396
  cuts.
  - The full-run tunnel subset is 8,353 groups and removes **0.0378 m**.
- **Thick groups (w > 16):** 18,908 groups. The removable visits, 0.135 m, are G_l rows only. Chain steps
  are 0.14 n and cuts number 7,894,788 (56x those visits).

**E2: Lyndon / necklace structure of T** (e2_lyndon.py; Duval, self-tested against a naive factorisation
on 3,000 strings, 0 mismatches: e2_selftest.py):
- The 8 blocks have 8-16 Lyndon factors each, all distinct, so **0 repeated-factor bytes**.
- The longest factor is 311,300-739,958 B (35-82% of the block).
- The cyclic BWT sees exactly one necklace per block (T primitive), whose Lyndon conjugate starts at
  sa[0].
- So the bijective-BWT necklace multiset of a block has 8-16 necklaces of multiplicity 1, and the
  extended/cyclic view has 1.

## Charged budget
Prices are par_fused x1 for the 233 blocks:
- bar 8.05 ms; Runs->Output budget 180.85 ms (holes-output.txt);
- Open's marginal visit 3.38 ns (chase 1.43 + spell 1.73 + wire 0.22; map/prices.md s0);
- whole-hole credit per visit 180.85 ms / m = 6.807 ns;
- m = 26,567,581.

- **A (blind sigma): ceiling 0 ms.** The measured dedup is 0 bytes in every family. Any charged work makes
  the net strictly negative, for example K/2 swap edits in run space (F1_all is 0.44 r edits: 0.385-0.468 r per block), the stitch
  (one sigma^-1 test per moved row) or the T1 closure.
  - As a depth/parallelism device it is also dominated: the largest cycle stays at 0.28-0.99 n.
  - Open's lanes plus "free anchors save <= 3.0%" (DE:271, stops-ledger s E) already bound any anchor
    split.
  - STOP at the cost bound.
- **B (informed sigma): no new acquisition primitive.**
  - By T4, every duplicated segment needs the pair (psi^l(y), y). The family therefore inherits BRIEF s4's
    phrase-end-rank constructor bound, < 85.7 ms with output, first touch and CRC charged.
  - The free-coordinate value of a copy parse is C_lz77_oracle: net 68.33 ms pf, 96.24 ms direct
    (holes-output.txt). A whole-cycle dedup parse is a restricted copy parse (sources must be identical
    whole cycles). It can be bidirectional, but on this corpus v/z = 0.988 (census-text B1).
  - **Conditional allowance, labelled:** coordinates free. Even then the family's value is that same
    oracle's, and nothing in the Gessel–Reutenauer framing supplies the coordinates.
  - STOP by reduction to the central obstruction. It is not a new premise.
- **C (co-travel excision, T5): it is Open's elimination.**
  - Thick strips: the 98% of excised rows Open already skips save nothing. In a row-walking residual
    decoder the other 51,790 visits cost 4.91 cuts each. In an Open-style decoder the cuts become return-
    word links, i.e. Open itself.
  - Thin groups: the removable mass (0.519 m) is the LIMIT-lowering regime. It is nearly the set that
    LIMIT 1 removes: rows of thin runs of width 2-16 are 15,715,834 = 0.592 m (census-text A), and the
    tau 16 -> 1 sweep cuts visits 13.53M -> 5.30M. P4 (principal/notes.md) gives LIMIT 2 vs 16 as net
    +31 ms, worse even with rule expansion free, and the ledger records that a zero-cost per-block LIMIT
    oracle stays under the 3% gate (DE:14/78/147, kept-set sweeps, STOP).
    Naive chain-following alone is 5.26 n interval steps. Even at the cheapest per-row price, the
    sequential plain walk at 0.35 ns/row (map/prices.md s0), that is 5.26 x 73 ms = 386 ms x1, against
    a Runs->Output budget of 180.85 ms; the steps are in fact dependent LF lookups.
  - Full-run thin tunnels, the cheapest elimination case, with **conditional allowance: acquisition, cuts
    and elimination all free**:
    - ceiling 0.0378 x 26,567,581 = 1.004M visits (the 8-block ratio, extrapolated to 233 blocks);
    - x 3.38 ns = **3.39 ms**; x 6.807 ns = **6.84 ms**;
    - both are below the 8.05 ms bar. STOP at the cost bound.
- **Lyndon/necklace structure.** No repeated factor and no repeated necklace exist on any block, so the
  ceiling is 0 ms. Lyndon-tree sharing is Open's tape (T5).

## Verdict
**STOP**, with a scoped proof plus counts. Scope:
- standard and non-standard row permutations sigma composed with psi;
- the 233 Wikidata Open blocks, measured on 8 (4 fit, 4 held-out);
- necklace dedup measured exactly (n - D), with all moves priced at par_fused prices.

Findings:
1. Blind (run-only) splits give ~H_n cycles, a giant cycle and 0 duplicate necklaces (0 of 80
   configurations).
2. Informed splits need phrase-end ranks (T4), the BRIEF s4 obstruction, and add no new way to get them.
3. Splits by interval co-travel are Rauzy induction, i.e. Open's elimination and the Schutzenberger–
   Melancon rewriting of the Lyndon tree (T5). Their only non-Open residue, thin tunnels, is capped at
   6.84 ms < 8.05 ms with acquisition free.
4. Wikidata texts have 8-16 distinct Lyndon factors and one cyclic necklace per block.

Reopen only with a sigma computable from runs whose cut rows correlate with repeat boundaries, i.e. a
source of (psi^l(y), y) pairs that costs < 16 ns per phrase. That is the central obstruction itself.

**Single most informative next step:** close this family in the manifest and route its two reusable
products to the surviving lanes:
- the T1 stitch law: an exact recipe for any segment/anchor decoder, including the primary-inside-a-copy
  case seen on 3 of 8 blocks;
- the T4 reduction: any "cut at known rows" design needs (psi^l(y), y) pairs.

The only open sub-question is whether a cut-row set chosen from runs can correlate with LZ77 phrase
boundaries. census-text B4 shows phrase cuts land on run heads 67-77% of the time, so the phrase-end-ranks
lane should test whether run heads *at known LF distance* exist. That belongs to the phrase-end-ranks lane,
not here.

## Replay
    cd /home/user/mibz2/research/inversion-discovery/rounds/R1/lyndon-cycle-splitting
    python3 grlib.py                                            # self-test: 6000 cases, 0 mismatches (~1 s)
    python3 e1_split_families.py 1 > e1_b001.txt                # ~40 s per block (9 families)
    python3 e1_split_families.py 47 120 41 > e1_fit3.txt
    python3 e1_split_families.py 218 305 387 399 > e1_held4.txt
    python3 e2_selftest.py > e2_selftest.txt                    # Duval vs naive: 3000 strings, 0 mismatches
    python3 e2_lyndon.py 1 47 120 41 218 305 387 399 > e2_8blocks.txt        # ~1 s
    python3 e3_excision_fbucket.py 1 47 120 41 218 305 387 399 > e3_8blocks.txt   # ~30 s
    python3 e4_thin_excision_ceiling.py 1 47 120 41 218 305 387 399 > e4_8blocks.txt  # ~5 s
    python3 summarize.py > summary.txt
Inputs: shared captures (data/wikidata, tools/blocks.py), holes-output.txt, map/prices.md,
principal/notes.md (P4), map/stops-ledger.md. Python 3.13, numpy 2.x. ANALYSIS ONLY: the sa, T and lcp
oracles are used for T1/T5 checks, the F1_lcp32/F1_per selections and E2.

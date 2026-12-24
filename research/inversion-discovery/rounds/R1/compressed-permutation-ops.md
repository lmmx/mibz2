# R1 compressed-permutation-ops: compressed-permutation operations on LF / psi / pi_R

Status: **FINAL** (2026-12-24). Build-free (Python 3 + numpy on the captures; one core-Lean file). Verdict:
**IMPOSSIBILITY (scoped) + STOP on every route.** Every compressed form found is a form of the *map*; the
*cycle order* is incompressible as a permutation. The one run count that bounds cycle production is the
piece count P of the map in the coordinates used. Translated copies need exactly one literal step per piece:
P_1 = 0.540 m on the tour, about r on rows. The copies' charges exceed the visits they remove.

Pins: work branch `claude/peaceful-hamilton-f8pwye` @ cb506876f6 (master 9792490c is an ancestor); hole pricer
`claude/exciting-shannon-0vsbqx` e7c6cb45 (`holes.py:167-187`, full charge `:263-272`); blobs: tools/blocks.py
fb585db750, bulk-operation-synthesis/dsl.py bdb6dfd0e0, cost-map/results/block-costs.tsv 80e1cb7738,
map/prices.md a4065200fc, map/census-tour/elim.py ce22ec27f2, holes-output.txt 5153f9896b. Lean 4.37.1.
Scripts and raw outputs: `rounds/R1/compressed-permutation-ops/` (this file's directory twin). sa, isa, T and
lcp are used only as analysis oracles, for counting and exactness checks. No priced route consumes them.

## Question
LF has r strict runs (each L-run maps consecutively); psi has <= sigma ascending runs; pi_R (= psiR, Open's
first-return map on its retained rows R) has few runs in some coordinate. Barbay-Navarro-type representations
give pi, pi^-1 and merging in time depending on run counts. Can the CYCLE (inverse-BWT order), or long segments
of it, be produced with work proportional to a run count? The candidate routes are run merging, run-level
cycle decomposition, and a run-level recurrence for each run's first-row time. What does each cost when
fully charged?

## Mechanism (exact): the family and its routes
Definitions. For a sequence a[0..N): ascending runs = 1 + #{i: a[i+1] < a[i]}; strict runs (pieces, IET
intervals) = 1 + #{i: a[i+1] != a[i] + 1}. Maps: LF, psi (row -> row); psiR (R-rank -> R-rank, next retained row
in time); Q (queue rank -> R-rank), G (R-rank -> queue rank of psiR), psiR = Q o G (census-tour s1); LF_H (head
rank -> head rank: first L-run head on the LF orbit), J = its time gap. Cycle orders: isa (time -> row), tour
(step -> R-rank), tR (time map restricted to R, in R-rank order), tau (head times in head-rank order).
Routes examined (each priced below):
- **A. Pointwise compressed evaluation** of psi/LF along the n-cycle: RLBWT rank, Barbay-Navarro on runs,
  move structures. n evaluations.
- **B. Run merging**: adaptive merging of psi's ascending runs (<= sigma) or Q's (<= 96 per block). Its output is
  pi^-1 or a composition table, not the cycle.
- **C. psiR through its ascending runs**: psiR is a merge of rho = 0.008 m increasing sequences, so psiR(a) =
  select over a derived label string (rank/wavelet query per tour step).
- **D. Run-level cycle decomposition**: a rigid interval quotient. Its parts are carried onto parts by
  translations, and the cycle is followed part by part.
- **E. Run-level recurrence for each run's first-row time**: tau(h) = tau(LF_H(h)) + J(h). The variants are
  E1, from one seed (p); E2, multi-seed, which is route F; E3, the induced head tour (Open with R replaced by
  thin-run heads, or by all heads, + p), replayed exactly by Rauzy elimination.
- **F. Lockstep run-level walk**: seeds S (heads H, or H u E); every arc runs from a seed to the next seed in
  time. All walkers in one piece at the same round advance by ONE interval op; ops = #distinct (round, piece).
- **G. Long segments by translated copies (co-travel)**: greedy left-to-right parse of the cycle. A copy at t
  has source s < t and offset d with row[t+i] = row[s+i] + d and equal output for every copied element. This
  class is suffix-closed, so greedy gives the minimum phrase count for it. G1 is the n-cycle (|d| <= 64, bytes
  F); G2 is the tour (|d| <= 16, Open's words W). The resume row after a copy is free (source row + d).

## Exactness (theorems, laws, counterexamples, obligations)
**T1 (no rigid run-level quotient of a single cycle).** Let pi permute [N] and let an interval partition
{I_1..I_q} satisfy pi(I_k) = I_sigma(k) by a translation for every k. For I_k on a sigma-cycle of length lam,
pi^lam carries I_k into itself by a translation, so the shift is 0 and pi^lam fixes I_k pointwise. Hence every
pi-cycle through I_k has length lam <= q. A single N-cycle forces q = N: all parts are points. For T = u^k
(u primitive), psi's cycles have length n/k, so q >= n/k. The class partition (k equal rows per class) attains
this bound, so the quotient is exactly the primitive-root decode, which is the existing periodic fallback.
Lean (core, `lean/CompressedPermutation.lean`, 0 sorry): `shift_into_self_zero`, `iterate_translation`,
`rigid_quotient_period` (f^[lam] = id on the part and N <= lam). The bound lam <= q is the standard
orbit-length bound for a permutation of q parts and is stated in the file header.

**T2 (single-seed bulk propagation).** Suppose the known times form an interval [lo, hi], and an operation, in
any piece and on any subset, adds the times t +- 1 of known elements. Then the result lies in [lo-1, hi+1].
After j operations at most 2j+1 times are known (j+1 when propagation is forward only), so N elements need
>= (N-1)/2 operations: piece rigidity gives zero speedup from one seed. Lean: `arc_step`, `arc_count`,
`arc_count_forward`. Corollary with s seeds: an operation extends each arc by <= 1 per end. Two elements of
one inter-seed arc can never share an operation, and grouping across arcs requires co-location. Route F
measures that co-location.

**L1 (one literal per piece, new law).** In route G, every copied element and its source partner satisfy
D_d: pi(y+d) = pi(y) + d, with equal bytes or words. Within one piece of pi this holds for every pair, and
across pieces only by coincidence. Hence the literals of ANY parse in this class are exactly the
non-copyable elements (the count does not depend on the parse). These are the first-visited element of each
piece, minus cross-piece coincidences. Measured (C233, G2): literals 14,352,463 = **P_1 - 900** (P_1 =
14,353,363 twin pieces; ratio 0.99995 fit, 0.99993 held-out); S12: P_1 - 41. n-level (G1, S12): literals
1.023-1.094 r per block (psi has r pieces). Consequence: any copy decoder whose resumes come free needs
>= P literal steps, where P is the piece count of the map in its coordinates.

**L2.** psiR is strictly increasing on R-adjacent equal-word pairs (psi^l is increasing on rows sharing an
l-prefix). So psiR's ascending runs are at most word breaks + 1. Measured: 0 descents in equal-word pairs on
233/233; ascending runs 211,944 <= 405,146 (word breaks + 1 per block; no block violates it).

**Counterexamples to the family's premise (C233).** The cycle order isa has n - 82 strict runs (only 82 +1
steps in 209.7M rows) and 0.5064 n ascending runs. The tour has m - 196 strict runs and 0.4975 m ascending
runs. LF_H has r - 327 strict runs. No compressed-permutation representation of the cycle order, or of the
head recurrence, exists on this corpus; compressibility lives only in the maps (psi 85 ascending runs/block,
psiR 0.008 m, G 0.022 m strict) and in text copies (the LZ families).

**Obligations.** Periodic blocks: T1 shows the best possible quotient is the primitive root (decode n/k rows,
copy k-1 times, return-to-p test charged = existing fallback); the corpus has 0 periodic blocks.
Primary row: every route seeds at p. The head tours keep p as Open's mark (`pieces_for` mirrors
`dsl.split_pieces`), and the replay verifies eval(top j) = bot a, together with l(a) = |word|+1, on every
kept row of 233/233 blocks in both modes. RLE1/CRC: downstream of T and unchanged. Every Runs->Output body
is charged the CRC 10.09 + stores 3.56 floors, and G2 is priced inside holes.py's Links->Output model. No
route changes run decoding, the origPtr check or settle, so malformed-input exits are unchanged.

## Counts (raw outputs in `compressed-permutation-ops/out/`)
C233 = all 233 Open blocks (`out/all.ids`); S12 = census-tour's sample (fit 47,120,194,85,5,41; held-out
359,367,305,321,399,387; `out/s12.ids`). n 209,697,662; r 15,141,602; m 26,567,581.

Run census, C233 (`runs_census.py`, `agg_census.py` -> `census233.jsonl`, `census233.summary.txt`):

| permutation (domain order) | ascending runs | strict runs |
|---|---:|---:|
| LF (row) | 0.5001 r | r - 4 |
| psi (row) | 19,844 (85/block, max 96) | r - 4 |
| **isa = cycle order (time -> row)** | **0.5064 n** | **n - 82** |
| sa (row -> time) | 0.3948 n | n - 82 |
| psiR (R-rank) | **211,944 = 0.0080 m** (max 1,823/block) | 0.5403 m (P_1 with words 14,353,363) |
| **tour = cycle order of psiR** | **0.4975 m** | **m - 196** |
| tR = time map restricted to R | 0.4544 m | m - 103 |
| Q / G | 19,416 / 191,756 | 0.5379 m / 584,367 = 0.0220 m |
| LF_H / psi_H (head rank) | 0.4983 r / 0.1121 r | r - 327 / r - 327 |
| head times tau | 0.4864 r | r - 163 |

Heads: J = 1 for 77.97% (LF(head) is a head), mean 13.85. Thin runs 0.9501 r, of width >= 2: 3,534,847; thin
non-head rows 12,180,987 = 0.4585 m; width-1 runs 0.7167 r; |H u E| = 1.2833 r. Fit/held-out agree (psiR ascending
runs 0.0077/0.0082 m; isa ascending runs 0.5055/0.5072 n).

Lockstep walk (route F, S12, `segments.py` -> `seg_s12.jsonl`), interval ops per m: psi/(H u E) **1.000** (per
block 0.829-1.209); psi/H 1.264; LF/(H u E) 1.266; LF/H 1.662 (1.225-2.094).

Translated copies. G1, n-cycle, S12 (`seg_s12.jsonl`), by offset bound d <= 1/4/16/64: phrases
2.383/1.220/0.837/**0.734 m**; at d <= 64, literals 0.607 m (1.023-1.094 r), copies 0.223 r, coverage 91.96% of n,
mean copy 54.5 B. G2, tour, C233 (`tlz_R233.py` -> `tlzR233.jsonl`, `.summary.txt`), d <= 16: phrases
16,535,922 = **0.6224 m** (0.502-0.981 per block) = literals 14,352,463 + copies 2,183,459 (0.0822 m). Copied
visits 0.4598 m, copied bytes 0.6006 n, mean copy 5.59 visits / 57.7 B, long copies 701,897. Tests: D_d bits
set at phrase starts 22,949,339; of those, partners visited earlier 5,984,558. At d <= 1: phrases 0.6856 m,
copied visits 0.3783 m. Source distance (S12, `tlz_srcdist.py` -> `tlz_srcdist_s12.txt`): 40.0% of copies have
their source <= 32 KiB back in the output and 72.8% <= 256 KiB; 85.8% of copied bytes come from <= 256 KiB.
Median distance 61-118 KB per block (<= 256 KiB share 68.8-78.8%).

Head tours (route E3, exact replay `elim_fast.py`, C233). The linked-list mirror of elim.py/dsl.elim_from_arena
reproduces Open's elimination on 233/233 blocks: steps 2,668,970, strips 755,021, final nodes 816,102 and
bands 827,858 all equal block-costs.tsv.

| retained set | visits | strips | Rauzy steps | bands | long visits | exact |
|---|---:|---:|---:|---:|---:|---|
| Open R (thin runs + p) | 26,567,581 | 755,021 | 2,668,970 | 827,858 | 1,708,133 | 233/233 = cost map |
| thin-run heads + p | 14,386,596 | 4,289,868 | 18,316,535 | 5,951,374 | 1,210,227 | map_ok 233/233 |
| all run heads + p | 15,141,611 | 4,289,868 | 19,169,201 | 6,505,339 | 1,221,313 | map_ok 233/233 |

Eliminating the thin non-head rows costs 4.43 Rauzy steps per new strip: each step removes at most the
smaller of two tiny widths.

## Charged budget (x1 ms, 233 blocks; `price.py` -> `out/price.txt`)
Prices are from map/prices.md: s3 stage table (pf: chase 38.07 ms = 1.433 ns/m; spell_settle 60.43 with
weights 0.493 m + 0.267 long; wiring 8.99; elimination 11.00 ns/step; elim_construct 11.69 ns/strip; seal
11.68 ns/band; band wiring 3.76 ns; i9 10T floors: step 5.33, strip 7.79, band 5.92, chase 0.933) and s4 10T
primitives (mlp_l1 0.67 i9p:4954, mlp_l2 1.33 :4961, mlp_l3 4.45 :4968, wire_row 0.214 :5075, le64 1.02 :5004,
chunk32 0.017 :4989, long_exit 14.11 :4982, long visit 9.43 release-prices:43, rank512 5.07 catalogue).
Budgets: Runs->Output pf 180.85, Links->Output pf 90.61 / direct 159.89, bars 8.05 / 10.58; DE:134 c* = 0.424.
The holes.py copies() replica reproduces T_twin_text exactly (25.06 / 9.62 / 15.44 / -21.13), asserted.

| route | body (charged) | vs | verdict |
|---|---|---|---|
| A pointwise over n | n x mlp_l2 1.33 + floors = 292.5 (structure >= 2r words > 256 KiB L2, so L2 is optimistic); at the i9 10T chase floor 0.933: 209.3 | 180.85 | STOP |
| B run merging | n-level = explicit LF table 2.15 ns/row 1T = 451 (prices s0); R-level = Open's own per-byte thin queues (pass 1), cycle still chased: no new body, saving 0 | - | STOP |
| C psiR via ascending runs | per tour step rank512 5.07 vs Open's hop + wire 1.771: +87.6 added | 0 | STOP |
| D rigid quotient | impossible on 233/233 single cycles (T1); periodic = fallback | - | IMPOSSIBILITY |
| E1 head recurrence, one seed | >= r - 1 head ops = 1.000 per run-start sample (T2) | c* 0.424 | STOP |
| E3 thin-head tour | saving <= 39.9 (chase + wiring + spell per visit + long weight); added >= 292.6 at pf prices, >= 141.3 at i9 10T floors (3.5x) | saving | STOP |
| E3 all-head tour | saving <= 37.7; added >= 310.5 pf, >= 149.1 floors (4.0x) | saving | STOP |
| F lockstep walk | 1.000 m ops x 1.433 (38.1) + n arc-buffer appends x 0.67 (140.5) + stitch 1.284 r x 1.433 (27.9) + floors 13.65 = 220.1 | 180.85 | STOP |
| G1 n-cycle copies | n row->time writes (3.6 MB/block table, L3) x 4.45 + 0.607 m literals x 1.33 + copies (3 hops + le64) + floors = 986.2; even at the inadmissible L1 price: 193.5 | 180.85 | STOP |
| G2 tour copies, pf | saved 38.62, added 20.03; full charge extra 64.46 -> net -45.87; refined copy charge (measured distances, L1/L2/L3 + long-visit) extra 36.24 -> -17.65; plus oracle tests -> -6.28 | bar 8.05 | STOP |
| G2 tour copies, direct | saved 51.89, added 21.15; full -33.72; refined -5.51; refined + oracle tests +5.86 | bar 10.58 | STOP |

Conditional allowances (labelled, all optimistic). A and F price ops at L1/L2 or chase-hop rates although
their structures exceed L2. F's arc appends use the L1 scatter price. G2's "oracle tests" variant gathers only
partners already visited, which presumes the scheduling knowledge it would have to buy. G2 charges the
per-visit co-travel bits for 32 offsets as one wire_row, as holes.py does for twins. Run decoding/pass 1 is
uncharged in A, F and G1. Each route stops even with every one of these allowances applied.

## Verdict
**IMPOSSIBILITY (scoped): no route in the compressed-permutation family produces the cycle, or long segments
of it, below Open's cost on this corpus.**
- Scope: mechanisms that represent LF, psi, psiR, Q, G or LF_H by runs and produce the cycle by any of:
  pointwise evaluation; merging; a rigid run-level quotient; run-level time recurrences (one or many
  seeds, or induction onto heads); grouped interval ops; or translated copies with free resumes.
- What is proved: T1 (no quotient for a single cycle; periodic = primitive root), T2 (one seed: no
  speedup), L1 (translated copies: literals = pieces - coincidences).
- What is measured: the cycle orders are incompressible (strict runs n - 82, m - 196). The best schedule needs
  1.000 m interval ops. The head tour needs 15.6M extra Rauzy steps. Tour copies need P_1 = 0.540 m literal
  visits + 0.082 m copies, and their charge exceeds the 0.46 m visits they save (best case +5.86 ms on direct
  with an oracle, below the 10.58 bar; pf -6.28).
- Outside scope: copies whose resume rows are non-local (text LZ77/lex-parse, band-itinerary LZ: 8.04M
  phrases). Those are the phrase-end-rank obstruction (BRIEF s4) and belong to other lanes.

**Single most informative next step:** feed L1 into the rounds/R1/visit-lower-bound lane. Combine "free-resume
copy decoders pay >= P literal steps (P_1 = 0.540 m)" with P5's "every non-translated copy end needs one
non-local rank" into a two-term lower bound for every copy decoder, and check it on the LZ77 and
band-itinerary parses. That bound is the r-parameterised visit floor the literature map lists as unpublished
(s3 item 4) and the ledger lists as open (UNTESTED 14). It would close the copy families' free-resume half
rigorously, leaving only non-local resume acquisition.

## Replay (from `research/inversion-discovery/rounds/R1/compressed-permutation-ops/`; outputs append, so delete first)
```sh
rm -f out/census233.jsonl out/seg_s12.jsonl out/tlzR233.jsonl out/elim_*233.jsonl
python3 runs_census.py out/census233.jsonl $(cat out/all.ids)          # ~1 min
python3 agg_census.py out/census233.jsonl > out/census233.summary.txt
python3 segments.py out/seg_s12.jsonl 64 $(cat out/s12.ids)            # ~45 s (lockstep + TLZ n/R)
python3 tlz_R233.py out/tlzR233.jsonl $(cat out/all.ids)               # ~30 s
python3 tlz_srcdist.py $(cat out/s12.ids) > out/tlz_srcdist_s12.txt
python3 elim_fast.py out/elim_open233.jsonl open $(cat out/all.ids)    # validates vs block-costs.tsv
python3 elim_fast.py out/elim_thinheads233.jsonl thinheads $(cat out/all.ids)   # ~1 min
python3 elim_fast.py out/elim_allheads233.jsonl allheads $(cat out/all.ids)     # ~1 min
python3 price.py                                                       # out/price.txt (asserts the holes.py replica)
~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean lean/CompressedPermutation.lean   # no output = checked
```
Note: before the final runs, phrases were capped at the end of the parsed cycle (`greedy`, `tlz_R233.py`).
The pre-fix run crashed on the 52nd id (block 91) and was discarded.

# R6 a-ind-census: how much partial induction fixes the head order (pi_H, d)?

Status: FINAL (2026-12-24, worker R6 "a-ind-census"). Build-free (Python 3 + numpy on the captures, core Lean).
Scripts and raw outputs: `rounds/R6/a-ind-census/`. sa, lcp, T, isa are ANALYSIS ORACLES (counting, verification).

**Verdict: STOP (scoped).** A-IND is false as a count premise for non-interval, head-aware cell-step orders:
(pi_H, d) is fixed after 0.5586 r steps on x1 (exact, 233/233 blocks verified). Full induction at the floor
order needs 1.2203 r. A-IND holds for every interval order (right end, left end, two-sided, Zorich): IMPOSSIBILITY
at all three thresholds. Priced end to end, the reopened route fails on every order found, even at floors:
63.88 ms against 36.28 ms (pf), 51.98 ms (cap) and 61.48 ms (direct). The model-M lower bound reopens nothing on
pf (45.64 > 36.28 at floors). It leaves cap and direct open only for a schedule nobody has found, run at the
right-end kernel floor with no control cost. Applying the P9.3/P10.2 realisation to the gather allowance closes
both: positions alone cost >= 54.8 ms. Plausible saving: 0.

## Question
RANKING-1 W1/U5 and RANKING-2 W3-2 observe that copy routes need only (pi_H, d), the next head in text order and
the Phi-stretch lengths, not a completed induction. A-IND (lex-phrase-starts) assumes that fixing (pi_H, d) costs
as much as the full r-run induction at the floor order (1.2203 r x 4.91 + route-I rest 21.39 = 112.11 ms).
Changed premise: partial induction stops per phrase once (pi_H, d) is fixed. The rankers' rule: above 0.827 r the
window closes for pf, the cap and direct; at or below 0.488 r pf reopens; between 0.488 r and 0.70 r only the cap
reopens. The task also asks for the cheapest order, a lower bound, and an end-to-end price if anything reopens.

## Mechanism or bound (exact)
Conventions (R1): psi = LF^-1 on rows; H = run heads (row 0 included); A = LF(H) = F-piece starts. The r-run
exchange has top letters = runs and bottom letters = their F-images. pi_H is the first-return map of psi to H, and
d is its return time, so its orbit segments are the r Phi-stretches and sum d = n. d(h) = 1 iff h is in A
(0.7797 r stretches are free unit paths).

1. **Fixation lemma.** Take any schedule of induction steps with residual row set X_s. The stretch of head h is
   readable from the step-s state (h and pi_H(h) on one excursion, with marks) iff none of its interior rows
   psi^1(h)..psi^{d-1}(h) is in X_s. Interior rows at offset >= 1 of an excursion are non-residual.
   Rigidity: in an induced piece, only the leftmost point's excursion can meet a head at offset >= 1, because for
   z-1, z in one piece, psi^j(z) is not a head for 1 <= j <= return time. The stretch therefore sits on one marked
   excursion. Every non-head row is interior to exactly one stretch, so **all of (pi_H, d) is fixed iff X_s is a
   subset of H**. The stopping rule needs only rank-space data (the head bitmap), so no oracle is involved.
2. **Interval orders (right end, left end, two-sided, Zorich): A-IND holds.** The residual set is an interval.
   Fixation needs it inside one block of consecutive heads, of length B <= 1,874 (x1 sum over blocks 31,881). Each
   step, or each Zorich batch, removes at most one piece. So steps >= P0 - B (Cost.lean:350 form; Lean
   `interval_bound`), and x1 >= 15,109,721 = 0.9979 r > 0.827 r.
3. **Cell-step orders (MONODROMY Geo: one right-handed Rauzy step at any coincidence; rows never renumbered).**
   A step removes exactly one overlay cell [c - mu, c), the last mu rows of the shorter letter. It splits at most
   one overlay cell, at the landing p. Cells always lie inside one original run, because top intervals only
   shrink or relocate inside earlier top intervals. Potential Phi = #overlay cells holding a needed row
   (needed = non-head). Phi falls by exactly 1 on an eligible step. It rises by 1 when the landing splits a
   needed cell into two needed parts, which happens iff p is no boundary and p-1 is no head (a two-bit test).
   A step on a head-only cell leaves Phi unchanged. Hence **steps = N2 + C1 + F + F_split** for every schedule
   (verified to the step on 233 blocks), and **steps >= Phi0 = N2** (Lean `potential_bound`).
4. **Model-M bound (R4 junction lemma, `JunctionBound.distinct_bigrams_le_nodes`).** The output words are the
   stretch itineraries over F-piece atoms. The bigram at an interior row y is the overlay cell (run(y), Fpiece(y)).
   So every interval-composition construction of (pi_H, d) needs >= **N2 = 6,639,422 = 0.4385 r** compositions on
   x1. Route I needs SA samples at H and at Tails (Lemma Q: sources are tail samples). The cheapest composition
   target is then R = H u Tails, with junctions only at rows that are neither head nor tail:
   **N2T = 4,745,002 = 0.3134 r**. Cross-checks: |H u A| - 1 = 1.2203 r reproduces the stops-ledger floor, and
   N2, N2T equal brute-force distinct (run, F-piece) pairs on every block.
5. **Cheapest order found: tfx_d** ("target-reducing first, then largest eligible cell, directed forced steps").
   - Only cells holding a needed row are stepped. Phi-exact steps come first (landing on a boundary, or p-1 a head).
     Otherwise the largest eligible cell goes next.
   - With no eligible coincidence left, the order steps the coincidence that shrinks, from its right end, the
     interval holding a needed row.
   - x1 result: **8,458,185 steps = 0.5586 r = 1.274 N2**. C1 = 0.1201 r Phi-raising splits; F = 523 head-only steps,
     427 of which split a needed cell.
   - Other orders, pooled over 8 blocks (/r): head-aware rightmost (tr) 0.874; largest eligible (tl) 0.715;
     free-first rightmost (tfr) 0.688; free-first largest with naive forced steps (tfl) 0.611; tfs_d 0.548;
     tfxs_d 0.544; tfx_d 0.537; two-phase R-then-H 0.537.
   - Naive forced rules fail badly: tfl spends 24.5K head-only steps on block 359 (1.064 r against 0.559 r)
     because two letters lock 3 needed rows.
6. **Could a smarter order go lower?** At most to N2 for target H; C1 is the whole gap. For target R the floor is
   N2T in model M. Right-handed cell steps remove a letter's rows from its right end, so a run's interior rows can
   leave only after its tail has left or been split off. R-first schedules stall at 0.208 r, and the two-phase
   total (0.5371 r) matches the H schedule (0.5373 r, 8 blocks; tails-only run on block 47: 1.265 r).
   Approaching N2T would need two-sided cell steps, which were not explored.
7. **Fixation curves** (share of d >= 2 stretches fixed; d = 1 stretches are free):

| order | at 0.488 r | at 0.70 r | at 0.827 r | all fixed |
|---|---:|---:|---:|---:|
| right end, Rauzy steps (8 blocks) | 0.190 | 0.244 | 0.301 | 1.7745 r (= end of induction, per block 1.68-1.89) |
| right end, Zorich steps (8 blocks) | 0.19-0.26 | 0.28-0.37 | 0.35-0.41 | 1.1696 r (all batches) |
| free-first largest, full (fl, 8 blocks) | 0.162 | 0.254 | 0.319 | 1.280 r |
| head-aware tfx_d (233 blocks) | 0.783 | 0.997 | 1.000 | 0.5586 r (per block 0.166-0.771, median 0.577) |

Per block, tfx_d is <= 0.488 r on 31 blocks and > 0.70 r on 2; none exceeds 0.827 r. On text share, right end has
fixed only 7.2% of the text at 0.488 r; tfx_d has fixed 41%.

## Exactness
- Proofs: the fixation lemma and Phi accounting are above. Both counting steps are checked in core Lean
  (`a-ind-census/lean/Potential.lean`: `potential_bound`, `interval_bound`; LEAN_OK).
- The junction bound is R4's Lean-checked lemma.
- Measured identity: steps - N2 - C1 - F = 427 summed over 233 blocks, equal to the forced steps that split, and
  0 on every block without forced steps.
- Verification, 233/233 blocks for tfx_d and 8 blocks for every other order:
  - the residual set lies inside H;
  - for every residual letter, LF^len maps its domain onto its image (sa arithmetic mod n);
  - each image is the previous residual point in text order (exact first return);
  - the domain and image sets agree;
  - full schedules match word hash to text hash (geo.py).
  Removed heads and tails are marks on their excursions, and their (pi_H, d) follow from the marked words.
- Counterexamples: naive forced rules (block 359); the right-handed lock for target R (block 47, 1.265 r). Neither
  breaks exactness; both break cost.
- Primary row: p is the origin of positions. Keep p residual (one extra kept point); the prefix sums along the
  cycle start at p.
- Malformed input: the cycle from p must close after exactly n (sum of d). Otherwise reject, as Open's
  return-to-p check does. The induction terminates on any input because every step removes a cell.
- Periodic blocks: none of the 233 is periodic. The R1 contract applies (gcd reduction to the primitive root).
- RLE1 seams and CRC: downstream over the decoded output, unchanged (as in lex-phrase-starts).

## Counts (block ids, commands, raw outputs in `rounds/R6/a-ind-census/`)
Blocks: fit 41, 47, 95, 134 and held-out 263, 341, 359, 387 for every order. All 233 (fit 117 / held-out 116) for
census.py and tfx_d, run in batches of 8, each under 115 s.

| x1 quantity | value | /r |
|---|---:|---:|
| r; n | 15,141,602; 209,697,662 | |
| d = 1 stretches = |H & A| | | 0.7797 |
| |H u A| (full-induction floor + 1) | 18,477,701 | 1.2203 |
| N2 (model-M bound, target H) | 6,639,422 | 0.4385 (fit 0.4256 / held 0.4516; per block 0.155-0.559) |
| N2T (model-M bound, target H u Tails) | 4,745,002 | 0.3134 |
| best found tfx_d (target H) | 8,458,185 | 0.5586 (fit 0.5450 / held 0.5725) |
| interval-order bound r - sum maxblk | 15,109,721 | 0.9979 |
| right end, 8 blocks (Rauzy / Zorich) | | 1.7745 / 1.1696 |
| |H u Tails| (positions needed) | 19,431,464 | 1.2833 |

Raw outputs:
- `census8.jsonl`, `census_all.jsonl`
- `geo8.jsonl` (right, fl, tfl, tfr, tl, tr)
- `rightend8.jsonl` (Zorich)
- `geo2_8.jsonl` (tfx_d, tfs_d, tfxs_d)
- `tfx_all.jsonl` (233 blocks)
- `tails2_8.jsonl`, `tails47.jsonl`
- `replay_check.jsonl`
- `arith.out`

Diagnostics: diag359.py, diag2.py, diag3.py.

## Charged budget (x1; prices from map/prices.md section 4 unless noted)
Acquisition budgets (rankers): pf 57.67 - 21.39 = 36.28; cap A_10 85.07 - front 11.70 - 21.39 = 51.98; direct
82.87 - 21.39 = 61.48 ms. At 4.91 ns these are 0.488 r, 0.699 r and 0.827 r.

Necessary charges beyond the rankers' steps:
- **Positions at H u Tails.** Lemma P turns (pi_H, d) into head SA samples only by prefix sums along the cycle.
  Lemma Q needs tail samples for the sources. In RS each element costs >= 1 value-dependent gather (ruling-set list
  ranking plus mark readout): 19,431,464 x 1.15 (rand_hop_mlp_open_l2 1T, i9p:4961) = **22.35 ms**.
  - CONDITIONAL allowance: the per-block footprint is >= 12 B x 65K ≈ 780 KB, more than the 256 KiB L2. At
    rand_hop_mlp_open_l3 10T (i9p:4968) the charge is 86.47 ms.
- **Steps** at the elimination-kernel floor, 4.91 ns 1T (5.33 10T; i9f:162).
  - CONDITIONAL allowance: it prices a dynamic head-aware selection at the right-end kernel's floor.

| construction (steps) | steps ms | + positions | total | pf / cap / direct margin |
|---|---:|---:|---:|---|
| interval-order bound 0.9979 r | 74.19 | 22.35 | 96.53 | -60.25 / -44.55 / -35.05 IMPOSSIBLE |
| right end 1.812 r (ledger); Zorich 1.1696 r | 134.71; 86.95 | 22.35 | 157.06; 109.30 | IMPOSSIBLE |
| full floor 1.2203 r (A-IND as stated) | 90.73 | 22.35 | 113.07 | IMPOSSIBLE |
| **best found tfx_d 0.5586 r** | 41.53 | 22.35 | **63.88** | -27.60 / -11.90 / -2.40 excluded at floors |
| bound N2 0.4385 r (target H) | 32.60 | 22.35 | 54.95 | -18.67 / -2.97 / +6.53 |
| bound N2T 0.3134 r (target H u Tails) | 23.30 | 22.35 | 45.64 | -9.36 / +6.34 / +15.84 |
| same, + 3 L2-MLP probes/step control (3 x 1.15) | 39.67 | 22.35 | 62.01 | -25.73 / -10.03 / -0.53 |

Allowed per step, all-in, at N2T: pf 2.94, cap 6.25, direct 8.25 ns. At the best found count: 1.65, 3.50 and 4.63 ns,
all below the 4.91 floor. A cap reopen at floors needs a target-R schedule of <= 6,035,400 steps (1.272 N2T) at zero
control. Direct needs <= 7,970,227 steps (1.680 N2T). No such schedule was found: target-R right-handed schedules
stall, and the best found for R is the H schedule.

P9/P10 realisation, applied as required:
- **Gather allowance.** The positions charge prices a chase event at one MLP hop.
  - P9.3's realised AVX2 gather floor is 2.82-2.88 ns/lookup (VM, reject-only). It gives >= 19.43M x 2.82 =
    54.8 ms for positions alone. That exceeds the cap's 51.98 with zero steps, and it leaves direct 6.1 ms for
    >= 4.745M steps, i.e. 1.29 ns/step, below the 4.91 floor.
  - P10.2 (~6 ns per serial own lookup) is worse.
- **Step allowance.** A head-aware order needs data-dependent selection at every step: a ready stack or heap,
  waiting lists keyed by landing row, and coincidence tests at 3 fresh points.
  - P10.2 measures about 15-20 ns per data-dependent control start.
  - MONODROMY's census measures free-first orders at 159.6-831 ns/step against right end's 24.6 ns/step on the
    same VM, at least +135 ns/step. Its own reopen bar is +4.9 ns.
  - Even the minimal 3-probe charge above excludes cap and direct at the N2T bound.

## Verdict
**STOP (scoped).** Sub-results:
- (i) **IMPOSSIBILITY, interval orders**: right end, left end, two-sided and Zorich need >= 0.9979 r (measured right
  end 1.7745 r, Zorich 1.1696 r). The window closes for pf, the cap and direct, so A-IND holds for this class.
- (ii) **A-IND is false for non-interval head-aware cell-step orders**: 0.5586 r on x1 (exact), against
  >= 1.2203 r. Model-M lower bounds: 0.4385 r (target H) and 0.3134 r (target H u Tails). On count alone, the
  rankers' rule would reopen only the cap.
- (iii) **IMPOSSIBILITY for pf** across model-M composition constructions, conditional only on the RS
  one-gather-per-sample access rule: 45.64 > 36.28 at the N2T bound, floors and the L2 allowance.
- (iv) **Cap and direct**: excluded for every order found even at floors (63.88 ms). They stay open at floors only
  for a schedule within 1.27 N2T (cap) or 1.68 N2T (direct), unfound, at zero control. The P9.3/P10.2 and
  MONODROMY realisation rejects them: positions alone cost >= 54.8 ms, and control costs >= +135 ns/step measured
  on the VM.

Scope: RS (lex-phrase-starts), with every IET-induction or composition source of (pi_H, d) feeding route I's
rest.

Changed premise against the stops ledger A (gap contraction, right end on the gap IET, 1.413 r): an oracle-free
stopping rule plus non-interval orders. That premise wins on count and loses on positions and control. Reopen
conditions:
- a source of text order and positions at H u Tails below one gather per sample;
- or a head-aware schedule that realises <= 6.25 ns/step all-in at <= 1.27 N2T with positions <= 22.35 ms.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R6/a-ind-census
python3 census.py 41 47 95 134 263 341 359 387 > census8.jsonl
ids=($(cat all_ids.txt)); for ((k=0;k<${#ids[@]};k+=8)); do python3 census.py ${ids[@]:k:8}; done > census_all.jsonl
python3 geo.py right,fl,tfl,tfr,tl,tr 41 47 95 134 > geo8a.jsonl; python3 geo.py right,fl,tfl,tfr,tl,tr 263 341 359 387 > geo8b.jsonl
python3 rightend.py 41 47 95 134 263 341 359 387 > rightend8.jsonl
python3 geo2.py tfx_d,tfs_d,tfxs_d 41 47 95 134 > geo2a.jsonl; python3 geo2.py tfx_d,tfs_d,tfxs_d 263 341 359 387 > geo2b.jsonl
for ((k=0;k<${#ids[@]};k+=8)); do python3 geo2.py tfx_d ${ids[@]:k:8}; done > tfx_all.jsonl      # ~190 s total
python3 geo2.py --tails2 tfx_d 41 47 95 134 263 341 359 387 > tails2_8.jsonl
python3 geo2.py --tails tfx_d 47 > tails47.jsonl
python3 arith.py > arith.out
~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean lean/Potential.lean
```

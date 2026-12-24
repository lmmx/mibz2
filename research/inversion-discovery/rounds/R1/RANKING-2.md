# R1 independent ranking 2 of 2 (skeptical lens)

Status: FINAL (2026-12-24). All 13 R1 candidate files and 13 checks read. Build-free. Own scripts and raw outputs
are in `rounds/R1/RANKING-2/`. Ranker 1 was not read, to keep the ranking independent.

**Verdict: native lane NONE.** No R1 mechanism is genuinely viable once two things are done consistently. The
map's own composition-overlap haircut is applied to the 3% bar, and the unpriced information that the
near-survivors assume is charged. Mechanisms nearest the bar: literal-streaks (+1.64 ms over the haircut bar,
but only at floor-of-floor prices) and orbit lazy claims (+0.58 ms at zero per-step overhead, after a long-share
correction measured here). Evidence that would change the verdict is under "Lane decision".

## Question
Rank the 13 R1 candidates by plausible whole-call saving, paid construction cost and uncertainty. Recompute the
decisive arithmetic of at least the top three. Choose at most two mechanisms for the native lane, or none, with
the evidence that would change that. List untested premises and wave-2 seeds.

## Conventions used here
- All figures are ms x1 on par_fused (pf) unless marked direct (di). Bars: 8.052 pf / 10.58 di (holes-output.txt).
- **Haircut bar (labelled conditional).** research/cost-map/plan.py:51 sets COMPOSITION_OVERLAP_ALPHA = 0.1641.
  plan.py:895-930 applies it to the gross wall saving whenever at least 2 top-level stages improve, or 1 improves
  and 1 is added. Chase and spelling are separate top-level stages; TOP_LEVEL_STAGE merges only the elimination
  sub-stages. So every visit-removal add-on is "composed".
  - map/prices.md:15-16 already applies the haircut to the 10 GB/s requirement: 69.74 = 58.29 / 0.8359.
  - The holes.py bar budgets do not apply it.
  - The consistent naive requirement for a composed change is therefore 8.052 / 0.8359 = **9.63 ms pf** and
    10.58 / 0.8359 = **12.66 ms di**.
  - Both bars are quoted below. A mechanism that clears 8.05 but not 9.63 is CONDITIONAL on plan.py not being
    the acceptance pricer.
- "Plausible saving": my best point estimate of the naive whole-call net saving. It uses applicable cited prices
  and the optimistic end of the candidate's own itemised ranges, after my corrections. Information with no
  constructor is valued at 0.

## Recomputations (decisive arithmetic)
Scripts: `RANKING-2/recompute.py` -> `recompute.out`, `RANKING-2/lazy_long.py` -> `lazy_long.jsonl` (13 blocks),
`RANKING-2/sum_lazy.py` -> `sum_lazy.out`.

### 1. orbit-ruling-sets, lazy claim L=8: the long share was assumed, and is half the assumption
- price.py:45 credits skipped long visits as 10% of U ("skipped-long share not recorded for lazy"). Each one is
  worth 9.45 ns extra (price.py:6, long spell 0.267 x 60.427 / L).
- I counted the share with the candidate's own `ors.prep` and strand walk, on the candidate's 13 blocks
  (1, 35, 40, 61, 101, 120, 194, 240, 268, 305, 321, 367, 399; m 1,498,974). The selection matches the candidate's
  r12.jsonl exactly: U/m 0.2622 at L=8, and the all-strand twin fraction is 0.4628.
  - The all-strand long share is 0.0928, which confirms the candidate's "mix 9.3%".
  - The skipped members at steps k >= L are shorter: long share **0.0491 (L=4), 0.0507 (L=8), 0.0568 (L=16)**.
- Value correction at L=8: (0.0507 - 0.10) x 0.2622 x m x 9.45 ns = **-3.25 ms**. At L=16 it is -2.31 ms.

| row (orbit-ruling-sets.md:142-145) | margin over 8.05, as filed | corrected | net at c_t = 0 | c_t break-even (8.05 bar) | c_t break-even (9.63 haircut bar) |
|---|---:|---:|---:|---:|---:|
| L=8 favourable | +7.70 | +4.45 | 12.50 | 0.227 ns | 0.146 ns |
| L=8 honest, hot scratch | +5.41 | **+2.16** | 10.21 | 0.110 ns | **0.030 ns** |
| L=8 honest, DRAM scratch | +2.54 | **-0.71** | 7.34 | fails at 0 | fails at 0 |
| L=16 honest | +0.32 | -1.99 | 6.06 | fails at 0 | fails at 0 |

- c_t is the uncharged per-walked-step cost of carrying the strand count and testing for a partner claim
  (19.60M walked steps x1). One extra uop per step is already about 0.05 ns. A claim-flag load at the L1 price
  (0.67) is 22x over the haircut break-even.
- **Verdict for the sub-variant: STOP (price, scoped to L in {4, 8, 16}).** The R1 check's "<= 0.28 ns/step, at
  most about 13.5 ms" corrects to <= 0.11 ns, or <= 0.03 ns under the haircut, and at most 10.2 ms.
  R4 feasibility-envelope section G carries "lazy claims <= 13.5" into its lever sum, which should read <= 10.2.

### 2. literal-streaks: the price stop holds under the haircut; only the floor-of-floors assignment survives
- Credit: 5,980,130 removed rows (my re-sum of `skipwire4_K2_W2_all.jsonl`; all 233 blocks replay_ok) x 2.554 ns
  (optimistic, chase 1.433 + per-row spell share 1.121) = 15.27 ms. The pessimistic credit is 2.392 ns = 14.30 ms.
- Nets:

| assignment | construction | net | vs 8.05 | vs 9.63 |
|---|---:|---:|---:|---:|
| itemised optimistic | 10.36 | +4.91 | -3.14 | -4.72 |
| itemised pessimistic | 26.89 | -12.59 | -20.64 | -22.22 |
| CA4 (merge at cmp8 0.175, per-run at psum, 1.5 ns composite allocator) | ~4.0 | +11.27 | +3.22 | +1.64 |
| CA4, pessimistic credit | ~4.0 | +10.30 | +2.25 | +0.67 |

- Allowed construction for the haircut bar: **5.64 ms = 0.94 ns per removed row**. The pessimistic credit gives
  4.67 ms = 0.78 ns. Without the haircut the allowance is 7.22 ms (the check's figure).
- The native lanes P9 and P10 realised 1.32-1.8x the floors (MANIFEST, principal/notes.md P9/P10). At 1.32x, CA4
  is about 5.3 ms, leaving +0.4 / -0.6 ms against the haircut bar. That is a coin flip around zero.
- Memory traffic checked: J_side 4 B writes per pre-pass row and 4 B reads per literal row are priced
  (literal-streaks.md itemised rows). No hidden oracle: dead rows come from runs, Q and strip images, and the
  replay is exact.
- **Verdict: STOP (price-parked).** Reopen test: an i9-measured fused construction <= 5.64 ms x1.

### 3. oracle-price-list row 1 (full left-to-right copy parse from runs + p): an allowance with no constructor
- The checker's K = 47.15 gives A_max = 180.85 - 47.15 = 133.70 ms = **8.83 ns per maximal run**, 22.96 ns per
  phrase. The haircut bar gives 132.12 ms = 8.73 ns per run. A_10 = 119.16 - 47.15 = **72.01 ms = 4.76 ns per run**.
  Across the checker's K range 38.0-54.1, A_max is 142.85-126.75 and A_10 is 81.16-65.06.
- The cost of touching the runs inside A alone: 4.48 ms (psum 0.296 ns x r), 13.02 ms (pass1_thin_run 0.86 x r),
  33.39 ms (the pass1 stage, 2.046 ns per MTF record).
- R4 feasibility-envelope (lines 7, 68, 253, 287, 313, 344) still uses the uncorrected 85.07 ms = 5.62 ns per run.
  The corrected 10 GB/s allowance is **72.0 ms (range 65.0-81.2) = 4.76 ns per run**.
- R4's cheapest known member is bookkeeping-free S_B stepping. Its body lower bound is 127.9 = 119.16 + 8.7
  (feasibility-envelope.md:265-280), which leaves acquisition A >= 127.9 - 34.09 = 93.8. That bound has
  navigation at floors, a 12.37 ms front lower bound (pass1_thin_run x thin runs), and free sources. The
  construction of R(L) is uncharged.
  - It is below A_max, so it does not exclude the class at the bar.
  - My estimate charges the checker's K (+13.06) and a realised front that builds a retained set (Open's
    Runs->Links 90.24 in place of 12.37, +77.87). That gives a body of about 218.8 > 180.85 and A of about
    171.7 > 133.70.
  - So S_B passes the bar only if R(L) and the thin-run ranks are built for <= 52.3 ms and navigated at
    1.0x floors. Pass 1 alone is 21.9-33.4 ms. This is an estimate, not a bound.
- Hidden free information still unpriced for any member of the class:
  - text-order delivery of records, since the time order is the inversion's output;
  - walk-exactness on multi-cycle psi (oracle check, rule 5).
- **Verdict: CONDITIONAL class, no mechanism.** It is the only R1 object with a large allowance, and nothing
  known is near it.

### 4. kempa-lz: the check's "narrow open point" is an arithmetic artefact. Firm STOP.
- The check's ~158 ms "would pass if each step costs <= 1.76 ns" omits three things:
  - the K_tau label writes (11.86 ms);
  - the fused settle 14.50 (it used CRC 10.09);
  - discovery at the candidate's admissible streaming price 2.90 (it used the L2-MLP gather 1.33).
- Recomputed from the K233 tables at tau=4 (K 22.81M, 52.42M steps):
  - **Walk break-even:** 0.85 ns per step (0.82 under the haircut) with the full non-walk work at the stream
    price. With L2-MLP discovery it is 1.53 ns (1.50).
  - **Body at the 1.33 walk price:** 206.1 / 170.3 ms.
- At tau 3 the break-evens are 0.61 / 1.07 ns, and at tau 2 they are 0.31 / 0.58 ns.
- Even a free-decoding, L2-resident Psi^tau fails at admissible discovery, so the mark-offset lanes argument (MLP
  across lanes) cannot rescue it. The binding term is K_tau discovery plus labels, not the single chain.

### 5. lyndon-cycle-splitting C-thin: the predictor budget was the whole net, not the margin
- Oracle (greedy4) net: 10.97 ms (s = 11, 1,066 groups per 8 blocks) to 12.01 ms (s = 0, 1,596 groups). The
  scale is 25.56 (8-block m 1,039,298).
- Room for selection: 2.91-3.96 ms over the 8.05 bar, which is **1.08-1.47 ns per thin group**, or 0.82-1.12 ns
  per w >= 2 thin run (3.53M x1). Under the haircut bar it is **0.49-0.88 ns per group** (0.38-0.67 per thin
  run), below one interval step at 1.43.
- The check's "about 4 ns per thin run" is 0.43 ms per 8 blocks / 105k, which is the whole net with zero margin.
  R4 lyndon-thin-predictor independently corrected this to 1.16-1.68 ns, and found realised run-only predictors
  give C-thin <= 0 ms.
- **Verdict: STOP.**

### 6. group-motion-lcp V5-D: fails under the haircut even with a free parse
- With A1 free:
  - pf: net 6.83 (-1.22 against the bar, -2.80 under the haircut);
  - direct: net 11.21 (+0.63, -1.45);
  - direct upper estimate: 12.30 (+1.72, -0.36).
- The A1 residual (leader D-ranks, 36,642 groups) is the phrase-rank obstruction itself, and the check estimates
  it at 17-50 ns per group.
- **Verdict: STOP in both modes.**

### 7. Spot checks of the other bounds
- **periodicity Q2.** The loosest bound (every thin copyable row, 5.00% of m, at 6.807 ns, jumps and detection
  free) is 0.05 x m x 6.807 = 9.04 ms. That is above 8.05 but **below the 9.63 haircut bar**, so the STOP is
  strengthened. The Q1 gcd contract (~0.001 ms) is mandatory exactness, not a saving.
- **phrase-end-ranks.** 13.07M forced selects x 1.33 = 17.38 ms against 11.07. Passing would need <= 8.32M forced
  selects (0.550 r). Confirmed.
- **visit-lower-bound.** 121.6M visits x (0.9326 + 0.2151) = 139.6 ms; the chase floor alone is 113.4. Confirmed.
- **sadic-grammar, cut-orbit, compressed-permutation-ops, cylinder-copies.** These are cost stops at margins of 2
  ms or more after the checks' corrections. Their best passing cells all assume bookkeeping, registration or
  scheduling knowledge for free:
  - cut-orbit FLOOR +6.12 assumes #283's bookkeeping is free;
  - compressed-permutation-ops G2 "oracle tests" (-6.28 pf / +5.86 di) presume the partner schedule;
  - cylinder-copies +7.84 needs zero registration on the realisable set.
  None of them clears 9.63 / 12.66.

## Corrections for the principal (cross-file; I did not edit these files)
1. holes.py bar budgets omit the 0.1641 haircut that map/prices.md:16 applies to the 10 GB/s requirement. Any
   composed add-on needs 9.63 pf / 12.66 di naive.
2. orbit lazy claims: the skipped-long share is 0.0507, not 0.10. This is -3.25 ms. The ceiling is 10.2, not 13.5
   (this also affects R4 feasibility-envelope section G). The DRAM-scratch row turns negative.
3. oracle-price-list allowance: R4 feasibility-envelope's F2 figures (85.07 ms, 5.62 ns per run) predate the R1
   check's K correction. They should be 72.0 ms (65.0-81.2) and 4.76 ns per run.
4. lyndon C-thin check: the predictor budget should be 1.08-1.47 ns per group (bar) or 0.49-0.88 ns (haircut),
   not 4 ns per run.
5. kempa-lz check: the ~158 ms / 1.76 ns open point is withdrawn by the arithmetic in section 4.

## Ranking (plausible naive net, ms x1 pf unless marked)

| # | slug | plausible saving | paid construction | ceiling and what bounds it | uncertainty | lane |
|---|---|---:|---:|---|---|---|
| 1 | literal-streaks | +4.91 | 10.36 | CA4 floors +11.27; needs construction <= 5.64 (haircut) | medium-high: price assignment; realised/floor factor decides the sign | no |
| 2 | orbit-ruling-sets (lazy claim L=8) | +5.1 at c_t 0.26 | 7.4 claims + 19.6M x c_t | 10.21 at c_t = 0 (hot); structural rulers STOP (42.21 < 69.74; 97.53 > 90.61) | high: c_t unmeasured, must be <= 0.03 ns (haircut) | no |
| 3 | periodicity-cyclic | +0.5 (Q2) | 0.001 (Q1 contract) | Q2 ceiling 0.975; loosest bound 9.04 < 9.63 | low | no (Q1 is a mandatory contract for any lane) |
| 4 | lyndon-cycle-splitting | 0 | >= 1.6 (group construct + elimination) + selection | 10.97-12.01 with free oracle selection | low (R4 predictors realise <= 0) | no |
| 5 | group-motion-lcp | 0 | 8.39 | 6.83 pf / 11.21 di with A1 free; both < haircut bar | low | no |
| 6 | oracle-price-list | 0 (no constructor) | >= 93.8 (S_B free-source lower bound); ~171.7 with a realised front (estimate) | allowance A_max 133.70 pf (8.83 ns/run); A_10 72.0 (4.76 ns/run); di 10 GB/s unreachable | very high: no constructor exists | no |
| 7 | phrase-end-ranks | -13.4 | 94.2 | bound: chase-free resume >= 17.4 > 11.07 (10 GB/s); bar exclusion pf sound, di weak | low (pf) / medium (di) | no |
| 8 | compressed-permutation-ops | -17.65 (refined; -6.28 with free scheduling) | 56.3 | G2 di +5.86 with oracle tests < 10.58 | low | no |
| 9 | cylinder-copies | <= -28.3 (measured registration) | 58.9 | +7.84 at zero registration on the realisable set | low | no |
| 10 | sadic-grammar | -29.3 | 128 (checker) | pir non-step work alone 94.6 > 90.61 | low | no |
| 11 | cut-orbit-copy-lengths | -44.1 (NOMINAL) | 62.2 | FLOOR +6.12 with free bookkeeping | low | no |
| 12 | visit-lower-bound | -46.1 di | 139.5 | bounds family; open window non-tour, non-walk rank constructor <= 9.6 ns pf / 13.8 di per phrase | low for the bounds | no |
| 13 | kempa-lz | -47.7 | ~199 (discovery 119.0 + walk 58.3 + labels 21.3) | walk break-even 0.85 ns/step at tau 4, below an L2-MLP hop | low | no |

## Lane decision
**None.** Each of the following would change the decision, as a VM reject screen first and i9 evidence for
acceptance:
1. **literal-streaks.** A fused construction (candidate record, F-order merge, J_side pre-pass, composite
   allocation) measured on the i9 at <= 5.64 ms x1, or <= 7.22 ms if plan.py's haircut is ruled not to apply. A
   VM timing above 7.22 ms x1 would reject. A cheap standalone microbenchmark of that pre-pass, with no Open
   changes, is first in line if lane capacity is idle.
2. **orbit lazy claims.** A claim trigger whose per-walked-step overhead is <= 0.03 ns, which in practice means
   zero instructions per step, with hot scratch. No such trigger is known; the structural alternative is STOPped.
3. **oracle-price-list class.** Any constructor of a text-ordered left-to-right copy parse from runs + p at
   <= 8.73 ns per run all-in (<= 4.76 for 10 GB/s), exact on multi-cycle psi, priced from catalogue rows.
4. **lyndon C-thin.** A selection that is a free by-product of Pass 1, at <= 0.38-0.67 ns per thin run.

## Untested premises
1. Whether the 3% bar should carry the plan.py haircut. The map applies it to 69.74 but holes.py does not apply it
   to the bars. This affects every multi-stage add-on (+1.58 pf / +2.08 di).
2. Stale stage prices. Pass 1 is 21.86 bottom-up against 33.41 stale (R3); chase and spelling are pending BM8, P6
   and T5. Visit-removal credits (2.554 ns per row, 3.38 per marginal visit) shrink if chase or spelling get
   cheaper, and pass1-proportional allowances move.
3. The realised/floor factor for new kernels. P9/P10 measured 1.32-1.8x; every "CA4" or "FLOOR" cell assumes 1.0.
4. Lazy-claim c_t and claim-scratch residency. After the long-share correction, residency decides the sign at c_t = 0.
5. The copy-loop consumer K for the parse class. The checker's range is 38-54 ms; there is no i9 measurement of
   the T-buffer, settle_l1_byte or store-forwarding behaviour.
6. Exactness on multi-cycle psi for every non-walk route. A crafted L whose psi has several cycles must be
   detected; no R1 route prices that certification. Q1 covers only u^k blocks.
7. Text-order delivery of parse records. This is the time coordinate itself, and it is unpriced in the allowance.
8. A price for decoding an entropy-coded Psi^tau (rank/select per step). It has never been priced from a
   catalogue row.
9. The 8-13-block extrapolations for C-thin and lazy claims. For the lazy-claim long share at L=8 the split here
   is fit 0.0477 (7 blocks) against held-out 0.0530 (6 blocks), and per-block shares range from 0.032 (block 61)
   to 0.066 (block 268). Both halves stay far below the assumed 0.10.
10. The RLE1 screen cost per copy in copy-based consumers. The group-motion check charges 0.46 ms for its
    dictionary; the F2 consumer has no per-copy seam check priced.

## Wave-2 seeds (distinct, with the changed premise stated; coverage by later rounds noted)
1. **Cycle certificate without a walk.** Changed premise: price exactness for non-walk routes. The number of
   cycles of an r-piece discrete IET equals the cycles of its induced map on a subinterval plus the cycles that
   avoid it. Can Open's 2.67M elimination steps, or a Rauzy pass, certify that psi is a single n-cycle (or k equal
   cycles) at O(r) cost? This is a correctness enabler for any F2 or row-1 constructor. Not covered by R2-R5.
2. **literal-streaks fused into Pass 1 with F-order emission.** Changed premise: no separate candidate record or
   F-order merge (3.00 ms at segscan) and no J_side pre-pass. Pass 1 emits J_side directly while it decodes
   thin runs. Reopen test: itemised construction <= 5.64 ms at realised prices. Not covered.
3. **Run-signature source discovery for copies.** Changed premise: copy sources found from MTF-record signatures
   hashed in Pass 1, not from rows. The cylinder check needs < 0.3 ns per visit to find sources among
   non-neighbour members and copied rows. Partly adjacent to R2 identifier-core, which concerns identifiers,
   not sources.
4. **Bar-only F2 with segment-order records.** Changed premise: records are delivered in text order per anchor
   segment, not globally, and stitched by a prefix sum (the mark-offset lanes argument from the kempa check).
   Question: does that remove the text-order reorder cost from A? It must still meet 8.73 ns per run. Partly
   adjacent to R5 parse-vs-ranks.
5. Already covered elsewhere, so not re-seeded:
   - parse skewing against min(H_in, T_in) (R5 parse-vs-ranks);
   - (G, Q) non-self-map induction and harvested elimination rules (R5 two-coordinate-induction);
   - C-thin predictors (R4, STOP);
   - offset rules a0/a1 (R4, STOP) and bookkeeping-free S_B stepping (R4, excluded at the cap by 8.7 ms; at the
     bar it passes only with a front of <= 52.3 ms at 1.0x floors, an estimate from section 3);
   - settle/CRC algebra (R2, STOP);
   - i9 residency of the CONDITIONAL levers (R5).

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/RANKING-2
python3 recompute.py > recompute.out                        # arithmetic only, < 1 s
python3 lazy_long.py 1 61 120 240 305 399 > lazy_long.jsonl # ~2-3 min (captures; ors.prep imported read-only)
python3 lazy_long.py 194 101 35 40 367 321 268 >> lazy_long.jsonl
python3 sum_lazy.py > sum_lazy.out                          # 13-block aggregate + corrected margins
```
Inputs used read-only: rounds/R1/orbit-ruling-sets/{ors.py, price.py, r12.jsonl},
literal-streaks/skipwire4_K2_W2_all.jsonl, kempa-lz/price_kempa.out, checks/lyndon-cycle-splitting/*.txt,
map/prices.md, holes-output.txt, research/cost-map/plan.py:40-75, 885-935.

# R3 adaptive-retained-set: fewer paid visits by local retained-set selection (P8 prices) and by post-seal band contraction

State: **FINAL (2026-12-24). Verdict: STOP (scoped).** Build-free (Python + numpy on the captures). All counts
are exact: every joint number is a full recomputation of the first-return table, not a sum of marginals.
Raw outputs are in `rounds/R3/adaptive-retained-set/`.

I tested two mechanisms.
- **M1 (the asked premise).** A local rule chooses which thin runs leave R *before* construction, and P8
  re-simulates.
  - The best local rule saves -1.45 ms x1 (s1.433; rule cost uncharged).
  - The best fitted local score saves -2.95 ms held-out.
  - The exact oracle reaches -9.21 ms, but only with a 1.43 ns step and no pass-1 charge. It falls to
    -3.42 ms at 8 ns/step (P9's VM-measured step) and to -3.04 ms with the pass-1 charge.
  - STOP.
- **M2 (changed premise, new).** Open's LIMIT-16 table is sealed unchanged. A run-local width rule then
  removes thin runs by composing bands, with no re-simulation.
  - Fully charged, the best rule is S = {8 <= w <= 16}: -2.68 ms x1 over 16 blocks (-4.49 on the working 8,
    -1.24 on 8 fresh). It removes 26.6% of visits.
  - It clears the 8.05 ms bar only if three favourable allowances hold together: a free fused width test,
    records at 4.17 ns and links at 5.0 ns (-10.42 ms).
  - Composition links cost 1.09 ns per removed visit (7.4 ns per link). The net margin left is 0.38 ns per
    removed visit, against the 1.14 ns the bar needs.
  - STOP at cited prices. The reopen condition is narrow; see Verdict.

## Question
P8 builds bands by forward simulation of band-start paths. Under P8 a visit costs ~2.8-3.4 ns. Construction
costs sum_B (w_B - 1) dependent steps (~1.15-1.43 ns, a conditional allowance) plus ~6 ns per band. A global
LIMIT knee move loses.

Two questions follow:
- Is there a LOCAL, run-decidable rule that removes from R only the thin runs whose removal saves many
  visits for few extra steps and bands?
- Can P8 make the C-thin excision's ~1% run-only predictor (R1 lyndon check) unnecessary?

Extension (user request: fewer paid row acquisitions, no expensive construction): can the selection happen
*after* construction, by contracting Open's sealed table instead of re-simulating?

## Mechanism (exact)

**Common objects.** These are analysis oracles for counting only.
- psi[j] is the L-row of F-row j, and x_{t+1} = psi[x_t]. R is Open's retained set: thin runs (w <= 16)
  plus p, with a thick run containing p split at p.
- For x in R:
  - rho(x) is the next R-row in time.
  - W(x) = T[t(x) .. t(rho x)) is its return word, and ell(x) = |W(x)|.
- A band is a maximal set of row-adjacent R-rows a, a+1 with all four of:
  1. F[a] = F[a+1];
  2. ell(a) = ell(a+1);
  3. no L-run head among psi^j(a+1), j = 1..ell-1;
  4. equal last bytes T[t(a)+ell-1] = T[t(a+1)+ell-1].
- This criterion reproduces Open's bands, long bands, m and strips exactly on 10 blocks (see Counts C1).
  principal/screens/band_sim.py omits test 4 and gives 1,307 instead of 1,314 bands on block 47.

### M1. Retained set chosen before construction (P8 re-simulates)
- R' = R \ S, where S is a set of whole thin runs not containing p. The rows of S become thick (one more
  F-table fragment each).
- P8 cost of R' is:
  - steps = sum over band starts of (ell' - 1);
  - bands' band finishes;
  - F-table fragments;
  - optionally the pass-1 thick-strip residual per converted run.
- **Single-run marginal law** (exact; validated 180/180). Remove one thin run U, with predecessors
  P = rho^-1(U):
  - every x in P gets ell'(x) = ell(x) + ell(rho x);
  - a pair (y-1, y) with both rows in P stays joined iff same(y-1, y) and same(rho(y-1), rho(y-1)+1);
  - a pair with exactly one row in P splits;
  - the row after U starts a band;
  - delta fragments = +1.
  - Long visits change by -1 when both words were long, 0 when one was long, and +1 when both were short
    and their sum exceeds 16.
  - No self-feeding run (rho(u) in U) occurs on any block.
- Candidate rules were whole-run predicates on width, neighbours, L byte class and F-image ends. Each was
  evaluated jointly by full recomputation.

### M2. Post-seal band contraction (no re-simulation)
- Open runs unchanged with LIMIT 16 and seals T0, the first-return table of R. A run-local rule picks
  S = {thin runs with K <= w <= 16, excluding p's run}.
- R' = R \ S. Its table is the *induced* (first-return) map of rho on R':
  - rho'(x) = rho^k(x), where k = min{k >= 1 : rho^k x in R'};
  - W'(x) = W(x) W(rho x) ... W(rho^{k-1} x).
- Batched surgery:
  1. Build a bitmap of S rows from pass 1's runs.
  2. Probe every T0 band's I-range in the bitmap.
  3. Split each affected band at S boundaries and at the T0 bands of the S rows it lands in.
  4. Compose piece by piece, one **link** per refined piece and depth, until the image lands in R'.
  5. Write the new records and the concatenated words.
  6. Drop S rows from D-domains.
- Open's wiring, chase and spell then run unchanged on m' = m - |S rows| visits.
- links = sum over new-word bands of #(S rows strictly inside the new word). This is exact and intrinsic.
  psi is a bijection, so chains never merge and no composition can be shared (the same structural fact P9
  found for forward simulation).

## Exactness
- **Law.** The induced map of a permutation on any subset R' containing p is a single cycle through p when
  psi is. Its words concatenated from p spell T (TwoStepSelection `subsetTour_bwt`: any R' with p in it).
  - M1 builds this map by simulation.
  - M2 builds it by composing T0's pieces, which are translations, with words concatenated exactly.
- **Validation (exact counts).**
  - analyse() equals block-costs.tsv for m, bands, bands_long and strips on 47, 359 and all 8 working
    blocks (`open_check_8.txt`).
  - long_spells match on 6/8 working blocks. Blocks 202 and 351 differ by +13 and +11 (0.2%; Open counts a
    few long spells differently). This is immaterial.
  - The M1 single-run law is exact on 180/180 sampled runs (`validate_47_359.txt`).
  - The M2 surgery counts (created records, new words, new word bytes) are exact on 180/180
    (`validate2_47_359.txt`).
  - In every greedy round, the summed per-pick counts equal the exact band-table diff (asserted in
    contract2.py; predicted = realized in joint.py/restricted.py).
- **Counterexamples and limits.**
  - Removing a run in the middle of an R-component always starts a band after it, because bands need row
    adjacency. "Aligned tunnels" (U is exactly one band and its predecessor image is exactly I(U)) are the
    only removals that never split. They are 0.77% of visits, and iterating them forms no chains
    (restricted.py).
  - At K = 2, a single composed word chains up to 4,866 removed rows. Chain depth is unbounded in principle,
    so link work must be charged per link, not per removed run.
- **Primary.** p's run is never in S, so p stays in R'.
- **Periodic, multi-cycle and malformed input.** M2 runs only after Open's seal and Open's single-cycle
  acceptance on T0. Otherwise Open's existing fallback runs, charged as Open's. A periodic T = u^k (pi_R has
  k cycles) never reaches the contraction. bad origPtr and the other error paths stay in Open's stages.
  There are 0 periodic blocks among the 233.
- **RLE1 / CRC.** The pre-RLE1 output bytes are identical. Settle runs over the stitched output as today:
  longer words change only spell call lengths, not seams or CRC.
- **Lanes.** Open's 12-lane / 96-segment chase needs its segment-start rows kept. Their runs (<= 96 per
  block, <= 0.5% of S) must be excluded from S. This is not modelled and is within noise.
- **Identifier rows.** The width rule keeps w <= 7 runs, which include the 1-byte identifier visits.
  Measured: 74.4% of identifier-alphabet thin rows ([0-9a-fA-F$-]) stay retained, and 74.3% of the rows
  the rule removes carry that broad alphabet (digits and dates, not only GUIDs; `ident_share_8.txt`).

## Counts
- **Blocks.**
  - Working set: fit 13, 75, 136, 202 and held-out 240, 297, 351, 413 (m = 769,743, x1 scale 34.515).
  - Independent recount (M2): fit 29, 54, 137, 148 and held-out 311, 337, 375, 379 (m = 973,155, x1 scale
    27.300).
  - Validation: 47, 359.
  - Union of the 16 counted blocks: m = 1,742,898 (6.6% of x1, scale 15.243).
  - Each script uses <= 8 blocks and runs in <= 50 s.

**C1. Open identity** (`open_check_8.txt`). All 8 working blocks match exactly on m, bands, bands_long and
strips. Example: 13 has m 105,524, bands 3,915, long bands 557, strips 3,689.

**C2. M1 single-run marginals at P8 prices** (s1.433, no pass-1 charge; 8 blocks, `marg_8blocks.jsonl`).
This is the decisive M1 marginal-cost distribution:

| width | runs | mean d_bands | mean d_steps | mean net ns | p10 ns (block range) | individually profitable |
|---|---:|---:|---:|---:|---|---:|
| 1 | 307,324 | +2.84 | +26.1 | **+69.8** | +25.8..+35.5 | 0.1% |
| 2 | 46,230 | +2.66 | +30.6 | +71.4 | +23.0 | 0.4% |
| 3-4 | 25,310 | +2.37 | +27.6 | +60.2 | +7.8..+20.2 | 2.1% |
| 5-8 | 15,616 | +2.25 | +34.9 | +60.3 | -3.3..+6.4 | 9.3% |
| 9-16 | 15,306 | +2.03 | +28.1 | +31.4 | -31.0..-14.4 | 43.9% |

- 9,256 runs (2.3%) are individually profitable, and together hold 13.3% of visits.
- The sum of their single nets is -102.9K ns. That shrinks to -38.1K ns with the pass-1 charge.

**C3. M1 exact joint results** (x1 ms; negative = saving; `joint_*.jsonl`, `rules_r1.txt`,
`fit_rule_s1433_p0.txt`, `restricted_*.txt`, `ceiling2_*.txt`)

| selection | s1.433 | s1.15 | s1.433 + pass1 | s8 (P9 step) |
|---|---:|---:|---:|---:|
| oracle greedy (independent picks per round, 18-36 rounds) | -9.21 | -9.68 | -3.04 | -3.42 |
| all individually profitable at once | -4.86 | -5.14 | -1.46 | -1.44 |
| LIMIT 14 / LIMIT 12 (global) | -1.46 / -0.22 | -1.97 / -1.45 | -0.17 / +1.98 | +10.31 / +28.40 |
| best simple local rule: w >= 9 & F-image end in a thin run | -1.45 | -2.19 | +2.56 | |
| w >= 13 & imgthin / w >= 13 / w >= 9 | -1.38 / -0.22 / +5.99 | | | |
| fitted linear local score (fit -> held-out, theta 0.7) | -2.27 -> **-2.95** | | | |
| oracle restricted to non-splitting moves / aligned tunnels | -2.51 / -0.53 | | | |

- For the oracle greedy at s1.433: 185,031 visits (24.0%) are removed, with delta bands +6,385,
  delta steps +38,302 (0.21 per saved visit) and delta fragments +20,255. The fragment charge (157.8K ns) is
  its largest cost.
- The oracle removes 79% / 70% / 35% / 3.7% / 0.3% of runs of width 13-16 / 9-12 / 5-8 / 2-4 / 1
  (`greedy_feats_s1433_p0.txt`).
- By the move's delta bands, the oracle saves: -1: -3.96 ms, 0: -2.58, +1: -2.26, >= 2: -0.38.
- A richer oracle, on 13, 75, 240, 413 (`ceiling2_*`):
  - whole-component removals add ~0;
  - adding back about 70 thick runs (w 17-32) per block raises the ceiling by 30%, since P8 re-simulates
    shared suffixes.
- M1 rule costs (pass-1 compares, F-image-end lookups at about 2 x 0.747 ns per thin run) are **not**
  charged above. Charging them only lowers these figures.

**C4. M2 oracle versus detection** (`contract*.jsonl`; blocks 13 and 240; ns per block)

| | block 13 | block 240 |
|---|---:|---:|
| iterative single-run greedy, surgery records + words only (no links, no detection) | -65,138 | -51,455 |
| same final R' applied as one batched surgery | -90,436 | -71,160 |
| one-shot: every individually profitable candidate (w >= 2) at once | -60,578 | -51,129 |
| detection lower bound: round-0 evaluations x interval_isect 7.4 | +107,996 | +86,772 |
| detection lower bound: all rounds' evaluations x 7.4 | +209,450 | +161,002 |

- On all 8 working blocks, the iterative M2 oracle without link or detection charges is -14.97 ms x1 (fit)
  and -17.85 ms (held-out).
- Even one round of exact evaluation costs more than the whole oracle saves. Oracle selection is therefore
  unaffordable in M2 as well.

**C5. M2 width rules, fully charged** (`contract4_8.jsonl`, `contract4_fresh8.jsonl`, `k8_breakdown.txt`).
Net in x1 ms at base prices:

| K (S = thin runs with K <= w <= 16) | 5 | 6 | 7 | **8** | 9 | 10 | 12 | 14 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| working 8 | -0.80 | -3.00 | -4.03 | **-4.49** | -3.80 | -2.98 | -1.13 | +1.13 |
| fresh 8 | +4.15 | +0.95 | -0.34 | **-1.24** | -0.80 | -0.55 | +0.50 | +2.64 |
| union 16 | +1.97 | -0.79 | -1.97 | **-2.68** | -2.12 | -1.62 | -0.22 | +1.97 |

Component breakdown for K = 8 on the union 16 (x1 ms):

| component | x1 ms |
|---|---:|
| visits saved | -19.60 |
| long spells | -2.72 |
| wiring bands (+31,554 bands) | +1.81 |
| probe | +1.23 |
| links (68,153) | **+7.69** |
| trim | +0.18 |
| records (46,295 created) | +4.18 |
| words (17,572 new) | +0.55 |
| width-test pass | +4.01 |
| **net** | **-2.68** |

- The rule removes 26.6% of visits.
- The compared span (wire + chase + spell) is 107.7 ms. With the contraction the body is 105.02 ms, against
  a budget of 99.60.

**C6. M2 price sensitivity, union 16** (`sens4_16.txt`; x1 ms; bar = -8.05)

| variant | K=6 | K=7 | K=8 | K=9 |
|---|---:|---:|---:|---:|
| base | -0.79 | -1.97 | -2.68 | -2.12 |
| width test fused into pass 1, free (allowance F) | -4.81 | -5.98 | -6.69 | -6.14 |
| F + composed record at 4.17 ns | -6.49 | -7.40 | -7.92 | -7.15 |
| F + record 4.17 + link 5.0 ns (all favourable) | **-10.52** | -10.49 | -10.42 | -9.03 |
| link 10 ns (P9 interval-walk realisation) | +3.57 | +1.39 | +0.03 | -0.09 |
| new words at put prices | +2.26 | +0.54 | -0.57 | -0.41 |
| + record compaction 0.52 ns | +0.19 | -1.06 | -1.83 | -1.34 |
| wire_band microbench 8.65 for d_bands | +2.49 | +0.77 | -0.32 | -0.20 |
| no spell m-share credit | +8.91 | +6.70 | +5.25 | +4.53 |

Break-even link price for the bar at K = 8 (union): 2.23 ns at base, 6.09 ns under F, 7.28 ns under F with
records at 4.17 ns.

**C7. Decisive M2 marginal-cost distribution per removed visit** (union 16, base prices, ns; `sens4_16.txt`)

| K | removed visits x1 | saving | link | records | width test | probe | words+trim | margin |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 6 | 8.65M | 2.92 | 1.44 | 0.66 | 0.46 | 0.14 | 0.12 | 0.09 |
| 8 | 7.06M | 2.91 | **1.09** | 0.59 | 0.57 | 0.17 | 0.10 | **0.38** |
| 10 | 5.11M | 2.89 | 0.90 | 0.56 | 0.78 | 0.24 | 0.09 | 0.32 |
| 14 | 2.06M | 2.84 | 0.66 | 0.51 | 1.95 | 0.60 | 0.08 | -0.96 |

Clearing the bar needs a margin of >= 8.05 ms / 7.06M = **1.14 ns per removed visit**. The best margin is
0.38 ns, and the link alone costs 1.09 ns.

**C8. Side check: raising LIMIT under P8** (`joint_s8_p0.jsonl`; 8 working blocks)
- LIMIT 24 cuts P8 word bytes by 34.0% but adds 26.6% visits. LIMIT 32 cuts word bytes by 48.5% and adds
  41.2% visits.
- P9's VM ratio puts B at 1.35-1.8x Open's replaced stages. At LIMIT 24 that becomes 0.89-1.19x. Against
  Open's 47.84 ms i9 replaced share, the gain is at most about 5 ms.
- The extra visits cost about 0.266 x 26.57M x 2.777 ns = 19.6 ms.
- The reverse knee move loses (cost-bound reject).

## Charged budget
| op | price (ns) | source | label |
|---|---:|---|---|
| visit saved | 2.777 = chase 1.433 + spell_settle m-share 0.4935 x 60.43 ms / 26.57M (1.122) + wiring m-share 0.6538 x 8.99 / 26.57M (0.221) | prices.md s3 (chase_or_walk, spell_settle, wiring pf); map/prices/stage_table.out 10t_par_fused | regression shares, stale/provisional |
| long spell | 9.43 = 0.2665 x 60.43 ms / 1.708M | same | |
| wiring per band | 3.76 = 0.3462 x 8.99 ms / 0.828M | same | sensitivity: wire_band 8.65 (i9p:5075-5082) |
| M1 step | 1.15 / 1.433 / 8.0 | rand_hop_mlp_open_l2 1T/10T (i9p:4961); P9 VM floor | **CONDITIONAL allowance** (P9: >= 8 ns measured) |
| M1 band finish / F-table entry | 5.92 / 7.79 | elim_seal / elim_construct floors 10T (prices.md s3) | |
| M1 pass-1 converted run | 11.24 = 12.1 - 0.86 | pass1_thick_strip - pass1_thin_run 10T (i9p:5167-5174) | residual attribution, MEDIUM |
| M2 link (composition) | 7.4 | interval_isect (thin run vs band) 10T, i9p:5089 | M, VM-derived; sensitivity 5.0 / 10 |
| M2 probe per T0 band | 1.33 | rand_hop_mlp_open_l2 10T, i9p:4961 | L2 bitmap probe |
| M2 created record | 5.92 (low 4.17 = word_copy_le16 0.52 + branch_miss 3.65) | elim_seal floor; i9p:4975, i9p:5146 | conservative proxy |
| M2 new word | 1.02 + 0.017/B (cons: put_inline_le16 5.55 / put_cold_gt16 13.8 + 0.017/B) | word_copy_le64_avx2 i9p:4996-5004; chunk32_byte i9p:4989; i9p:5033-5047 | |
| M2 width test, S trim | 0.282 per thin run / per removed run | cmp32_avx2 (i9 1T catalogue, prices.md s5) | **allowance F**: 0 if fused into pass 1 |
| M2 detection (oracle variants) | 7.4 per evaluated candidate | interval_isect | lower bound |

- **Budget.** The compared hole is ThinQ+Bands -> Output (par_fused): **99.60 ms after the bar**. Open's own
  span is wire 9.0 + chase 38.1 + spell+check 60.6 = 107.7 ms. The bar is 8.05 ms (BRIEF s3).
- **M2, K = 8, fully charged.** The body is 107.7 + 19.65 (costs incl. +1.81 wiring bands) - 22.32 (visit
  and long-spell savings) = **105.02 ms**, which fails the budget by 5.42 ms.
  - Under F: 101.01 ms (fails by 1.41).
  - Under F + records at 4.17 ns: 99.78 ms (fails by 0.18).
  - Under all favourable allowances (F, records 4.17, link 5.0): 97.28 ms (passes by 2.32).
- **M1.** The oracle at s1.433 without the pass-1 charge, -9.21 ms, clears the bar only under the step
  allowance that P9 refuted. Every local M1 rule is >= 5 ms short before its own rule cost.

## Verdict
**STOP (scoped).** The scope is local, run-decidable, whole-run retained-set selection in two forms:
- M1: chosen before construction, with P8 re-simulation, at P8 prices;
- M2: applied after Open's seal by band contraction, with width / neighbour / byte-class / F-image rules,
  at cited prices.

The decisive distributions:
- **M1.** The marginal net per removed run averages +60..+70 ns for w <= 8 (+2.3-2.8 bands, +26-35 steps
  each). Only the w 9-16 class has a negative p10, and the profitable set is defined by ell and band
  alignment, which are not run-local. Local rules reach about a third of the oracle (-2.95 vs -9.21 ms). The oracle
  itself needs a 1.43 ns step: at P9's 8 ns it is -3.42 ms, and with the pass-1 charge it is -3.04 ms.
- **M2.** Composition links are intrinsic (psi bijective: no shared chains) and cost 1.09 ns per removed
  visit at 7.4 ns per link. The best margin is 0.38 ns per removed visit against the 1.14 ns needed.

**Answer on the C-thin predictor.** No. Under P8 re-simulation the predictor is still needed: profitable
runs are fixed by return lengths and band alignment, and a fitted local score recovers about a third. M2
replaces the predictor with a pure width rule, so no predictor is needed. But the oracle-selected M2 needs
per-candidate evaluation, which costs more than its whole saving (C4). The width-rule M2 nets -2.68 ms x1:
below the bar, and below the check's oracle ceiling of ~11 ms.

**Reopen condition (M2 only).** Both must hold:
- a fused width test of about 0 ns per thin run (folded into pass 1's existing thin/thick decision);
- a composition link realised at <= 6.1 ns all-in, or <= 7.3 ns with composed records <= 4.2 ns.

The spell m-share credit (1.12 ns per removed visit) must also hold; without it every variant loses.
P9's campaign-wide fact (interval-walk events realised at ~8 ns on the VM) predicts the link fails.

**Single most informative next step.** Only if the native lane has idle capacity: time a batched contraction
kernel over Open's sealed band records for S = {8 <= w <= 16} on 6-8 blocks, reporting ns per link and per
created record. Pair it on the same VM against the chase+spell time saved by the 26.6% fewer visits. The
verdict hinges on one price, the link: <= 6 ns reopens, >= 8 ns closes M2 for good. Otherwise there is no
further build-free step in this family.

## Replay
    cd /home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set
    python3 validate.py 60 47 359                 # M1 marginal law 180/180, Open identity on 47/359
    python3 validate2.py 60 47 359                # M2 surgery counts 180/180
    python3 open_check.py 13 75 136 202 240 297 351 413
    python3 marg_dist.py 13 75 136 202 240 297 351 413        # C2 -> marg_8blocks.jsonl, out/marg_*.npz
    python3 joint.py 1.433 0 13 75 136 202 240 297 351 413    # C3 oracle/LIMIT (also 1.433 1, 1.15 0, 8.0 0)
    python3 greedy_feats.py 1.433 0 13 75 136 202 240 297 351 413
    python3 rules.py r1 13 75 136 202 240 297 351 413
    python3 fit_rule.py 1.433 0 13,75,136,202 240,297,351,413
    python3 restricted.py 1.433 0 13 75 136 202 240 297 351 413
    python3 ceiling2.py 1.433 0 4000 13 75 240 413
    python3 contract.py 13 75 136 202 ; python3 contract.py 240 297 351 413   # M2 iterative oracle
    python3 contract2.py 2 40 13 240              # C4 detection accounting
    python3 contract3.py 13 75 136 202 240 297 351 413
    python3 contract4.py 13 75 136 202 240 297 351 413 > contract4_8.jsonl
    python3 contract4.py 29 54 137 148 311 337 375 379 > contract4_fresh8.jsonl
    python3 sens4.py contract4_8.jsonl contract4_fresh8.jsonl  # C6/C7
    python3 k8_breakdown.py 8                     # C5 breakdown, break-even link prices
    python3 ident_share.py 13 75 136 202 240 297 351 413
(joint.py, ceiling2.py, restricted.py and the fitted-rule script read/write out/greedy_removed_*.npy; run joint.py first.)

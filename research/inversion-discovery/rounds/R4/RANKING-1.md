# R4 RANKING-1: independent ranker (optimistic-rigorous), rounds R1-R4

Status: FINAL (2026-12-24). Scripts and raw outputs are in rounds/R4/ranking-1/ (arith.py/arith.txt;
cthin_mix.py and cthin_retune.py with their *.jsonl outputs).

## Question
Across R1-R4 and principal P1-P11, which mechanisms have a plausible whole-call saving net of paid construction?
Prices come only from map/prices.md rows, holes-output.txt and principal P9/P10 measurements. Which of them (at
most 2) deserve the native lane, and what minimal harness experiment decides each? Which routes are closed, and in
what scope? Which premises are untested? Which changed premises seed wave 5?

## Basis used throughout (and why it differs from some R4 files)
- **Bar.** 8.052 ms x1 pf (holes-output.txt par_fused). It becomes 9.63 when two or more top-level stages change
  (plan.py COMPOSITION_OVERLAP_ALPHA 0.1641). 10 GB/s needs a 69.74 ms net saving.
- **Strips->Bands budget.** The V6 basis is used: replaced work 43.33, budget 35.28 (R2 RANKING-2 K2;
  elim_step_l2_v6 4.5, i9p:5012-5019; P10.3). The stale 47.84/39.79 is quoted only beside it.
  - The word-dag check, the simd-realisation inventor and the R5 i9-residency inventor priced against the stale
    39.79. The R5 i9 check (F1) makes the same correction.
  - The VM paired kill line moves with the budget. P11.4's 0.457 C0 is the stale-budget line
    (0.549 x 39.79/47.84). At V6 it is **0.447 C0** (0.549 x 35.28/43.33).
- **Realised event prices.** An interval-walk event is priced at P9.3's 2.85 ns (exact AVX2, L1/L2 tables) or the
  P9 scalar 7.9 ns, never at one MLP hop. One-hop tiers appear only as labelled conditional allowances.
- **Visit credits.** These are class-weighted. A removed visit is credited chase 1.433 + wire 0.22 plus a spell
  share, and three spell bases are carried:
  - the stale split: 1.121 per visit plus 9.448 per long (s3, "ranks ideas, does not size a saving");
  - the R1 floor: 0.830;
  - lambda: 0.52 (word_copy_le16 10T, i9p:4975) to 0.667 (the top of the VM band) per literal or inline visit,
    and 9.43 per long (release-prices:43).
  The average marginal visit, 3.38 ns, is not used as a credit for selected visits.

## R4 items reconciled (checks win where they recharge; new numbers from this ranking marked NEW)

| item | inventor | check | this ranking |
|---|---|---|---|
| construction-lower-bound | IMPOSSIBILITY (Open within 1.46x of any construction; lever <= 4.47 floors) | partly confirmed; valid floor d_SS ~0.91M x1 (Open ~2.9x) | **Bound only.** 10 GB/s from Strips->Bands is impossible on the hole budget. The d_SS count lever is a ceiling (7.8-8.1 ms at V6 4.50, 9.2-9.6 at 5.33). It needs gap tagging and splits at well under one step and zero selection overhead, and no mechanism realises it yet (R7 pair-quotient-induction is the live test). The simulation, tower and prefix-reuse subclasses need 1.57-4.21x Open's compositions (exact counts). |
| offset-rule-visits (RIF) | CONDITIONAL ~1 bar | STOP as specified (+7.37 with free events) | **STOP as specified.** NEW: at the floor-consistent credit (save 17.69-17.76, not 23.09-23.19; check column floor-save), even A1 plus moved anchors needs events <= 0.47 ns. So RIF survives only if the stale per-visit spell share (about 1.1 ns) is real, with A1, moved anchors and events <= 4.78 ns on L3-class links all holding together. a0/a1 STOP; Lemma T and Lemma L2 confirmed. Exactness needs the walked == \|Y\| abort. |
| lyndon-thin-predictor (C-thin) | STOP (forest DP 6.06 vs 8.05) | near-bar CONDITIONAL (8.19/9.32 at s=0 before ~1 ms build) | **STOP, robust (NEW recount).** Removed visits of the realised policy: 78.6% literal, 17.7% inline, 3.7% long (set A, 8 blocks); 81.2 / 15.7 / 3.1% (fit 4). The all-visit long share is 6.4%. Credit per removed visit: 3.07-3.12 (stale split), 2.59-2.64 (lambda 0.667), 2.45-2.50 (0.52), against 3.38. Nets after a 1 ms build at s=0: 5.8-6.0 / 3.1-3.4 / 2.3-2.7. At s=5.5: 4.7-5.1 / 2.2-2.6 / 1.5-1.9. Even the average-visit credit gives 7.2-7.5 < 8.05. A realisable re-tune of the acceptance credit (3.38 down to 2.20) recovers nothing (flat to -0.4). It agrees with R5 i9 (7.30). |
| simd-realisation | CONDITIONAL (P8-SIMD M 40.15) | STOP at realistic prices (55.3 central at V6) | **P8-SIMD K-T STOP; dominated by P10-SIMD K-T.** R2 tower STOP (43.0). The lazy-claim margins (+5.41 / +1.89) predate the R1 rankers' long-share correction (break-even c_t 0.074-0.110 ns; 0.030 with the haircut): **STOP**. |
| word-dag | CONDITIONAL 27.82 (A STOP, B FT) | A STOP; FT marginal at 38.76 vs stale 39.79 | **FT is exact and below one bar at V6.** It fails 35.28 by 3.48, a saving of 4.57 (range -0.59 to +9.33; -3.72 if A2 fails). The V6 break-even FT event is **1.36 ns** (3.21 stale), below P9.3's 2.85. The VM-shaped central of 0.48 C0 is above both kill lines (0.457 stale, 0.447 V6). |
| feasibility-envelope | CONDITIONAL (F1 LB 104.50) | CONDITIONAL; F1 needs <= 1.41x cheapest floors (LB 84.60) | **Bound.** At mixed floors only spell_settle must improve, by 5.3 ms. F2's acquisition allowance should be read at R1 RANKING-2's consumer-corrected 72.0 ms (4.76 ns/run), not 85.07. Realised lever sum <= ~41 ms < 69.74. |

R5 composition carried in (R5 i9-residency plus its running check, F1/F2): **P10-SIMD K-T at V6.**
- With R4's M tier, P10.2-realised band control (9.11-14.14 ms) and the check's F2 band-record charge (+2.7 ms),
  it costs **37.42-42.45**, saving **+5.91 to +0.88 ms (0.73-0.11 bar)**.
- At the P9.3 lane price it saves +0.99 to -4.04.
- Break-even own lookup at V6 is 1.43 ns (M fixed, band control 9.11) or 0.41 ns (band control 14.14). With
  F-tier fixed costs it is 2.47 / 1.46 ns.
- The F tier (one MLP hop) plus F2 gives +18.05 (2.24 bars), and is only a conditional allowance.

## Ranking (central = skeptical plausible at realised prices, V6, lambda 0.667 for visit credits; ms x1 pf)

| # | slug | rd | status | central | range | paid construction | uncert. | decisive reason |
|---|---|---|---|---:|---|---|---|---|
| 1 | word-dag (FT, B) | R4 (R3 FT) | marginal CONDITIONAL; fails V6 bar | 4.6 | -3.7 .. +9.3 | 38.8 (34.0-43.9) | high | Exact (838,662 exhaustive + 22 blocks); 0.915x Open's steps; 0.44 exits/band. V6 break-even event 1.36 ns; needs A2 merge <= 2.9 ns/piece; VM-shaped 0.48 C0 > 0.447. |
| 2 | streaming-induction (offline arena->Pass 1 fusion) | R2 | route STOP; fused member open | 3.8 | ~0 .. 8.6 | ~5.1 | med-high | Open's own exactness. Needs fused node creation <= 5.35 cyc/strip against a plausible 33. Outside this campaign (P10.3). Conflicts with the forward family on the arena (8.82). |
| 3 | p10-simd-kt | R5 on R3/P10 counts + R4 K-T | CONDITIONAL, sub-bar central | 3.4 | -4.0 .. +18.1 (F allowance) | 37.4-42.5 | high | 4,961,365 own lookups (native exact). The only construction with a >= 1-bar path. Needs own lookup <= 1.43-2.47 ns, band control <= ~11 ns and scatter-free path caches. Principal estimate 0.29-0.44 C0 vs 0.447. |
| 4 | lyndon-thin-predictor (C-thin forest DP) | R4 | STOP (sub-bar at every credit basis) | 3.3 | 1.5 .. 7.5 | 10.5-11.5 | low | NEW recount: the class mix removes 7-27% of the credit, and the best basis is 7.2-7.5 after the build. |
| 5 | cut-orbit-bands (tower) | R2 | CONDITIONAL thin; fails V6; not admitted | 2.5 | 0.3 .. 4.7 | 38.6-43.0 | high | Exact. +4.74 at Tier B, +0.33 at P9.3 events. 2.26x Open's compositions. |
| 6 | identifier-core | R2 | price-conditional STOP | 2.2 | -2.6 .. ~14 | body 101.2-105.5 vs 107.65 | high (lambda) | Reopens at lambda >= 0.563 (opt, which needs the LRU allowance A1) or >= 0.82 (meas, branch-free). Ceiling 7-14 Links->Output. |
| 7 | offset-rule-visits (RIF static6) | R4 | STOP as specified | 1.0 | -10.2 .. +10.5 | fixed 9.1-15.7 + 1.26-1.54M events | high | +2.98 / -2.42 (stale / floor credit) at 2.85 ns. A1 + moved anchors: +10.48 / +5.05 at 2.85, +4.12 / -1.31 at 7.9. Four stacked premises. |
| 8 | settle-algebra | R2 | STOP | 1.3 | <=0 .. 3.4 | 7.0-7.3 | low | Break-even 0.1019 ns/B > max row 0.095. |
| 9 | literal-streaks | R1 | STOP | 1.1 | <0 .. 4.9 | 10.36 | low | Needs lambda >= 1.646 (> stale 1.121). |
| 10 | R2 tower AVX2 (simd-realisation R2) | R4 | STOP | 0.3 | <0 .. 4.7 | 43.0 | low | Every realisation except A1-A4 Tier B fails. |
| 11 | group-motion-lcp V5-D / skip-wiring | R1 | STOP on both routes (R5) | 0 | -0.3 .. +4.4 | 6.86 + parse | med | V5-D direct -0.31..+0.40 (R5 check F5) still needs a free parse A1. |
| 12 | construction-lower-bound (d_SS lever) | R4 | bound | 0 | 0 .. 8.1 (V6) | gap tags unpriced | high | No mechanism yet; R7 pair-quotient-induction tests it. |
| 13 | orbit-ruling-sets lazy claims | R1 (R4 re-margin) | STOP | 0 | <0 .. ~1.9 | c_t x walked steps | low | Break-even c_t 0.074-0.110 ns vs 0.18-0.36 exposed. |
| 14 | simd-realisation P8-SIMD K-T | R4 | STOP (dominated by #3) | -12.0 | -12.0 .. +12.7 (F) | 30.7-55.3 | med | V6 break-even 1.30-1.70 ns/lane-step. |
| 15 | adaptive-retained-set (M2) | R3 | STOP (price-hinged) | -2.7 | <0 | - | low | - |
| 16 | feasibility-envelope | R4 | bound | 0 | - | - | - | F1 <= 1.41x cheapest floors; no lever set reaches 69.74. |
| 17 | closed at 0 (see Closed routes) | R1-R5 | STOP / IMPOSSIBILITY | 0 | - | - | low | - |

## Composition
- **The forward family is exclusive inside Strips->Bands.** FT, P10-SIMD K-T, the P8-SIMD forms and the tower
  each replace arena + elimination + seal, so take one: 3.4-4.6 central, 18 under the F allowance.
  streaming-induction removes the same arena pass, so it conflicts with them.
- **The visit-side levers overlap.** C-thin, RIF, identifier-core, literal-streaks and settle all remove or
  cheapen thin literal visits on co-travel rows. Their union was never measured (seed W5-1). At lambda 0.667 it
  is plausibly <= ~6 ms; at the stale split, <= ~12.
- **Totals.** The central composition is about 4.6 + 6 = 10.6 ms. That is 1.1 haircut bars, from two
  top-level stages. The optimistic composition is about 18 + 12 = 30 ms.
- **10 GB/s.** Both sit far below 69.74. The gap is >= 40 ms optimistic and ~59 central, consistent with R2's
  additive ceiling (67.32) and the envelope check's realised lever sum (<= ~41).

## Native lane (at most 2)

**1. p10-simd-kt (P10-SIMD K-T16). One body decides the whole forward family (P10-SIMD, P8-SIMD K-T, FT's event).**
- **Minimal experiment.** Add `prbkt` to the lane harness: prb3 with the gather-free transposed-load lane-step.
  - Each lane loads its balanced piece's 16-B SoA line and runs vpcmpgtd + movemask + popcnt.
  - 8-16 interleaved lanes; no vpgatherdd or scatter; per-lane sequential path caches; the sub-piece <= 65,536
    guard.
  - Run `lane check CORPUS prbkt` (233/233 + CRC), then `lane stage CORPUS 3 1 prbkt` paired with Open C0 in
    steady rounds. Report three numbers, as P10.4 did: own-lookup ns, band-control ns and fixed us/blk.
- **Kill (VM is reject-only; the K-T SoA at ~95 KiB is residency-neutral per R5).**
  - all-in > 0.447 C0 (V6);
  - or own lookup > 2.47 ns (no fixed-cost tier can then pay);
  - or band control > ~11 ns per band with fixed costs above ~25 us/blk.
- **Pre-screen.** A floor-only K-T16 own-lookup kernel on the `bal` tables (as FLOOR_SIMD) above 2.47 ns closes
  the family before any body work.
- **Pass.** Run the same kernel on the i9 workstation recipe. FT's precomposed chains (P10.4 lever a) are layered
  on only after that.

**2. identifier-core (in-situ literal-visit spell price lambda; R2 RANKING-2 M1, re-proposed).**
- **What changed since M1.** R4's RIF credit now hinges on the same number: its floor-credit regime closes it at
  every event price. C-thin no longer depends on lambda; it is sub-bar at every basis (recount above).
- **Minimal experiment.** The R2 identifier-core check's paired D0 pack8 arm on S12 against shipped
  spell_settle, on the i9 workstation recipe. A VM run serves only as a reject screen.
  - Equivalent minimal form: time Open's spell_settle on its own visit stream against the same stream with a fixed
    fraction of literal visits fused offline into their predecessors (timing only). The slope is lambda.
- **Decision.**
  - lambda < 0.563: close identifier-core (both arms) and literal-streaks, and close RIF at every event price.
  - lambda >= 0.82: identifier-core (meas, branch-free) reopens at >= 1 bar, so build its body. RIF then needs
    A1, moved anchors and <= 4.78 ns events on L3 links, and only then a frontier-event kernel.
- **If the lane takes one item, take #1.**

## Closed routes (scope)
- **R4.**
  - **Strips->Bands for 10 GB/s:** impossible on the hole budget (no cap).
  - **Simulation, tower and prefix-reuse:** these subclasses need 1.57-4.21x Open's compositions (exact counts,
    model M).
  - **RIF:** a0/a1 offset rules STOP (key misses 14.1% / 57.0%; a1 repair >= 425 ms). RIF static Wmin 4/6/8 is
    STOP as specified (pf, METHOD prices). Lemma T (S_B bookkeeping-free) 5.99 > 5.15; Lemma L2 <= 1.8 ms.
  - **C-thin:** run-only predictors STOP (precision <= 4.5-4.9% against a 1.7-2.1% base). The forest DP is STOP
    at every credit basis (this recount; the scope is the CAP-1 hop policy family, s 0-5.5).
  - **SIMD forms:** P8-SIMD K-T is STOP at realised prices at V6. The R2 tower on AVX2 is STOP. The R1 lazy
    claims are STOP (corrected long share; the DRAM variant fails at the wall).
  - **word-dag A:** the content suffix DAG is STOP (a free DAG is worth <= ~4.5 ms).
  - **Envelope:** F4 plain traversal; F3 induction-derived grammars (>= 142.2 via the L3 arena); F1 on direct;
    sub-holes that keep pass1..seal, pass1..wire or chase+spell at stage prices; per-run local-R tours;
    stepping with bookkeeping; S_A bookkeeping-free stepping.
- **R1-R3.**
  - kempa-lz, sadic-grammar, cylinder-copies, compressed-permutation-ops (IMPOSSIBILITY T1/T2) and
    cut-orbit-copy-lengths: STOP.
  - orbit-ruling-sets: ceiling 42.21 < 69.74.
  - phrase-end-ranks: IMPOSSIBILITY, scoped to pf.
  - lex-phrase-starts: IMPOSSIBILITY, scoped (RS, A-IND).
  - settle-algebra, literal-streaks and identifier-core: STOP at current lambda.
  - pass1-without-arena and adaptive-R: STOP.
  - P4 (W2-a LIMIT knee) and P7 (twins v2): rejected.
- **Native.**
  - P8 scalar body: STOP (1.35-1.8x).
  - P10 prb scalar: STOP (1.32-1.40x).
  - walk16 gather form: rejected at V6 by the VM paired rule (0.856-0.869 vs 0.814 of the replaced work), and
    STOP on the i9 (GDS).
  - Literal-band fast path: about 1.5 ms only.
- **R5 (read, not re-ranked).**
  - qfree-consumer: STOP, price-hinged.
  - parse-vs-ranks: IMPOSSIBILITY for 10 GB/s.
  - Fewer band records: STOP (3.55 ms).
  - Every chase-region CONDITIONAL is STOP on the i9.

## Untested premises (each decides at least one ranked item)
1. The K-T16 gather-free own-lookup throughput: <= 1.43 ns at M fixed costs, <= 2.47 at F. The only SIMD
   measurement is the gather form, at 2.84.
2. SIMD band control/refill: <= ~11 ns/band. Scalar is measured at 15-20 (P10.2/P10.4), and lane divergence may
   cost more.
3. Per-lane path caches with no scatter (P11.4).
4. Forward-family fixed costs optimised to ~5 ns/piece: 94 -> ~25 us/blk is an estimate (P10.4 b).
5. In-situ lambda. It decides identifier-core, literal-streaks and RIF's credit side.
6. FT's A2 overlay merge, branchless, at <= 2.9 ns/piece; the FT event at <= 1.36 ns at V6.
7. RIF: A1 (a fused scan at 0.05 ns/row); moving anchors onto kept rows (a chase change with unproved
   side-effects); <= 4.78 ns per frontier event on L3-class links.
8. d_SS: gap tagging and splits at well under one step, with a construction composing only strip-strip junctions.
9. streaming-induction: fused node creation at <= 5.35 cyc/strip.
10. identifier-core opt: the fully associative LRU allowance A1 (-8.98 ms, model-only).
11. The overlap between removal sets of the visit levers (never counted).
12. That the i9-only chase residency premium of 12.52 ms (R5) is capturable by any construction.

## Wave-5 seeds (changed premises; R5-R7 topics avoided)
- **W5-1 shared-construction visit union.**
  - Changed premise: one post-wiring pass that shares the twin scan, the D->run table and the landing lookups
    across C-thin, RIF and identifier-core, priced once and credited per class.
  - Count the overlap of their removal sets on 8 fresh blocks. Each was priced standalone with its own
    selection costs; standalone they are 2-6 ms.
- **W5-2 branch-free band control for K-T lanes.**
  - Changed premise: replace the reuse search and restart scan with a SIMD compare against a fixed-window
    per-lane path cache, plus a predicated restart.
  - Count the reuse-depth distribution on captures to size the window; target <= 8 ns/band (6.6 ms x1).
  - Per-band control is the binding term (P10.2: 15-20 ns x 828K).
- **W5-3 Pass-1-emitted K-T tables.**
  - Changed premise: the fixed costs (Mv32 + pieces + balancing, 0.25-0.3 C0) are folded into Pass 1's run scan
    as streaming SoA stores rather than optimised separately.
  - Count pieces per run and the balancing splits the <= 65,536 guard forces; target <= 25 us/blk. This differs
    from R2 streaming-induction: it builds no arena, nodes or links.
- **W5-4 lane-grouped chase for the i9 residency premium.**
  - Changed premise: residency rather than count. Partition the chase into band windows so each lane group's link
    reads stay within 256 KiB.
  - Count cross-window transitions and the extra merge passes on captures, against the 12.52 ms gross premium
    (R5).
- **W5-5 address-sorted RIF frontier.** Only worth running if lambda >= ~1.1 (lane item 2).
  - Changed premise: level-synchronous frontier events with link reads radix-sorted by address, priced as
    sort + stream rather than as dependent L3 hops.
  - Count events per level and batch sizes; it must reach <= 4.78 ns/event all-in.
- **W5-6 long-visit lever.**
  - Changed premise: target the expensive class. Long words are 6.4% of visits but only 3.1-3.7% of what current
    levers remove.
  - Price the long-visit fixed overhead separately from its bytes (put_long 13.8 + 0.095/B, i9p:5033-5047).
  - Count long-long adjacencies in tour order that a fusion could merge.

## Replay
```
cd rounds/R4/ranking-1
python3 -B arith.py > arith.txt                                   # every ledger line above (no captures)
NPZ=../checks/lyndon-thin-predictor/npz                           # the R4 check's cached forest-DP blocks
python3 -B cthin_mix.py $NPZ 221 319 30 126 246 269 291 344 > cthin_mix_A.jsonl     # class mix, set A (~2 s)
python3 -B cthin_mix.py $NPZ 2 59 93 157 > cthin_mix_B4.jsonl                       # fit 4
python3 -B cthin_retune.py $NPZ 221 319 30 126 246 269 291 344 > cthin_retune_A.jsonl  # re-tune x credit x s
python3 -B cthin_retune.py $NPZ 246 269 291 344 2 59 93 157 > cthin_retune_B.jsonl
```
Blocks: set A = 221 319 246 269 291 344 (held-out) + 30 126 (fit). Set B adds the fit blocks 2 59 93 157. Both
scripts import the inventor's forest_seq/core read-only. Labels use the oracle sa (tour word lengths) for
scoring only, never for selection.

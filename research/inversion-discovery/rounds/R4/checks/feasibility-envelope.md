# R4 check: feasibility-envelope (independent adversarial check)

Status: **FINAL (2026-12-24), build-free.** Checker scripts and raw outputs: `rounds/R4/checks/feasibility-envelope/`
(`recount.py` -> `recount.jsonl`, `recount_edge.jsonl`, `recount_table.md`; `sensitivity.py` -> `sensitivity.out`;
`pieces.py` -> `pieces.out`).

**Verdict: CONDITIONAL confirmed, with the IMPOSSIBILITY list narrowed.** The counted shapes are exact on 13 fresh
blocks, and envelope.py's arithmetic reproduces. But several IMPOSSIBILITY sub-results rest on prices that are not
the cheapest cited floors (the envelope's own definition of IMPOSSIBILITY), on stale prices with sub-bar margins, or on
an O() bound used as a count. Robust exclusions: F4 plain traversal; F3 induction-derived grammars (by the L3 arena
step price, not by the stated 2.46 vs 3.48 ns argument); F1 on direct; the sub-holes that keep pass1..seal,
pass1..wire or chase+spell at stage prices (additive convention); per-run local-R tours; stepping with bookkeeping;
S_A bookkeeping-free stepping. Downgraded to CONDITIONAL or UNDECIDED: "pass1 and elimination must improve"
(ThinQ+Strips->Output, and the elimination-kept test); Runs->Tour at full hard floors; S_B bookkeeping-free stepping;
copies in Open's frame with a free oracle; every grammar on direct; BWT-derived RLSLPs "even free". F1's condition
reads <= 1.14x *plausible* floors, which is <= 1.41x the cheapest applicable (mispredict-free) floors and 1.53x the
hard floors.

## Question
Is the R4 feasibility-envelope's CONDITIONAL verdict sound, given its IMPOSSIBILITY sub-results at the 119.16 ms pf
cap (90.72 direct)? The check covers exactness of every counted shape (primary row, periodic blocks, RLE1 seams,
bucket boundaries), uncharged operations or free oracles, an independent recount on fresh blocks, and a recomputation
against the right budget with P9/P9.3 realisation applied.

## Method
- Read the candidate's file and scripts, BRIEF, MANIFEST, principal notes P1-P10, map/prices.md s0-s8, holes-output.txt,
  i9-floors.json `headroom` (both `hard_floor_cyc` and `plausible_floor_cyc`), and the R1/R2 rows the envelope cites:
  OPL K_class and row 12; VLB charged-budget table; the settle-algebra and cut-orbit-bands checks.
- **Recount with the checker's own code** (no import of counts.py or ct.py):
  - Open's shape from L and p alone (runs, 127-cut records, primary-split strips, m).
  - An explicit psi walk from p over psi = stable argsort(L): single-cycle test, F[x_t] == T, tour, visit classes.
  - The RLE1 decoder state machine, with n' and the bzip2 CRC-32 against the stored CRC.
  - LZ77 by stack PSV/NSV over sa in rank order plus a sparse-table RMQ over lcp. The first 300 copies of each block
    were brute-force checked for validity AND maximality.
  - sa, lcp and T are oracles, used for counting only.
- **Fresh blocks** (none of the inventor's 9, 59, 106, 171, 252, 309, 371, 407):
  - main set, fit 13, 77, 143, 202 and held-out 233, 270 (max r), 350 (min r), 425;
  - edge set: 54 (fit), 231 and 415 (held-out), where the primary row lies inside a thick run; 166 (fit, 1,234 RLE1
    frames) and 315 (held-out, 277 frames);
  - psi piece counts on blocks 350, 130, 270 and 233.

## Exactness: CONFIRMED (13/13 blocks)

| block | split | r | records | strips | m | p in thick | RLE1 frames | n' | CRC | 1 cycle | decode | z (own) = census | first 300 copies valid+maximal | long - cost map | z start in ident | z meet ident |
|---|---|---:|---:|---:|---:|---|---:|---:|---|---|---|---|---|---:|---:|---:|
| 13 | fit | 57,083 | 62,095 = | 3,689 = | 105,524 = | no | 42 = | 899,989 = | ok | yes | ok | 22,505 = | ok | +0 | 0.506 | 0.547 |
| 77 | fit | 65,172 | 70,090 = | 4,118 = | 109,357 = | no | 15 = | 899,986 = | ok | yes | ok | 24,772 = | ok | +0 | 0.508 | 0.542 |
| 143 | fit | 55,006 | 60,285 = | 3,456 = | 93,872 = | no | 16 = | 899,992 = | ok | yes | ok | 21,431 = | ok | +0 | 0.499 | 0.539 |
| 202 | fit | 56,125 | 61,204 = | 3,845 = | 85,700 = | no | 29 = | 899,971 = | ok | yes | ok | 21,668 = | ok | +13 | 0.575 | 0.614 |
| 233 | held | 50,535 | 55,738 = | 3,725 = | 84,789 = | no | 5 = | 899,995 = | ok | yes | ok | 19,928 = | ok | +0 | 0.511 | 0.552 |
| 270 | held | 179,972 | 185,251 = | 568 = | 199,189 = | no | 20 = | 899,981 = | ok | yes | ok | 59,392 = | ok | +0 | 0.808 | 0.851 |
| 350 | held | 47,936 | 53,132 = | 3,358 = | 85,244 = | no | 17 = | 900,000 = | ok | yes | ok | 19,110 = | ok | +0 | 0.512 | 0.552 |
| 425 | held | 52,708 | 57,592 = | 4,170 = | 104,308 = | no | 187 = | 899,819 = | ok | yes | ok | 21,256 = | ok | +0 | 0.510 | 0.546 |
| 54 | fit | 96,178 | 100,569 = | 4,291 = | 136,479 = | yes | 56 = | 899,957 = | ok | yes | ok | 35,737 = | ok | +0 | 0.552 | 0.589 |
| 231 | held | 50,268 | 55,485 = | 3,748 = | 85,771 = | yes | 32 = | 899,982 = | ok | yes | ok | 20,058 = | ok | +0 | 0.495 | 0.535 |
| 415 | held | 55,132 | 60,081 = | 3,887 = | 106,349 = | yes | 7 = | 899,998 = | ok | yes | ok | 21,931 = | ok | +0 | 0.487 | 0.523 |
| 166 | fit | 72,776 | 77,873 = | 1,654 = | 148,456 = | no | 1234 = | 898,817 = | ok | yes | ok | 27,683 = | ok | +0 | 0.570 | 0.614 |
| 315 | held | 51,716 | 56,924 = | 2,637 = | 108,464 = | no | 277 = | 899,726 = | ok | yes | ok | 20,694 = | ok | +0 | 0.531 | 0.572 |

Each "=" is an equality with manifest.tsv, block-costs.tsv or census-text lz_corpus. What this establishes:
- **Primary row.** p is retained on 13/13. The primary split of a thick run reproduces the cost-map strip count on
  the three blocks where it matters (54, 231, 415).
- **Periodic blocks.** psi is a single n-cycle on 13/13, and max lcp < n, so none of these blocks is periodic.
- **RLE1 seams and CRC.** The RLE1 state machine gives the cost map's frames and out_bytes, and the stored CRC
  verifies, including on the 1,234-frame block.
- **Bucket boundaries.** psi and LF have exactly r pieces on blocks 350, 130, 270 and 233, with no merges at bucket
  boundaries. The table-size premises are therefore exact: the smallest block is 187 / 281 / 374 KiB at 4 / 6 / 8 B
  per piece.
- **LZ77.** The checker's own LZ77 equals census-text z on 13/13.
- **Long visits.** They differ from the cost map's long_spells on block 202 (+13) as well as on the inventor's 371
  (+10). This is a definitional difference, not unique to one block, and immaterial (0.2%).
- **Identifier share (C2's "new decision count").** The share of LZ77 phrases that start in identifier bytes is
  0.487-0.808 per block, wider than the inventor's 0.493-0.586. Block 270, the max-r block, has z = 59,392 and a share
  of 0.808. Pooled shares: 0.574 over 13 blocks, 0.599 over the main 8, 0.517 over the main 8 without 270.
  - A ratio estimate with the exact C233 identifier bytes (11,467,407 / 3.57-3.67 identifier bytes per identifier
    phrase) gives **3.12-3.21M identifier phrases x1** (envelope: 3.05M) and 2.6-2.7M structured phrases.
  - "About half the parse lies in random identifiers" holds. 95% of those phrases are <= 16 B, and only 16-22% of
    identifier bytes lie in phrases >= 8 B (envelope 24.0%, census-tour 21.5%).

## Arithmetic: REPRODUCED
`sensitivity.py` reproduces envelope.out exactly on the envelope's own basis: LB_F1 104.50, rho 1.1406, 82.6% of
headroom, the five sub-hole margins, F1 direct 145.84, the Open-frame A_10 of -5.16, the g caps 26.96M / 4.30M and the
induction budget of 2.46 ns. Every price constant in envelope.py matches its cited row in i9-floors.json and
prices.md s3/s4. The cap 119.16 and direct cap 90.72 are the map's (s0/s2, price_body.out), and they are the right
budget for a 10 GB/s envelope.

## Findings (most decisive first)

### 1. Basis inconsistency: the F1 IMPOSSIBILITYs use plausible floors, not the cheapest cited floors (STRONGEST)
The envelope defines IMPOSSIBILITY as "LB_F > 119.16 with every event priced at the cheapest applicable cited floor".
F1 prices Open's stages at i9f's `floor_10t_ns`, which is `plausible_floor_cyc` / 4.881. The same i9f entries cite
lower hard floors: elimination 13 cyc (llvm-mca V6, mispredict-free) against plausible 26 ("+ ~13 cyc irreducible
mispredicts"); spell_settle 3.78 against 5.78; wiring 0.7 against 1.05; seal 20 against 28.9; arena 30 against 38;
pass1 3.97 (thin path) against 5.2.

The envelope itself uses the 13-cycle elimination floor (F3: "even the V6 kernel's mispredict-free ... 13 cyc") and
the pass1 hard floor (F2's floor-priced front). The **mixed** basis below takes the mispredict-free floor where the i9f
basis string names mispredicts as the gap (elimination, wiring, spell). It keeps the plausible value where the gap is
necessary work or a latency chain: pass1 5.2 for thick runs, arena 38, seal 28.9 (register chain), and chase 0.9326
(memory level).

| quantity | plausible (envelope) | mixed (cheapest applicable) | hard (all hard floors) |
|---|---:|---:|---:|
| LB_F1 (additive) | 104.50 | **84.60** | 77.74 |
| required realisation rho | 1.1406 | 1.4094 | 1.5340 |
| share of stage-to-floor headroom needed | 82.6% | 66.9% | 62.7% |
| pass1 kept at pf (rest at floors) | 120.50 BLOCKS (-1.34) | 100.60 ok | 97.85 ok |
| elimination kept at pf | 119.64 BLOCKS (-0.48) | 106.85 ok | 99.99 ok |
| spell_settle kept at pf | 133.48 BLOCKS (-14.32) | 124.46 BLOCKS (-5.30) | 117.60 ok (+1.56) |
| ThinQ+Strips->Output (cap 85.76) | 87.11 excl. (-1.35) | 67.21 **FEASIBLE (+18.55)** | 64.46 FEASIBLE |
| ThinQ+Bands->Output (cap 37.91) | 62.11 excl. | 49.32 excl. | 49.32 excl. |
| Links->Output (cap 28.92) | 56.40 excl. | 45.51 excl. | 45.51 excl. |
| Runs->Tour (spell kept, cap 58.58) | 72.88 excl. | 63.86 excl. (-5.28) | 57.00 **FEASIBLE (+1.58)** |
| Runs->Links (cap 20.51) | 48.10 excl. | 39.09 excl. | 32.23 excl. |
| F1 on direct (cap 90.72) | 145.84 excl. | 125.94 excl. | 119.08 excl. |

Consequences:
- Verdict item 3 ("10 GB/s needs pass1, elimination and spell_settle all to improve") holds only on the plausible
  basis. At the cheapest applicable floors only spell_settle blocks, by 5.3 ms. Pass1 and elimination can each stay
  at today's price.
- The ThinQ+Strips->Output exclusion fails on every basis except the plausible one. Runs->Tour fails at full hard
  floors.
- F1's condition becomes "<= 1.41x the mispredict-free floors (66.9% of headroom)". It is still a constant-factor
  programme, but less extreme than "1.14x / 82.6%".

### 2. Stale-price margins below one bar (pass1, elimination, Open-frame copies)
- **Elimination kept.** The margin is 0.48 ms at pf 11.00 ns and 0.11 ms at i9f's own 10T price of 10.862. The price
  is stale (prices.md s3), and the envelope's caveat mentions only pass1.
- **Pass1 kept.** This is feasible at i9f's 10T price of 1.8725 ns (117.67 < 119.16) and at R3's bottom-up 21.86 ms.
- **Copies in Open's frame with a free oracle** (verdict item 4, A_10 = -5.16). The margin is -0.78 ms with the
  floor-priced consumer (29.71). It becomes +2.05 at the i9f 10T pass1 price (floor consumer) and +6.38 at R3's pass1
  (cited consumer). It flips at pass1 <= 32.61 ms (floor consumer) or <= 28.24 ms (cited consumer), against 33.39 today.
- In practice the frame stays dead: at most 6-11 ms would remain for 5.8M non-local phrase-end ranks, about 1-1.8 ns
  each. But this is a **stale-price exclusion, not an IMPOSSIBILITY**.

### 3. "Every grammar on direct" and "BWT-derived RLSLP even free": non-floor consumer prices and an O() count
- **F3 on direct.** The "g cap 4.30M < z" argument uses OPL's K_di = 77.15, which includes the direct route's
  separate-pass settle (rle1 3.628 + crc 12.752).
  - With the envelope's own D1 direct floor (CRC 0.0481/B, RLE1 fused: consumer 71.05), the cap is **6.23M > z =
    5.82M: not excluded** (89.43 against 90.72 at g = z).
  - With the CRC at its 10T price of 0.0608 it is excluded, by 1.37 ms.
  - With a mispredict-free rule visit (1.33 instead of 3.155 = 1.33 + 0.5 x 3.65) it is not excluded on any variant
    (cap 10.2-14.8M).
  - So it is UNDECIDED on basis F. It is practically dead (real g > z, acquisition not free), but z <= g alone does
    not exclude it.
- **BWT-derived RLSLP.** "0.274 n = 57.46M rules" is r log2(n/r) at constant 1, an O() upper bound and not a count.
  Even at that count, with a mispredict-free rule visit the free-acquisition cap is 63.96M (cited K) or 67.25M
  (floor K), above 57.46M. So "IMPOSSIBILITY even with free acquisition" is unsupported. The real obstruction is
  acquisition: run-boundary SA samples, #119.
- The general-grammar cap g <= 26.96M is likewise 2.4x sensitive to the assumed half-mispredict per rule (63.96M at
  1.33 ns).

### 4. F3 induction-derived: right conclusion, wrong argument
- The stated argument compares a 2.46 ns budget with ">= 3.48 ns realised". The 3.48 ns comes from P9's
  forward-simulation F-piece step, which is not a Rauzy step.
- The budget assumes 3.155 ns per rule (half a mispredict). Yet the text claims "even the mispredict-free 13 cyc
  (2.66 ns) is above the budget". With mispredict-free rule visits the budget is 4.29 ns, and the 13-cycle step fits:
  90.18 ms total, not excluded. With rules = r - 1 at 3.155 ns and the 13-cycle step it is also not excluded (117.81).
- **The exclusion is nevertheless robust by the arena size.** psi has exactly r pieces (checked), so every block's
  r-piece arena is >= 281 KiB at >= 6 B/node, beyond the i9's 256 KiB L2. The applicable step price is
  elim_step_l3_v4d: 9.39 ns 1T, 18.0 ns 10T (i9p:5026). (r - 1) x 9.39 = **142.2 ms > 119.16 from the steps alone**.
- At the plausible 26-cycle step it is also excluded whenever rules >= (r - 1)/1.56 (margin 4.1-11.4 ms).
- Restate the exclusion on the L3-arena basis.

### 5. S_B bookkeeping-free stepping: UNDECIDED at the cap, not "excluded by 8.7 / 3.7"
- VLB prices navigation at chase + wiring floors (plausible wiring 0.2151). At the hard wiring floor (0.7 cyc) with
  the envelope's own floor-priced consumer and hard pass1 front, L=128 and G_B = 0.7 G_A give **119.02 against
  119.16 (+0.14)**.
- Over G_B = 0.65-0.75 G_A ("about 0.7x" in VLB) and L in {128, 255} the margin spans -1.56 to +1.84 ms. This class
  returns to UNDECIDED, now at the cap. It was already labelled optimistic (free sources).
- S_A bookkeeping-free stepping stays excluded (125.06, -5.9), as do the per-run local-R tours (S_A 160.5, S_B 129.2)
  and stepping with bookkeeping (S_B 126.2).

### 6. Additive floors in a fused walk (scope caveat on every F1 floor exclusion)
- The 10T chase floor (0.9326 ns) is memory-level: 5.60 ns serial over 6 effective LFB lanes. Spell_settle's floor
  is port-level. In a fused chase+spell walk the miss latency can overlap spelling work, so the per-visit floor may be
  max(chase, spell) rather than their sum.
- Under that combination LB_F1 is 79.72 (plausible) or 57.16 (hard). ThinQ+Bands->Output becomes feasible (37.34 vs
  37.91 plausible; 28.74 hard), and Links->Output becomes feasible at hard floors (24.93 vs 28.92). F1 on direct stays
  excluded (98.50 vs 90.72 at fused-hard).
- The campaign's pricing (holes.py, plan.py, prices.md s7) is additive, so these are convention-scoped results. The
  envelope should say "additive" wherever it says "lower bound". The sub-hole whose exclusion survives every basis,
  including fusion, is Runs->Links (keeping chase+spell at stage prices; no chase in the body).

### 7. Realised basis: P9.3 not applied; one STOPped lever counted as surviving
- **P9.3 directive.** P9.3 says to use about 2.85 ns per interval-walk event (exact AVX2 walk16, 2.82-2.88 ns/lookup on
  the VM, about 6 VM cycles). The envelope instead calls the 17-cycle scalar floor2 "the best bookkeeping-free
  dependent step measured" and uses 3.48 ns.
- **F2 allowance at P9.3.** 85.07/2.85 = 29.85M events = **1.97 per run** (5.13 per phrase; 1.14 per run with the
  pessimistic consumer), against the stated 1.61.
- **Cut-orbit Tier B at P9.3.** 43.04 ms from the candidate's 33.86, or 47.78 from the R2 check's corrected central
  38.6, against Open's 47.84. "At or above Open's stage price" holds only from the checked value. The conclusion that
  Tier B is no construction lever stands.
- **Section G lever sum.**
  - Settle W is **STOP** on par_fused per R2/checks/settle-algebra.md, so it is not a surviving 8.9 ms lever.
  - P8-SIMD is break-even to about one bar per P9.3 (full estimate 50-65 ms against Open's 48-70 VM), not "<= 13".
  - The overlapping upper-end sum therefore falls from 55.3 to about 41 ms. This strengthens "no slack on the
    realised basis".

### 8. Wording over-claims (no number changes)
- "Every decoder-realisable copy-constructor class is excluded" and "No constructor exists" should read "every
  *enumerated* class" and "no constructor is *known*". The open window is exactly the non-enumerated classes.
- "This covers every published RLBWT->LZ77 conversion (Theta(n) LF/Phi steps)": Kempa's 2019 conversion takes
  O(n/log_sigma n + r polylog n) time and is not a Theta(n)-step walk. It is covered separately by kempa-lz
  (fixed-power sampling), so the coverage holds but the sentence is wrong.
- "Every psi/LF table exceeds L2 on all 233 blocks" holds at >= 6 B/piece. At 4 B/piece, 176/233 blocks are under
  256 KiB. This is immaterial: F4 is excluded at the L1 MLP price (139.7) and at the P9.3 realised walk (611.5 ms).
- P6's identifier floor is priced at the 1T 1.15 ns inside a 10T budget. At 1.33 ns it is 15.25 ms, leaving 69.8 ms,
  i.e. 25.2-26.7 ns per structured phrase (stated: 26).

## Uncharged operations and free oracles
None of the exclusions contains a free oracle or an uncharged operation. The uncharged items (R(L) band construction,
free sources, free acquisition) are labelled, and each one makes its exclusion conservative. The defects run the other
way: over-charges that hold up IMPOSSIBILITY labels. These are findings 1-6: plausible floors instead of the cheapest
cited floors, stale pf prices, the direct route's separate-pass settle, half a mispredict per rule visit, an O() bound
used as a count, and additive memory-level plus port-level floors.

## Corrected envelope (x1 ms pf; cap 119.16, direct 90.72)

| family / sub-result | envelope | corrected |
|---|---|---|
| F0 D1 | 13.85 / 55.19 direct | confirmed |
| F1 Open's events | CONDITIONAL, LB 104.50, rho 1.1406 | CONDITIONAL, LB **84.60** at the cheapest applicable floors (77.74 hard; 104.50 plausible), rho 1.41 (1.53 hard; 1.14 plausible). Additive convention |
| F1 "pass1, elimination, spell must all improve" | IMPOSSIBILITY | only spell_settle blocks at the mixed basis (-5.3), none at hard floors; pass1 and elimination margins (1.34 / 0.48) are within stale-price error |
| F1 sub-holes | 5/5 excluded | robust: ThinQ+Bands->Output, Links->Output, Runs->Links (additive); Runs->Tour excluded at the mixed basis (-5.28), feasible at hard floors; **ThinQ+Strips->Output FEASIBLE** (+18.55 mixed) |
| F1 on direct | IMPOSSIBILITY | confirmed on every basis (>= 98.5 vs 90.72) |
| F2 copy family | CONDITIONAL, A <= 85.07 (5.62 ns/run) | confirmed; floor-priced consumer A <= 89.45; P9.3 realised <= 1.97 events/run; about half the phrases (3.1-3.2M x1) in identifiers |
| F2 enumerated constructor classes | all excluded | excluded except S_B bookkeeping-free stepping: **UNDECIDED** (+0.14, range -1.6..+1.8) |
| F2 copies in Open's frame, free oracle | IMPOSSIBILITY | excluded only at stale pf pass1 (flips at pass1 <= 32.6 ms); practically dead |
| F2 on direct | CONDITIONAL, A <= 13.57 | A <= 19.67 (1.30 ns/run) at the D1 direct floor; still below one L2 MLP hop per run |
| F3 general | g <= 26.96M | g <= 26.96M at 3.155 ns/rule; 63.96M if rule visits are mispredict-free |
| F3 BWT-derived RLSLP "even free" | IMPOSSIBILITY | **UNDECIDED** (O() count; not excluded at 1.33 ns/rule); dead on acquisition, not on size |
| F3 induction-derived | IMPOSSIBILITY | confirmed via the L3 arena: (r - 1) x 9.39 ns = 142.2 > 119.16 from steps alone |
| F3 on direct | IMPOSSIBILITY | **UNDECIDED** (g cap 6.23M > z at the D1 direct floor) |
| F4 plain traversal | IMPOSSIBILITY | confirmed (>= 139.7 at the L1 MLP price; 611.5 at the P9.3 realised walk) |

## Verdict
**CONDITIONAL (scoped) confirmed. The IMPOSSIBILITY sub-results are partly withdrawn.**
- **Exact:** 13/13 fresh blocks, including 7 held-out ids, 3 with the primary row in a thick run, 2 heavy-RLE1
  blocks, and the min-r and max-r blocks. The checks cover counts, decode, CRC and n', the single cycle, and an LZ77
  identical to census.
- **Main correction.** The envelope draws IMPOSSIBILITY at i9f's *plausible* floors, while its own definition and its
  own F2/F3 usage call for the cheapest cited floors. Moving to those floors, together with the stale-price margins,
  removes "pass1 and elimination must improve", ThinQ+Strips->Output, S_B bookkeeping-free stepping, Open-frame copies
  with a free oracle, every grammar on direct, and BWT-derived RLSLPs from the IMPOSSIBILITY list.
- **What is left for 10 GB/s.**
  - An F1 constant-factor programme at <= 1.41x the mispredict-free floors. Spell_settle is the one stage that must
    improve.
  - Or an F2 run-only parse constructor at <= 85-89 ms (about 2 realised interval-walk events per run), about half of
    whose phrases lie in random identifiers.
  - No structural lever in R1-R3/P9/P10 covers the 69.74 ms gap. The realised lever sum is at most about 41 ms.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/checks/feasibility-envelope
python3 recount.py 13 77 143 202 233 270 350 425 > recount.jsonl      # ~10 s; oracles sa/lcp/T for counting only
python3 recount.py 54 231 415 166 315 > recount_edge.jsonl              # ~6 s; primary-in-thick and heavy-RLE1 blocks
python3 sensitivity.py > sensitivity.out                                # arithmetic, < 1 s
python3 pieces.py 350 130 270 233 > pieces.out                          # psi/LF piece counts, ~20 s
```
Pins: master 9792490c, cost map 0.5.35 (i9-floors.json e7287b30), corpus SHA-256 82f65ace...

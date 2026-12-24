# R3 post-p8-residual: the Runs->Output residual after P8, and which structure can remove it

Status: CHECKPOINT 1 (ledger done; mechanism screening in progress). Build-free. Owner: R3 inventor "post-p8-residual".

## Question
Assume P8 (forward band simulation) replaces arena + elimination + seal. Build the exact x1 par_fused ledger of the
remaining Runs->Output span (Pass 1, P8 construction, wiring, chase, spell/settle) split by visit class
(identifier-streak literal, other literal, inline, long), compare with the 10 GB/s cap (119.16 ms) and the R1
visit-lower-bound floors, then propose and price ONE exact mechanism for the largest residual that reduces paid
row acquisitions or removes a pass.

## Plan
1. Read BRIEF, principal P1-P8, map/*, R1 visit-lower-bound + oracle-price-list, R2 identifier-core + settle-algebra.
2. Ledger: stage ms from map/prices.md s3 (pf), spell_settle weights split by class with census-tour 2.1/2.2 counts;
   chase/wiring per visit; pass1 per record; P8 construction from principal P8 price.
3. Gap to 10 GB/s cap; compare with D1/A1/B2 floors.
4. Mechanism candidates (price or reject fast): 16-bit fenced links (L2 chase table), literal bands chased through
   thin queues without wiring, chase+spell fusion for literal visits, second-level retained set inside long regions.
5. Counts on fresh blocks (numpy), charged budget, verdict.

## Mechanism (exact)
(pending)

## Exactness
(pending)

## Counts
### C1. Post-P8 ledger counts (24 fresh blocks; `ledger_counts.py`, raw `ledger24.jsonl`)
Blocks (none used by the P8 screens, census-tour S12 or R1 visit-lower-bound): fit 22 178 136 77 3 30 57 116 19 89 160 204;
held-out 248 411 375 270 223 280 341 395 240 299 361 423. n 21,599,673, m 2,651,202 (9.98% of x1 m). Per block, records,
m, strips equal block-costs.tsv exactly (8/8 checked); P8 bands = Open sealed bands within 1; long visits = long_spells
except block 375 (+11, the known census discrepancy).
**P8 step count correction:** sum_B (w_B - 1) per block is 0.157-0.637 m (identifier-heavy blocks have large m and few
steps), so the principal's pooled 0.553 m (6 smaller-m blocks) does not scale. Fits over 24 blocks: steps = 0.3343 x
put_bytes (rel-rms 7.6%) -> **x1 11.00M = 0.414 m**; = 4.04 x elimination steps -> 10.77M; = 101.8 x bands_long -> 10.87M.
Long bands carry ~90% of steps (long 13.1-14.2 ms, inline 1.5-1.6 ms at 1.33-1.433 ns).

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)

## Ledger (checkpoint 1; x1 ms par_fused, `ledger.py ledger24.jsonl` -> `ledger.out`)
Prices (map/prices.md s3 = stage_table.out pf rows): pass1 2.0462 ns/record; wiring 0.2212 ns/row + 3.760 ns/band
(weights 0.654/0.346); chase 1.4331 ns/visit; spell_settle 60.427 ms = 0.4935 m (1.1224 ns/visit) + 0.2665 long_spells
(9.4305 ns) + 0.24 out_bytes (0.0692 ns/B); rle1+crc rows 0.159 ms. P8 (principal P8, CONDITIONAL): steps 11.00M x
1.33 (rand_hop_mlp_open_l2 10T, i9p:4961; the principal used the 1T 1.15) .. 1.4331, band finish 5.92/band (seal floor
10T), F-piece table 7.79/strip (strip-construction floor 10T). Class shares of records/bands/steps from the 24 blocks
(thin-run record split 1/w over its rows; band costs split by row shares), normalised to x1 totals.

| class | visits | bytes | pass1 | P8 steps | P8 finish | F-pieces | wire rows | wire bands | chase | spell m | spell long | bytes+check | total | ns/visit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| ident-lit | 11,467,407 | 11,467,407 | 17.93 | 0 | 0.79 | - | 2.54 | 0.50 | 16.43 | 12.87 | 0 | 0.80 | 51.87 | 4.52 |
| other-lit | 10,205,506 | 10,205,506 | 7.47 | 0 | 1.93 | - | 2.26 | 1.23 | 14.63 | 11.45 | 0 | 0.71 | 39.68 | 3.89 |
| inline | 3,186,535 | 17,563,701 | 2.07 | 1.49-1.60 | 1.56 | - | 0.70 | 0.99 | 4.57 | 3.58 | 0 | 1.23 | 16.19-16.31 | 5.08-5.12 |
| long | 1,708,133 | 170,461,048 | 1.97 | 13.14-14.16 | 0.61 | - | 0.38 | 0.39 | 2.45 | 1.92 | 16.11 | 11.92 | 48.88-49.90 | 28.6-29.2 |
| thick (strips) | - | - | 3.97 | - | - | 5.88 | - | - | - | - | - | - | 9.85 | - |
| **total** | 26,567,581 | 209,697,662 | 33.41 | 14.63-15.76 | 4.90 | 5.88 | 5.88 | 3.11 | 38.07 | 29.82 | 16.11 | 14.66 | **166.47-167.61** | |

Post-P8 Runs->Output = 166.5-167.6 ms (Open 188.90; P8 saves 21.3-22.4, more than the principal's 15.9-20.1 because
of the step-count correction). **10 GB/s cap 119.16 -> gap 47.3-48.5 ms.** Literal visits (ident + other) = 91.6 ms =
55% of the body; long 29%; inline 10%; strips 6%.

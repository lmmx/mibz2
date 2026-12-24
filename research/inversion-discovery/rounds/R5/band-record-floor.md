# R5 band-record-floor: a floor on per-band construction handling, and constructions that emit fewer or batched records

Status: CHECKPOINT 2 (2026-12-24): counts done on 8 fresh blocks (exact Open replay checked); pricing in progress.

## Question
P10/P10.2 show realised band-for-band constructions are dominated by per-band handling (scalar: 1-3 mispredicts,
restart scan, reuse search, word copy, 5 record stores; P10.2: emission ~5 ns/band VM, band start 15-20 ns VM).
(1) Rigorous scoped floor for constructions that emit one record per sealed band (stores, word bytes, per-band
control at catalogue prices, with and without branch exits); room under Strips->Bands 39.79 (V6 35.28) if lookups
were free. (2) Records per MAXIMAL band or per component, sealing left to the consumer: what the chase/spell pays per
visit, and exact counts of visits that cross a sealed boundary inside a maximal band. (3) Branch-free batched band
records (terminal-mask compaction over 8-16 lanes, fixed overlapping stores into a slack tape): per-band price.

## Counts (exact; 8 fresh blocks, 4 fit + 4 held-out)
Blocks 196 141 118 52 (fit) and 257 417 311 272 (held-out); none used by P8/S12/R1-R4 screens. Raw:
`band-record-floor/counts8.jsonl` (per block), `band-record-floor/agg8.txt` (pooled). Open replay
(`open_bands`, verbatim copy of R3 fsim.py) equals block-costs.tsv bands/short/long/final_nodes/steps/m on all 8;
maximal bands, coalescable boundaries and tour-same-band counts equal census-tour's elim_fit/held jsonl on all 8.

Pooled (8 blocks): m 926,919; sealed bands 27,704 (literal 15,346, short 8,696, LONG 3,662); final nodes 27,294;
R-components 18,289; strips 24,728; word bytes 427,772 (LONG 366,669, distinct LONG 234,104).

| quantity | 8 blocks | ratio | x1 (exact where known) |
|---|---:|---:|---:|
| maximal bands P_G | 20,078 | 0.7247 of sealed | 598,260 (census-tour 2.3) |
| sealed boundaries inside maximal bands | 7,626 | 0.2753 | 229,598 |
| ... of them literal-literal | 7,119 | 0.9335 | 213,994 |
| ... crossing an R-component boundary | 7,567 | 0.9923 | |
| ... inside one final node | 0 | 0 | |
| literal records after maximal merge | 8,227 | 0.536 of literal | |
| tour steps in same sealed band | 4,971 | 0.536% of m | 117,632 |
| tour steps in same maximal band | 6,972 | 0.752% of m | 179,954 |
| tour steps crossing a sealed boundary inside a maximal band | 2,001 | 0.216% of m | 62,322 |
| rows in maximal bands holding >= 2 sealed bands | 509,567 | 55.0% of m | |
| translation pieces (tau: I-adjacent only, any word) | 19,587 | 0.9755 of maximal | |
| rows in tau pieces holding >= 2 maximal bands (need word resolution) | 127,578 | 13.76% of m | |
| maximal-band pieces per R-component (sum) | 27,645 | 1.377 of maximal | |
| rows in components holding >= 2 pieces (need resolution) | 358,445 | 38.67% of m | |
| segments (component x first-step F-piece): literal / non-literal | 15,346 / 6,455 | literal = literal bands exactly | |
| non-literal bands per non-literal segment 1/2/3/4-7/8-15/16+ | 4,626/963/328/386/98/54 | | |

Laws checked on all 8 blocks: every sealed band lies in one R-component and one segment; a band is literal iff its
segment's first-step piece is an R-block (psi lands in R); no segment mixes literal and non-literal bands.

Branch statistics (in-sample Bayes error = minimum mispredicts of ANY predictor that sees only the last h outcomes of
that branch; optimistic, so a lower bound for that predictor class):

| outcome stream | n | h0 | h1 | h2 | h4 | h8 |
|---|---:|---:|---:|---:|---:|---:|
| band class (lit/inline/LONG), seal (I) order, per band | 27,704 | 0.446 | 0.431 | 0.391 | 0.360 | 0.222 |
| band class, D (row) order, per band | 27,704 | 0.446 | 0.237 | 0.192 | 0.183 | 0.142 |
| exact next word length (cap 65), D order, per band | 27,704 | 0.446 | 0.355 | | | |
| same, non-literal only, per nl band | 12,358 | 0.774 | 0.565 | | | |

K = 8 lockstep lane walk (counting model, ideal D-order queue; non-literal bands only, literals by the segment merge):

| workload | lane-steps / nl band | group-steps / nl band | q = P(any terminal) | c=1 / c=2 / c=3 / c>=4 group-steps | guard err h0 / h8 / h16 per nl band |
|---|---:|---:|---:|---|---|
| P8 (lane-steps = word bytes) | 33.37 | 4.28 | 0.165 | 6,202 / 1,723 / 603 / 207 | 0.707 / 0.512 / 0.230 |
| P10 own lookups (prefix reuse rule) | 12.28 | 1.65 | 0.277 | 2,421 / 1,536 / 860 / 844 | 0.458 / 0.254 / 0.089 |
| P8, segment-serial lanes (no seeding) | 33.37 | 7.11 | 0.117 | 8,575 / 1,446 / 221 / 53 | 0.833 / 0.676 / - |
| P10, segment-serial lanes | 12.28 | 2.47 | 0.208 | 3,167 / 1,654 / 857 / 669 | 0.514 / 0.316 / - |

## Mechanism or bound (exact)
(in progress: floor F0/F1/Fchain; maximal-record lemma; batched emitter BE)

## Exactness
(pending)

## Charged budget
(pending)

## Verdict
(pending; working: per-band floor is no obstruction; record-count reduction STOP; batched emitter CONDITIONAL)

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/band-record-floor
python3 brf_counts.py 196 141 118 52 257 417 311 272 > counts8.jsonl   # ~1 s
python3 brf_agg.py counts8.jsonl > agg8.txt
```

# Check: R5 band-record-floor (independent adversarial check)

Status: IN PROGRESS (skeleton, 2026-12-24).

## Question
Does the R5 candidate "band-record-floor" hold? Its three claims:
1. B1: per-band handling floors at 0.58-1.19 ns/band branch-free (F0), 0.91-4.01 ms with one exit/band (F1); so no
   per-band floor obstructs band-for-band constructions.
2. B2: fewer records (maximal bands, translation pieces, components) STOP at <= 0.44 bar.
3. B3: batched emitter BE executable, priced 3.03 / 4.47 / 8.75 ns/band (static/realised/pessimistic) vs Open 11.68.

## Plan
- Read scripts (brf_counts.py, brf_agg.py, brf_price.py, MaximalMin.lean); check open_bands replay vs block-costs.
- Recount decisive quantities on >= 3 blocks NOT used by the inventor (inventor: 196 141 118 52 257 417 311 272;
  also avoid P8/R3 screen blocks 16 47 120 194 305 359 367), including held-out ids.
- Adversarial exactness: primary row (p in R, width-1 piece), periodic blocks, RLE1 seam, bucket boundaries,
  literal law L2 (segment = literal band), L3 (bands partition segments), maximal-band merge.
- Uncharged operations / free oracles: segment construction (R4 piece-table merge), the 62-uop slot, the byte-log
  transpose, wiring under D-order (A-wireD), LONG-in-place (A-tape), dedup loss, seeding.
- Recompute budget with P9/P10 realisation evidence (P10.2: 15-20 ns per band start VM; P10.4: ~15 ns non-literal
  band control).

## Progress
(pending)

## Verdict
(pending)

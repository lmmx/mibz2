# R4 check: simd-realisation (independent adversarial check)

Status: RUNNING (skeleton, 2026-12-24). Build-free. Scripts and raw outputs in
research/inversion-discovery/rounds/R4/checks/simd-realisation/.

## Question
Does R4 simd-realisation's claim hold?
- P8-SIMD (K-T16/K-T8 gather-free transposed loads, balanced K=3, seeded components): CONDITIONAL ~1 bar
  (F 29.85 / M 40.15 / R 57.41 ms vs Strips->Bands 39.79).
- R2 tower: STOP for AVX2 realisation.
- R1 lazy claim: CONDITIONAL, c_t exposed 0.359 ns.

## Plan
1. Exactness attack: K-T transition (window <= 3 after K=3 balancing, u16 field widths, sub-piece
   translation), seeded left-margin rule (glue law both directions), literal bands, primary row, periodic
   block, RLE1 seam, bucket boundary.
2. Uncharged operations / free oracles in bal.py, drain.py, split2.py, price.py.
3. Independent recount on >= 3 fresh blocks (incl. held-out): bands == Open, lookups, lane-steps,
   balancing growth, window positions, u16 range, drain factors.
4. Re-price against Strips->Bands 39.79 with P9 realisation evidence (2.82-2.88 ns/lookup realised SIMD VM;
   scalar 7.9+ ns) and the right rows from map/prices.md.

## Findings
(pending)

## Verdict
(pending)

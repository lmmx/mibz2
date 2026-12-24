# R4 check: simd-realisation (independent adversarial check)

Status: RUNNING (2026-12-24). Build-free. Scripts and raw outputs in
research/inversion-discovery/rounds/R4/checks/simd-realisation/.

## Question
Does R4 simd-realisation's claim hold?
- P8-SIMD (K-T16/K-T8 gather-free transposed loads, balanced K=3, seeded components): CONDITIONAL ~1 bar
  (F 29.85 / M 40.15 / R 57.41 ms vs Strips->Bands 39.79).
- R2 tower: STOP for AVX2 realisation.
- R1 lazy claim: CONDITIONAL, c_t exposed 0.359 ns.

## Plan
1. Exactness attack: K-T transition (window <= 3 after K=3 balancing, u16 field widths, sub-piece
   translation), seeded left-margin rule, serial restart window, literal bands, primary row, periodic
   block, RLE1 seam, bucket boundary.
2. Uncharged operations / free oracles in bal.py, drain.py, split2.py, price.py.
3. Independent recount (own code, own serial-margin simulator = the mechanism, not the glue law) on 8 fresh
   blocks: fit 3 67 132 186, held-out 223 289 357 411 (none used by the inventor, P8, R2-K4 or R3-pass1).
4. Re-price against the right budget with P9 realisation evidence.

## Findings so far (pricing, from the round files; recounts pending)
F1. Wrong budget. R2 RANKING-2 K2 (and principal P10.3) moved Strips->Bands to the V6 budget: replaced
    47.84 -> 43.33 (shipped V6b step, elim_step_l2_v6 4.5 ns, i9p:5012-5019), bar budget 39.79 -> 35.28.
    RANKING-2 W3-3 explicitly says "reprice P8-SIMD ... against the V6 budget 35.28". The candidate uses
    39.79. At 35.28 its own tiers give F +5.43 (1.67 bars), M -4.87 (0.40 bar), R -22.1.
F2. P9 realisation not applied to the walk. Every lane-step tier (F 1.33 = one MLP hop, M 1.77, R 1.99) is
    below the only measured SIMD interval-walk realisation (P9.3 walk16, 2.82-2.88 ns/lookup VM), which P9.3
    directs to use as THE realised price ("not one MLP hop"); RANKING-2 K5 applies it so to the tower.
    K-T is an unmeasured static design (uop count + an x1.6 factor applied only to the non-memory part).
F3. Paired-ratio check mis-paired: the candidate divides its VM estimate (50-65) by Open 48-70 taken across
    different sessions. P10/P10.2 paired sessions give Open's replaced stages ~55-61 ms VM, and P10.2 adds
    ~8 ms of per-band refill that P9.3's 50-65 omitted.
(details and recomputation below as they land)

## Verdict
(pending)

# R4 check: feasibility-envelope (independent adversarial check)

Status: IN PROGRESS (checkpoint 1, 2026-12-24). Checker scripts and raw outputs:
`rounds/R4/checks/feasibility-envelope/`.

## Question
Is the R4 feasibility-envelope's CONDITIONAL verdict (with IMPOSSIBILITY sub-results) sound?

## Plan
1. Re-derive cap use (119.16 / 90.72; map/prices.md s0/s2) and every family LB from cited rows.
2. Sensitivity of each IMPOSSIBILITY to stale prices, floor vs stage basis, and P9/P9.3 realisation.
3. Independent recount on fresh blocks (not 9,59,106,171,252,309,371,407), incl. held-out ids:
   Open event counts, periodicity, CRC/RLE1, primary, tour classes (own psi walk), LZ77 (own LPF), identifier
   phrase share.
4. Verdict.

## Findings so far (checkpoint 1; arithmetic only, scripts pending)
- Cited floors (i9-floors.json headroom) and prices (prices.md s3/s4) match envelope.py constants.
- F1 "keep at pf, rest at floors": elimination margin is 0.48 ms (0.06 bar) on a STALE price; pass1 1.34 ms is
  feasible at i9f's own 10T price 1.872 ns (117.67 < 119.16). Only spell_settle blocks robustly (14.3 ms).
- F2 Open-frame "IMPOSSIBILITY even with a free oracle": at the floor-priced consumer the margin is 0.78 ms; at
  R3's bottom-up pass1 (21.86) the frame has +6.4 ms room even at the cited consumer.
- F3 on direct: rests on the direct route's stage-priced settle (rle1 3.628 + crc 12.752). With the D1 direct floor
  (CRC 0.0481/B, fused RLE1) the g cap is 6.23M > z = 5.82M at 3.155 ns/rule: NOT excluded on basis F.
- F3 BWT-derived RLSLP: "0.274 n rules" is r log2(n/r) evaluated at constant 1 (an O() upper bound), not a count.
- P9.3 (SIMD walk16, 2.82-2.88 ns/lookup VM) supersedes the envelope's "best measured step ~17 cycles" (3.48 ns).
- F4 "every psi/LF table exceeds L2 on all 233 blocks": true only at 8 B/piece; at 4 B/piece 176/233 blocks are
  < 256 KiB. Immaterial: F4 is excluded at the L1 MLP price and at the P9.3 realised price.
- settle W listed as a surviving lever, but R2/checks/settle-algebra.md corrected it to STOP on par_fused.

## Verdict
(pending)

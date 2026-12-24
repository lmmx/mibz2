# Check: R7 segment-stitch-delivery (adversarial, independent)

State: SKELETON (2026-12-24), round R7 check, build-free.

## Question
Is the inventor's CONDITIONAL (D0 1.90-5.86 ms; D-stitch 7.33-32.06 ms; relief 16.0-26.5 ms vs radix; scoped
IMPOSSIBILITY "successor = rank"; STOP segment-independent parsing; S_B window shrinks) exact, fully charged and
correctly budgeted against A_10 = 72.0 ms (4.76 ns/run)?

## Plan
1. Exactness attack: primary row, periodic blocks, multi-cycle crafted L, RLE1 seam, bucket boundary, acceptance test.
2. Uncharged operations / free oracles: record table fill, anchor choice (r0 = record at row p), visited field, re-basing,
   K consumer gathers, emission.
3. Independent recount on >= 3 fresh blocks (include held-out ids) not in {20,56,91,178,229,278,297,361}.
4. Recompute costs with P9/P10 realisation; compare to A_10 and to the S_B window.

## Progress
(pending)

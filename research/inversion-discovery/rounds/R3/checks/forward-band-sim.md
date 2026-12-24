# R3 check: forward-band-sim (adversarial, independent)

Status: IN PROGRESS (2026-12-24). Checker: R3 adversarial check of `rounds/R3/forward-band-sim.md`.
Scripts and raw outputs: `rounds/R3/checks/forward-band-sim/`.

## Question
Refute or confirm the candidate's claims:
- V0 (P8 formalised) exact; V1 STOP; FT (forward interval tower) exact and CONDITIONAL at Tier B 37.64 ms
  vs Strips->Bands 39.79 pf (margin 2.15 ms, break-even 6.80 ns/event).

## Plan
1. Exactness: independent re-implementation of FT from runs + p only (no reuse of candidate code), compare to
   Open band list (verify.py replay / block-costs.tsv) on >= 3 fresh blocks incl. held-out; small exhaustive
   blocks (all primary rows), periodic/multi-cycle, p inside thick run.
2. Charging: list every operation from runs + p the candidate did not charge (I-ranks, F-order table, idx6,
   rigid records, stacks, lanes, mispredicts, D-rank, wiring, CRC/RLE1).
3. Recount decisive counts (FT events below roots, root events, remainders, segments, splits) on fresh blocks.
4. Reprice against the right hole budget with cited prices; check A-ev against P9/P9.3/P10 measured facts.

## Progress
(skeleton)

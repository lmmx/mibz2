# Check: literal-streaks (R1) STOP — independent adversarial check

Status: FINAL. Checker, build-free, 2026-12-24. Read: BRIEF.md, map/prices.md s0-s3, map/open-structure.md 1.2-1.8,
map/stops-ledger.md (LIMIT rows), the candidate file, price_out.txt, skipwire4_K2_W2_all.jsonl, ceiling_all.txt.

## Recomputed counts (from the candidate's own 233-block outputs)
- skipwire4 K=2 W0=2 summed over 233 rows: dead 5,980,130, visits 20,587,451 (= m - dead, m 26,567,581),
  j_rows 9,986,118, pre_runs 2,823,612, pre_rows 12,089,670, comp2 293,014, replay_ok 233/233. Matches the
  claim (file uses pre_runs 2,823,618 / pre_rows 12,099,848 from ceiling_all: slightly larger, conservative, <0.01 ms).
- ceiling_all: literal 21,672,913 = 9,573,065 (w=1) + 12,099,848 (w>=2). Matches.
- Arithmetic: optimistic cost items sum 1.05+3.00+2.73+0.44+0.43+1.07+1.63+0.03 = 10.38 ~ 10.36 ms; saving
  5,980,130 x 2.554 = 15.27 ms; net +4.91 vs bar 8.05 (map/prices.md s2). Correct.
- Saving per removed row 1.433 chase + 0.493 x 60.43 / m = 1.121 spell share = 2.554 ns. Correct: a literal row
  never incurs the long-spell share, its byte is still spelled, and dead rows are still wired (no wiring saving).
  Spelling the 2-byte composite costs the same blind 16-byte inline store as a literal (open-structure 1.8), so no
  missing spell charge.

## Soundness
- Exactness: J = psi_R or psi_R^2, p and anchors unskippable; SkipWalk.lean + 233/233 replays. Acceptance test
  changed to spelled length == n plus 96-cycle; periodic blocks fall back. Sound.
- Charges: the 3.00 ms candidate/strip-image merge is not a double charge of Open's arena: Open knows image gaps
  in F order, but intersecting them with candidate L-runs is new work and cannot be fused into Pass 1's row sweep
  (strip images land at C[b]+occ_b, out of row order). Per-run J_side stream setup is the pass1_thin_run pattern.
- w=1 exclusion: per event >= ~0.86 (stream append) + 0.70 (merge) vs 0.51 x 2.554 = 1.30 ns saved: loss. Sound.
- Escapes checked: smaller/larger LIMIT and kept-set sweeps are already STOPs (stops-ledger:60-64); band-level
  composition of literal bands reduces to Q pieces = runs of L_R (0.512 m), i.e. per-row, and is #24's premise.

## Scope and strongest objection
The STOP is a cost bound at cited optimistic prices, NOT an impossibility. The gap is 3.14 ms on a 10.36 ms
construction (needs <= 7.22 ms, i.e. <= 1.21 ns per removed row). The candidate's own CA4 shows that cheapest-
catalogue assignments (merge at cmp8 0.175, per-run psum only, 1.5 ns composite allocator) clear the bar
(~4.0 ms). So the verdict rests on price assignment, not mathematics; it is correctly labelled and the reopen
condition (J_side pre-pass <= 7.2 ms x1 measured on i9) is the right one. Family ceiling (51.8-55.4 ms < 69.74)
correctly bounds the family's contribution to 10 GB/s.

## Verdict
STOP upheld in its stated scope (cost bound under cited prices, both ThinQ holes). Keep as a PARKED-by-price
survivor with the stated i9 reopen test; do not count as a structural impossibility.

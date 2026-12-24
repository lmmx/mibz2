# Check: R1 sadic-grammar STOP (independent adversarial check)

State: COMPLETE. Verdict: **STOP CONFIRMED** (cost-bound, scope: right-end Rauzy(-Zorich) SLP induction on
self-IETs pi_R (D->D, I->I) and the r-piece psi, with output self-copy expansion).

## What was rechecked
1. **Decisive count P0 (independent code, not sadic.py).** Pieces of the retained first-return map in D-rank
   coordinates (maximal runs where link rank advances by 1 and return length constant), from
   B.open_retained() + B.tour() (sa used as analysis oracle only): block 1 m=89,874 P0=47,544 (sadic.py: 47,544),
   block 218 m=124,013 P0=63,048; m/P0 = 1.89 / 1.97. Matches the claimed 0.514 m / mean width 1.95.
2. **Reproduction.** `sadic.py pir 1` re-run -> identical counts to spread-pir.jsonl block 1 (steps 26,065 at
   K=m/2, equal 21,465 = P0 - pieces = 47,544 - 26,079 exactly). Output in checks/sadic-grammar/pir-1.jsonl.
3. **Bound.** steps >= P0 - P_K holds for ANY induction that changes the piece count by at most one per step
   (right-end, left-end, two-sided, monodromy orders alike), not only for Cost.lean:350's right-end order,
   so the order is not an escape; census already prices non-right-end orders at 6.5-34x/step.
4. **Prices.** i9p elim_step_l2_v6 4.50 ns 10T, elim_step_l3_v4d 18.0 (1.56 MiB arena), rand_hop_mlp_open_l2
   1.33: cited correctly. price.txt arithmetic checked (7,429,823 steps x 4.50 = 33.4 ms; x1 scale m-ratio 21.33).
5. **Decisive margin.** pir at K=m/2: non-step work alone 94.6 ms > 90.61 Links->Output budget. Even deleting
   the whole IET acquisition (24.4 ms) leaves 70.2 + steps 33.4 = 103.6 > 90.61 at the optimistic L2 price.
   At K -> 0 break-even step 0.31 ns (< one L2 hop). Allowances all favour the candidate (L2 prices on >1.3 MB
   arenas; ThinQ+Bands variant not charged for wiring; periodic charged 0).
   psi Runs->Output is the closest (LB -18.7 ms, break-even 3.71 vs 4.50 best-measured step), but that LB
   already assumes L2 residence for a 1.36 MB arena and L2 rule opens; applicable REAL is 654 ms vs 180.85.

## Escapes considered
- Different induction order: covered by bound (3) + rauzy-census.
- Zorich batching: measured 1.1 steps/batch; widths ~1.95 so no division gain possible.
- Self-copy reduces leaves only; opens = rules = steps is forced by first expansion of each rule.
- The only genuinely escaping premise is the one the candidate itself names: inducing on a two-coordinate
  (D->I, ~0.03 m pieces) object that is not a self-map, or harvesting rules from Open's already-paid 2.67 M
  steps. Neither is tested by this STOP; they are seeds, not closed.

## Minor notes (do not change the verdict)
- sadic-grammar.md's "LB break-even step < 0" for pir m/2 is right (non-step > budget).
- Exactness was verified byte-for-byte (264 checkpoints); not needed for the STOP, which is cost-only.

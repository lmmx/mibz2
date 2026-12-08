# Append-only investigation log

## Attempt 1: frozen tier extension

Protocol frozen at 96e11e9bf before implementation and execution. Completed all
56 specified tier runs and 348 small-column policy runs (116 single-cycle
columns), checking 1,978 round transitions without mismatch. Phase and stretch
controls match the imported reference summaries exactly. No fallback occurred in
the tier runs; maximum band count never exceeded the initial count.

The hybrid fails the frozen finite extension rule for all three seeds: its
maximum rounds/log2(n) through k=32 is 1.945, 1.714, 1.945 for seeds 9,19,29;
k=48 gives 2.453, 2.453, 2.862 and k=64 gives 2.300, 2.300, 2.453.
This is not an asymptotic lower bound. k=64's ratios fall from k=48.

## Diagnostic 1: prospective role-lock explanation

Before running the diagnostic: on the already specified k=48,64 hybrid
trajectories and seeds, examine each pair state. Fix the greedy phases' P/Q
roles. Bound the mass removable by *any* completion, even one ignoring the
end-touch restriction, by summing all non-self atoms whose source is not fixed
Q and whose target is not fixed P. Compare this permissive upper bound with the
mass of the best 16 unrestricted stretch candidates using a separate seed 9 RNG
reset per state. If an unrestricted legal batch exceeds the bound, preserve the
exact state as a certificate that committing those phases excludes that batch
and any equally large compatible batch. Otherwise report no such witness; do
not infer the phase choice is harmless. This does not alter any measured policy,
trial, frozen verdict or budget. At most the 197 pair/block rounds already in
these six trajectories; no parameter expansion or physical timing.

## Diagnostic 1 result

Completed 187 pair states in six frozen trajectories. Exactly one unrestricted
candidate exceeds the permissive phase-compatible mass bound: k=48, seed 19,
round 26, eight live rows/bands, fixed-role upper bound 3 versus legal batch mass
4. Original-coordinate itinerary and band-neutrality checks pass for that
alternative batch. The preserved certificate proves a local completion barrier,
not a global growth bound or the sole cause of the observed degradation.

## Independent adversarial review (2026-12-08)

Re-ran `check.py` and `role_lock.py` cleanly: `summary.csv`, `rounds.csv`,
`role_lock.csv` and `role_lock.json` match byte-for-byte (1,978 checked
transitions, 0 mismatches). Direct first-return recomputation from
`tier_double(48)` and exhaustive enumeration of all 256 bipartitions on the
8-row witness `(2, 3, 4, 5, 6, 0, 7, 1)` confirm exact max unrestricted stretch
mass 4 vs max compatible completion mass 3 (even under `full`).

Post-hoc sensitivity check on the same 187 frozen pair states with 256
unrestricted stretch trials (seed 12345) per state finds 4 states strictly
exceeding `compatible_upper_bound`, all passing the original-coordinate oracle
and `d' <= d`: `(k=48, seed=9, round=21)` with 206 rows, 66 -> 65 bands (75 vs
76), the frozen `(k=48, seed=19, round=26)` 8-row state (3 vs 4), and two 6-row
states `(k=64, seed=19, round=27)` and `(k=64, seed=29, round=29)` (6 -> 3
bands, 2 vs 3). Frozen diagnostic outputs and verdicts are preserved unchanged;
README.md clarifies that the 16-trial count of 1/187 is a lower bound.

CI recovery: `pre-commit (all files)` on head `2a0b695a` failed exclusively on
28 files under `docs/journal/2026-12-08-exchange/` predating #2913 (`3f3d60c5`);
merging current `origin/master` resolves it.

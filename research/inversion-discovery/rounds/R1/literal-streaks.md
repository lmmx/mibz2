# R1 literal-streaks: exact mechanisms that remove literal visits

Status: SKELETON (worker "literal-streaks", R1). Started 2026-12-24.

## Question

About 81% of Open's tour visits emit a 1-byte literal (edge word = the terminating byte only), in streaks
of ~8.8 visits. Is there an exact mechanism that removes literal visits specifically (precomputed literal
chains in run space, a different retained set for low-multiplicity repeats, or literal streaks as short
words built in Pass 1) whose fully charged cost beats the ThinQ+Strips->Output (147.44 ms par_fused) or
ThinQ+Bands->Output (99.60 ms) budgets?

## Plan

1. Read BRIEF, map/open-structure.md, census-tour, TwoStepSelection.lean (literal elimination,
   oracleAltElim_not_local_LF).
2. Census on 6-12 blocks: literal streak lengths, the thin-run structure that a streak walks, how many
   literal visits a local, paid rule can remove.
3. Derive the cost bound: removed visits x (chase + spell price per visit) vs added construction.
4. Verdict.

## Mechanism (exact)
(pending)

## Exactness
(pending)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)

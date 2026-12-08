# Exact pre-move pricing of observable pair rounds

Claim: `grothendieckian-synthesis--observable-pair-price`.

## Frozen question and scope (8 December 2026)

Journal task T23 asks for an exact pre-move price on itinerary bands, although
its 18:12Z result reports equality in 616/620 pair rounds and only an upper bound
in the other four. Can a scan of the old interval overlay recover the exact
maximal observable-band count, including those equal-itinerary joins?

Source pin: `c3f6f0b5fb08df07b56e0ce61980139085f91b16`, especially
`docs/journal/2026-12-08-routing-and-spelling/observable_recompression_check.py`
and `phase_rounds.py`; closest result is the journal's 18:12Z price check.
This investigation adds a predictor rather than a new induction policy.
The source formulas and historical verdicts are unchanged.

Contract: a permutation on a finite ordered row set, represented by maximal
translation bands carrying an exact constant monoid observable; a non-chaining
selection of whole overlay atoms (sources in P, targets outside P). Predict the
maximal band count after deleting those atoms and taking first return. Inputs
may have several cycles; non-chaining ensures every removed row immediately
returns to the kept set. No block/power rounds are covered by this formula.

Before running comparisons: use an interval-only predictor, with no call to
row-wise induction, and compare both the predicted map/word and band count
against independent row-wise first return. Test every binary column through
length 9 and every ternary column through length 6, every partition of its
bands, with full, corner and stretch selections. Then test intermediate
itinerary states on the journal synthetic corpus, tiers k=4,8,16,32 and seeded
random permutation cycles (seed 1729). Include height observables as a coarser
control. The finite budget is 90 minutes of work and 10 CPU minutes for checks;
stop at the budget and preserve any partial coverage. No workstation run,
production change or throughput claim.

Decision: any disagreement falsifies the predictor until repaired, retaining
the witness. Report exact comparison counts, strict upper-bound cases and a
small reproducible witness; absence of strictness on initial unique run labels
does not answer the intermediate-state question. A proof and checked operation
are the result, not a claim of a fast decoder. All interval ordering, observable
concatenation/equality, and rank-coordinate conversion costs must be stated.

## Progress

- Ownership verified before implementation. Recovery PR #2253 was refused
  because its paths overlap the live bootstrap-recovery-admission reservation.
- T29 was already acquired elsewhere; no lifetime implementation was begun.

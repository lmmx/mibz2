claim: decoder-composition--open-one-side
by: codex
outcome: done
evidence: [proof, counts and replay](../../research/composition-probes/open-one-side/README.md), [frozen rule](../../research/composition-probes/open-one-side/PLAN.md)

# STOP on one-sided reservations funded by prior tail appends

On 213 held BM8 eliminations the best charged score with clairvoyant
per-block selection reached 0.01493% against the frozen 6% threshold.
Even free selection without any charges removed at most 0.05157% of
vector-store bytes. No first tail append existed in 148 traces.
A post-STOP relaxation gives every cold join from the first opportunity
the larger operand free and still reaches only 1.53723%. A different
source of initial credit would be needed. No implementation or i9 run.
The symmetric result in #3982 stands.

**Incidents** none
**Utility** 2 | Rules out predictor tuning under this funding invariant.

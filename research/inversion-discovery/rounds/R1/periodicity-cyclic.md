# R1 periodicity-cyclic: periodic blocks and periodic stretches (inventor)

State: SKELETON (started 2026-12-24). Build-free. Scripts/raw outputs: rounds/R1/periodicity-cyclic/.

## Question
(1) Exact handling of periodic blocks T = u^k (psi has k cycles; bzip2 tie order): the construction any
new mechanism must use (decode one period, replicate), how the primary row and cycles are identified
from runs alone, at what cost; proof + exhaustive synthetic check via a Python reference.
(2) On Wikidata: how much of T lies in periodic stretches / tandem repeats; whether the BWT exposes
them in run space (LF^q / psi^q translations); whether overlapping self-copy emission (src = dst - q)
can remove visits at a charged cost below the budgets.

## Plan
1. Read how bzip2 (and this decoder) treats periodic blocks: sort tie order, origPtr, psi cycles.
2. Derive the exact law: T = u^k <=> L = (L_u stretched by k) ... ; psi cycles; primary row identity.
3. Python reference + exhaustive check over small alphabets/lengths.
4. Wikidata counts: tandem-repeat coverage (oracle T), run-space visibility (psi^q translation).
5. Charge the self-copy mechanism against hole budgets; verdict.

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

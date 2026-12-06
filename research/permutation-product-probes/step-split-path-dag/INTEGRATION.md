# Independent integration review, 2 December 2026

Reviewed producer head `c1308348e4e0ba24d1d8c2ce660fbad8b854d3fd` for PR #2333.
All five SHA-256 entries in `data/finite.json` match this checkout. The current
master diff contains only the eight contribution files; production inputs,
existing sparse references, frozen registrations and prior verdicts are unchanged.

The split proof matches the implementation: descending left retains the right
sibling for the suffix; descending right subtracts the left step count and retains
the left sibling for the prefix. Unwinding reverses the descent while preserving
concatenation order. Integer cuts within a positive one-step leaf are impossible,
so accessing children in the interior-cut loop is valid for constructor-produced
nodes. End cuts preserve the identity distinction from empty-labelled cycles.

The consumer validates that each returned band displacement equals its path
summary and that its original-step count is positive. Thus complete returns remain
inside the validated retained domain and a final partial return is allowed to
leave it. The receipt correctly excludes resumability of that interior endpoint,
arena mutation, arbitrary-row entry and path membership certification. Its
O(height) split bound and retained-path/word cost ledger do not claim balancing,
sublinear byte materialisation, decoder performance or general compression.
No correctness objection was found in this independent source/evidence review.
The finite campaign was not rerun: its unchanged source pins and retained output
remain the numerical evidence, not a newly observed experiment.

Integration remains blocked. At 17:32 UTC, GitHub reported zero check runs and
zero legacy statuses for the exact producer head, and no Actions run for its
branch. The PR is same-repository and authored by the maintainer. Other repository
workflows were running; neither a global Actions outage nor a token-event cause
is established. The read-only Actions-permissions diagnostic returned HTTP 403
`Resource not accessible by integration`; no permission escalation was attempted.

Next: reacquire this investigation with mechanism `labelled-path-dag-step-split`
and the existing receipt path, inspect the final head and required checks/statuses,
then apply the normal pre/post exact-head gates and squash merge if green. Missing
checks are not green. No empty commit, close/reopen cycle, workflow change,
scientific rerun or relaxation of the merge gate is justified by this observation.

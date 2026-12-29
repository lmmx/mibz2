claim: permutation-constructor-golf--radix-inline-wire
by: codex
outcome: done
evidence: [constructor receipt](../atlas/constructors/2026-12-24-radix-inline-wire.md), [replay](../../research/permutation-constructor-probes/radix-inline-wire/cost.py)

# A four-byte link can carry the chain, but the constructor loses

The one-pass radix construction preserves physical slots and leaves
exactly one fewer visit for each successful prepend. Checked 100,724
small cases plus all 233 Open blocks in both builds. Registration
c94fce963, probe 5b293cf29, rescue rule 9bd816c1c, rescue 69687dd0b,
raw SHA256SUMS digest c591bf5cf30adbac9736a4f85939ad09d93185f78b92e0fc531ef0ec6e7c5ac3.

STOP on all three. Sixteen symbols cut at most 8.70% of held-out visits.
Single-add pairs through every queue fragment cut 26.53% but need
1.811 / 1.763 ns extra per original row by ratio transfer versus the
0.489 allowance for 3% on fresh direct. This already grants free
dictionary and RLE1 support. No change to #3929's verdict. No production
or hardware request. The reusable result is the exact cost of replacing
a path in build order while protecting marked rows and anchors.

Incidents: none.
Utility: 2

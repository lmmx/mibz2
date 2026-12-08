# Exact periodic shortcut dispatch

Claim: permutation-product-discovery--periodic-shortcut-dispatch

Frozen before implementation/data, 2 December 2026. Source receipt:
`c4c0a30821d3bdc7de837daa8252fb1bdaa737f8:frontier/atlas/products/2026-12-02-shortcut-dispatch-oracle.md`.

Question: can finite-horizon optimal shortcut dispatch be computed without
unrolling H rows, using the periodic choices on the marked permutation cycle
and bounded shortcut length D? The prior oracle is exact but stores H rows.

Contract: nonempty finite permutation, byte departure labels, original marked
row, nonnegative integer horizon H, and certified shortcuts (source, positive
length, destination, exact literal word). Unit fallback exists everywhere;
every dispatch costs one. The last dispatch may be clipped and must end at
p^H(start), not at the full shortcut endpoint. Arbitrary cycles and revisits
are permitted. Return exact minimum visits, an optimal first dispatch, and
original endpoint. A reference consumer must reproduce bytes and endpoint.
No decoder malformed-input, BWT-image or production acceptance claim.

Proposed mechanism: a D-dimensional min-plus companion matrix for each cycle
position, representing c(t)=1+min_d c(t+d), with c(t)=0 beyond the horizon.
Compose one cycle and exponentiate it; retain the partial-cycle boundary.
This is an application of standard min-plus dynamic programming, not a claim
to invent matrix powering. Construction pays cycle discovery, certificate
checking, matrices and all original-coordinate directories. No horizon-sized
transcript in the query. D is capped by an explicit resource parameter.

Decision rule: prove the finite-boundary recurrence and matrix order; accept
the operation only if exhaustive/seeded comparisons with independent finite
DP agree on cost, first-choice optimality, bytes and endpoint. Preserve any
counterexample and correction. Report a small witness showing why a row-only
policy or rounded asymptotic rate cannot substitute for the exact query.

Finite budget: at most 180 cumulative CPU seconds and 256 MiB checker RSS,
one bounded contribution. Exhaust all permutations n<=4, per-row absent or
one shortcut length 2..4, all starts, H=0..2n+3. Seed 20261202: 300 arbitrary
permutations through n=20, multiple shortcuts per row, lengths <=8, horizons
<=80. Include malformed inputs, multiple-cycle and periodic BWT fixtures,
shortcuts longer than the cycle/horizon, and uniform-length closed forms at
H=10^18. A consumer subset covers all horizons through n=3 plus sampled cases.
Resource observations are budget checks, not performance comparisons.

Done: one reproducible reference, proof/cost ledger, raw results with source
hashes, receipt and delta. No timings against the decoder, catalogue edits,
workstation queue, root source changes or adoption task follow automatically.

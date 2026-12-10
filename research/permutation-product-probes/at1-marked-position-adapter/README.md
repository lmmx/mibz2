# AT-1: marked positions to chain tuples

Claim: `permutation-product-discovery--at1-marked-position-adapter`.

## Frozen investigation, 10 December 2026

Question: given run records, a primary row and supplied selected run heads,
what exactly does a marked psi-orbit position routine need in order to return
(length, next head, source-chain head, source offset, absolute position)?

Input is a primitive cyclic BWT over ordered integer letters. Head set H is
all run starts, including row 0; selected heads S exclude 0. The primary row
anchors position zero but need not itself be a head. Chains are cyclic, with
a positive first return to H. A physical seam split is a distinct operation.

Compare an adapter over the existing `rauzy_sample_check.py` marked psi
induction with direct scalar chain walks and a complete scalar psi orbit.
Reuse that source without changing it. Count run/band preparation, phases,
ties, grammar joins, marked head touches, grammar descents and adapter work
separately. A phase count is not a machine-operation count. Full psi-induction
and Open strip counts in the pinned source remain external comparisons;
this investigation does not duplicate their owners' implementations or census.

Before measuring, freeze: exact scalar equality for all primitive binary words
of lengths 1..14 and ternary words of lengths 1..9; fixed Fibonacci prefixes,
binary de Bruijn words, and the pinned `abcabcxabcabcy` example; all-head output
checks, singleton selected-output restriction checks, and fixed long thresholds.
Reject periodic/multicycle inputs explicitly. Independently compare cyclic SA,
scalar psi and true circular LCE. Search for a source-offset seam witness and
for a selected-only-position ambiguity; do not infer a general lower bound from
an implementation's work. Budget: at most 15 CPU minutes for Python checks,
no Rust, no workstation run, no production changes. Stop on exact reusable
adapter/proof and reproducible counterexamples, or a precise failure.

Code/source pin: baseline `25fc9cc836bc161f1e0b6cbdb12d12374c721138`,
`docs/journal/2026-12-08-routing-and-spelling/rauzy_sample_check.py`.
Task pin: `7ac0be045a254e1d841058fc85403c3c0526ded6`,
`docs/journal/2026-12-08-exchange/2026-12-10-placement-claude.md`.

Results will be appended below; frozen criteria above remain unchanged.

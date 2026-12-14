# AT-1 true-match contract

## Frozen investigation, 10 December 2026

Input: canonical run-length BWT records, primary row and selected run heads,
for a primitive cyclic word. Output: head-to-next-head span `(ell, N)`,
source-row chain membership `(h, j)`, absolute position from a separately
charged scalar psi orbit, and an exact copy length capped at the span.

Question: can the last byte of a span be certified from run records and `N`,
without replaying the span? Distinguish a next-run-head span from a walk which
continues whenever numeric psi images happen to be adjacent. Neither a position
query nor a terminal-byte guard supplies a next-head query.

Source: `7ac0be045a254e1d841058fc85403c3c0526ded6`,
`docs/journal/2026-12-08-exchange/2026-12-10-placement-claude.md`, part B;
its `long_copy_candidates/trace.py` uses adjacency without comparing F labels.
Closest earlier operation: `docs/journal/2026-10-27-precopy-forward-chains.md`
compares the packed byte and link together. Its measured STOP is unchanged.
This investigation supplies the missing contract to AT-1's run-space query,
not a new Precopy consumer or performance claim.

Decision rule, before measurement: prove the local terminal rule or retain the
smallest failing primitive word. Differentially check every primitive binary
word through length 14 and ternary word through length 9, plus the specified
`abcabcxabcabcy` trace and `abc` boundary witness. No timing, Wikidata census,
Rust changes, workstation work or production adoption. Budget: two active
hours and at most five local minutes for exhaustive checks. Stop when the
contract and counterexample are reproducible. The checker is deliberately an
O(n)-space scalar oracle, not a proposed O(r) constructor.

## Result

The terminal rule passed 61,837 primitive words / 319,944 nonzero heads.
`ell - [N is the first run of its symbol]` is the exact true-match length
capped at the span, with zero extra psi steps. The adjacency-only source
predicate fails on 3,770 ternary heads, first at `abc`, and also at row 4 of
the required trace. Full proof, trace table and caveats are in
`frontier/atlas/products/2026-12-10-at1-true-match-contract.md`.

Run `python3 research/permutation-product-probes/at1-true-match-contract/check.py
--exhaustive` from the repository root to reproduce `results.json`.
The exhaustive run took under five local seconds; no elapsed-time performance
claim is made. All code and output are stdlib-only and independent of Rust.

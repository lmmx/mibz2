# Step-counted path DAG: bounded investigation

Frozen before implementation/evidence, 2 December 2026. Claim:
`permutation-product-discovery--step-split-path-dag`. Baseline checkout
`b7f148af86884ce94cba995cdf672066dedbcd0f`; acquired provenance master
`1b9785669123b8780b2d2e334fce6ee4916bc6b2`.

Question: can a contracted labelled edge be split after a supplied number of
original transitions, recovering the exact intermediate original coordinate,
without expanding its output word? A return edge's endpoint, step count and
byte word alone may have forgotten that coordinate.

Contract: a leaf is one original translation step and a finite source label
(empty labels allowed); concatenation preserves ordered paths. Each DAG node
stores original step count, displacement, output word ID and child IDs. The
identity has zero steps and no emission. A split at k returns prefix/suffix
handles whose concatenation is the same path and whose prefix displacement
locates the intermediate row. Inputs are constructed in one shared arena;
caller-supplied bands must certify that their entire represented path is valid
at each source row. A path node alone does not prove membership in a permutation.

Reuse the sparse labelled Band/Domain/Words reference and first_return operation
without changing either. Adapt their word-arena interface with a path arena.
Supply a bounded original-step consumer that uses complete return edges and a
final partial edge, distinguishing step count from byte count. Empty words must
not cause a progress loop. No byte transcript or dense oracle is part of the
claimed representation; dense arrays are fixture/conformance inputs only.

Falsifier and checks: every permutation through n=5, every nonempty anchor set,
every anchor and every budget 0..2n, with deterministic empty/multibyte labels;
all cuts of every returned edge; 500 seeded sparse n<=40 cases; invalid IDs,
counts and directory summaries; a >Python-recursion-depth skew path; a balanced
2^60 repetition witness with no expansion; a pair of different three-cycles
with identical return endpoint/count/word but different intermediate rows.
Require exact endpoints, labels, step counts and prefix/suffix composition.
Check split visits and allocations bounded by DAG height, not expanded length.

Budget: at most 75 minutes implementation/checks and 10 CPU minutes finite
validation; no hardware runs or performance-adoption decision. Report one exact
operation plus a scoped information-loss counterexample if checks pass; report
any failed assertion and repair prospectively. No runtime speed claim. Charge
path and word arenas, hash indices, band/start directories, all construction,
retained intermediate nodes, split stack and output expansion. Record source
hashes, seeds, counts, environment and Python allocation observations. Existing
frozen verdicts stay unchanged. One receipt and delta; no catalogue import.

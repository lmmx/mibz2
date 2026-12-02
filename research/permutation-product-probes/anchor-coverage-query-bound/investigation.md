# Anchor coverage: query cost and compressed certificates

## Frozen question and budget (before implementation or data)

Baseline: f9113c954811e66c2ed2142f51a298cb6a5c780b.
Question: for a promised permutation p of [0,n) and explicit nonempty anchors A,
what is the deterministic exact point-oracle query complexity of deciding that
all cycles meet A? Can piecewise-affine first-hit distances certify the same
property from validated translation bands without visiting every row?

Contract: n >= 1, 1 <= |A| <= n; original coordinates, arbitrary cycles, and
constant or arbitrary labels. This checks global cycle coverage only, not words,
BWT validity, a marked decoder's stopping rule, or decoded output length. Labels
are unchanged and ignored. A point query reveals p(x), with bijectivity promised;
band validation is a different input model and its cost must be explicit.

Candidate theorem: exact worst-case point-query cost n-|A|. Candidate escape:
positive integral first-hit distances, affine on intervals, verified by common
refinement with permutation and anchor boundaries. No global lower bound for
compressed representations, no randomised lower bound, and no speed claim.

Falsifiers: exhaustive permutations/nonempty anchor subsets through n=6 compare
an independent cycle oracle, complement-only query implementation and compressed
certificate validation. Explore every distinct query choice under an acyclic
path-merging adversary through n=6, below n-|A| queries; construct agreeing
positive and negative completions. Reject malformed bands, partitions and
certificates. Include a large rotation with O(1) records, not expanded rows.
Accept the scoped result only if proof and executable falsifiers agree; repair
implementation errors transparently and retain all run outputs.

Budget: 40 minutes implementation/reasoning, 120 aggregate CPU seconds and
256 MiB per checker process; no corpus timing, workstation run or production
changes. One contribution/receipt. Stop at a proved scoped operation or a
counterexample; no extra studies to manufacture a performance claim.

Sources: stopped-return-composition and sparse-labelled-coordinates receipts at
the baseline above; the former explicitly separates anchor returns from global
cycle coverage. The reference is independent, standard finite graph reasoning;
no claim of novelty for ranking functions or path-merging adversaries.

Selection: #2253 take-review refused live overlap with bootstrap recovery;
#2287 refused reserved-base lineage; #2295 refused handoff readiness. Existing
composition replenishment candidates were held. No recovery ownership taken.

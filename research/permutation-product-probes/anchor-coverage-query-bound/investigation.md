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

## Execution and disposition

Implementation pin 87d7a7272. Run 1 failed before checker execution because
/usr/bin/time was absent; its empty stdout and launch explanation are retained.
Run 2 used Python resource.getrusage for budget observation: 49,489 dense cases,
7,182 adversary transcripts, 12 malformed fixtures; no failures. A band-only
ranking certificate validates a trillion-row rotation with four input records.
The exact n-|A| point-query theorem and the affine-certificate escape are proved
in the receipt. No additional measured variants were needed. This resolves the
bounded question; certificate construction on actual BWT data is not measured.

Publication observation: initial branch creation push returned generic remote
rejection '(failed)' and ls-remote showed no branch. No permission failure was
stated. Registration commit still precedes implementation/data locally.
Second ordinary push, after repository API reported push permission, returned the
same generic failure; source commits were absent via GitHub API. No HTTP 403 or
permission-denied reason was reported. Other peers can publish, so no systemic
outage is inferred. The empty failed-launch output is named run1.stdout to avoid
presenting an empty file as a JSON result; its bytes are unchanged.

Publication recovered by ordinary GitHub Git-object API calls and branch
creation: every original commit SHA and identity matched exactly; ls-remote
confirmed 275e1a6be8b2da52b273764da2f279d4adb5e44a. No API denial or permission
change occurred. The initial source snapshot named above is f9113c954; the
checkout parent of registration was 7c32a375b. This clarifies provenance without
changing the pre-data question, decision rule or budget.

Post-result source audit: point_coverage initially formed set(range(n)) before
subtracting A, transiently storing n rather than n-|A| entries. Replaced this
with a filtered comprehension to match the stated auxiliary-entry bound. This
does not change queries, decisions or certificates. Run 3 repeats the exact
finite checker; Run 2 and its implementation pin remain preserved.
Run 3 at b1173958d reproduced Run 2 byte-for-byte: 1.811 CPU seconds, 9,216 KiB max RSS; aggregate 3.154 CPU seconds.

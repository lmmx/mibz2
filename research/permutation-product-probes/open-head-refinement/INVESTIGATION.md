# Open return output versus run-head chains

Frozen 2026-12-10 before measurements. Claim: permutation-product-discovery--open-head-refinement.
Source: placement request at 7ac0be045; Open source at 25fc9cc836bc161f1e0b6cbdb12d12374c721138.

Question: does Open's existing retained-row first-return output directly supply
run-head chain length/end and predecessor-row membership? Establish the exact
retained-set mismatch, a sufficient refinement, and the consumer work it entails.
This is a semantic/cost-count investigation, not a new fast contraction or timing.

Decision rule: a single primitive cyclic BWT where an existing return edge skips
or prematurely stops a run-head chain refutes direct substitution. A refined
weighted return graph must reproduce every requested tuple against a scalar psi
walk and independently sorted rotations. Count construction, graph consumption,
short-chain touches, and verification separately. Never report scalar reference
construction as Open's endpoint-elimination step count.

Budget: stdlib checker, proof, all primitive binary words through 14 and ternary
through 9, explicit abcabcxabcabcy trace, and bounded unary-run and repeated-prefix
families. Up to two CPU minutes for the census; no Rust build, corpus census,
production edit, workstation run, or universal lower-bound claim.

Closest prior result: docs/journal/2026-12-01-independent-trigram-return-construction.md
already proves auxiliary-landmark composition. The new contribution is its exact
AT-1/Open retained-set instantiation, counterexample, and counts. The prior
post-Open full-row contraction obstruction remains intact; this probe does not
reopen that performance experiment. Peer marked-position work concerns a distinct
minimal marked set, whereas this probe retains Open's pre-existing thin rows.

Attempt 1: scalar Open/refined first-return references plus two graph traversals
(position and membership). The exhaustive checker passed. Raw counters preserved
in results-two-pass.json. A distinct implementation improvement shares the two
traversals: begin at any H member, accumulate provisional positions and chain
labels, record primary's provisional position, then subtract that position modulo
n in a sequential record pass. This reduces dependent graph work from 2m' to m';
it does not remove construction or the final sequential m' position translations.

Completion checks: 61,837 primitive words × five limits pass; the preserved
initial two-pass results reproduce with `check.py --census --two-pass`; the shared
pass results have identical structural counters. `verify.py` reproduces 2,088
subset checks, five rejections and the 101 wrap case. Python compilation and
`git diff --check` pass. Local `frontier.py check`, after actual tracked premise
files were materialised for the sparse checkout, reports only the pre-existing
nine-blog concurrency error; it reports no contribution-specific error.

New evidence encountered after the run: the 09:45 gap-contraction note on master
reports a distinct partial-exchange constructor at 1.413r scalar steps, with
long unit-port phases suggesting batching. That does not change this result:
the existing 0.18r Open product and the gap-only product are different. The
refined Open adapter is a comparator, not a claim that it supersedes gap-only
elimination or supplies the least-cost route. Wikidata and that constructor
remain with their existing owners.

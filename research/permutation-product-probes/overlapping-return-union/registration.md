# Overlapping return-map union: frozen finite investigation

Baseline: 458294d5dd2712301973ccf472074c7c0b28c544.
Question: reconstruct R_(A union B) from certified R_A and R_B, without p
queries, using original row identities, positive base-step lengths, exact word
IDs and word byte lengths. Every input-map cycle must meet C=A intersect B.
Source: nested-return-induction receipt on the baseline; this asks the opposite
(non-nested union) connection. Scope is explicit sparse edge maps, not bands.

Candidate: between successive common anchors, merge two event streams by their
cumulative base-step counts. Carry cumulative byte counts separately; consecutive
merged events delimit exact prefix views of outgoing input-edge words. This may
support empty and variable-length source words without step-splitting a word DAG.
The constructor must not inspect word payloads or p. Input provenance (same p and
labels) is an assumption; structural checks cannot establish it.

Decision: retain an exact operation only if its proof and all deterministic
finite checks agree with direct first-return traversal, including exact row
coordinates, counts, words, cycle order and marked starts. Any discrepancy blocks
the theorem claim pending a documented repair. Preserve smallest counterexamples
for missing common-anchor coverage and missing step information. Include invalid
map, weight, endpoint and byte-offset fixtures. A novel counterexample or scoped
obstruction remains useful if the operation fails.

Budget: one contribution, at most 60 minutes implementation/reasoning and 180 CPU
seconds/256 MiB for the initial checker; no corpus timing, workstation run or
production edit. Enumerate all permutations and A/B masks through n=4, all three
source-word choices (empty, one byte, two bytes) through n=3, and a fixed varied
labelling at n=4. Add 1000 seeded cases n<=96, including multiple cycles and sparse
row IDs, and symbolic huge-step/huge-word-length cases proving no expansion is
required. Check positive first return for singleton/fixed-point/identical/nested
sets. Operation counts, not elapsed comparisons, may establish linear edge work.
Record exact seed/code pin/raw JSON and CPU/RSS as budget observations only.

## Integration review amendment (2 December, before revalidation)

The exact-head review at 86d5551faab3dd7ceb143019634426c10ff2c3d6
found that coverage validation repeatedly used `next(iter(unseen))` after set
deletions. On many short cycles this can rescan deleted hash-table buckets;
expected constant-time dictionary access alone does not justify linear total
iterator work. Replace only the outer restart by one stable iteration over
input-map keys, skipping already visited rows. Each key is considered once and
each cycle edge is visited once. Mathematical semantics and frozen decision
rules stay unchanged. Re-run the existing deterministic checker once into a new
append-only result, under its original 180 CPU-second / 256 MiB cap. This is
coverage-validator hardening during integration, not a new performance trial.

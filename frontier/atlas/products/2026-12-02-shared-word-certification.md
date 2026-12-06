# Shared-word shortcut certification with linear live storage

**Operation:** certify supplied original-coordinate labelled permutation
shortcuts by streaming collision-free dyadic ranks shared with a byte-word
dictionary. Endpoint and ordered emitted bytes must both agree; arbitrary cycles,
periodic words and lengths beyond cycle size are covered. This does not certify
first-return minimality, coverage, BWT validity or a decoder implementation.

**Result:** corrected bound O(n H+D+d+q H) logical operations with expected
constant-time exact interning, O(n+D+d+q) live storage including input. Here n
is rows, H is maximum word-length bit count, D dictionary bytes, d dictionary
entries, q queries. Current/next power tables are discarded each level. No
per-query expanded word and no retained n-by-H table are required.

The registration's D-only bound omitted empty-word metadata: n=D=q=0 with
arbitrarily many unused empty words refutes it. The corrected bound is explicit;
for nonempty words d<=D and the original form follows. Frozen registration and
preliminary counters are preserved, not relabelled.

**Evidence:** proof, reference and reproducible generated checks in
[shared-word-certification](../../../research/permutation-product-probes/shared-word-certification/README.md).
Registration `648fda35`; final code/results
`f07171d6ada2de3a4177f616665e3d082b2b897b`; source selective-partial-contraction
`1b9785669123b8780b2d2e334fce6ee4916bc6b2`.
873 exhaustive permutations through n=6 / 704,726 query comparisons,
300 seeded random cases / 239,632 queries, 36 long-periodic queries and 13
malformed rejections pass; zero mismatches. Empty-domain and 1,000-empty-word
metadata checks pass. The JSON records the implementation SHA-256.

**Scoped value:** at n=q=4,096 with one shared length-4,096 word, direct validation
traverses 16,777,216 labelled steps; the expanded accounting charges 196,624
heterogeneous setup/pair/jump/query units. The length-255 case has a 6.688
steps-per-unit ratio. Short, sparse and distinct-word controls lose after setup.
These are logical counts, not measured speedups, current Atlas prices or i9
evidence. Python allocation, dictionary implementation and real byte costs are
not measured. The supplied dictionary and metadata remain paid.

**Disposition:** usable exact reference verifier and conditional work bound;
not a production adoption candidate. Demand-restricted power construction is a
distinct possible next operation, with sparse state growth and memoization
charged. No production files, catalogue entries or workstation queue changed.

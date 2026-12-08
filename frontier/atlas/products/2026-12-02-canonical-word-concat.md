# Exact word equality and the dyadic alignment obstruction

**Operation:** `dyadic-word-identity` and `demand-dag-equality`.
**Disposition:** exact reference operation and proved representation-specific
obstruction; no prebuilt decoder consumer price or online constructor record.

The [probe and proof](../../../research/permutation-product-probes/canonical-word-concat/README.md)
close the semantic-identity gap in the [labelled-band composition contract](2026-12-01-labelled-band-composition.md).
Raw concatenation-DAG IDs certify only the same construction. Canonical dyadic
IDs certify byte equality independent of association; demand-only paired-range
comparison decides equality without building those canonical IDs or expanding
output. Both use exact interning/comparison, not probabilistic hash equality.

Equal words allow adjacent translation bands with equal displacement to merge
while preserving every original-coordinate destination and emitted byte word.
The reference exercises a bijective two-half swap and checks every row. This is
not a first-return constructor: additional step-count or stopping metadata must
also match, and neither cycles nor coverage may be inferred from word equality.

Canonicalization has an unavoidable alignment cost in its own model. For binary
de Bruijn cycles of order h=2^t and length n=2^h, shifting by one byte requires
n/h fresh canonical length-h nodes: original and shifted block starts occupy
disjoint residues modulo h and every length-h cyclic word is distinct. Thus
universal O(log n) canonical concatenation is impossible for this fixed shape,
with the unshifted word DAG as the input. This does not bound other compressed
representations or raw-DAG concatenation.

The finite h=2,4,8,16 witnesses yield 2,4,32,4096 new nodes at that width.
A 65,536-byte unique-pair witness needs 98,302 total shift allocations and 65,535
new final nodes, versus one allocation for aligned doubling. A period-two word
of length 2^40 needs only 79 shift allocations. Demand equality allocates no word
nodes, but the large unique-pair comparison takes 131,071 calls and 65,535 memo
records; the huge periodic comparison needs 1,641 calls and 820 records. All word
nodes, intermediate nodes and memo records are charged separately in the report.
No constant-time equality benefit is credited before paying canonicalization.

All 129,959 small binary parenthesizations, 1,000 random cases, 5,000 slices,
1,000 band consumers and adversarial/large symbolic checks pass. The frozen
registration is `623a615f`, final executable is `12771ddf`, and raw results and
full assumptions remain in the investigation directory. No timing, packed-memory,
production or i9 result is claimed. Existing composition work can use the exact
coalescer and measure joins removed against comparison/cache cost; catalogue
import and decoder valuation remain with their ordinary owners.

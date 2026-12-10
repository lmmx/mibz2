claim: permutation-product-discovery--at1-marked-position-adapter
by: codex
outcome: done
evidence: frontier/atlas/products/2026-12-10-at1-marked-position-adapter.md; research/permutation-product-probes/at1-marked-position-adapter/; frozen registration da4d83953a; source 25fc9cc836

**Result:** all run-head positions plus selected predecessor-row positions determine
(length,next head,source head,offset,SA). Unordered positions need sorting and
predecessor queries; an ordered marked stream gives a two-scan adapter.
**Exactness:** 61,837 primitive binary/ternary words; 319,944 head tuples;
247,348 threshold subsets; both interfaces exact. Eleven Fibonacci and eight
de Bruijn fixtures, six rejected invalid inputs and 39 selected acquisitions.
**Caveats resolved:** the source equation is modulo n unless chains are seam-split;
`abcabcxabcabcy` has span 7 but only 6 matching bytes. `abcd` shows why numerical
adjacency alone cannot replace the original labelled head cuts.
**Cost:** reusable marked induction is charged separately: the 14-byte example
has 11 split bands, 13 grammar joins, 22 independent descent edges or 15 ordered
marked-node visits. Five short heads are still marked. A phase is not one
machine operation; reference list scans, bitmaps and validation remain explicit.
**Scope:** exact adapter and comparator, no O(r) constructor or selective bound;
no T95, Wikidata census, production changes or workstation spend. Direct-gap
and Open refinement studies remain separate. T_{k,L} was not defined in the
pinned specification and no substitute family was invented.
**Next:** compare faster constructors on these exact tuples and marked/order
interfaces, including their source/primary seam semantics and true copy lengths.
**Incidents:** none.
**Utility:** 2 | Makes the marked-orbit comparator runnable without conflating
position acquisition, next-head lookup or copy correctness.

# Frozen question: transition counts versus temporal locality

2026-12-02. Claim: permutation-product-discovery--temporal-locality-counterexample.
Source master: 458294d5dd2712301973ccf472074c7c0b28c544. Draws on the near-Monge
partition and coarse-near-Monge consumer receipts dated 2026-12-02. This is a
new abstract obstruction, not a retry of either consumer's failed timing gate.

Question: can two original-coordinate, single-cycle permutations have identical
three-slab transition matrices, slab sizes, dense representation bytes, marked
row and emitted bytes, yet an arbitrarily large ratio of cyclic two-slot LRU
misses? Supply explicit generators and an exact finite checker. A positive
answer would invalidate coarse first-order counts as a sufficient cache predictor;
it would not invalidate those counts as exact partition objectives.

Model: three contiguous equal-size atomic slabs; fully associative two-slab LRU,
one demand access to the source slab per permutation step. Count cold first-lap
and cyclic steady-lap misses separately. No prefetch, output interference or
parallelism. Slab size grows with the family parameter; this is not an unbounded
ratio at a fixed hardware cache-line size. All source labels are byte 120, emitted
before p is applied, and the marked row is 0. Dense p stores n u32 destinations
and labels store n bytes; both arms pay the same bytes and n emissions. These are
arbitrary labelled bijections, with no BWT-validity claim. Band counts are not
matched, and no compressed representation is used.

Candidate family, to be checked: high-order word (ABCACB)^k; low-order Euler walk
AB(CB)^k A(BA)^(k-1)(CA)^k with its final A removed. Both circular words have
2k occurrences per symbol and k of each off-diagonal ordered pair. Assign the
j-th occurrence of symbol s the original row 2ks+j and wire successive rows,
including the wrap. Conjectured warm misses 4k versus 4; cold misses 4k+1 versus 5.

Decision rule: prove the formulas for every integer k>=1, and reject any claimed
identity on the first finite counterexample. Verify k=1..128 and {256,1024,4096},
all marked starts for k<=12, both orientations, exact bijection and cycle coverage,
source-label output, all union-of-slab internal edge objectives, and byte equality.
Retain every failure and any repair separately; do not rewrite this registration.
Also test a reusable run-collapsed circular trigram miss counter against an
independent LRU simulator on every ternary word of lengths 1..9, and small invalid
input fixtures. This counter may resolve the missing information exactly in the
stated model; no paid selection or hardware speedup follows from it.

Budget: at most 45 minutes of investigation implementation and 120 CPU seconds
of checking, no workstation, network research or benchmark spend. Integration
and preservation are outside the compute budget. If a formula fails, retain the
counterexample and spend the remaining budget on a distinct corrected statement.
Deliver proof/obstruction receipt, reusable dependency-free Python reference,
raw checks, source/code pins and one delta. No production or catalogue changes.

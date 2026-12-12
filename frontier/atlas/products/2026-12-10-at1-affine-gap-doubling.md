# AT-1: complete affine distance maps are larger than sparse head queries

Claim: `permutation-product-discovery--at1-gap-affine-doubling`.
Evidence: [proof, contract and reproduction](../../../research/permutation-product-probes/at1-gap-affine-doubling/README.md),
[all 61,837 primitive words](../../../research/permutation-product-probes/at1-gap-affine-doubling/census.tsv),
[exact counts and trace](../../../research/permutation-product-probes/at1-gap-affine-doubling/results.json).
Initial durable implementation: `8b7a77b84e`.

**Scoped obstruction, with an exact reference operation.** Run-space forward and
reverse partial-map doubling computes chain span, immediate next head, the
source row's chain head/offset, and absolute head samples. Both constant and
affine distance-label variants agree with scalar ψ and the direct marked-gap
reference on every primitive binary word through length 14 and ternary word
through length 9. The selected `abcabcxabcabcy` head 1 returns `(7,0,0,0,7)`;
only six bytes match the source at zero. Source positions use addition modulo n.

The new limitation is specific and proved: T_m=a^m b a^(m−1)b has n=2m+1,
BWT b^2 a^(2m−1), r=2 and ψ(x)=x+2 mod n. For nonzero row x its head-2
offset is (m+1)(x−2) mod n. Consecutive differences alternate −m and m+1, so
no three consecutive rows fit one affine distance piece. A complete contiguous
affine membership map requires Ω(n) pieces even though the selected source
query at row 1 has the constant-time answer m. This is not a lower bound for
sparse marked contraction or an unrestricted arithmetic algorithm.

Affine labels do rescue a^(n−1)b: at n=2048 the final two maps have four pieces
instead of 4,095, with 52 rather than 4,112 intersections. But at T_1024
(n=2049,r=2) they still have 2,050 pieces and 8,204 intersections. Fibonacci
n=1597,r=2 is especially discriminating: direct gap elimination needs 28
contractions while doubling needs 6,396 intersections and 1,222 affine pieces.

The ledger charges run preprocessing, interval visits/intersections and binary
lookups, endpoint/source queries, all-r dependent ranking, unselected-head
work, and short-chain coverage separately. Intersections are not CPU cycles or
Open tail steps. Five focused tests include malformed contracts, a primary
inside a chain, unequal-symbol accidental adjacency, and the two proof families.
No Wikidata census, Open port, full ψ interval-induction timing, or T95 work is
included. The source gives no definition of T_{k,L}; that named family remains
unmeasured rather than silently replaced by T_m.

The [09:45 gap-contraction result](../../../docs/journal/2026-12-08-exchange/2026-12-10-gap-contraction-claude.md)
already supplies scalar cut and same-winner-phase obstructions and proposes
unit-port batching. This receipt adds the complete-distance-map obstruction:
**keep source requests as sparse marks** when testing that batching. The
extracted `charts`/`paths` baseline is pinned to
`026d55c0783345c6e8e6f6df48f21b50cfdf0a8a`. No new production or workstation
claim is needed for this completed mathematical contribution.

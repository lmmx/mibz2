# Sparse labelled composition and the cost of rank coordinates

**Operation:** `sparse-labelled-compose`. **Disposition:** proved structural
proposal with a finite falsifier. This supplies the sparse-coordinate operation
explicitly left outside the [full-domain composition receipt](2026-12-01-labelled-band-composition.md).
It is not a measured consumer witness, constructor record or decoder price.

## Exact contract

Let A be a nonempty union of a maximal, disjoint integer intervals in [0,n),
with m = |A|. Inputs p and q are permutations of A. Each partitions A into
nonempty original-coordinate bands; a band stores a constant displacement and
finite emitted byte word. The operation returns q(p(x)), emitting U(x) followed
by V(p(x)). Empty words, fixed points and multiple cycles are legal. Word IDs
refer to one shared exact concatenation DAG, not interchangeable external arenas.

The rank map rho sends the ordered elements of A to [0,m). Compression returns
rho p rho^-1 with the same source words; lifting reverses that conjugacy. All
original coordinates, labels and cycle lengths survive the adapters. Composition
itself can change cycles, as in the earlier receipt. Neither operation selects
anchors, computes first returns, chooses useful words or certifies complete
output from one decoder starting point. Existing first-return and constructor
STOPs retain their scopes.

## Direct sparse composition

Sort p's image intervals by their original-coordinate starts, then sweep them
against q's source bands. Both are partitions of the same sparse set A, so the
sweep crosses each gap in both lists together. An intersection [s,t) contributes
[s-dp,t-dp), displacement dp+dq and the exact concatenation of the input words.
Bucket pieces by their original p band to restore source order. This enumerates
bands and intersections, never rows and never a dense rank/select table.

Within A's components the two partitions have Bp-a and Bq-a internal cuts. If c
internal cuts coincide, their refinement has exactly

    Braw = Bp + Bq - a - c <= min(m, Bp + Bq - a).

Pulling each intersection back through p preserves its width and gives complete,
disjoint source coverage. The sum of displacements and ordered concatenation give
the stated destination and word. Bijectivity is inherited from composition. This
proves the count before semantic coalescing; DAG IDs are not a general equality
test for differently parenthesised equal strings.

With validated image order supplied, the sweep takes O(Bp+Bq) record operations
plus concatenation interning. The reference sorts images and validates covers,
so its comparison work is O(Bp log Bp + Bq log Bq); scratch is linear in the
input/output records. Hash interning has expected, not worst-case, constant cost.

## Rank conversion has an explicit fragmentation bill

An original band lies inside one source component and maps inside one image
component, since neither partition may cover a hole. Rank is a translation on
each component. Compression therefore needs no split: subtract the source and
image component offsets, retaining the same word and width. It keeps B records
before optional coalescing, so a minimal rank representation has at most B.

Conversely let B rank bands describe a permutation of [0,m). There are a-1
internal component boundaries in rank order. Split every band at source component
boundaries and at preimages of image component boundaries. Each source boundary
can add at most one cut; bijectivity makes each image boundary have at most one
internal preimage cut. Boundaries already at band ends or sharing a cut add none.
Between these cuts both selects are translations. Lifting therefore has

    Blift <= min(m, B + 2(a-1)).

The additive term is attained even with identical labels and only two components.
For A = {0,1,2,4}, rank permutation [2,3,0,1] has two translation bands, of
length two with displacements +2 and -2. Its original-coordinate map is
0 -> 2, 1 -> 4, 2 -> 0, 4 -> 1. These four singleton bands have displacements
+2, +3, -2 and -3. Thus Blift = 4 = 2 + 2(2-1), and all four are semantically
necessary. The source boundary is rank 3; the image boundary's preimage cut is
rank 1. A compact rank-band count alone is not an original-coordinate band count.
This is the smallest ambient n found by the registered increasing-n search;
finiteness, not a separate minimality theorem, establishes that qualifier.

The reference locates boundaries by binary search and sorts the cuts per band.
Across all bands at most 2(a-1) new cuts occur. Its adapters use band/component
metadata rather than m coordinate entries; their validation and sorting costs
remain charged. A query uses binary search over source bands, plus O(log a)
rank/select if a rank representation is used, followed by actual word emission.
Direct sparse composition avoids that adapter, but has no measured speed claim.

## Byte accounting and evidence

A proposed packed layout with n, m, node IDs and payload offsets below 2^32,
and word lengths below 2^64, charges 20 bytes per band (two 32-bit endpoints,
signed 64-bit displacement, 32-bit word ID), 12 bytes per domain component
(two endpoints and a starting rank), and constant-size domain totals. Share the
domain directory only when the maps actually share it. Word-DAG accounting is
17 bytes per node (tag, length and two references) plus every literal payload
byte, including one-use words. Retained image-order arrays add 4 bytes per band;
all hash capacities, allocator overhead, simultaneously live inputs/intermediates,
construction scratch and emission stack are extra. These are symbolic field
counts, not measured Python/Rust allocations. No emitted output or dense oracle
array is hidden in that representation; materialising output still costs its
full length. The reference retains its intermediate DAG nodes.

The registration was committed before implementation/data at
`ff07c14b981a55f0678107a54a1e72814951e370`. The implementation and finite result
are pinned at `ca46c312fb8babc47df7ad9ccfcfcb87a01c4e67` under
[research/permutation-product-probes/sparse-labelled-coordinates](../../../research/permutation-product-probes/sparse-labelled-coordinates/).
The primary source is the full-domain receipt at
`5fad52458d9e3f3905dfc034872d4cfac663f0f2`; no novelty claim is made for conjugacy
or interval refinement themselves.

- All 7,054 nonempty-subset/permutation/binary-labelling adapter cases through
  ambient n=5 reproduce destinations, words and cycle lengths under round trips.
- All 159,656 sparse permutation-pair/independent binary-labelling cases through
  n=4 reproduce composition, adapter compatibility and the exact refinement count.
- All 1,000 seeded cases through n=128, including empty and multibyte words, pass;
  all 15 invalid domain, cover, image, rank and word-ID fixtures are rejected.
- Zero failures. The single-process run used 14.053 CPU seconds and 10,368 KiB
  maximum RSS, below the frozen 120-second/256-MiB budget. These are budget
  observations, not comparative performance measurements.

Reproduce with `python3 research/permutation-product-probes/sparse-labelled-coordinates/check.py`.
The deterministic `data/finite.json` SHA-256 is
`93e90848a0b4c52b0ec02c4ea17189032b6a4fe01c42ed842ef9f17038228351`.
No corpus, prebuilt consumer, online construction timing, hardware run or catalogue
import is claimed. The smallest useful next experiment is a matched prebuilt
consumer comparison on an existing balanced-band witness: original sparse bands
versus rank bands, charging the actual directory, lookup and emitted words. The
adapter now has an exact contract; this does not yet resolve selective return-aware
composition or the cost of constructing the witnessed F1a/F1b/F4a products.

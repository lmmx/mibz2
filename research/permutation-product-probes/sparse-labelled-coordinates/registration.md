# Frozen probe: sparse labelled composition and rank-coordinate conversion

Frozen before implementation or enumeration, 1 December 2026.

Question: can labelled piecewise translations be composed directly on a sparse
original-coordinate anchor set, and how many bands can its rank adapter add?
Primary source: frontier/atlas/products/2026-12-01-labelled-band-composition.md
at 5fad52458d9e3f3905dfc034872d4cfac663f0f2, whose contract explicitly omits the
sparse adapter. The return-band and multi-interval receipts retain their scopes.

Contract: A is a nonempty finite union of a disjoint maximal integer intervals
inside [0,n), m=|A|. Each input is a labelled permutation A -> A, stored as
nonempty original-coordinate source bands with constant translation and finite
byte word. Composition q(p(x)) emits U(x) followed by V(p(x)). All cycles and
empty words are legal. One shared exact concatenation DAG charges all nodes.
Compact rank coordinates identify the ordered elements of A with [0,m).
No transcript, row map or decoded output is part of the proposed representation.

Conjectures to falsify and prove separately:
1. Direct composition uses at most min(m, Bp+Bq-a) raw intersection bands.
2. Compression of original-coordinate bands into ranks needs no splitting;
   lifting B rank bands adds at most 2(a-1) cuts, hence at most
   min(m, B+2a-2) original-coordinate bands before semantic coalescing.
3. A two-component sparse domain and a two-band rank rotation can attain the
   lift bound. Exact original destinations, labels and cycle lengths survive
   both coordinate conversions; a composition can still change the cycles.

Falsifier: exhaust every nonempty A subset of [0,n), n=1..5, all permutations
of its ranks and binary one-byte labellings for coordinate round trips. Exhaust
all such permutation pairs and independent binary labellings for n=1..4 for
composition. Add 1,000 deterministic seeded sparse cases with n<=128, arbitrary
permutations, empty/multibyte words, and invalid domain/cover/image/word IDs.
Check exact bounds and find the smallest lift-bound witness in increasing n.

Decision: retain any failure and narrow the mathematical claim. Otherwise report
proof plus finite checks, not empirical proof. At most 120 seconds CPU and
256 MiB RSS; one process, no timing comparison, real corpus, decoder price,
production edits, workstation request or claim of a measured consumer product.
The code must operate on bands/components, never enumerate rows in composition
or coordinate conversion; dense arrays are validation fixtures only. Charge
component rank/select directory, every band and word-DAG byte symbolically.

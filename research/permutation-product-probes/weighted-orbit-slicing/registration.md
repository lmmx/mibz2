# Weighted orbit slicing: frozen investigation

Registered 2 December 2026, before implementation and finite results.
Source baseline: `7c32a375` (full identity recorded in results); primary operation:
`frontier/atlas/products/2026-12-01-labelled-band-composition.md`.

Question: can the length homomorphism of labelled interval composition locate
finite emitted-byte ranges without constructing composed words or expanding a
skipped transcript? Compare weighted powers with full labelled powers; equality
of lengths is suitable for boundary selection only, never for emitted-word equality.

Input is a nonempty finite permutation of original coordinates represented by
translation bands, each carrying a nonnegative integer emitted length. Labels
are immutable externally owned finite words (possibly empty, repeated or DAG
encoded). A query specifies an original start row, an explicit number H of
base-permutation visits, and an output offset q in [0,total emitted length].
Return the unique rightmost consumed visit prefix with length <= q, its row and
within-word offset; q=total returns the exact H-visit endpoint, including trailing
empty words. An interval query [a,b) returns two such descriptors; requested
output can be streamed from the base representation. All coordinates, labels,
visits, arbitrary cycles, periodic revisits and H=0 remain exact. No assumption
that a powered permutation preserves cycles is allowed.

Implement weighted interval squaring with exact adjacency coalescing, followed
by bounded binary lifting. Charge every power table, endpoint directory, base
word reference/payload, construction scratch and emitted output. Use Python
unbounded integers; packed byte estimates, if given, state their width limits.
No decoder adoption, hardware/real-corpus timing, or compactness claim follows.

Frozen falsifier and budget: exhaustive all permutations through n=4 with length
assignments in {0,1,2}, all starts, H=0..2n+1 and every byte boundary; compare
returned descriptors and interval emissions against an independent dense walk.
Add 500 seeded cases through n=32 with H<=4n, heterogeneous words and multicycles;
all invalid coverage/image/length/query cases must refuse. Check ordered slices
and composition identities, including empty and all-empty traces. Before timing,
if any, a separate append-only registration would be required: this study uses
exact operation counts and representation counts only.

Structural guards: rotations at n=2..64 with a single exceptional byte label,
equal-length labels, all-empty labels and unequal-length runs; compare weighted
and full labelled band counts, and retain any failure of compactness. Explicitly
refute substituting weights for labels when emitting. Execution <=600 seconds
and <=512 MiB, at most two corrected executions if implementation errors arise;
errors and their repairs remain recorded. One hour implementation/analysis budget.

Success: exact reusable boundary locator, proof of its bounded query cost and
honest construction/memory limits, or a minimal counterexample. Leave a source-
pinned receipt and delta; do not create an adoption claim without priced value.

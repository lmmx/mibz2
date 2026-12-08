# First-hit composition needs injectivity only on unfinished walks

**Operation:** `absorbing-first-hit-compose`. **Disposition:** proved structural
operation with an executable finite falsifier. It fills the early-stop part of
the return-aware composition question left by the
[full-domain](2026-12-01-labelled-band-composition.md) and
[sparse-coordinate](2026-12-01-sparse-labelled-coordinates.md) receipts. It is
not a corpus constructor, measured consumer witness or decoder speed claim.

## Contract

Let p be a permutation of original rows [0,n), n positive, with a finite byte
word L(x) at each source row. Let A be any anchor subset, including empty. Define
F_t(x), for integer t >= 0, by taking at most t transitions of p and stopping
at the first **positive** hit of A. The result stores its original destination,
the concatenated source words visited before that destination, and a done bit.
F_0 is identity, emits the empty word and is active even at an anchor. A fixed
point in A therefore returns after one step, not zero. Step count and emitted
byte count are different when source words are empty or multibyte.

A band is a nonempty contiguous source interval carrying constant displacement,
word-DAG ID and done bit. Bands partition the full domain. All words belong to
one shared exact concatenation arena. Stopped destinations may overlap each
other and the destinations of unfinished rows; F_t need not be a permutation.

The operation keeps a done band from F_t unchanged. For an active source x,
it applies F_s to F_t(x), adds displacements, appends the second word and takes
the second done bit. Thus it computes F_(t+s), without walking the intervening
rows or expanding the word DAG. This is absorbing composition, not ordinary
composition of two permutations.

## Why stopping does not lose the additive band bound

Every active row of F_t has taken exactly t steps. Its destination is p^t(x),
so the restriction to active rows is injective. Consequently the image
intervals of all active bands are pairwise disjoint. This is the needed
invariant; injectivity of the entire stopped map would be false.

Sort just the active first images, intersect them with the second source
partition, and pull each intersection back by the first displacement. Keep
stopped first bands as they are, and bucket active pieces by their original
source band to recover source order. Each of the B_s-1 internal boundaries of
the second partition lies strictly inside at most one active first image.
Only such a boundary adds a piece. Therefore, before any semantic coalescing,

    B_raw = B_t + c <= min(n, B_t + B_s - 1),

where c is the number of second boundaries strictly inside the active image
union. Boundaries at image endpoints add nothing. This argument also covers no
active bands, t=0, empty A, and disconnected active image sets.

For correctness, a stopped first walk has already reached its earliest positive
hit. An unfinished first walk has no hit in its first t steps; the second
horizon finds exactly the earliest later hit, or advances another s steps.
The words concatenate in chronological source order. An active result equals
p^(t+s)(x), retaining injectivity for the next composition. More generally the
implementation accepts any two interval maps with injective active restrictions;
that class is closed under this operation. The F_t interpretation additionally
requires that the inputs actually derive from the same p, A and labels; the
structural validator alone cannot certify that provenance.

Doubling reaches a horizon T >= n in ceil(log2(n)) compositions from F_1.
Every anchor has then returned, because its cycle length is at most n. Cycles
that miss A remain active; **waiting for the whole map to become done is wrong**.
Intersect the resulting bands with A's component intervals and retain those
pieces. Their destinations form a permutation of A, with precisely the cyclic
order induced from p. Every retained word is its exact positive first-return
word. Following this induced cycle from a marked anchor emits exactly its
original cycle's source words, in order. Other cycles are separate; repeating a
periodic BWT cycle to a requested output length still needs the decoder's own
stopping contract. An unanchored start needs an entry operation and a stopping
rule, and a cycle missing A cannot use this return map.

## What the bound does not buy

The recurrence still permits B_t <= min(n, 1+t(B_1-1)); logarithmically many
rounds do not imply logarithmically many records. Initial anchor membership
must be split at preimages of membership boundaries. Restricting the final map
to A also costs interval intersections and may split bands at anchor boundaries.
The separate [first-return bound](2026-11-30-labelled-return-bands.md) concerns
minimal semantic return bands; the reference does not implement cheap semantic
word equality or remove every obsolete historical cut. Intermediate DAG nodes
remain charged, even when a final band no longer references them.

Uniform horizon matters. A nine-row counterexample has three active bands,
each mapping one consecutive triple onto [0,3). An independently labelled
second identity map has four bands: its first three rows have distinct labels,
and the final six share one word. Composition makes nine pieces, exceeding
3+4-1=6. The first coordinate map can be realised by depths 0,6,3 of the
nine-cycle rotation, with empty source words. These are variable depths, not
one uniform horizon; the second map is a separate labelled operation, not a
second horizon of that rotation. The reference rejects the overlapping active
images. This falsifies extending the additive bound to arbitrary active maps;
it does not rule out adaptive schedules carrying a valid injectivity certificate.

## Costs and implementation boundary

With sorted image order and validated inputs, the sweep and output use
O(B_t+B_s) record work plus exact word interning. The Python reference sorts
active images and validates all three maps, costing
O((B_t+B_s) log(B_t+B_s)) comparison work and linear record scratch. Dictionary
interning is expected constant time per operation, not a worst-case guarantee.
The binary-search query alternative costs O(log B) before word expansion;
the checker itself enumerates rows only in fixture adapters and its oracle.

Under n and word IDs below 2^32 and word lengths below 2^64, a possible packed
record is 21 bytes: two 32-bit endpoints, signed 64-bit displacement, 32-bit
word ID, one done byte. Add 8 bytes per anchor component, 17 bytes per retained
DAG node as in the earlier receipts, every literal payload byte, optional image
order indices, hashing capacity, allocator overhead, simultaneously live input
and result arrays, validation/sort scratch and emission stack. These are field
counts, not measured Python allocations. No dense rank/select table is required.
Output expansion and writing cost the full emitted length. A singleton anchor
can still carry an entire cycle's transcript; it is not a compression claim.

The executable receives p, labels and A through a dense fixture adapter. Its
composition and extraction are band-only. It does not yet provide a measured
upstream BWT-band initializer or an economical anchor selector. A useful next
experiment is a bounded record/DAG census on an already chosen real anchor set,
with early-stop doubling compared to unrestricted powers and direct first-return
construction. No performance or adoption conclusion follows before paying all
of those costs.

## Frozen falsification evidence

Source baseline: `cb6fc017f0441e3878387bc6c75c908c36661396`. Registration:
`79a321381d8b7abd139dc07e76d0178b64bca8ae`. The implementation,
investigation log and deterministic result are pinned at
`4d81fdb93f1dcccef94814bcb1782ffc0155c916` under
[absorbing-first-hit-bands](../../../research/permutation-product-probes/absorbing-first-hit-bands/).
The result SHA-256 is
`a0f7d395fc8e51b71463314237275b383bfc429be0687929bff62cd53f57f279`.

- All 6,564 permutation/binary-labelling/anchor-mask cases through n=4,
  including empty masks, pass every horizon 0..2n and mixed/zero horizons.
- All 4,282 permutation/mask cases through n=5 with distinct multibyte words,
  and 1,000 seeded cases through n=64 with empty/multibyte words, pass.
- These give 335,429 map comparisons, plus 4,868 rotation/fixed-point guard
  horizon checks through n=64. Each case verifies doubling, exact anchor
  destinations, induced cycles and two laps from every retained marked start.
- Fourteen malformed cover/image/word/state/extraction fixtures are rejected;
  a stopped/active image overlap is accepted. The variable-depth guard produces
  the stated nine-versus-six obstruction. Zero failures.

Reproduce with `python3 research/permutation-product-probes/absorbing-first-hit-bands/check.py`.
The first actual run used 9.826 CPU seconds and 11,776 KiB maximum RSS within
the frozen 180-second/256-MiB bound. These are budget observations. No corpus,
relative timing, hardware run, production change or catalogue import is claimed.

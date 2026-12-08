# Reverse labelled bands without copying their words

**Operation:** `labelled-band-reverse-view`. **Disposition:** exact structural
operation with an executable consumer and finite falsifier. No measured
consumer-speed witness, online constructor record, current decoder price or
production claim.

## Contract and use

A labelled permutation on original integer coordinates `[0,n)` emits the finite
byte string U(x) while moving from x to p(x). Its reverse view moves from y to
p^-1(y) and emits reverse(U(p^-1(y))). Reversing bytes is distinct from reversing
Unicode characters. Empty labels, fixed points and multiple cycles are legal.

The operation reuses the existing full-domain `Band` and `Words` reference from
[composition](2026-12-01-labelled-band-composition.md). `reverse_view` constructs
the reversed band directory; `word_bytes` streams a DAG word in either direction;
`Walker.path` consumes exactly k edges from a specified coordinate. A fixed edge
count, including zero, prevents an empty-labelled cycle from causing a loop
waiting for output. The arena must be the same well-formed, topologically ordered
`Words` arena that created the input IDs; this probe does not validate arbitrary
mutations of its internal node arrays.

A reverse walk matching a forward path starting at x must begin at p^k(x), its
endpoint. It returns to x and emits the reverse of the forward path's entire
output. Starting backward at x without accounting for the endpoint gives a
different path. This provides a concrete bidirectional path-consumer contract
for future labelled-return experiments; it does not presume that a decoder's
backward source label is already attached to the correct incoming edge. Sparse
anchor adaptation and selective return construction remain separate work.

## Band and word costs

For each input band `[l,h)` with displacement d and word ID w, the reversed
directory contains `[l+d,h+d)`, displacement -d and the same w. Sort these
records by their new source coordinate. The original image partition is a full
source partition, and the reversed images are the original source partition,
so coverage and bijectivity follow without enumerating rows. Negation establishes
the inverse coordinate equation. A single polarity flag tells the word cursor
to reverse the emission order. There are exactly B output records and zero new
word nodes or literal payload bytes.

The semantic minimum band count is also invariant. Two adjacent original bands
can merge precisely when they have the same displacement and emitted string.
Their images are then adjacent with the same negated displacement and reversed
string, and can merge. Conversely, adjacent mergeable inverse bands have the
same negated displacement, so their preimages are adjacent and mergeable.
Byte-string reversal is injective. Applying this correspondence in both
directions proves equality of the minimum counts, not just a bound on the raw
records. Different DAG IDs are not assumed to decide semantic string equality;
the implementation keeps the supplied cuts.

With validation and sorting, the reference uses `O(B log B)` comparison work and
`O(B)` new records/scratch; it does not construct or expand words. If a validated
image-order directory already exists, inverse records can instead be generated
in that order in `O(B)` work (an algorithmic option, not implemented here).
The consumer retains a source-start directory, uses `O(log B)` lookup per edge,
and traverses the emitted word DAG with `O(h)` stack at maximum DAG depth h.
Reverse traversal swaps child visitation order and traverses leaf bytes from
last to first; it never creates a reversed leaf. Empty subtrees are skipped
using the existing length array. Emitting z bytes still costs at least z writes;
all expanded DAG occurrences and lookup work are paid.

Under the earlier receipt's widths, materialising both directories charges an
additional `20B` bytes of packed band fields, a polarity flag, and `4B` bytes for
the consumer's start index, besides alignment and allocator overhead. The shared
arena, its lengths and interning table remain fully charged once; retaining the
original view does not make its directory disappear. These are field counts,
not measured Python allocations. The actual Python view stores another tuple
of band objects and a Boolean, and the walker stores a Python list of starts.
No encoded transcript or dense row lookup is added.

## Composition law, and the limit of the word “inverse”

If `q after p` emits U(x) followed by V(p(x)), its reverse emits
reverse(V(p(x))) followed by reverse(U(x)). Thus reversal is an involution and
reverses composition order: reverse(q after p) is reverse(p) after reverse(q),
where each reverse operation includes both coordinate inversion and byte
reversal. The existing forward composition implementation and an independent
dense reference check this law. No new generic composition library is copied.

Coordinate inversion is **not** cancellation of output. In the free monoid of
finite byte strings, `|u || v| = |u| + |v|`. Hence an output-labelled inverse
whose composition emits the empty word exists only if both relevant words are
empty. The two-cycle with departing labels `ab` and `c` returns coordinates to
the identity under reverse composition but emits `abba` and `cc`. Simply
transporting `ab` to its inverse edge emits `ab`, whereas reversing it emits
`ba`; both are distinct from erasing it. A bidirectional algorithm must schedule
which traversal writes which output interval instead of treating reverse edges
as negative output. These are scoped algebraic arguments, not a novelty claim,
formal-tool proof, or verification of a Rust/compiler/ELF implementation.

## Reproducible evidence

Registration: `ab82a939b11827622aa1a9c18ce1edccac0d1c99`.
Implementation: `0054c5c2a047745902410a82402f0c0750e7dd1f`.
Evidence: `c6720b1e4f225080b870d89d5a13863a329e630a`, under
[research/permutation-product-probes/labelled-band-reversal](../../../research/permutation-product-probes/labelled-band-reversal/).
Source baseline: `6dadb1630b66595778abf9dfc12c797a7e37ee1a`.
The append-only investigation corrects an initially miscopied baseline prefix
before data and records that the unavailable `/usr/bin/time` wrapper ran no
checker; Python resource limits supplied the original bounds instead.

- 31,287 exhaustive permutation/label cases through n=5, with labels empty,
  `a`, and `bc`: exact inverse coordinates, emitted strings, involution,
  band-count invariance and cycle lengths.
- 2,372 exhaustive paired-permutation/independent binary-label cases through
  n=3: the reverse composition law, checked against direct dense equations.
- Every map through n=3 also exhausts starts and edge counts 0..2n+1; the
  two-cycle witness separately checks edge counts 0..5.
- 1,000 seeded maps through n=128 and arbitrary DAG parenthesisations, including
  empty and multibyte words; eight invalid domain/cover/image/word-ID cases
  rejected. Zero failures.
- A 3,298,534,883,328-byte logical word uses 42 existing DAG nodes and three
  literal payload bytes. Reversal adds zero nodes. Both 31-byte directional
  prefixes are exact with whole-word expansion replaced by an exception.
- One full run: 2.917 CPU seconds and 12,160 KiB peak RSS, within frozen
  120-second/256-MiB limits. Resource observations are not speed comparisons.

Reproduce with `python3 research/permutation-product-probes/labelled-band-reversal/check.py`.
Its deterministic JSON SHA-256 is
`1644d11e4b3606ae180ae4e709fb2c1d51c47e0acd0149ea9ea7577a4f331f01`.
The finite tests falsify implementation errors; the preceding arguments state
the general scope. Prior first-return/powering/constructor STOPs are unchanged.

The next useful consumer experiment can compare directional consumption of an
existing labelled first-return product while charging both directories,
entry-coordinate discovery, lane scheduling and output stitching. The operation
is available to the existing constructor/incubation investigations. Its result
does not by itself justify a new timed study, catalogue price or default decoder
change.

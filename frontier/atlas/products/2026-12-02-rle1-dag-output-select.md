# Decoded-byte selection from a shared RLE1 word DAG

**Operation:** `stateful-rle1-dag-output-select`. **Disposition:** exact reference
index, with a context-free-length counterexample; no performance or adoption claim.

## Contract and connection

Input is an acyclic concatenation DAG over encoded byte leaves, with an empty
identity. It may share subwords and encode repeated words without their expansion.
The result describes exactly `src/rle.rs::unrle_scalar`'s output: all successful
bytes, or its partial output and `RunUnfinished` if the final four equal bytes lack
a count. Queries return decoded length/error, one decoded byte, or a byte range.
Selection also returns the encoded **emission event** position and the offset within
that event; a final pending-byte flush is explicitly tagged at encoded length N.

An emission event is not the original byte's position: in encoded `ab`, the `b`
event flushes `a`. Nor is it a BWT row coordinate. Mapping this index into a labelled
permutation consumer requires its original row/word-order adapter, separately paid.
The input does not claim BWT validity, permutation coverage or corruption checks.

This connects [weighted orbit slicing](2026-12-02-weighted-orbit-slicing.md)'s missing
RLE1 boundary dependence with the existing [five-case RLE1 transfer](../../../research/composition-probes/rle1-boundary-summary/README.md).
It reuses that exact reference, not a new transducer construction. Rank/select by
subtree weights is standard; the useful connection here is **evaluating each
subtree's emitted length at its actual incoming RLE1 state**, plus preserving the
production scalar's deferred/error output convention.

Primary sources are pinned at master `c4c0a30821d3bdc7de837daa8252fb1bdaa737f8`.
The [registration](../../../research/permutation-product-probes/rle1-dag-output-select/registration.md)
was frozen at `99eaee16`; implementation and finite evidence are at
`599c780f6d5f0fc05f725ad925f47f346a5de527`. The [raw result](../../../research/permutation-product-probes/rle1-dag-output-select/results.json)
contains SHA-256 hashes of both new scripts and the reused transfer source.

## Exact index and proof

A transfer state is `(c,k)`, with 0..4 pending copies and canonical empty state
for k=0. At k=4 the next encoded byte x emits 4+x copies of c and resets. A different
byte while k is 1..3 emits those k copies and begins a new pending byte. Otherwise
one more copy is pending. Final k=1..3 is flushed, whereas final k=4 reports the
error without flushing those four bytes. The earlier transfer proves equivalence
to the scalar, including its partial output on that error.

Every DAG node caches the earlier summary: first byte and five `(out-state,length)`
rows. They cover empty, 1..3 pending copies matching the first byte, and pending
count. A nonmatching pending prefix uses the empty row with its prefix length
added; a pending-count input uses row four regardless of pending byte value.
That last value must still travel in the incoming state when producing actual bytes.
Concatenation combines two summaries in ten lookups, without expanding either word.
An empty node is identity. Only existing node IDs can be concatenated, so the
append-only constructor cannot create a cycle.

For a query q within the nonterminal output of node `X || Y` entered in state s:

1. Apply X's summary at s, obtaining state t and emitted length a.
2. If q < a, descend X with state s and the unchanged q.
3. Otherwise descend Y with state t and q-a, adding X's encoded length to the
   emission-event coordinate.

The concatenation invariant says the output is exactly the bytes emitted by X
at s followed by those emitted by Y at t. Thus both branches preserve the query's
meaning. A zero-emission X is safely skipped while its state change is retained.
Induction reaches a byte leaf whose state transition emits the selected byte;
that flush is homogeneous, so its value, length and within-event offset are exact.
Traversal is iterative and assumes no balance. Root finalization handles the
separate terminal flush, or excludes the malformed pending quartet.

A range iterator selects its first byte, emits the remainder of that same event
up to the requested endpoint, and repeats. Each event has at most 259 bytes; the
iterator expands no unrequested encoded prefix or decoded prefix. This is still
output copying, not free emission. It intentionally uses a fresh root descent per
event, rather than claiming an unimplemented amortized traversal bound.

## Scalar lengths fail at word boundaries

Let X be encoded `61 61 61` (`aaa`) and Y be `61 00` (`a` then zero).
Decoded independently their lengths are 3 and 2. But XY is four `a` bytes followed
by count zero, so its decoded output is `aaaa`, length 4, not 5.
The fixed length of a standalone word cannot replace its boundary transfer.
Similarly, a zero-emission subtree need not have no effect: X emits nothing until
a later byte or finalization, but changes the pending state to three copies of `a`.
This counterexample rules out simple additive per-word decoded lengths, not the
existing five-case summary or the weights-only contract for a different operation.

## Costs and structural witnesses

Let V be retained DAG nodes, h the queried root's height, and K the emission events
intersecting a range of B decoded bytes. Under unit-cost integer arithmetic:

- Each new concatenation does ten transfer lookups and expected O(1) pair interning;
  building a supplied V-node DAG is O(V). From raw m-byte input, the reference still
  reads m bytes and allocates O(m) transient node references before deduplication.
- Retained space is O(V): encoded lengths, heights, child IDs or byte, first-byte and
  empty markers, five outgoing states and five lengths, plus byte/pair dictionaries.
  All retained nodes count, even if unreachable from a later selected root.
- Selection uses O(h) lookups, O(1) traversal state and no emitted-prefix allocation.
  Range iteration costs O(Kh+B) including output copying. `emit` joins fragment
  byte strings into one result, so those fragments, references and final result
  occupy O(K+B) transient/output space; the lazy `fragments` API does not collect them.
- Repeating a supplied root t times by binary concatenation adds O(log t) nodes;
  it does not discover a repeated motif in an unrelated input. An arbitrary DAG may
  have linear height: there is no unconditional logarithmic query bound.

These are operation/storage counts, not packed byte sizes or elapsed-time claims.
Python object/hash overhead and integer bit costs are owed. The 2^80 fixture exceeds
fixed-width 64-bit sizes, so a native port needs checked arithmetic and explicit
limits. Existing label/word stores, DAG discovery, conversion and original-coordinate
mapping remain paid inputs; no decoded transcript is hidden in the index.

A repeated `ff` encoded stream of length 2^50 is represented by 52 nodes including
empty and literal, height 51. It has 58,321,615,174,447,716 partial output bytes and
`RunUnfinished`; all five sampled selections take 50 descents and have the exact
analytical emission-event coordinates. The encoded length 2^80 fixture uses 82
nodes, height 81. These are algebraic witnesses checked by quotient/remainder,
not materialized huge oracle outputs or permitted decoder allocations.

A nonuniform word `61 61 61 61 ff 62` repeated 2^40+3 times represents
285,873,023,222,540 decoded bytes (`a` repeated 259 times, then `b`, per unit) in
50 nodes, height 45. Queries and a cross-unit range match that direct formula.
This demonstrates reuse and state propagation, not real-corpus compression.

## Reproducible evidence and disposition

Run `python3 research/permutation-product-probes/rle1-dag-output-select/check.py`.
It compares against stored results without rewriting them. The finite suite checks:

- Every ternary string over `{0,1,255}` through length 7 under left, right and
  balanced associations, plus 500 seeded random/run-heavy repeated-word DAGs.
- 10,340 roots, including 282 malformed roots; 570,393 byte/event selections;
  44,429 ranges, exhaustive for strings through length 4. All match independent
  scalar and delayed-group event oracles; zero failures.
- Fourteen malformed API rejections; the explicit scalar-length counterexample;
  a height-1,500 skew DAG traversed without recursion; huge repeated-DAG witnesses.

The resource verification used 3.65 CPU seconds and 13,568 KiB maximum RSS, below
the frozen 600-second/512-MiB check budget. These are correctness-check resources,
not a constructor/consumer benchmark. No compiled Rust differential, full-decoder
error equivalence, CRC-range operation or target-machine speed is claimed.

This leaves a reusable exact connection for already justified shared-word products:
cache transfer rows at their DAG nodes and select decoded ranges without expanding
earlier words. Existing constructor/composition programmes can price that connection
on their own actual producers; cheap DAG construction, useful word reuse and paid
query economics remain unknown. No new adoption claim or workstation run follows.

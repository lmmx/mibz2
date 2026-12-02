# RLE1 chunk-boundary summaries

Claim: decoder-composition--rle1-boundary-summary

## Prospective contract (2026-12-02, before implementation or results)

Question: can a compact exact boundary transfer let independently produced inverse-BWT
chunks expand without a serial byte-by-byte RLE1 handoff? Inputs are byte chunks in
known output order, *after* inverse BWT and before RLE1. The operation is useful only
where a producer can already supply that order; it does not solve anchor ordering,
CRC composition, malformed BWT validation, or placement.

Baseline: the scalar RLE1 rule in `src/rle.rs` at
`cb6fc017f0441e3878387bc6c75c908c36661396`. Four identical bytes require a following
count byte (0..255); that count is data, not a new literal. A final group of four
without its count is `RunUnfinished`. Preserve successful bytes and the scalar
reference's partial output on that error. No production source changes.

Candidate: a five-case boundary transfer storing outgoing pending-run state and
emitted length. A nonempty chunk distinguishes an empty state, 1..3 pending copies
matching its first byte, and a pending count. A nonmatching 1..3-byte prefix flushes
before the empty-state case. Compose transfers before expanding chunks into disjoint
ordered slices. Independently emitted chunk buffers, their summary construction,
prefix propagation, expansion, final flush and output storage are all paid work.

Budget: at most 90 minutes and 120 CPU seconds of local correctness/structural probes;
no workstation run, new dependency, production adoption or speed claim. Implement a
safe standard-library Python reference, exhaustive small binary strings and all
partitions, seeded byte/run-heavy cases, all 1,025 states (empty plus four pending
lengths for 256 byte values), and associativity. Check the summary against the scalar
reference and preserve any counterexample before fixing it. The reference is an
executable specification, not a compiled Rust differential test.

Decision: retain an exact reusable operation if all checks pass; quantify extra
transition work and live storage, and explicitly test whether synchronization has
an input-independent bounded-prefix guarantee. Reject a universal bounded-prefix
shortcut if a counterexample survives arbitrary extension. Without a real producer
composition and native paid benchmark, no decoder throughput or adoption verdict is
possible. A failure of cheap construction invites at most one distinct algebraic
rescue (composition or run skipping) within this budget.

## Results

Pending.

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

## Investigation log

The frozen contract above is unchanged. Results below are structural correctness and
operation counts, not elapsed-time measurements or decoder performance evidence.

### First check and bounded rescue (before rescue data)

The initial reference passes all 43,691 exhaustive partitions, 18,943 three-way
associativity cases, 72,775 arbitrary-state cases and 1,000 seeded cases. Uniform
zero-byte inputs through 65,536 bytes never synchronize: pending lengths rotate
modulo five. That is a counterexample to every fixed synchronization prefix, not a
reason to guess a longer prefix.

Rescue to test within the same budget: construct the summary of a known homogeneous
run directly. For incoming matching pending length k and run length n, the state is
(k+n) mod 5 and the emitted length is floor((k+n)/5) * (4+c), where c is the repeated
byte. Compose these run summaries. Verify all byte values at short lengths and
seeded long/run-mixed strings against the existing byte scanner. Charge discovery
of runs when the producer does not supply descriptors: this removes the five-state
uniform scan, not the need to discover input bytes or write decoded output.

## Exact operation and proof

`State(c,k)` defers k copies of c, with k in 0..4; k=0 is canonical empty.
For k=4, the next input byte x flushes 4+x copies of c and resets the state.
For k<4, a matching byte increments k; a different byte flushes k copies of c
and starts a new pending run of length one. End of block flushes 1..3 pending
bytes, but k=4 returns `RunUnfinished` without flushing those four bytes.
Induction over the next complete scalar token (literal or five-byte run) proves
identical successful bytes and identical partial output on that error. Deferral
is needed: eagerly emitting the first three bytes would change the reference's
partial output for an unfinished final run.

For a nonempty chunk beginning with f, its five rows store the outgoing state and
emitted length for initial empty, (f,1), (f,2), (f,3), and (f,4). These cover every
possible incoming state:

- An incoming (c,k), k=1..3 and c!=f, flushes k copies of c before behaving exactly
  like the empty case. Add k to that case's length; its outgoing state is unchanged.
- An incoming (c,4) consumes the first byte as its count and resets regardless of c.
  The emitted **value** depends on c, but its **length** and outgoing state do not.
  Use row four for length/state and seed the later expansion with the actual c.
- Matching cases and the empty state use their corresponding rows directly.

An empty summary is identity. Applying the left transfer then the right transfer
and adding emitted lengths constructs the concatenation summary in five row pairs
(ten lookups), independent of byte length. Because ordinary state transitions
compose and lengths add, this composition is associative. Thus either a sequential
O(chunks) prefix or a tree prefix can derive each chunk's incoming state and output
offset. The reference then expands chunks in **reverse order** into disjoint slices,
with one final flush: exact output does not depend on chunk execution order. This
establishes data independence, not a measured parallel implementation.

There is **no input-independent finite synchronization prefix**. On a chunk of
constant c, the five possible pending lengths advance by k -> (k+1) mod 5, a
permutation, so distinct initial phases never coalesce for any length. The compact
summary remains exact. For a supplied constant run (c,n), its row k is closed-form:
q,r = divmod(k+n,5); emit q*(4+c) bytes and retain (c,r), or empty for r=0.
`summarize_run` implements this operation; `summarize_runs` composes it, charging a
full input traversal to discover runs when descriptors are absent. Count bytes
remain count bytes even when their numerical value equals the repeated symbol.

## Checks and paid work

`results.json` records Python 3.12.14, source-byte hashes and all counts. Reproduce
from this repository with:

```sh
python3 research/composition-probes/rle1-boundary-summary/probe.py
```

All checks passed: 43,691 partitions of every binary string through length eight;
18,943 three-way compositions in both associations; 72,775 applications across
all 1,025 input states on 71 selected chunks; 1,000 seeded arbitrary/run-heavy cases
(including empty chunks); 9,728 closed-form run comparisons covering every byte
value; and 1,000 composed-run comparisons. The seed is 20261202. The scalar oracle
is a direct transcription of the source rule, not an independently compiled Rust
control. No full decoder CRC/corruption equivalence is claimed.

Three existing repository files provide a reproducible **source-byte census**, not
Wikidata or the benchmark `text` corpus. Each is RLE1-encoded, split and expanded
back byte-for-byte. At 4,096-byte chunks:

| decoded input | encoded bytes | chunks | summary transitions | expansion transitions | total / encoded byte |
|---|---:|---:|---:|---:|---:|
| induction prose fixture | 12,745 | 4 | 12,793 | 12,745 | 2.00377 |
| RLE source text | 28,468 | 7 | 28,556 | 28,468 | 2.00309 |
| lanes source text | 25,741 | 7 | 25,853 | 25,741 | 2.00435 |

These are algorithmic transition counts, not instruction counts, elapsed time or
throughput. A synchronized chunk of length n and prefix l pays n+4l summary
transitions plus n expansion transitions. An unsynchronized uniform chunk pays 5n
summary transitions plus n expansion transitions in the byte-scanned variant;
the run algebra eliminates those 5n transitions *when its descriptor is supplied*.
Literal-heavy inputs still pay discovery and many run compositions (12,495,
25,678 and 23,055 descriptors respectively above), so run composition is not a
blanket faster scanner.

Storage: five outgoing states and five lengths per summary, plus its first byte
and an empty marker; O(chunks) prefix plans; an exactly sized zero-initialized output
buffer; and bounded temporary flush strings of at most 259 bytes. Python object and
allocator overhead is not a native layout or peak-RSS measurement. Inputs remain
resident. Output zero-initialization and all final bytes are written in addition to
the counted state transitions; prefix lookups, scalar-oracle validation and allocation
are not hidden as timing savings. A native port must check arithmetic overflow and
output limits and benchmark against the actual AVX2 production kernel.

## Disposition and next usable connection

**Exact reusable reference operation; no performance/adoption verdict.** The
five-case transfer closes the RLE1 boundary-state dependency for independently
emitted byte chunks. A separate eager summary pass is not justified as a speedup:
it adds almost one full scan even on inputs that synchronize quickly, and cannot
rely on a bounded prefix universally. Uniform-run algebra is a valid rescue only
for producers that cheaply expose those runs; discovering them afterward is paid.

The next informative connection is to compute/cache transfers while an existing
labelled-word or run producer spells its output, compose them in actual segment
order, then compare the complete producer + prefix + expansion path with its
current contiguous RLE1 path. Existing decoder-composition investigations can draw
on this operation without changing their held scope. First price actual code-word
reuse and descriptor cost; do not queue a target-machine run or open a production
adoption claim from this reference alone. CRC combination, anchor/cycle ordering,
full corrupted-block behaviour and native resource costs remain separate unresolved
composition requirements. The recurring programme stays open.

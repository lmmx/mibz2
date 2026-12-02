# Five-case RLE1 actions compose without decoded payloads

**Disposition:** exact state-and-length operation with executable falsifiers;
no measured speedup, decoder price, corpus result or production adoption.
This supplies an explicit RLE1 state connection missing from
[weighted orbit slicing](2026-12-02-weighted-orbit-slicing.md) and the boundary
condition identified by [word CRC summaries](../../../research/composition-probes/word-crc-affine/README.md).
It is a compact specialization of ordinary finite-state transducer composition,
not a novelty claim for transducers, monoids or parallel prefix scans.

## Contract and five-case theorem

The input is an arbitrary finite byte word in forward RLE1-coded order.
A streaming state is idle, or `(c,r)` with byte c and r in 1..4. For r<4,
an incoming byte b emits b and moves to `(b,r+1)` if b=c, otherwise `(b,1)`.
For r=4, b is a count: emit b additional copies of c and reset to idle.
Thus zero and 255 are both legal counts. Four literals have already been
emitted when the state becomes pending. Only termination of the *whole*
stream with r=4 is an unfinished-run error; a chunk may end there legally.

A word's action maps every one of the 1,025 incoming states to an exact exit
state and the number of newly emitted bytes. It does not store those bytes.
Empty input is the identity action, retaining even a pending incoming state.
For a nonempty word whose first byte is b, five records suffice:

| Incoming state | Record |
|---|---|
| idle, or `(c,r)` with c != b and r<4 | 0 |
| `(b,1)` | 1 |
| `(b,2)` | 2 |
| `(b,3)` | 3 |
| `(c,4)` for any byte c | 4 |

**Proof.** Every state in case 0 emits b and becomes `(b,1)` after the first
byte. Cases 1..3 are singleton states. Every state in case 4 emits exactly b
bytes and becomes idle after the first byte. Those bytes can have different
values, but their count and subsequent state evolution agree. Running the
remaining suffix proves each case's shared exit state and length. Five
representatives—idle, `(b,1..3)`, and `(0,4)`—therefore determine the action.
No bounded synchronization assumption about the suffix is needed.

## Ordered composition, powers and chunk seeds

Write a summary as `S(s)=(t,L)`. For words u followed by v, define

    S_uv(s) = (t2, L1 + L2),
    where S_u(s)=(t1,L1) and S_v(t1)=(t2,L2).

If either word is empty, use identity. Otherwise the first byte remains u's
first byte, so evaluate its five representatives through both summaries and
retain the five resulting pairs. This uses ten action lookups and five
integer additions; no original or decoded word is read. The five-case proof
shows that the reconstructed representation is exact for *all* states,
including classes that v partitions differently from u.

Function composition and addition prove associativity and identity. Order
matters: `00 00 00 00 | ff` emits 259 zero bytes and ends idle, whereas
`ff | 00 00 00 00` emits five bytes and ends pending. Binary exponentiation
therefore computes a repeated encoded word's action in O(log repetitions)
constant-record compositions. It does not decode that word or allocate its
hypothetical output. The reference uses exact Python integers.

For encoded chunks W_i, applying the summaries from idle gives each chunk's
incoming state and exclusive decoded offset. Independently emitting W_i
from that state into its assigned output interval reconstructs precisely the
serial valid output: induction gives the same incoming state, each length
is certified, and concatenation preserves byte order. The reference supplies
a serial seed scan and real emission checks. An associative parallel prefix
implementation could use O(k) work and O(log k) depth for k summaries; no
parallel implementation or timing is claimed here.

The theorem applies after the existing permutation operation supplies its
ordered words; original row coordinates, cycle stopping and marked-row rules
are unchanged. It also applies to empty labels and repeated visits. Replacing
weighted band composition's scalar addition with these actions is possible
as an algebraic connection, but equality of scalar lengths does **not** permit
coalescing unequal actions. No compact action-valued band constructor, cycle
coverage certificate or RLE1-aware byte locator is implemented by this probe.

## Constructive limits

- Context-free word length fails: the one-byte word `ff` emits one byte from
  idle but 255 bytes from `(A,4)`. For `AAA | A,2`, exact chunk offsets are
  0 and 3, and the complete decoded length is 6. Decoding each chunk from idle
  instead produces five bytes with the last count treated as a literal.
- No universal fixed amount of lookahead synchronizes RLE1 state. On input
  zero, the states idle, `(0,1)`, `(0,2)`, `(0,3)`, `(0,4)` form a five-cycle.
  Therefore every word `0^m`, for any m>=1, has five distinct exit states on
  these incoming phases. The five output cases cannot generally be merged.
  This is not a bit-storage lower bound: a specialized arithmetic encoding
  of that cycle can of course be smaller.
- State/length does not determine output or CRC. The word `ff` from `(A,4)`
  and `(B,4)` has the same summary outcome `(idle,255)`, while emitting 255 As
  or 255 Bs. Word storage, stateful emission and any checksum remain necessary.
- A pending exit rejects only a completed stream. The reference's incremental
  emitter can expose four literal bytes before detecting final truncation;
  production's group parser may not. Valid output and terminal unfinished-run
  classification are checked, **not** partial output-buffer equivalence after
  error, container errors, randomized-block handling or full decoder parity.

## Paid costs and representation boundary

The reference constructs each summary by five scans, O(5|W|) transitions and
constant auxiliary state; it allocates no decoded word during construction.
Each nonempty summary retains one first byte, five exit states and five exact
nonnegative lengths. Empty summaries retain an identity tag. A hypothetical
explicit packed layout using a u16 first-byte/empty tag, five u16 state codes
(0..1024), and five u64 lengths has 52 payload bytes before alignment or
container metadata. This is a layout proposal, not measured Python heap size;
the ordinary aligned struct may be larger. Every addition would need checked
arithmetic. A full dense table needs 1,025 state/length pairs in the same model.

The huge-repeat fixture produces length 4*2^80 and specifically does **not**
fit that u64 estimate. Python integer operations pay their actual bit lengths.
Powering retains constant many summaries, with O(log repetitions) additions
of growing integers. Summarizing k chunks additionally retains O(k) summaries,
and the reference seed scan retains k state/offset pairs. The second pass
reads all encoded bytes again and writes every decoded byte; external words,
output allocation, seeds, container overhead, summary validation or conversion
and CRC all remain paid. Constructing summaries from a shared concatenation
DAG would cost O(1) compositions per node after its leaves, but discovering
such a DAG is not supplied for free.

The public reference expects summaries produced by `summarize`, `compose`
or `power`; it provides no untrusted-summary deserialization/certification API.
The initial five scans may be too costly for one-use words. The result removes
a state-table explosion in this operation, not the prior inline-FSM/WordMeta
performance STOP in `frontier/dead-ends.tsv`, and does not retry that kernel.

## Frozen evidence and reproducibility

- Source baseline: `c4c0a30821d3bdc7de837daa8252fb1bdaa737f8`.
- Pre-implementation registration: `6796e67d`.
- Initial implementation/checker: `edb73114`; original raw Run 1 preserved.
- Power extension: `6de2fb00`; raw Run 2 preserved.
- Independent payload extension: `35590c80`; raw Run 3 preserved.
- [Investigation directory](../../../research/permutation-product-probes/rle1-five-case-summary/)
  contains the append-only registration updates, reference, checker and three
  raw JSON files with exact source commits and SHA-256 source digests.

Run `python3 research/permutation-product-probes/rle1-five-case-summary/check.py`;
it prints fresh results and does not overwrite archived evidence. Run 3 checks:

- 511 binary words through length 8, 4,097 splits and 18,943 associativity cases;
- 1,061,362 state/length comparisons, including all 1,025 incoming states on
  1,027 full-byte fixtures covering every byte and maximum count;
- 2,538 independent scalar-parser output/error checks, plus 1,000 seeded
  concatenations comprising 5,933 chunks with arbitrary incoming states;
- 18,207 finite power comparisons, the `0^5` word repeated 2^80 times without
  expansion, 100 nonsynchronizing-prefix instances and 14 invalid rejections;
- zero failures. All three runs together use under four CPU seconds and
  less than 16 MiB maximum RSS, within 180 seconds/256 MiB. These are checker
  resources, not comparative constructor or consumer measurements.

Existing constructor/composition work can now test compact stateful length
summaries for already retained dictionary/DAG words or chunk seeds, pricing
construction and replay against the current decoder. The smallest distinct
empirical question is whether real word reuse amortizes the five-path scan
and seed metadata. No adoption, queue or mandatory successor claim follows
from this unpriced exact operation.

# MTF chunks can be decoded before their incoming alphabet is known

**Exact reference operation, with a scoped single-process implementation loss.**
Moving a rank to the front depends on positions, not byte identities. A chunk can
therefore decode once on symbolic byte indices, retain its final permutation and
symbolic output, then map both from the incoming alphabet. Ordered permutation
prefixes recover every chunk's incoming alphabet without replaying its MTF work.
This separates the MTF state dependency from output materialisation; it does not
remove the work or establish a parallel decoder gain.

The executable reference in `probe.py` has two output forms: expanded symbolic
bytes, and symbolic `(index, repetition)` packets. Both include RLE2 planning,
ordered length/error validation, chunk construction, prefix composition,
materialisation and counts. They preserve output and errors at the scanner-to-MTF
interface. They do not modify production code or expose partial output on errors.

## Contract and proof

Let an incoming alphabet be an injective array A of k bytes, and let U be a fixed
sequence of rank operations. Decode U from identity indices 0..k-1, recording
output labels T and final position-to-original-position permutation P. For every
rank step, selecting and moving position r commutes with the elementwise
renaming i -> A[i]. Induction over the operations gives actual output A[T] and
final state A[P]. Repetition of the current front commutes with the same map.
A local histogram H maps to actual counts by adding H[i] to counts[A[i]].

If P is the first chunk's permutation and Q the second's, their concatenation is
`compose(P, Q)[i] = P[Q[i]]`. Function composition makes this operation associative
with identity, but generally not commutative. An exclusive prefix scan gives the
incoming alphabet for each chunk. This reference uses a sequential prefix; a
parallel prefix and parallel chunk implementation are not supplied or measured.

**A summary cannot generally be tiny.** Every one of k! final permutations is
reachable: move the requested target entries to the front in reverse target
order. Thus any exact state summary supporting arbitrary subsequent rank reads
must distinguish k! states and needs at least ceil(log2(k!)) bits. At k=256 this
is 1,684 bits, or 211 whole bytes. The byte permutation costs 256 bytes. This bound
is for unrestricted exact final-state summaries, not a claim about a particular
workload's compressibility or a complete output summary. `structure.py` checks
873 reachability witnesses (all permutations through k=6).

Two tempting shortcuts fail. Rank histograms lose order: ranks [1,2] and [2,1]
have identical histograms but different final permutations. Cutting inside a
RUNA sequence changes lengths: [RUNA,RUNA] emits three front bytes; treating its
halves as independent runs emits two. `structure.json` retains both witnesses.

The planner therefore validates complete runs before chunking the resulting
packets. It tests run weight while consuming run bits, then block length on run
flush, then length for the following literal. This matches scalar error
precedence: an overlong unflushed run reports RunTooLong even if its eventual
output would exceed the block bound; an earlier flushed overflow wins over a
later bad run. Internal out-of-range symbols or absent EOB are rejected as
invalid scanner contracts; the scanner is responsible for these checks in the
real decoder. Partial mutable scratch after an error is outside this interface.

## Paid costs and limitations

Write S for scanned symbols, P for validated packets, N for expanded BWT bytes,
k for alphabet size and J for chunks. This implementation pays a serial O(S)
validation/packet pass and stores P descriptors. Chunk MTF performs the literal rank
moves plus redundant rank-zero pop/insert operations for run packets in this
simple reference, and k-state initialisation per chunk. Prefixes and
histogram remapping each cost kJ indexed operations. Dense output adds N symbolic
bytes and an N-byte translation pass. Packet output adds P symbolic descriptors
and maps P labels before expansion; it avoids translating N expanded bytes.
Both retain the final N-byte result. Python tuple/list/object overhead is real
in the implementation and is included in the traced peaks, not hidden behind
packed payload estimates. The algorithm has no extra speedup factor inferred
from the number of chunks.

The full-state lower bound applies before the histogram: a u8 permutation plus
u32 histogram alone costs 5k bytes per chunk in a packed native design. For
k=256 and 256-packet chunks that is 5 bytes of summary per packet; at 2,048 it
is 0.625. A packed planner adds roughly 5P bytes (u8 rank, u32 length, excluding
padding); dense symbolic bytes add N, while symbolic packets add roughly 5P.
These are analytical layouts, not measured Rust allocations.

The current decoder already counts a run in one increment. The first Python
control mistakenly counted expanded output with Counter; its apparent one-run
win included that extra pass. `measurements-v1-counter-control.json` is retained
but superseded for comparison. The corrected scalar counts inline, as src/mtf.rs
does. No acceptance rule or workload changed.

With the corrected control, every measured single-process reference arm loses:
dense is 1.829–2.746x scalar CPU time and spans 2.098–2.975x. For the three
non-run families the dense Python peak is about 1.0–1.16 MB and spans about
2.03–2.20 MB, versus 0.13 MB scalar. The single-run spans representation uses
about 40 KB versus 39 KB scalar, but still pays a state-summary tax. Seven
alternating rounds on each of four 16,384-byte synthetic families and two chunk
sizes are retained in `measurements-v2.json`, including CPU times, input/symbol
hashes, traced peaks and exact output comparisons. These are Python reference
measurements, not real-corpus, native, i9, or whole-decoder prices.

**Disposition:** retain the exact operation and reject this sequential Python
realisation as a performance improvement. The operation offers a concrete
building block for parallel MTF within a block, particularly when block-level
parallelism is insufficient. The next informative native experiment would fuse
packet planning into an already-paid scanner pass and run independent symbolic
chunks concurrently, charging summaries, mapping and actual worker/core budget
against the existing MTF implementation. It needs its own ordinary ownership
and paid native validation. No speedup, production adoption or workstation run
is implied. The stale decoder model and held renewal prevent current station
pricing; no historical MTF percentage is used as current headroom.

## Reproduction and evidence

From this directory, each command completes within the registered 120-second
process bound:

```sh
python3 verify.py
python3 structure.py
python3 measure.py
```

The frozen contract is commit fff60c95fa; initial implementation and diagnostic
are 32422ecae8; the scalar control repair before v2 timing is 6bf71bf81b. The
reference source `src/mtf.rs` at ad5d4003aab95d05926a871748a2597140918b56 is
identical to this branch's reference source. Python 3.12; no external packages,
unsafe code, Rust compiler or workstation used.

`checks-v2.json`: 5,601 streams, 62,126 differential comparisons across both
representations and chunk sizes, including 3,535 BlockTooLong and 12 RunTooLong
streams; 400 composition checks; 726 output/state equivariance checks; 10 invalid
scanner-contract rejections; zero failures. Small exhaustive checks cover
alphabets of sizes 1–3 and all legal prefixes through length five; deterministic
stress also covers k=16 and k=256, nonidentity mappings and encoded-byte parity.
All output and counts agree. The old `checks.json` and v1 timings remain as
append-only evidence of the earlier control. `MANIFEST.sha256` pins every
current source and evidence file except itself.

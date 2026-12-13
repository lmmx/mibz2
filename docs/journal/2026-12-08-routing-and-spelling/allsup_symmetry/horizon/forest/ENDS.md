# Two decoded endpoints from one seam

10 December 2026 · Follow-up to the [revised T122 and T123 questions](../../../../2026-12-08-exchange/2026-12-10-delimiter-claude.md) at 0eb58ac3c · [Block data](lanes.csv) · [Totals](ends.csv)

**Two readers have known offsets before either starts.** The first writes at zero. The second writes down from the decoded length obtained during terminal formation. They check CRC at their meeting point. In the colon arm this halves the longest reader chain to **0.335254 edge reads per original L-run**, aggregated over blocks. The new construction also stores the width-one non-marker pieces in **12 bytes each from birth**, cutting the maximum logical forest-build payload from 7,175,815 to **3,939,919 bytes**. Both changes work together. Neither measures a time saving.

## Why the other anchors are different

Cut the return cycle at the edge containing the primary. Each remaining edge u → v emits a decoded phrase of length d(u). A direct forward write needs offset p(u), with

`p(v) = p(u) + d(u)`.

Giving all offsets solves weighted list ranking on this path. Conversely its prefix sums give the offsets. The tree is an efficient description of how to form the edges. Its children are sorted by intervals, and their widths and byte masses are additive. Those sums alone don't give general text prefixes.

Take `a:bbc:d:cc:`. The delimiters at text indices 1, 5, 7, 10 have delimiter ranks 1, 3, 2, 0. The seam goes 0 → 1. After the prefix `a:`, the remaining path goes 1 → 3 → 2 → 0, emitting `bbc:`, `d:`, `cc:`. In rank order the outgoing words of 1 and 2 form a consecutive range. In output their starts are 2 and 8, with rank 3 between them. Using just the length of rank 1 to place rank 2 gives 6, a wrong write.

The full labelled graph does determine order. This obstruction concerns a rank-prefix calculation. It gives no impossibility result for computing a few interior anchors cheaply. Two ends avoid that problem entirely. The left reader writes `bbc:` and the right reader puts `cc:` at 8. The left takes the remaining `d:`. Both finish at 8.

## Construction and proof

Use the [shifted delimiter phrases](../../leap/forest/README.md#remove-the-encoded-output-pass-as-well), including the marker-as-count rule. For a terminal span of width w with decoded phrase h, add w times its decoded length to a 64-bit sum. On the unique edge that crosses the primary, save its endpoints (b,a) and code c. Subtract **one** full copy of c from the sum and add the separately decoded prefix and suffix lengths. The result N is the exact decoded length by the partition of the cycle. The block header supplies the expected CRC. It supplies no decoded length.

Open already [traverses XOR neighbours](../../../../../../src/open.rs) in its bidirectional path. Here each slot combines **both labels** too. Zero the table. For each edge i → j with code h, XOR pack(j,h) into slot i and pack(i,h) into slot j. Pack uses the original row bits and code field. At a vertex the incident pair from the known side cancels, revealing both the next vertex and the forward phrase on the other side. This needs the opposite **code** as well as its row. The seam gives both initial operands.

* Emit prefix forward and suffix backward into opposite ends of [0,N). Start at a with pack(b,c) and b with pack(a,c).
* Take one edge at each end while at least two remain. Put a right phrase of length d at [hi−d,hi) in normal text order, then decrease hi by d. Update each saved pair with the old vertex and the code just recovered. Give an odd last edge to the left.
* After every step the gap holds exactly the outputs of the remaining path. No writes overlap. After m−1 edges the vertices and output cursors must coincide. This works for a single marker as well.

The [reader](both.hpp) needs no ordinary edge table. It checks the marker quartet guard using just sorted pairs of directed singleton edges, rejecting three consecutive singleton transitions. A full compiled phrase has length one iff its raw body is empty. There were 261 singleton edges for colon and zero for comma. The ordinary table and a dense inversion remain as independent test controls. The checker targets the same admitted primitive columns and checked bit widths as the original. A general decoder needs its usual guards, bounds checks and fallback.

### Check the block CRC without another pass

Let T be the unreflected bzip2 CRC table with polynomial 0x04C11DB7. A forward step on byte z is `y = (x << 8) XOR T[(x >> 24) XOR z]` on 32 bits. The low bytes of T form a permutation, checked for all 256 entries. So the low byte of y gives the table index i and

`x = (y >> 8) XOR (T[i] >> 8) XOR ((i XOR z) << 24)`.

Start the left register at all ones and the right at the complement of the expected block CRC. On the right read each phrase in reverse byte order while storing each byte at its forward address. Equality of the two registers at the join is equivalent to the usual CRC test by invertibility. This is a scalar reference. A vectorised decoder would need to price the reverse CRC against forward folding.

## Width one, including the internal vertices

The colon forest has 13,923,471 contained pieces. Of 10,763,387 contained units only 2,802,062 are leaves. The other 7,961,325 have **one child each**. A unit cannot be split across integer intervals and cannot have two nonempty contained children. If it has one, that child covers it, so it is not an entry. If it has none, it is an entry. Splitting at the delimiter bucket makes every unit whose symbol differs from the marker a contained child, determinable from the run at birth.

[units.inc](units.inc) emits two source-sorted streams directly, full pieces and such units. A unit stores source and destination in 20 bits apiece. Before the stable scatter, the free field holds its symbol. The ordinary four-byte order cell gets a tag, the byte and a 20-bit unit index. The free field of the eight-byte unit now takes the child's order index or an all-ones sentinel. Require n < 2²⁰−1. The original two source scans become merges of the two sorted streams. No full-size record for a unit ever exists in the constructor. The DFS recovers the symbol from the incoming order cell. Every unit has one. The non-unit roots retain source order.

| Logical payload, bytes | Colon | Comma |
|---|---:|---:|
| Original maximum, block 145 | 7,175,815 | 7,182,115 |
| If only actual contained unit leaves shrink, maximum | 6,552,915 | 6,558,295 |
| All contained units, block 145 | 3,875,155 | 3,880,595 |
| All contained units, new maximum, block 90 | **3,939,919** | **3,939,178** |

At the old colon peak the 165,033 contained units account for 73.60% of the payload at 32 bytes including order. The 31,145 actual leaves account for 13.89%. Shrinking only those to 12 bytes would save 8.68%. Packing all units as implemented saves **45.09%** after recomputing the maximum. This is the original logical measure (forest + order + chart + prefix pool + deepest word). It excludes vector spare capacity, reallocation, call frames, input, later phases and test controls. It is neither RSS nor an L3 fit. The extra merge, unpack and indirect accesses still need pricing.

## Work, depth and traffic

| 233 blocks | Colon | Comma |
|---|---:|---:|
| Ordinary edge reads, either version | 10,152,463 | 7,086,798 |
| Sum of longer reader chains | 5,076,289 | 3,543,452 |
| One end / two ends, reads on longest chain per run | 0.670501 / **0.335254** | 0.468035 / **0.234021** |
| Segments + entry lookups + ordinary edge reads, per run | 1.731313 | 2.302978 |
| Sum of maximum forest heights | 10,568 | 10,699 |
| Sum of maximum routing recursion depths | 17,800 | 17,323 |
| Model fills, 256 KiB, one end → two | 7,573,767 → 7,942,988 | 6,676,128 → 6,926,718 |
| Model fills, 2 MiB, either version | 4,912,103 | 4,840,957 |

The denominator is 15,141,602 runs. A block has m−1 ordinary reads, so the longer chain is ⌈(m−1)/2⌉ = ⌊m/2⌋. This is the edge dependency graph. The C++ test issues two reads per pair and emits phrases sequentially. A real implementation also has lengths, stores, CRC dependencies, branching and unequal word sizes. The work proxy follows the [new convention](../../../../2026-12-08-exchange/2026-12-10-delimiter-claude.md), less one seam read per block. It omits the extra table writes and all internal forest links. Compare [a narrower work count](README.md) that discounts scans and terminal first jumps. Neither is a measured load count. The forest heights and routing depths are structural. A DFS uses shared state for spelling, terminal allocation and output. Exposing those trees in parallel would require additional design. Adding their heights to the reader does not give the span of the implementation.

The two cold LRU simulations run independently from wiring through output. Both use 64-byte lines, with 1,024 sets × 4 ways and 2,048 × 16. Arrays are line aligned at the same set origin. The forward control gets one store per edge. XOR pays a clear per table line, then **two read-modify-write addresses per edge**. The model counts write allocation, with a read-modify-write charged one line access. Both readers touch a four-byte slot per step, an eight-byte descriptor per ordinary word, the pool range and the decoded output range. Prefix and suffix descriptors are held locally. The trace issues both edge reads before the two phrase streams. Range touches scan lines low to high, including for right-hand words. It omits earlier construction traffic, the singleton guard, CRC tables, writeback, stack and all other workers. At 256 KiB the increases are 4.87% and 3.75%. The 2 MiB model has no edge refills after wiring. Equal fills there do not make the extra writes free.

**Decision at the pause.** This answers the lane option and gives a smaller constructor for the existing T123 screen. Treat them as separable changes. Measure the compact merge and forest first, then compare one end and two with the same compiler, spelling and output scope. The first failure could be extra construction instructions or the reverse CRC. No verdict on elapsed time, T116 or the 68.04 ms gap.

## Verification

[lanes.py](lanes.py) substitutes [units.inc](units.inc) during compilation, adds [both.hpp](both.hpp) at the terminal sink, and requires the full original CSV to match, including **old** byte-accounting columns for that comparison. The actual new payload is checked separately. Every selected corpus block goes through both readers, the original dense byte oracle and the CRC checks. The original tiny oracle covers 84,494 marked cases, of which 6,162 hit the quartet guard. The new constructor and sink run on the 78,022 primitive admitted cases. The 233 blocks × two markers reproduce the same [trace](lanes.csv) with compact units as in the initial full-record run.

Run [verify.sh](../verify.sh) as in [the main note](../README.md#reproduction) or, from this directory with the absolute window path in `windows`,

```sh
set -eu
t=$(mktemp -d)
python3 -B lanes.py "$windows" > "$t/lanes.csv"
cmp "$t/lanes.csv" lanes.csv
python3 -B summarise.py "$t/lanes.csv" | cmp - ends.csv
```

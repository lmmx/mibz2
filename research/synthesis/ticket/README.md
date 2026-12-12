# The interval's final address is also its work space

[Question](PLAN.md) · [Closure proof](../closing/README.md) · [Builder](ticket.hpp) · [Applying the diagonal](edits.hpp) · [Checks and physical receipts](stats.txt)

A dense 32-bit route can hold the unfinished answers of the interval construction. It also gives the location of any exceptional emission in the **final program** before we know the complete word for that position. The cost of the graph and the time to the first useful answer make this particular execution a rejection.

## Representation

A first encounter with an open frame reserves consecutive tickets. At the initial ticket of an unfinished range use 15 bits for a word index and 17 for the next fragment in its current list, all ones for end. Other cells in that range have not yet been assigned. A split keeps one word index, adds one and uses the first previously unused cell of the new range for its list link. A completion takes consecutive caller names D,… and fills the whole range with that same word index and addresses D,… . This is also how to report a vector of unrelated consecutive identities without relocating it later. Overwrite the link to the next fragment after saving it. No memory used as finalized route is recycled. The verifier checks the unique grant of every final slot and the identities of all its letters.

The word holds an arena offset and length, 21 and 11 bits. Keep a 16-bit width and a 16-bit capacity while live. Append in a growing arena and double the local capacity on overflow, extending the very last range without copying when possible. The start sizes tested are 8, 16 and 32. This prototype also pays a stable sort of run indices by one byte, a vertex array of two words, a three-word shared port array reserved to twice the number of strips, a stack and bookkeeping. The count of logical spellings at eight is 38,642,706 bytes. Even before editing, the arena actually occupied 80,347,024 and copied 27,001,024 bytes on growth alone.

## The returned ticket gives a coordinate before the word is settled

Suppose the emission at F rank x is to change. This can be any replacement specified independently of traversal. The [RLE1 diagonal](../diagonal/DIAGONAL.md) supplies its own sparse list in order. During the F side of the very same merge that makes the ports, the strip with image containing x receives the index of its edit range. No inverse row lookup is needed.

When that strip receives the ordered intervals of child replies, the rank x locates one of their positions. If its interval starts at F rank b with ticket t, write down **(t+x−b, length before this append)**. Child replies are formed in forward spelling order. Subsequent uses append on the right. Every split preserves the address of each individual member and the entire prefix acquired so far. Therefore this pair is a final output instruction address and a byte offset even though neither the final word nor its grouping is fixed. The consumer order and destination byte offset in the output stream are still unknown.

After closure sort just these pairs. Detach one word for each affected ticket, copying the unchanged pieces and applying all its edits in increasing offset order. Change only its word index. The following address never changes. The decoded length of the block was known already by addition. The consumer now emits each word literally, including zero-length labels, checking for early return and total length.

[Actual block results](edits.csv). 12,029 changes on 12,003 slots, 26 additional changes on already affected slots. 7,829 edits addressed a nonleading member of its interval. 288,580 old bytes become 282,219. Peak arena address 706,939, at most 22,137 records. All 431 blocks, 209,700,196 output bytes, reference data and CRCs agree. [Test](test.cpp). The raw version passes 48,110 synthetic cases. The edited version uses the one-cycle contract, checks 13,543, including rejection of 1,736 unfinished streams, and sets aside 34,567 non-single-cycle cases. The first version with eight length bits rejected 2,570 small cases for space. I widened the field and reserved up to twice the raw length in descriptors, subject to the 15-bit limit, to accommodate detachment on small blocks. Address and undefined-behaviour sanitizer run passed on the edited checks including every pinned block. General inputs still require a fallback on multiple cycles and capacity limits. In particular the marker into the edit ranges permits 255 affected strips and a word permits 2,047 bytes. There is no claim of a total bzip2 implementation.

## When can the reader use its first answer?

[Instrumentation](audit.cpp) · [counts](counts.csv). After the graph is given, count one event each for frame entry, inspecting a port on the search, binding a cut, appending to an interval, splitting, finalizing a slot and closing a frame. No equality of physical service is implied. The actual program records these events at finalization. On the 233 large blocks, median fraction of this work needed for the first **one, four and sixteen** responses is .85374, .97251 and .99181. Even if the reader is allowed as long overall as the whole closure phase, with equal service per visit, an uninterrupted run needs .99903 at the median. For that check take the maximum of release event less the reader's elapsed service at that request, normalized by the producer's total. This is a reason to change who directs the search. [Do it directly](../pull/README.md).

## Physical decision

[Timing harness](timing.cpp) · [all observations](times.csv). GCC 14.2, Skylake, no PIE, one pinned logical CPU on the shared VM. Start with actual supplied L runs and primary. Four rotated orders and one warm-up per block. Thread CPU milliseconds accumulated across all blocks of one copy, median of four totals. Output and expected block CRC checked on every call. The reference-file comparison is outside. The CRC column is a scalar polynomial table check, not the shipping verifier. Full includes the listed phases **except** CRC. Columns are medians independently.

| Construction | Locate edits | Build | Close | Detach | Emit | RLE scan | Full | CRC |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Raw, 8 | — | 242.8 | 985.2 | — | 170.1 | 284.0 | 1,685.7 | 682.4 |
| Final, 8 | 124.7 | 267.2 | 1,165.7 | 1.3 | 186.1 | — | 1,748.9 | 683.4 |
| Final, 16 | 121.0 | 271.6 | 1,149.0 | 1.1 | 176.6 | — | 1,719.7 | 692.2 |
| Final, 32 | 122.1 | 258.3 | 1,117.6 | 1.8 | 182.4 | — | 1,679.1 | 680.6 |

Peak capacity sum for core machine vectors 12,456,364 B, excluding input, edits, timing instrumentation, output and CRC. A subsequent full script replay gave 1,704.7 ms for final 32 before CRC. The relatively small cost of the changed words leaves a much larger discovery and interaction cost. Neither the compressed scanner nor ordered public delivery is included. It would be implausible to recover the needed scale by adjusting arena increments. Change the work itself.

Run `bash research/synthesis/ticket/replay.sh "$scratch" "$data" 2` with absolute paths to scratch and [data](../diagonal/replay.sh), using an available logical CPU.

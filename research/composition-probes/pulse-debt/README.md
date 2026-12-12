# The reader can recover its rate while remaining late

[Question and rule](PROTOCOL.md), frozen at 03f0d1af9. The earlier
[stage 2 table](../../../docs/journal/2026-11-24-algorithm-level/math-targets/data/character-stage2/report.txt)
asks when a 50-place reader rate regains 95% of its earlier rate. The
two paced arms at eight workers reached that mark after 3.2 and 2.2 ms.
The new question asks how late a particular byte still is.

## A physical distinction

Use the 25 November i9-10900K stage 2a pulse runs, 8 workers, window
32, six randomized blocks. A fixed multiply-add chain targeting a 50%
dose was added at A3 (symbol preparation/Huffman) or A7 (Open walk)
over places 600 through 799. These are separate treatments and use
different iteration counts. This is historical instrumentation on an
older paid route, with the ledgers on. No tour was run here.

For each arm start at ScanStart of place 600. Subtract the base elapsed
time to Consumed at q from the paced elapsed time to Consumed at q in
the same round. This is the shift in the end of actual reader use.
Also split the difference at Issued of q. Report paired medians in ms.
Columns have separate medians. See [all observations](paired.tsv).

| Last place | A3 consumed | A7 consumed | A7 issued | A7 after issue |
|---:|---:|---:|---:|---:|
| 799 | 9.00 | 4.79 | 3.94 | 1.00 |
| 849 | 10.06 | 5.77 | 5.51 | 0.40 |
| 999 | 11.75 | 8.69 | 8.67 | 0.04 |
| 1230 | 11.77 | 9.30 | 9.60 | −0.19 |
| 1661 | 13.25 | 8.00 | 7.89 | −0.24 |
| 1723 | 13.30 | 7.55 | 7.44 | −0.31 |

**Both pass the persistence rule**, 6/6 each. At the same endpoint
431 blocks later the delay exceeded half its positive value at 799.
This is nowhere near an entire copy of missed output. One copy
specifies the observation horizon. The post-issue lag mostly vanished
by then, even for emission. The reader inherited a late issue.

The repeated 200 positions contain 93,602,650 raw bytes, 821,890 strict
definitions, 974,822 equal joins and 4,282 parsed counts. The join
checks I's strict writer against III's h0 chain classification on
every block. Compare the passage duration for this group with its
median in the other three copies in the *same process*. The paired
excess after also subtracting the base's repeated-copy contrast is
7.56 ms (A3), 4.38 ms (A7). These shorter comparisons reduce exposure
to between-process drift. They cannot establish that later growth of
the gap was caused by the pulse.

[Exploratory accounting](channels.tsv) separates the scanner interval
from ScanStart to Issued and the gaps between those intervals. The
two parts sum exactly in each run. At 799 the A7 treatment added a
median 1.54 ms inside and 2.08 ms between. In each of six pairs the
exclusive slot-wait ledger increased (0.53–3.21 ms, median 2.11 ms).
The first slot wait precedes the chosen origin and is excluded. Slot
wait includes lock acquisition and the ready cap. It cannot distinguish
those from window exhaustion. The summed A7 spans increased 39.21 ms.
The scanner itself ran on different logical CPUs across treatments.
Scheduling, shared-resource interference and drift remain live
alternatives. No PMU or DRAM inference here. These interventions add
work. Removing work need not have the opposite effect. In particular
these measurements do not diagnose the exact 12 December STOP.

## A queue that can erase its definitions

[The synthesis reply](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1455-independent-calls.md)
correctly separates the symbol buffer from admission credit. It suggests
queuing whole compiled blocks. [Frozen storage test](COMPILED.md) at
61d2e169f and follow-up at 8557a6994. In this test the queue contains
a complete program with no run records. The compiler pays for following
all equal links and ordering the unit path. The evaluator needs no
width or displacement to spell the resulting strict heads. It keeps
the output as its donor. This differs from a private tile pool.

[Executable](compiled.cpp). Three bytes of raw length, two of head
count and four of CRC. Three bytes per code offset. Each body has
one or more literals, possibly calls, and a terminator. Bytes 0–175
are direct, 176 escapes a literal, 177 ends a definition. The remaining
78 prefixes take one more byte to name a head. On this pin the largest
block has 18,293 heads, within 19,968. Construction is in descending
width order. Calls go to earlier heads, the root comes last. Each
first visit writes backwards, later calls copy a completed span.

The obvious eight-byte memo per head costs **15,762,176 bytes** over
one copy. That would consume the entire saving. Instead move the first
two body bytes next to their three-byte offset. Even a single literal
and terminator supplies both. Read them there before the remaining body.
Once that definition closes, overwrite those five bytes with one tag,
20 bits of output start and 19 of length. Before closure the high tag
is clear, leaving 23 bits for the offset. The root is never reused.
Every other head has at least two disjoint occurrences on this full
lap. Thus its length is at most 450,000. No ancestor can be called
during its own construction because child indices strictly decrease.
No table of mutable head state remains outside the program. Mutating
the queue item requires exclusive ownership. It cannot be shared
unchanged between repeated decodes.

Both layouts produced identical sizes and copy counts on every block,
and all 209,706,557 raw bytes agreed with dense traversal. After RLE1
and CRC all 209,700,196 bytes agreed with Python bz2. All 7,383,741
calls and 5,413,900 copies reconciled. [Block sizes](program.csv).
No arbitrary compressed inputs, short periods or corrupted programs
are supported. This is checked research code for the pinned fixture.

## Pricing the handoff

The compiled queue test **passes**. The message is 37,800,570 bytes
per copy. Actual symbol payload totals 49,958,598 B. The frozen
50,086,174 B reference includes 296 B per block of store overhead
(see src/scan_oracle.rs). An initial consistency check assumed both
totals were identical. The paired comparisons use the smaller actual
payload, with the original threshold retained.

On each physical ledger replace the size occupying [Issued, Got)
by that block's message length. Hold both timestamps fixed. The
compiled peak was smaller in all 18 runs. Median queue peaks in bytes
are below. The [sweep](queue.tsv) also verifies byte-ns by integrating
each item separately and extends each lifetime through Ready as a
sensitivity. This latter interval is hypothetical for both formats.

| Pulse | Symbols | Compiled |
|---|---:|---:|
| base | 1,444,745 | 1,042,874 |
| A3 | 1,440,113 | 1,031,414 |
| A7 | 1,691,082 | 1,244,601 |

The peak is a projection on real timings. Allocator slack, stack,
output and compiler are outside the queued item. No claim about
residency, RSS, bandwidth or speed. The compiler uses large tables
and a separate traversal. **Do not put it on the serial scanner on
the strength of this result.** A block becoming smaller cannot return
a credit in the present count-limited window. The useful next test
is whether higher-width heads can close while the unit path is still
unknown and leave only a small, ordered final computation. A change
in where the work runs has to be priced through the last issue.

## Reproduction and limits

Run `bash research/composition-probes/pulse-debt/replay.sh` at the
repository root with g++, AVX2, BMI2, POPCNT, Python 3.11+ and
origin/evidence. The script uses the exact stage 2a pin and the
external research revisions named by phase.py, storage.py and build.sh.
Fetch any missing revisions by full SHA. The original archive predates
the current receipt layout. Its SHA-256 and sidecar match. The original
run phase passed and the aggregate report phase crashed. The script
runs the original pulse subroutine alone and requires the published
table to match. All 18 eight-worker runs passed identity, byte count,
layout, major fault and endpoint checks. No repair to the original
report, no use of the void oracle comparison, no ten-worker inference.

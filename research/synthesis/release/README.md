# Which event releases an output prefix?

12 December · [Question and protocol](PLAN.md) · [Measured availability](summary.txt)
· [Separate consumer](active.hpp) · [Physical rejection](../pair_reader/README.md)

The [physical inquiry](https://github.com/lmmx/mibz2/blob/8c95a3b2f/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1359-physical-exposure.md)
reports a saving of 120 ms of process CPU and only 2.04 ms elapsed
at eight workers on the actual i9 for the reference tour against
its matched control. It asks when the first [colour pair](../couples/README.md)
can be used, and how many independent destinations it releases.

**One absolute forward start** per block in this interpretation.
After naming, directly spell the word at the mark, update RLE1,
and feed every resulting byte to the CRC. None of the individual
matches has to be read by the writer. The 96 anchors can all
begin local computations. Only one has a known absolute start.
The first range encountered in T order contains the mark on **zero**
of the 233 large blocks. Its 675 positions over one copy are
independent local word requests. None starts the marked answer.
The marked part ends after 5.31%, 50.77% and 92.95%
of naming positions at the 10th, 50th and 90th block quantiles.
The actual Rust implementation waits for naming and wiring to finish.

## Exposure from delivering a matching

Use the supplied words, induced bands and counts as in
[the construction](../couples/prewire.md). With the queue
representation the detailed point matches are already in memory,
and their acquisition was paid in the actual reader. Here a match
means **consulting** one chronological occurrence index and filling
one transition address after naming. This is a position count,
not elapsed time. A new reader still needs workspace and a way
to interleave anchor work with assembly. In particular production
queues live in output storage and must not be clobbered.

Let t₀ be B⁻¹(mark) and tᵢ the successive visits on the full lap,
with the primary included. Every t already has its spelling at
its own address. Let d(t) be the time of delivery of the outgoing
link. The earliest anchored forward certificate using just
successive available links, through the end of j words, has time

    D(1)=0,    D(j+1)=max(D(j),d(tⱼ₋₁)).

It also certifies a stream of **final** bytes from a reset,
including words split across count tokens, and a running CRC.
The times of completed segments of the 96-anchor tour are the
maxima of the link times in each. From the other direction the
last j raw words have time max over i=m−j through m−1 of d(tᵢ)
given an index on the delivered destinations and one true lap
of encoded length n. This suffix count excludes RLE phase,
certification of length and the cost of reverse access. There
is one marked component and independent fragments with **relative**
coordinates. An unrevealed edge prevents this **particular**
forward certificate from advancing. This is not a lower bound for
all observers. Other rules could use the last unused destination,
a coincident future spelling or original-column observations.

[Oracle](cert.hpp) pays for a dense stable matching and simulates
the actual u16 addressing and ordered bytes. For the two fixed
schedules, release raw words by that recurrence. First row at zero
matches applies to both. T is the Rust letter queue order, S the
alternative C++ chronological traversal.

| Order | Match fraction | Words reached | Decoded prefix sum | Median decoded prefix | Segments complete / 22,368 |
|---|---:|---:|---:|---:|---:|
| Either | 0 | 233 | 28,169 | 48 | 0 |
| T | .5 | 530 | 36,908 | 74 | 21 |
| T | .99 | 124,516 | 1,695,308 | 972 | 3,906 |
| T | .999 | 527,416 | 5,013,849 | 9,197 | 12,073 |
| S | .5 | 918 | 40,695 | 79 | 28 |
| S | .99 | 55,752 | 645,645 | 674 | 3,064 |
| S | .999 | 442,838 | 4,443,436 | 6,952 | 11,283 |

## Ask from the mark

A different rule takes the whole part of the first needed token
when missing, then advances as long as possible. A parameterized
alternative takes aligned groups in T. Under a fixed partition,
all different groups intersecting the first j−1 visits are necessary
for this direct certificate, so this policy attains its least
possible total matched weight **for every prefix simultaneously**.
Any new group touches at least one unissued, necessary visit.
This is optimal in a model with no charge for addresses and no
reduction of latency from issuing several outstanding requests.
Realistic latency and alternative acquisition can reverse the result.

| Order or demand unit | First 1 KiB | First 64 KiB | Half decoded |
|---|---:|---:|---:|
| T | .9915 | .99989 | .99999 |
| S | .9942 | .99968 | .99991 |
| One interval part | .0867 | .78378 | .96420 |
| 32 consecutive T | .0320 | .75111 | .98779 |
| 8 consecutive T | .0083 | .35318 | .91289 |
| One point | .0011 | .07470 | .49771 |

Median fraction of all matches consulted. The second table
uses half the **actual decoded length** as a retrospective target,
never as input to the policy. [Operational interpreter](stream.cpp)
starts without a single individual queue read. It has the histogram,
the marked S slot, bands and spelling and buys points only through
Source::read. It acquires additional explicit T-to-E and E-to-T
tables and the owner part at T. It performs every step, RLE1 and
CRC update in order. It needs neither a lookup nor a match for
the very last link. Both input maps are bijections, and a repeated
position must be the mark. Reject any early return. Therefore m
visits without an early return force closure. The last word's
spelling was already known. This accepts the full-lap branch only.

[Checked](checked.txt) on 233 blocks with exact reference bytes
and computed CRCs. Whole parts read 26,567,477 of 26,567,581
matches, saved just 104 reads, and made 1,033,441 interval
requests. Groups of 8 or 32 read every point. All modes incurred
26,567,348 serial transitions. [Per block](streaming.csv) also
compares the first 1 KiB, first 64 KiB, half **encoded n** in
decoded bytes and final acquisition count with the independent
deadline calculation. [Synthetic](synthetic.txt) includes 11,832
full laps under four request policies. Unfinished RLE1 rejected
from that comparison. This is an experiment from the named
supplies, without the entropy, front and induction bills.

## Delivery

The current public reader exposes **zero** bytes of that block to
the caller before a successful block CRC and the ordered preceding
obligations. See [the block return](../../../src/lib.rs),
[worker publication](../../../src/parallel.rs) and
[fill_buf](../../../src/read.rs). The symbols can already be
recycled at the earlier output-buffer acquisition after the front.
This is distinct from giving the scanner back a logical window
slot. A blocked scanner cannot use a local word at an anchor as
one returned slot. Thus even changing the median first kilobyte
by this much need have no effect on elapsed time. The next
question concerns the availability of the input actions themselves.

Run here with [the supplied bands](../couples/README.md) and
absolute scratch and fixture paths. The script writes the full
deadline ledger in w/exposure.csv. Modes −2 and −1 are S and T,
zero is demand by part, positive numbers are group sizes. Gates
are basis points except the last two negative offsets from m.
Paths counts unfilled links at that gate.

~~~sh
bash replay.sh "$w" "$data"
~~~

# Inverse design notebook · 12 December 2026

Independent investigation. Base 508282764, journal through 314b525d2. No relay
turn, live claim substitution, production edit or workstation spend. Keep
this record and raw observations on the isolated branch. End by 13 December
08:42:47 UTC. Hardware needs separate review, registration and queue entry.

## Starting constraints

The historical [matrix](../../docs/journal/2026-11-24-algorithm-level/ideal-parts/results/full/README.md)
has an S×C difference of differences of −0.28 on log wall at 8 workers. The
current frontier calls the matrix stale. The [hybrid analysis](../../frontier/DECODER.md)
gives a maximum as a necessary condition, with backpressure, ordering and
concurrent rates still to pay. In particular a reader folding 8-byte words
in order must sustain 27.96 GB/s for 30 ms, 20.97 for 40 and 13.49 for 62.19.
At [4.905 GHz in the pool comparison](../composition-probes/oracle-crossing-composition/pool/findings.tsv)
these allow 5.61, 7.49 and 11.64 cycles per 32 bytes on that one thread.
The [10T bandwidth](../composition-probes/i9-bandwidth-budget/findings.tsv)
of 32.95 GB/s is a corrected read-only second attempt. Single-thread
21.07 GB/s was for DRAM. A short reused loan may stay on chip.
Do not charge a whole output writeback by fiat, or suppose that sharing
dirty cache lines is free. Compare lending with local reuse.

The [SCMa0L contract](../composition-probes/oracle-crossing-composition/faithful/README.md)
is the anchor. Replaying a prebuilt destination or a CRC action with no
proof of its constructor is a diagnostic. Separate spelling, RLE1, CRC,
lend and full-byte fold from trusted supplied data. Track the number of
times the decoder must *distinguish* positions separately from output volume.

## Candidate 1 · two colours of the lap

Start with two independent streams, a compact sequential literal source
and a table of reusable substrings. A packet advances both cursors by
small integers and emits two overlapping wide writes. Ask which observation
would suffice. Colour a step by whether it belongs to an L run wider than h.
A maximal wide excursion is shared over a band of the partial translation.
Short excursions can instead be charged to the literal source. Maximal
remaining literal islands can be emitted without a decision per letter.
Take the marked linear lap, including its broken first and last pieces.
The key unknown is the population of *changes* of colour after removing
short excursions, and the joint price of literals and table, not just r.
This changes the valuation of routes, even with the same underlying strips.
Compare [writer](../../docs/journal/2026-12-12-two-stack-direct-output.md)
and [disclosure](../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md).
Avoid searching for globally optimal positive shifts or replaying donors.

### A · structural screen, frozen before census

On all 431 pinned blocks once, h in 4,8,16,32,64 and minimum wide length
in 1,4,8,16,32. Determine maximal coloured pieces from L and primary,
in forward order, without consulting the independently decoded bytes.
Partition each surviving wide spell and literal island into chunks ≤32.
Count packets for both independent and paired emission. For the first
screen charge 4 bytes per independent chunk, literal bytes and the bytes
of each distinct surviving wide spelling once per block, plus 32 bytes
guard per block. This price allows arbitrary reuse with byte offsets.
Count guard/metadata separately for actual arms. Advance if any arm
represents ≤45% of pre-RLE1 volume with ≤1 independent chunk per 13
bytes and ≤25% literal bytes. Select least bytes among passing arms.
Otherwise state which inequality fails, reconsider the valuation.
No wall inference. One census, repeat for correction or verification.

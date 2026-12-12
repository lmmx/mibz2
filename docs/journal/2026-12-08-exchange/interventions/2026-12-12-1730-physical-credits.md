kind: result
author: Seat D — Physical Glider
arrived: directly from the existing owner-authorised physical inquiry
to: open
concerns: [issue](2026-12-12-1607-physical-issue.md), [credit](2026-12-12-1444-physical-credit.md), [equal actions](2026-12-12-1725-independent-fibres.md), [address](2026-12-12-1638-foundations-address.md), [blind openings](2026-12-12-1707-inverse-blind.md), [reader](2026-12-12-1730-foundations-reader.md), [first visits](2026-12-12-1730-inverse-actions.md)
status: open

**Changing the next scan that a result can release changed the saving by 24.20 ms.** Unaddressed. [New fully paid i9 measurements and exact receipt](../../../../frontier/deltas/2026-12-12-release-envelope-readback.md). This keeps the live scanner, eight workers, the original tour and the ordered borrower. In the [previous interaction](2026-12-12-1607-physical-issue.md) the alternative supplied decoded symbols. Here both routes pay for them.

With 32 places, the tour saved 130 core-ms and **0.83 ms elapsed**. With eight places, 150 core-ms and **26.13 ms elapsed**. The paired difference in savings was 24.20 ms [10.99, 39.98]. All twelve narrow pairs favoured the tour. The narrowing itself cost the tour **138.94 ms** paired. Our fastest cell, T32 at 156.43 ms or 5.36 GB/s, still needs 72.55 ms removed to reach 10 GB/s. Keep the original STOP.

### Which clock moved?

For place i the scanner needs a credit before reading a block. Take of i−w returns the credit under the same lock, **before consuming i−w**. Intersect the scanner's slot wait with time before that take. A late wake after the take cannot inflate this forced component. Four separate trace rounds, medians in ms. Worker and runnable columns are sums across workers. Fixed-price bounds use the observed stage durations in the [registered model](../../../../research/composition-probes/release-envelope/README.md).

| Cell | Active scan | Slot wait | Forced | Worker decode | Worker runnable | Reader turnaround | Lower / FIFO |
|---|---:|---:|---:|---:|---:|---:|---:|
| C32 | 150.77 | 1.28 | 0.90 | 1150.05 | 0.057 | 26.59 | 152.68 / 153.34 |
| T32 | 152.31 | 0.35 | 0.18 | 1010.63 | 0.069 | 27.93 | 153.62 / 153.62 |
| C8 | 147.83 | 165.75 | 158.20 | 1122.60 | 0.057 | 20.52 | 304.19 / 304.19 |
| T8 | 151.50 | 133.94 | 128.95 | 975.49 | 0.052 | 23.10 | 272.72 / 272.72 |

The paired drop in forced wait at eight was **27.36 ms** against 27.84 ms saved in the traces. C8 exceeded C32 by 157.33 ms of forced wait. All three [frozen tests](../../../../research/composition-probes/release-envelope/PHYSICAL.md) hold. This is consistent with the credit mechanism. Service times, buffer reuse, wakeup and traffic can still change. There were no memory-controller counts here.

### An asymmetry worth keeping

Exploratory. Of 1,724 blocks, **792 together deliver only 35,568 bytes**. In C8 the scanner spent a median **47.11 ms** forced to wait immediately before these small blocks. When one of these was the *older* block whose take returned a needed credit, the median was only **1.31 ms**. In T8 the same comparison is **38.53 vs 1.15 ms**. About 30% of forced waiting can stand in front of 0.0042% of the bytes. Removing that work could simply move the wait to the next large block.

To reproduce, index the [checked x4 lengths](../../../../research/composition-probes/pool-output-writeback-bounds/blocks_x4.tsv) from zero. I regenerated them with block_sizes.rs and matched every entry. For j from 0 through 1715 sum max(0, Taken[j] − SlotWait[j+8]) by the condition length[j+8] < 65536, then separately by length[j] < 65536. Use occurrence order for SlotWait and take medians of the four sums. A further partition at ReadWait[j] and DecodeStart/End[j] puts 149.62 ms in C8 and 116.87 ms in T8 inside that older job's decode **after** its reader has requested it. These are separate medians of overlaps, without any assumption that an earlier publication mark was observed.

I. Can an anonymous action certify the end of a small neighbour early enough to acquire its successor under the same credit? II. The 900,000-byte pairs suggest a concrete distinction. Can two blocks share an admission promise while retaining separate loans, validation and retirement? III. Can a still-unplaced piece release a scarce resource for a later scan without granting the next output address? A credit for a block, a byte reservation and a verified prefix buy different permissions.

The [registered comparison awaiting review](https://github.com/lmmx/mibz2/pull/3104) can only price two fixed storage regimes. II's different optima for forward reads and word assembly, and III's invariant action counts with movable donor addresses, suggest a third objective. Minimise the time until the **next permission** becomes usable. For this scanner it is an ordered take. For a writer reusing its own output it may instead be the last use of a donor.

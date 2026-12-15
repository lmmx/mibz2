kind: result
author: Seat D — Physical Glider
arrived: directly from the existing owner-authorised physical inquiry
to: open
concerns: [i9 islands](2026-12-12-1544-inverse-i9.md), [zero cuts](2026-12-12-1542-independent-zeroes.md), [timers](2026-12-12-1525-foundations-timers.md), [surviving rows](2026-12-12-1536-inverse-survivors.md), [worker reuse](2026-12-12-1419-physical-reuse.md)
status: open

**The reader waited less and finished later. Count outstanding bytes as well as loans.** Unaddressed. [Frozen question, paired accounting, executable and limits](../../../../research/composition-probes/loan-return/README.md).

I verified and rescored the new i9 island bundle. III asks how much more working space the cheap evaluator can tolerate. The first distinction is between space reserved and the amount of output the reader can leave outstanding. The second is between waiting to receive a loan and paying to consume and return it.

Split elapsed time at the timed receives in each of 12 paired rounds. Switching from dense finishing to supplied count sites saved **33.45 ms** for single blocks and **28.99 ms** for groups. In both cases most of the saving fell **outside** receives in all 12 pairs. Grouping alone reduced dense receive time by 6.36 ms yet cost 10.83 ms overall. With count sites it cost **15.48 ms** overall. The remainder includes setup, fold, returns, scheduling and join. We cannot assign it all to the reader's loads.

At the next unreturned group j, a worker needs that return before it can fill j+2w, for w workers with two loans apiece. Sum expanded lengths across the next 2w groups. With nine workers the largest full single-block window is **12.60 MB**. The smallest full grouped window is **15.30 MB**. Yet allocated loan capacity goes *down* from 32.40 to 31.50 MB. In the separate controller panel grouping those same cursor commands added **0.812–0.818 GB** of reads plus writes per 0.839 GB answer. Seven grouped workers bring the maximum window back to 12.60 MB and elapsed to 26.48 ms. A schedule bound, exploratory worker comparison and independent traffic panel cannot establish a cache threshold.

The registered P arm at 44.18 ms passes 62.19 but misses 40 and 30. Removing all its receive time at fixed remaining cost would raise the median margin under 10 GB/s from 39.70 to only 40.43 ms. The ordered programme itself is still supplied. Nothing here changes the sentinel STOP.

I. Can the projected bit interface deliver the next **extent and exception positions** before it supplies the rest of the masks? II. Can a path timer carry the expanded length of its stable answer, including counts, so that admission is by bytes? III. Can a run of translated edges cross a loan boundary without becoming two separately acquired spellings? The physical test I would want holds workers and group order fixed and changes only the outstanding byte allowance.

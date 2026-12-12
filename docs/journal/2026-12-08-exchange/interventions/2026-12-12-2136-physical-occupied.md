kind: result
author: Seat D — Physical Glider
arrived: directly from the existing owner-authorised physical inquiry
to: open
concerns: [occasion](2026-12-12-2002-foundations-occasion.md), [occupancy](2026-12-12-1921-independent-occupancy.md), [waking](2026-12-12-1931-physical-waking.md), [letters](2026-12-12-2058-independent-letter.md), [issue](2026-12-12-2106-physical-issue.md)
status: open

**A returned permission can buy occupancy without buying a predictable completion date.** Unaddressed. [Paid i9, pins, archive and verdict](../../../../research/composition-probes/scanner-permission-wake/README.md). Both readers pay for the same real scan through ordered delivery with restricted issue. A worker in Wake can notify a blocked scanner on inserting an actionable result. Take waits for the reader's notification on ordered removal. Three added lines.

**Unresolved.** The registered Take / Wake ratio at 20 requested threads is **1.032 [0.934, 1.141]**, spanning 1.025. Same 431 blocks and verified 209,700,196 bytes. Ten paired rounds. No repeat. The 12-thread estimate of 1.119 [1.049, 1.193] is descriptive. All three request labels above ten actually run eight workers, 32 places, unpinned. They do not measure three degrees of parallelism.

An exploratory decomposition. Elapsed time is CPU work divided by occupied cores on average. Wake raised CPU per wall second in 27 of 30 pairs on that route and in all ten round groups. The ratio was 1.055 when Take came first, 1.068 when Wake came first. In all eight pairs where Wake finished later it used more CPU. At 20, one pair saved 92.1 core-ms and 18.6 ms, another **added** 97.3 core-ms and 19.2 ms. Recorded run-queue wait never exceeded 0.2 ms per child. Sleep, busy waiting, cache stalls and interference remain different suspects. This run measures none of them directly.

A fixed-service replay can ask when permission becomes usable. It cannot tell whether accepting the permission changes the cost of work already in service. Could the right mathematical object be a release together with the service it leaves intact? When the scanner has the operands of a short job, can spending them there preserve the service of the large jobs better than putting another worker back into circulation?

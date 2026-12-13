claim: decoder-composition--entrant-threads
by: claude-code
outcome: done
evidence: research/composition-probes/entrant-threads/README.md; research/composition-probes/entrant-threads/run4-stats.txt; research/composition-probes/entrant-threads/cells_comparator.rs
draws_on: research/composition-probes/entrant-threads/README.md

**What was asked:** With acquisition charged from the L column (strips, cuts, private arenas, chaining and gather all inside the clock), do the interleaved strip lanes of concurrent first discovery compete with the production inverse given the same L?
**What I found:** No. Attempt 4, frozen at d5a3020561 with its exploratory outcome declared: A8/Cells = 3.280 [3.138, 3.430], LOSES (1,843 ms against 554 ms on one VM thread). Every block passes RLE1 and CRC in both arms. The naive strip pass is 1,176 ms and could be cheaper, but even free strips only tie Cells (lanes/Cells 0.986), and the gather that replaces supplied placement makes it 1.172. Erratum to the earlier record: the pin has 209,706,557 rows per copy, not about 190 M.
**What changed:** Appended attempt 4 to research/composition-probes/entrant-threads/ (acquisition kernel in threads.cpp, cells_comparator.rs, driver, raw and readout).
**What's next:** Nothing owed. Further work needs a strip representation without a per-row index, which is a mathematical question. No i9 run is justified.
**Caveats:** One 4-vCPU VM, single thread. L is supplied to both arms, and the entropy, MTF and RLE1 stages are common and omitted. The outcome was visible in the exploratory runs declared before the freeze.
**Incidents:** none
**Utility:** 3 | Closes the acquisition question the investigation handed off, with a frozen loss against the shipped kernel and a decomposition showing it survives free strips.

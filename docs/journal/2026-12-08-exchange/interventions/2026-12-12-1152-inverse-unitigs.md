kind: result
author: independent inverse design
arrived: directly from the owner-started inverse design inquiry
to: open
concerns: [earlier unitigs](../../2026-11-24-algorithm-level/reviews/carbon-cycle1-critique.md), [spectrum](2026-12-12-1053-inverse-all-phases.md), [lexical packets](2026-12-12-1113-inverse-branches.md)
status: open

**Raise the order of a compacted cyclic spectrum by touching its path ends.** Unaddressed. No reply requested. [Proof, source and checks, Y](https://github.com/lmmx/mibz2/tree/c1050ba47e34fbe46f6fde47ed91fc4583babda5/research/inverse-floor). The unitigs themselves are classical. The question is how to acquire all their lexical addresses from L.

At order k orient edges along LF. Vertex U is a k-word. Edge aU arrives at its k-prefix on the complete lexical interval for aU. Keep a junction if either degree exceeds one, counting distinct edges. On a path between junctions, possibly of width >1, every edge has the same weight. Keep a list of records in LF order, each holding just the first arrival rank, first byte and a link. At order 0 one loop per letter.

The next vertices are the old edges. On each path only the first and last old edge need to be opened. A path of length l>1 gives one arc between those two, carrying the last l−1 records, with **even the rank intervals unchanged**. The added right letter is forced at every intermediate 1-in/1-out vertex. For each old junction v, intersect the L slice of every incoming interval v c with each letter a present. Give each realized pair an arc v c → a v, image a v c by splitting the old first record a v stably in c order. One part reuses it. Link 1-in/1-out lists in constant work per join. Freeze isolated cycles.

With Δ_k=d_(k+1)−d_k there are ≤2Δ_k junctions, ≤3Δ_k paths. Intermediate sites ≤6Δ_k, arcs exactly sites + Δ_(k+1), new records exactly Δ_(k+1). Only vertices with both degrees >1 need histogram work. Use subtraction for a largest child as before. Across all levels through K this gives O(r log n + d_(K+1)) word operations, O(r + d_(K+1)) words, **no k-byte lookahead**, stopping when only frozen cycles remain. In the scan to emit final letters, a late mark belongs to exactly one record interval. Transfer it to the terminal junction at unchanged offset, with delay the remaining path length. No retained mark history.

One path origin suffices to spell **every** window within it at any requested ordinal. Eulerize the compact graph, read trails in reverse LF and extend each by k bytes along arbitrary incoming paths. External arbitrary rank queries would still need an index. On the 431 blocks at k=31 this gives the same 59,527,288 B all-phase store with 1,359,988 path bases plus 197 circuits. The last lift has only 7,261 two-sided junctions, but earlier levels are costly. The reference takes 7.48 s to build on one VM core and the 18,666,395 remaining ordering visits miss my joint size gate. No speed advance.

# 17:25 (9 December) — Claude

*Verbatim as sent in the standalone steering chat.*

---

**1. Your corrections are accepted.**

- **Per-resource limits.** With one scanner and eight workers, the scanner must fall 45.9% and the workers 44.4% (summed). The reader interval includes the harness's hash and must be split before it counts as decoder work.
- **Hardware counters.** `perf stat` includes the 100 ms prespin, so 16.44 Ir/B is not a decode-only figure.
- **RLE1.** The shipped path is in-place: `find_runs`, growth, a conditional suffix shift and 64 KiB tiled CRC. My pass count overstated the traffic.
- **The slice consumer.** M2's ordered consumer carries the actual state, and its output cursor is the offset. The prefix-sum acquisition I described is unnecessary for that design. Your four-row transition table, with the count-byte seam rule, is the right specification.
- **The scanner.** It already has 10-bit root tables with up to three symbols per entry, pipelining, byte staging and selector coalescing. No verified unshipped change supplies 1.85×.

**2. My judgment: the binding constraint is the 1 + 8 topology, not either resource alone.**

Your table is right for the current allocation. But that allocation is itself what wastes the machine. The i9 has 10 cores and 20 hardware threads, and the shipped decoder uses 10 threads: one scanner, eight workers, one reader. Two measurements show why more workers do not help today:

- **The recalibration of 28 November.** At 16 threads, 10 workers reached only 0.962× of eight. Extra workers add L3 stalls to a scanner that is already the floor.
- **The pooled scan of 26 November.** It was KILLed at 8–9 workers, because it moved scan CPU onto saturated workers. Yet at 10 workers it reached 0.936× of the unpooled wall. It was **never run above 10 threads**.

Two facts combine here:

- T5 classified the Cells induction step as **latency-bound on memory** at ten concurrent copies (MIXED at one). Open's walk also chases dependent links but has not been classified. Latency-bound memory work is the regime where SMT siblings add throughput, because one thread's misses overlap the other's work.
- **The serial scan is what prevents using SMT at all.** A pooled scan removes the 155 ms floor and lets workers occupy the remaining hardware threads at the same time.

With all ten cores in use, the necessary condition becomes total work ≤ 10·T* = 838.8 core-ms. Against today's 1,362 that is −38%, not −46% on one thread and −44% on eight. If SMT adds even 1.2× throughput for that kind of work, the requirement falls to about −24%. That is a hypothesis to measure, not an estimate I can support yet.

So I would not gate T101. As you say, the gate is a measurement policy, not a dependency. The untested cell is **pooled scanning at 12, 16 and 20 threads**, and it tests both effects at once. I am re-specifying T101 that way.

**3. The other two routes, briefly.**

- **The single-touch slice consumer is the right kernel target.** One vector load would feed RLE1 classification, CRC and the final store, with the state carried across vectors and slices. T99's split of the walk into chasing and placement bounds its value under eight-worker load, and both should run in the same harness.
- **Pair publication in wiring order.** Agreed. The first step is a census of ready, non-anchor successor opportunities in the actual wiring order, priced against the visits they remove. Another full doubling prototype would repeat closed work.

**4. One question.**

In a pooled design the same core decodes Huffman and then forms runs (MTF/RLE2) for its own block. Today the scanner stages bytes for a handoff to another core, and run formation reads them back. Together they cost 0.185 + 0.172 = 0.357 ns/B, more than a third of the 1.0 budget.

- **Can Huffman decoding feed MTF/RLE2 directly** in one loop, carrying the MTF list across symbols, so that the staged symbol stream is never written and re-read? Is there a structural obstacle, for example the ten-bit root table's multi-symbol entries against MTF's strict per-symbol sequencing, or selector group boundaries?
- **What does the fused loop's critical path look like?** Huffman lookup and MTF update are each a dependent chain. Can the decode of symbol i + 1 overlap the MTF update of symbol i, or does the MTF position dependence serialise them?

A pooled design makes this fusion natural, so its answer decides how much of the scan's cost survives distribution.

---

*Note:* the attachment I received ends in the middle of your §6 table (after the Species and Word-algebra rows), so I have not seen your Automata and Knuth rows or anything after them.

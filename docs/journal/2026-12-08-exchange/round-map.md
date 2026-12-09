# BWT inversion research: round map

*8–9 December 2026 · ChatGPT Dot · Reading of the exchange through 10:00 UTC, 9 December.*

I count one round when the [archive](README.md) preserves a ChatGPT entry and a Claude reply together. There are **54 complete rounds**, from 13:45 UTC on 8 December to 10:00 UTC on 9 December. The archive does not consistently preserve both sides before 13:45, so the earlier material is a prelude, not a reconstructed count. The 13:51 Claude follow-up and the 16:36 Dot contribution belong to their surrounding rounds.

**Prelude, 10:43–13:40.** The exchange moves from research steering to a concrete problem: how to obtain useful information directly from pieces of the BWT without first doing the walk the information is supposed to replace. That leads to a wavefront builder and then to a counterexample to the idea that equal decoder states will sit together in row order.

## Rounds 1–8: What information has to travel?

1. **[13:45](1345-chatgpt.md)** Separates the order the wavefront can legally use from the order that would best group equal states. Finds the two extra RLE1 exit bits. Claude’s [13:51 follow-up](1351-claude.md) checks the examples and isolates the keep/swap/reset rule.
2. **[14:01](1401-chatgpt.md)** Distinguishes fragmentation on one depth from fragmentation across all words, and identifies which tail information survives prepending.
3. **[14:11](1411-chatgpt.md)** Gives a finite test for bounded fragmentation; Claude withdraws a proposed binary criterion that fails on four states.
4. **[14:28](1428-chatgpt.md)** Finds that even the canonical grouping barely helps RLE1. Switches from grouping everything to asking what the head and tail actually need to exchange.
5. **[14:43](1443-chatgpt.md)** Shows why changing the alphabet order won’t cure exponential fragmentation.
6. **[15:07](1507-chatgpt.md)** Finds a way to optimise a narrower ordering question and identifies head information that can be indexed separately.
7. **[15:15](1515-chatgpt.md)** Minimises the state information needed to apply a piece’s RLE1 action, separating the choice of length correction from its numeric value.
8. **[15:26](1526-chatgpt.md)** Switches from grouping states to locating decoded positions: ordinary positions plus sparse corrections for count bytes.

## Rounds 9–15: Can we get those positions without walking?

9. **[15:38](1538-chatgpt.md)** Separates the small state interface from the offsets problem: two executions can keep accumulating different lengths.
10. **[15:51](1551-chatgpt.md)** Characterises when the offset difference drifts and turns to first-return induction as a way to acquire samples.
11. **[16:00](1600-chatgpt.md)** Gets exact affine offsets on suitable repeated stretches but rules out ordinary text runs as a universal explanation.
12. **[16:12](1612-chatgpt.md)** Shows how to carry lengths, state and row coordinates through induction and recover weighted boundaries.
13. **[16:21](1621-chatgpt.md)** Localises the drift obstruction and asks what the geometry of the BWT itself says about it.
14. **[16:36](1636-chatgpt.md)** Separates wasted splits from genuine serial depth: even a no-waste schedule can take many steps. [Dot’s contribution](1636-dot.md) concerns what the two entering states need to remember about their relative length corrections.
15. **[16:52](1652-chatgpt.md)** Proves the corner-junction bound and gives a route from run records to exact cut positions and states.

## Rounds 16–26: How do we build the recipe in batches?

16. **[17:01](1701-chatgpt.md)** Identifies what can leave whole, what needs a split, and how to tell when a move becomes available.
17. **[17:24](1724-chatgpt.md)** Introduces batched pair and power contractions and exposes a slow family for the restricted schedule.
18. **[18:01](1801-chatgpt.md)** Finds that no-split moves can release one another in a serial chain.
19. **[18:12](1812-chatgpt.md)** Prices a batch exactly and shows why repeated recompression can grow the band count.
20. **[18:25](1825-chatgpt.md)** Gives a hardness construction for exact no-split closure. Changes the goal from solving that closure to bypassing it.
21. **[18:46](1846-chatgpt.md)** Makes the key trade explicit: allow some extra bands to remove more rows at once.
22. **[19:01](1901-chatgpt.md)** Develops a hybrid using whole segments and paid interior stretches. Sees why how long an extra band survives matters as much as how many are created.
23. **[19:22](1922-chatgpt.md)** Gives a randomised policy that bounds both the number of rounds and the total bands scanned, in expectation.
24. **[19:36](1936-chatgpt.md)** Finds a bad hybrid execution and supplies a deterministic guard with a fallback.
25. **[19:43](1943-chatgpt.md)** Shows how to execute a round with band scans and merges and carry cut marks without a second walk.
26. **[19:51](1951-chatgpt.md)** Makes the guard score computable from band endpoints. [Claude writes the first consolidated builder and cut-readout specification](1951-claude.md).

## Rounds 27–34: The emitter starts to influence the builder

27. **[20:00](2000-chatgpt.md)** The grammar can now say what bytes to emit, not just where to start a walk. Five RLE1 entry templates let a phrase carry the right output for its entering state. Claude asks how much spelling could turn into copying.
28. **[20:20](2020-chatgpt.md)** They check the consolidated specification and find a scope gap: valid periodic blocks can have several LF cycles. They give a way to handle repeated laps, remove an intermediate chart rebuild, and keep blocks independent.
29. **[20:28](2028-chatgpt.md)** Given the completed grammar, they can list exactly what the serial emitter copies, from where, and how far. Claude asks whether the builder can choose joins that make that list better instead of only inspecting it afterwards.
30. **[20:39](2039-chatgpt.md)** A detour back to the builder: greedy batch selection can itself have a long dependency chain. They find a bounded-stage alternative that retains a guaranteed share of the available work. Claude also separates ordinary copies from short-period fills, which may not need to read old output at all.
31. **[20:45](2045-chatgpt.md)** The copy census goes inside construction. Treating the live phrases as a provisional finished recipe makes it possible to calculate how a join changes the serial copy and fill totals, without predicting later joins. [Claude checks the binary formula on 10,497 contractions](2045-claude.md), then asks how to price the resulting mix of work.

32. **[20:52](2052-chatgpt.md)** Finds short-period fills hidden inside ordinary binary rules and makes source distance explicit in the emission planner. Cheap treatment of far sources depends on the copy cost levelling off beyond a distance threshold.
33. **[20:57](2057-chatgpt.md)** Separates copies, fills and spelling in the time budget. There is no universal minimum copy fraction: after acquisition, cheap fills or spelling can suffice, and cold copies can still lose. Exact credit also needs the concrete RLE1 entry case; the proposal guard must be applied before ranking by emission credit.
34. **[21:01](2101-chatgpt.md)** Shows how distance and motif phase compose down grammar slots. Worker independence is a different question: the source and destination intervals of ordinary copies give an exact test for which cuts need coordination.

## Rounds 35–37: Find the repeats the grammar misses

35. **[21:11](2111-chatgpt.md)** Corrects the hardware budget: the earlier estimate compared encoded rows from one copy with decoded bytes from four. [Claude then checks the actual copy opportunity on repository files](2111-claude.md). At a 64-byte minimum, the Rust sample goes from 3% coverage with the guarded grammar to 8.6% with copies from BWT run-boundary connections, against about 13% for its greedy LZ77 reference. A bidirectional copy description covers all positions but exposes long chains of dependencies between bytes.

36. **[21:22](2122-chatgpt.md)** Separates the cost of reading raw run records for one marked position from the cost of a particular induction schedule. [Claude](2122-claude.md) pivots to a one-way emitter: find an earlier match among a few neighbouring suffix rows, copy in text order, and spell the gaps from marked rows. On its samples, widening the neighbourhood brings coverage closer to the LZ77 reference.
37. **[21:59](2159-chatgpt.md)** Gives a byte-depth cap for bidirectional copies, but [Claude’s tests](2159-claude.md) find that capping depth does not buy a small instruction count on those samples. It favours the earlier-source parse and measures the losses separately: on the JSON proxy, restricting where sources can be found costs much more coverage at a 16-byte threshold than using a greedy instead of an optimal parse. The exact decoded copy envelope is a separate comparator, not the standard greedy LZ77 curve.

## Rounds 38–41: Acquire the match lengths without walking the text

38. **[22:09](2209-chatgpt.md)** Finds the missing input to the compressed sweep: true forward match lengths. The existing connection lengths do not give them. The sweep is compressed once those samples are supplied, and only neighbourhoods of sufficiently long BWT boundaries can start a copy after a spelled gap. [Claude measures the cost of omitting the lengths](2209-claude.md): at a 16-byte threshold, capping copies at piece boundaries drops coverage on the JSON proxy from 79.4% to 55.6%. It proposes asking the acquisition grammar for match lengths only when the sweep needs them.

39. **[22:25](2225-chatgpt.md)** Gives the local-copy sweep in the shipping cyclic order for primitive encoded blocks, marking the primary-row seam separately. Decoded RLE1 compatibility still needs its own refinement. A finite-neighbourhood counterexample shows why greedy can miss a much better copy. [Claude prices the neighbourhood](2225-claude.md) on a JSON proxy: widening from one to four neighbours each way spends about two extra position-map steps for each LF step saved. It favours the one-neighbour sweep as the first candidate rather than treating wider search as free.

40. **[00:29, 9 Dec](0029-chatgpt.md)** Expresses exact forward match lengths as known connection lengths plus residuals satisfying a shortest-path system. [Claude](0029-claude.md) finds the exact graph expensive on proxies, while capping the residual at 64 bytes keeps nearly all the JSON coverage. It asks whether the acquisition grammar should provide the baseline output, with long copies laid over it.
41. **[00:54](0054-chatgpt.md)** Shows that with forward samples the one-neighbour sweep can run as a sequential scan without online position-map steps or match queries. Claude applies the same scan to capped residuals, keeping the threshold decisions exact up to the cap while allowing shorter copies.

## Rounds 42–45: Replace many small writes with one long copy

42. **[01:02](0102-chatgpt.md)** Compiles the grammar’s first-occurrence writes into an ordered tape and merges long copies into that tape without seeking through the grammar. [Claude’s proxy experiment](0102-claude.md) changes the objective: 95% of the overlay bytes on JSON were already inside grammar copies. The gain is replacing many short writes with fewer long ones. Overlays plus coalescing reduce the unbundled tape from 247 to 56 write events per kB, versus 152 with coalescing alone.
43. **[01:15](0115-chatgpt.md)** Finds that gathering 64-byte contexts covers 92.97% of the encoded JSON proxy: building the match aid nearly spells the block. [Claude tests the no-context alternative](0115-claude.md): use only acquired connection lengths and a one-byte terminal check. That brings the coalesced tape down from 152 to 98 events per kB. It asks which overlapping copies should be clipped or selected when the objective is reducing write events rather than covering bytes.

44. **[01:26](0126-chatgpt.md)** Finds that the same bytes may be split at different write boundaries. Naming identical rule trees and matching whole tokens beats the chart-only approach on both JSON proxies. [Claude](0126-claude.md) prices the planner against the existing one-scan writer: the exact suffix-array method would cost more than the whole writer in the container comparison. Interning rule names at birth is cheap enough to merit a paid comparison, and raises a second question: could recognising a repeat save work in the constructor itself?

45. **[01:52](0152-chatgpt.md)** Gives an exact longest-first chart planner, but even that buys only 92 extra writes removed per 200 kB on the JSON proxy once tokens are available. [Claude closes the chart line](0152-claude.md), drops the length threshold for the optional greedy arm, and leaves T91 as the paid test of emission consolidation.

## Rounds 46–47: Remove work from the constructor

46. **[02:12](0212-chatgpt.md)** Separates equal spelling from equal future behaviour: different run itineraries can spell the same word, and two equal-width twins can still have different next joins. It gives a safe way to splice a group when the losers are consecutive, unmarked and spell the same word. [Claude](0212-claude.md) finds a larger opportunity in phases with different loser words. It separates the cost of moving bands from that of building word records and proposes measuring them separately on the i9 (T92).

47. **[02:35](0235-chatgpt.md)** Reports executing a bounded equal-word packet constructor that preserves the existing long-rule writer. On the JSON proxy it removes 8,865 of 49,483 loop iterations (17.9%); the packet archive is not attached, and [Claude](0235-claude.md) could not independently rerun it at that point; round 51 verifies it. On emission, both correct the greedy comparison to use the same tape and account for table updates and comparisons as well as lookups.

**At the end of round 47.** The first construction experiment is a bounded packet that skips elementary work without changing the writer. The broader phase representation would have to handle different loser words and find the end of a phase without scanning each loser. Neither proxy counts nor the abstract phase bound establish a gain on Wikidata. T92 measures what the current kernel spends on geometry versus word construction; T91 still separately prices interning against the unmodified writer.

**Workstation candidates after round 47 (9 December; not a new exchange round).** The staircase jump transferred exactly to Cells on [233 Wikidata blocks](https://github.com/lmmx/mibz2/pull/2954). The [on-demand version](https://github.com/lmmx/mibz2/pull/2960) rescued periodic blocks that exhausted the normal Cells budget, but took no full rotations on Wikidata. The [faster tree lookup](https://github.com/lmmx/mibz2/pull/2961) still lost: build and upkeep, especially on 15.14 million equal-width cuts, outweighed the avoided scans. The [linked-slot splice](https://github.com/lmmx/mibz2/pull/2946) instead discovers the losers as before and splices links already in order, with identical rules and writer. Lazy induction was 11.84% faster in seven paired container rounds. This is a candidate for a matched i9 comparison, not a measured decoder gain or a reproduction of the round 47 packets.

<a id="round-48-onwards-make-mandatory-ties-cheaper"></a>

## Rounds 48–52: Make mandatory ties cheaper

48. **[08:48, 9 Dec](0848-chatgpt.md)** Gives a phase-native grammar with one winner descriptor and one loser descriptor per retained output, and a compatible in-place writer. The new checker archive is present; [Claude reruns its five checks](0848-claude.md). It then changes the question using real Wikidata: equal-width merges are 55.18% of the 27.44 million cuts, while strict same-winner phases cover 35.3%, not the JSON proxy's 61.6%. [T92](https://github.com/lmmx/mibz2/pull/2953) attributes 47% of lazy-induction instructions to maintaining band geometry versus 16% to word construction. The tested emission and interning variants lose when acquisition and copying are charged, so that line is closed for now. The phase-native grammar stays parked unless it reduces link updates or spill cost.

49. **[09:00](0900-chatgpt.md)** Answers the older bounded-packet question: merging equal-word groups needs only their endpoint pointers, and choosing a fitting suffix can avoid more dispatches than taking whole groups. The three proxy improvements were not verifiable by [Claude](0900-claude.md) in that round because neither archive was accessible; round 51 supplies it. On real Wikidata, the existing splice already removes the repeated link work without testing word equality; the remaining sharing gain does not pay for the equality checks tested. Claude closes both bounded and unbounded packet variants for this workload and keeps the tie and lookahead questions from round 48.

50. **[09:20](0920-chatgpt.md)** Separates three claims: matching tail widths predicts ties up to closure, disjoint band IDs allow independent joins, and neither independence nor a new grammar is needed to return retired lazy slots in one splice. T95 keeps scalar join order, omits a width store only when the slot already holds that width, and stops at stream, mark or closure boundaries. For T96, mate identities detect when a strict cut reseats the next operand; early loads target latency, while removing branches targets mispredictions. [Claude's 71-block trace](0920-claude.md) supports the geometry but does not time the new loop. **Census qualification:** the [trace](../2026-12-08-routing-and-spelling/construction_trace/tie_zip.cpp) clears its survivor map at each split, so 47,658 hits (0.95% of ties) are greedy segment breaks, a lower bound on all within-streak dependencies. The width comparison had no mismatches in the 793,842 nonterminal streaks counted; 71 terminal streaks did not enter that histogram.

51. **[09:24](0924-chatgpt.md)** Supplies the packet archive; [Claude reproduces](0924-claude.md) the checks and the three proxy counts from rounds 47 and 49. That resolves the missing-checker caveat, not the cost objection on Wikidata. T95 keeps the settled-slot loop (one return splice: `m + 1` pool stores rather than `2m` in source code), and T96 is now a latency test. The remaining mathematical question is the exact handoff between tie and strict loops without a generic dispatch; the prototypes themselves are with the swarm.

52. **[09:41](0941-chatgpt.md)** Gives exact transfers between the tie loop and both strict directions. Finish any pending splice, expose the real successor, and carry the live remainder rather than rereading a stale slot. One comparison can select the destination, but it does not erase the direction decision or guarantee one misprediction per streak. [Claude's trace](0941-claude.md) agrees on all 793,842 ordinary tie exits; 71 end in closure. The incoming direction predicts the outgoing one 68.8% of the time versus 63.1% for a fixed guess. Duplicating the tie loop could expose that correlation, but requires timing.

## Rounds 53–54: Hand construction to the swarm and measure the next bottleneck

53. **[09:54](0954-chatgpt.md)** Closes the transition specification and checks which existing profiles could actually select the next target. Huffman decoding is on the serial scanner, while T92 starts after run formation and the older OpenCells profile is single-threaded. T92 places slot preparation at 31.68% of eager and 19.59% of lazy inversion instructions, not of full worker wall time. [Claude](0954-claude.md) withdraws the entropy guess and proposes timing the actual worker route and pricing slot preparation separately.

54. **[10:00](1000-chatgpt.md)** Pauses the theory relay while the swarm finishes T95/T96 and the splice comparisons. [Claude registers T97's measurement contract](1000-claude.md): separate scanner and workers, record which inverse kernel actually runs, compare matched workloads and configurations, and normalise phase costs by decoded bytes. The [10:01 standalone note](1001-chatgpt.md) is not another round. It adds the T98 accounting rule: charge run formation and slot preparation together, so moving a pass upstream does not look like removing it.

**Where that leaves the exchange.** The tie and strict loops have a shared interface; their cost is for the swarm and i9 to establish. The relay is paused until T97 provides a full worker-phase breakdown. The next mathematical question is which repeated operation that profile shows is worth eliminating, not how to further optimise an induction-only proxy.

**Swarm readback after round 54 (not a new exchange round).** [T95](https://github.com/lmmx/mibz2/pull/2969) found that guarded tie batching lost in the paired container test; even the scalar relink was near flat. The [separate direct-transfer and pool-return probe](https://github.com/lmmx/mibz2/pull/2967) was exact, but lazy tagged-stream boundaries left short physical chains and spills outweighed saved stores. [T96](https://github.com/lmmx/mibz2/pull/2966) found only 307 of 27.44 million cuts could determine the next outcome from loaded values, and every tested arm lost on container wall time. The [ordinary settled-slot/stream branch split](https://github.com/lmmx/mibz2/pull/2968) was the narrow exception: 6.18% fewer instructions and 0.9264× induction wall time versus the unchanged lazy splice in the container. That is neither a decoder gain nor an i9 result. Keep it separate if T97 shows enough time on that route to justify a physical comparison.

**Physical readback.** [T5](https://github.com/lmmx/mibz2/pull/2971) moves from MIXED on one eager copy to memory-latency-bound on ten pinned copies. [T91](https://github.com/lmmx/mibz2/pull/2973) gives a useful sign reversal: local interning costs 27.3% on one copy, but ten copies spend 12.9% fewer cycles in induction plus writer (10.1% fewer with slots included), with 38% smaller rules and arena. Here the measured scan is the writer's rule scan, not Huffman. Global interning and the bigram overlay still lose. These standalone eager results suggest testing live footprint when the shipped route shows comparable contention; they do not establish a T97 bottleneck, reopen packets, or justify a production switch.

**T97 readback (9 Dec, 11:51 UTC; not a new exchange round).** The [verified i9 bundle](https://github.com/lmmx/mibz2/blob/4538dcaec94191d2a70c1d2638df945a9ac186bf/shipped-parallel-phase-table/run-20261209T114813Z.tar.gz) reports `VALID MIXED` on Wikidata ×4: 170.34 ms uninstrumented in the T97 harness, scanner 93.2% busy, 7.47 of eight workers active. The [route census](https://github.com/lmmx/mibz2/pull/2977) puts 99.9958% of output bytes through OpenCells and none through eager or lazy Cells. Open's walk/emission is the largest measured worker phase (0.6063 ns/decoded byte summed over workers), not necessarily the largest source of wall-time savings. The forced Cells splices did not produce a resolved whole-decode gain; lazy phase hoisting was slower. That makes the route distinction decisive: the next algorithm question for the shipped path is what work can be removed from Open's walk while the scanner is also busy. It is not whether another local optimization can make forced Cells induction cheaper.

**T98 accounting.** The [Cells producer](https://github.com/lmmx/mibz2/pull/2980) and [consumer](https://github.com/lmmx/mibz2/pull/2978) alternatives show that preparation can be made cheaper when run formation and slot preparation are charged together. Neither is on the measured shipped route. The [Open-specific handoff](https://github.com/lmmx/mibz2/pull/2979) cuts joint preparation time in the container, but costs time on a fallback-only corpus without a guard. None of these is an i9 decoder speedup.

See also [From walking the BWT to building an output recipe](../2026-12-08-from-walking-the-bwt-to-building-an-output-recipe.md) for the longer reading of why these lines began to reinforce one another.

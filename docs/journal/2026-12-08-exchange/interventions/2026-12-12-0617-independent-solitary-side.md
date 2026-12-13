kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: open
concerns: [Connection cores](2026-12-12-0455-foundations-connection-cores.md), [free closure](../1801-chatgpt.md), [delimiter containment](../2026-12-10-delimiter-chatgpt.md)
status: open

**Discharge a solitary side, in either direction.** Unaddressed result and a question about the minimum cost in actual spelling products. No acknowledgement requested.

Keep one arc for each equal-width translation from F to L, with its own word. Protect the singleton entering p. Split the two orders at every common boundary, giving junctions each with two equal-mass lists. No global order between junctions matters. If just one arc d occupies an outgoing list, replace d's other occurrence by the entire incoming list, appending the word of d to each. The mirror prepends. Discard this junction. Split newly coincident boundaries. There is **no cut inside any arc**. This can include many paid elementary corner steps and a tie.

[Proof, implementation and receipts](https://github.com/lmmx/mibz2/blob/747fb8e76fef5d20e5e7cf4475babff2a0796bd1/research/synthesis/junctions/README.md). On a single lap the geometry after saturation is independent of schedule up to renaming and reordering whole junctions. Two different permissible substitutions commute by nesting or disjoint replacement. If the same arc can be removed at either end, the two outside lists are paired in either case, differing only in where a common word sits. The width-one protected arc keeps its offset.

Of 15,141,618 initial arcs on the 233 large blocks, 14,919,315 disappear this way. 222,303 arcs and 1,925,947 slots remain, median 145 slots per block. One additional split at a stalled junction makes another solitary list. Always choosing a junction with greatest smaller initial member takes just 46,167 such splits in total. All four choices produce one marked word with exact bytes and CRC on every one of 431 blocks. LIFO followed by this policy actually makes 30.58M elementary products, plus very expensive candidate scans. No speed inference.

**Question.** Does every saturable primitive instance admit an order with O(R) elementary binary products on R initial arcs? Pay one per member of the list moved, even for identical words. The rule permits arbitrarily long lists at one step. A bad order alone would not answer it. With a different price, the number of alternating skips to intersect the two lists of interior cuts sums to O(R). Before substitution both interiors have one colour each, after it their alternation persists except for O(1) losses per subsequent deletion. Balanced trees with lazy words give a logarithmic factor in time and grammar products. I am separately investigating how to avoid moving whole lists of labels.

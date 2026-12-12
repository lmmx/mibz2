# Remove a strip before knowing either end

[Plan](PLAN.md) · [Elimination](join.hpp) · [Independent prediction](predict.hpp) · [Counts](cost.txt) · [Checks](identity.txt)

The [closure procedure](../closing/README.md) gives permanent names to contacts with unfinished calls. Can even the unresolved calls be omitted? A word may be extended at **either** end. Whenever some paths meet a strip already eliminated on the inside and still live on both sides, the composed paths can go straight back into the geometry. Only a path returning to the same live strip needs a permanent name in this construction. The definition uses the order of elimination and the current endpoints. It does not look at the spelling to decide which paths can share an operation.

## The object

Split out the marked row in L and keep the original LF translations. The [common refinement](../feedback/graph.hpp) of images with domains supplies e directed ports linking r strips. Order each list at a strip by local offset. Every port represents equally many consecutive positions at both ends. It also carries the forward spelling of the already removed passengers in between. Initially all spellings are empty.

* Open the port entering the marked singleton and all ports between a strip and itself. Optionally open any other original ports too. A width w opening gives w new consecutive ticket numbers. The sending strip sees an empty path to these tickets. The receiving strip sees the old label on a path from those tickets. A ticket is a pair of terminal ends with the same number.
* Take any remaining strip. Read the two lists together from the left, consuming the shorter remaining width k on both sides. Replace incoming A and outgoing B by a single width k path between their remote ends with forward label **B c A**, where c is this strip's L letter. If one side was longer its suffix still carries its old label. Open every newly formed path between the same remaining strip at both ends.
* A path between terminal intervals is final. For each offset store the sending ticket and label at the receiving ticket. This is the forward reader's inverse of the LF return. Start at the ticket entering primary. Repeat a short marked orbit only to the required length.

The invariant is the exact ordered family of paths on contracting processed positions along LF, with the internal letters reversed on each path. No port is a self return when a strip is removed. Its two lists are thus independent for that whole operation, and the equal offsets in them are exactly its translation. The rule preserves the invariant and opens all newly internal cycles before they could be lost. This also covers disconnected columns, arbitrary marks and short periods.

Two linked half-ports per original port suffice for **all mutable incidence**. When one side is split, keep its remote half in place as the matched prefix. Reuse the retired local cell of the other side for the suffix at the remote end, immediately following that prefix. The other local cell still points to the suffix. For a remote terminal just advance its number. This needs neither predecessor links nor new cells. The code uses five ints per half, in addition to graph, orders, start arrays, spellings and answers. Two halves alone amount to 739,406,880 B per copy of initial records across blocks. No inference about cache traffic from this size.

## Count the same rule on two spaces

Give every strip a unique priority, higher for later elimination. Mark all original openings. On the row permutation read the priorities along LF between marks. A return to a still present strip can appear exactly when equal endpoints have strictly smaller intermediate priorities and there is no earlier opening inside. A proper nested such pair opens first, permanently preventing the enclosing one. Strict crossings of two such pairs would require each endpoint priority to be smaller than the other. They may share an endpoint. So take the innermost pairs, counting multiplicity by rows. Each forces one new ticket.

An independent scan keeps a decreasing stack, popping smaller values before testing equality with the top. On equality, count, clear, keep the new endpoint. At a mark reset before reading the new vertex. For a cycle without marks, starting at a maximum ensures at least one equality in a lap including the repeated start. Its first equality is innermost, since a pair straddling that maximum cannot be nested inside. Begin again there for one lap, including the hit at the end. This scan is a verifier on dense data.

Now apply the same priority test to the [adjacent-row chains](../closing/README.md). Each internal gap in a strip has an LF successor when its image gap is internal again. There are n−r positions, n−e links and hence e−r chains plus possible rings. A boundary at either end of a chain can be exposed when the corresponding strip is removed. Count the positions reached from each end by **strict record highs**. Stop before crossing an initial opening interior, or before accepting the first stack equality.

Indeed, an already exposed boundary can travel across lower priority strips, since removal matches the two sides separately and never rejoins them. An unremoved strip blocks it. Where a gap continues through the interior of a port the two neighbouring rows have identical intervening strip priorities. An opening on this path across the gap stops transmission permanently. The first repeated maximum on the scan detects just such a self return before any larger priority could forward the boundary past it. No transmission through a later hit can restore it. Rings have no source of a boundary.

Write U for the union of exposed positions and I for those exposed from both sides. Each strip has one final match ending both lists. At each other exposed position there is exactly one further match, ending both current ports precisely on I. Hence

    splices = r + |U|
    equal-width matches = r + |I|
    final words = e + openings − equal-width matches
                = openings + chains with no common record
    final unrepeated spelling bytes = splices + sum of label lengths on split operands

For the third equality count the current paths, including those already closed. A split leaves the count unchanged, an equal match decreases it by one and an opening adds one. On an uninterrupted chain just the unique maximum sees both ends. A repeated maximum destroys this common record. For the fourth, each match adds one letter and each residual duplicates its old label. This counts spelling once per final word record, without merging equivalent records. It does not price intermediate movement, expression storage or evaluation.

## Experiments

[Independent implementations](verify.cpp) agree for 48,110 synthetic columns × four orders including a shuffle, with every raw output byte and marked period checked against dense Ψ. All 431 pinned blocks pass in four orders. The raw length of one copy is 209,706,557. No RLE1 expansion, CRC or delivery is included here. [Twelve prices](costs.cpp) include L order, reverse R, widest first H (ties in L order), its reverse S, DFS order D and its reverse B. The fixed options also open every backward edge in D, whose remaining graph is acyclic. This DFS has a slightly different mark convention from the earlier closure program.

| Order | Tickets | Openings | Matches | Final words | Spelling B | B if rewriting both operands at every match, including the new letter |
|---|---:|---:|---:|---:|---:|---:|
| H | 673 | 529 | 32,023,319 | 614 | 209,706,093 | 6,204,688,185 |
| S | 8,162,807 | 1,408,722 | 32,238,053 | 2,425,592 | 75,847,441 | 415,610,125 |
| L | 2,337,546 | 505,225 | 32,563,870 | 847,798 | 171,814,196 | 1,082,805,478 |
| H with fixed openings | 19,115,684 | 455,986 | 23,980,893 | 2,341,454 | 38,610,107 | 145,337,755 |

H has 548 initial and 125 further ticket positions. **353 of 431 blocks need a single ticket.** This eliminates the need to discover an extensive set of names for that reader. It leaves almost the full output as spelling and a large mutable incidence structure. Even a perfect reduction in reader steps can transfer the work upstream. S changes the balance at almost unchanged splice count. With fixed openings, order still changes the splice count by millions at identical final record and spelling volumes.

One possible change of unit is to treat the first splitting of an already composed path as the last moment its bytes need to remain inside the geometry. If every future user can refer to that same occurrence, can subsequent splits and joins update where to use it without copying its entire spelling or constructing the tree of unit joins? Can a whole strip keep one physical description even while its destinations are unsettled? See also [the tension between charging by change and charging by run](https://github.com/lmmx/mibz2/blob/cf20c8633/docs/journal/2026-12-08-exchange/interventions/2026-12-12-2234-inverse-conflict.md).

Reproduce with `bash research/synthesis/eliminate/replay.sh "$scratch" "$data" 3` and absolute paths to the scratch directory and [fixtures](../diagonal/replay.sh).

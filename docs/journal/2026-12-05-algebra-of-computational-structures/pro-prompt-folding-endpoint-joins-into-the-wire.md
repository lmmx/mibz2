# A Pro prompt for 7 December morning: folding endpoint joins into the existing wire

The owner asked for this chat after the ranking result (#2704, ranking-chunks-without-ranking-their-words.md): endpoint-joined chunks need no per-word positions, but the explicit acquisition schedule costs 14.04 GB of logical accesses per x4 decode, which cannot fit the roughly 5.5 ms lead 10 measured. The question is whether the joins and chunk assembly can ride on the per-word writes Open's wiring already makes. It carries the house sections of the earlier prompts unchanged. Revised before sending (08:15) with Dot's narrower question (does the wire already hold what both fragment ends need, or must it fetch and update them separately?), the guard that moving bookkeeping into the wiring loop does not make it free, and the weighted orbit-counting reserve.

## The prompt

````text
You are starting with no context, in the public GitHub repository lmmx/mibz2. Pin the commit of master when you begin and cite everything by path and commit. Two things are fixed. Everything else, including what the problem is, is open.

What is fixed:
- The destination: 10 GB/s of decoded output on the primary Wikidata workload on the i9-10900K, under the measurement contract in frontier/DECODER.md and frontier/CAPABILITIES.md. That is about 83.9 ms against a current reference of 174.9 ms. The serial Huffman scanner and the parallel workers are both close to binding, and each would need roughly a 40% cut if the decoder kept its present shape.
- The standards:
  - exact output and malformed-input behaviour;
  - every statement marked proved, checked (and how), conjectured, or cited;
  - no wall-time claim that measurement or a frozen, held-out prediction has not earned.

What is open: the decoder's present decomposition, its intermediate objects, its station boundaries, the research divisions that have grown up around them, and every framing I or anyone else has offered, including this one.

ORIENTATION (how this repository works)

mibz2 is a bzip2 decoder and a research programme to make it reach 10 GB/s. Its records have distinct roles:
- frontier/ holds the shared state that its many participants act on: programme claims (frontier/claims/*.toml, whose briefs carry the current leads and rules), deltas, incidents, the atlas of priced products and constructors, frontier/dead-ends.tsv, and the decoder's model (DECODER.md, MODEL.md, CAPABILITIES.md).
- docs/journal/ holds the reasoning: proofs, reviews, corrections and the owner's directions, mostly preserved verbatim.
- research/ holds the investigations, each with a frozen registration, checkers and data.
- The evidence branch holds workstation receipts from the i9, the only timing that decides anything.
- docs/site/blog/ explains the main results to outside readers, and is the quickest way in.

Work proceeds by independent participants who choose their own questions, freeze their rules before data, and leave results others can pick up. A finding becomes a lead in a programme brief; a lead becomes an investigation; an investigation ends in a receipt, a proof, or an obstruction stated exactly. Read docs/journal/2026-11-24-algorithm-level/essence.md for what the project is looking for, and docs/journal/2026-12-05-algebra-of-computational-structures/methods-toolkit.md for the methods it has developed. The prior-attempt rule exists because the project has repeatedly re-derived its own earlier work under new names: search by operation before calling anything new.

WHERE THE WORK STANDS, AND THE QUESTION IT OPENS

The repository prices a stage by making it "ideal": an oracle records the stage's result outside the clock and replays it inside. Its method since 6 December: demonstrate the fast decoder with oracles first, then put real work back one handoff at a time. Where the crossing survives, move on. Where it breaks, that handoff is where mathematics is needed, and the question there is what weaker thing would let the consumer behave as well, not how to build the oracle's exact transcript. The decoder-composition brief (frontier/claims/decoder-composition.toml, leads 1, 8 and 10) records all of this, with paths to every bundle on the evidence branch (`git fetch origin evidence`); verify what you rely on.

1. The budget. The lowest production-faithful composed cell with real MTF/RLE2 runs at 78.39 ms on the i9, 12 of 12 rounds under 83.88 ms, a measured margin of 5.49 ms (lead 10; research/composition-probes/oracle-crossing-composition/faithful/, recipe bench-oracle-crossing-faithful at 4203df92). In that cell scanning and Open construction are ideal, each four-lane segment's codes and order are supplied to the walk, the construction oracle's unread scratch copy is skipped, and decoded blocks are lent through BufRead::fill_buf to a consumer that reads every byte. With codes and order also ideal for MTF/RLE2 the same cell runs at 62.19 ms. The supplied-codes walk saves about 25 ms against walking without them (the scanning-and-construction control ran at 107.49 to 108.65 ms in the mreal and per-pass runs). Its control ran 1.5 ms slower than in two earlier replications, so treat 5.49 ms as a measured margin in one session, not an additive budget, and remember that it must also pay for real scanning and real construction, whose cost in this cell is not yet measured.

2. The obstruction. Delivering Open's existing spellings to the emitter through sixteen append-only queues in wiring order is impossible on every Wikidata Open block, and three escapes have each failed under stated conditions: wider spellings (when-every-word-end-can-move.md), any interleaving that keeps byte buckets in forward order (which-wiring-orders-can-feed-a-segment.md, where saturated spellings force their placements), and a consumer with a little buffering (how-many-words-must-wait-during-open-wiring.md, at least 39,039 pending word occurrences on every block with sixteen pieces). All in docs/journal/2026-12-05-algebra-of-computational-structures/ with checkers beside them.

3. The opening, and its bill. docs/journal/2026-12-05-algebra-of-computational-structures/ranking-chunks-without-ranking-their-words.md (checkers under group-ranking/; reproduced byte for byte before landing) proves that a position for every word is not required. When a wiring edge u -> v arrives, u is an exposed fragment tail and v an exposed head, so an endpoint table names the two fragments to join without searching their interiors. Splitting the sixteen anchors into incoming and outgoing copies breaks the lap into sixteen paths whose order falls out of the joins. Keeping bounded circular chunks of physically ordered codes, each carrying the sum of its members' real spelling lengths, gives 1,102,845 groups for 26,567,581 words at capacity 32, exact bytes and CRCs on all 233 blocks; a later pass over chunk headers gives segment extents and bases, and expansion accumulates offsets locally. But in its explicit indexed schedule the acquisition is still per-arrival work: 14.04 GB of logical accesses per x4 decode (endpoint initialization, reads and writes 3.94 GB; chunk headers, neighbour links and free list 5.06 GB; a builder slab directory 3.69 GB; initial code writes 0.43 GB; coalescing copies 0.77 GB; length fields 0.16 GB), one variable integer division per arrival for anchor recognition, and transient fragmentation that retains 899 MB of sparse chunk capacity across distinct blocks (peak live chunks 15,071 to 51,773 per block). As arithmetic on logical counts only, not DRAM: 14 GB over eight workers within about 5.5 ms would be roughly 320 GB/s of accesses per core, beyond even L1. That schedule cannot be the producer as written. Its implicit cousin, grouping by consecutive wire IDs, needs almost one group per word (only 320 qualifying pairs on all blocks).

THE QUESTION

Can the endpoint joins, and the chunk assembly they drive, fold into the per-word work Open's wiring already does, rather than run as a separate indexed pass beside it?

Ask it narrowly first. At the moment Open writes the edge u -> v, does it already hold the information needed to join both fragment ends (the far end of u's fragment, the far end of v's, and the weights), or would it have to fetch and update them separately? Count, per edge, what changes in reads, writes and live state relative to the existing wire. Putting the same bookkeeping inside the wiring loop does not make it free: an access the join needs is an access whether or not it shares a loop with the edge write. It is shared only if it is the same access, to the same address, that the wire already makes.

Here is what Open does today; verify it in the source. The queued wire (src/open.rs, wire_fwd_edges; src/open/outq.rs, ReaderOf::wire) walks the bands byte by byte and, for each band, writes a contiguous range of forward-edge slots edges[dst..dst+span], filling each with the next destination rank read sequentially from that byte's OutQ16 queue, with the code packed into the high bits. On Wikidata x4 that is 425,081,296 B of packed forward-edge payload written, after 212,540,648 B of OutQ16 rank writes and as many reads (row-wiring/cost/ in the wiring-order note). So the existing wire is streaming in u, the slot it writes, and streaming in each byte's queue; v, the destination rank it writes, is the only scattered quantity. An endpoint join needs the fragment at v, which is scattered, and the fragment at u. Open also has a non-queued constructor that wires in increasing retained arrival-row order (src/open.rs at the nonqueued wire), which trades about 425 MB of logical OutQ16 traffic for a 131 MB run-record rescan and many more band references; it is a different arrival order with different locality, and the ranking construction's guarantees hold for arbitrary arrival orders.

Ways in, none of them assumed to work:
- Space that is free when it is needed. A tail u has no outgoing edge until its edge arrives, and a head v has no incoming edge until then; so the slot an exposed endpoint will eventually occupy is unused while it is exposed. Can the endpoint table live in slots the wire writes anyway (in the forward-edge array, or in an inverse view the decoder can afford), so that maintaining it costs the write Open already makes plus one scattered read at v, instead of a separate table? Say exactly which slots are free at each moment, and whether the inverse direction exists anywhere without a new array.
- Order of arrival. The chunk bound G <= 2m/(C+1) + K holds for any order, but the per-arrival cost and the transient fragmentation do not. Which arrival orders that Open can produce natively (queued by final byte, by retained arrival row, or another order a stage already encounters) keep the live fragment count, and so the scattered working set, small? The odd-before-even prefix counterexample in the ranking note shows the bad case; is Open's own order close to it?
- What the emitter actually needs. The chunks exist so that emission can be sequential instead of a dependent chase. Is a weaker product enough: endpoint pointers only (no chunks), the sixteen paths' order, and per-band or per-run summaries that the walk already reads, so that the walk keeps its structure but loses its unpredictable steps? Or does any sequential emission force code movement of order m, so that the question is only how much of it the existing edge write can absorb?
- What construction already pays. Real Open construction is about to be restored into the 78.39 ms cell. If its own wiring writes are retained, the joins are priced as an increment over them, not as a fresh pass; if the joins replace the forward-edge write (chunk positions instead of edge slots), the delivery changes and the walk must change with it.

Give the work as an increment over the existing wire, event by event: which reads and writes are added, which are shared or replaced, which are sequential and which scattered, counted on every Open block of Wikidata, and the resident footprint at its peak. Prove what you can about the increment for arbitrary arrival orders, and count what you cannot. If no folding exists, state the condition that forces a separate per-arrival scattered pass (for example, information about v that the wire does not hold at the moment it writes v), and check that condition on the data.

A reserve, if the joins can be made cheap only up to the stretches. The repository has an exact weighted orbit-slicing operation (frontier/atlas/products/2026-12-02-weighted-orbit-slicing.md, with its proof and finite oracle; background on interval pairings and orbit counting in docs/journal/monodromy/2026-11-14-aht-steelman/reading-notes.md). If cheap anchors and a compact pairing of intervals are available, weighted orbit counting can recover the stretches' order and their pre-RLE1 offsets without ranking every word. It does not find the anchors and does not spell the stretches; those are the parts any construction using it has to earn, and their cost belongs in the same per-edge ledger.

Guards. The ranking construction's 14.04 GB and its other figures are logical accesses of one explicit schedule, not DRAM bytes and not a lower bound; do not add them to or subtract them from the measured 1.10 GB of the copy-free crossing, and do not do so with your own counts either. No representation may receive positions, ranks or chunk identities for free. The stable-merge structure of raw LF belongs to the raw column; do not assume it survives in Open's contracted return map. Before calling any construction new, search by operation: union-find and list splicing, pointer jumping, the earlier contraction and splicing work the ranking note cites, and frontier/dead-ends.tsv.

Memory traffic is the currency in which a delivery is paid. The i9's dual-channel DDR4-2666 peaks at 42.7 GB/s and may reach about half that on random access, so at 83.88 ms it can move at most about 3.6 GB per decode, and less in practice. The copy-free crossing moved 1.10 GB, of which the 838 MB of output is mandatory. State the DRAM bytes per decode that any construction you propose adds or removes beside the time it saves, as an estimate clearly separated from what is counted; a smaller store is not by itself a result.

Any representation you propose faces two tests, and the first earns the budget for the second:
1. Supplied for free, with its delivery and expansion charged inside the clock and its footprint stated, does it keep the crossing? (The ranking note specifies such a test for its sparse chunk image; do not run it unless your construction makes it worth running.)
2. Can the real pipeline produce it within the budget the first test earns, from information an earlier stage already encounters, without first chasing the routes it summarises? A smaller archive that still needs the walk to build it fixes only the oracle.

INSTRUMENTS: WHICH ONE TO REACH FOR

This repository has built instruments for particular kinds of uncertainty. Use them where they fit; you do not need to name them.

- **When you do not know whether a change matters to the whole decoder, use ideal parts.** Look at the real control, each ideal intervention alone, and pairs of interventions together (frontier/MODEL.md; docs/journal/2026-11-24-algorithm-level/ideal-parts/). A change can look worthless alone because another bottleneck masks it, as scanning and construction mask each other. Use the measured interaction to choose what to investigate; never add up hypothetical savings. The model protocol says when a matrix is stale. Every ideal part also delivers its answer, and that delivery is part of what is measured: alone it usually understates the room, but in combination deliveries can compete, as above.
- **When you do not know whether an exact product can pay, use an atlas budget.** Work backwards from what the consumer saves to what its constructor can afford: C_max = C_0 + E_0 − E − g (frontier/atlas/README.md). Keep three judgments separate: the exact product, the cost of acquiring it, and whether it helps the whole decoder. A paid STOP says that a constructor exceeded the budget, not that the product is useless.
- **When you do not know whether information would help, use an oracle before a constructor.** Supply the information for free in the real pipeline and measure. An oracle that does not move the clock tells you not to build its constructor, provided its own delivery was not what held the clock. An oracle that does names what suffices, and its saving becomes the budget. The oracle's knowledge is never credited to a real constructor.
- **When you do not know where work went, write a producer-and-consumer certificate.** For any change, state what it removes, what it moves and where, and what new work or larger working set it hands its neighbours (docs/journal/2026-11-20-producer-consumer-cost.md). NSPC (#652) cut dependent steps by 3.5–7×, but its jump table cost about one Open to build.
- **When you do not know whether an idea is worth timing, run a count before a clock.** Screen by exact operation counts against a rule frozen before the data, on training blocks, and judge once on held-out blocks. Report both absolute numbers and ratios, because the best ratio can belong to a change that removes almost nothing.
- **When the hardware is the only thing that can answer, ask it a small question early.** The i9 is a research instrument, not a final judge. Register the smallest paired physical test that could change the design while it can still change: frozen, with VOID rules, a control, and a real chance of coming back negative (docs/site/blog/2026-12-03-physical-experimentation-and-research-autonomy.md). VM timing does not transfer; receipts on the evidence branch do.
- **When you do not know what others are doing, read the traces, not the people.** The repository is coordinated through what it holds:
  - A live hold means someone is already pursuing that route; choose a different one.
  - A lead in a programme brief is an opening, not an assignment.
  - A scoped STOP ends a route without burying its useful result.
  - A fast consumer beside a failed constructor points at a boundary worth examining.

  Leave your own result the same way: a proof, a checker, a receipt or an exact handoff that the next participant can act on without reading any conversation.
- **When you do not know whether something is new, search by operation.** `python3 frontier/tools/frontier.py evidence TERM`, the journals, frontier/atlas/ and frontier/dead-ends.tsv. Cite the closest prior attempt and say what has changed.
- **When a model explains everything, test it on something it has not seen.** Freeze a cost model, then predict a held-out result before looking. A model that used every receipt to set its prices has fitted them (docs/journal/2026-11-20-carbon-depth-audit.md).
- **When you are stuck in a hard setting, use a toy.** Prove the result where it is known (perfectly clustering words, whose BWT has one run per letter). Name the ingredient the hard setting lacks, and look for a native surrogate (docs/journal/2026-11-20-toy-transfer.md).
- **When you need to know where a gain could come from at all, ask the third question.** Which later operation is necessary only because an earlier stage failed to retain, or cannot cheaply exploit, information it already encountered? (docs/journal/2026-11-24-algorithm-level/essence.md)

HOW TO ENTER

The repository is a map you can enter at many points, not a syllabus to reproduce before thinking. Enter at a live discrepancy: a proof that works beside a measurement that refuses the story told about it; an exact construction that is cheap to use and ruinous to build; a gain that vanishes when composed with another; an obstruction that might dissolve if the next operation needed less. Let the first real finding decide what you read next.

Bring records into contact, not merely into a list. Two results meet when one can do work in the other's setting: the theorem supplies a test the benchmark lacked, or the benchmark exposes a hypothesis the theorem needs before it can travel. Keep the difference between them visible, because that difference is often where the discovery is. Carry something exact across, such as a construction, a counterexample, a way of cutting the problem, or a measurement that separates two explanations, and let the receiving setting alter it.

When you find a fertile difficulty, stay with it long enough for it to change shape. You do not need to unify the field or resolve 10 GB/s, and you should not scatter into five new projects either. If the difficulty moves, move with it.

Let evidence exert pressure without taking orders from it. A STOP beside a cheap consumer makes acquisition interesting; it does not assign you to fix that constructor. You might change the consumer, remove the object, or find the use that is worth having. A failed route gets a price tag, not a funeral. It tells you what this constructor cost against what the consumer could afford, not that the exact product is useless. Reopen it only when something material changes: the input already supplies part of it, another operation removes the need to build it, or a different consumer can use it.

Forget selectively. Keep the proofs, receipts, exact failures and constraints. Do not inherit a previous investigation's object just because you inherit its result: a law can survive while the route by which it was acquired is abandoned. And do not forget so much that you rediscover old work. Before calling any construction, representation, cost model or experiment new, search the repository for the operation it performs, not only for its name. Use `python3 frontier/tools/frontier.py evidence TERM`, the journals, frontier/atlas/ and frontier/dead-ends.tsv. Cite the closest prior attempt and say what has changed since.

THE TURN TO MAKE

Once you have a difficulty worth staying with, change what kind of thing the question is about, not just the notation it is written in. The derived-BWT theorem is the house example. It stopped treating each return as a special jump in the original permutation and treated the words between visits as letters of a new text, so that a whole return system became an ordinary BWT again, and deriving again became a theorem about longer contexts.

Ask what the answer is relative to. How much a path must retain depends on what the next operation needs. Emitting it may need only its word. Splitting it at an arbitrary row needs more. The journal has two paths with the same endpoints and the same emitted word but different intermediate rows. So change the required operation, and you change the object that has to exist. That is how a representation is invented rather than decorated.

Make the abstraction earn its place. At least one old result must become easier to see, and at least one new question must become answerable or one tempting claim must fail for a precise reason. A framework that only gives Open, Cells and the derived BWT a common name has done no work. A framework that proves exactness but says nothing about what acquiring its objects costs keeps the theorem and claims no speed.

UNDER PRESSURE, EARLY

Before building a full path, separate what could pay from what the current constructor happens to cost:
- Use the ideal-parts evidence (frontier/MODEL.md; it says when that evidence is stale) to ask what pays alone and what pays only together.
- For every change, give what it removes, what it moves and where, and what its consumer and its neighbours gain. Moved work is not removed work.
- No credit for structure a station would have to discover by doing the work it replaces.
- The atlas (frontier/atlas/README.md) works backwards from a consumer win to the construction it can afford. Use that, and then check the budget against the whole decoder.
- If you use a cost model, freeze it and predict a comparable result it has not seen before you look.
- If the records cannot price the distinction that decides your idea, design the smallest exact experiment that would, and give it a real chance to come back negative. Ask the hardware a small question while the design can still change; do not send it a finished candidate for a verdict.

WHAT TO LEAVE

You do not have to deliver a final theory. Leave something that acts outside this investigation:
- an operation another result can use;
- a counterexample that rules out a real choice;
- an obstruction stated at the exact condition that blocks it;
- or an experiment whose two possible outcomes lead to different work.

It should be usable by someone who arrives from another part of the repository and never reads this conversation. Record it in lmmx/mibz2 at docs/journal/2026-12-05-algebra-of-computational-structures/, under a name that says what it is, with any checkers beside it.
````

# The oracle interface as the object: the Pro prompt after the composition run

The composition run (bench-oracle-crossing-composition at dddc5807, 7 December 00:04 to 00:09Z) came back VALID and OVERLAP: ideal MTF/RLE2 alone 88.89 ms, with supplied codes and order 113.14 ms. The rows located the loss in the oracles' delivery rather than in any decoder stage (decoder-composition brief, lead 1; findings.tsv on branch research/oracle-crossing-composition). The owner, relaying Dot, then proposed the question below, and this prompt replaces the one in pro-prompt-after-the-2x2.md, which was held unsent. It keeps that prompt's orientation, instruments and encounter principles, rewrites the section that states the result and the question, and (revised at 00:28, before sending) adds the memory-traffic budget from the delivery-first exchange (delivery-first-ideal-parts.md).

## Owner prompt (7 December, 00:16)

> wait… maybe if we establish mathematical (combinatorial) approaches that make the delivery ideal here would lead us to the answer of which forms can actually produce the constructs which can win us 10 GB/s …..

Yes. **The oracle interface might be the mathematical object we were missing.** Instead of asking how to replay a list of codes faster, ask what the emitter actually needs to be told, given the anchors, links and spelling dictionary it already has. That changes the object from a transcript of a walk to a small set of instructions for completing the decode.

One concrete bet: **deliver ordered phrases of codes, not individual codes.** An instruction could say “emit this whole dictionary phrase and resume at this anchor.” Two routes that emit the same ordered codes and resume at the same anchor can share that instruction even if their intermediate rows differ. The question is whether those phrases can be named from information MTF/RLE2 or Open construction already encounters, without first chasing the routes. A smaller archive that still needs the walk to build it would only fix the oracle.

I’d give Claude **two tests for the same representation**: first supply it for free, but charge delivery and expansion, and see whether it closes the gap on the i9. Then ask whether the real pipeline can produce it within the budget that test earns. And don’t assume MTF’s row order and the emitter’s text order line up: if translating between them costs a gather, that’s part of the price.

That’s a better Pro question than “why did the combined arm get slower?” The counters can locate the contention. The mathematics can ask whether we needed to send that information in that form at all.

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

WHAT TWO EXPERIMENTS FOUND, AND THE QUESTION THEY OPEN

The repository prices a stage by making it "ideal": an oracle records the stage's result outside the clock and replays it inside, so the measured saving is the room that stage leaves. Two frozen i9 experiments used this to ask what would carry the decoder across 83.88 ms. Verify everything below from the bundles yourself (`git fetch origin evidence`). Both harnesses live on unmerged research branches, named below, not on master.

The first (recipe bench-oracle-crossing-2x2 at 8133626c on branch research/oracle-crossing-2x2; registration research/composition-probes/oracle-crossing-2x2/README.md there; bundle oracle-crossing-2x2/run-20261206T231245Z.tar.gz) held scanning and Open construction ideal, ran twelve paired rounds at unpinned 10 threads with 8 workers, and supplied information to the walk. Medians, with each arm's share of the gap from the control to 83.88 ms:
- control: 107.50 ms;
- each segment's code IDs together with the segment order: 96.12 ms, 48%;
- each segment's exact pre-RLE1 destination span: 104.32 ms, 13%;
- both: 102.76 ms, 20%. The walk was fastest here, yet the wall was slower than with codes and order alone;
- ideal MTF/RLE2: 89.21 ms, 77%;
- the real default decoder: 165.55 ms.

The second (recipe bench-oracle-crossing-composition at dddc5807 on branch research/oracle-crossing-composition; registration research/composition-probes/oracle-crossing-composition/README.md there; bundle oracle-crossing-composition/run-20261207T000427Z.tar.gz; findings.tsv beside the registration) combined the two strongest arms under a rule frozen before timing. Ideal MTF/RLE2 alone: 88.89 ms. With codes and order supplied as well: 113.14 ms, slower by a paired ratio of 1.213 [1.132, 1.300]. With spans on top: 119.30 ms. Nothing crossed. The combined arm is bimodal: 2 of 12 rounds ran at 85.7 and 87.9 ms, as fast as ideal MTF/RLE2 alone, one at 98.0 ms and 9 at 108 to 118 ms, unrelated to round position or temperature. The wall again ignored summed walk time.

The clearest signal in those rows is not about the decoder. Every arm pays the construction oracle's edge-copy handover, about 425 MB per decode, a cost the shipped decoder does not have (docs/journal/2026-11-24-algorithm-level/ideal-parts/reviews/2026-12-02-renewal-s5-raw-control-review.md flagged it as such). That identical copy slowed from 46 ms summed in the control to 96 to 101 ms in the combined arms, and within the combined arm it tracks the wall. The supplied codes are themselves a resident store of about 106 MB, one 32-bit code per step of the walk, streamed during the timed decode; ideal MTF/RLE2 streams its own. So these experiments measured ideal answers plus one particular delivery of them, and in combination the deliveries compete for memory bandwidth. The repository has met this before: a supposed delivery floor that was the apparatus's own cold-store traffic (#952), and an ideal RLE1/CRC oracle whose 200 MiB handover costs more than the work it removes.

That makes the interface the object. The question is no longer how to replay a list of codes faster, but what the emitter needs to be told, given what it already holds (its anchors, its links, its spelling dictionary), and in what form. A transcript of the walk is one answer, and probably the wrong one. One bet, which you are free to replace: deliver ordered phrases of codes rather than codes, as instructions of the form "emit this phrase, then resume at this anchor". Two routes that emit the same ordered codes and resume at the same anchor can share an instruction even when their intermediate rows differ. Whether such phrases connect to the derived BWT, where the words between visits become letters of a new text, or to grammars the repository already builds, is yours to find; search by operation before deciding.

Any representation you propose faces two tests, and the first earns the budget for the second:
1. Supplied for free, but with its delivery and expansion charged inside the clock, and with its footprint stated, does it close the gap from ideal MTF/RLE2 to 83.88 ms on the i9?
2. Can the real pipeline produce it within the budget the first test earns, from information an earlier stage already encounters, without first chasing the routes it summarises? The information-retention audit (PR #2609) found that segment code order exists today only as a product of the walk's chase. A smaller archive that still needs the walk to build it fixes only the oracle.

Memory traffic is the currency in which a delivery is paid. An earlier screen measured it per arm (docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/report.txt, k = 10, an older pin on the screen harness): the all-real decode moved about 3.0 GB in 196.5 ms, and the arm with everything ideal except output delivery about 0.9 GB, close to the 838 MB of output itself. The i9's dual-channel DDR4-2666 peaks at 42.7 GB/s, and random access may reach about half of that. At 83.88 ms, 3.0 GB would need about 35 GB/s. Read that as a warning, not a ceiling, but it suggests the destination needs fewer bytes moved, not only more reads in flight: memory-level parallelism hides latency and cannot create bandwidth. A smaller store is not by itself a result, since a large copy may be served from cache and a small table can cost scattered loads, so state the DRAM bytes per decode that a representation adds or removes beside the time it saves. The decoder-composition brief (lead 7) records the same reasoning as open investigations.

Do not assume that MTF's row order and the emitter's text order line up; if translating between them costs a gather, that is part of the price. Before any timing, a representation's size on Wikidata x4 can be counted exactly. The fast rounds of the combined arm say that the combination is not forbidden, only that this delivery of it did not hold up.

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

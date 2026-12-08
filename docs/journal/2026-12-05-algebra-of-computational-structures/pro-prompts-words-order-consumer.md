# Three Pro prompts for 7 December: words, order, consumer

After the word-end obstruction (which-word-ends-survive-reordering.md), the owner asked for several Pro chats on its escapes. Dot proposed one chat per condition, each changing exactly one thing and holding the other two fixed. These are those three prompts, each complete. They differ only in the paragraph after the obstruction, which also records Dot's two corrections: the result rules out ordering for free through sixteen append-only queues, not every cheap handoff, and the cost of one u32 per exception prices that one scheme, not every encoding. They supersede pro-prompt-escaping-the-word-end-obstruction.md, which asked all three questions at once.

## 1. Change the words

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

The repository prices a stage by making it "ideal": an oracle records the stage's result outside the clock and replays it inside. The experiments of 6 and 7 December showed that an oracle's delivery is part of what it measures, and that the method which follows is to demonstrate the fast decoder with oracles first, then put real work back one handoff at a time. Where the crossing survives, move on. Where it breaks, that handoff is where mathematics is needed, and the question there is what weaker thing would let the consumer behave as well, not how to build the oracle's exact transcript. The decoder-composition brief (frontier/claims/decoder-composition.toml, leads 1 and 7) records all of this, with paths to every bundle on the evidence branch (`git fetch origin evidence`); verify what you rely on. Three pieces of evidence matter here.

1. The delivery lesson. With scanning, Open construction and MTF/RLE2 all ideal, supplying each four-lane segment's code IDs and order to the walk first appeared to make the decoder slower (113.14 ms against 88.89 ms). The supplied-code walk was still paying the construction oracle's 425 MB edge scratch copy, which it never reads. With only that copy skipped (recipe bench-oracle-crossing-nocopy at c0c818ef; registration and findings in research/composition-probes/oracle-crossing-composition/nocopy/), the same arm crossed: 64.74 ms, 12 of 12 rounds between 61.9 and 68.1 ms, about 13 GB/s, against 89.86 ms for ideal MTF/RLE2 alone (paired ratio 0.712 [0.695, 0.730]). Memory-controller bytes per decode fell to 1.10 GB, against 1.61 GB without supplied codes and 2.48 GB with the copy. The counters show the extra traffic, not its cause; the likeliest explanation is that the copy and the code stream evicted each other. Without the copy, the walk's saving (379 against 543 ms summed over workers) reached the wall. Two cautions. This is a crossing with four ideal parts: scanning, construction, MTF/RLE2, and codes and order. And the baseline arm pays the same handover copy, which the shipped decoder does not, so the codes' share is overstated by up to that copy's effect.

2. The foothold. docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md proves that the word arriving at each retained BWT row determines the whole first-return permutation, for any retained set, ties and periodic readings included, and checks it exhaustively on small columns and on every Open block of Wikidata. Open's final wiring already meets each such word with its destination, so a producer has the information without chasing the routes. What it does not yet have is the information in segment order, cheaply, in a form the emitter consumes directly without a second transcript or a gather. That note's packed index is 32% smaller than the edges but costs 8.10 dependent comparisons per transition.

3. The first restored handoff. With codes and order still supplied and the copy still skipped, restoring real MTF/RLE2 (recipe bench-oracle-crossing-mreal at d8425ffa; research/composition-probes/oracle-crossing-composition/mreal/) gave 82.75 ms, with 10 of 12 rounds at or under 83.88 ms (79.2 to 92.0 ms). In the same run, the ideal-MTF/RLE2 arm replicated at 63.03 ms and the scanning-and-construction control ran at 107.49 ms. So the crossing survives MTF/RLE2, but only just. Real MTF/RLE2 spends 19.72 of the 20.85 ms of headroom (95%) and adds 0.24 GB of memory traffic per decode. Supplied codes and order still help with MTF/RLE2 real, by a paired ratio of 0.769 [0.749, 0.789] against the control. That margin is the point. About 1.1 ms is left in this measured setup to pay for real scanning, real Open construction and a real source of codes and order. It is a margin, not an additive budget: if the pipeline changes shape, the stages' costs change with it. But none of these stages can be bought back unchanged at its present cost. So the question is not how to construct the supplied codes more cheaply, or how to make MTF faster. It is what the stages can stop handing each other altogether, what work can disappear across these boundaries: what MTF/RLE2 produces that construction then re-reads or re-derives; what the two stages could share or hand over in another form; and what weaker handoff Open's wiring could leave the emitter, so that the codes need not be produced as a transcript at all. The experiments locate where the crossing breaks. They do not fix the shape of the remedy.

Several of those boundaries are already being worked on, so do not duplicate them. The MTF/RLE2 handoff is being split at its exact boundaries (decoder-composition brief, lead 6a). Lending decoded blocks instead of copying them out is queued for the i9 (bench-oracle-crossing-lend). Choosing the output origin after RLE1 is proved and is being built for its i9 test (lead 6b; docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md).

The boundary between Open construction and the emitter now has a sharp negative result, and that is where to start (lead 8; docs/journal/2026-12-05-algebra-of-computational-structures/which-word-ends-survive-reordering.md, checkers under wiring-order/). In the real decoder, Open's construction already sees each word and its destination; today the walk discovers the segment order. The obvious handoff, delivering the existing spellings through sixteen append-only queues in wiring order, is impossible, even when the emitter chooses sixteen fresh segment cuts and refactors the text freely. Wherever no available spelling straddles a gap, every exact factorization must end a word there (a compulsory end), and Open wires words by ascending final byte, so seventeen compulsory ends with strictly decreasing bytes in one segment need seventeen queues. On Wikidata there are 17,794,044 compulsory ends among 26,567,581 Open returns; every one of the 233 distinct Open blocks has more disjoint ordering conflicts than sixteen cuts can separate (the fewest, 302, on block 061); letting the producer permute its byte buckets per block still leaves the obstruction on 81 blocks; and on x4 at least 420,956 conflicts survive. Verify all of this from the note and its checkers before building on it.

The obstruction is conditional: it holds for the existing spellings, for wiring by ascending final byte, and for a consumer that reads one append-only queue per segment. It rules out ordering for free through sixteen such queues, not every cheap construction-to-emitter handoff, and the note's cost of one u32 per exceptional end prices that one scheme, not every encoding of the exceptions. Separate chats are taking each condition; yours changes exactly one and holds the other two fixed. Yours changes the words. Hold the wiring order (ascending final byte) and the append-only queue per segment fixed. Use only wider spellings that construction already encounters as it builds, not words found by a new pass or a walk. For those, count which compulsory ends they bridge and how many of the disjoint conflicts actually disappear, with the note's checker, on every Open block of Wikidata. That gives a cheap yes or no before anyone builds new wiring. If the encountered words are not enough, say exactly which compulsory ends remain and why no encountered spelling can straddle them. Leave an exact construction or an exact obstruction, with a checker, and state the bytes any new words add to the dictionary or the queues.

Memory traffic is the currency in which a delivery is paid. The i9's dual-channel DDR4-2666 peaks at 42.7 GB/s and may reach about half that on random access, so at 83.88 ms it can move at most about 3.6 GB per decode, and less in practice. The copy-free crossing moved 1.10 GB, of which the 838 MB of output is mandatory. The serial copy of that output into the caller's buffer took about 48 ms in an older floor run (docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/README.md). That is a reference for that copy path, not a floor imposed by the API, and it is the next handoff the brief names. State the DRAM bytes per decode that any representation you propose adds or removes beside the time it saves; a smaller store is not by itself a result.

Any representation you propose faces two tests, and the first earns the budget for the second:
1. Supplied for free, with its delivery and expansion charged inside the clock and its footprint stated, does it keep the crossing?
2. Can the real pipeline produce it within the budget the first test earns, from information an earlier stage already encounters, without first chasing the routes it summarises? A smaller archive that still needs the walk to build it fixes only the oracle.

Do not assume that MTF's row order and the emitter's text order line up; a gather between them is part of the price. Before any timing, a representation's size on Wikidata x4 can be counted exactly.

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

## 2. Change the order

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

The repository prices a stage by making it "ideal": an oracle records the stage's result outside the clock and replays it inside. The experiments of 6 and 7 December showed that an oracle's delivery is part of what it measures, and that the method which follows is to demonstrate the fast decoder with oracles first, then put real work back one handoff at a time. Where the crossing survives, move on. Where it breaks, that handoff is where mathematics is needed, and the question there is what weaker thing would let the consumer behave as well, not how to build the oracle's exact transcript. The decoder-composition brief (frontier/claims/decoder-composition.toml, leads 1 and 7) records all of this, with paths to every bundle on the evidence branch (`git fetch origin evidence`); verify what you rely on. Three pieces of evidence matter here.

1. The delivery lesson. With scanning, Open construction and MTF/RLE2 all ideal, supplying each four-lane segment's code IDs and order to the walk first appeared to make the decoder slower (113.14 ms against 88.89 ms). The supplied-code walk was still paying the construction oracle's 425 MB edge scratch copy, which it never reads. With only that copy skipped (recipe bench-oracle-crossing-nocopy at c0c818ef; registration and findings in research/composition-probes/oracle-crossing-composition/nocopy/), the same arm crossed: 64.74 ms, 12 of 12 rounds between 61.9 and 68.1 ms, about 13 GB/s, against 89.86 ms for ideal MTF/RLE2 alone (paired ratio 0.712 [0.695, 0.730]). Memory-controller bytes per decode fell to 1.10 GB, against 1.61 GB without supplied codes and 2.48 GB with the copy. The counters show the extra traffic, not its cause; the likeliest explanation is that the copy and the code stream evicted each other. Without the copy, the walk's saving (379 against 543 ms summed over workers) reached the wall. Two cautions. This is a crossing with four ideal parts: scanning, construction, MTF/RLE2, and codes and order. And the baseline arm pays the same handover copy, which the shipped decoder does not, so the codes' share is overstated by up to that copy's effect.

2. The foothold. docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md proves that the word arriving at each retained BWT row determines the whole first-return permutation, for any retained set, ties and periodic readings included, and checks it exhaustively on small columns and on every Open block of Wikidata. Open's final wiring already meets each such word with its destination, so a producer has the information without chasing the routes. What it does not yet have is the information in segment order, cheaply, in a form the emitter consumes directly without a second transcript or a gather. That note's packed index is 32% smaller than the edges but costs 8.10 dependent comparisons per transition.

3. The first restored handoff. With codes and order still supplied and the copy still skipped, restoring real MTF/RLE2 (recipe bench-oracle-crossing-mreal at d8425ffa; research/composition-probes/oracle-crossing-composition/mreal/) gave 82.75 ms, with 10 of 12 rounds at or under 83.88 ms (79.2 to 92.0 ms). In the same run, the ideal-MTF/RLE2 arm replicated at 63.03 ms and the scanning-and-construction control ran at 107.49 ms. So the crossing survives MTF/RLE2, but only just. Real MTF/RLE2 spends 19.72 of the 20.85 ms of headroom (95%) and adds 0.24 GB of memory traffic per decode. Supplied codes and order still help with MTF/RLE2 real, by a paired ratio of 0.769 [0.749, 0.789] against the control. That margin is the point. About 1.1 ms is left in this measured setup to pay for real scanning, real Open construction and a real source of codes and order. It is a margin, not an additive budget: if the pipeline changes shape, the stages' costs change with it. But none of these stages can be bought back unchanged at its present cost. So the question is not how to construct the supplied codes more cheaply, or how to make MTF faster. It is what the stages can stop handing each other altogether, what work can disappear across these boundaries: what MTF/RLE2 produces that construction then re-reads or re-derives; what the two stages could share or hand over in another form; and what weaker handoff Open's wiring could leave the emitter, so that the codes need not be produced as a transcript at all. The experiments locate where the crossing breaks. They do not fix the shape of the remedy.

Several of those boundaries are already being worked on, so do not duplicate them. The MTF/RLE2 handoff is being split at its exact boundaries (decoder-composition brief, lead 6a). Lending decoded blocks instead of copying them out is queued for the i9 (bench-oracle-crossing-lend). Choosing the output origin after RLE1 is proved and is being built for its i9 test (lead 6b; docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md).

The boundary between Open construction and the emitter now has a sharp negative result, and that is where to start (lead 8; docs/journal/2026-12-05-algebra-of-computational-structures/which-word-ends-survive-reordering.md, checkers under wiring-order/). In the real decoder, Open's construction already sees each word and its destination; today the walk discovers the segment order. The obvious handoff, delivering the existing spellings through sixteen append-only queues in wiring order, is impossible, even when the emitter chooses sixteen fresh segment cuts and refactors the text freely. Wherever no available spelling straddles a gap, every exact factorization must end a word there (a compulsory end), and Open wires words by ascending final byte, so seventeen compulsory ends with strictly decreasing bytes in one segment need seventeen queues. On Wikidata there are 17,794,044 compulsory ends among 26,567,581 Open returns; every one of the 233 distinct Open blocks has more disjoint ordering conflicts than sixteen cuts can separate (the fewest, 302, on block 061); letting the producer permute its byte buckets per block still leaves the obstruction on 81 blocks; and on x4 at least 420,956 conflicts survive. Verify all of this from the note and its checkers before building on it.

The obstruction is conditional: it holds for the existing spellings, for wiring by ascending final byte, and for a consumer that reads one append-only queue per segment. It rules out ordering for free through sixteen such queues, not every cheap construction-to-emitter handoff, and the note's cost of one u32 per exceptional end prices that one scheme, not every encoding of the exceptions. Separate chats are taking each condition; yours changes exactly one and holds the other two fixed. Yours changes the order. Hold the existing dictionary and the append-only queue per segment fixed. Look for a wiring order that the producer can generate without a new sort, gather or walk, under which each segment's compulsory ends arrive in non-decreasing order or close enough for sixteen queues. Permuting byte buckets once per block already fails on 81 blocks, so the question is what finer order is available cheaply: within a bucket, by some key the wiring already holds, or interleaved across buckets. State what the order costs the wiring in reads, writes and passes, and count on every Open block of Wikidata which conflicts it removes. Leave an exact construction or an exact obstruction, with a checker.

Memory traffic is the currency in which a delivery is paid. The i9's dual-channel DDR4-2666 peaks at 42.7 GB/s and may reach about half that on random access, so at 83.88 ms it can move at most about 3.6 GB per decode, and less in practice. The copy-free crossing moved 1.10 GB, of which the 838 MB of output is mandatory. The serial copy of that output into the caller's buffer took about 48 ms in an older floor run (docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/README.md). That is a reference for that copy path, not a floor imposed by the API, and it is the next handoff the brief names. State the DRAM bytes per decode that any representation you propose adds or removes beside the time it saves; a smaller store is not by itself a result.

Any representation you propose faces two tests, and the first earns the budget for the second:
1. Supplied for free, with its delivery and expansion charged inside the clock and its footprint stated, does it keep the crossing?
2. Can the real pipeline produce it within the budget the first test earns, from information an earlier stage already encounters, without first chasing the routes it summarises? A smaller archive that still needs the walk to build it fixes only the oracle.

Do not assume that MTF's row order and the emitter's text order line up; a gather between them is part of the price. Before any timing, a representation's size on Wikidata x4 can be counted exactly.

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

## 3. Change the consumer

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

The repository prices a stage by making it "ideal": an oracle records the stage's result outside the clock and replays it inside. The experiments of 6 and 7 December showed that an oracle's delivery is part of what it measures, and that the method which follows is to demonstrate the fast decoder with oracles first, then put real work back one handoff at a time. Where the crossing survives, move on. Where it breaks, that handoff is where mathematics is needed, and the question there is what weaker thing would let the consumer behave as well, not how to build the oracle's exact transcript. The decoder-composition brief (frontier/claims/decoder-composition.toml, leads 1 and 7) records all of this, with paths to every bundle on the evidence branch (`git fetch origin evidence`); verify what you rely on. Three pieces of evidence matter here.

1. The delivery lesson. With scanning, Open construction and MTF/RLE2 all ideal, supplying each four-lane segment's code IDs and order to the walk first appeared to make the decoder slower (113.14 ms against 88.89 ms). The supplied-code walk was still paying the construction oracle's 425 MB edge scratch copy, which it never reads. With only that copy skipped (recipe bench-oracle-crossing-nocopy at c0c818ef; registration and findings in research/composition-probes/oracle-crossing-composition/nocopy/), the same arm crossed: 64.74 ms, 12 of 12 rounds between 61.9 and 68.1 ms, about 13 GB/s, against 89.86 ms for ideal MTF/RLE2 alone (paired ratio 0.712 [0.695, 0.730]). Memory-controller bytes per decode fell to 1.10 GB, against 1.61 GB without supplied codes and 2.48 GB with the copy. The counters show the extra traffic, not its cause; the likeliest explanation is that the copy and the code stream evicted each other. Without the copy, the walk's saving (379 against 543 ms summed over workers) reached the wall. Two cautions. This is a crossing with four ideal parts: scanning, construction, MTF/RLE2, and codes and order. And the baseline arm pays the same handover copy, which the shipped decoder does not, so the codes' share is overstated by up to that copy's effect.

2. The foothold. docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md proves that the word arriving at each retained BWT row determines the whole first-return permutation, for any retained set, ties and periodic readings included, and checks it exhaustively on small columns and on every Open block of Wikidata. Open's final wiring already meets each such word with its destination, so a producer has the information without chasing the routes. What it does not yet have is the information in segment order, cheaply, in a form the emitter consumes directly without a second transcript or a gather. That note's packed index is 32% smaller than the edges but costs 8.10 dependent comparisons per transition.

3. The first restored handoff. With codes and order still supplied and the copy still skipped, restoring real MTF/RLE2 (recipe bench-oracle-crossing-mreal at d8425ffa; research/composition-probes/oracle-crossing-composition/mreal/) gave 82.75 ms, with 10 of 12 rounds at or under 83.88 ms (79.2 to 92.0 ms). In the same run, the ideal-MTF/RLE2 arm replicated at 63.03 ms and the scanning-and-construction control ran at 107.49 ms. So the crossing survives MTF/RLE2, but only just. Real MTF/RLE2 spends 19.72 of the 20.85 ms of headroom (95%) and adds 0.24 GB of memory traffic per decode. Supplied codes and order still help with MTF/RLE2 real, by a paired ratio of 0.769 [0.749, 0.789] against the control. That margin is the point. About 1.1 ms is left in this measured setup to pay for real scanning, real Open construction and a real source of codes and order. It is a margin, not an additive budget: if the pipeline changes shape, the stages' costs change with it. But none of these stages can be bought back unchanged at its present cost. So the question is not how to construct the supplied codes more cheaply, or how to make MTF faster. It is what the stages can stop handing each other altogether, what work can disappear across these boundaries: what MTF/RLE2 produces that construction then re-reads or re-derives; what the two stages could share or hand over in another form; and what weaker handoff Open's wiring could leave the emitter, so that the codes need not be produced as a transcript at all. The experiments locate where the crossing breaks. They do not fix the shape of the remedy.

Several of those boundaries are already being worked on, so do not duplicate them. The MTF/RLE2 handoff is being split at its exact boundaries (decoder-composition brief, lead 6a). Lending decoded blocks instead of copying them out is queued for the i9 (bench-oracle-crossing-lend). Choosing the output origin after RLE1 is proved and is being built for its i9 test (lead 6b; docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md).

The boundary between Open construction and the emitter now has a sharp negative result, and that is where to start (lead 8; docs/journal/2026-12-05-algebra-of-computational-structures/which-word-ends-survive-reordering.md, checkers under wiring-order/). In the real decoder, Open's construction already sees each word and its destination; today the walk discovers the segment order. The obvious handoff, delivering the existing spellings through sixteen append-only queues in wiring order, is impossible, even when the emitter chooses sixteen fresh segment cuts and refactors the text freely. Wherever no available spelling straddles a gap, every exact factorization must end a word there (a compulsory end), and Open wires words by ascending final byte, so seventeen compulsory ends with strictly decreasing bytes in one segment need seventeen queues. On Wikidata there are 17,794,044 compulsory ends among 26,567,581 Open returns; every one of the 233 distinct Open blocks has more disjoint ordering conflicts than sixteen cuts can separate (the fewest, 302, on block 061); letting the producer permute its byte buckets per block still leaves the obstruction on 81 blocks; and on x4 at least 420,956 conflicts survive. Verify all of this from the note and its checkers before building on it.

The obstruction is conditional: it holds for the existing spellings, for wiring by ascending final byte, and for a consumer that reads one append-only queue per segment. It rules out ordering for free through sixteen such queues, not every cheap construction-to-emitter handoff, and the note's cost of one u32 per exceptional end prices that one scheme, not every encoding of the exceptions. Separate chats are taking each condition; yours changes exactly one and holds the other two fixed. Yours changes the consumer. Hold the existing words and the wiring order fixed. Drop the requirement that every segment be an append-only queue. Can the consumer absorb the out-of-order words locally, or choose their placement later, the way the RLE1 worker was shown to choose its output start after spelling instead of knowing it in advance (docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md)? Candidates include a few queues with an exception list, a bounded reorder window, slots reserved and filled later, or an order reconstructed locally. Charge everything: the metadata, any extra movement of bytes, and the final ordering needed for exact output and the CRC. Count on every Open block of Wikidata what each candidate costs. Leave an exact construction or an exact obstruction, with a checker.

Memory traffic is the currency in which a delivery is paid. The i9's dual-channel DDR4-2666 peaks at 42.7 GB/s and may reach about half that on random access, so at 83.88 ms it can move at most about 3.6 GB per decode, and less in practice. The copy-free crossing moved 1.10 GB, of which the 838 MB of output is mandatory. The serial copy of that output into the caller's buffer took about 48 ms in an older floor run (docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/README.md). That is a reference for that copy path, not a floor imposed by the API, and it is the next handoff the brief names. State the DRAM bytes per decode that any representation you propose adds or removes beside the time it saves; a smaller store is not by itself a result.

Any representation you propose faces two tests, and the first earns the budget for the second:
1. Supplied for free, with its delivery and expansion charged inside the clock and its footprint stated, does it keep the crossing?
2. Can the real pipeline produce it within the budget the first test earns, from information an earlier stage already encounters, without first chasing the routes it summarises? A smaller archive that still needs the walk to build it fixes only the oracle.

Do not assume that MTF's row order and the emitter's text order line up; a gather between them is part of the price. Before any timing, a representation's size on Wikidata x4 can be counted exactly.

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


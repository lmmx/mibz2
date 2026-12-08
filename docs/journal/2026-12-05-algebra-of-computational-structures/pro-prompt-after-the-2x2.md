# The 2×2 verdict and the Pro prompt it earned

6 December 2026, 23:48. The i9 2×2 came back early. This entry preserves Claude's verdict and the complete Pro prompt verbatim. The prompt is assembled from [the core](pro-prompt-core.md), with an opening written from the result.

## Owner prompt (23:48)

came back early i thinj

## Claude response

It came back at 23:17, a five-minute run against an estimate of 45. It's **VALID**: Rust and Miri both passed on the tagged commit, so your waiver held, and the control matched the earlier receipt within 1.1%. **Nothing crosses 83.88 ms.** I've verified the bundle's checksum and read the scored results myself.

| Arm (scan and construction ideal) | Median | Share of gap closed |
|---|---:|---:|
| Control | 107.50 ms | — |
| Codes and segment order | 96.12 ms | 48% |
| Destination spans | 104.32 ms | 13% |
| Both | 102.76 ms | 20% |
| **Ideal MTF/RLE2** | **89.21 ms** | **77%** |
| Real default decoder | 165.55 ms | — |

It's none of our pre-written cases exactly, and it's more interesting than any of them:
1. **The biggest lever is upstream.** Ideal MTF/RLE2 buys more than perfect knowledge about the walk.
2. **Supplying spans as well as codes makes the walk faster and the decode slower.** The walk drops to 326 ms summed, its best, but the wall is worse than with codes alone. Something besides the walk is paying for placement, starting with about 15 MB of buffer growth.
3. **The two strongest arms were never combined:** ideal MTF/RLE2 plus codes and segment order. If their gains even roughly add, the pair crosses. Whether they compose or overlap is now the key unknown.

The result is in the decoder-composition brief on master (`139d143b`). Here is the prompt, built as agreed: what's fixed and what's open, the orientation, an opening written from this result, the instruments, then the encounter principles. One complete block:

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

THE RESULT THAT OPENS THE QUESTION

The i9 has just answered a frozen experiment (recipe bench-oracle-crossing-2x2 at 8133626c; registration and rule in research/composition-probes/oracle-crossing-2x2/README.md; receipts under receipts/bench-oracle-crossing-2x2/20261206T231241Z-8133626c253d/ and the bundle oracle-crossing-2x2/run-20261206T231245Z.tar.gz on the evidence branch, `git fetch origin evidence`). Verify everything below from the bundle yourself. The run is VALID, and the commit's Rust and Miri checks passed. It held the serial Huffman scan and Open construction ideal, ran twelve paired rounds at unpinned 10 threads with 8 workers, and asked what supplied information lets the decoder cross 83.88 ms. Medians, with each arm's share of the gap from the control to 83.88 ms:
- control (scan and construction ideal, nothing supplied): 107.50 ms;
- each segment's code IDs together with the segment order: 96.12 ms, 48% of the gap. The summed walk time falls from 518 to 390 ms. Read this arm as "codes and segment order": it recovers order from supplied offsets, and code IDs alone were not tested;
- each segment's exact pre-RLE1 destination span: 104.32 ms, 13%, with about 15 MB of buffer growth costing 4.7 ms;
- both together: 102.76 ms, 20%, with a ratio interval of 0.895 to 1.052. The walk is fastest here (326 ms), yet the wall is slower than with codes and order alone;
- ideal MTF/RLE2 (the competing explanation): 89.21 ms, 77%;
- the real default decoder: 165.55 ms.

Nothing crosses. The evidence earned three contrasts:
1. An upstream stage, MTF/RLE2, made ideal, buys more than perfect knowledge about the walk.
2. Adding destination spans to codes and order makes the walk faster and the decode slower.
3. The two strongest arms, ideal MTF/RLE2 and codes and segment order, were never combined. Whether their gains compose or overlap is unknown. If they composed even roughly additively, the pair would cross.

So the question is the structure of the remaining time. What do MTF/RLE2 and the walk share or compete for: cores, caches, memory bandwidth, buffer growth, the order in which a worker touches its data? What is the smallest measurement that tells composition from overlap? Explain contrast 2 with a full account of what each arm removes, moves and adds. Then ask which paid change could deliver the effect of the strongest arm or pair. The repository's earlier attempts at MTF are recorded: the experimental MTF-fold features in frontier/ledger.tsv, and the mtf rows in frontier/dead-ends.tsv. An information-retention audit (PR #2609) found that segment order exists today only as a product of the walk, and that a paid assembly, adaptive-limit-slab-stitch-open M2, could use that order to place bytes once. M2 is registered separately and was not in this run. If the evidence says the stages themselves are the wrong units, follow that.

INSTRUMENTS: WHICH ONE TO REACH FOR

This repository has built instruments for particular kinds of uncertainty. Use them where they fit; you do not need to name them.

- **When you do not know whether a change matters to the whole decoder, use ideal parts.** Look at the real control, each ideal intervention alone, and pairs of interventions together (frontier/MODEL.md; docs/journal/2026-11-24-algorithm-level/ideal-parts/). A change can look worthless alone because another bottleneck masks it, as scanning and construction mask each other. Use the measured interaction to choose what to investigate; never add up hypothetical savings. The model protocol says when a matrix is stale.
- **When you do not know whether an exact product can pay, use an atlas budget.** Work backwards from what the consumer saves to what its constructor can afford: C_max = C_0 + E_0 − E − g (frontier/atlas/README.md). Keep three judgments separate: the exact product, the cost of acquiring it, and whether it helps the whole decoder. A paid STOP says that a constructor exceeded the budget, not that the product is useless.
- **When you do not know whether information would help, use an oracle before a constructor.** Supply the information for free in the real pipeline and measure. An oracle that does not move the clock tells you not to build its constructor. An oracle that does names what suffices, and its saving becomes the budget. The oracle's knowledge is never credited to a real constructor.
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

I've committed this prompt and the verdict to the journal as `pro-prompt-after-the-2x2.md`.

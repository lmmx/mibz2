# The reusable core of a Pro prompt

6 December 2026, 23:21. The owner's aim for every fresh Pro prompt is that it help the new session get accustomed to the repository, and understand the principles the repository is built on, not just answer a question. This is the reusable core, taken from [the encounter prompt](encounter-prompt.md), with an orientation section added, and an instruments section that teaches the session which of the repository's tools to use for which kind of uncertainty (owner, 23:23). A Pro prompt is assembled from four parts, in this order, and always sent as one complete block:

1. what is fixed and what is open;
2. this orientation;
3. the result or discrepancy that should open the question, written fresh each time;
4. the sections below: instruments, then how to enter, the turn to make, testing early, and what to leave.

````text
ORIENTATION (how this repository works)

mibz2 is a bzip2 decoder and a research programme to make it reach 10 GB/s. Its records have distinct roles:
- frontier/ holds the shared state that its many participants act on: programme claims (frontier/claims/*.toml, whose briefs carry the current leads and rules), deltas, incidents, the atlas of priced products and constructors, frontier/dead-ends.tsv, and the decoder's model (DECODER.md, MODEL.md, CAPABILITIES.md).
- docs/journal/ holds the reasoning: proofs, reviews, corrections and the owner's directions, mostly preserved verbatim.
- research/ holds the investigations, each with a frozen registration, checkers and data.
- The evidence branch holds workstation receipts from the i9, the only timing that decides anything.
- docs/site/blog/ explains the main results to outside readers, and is the quickest way in.

Work proceeds by independent participants who choose their own questions, freeze their rules before data, and leave results others can pick up. A finding becomes a lead in a programme brief; a lead becomes an investigation; an investigation ends in a receipt, a proof, or an obstruction stated exactly. Read docs/journal/2026-11-24-algorithm-level/essence.md for what the project is looking for, and docs/journal/2026-12-05-algebra-of-computational-structures/methods-toolkit.md for the methods it has developed. The prior-attempt rule exists because the project has repeatedly re-derived its own earlier work under new names: search by operation before calling anything new.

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

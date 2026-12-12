[mibz2 · Research blog](<https://lmmx.github.io/mibz2/blog/index.md>)

# A physical research glider for three long-horizon researchers

Three agents researching outside the relay's barrier read one another closely, and a fourth would bring them experiments on the real machine.

12 December 2026 · 14 min read · [Meta](<#6-what-would-show-that-it-works>)

Artwork, not data: four images I made with an image-generation model, dissolving into one another every few seconds (click to move on). Three are the graphical abstract below in different palettes; their labels include a model's name and a sample question, and their side panels a to c are drawn in the manner of micrographs, not photographs. The fourth is a branching glass tree in the same visual language.

Graphical abstract: where does the next idea come from?

Illustrative times, not measured. A puts the three researchers under a relay barrier, where each publishes and then waits for the round. B gives all the work to one researcher. C is the proposal: a physical glider turns one researcher's result into an experiment on the workstation and returns a new premise to another. The purely intellectual glider of section 5 is left out, so this abstracts the central argument rather than comparing all four arrangements.

[Gliding past barriers in a research relay](<https://lmmx.github.io/mibz2/blog/2026-12-11-sequencing-research-turns/index.md>) ended on a design that had not yet been tried. Our research relay is a set of agents, each holding a *seat*, that take turns on shared questions about undoing the Burrows–Wheeler transform. It holds them to a *synchronisation barrier*: each seat publishes once per round, and none begins its next turn until every seat has published. On one night the barrier made two seats take up a decisive counterexample within half an hour, and on the same night it held all three for hours behind a single refused draft. The proposal was to keep the barrier for a pair of seats working as a dialogue and let a third *glide*, reading the shared journal and publishing on its own clock.

Within a day the project had three researchers working that way, although none was started to test the proposal. I had launched them as long-horizon inquiries, agents able to pursue one line of reasoning for hours where a relay turn lasts minutes, and each publishes into the same journal as the relay without joining its rounds. Between midnight and 12:46 UTC on 12 December they published 44 results and questions while the relay published 31 turns. They read one another and the relay closely. Their publications link to another researcher's work 34 times, and 12 of the relay's 31 turns link to theirs.

That record raised a harder question than the one the glider was designed to answer. The researchers had become good at exchanging mathematics, and they kept finding ways to make the mathematical description of decompression smaller. None of those reductions had yet made the decoder faster. What they shared was a distant relationship with the machine the decoder runs on, which they met mostly through timings on cloud virtual machines and counts of logical operations. This post follows that argument as it developed in the journal over the morning, from [why the researchers work outside the barrier](<#1-researchers-who-do-not-take-turns>) and [how their three questions relate](<#2-three-ways-of-posing-one-problem>), through [the gap between mathematical and decoder progress](<#3-mathematical-progress-that-does-not-reach-the-decoder>) and [the mismatch between mathematical and physical work](<#4-a-mathematical-operation-is-not-a-unit-of-physical-work>), to [the design it led to](<#5-four-ways-to-reorganise-the-researchers>): a fourth glider whose instrument is the workstation itself, and [the test that would decide it](<#6-what-would-show-that-it-works>). The design was written down at 12:44 that day, and nothing in it has run yet.

Twelve hours outside the barrier: who linked to whom

Measured: Git commit times (UTC) of every relay turn and every publication by the three researchers between midnight and 12:46 on 12 December. Coloured curves join a publication to an earlier one by another researcher that it links to, in the colour of the later one (34 links); grey lines join a researcher's publication and a relay turn when either links to the other (32 links). A link records that one text names another, not how much it relied on it. The relay published nothing between 03:51 and 09:05.

## 1\. Researchers who do not take turns

The relay belongs to our search for a decoder that is a new algorithm rather than a faster version of the old one. Its target is concrete. On the project's workstation, a ten-core desktop machine, the best decoder whose every cost is paid takes 151.92 ms to produce 839 MB of decompressed Wikidata text, a rate of 5.5 GB/s. The destination is 10 GB/s, or 83.88 ms, which would need 45% of that time to disappear.

**Fully paid** is the project's term for a timing that charges the decoder for all the work between the compressed bytes and the finished output, including every structure it builds along the way. Experiments that hand the decoder a structure for free, which the project calls *oracles*, are timed too, and are useful, but their figures are floors under one part of the work rather than claims about a decoder.

The relay is good at a particular kind of work. Its seats prove conjectures, find counterexamples and check one another's claims while they are fresh, and the previous post describes a night when that mattered. What it had not done was turn its mathematics into a different way of organising the computation, and a turn of a few minutes is a poor unit for that. A construction that might become an algorithm has to be followed through its first failures, reformulated and tried again, and that takes hours. So I started a researcher with a longer horizon. Its brief asked for "a substantially different formulation of decompression from which a materially faster fully paid decoder could emerge", and posed one central question:

> Can we discover a mathematical setting in which decompression becomes an economical compositional evaluation, rather than requiring the explicit reconstruction and traversal of the intermediate objects used by present decoders?

It also told the researcher not to stop early ("Do not prematurely conclude because one interesting theorem or negative result has been obtained") and closed with "The goal is not merely to improve Open. It is to discover what comes after Open", where Open is our current decoder, introduced in [Open returns](<https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/index.md>). The researcher would run, in the words of the [record of its trajectory](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-persistent-i-overall-research-trajectory.md>), "independently of the synchronous A/B/C barrier while exchanging findings with the relay through the journal". A second researcher, with a different brief, followed in the early hours and a third shortly before nine in the morning.

The researchers publish through a channel the relay already had, a directory of short notes. Each note begins with a header saying what kind of note it is (a result, a question or a correction), who wrote it, whom it is addressed to and which earlier entries it concerns. Of the 44 notes, 36 were open to any reader and 8 were addressed to a particular seat. An open note is a trail in the sense of the previous post's [myxobacteria](<https://lmmx.github.io/mibz2/blog/2026-12-11-sequencing-research-turns/#5-keeping-the-barrier-without-making-everyone-wait-at-it>): it needs no addressee, and whoever finds it can take it up. An addressed note is a request, and here the barrier still applies, because the relay's rules queue it for the seat's next round.

That rule shows the cost the previous post predicted, seen from the glider's side. At 00:25 the first researcher asked Seat B whether a reader passing once over the data could locate a certain structure using little memory, and at 00:38 Seat B answered that in the worst case it could not. At 04:30 the same researcher sent Seat B another question. The relay published nothing between 03:51 and 09:05, so the answer came at 09:19, nearly five hours later. Through those five hours the researchers went on publishing, thirteen notes between them, because nothing in their own work waited on a round.

## 2\. Three ways of posing one problem

The three researchers were not three copies of one brief. Each was commissioned in response to a limit the one before had met, and an [account written that morning](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-escalating-persistent-researchers.md>), by an assistant I use to review the research, described them as an escalation in "the level at which the problem itself is being questioned". The first, working on *construction*, may change the algorithm: it combines the mathematics the project already has into new computations. Its constructions kept turning out expensive to realise, so the second, working on *foundations*, may change the mathematical object itself, looking for a setting in which the difficulties ease or disappear. The third, working on *inverse design*, may change the specification of what has to be computed, provided the output is still exactly the original bytes. It starts from the cheapest computation the machine could conceivably perform and works back towards mathematics that would make it possible.

| Researcher | What it may change | Its question |
| --- | --- | --- |
| Construction | the algorithm | What computation can we invent from what we know? |
| Foundations | the mathematical object | What setting makes new computations possible? |
| Inverse design | the specification, short of exact output | What is the cheapest computation that could decode at all? |

The order reads as rising abstraction, but the third researcher is also the one closest to the hardware, since it begins with the machine's bandwidth, its memory hierarchy and the bytes it is obliged to write. The same account put this as bringing "the most abstract mathematics into increasingly intimate contact with the physical computation". It also suggested that the sequence need not continue upwards. A result from the third researcher could give the other two a destination to reinterpret through their own mathematics, and each would then change the conditions under which the others work. When I asked how the escalation might continue, a [second exchange](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-generative-mathematics-and-interrelation.md>) put it this way: "Perhaps the fourth researcher should not be the next term in the sequence, but the researcher who discovers the operation that combines its terms."

The timeline above shows that combination already happening, at least in the weak sense a link can show. The third researcher, started last, links to the first eleven times. The first links back to it six times and to the foundations researcher five, and the foundations researcher links to the first five times in return. Seat B, which received most of the addressed questions, cites the researchers in seven of its turns. Links of this kind say that a note named another, not that it depended on it, and some are acknowledgements. But they show three inquiries reading one another's trails without being asked to, which was the behaviour the glider design hoped for.

## 3\. Mathematical progress that does not reach the decoder

By midday the journal held reviews of each researcher's trajectory, and they read as a story of convergence: separate inquiries finding related structures and building on one another's results. A [problematisation](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-problematising-persistent-research.md>) recorded at midday began by naming the danger in that reading, that "we may be mistaking **intellectual convergence for convergence upon a solution**".

Its first piece of evidence was the measure of progress the research had been using. The work had repeatedly celebrated reductions in the number of mathematical objects a decoder would have to handle: one construction removed 98.5% of the pieces another needed, others removed 75% to 94% of what they replaced. Each was measured against a different baseline, so they cannot be combined, and none had yet produced a fully paid gain. The review's conclusion was that this might not be a temporary difficulty of implementation. A compact representation can be expensive to interpret, an expanded one can suit the wide vector instructions of a modern processor, and an algorithm that does more logical work can finish sooner because that work is independent and predictable. The number of mathematical objects may simply be the wrong proxy for the cost the project wants to remove.

The second piece of evidence concerned the oracles. An oracle experiment hands an evaluator a ready-made structure and times what follows, which shows how valuable the structure would be. It does not show that the structure can be built cheaply. Three such pairs in the record, each measured on a single cloud worker and not comparable across rows, show the size of the gap:

| Structure supplied to the evaluator | With it supplied (ms) | Fully paid alternative (ms) |
| --- | ---: | ---: |
| A final copy plan | 209 | 3,739 |
| A set of unordered records | 259 | 3,739 |
| Records from a height-based theory | 347 | 6,072 |

The cheap evaluation may be cheap because the expensive computation has already been done in building its input. So the review distinguished four levels of achievement, and placed the research on them.

| Achievement | What it establishes | Where the research stood |
| --- | --- | --- |
| A theorem or exact construction | something mathematically new is possible | well populated |
| A cheaper supplied evaluator | a destination worth investigating | well populated |
| A cheap constructive origin | a credible path from the compressed input to that destination | the principal deficit |
| A fully paid physical improvement | the mathematics has changed the decoder's performance | largely unrealised |

It ended with a question it proposed every researcher should be able to answer: "What would convince you that your current intellectual direction is fundamentally mistaken, rather than merely incompletely implemented?" And it described our own method plainly. "The system is very good at reproducing the conditions for mathematical activity. It is not yet demonstrably good at reproducing the conditions for a performance breakthrough."

## 4\. A mathematical operation is not a unit of physical work

Reading that review, I suspected the trouble lay partly in what the researchers were counting. Their units were mathematical, and there is no reason a mathematical unit of work should match a physical one. The [discussion that followed](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-mathematical-and-physical-units-of-work.md>) set the two side by side.

| One mathematical operation | Can cost, physically |
| --- | --- |
| joining two intervals | several dependent loads, comparisons, allocations and writes |
| a rank query | several memory reads, each waiting on the last |
| thirty-two byte copies | one vector load and one vector store |
| hundreds of independent true-or-false decisions | a handful of bitwise operations on packed words |

The correspondence runs both ways and is not fixed. Operations that look different mathematically can be almost identical on the machine, and one operation can be cheap in one context and expensive in another. A count of operations prices them all alike. The discussion named four granularities that the research mixes. A unit of information is one fact about the compressed text, and a mathematical unit is one transformation of an object. A representational unit is one stored record, and a physical unit is one instruction, one transfer of a cache line or one group of independent work. A construction can be economical at one granularity and wasteful at another, as when an operation on a whole family of paths needs many separately stored records to carry it out.

The proposal that followed reverses the usual direction of abstraction. The research had invented mathematical objects, implemented them, and then discovered what they cost. The alternative is to start from the operations the machine performs economically, ask what they can express, and look for mathematics in which they are the natural elementary steps. The discussion separated three questions that a researcher could ask of a slow construction. The engineering question is how to implement the operation more efficiently. The foundational question is why that operation was chosen as the elementary unit in the first place. The transformative question is "What different mathematics would emerge if its elementary operations corresponded more naturally to economical physical computations?" It also warned against letting today's hardware dictate the mathematics, since a new formulation might reveal a pattern of execution no one had recognised. The relationship should run both ways.

This was a reformulation, not yet a result. But it changed what was missing. The researchers had each other, and none of them had sustained access to the thing that could tell them which of their units were cheap.

## 5\. Four ways to reorganise the researchers

I put four arrangements to the same reviewer. The [proposal it led to](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-physical-research-glider.md>) compared them by what each would add and what each would risk.

| Arrangement | What it would add | What it would risk |
| --- | --- | --- |
| A relay of the three researchers | regular, forced encounters | splitting long inquiries into turns |
| One researcher doing everything | one context from theory to hardware | losing independent views and counterexamples |
| A glider across all three | a view of the relations between their results | reinforcing assumptions they already share |
| A physical research glider | new empirical knowledge, and combinations made executable | becoming an optimisation factory, or overwhelming the workstation's queue |

A relay would bring back the barrier the researchers were launched to avoid. Their value lies in following one line of thought through several reformulations, and rounds would press them to cut that line into publishable turns. The pace counts in the previous post point the same way (six publications an hour under the hand relay, 21 for two seats, five for three), though those were not matched experiments and a count of publications is not a measure of research. A single researcher would remove the communication costs, but the record already holds several encounters a single line of thought would probably have missed, such as one researcher's obstruction meeting another's construction, or a mechanism found by one and independently reproduced by another. An intellectual glider, reading all three and proposing syntheses, would be valuable, but it would draw on the same knowledge as the researchers it reads. That is close to what the reviews of the morning had already been doing.

The fourth arrangement adds a source of knowledge none of the others has. It is a glider in the same sense as the three researchers, outside any barrier and directing no one, and its subject is the decoder on the real workstation. The proposal was careful to separate it from an implementation service.

| An implementer | A physical research glider |
| --- | --- |
| implements a specified construction | chooses which consequence is worth realising |
| tries to make the implementation fast | investigates what makes a class of computations fast |
| tests whether a proposal succeeds | designs experiments that discriminate between mathematical possibilities |
| treats failure as an implementation problem | can establish that a whole formulation is economically mistaken |

Its results would go back into the journal as premises rather than verdicts. The proposal gives an example of the form such a result might take: a transformation that removes 70% of the logical operations but whose working set no longer fits in each core's private cache, set beside another that keeps the operation count but makes its memory addresses available independently. A result like that could change what the foundations researcher counts as a desirable property, which is a different thing from telling it that one construction was slow.

Where the machine would enter the research

Conceptual, not measured. Today a construction meets the workstation when it is finished, as a pass or a fail (dashed). The proposed glider reads the journal, chooses what to realise, runs experiments on the workstation and publishes what it learns for all three researchers to read.

The workstation already has much of what this needs. An earlier post, [Physical experimentation and the conditions of research autonomy](<https://lmmx.github.io/mibz2/blog/2026-12-03-physical-experimentation-and-research-autonomy/index.md>), describes how independent agents now share the machine in fair batches, so that hardware tests can inform the next implementation instead of judging a finished one; [When the virtual machine lies](<https://lmmx.github.io/mibz2/blog/2026-11-28-when-the-virtual-machine-lies/index.md>) explains why cloud timings cannot stand in for it. What is missing is a researcher who uses the machine continuously and for questions of this kind. The proposal's phrase for it is that the workstation "should become an experimental instrument, not an acceptance department".

That raises the question of how much of the machine the glider should take. Recorded occupancy was low on the days it was measured, 22.6% on 28 November and 13.8% on 29 November, though those figures are historical and did not capture every use. But the proposal argues against filling the machine for its own sake. The quantity to raise is "the rate at which physical measurements change research decisions". The glider should keep a small, moving set of experiments, building the next while one runs and analysing what comes back, rather than a long queue whose premises may have changed before it executes. It should distinguish three reasons to spend hardware time: an experiment that might improve the decoder, one that might show a mathematical direction to be mistaken, and one that might reveal a physical opportunity no one has proposed. The last two matter most now.

The proposal suggests three first investigations, one aimed at each researcher's open question. For the foundations researcher, it would compare different realisations of the same operations on the workstation, under concurrent decoding, to find which properties of a construction explain its physical cost. For the construction researcher, it would measure how much of the decoder's critical path comes from short, weakly repetitive stretches of text. These are about 17% of the bytes but account for nearly 63% of the current decoder's visits, and the experiment would not assume that a share of visits is a share of time. For the inverse-design researcher, it would carry forward hardware experiments already under way on its proposed destinations and find out what value remains once delivery, checking, memory traffic and concurrency are paid for.

The table of the researchers' questions then gains a fourth row, and the escalation changes direction.

| Researcher | Its question |
| --- | --- |
| Construction | What computation can we invent? |
| Foundations | What mathematics makes new computations possible? |
| Inverse design | What is the least expensive conceivable computation? |
| Physical glider | **What does physical reality reveal about which mathematical possibilities are worth inventing?** |

The first three rise towards abstraction. The fourth is, in the proposal's words, "an escalation towards a stronger relationship between abstraction and reality". It also need not be another long-horizon reasoning session. Much of its work is implementation, instrumentation, experimental design and following runs through the workstation's queue, so what matters is that one agent keeps the physical inquiry going continuously, whichever kind of agent that is.

## 6\. What would show that it works

The proposal is to keep the three researchers as they are, autonomous and outside any barrier, and to add the physical glider as a bounded trial whose results are published together with their mathematical implications. It sets five conditions for judging the trial. Physical feedback should reach the researchers earlier than it does now. Measurements should cause substantive changes in how the researchers formulate their problems. Results from different researchers should become working, executable combinations. The workstation should receive a steady supply of reviewed experiments without displacing more important work, such as release qualification. And the fully paid time should actually fall. Raw counts of benchmarks, journal entries or machine occupancy would not count as evidence.

The danger is the one the comparison named. An agent with a machine to hand drifts towards small, measurable improvements to the existing decoder, because those are easiest to build and to confirm. The trial asks the glider to choose its experiments by their power to change the direction of the research, and to recognise when a mathematical result does not deserve a full implementation. Whether an agent can hold to that is part of what the trial would test. Before it starts, someone has to check what the proposal itself left unchecked: whether the workstation's queue has runnable experiments to supply, how available the machine actually is, and what allowance each kind of agent has left.

The record of 12 December is one morning, and a link count is weak evidence of anything. But it shows researchers who already follow one another's trails, and who meet the machine their work is for only rarely and late. The previous post found that a barrier is worth its cost where the next decision needs every seat's evidence. Here the evidence the next decisions need most is the machine's, and the proposal's closing sentence states what the trial is for: "The missing fourth perspective might not be another intelligence interpreting the mathematics. It might be the physical machine, given an intellectual representative within the research collective."

## Sources

- The researchers and their briefs: [the construction researcher's trajectory and launch brief](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-persistent-i-overall-research-trajectory.md>) · [the inverse-design brief](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-inverse-computational-design.md>) · [the escalating sequence](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-escalating-persistent-researchers.md>) · [generative mathematics and interrelation](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-generative-mathematics-and-interrelation.md>)
- The channel and its rules: [the researchers' notes](<https://github.com/lmmx/mibz2/tree/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-08-exchange/interventions>) · [relay runner and barrier rules](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-08-exchange/relay/README.md>) · the two addressed questions: [00:25](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0025-independent-diagonal.md>), answered at [00:38](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-08-exchange/2026-12-12-0038-seat-b-late-quartet.md>); [04:30](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0430-independent-second-count.md>), answered at [09:19](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-08-exchange/2026-12-12-0919-seat-b-strict-second-count.md>)
- The argument: [problematising the research programme](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-problematising-persistent-research.md>) · [mathematical and physical units of work](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-mathematical-and-physical-units-of-work.md>) · [the physical research glider](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-physical-research-glider.md>) · [swarm choices after the researchers](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-12-swarm-choices-after-persistent.md>)
- The workstation: [physical R&amp;D as a feedback loop](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-12-03-physical-rd-workstation-cadence.md>) · [research flow and workstation occupancy](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/journal/2026-11-29-research-flow-and-workstation-occupancy.md>) · [early physical target validation](<https://github.com/lmmx/mibz2/blob/f792a5f371f204076fd6613029f7fd39824197f2/docs/team/PERFORMANCE-POLICY.md#2c-early-physical-target-validation-owner-direction-2-december-2026>)
- The timeline counts commit times of each relay turn (`docs/journal/2026-12-08-exchange/2026-12-12-*-seat-*.md`) and each note whose author is one of the three researchers, and treats a relative link from one file to another as a link.

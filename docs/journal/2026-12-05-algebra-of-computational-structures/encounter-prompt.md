# The encounter prompt

6 December 2026, 21:16. The owner relayed an exchange with Dot. In it, Dot argued that the goal-specification prompt used the project's machinery for judging ideas better than its machinery for making them, and gave Claude principles for setting up the inquiry, for the Grothendieckian turn, and one bet. Claude wrote a prompt from those principles for a fresh ChatGPT Pro chat. The owner's message and Claude's response are preserved verbatim.

## Owner prompt (21:16)

Dot said:

Yes. I found an important distinction in the journal: **the prompt uses the machinery for judging ideas better than it uses the machinery for making ideas.**

Your readings are close. The **ideal-parts matrix** asks what a perfect shortcut would buy, *alone and alongside another perfect shortcut*. The second part matters: a gain can be mostly invisible until its partner improves. The **hybrid model** isn’t the real machine itself; it’s the measured account of how the parts mask or amplify one another on a particular machine and decoder plan. The repo already has a rule for when that account goes stale, so Pro needn’t invent one. [Model protocol](https://github.com/lmmx/mibz2/blob/master/frontier/MODEL.md)

Three moves I’d actually borrow:

1. **Make the records meet, not just line them up.** The research-conditions machinery looks for tensions: a fast consumer with a ruinous build; an old obstruction beside a new exact operation; a gain hidden behind a second bottleneck. In the journal’s best example, a prebuilt table took Rust-source consumption from **68 to 28 ms** on a VM, but cost **1,470 ms** to build. Meeting FM-index interval arithmetic changed the question from “can we build this table faster?” to “which shortcuts are cheap to *discover and consume together*?” That’s the part of the stigmergic idea I’d use here: the traces suggest the next question, rather than the prompt prescribing it. [How that encounter happened](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems.md#2-how-a-new-problem-actually-forms-transport-compressibility)

2. **Ask what the next stage can forget.** The prompt asks what each station receives. Go one further: what does it *need*? The journal has two paths with the same endpoint and emitted word but different intermediate rows. That difference matters if you need to split a path at an arbitrary row; it doesn’t matter for emission alone. Applied here: does the worker need the complete row-addressed shortcut directory, or only enough to start, emit and join its pieces exactly? That may change the object we build, instead of making the existing object cheaper. [Algebra of forgetting](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/algebra-of-forgetting.md)

3. **Give a failed idea a price tag, not a funeral.** The atlas already works backwards from a consumer win to a budget: how much construction can that win afford? A paid STOP tells you this constructor exceeded the budget, not that the exact product is useless. Reopen it only when something material changes: the input already supplies part of it, another operation removes the need to materialise it, or a different consumer can use it. The local budget still needs a whole-decoder check. [Atlas valuation rules](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/README.md)

If you send Pro one more thought, I’d send only this:

> Don’t just price the operations in the current design. Find one place where two existing records, read together, change **what needs to be computed**. Try carrying an exact construction from one into the other. If it travels, show which intermediate disappears. If it doesn’t, identify the first missing fact or operation. That is a candidate for the next research question.

That’s the [condensation-through-displacement test](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/condensation-through-displacement.md) in practice. It asks for something the earlier work makes possible, not a more complete account of the earlier work.

and then:

There’s another seam here: how the repo learns when two useful ideas stop being useful together. I’ll dig into that and the places it has already changed what gets built.

The next thing I found is better than “look for a faster stage”: **make the boundary itself a variable.**

The repo already has a lovely example. Feeding MTF’s runs straight into construction looked like it should save a buffer. It was *slower*: the two loops fought over registers. The better design was neither “fuse everything” nor “build the whole intermediate.” It kept the loops separate and passed **2 KiB batches** between them, with a guard zone that let the consumer write without repeatedly checking the boundary. That’s a third design. For the narrow runs, I’d ask the same kind of question: between *chase each row* and *build a directory for the whole block*, is there a small batch that can be reordered, consumed and discarded while it’s still hot? That’s a question to test, not a claim that batching will win. [The MTF handoff](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-11-27-stages-built-to-fit-together.md#5-feeding-construction-without-a-megabyte-buffer)

There’s a second trick in the same record: **a saving can come back as a bill in the next stage.** Dropping dictionary deduplication saved 5.5 ms in construction, but the dictionary got 73% larger and the walk gave the time back. So when Pro prices a change, I’d ask it to name the *new work or larger working set* it hands to its neighbour. This is stronger than “include acquisition”: it catches changes that make one measurement look better by changing what another stage has to touch. [The dictionary trade](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-11-27-stages-built-to-fit-together.md#4-a-fixed-size-middle-for-construction)

And there’s a way to use the swarm principle **inside a single investigation**. Leave a failed construction in a form someone can actually pick up: its exact input, the boundary at which it failed, and the one condition that would make it worth revisiting. The November audit does that unusually well. It separates combinatorial bounds from timing estimates and identifies the missing MTF/RLE2 term that made its proposed blind test impossible. That’s more useful than either a blanket STOP or a claim that it predicted 13 results. [Carbon Depth audit](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-20-carbon-depth-audit.md)

My pick for the fresh chat: **don’t assume what crosses the boundary, or how much has to cross at once.** That’s the common move behind the small run buffer, output kept in pieces, and the question of whether the residual can move in a different order. It gives the mathematics somewhere concrete to intervene: invent a handoff that makes work on *both* sides cheaper, then price the pair.

I read the two December 6 BWT posts alongside *Letting go* IV–V, the cache-slab work and the physical-experimentation piece. The deeper move I see is this: **don’t inherit the previous investigation’s object just because you inherit its result.**

The [composition post](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-06-derived-bwts-compose.md) proves that, *if you have the parent column and its spelling dictionary*, the next question can live inside the parent. It doesn’t require the decoder to build the parent column as a table. The [paid composition probe](https://github.com/lmmx/mibz2/pull/2589) goes further: deeper derivations barely help if you start by materialising the old runs and eliminating them one piece at a time. **Keep the composition law; stop taking that acquisition route for granted.**

Now put that beside your [cache-slab post](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-02-cutting-the-bwt-into-cache-sized-slabs.md). It gives a way to choose boundaries so that more of a permutation’s steps stay local. A context cut groups rows by *what they spell*. A slab cut groups them by *where their work can stay hot*. Why should those be the same cut? That’s the encounter I’d actually pursue: **can the logical word structure stay the same while we change the physical order in which a worker acquires and uses it?** The slab theorem doesn’t settle that, and its optimiser wasn’t a decoder speed test. It gives us a second geometry to work with.

I’d price that with a twist on your oracle matrix. Give the decoder the **same exact small set of jumps and bytes** in two forms: ordinary row order and a slab-local form. Hold the logical shortcuts fixed. Charge entry, exit and output ordering in both. If the local form doesn’t win even with free preparation, don’t build its constructor. If it does, the difference gives you a budget for getting that locality. Then ask whether the *existing* run pass can supply enough of it in small batches, rather than buying a full sort or building another global table. I haven’t established that this exact comparison isn’t already in the atlas; the prior-attempt search is the first step, not a footnote.

That would use the hardware the way you describe in [Physical experimentation and the conditions of research autonomy](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-03-physical-experimentation-and-research-autonomy.md): **ask silicon a small question while the design can still change**, rather than sending it a finished candidate for judgment.

I checked my own slab suggestion against the repo, and it changed my mind. [#2353](https://github.com/lmmx/mibz2/pull/2353) already put locality and two-step shortcuts together: making more steps stay local could make the shortcuts *less* useful, because taking one skips a row that also had a shortcut. [#2365](https://github.com/lmmx/mibz2/pull/2365) goes further: the same counts of moves between slabs can hide very different cache behaviour. And [#2379](https://github.com/lmmx/mibz2/pull/2379) found scoped gains by batching the walk and spelling its output in cycle order, without pretending the walk had vanished. **That’s the voice I’d give the prompt:** the repo has a memory, and that memory changes the next question. Not just a clever new thing to try.

I’d give it this as a standalone prompt. The earlier brief becomes evidence it can use, not an agenda it has to execute:

> Work in `lmmx/mibz2` at a pinned revision. The destination is the whole-decoder target in `frontier/DECODER.md`, not a faster walk, a smaller table, or another useful result that never changes the decoder. Read the consolidated goal-specification brief, the November formulation and its later corrections. Take the target and the measurement contract seriously. Do not take the present decomposition of the decoder as given.
>
> Start where the evidence disagrees with an attractive story. Look for an exact construction that works but costs too much to acquire, an improvement whose benefit vanishes in composition, or an obstruction that disappears when you change what the next operation actually needs. Follow the records to their code, receipts and counterexamples. Search by the operation with `frontier.py evidence` and the atlas before calling an idea new. Recover only as much of the old argument as you need to make a different move.
>
> Here is one example of how to read the repo, not a direction to take. The cache-slab result made locality look like a useful objective. #2353 showed that a more local arrangement can consume fewer of its two-step shortcuts: those shortcuts skip their own opportunities. #2365 showed that two arrangements with the same crossing counts can have very different reuse in time. #2379 found a different seam, between chasing and spelling, and used batches to keep the latter hot. Don’t average these into a verdict on locality. Ask what each experiment held fixed, what it allowed to change, and what became possible when a different boundary was chosen. Then look for a comparable encounter of your own.
>
> I want a construction or a precise obstruction that arises from bringing work into contact which was not originally meant to work together. Carry an exact operation into a different part of the decoder or a genuinely different representation. Find the smallest contract under which it still works: what is already known, what must be preserved, what can be forgotten, and what must still be discovered. If the transfer fails, find the smallest example that exposes why. If it works, show what old object the decoder no longer needs to construct, store, or revisit. Do not count a cheaper copy of that object as having removed it.
>
> Put the promising case under pressure early. Before building a full path, separate what could pay from what the current constructor happens to cost. Use the ideal-parts evidence to ask what changes alone and what only pays together. Charge the interface, output order, and added work at neighbouring stages. If you use a cost model, keep at least one comparable result genuinely unseen until the prediction is frozen. If the records don’t let you price the distinction that decides the idea, identify the smallest exact experiment that would. Give it a reason to come back negative. Don’t use the experiment to bless an idea you’ve already committed to.
>
> The point is not to cover these examples or reconcile all the journal’s mathematics. It is to find the rearrangement of the problem that the existing work has made possible but hasn’t yet forced us to see. It may put the opportunity in a different station. It may make two stations the wrong units. Follow it if you can prove or test the consequences. Leave the result, or the obstruction, in a form that someone who never read this chat can put to work somewhere else.

I said: 

yes and what about the readings i did in deleuze and guattari that led me to a nuanced approach to how the swarm worked, and what this entails when prompting for a new idea formation process. plateaus, encounters, etc. we dont need to name them so much as what they entail, the principles

it said:

Yes. The last prompt still made it sound as if an investigator reads the repo, has an insight, and delivers *the* answer. Your reading changes the conditions under which the insight can happen. I’d carry over four things from [your working account](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md) and [Letting go V](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea.md):

- **Enter in the middle.** A proof, a failed run, a mismatch between two accounts, and a strange code path are all legitimate entry points. The journal is a map you can enter at different places, not a syllabus you have to reproduce before thinking.
- **An encounter should change what one of the things can do.** A theorem and a benchmark aren’t connected just because both mention locality. They meet when the theorem supplies a test the benchmark didn’t have, or the benchmark exposes a hypothesis the theorem would need to travel. Keep the difference between them; don’t rush to make them speak one language.
- **Sustain a productive tension without forcing a climax.** This is the plateau move. If an exact construction and a physical STOP keep opening questions for one another, stay there long enough to find the hinge. Don’t force a grand synthesis, but don’t spin up five new projects either. A bounded investigation can leave behind something that keeps working after it ends. An archive alone isn’t the plateau; the continuing exchange is.
- **Let a failed route change the question, not just end the attempt.** Preserve what broke and under which conditions. Carry the part that still works into a different setting. A STOP on a prebuilt table’s constructor needn’t kill the identity it used; the identity might survive precisely by making the table unnecessary.

The fresh chat itself is part of that method: **forget the organising story, keep the traces that let you think again.** Pro shouldn’t imitate a swarm by writing three personas that all share its framing. It can do the useful analogue: let different kinds of evidence resist one another before it decides what the problem is.

I’d replace the opening research-method paragraphs of the prompt with this, rather than bolt on another checklist:

> Enter the work at a live discrepancy, not at the beginning of its history. You can start with a proof that works, a measurement that refuses the explanation given for it, or a small operation whose consequences were never followed. Keep the records independent long enough to see what each can make the others do. Don’t connect them because they use the same words. Carry something exact across: a construction, a counterexample, a way of cutting the problem, a measurement that can distinguish two explanations. Let the receiving problem alter it.
>
> Stay with a productive difficulty rather than trying to unify the field or jump to an implementation. If the difficulty moves, move with it. A failed route isn’t a reason to retry unchanged, nor a reason to throw away everything it disclosed. Keep the exact condition that blocked it and see whether another representation or another use changes that condition. The existing decoder, the old research divisions and even the question I’ve given you can change shape. The correctness and measurement contract cannot.
>
> You don’t have to deliver a final theory. But leave something that can act outside this investigation: an operation another result can use, a counterexample that rules out a real choice, or an experiment whose two possible answers lead to different work. It should still be useful to someone who arrives from a different part of the repository and has never read this conversation.

(then i told it not to write prompts, claude will do that just give claude principles)

Right. Claude writes the prompt; I’m giving Claude principles, not another draft. Its toolkit covers how to invent and test constructions. I’d add these principles for **how to set up the inquiry itself**:

- **A map, not a syllabus.** The toolkit should give Pro good places to enter, not twenty methods to demonstrate. Start where evidence is pulling in different directions. Let the first real finding decide what to read next.
- **An encounter changes the question.** Don’t ask for connections across repos. Ask whether a proof, a counterexample or a measurement can do work in a setting it wasn’t made for. Keep the differences between those settings visible; that’s often where the discovery is.
- **A plateau is sustained work, not a demand for a climax.** Let Pro stay with a fertile difficulty long enough for it to change shape. A result can be complete and useful without resolving 10 GB/s or unifying the field. That’s different from leaving a vague trail of possibilities.
- **Let evidence exert pressure without issuing orders.** A STOP plus a cheap consumer makes acquisition interesting; it doesn’t assign Pro to fix that constructor. It could change the consumer, remove the object, or show that a different use is the one worth pursuing. The signal should lose force once the discrepancy is explained.
- **Freshness means selective forgetting.** Carry over the proofs, receipts, exact failures and constraints. Don’t carry over the old chat’s plot about what they were all leading to. And don’t make the fresh chat forget so much that it rediscovers November.

The distinction I’d want Claude to hold onto: **give Pro the conditions for forming a question, not a more elaborate list of questions.** Keep the proof and measurement standards firm. Let what counts as the problem stay open.

i said 

> ok cool. and what about grothendieckian turns…

The principles we just discussed are about **how a question forms**. The Grothendieckian turn is about **changing what kind of thing the question is about** once you’ve found a difficulty worth staying with.

For Claude, I’d give three principles:

- **Change the object, not just the notation.** The derived-BWT result is the example I’d point to. Instead of treating each return as a special jump in the original permutation, it treats the words between visits as letters of a new text. Now a whole return system is an ordinary BWT again. That buys something: you can derive again in the new alphabet and prove when it agrees with cutting the original at a longer context.
- **Ask what the answer is relative to.** “How much information does a path need?” is too broad. If you only need to emit it, its word may suffice. If you must split it and recover the original row at the cut, the same word is not enough. Changing the required operation changes what the object must retain. That’s a way to invent a representation, not decorate one.
- **Demand a consequence that earns the abstraction.** At least one old result should become easier to see, and at least one new question should become answerable or one tempting claim should fail for a precise reason. If the framework merely gives Open, Cells and derived BWT a common name, it hasn’t done the work. And if it proves exactness but says nothing about acquisition cost, keep the theorem and don’t claim the speedup.

I wouldn’t tell Claude to make Pro *sound* Grothendieckian. Give Pro permission to replace the problem with one in which the hard step becomes a consequence of the definitions. Then make it show us what became easy, and what stubbornly didn’t.

I said “…dont be coy”

My bet: **stop taking the BWT as a compulsory intermediate.** Not “find a better way to walk it,” and not “find a category that contains all our walks.” Ask what the Huffman-decoded stream could produce *instead* that is already closer to ordered, checksummed output.

The concrete mathematical object I’d try is an **unfinished piece of decoding**: it carries exact bytes or a compact spelling, plus just enough information about where it belongs and what its neighbours must supply. Ask whether two such pieces can be joined without constructing the row-by-row route between them. The repo already knows how to compose the RLE1 and CRC effects of pieces whose order is known. The hard part is earlier: can you determine **which pieces meet, and in what order**, from information the front end has already seen? I don’t know if that works. If the order can only be recovered by doing the old walk or an equally costly gather, that’s the obstruction to prove.

That’s the Grothendieckian turn I’d actually bet on: **make composition of partial decodings the primary operation, and see whether inversion falls out of it.** The payoff would be an intermediate the decoder never has to build, not a more elegant description of the one it already builds.

## Claude response

Here's the prompt for a fresh Pro chat. It's built from Dot's principles rather than its drafts, and I've checked its factual claims against the repo. It replaces the consolidated goal-specification prompt as the thing to send. That brief and the methods toolkit go in as evidence the chat may use, not as its agenda.

**How it's built:**
- **Fixed against open.** Only the destination and the standards of proof and measurement are fixed. The decoder's decomposition, its intermediate objects, its stage boundaries and every framing on offer, mine included, are open.
- **How to enter.** These are the conditions for forming a question, not a list of questions:
  - enter at a live discrepancy;
  - bring records into contact, so that one does work in the other's setting;
  - stay with a fertile difficulty until it changes shape;
  - let evidence exert pressure without taking orders from it, so a failed route gets a price tag, not a funeral;
  - forget selectively: keep the receipts, drop the old plot, but search by operation so November isn't rediscovered.
- **The turn to make.** Change the object, not the notation. Ask what the answer is relative to, since the required operation decides what must exist. Make the abstraction earn its place by making one old result easier and one new question answerable, without claiming speed from exactness.
- **One bet, stated plainly.** This is Dot's "don't be coy" bet: partial decodings composed as the primary operation, with the BWT no longer a compulsory intermediate. The prompt asks the chat to test it or beat it, and to prove the obstruction precisely if piece order can only be had by the walk.
- **Traces as examples of how the repo's memory reads, not an agenda:**
  - the 68 → 28 ms consumer that cost 1,470 ms to build;
  - the 2 KiB MTF batches and the dictionary trade;
  - locality read three ways (#2353, #2365, #2379);
  - the composition law kept while its acquisition route was dropped (#2589);
  - Cells removing the walk but not the work, and NSPC;
  - the "third question" from the essence page.
- **Under pressure, early.** It includes:
  - the ideal-parts evidence;
  - producer-plus-consumer certificates, including what a change hands its neighbour;
  - atlas budgets;
  - a frozen, held-out prediction;
  - the smallest experiment designed to be able to come back negative.
- **No length limits, no output format.** It ends with something to leave that acts outside the investigation, recorded in the journal under a name it chooses.

````text
You are starting with no context, in the public GitHub repository lmmx/mibz2. Pin the commit of master when you begin and cite everything by path and commit. Two things are fixed. Everything else, including what the problem is, is open.

What is fixed:
- The destination: 10 GB/s of decoded output on the primary Wikidata workload on the i9-10900K, under the measurement contract in frontier/DECODER.md and frontier/CAPABILITIES.md. That is about 83.9 ms against a current reference of 174.9 ms. The serial Huffman scanner and the parallel workers are both close to binding, and each would need roughly a 40% cut if the decoder kept its present shape.
- The standards:
  - exact output and malformed-input behaviour;
  - every statement marked proved, checked (and how), conjectured, or cited;
  - no wall-time claim that measurement or a frozen, held-out prediction has not earned.

What is open: the decoder's present decomposition, its intermediate objects, its station boundaries, the research divisions that have grown up around them, and every framing I or anyone else has offered, including this one.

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

One bet, stated plainly so that you can test it or beat it: stop treating the BWT as a compulsory intermediate. The Huffman-decoded stream might produce, instead, unfinished pieces of decoding, each carrying exact bytes or a compact spelling and just enough about where it belongs and what its neighbours must supply. The decoder already keeps a block's output in pieces and finishes run-length expansion and the checksum over them once their order is known, and it already combines block checksums across a stream. Find exactly how, in the repository, and what that does and does not compose. The hard question is earlier: can which pieces meet, and in what order, be determined from information the front end has already seen, without the row-by-row route between them or a gather that costs as much? If composition of partial decodings can be made the primary operation, does inversion fall out of it? If the order can be recovered only by the old walk or its equivalent, prove that obstruction precisely. It would tell us where the irreducible work lives.

TRACES WORTH ENTERING AT (examples of how this repository's memory reads, not an agenda)

- **A disparity that changed the question.** A prebuilt selective consumer took Rust-source consumption from 68 to 28 ms on a VM, but cost about 1,470 ms to build. Meeting FM-index interval arithmetic turned "build this table faster" into "which shortcuts are cheap to discover and consume together?" (docs/site/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems.md, section 2).
- **A boundary made into a variable.** Feeding MTF's runs straight into construction was slower than keeping the loops apart, because both loops needed all of x86-64's general-purpose registers. The shipped design passes 2 KiB batches between the loops, with a guard zone. Dropping dictionary deduplication saved 5.5 ms in construction, but made the dictionary 73.3% larger, and the walk took the time back (docs/site/blog/2026-11-27-stages-built-to-fit-together.md, sections 4–5). Do not assume what crosses a boundary or how much crosses at once. Name the new work, or the larger working set, that any change hands to its neighbour.
- **Locality, read three ways.** The cache-slab result made locality look like an objective (docs/site/blog/2026-12-02-cutting-the-bwt-into-cache-sized-slabs.md). Then three PRs complicated it:
  - #2353 showed a more local arrangement can use fewer of its two-step shortcuts, because taking one skips rows that had their own.
  - #2365 showed equal crossing counts can hide very different reuse in time.
  - #2379 found scoped gains by batching the walk and spelling its output in cycle order.

  Ask what each held fixed and what each let change. Do not average them into a verdict.
- **A law kept while its acquisition route was dropped.** The derived BWTs compose (docs/site/blog/2026-12-06-derived-bwts-compose.md), but the paid composition probe (#2589) found that deeper derivations barely help if you begin by materialising the old runs and eliminating them piece by piece.
- **The walk removed, the work not.** The Rauzy–Veech lineage:
  - Cells (docs/site/blog/2026-11-10-rauzy-veech-reconstruction.md) composed bands instead of following rows.
  - Open (docs/site/blog/2026-11-18-cutting-the-loop-open.md) brought the walk back on narrow runs, where composing one-row bands cost more than following them.
  - On 116 held-out Wikidata blocks, 62.7% of Open's 13.53M visits fall in the 17% of bytes used once (research/composition-probes/open-selective-contraction/RESULTS.md).
  - NSPC (#652) cut dependent steps by 3.5–7×, but its jump table cost about one Open to build (docs/journal/2026-11-20-producer-consumer-cost.md).
- **Where today's attempts stand.** docs/journal/2026-12-05-algebra-of-computational-structures/ contains:
  - the consolidated goal-specification brief (goal-specification-prompt-final.md), which you may use as evidence rather than as an agenda;
  - the assembly investigation and its checkers (assembly.md, assembly-checks/), which reconstruct and verify every corpus block so that you can measure for yourself;
  - the earlier formulation of 24 November that it cites;
  - the methods this project has developed (methods-toolkit.md).

  The earliest statement of what the project is looking for, and how, is docs/journal/2026-11-24-algorithm-level/essence.md. Its third question is: which later operation is necessary only because an earlier stage failed to retain, or cannot cheaply exploit, information it already encountered?
- **How the work has been organised.** For the way of working this prompt borrows from, see docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md and docs/site/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea.md.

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

I've committed this response and your message, including Dot's exchange, to the journal as `encounter-prompt.md`.

## Note for reviewing the answer (added 21:26)

The encounter prompt went out before #2595 landed. In the once-used region, hex GUIDs produce
49% of Open's visits (31% of all of Open's visits) from 4.7% of the bytes, at 1.18 bytes per
visit. Open is near the run floor there
([open-residual-run-floor](../../../research/synthesis/open-residual-run-floor/README.md)).
The running chat cannot be interrupted, so its answer should be checked against this: any
proposal that claims a saving in the residual must say what it does with random hex.

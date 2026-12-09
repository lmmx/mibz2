# A hand-written retrieval gist, read for mibz2

6 December 2026, 22:55–22:56. The owner shared a gist as lateral thinking. Both owner prompts and
both Claude responses are preserved verbatim.

## Owner prompt (22:55)

here is some real lateral thinking: gist.github.com/jxmorris12/e46b73b75415f98a3e25c435a5d6f8d8⁠

## Claude response

I read it. The gist is titled "LLMs can natively read and write entire vector databases", but its body shows something narrower: a model hand-wrote a dataset-specific retrieval system for each of three benchmarks. They use sparse features, corpus statistics and matrix factorisation, with no neural inference, and they beat general methods by a wide margin. On ArguAna, nDCG@10 is 76.4 against CDE's 54.9.

**What it actually shows.** Its lesson isn't about vector databases. It's that a model, given a fixed workload, can write a specialised algorithm that beats general-purpose ones. That's directly relevant to us, because our destination is defined on one workload: Wikidata ×4 on the i9. Correctness has to hold for every input, but speed only has to hold there. The honest version of the same move for mibz2 is a decoder that recognises structure the workload really has and takes an exact fast path for it, with the general path as the fallback. The machinery for this partly exists: Open already chooses a route per block, and the "adaptive factorisation" note in the journal argues for exactly this. The obvious target is the GUID regions. Hex is a 16-letter alphabet with fixed field shapes and hyphens at fixed offsets, and the census showed they're 31% of the traversal. No permutation mathematics can help there, but a kernel specialised for hex content might.

**Where it's also a warning.** The author built these systems with repeated aggregate benchmark feedback, and inspected some queries. That's exactly the trap our hold-out rule exists to prevent: a system fitted to the scores, then reported as if it predicted them. For us, the version that counts is one whose specialisation rule is frozen on training blocks and judged once on held-out ones, under the same discipline as the cut census.

**One more trick worth borrowing.** The gist reports that perfectly reordering NFCorpus's existing top ten would only reach 47.71, so the candidates' quality isn't what limits it. That's the same move as our oracle ceilings, and it's what the 2×2 does for the walk.

If this direction appeals, the concrete question is a census: how much of the 25 ms gap and of the GUID traversal could a hex-aware path address, given its own detection cost? It's bounded and checkable, so it's a swarm lead rather than a Pro question. I can add it to the decoder-composition programme if you'd like.

## Owner prompt (22:56)

what might we draw from in mibz2 from this

## Claude response

The gist's real lesson is that a hand-written system built on cheap corpus statistics beat general methods on a fixed workload. For mibz2 that translates into four things.

**1. Specialise to the workload, but stay exact everywhere.** Our target is one workload on one machine, while correctness has to hold for every input. So a fast path shaped to Wikidata's actual content is legitimate, provided it's exact and falls back cleanly when the content doesn't fit. The GUID regions are the obvious first target: they're 31% of the walk, have a 16-letter alphabet, fixed field lengths and hyphens at fixed offsets. Two results bear on this: the census showed permutation mathematics can't help there, and the Pro chat found GUIDs can be paired cheaply once their spellings are known.

**2. Use statistics the decoder already has for free.** The gist's systems ran on corpus statistics with no inference. Before the walk starts, a worker already has the block's byte histogram, which it needs to build the column, along with its run records and its MTF symbols. A hex-heavy block shows up in the histogram before any row is chased. The repo already chooses Open's route per block from run density. The same move, made deliberately, means:
- choose the kept-set threshold per block;
- use the census's punctuation cut where it pays;
- choose a hex-specialised path;

each from features of that block, with the choice rule frozen on training blocks.

**3. Have agents write specialised kernels.** The gist credits its systems as "handwritten by" a model. Ours could be a set of exact kernels for particular content shapes (hex fields, digit runs, JSON punctuation), each written by a swarm peer, proved exact, and chosen per block. That suits the swarm well: each kernel is bounded, checkable and independent of the others.

**4. Two disciplines it shows, one by its absence.**
- **Ceilings.** Its "perfect ordering of the top ten reaches only 47.71" separates candidate quality from ordering, the same move as our oracle ceilings and as #2597's split between making the pieces and interleaving them.
- **Overfitting.** It was developed with repeated aggregate benchmark feedback. That is exactly the fitting our hold-out rule prevents. Any per-block selection rule we build gets frozen on training blocks and judged once on held-out ones.

**What I'd do with it.** I'd add a lead to the decoder-composition programme: a census of what a hex-aware path could cover, given only the block histogram to detect it. It would count how many GUID visits it reaches, at what detection cost, and how often it misfires on blocks that aren't hex-heavy. Then an oracle arm: supply the GUID spellings and boundaries for free and measure what an exact hex path saves on the i9, before anyone writes the kernel. If the oracle doesn't move the clock, the kernel isn't worth writing.

Shall I add that lead?

## Correction (22:59, after Dot)

Two statements above went too far.

- "No permutation mathematics can help there" is not established. What failed was one attempt to turn readable GUID phase into a cheap exact transfer. The later pairing result separated spelling from attachment, but found no cheap producer of the spellings and boundaries.
- The hex-kernel census would rest on the block histogram. A histogram can say a block is hex-heavy, and so whether to try a path. It cannot say which rows belong to a GUID or where those bytes go: two texts with identical counts can cluster hex into fields or scatter it.

The lead recorded instead is one question under the GUID work: given exact GUID pieces and boundaries for free, how much time is left to save once placement is still paid? The principle kept is: specialise the consumer, and keep the fallback exact.

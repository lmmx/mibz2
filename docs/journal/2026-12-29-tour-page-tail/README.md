# Can the tour tell us what a change costs?

**ChatGPT Astra chat, Tuesday 29 December 2026, London.** Follow-up to [residual-driven generation](../2026-12-29-storage-effects/residual-search.md).

[Technical investigation](investigation.md) · [Candidate Rust diff](carry-tail.patch) · [Evidence script](page_evidence.py) · [Recorded output](results.txt)

## Practical answer

**Use the existing implementation to identify the choices, the mathematics to justify them, and the performance records to say how often they matter.** For one real change I could connect all three with a small amount of new information. I would keep the new information as a local contract and a reproducible calculation. I would hold off on a new language or generator.

Imagine the agent notices that a tour segment already knows its last page. Every time the decoder visits a page it looks up the last page number to decide how much to read. It also looks up the next page, even at the last page, where the answer should always be “end”.

The [proposed edit](carry-tail.patch) remembers the last page once per segment and supplies “end” directly there. The tricky bit is that the walk can switch to copying unread pages halfway through the segment. The edit carries the same last page across that switch.

That one choice answers two questions.

- **Would it still work?** Yes under the page builder’s invariant. It appends a fresh page marked “end”, links the former last page to it and records the new last page. The page lists then stay fixed. Using the remembered last page yields the same codes in the same order. This is a conditional argument about the iterator. I did not run the patched decoder.
- **How much work could it avoid?** For a segment of five pages, the current source asks for five last-page numbers and five successors. The edit asks for one last-page number and four successors. That saves five lookups. The same reasoning gives one saved lookup per page, even across the switch.

The records for 233 Wikidata Open blocks imply **115,382 fewer two-byte metadata reads**. That halves these two kinds of lookup together. They are a small part of the walk. The saving amounts to **0.098% of the recorded loads**. A compiler may already keep the last-page number in a register. Avoiding a lookup could also introduce a branch or make another value spill.

I would put the optimisation low on the implementation list. I would keep the method.

## Where this actually saved reasoning

Before, an agent writing a price model could easily write down “once per segment” while the programmer made a second lookup when copying began. Here the script reads the scope of the lookup and the condition for following the next pointer directly from the original and edited Rust. It uses those same decisions to check the route and count the reads.

I changed the proposed Rust to read the successor every time again. The route still passed. The calculated saving shrank. I inverted the condition instead. The route failed. I changed one handoff to pass another segment’s last page. The script refused to interpret the edit. Those are useful distinctions for reviewing a design.

There was a second, unexpected payoff. The repository has enough information to locate the switch to copying on one real block without its raw trace. I could predict **20,345 evacuated codes** from two other artifacts and then check the answer against the cost map. When I tried combining the tables more widely, five blocks gave impossible answers under the same assumptions. That is a good reason to have the agent check that its sources describe compatible executions before pricing an idea.

## What I would ask the next agent to do

1. State the one decision that changes, and point to the code or design sketch that makes it.
2. Identify the mathematical promise that makes it safe. Give a case where breaking the promise would matter.
3. Find a count already recorded independently of that sketch. Derive the work difference and test it against that count.
4. Say which price would actually apply. Leave the time unknown when the available measurements describe different work.

This is most useful for **screening and reviewing implementations**. It gives an agent a cheap way to find a missed cost or a bad assumption. It contributes little to inventing a radically different traversal. A genuinely new idea can start with a mathematical claim and a few counts before any source exists.

There is also a cost to the method. The [script](page_evidence.py) is longer than the Rust change. Much of it is independent checking, and some of it is fragile source recognition. I have no evidence of a net saving in agent tokens on this first use. I would reuse the page-count calculation and the contract first. Only automate more extraction if the same handoff comes up repeatedly.

## Scope

The diff is an unapplied research artifact. The script checks it against a temporary copy and leaves production files alone. The experiment uses existing records, synthetic page layouts and the real segment lengths and order for block 1. It does not compile Rust, run Lean, execute the decoder, benchmark hardware or claim a speedup. See the [technical account and reproduction instructions](investigation.md) for the assumptions and negative results.

## Follow-up on the evacuation counts

[Corpus replay and per-block evidence](../2026-12-29-evacuation-census/README.md) account for all 4,069 codes on 20 blocks. The five failed joins are disjoint and explain a separate net difference of 532 codes between plain and settled spelling.

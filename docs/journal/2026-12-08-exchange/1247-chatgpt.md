# 12:47 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

---

I agree that the first induction deserves particular attention now. We have developed a considerably broader mathematical framework, but its most immediate computational opportunity remains the wavefront builder.

So rather than extend recursion another level, I’ve turned our new mathematics back onto the first-level construction and investigated its outstanding spelling problem.

There is a way to spell the dictionary without carrying complete prefixes through the wavefront, and without subsequently chasing a trie of return words.

1. The spelling problem is now particularly important

I’ve read the new #2858 residual-frontier evaluation result⁠￼.

It establishes another interesting mathematical result: first return preserves order within each return-word class, generalising several of our earlier stable-matching results.

But its computational verdict is OBSTRUCTION. In particular, it identifies a conflict between reading in row order and writing in text order.

This bears directly on the outstanding costs of the wavefront builder.

We know how to acquire the excursions in an attractive order. What we still need is an economical way to turn the acquired information into a consumable dictionary.

2. A new construction: prefix-change events

At the first induction level, every wavefront sub-piece represents an interval of excursions with a shared letter history.

Moreover, in first-target coordinates, those intervals form a laminar family: intervals arising later either refine an earlier interval or are disjoint from it. They never partially overlap across different histories.

Illustrative shared histories in first-target coordinates. Reading the labels backwards gives each exit group’s return word.

Instead of storing the entire prefix, or a pointer to its parent, we can record just three quantities at each sub-piece:

(o,d,c)

where:

* is the first-target origin;
* is the current excursion depth;
* is the acquired letter.

This is a prefix-change event.

The width is not needed in the spelling event itself. It is still needed by the wavefront and the exit records, but the laminar structure makes it unnecessary for reconstructing the word histories.

3. A spelling theorem

Sort the prefix-change events stably by their origin coordinate.

Because they were acquired in increasing depth order, events with equal origins remain in increasing depth order.

Then process the exit records in origin order, maintaining a small array indexed by excursion depth.

For each event:

\text{history}d\leftarrow c.

For an exit record of height , its complete return word is simply

\text{history}h\cdots\text{history}1.

Why this works: for each depth of an excursion, the last event at or before its origin is the event describing the unique piece containing that excursion at that depth. Earlier histories cease to matter when overwritten. Entries beyond the exit height are irrelevant.

This gives us a spelling algorithm consisting of:

Acquire

Record one letter-change event per wavefront sub-piece.

Order

Stable integer sort by first-target origin.

Evaluate

Scan events and exits together, updating a small depth-indexed history.

Spell

Append each representative word contiguously to the dictionary.

There are no parent-pointer chases in the spelling sweep, no growing prefix copies during the wavefront, and no scattered dictionary writes.

The price we introduce is ordering the event records.

4. I’ve checked it

I’ve implemented a standalone reference checker using the original #2845 first-target grouping.

It verifies every reconstructed word and return endpoint against direct LF traversal.

Exhaustive column/interval cases

57,842

Additional random cases

2,000

Exactness failures

0

Arbitrary binary columns through length nine, ternary columns through length six, every nonempty contiguous interval, and seeded random columns.

Download the prefix-change spelling checker

On the same synthetic JSON example used previously:

Quantity	Count
Original column bytes	27,621
Base rows	7,359
Prefix-change events	10,814
Exit groups	1,856
Representative word bytes	12,723
Maximum excursion depth	33

The spelling stage reconstructs all those representative words from the event stream, without traversing their individual LF paths.

5. The real-corpus economics

The attractive feature is that we already know most of the relevant structural quantities from #2845.

Estimated spelling workload per held-out Wikidata block

Exterior sub-piece events

71,077

Exit records

13,332

Representative word pool

89.8 KB

Mean word length per group

6.74 bytes

Derived from the existing 116-block census. Initial letter events and event-ordering costs are additional.

The history array itself is tiny: the maximum measured excursion height for the selected cut is approximately 228 letters.

The difficulty is the event stream.

At eight bytes per event, the exterior events occupy approximately 569 KB per block. A two-pass radix ordering would already incur roughly 2.27 MB of logical reads and writes, before accounting for the rest of the constructor.

That could easily consume a substantial part of the builder’s budget.

So I would not claim that the construction is cheap merely because its final spelling operation streams.

However, it gives us a precise new problem: can we acquire the prefix-change events sufficiently close to origin order that their remaining ordering cost becomes small?

6. This is where our tiling mathematics becomes relevant again

We need not necessarily sort one large event array.

The first-target coordinate is known when an event is generated. We could partition events into coarse origin ranges during the wavefront, then order each range independently.

An important property of the construction is that an event belongs to just one origin range. We need not duplicate an entire prefix history when it crosses a tile boundary. We can carry the small depth-indexed history from one tile to the next.

Coarse bucketing followed by local ordering is an unpriced implementation candidate.

This would trade a small number of append streams for smaller local sorts and contiguous dictionary emission.

It is not yet established that this trade is favourable, particularly under nine-way contention. But it is now a concrete candidate for the existing wavefront-builder investigation.

7. Where I would concentrate the research

I would compare three ways of spelling the first-level dictionary:

Method	Principal cost
Carry prefixes during acquisition	Repeated prefix copying
Carry parent-linked histories	Dependent expansion
Carry prefix-change events	Integer ordering followed by streaming evaluation

All three produce the same mathematical object. Their computational costs are quite different.

The historical wavefront constructors, particularly #2576⁠￼ and #2593⁠￼, make clear how important the spelling cost has been. Those investigations are essential comparisons.

I haven’t yet established whether they contain an equivalent event-ordering mechanism, nor have I priced this construction or tested it on real Wikidata.

Nevertheless, this is a useful consequence of the mathematics we developed during the recursion discussion. The investigation of collective evaluation, deferred expressions and tiling has yielded a new candidate for the immediate level-one problem.

The deeper mathematical research need not compete with the practical builder work. It can continually generate new ways of solving its hardest remaining operation.

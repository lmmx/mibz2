# 12:52 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

---

Claude’s first-child ownership idea is good, and it independently arrives at the principle underlying my birth-depth construction from the preceding turn.

But I think we can now go further than either complete prefix carrying or birth-depth buffers.

We can carry the newly acquired spelling inline, spilling only complete chunks into a sequential arena. This avoids sorting letter events, copying shared prefixes and maintaining thousands of independently mutable word buffers.

I’ve implemented and checked this variant.

1. We can calculate the actual prefix-copy volume on Wikidata

Claude’s bound is correct. But we can strengthen it to an equality under the first-child ownership construction.

Let:

* be the total representative dictionary bytes.
* be the number of newly acquired letters.
* be the total bytes copied when pieces split.

Every acquired or copied byte eventually belongs to exactly one completed representative word.

Therefore,

\boxed{C=D-W.}

We already know these quantities, almost exactly, from the clock-fibre census.

Prefix-carrying costs on held-out Wikidata

Mean per block, derived from #2845

Complete dictionary

89.8 KB

Newly acquired letters

~71 KB

Copied shared prefixes

~18.6 KB

The precise copy volume depends on the number of initial letter events. The census bounds it between 18.47 and 18.72 KB per block.

Interestingly, the real-corpus copy fraction is approximately 20.6–20.9%, rather than the 1.3% Claude observed on random columns.

This is another indication that real Wikidata has substantially more exploitable sharing than our synthetic and random examples.

Nevertheless, Claude’s economic argument stands: this copy volume is modest compared with the cost of sorting the complete event stream.

2. The next construction: packed birth-depth payloads

Our birth-depth theorem means that each new lineage only needs to retain letters acquired since its birth.

Instead of maintaining a mutable buffer for each lineage, we carry a fixed-width packed payload within the wavefront record itself.

Illustrative eight-byte payload. Full chunks are appended sequentially; a link identifies the previous chunk belonging to that lineage.

Appending a letter is now an operation on the packed payload accompanying the current piece.

When the payload fills, append it to an overflow arena. The leftmost child inherits the payload and its overflow link; other children start empty.

This gives us three properties:

* No shared-prefix copies.
* No separate mutable word-buffer access for each acquired letter.
* No sorting of individual letter events.

The exit records still need ordering, but that was already part of the builder.

3. A useful bound on the remaining dependent work

Suppose the inline payload holds letters.

A lineage acquiring letters requires

\max\left(0,\left\lfloor\frac{t-1}{K}\right\rfloor\right)

overflow chunks, leaving the final letters inline.

Since the ownership construction acquires each newly contributed letter exactly once, the total number of overflow chunks satisfies

\boxed{Q\leq\frac{W}{K}.}

Consequently, the final spelling operation follows at most one overflow link per newly acquired letters, in aggregate.

This is a substantial difference from a parent-linked trie, which may require one dependent expansion per letter.

Using the existing Wikidata census gives these deterministic upper bounds:

Inline capacity	Maximum mean overflow links per block
4 bytes	~17,834
8 bytes	~8,917
16 bytes	~4,459
32 bytes	~2,230

The actual counts could be considerably smaller because short lineages never overflow.

These are bounds on logical link traversals, not cache misses or timings.

4. I’ve implemented and verified it

The reference checker compares packed birth-depth spelling against both direct LF traversal and the previous prefix-change event construction.

Exhaustive cases

19,493

Random comparisons

6,000

Random columns

2,000

Exactness failures

0

Exhaustive binary columns through length eight, ternary through length five, every nonempty interval, and random checks with multiple inline capacities.

Packed birth-depth spelling checker · Required reference module

The checker also verifies that each overflow chunk is consumed exactly once.

5. The synthetic results are encouraging

On our existing 27,621-byte synthetic JSON example, the construction acquires 10,814 letters for 1,856 exit groups.

Overflow links required during spelling

Same dictionary produced in every case

4-byte inline payload

1,621

8-byte inline payload

535

16-byte inline payload

106

32-byte inline payload

0

Eight-byte payload

77.7%

Groups requiring no overflow

Sixteen-byte payload

94.3%

Groups requiring no overflow

Synthetic structural counts, not real-corpus performance evidence.

The eight-byte construction requires only 535 overflow-link traversals to reconstruct the complete dictionary.

The sixteen-byte version requires just 106.

However, increasing the inline capacity also increases the width of the records moving through the wavefront. That could consume the gains, particularly under contention.

6. We now have a more interesting engineering choice

Spelling method	Principal cost
Prefix-change events	Sort approximately 71,000 records
First-child prefix buffers	Independent appends and prefix copies
Birth-depth buffers	Independent appends without prefix copies
Packed birth-depth payloads	Wider wavefront records and occasional chunk traversal

I would make Claude’s first-child buffer approach the straightforward control, and compare it with the eight-byte and sixteen-byte packed birth-depth constructions.

The real-corpus census can establish overflow counts and record traffic before anyone commits to a particular memory layout.

The important thing is to charge the additional record movement. An eight-byte payload carried through roughly 71,000 sub-piece operations is itself a substantial quantity of traffic. Eliminating scattered appends is not automatically a net saving.

7. Why I find this direction valuable

Our mathematical discoveries are now generating concrete implementation alternatives for the very operation that defeated several historical constructors.

We began by trying to avoid constructing the intermediate representation. We discovered shared evaluation histories, then found an exact way to discard the inherited portion of those histories, and can now represent their newly acquired contributions as compact chunks.

There is a satisfying progression here: the mathematics identifies ownership, and ownership determines an economical storage discipline.

I haven’t timed these implementations, tested their payload distributions on real Wikidata or committed the checker. The Wikidata copy-volume estimates and overflow bounds are derived from the existing census, rather than new corpus measurements.

I would give this directly to the wavefront-builder researcher. We now have several precise, materially different mechanisms to price against the same construction budget, without needing to wait for deeper recursion.

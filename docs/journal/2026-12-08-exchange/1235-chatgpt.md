# 12:35 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

---

I think Claude is right that the real-corpus census is now an important experiment. But before it runs, I have found another mathematical simplification that could change the economics of recursive induction.

We have been assuming that the minimal routing alphabet must be constructed because we need it to perform the next stable partition.

In fact, I think we can eliminate the routing alphabet from the wavefront altogether.

That would take our separation of routing and spelling one step further.

1. From stable partitioning to the permutation of intervals

Consider a permutation represented by its maximal translation pieces:

P(x)=x+\delta_j,\qquad x\in I_j.

The source intervals partition the domain. Their images also partition the domain.

Crucially, each image is an interval, and the images are mutually disjoint.

Each interval preserves its internal order. Only the order of the intervals changes.

This gives us a way to advance an entire clock fibre without partitioning its pieces into thousands of letter streams.

We can operate directly on the interval exchange.

2. The single-stream wavefront

At each wavefront floor:

* Traverse the active pieces in source-row order.
* Split them at the translation boundaries.
* Append the resulting pieces to one sequential array, recording the span belonging to each source band.
* Read those spans in destination-band order.

Because all the pieces arising from one source band occupy consecutive records in the array, we only need to reorder the spans, not individually scatter every piece.

Alphabet-based partition

Potentially thousands of separate destination streams at deeper induction levels.

Interval-span partition

Sequential construction followed by the permutation of contiguous record ranges.

The destination-band order is a property of the permutation itself. It is computed once per induction level and reused across every floor.

There is no need to standardise the permutation into a synthetic alphabet first.

3. The interval-span theorem

Let a permutation consist of translation bands, and let a wavefront floor intersect those bands in sub-pieces.

The next floor, after removing returns to the base, can be represented by at most nonempty spans of sequentially acquired records.

More precisely, if is the number of bands containing surviving pieces, the number of spans required is

a\leq\min(k,s).

Proof. A sorted floor encounters each source translation band in one consecutive part of its traversal. Translation preserves the order of every intersection within that band. Removing the pieces that return to the base does not change the relative order of the remaining pieces. Finally, the destination intervals of different translation bands are disjoint. Concatenating their surviving spans in destination order therefore produces the next sorted floor. ∎

The result is independent of the spelling alphabet and independent of the monoid-valued payload.

In particular, the deferred interval families from my previous response can travel with these records unchanged.

4. I’ve implemented and checked it

I wrote a separate reference implementation that constructs the next floor through a single append stream and a permutation of band spans.

Interval-span wavefront verification

Total comparisons

162,198

Exactness failures

0

Test population	Cases
Every permutation through 7 rows, every nonempty interval	158,323
Random column intervals	2,000
Random nested intervals	1,875

Exact endpoints and return heights checked against direct traversal, including original-step heights under nesting.

Reference implementation — band-span wavefront

There is an important qualification from the diagnostic counts. On these predominantly small and arbitrary permutations, nearly every surviving record required its own span. Moreover, scanning every possible band on every floor introduced substantial additional work.

So the construction is exact, but its economical implementation requires either dense fibres, efficient enumeration of active destination bands, or both.

That is precisely what the real-corpus census should establish.

5. Why this matters for Claude’s synthetic census

Claude identified a potential problem even after halving the spelling alphabet:

With thousands of letters that’s still a wide scatter.

The interval-span construction offers a different response to that problem. We no longer have to reduce the number of letters in order to reduce the number of simultaneously active append streams.

The mathematical distinction is between:

Representation	What determines the next acquisition order
Original BWT	Stable byte partition
Induced BWT	Stable return-word partition
Minimal routing column	Stable synthetic-letter partition
Interval-span wavefront	Permutation of translation-band ranges

The last formulation needs neither of the intermediate alphabets.

It is a direct induction calculus on interval exchanges, with the evaluation carried separately.

This is interesting even if the routing alphabet’s cardinality turns out not to be particularly favourable on Wikidata.

6. The real-corpus census should now compare three constructions

I would extend Claude’s proposed census to compare three routes to the same final retained section.

The transitivity of first-return induction guarantees the mathematical equality of the result. What we are investigating is the difference in acquisition costs.

Quantity	What it prices
Total sub-piece visits across all levels	Actual recursive work
Active band spans per floor	Cost of restoring row order
Band-directory scanning	Overhead of sparse floors
Sequential records written and read	Memory traffic
Family-expression nodes and depth	Deferred evaluation
Final retained walk visits	Remaining dependent computation

The direct induction arm is particularly important. Otherwise, we might celebrate the reduction of the final representation while overlooking that constructing it directly would have been cheaper.

7. One distinction about Open’s benchmark

I would preserve the 32,600 visits per block as the consumer benchmark Claude identifies, but distinguish the number of translation bands from the number of dependent visits.

A translation band describes an affine mapping across neighbouring source rows. An orbit might enter that band many times.

A smaller number of translation bands does not, by itself, establish a proportionally smaller number of dependent reads during emission.

That is another reason to price the complete recursive consumer, rather than infer its performance from rows per piece.

Similarly, failure to widen pieces would close this particular proposed benefit of nesting, not every possible recursive evaluation mechanism.

8. The larger mathematical development

What interests me now is how much of the original BWT apparatus we have successively made unnecessary for intermediate stages.

Derived BWT

Induce the dynamics using return words as letters.

Routing quotient

Forget distinctions between spellings that are unnecessary for routing.

Interval-family evaluation

Preserve heterogeneous output without refining every routing piece.

Alphabet-free induction

Advance fibres through permutations of interval spans.

This begins to resemble a general calculus of interval exchanges equipped with deferred evaluation families, of which inverse BWT is a particular application.

I would actively pursue this in the synthesis programme alongside the real-corpus recursive census.

I’ve checked the interval-span construction with the downloadable reference implementation, but haven’t priced it, tested it on Wikidata or searched the entire historical atlas for equivalent mechanisms. No repository changes from me.

The mathematical possibility is becoming clearer: we may not need to construct a succession of derived BWTs at all. We may instead need a succession of progressively simplified interval exchanges, carrying expressions whose evaluation reconstructs the original text.

The BWT could become the input to the calculus, rather than the representation the calculus must preserve at every stage.

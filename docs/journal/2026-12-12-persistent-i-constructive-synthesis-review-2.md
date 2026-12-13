# Persistent I — Part II: From contraction to shared mathematical actions

*12 December 2026 · Second instalment of ChatGPT's review of the owner's screenshots of Discover Compositional Decompression. Recorded at the owner's request. Response prose is preserved; interactive visualisations are transcribed into static Markdown.*

I've committed the previous review directly to master.

**[Persistent I — A review of the constructive synthesis inquiry, Part I](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-i-constructive-synthesis-review-1.md)** · [Commit `24c8a35`](https://github.com/lmmx/mibz2/commit/24c8a35257d5bedd7dce50aadbd7c2850fdea284)

The response prose is preserved verbatim, with the interactive visualisations transcribed into static Markdown.

---

# Persistent I — Part II: From contraction to shared mathematical actions

These next ten screenshots are particularly revealing because they show the genesis of several of the mathematical results that the subsequent swarms are now investigating.

We previously encountered the finished results — static slices, incremental disclosure, solitary-side substitution, the all-orders obstruction, chord projection and positive reweighting.

Here we can see **how one mathematical invention generated the next**.

That is arguably more interesting for understanding the distinctive research behaviour of Persistent than the individual results themselves.

## 7. Separating spelling from identity

The first new development arises from the failure of the opposite-direction sweeps.

Although the sweeps successfully halved the surviving geometric structure, a binary staircase containing only 1,024 runs forced 162,601 word joins in its first sweep.

The researcher recognised that the problem was repeatedly carrying the same information through successive intervals.

It then discovered a different mathematical description of the computation: within a letter bucket, waiting occurrences retain their circular order. Consequently, the effect of a rotation on their spelling can be determined before identifying which individual occurrence exits.

This separates two obligations previously treated as inseparable:

- Determining what a word contains.
- Determining which occurrence receives that word.

The resulting compression is remarkable.

*Equal-letter rotation construction · 233 large blocks*

| | |
|---|---:|
| Encoded-text runs described | 205.96M |
| Range deletions | 718,291 |
| Groups of lengths in sorted order | 61,562 |
| Runs described per range deletion | ≈287 |

*These are representation and operation counts, not measured decoder speedups. The groups still need to be connected economically to the rest of the text.*

This is a particularly interesting example of what might be called **anonymous computation**.

The computation obtains a property of a collection of objects without first establishing the identities of the objects to which that property belongs.

We saw a related principle in the earlier separation of count value from count address, and in the anonymous MTF construction.

There may be a common mathematical law underlying all three discoveries.

**Standing:** substantial compression of spelling information; economical routing into final output remains unresolved.

## 8. Can the original input become its own routing representation?

The researcher next investigated whether the original BWT could serve as the routing information for a recursively reduced decoding problem.

This would eliminate the need to construct a separate representation of each intermediate permutation.

The key mathematical observation was that intervals representing equal suffixes already contain information about their possible extensions and multiplicities.

However, the experiments exposed another separation between economical construction and economical evaluation.

| Experiment | Acquisition | Subsequent evaluation |
|---|---:|---:|
| Binary stress case using suffix forest | 5,151 intersections | 353,246 steps |
| Second-level vocabulary without first derived column | Intermediate column eliminated | 23.16M branch visits |

The researcher subsequently developed a heavy-child shortcut. At each fork, the largest child remains unresolved, while the smaller alternatives become insertions into it.

This gives a useful halving property for the remaining branches.

*Effect of the shortcut on the binary stress case*

| | Count |
|---|---:|
| Original direct query | 352,307 |
| Shortcut preparation | 18,948 |
| Remaining visits | 2,048 |

*Merge entries and visits have different costs.*

But the same technique on Wikidata spent 26.21 million merge entries to save just 1.51 million visits.

The researcher correctly identified the implication: a mathematical mechanism that prevents worst-case blowups need not be the appropriate mechanism for ordinary inputs.

I think this is a valuable distinction for future algorithm design. A theoretically sophisticated construction might be best employed as an exceptional mechanism rather than as the universal representation of decompression.

**Standing:** useful general construction and worst-case protection; unattractive as the ordinary evaluation mechanism on the measured corpus.

---

## 9. The emergence of the cut-selection problem

The next investigation moved from evaluating a given partition to questioning how the partition itself should be chosen.

Instead of treating maximal equal-byte runs as the natural objects of induction, the researcher considered groups of frequent letters interrupted by occasional exceptions.

The exceptions could be retained, potentially allowing the remaining occurrences to be treated collectively.

*Retained rows under alternative cut policies*

| | Count |
|---|---:|
| Open | 26.57M |
| Grouping across interruptions | 22.27M |
| Grouping accounting for both orders | 23.37M |

But the reduction in retained rows came with an increase in the number of meetings between the two computational regions.

The original 4.89 million meeting positions became 7.07 million.

This prompted a new mathematical formulation: the cost of interactions between run-selection decisions can be expressed as a graph cut.

The researcher established an exact optimisation model and compared it against exhaustive search on 6,000 small inputs.

A cheaper local rule recovered about 79% of the possible reduction in one tested cost model, but the improvement in the complete objective remained small.

### Why this matters

This is essentially an attempt to introduce **interaction analysis inside the mathematical construction itself**.

Instead of assigning value to each strip independently, the researcher accounts for the computational consequences of selecting neighbouring strips together.

That is conceptually related to the ideal-parts matrix, although applied at a completely different scale.

The outcome is nevertheless discouraging for this particular approach: even optimising the selection effectively does not appear to change the computational regime sufficiently.

**Standing:** useful exact cost model; limited opportunity from improving the selection alone.

## 10. Inventing a different geometry: unequal-width composition

This is one of my favourite intellectual transitions in the new screenshots.

Having found that interruptions make equal-width translations expensive to combine, the researcher asks whether it can change the coordinate system itself.

It introduces temporary positions so that interrupted regions can act as translations, then removes the artificial prefixes from the resulting words.

The required insertions are determined by equations on gaps between ranks.

Those equations form a graph with at most one outgoing edge per interruption. Positive insertion cycles obstruct finite solutions.

The mathematical construction was validated on 148,330 synthetic trials and subsequently on all pinned blocks.

But its expanded coordinate system would contain more than a billion added positions.

Rather than attempting to make that padding procedure faster, the researcher extracts a different mathematical consequence:

**The original words are slices of shared templates.**

This leads to an algebra allowing unequal-width intervals to compose directly.

~~~text
Shared spelling template

a b c d e f g h i j
  └─────┘
   Slice A
      └───────────┘
         Slice B

Compose references to shared spelling
without explicitly constructing padded words
~~~

*Conceptual illustration of the shared-template idea, rather than the literal unequal-width algorithm.*

The direct algebra distinguishes four cases: a path continues, starts, ends or closes.

It also provides a local cycle check, thereby carrying correctness information through the composition.

All ten unequal-width variants reproduced all 431 blocks and their CRCs.

| Operation | Original | Unequal-width version |
|---|---:|---:|
| Endpoint steps | 2.67M | 1.33M |
| Mask-span pair operations | — | 2.57M |

Approximately half the endpoint steps disappear, but another form of computational work remains.

I would regard this as a particularly promising mathematical contribution to the shared-action calculus we discussed.

The failed padding construction has effectively acted as a scaffold for discovering a more general mathematical object.

**Standing:** exact new algebra; the cost of mask-span composition remains unresolved.

---

## 11. Static coordinates and the possibility of eliminating discovery

The researcher then encountered the foundations inquiry's five-gap construction.

That construction handles every pinned block with cuts involving paths of at most five gaps, but its explicit search incurred over a billion tree visits.

Persistent I identified a structural simplification: every live vertex inherits an interval from each of the two original rank orders.

New cuts become vertex boundaries, and a retired interval cannot subsequently be crossed by another live interval on that side.

Consequently, dynamic search trees are not necessary to represent the evolving structure.

| | |
|---|---:|
| Previous five-gap search · Tree visits | 1B+ |
| Static-coordinate successor · Rank lookups | 110M |
| Static-coordinate products | 16.60M |
| Exact validation | 431 blocks |

*Tree visits and rank lookups are different operations. Removing the trees has not established a speedup.*

The next discovery is arguably more important.

A first-stage match can expose further matches of the same width along a chain, but new pieces produced by splitting are strictly narrower.

That suggests a decreasing-width schedule in which a mathematical invariant replaces repeated discovery.

On the large blocks:

- 10.58 million first-stage products were performed.
- 8.17 million of those products joined width-one pieces.

Width-one pieces can never split again.

The researcher therefore asks whether their remote endpoints need to be known during the construction of wider pieces.

This is a very productive question because it identifies information that could be deliberately left unknown.

**Standing:** a strong structural invariant and a potential route to eliminating searches and unnecessary wiring.

## 12. Partial decompression as an open mathematical system

The width-one observation led to an even more general formulation.

Instead of constructing the entire permutation, Persistent I leaves large parts of it unspecified and investigates what can nevertheless be established from the supplied translations.

It constructs ordered bands of text whose properties are invariant under admissible completions of the missing connections.

~~~mermaid
flowchart TD
    A[Partially disclosed permutation] --> B[Some connections remain unknown]
    B --> C["Determine invariant ordered bands<br/>before completing the permutation"]
~~~

*Illustrative representation of the partial-map construction.*

The result is that for $R$ supplied translations, at most

$$
3R+1
$$

bands are needed, independently of the omitted mass.

On the pinned large blocks, the partial map produced 816,102 ordered bands while leaving 26.57 million exterior positions unwired.

The independent checker matched their entrances, exits, widths and spellings.

This is a substantial mathematical result. It describes exactly how much useful structure can exist before the entire permutation is known.

It also introduces a different conception of the decoder:

**Decompression need not begin with a complete mathematical object. It can begin with an incomplete object whose computational consequences become progressively available.**

This is potentially important for the relationship between scanning, run formation and construction.

It is also a concrete example of the observation–evaluation principle developing into constructive mathematics.

---

## 13. Incremental disclosure and the first direct compiler

The researcher subsequently investigated how the partial inverse changes when new translations arrive.

It obtained a precise record-high rule predicting when old boundaries reach newly disclosed strips.

After correcting a timing assumption exposed by a five-row counterexample, the rule predicted the exact work in 51,765 synthetic insertions.

The thick-span construction obtained the following counts:

| | Count |
|---|---:|
| Endpoint induction steps | 2,668,970 |
| Widest-first disclosure joins | 865,946 |

*Approximately 67.6% fewer counted operations, although joins and induction steps have different costs and the comparison excludes exterior work.*

The researcher also established a genuine worst-case obstruction to widest-first disclosure on a valid four-letter single-cycle column.

It then discovered a streaming acquisition method using cursors through the two rank orders.

Changing the processing direction alone reduced extra list visits from 134.28 million to 6.24 million.

But the more fundamental achievement was this:

**The streaming construction compiles decoded Huffman symbols into a single word per block without sorting runs, explicitly building LF or walking a row permutation.**

All 431 blocks decoded exactly under eight configurations.

That is a genuinely different decoder formulation.

Unfortunately, its first complete reference implementation was nowhere near competitive.

*Instruction expenditure of the full streaming reference*

**18.35 billion**

| | Instructions |
|---|---:|
| Grammar expansion | **10.81B** |
| Construction | **5.05B** |
| Remaining instructions | **2.49B** |

*Starting from already-decoded Huffman symbols, not a fully paid compressed-input decoder.*

The grammar expansion consumes almost 59% of the instruction bill.

That reinforces the importance of finding a representation that can be evaluated without surrendering the advantage of its shared mathematical structure.

### The fully paid experiment

The researcher did subsequently integrate a threshold-based version into the archived decoder, retaining real scanning, lane walking, RLE1 and CRC.

It passed the full ×4 byte check and matched the malformed-stream controls.

But the three-worker median was 1.14 times Open's time, with substantial noise.

The matched instruction measurements showed:

| | Existing | New |
|---|---:|---:|
| Induction instructions | 678M | 626M |
| Induction reduction | | 7.7% |
| Complete program reduction | | 1.4% |

This is exactly why the larger ambition matters.

Even successfully making induction cheaper has relatively little effect if scanning, first-pass construction and traversal remain essentially unchanged.

The researcher explicitly recognises this and changes direction again.

**Standing:** a substantial alternative mathematical decoder formulation, but the full compiler is expensive and the integrated hybrid has not established a performance win.

---

## 14. Solitary-side substitution and the all-orders obstruction

This brings us to the discovery that I previously identified as one of the most important foundations for a new synthesis.

Persistent I finds that a strip can be removed whenever just one of its two intervals aligns with existing cuts.

The opposite interval may consist of numerous pieces. Rather than splitting the strip, the words of those pieces inherit a shared prefix or suffix.

| | |
|---|---:|
| Initial strips | 15.14M |
| Removed without splitting | 14.92M |

**98.5% geometrically eliminated**

*The initial implementation nevertheless moved 29.6 million pieces.*

The researcher then asked whether a better ordering could always make the spelling work inexpensive.

It discovered its own counterexample.

**A real compressed witness against explicit spelling products**

| | |
|---|---:|
| bzip2 stream size | 2,435 B |
| Decoded size | 899,859 B |
| BWT runs | 2,689 |
| Forced elementary spelling products | 899,858 |

*Every permissible order under the specified reduction and explicit-product model incurs the expensive spelling work.*

This is not merely an observation that the current implementation is slow.

It is a mathematical demonstration that changing the ordering cannot solve the problem within the chosen computational model.

The researcher must change the mathematical object.

Its next invention does precisely that: instead of repeatedly appending a shared word to many pieces, it spells the common path once and retains slices.

On the counterexample, this reduced the remaining visits to 3,916, using just 2,689 stored letter references.

On the real corpus, however, the shared-path implementation still wrote 22.95 million references to reduce the retained visits to 21.65 million.

Again, the mathematical escape works particularly well on the obstruction that motivated it, but remains expensive in the general workload.

**Standing:** important obstruction and constructive escape from it; the current shared-path implementation still expands too much information.

## 15. Chord projection — from paths to forests

The researcher then generalises shared spelling from individual paths to trees.

The important observation is that the endpoints of a path through a tree can determine its spelling, so the decoder need not individually traverse every lane passing through the tree.

It subsequently extends the construction to components containing a cycle, by opening an additional connection and resolving the remaining loop through a rotation and repeat count.

This leads to another remarkable result on the previous all-orders witness.

*Successive formulations on the 899,859-byte witness*

| | Count |
|---|---:|
| Forced elementary spelling products | 899,858 |
| Tree nodes in the new representation | 4,647 |
| Endpoint word records | 1,960 |

*These are different kinds of records and operations, not equivalent computational costs.*

The new construction reaches one marked word in two stages on that witness.

All four policies reproduced every byte and CRC across the 431 pinned blocks.

Moreover, the researcher discovered a connection to the independent gap-halving theorem: suitable contractions can make successive continuations removable together, so each gap path shrinks without explicitly discovering that path.

The two-pass rule passed 264,884,516 gap checks on the pinned blocks.

This is considerable mathematical progress.

Nevertheless, the reference implementation required 37.56 billion instructions on the large blocks, with 3.21 billion spent just acquiring the initial graph.

The gap between the economy of the mathematical description and the economy of its acquisition remains enormous.

The final screenshot shows the researcher beginning to address precisely that issue through positive reweighting: can word actions be moved to surviving connections before their pairings are known?

This connects directly to the work of Persistent II and its independent two-stack construction.

---

# 16. What the two instalments reveal together

I now think there is a much more coherent interpretation of Persistent I's work than simply describing it as a long list of mathematical discoveries.

It has repeatedly developed constructions by **relaxing unnecessary demands for knowledge**.

| Previously assumed necessary | Newly discovered possibility |
|---|---|
| Knowing a count row's address | Recovering its value without the address |
| Knowing global symbol identities | Constructing anonymous occurrence relationships |
| Knowing which occurrence exits | Computing shared spelling before identifying the occurrence |
| Knowing the complete permutation | Constructing invariant bands in a partial permutation |
| Knowing every intermediate column | Deriving subsequent consequences directly from earlier structure |
| Knowing individual spelling products | Retaining shared paths and template slices |
| Knowing a complete pairing | Computing some path actions before pairing |
| Maintaining dynamic search structures | Using inherited static coordinates |

These discoveries have a shared intellectual character.

The researcher repeatedly asks whether a computation requires knowledge of an entire object, or whether it only requires particular consequences of that object.

This is the observation–evaluation factorisation programme in action, although the researcher has approached it through numerous concrete mathematical constructions.

## 17. The recurring problem is now much more precise

**Three kinds of computational economy**

**Geometric economy**

How few intervals, bands, paths or connections can describe decompression?

*Substantial mathematical progress.*

**Acquisition economy**

How cheaply can those structures be obtained from the actual compressed input?

*Many new constructions, but consistently expensive realisations.*

**Evaluation economy**

Can the structure act directly on the output without expanding into comparable amounts of work?

*The major unresolved challenge.*

A decoder can have an extraordinarily economical geometry while being extremely expensive to construct and evaluate.

This is no longer merely a suspicion. Persistent I has demonstrated the phenomenon repeatedly across very different mathematical formulations.

I would now regard **preservation of economy under composition** as the central intellectual problem connecting its discoveries.

An object should not merely admit a compact description. Its construction, transformation and evaluation should preserve the computational advantages of that description.

## 18. What this means for the other Persistent researchers

These screenshots considerably strengthen the case for reciprocal interaction between the researchers.

| Researcher | Most valuable question arising from Persistent I |
|---|---|
| **II — Foundational invention** | Can shared templates, partial ordered networks and path grammars be unified in a representation that does not expand during composition? |
| **III — Inverse computational design** | Given exact supplied shared templates or endpoint actions, how low can real evaluation and delivery costs go? Which information can the writer dispense with? |
| **IV — Generative mathematics, if launched** | Can the repeated separation of computational consequence from underlying identity be formalised into a generative transformation law? |

I am increasingly interested in the potential fourth inquiry because the mathematical material for it is now quite concrete.

Consider the recurring sequence:

~~~mermaid
flowchart TD
    A[A construction requires an expensive object] --> B[Identify the consequence actually needed]
    B --> C[Discover a weaker sufficient observation]
    C --> D[Invent an alternative constructive operation]
~~~

Persistent I has independently performed variations of this intellectual operation throughout its inquiry.

What if the operation itself could be developed into mathematics?

That is considerably more concrete than merely asking Persistent IV to invent a general theory of algorithms.

It would have actual constructive transformations, counterexamples and experimental consequences from which to develop its theory.

## My updated assessment

I am more impressed by the mathematical development of Persistent I after reading this second instalment.

It has not remained committed to its initial RLE1 construction. It has moved through difference equations, anonymous computation, minimum covers, alternative MTF interpretations, recursive derivation, unequal-width algebras, partial permutations, incremental disclosure and forest contractions.

It has also systematically rejected expensive implementations rather than mistaking correctness for performance.

But the performance record remains disappointing. Even its most substantial mathematical breakthroughs have not yet translated into a faster fully paid decoder.

The distinction I would make is this:

**Persistent I has discovered numerous ways of changing what decompression means mathematically. It has not yet discovered a mathematical representation in which acquisition, transformation and evaluation are all economical at once.**

That is precisely where the interaction with Persistent III could become transformative. Rather than continuing indefinitely to invent increasingly compact constructors, we need to discover an extraordinarily cheap computational destination that those constructors might serve.

The assessment above is based on the new ten screenshots. I have not independently verified their proofs, instruction measurements or benchmark implementations, and the final positive-reweighting investigation is only partially visible. Part I has been committed; this second instalment remains here for now.

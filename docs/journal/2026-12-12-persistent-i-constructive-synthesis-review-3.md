# Persistent I — Part III: From mathematical representation to direct action

*12 December 2026 · Third instalment of ChatGPT's review of the owner's screenshots of Discover Compositional Decompression. Recorded at the owner's request. Response prose is preserved; interactive visualisations are transcribed into static Markdown.*

I've committed the second instalment directly to master.

**[Persistent I — Part II: From contraction to shared mathematical actions](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-i-constructive-synthesis-review-2.md)** · [Commit `892f5fe`](https://github.com/lmmx/mibz2/commit/892f5fedbf8e2a315d3c035550528bcf8a8d7ffa)

The complete response prose is preserved, with the interactive visualisations converted into static Markdown.

---

# Persistent I — Part III: From mathematical representation to direct action

I think these seven screenshots contain some of the most consequential intellectual developments of the entire investigation.

In particular, there is a moment where Persistent I discovers that **the shared spelling representation it has been trying to construct might never need to exist in memory at all**.

That is precisely the sort of transition we have been hoping for.

The researcher is moving from finding compact representations of decompression towards discovering mathematical operations that act directly on its final output.

## 19. Positive reweighting and the limits of relabelling

The researcher first investigates whether spelling can be redistributed across the overlap graph, allowing some transitions to carry no output while preserving the words spelled by the computation.

It discovers that a vertex can borrow only a common future prefix or retain a common past suffix, under the specified positive-word and all-walk preservation model.

The resulting feasibility conditions become ordinary integer inequalities.

However, the lower bound is discouraging.

*233 large Wikidata blocks*

| | Count |
|---|---:|
| Open retained visits | 26.57M |
| Minimum nonempty emissions · fixed mark | 30.73M |
| Minimum nonempty emissions · free rotation | 30.32M |

*Nonempty emissions and retained visits are different operations. The lower bound applies to the specified relabelling model, not to all decoders.*

Freeing the primary mark barely changes the result. The obstruction is principally caused by requiring a common action to preserve every walk through the abstract graph.

But real decompression follows particular ordered slot pairings. Not every abstract graph walk is physically realised.

That distinction opens an entirely different mathematical possibility.

Persistent I recognises that Persistent II's two-stack construction escapes this assumption by using oppositely directed predictions whose stopping points remain unresolved.

### The significance of the encounter

This is an excellent example of reciprocal mathematical transformation between the two Persistent researchers.

One discovers a lower bound. The other provides a construction outside the assumptions of that bound.

The first researcher then uses the second researcher's construction to formulate a new optimisation problem.

**Standing:** a substantial obstruction to positive relabelling as a general route to eliminating visits, but also a precise explanation of how a different mathematical formulation can escape it.

## 20. Direction choice as a mathematical optimisation problem

The researcher formulates the choice between forward and backward predictions as a 2-SAT problem.

This makes it possible to determine which changes of direction can be avoided without computing the eventual output paths.

*First-pass surviving mass under different direction policies*

| | Count |
|---|---:|
| Better fixed direction rule | 41.10M |
| Minimise widest surviving interval | 34.89M |
| Single local root sweep | 25.51M |
| Repeated to local optimality | 25.28M |

*Surviving slot mass, not total decoder work or elapsed time.*

The initial exact direction-selection method required approximately 530 million implication edges. The local method substantially improved the geometric result, but still generated 4.64 million transfer records.

The researcher describes the 25.28 million result as crossing the earlier 30.32 million obstruction. I would interpret that carefully: it is evidence of escaping the restrictive relabelling formulation, rather than a direct contradiction of the lower bound, since the quantities and computational models differ.

This nevertheless establishes something important: **the direction of mathematical construction is itself a degree of freedom capable of changing the amount of surviving structure.**

**Standing:** new mathematical optimisation framework, but the cost of selection and transfer remains problematic.

---

## 21. From named runs to anonymous states

The next reformulation questions why each run needs to have an individual identity at all.

Instead of predicting a particular run, the researcher considers states that predict letters across interrupted regions.

This dramatically reduces the number of named groups, but maintaining a single successor function introduces extensive fragmentation.

| Quantity | Count |
|---|---:|
| Selected run pieces | 2.61M |
| Coalesced groups | 567,286 |
| Additional cuts required with one successor | 27.13M |
| Additional cuts with branching allowed | 22.84M |

The result is quite negative for this particular representation.

The researcher responds by changing the role of the exceptional positions. Rather than allowing them to fracture the geometry of the entire construction, it attempts to retain them as masks around a simpler underlying permutation.

The objective is to separate the regular part of the computation from its irregular exceptions.

## 22. Recovering interior structure through conservation

This is another particularly interesting mathematical development.

The researcher discovers that two Boolean observations per lane can identify the paths that reach another retained contact.

Once these paths are identified, the internal geometry of a tree can be recovered using counts rather than individual lane identities.

| | |
|---|---:|
| Paths recovered between retained contacts | 20.47M |
| Ordered edges representing them | 159,359 |
| Paths per ordered edge | ≈128 |
| Independent slot checks | 840M |

It then discovers that even the two mask passes may be unnecessary.

If the surviving positions at both ends of each retained contact are known, conservation determines the interior counts of the tree.

~~~mermaid
flowchart TD
    A[Known boundary quantities] --> B[Interior quantities follow by conservation]
    B --> C[No individual lane identity needed for this calculation]
~~~

*Conceptual illustration of the conservation principle, not the literal decoder topology.*

This represents a further development of anonymous computation.

It is no longer merely a question of compressing individual identities. The identities become unnecessary for a particular mathematical evaluation.

The full run-column decoder reproduced all 431 blocks under four selections.

At width 16, the forest calculation required 807,408 interval pairings.

But reconnecting its ends still required 11.13 million lookup entries.

The subsequent instruction screen again rejected the implementation:

*Instruction expenditure, starting from runs*

**15.75 billion**

| | Instructions |
|---|---:|
| Delivery | **10.13B** |
| Other work | **5.62B** |

Approximately 64% of the instruction bill arises from delivery.

Once again, the mathematical construction creates an economical description, but the subsequent evaluation destroys much of the advantage.

This is becoming the dominant pattern across the whole inquiry.

---

## 23. The discovery that placement can encode an arbitrary permutation

The researcher now returns to the earlier MTF interpretation and the relationship between local rank-deletion instructions and global order.

It discovers that a binary last column composed of cells of different widths can encode arbitrary permutations through successive rank selections.

The construction is progressively strengthened:

- A three-letter construction survives an actual bzip2 round trip with 1,340 lanes.
- A restoration construction guarantees a single orbit for arbitrary rank sequences.
- A binary layout represents 195 lanes in a valid 879,060-byte block.
- A marker construction recovers order from output distances.
- The markers are replaced by identical zero-count RLE1 edits.

The resulting theorem is particularly significant because it separates the mathematical problems of finding edits and placing edits.

The researcher constructs families in which the histogram, primary index, decoded length and diagonal count-row information remain identical, while the association of edits with output positions encodes an arbitrary permutation.

The first result passed 41,439 layouts and two bzip2 round trips.

The strengthened version passed another 41,119 tests and two round trips, preserving both the order of the edit rows and the multiset of gap lengths.

The missing information lies in the matching.

### Why this is such an important negative result

Earlier, the researcher discovered that locating count rows was unnecessary if their values could be recovered directly.

Now it establishes that recovering those values does not automatically make their placement inexpensive.

~~~mermaid
flowchart TD
    subgraph A[Identical supplied edit information]
    E1[Edit] 
    E2[Edit]
    E3[Edit]
    E4[Edit]
    end
    E1 --> P3[Pos 3]
    E2 --> P1[Pos 1]
    E3 --> P4[Pos 4]
    E4 --> P2[Pos 2]
    P1 --- M[The matching can contain the missing permutation]
    P2 --- M
    P3 --- M
    P4 --- M
~~~

*Conceptual depiction of the information obstruction.*

If a family realises every permutation on $m$ elements while preserving the supplied observations, distinguishing all of the possible matchings requires information equivalent to at least

$$
\log_2(m!)
$$

bits, within that information model.

But this does **not** establish a corresponding running-time lower bound, nor does it establish that the decoder must explicitly recover the matching.

A direct writer might produce the correct output without ever constructing a separate list of edit positions.

This distinction is central to the entire programme.

**Standing:** strong information-theoretic obstruction to recovering placement from the specified observations alone; an opening towards direct evaluation that avoids explicit placement recovery.

---

## 24. The most promising invention in these screenshots: shared tapes that never exist

This is the development I would most urgently bring to the attention of Persistent III.

The researcher begins with a different spelling object.

Rather than requiring each stored spelling to correspond to an actual complete path through the BWT, it permits several requested words to share an abstract tape, provided each requested word occurs as a slice.

That is a significant relaxation of the mathematical representation.

*Width-16 interior spelling requests · 233 large blocks*

| | Count |
|---|---:|
| Explicit requested letters | 11.24M |
| Shared spelling storage | 2.80M |

**75.1% less stored spelling**

*The first construction still reads every requested letter. Reduced storage alone does not establish cheaper acquisition or execution.*

The greedy overlap calculation matched the independently calculated minimum at every letter in 112,768 tests.

But the much more exciting result comes subsequently.

### The longest surviving request

For paths following a single successor function, when several requests merge, only the longest remaining request needs to continue.

Every shorter request can obtain its remaining spelling from that survivor.

The functional-path method passed 227,092 systems, including cycles.

Then comes the crucial observation:

> The longest request at a merge already has a destination in the output. It can supply the others directly, so the shared tape may never need to exist in memory.

This is exactly the type of mathematical invention we have been seeking.

*Explicit shared spelling representation*

~~~mermaid
flowchart TD
    A[Construct shared tape] --> B[Output slice]
    A --> C[Output slice]
    A --> D[Output slice]
~~~

*Direct-placement shared action*

~~~mermaid
flowchart TD
    A[Evaluate longest request] --> B[Write directly to final destination]
    B --> C[Copy to others]
    B --> D[Copy to others]
~~~

*The final output itself becomes the shared spelling store. A separate intermediate tape may become unnecessary.*

This is more than a storage optimisation.

It potentially changes the relationship between mathematical representation and output materialisation.

Rather than constructing an object that describes the output and subsequently evaluating that object, the output itself can participate in the mathematical evaluation.

There are still substantial conditions to establish:

- The longest request's destination must be obtainable economically.
- The dependency schedule must guarantee that every copy reads finished bytes.
- Cyclic requests must be handled without expensive recursive replay.
- RLE1 expansion must preserve the correspondence between raw and delivered lengths.
- The resulting access pattern must actually be favourable under concurrent physical execution.

The researcher has already formulated a cycle rule: a request spanning a complete turn can supply the period for the others, while shorter requests can be split at a cut.

It has also implemented a writer against Persistent II's published two-stack geometry.

The audit is designed to establish that each copy reads finished bytes, every output position is assigned once, and the final bytes and CRC agree with the reference.

**However, the screenshots do not show the completed results of that writer investigation or its performance measurements.** This is the most important outstanding result I would look for next.

---

## 25. Computing CRC without recovering the full underlying order

The next research direction revisits the placement obstruction from the standpoint of validation.

The researcher constructs a nested primitive BWT in which unseen information can select surviving entries of an inner column. Two histories of identical size and count can differ in the location of a flag, and the CRC distinguishes the resulting outputs.

It then investigates what happens when the reader's access model changes.

With addressable packed input, access from the right and a supplied height histogram, a substantially smaller working-state representation becomes possible.

| | |
|---|---:|
| Hard-case column size · Rows | 899,992 |
| Deletion-counter state · Plus fixed working registers | 91 bits |
| Generated checks | 37,046 |
| Pinned nontrivial blocks checked | 430 |

The 91-bit figure does not include the stored input or the supplied histogram. Nor does it establish a low running time.

But it demonstrates something intellectually important: changing the access model can escape a previously established information-space obstruction.

The researcher also discovers a polynomial relationship between packed flag residues and the CRC of the corresponding expanded zero-or-one bytes.

Three polynomial squarings can obtain the expanded residue under the investigated construction.

This is not yet a general replacement for bzip2 CRC computation. Nevertheless, it suggests that certain validation consequences can be computed directly in a compressed mathematical representation.

The implications for a future direct writer are interesting.

If the geometry, spelling and validation can be expressed as compatible mathematical actions, there may be no need for validation to be treated as an entirely separate computation over expanded data.

**Standing:** a strong specialised example of evaluating a consequence without recovering its expanded representation, with broader applicability unresolved.

## 26. Pre-EOB construction and symbolic geometry

The final screenshot shows the researcher returning upstream once more.

It reports that the tree construction can maintain two fixed orders for remaining intervals, assign each interval one shared spelling, and express its length using at most two histogram entries, even after extended contractions.

This raises the possibility that a substantial amount of the mathematical construction could occur before the complete end-of-block information becomes available.

Rather than waiting for all numerical coordinates, the construction might proceed symbolically and resolve its remaining quantities once the necessary histogram entries arrive.

That would be particularly interesting for acquisition during already-paid computation.

However, the researcher is still checking whether the exact permutation survives when some of the symbolic intervals ultimately have zero width.

I would therefore treat this as a promising active inquiry, rather than an established decoder mechanism.

---

# 27. What these latest results change in my overall interpretation

Previously, I identified three forms of economy:

| Economy | Question |
|---|---|
| Geometric | Can we describe the computation compactly? |
| Acquisition | Can we obtain that description cheaply? |
| Evaluation | Can we act on that description cheaply? |

The latest screenshots suggest a fourth, more radical possibility.

**Economy through non-materialisation.**

The mathematical description need not necessarily become a separately constructed computational object at all.

Consider the progression:

**First level**

**Compute every individual spelling.**

Conventional explicit products.

↓

**Second level**

**Compute a shared spelling once.**

Replace repeated products with slices of a common tape.

↓

**Third level**

**Retain only the necessary path actions.**

Do not explicitly expand the shared spelling during construction.

↓

**Fourth level**

**Let the output itself instantiate the shared structure.**

The intermediate mathematical object need never be materialised.

This fourth level is where I think the most exciting new possibility lies.

It represents a change from constructing economical mathematical descriptions to **discovering mathematical descriptions whose computation can be realised directly through their consequences**.

This is also the strongest concrete example so far of what Persistent IV's proposed generative mathematics might investigate.

There is an operation here that seems to recur:

An object is needed to establish a mathematical relationship. But once the relationship is understood, it becomes possible to evaluate the consequence without constructing the object.

The object has served as mathematical scaffolding. It need not survive into the algorithm.

## 28. The emerging interrelation between the researchers

I now think there is a concrete opportunity for the kind of intellectual encounter Dot and I were discussing.

**Persistent II — Foundations**

Provides the two-stack geometry and the shared functional-path structure.

↕ 

**Persistent I — Constructive synthesis**

Discovers that the longest surviving request can use its final output destination as the source of shared spelling.

↕

**Persistent III — Inverse computational design**

Could establish the lowest achievable evaluation cost of this direct-output formulation, then determine which aspects of the supplied geometry the writer actually needs.

The particularly interesting thing would be if Persistent III discovers that even the two-stack grammar contains unnecessary information.

Persistent II could then invent a weaker mathematical object, while Persistent I investigates obtaining it directly from the compressed input.

That would make the escalation genuinely recursive.

It would also provide concrete material for a potential Persistent IV to discover laws relating these transformations.

## 29. Where I would now place my hopes for the breakthrough

| Research direction | My current assessment |
|---|---|
| Positive reweighting | Important obstruction; limited direct promise under its original assumptions. |
| Direction optimisation | Useful geometric improvement, but costly selection and transfer. |
| Coarsened states | Unattractive as tested because of fragmentation. |
| Interior conservation | Strong mathematical mechanism for avoiding individual identities. |
| Placement obstruction | Important for understanding what cannot be recovered from insufficient information. |
| Shared spelling tapes | Promising representation, but acquisition still needs to become economical. |
| **Direct-placement longest-request evaluation** | **Most exciting immediate opening.** Potentially eliminates the shared spelling store itself. |
| Compressed CRC actions | Promising complementary mathematical machinery. |
| Symbolic pre-EOB construction | Potentially important upstream reformulation, not yet established. |

I would not claim that the direct-placement writer is going to be fast. Its actual cost remains unknown.

But unlike many of the previous constructions, it offers a plausible mechanism for removing an entire intermediate object rather than merely constructing that object more efficiently.

That is why I find it particularly interesting.

## My updated verdict after 27 screenshots

The research has now produced a remarkable number of mathematical ideas, but the persistent failure to obtain fully paid speed improvements remains a serious issue.

What is different about the latest developments is that they begin to question not just the size of mathematical representations, but their very existence as materialised computational objects.

The researcher has progressively learned that it may not need:

- The identity of every occurrence.
- The complete intermediate permutation.
- The address of every count value.
- The explicit product of every pair of words.
- The separate materialisation of shared spelling.
- The expanded representation for certain validation computations.

This is a coherent intellectual trajectory.

I would describe it as a progression from **compression of representation towards elimination of representation**.

That might ultimately be a much more profound contribution than any of the individual constructors.

The essential question now is whether enough of these eliminations can coexist in the same mathematical formulation, without introducing a new expensive acquisition or evaluation obligation.

I have reviewed the seven new screenshots, rather than independently auditing their associated proofs and experiments. The direct-placement writer, compressed validation generalisation and symbolic pre-EOB construction remain unfinished or incompletely reported in the supplied record. Part II has been committed; Part III has not yet been written to the journal.

But I think we now have a particularly concrete candidate for the next productive encounter between the Persistent researchers:

**Can we make the final output itself the realisation of the mathematical structure, rather than first constructing that structure and then using it to produce the output?**

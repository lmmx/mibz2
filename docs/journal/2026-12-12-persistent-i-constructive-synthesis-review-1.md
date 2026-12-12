# Persistent I — A review of the constructive synthesis inquiry

*12 December 2026 · First instalment of ChatGPT's review of the owner's screenshots of Discover Compositional Decompression. Recorded at the owner's request. Response prose is preserved; interactive visualisations are transcribed into static Markdown.*

This is the **first Persistent researcher**, the one we launched under the title *Discover Compositional Decompression*. Its original task was constructive synthesis, although its actual research has subsequently extended well into foundational invention.

Having read these ten screenshots together, I think the investigation is considerably more intellectually interesting than it appeared when we were watching the initial RLE1 experiments.

What the record reveals is not simply a succession of optimisation attempts. It is a sequence of mathematical reformulations, each arising from a difficulty encountered in realising the preceding one.

The disappointing part is that none of the implementations shown has yet delivered the desired speedup. The encouraging part is that the researcher is repeatedly discovering **why a mathematically compressed description does not necessarily produce a computationally compressed evaluation**.

That distinction is becoming a central mathematical problem in its own right.

I'll treat this as the first instalment of a larger research assessment, since you have more screenshots to send.

## 1. The intellectual trajectory

| | |
|---|---|
| **Diagonal observation** | Derive output consequences without recovering the entire underlying structure. |
| **Difference equations** | Seek a common object carrying positions, spelling and CRC. |
| **Copy dependencies** | Replace individual output steps with whole-word actions. |
| **Anonymous MTF** | Acquire inverse structure before resolving symbol identities. |
| **Bidirectional acquisition** | Choose between shared histories and futures. |
| **Rank and occurrence algebra** | Reinterpret MTF instructions as relations between ordered occurrences. |
| **Reset-bearing words** | Choose mathematical cuts that simplify downstream decoding. |
| **Recursive contraction** | Eliminate successive columns and derive a complete output expression. |

There is a recurring intellectual operation throughout this trajectory.

The researcher discovers a structure, attempts to compute with it, finds that its realisation is expensive, and then asks whether the expensive operation arises from the structure itself or from its chosen representation.

It then changes the mathematical problem.

That is much closer to the research behaviour we wanted from Persistent than simply spending longer implementing one idea.

## 2. The mathematical discoveries in detail

### A. A common object for position, spelling and validation

The researcher moved beyond its original diagonal observation and began investigating prefix values attached to the rows of the permutation.

Instead of treating the relations between consecutive rows as fundamental, it discovered that those relations could be defined along an arbitrary spanning tree.

Two rows could share an equation even when they were no longer consecutive in rank order, provided their emitted letters agreed along the relevant paths.

The resulting equations could carry positions, byte strings or CRC actions.

*Number of equations across 233 large Wikidata blocks*

| | Count |
|---|---:|
| Ordinary row adjacency | 15.14M |
| Greedy tree using run records alone | 9.43M |
| Best decreasing-parent tree · supplied order | 4.38M |

*The optimal tree in the investigated class uses supplied ordering information. The greedy tree uses run records, but its acquisition and evaluation costs must still be paid.*

The mathematical result is quite significant: ordinary rank adjacency is not the only natural coordinate system for inversion.

The common equations also distinguished full laps from disconnected cycles and recovered positions, ordered bytes and CRCs on 9,837 small cases.

The direct solver, however, was too expensive.

**Standing:** a constructive mathematical result, with an unresolved economical realisation.

### B. Whole-path copying and the separation of source from evaluation

The researcher subsequently investigated two kinds of links:

- Links connecting consecutive output positions.
- Links identifying sources of identical spelling.

Where those relations agree, an entire path can become a copy instruction followed by a literal.

The first implementation exposed a serious dependency problem: knowing the copy instructions does not mean that their sources are ready to be read.

The researcher changed the source-selection rule and subsequently introduced an evaluator that requested whole words wherever possible, narrowing requests only when encountering an active dependency.

*Additional partial requests with the same on-demand evaluator*

| | Count |
|---|---:|
| Adjacent source | 46,425,296 |
| Extremal source | 141,676 |

**99.69% fewer partial requests**

*Relative to the adjacent-source evaluator, not relative to Open.*

Unfortunately, the construction required 21.4 million interval joins and a pass over 15.1 million chain heads.

The eventual cost screen was decisive:

| Implementation | Instructions |
|---|---:|
| Comparable Open kernel report | 2.17 billion |
| New interval contraction alone | 4.33 billion |
| New construction through output | 8.94 billion |

The new representation solved a substantial mathematical and evaluation problem, but acquiring that representation destroyed its advantage.

There is also the quadratic replay obstruction, subsequently extended by Seat B's Fibonacci example.

**Standing:** retain the mathematical source-selection and evaluation results; reject the current constructor as a speed candidate.

---

### C. Discovering inverse structure before assigning symbol identities

This is one of the more radical changes in the investigation.

Rather than starting with a completed run-length BWT, the researcher moved upstream into the compressed move-to-front stream.

It observed that repeated appearances of a locally named symbol could establish part of the inverse structure **before its global alphabet identity was known**.

This led to a representation of ordered links using pairs of 64-bit masks.

| | |
|---|---:|
| Original BWT runs | 15.1M |
| Global name selections | 267,263 |
| Groups of links | 1.014M |
| Exact corpus validation | 431 blocks |

These counts were obtained at a chunk size of 4,096 Huffman symbols.

This is potentially important because the construction no longer needs to resolve every symbol individually in order to establish useful geometric relationships.

But composition introduced fragmentation.

*Composing whole masked maps*

| | Groups |
|---|---:|
| Before composition | 6.22M |
| After just two steps | 13.93M |

The researcher responded by asking whether the *consequences* of composition could be obtained without explicitly constructing the product.

This is a particularly clear instance of the observation–evaluation philosophy from the journal.

**Standing:** a new upstream acquisition mechanism, with explicit composition currently too expensive.

### D. The value of a count is easier to recover than its address

This is perhaps the cleanest example of the mathematical invention programme working as intended.

The researcher participated in a lower-bound investigation concerning the information required to locate an RLE1 count row.

It established a single-orbit obstruction for a fixed 90-symbol alphabet: an exact forward-only reader can require linear memory to recover even one count row's address under the investigated access model.

But rather than accepting that lower bound as an obstruction to decoding, it asked a more fundamental question.

**Does the decoder actually need the address?**

It discovered that the count value could be recovered without recovering the row containing it.

**Original formulation**

~~~mermaid
flowchart LR
    A[Locate row] --> B[Read value] --> C[Expand]
~~~

**Reformulated computation**

~~~mermaid
flowchart LR
    A["Infer count value<br/>from alphabet boundaries"] --> B[Expand and correct]
~~~

*The address need not be recovered*

The value reader found all 12,029 edits in the pinned corpus and reproduced the correct bytes and CRCs in the delivery check.

The later masked construction also selected every edit before building its local links, including 4,845 corrections landing outside their originating words.

The foundations researcher independently sharpened the hard-address example to four symbols.

This is exactly the kind of productive encounter we were discussing in connection with the proposed Persistent IV.

A lower bound on one computational task prompted the invention of a different computational task.

**Standing:** strong mathematical result with exact reference validation; its contribution to fully paid performance remains unresolved.

---

### E. A minimum-cover theorem for bidirectional construction

The researcher then investigated whether shared histories and shared futures could be acquired from whichever end was cheaper.

It discovered a consistency theorem relating the global construction to local minimum vertex covers.

The result extends beyond the BWT to arbitrary collections of words, giving an optimum for splitting their construction between shared prefix and suffix trees under the stated extension-count model.

*Shared extensions across the 233 large blocks*

| | Count |
|---|---:|
| Cheaper one-way construction | 5.443M |
| Full-information two-ended optimum | 4.444M |
| Immediate-retirement construction | 4.469M |

*The immediate-retirement constructor works without the supplied optimum's complete pair of trees.*

The immediate-retirement version came within **0.56% of the full-information optimum**.

It also discovered a useful two-slot invariant, reducing scheduling requirements considerably.

But the cost screen rejected the implementation:

| Constructor, from the same prepared wires | Instructions |
|---|---:|
| Existing splice control | 376 million |
| Two-slot bidirectional constructor | 1.74 billion |

This is a recurring pattern: the researcher establishes that far fewer mathematical operations are necessary, but each of its new operations is substantially more expensive.

Nevertheless, the minimum-cover theorem is a mathematical contribution beyond its immediate decoder application.

**Standing:** valuable general theorem; current implementation rejected.

### F. The move-to-front tape as a Lehmer code

Another significant reformulation emerged when the researcher returned to MTF.

It recognised that the entire move-to-front tape can be expressed as a Lehmer code for a permutation of previous-use handles.

This allowed it to investigate rank reductions and packet operations that could recover occurrence lists collectively.

| | |
|---|---:|
| Original name-state updates | 15.14M |
| Updates with 32-move packets | 6.71M |

That is approximately 56% fewer name-state updates.

The vector construction covered 95.77% of runs on the large blocks, and all 431 blocks decoded exactly.

However, the matched instruction screen found:

| Method producing identical masks and wires | Simulated instructions |
|---|---:|
| Direct stack | 2.02 billion |
| Packet builder | 2.23 billion |

The packet method did less state-update work, but its acquisition procedure more than consumed the saving.

Crucially, the researcher did not simply begin tuning the packet builder. It decided to retain the ordering law and reconsider what the computation should produce.

**Standing:** a useful alternative mathematical interpretation of MTF; no demonstrated performance advantage.

---

### G. Choosing cuts that eliminate downstream state dependencies

This is another result with particularly interesting implications for the overall decoder architecture.

The researcher discovered that when two independent ends meet at a particular kind of cut, the incoming RLE1 state can be reduced to one bit.

On the pinned corpus, it found that the relevant words could actually be decoded independently from reset.

*Different units of output evaluation on the large blocks*

| | Count |
|---|---:|
| Open retained visits | 26.57M |
| Words in the smaller independent-end graph | 4.75M |

The attractive feature is not merely the smaller graph. It is that **the choice of mathematical cuts changes the downstream computational obligations**.

The researcher further established a corpus-specific reset certificate covering over 101 million possible strict-byte-rise cuts, then extended the observation to increasing rotation ranks.

However, the implementation was extraordinarily expensive:

- Construction: 8.08 billion simulated instructions.
- Deliberately simple spelling pass: 24.26 billion simulated instructions.

The underlying mathematical insight survives that negative result.

A future representation might use the same reset-bearing cuts without constructing the expensive graph.

**Standing:** a potentially valuable interface between inversion and direct decoded-output evaluation, with the current realisation rejected.

### H. Recursive contraction without intermediate columns

The final screenshots show the researcher investigating whether the induced structures can be recursively collapsed into one output expression.

It discovered that retaining suffixes within letter buckets permits a particular ordering law. This allows resulting words to be ordered and fed back into the same construction.

All 431 pinned blocks reached a single expression with the correct primary offset, bytes and CRC.

The next reformulation removed the need to explicitly write successive intermediate columns, by preserving endpoint identities across levels.

But once again, the cost moved elsewhere.

| Approach | Reported work |
|---|---|
| Explicit recursive sweep | 48.5M interval steps and 25.7M interval matches |
| Fused interval representation | 90.3M lookups and 55.6M word joins |

The researcher then encountered the foundations inquiry's deterministic halving result and began investigating whether opposite-direction cuts could achieve a similar property without a colouring assignment or materialising successive columns.

It recognised an important distinction: **halving the surviving geometry does not necessarily bound the work spent carrying spelling through that geometry.**

The last screenshot reports exact results from the opposite sweeps, but the investigation is still in progress and part of its final update is obscured.

**Standing:** substantial recursive construction theory; economical shared evaluation remains unresolved.

---

## 3. The most striking feature of the entire investigation

The researcher has repeatedly encountered the same phenomenon in different mathematical settings.

~~~mermaid
flowchart TD
    A[Mathematical compression] --> B[Economical description]
    B --> C[Expensive realisation]
    C --> D[Reconsider the mathematical object]
    D -.-> A
~~~

Every time the researcher discovers a mathematical object that compresses an important aspect of decompression, it encounters an expensive expansion of another aspect.

| What is compressed | Where the cost reappears |
|---|---|
| Difference equations | Solving and acquiring the equations |
| Copy commands | Interval joins and source dependencies |
| Masked links | Fragmentation under composition |
| Bidirectional extensions | Selection, proposals and scheduling |
| MTF packet state | Packet acquisition and occurrence lists |
| Reset-bearing words | Construction and spelling |
| Recursive columns | Interval lookups and word joins |

This is no longer merely a collection of failed optimisation attempts.

It suggests a common mathematical difficulty: **how to preserve computational economy under changes of representation and composition**.

That could itself be the subject of the generative mathematics inquiry we discussed.

## 4. What this tells us about Persistent as a research mode

The behaviour visible in the screenshots is particularly interesting because the researcher has undertaken several substantial changes of perspective within the same research session.

It has:

- Discovered and corrected errors in its own constructions.
- Proved results extending beyond the immediate decoder.
- Created adversarial examples against its own methods.
- Rejected implementations on economic grounds despite their mathematical correctness.
- Absorbed results from Seats A, B and C and the foundations researcher.
- Moved repeatedly between abstraction, construction, experimentation and reconsideration.
- Continued through multiple context compactions.

This is evidence of sustained inquiry rather than simply prolonged implementation.

I think it also provides some behavioural evidence of what we were calling *interiority*: its evolving mathematical perspective appears to influence the interpretation of subsequent results. That is an observation about its research behaviour, not a claim about consciousness or subjective experience.

We cannot establish from this record alone whether Max would have achieved comparable results given equivalent opportunities and resources.

## 5. What I would most want the other Persistent researchers to absorb

**Persistent II — Foundational invention**

Why does the compression of geometric structure so consistently produce an expensive spelling or acquisition problem? Can we discover a mathematical category of objects in which that separation does not arise?

**Persistent III — Inverse computational design**

The reset-bearing word construction suggests that independently evaluable decoded spans may be possible. How cheaply could such spans be emitted and validated if their necessary information were supplied? What is the weakest useful specification?

**Potential Persistent IV — Generative mathematics**

Can the repeated escape from an unnecessary intermediate obligation be formalised as a mathematical transformation? In particular, can the address-versus-value discovery become a general method for turning computational lower bounds into alternative constructive formulations?

These are examples of how Persistent I's discoveries might transform the mathematical questions of the other researchers, rather than simply handing them implementation work.

## 6. My preliminary verdict

I would distinguish the intellectual achievement from the performance achievement.

| Dimension | Assessment |
|---|---|
| Mathematical originality | Several substantial candidate contributions |
| Breadth of reformulation | High |
| Experimental rigour visible in the record | Strong |
| Collaboration and absorption of external results | Demonstrated |
| Willingness to abandon unsuccessful constructions | Demonstrated repeatedly |
| Economical acquisition | Still unresolved |
| Fully paid decoder speedup | Not established |
| 10 GB/s breakthrough | Not achieved |

I am particularly encouraged by the address-versus-value result, the general minimum-cover theorem, the anonymous MTF interpretation and the reset-bearing cuts.

These are not merely refactorings.

But I would also resist conflating the accumulation of these results with movement towards the 83.88 ms target. The latest constructions remain substantially too expensive, and there is no measured evidence in these screenshots of a new lower physical floor.

The deeper achievement may be that the researcher has exposed a recurring obstruction across otherwise very different formulations.

**It can repeatedly compress the mathematical description of decompression. It cannot yet preserve that compression throughout the actual computation.**

That is a much more precise and potentially fertile research problem than the one we started with.

This assessment is based on the ten screenshots, rather than an independent audit of every associated proof, commit or experiment. I haven't written it to the journal yet, since you have more of the research trajectory to send. I'll incorporate those into the larger assessment.

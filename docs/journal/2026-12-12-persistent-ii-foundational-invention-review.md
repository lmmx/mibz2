# Persistent II — Reformulate Decompression Mathematics

*12 December 2026 · ChatGPT's review of the owner's screen recording. Response prose is preserved; interactive visualisations are transcribed into static Markdown. The original chat attachment is not included in this journal entry.*

I've extracted **77 screenshots** from your 57.7-second screen recording, using changes between successive frames to identify the stationary periods between your swipes. I've reviewed them in chronological order.

**Download all 77 extracted screenshots** (original chat attachment: `Persistent_II_extracted_screenshots.zip`)

*PNG images, numbered and timestamped · 18.6 MB*

This is the longest and arguably the most mathematically foundational investigation of the three.

It is also quite distinct from what Persistent I has been doing. Persistent I repeatedly discovers unnecessary computational obligations and invents ways around them. **Persistent II is particularly concerned with discovering mathematical invariants that make entire classes of algorithms possible, with provable guarantees about their construction and evaluation.**

It originated several of the mathematical structures that the other two researchers and the Antigravity swarms are now using.

There are also some important new performance results in this recording that we hadn't previously discussed.

---

## 1. The original intellectual ambition

Persistent II was launched under the prompt:

**Foundational mathematical invention: reformulating decompression**

We explicitly asked it to develop its own mathematical perspective before examining the constructive synthesis researcher's work.

One of the central instructions was:

> Do not assume that the existing decomposition of the decoder, its intermediate objects, its permutation representation or its notion of construction and evaluation are fundamental.

And:

> What is decompression fundamentally a mathematical instance of?

Unlike Persistent III, it was not primarily commissioned to establish an economical physical destination. Unlike Persistent I, it was not primarily commissioned to synthesise the existing constructive results.

Its purpose was to discover a different mathematical setting altogether.

Looking at the trajectory, I think it has taken that brief seriously.

## 2. The overall research trajectory

| | Phase | |
|---|---|---|
| 01 | **Alternative coordinate systems** | One-record scheduling, linear response, address-register representations. |
| 02 | **Monotone phrase induction** | Recursive grammars and directional cuts that halve the surviving geometry. |
| 03 | **Deterministic contraction theory** | Gap-path bounds, four-colour constructions and bounded connection halving. |
| 04 | **Geometry and computational price** | Graph cuts, dictionary costs, rectangular partitions and horizontal joins. |
| 05 | **Packed and predictive inversion** | Sparse landmarks, packed histories, anonymous wires and recursive prediction. |
| 06 | **Two weighted stacks** | Independent forward and backward matching, with shared paths and provable work bounds. |
| 07 | **Right-end address geometry** | Recover placement and copy relationships without constructing a path rulebook. |
| 08 | **Direct output and contour mathematics** | Compact copy programs, bounded replay and efficient dependency resolution. |
| 09 | **Scalar height theory** | Replace path geometry with local minima, Cartesian trees and signed word actions. |
| 10 | **Return to the compressed input** | Anonymous previous-use handles, recency masks and hierarchical rank composition. |

The important distinction is that these are not ten independent experiments. Each phase arises from mathematical limitations encountered in the previous one.

# 3. The research phases

## Phase I — Questioning the coordinates of decompression

*Recording approximately 00:00–00:08*

The researcher begins with a simple observation: of the approximately 15.14 million runs in the large Wikidata blocks, 10.85 million have width one.

It asks whether move-to-front instructions could operate directly on output addresses, potentially making decoding a letter, counting it and placing its contribution aspects of one operation.

One early invention represents an unresolved interval by a single scheduled record. Its two endpoints have fixed positions, so the construction can decide which end will be read first without maintaining both writes.

| | |
|---|---:|
| Original scheduled writes | 3.82M |
| Revised scheduled writes | 1.92M |

The prototype reproduces all 431 blocks and passes hundreds of thousands of small checks.

However, its timing is poor: approximately 1.73 seconds from entropy symbols to inverse text, against 0.34 seconds for Open.

The researcher also investigates an explicit linear-response formulation, finding that it contains approximately 1.85 trillion nonzero terms on the large blocks. Even changing the basis leaves a lower bound of at least 34.83 million scalar terms in the model being examined.

This is an interesting early negative result. It establishes that changing mathematical coordinates does not automatically eliminate the underlying computational work.

### The address-register experiment

The researcher then investigates whether the current address could encode part of its successor's address, while simultaneously determining what to emit.

It obtains an exact 16-bit transition representation with approximately 2.94 bytes of layout per visit.

A cache model suggests a reduction in traversal fills from 6.88 million to 4.35 million. But construction costs consume the advantage, and subsequent measurements show that including dirty evictions increases total traffic.

**Standing:** several exact alternative representations, but no established economic advantage. The research begins moving from address representation towards structural contraction.

---

## Phase II — Decompression through monotone words

*Recording approximately 00:08–00:13*

The next major mathematical invention arises from considering the ordering of letters along the decoded text.

The researcher proposes splitting the text into strictly increasing phrases, then recognises that allowing equal neighbours provides a stronger contraction.

On a nonconstant cycle, choosing the appropriate nondecreasing or nonincreasing phrases leaves at most half as many surviving positions.

Equal-letter stretches introduce feedback, but that feedback can be handled collectively through rotations and quotient calculations.

The researcher then proves that the resulting phrases can be ordered without explicitly sorting their complete spellings.

*Successive interval counts on the first large block*

| | Count |
|---|---:|
| Original intervals | 51,184 |
| First reduction | 31,116 |
| Second reduction | 17,791 |
| Third reduction | 10,420 |

This leads to a complete grammar-producing decoder that never explicitly constructs or traverses a row-by-row successor table.

Across the large blocks, it creates 28.18 million grammar rules. Only 1.33 million have more than one direct consumer.

That is a crucial discovery: most of the apparent grammatical structure does not actually need to become independently reusable material.

The implementation that detects sharing during construction is exact, but still takes approximately 2.37 seconds from supplied runs, compared with 0.36 seconds for Open including its run front end.

### An important failure

Reordering the character buckets reduces the first-round surviving mass dramatically, from 103.29 million to 75.81 million positions.

Yet the total word products increase from 27.89 million to 28.27 million.

This is a particularly clean demonstration that:

**Reducing the size of an intermediate mathematical object is not necessarily equivalent to reducing the total computation.**

That becomes an enduring theme of Persistent II's inquiry.

---

## Phase III — Deterministic connection halving

*Recording approximately 00:12–00:15*

This is one of the most important contributions from the foundations researcher.

It discovers that the gaps between neighbouring rows have a useful structural property: newly created gaps cannot simply develop into arbitrary new continuation paths.

That makes it possible to bound the work of recursive contraction through the original gap-path structure.

The researcher develops a deterministic construction in which every relevant connection path is halved, without needing to discover the complete paths first.

On a specially constructed 898,470-row stress case, the method uses just 53,101 interval advances and one power rule.

The general decoder reproduces all 431 pinned blocks.

Its validation includes:

| Test | Reported count |
|---|---:|
| Marked gap cases | 197,044 |
| Adjacent-pair checks | More than 95M |
| Open-path checks | 664,404 |
| Cyclic-path checks | 53,501 |

The resulting construction admits a compressed work bound governed by the original gap-path lengths, rather than the full number of rows.

This is a genuine mathematical advance.

But across the real large blocks, the construction still creates 26.85 million grammar rules, approximately the scale of Open's 26.57 million retained visits.

The researcher publishes the [deterministic halving theorem](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0345-foundations-connection-halving.md), explicitly separating the guarantee from any physical speed claim.

**Standing:** a powerful foundational result about the complexity of contraction. Its direct implementation is not yet a plausible performance breakthrough.

---

## Phase IV — Introducing interaction economics into mathematical geometry

*Recording approximately 00:14–00:20*

This phase is particularly interesting in light of your original hybrid-systems and ideal-parts programme.

The researcher recognises that the choice of which regions to process collectively has interacting costs.

Removing more literal visits may introduce more boundaries, switches and spelling material.

It develops an exact minimum-cut model for choosing between literal processing and interval processing.

One choice reduces switching positions from 4.89 million to 2.40 million and reduces literal rows by 9%.

But it also increases the number of intervals by 40%.

A subsequent experiment demonstrates why the original objective is insufficient: even the optimum under the switching model can cause considerably more dictionary expansion.

### A new geometric interpretation

The researcher then discovers that a shared word can be interpreted as a rectangle.

~~~text
                  Number of uses
               ┌──────────────────┐
               │                  │
Spelling       │                  │
length         │                  │
               │                  │
               └──────────────────┘
        One shared word, many occurrences
~~~

*Conceptual representation of the researcher's rectangular interpretation of shared spelling.*

A rectangle's width represents the number of uses of a shared word; its height represents spelling length.

The total widths price visits. The total heights price stored dictionary bytes.

Choosing a decoder representation therefore becomes something resembling a minimum-perimeter partition problem.

Under equal weights for these quantities, its lower bound is 19.53 million units, against 38.45 million for the best sampled global threshold.

That is an important indication of potential headroom within the specified model.

Choosing horizontal joins by path length then reduces the retained-row count from 26.57 million to 15.57 million, while increasing stored word length from 12.07 million to 20.95 million.

This is not yet a physical win. But it is a much more interesting formulation than merely choosing a better global induction threshold.

**Standing:** the ideal-parts philosophy is becoming mathematical machinery for choosing representations, rather than simply an experimental method applied after implementation.

---

## Phase V — Packed inversion and the five-gap construction

*Recording approximately 00:19–00:28*

The researcher develops a construction in which short gap paths can be eliminated through local operations.

It establishes that a maximum price of four suffices to finish 225 of the 233 large blocks, while five suffices for all of them.

The initial implementation is expensive because discovering these short paths requires repeated tree searches.

A subsequent reformulation uses fixed run coordinates and a growing set of boundaries. This replaces dynamic tree operations with much simpler lookup obligations.

The foundations researcher then begins asking whether width-one wires need their remote destinations at all during grammar construction.

| | Count |
|---|---:|
| Construction products after deferral | 4.47M |
| Remaining output visits | 12.39M |

This is a direct point of contact with Persistent I's investigation of partial permutations and anonymous computation.

The researcher additionally develops an interval-only construction, packed histories and sparse landmark representations. It establishes asymptotic word-operation improvements for packed inversion under stated alphabet and machine-word assumptions.

But it explicitly acknowledges that the asymptotic result does not itself establish an advantage at bzip2's block sizes.

One packed implementation processes 1.72 billion 64-bit chunks in its binary partitions alone.

Another alternative obtains its output addresses directly from the entropy symbols, reducing contiguous command counts from approximately 14.29 million to 1.78 million.

Nevertheless, its fastest measured implementation takes 1.89 seconds, against approximately 0.49–0.73 seconds for Open in the surrounding runs.

**Standing:** substantial mathematical advances, including several mechanisms for avoiding unnecessary intermediate wiring. Their physical realisations remain expensive.

---

# 4. The emergence of the two-stack breakthrough

*Recording approximately 00:27–00:31*

This is arguably the central event in Persistent II's research trajectory.

The researcher has progressively discovered that paths can be treated as predictions, that some predictions can be made in either direction, and that many transitions are predictable from at least one endpoint.

It recognises that the difficult work is not necessarily the prediction itself, but **where opposing predictions meet and how their paths are joined**.

This leads to two independent weighted parenthesis-matching calculations.

~~~mermaid
flowchart TD
    A[Ordered interval contacts] --> B["Forward stack<br/>Weighted matching"]
    A --> C["Backward stack<br/>Weighted matching"]
    B --> D["Meet and compose shared paths<br/>Derive the next contracted geometry"]
    C --> D
    D --> E[Repeat without expanding individual lanes]
~~~

*Conceptual illustration of the two-stack construction.*

A key mathematical result is that the surviving intervals have distinguished one-sided boundaries, allowing the work of subsequent contraction rounds to be charged against the original gap paths.

The construction also handles cycles by cutting at a narrowest wire, deriving a constant shift per lap and using integer division to account for repeated turns.

This is the point at which the researcher establishes a different foundation for decompression.

The resulting standalone construction is checked on 94,119 initial trials, all 431 corpus blocks, and more than 11 million audited gap positions.

It also establishes a parallel construction theorem using blockwise matching of weighted openings and closings, with expected work within the same gap bound and polylogarithmic depth.

The executable checker remains sequential, so the parallel theorem is not a measured parallel performance result.

### An intellectual encounter with Persistent I

The researcher subsequently reads the other inquiry's related tree and forest construction and explicitly recognises the mathematical overlap.

This is significant because the two researchers developed different routes towards closely related mathematical structures.

Persistent II's distinctive contribution is the weighted matching and associated work guarantees.

Persistent I's contribution includes the explicit spelling obstruction, shared actions and constructive ways of escaping that obstruction.

Together, these suggest a much stronger mathematical programme than either result in isolation.

**Standing:** substantial foundational invention, with a working exact decoder and constructive bounds. The initial path grammar still requires expensive acquisition and evaluation.

---

## 5. Positive retiming: the discovery of a genuine hardness boundary

*Recording approximately 00:33–00:36*

Persistent II subsequently investigates whether the output labels on the graph can be shifted so that large numbers of actions disappear.

It independently derives the feasibility conditions for such transformations.

The important additional result is that while checking permissible shifts can be performed efficiently, choosing the best collection of disappearing actions is computationally hard.

It establishes an NP-hardness reduction even for a fixed 18-letter alphabet under the specified positive-word model.

The corresponding Wikidata bound is:

| | Count |
|---|---:|
| Open retained visits | 26.57M |
| Minimum nonempty actions under positive relabelling | 30.32M |

These are different operation counts, not elapsed-time comparisons.

The practical implication is nevertheless clear: simply shifting labels around the existing maximal-run graph cannot give the required reduction in nonempty actions under those assumptions.

The [published retiming result](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0820-foundations-retime.md) is valuable because it specifies exactly what must change in the mathematical setting.

Persistent I subsequently exploits the distinction between preserving every possible abstract walk and preserving the actual ordered paths.

This is another productive encounter between the two inquiries.

---

# 6. The most important development for your immediate objective

## Phase VIII — Right-end geometry and direct output

*Recording approximately 00:36–00:45*

This is where the research becomes especially relevant to the speed breakthrough.

The researcher initially develops a span compiler that converts the two-stack path grammar into a copy program.

The copy program writes every output position once and ensures that every copy reads previously written data.

Its initial experimental matrix is very revealing.

*One-worker VM comparison · first span compiler*

| | Time |
|---|---:|
| Open | 487 ms |
| Path grammar supplied, compile copy program | 2,142 ms |
| Finished copy program supplied | 367 ms |

*Supplying the final copy program removes expensive construction. It is an evaluation opportunity, not a paid decoder win.*

The final program is relatively cheap to execute. But translating the mathematical path grammar into that program remains extremely expensive.

The researcher therefore asks a deeper question:

**Can the output addresses and copy relationships be derived during construction, without building the grammar at all?**

It discovers a property of the two-stack geometry.

A forward step can only increase the distance from a wire's right endpoint. Consequently, a forward path describes a prefix of a word associated with a rightmost slot, while a backward path describes a suffix immediately preceding another such slot.

Both directions can use the same address per wire.

This is the **right-end address theorem**.

The new construction no longer needs a path rulebook.

It maintains lengths, right-end contacts and transfers that own those endpoints. It derives the necessary positions directly and handles short words as values rather than separately addressed objects.

This is one of the most concrete instances of eliminating intermediate representation in the entire Persistent research programme.

## 7. The new evaluation floor is genuinely interesting

Several subsequent experiments establish increasingly economical supplied-output destinations.

*Right-end construction · T = 8 · single-worker VM*

| | Time |
|---|---:|
| Fully paid new constructor and writer | 4,742 ms |
| Open | 456 ms |
| New writer with lists supplied | 553 ms |
| New writer with final plan supplied | 214 ms |

The final-plan evaluator takes less than half of Open's fully paid time in that particular VM comparison.

The researcher subsequently improves the mathematical object again.

It discovers that an extremal donor can be found through path-minimum information, and that overlapping copies can be broken by exposing just a small amount of additional literal material.

The resulting copy program at threshold 8 falls from approximately 64.27 MB to 37.53 MB.

| | |
|---|---:|
| Earlier copy plan | 64.27 MB |
| Trimmed extremal-donor plan | 37.53 MB |
| Additional literal bytes to break cycles | 123,358 |
| Rank comparisons removed by carrying short values | 97% |

The resulting representation is particularly interesting because it is not simply a compact dictionary.

It is an executable set of output actions with shared donors and bounded feedback.

The construction then groups chains separated by short gaps, producing records that contain literal bytes and donor locations relative to other records.

It can evaluate those records without returning to the original run data or building a separate finished plan.

**Later direct-record evaluation experiment**

*Nine rotated VM comparisons · threshold 8*

| | Time |
|---|---:|
| Fully paid record route | 3,739 ms |
| Open | 474 ms |
| Supplied unordered records | 259 ms |
| Supplied ordered records | 253 ms |
| Supplied final plan | 209 ms |

*These timings belong to this experiment, not the historical i9 oracle campaign. Supplied records do not include their acquisition cost.*

**This is possibly the most valuable practical lead from Persistent II.**

Look at the difference between supplied unordered and supplied ordered records: only 6 ms in this comparison.

The important saving comes from no longer having to consult the original run data during evaluation, rather than simply being given the final order.

This suggests that the researcher has discovered a useful interface that genuinely separates the expensive acquisition problem from a comparatively inexpensive evaluation problem.

The obvious difficulty is that acquisition still takes several seconds.

---

## 8. The contour theorem: a general escape from replay

*Recording approximately 00:45–00:50*

The direct-record evaluator subsequently encounters a serious obstruction on Fibonacci rotations.

A two-record example containing only 10,946 letters requires more than 2.5 million dependency steps.

Rather than merely adding a deeper cycle check, the researcher changes the mathematical description of the copy dependencies.

The byte dependencies form a forest when every dependency eventually reaches a known literal.

A contour traversal around that forest visits each edge in both directions.

Crucially, the researcher discovers that this contour itself can be represented through a small number of translation intervals.

For $m$ interval-copy commands, the construction gives a bound of at most

$$
3m+1
$$

translation intervals for the dependency contour, under the stated construction.

This is a powerful result because it does not require the evaluator to follow every byte dependency individually.

On one adversarial family, the earlier evaluator took 10,801,120 dependency steps, whereas the new construction produced just 81 instructions.

Those are different computational units, so this is not an equivalent timing reduction. But it demonstrates the mathematical escape from the earlier blowup.

The researcher subsequently develops a hybrid method:

- Use the inexpensive ordinary evaluator on easy instances.
- Interrupt it if its budget is exceeded.
- Switch to the bounded contour construction for the remaining unfinished work.

The combined solver passes 783,184 schedules, including interruptions after partial writes.

Interestingly, none of the pinned corpus blocks requires the fallback. This means the stronger theorem can serve as worst-case protection without imposing its full cost on ordinary decoding.

That is a useful architectural pattern in its own right.

**Standing:** substantial general-purpose copy-evaluation mathematics, with a working implementation and a meaningful worst-case guarantee. Acquisition of the copy system remains the dominant cost.

---

# 9. Scalar height theory: the most foundational mathematical transition

*Recording approximately 00:49–00:55*

This might be the most intellectually interesting phase shift of Persistent II.

The researcher begins to recognise that much of the routing geometry might be recoverable from a scalar quantity.

Assign each position a height equal to its distance from the right edge of its interval.

Under contraction, the surviving positions correspond to local minima of the height sequence.

The successive reductions can then be studied through Cartesian trees and register numbers, also known as Strahler numbers.

~~~mermaid
flowchart TD
    A[A scalar height sequence] --> B["Contract through local minima<br/>Predict the lifetime of surviving marks"]
~~~

*Conceptual illustration*

This gives the researcher a different counting law for the appearance and survival of states.

Across the large blocks, 15.14 million initial marks generate approximately 6.50 million further state appearances. No mark survives beyond six reductions.

The new mathematical viewpoint also leads to signed word calculations.

The researcher permits signed lengths and fixed-width words to combine through rotation and XOR. Long paths can algebraically cancel, while certain short positive spelling consequences can still be recovered exactly.

This is another instance of recovering a consequence without retaining the object that would conventionally determine it.

The published [height theorem](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1129-foundations-heights.md) gives an alternative acquisition bound and executable verification.

However, the actual timings are discouraging.

| Configuration | Later VM comparison |
|---|---:|
| Open | 587 ms |
| Supplied records, new evaluator | 347 ms |
| Fully paid height-based construction | 6,072 ms |

Removing path-fragment lists did not close the acquisition gap.

Nevertheless, the theorem matters because it changes the fundamental mathematical object again.

Instead of maintaining an evolving collection of explicitly represented paths, the researcher seeks a scalar law from which the evolution of those paths follows.

---

## 10. The latest phase — Return to the entropy stream

*Recording approximately 00:55–00:57.7*

Having found the height-based acquisition too expensive, the researcher returns to move-to-front coding.

But it brings a much richer mathematical perspective than it possessed at the beginning.

It now investigates whether the entropy symbols themselves can perform routing decisions.

Each positive MTF instruction can be interpreted as a reference to a previous occurrence, before identifying the actual symbol.

*Previous-use locality · large Wikidata blocks*

**92.4%** references within the previous 64 moves.

| | Count |
|---|---:|
| Recent history | 13.99M |
| Older history | 1.15M |

The researcher discovers a compact composition law involving two masks: one identifies removed old entries and the other identifies surviving new entries.

These masks determine future references to previous positions without reconstructing the alphabet permutation.

However, they can lose the byte identity attached to those positions.

The researcher precisely distinguishes these two kinds of information and begins constructing a hierarchical representation of the remaining older-history problem.

The final visible checks include 2.82 million small rank sequences and 5.36 million individual position pairs.

This is particularly interesting because the investigation has come full circle.

It began by asking whether MTF could act directly on output addresses. It returns to that question after discovering two-stack matching, right-end geometry, contour evaluation and scalar height theory.

Its final research direction is not merely a repetition of its first attempt. It is an attempt to acquire the new mathematical objects directly from the compressed stream.

The recording ends while another experiment is still running.

---

# 11. The major intellectual phase shifts

I would identify six particularly important shifts in Persistent II.

| Phase shift | From | To | |
|---|---|---|---|
| I | Represent successor addresses cheaply | **Discover structural laws of contraction** | The research moves from numerical representations to monotone phrases and gap-path invariants. |
| II | Minimise surviving geometry | **Price the interaction between geometry and spelling** | Smaller intermediate states sometimes increase total word work. Rectangular and minimum-cut formulations emerge. |
| III | Follow and contract paths | **Derive paths through independent weighted matching** | The two-stack construction changes how routing is mathematically constituted. |
| IV | Construct a grammar and compile it | **Derive output addresses directly from endpoints** | The right-end theorem eliminates the need for a path rulebook. |
| V | Follow copy dependencies | **Evaluate their compressed contour** | Worst-case replay becomes a mathematical problem with a bounded alternative. |
| VI | Construct routing geometry | **Recover its consequences from scalar heights and entropy ranks** | The researcher seeks laws that bypass the expensive construction itself. |

Persistent II has repeatedly moved towards mathematical objects whose properties can be obtained through increasingly indirect and economical observations.

Its distinctive ambition is not just to eliminate work in a particular decoder, but to find the **structural reason why that work can be eliminated in an entire family of decoders**.

---

# 12. Has Persistent II produced substantive progress?

This is the question you asked about Persistent I, and it is equally important here.

I would distinguish the following achievements.

| Achievement | Standing |
|---|---|
| Deterministic gap-halving theory | Proved construction and executable reference |
| Packed inversion | Constructive asymptotic result; poor practical realisation |
| Two weighted stacks | New exact decoder architecture |
| Positive retiming hardness | Precise obstruction to an attractive but restricted approach |
| Right-end address theorem | Direct derivation of output relationships without a path rulebook |
| Compact copy programs | Demonstrably cheaper supplied evaluation |
| Contour evaluation | Constructive escape from extreme replay |
| Scalar height theory | Alternative mathematical account of contraction |
| Fully paid speed improvement over Open | Not established in the recording |

### The strongest performance opportunity

I would not overlook the progression of its supplied-output experiments.

*Most recent direct-record comparison in this trajectory*

| | Time |
|---|---:|
| Matched Open | 474 ms |
| Supplied unordered records | 259 ms |
| Supplied final plan | 209 ms |
| Fully paid alternative | 3,739 ms |

*Single-worker VM evidence. The supplied arms exclude acquisition; they cannot establish a fully paid speedup.*

The acquisition problem is enormous, but we now have an exact output object that the machine can evaluate relatively cheaply.

That matters because we can give the mathematical researchers a much more precise constructive destination than simply asking them to develop a better inversion algorithm.

It is also directly aligned with Persistent III's research brief.

---

# 13. What the three Persistent researchers have actually become

Now that we have reviewed all three, their intellectual differences are much clearer.

**Persistent I — Discover Compositional Decompression**

### The mathematics of unnecessary knowledge

Finds ways to obtain computational consequences without recovering complete identities, addresses, permutations or shared intermediate objects.

**Persistent II — Reformulate Decompression Mathematics**

### The mathematics of structural invariance

Discovers laws governing contraction, matching, geometry, placement, complexity and the collective evaluation of paths.

**Persistent III — Find the Lowest Decompression Floor**

### The mathematics of physical evaluation

Starts from inexpensive machine operations, establishes their potential, then works backwards towards the information and mathematical structures required.

These distinctions have emerged from their actual research behaviour, rather than just the prompts that originally launched them.

| Dimension | I | II | III |
|---|---|---|---|
| Primary orientation | Constructive | Foundational | Inverse design |
| Characteristic discovery | Weaker sufficient information | Structural invariants | Economical evaluation interfaces |
| Major contribution | Partial maps and shared actions | Two-stack and right-end mathematics | Erasure and sequential burst evaluation |
| Typical obstacle | Expensive realisation | Expensive acquisition | Loss of physical regularity |
| Practical performance lead | Flat spelling and ordering combinations | Supplied direct-record evaluator | Preliminary paid ordering improvement |

## 14. The convergence that interests me most

All three investigations have arrived at related conclusions through different mathematical routes.

~~~mermaid
flowchart TD
    I["Persistent I<br/>Shared spelling<br/>without materialisation"] --> X["Direct-output mathematical actions<br/>Shared spelling · endpoint placement<br/>Sparse literals · bounded copy dependencies<br/>Potential common computational destination"]
    II["Persistent II<br/>Right-end geometry<br/>without a path rulebook"] --> X
    III["Persistent III<br/>Bulk evaluation<br/>with minimal supplied facts"] --> X
~~~

*My proposed interpretation of the mathematical convergence. Compatibility and joint performance remain to be established.*

Persistent I discovers that the output itself can supply shared spelling.

Persistent II discovers mathematical relationships that can locate and constrain those shared output actions without building an entire path grammar.

Persistent III investigates how those actions can be made physically regular and inexpensive.

The potential combination is considerably more specific than it was when we first discussed Persistent.

The question now is whether the compressed input can provide those direct-output relationships economically, rather than the decoder first having to reconstruct most of the underlying permutation.

---

# 15. What this changes about spending your remaining Neon allowance

Having reviewed Persistent II, I would modify the earlier swarm recommendation.

I am now particularly interested in **the direct-record interface discovered by the foundations researcher**.

Previously, I suggested concentrating on threshold-1 two-stack spelling. That remains worthwhile, but it may still be too tightly committed to an intermediate grammar that the foundations researcher has subsequently discovered how to eliminate.

The more consequential opportunity may be to combine:

| Available mathematical result | What it could contribute |
|---|---|
| Right-end geometry | Economical specification of placement |
| Shared-slice algebra | Avoid repeated spelling products |
| Contour theorem | Bounded evaluation of difficult copy dependencies |
| Persistent III's burst evaluator | Physically regular output operations |
| Anonymous MTF acquisition | Obtain necessary relationships directly from entropy symbols |

I would not attempt to integrate all five indiscriminately.

I would commission a focused synthesis investigation that starts from the existing supplied unordered-record evaluator, identifies precisely which of its fields are expensive to acquire, and asks which of the other constructions can make those fields unnecessary.

The **259 ms versus 474 ms** result gives this question a concrete economic motivation.

It does not establish the 10 GB/s destination. But it demonstrates that something worth constructing exists.

# Overall verdict

| | Assessment |
|---|---|
| Mathematical foundations | Substantial progress |
| Executable new architectures | Demonstrated |
| Cheaper supplied evaluation | Demonstrated on VM |
| Economical acquisition | Major unresolved problem |

I think Persistent II has produced the strongest body of foundational mathematical machinery of the three.

Its two-stack construction alone has already generated several subsequent research programmes. But the later right-end and contour mathematics may ultimately be even more consequential, because they begin to eliminate the very grammar that the two-stack construction originally produced.

The disappointing fact remains that the new fully paid implementations are substantially slower than Open.

We cannot yet claim a new physical decoding floor, or a transformative speedup.

This review is based on the 77 extracted screenshots. Some text was obscured by the interface or passed during swipes, and I have not independently rerun the reported experiments or verified every proof. The phase grouping is my retrospective interpretation, rather than a sequence explicitly declared by the researcher.

But I think the most important conclusion from reviewing all three is this:

**The mathematical problem is no longer simply how to invert the BWT faster. It is how to compile the compressed input directly into economical, shared output actions, without paying for a complete representation of the geometry that makes those actions possible.**

That is a considerably more precise research destination than the one we had before launching Persistent.

# Persistent III — Midday research update

*12 December 2026 · ChatGPT's review of the owner's second recording of Find the Lowest Decompression Floor. Response prose is preserved; interactive visualisations are transcribed into static Markdown. The screenshot archive remains a chat attachment.*

I've committed the previous Persistent I review directly to master.

**[Persistent I — Midday research update](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-12-persistent-i-midday-update.md)** · [Commit `6c6e721`](https://github.com/lmmx/mibz2/commit/6c6e721c279136bfa6f6f57d25a01be3639c7dbf)

The response prose is preserved verbatim, including the proposed checkpoint message, with the interactive visualisations transcribed into Markdown. The screenshot archive remains a chat attachment.

I'll reserve all further intervention proposals until we've assessed the three researchers together.

---

# Persistent III — Midday research update

*Find the Lowest Decompression Floor*

I've extracted **23 stationary screenshots** from the 16.7-second recording. The first seven seconds largely overlap with our previous review; the remainder contains substantial new developments.

**Download the 23 extracted screenshots** (original chat attachment: `Persistent_III_update_screenshots.zip`)

*Timestamped PNG images · 5.5 MB*

There is a particularly interesting development towards the end of this recording. Persistent III has begun investigating whether **the order of decompression can be represented through departures from predictable continuations, rather than through the continuations themselves**.

This may be highly relevant to the expensive irregular passages that Persistent I has recently identified.

But first, there are some important qualifications to the earlier performance results.

## 1. The original speedup has been properly interrogated

The researcher has now independently implemented and tested its segmented ordering tour within the real public decoder.

The results are more modest than the original 10.9% improvement suggested.

*Reported paired VM comparisons*

| | Ratio |
|---|---:|
| Original serial experiment | 0.891× |
| Independent serial reproduction | 0.940× |
| Real-reader serial comparison | 0.913× |
| Real reader · three workers | 0.994× |
| Real reader · eight requested threads | 0.976× |

*1.0× is the matched control. These are different experimental configurations, not successive improvements to one controlled benchmark. Parallel benefits remain statistically unresolved.*

The three-worker result has a reported 95% interval of approximately 0.981–1.091. The eight-requested-thread experiment also raised peak memory by approximately 11%.

The researcher then develops a compact representation of the ordering tape, exploiting the fact that an inactive lane cannot become active again once all fragments have been assigned.

This produces a substantial storage improvement.

| | |
|---|---:|
| Ordering tape capacity reduction | 79% |
| New tape storage per worker | 469,824 B |

Unfortunately, the packed representation also misses its timing threshold.

The researcher therefore retains the original ordering tour as the sole candidate for independent physical review.

[PR #3061](https://github.com/lmmx/mibz2/pull/3061) contains the registered investigation.

**Standing:** a reproducible serial improvement, but not yet a reliable parallel improvement or an established physical i9 gain.

This is less exciting than our initial interpretation, but considerably more trustworthy.

---

# 2. From exact count locations to possible count locations

This is a particularly interesting mathematical development.

Previously, Persistent III had established that the RLE1 count events could be recovered by examining a smaller subsequence of the encoded text.

It now asks whether even that recovery demands too much precision.

Instead of determining every count position exactly during construction, it seeks a cheap representation of **where counts might occur**.

The evaluator can subsequently determine whether a candidate is a real count by inspecting bytes it has already written.

~~~mermaid
flowchart TD
    A["Compressed input<br/>Obtain inexpensive approximate information"] --> B["Sparse candidate positions<br/>Include every genuine count; permit false alarms"]
    B --> C["Certify at the output cursor<br/>Use bytes already available in the destination"]
~~~

Several successive sampling schemes are tested.

The final scheme produces the following result:

| | |
|---|---:|
| Original encoded rows | 209.7M |
| Candidate rows | 42,981 |
| Run fragments containing candidates | 17,240 |
| Encoded bytes covered by candidate commands | 0.47% |

Every genuine count was recovered.

The remaining difficulty is transporting those candidates into output order economically.

The first evaluator incurred substantial extra lookup costs. Moving the final check into emission brought it much closer to the supplied-count control, but it narrowly missed the frozen timing threshold.

### Why this matters intellectually

This extends the observation–evaluation principle that Persistent I has been investigating.

There are now three levels of informational economy:

| Formulation | Information demanded |
|---|---|
| Conventional | Recover the underlying structure and locate the count. |
| Earlier mathematical reformulation | Recover the count directly without recovering its underlying address. |
| Latest reformulation | Recover only a conservative candidate set; establish exactness when the consequence is evaluated. |

The last formulation is particularly interesting because it does not require exact intermediate knowledge.

**The mathematical specification of the constructor becomes weaker, while the correctness specification of the decoder remains unchanged.**

This is a potentially general technique for eliminating acquisition work.

---

# 3. The mathematics of all possible spelling windows

Persistent III next investigates a question posed by Persistent I.

What would it cost to have a useful fixed-width spelling window available at every rank, before the output order is known?

This is attractive because the eventual writer could execute regular, fixed-width operations rather than interpreting numerous variable-length commands.

The researcher develops a spectrum-preserving representation using overlapping strings.

*Storage required for distinct spelling windows*

| | Size |
|---|---:|
| 16-byte spelling windows | 38.48 MB |
| 32-byte spelling windows | 59.53 MB |
| 16-byte store plus two-slice lookup table | 495.78 MB |

Once again, a mathematically economical representation is nearly overwhelmed by the information required to access it.

The spelling itself is remarkably compact. The general-purpose lookup table is not.

This is the same central difficulty that both other Persistent researchers have encountered.

But Persistent III responds by asking whether the evaluator actually requires origins for *every possible window*, or whether the construction could derive just those origins that the final computation needs.

## 4. Retiring deterministic contexts

The researcher discovers that many lexical contexts need not participate in every successive refinement.

Where the preceding letter is already forced, the context can be retired while retaining enough information to resolve its later consequences.

The new construction builds the graph from runs before receiving the primary position.

It passes more than 608,000 binary and 703,000 ternary marked-output checks across 33 context depths.

All 431 pinned blocks pass.

*Depth-32 context construction*

| | Count |
|---|---:|
| Original encoded rows | 209.7M |
| Remaining final-walk visits | 8.65M |

**Only 4.13% as many final-walk visits as original rows.**

*The reference construction still takes 7.17 seconds per corpus copy on the VM.*

The mathematical contraction is substantial.

The physical cost of obtaining it is unacceptable in the current implementation.

The researcher therefore continues investigating how the structure can be constructed through its junctions rather than repeatedly expanding its deterministic interiors.

---

# 5. Choosing boundaries that make RLE1 unnecessary as a separate stateful process

This development draws particularly closely on Persistent I's earlier reset-bearing word construction.

If the next several letters of a context are known, the boundaries of its packet can be shifted to positions where RLE1 can begin again from reset.

This permits packets to carry already expanded spelling without transmitting their usual boundary state.

The researcher develops an exact optimisation of those boundaries.

| | |
|---|---:|
| Decoded dictionary before optimisation | 54.15 MB |
| Minimum-byte dictionary | 37.05 MB |
| Nonempty visits · minimum-byte rule | 8.46M |
| Nonempty visits · alternative local rule | 4.41M |

The important observation is that minimising the number of stored bytes and minimising the number of output actions are different mathematical objectives.

The researcher can move boundaries while preserving the decoded answer, but different movements have different physical consequences.

This is closely related to Persistent II's retiming theory, although it is directed specifically towards the evaluation of independently expandable spelling.

### The actual economic test

*Three-worker VM evaluation comparison*

| | Time |
|---|---:|
| Earlier island evaluator | 92.1 ms |
| Precompiled packet stream A | 101.0 ms |
| Precompiled packet stream B | 108.2 ms |
| Restore links and ordering · A | 227.1 ms |
| Restore links and ordering · B | 231.8 ms |

*Reported experimental arms. These are not physical i9 timings or fully paid compressed-input decoder comparisons.*

Neither packet rule beat the existing island evaluator.

The researcher subsequently removes an unnecessary buffer clear, but the best restored-order version remains approximately 1.65× the earlier island reference.

The shared graph alone also requires 6.27 seconds to construct on one VM core.

**Standing:** a useful mathematical mechanism for eliminating boundary-state dependencies, but not yet an economically preferable output representation.

---

# 6. A new phase shift: predict the order rather than represent it

This is the most interesting part of the entire recording.

Persistent III investigates whether a large fraction of the decoder's ordering decisions can be treated as default transitions.

Consider the conventional conception of an ordered walk:

*Explicit ordering*

~~~text
o — o — o — o — o — o — o — o — o — o
~~~

*Represent or determine each continuation*

*Ordering by exceptions*

~~~mermaid
flowchart LR
    A[Default path] -->|Exception| B[Default path]
    B -->|Exception| C[Default path]
~~~

*Only departures require explicit decisions*

*Conceptual illustration of the predictive-order construction.*

The researcher discovers an exact form of this idea.

Once the default transitions form a forest, each exceptional run can be described by a rank among the surviving items.

Those ranks specify a permutation.

It checks two methods of recovering that permutation against the original step-by-step walk.

Both agree on **1,312,014 small marked cases**, including disconnected cycles.

The resulting reduction is substantial.

*Ordering obligations · one corpus copy*

| | Count |
|---|---:|
| Earlier junction construction | 18.67M |
| Predictive event construction | 3.36M |

| | |
|---|---:|
| Predictive events relative to encoded text size | 1.60% |
| Additional events for cycle breaks | 9,034 |

*Different ordering representations, not equivalent per-operation costs. No corresponding elapsed-time gain has yet been established.*

This is an exciting direction because it changes the unit of computation.

Instead of pricing each position, each retained row, or even each shared word, the mathematics begins pricing changes in the predictable evolution of the system.

There is an interesting relationship here to the original hybrid-systems programme.

A system evolving under a known rule need not necessarily have every state transition explicitly represented. What matters are the events at which its evolution departs from that rule.

## 7. The spelling obstruction returns

Unfortunately, the predictive event construction still requires substantial shared spelling.

The longest shared suffixes initially occupy 67.43 MB.

By moving the packet boundaries, the researcher reduces this to 51.60 MB.

| | |
|---|---:|
| Initial event dictionary | 67.43 MB |
| Optimised event dictionary | 51.60 MB |

Including the planned control information, the representation reaches 40.12% of the encoded text size, narrowly missing its self-imposed 40% target.

But the researcher notices something more interesting than the missed target.

The reduced event graph retains the stability properties required to perform the same reduction again.

This means the prediction operation can become recursive.

~~~mermaid
flowchart TD
    A["Original ordered system<br/>Default transitions and exceptional events"] --> B["Reduced event system<br/>Eliminate the predictable interior"]
    B --> C["Reduced system of events within events<br/>Apply the same construction recursively"]
~~~

The recursive version passes 192,632 small marked checks.

On an early large block, eight rounds reduce 13,291 event slots to 4,110.

But the flat spelling more than doubles.

This is an almost perfect recurrence of the geometry–spelling problem we have been observing across all three researchers.

The geometry becomes increasingly economical, while the representation required to realise its consequences becomes increasingly expensive.

---

# 8. Where Persistent III is now

The final visible statement is:

> I'm testing how much of the grammar needs to be expanded before the final walk. Repeated phrases can stay in a dictionary, and short one-off pieces can share a contiguous literal stream. The constructor can also identify possible RLE counts inside each packet before it knows the global order.

This is a revealing statement when considered alongside Persistent I's latest trajectory.

Persistent I has recognised the disproportionate cost of short and often unique passages.

Persistent III is now developing a representation that distinguishes repeatedly useful spelling from one-off material, while reducing the ordering problem to exceptional events.

These two investigations are not yet solving precisely the same mathematical problem, but their questions are becoming complementary.

The recording ends while the experiment is still in progress.

---

# 9. The new phase shifts in Persistent III

| Earlier orientation | Latest orientation |
|---|---|
| Establish a faster supplied-information evaluator | Restore real acquisition and independently verify performance |
| Recover exact count events | Obtain cheap approximate candidates and certify them during writing |
| Construct every useful spelling window | Retire deterministic contexts and acquire only necessary origins |
| Treat word boundaries as fixed | Move boundaries to alter the physical price of evaluation |
| Represent the output order | Represent departures from predictable order |
| Perform one geometric reduction | Recursively reduce the resulting event system |

The last two shifts are particularly interesting because they represent a departure from the original intellectual brief.

Persistent III was launched to discover cheaper physical destinations for the other researchers' mathematics.

It is now inventing substantial foundational mathematics of its own, specifically because that mathematics is needed to realise those destinations.

The intellectual orientations of the three researchers are beginning to overlap in a productive way.

# 10. The updated picture across all three researchers

Now that we have reviewed their latest trajectories, I think we can identify a much more precise convergence.

*Persistent I — Constructive synthesis*

### The expensive irregular remainder

Recognises that short, often unique passages account for a disproportionate share of Open's visits. Investigates acquisition through local occurrence names and collective evaluation without relying exclusively on repetition.

*Persistent II — Foundational invention*

### The mathematical laws of direct construction

Discovers weighted matching, right-end geometry, compact copy records, contour evaluation and alternative interpretations of the entropy stream.

*Persistent III — Inverse computational design*

### The mathematics of exceptional events

Investigates how the decoder can retain a physically regular output computation while drastically reducing the number of explicit ordering and count decisions.

What particularly interests me is the possibility that Persistent III's latest predictive construction could supply a mathematical answer to the question Persistent I has recently posed.

Can we evaluate material collectively even when its spelling is not especially repetitive?

Perhaps the sharing does not need to occur principally in the spelling.

Perhaps it can occur in the **ordering mechanism itself**.

Two passages can contain entirely different bytes while being generated by the same mathematical rule for acquiring, routing or placing them.

That is a different kind of computational sharing.

## 11. Two complementary forms of economy

**Spelling economy**

~~~text
a b c d e f
a b c d e f
a b c d e f
~~~

Many occurrences share the same content. Compute the spelling once and reuse it.

**Action economy**

~~~text
a 7 b 2 f 9
c 1 d 8 e 3
f 4 a 6 b 0
~~~

Different content shares a computational pattern. Evaluate the pattern collectively.

Most of the recent mathematical research has concentrated on the first kind of economy.

The second may be necessary to reach the performance regime you are seeking.

This is my interpretation of the convergence, not a demonstrated new algorithm. But it seems a considerably more specific hypothesis than simply asking the researchers to invent a radically different decoder.

---

# 12. The actual performance position

We should not lose sight of what has and has not changed.

| | |
|---|---:|
| Established fully paid baseline | 151.92 ms · 5.52 GB/s |
| Target | 83.88 ms · 10 GB/s |

| | |
|---|---|
| New physical floor established | Not yet |
| Reproducible serial performance lead | Yes · VM |
| Reliable parallel performance lead | Unresolved |
| New ordering mechanisms | Demonstrated |
| Economical construction of those mechanisms | Unresolved |

Persistent III has been particularly disciplined about refusing to mistake a cheaper supplied representation for a faster decoder.

It has repeatedly restored missing obligations, measured their costs and rejected the resulting implementations when they fail.

Nevertheless, the amount of actual fully paid progress remains modest relative to the intellectual and computational expenditure.

# My overall assessment

Having now reviewed all three recordings, I think we are approaching a potentially consequential change in the research programme.

Initially, the collective was predominantly asking how to exploit mathematical compression of repeated structure.

Now it is beginning to investigate something more general: how to exploit **regularity in computation, even when the data itself is irregular**.

Persistent I is approaching this through short, unique passages and anonymous acquisition. Persistent II has developed foundational machinery for collective routing and direct placement. Persistent III is discovering how to represent order through exceptional events and how to preserve physically regular evaluation.

Their discoveries are not yet an integrated algorithm. But they are becoming increasingly specific in their potential relationship.

I would retain this distinction when we subsequently formulate the coordinated interventions.

**The next major mathematical invention may not be a better representation of repeated words. It may be a representation of repeated computational actions upon words that do not themselves repeat.**

This assessment is based on the extracted frames and our earlier reviews. Some intermediate passages were obscured or passed during swipes. I have not independently verified the new proofs or rerun the experiments. The previous Persistent I review has been committed, but this new Persistent III update has not.

As requested, I haven't proposed or sent any further intervention prompts. We now have the material to consider the three researchers, and the remaining Antigravity allowance, together.

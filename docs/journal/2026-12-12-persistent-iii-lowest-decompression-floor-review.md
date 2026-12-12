# Persistent III — Find the Lowest Decompression Floor

*12 December 2026 · ChatGPT's review of the owner's four screenshots of Find the Lowest Decompression Floor. Recorded at the owner's request. Response prose is preserved; interactive visualisations are transcribed into static Markdown.*

This is the third researcher, the **inverse computational design** inquiry. It was launched considerably later than Persistent I, so the shorter research record is unsurprising.

However, what interests me is that despite having undertaken substantially less research, it has already produced the most encouraging fully paid performance signal we have seen from the Persistent investigations.

Its intellectual trajectory is also noticeably different. Persistent I repeatedly invents mathematical structures and investigates their computational consequences. Persistent III starts with the desired computational consequences and works backwards towards the mathematics.

## 1. The research trajectory

| | Research phase | |
|---|---|---|
| 01 | **Invent a cheaper computational destination** | Separate long reusable passages from irregular literal islands. |
| 02 | **Eliminate the full-output RLE1 rescan** | Supply sparse count positions and expand during emission. |
| 03 | **Restore the missing information** | Discover count events from a much smaller subsequence. |
| 04 | **Restore fully paid construction** | Use Open's existing constructor and introduce a segmented ordering tour. |
| 05 | **Absorb Persistent I's mathematics** | Exploit independently scannable reset-bearing words and shared prefixes and suffixes. |
| 06 | **Eliminate the dictionary itself** | Use previously written output as the source of shared spelling. |
| 07 | **Return to measured performance** | Investigate whether the paid ordering improvement survives parallel execution. |

There is already a coherent direction to this investigation. It repeatedly alternates between lowering the evaluation floor and attempting to restore real acquisition.

## 2. It began with the machine rather than the mathematics

One of its first observations is particularly revealing:

> A single ordered reader has just 5.6 cycles per 32 bytes at 30 ms, assuming the 4.905 GHz seen in the pool experiment.

This is a very different intellectual starting point from Persistent I.

It establishes a physical budget and then investigates what kind of mathematical representation could be evaluated within it.

The initial representation separates long reusable passages from short irregular regions, allowing both to be emitted through relatively uniform burst operations.

| | |
|---|---:|
| Pre-RLE1 bytes per corpus copy | 209.71 MB |
| Supplied representation | 75.16 MB |
| Literal data | 25.33 MB |
| Average advance per command | 23.27 B |

Instead of attempting to make every retained-row operation faster, it attempts to increase the amount of output accomplished by each operation.

This is exactly the kind of physical orientation we intended.

## 3. It has already found a substantially cheaper evaluation mechanism

*Supplied-representation experiments · VM · Wikidata ×4*

| | Time |
|---|---:|
| Matched supplied return-code control | 228.00 ms |
| Copying supplied pre-RLE1 bytes | 184.10 ms |
| Literal islands and shared passages | 158.80 ms |
| Supplied count positions and grouped blocks | **91.77 ms** |

*Different diagnostic configurations. Acquisition is still supplied, and these are not physical i9 timings or a single paired comparison.*

The interesting result is not simply that the last configuration is faster.

It is that the representation can be evaluated faster than copying supplied pre-RLE1 bytes under the tested arrangements.

That suggests that **a carefully chosen compressed representation may be more economical to evaluate than an already expanded intermediate representation**.

The 91.77 ms arm still performs real expansion, CRC and ordered consumption. It is not a predecoded-output replay.

The missing construction, however, still takes seconds in the reference implementation.

A physical comparison has been prepared under [PR #3053](https://github.com/lmmx/mibz2/pull/3053), but the screenshots do not establish that it has run on the workstation.

## 4. The most interesting mathematical discovery: erasure

Having established that supplied count positions permit cheaper evaluation, the researcher begins asking whether those positions actually need to be supplied.

It discovers that certain boundaries within repeated passages allow their interiors to be deleted without changing how RLE1 parses the remaining sequence.

This permits count detection to operate on a much smaller subsequence, with the discovered events subsequently propagated to their other occurrences.

*Amount of pre-RLE1 data requiring inspection*

**21.56%**

| | |
|---|---:|
| Surviving subsequence | **45.21 MB** |
| Erased repeated interiors | **164.50 MB** |
| Counts found in subsequence | 6,195 |
| Counts recovered in full output | 12,029 |

This is a substantial mathematical result.

Rather than accelerating a scan across the entire encoded text, the researcher establishes conditions under which most of that scan need not happen.

It subsequently reduces the supporting representation from 108.97 MB to 87 MB, and its evaluator now discovers all the RLE1 counts itself.

This is precisely the inverse-design methodology working as intended:

1. Establish the value of supplying information.
2. Discover a mathematical principle that makes supplying it unnecessary.
3. Restore the obligation in a cheaper form.

The published result is available in [Detect counts on a subsequence and copy just the true events](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0915-inverse-erasure.md).

## 5. It has confronted the danger of excessive mathematical compression

The researcher then uses Open's existing constructor to obtain a more compact representation from compressed runs without requiring a dense inverse or substring search.

The resulting representation is substantially smaller.

*Successive supplied-representation sizes*

| | Size |
|---|---:|
| Initial self-contained count representation | 108.97 MB |
| Smaller reverse index | 87.00 MB |
| Compressed-run construction | **51.85 MB** |

Yet the smaller representation was slower:

| Configuration | Relative evaluation time |
|---|---:|
| One VM thread | 1.50× |
| Three workers and reader | 1.35× |

This is the same obstruction that Persistent I has encountered repeatedly, but Persistent III is approaching it from the opposite direction.

The important conclusion is that compactness alone is insufficient. The representation must also facilitate a physically regular computation.

In particular, sequential burst emission appears to have advantages that are lost when the writer repeatedly switches between variable-length copies.

## 6. The actual paid improvement

This remains the most consequential practical result.

The researcher restores ordering and begins from the actual compressed bytes. It introduces a segmented tour with a branch-free inner loop operating in batches of 32 steps.

*Fully paid compressed-input route · one VM thread*

| | Relative elapsed time |
|---|---:|
| Matched Open control | 100.0% |
| Segmented tour with compact representation | 93.7% |
| Segmented tour with original words | 89.1% |

**10.9% lower elapsed time**

*Best reported paired result against the matched control. Preliminary single-thread VM evidence.*

Ironically, the simpler version that emits the original words performs better than the more sophisticated compact representation.

This is useful because it isolates a potentially beneficial computational transformation without requiring the entire new mathematical architecture to succeed.

If we stopped the broader research today, this particular mechanism might still be worth carrying into a properly reviewed decoder investigation.

The latest screenshot confirms that the researcher is now attempting to reproduce it in a separate build with a real parallel reader.

I consider that a very sensible decision.

---

## 7. The encounter with Persistent I

This is where the investigation becomes particularly interesting in light of our discussions about interrelation.

Persistent III reads our review of Persistent I and recognises the value of the independently scannable reset-bearing words.

It then tests how much spelling those words can share.

*Spelling representation of Persistent I's reset-bearing words*

| | Size |
|---|---:|
| Whole-word deduplication | 154.55 MB |
| Sharing repeated subexpressions | 91.55 MB |
| Using original run width at birth | **57.39 MB** |

*Representation valuations under the respective sharing policies, not fully paid construction timings.*

The researcher finds that the original run width is a more useful guide to sharing than a fragment's eventual multiplicity.

This is interesting because the original run width is information available earlier in the construction.

It subsequently derives a bound for storing shared prefixes and suffixes:

$$
B_{\text{prefix}}+B_{\text{suffix}}\leq\frac{2n}{k}
$$

where each shared end has at least $k$ witnesses, under the stated storage construction.

The bound excludes the remaining middle bytes, addresses and lookup costs, which still need to be priced.

### The reciprocal transformation is actually happening

Persistent I produces a different mathematical partition of the decoded text.

Persistent III investigates the physical consequences of evaluating that partition and discovers that preserving information from before its construction might produce a better representation.

This could, in turn, change what Persistent I chooses to retain during its construction.

That is exactly the research spiral we imagined.

## 8. An independent convergence on eliminating the spelling store

Perhaps the most exciting passage in these screenshots is:

> I found a way to use the output itself as the dictionary. For each family of shared prefixes or suffixes, keep the longest occurrence already written.

Persistent I had arrived at a remarkably similar principle through its functional-path construction.

| Persistent I | Persistent III |
|---|---|
| **Longest surviving request** | **Longest written occurrence** |
| When functional paths merge, evaluate the longest remaining request and use its final destination to supply the others. | For shared prefix or suffix families, retain the longest occurrence already emitted and copy from it, supplying only new extensions. |

These are not necessarily identical mathematical constructions, and I cannot establish their intellectual independence from the screenshots. The researchers are reading one another's findings.

Nevertheless, they represent a meaningful convergence:

**Both investigations are moving towards a decoder in which the final output serves as the realisation of shared mathematical structure.**

Persistent III has already implemented an in-place version, storing fresh bytes at the end of the output buffer and emitting forwards with a protective gap.

It passed the byte and CRC checks and took approximately 95% of the earlier evaluator's time, but still relied on supplied placement information.

There is a real implementation here, although not yet a transformative performance improvement.

## 9. The phase shifts in Persistent III

The phase shifts are somewhat different from those of Persistent I.

| From | To |
|---|---|
| Minimise the cost of evaluation | Invent representations suited to bulk physical execution |
| Supply expensive information for free | Derive it from weaker observations |
| Compress the representation | Preserve the regularity of its evaluation |
| Treat construction as an independent problem | Exploit information already acquired by Open |
| Construct shared spelling | Let the output itself serve as the dictionary |
| Pursue a new representation | Isolate a beneficial transformation even if the larger representation fails |

The last distinction is particularly important.

Persistent III appears more willing to retain a simple existing mathematical object when doing so produces a better measured computation.

That is a valuable counterweight to Persistent I's increasingly sophisticated mathematical inventions.

## 10. Comparison with Persistent I so far

| Dimension | Persistent I | Persistent III |
|---|---|---|
| Starting point | Mathematical constructions | Desired physical evaluation |
| Principal method | Invention followed by cost screening | Cost opportunity followed by mathematical acquisition |
| Major discoveries | Partial maps, shared actions, anonymous computation, contraction | Erasure, sequential burst representations, shared-end storage |
| Characteristic difficulty | Acquisition and evaluation destroy geometric economy | Compactness destroys physical regularity |
| Fully paid improvement | Not established in the reviewed record | Preliminary 10.9% VM improvement |
| Emerging common direction | Output as shared spelling store | Output as shared spelling store |

I would not regard Persistent III as less intellectually productive merely because its conversation is shorter.

It is producing a different type of research, and it has already delivered something particularly important that Persistent I has struggled to obtain: a plausible positive speed result against Open itself.

## My preliminary verdict

Of the two researchers we have reviewed in depth, Persistent III currently has the clearest practical lead, while Persistent I has produced the richer body of constructive mathematics.

What I find most promising is their convergence on non-materialisation, and the fact that III is already taking mathematical objects discovered by I and evaluating their physical usefulness.

However, I would retain the distinction between three achievements:

- **New mathematical possibilities:** demonstrated.
- **A cheaper supplied-information evaluator:** demonstrated on the VM under specific diagnostic conditions.
- **A transformative fully paid decoder on the i9:** not demonstrated.

This assessment is based on these four screenshots and the previously inspected published receipts. I have not independently rerun the experiments, and the parallel verification of the 0.891× result remains outstanding.

I am particularly interested to see Persistent II's full trajectory now, because it may reveal the mathematical origins of the structures that I and III are beginning to use together.

**The collective is starting to converge on something more specific than a collection of optimisations. Whether that convergence produces the enormous gains we want remains the decisive unanswered question.**

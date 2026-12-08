# Decompression primary after the wavefront constructor STOP

## Prompt

i must admit i am a little concerned we are headed in the wrong direction. the earlier discussion (see journal) in which it was discussed whether we were going to treat the clock as a primary objective or something had me thinking we were going towards a situation in which we were going to be able to see how to do the decompression faster, but then the realisation has performed awfully…

\*\*The derived-BWT constructor ran on the i9 and got a valid STOP.\*\* All four timing cells passed their controls. With construction and emission both paid, it took \*\*2.46–3.00× as long as four-lane Open\*\*, and \*\*1.15–1.38× as long as v4d\*\*. It missed both gates. [Physical receipt]\([https://github.com/lmmx/mibz2/commit/95c745890e17d1b63fa44a7e867e564061fe0ab2](https://github.com/lmmx/mibz2/commit/95c745890e17d1b63fa44a7e867e564061fe0ab2))

So for this implementation, the experiment is decisive: the compact table works, but this way of building it doesn’t pay for itself. That’s a real negative result, not a VOID or a reason to rerun the same test. Separately, the [U10 diagnostic PR merged]\([https://github.com/lmmx/mibz2/pull/2579](https://github.com/lmmx/mibz2/pull/2579)); that publication blocker is gone.

## Response

I share your concern, and having gone back to the original journal, I think there is a **genuine divergence between what we originally set out to discover and what the derived-BWT campaign has become.**

I've verified the [physical evidence receipt](https://github.com/lmmx/mibz2/commit/95c745890e17d1b63fa44a7e867e564061fe0ab2). All four cells are valid. This is not marginal underperformance, an unstable control, or something that can plausibly be explained away by an unfortunate implementation detail.

**Paid construction and emission — physical i9 result**

| | Elapsed cost |
|---|---:|
| Four-lane Open (reference) | 1.00× |
| Derived constructor (best cell) | 2.46× |
| Derived constructor (worst cell) | 3.00× |

Elapsed cost relative to matched four-lane Open. Lower is better.

**STOP** — Both registered performance gates missed

We would need to remove approximately 59–67% of the constructor's **entire measured cost** just to reach parity with Open.

That is a substantial architectural deficit, not a tuning problem.

## 1. What we were originally trying to do

I found the precise passage in [Compatible cuts and equivariant clocks](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis.md).

Your original instruction was:

> **Make the clock primary.** Formalise partial equivariant clocks on a column: defined on a region, cheaply evaluable from row data or context, failing at exits. Give the gluing law on overlaps and state exactly what a cover by such clocks buys in dependent-read depth.

This was a substantially more radical ambition than constructing a compressed first-return permutation.

We were investigating whether there was a mathematical coordinate system in which **the progression of decompression became an accessible variable, rather than something discovered by following the permutation.**

Consider the original situation:

**Ordinary inversion**

```text
0 → 1 → 2 → 3 → 4 → 5
Each next address depends on the previous read
```

**The derived-BWT approach**

```text
0 ─ 1 ─ 2 ─ 3 ─ 4 ─ 5
┊           ┊       ┊
● ────────→ ● ────→ ●
Construct shorter paths, then traverse them
```

**The original clock ambition**

```text
                 Evaluable coordinate
                ↙  ↙  ↓  ↓  ↘  ↘
               0   1  2  3   4   5
Access or generate positions independently
```

The final diagram represents the stronger computational ambition, not an established capability of the decoder.

The middle construction is mathematically elegant. But it is not necessarily a route to the bottom construction.

And I think we have become increasingly absorbed in improving the middle construction.

## 2. The original clock experiments were themselves deeply revealing

We shouldn't forget [#2539 — Context clocks and numeric induction](https://github.com/lmmx/mibz2/pull/2539).

This investigation actually executed parts of the experiments proposed in our original synthesis.

Its GUID result is particularly instructive.

| | |
|---|---:|
| Non-repeat Open visits covered | 28.3% |
| Exact phase certification | 96–100% |
| Singleton transport bands | 99.99% |
| Context grammars passing | 0/6 |

The researcher could almost perfectly identify where a row belonged in the temporal structure of a GUID. But that knowledge gave almost no economical way of transporting its row coordinates.

**We found the clock without finding the motion.**

This is a much more interesting mathematical failure than simply discovering that a compressed permutation is too expensive to construct.

It tells us that timing, transport and output are separable mathematical problems.

The original synthesis explicitly warned us about this. Its computational contract required:

\[
(\text{phase},\ \text{first hit},\
\text{destination},\ \text{output},\
\text{exit adapter}).
\]

A cheap clock was only one constituent of the desired construction.

## 3. Why the derived-BWT work has disappointed computationally

The derived BWT gives us a new permutation over a smaller alphabet of excursions.

But constructing it still requires discovering those excursions.

The latest investigation paid for approximately:

| Acquisition operation | Held-out count |
|---|---:|
| Boundary propagation | 13.56 million pair moves |
| Residual return-word spelling | 23.57 million LF steps |
| Distinct return words | 422,682 |
| Dictionary byte payload | 22.11 million |
| Derived routing bands | 741,399 |

Source: [Wavefront constructor investigation](https://github.com/lmmx/mibz2/blob/ee1c8875/research/permutation-constructor-probes/derived-column-wavefront-constructor/INVESTIGATION.md).

For comparison, the existing Open decoder already reduces the relevant raw traversal to approximately 13.53 million Open edges on those blocks.

These operations are not equally expensive, so their counts cannot directly predict wall time. Nevertheless, the scale of the problem is obvious.

We are undertaking a very considerable computation to create a representation intended to save computation.

And the most worrying possibility is that **we have simply moved the dependent traversal from the consumer into the constructor.**

That is almost the opposite of what we originally wanted.

## 4. We should make decompression primary, not the derived BWT

There is a methodological point here that goes back to our original discussion of Grothendieck.

We wanted to change the ambient mathematical theory until the computational problem became easier, rather than progressively perfect a particular representation.

But once we discovered the derived-BWT theorem, it became a privileged object of investigation. We started asking how to construct it, compress it, compose it, classify its fibres and represent its family.

Those are excellent mathematical questions.

They are not necessarily the questions that will produce a fundamentally faster decoder.

The computational question ought to be:

> Given the information already supplied by a compressed bzip2 block, what is the least expensive mathematical construction that produces its ordered decoded output?

There is no requirement in that formulation to construct a BWT, derived BWT, complete first-return permutation, suffix tree, return dictionary or even a globally evaluable clock.

Those are possible means, not ends.

Perhaps we only need to construct a particular evaluation of a derived BWT, without constructing the derived BWT itself.

That is a distinction I would now make central.

## 5. Recovering the algebraic ambition

Suppose \(I_W\) denotes induction to a context and \(E\) denotes evaluation into decoded output.

Our current strategy is approximately

\[
L\xrightarrow{I_W}D_W
\xrightarrow{E}\text{output}.
\]

We have been trying to make \(I_W\) cheaper.

But the genuinely algebraic question is whether the composite

\[
E\circ I_W
\]

admits an entirely different factorisation.

```text
Original data ── Induce ──→ Complete derived BWT
      │                              │
   Acquire                        Evaluate
      ↓                              ↓
Alternative representation? ──→ Decoded output
```

Seek a cheaper realisation of the same composite operation, not necessarily a cheaper construction of the intermediate object.

For example, could we formulate inversion as a system of equations over ordered word fragments, where solving the equations collectively generates output without separately constructing the entire intermediate routing structure?

Could an algebra of output intervals enable direct assembly of independently generated fragments?

Could the upstream Huffman, RLE2 and MTF representations supply information that becomes expensive to recover once we have materialised the BWT?

These directions are speculative, and versions of them have been explored already. But they express the original ambition better than simply commissioning another wavefront constructor.

This is also where the independent species and word-algebra research could become genuinely consequential.

## 6. What I would do with the current campaign

I would not abandon it. Nor would I enlarge it right now.

The existing mathematical investigations deserve to complete. The constructor STOP should become a boundary on subsequent research.

But I would change the campaign's centre of gravity.

| Continue | Reconsider |
|---|---|
| Mathematics of derivation and composition | Complete derived-column construction as the default objective |
| Exact structural obstructions | Small improvements to a constructor requiring a 59–67% total cost reduction |
| Independent library research | Mining mathematics merely to justify the existing architecture |
| Cheap output generation | Materialising representations whose only consumer is decompression |
| Directly supported engineering gains such as U10 | Assuming a more elegant representation must ultimately be faster |

The [U10 attribution](https://github.com/lmmx/mibz2/pull/2579) provides a useful contrast. Its instruction-count advantage is substantial, and it has an identifiable small port deserving physical validation. It is not the radical mathematical breakthrough we sought, but it is a credible engineering opportunity.

I would keep that progression alive independently.

## 7. What I would send to Claude

Rather than recruit another swarm, I would ask Claude to reconsider the campaign itself.

```text
Reconsider the derived-BWT campaign in light of the valid physical STOP at 95c74589.

Return to the original Grothendieckian journal discussion, especially compatible-cuts-and-equivariant-clocks-synthesis.md and its instruction to make the clock primary.

Are we now optimising an intermediate mathematical object rather than solving the original computational problem? Distinguish cheap timing, cheap transport, cheap output generation and acquisition cost.

Consider decompression itself as the primary operation. Investigate alternative factorisations of induction followed by evaluation that need not materialise a complete derived BWT.

Review the campaign leads against this ambition and the existing negative evidence. Preserve the independent mathematics, but identify where the computational programme needs a substantive change of viewpoint rather than another constructor variant.

Do not launch another swarm yet. Discuss the direction with me first.
```

## My assessment

I think we have had a genuinely successful mathematical campaign and, so far, an unsuccessful attempt to turn its central discovery into faster decompression.

I also think I contributed to the drift by becoming enthusiastic about the mathematical coherence of the derived-BWT family and recommending a larger campaign around it.

The physical result deserves to change our thinking.

It does not prove that every derived-BWT-based decoder must lose, or that the original clock ambition is impossible. But it does substantially weaken the case for our current materialisation strategy. I have verified the outcome receipt and the constructor investigation, not independently rerun the physical benchmark.

**The original aspiration was to discover mathematics that makes computation disappear, not mathematics that describes an expensive computation more beautifully.**

That is the aspiration I would recover now.

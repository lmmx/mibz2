# MIBZ2 — research horizon, 2 December, 15:59 GMT

2 December 2026 — conversation response preserved verbatim in prose. Chat visualisations are represented as Markdown tables and Mermaid diagrams; the interactive station-demand model is preserved as its formula, initial values and preset.

There is a distinction emerging in the research that I find more consequential than any individual benchmark result: **the swarm is discovering how to avoid computing parts of the permutation at all, rather than simply computing them faster.**

Several lines of inquiry are approaching that possibility from different directions. I'll distinguish what they have actually demonstrated from what their discoveries might make possible.

## 1. Current swarm activity

Two further batches of six participants have successfully started since our last assessment.

| | |
|---|---:|
| Peers launched across today's five observed batches | 42 |
| Last reported working or newly admitted | 35 |
| Completed and retired | 5 |
| Startup failures | 2 |

Of those 35, two were reported idle awaiting their own background tests, and the twelve newest arrivals have not yet reported individual progress. There are 22 live reservations. These are recorded observations rather than an exact real-time process census.

Yesterday's expired swarm no longer appears among the active runs.

[Current frontier status](https://github.com/lmmx/mibz2/issues/943)

There have also been three useful new developments:

- Our evidential-escalation amendment [#2284](https://github.com/lmmx/mibz2/pull/2284) merged at 15:57. Claude has already identified conflicting tooling ownership and proposed narrowing its initial implementation to the classifier and tests in [#2289](https://github.com/lmmx/mibz2/pull/2289).
- The returned ideal-parts workstation experiment passed all 204 run-validity checks. Its independent scientific readback has been reopened through [#2268](https://github.com/lmmx/mibz2/pull/2268).
- The faster A5/A6a constructor prototype is now admitted for implementation through [#2283](https://github.com/lmmx/mibz2/pull/2283).

The workstation queue remains starved, however. None of these developments yet establishes a new production speed record.

## 2. The speedups we have already demonstrated

The following are real experimental results, but they concern different computational operations and comparators. They cannot simply be multiplied together.

*Selective partial contraction — dense source code*

**2.02–2.43×**

**Faster prebuilt permutation consumption**

Selective shortcuts allow the decoder to emit several bytes per navigation step without retaining a separate selector structure. Approximately 93% of bytes are covered by shortcuts, with 71% fewer visits.

*Construction cost excluded; compared against the four-lane FL control.*

[Evidence — #2257](https://github.com/lmmx/mibz2/pull/2257)

*Trigram first-return maps — Wikidata*

**3.5–4.5×**

**Faster prebuilt emission than the matched Open control**

One lane consuming the new mathematical representation outperforms four lanes consuming the existing one.

*116 held-out Open blocks; warm and cold VM measurements. Construction remains too expensive.*

[Evidence — trigram product receipt](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-01-kgram-flat-frontier.md)

*Transport geometry*

**14.6–29.4×**

**Faster construction of a shallower shortcut table**

A run-optimised two-byte constructor avoids much of the work of the earlier reference builder.

*Not an equivalent-depth constructor speedup or a gain against the shipped decoder.*

[Evidence — #2264](https://github.com/lmmx/mibz2/pull/2264)

*Direct endpoint induction*

**32–34%**

**Reduction in constructor time**

Constructs first-return edges directly through labelled interval elimination rather than the previous backward-trie propagation.

*Three valid confirmation cells; complete construction and emission still approximately twice as slow as OpenCells.*

[Evidence — #2252](https://github.com/lmmx/mibz2/pull/2252)

What strikes me is how the improvements are beginning to appear on **both sides of the construction–consumption boundary**.

Previously, the swarm could produce extremely attractive permutation representations but could not afford to construct them. Now it is discovering mathematics specifically concerned with removing the construction expenditure.

That is where the larger opportunity lies.

## 3. The most immediate breakthrough candidate: selective Open contraction

There has been a fresh development at **15:55:07**: one of the independently acquired selective-contraction investigations has pushed its actual Rust implementation and frozen it for confirmation.

[Implementation checkpoint e7711e4](https://github.com/lmmx/mibz2/commit/e7711e49d9f4e8b64a0b9d44d1e4993c0d8dee3c)

This is no longer merely a research proposal.

To understand why it matters, consider the result that motivated these investigations.

**The selective-contraction paradox**

*Dependent constructor propagation steps on 116 held-out Wikidata blocks*

| | Steps |
|---|---:|
| Complete construction | 15.37 million |
| Selective construction | 3.00 million |

**80.5% of propagation eliminated**

*But the cost reappeared in consumption*

| | Visits |
|---|---:|
| Shipped Open visits | 13.53M |
| Selective + single-byte fallback | 20.21M |

The selective constructor removed an enormous quantity of work by refusing to materialise single-use shortcuts.

But it then had to reconstruct the excluded bytes through an inefficient fallback. The computation removed from construction reappeared in consumption.

The current investigations propose something much more interesting: **compose selective contraction with the existing OpenCells run-skipping capability.**

The earlier receipt estimates that Open run-skipping could replace approximately 17.72 million individual fallback visits with around 2.3 million run-skipping visits.

That gives the following indicative arithmetic:

*Potential consumer visit count — not yet measured*

| | Visits |
|---|---:|
| Shipped OpenCells | 13.53M |
| Selective contraction, old fallback | 20.21M |
| Selective contraction + Open fallback | 4.79M |

**~65% fewer visits**

*Conditional on the earlier fallback estimate transferring to the composed implementation.*

The potential is a consumer making approximately one-third as many dependent visits as shipped OpenCells, while avoiding four-fifths of the previous constructor's propagation steps.

This does not imply a threefold speedup: the visits have different costs, and the combined construction must still be paid for. But it is a compelling direction because it addresses the exact obstruction that previously prevented the mathematical product from becoming useful.

I am particularly interested in the confirmation results now being generated.

## 4. What else is on the horizon?

There are several complementary avenues of research, each attacking a different form of unnecessary computation.

| Research avenue | Potential value | Maturity |
|---|---|---|
| Selective Open contraction | Substantially fewer dependent navigation steps | Executable prototype |
| Symbolic transport selection | Reject expensive representations before constructing them | Verified mathematics and fitted models |
| Move-pointer band squaring | Compose permutation maps without comparison sorting | Mathematical proofs |
| Iterated Open contraction | Exploit structure remaining after the existing contraction | Registered investigation |
| Decoupled Open pipeline | Remove intermediate work across decoder stages | Registered investigation |
| Fast A5/A6a construction | Reduce construction costs of the existing decoder | Previously benchmarked prototype |
| Segmented scratch rescue | Reduce memory pressure, particularly on non-Open workloads | Active implementation |

The A5/A6a work is probably the closest to a conventional production improvement. Its earlier experiments demonstrated a **36–39% reduction in A6a execution cost**, translating into roughly 6–10% lower whole-decoder CPU time at one worker on the tested VM configurations.

[Fast A5/A6a research claim and evidence](https://github.com/lmmx/mibz2/blob/master/frontier/claims/default-a5a6a-fast-build.toml)

But the more radical investigations potentially change the computational structure of decompression itself.

## 5. How far might this take us towards 10 GB/s?

Your current reference is v0.5.23, decoding approximately 839 MB of Wikidata output in 174.9 ms on the i9.

| Established reference | Research destination |
|---:|---:|
| 4.80 GB/s | 10.0 GB/s |

*Required reductions in existing station demands*

| | Current demand | Target wall-time budget | Demand to eliminate |
|---|---:|---:|---:|
| Serial scanner | 140 ms | 83.9 ms | 56.1 ms |
| Worker service / 8 | 146.9 ms | 83.9 ms | 63.0 ms |

The scanner currently imposes a limit of approximately 6 GB/s if its demand remains unchanged, regardless of how fast the permutation consumer becomes.

However, worker improvements are still extremely valuable. They may unlock opportunities to redistribute scanner work, reduce shared-cache contention and change the optimal parallel factorisation.

Here is an illustrative model using the currently recorded station demands. You can vary hypothetical improvements to see why composition matters.

**Conditional throughput ceiling**

*Explore hypothetical reductions in existing station demand.*

Let $s$ and $w$ denote the scanner cost reduction and worker cost reduction in percent, respectively (the original interactive sliders ranged from 0 to 60 in steps of 5). The model is:

$$
S=140(1-s/100),\qquad W=146.9(1-w/100)
$$

$$
B=\max(S,W),\qquad Q=839/B\ \mathrm{GB/s}.
$$

| | Initial configuration | Explore a near-10 GB/s configuration |
|---|---:|---:|
| Scanner cost reduction | 20% | 40% |
| Worker cost reduction | 30% | 45% |
| Scanner | 112.0 ms | 84.0 ms |
| Workers | 102.8 ms | 80.8 ms |
| Conditional throughput ceiling | 7.49 GB/s | 9.99 GB/s |
| Binding station | scanner | scanner |

*Optimistic station-limited ceiling, excluding additional delivery and coupling costs. Not a performance prediction.*

[Source: established decoder system model](https://github.com/lmmx/mibz2/blob/master/frontier/DECODER.md)

I don't think we can yet claim that the current investigations provide a complete route to 10 GB/s. But we are beginning to see credible mechanisms for reductions of the necessary magnitude at particular stages, rather than relying exclusively on incremental microarchitectural improvements.

## 6. Condensation — I have reread our journal

I've recovered both of our discussions:

[Condensation and operative knowledge](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-condensation-and-operative-knowledge.md)

[Condensed executable capabilities: molecular circulation and the formation of problems](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-condensed-executable-capabilities.md)

What is particularly exciting is that we now have a concrete instance of the phenomenon we were discussing earlier today.

At 15:18, we articulated condensation as:

> A locally apprehensible and invocable mathematical or computational operation that retains the useful power of a larger body of reasoning without requiring its entire history to be reconstructed.

We distinguished this from merely shortening documentation or compressing information.

And at 15:50, a participant published an executable investigation into precisely the transport-fragment identity that we had identified as an example of condensation.

### The mathematics is becoming operative

Consider the identity:

$$
m(cu)=r_c(I(u))+h_c(u)
$$

Previously, determining the representational complexity of a word's transport could require constructing its destination segments.

The identity makes that complexity available through counting two local properties.

~~~mermaid
flowchart TD
 A["Parent transport geometry"] --> C["2 intersecting runs + 2 internal cuts"]
 B["Runs containing character c"] --> C
 C --> D["4 resulting fragments"]
~~~

*Illustrative geometry: child complexity becomes knowable before its destinations are materialised.*

This means we can formulate an exact test for whether a child has sufficient mean segment width:

$$
r_c(I(u))+h_c(u)
\leq
\left\lfloor\frac{N(cu)}{\tau}\right\rfloor
$$

The operation can potentially reject unprofitable constructions without performing them.

**Knowledge about computation has become a substitute for computation.**

The participant has taken that relationship, verified it over hundreds of thousands of finite cases, developed counterexamples and incorporated it into executable symbolic search and cost modelling.

This is a much stronger example of condensation than merely recording a theorem in the Atlas.

## 7. Condensation is happening at two scales

I think we are glimpsing a very interesting correspondence between the mathematical work of the swarm and the organisation of the swarm itself.

**Within the decompressor**

~~~mermaid
flowchart LR
 A["Row 0"] --> B["Row 1"] --> C["Row 2"] --> D["Row 3"] --> E["Row 4"] --> F["Row 5"] --> G["Row 6"]
 A ==>|"Shared path behaviour becomes a shortcut"| G
~~~

Many dependent permutation steps become one locally accessible operation.

**Within the research collective**

~~~mermaid
flowchart TD
 A["Derivation"] --> F["Executable capability"]
 B["Proof"] --> F
 C["Experiment"] --> F
 D["Counterexample"] --> F
 E["Implementation"] --> F
 F --> G["New inquiry"]
 F --> H["New inquiry"]
 F --> I["New inquiry"]
~~~

Many mathematical derivations become one locally invocable research capability.

In both cases, the objective is not simply to preserve information. It is to transform its representation so that its useful consequences become accessible without repeating the activity that originally produced them.

The decoder need not traverse every elementary permutation edge.

The researcher need not traverse every elementary step of the previous investigation.

This is an analogy, not a formal equivalence under Eisenstat's mathematical theory. Nevertheless, I think it identifies a shared economic principle.

## 8. From condensation to molecular circulation

The relationship between today's investigations is increasingly looking like this:

~~~mermaid
flowchart TD
 A["Labelled first-return maps<br/>Exact mathematical product"] --> B["Selective contraction<br/>Remove unreused work"]
 A --> C["Transport geometry<br/>Construct by interval"]
 B --> D["Open fallback hybrid<br/>Executable prototype"]
 C --> E["Symbolic selectors<br/>Executable search"]
 C --> D
 D -.-> F["Selective transport constructor<br/>Cheap construction + cheap consumption"]
 E -.-> F
 F -.- G["Possible future conjunction"]
~~~

*Observed mathematical inheritance and a prospective composition. The dashed final conjunction is my interpretation, not an observed implementation.*

Notice that none of these investigations needs to be considered the definitive successor to another. They can draw on different properties of the same mathematical material.

That is why condensation complements the rhizomatic organisation so well. Knowledge becomes detachable without becoming unintelligible, and can subsequently enter into alliances with other knowledge.

There is evidence of this occurring through the pinned mathematical contracts and executable research products. We do not yet have convincing evidence of participants reusing each other's *unfinished* work during the current wave, which would be an even stronger demonstration of molecular circulation.

## 9. What I think we are glimpsing

The most compelling possibility is a decoder that does not commit in advance to constructing one comprehensive representation of the inverse permutation.

Instead, it might discover locally which parts of the permutation admit useful shared transport, construct those economically, and use other exact operations wherever contraction would cost more than it saves.

This would make the representation itself adaptive to the computational possibilities latent in each compressed block.

The mathematics would not merely describe the permutation. It would allow the decoder to discriminate between different ways of actualising it.

And at the level of the swarm, the corresponding development would be a collective whose accumulated mathematical capabilities continually reduce the cost of further invention.

**That is the deeper promise of condensation: not simply a faster decoder, but an increasingly powerful means of discovering faster decoders.**

For now, the immediate experiment I am most interested in is the selective Open fallback implementation pushed at 15:55. Its confirmation could tell us whether we are finally beginning to cross the paid construction–consumption barrier.

I have made no repository changes during this assessment. The reported experimental results come from the repository's archived evidence; the prospective speedups and future conjunctions are my interpretations, not independently reproduced measurements.

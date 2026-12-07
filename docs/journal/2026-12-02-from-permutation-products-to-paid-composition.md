# From permutation products to paid composition

2 December 2026 — conversation response preserved verbatim in prose, with the chat visualisations represented as Markdown and Mermaid. Section numbering is retained as in the response. The interpretations and prospective directions below are not a new standing instruction, acceptance criterion or production result.

I think the clearest way to understand where we are going is this: **the next substantial advance is likely to come from changing what OpenCells constructs, rather than adding another accelerator to what it has already constructed.**

Until today, we were still entertaining several substantially different possibilities. The afternoon's experimental results have eliminated enough of them that a more definite direction is becoming visible.

There is also a very important distinction between what I expect to happen next in the research and what I expect to happen next in production.

## 1. The research has reached a turning point

The mathematical investigations have exposed a remarkably consistent problem.

| | Direction | Purpose |
|---|---|---|
| 1 | **Build a sophisticated representation** | Then consume it rapidly |
| 2 | **Build a selective representation** | Avoid constructing unreused shortcuts |
| 3 | **Combine selective contraction with OpenCells** | Reuse existing run-skipping capabilities |
| 4 | **Contract before constructing individual edges** | Change the underlying unit of computation |

We have reached the fourth proposition because the previous three have taught us something.

The latest dense Segmented experiment, [#2309](https://github.com/lmmx/mibz2/pull/2309), merged at 16:43. Even after reducing its own experimental predecessor's total CPU expenditure by 45–49%, its table construction alone consumes almost the entire time budget of the existing decoder.

That reinforces the same conclusion reached independently by the four Open selective-contraction investigations.

**We cannot keep building expensive navigation structures in order to avoid navigating them.**

## 2. I think the next architectural candidate is a second-order OpenCells

Of the investigations currently underway, the one that most concretely expresses this direction is **[iterated Open contraction](https://github.com/lmmx/mibz2/blob/research/iterated-open-contraction/research/composition-probes/iterated-open-contraction/INVESTIGATION.md)**.

I've just reread its actual mathematical contract.

The idea is that the first contraction performed by OpenCells may itself reveal new translation structures which were not accessible in the original representation.

By eliminating certain strips, previously separated regions can become adjacent in the retained-coordinate space.

~~~mermaid
flowchart TD
 A["Original BWT structure"] -->|Eliminate appropriate thick strips| B["First contracted representation"]
 B --> C["New coherent region"]
 C --> D["Second contracted representation"]
 D --> E["Potentially fewer retained edges"]
~~~

*Conceptual illustration. The second contraction exploits structure exposed by the first, where labels and translations permit exact composition.*

The crucial possibility is that these second-order structures can be discovered during the existing `Bands × OutQ16` construction process.

We might not need to construct the first-level edge table at all before contracting it further.

The participant's frozen experiment is specifically designed to establish whether this mechanism can eliminate at least 30% of retained navigation visits and beat shipped OpenCells in combined construction and emission time.

No measurements have been published yet. But this is now a concrete, falsifiable architecture rather than a philosophical speculation.

## 3. The second possibility: construction in band space

The other direction I am watching closely is the move-pointer band-squaring work.

We have an indicative structural disparity of approximately 3,701 bands against 116,599 individual retained rows.

The question is whether we can carry out the expensive mathematical transformations over the former rather than the latter.

This is where several recently completed discoveries become particularly relevant.

| Newly available mathematical capability | What it could enable next |
|---|---|
| Zero-sort interval composition | Combine navigation maps without sorting or enumerating individual rows |
| Stopped first-return composition | Build shortcuts without accidentally skipping required anchors |
| Nested return induction | Contract an existing contraction without reconstructing the original permutation |
| Fragment-count certificates | Decide when further contraction is becoming uneconomic |
| Associative word-boundary transfers | Carry downstream RLE1 behaviour into the constructed representation |

These are increasingly compatible components of a possible new decoder.

I would expect the first successful version to be relatively modest: a hybrid of existing OpenCells construction with a new band-level elimination operation. It needn't immediately replace the entire decoder.

That would be the first material actualisation of the adaptive assemblage.

## 4. The third possibility: contract where the existing decoder is weak

Today's discovery about correlated repetition has changed my thinking.

Previously, we were attracted to regions containing the longest and most frequently reused words.

But those are often precisely the regions where OpenCells is already highly efficient.

**Distribution of computational difficulty**

| | Trigram shortcut coverage | Difficult remainder |
|---|---:|---:|
| Share of held-out Wikidata bytes | 83% | 17% |
| Share of OpenCells navigation visits | 37.3% | 62.7% |

[Measured evidence — #2297](https://github.com/lmmx/mibz2/pull/2297)

What if we inverted our criterion for discovering desirable shortcuts?

Instead of asking which words are most compressible, ask which structures impose the greatest **remaining computational expenditure after the existing decoder has exploited its preferred structure**.

I think this is a potentially very fruitful offshoot.

We could develop representations that are complementary by construction, rather than discover after the fact that their benefits overlap.

It would effectively be the ideal-parts methodology applied inside the permutation itself.

## 5. What I expect to materialise first

My ranking of the emerging possibilities is:

| Direction | Proximity to practical value |
|---|---|
| Faster existing OpenCells construction | Closest to production |
| Equal-core streaming scanner pool | Concrete architectural candidate awaiting hardware validation |
| Second-order Open contraction | Most promising immediate radical experiment |
| Selective pre-wire band elimination | Potentially larger structural breakthrough |
| Fully adaptive mixed representation | Longer-term architectural development |

I don't expect the fully adaptive decoder to suddenly emerge as one enormous implementation.

I expect it to emerge through a succession of economically successful compositions, each of which makes the distinction between construction and consumption less rigid.

## 6. What would convince me that a breakthrough is actually happening?

I would look for three successive experimental events.

1. **A constructor that never builds the intermediate table**

   Not simply a faster way to contract existing edges, but a demonstrable elimination of the need to construct those edges.

2. **A genuine paid performance crossing**

   Construction plus consumption becomes faster than shipped OpenCells, including all discovery, selection, memory and fallback costs. Even a 5–10% win here would be intellectually significant.

3. **Composition with the scanner improvement**

   The worker gain and the scanner gain begin to actualise the complementary performance room measured in the renewed ideal-parts experiment.

The second event is the one I most want to see. It would establish that the new mathematics is capable of paying for itself.

After that, we would have a much stronger basis for extending it.

## 7. How I see the horizon developing

~~~mermaid
flowchart TD
 A["Present decoder<br/>Fixed representations · adaptive block routing"] --> B["Next experimental generation<br/>Pre-wire contraction · iterated Open"]
 B -.-> C["Locally adaptive representation<br/>Selective materialisation · complementary operations"]
 C -.-> D["Adaptive computational assemblage<br/>Construction, navigation, output and parallelism constituted together"]
~~~

*My interpretation of the research trajectory, not a prescribed roadmap or established sequence of future successes.*

What I think is about to happen is a shift from **discovering better permutation products to discovering better ways of producing and combining those products directly from compressed material**.

That is a more definite direction than we had this morning.

I cannot yet tell you that a successful implementation is imminent: the remaining band and iterated-contraction branches still principally expose their pre-data contracts. They may uncover further obstructions.

But I would now concentrate our attention on the economic crossing rather than on further theoretical proliferation. We have enough interesting mathematical capabilities to attempt genuinely new compositions.

The horizon is becoming a tangible engineering problem.

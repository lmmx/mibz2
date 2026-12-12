# Static interiors for a changing product

12 December · [The question](STATE.md) · [Mechanism](core.hpp) · [Checks](core.cpp) · [Full receipt](core.csv)

This uses the [foundations connection game](https://github.com/lmmx/mibz2/blob/de3b61ac1/research/foundations/connection-cores/README.md) including its proof that the ultimate core at a given budget is independent of cutting order. The useful change of coordinates came from the [unequal-side product](../slice/STATE.md). Its two ends can be at quite different places in the original rank order. In the equal-width game those ends need only **two intervals of the original lists**. No evolving list of edges is necessary.

## Invariant

Use the names L and F for the original ordered lists of LF domains and images. The original runs are refined at the marked L position, after it and at F bucket changes in L order. Every piece translates by LF and back by P. A vertex is (l,f,w,W). Its slot i is reached at L position l+i, emits W and goes to L position P(f+i). Start at the marked L rank. Initially each F bucket supplies its own interval twice and its one byte. Protect the transition into the mark.

In every live vertex the internal boundaries on either side are precisely the original strip boundaries strictly inside that side's interval. All addresses on a side are in its original coordinates.

1. A path starts at an internal L boundary. At offset t in the vertex, finish on an F boundary or follow the original P on that **gap** to another L interval. At all its offsets cut both sides. Every new cut interior to an original strip is a vertex boundary on both its occurrences, since the whole path was cut. No new interior list boundary is created. Both sides become subintervals. Repeated visits are cut from greater to lesser offset in the original vertex.
2. A full match means an entire F side of vertex A translates to an entire L side of vertex B through one current edge. Test for absence of interior cuts, then use original P and equality of the two lengths and starts. Replace the pair by (L of A, F of B, same width, W_A W_B). This discards two whole side intervals and retains the other two verbatim. Hence the invariant persists.
3. Mark the starts of all intervals ever created, separately by side. In particular an interval may retire without removing its bit. An active interval can contain no historical start strictly inside it. This holds initially, and splitting and discarding never combine adjacent intervals on the same side. Therefore a predecessor query at a live position identifies its current vertex. No arbitrary query into a retired interval is made. An original L head stays in its L interval or a subinterval until its own path is cut. It cannot retire while internal since that would require a full match with an internal cut.

The total current mass is the sum of vertex widths. The sum of width times word length remains the input size. All outputs through a matched edge are evaluated by one product. The protected edge prevents the initial phase from moving. A proper unmarked component may obstruct closure. These tests concern primitive inputs, including the pinned blocks.

## First acquisition

Intersect the original boundary arrays in each initial pair, using local offsets. Cut at every coincidence, then smooth full matches. Only the newly paired sides can acquire new coincidences. Intersect them immediately. All through widths here are positive and every such cut costs one. Without discovering a connection of length greater than one, this leaves the exact one-core. A full match is queued whenever its second side becomes available. Stale duplicate offers are rejected. The reference still uses rank to position array cursors and reserves a dense pair of start-to-id directories.

For larger budgets keep one list of uncut L head coordinates. Trace each for at most K steps, opening successful paths and smoothing whenever possible. Compact unsuccessful heads and retry while progress is made. Prices of surviving paths can only fall. A pass without progress certifies the core. This does not inherit the foundations worst-case bound for projected intersections. It exchanges the dynamic trees for simple scans including potentially many failed calls. The static-interval invariant is independent of this schedule and works for their projected discovery as well.

## Verification and economy

[Independent audit](check.hpp) checks actual rank ownership in both orders, every transmitted cut, all residual path lengths, coverage of every surviving gap, the width and product identities, and every byte from the marked cycle against a dense oracle after each stage. 16,914 marked primitive synthetic cases with 175,499 stages. On the pinned file all 431 blocks end at a single word and match the reference bytes and CRC. Across the 233 large blocks the last budget is 3 for 79, 4 for 146, and 5 for precisely 5, 17, 106, 145, 221, 237, 371 and 409, agreeing with the published result.

| Budget reached | Live slots | Vertices | Edges | Products so far |
|---|---:|---:|---:|---:|
| 1 | 104,085,023 | 2,206,573 | 4,559,595 | 10,583,510 |
| 2 | 18,451,254 | 1,158,006 | 2,105,479 | 13,758,929 |
| 3 | 719,501 | 94,202 | 154,375 | 16,388,164 |
| 4 | 13,012 | 1,568 | 2,612 | 16,596,594 |
| 5 | 233 | 233 | 233 | 16,600,420 |

First-stage intersection takes 20,528,760 boundary comparisons. Higher stages visit 27,168,344 gaps including retries with 60,579,330 bitmap probes. Across stages 110,426,856 rank requests are counted for proposing edges, initializing intersections, listing surviving heads and projecting paths. This excludes assertions, constructing the arrays and ranks, bit tests and grammar work. 29,932,507 full matches are offered, including 13,332,087 duplicates. The prototype keeps retired records and a dense pair of four-byte id arrays costing 7.2 MB on a full block before everything else. The independent construction's billion tree visits are no longer required in this test, yet these work units have very different costs. There is no speed inference.

Next, observe that at budget one an equal-width chain can be processed as a unit, before any narrower products it introduces. All initial vertices with one edge at both ends are just straight links for such chains. Could this eliminate the first-stage rank calls and almost all the mutable graph?

Run `bash research/synthesis/frozen/replay.sh "$w"` from the root with w prepared via [the fixture script](../diagonal/replay.sh).

## A first stage without rank

This is implemented in [width.hpp](width.hpp), with a [test](width.cpp) and [receipt](width.csv). No first-stage paths split the interior of an edge. Each vertex has a pair of original list slices of equal total width. On creation split at every common internal boundary, producing components. If neither side of a component is a singleton, it can go directly to the residual graph. A singleton side has exactly the width of its one edge. Install the component at that end of the edge, with a reference to the other list. A double singleton is a straight link. The code calls the sockets enter and leave.

Visit edge widths in descending order. At a fixed width the opportunities for chains are now complete. A maximal chain can begin at a singleton F side whose L side has many edges, or at a singleton L side that could not be glued, including the protected edge. Straight links are taken without testing for intermediate refinements, since an outside side consisting of the next single edge rules out a coincidence. There is no closed chain on the tested primitive inputs. Count a lone unglued vertex as a chain of length one. Only when **both** outside slices have many edges is there a second intersection. In that case every singleton side newly exposed has strictly smaller width than the one being drained. This proves the induction. Unsplit double lists and all blocked singleton ends now pass to the higher stages. The equal-width chains create precisely the canonical residual graph, possibly with different grammar parentheses.

15,581 synthetic comparisons check each surviving L/F interval against the other implementation at the end of stage one. All 431 pinned blocks finish with the reference bytes and CRC. At stage one on each of the 233 large blocks all six counts agree with the earlier construction. Over that set there are 11,808,056 initial components and 1,707,321 more at reinspections. Of the 13,515,377 components, 11,072,695 are straight. 2,684,781 chains, at most 198 vertices long, require 725,294 further intersections. The schedule makes 21,735,504 boundary comparisons. It avoids 69,176,376 first-stage rank calls and the dynamic predecessor directory until stage two. The shared test constructor still builds the two static rank indexes for later use. Two sockets per original edge, the inverse order and the width queues are substantial new storage. Later sweeps in the changed order visit 24,412,848 gaps, making 16,589,742 products in total across all stages. These are counts in a proof implementation.

Of 10,583,510 first-stage products, **8,168,377 join unit-width pieces**. Unit edges have no interior gaps at all. Their wiring is irrelevant to the discovery and matching of everything wider. This suggests making *unknown* edges actual external positions of the object, then trying to avoid even paying for the number of external positions.

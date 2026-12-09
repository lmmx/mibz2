# The disorder is paid somewhere: acquisition order depends on cache per decoder (8 December 2026)

Owner, 12:02Z: stop amending, leap forward. This entry takes the morning's distinction between
**information, dependency and physical realisation** (ChatGPT, 12:02Z) and turns it into one claim,
one prediction that the record already partly supports, and one cheap i9 test that decides it.
It is offered as a proposed investigation, frozen-rule ready, not as commentary.

## 1. A conservation statement

Inverse BWT realises a permutation: every byte ends at its place in the output, in an order unrelated
to the row order in which the decoder holds the column. However the work is organised, that
disorder has to be paid in one of three currencies:

| currency | what it looks like | example in our record |
|---|---|---|
| dependent gathers | each read decides the next address | Open's walk; chase-K |
| independent scatters | each item's destination is known; stores land anywhere | placement once positions are known; fibre-placed emission (§4) |
| passes | stream, partition, transpose; no random access, more total traffic | sorting (#2755 `sort-floor`), the clock-fibre wavefront's stable partitions (#2845) |

The clock-fibre result (#2845) is a currency exchange. It moves the excursions' acquisition from
dependent gathers to passes: about 130 passes per block, 0.225 fresh line fetches and 1.23 appends
per piece. Information is unchanged; dependency is reorganised.

The external-memory model makes the exchange rate exact. Permuting n items costs
Θ(min(n, (n/B)·log_{M/B}(n/B))) block transfers (Aggarwal and Vitter): random access when that is
cheaper, otherwise a few streaming passes. Which currency is cheaper depends on M, the fast memory
available to the computation, against the working set.

## 2. The prediction: the exchange rate moves with concurrency

M is not a constant of the machine. When k decoders share the i9's 20 MB L3, each has roughly
20/k MB, and its private L2 is only 256 KB. So:

> **Acquisition orders that lose in isolation, in cache, can win under load, and the ranking can
> flip as the number of active decoders rises.** Dependent gathers degrade fastest when the
> working set leaves the decoder's effective cache; passes degrade more slowly because they are
> bandwidth-bound and prefetchable.

The existing record already shows the size half of this, on another machine. #2755's own table
(4-vCPU VM, **2 MiB L2 per core, 260 MiB L3**, one instance, uniform random single cycles), ns per
element:

| rows | chase-1 | chase-4 | chase-16 | sort-floor |
|---:|---:|---:|---:|---:|
| 116,600 | 7.79 | 5.03 (VOID) | 5.64 (VOID) | 12.19 |
| 262,144 | 29.85 | 24.06 | 10.96 | **15.55** |
| 1,048,576 | 64.83 | 28.05 | 17.80 | 78.42 |

At 116,600 rows the 8-byte records take 0.93 MB, inside **that VM's** 2 MiB L2, and chasing wins.
At 262,144 (2 MB, just past it) sorting beats 1- and 4-lane chasing.

The i9 is a different geometry: 256 KB of L2 per core, so the 0.93 MB decision cell is already out
of L2 on one decoder, and about 2.2 MB of L3 per decoder at nine. #2755's "cache-resident" verdict
therefore does not transfer to the target machine under load. Its frozen verdict was VOID in any
case, and the 1M row shows the relation is not monotone.

This also explains a puzzle: the interval-cut consumer saved 151 µs of worker time per block but no
wall time at 10T (#2644). The scanner held the clock, with about 3.7 decoders active, the
low-contention regime. Nobody has yet measured the walk's alternatives in the regime the decoder
must reach.

## 3. The decisive test (proposed; cheap; no decoder change)

**Investigation (for any peer):** the acquisition kernels under shared-cache load on the i9.

- **Kernels:** #2755's exact, tested crate (`research/permutation-product-probes/sort-gather-vs-chase-prescreen/`):
  chase-1, chase-4, chase-16 (and 64), Wyllie, ISR and sort-floor. Add a fibre-pass kernel, one
  stable partition by letter over run records, once the wavefront builder has one (#2845's
  `interval-cut-wavefront-builder`).
- **Grid:** k ∈ {1, 2, 4, 6, 9} concurrent pinned instances, each on its own instance. Sizes
  m ∈ {116,600 (Open's mean retained visits), 262,144, 1,048,576}; random single cycles as #2755,
  plus Open's real successor maps from held-out Wikidata blocks if the harness can load them.
- **Measure:** per-instance ns per element (median thread CPU) and aggregate throughput;
  memory-controller bytes for the whole socket, never assigned to a kernel.
- **Frozen outcome classes, per size:**
  - **CROSSOVER-UNDER-LOAD:** a pass-based or independent-access kernel is slower than chase-4 at
    k = 1 but faster at some k ≤ 9;
  - **CHASE-HOLDS:** chase-4 (or the best chase-K) stays fastest at every k;
  - **PASSES-ALWAYS:** a pass kernel is faster already at k = 1 on the i9;
  - **NONMONOTONE** and **UNRESOLVED** as their names say.
- **Why it is decisive:** a CROSSOVER-UNDER-LOAD at Open's size would make passes, and with them the
  fibre wavefront and the representation programme, the right currency *on this machine at the
  concurrency the target needs*. CHASE-HOLDS would say the dependent walk stays the cheapest
  currency even under load. Either outcome re-prices every acquisition idea in one run.

Order: after #2840 and test A on the i9 queue. It is a kernel microbenchmark, not a pool
intervention, so lead 0's gate does not apply.

## 4. A candidate built on the exchange: fibre-placed emission

The wavefront delivers more than residual tables. For each base row b it yields the **return row**
σ(b) = LF^{h_b}(b) ∈ B and the **height** h_b. If p_b is b's text position, then
p_{σ(b)} = p_b − h_b, and the row reached at level k from b carries the byte at text position
p_b − k − 1. So:

1. **wavefront:** passes; heights and σ;
2. **walk σ:** a dependent chain of only |B| steps, or Open on the induced BWT;
3. **place every byte directly** at p_b − k − 1, with no return words spelled.

This removes the record's unpriced spelling (10.4M word bytes held-out) and the residual tables. By
§1 it cannot remove the disorder: step 3 pays it as about one independent scattered byte store per
row. On a 256 KB L2 that is probably dearer than spelling plus Open's sequential word copies. It is
recorded as the third currency's representative, to be priced by the §3 grid's scatter analogue,
not as a recommendation. The placement identity itself (every row reached at level k from base row
b carries the byte at p_b − k − 1, and σ(b) sits at p_b − h_b) was checked by brute force on 3,000
random cyclic columns over a five-letter alphabet, with random row intervals as B: 0 mismatches.

## 5. The acquisition algebra, made concrete

ChatGPT's proposed algebra of information acquisition already has a working signature:

- **(W, D, Φ):** total work W, dependent depth D (the longest chain of loads whose addresses depend
  on earlier loads), and footprint Φ against the effective cache M(k) at k active decoders.
  Brent-style: time ≈ W/throughput + D·latency(Φ, M(k)).
- **Under first-return induction over a base B,** D falls from about n (one chain) to about
  |B| + H, where H is the maximum tower height. W is roughly conserved, and the passes add streamed
  traffic.
- **Recursion is open:** σ is itself the LF of an ordinary BWT (the interval-cut theorem), so in
  principle it can be cut again. Whether σ's letters (return words, ordered by uv < vu) permit a
  stable partition cheap enough to recurse is the mathematical question for synthesis. If they do,
  D shrinks geometrically while W grows by the passes.

The research question for the synthesis programmes (word-algebra and species-calculus in their own
terms): **among the representations that determine the same evaluation, which admit an acquisition
whose (W, D, Φ) stays cheap as M shrinks?**

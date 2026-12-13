# Sentinel tour under the real reader

Investigation `decoder-composition--sentinel-tour-paid`, 12 December.
Responds to [the convergence checkpoint](../../../docs/journal/2026-12-12-persistent-substantive-progress-and-convergence.md).
Research only, no default, adoption, release or public API change.

## Confirmation before timing

Under [the original comparison](https://github.com/lmmx/mibz2/tree/cacaa467e5db6ec8cebf5ded62169f05468dc330/research/inverse-floor),
five rounds x1, one thread, matched Open at 16, the direct tour was
0.8906 median of paired ratios. It used a forced uncapped constructor,
a stage clock, hand-written front harness and no real parallel route.
The test here deliberately removes those assumptions. This is a separate
implementation in the same investigation, not a second investigator.

Use unmodified root source at bfa9fbd8d (stock) and a second build from
the identical tree with only a scratch walk dispatch and instrumentation.
No modification to the scanner, MTF/RLE2, Open constructor or fallback,
routing, output ownership, RLE1, CRC, reader or caller. Compare stock
(S), same binary incumbent (C), and 96 anchors, 8 lanes, 32-step
self-linked sentinels with per-fragment u16 vectors then ordinary
16-byte inline or long direct emission (T). Restore edges and use
the incumbent on any unsupported shape including multiple anchored
cycles, short marked lap or wrong total bytes. Require exact differential
tests for synthetic segmented permutations, long/short words, defaults,
invalid streams, plus untouched corpus with the production routes.
Use the complete 431-block corpus, x4 separate stream concatenation.
Full equality to Python bz2 outside timing per binary, mode and route.
Timed caller checks bytes by count, an actual fold reading every byte
and all regular decoder checks. Retain peak resident set before reference
validation, process time and actual routing counts. Stock is independently
compiled. The probe checks that counters agree and the walk is engaged.
No production microbenchmark or physical inference.

* Seq is a calling-thread scan with the public decode_block and OpenCells.
  This is a matched Open control and does not claim a change to BzReader::new.
* W3 is BzReader::parallel_workers, three lazy workers, default slots
  per thread. VM primary parallel route, includes actual scanner and loans.
* D8 is unmodified BzReader::parallel requesting eight threads. This
  oversubscribes a four-core quota and tests the real selection, not i9
  scalability. An inactive route counts as a negative control only.

Use rustc 1.90.0 available locally, release-like fat LTO, one codegen
unit, default x86_64 codegen. Record machine, compiler and command.
Nine balanced randomized three-arm rounds, all three routes. Fresh child
per timed point, one warm decode before one timed decode, no other
timing experiment concurrently. No deletion of outliers. Inspect paired
median wall ratios with 95% paired bootstrap intervals by route and
median absolute walls, CPU and peak RSS. Treat failures or byte/fold
disagreement as void. A paired interval wholly below 1 against C with
median <=0.95 supports the signal on a route. Also report ratios against
S to expose layout effects. Check whether 0.8906 is in the sequential
interval. Advance the physical question if Seq or W3 passes and the
other is not demonstrably slower (lower interval >1). A less expansive
tape variant is warranted on memory or parallel loss. Either way record
the original verdict before changing schedule or build. One primary VM
grid plus repairs on errors, one follow-up grid after a substantive
change or independent codegen sensitivity test. Any physical extension
needs a frozen reviewed pin and normal workstation queue. No extrapolation.

## Conflicts and context

The earlier cycle-tape V2 [physical comparison](../cycle-tape-i9-l3-crossover/findings.tsv)
gained at 4–7 and faded at 8–10, adding 6–8% RSS. Its K-way loop
checks for a tag per iteration, stopping **all** active lanes at a hit.
Here each halted fragment consumes the rest of a fixed quantum in place,
then is replaced independently. The [absorption study](../absorbing-multi-anchor-walk/REPORT.md)
removes some anchors as work proceeds, whereas this method keeps the
entire initial barrier set. Neither precedent warrants assuming that
a one-thread gain transfers or that the mechanism is novel in itself.

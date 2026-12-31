---
description: "The latest release's figures for each mibz2 API on one i9, with links to the release history, the competitor comparison, the performance model and the CI evidence."
hide:
  - navigation
  - toc
---

# Benchmarks

<div class="bn-cards">
<a class="bn-card" href="history.md"><strong>Release history</strong><span>Every release's throughput on one i9, by thread count, for each API. Also every merge's own change on CI.</span></a>
<a class="bn-card" href="alternatives.md"><strong>Competitor comparison</strong><span>mibz2 beside the other bzip2 decoders on the i9, in GB/s by worker count. Only lbzip2 so far; the rest are next.</span></a>
<a class="bn-card" href="performance-model.md"><strong>Performance model</strong><span>Where the time goes, stage by stage, and how close our cost predictions come to what the machine measures.</span></a>
</div>

## Latest i9 results

The newest release measured, for each API, on one Intel Core i9-10900K (10 cores, 20 threads):
the machine every release is measured on. Choose a figure to see it beside every earlier release.

--8<-- "docs/generated/latest-i9.md"

The three clocks cover different work, so compare each figure with its own API's history and
not with the other two.

There is also a study of the [throughput–memory frontier](frontier.md): whether mibz2 can decode
faster with less memory when blocks share the cache.

## Two sets of measurements

- **Each release, on the i9.** Physical hardware, up to 20 threads, against the release before
  it. These are the figures above and the [release history](history.md)'s *Release scaling* view.
- **Each merge, on GitHub's runners.** The Benchmark workflow (`.github/workflows/bench.yml`),
  with the A/B harness `examples/ab.rs` and `bench/report.py`, on up to 4 threads of whichever
  CPU the run draws. These give the release history's *CI, merge by merge* view and
  the [comparison of all ten decoders](ci.md#competitors-on-ci). [CI evidence](ci.md) says how they are made.

These are decoder-level results: one process decoding one file, nothing else.
End-to-end results, the decoder inside a pipeline, are in
[wikidata-pq's benchmark history](https://lmmx.github.io/wikidata-pq/guide/bench-history/).

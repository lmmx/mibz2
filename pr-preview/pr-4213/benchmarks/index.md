# Benchmarks

[**Release history**Every release's throughput on one i9, by thread count, for each API. Also every merge's own change on CI.](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/index.md>) [**Competitor comparison**mibz2 beside pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs and others, in the same rounds on one runner.](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/alternatives/index.md>) [**Performance model**Where the time goes, stage by stage, and how close our cost predictions come to what the machine measures.](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/performance-model/index.md>)

## Latest i9 results

The newest release measured, for each API, on one Intel Core i9-10900K (10 cores, 20 threads): the machine every release is measured on. Choose a figure to see it beside every earlier release.

[In-memory reader7.94 GB/s0.5.41 · Wikidata ×4 · 10 threads · 2026-12-30\+30.6% throughput (95%: +28.6% to +32.6%) against `BzReader::parallel`Clock: building the reader and delivering every byte, lent.See every release](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/?view=in_memory>) [Whole-output `decode_parallel`7.76 GB/s0.5.41 · Wikidata ×4 · 10 threads · 2026-12-30\+8.0% throughput (95%: +5.3% to +10.7%) against 0.5.40Clock: the call alone, returning one buffer.See every release](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/?view=decode_parallel>) [Streaming reader5.33 GB/s0.5.41 · Wikidata ×1 · 10 threads · 2026-12-30lbzip2 2.5, in the same rounds: 0.41 GB/sClock: opening the file to reading the last byte.See every release](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/?view=streaming>)

The three clocks cover different work, so compare each figure with its own API's history and not with the other two.

There is also a study of the [throughput–memory frontier](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/frontier/index.md>): whether mibz2 can decode faster with less memory when blocks share the cache.

## Two sets of measurements

- **Each release, on the i9.** Physical hardware, up to 20 threads, against the release before it. These are the figures above and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/index.md>)'s *Release scaling* view.
- **Each merge, on GitHub's runners.** The Benchmark workflow (`.github/workflows/bench.yml`), with the A/B harness `examples/ab.rs` and `bench/report.py`, on up to 4 threads of whichever CPU the run draws. These give the release history's *CI, merge by merge* view and the [competitor comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/alternatives/index.md>). [CI evidence](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/ci/index.md>) says how they are made.

These are decoder-level results: one process decoding one file, nothing else. End-to-end results, the decoder inside a pipeline, are in [wikidata-pq's benchmark history](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

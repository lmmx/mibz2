---
description: "mibz2's decoding speed, CPU time and peak memory, merge by merge: each merged pull request's own paired benchmark, chained, and master's absolute figures on one runner at a time."
hide:
  - navigation
  - toc
---

# Release history

<div id="bench-hero" data-ws="../../assets/release-scaling.json" data-notes="../../assets/release-notes.json">
Loading the chart…
</div>

The chart at the top offers two views: **Release scaling** (every release on one i9, up to 20
threads), which opens first, and **CI, merge by merge** (GitHub runners, up to 4 threads). Under **Release scaling**,
choose the API (**Streaming reader**, **Whole-output `decode_parallel`**, or **In-memory reader**),
then the compatible corpus, placement or timing boundary, delivery method, and release. Every
multi-release API defaults to **All releases**, overlaying compatible release curves on shared axes
with a single-release selector for individual comparisons.

**Whole-output `decode_parallel`** combines the single-copy (`Wikidata ×1`, `text`, `random`) and
four-copy (`Wikidata ×4`, 838,800,784 bytes) archives under one submenu while keeping their timing
boundaries strictly separate: **Process wall** covers input reading, `decode_parallel`, and output
verification hashing; **API call (`api_s`)** times the `decode_parallel` call alone, including
allocation and return of the contiguous vector. **Wikidata ×4** (`api_s`, from 0.5.30) under
**Unrestricted** placement has only 10T and 20T requested thread counts measured, both running at
most 10 production workers on this 10-core CPU; the separately measured **Pinned sweep** (4T, 10T,
20T) stays separate. **In-memory reader** defaults to **All releases** (`0.5.27`–`0.5.41`) with
**In-memory, lent** selected and easy switching across all four reader/delivery variants; individual
releases preserve the four-way comparison. The frozen 0.5.27 research screen is kept separately
labelled and never blended into release curves; **Text** has only that historical research screen.

How mibz2's decoding speed, CPU time and peak memory have changed, merge by merge. The
figures are measured on GitHub's runners ([methodology](ci.md)).

- **The chart chains each merge's own benchmark.** A pull request's benchmark runs its
  head against its base on one runner, both builds, for 10 rounds with their order
  alternating. Each merge keeps that paired change ([`bench/links.py`](https://github.com/lmmx/mibz2/blob/master/bench/links.py)),
  and the chart multiplies the changes, from the first merge whose arms ran in balanced
  order (bench 3.0.0). The band is the product's 95% interval: the links' intervals added
  in quadrature, on the log scale.
- **A merge that left the decoder alone** (the harness, docs, CI) is an A/A pair. It is
  drawn hollow and adds nothing.
- **A decoder change with no paired run** breaks the chain into a new segment. No gap is
  bridged.
- **What the chain assumes:** that a relative change measured on one runner holds on
  another (the merges ran on several CPU models, each named), and that the links' errors
  are independent.
- **Before bench 3.0.0** the head ran first in every round, which favoured it by about
  1.8% at 1 thread in an A/A run. Those merges' changes are listed in the table below the
  charts, not chained.
- **Releases past 4 threads.** On wikidata's throughput, the chart also offers 8 to 20
  threads, from the release-scaling runs below, on one i9-10900K. Those figures exist only
  at releases, so each is a diamond at the last merge its release tag contains, joined to
  the next by a dotted line that is not measured. They are modelled from
  release-against-release runs (the **All releases** inference below). They share the
  chain's axis and its meaning, a change since the start with up faster, but start from
  the oldest release and run on another machine. At 1, 2 and 4 threads they
  overlay CI's chain; above 4, CI has no figure and they stand alone. **All** overlays every
  thread count in one chart, a colour each along the releases' ramp, low to high.
- **Relative or Absolute.** The chart shows change since the start by default. **Absolute**
  shows each figure in its own units instead: throughput in MB/s of output, CPU time in CPU
  seconds (user + sys) for the corpus's decode, peak RSS in MB. CI's chain has no absolute
  scale of its own, because its merges ran on several runner CPUs and it multiplies ratios
  (of wall, CPU time and peak RSS alike). It borrows one runner model's scale: the model
  with the most master records at that corpus and thread count, through its newest record
  at a chained merge, which the chart rings and names. Every other merge is that record
  carried by the chain's ratios. The band is the links' interval between the merge and the
  anchor, with the record's own. Throughput and CPU time scale with the runner's speed, so
  their levels are that runner's. Peak RSS hardly depends on the runner: at a given corpus
  and thread count the runner models' newest records mostly agree within a few percent
  (`text` aside, whose content changes), and the note under the chart gives their range
  for each view. The i9-10900K's releases are in MB/s on the i9,
  another machine on another scale, so beside CI's chain they get a panel of their own. In
  **All** every thread count sits at its own level on the i9. The release-scaling runs
  record throughput only, so CPU time and peak RSS have no releases and no **All**.
- **What changed in a release.** Under the chart, a panel gives the notes of the release in
  focus: the newest, until a release's diamond, a release or a release-scaling run is pointed
  at, tapped or chosen. It quotes the release's CHANGELOG section (the first sentence of each
  summary, and its changes with their pull requests) and links the blog posts that explain it.
  Every release's notes are [at the foot of the page](#what-changed-release-by-release).
- **Whole-output decode_parallel.** Under **Release scaling → Whole-output `decode_parallel`**,
  this view times `decode_parallel` (which returns a whole decompressed file in one buffer,
  Python's `mibz2.decompress`) separately from the streaming reader. It groups `Wikidata ×4`
  (`api_s` from 0.5.30, Unrestricted 10T/20T only and the separate Pinned sweep), `Wikidata ×1`
  (Process wall from 0.5.25 and `api_s` from 0.5.27), and the 0.5.26 in-binary A/B on `text` and
  `random`, never blending timing boundaries. It defaults to **All releases** overlays, in
  absolute MB/s or relative to the baseline ([below](#whole-output-decode_parallel)).
- **The in-memory reader.** Under **Release scaling → In-memory reader**, this view defaults to
  an **All releases** overlay (`0.5.27`–`0.5.41`) of **In-memory, lent**, with controls for all
  four reader/delivery variants (`parallel_in_memory` and `BzReader::parallel`, lent through
  `fill_buf` or read through `Read`). Individual-release mode keeps the four-way comparison. The
  0.5.27 research screen is kept separately labelled; `text` has only that research screen
  ([below](#the-in-memory-reader)).
- **`text`** is generated from mibz2's own sources, so its content changes from merge to
  merge, and its chain multiplies ratios measured on different files.

These are decoder-level results. End-to-end results, the decoder in wikidata-pq's
pipeline, are in [wikidata-pq's tracker](https://lmmx.github.io/wikidata-pq/guide/bench-history/).

## Milestone: 6.30 GB/s through a public API (0.5.27)

In 0.5.27, mibz2 first crossed the 6 GB/s target through a public, production API, decoding
Wikidata ×4 at **6.30 GB/s** in its frozen research screen (later releases surpassed this figure
under the release-run contract above):

- **The API.** [`BzReader::parallel_in_memory(data, 10)`](https://github.com/lmmx/mibz2/pull/3364),
  introduced in 0.5.27, reads a `.bz2` held whole in memory on 10 threads. Its blocks are lent
  through `BufRead::fill_buf`, and the consumer reads every byte where the decoder holds it. Read
  through `Read::read` into a 256 KiB buffer instead, copying every byte out, it reached
  6.23 GB/s.
- **The corpus.** Wikidata ×4: four copies of the [Wikidata corpus](ci.md#the-workload), 1,724 bzip2
  blocks decoding to 838,800,784 bytes (4 × 209,700,196). The output was verified against its
  SHA-256 in every run.
- **The contract.** The input was in memory before the clock started. The clock covered
  constructing the reader (finding every block, and starting and planning its threads),
  decoding, delivering and folding every output byte, and dropping the reader and joining its
  threads. Hashing the output was checked in untimed passes and never inside the clock.
- **The machine and the run.** An Intel i9-10900K (10 cores, 20 logical CPUs), unpinned, with
  10 threads asked. There were 12 interleaved rounds with a fresh process per run; the median
  wall time was 133.2 ms.
- **Against the shipped reader.** `BzReader::parallel` in the same build, under the same
  contract, reached 5.45 GB/s lent (153.8 ms) and 5.43 GB/s through `Read`. The new reader
  took 0.865 [0.862, 0.868] of its wall time lent and 0.871 [0.866, 0.877] through `Read`.
  At 20 threads it reached 6.27 GB/s; on one copy of Wikidata (×1) it reached 5.68 GB/s at
  10 threads.
- **Where it ran.** Where `BzReader::parallel` would build its measured eight-worker cell
  (ten or more threads asked, unpinned), the new reader ran the whole-block pool. Nine
  workers found and decoded whole blocks anywhere in the input while the reading thread followed
  their chain. Everywhere else it fell back to `BzReader::parallel`, with identical bytes and
  errors.

The historical run is `bench-pool-lent-bzreader` at `c1e36815`: bundle
`pool-lent-bzreader/run-20261214T210141Z.tar.gz` on the `evidence` branch, SHA-256
`50b85395…3ec86`. Its registration and decision rule were frozen before the data
(`research/composition-probes/pool-lent-bzreader/`). Because this screen used a different
timing contract (hashing outside the clock), it is kept separate from the release-run curves
above and is not directly comparable to them.

## Absolute figures, one runner at a time

Master's own records: each commit measured once, on whichever runner its push drew, the
mean of its 10 rounds with its 95% interval as a whisker.

- **One runner at a time.** Runners differ by up to 2× in speed, so a chart shows one
  runner CPU model, by default the one with the most records. Its consecutive points are
  that runner's consecutive records; the commits between them ran elsewhere, and their
  points are under their own runner.
- **A line never joins** another bench meaning (a version that redefined these figures;
  [the benchmark's changelog](https://github.com/lmmx/mibz2/blob/master/bench/CHANGELOG.md))
  or another content of a corpus.
- **All runners together** are an option, for the figures themselves. They are not a
  trajectory.

<div id="bench-history" data-src="../../assets/bench-history.json" markdown>
Loading the benchmark history…
</div>

## Release scaling, past 4 threads

CI's runners have 4 vCPUs on 2 physical cores, so CI's figures stop at 4 threads. A
release-scaling run (`just bench-release-scaling`) fills in the rest. It runs two releases
and lbzip2 on one machine of a developer's, with the same harness and paired rounds, from 1
thread to every CPU the machine has. When one is recorded, the chart at the top offers it under
**Release scaling → Streaming reader**.

**These runs time the streaming reader**, `BzReader::parallel` (the `mibz2` arm), which
decodes into a stream the caller reads. Whole-output `decode_parallel`, which Python's
`mibz2.decompress` calls to return one buffer, is a different path. A change to it does not
show in these curves, so it is recorded on its own, under
[Whole-output decode_parallel](#whole-output-decode_parallel).

**0.5.26 scaling is recorded against 0.5.25** (14 December 2026, i9-10900K, 10 paired
rounds, byte-identical output at every thread count). On the streaming reader, 0.5.26's one
change is the worker plan pinned on exactly four cores: three lazy workers in place of three
eager ones. At 4 threads Wikidata decodes 2.42 GB/s of output against 1.62 GB/s for 0.5.25,
a third less wall time and half the peak memory (33 MB against 66 MB). At every other
thread count the two releases are within noise; 0.5.26 peaks at 4.69 GB/s at 10 threads.
The release gate, a separate harness, measured the same step at 4 threads, and a 3% text
slowdown there, which the owner admitted for 0.5.26
([readback](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-14-release-0-5-26-scaling-readback.md)).
0.5.26's other change, whole-output first-touch, is in `decode_parallel` and so not in these
curves; see [Whole-output decode_parallel](#whole-output-decode_parallel).

**0.5.25 scaling is recorded against 0.5.24** (14 December 2026, i9-10900K, 10 paired
rounds, byte-identical output at every thread count). 0.5.25 is the first release with
OutScratchFlat on by default. On Wikidata it decodes 4.67 GB/s of output at 10 threads,
against 4.28 GB/s for 0.5.24. Its wall time is lower by 12.0% at 8 threads, 8.2% at 10 and
4.6% at 12, with 11–14% less CPU time from 8 threads up. From 1 to 4 threads, and at 16
and 20, the two releases are within noise. The pre-release gate, a separate harness, found
the same direction at 8, 10 and 12 threads
([readback](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-14-release-0-5-25-scaling-readback.md)).

These post-release runs describe what shipped; they do not replace the physical
pre-release regression gate or any required target-machine validation of a change. Each run
is kept as it was recorded, with its machine, its date and its raw records, in
[`bench/release-scaling/`](https://github.com/lmmx/mibz2/tree/master/bench/release-scaling).
Runs on different machines are never compared or combined.

**All releases**, the view's default choice, puts every release against every other on shared axes
without re-running the old ones (in absolute modelled MB/s or relative to the oldest release). It is
inferred from one machine's pairwise runs; no single run had every release in it. lbzip2, the same
build in every run, is a fixed anchor:

- **Pooling.** At each thread count, each release's figure is its wall time relative to
  lbzip2's. That is the mean over a run's rounds of the paired log ratio. A release measured
  in two runs, once as the new release and once as the old, gets the inverse-variance
  weighted mean of the two.
- **Any pair** is the ratio of the two figures. Its interval adds their variances, which
  is cautious for two releases from the same run, since their rounds share lbzip2's.
- **The curves** apply each release's figure to lbzip2's measured throughput in the newest
  run, so all of them are on one scale. Only lbzip2's curve is measured as drawn.
- **The cross-check** is the chain, the product of each run's direct comparison of its two
  releases. It needs no anchor, but its errors add up along the chain.
- **The knee** is each release's thread count of highest modelled throughput, with that
  peak against the release's own 8- and 10-thread figures. Its table, under the curves,
  shows where the knee sits release by release, and how the roof above it moves.
- **The drift diagnostic** compares a release with itself: its ratio to lbzip2 in its two
  runs, made days apart. A difference beyond noise means the machine, or lbzip2's figure on
  it, moved between the runs.

Each table gives an arm's median wall time. It also gives the geometric mean of the rounds'
paired wall ratios against the reference arm, with its 95% interval: a minus sign is
faster. Up to the machine's physical core count, each thread runs on a core of its own
(`--spread`); above it, threads share cores.

--8<-- "docs/generated/release-scaling.md"

## Whole-output decode_parallel

`decode_parallel` decodes a whole `.bz2` held in memory into one output buffer. It is what
Python's `mibz2.decompress` runs. Release scaling, above, does not time it, so changes to it
are recorded here, from the same machine's release validation, and never mixed into the
streaming reader's curves. Under **Release scaling → Whole-output `decode_parallel`**, the
submenu brings together `Wikidata ×4` (`api_s` from 0.5.30, Unrestricted 10T/20T only — both
capped at 10 production workers on this 10-core CPU — plus the separately measured Pinned sweep),
`Wikidata ×1` (Process wall from 0.5.25 and `api_s` from 0.5.27), and the 0.5.26 in-binary A/B on
`text` and `random`. Each multi-release combination defaults to **All releases** on shared axes;
single-release mode keeps both releases' MB/s and the paired 95% interval. Timing boundaries are
never blended.

From 0.5.27, each release's record comes from `just bench-release-decode-parallel`. That recipe
runs the new release's and the last release's own `decode_parallel` from their own harness
builds, beside the release-scaling run and with the same thread counts and rounds (release
runbook §5). Process wall covers `decode_parallel` returning its buffer plus input reading and
output verification hashing; `api_s` (available from 0.5.28 onward, covering 0.5.27–0.5.41) times
the `decode_parallel` call alone.

**0.5.26's whole-output first-touch** writes ahead of the decoder into the output buffer, so
the page faults of a fresh buffer are taken off the reader's path. On Wikidata at 8 to 20
threads, `decode_parallel` returns its 210 MB about 22% sooner than 0.5.25's assembly:
2.4 GB/s against 1.9 GB/s. On the much smaller text and random outputs (8 MB and 2 MB) it
is up to about 3% slower at some thread counts, about half a millisecond per call. That
loss failed the release gate and was admitted by the owner for the Wikidata gain
([decision](https://github.com/lmmx/mibz2/blob/master/docs/journal/decisions.md)).

This is an in-binary comparison, not two release builds. Both arms ran in one build of
0.5.26's source: the reference arm is 0.5.25's `decode_parallel` body, verbatim, and the
other is 0.5.26's. The decoder under both is 0.5.26's, so only the output assembly differs.
The records, with their raw samples and evidence checksum, are in
[`bench/release-decode-parallel/`](https://github.com/lmmx/mibz2/tree/master/bench/release-decode-parallel).

--8<-- "docs/generated/release-decode-parallel.md"

## The in-memory reader

[`BzReader::parallel_in_memory`](https://github.com/lmmx/mibz2/pull/3364), new in 0.5.27,
reads a `.bz2` held whole in memory. Under **Release scaling → In-memory reader**, the view
defaults to **All releases** (`0.5.27`–`0.5.41`) on shared axes with **In-memory, lent**
selected, and lets you switch among all four reader/delivery variants:

- **All releases overlay.** Select **In-memory, lent** (default), **In-memory, Read**,
  **`BzReader::parallel`, lent**, or **`BzReader::parallel`, Read** in absolute MB/s or relative
  to 0.5.27. Point details include each build's within-build paired 95% interval against
  `BzReader::parallel` for the in-memory arms.
- **Individual-release comparison.** Choosing a release (or the research screen) shows all four
  arms together — `Read` (dashed) and `fill_buf` lent (solid) — with paired lent and `Read` 95%
  intervals below.
- **Corpora and research screen.** **Wikidata ×1** (210 MB) and **Wikidata ×4** (838.8 MB) have
  full release runs from 0.5.27–0.5.41. The frozen 0.5.27 research screen (`bench-pool-lent-bzreader`,
  pin `c1e36815`, unpinned, hashing outside clock) is kept separately labelled and never blended
  into release curves; **Text** has only that historical research screen (10 and 20 threads).
- **What a time covers.** Building the reader over input already in memory, decoding, and
  delivering every byte: in a release run, ab's `last_byte_s − read_s`, every byte hashed as it
  is delivered; in the frozen research screen, to the last byte after the reader is dropped,
  with hashing outside the clock.
- **Where the gain is.** Where the in-memory reader runs the whole-block pool depends on the
  release. Up to 0.5.33 that is ten or more unpinned threads. 0.5.34 adds 8 or more unpinned
  threads, and one CPU a core from 6 cores. 0.5.36 adds one CPU a core from 1 to 5 threads, and
  2 or 3 unpinned threads. Elsewhere it is `BzReader::parallel`, and its curves meet the reference's.

The first record is the frozen research screen that qualified the reader, at the pin 0.5.27
shipped; each release from 0.5.27 on adds a release run (`just bench-release-in-memory`,
RELEASING §5). These figures are never combined with the streaming reader's or
`decode_parallel`'s. The records are in
[`bench/release-in-memory/`](https://github.com/lmmx/mibz2/tree/master/bench/release-in-memory).

--8<-- "docs/generated/release-in-memory.md"

To make a release-scaling run, from a checkout of mibz2 with lbzip2 installed:

```sh
just bench-release-scaling                                    # the current release against the last, every CPU
just bench-release-scaling v0.2.4 v0.2.1 10 "1,4,10,20" big.bz2   # releases, rounds, threads, more files
```

With no releases named, it compares the newest release tag with the one before it. It builds
both releases in `target/release-scaling/`, runs the rounds, and records the run in
`bench/release-scaling/<date>-<machine>-<release>/`. After each release, the release runbook
(`docs/RELEASING.md`) asks for one such run, made with `just submit bench-release-scaling`,
and commits its record.

## What changed, release by release

Each release's notes, newest first, from [`CHANGELOG.md`](https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md)
([`docs/scripts/release_notes.py`](https://github.com/lmmx/mibz2/blob/master/docs/scripts/release_notes.py)):
its opening sentence, the first sentence of each summary written for it, its changes with
their pull requests, and the blog posts that explain it. A post names the releases it
explains in its front matter (`releases: ["0.5.8"]`), and its header links back here. The
figures behind each summary are in the CHANGELOG.

--8<-- "docs/generated/release-notes.md"

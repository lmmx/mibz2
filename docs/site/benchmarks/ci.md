---
description: "How mibz2's CI benchmark measures the decoder on GitHub's runners: what runs when, the corpora, the rounds, the paired ratios and the modelled full-dump figure."
hide:
  - navigation
  - toc
---

# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4
threads of whichever CPU the run draws. This page says what those runs are and how to read them.
For figures from physical hardware, see the [latest release](index.md) and the
[release history](history.md), which come from one i9.

- [Merge by merge](history.md?view=ci): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](history.md#absolute-figures-one-runner-at-a-time):
  master's own records.
- [Competitors on master's latest commit](#competitors-on-ci): every decoder in the same rounds.

## Competitors on CI { #competitors-on-ci }

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at
1, 2 and 4 threads. They can't be read against the
[i9 comparison](alternatives.md#i9-competitors).

<div id="alternatives-hero" data-src="../../assets/alternatives.json" markdown>
Loading the chart…
</div>

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the
same rounds on one runner ([methodology](#how-it-is-measured)). A ratio above 1× is the alternative
taking longer (or more memory) than mibz2: there, mibz2 is faster. These are
decoder-level results; end-to-end pipeline results are in
[wikidata-pq's tracker](https://lmmx.github.io/wikidata-pq/guide/bench-history/).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed_bzip2 and bz2ng,
the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is
small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](alternatives.md#what-each-decoder-is).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and
bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are
their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with
dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the
kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly
timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse
BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in
that table only, never in the chart. Its build and walk happen inside one call, so it
shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a
different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column
byte (lbzip2's packing). The table says which phase a whole-decoder difference comes
from ([the study](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm
stands for them); and bz2k, mibz2's own prototype, which it replaced.

--8<-- "docs/generated/alternatives.md"

## What runs when

| event | arms | result |
|---|---|---|
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](#competitors-on-ci) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base
only. The alternatives that are Rust crates with dependencies of their own (fbz, the
`lbzip2` crate, libbz2-rs) are built into a second build of the harness,
`bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not
land, are not recorded or shown here; experiments are written up in the
[journals](../background/journals.md).

## The workload

- **The crate's corpora** (`ab gen`, `tests/common/mod.rs`), at scale 4, each compressed
  by libbzip2 1.0.8 at level 9: `text` (the crate's own sources and README, repeated:
  12 MB), `random` (8 MB), `onebyte` (one byte repeated, 20 MB), `pattern` (a 7-byte
  pattern, 19.6 MB), `runs` (runs of random lengths, 10 MB) and `records` (binary records,
  9.6 MB). The `text` corpus is made from the commit's own sources, so its bytes change a
  little from commit to commit.
- **The Wikidata dump's own blocks:** 12 byte-range windows of 1 MiB of
  `wikidata-20261019-all.json.bz2`, at (2i + 1)/24 of the file. `examples/windows.rs`
  keeps each window's whole blocks, their bits untouched, as a stream of its own, checked
  against libbzip2 and lbzip2: 431 blocks, 11.85 MB of bz2 → 209.7 MB of JSON (17.69×).
  `bench/wikidata.json` pins each window's offset, length and SHA-256, and the corpus's.
  Wikimedia serves a dated dump for about six weeks, so the windows are kept on the
  repository's `bench-data` branch.

## How it is measured

- **A run** is one process decoding one file from disk, end to end, its output hashed
  (the same hash for every arm, or the run fails: the same-bytes check). It records the
  wall time, the CPU time (user + sys), the peak RSS, and each thread's CPU.
- **A round** decodes every corpus once with each arm at each thread count: 1 thread
  (pinned to one CPU) and the runner's cores. The arms' order is rotated and reversed
  round to round. There are 10 rounds.
- **Block-parallel or single-threaded:** each arm is classed in its records
  (`parallel`). A single-threaded decoder (libbzip2, libbz2-rs) runs at 1 thread only,
  once a round; at the runner's cores its figures are those 1-thread runs, paired with
  mibz2's at that count, and shown as 1-thread runs, never as a decode on more threads.
- **On a pull request**, the base's own harness binary is an arm (`mibz2@base/ab`), so
  both builds run in the same process shape on the same runner.
- **Open-route diagnostic:** after the default grid and stage table, each run executes a
  1-thread diagnostic on `wikidata` and `text` with `mibz2-workers-lazy`, which forces the
  open kernel route on a single worker for 10 rounds (`--spread`, `--settle 0.25`). On a
  pull request it runs paired against the base build (`mibz2-workers-lazy@base/ab`, when the
  base harness defines that arm); on master pushes and manual dispatches without a base it
  runs the head build alone. Its table is shown in the pull request comment and workflow
  summary (and saved as `open-route.jsonl` in the run artifact) strictly as a diagnostic
  outside the performance policy's acceptance rules, and is not recorded into the master
  history.
- **Paired ratios:** each round's ratio of one arm's time to the reference arm's (the
  base; or mibz2, against the alternatives), their geometric mean, and its 95% t-interval
  over the rounds. A change is called faster or slower only where the interval excludes
  no change.
- **The bench version** (`bench/report.py`, semver) is stamped on every result. A change
  to what is measured or how is a new major version, and the history never joins a
  series across major versions, runner CPU models or sets of corpora.

## The full-dump figure is modelled

Each result also gives a whole dump's decode (103.5 GB of bz2), **modelled, not
measured**, from the Wikidata blocks' runs, round by round:

- the scanner's time (the one serial thread: each block's header and Huffman symbols)
  per byte of bz2, scaled by the dump's bz2 bytes;
- the workers' time per byte of output, scaled by the dump's output, taken as its bz2
  bytes times the sample's ratio (17.69×; another sample of the same dump, 24 windows of
  25 MB, measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×);
- at N threads, the larger of the scanner's time and the workers' over N, times the
  sample's own wall over that bound; the same gap read as a fixed cost is given beside it.

It assumes time linear in bytes, the sample's mix standing for the dump's, and the
runner's CPU; its interval carries the rounds' spread and the sample ratio's.

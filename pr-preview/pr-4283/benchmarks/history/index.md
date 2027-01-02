# Release history

Loading the chart…

The chart at the top offers two views: **Release scaling** (every release on one i9, up to 20 threads), which opens first, and **CI, merge by merge** (GitHub runners, up to 4 threads). Under **Release scaling**, choose the API (**Streaming reader**, **Whole-output `decode_parallel`**, or **In-memory reader**), then the compatible corpus, placement or timing boundary, delivery method, and release. Every multi-release API defaults to **All releases**, overlaying compatible release curves on shared axes with a single-release selector for individual comparisons.

**Whole-output `decode_parallel`** combines the single-copy (`Wikidata ×1`, `text`, `random`) and four-copy (`Wikidata ×4`, 838,800,784 bytes) archives under one submenu while keeping their timing boundaries strictly separate: **Process wall** covers input reading, `decode_parallel`, and output verification hashing; **API call (`api_s`)** times the `decode_parallel` call alone, including allocation and return of the contiguous vector. **Wikidata ×4** (`api_s`, from 0.5.30) under **Unrestricted** placement has only 10T and 20T requested thread counts measured, both running at most 10 production workers on this 10-core CPU; the separately measured **Pinned sweep** (4T, 10T, 20T) stays separate. **In-memory reader** defaults to **All releases** (`0.5.27`–`0.5.43`) with **In-memory, lent** selected and easy switching across all four reader/delivery variants; individual releases preserve the four-way comparison. The frozen 0.5.27 research screen is kept separately labelled and never blended into release curves; **Text** has only that historical research screen.

How mibz2's decoding speed, CPU time and peak memory have changed, merge by merge. The figures are measured on GitHub's runners ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/index.md>)).

- **The chart chains each merge's own benchmark.** A pull request's benchmark runs its head against its base on one runner, both builds, for 10 rounds with their order alternating. Each merge keeps that paired change ([`bench/links.py`](<https://github.com/lmmx/mibz2/blob/master/bench/links.py>)), and the chart multiplies the changes, from the first merge whose arms ran in balanced order (bench 3.0.0). The band is the product's 95% interval: the links' intervals added in quadrature, on the log scale.
- **A merge that left the decoder alone** (the harness, docs, CI) is an A/A pair. It is drawn hollow and adds nothing.
- **A decoder change with no paired run** breaks the chain into a new segment. No gap is bridged.
- **What the chain assumes:** that a relative change measured on one runner holds on another (the merges ran on several CPU models, each named), and that the links' errors are independent.
- **Before bench 3.0.0** the head ran first in every round, which favoured it by about 1.8% at 1 thread in an A/A run. Those merges' changes are listed in the table below the charts, not chained.
- **Releases past 4 threads.** On wikidata's throughput, the chart also offers 8 to 20 threads, from the release-scaling runs below, on one i9-10900K. Those figures exist only at releases, so each is a diamond at the last merge its release tag contains, joined to the next by a dotted line that is not measured. They are modelled from release-against-release runs (the **All releases** inference below). They share the chain's axis and its meaning, a change since the start with up faster, but start from the oldest release and run on another machine. At 1, 2 and 4 threads they overlay CI's chain; above 4, CI has no figure and they stand alone. **All** overlays every thread count in one chart, a colour each along the releases' ramp, low to high.
- **Relative or Absolute.** The chart shows change since the start by default. **Absolute** shows each figure in its own units instead: throughput in MB/s of output, CPU time in CPU seconds (user + sys) for the corpus's decode, peak RSS in MB. CI's chain has no absolute scale of its own, because its merges ran on several runner CPUs and it multiplies ratios (of wall, CPU time and peak RSS alike). It borrows one runner model's scale: the model with the most master records at that corpus and thread count, through its newest record at a chained merge, which the chart rings and names. Every other merge is that record carried by the chain's ratios. The band is the links' interval between the merge and the anchor, with the record's own. Throughput and CPU time scale with the runner's speed, so their levels are that runner's. Peak RSS hardly depends on the runner: at a given corpus and thread count the runner models' newest records mostly agree within a few percent (`text` aside, whose content changes), and the note under the chart gives their range for each view. The i9-10900K's releases are in MB/s on the i9, another machine on another scale, so beside CI's chain they get a panel of their own. In **All** every thread count sits at its own level on the i9. The release-scaling runs record throughput only, so CPU time and peak RSS have no releases and no **All**.
- **What changed in a release.** Under the chart, a panel gives the notes of the release in focus: the newest, until a release's diamond, a release or a release-scaling run is pointed at, tapped or chosen. It quotes the release's CHANGELOG section (the first sentence of each summary, and its changes with their pull requests) and links the blog posts that explain it. Every release's notes are [at the foot of the page](<#what-changed-release-by-release>).
- **Whole-output decode\_parallel.** Under **Release scaling → Whole-output `decode_parallel`**, this view times `decode_parallel` (which returns a whole decompressed file in one buffer, Python's `mibz2.decompress`) separately from the streaming reader. It groups `Wikidata ×4` (`api_s` from 0.5.30, Unrestricted 10T/20T only and the separate Pinned sweep), `Wikidata ×1` (Process wall from 0.5.25 and `api_s` from 0.5.27), and the 0.5.26 in-binary A/B on `text` and `random`, never blending timing boundaries. It defaults to **All releases** overlays, in absolute MB/s or relative to the baseline ([below](<#whole-output-decode_parallel>)).
- **The in-memory reader.** Under **Release scaling → In-memory reader**, this view defaults to an **All releases** overlay (`0.5.27`–`0.5.43`) of **In-memory, lent**, with controls for all four reader/delivery variants (`parallel_in_memory` and `BzReader::parallel`, lent through `fill_buf` or read through `Read`). Individual-release mode keeps the four-way comparison. The 0.5.27 research screen is kept separately labelled; `text` has only that research screen ([below](<#the-in-memory-reader>)).
- **`text`** is generated from mibz2's own sources, so its content changes from merge to merge, and its chain multiplies ratios measured on different files.

These are decoder-level results. End-to-end results, the decoder in wikidata-pq's pipeline, are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

## Milestone: 6.30 GB/s through a public API (0.5.27)

In 0.5.27, mibz2 first crossed the 6 GB/s target through a public, production API, decoding Wikidata ×4 at **6.30 GB/s** in its frozen research screen (later releases surpassed this figure under the release-run contract above):

- **The API.** [`BzReader::parallel_in_memory(data, 10)`](<https://github.com/lmmx/mibz2/pull/3364>), introduced in 0.5.27, reads a `.bz2` held whole in memory on 10 threads. Its blocks are lent through `BufRead::fill_buf`, and the consumer reads every byte where the decoder holds it. Read through `Read::read` into a 256 KiB buffer instead, copying every byte out, it reached 6.23 GB/s.
- **The corpus.** Wikidata ×4: four copies of the [Wikidata corpus](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/index.md>), 1,724 bzip2 blocks decoding to 838,800,784 bytes (4 × 209,700,196). The output was verified against its SHA-256 in every run.
- **The contract.** The input was in memory before the clock started. The clock covered constructing the reader (finding every block, and starting and planning its threads), decoding, delivering and folding every output byte, and dropping the reader and joining its threads. Hashing the output was checked in untimed passes and never inside the clock.
- **The machine and the run.** An Intel i9-10900K (10 cores, 20 logical CPUs), unpinned, with 10 threads asked. There were 12 interleaved rounds with a fresh process per run; the median wall time was 133.2 ms.
- **Against the shipped reader.** `BzReader::parallel` in the same build, under the same contract, reached 5.45 GB/s lent (153.8 ms) and 5.43 GB/s through `Read`. The new reader took 0.865 \[0.862, 0.868\] of its wall time lent and 0.871 \[0.866, 0.877\] through `Read`. At 20 threads it reached 6.27 GB/s; on one copy of Wikidata (×1) it reached 5.68 GB/s at 10 threads.
- **Where it ran.** Where `BzReader::parallel` would build its measured eight-worker cell (ten or more threads asked, unpinned), the new reader ran the whole-block pool. Nine workers found and decoded whole blocks anywhere in the input while the reading thread followed their chain. Everywhere else it fell back to `BzReader::parallel`, with identical bytes and errors.

The historical run is `bench-pool-lent-bzreader` at `c1e36815`: bundle `pool-lent-bzreader/run-20261214T210141Z.tar.gz` on the `evidence` branch, SHA-256 `50b85395…3ec86`. Its registration and decision rule were frozen before the data (`research/composition-probes/pool-lent-bzreader/`). Because this screen used a different timing contract (hashing outside the clock), it is kept separate from the release-run curves above and is not directly comparable to them.

## Absolute figures, one runner at a time

Master's own records: each commit measured once, on whichever runner its push drew, the mean of its 10 rounds with its 95% interval as a whisker.

- **One runner at a time.** Runners differ by up to 2× in speed, so a chart shows one runner CPU model, by default the one with the most records. Its consecutive points are that runner's consecutive records; the commits between them ran elsewhere, and their points are under their own runner.
- **A line never joins** another bench meaning (a version that redefined these figures; [the benchmark's changelog](<https://github.com/lmmx/mibz2/blob/master/bench/CHANGELOG.md>)) or another content of a corpus.
- **All runners together** are an option, for the figures themselves. They are not a trajectory.

Loading the benchmark history…

## Release scaling, past 4 threads

CI's runners have 4 vCPUs on 2 physical cores, so CI's figures stop at 4 threads. A release-scaling run (`just bench-release-scaling`) fills in the rest. It runs two releases and lbzip2 on one machine of a developer's, with the same harness and paired rounds, from 1 thread to every CPU the machine has. When one is recorded, the chart at the top offers it under **Release scaling → Streaming reader**.

**These runs time the streaming reader**, `BzReader::parallel` (the `mibz2` arm), which decodes into a stream the caller reads. Whole-output `decode_parallel`, which Python's `mibz2.decompress` calls to return one buffer, is a different path. A change to it does not show in these curves, so it is recorded on its own, under [Whole-output decode\_parallel](<#whole-output-decode_parallel>).

**0.5.26 scaling is recorded against 0.5.25** (14 December 2026, i9-10900K, 10 paired rounds, byte-identical output at every thread count). On the streaming reader, 0.5.26's one change is the worker plan pinned on exactly four cores: three lazy workers in place of three eager ones. At 4 threads Wikidata decodes 2.42 GB/s of output against 1.62 GB/s for 0.5.25, a third less wall time and half the peak memory (33 MB against 66 MB). At every other thread count the two releases are within noise; 0.5.26 peaks at 4.69 GB/s at 10 threads. The release gate, a separate harness, measured the same step at 4 threads, and a 3% text slowdown there, which the owner admitted for 0.5.26 ([readback](<https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-14-release-0-5-26-scaling-readback.md>)). 0.5.26's other change, whole-output first-touch, is in `decode_parallel` and so not in these curves; see [Whole-output decode\_parallel](<#whole-output-decode_parallel>).

**0.5.25 scaling is recorded against 0.5.24** (14 December 2026, i9-10900K, 10 paired rounds, byte-identical output at every thread count). 0.5.25 is the first release with OutScratchFlat on by default. On Wikidata it decodes 4.67 GB/s of output at 10 threads, against 4.28 GB/s for 0.5.24. Its wall time is lower by 12.0% at 8 threads, 8.2% at 10 and 4.6% at 12, with 11–14% less CPU time from 8 threads up. From 1 to 4 threads, and at 16 and 20, the two releases are within noise. The pre-release gate, a separate harness, found the same direction at 8, 10 and 12 threads ([readback](<https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-14-release-0-5-25-scaling-readback.md>)).

These post-release runs describe what shipped; they do not replace the physical pre-release regression gate or any required target-machine validation of a change. Each run is kept as it was recorded, with its machine, its date and its raw records, in [`bench/release-scaling/`](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling>). Runs on different machines are never compared or combined.

**All releases**, the view's default choice, puts every release against every other on shared axes without re-running the old ones (in absolute modelled MB/s or relative to the oldest release). It is inferred from one machine's pairwise runs; no single run had every release in it. lbzip2, the same build in every run, is a fixed anchor:

- **Pooling.** At each thread count, each release's figure is its wall time relative to lbzip2's. That is the mean over a run's rounds of the paired log ratio. A release measured in two runs, once as the new release and once as the old, gets the inverse-variance weighted mean of the two.
- **Any pair** is the ratio of the two figures. Its interval adds their variances, which is cautious for two releases from the same run, since their rounds share lbzip2's.
- **The curves** apply each release's figure to lbzip2's measured throughput in the newest run, so all of them are on one scale. Only lbzip2's curve is measured as drawn.
- **The cross-check** is the chain, the product of each run's direct comparison of its two releases. It needs no anchor, but its errors add up along the chain.
- **The knee** is each release's thread count of highest modelled throughput, with that peak against the release's own 8- and 10-thread figures. Its table, under the curves, shows where the knee sits release by release, and how the roof above it moves.
- **The drift diagnostic** compares a release with itself: its ratio to lbzip2 in its two runs, made days apart. A difference beyond noise means the machine, or lbzip2's figure on it, moved between the runs.

Each table gives an arm's median wall time. It also gives the geometric mean of the rounds' paired wall ratios against the reference arm, with its 95% interval: a minus sign is faster. Up to the machine's physical core count, each thread runs on a core of its own (`--spread`); above it, threads share cores.

### 2027-01-02: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.43** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2027-01-02-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.43>)

**`wikidata`**

| threads | 0.5.43 wall (median) | lbzip2 2.5 wall (median) | 0.5.42 wall (median) | lbzip2 2.5 against 0.5.43 | 0.5.42 against 0.5.43 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.210 s | 2.510 s | 0.212 s | \+1094.0% (+1087.4, +1100.6) **slower** | \+0.7% (−0.2, +1.5) |
| 2 | 0.119 s | 1.331 s | 0.118 s | \+1020.7% (+1010.4, +1031.1) **slower** | −0.2% (−2.0, +1.6) |
| 4 | 0.065 s | 0.714 s | 0.065 s | \+971.2% (+930.8, +1013.1) **slower** | −2.2% (−6.4, +2.1) |
| 8 | 0.040 s | 0.513 s | 0.040 s | \+1188.6% (+1170.9, +1206.5) **slower** | \+1.2% (−0.3, +2.8) |
| 10 | 0.039 s | 0.506 s | 0.039 s | \+1186.2% (+1167.4, +1205.3) **slower** | −0.4% (−1.6, +0.7) |
| 12 | 0.045 s | 0.509 s | 0.045 s | \+957.7% (+883.9, +1037.1) **slower** | −2.6% (−8.1, +3.1) |
| 16 | 0.045 s | 0.497 s | 0.045 s | \+976.5% (+914.0, +1043.0) **slower** | \+1.8% (−6.3, +10.6) |
| 20 | 0.045 s | 0.492 s | 0.045 s | \+970.0% (+925.3, +1016.6) **slower** | −2.5% (−6.9, +2.2) |

Every arm's output was the same bytes as the reference's.

### 2026-12-31: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.42** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-31-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.42>)

**`wikidata`**

| threads | 0.5.42 wall (median) | lbzip2 2.5 wall (median) | 0.5.41 wall (median) | lbzip2 2.5 against 0.5.42 | 0.5.41 against 0.5.42 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.212 s | 2.511 s | 0.212 s | \+1086.0% (+1078.5, +1093.6) **slower** | \+0.0% (−0.5, +0.6) |
| 2 | 0.118 s | 1.331 s | 0.119 s | \+1028.2% (+1019.3, +1037.0) **slower** | \+0.7% (−0.5, +1.9) |
| 4 | 0.065 s | 0.714 s | 0.063 s | \+997.7% (+971.3, +1024.8) **slower** | −1.9% (−4.2, +0.4) |
| 8 | 0.040 s | 0.513 s | 0.040 s | \+1181.5% (+1164.4, +1198.8) **slower** | \+0.3% (−1.2, +1.8) |
| 10 | 0.039 s | 0.505 s | 0.039 s | \+1198.5% (+1187.4, +1209.8) **slower** | \+0.4% (−0.6, +1.3) |
| 12 | 0.045 s | 0.508 s | 0.045 s | \+1035.3% (+1025.7, +1045.0) **slower** | \+1.8% (−2.9, +6.7) |
| 16 | 0.045 s | 0.501 s | 0.045 s | \+979.6% (+935.0, +1026.2) **slower** | −1.1% (−7.4, +5.7) |
| 20 | 0.046 s | 0.491 s | 0.046 s | \+961.8% (+927.6, +997.2) **slower** | \+1.0% (−4.8, +7.0) |

Every arm's output was the same bytes as the reference's.

### 2026-12-30: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.41** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.41>)

**`wikidata`**

| threads | 0.5.41 wall (median) | lbzip2 2.5 wall (median) | 0.5.40 wall (median) | lbzip2 2.5 against 0.5.41 | 0.5.40 against 0.5.41 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.211 s | 2.511 s | 0.213 s | \+1094.2% (+1087.4, +1101.0) **slower** | \+1.4% (−0.4, +3.2) |
| 2 | 0.119 s | 1.336 s | 0.119 s | \+1015.1% (+992.5, +1038.3) **slower** | −0.6% (−2.9, +1.7) |
| 4 | 0.066 s | 0.714 s | 0.066 s | \+960.0% (+915.6, +1006.3) **slower** | −2.2% (−6.6, +2.3) |
| 8 | 0.040 s | 0.513 s | 0.040 s | \+1172.5% (+1162.9, +1182.2) **slower** | −0.5% (−2.3, +1.3) |
| 10 | 0.039 s | 0.506 s | 0.039 s | \+1190.3% (+1175.7, +1205.2) **slower** | −0.1% (−1.3, +1.1) |
| 12 | 0.045 s | 0.508 s | 0.045 s | \+1023.1% (+965.1, +1084.2) **slower** | \+0.7% (−5.5, +7.2) |
| 16 | 0.046 s | 0.501 s | 0.045 s | \+986.5% (+930.8, +1045.2) **slower** | \+1.3% (−6.2, +9.3) |
| 20 | 0.045 s | 0.491 s | 0.045 s | \+959.7% (+913.8, +1007.8) **slower** | \+0.3% (−7.3, +8.5) |

Every arm's output was the same bytes as the reference's.

### 2026-12-29: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.40** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-29-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.40>)

**`wikidata`**

| threads | 0.5.40 wall (median) | lbzip2 2.5 wall (median) | 0.5.39 wall (median) | lbzip2 2.5 against 0.5.40 | 0.5.39 against 0.5.40 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.213 s | 2.509 s | 0.213 s | \+1084.1% (+1074.0, +1094.3) **slower** | \+1.8% (−1.3, +5.0) |
| 2 | 0.118 s | 1.338 s | 0.118 s | \+1026.2% (+1016.0, +1036.5) **slower** | \+1.1% (−2.1, +4.3) |
| 4 | 0.064 s | 0.714 s | 0.066 s | \+1000.8% (+977.0, +1025.1) **slower** | \+2.5% (−0.9, +5.9) |
| 8 | 0.040 s | 0.513 s | 0.040 s | \+1185.2% (+1171.7, +1198.8) **slower** | \+0.2% (−1.4, +1.7) |
| 10 | 0.039 s | 0.505 s | 0.039 s | \+1195.7% (+1189.4, +1202.1) **slower** | \+0.8% (−0.1, +1.7) |
| 12 | 0.045 s | 0.509 s | 0.045 s | \+987.8% (+918.4, +1062.0) **slower** | −3.5% (−9.6, +3.0) |
| 16 | 0.046 s | 0.497 s | 0.046 s | \+944.0% (+888.4, +1002.7) **slower** | −0.2% (−8.7, +9.1) |
| 20 | 0.045 s | 0.492 s | 0.046 s | \+966.6% (+936.0, +998.0) **slower** | \+0.7% (−4.5, +6.2) |

Every arm's output was the same bytes as the reference's.

### 2026-12-27: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.39** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-27-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.39>)

**`wikidata`**

| threads | 0.5.39 wall (median) | lbzip2 2.5 wall (median) | 0.5.38 wall (median) | lbzip2 2.5 against 0.5.39 | 0.5.38 against 0.5.39 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.212 s | 2.510 s | 0.225 s | \+1088.6% (+1081.8, +1095.5) **slower** | \+7.0% (+6.4, +7.6) **slower** |
| 2 | 0.120 s | 1.339 s | 0.126 s | \+1016.5% (+1004.4, +1028.7) **slower** | \+5.2% (+4.1, +6.3) **slower** |
| 4 | 0.065 s | 0.713 s | 0.070 s | \+973.9% (+940.7, +1008.1) **slower** | \+5.4% (+2.2, +8.7) **slower** |
| 8 | 0.040 s | 0.513 s | 0.040 s | \+1180.1% (+1173.0, +1187.2) **slower** | \+0.2% (−1.1, +1.6) |
| 10 | 0.039 s | 0.511 s | 0.039 s | \+1202.1% (+1192.6, +1211.7) **slower** | \+0.7% (−0.1, +1.5) |
| 12 | 0.045 s | 0.509 s | 0.045 s | \+1049.7% (+1017.7, +1082.6) **slower** | \+6.9% (−0.3, +14.7) |
| 16 | 0.046 s | 0.501 s | 0.045 s | \+951.0% (+896.9, +1008.1) **slower** | −3.5% (−9.3, +2.7) |
| 20 | 0.046 s | 0.492 s | 0.045 s | \+926.9% (+857.2, +1001.7) **slower** | −2.3% (−7.6, +3.3) |

Every arm's output was the same bytes as the reference's.

### 2026-12-25: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.38** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-25-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.38>)

**`wikidata`**

| threads | 0.5.38 wall (median) | lbzip2 2.5 wall (median) | 0.5.37 wall (median) | lbzip2 2.5 against 0.5.38 | 0.5.37 against 0.5.38 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.226 s | 2.512 s | 0.225 s | \+1013.3% (+1003.8, +1023.0) **slower** | −0.1% (−1.0, +0.9) |
| 2 | 0.125 s | 1.339 s | 0.128 s | \+962.8% (+949.1, +976.6) **slower** | \+1.4% (+0.0, +2.8) **slower** |
| 4 | 0.070 s | 0.714 s | 0.071 s | \+912.4% (+890.0, +935.4) **slower** | \+1.8% (−1.4, +5.1) |
| 8 | 0.041 s | 0.522 s | 0.042 s | \+1175.7% (+1162.6, +1188.8) **slower** | \+3.4% (+1.8, +5.0) **slower** |
| 10 | 0.040 s | 0.515 s | 0.041 s | \+1188.9% (+1176.7, +1201.2) **slower** | \+4.5% (+3.9, +5.0) **slower** |
| 12 | 0.045 s | 0.510 s | 0.047 s | \+958.5% (+884.4, +1038.1) **slower** | −0.9% (−9.3, +8.2) |
| 16 | 0.045 s | 0.501 s | 0.047 s | \+1002.2% (+989.3, +1015.2) **slower** | \+7.6% (+3.4, +12.0) **slower** |
| 20 | 0.045 s | 0.493 s | 0.048 s | \+980.8% (+958.7, +1003.3) **slower** | \+9.4% (+4.9, +14.1) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-12-25: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.37** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-25-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.37>)

**`wikidata`**

| threads | 0.5.37 wall (median) | lbzip2 2.5 wall (median) | 0.5.36 wall (median) | lbzip2 2.5 against 0.5.37 | 0.5.36 against 0.5.37 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.225 s | 2.508 s | 0.228 s | \+1010.4% (+1004.2, +1016.6) **slower** | \+0.4% (−0.6, +1.4) |
| 2 | 0.127 s | 1.339 s | 0.205 s | \+956.1% (+946.0, +966.2) **slower** | \+64.9% (+60.2, +69.6) **slower** |
| 4 | 0.072 s | 0.713 s | 0.071 s | \+888.7% (+875.8, +901.7) **slower** | \+0.0% (−2.8, +2.9) |
| 8 | 0.042 s | 0.512 s | 0.042 s | \+1115.6% (+1100.0, +1131.5) **slower** | −0.2% (−1.5, +1.2) |
| 10 | 0.041 s | 0.506 s | 0.042 s | \+1125.2% (+1117.2, +1133.2) **slower** | \+1.4% (+0.7, +2.2) **slower** |
| 12 | 0.047 s | 0.508 s | 0.048 s | \+961.2% (+921.2, +1002.8) **slower** | \+1.4% (−5.7, +9.0) |
| 16 | 0.047 s | 0.501 s | 0.047 s | \+973.4% (+934.9, +1013.3) **slower** | \+2.1% (−2.2, +6.7) |
| 20 | 0.047 s | 0.492 s | 0.047 s | \+926.7% (+905.5, +948.3) **slower** | \+4.0% (−3.4, +12.1) |

Every arm's output was the same bytes as the reference's.

### 2026-12-24: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.36** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-24-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.36>)

**`wikidata`**

| threads | 0.5.36 wall (median) | lbzip2 2.5 wall (median) | 0.5.35 wall (median) | lbzip2 2.5 against 0.5.36 | 0.5.35 against 0.5.36 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.226 s | 2.510 s | 0.228 s | \+1011.2% (+1002.4, +1020.1) **slower** | \+0.8% (−0.0, +1.6) |
| 2 | 0.214 s | 1.335 s | 0.213 s | \+528.4% (+516.9, +540.2) **slower** | −0.5% (−1.6, +0.7) |
| 4 | 0.073 s | 0.713 s | 0.072 s | \+882.3% (+867.2, +897.7) **slower** | \+0.2% (−1.3, +1.8) |
| 8 | 0.042 s | 0.513 s | 0.042 s | \+1120.9% (+1108.9, +1133.1) **slower** | \+0.8% (−0.5, +2.1) |
| 10 | 0.042 s | 0.505 s | 0.042 s | \+1102.4% (+1089.9, +1115.1) **slower** | \+0.1% (−1.5, +1.7) |
| 12 | 0.048 s | 0.508 s | 0.047 s | \+956.4% (+901.4, +1014.3) **slower** | \+0.6% (−6.0, +7.8) |
| 16 | 0.047 s | 0.501 s | 0.047 s | \+970.4% (+924.7, +1018.1) **slower** | \+4.4% (−2.8, +12.1) |
| 20 | 0.049 s | 0.492 s | 0.047 s | \+890.8% (+849.8, +933.5) **slower** | −3.7% (−11.1, +4.3) |

Every arm's output was the same bytes as the reference's.

### 2026-12-22: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.35** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-22-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.35>)

**`wikidata`**

| threads | 0.5.35 wall (median) | lbzip2 2.5 wall (median) | 0.5.34 wall (median) | lbzip2 2.5 against 0.5.35 | 0.5.34 against 0.5.35 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.227 s | 2.511 s | 0.250 s | \+1002.4% (+988.4, +1016.7) **slower** | \+9.6% (+7.8, +11.4) **slower** |
| 2 | 0.208 s | 1.331 s | 0.209 s | \+538.8% (+529.2, +548.6) **slower** | \+0.0% (−2.5, +2.6) |
| 4 | 0.073 s | 0.714 s | 0.080 s | \+884.1% (+870.5, +898.0) **slower** | \+10.4% (+7.8, +13.1) **slower** |
| 8 | 0.043 s | 0.522 s | 0.044 s | \+1116.2% (+1099.5, +1133.0) **slower** | \+3.6% (+2.0, +5.1) **slower** |
| 10 | 0.042 s | 0.507 s | 0.042 s | \+1116.6% (+1106.4, +1126.9) **slower** | \+1.0% (+0.7, +1.3) **slower** |
| 12 | 0.050 s | 0.509 s | 0.048 s | \+938.3% (+886.7, +992.7) **slower** | −1.9% (−9.2, +5.9) |
| 16 | 0.048 s | 0.501 s | 0.047 s | \+915.5% (+853.6, +981.5) **slower** | −1.3% (−9.3, +7.4) |
| 20 | 0.048 s | 0.491 s | 0.050 s | \+926.7% (+885.4, +969.7) **slower** | \+5.0% (−0.7, +11.0) |

Every arm's output was the same bytes as the reference's.

### 2026-12-21: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.34** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-21-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.34>)

**`wikidata`**

| threads | 0.5.34 wall (median) | lbzip2 2.5 wall (median) | 0.5.33 wall (median) | lbzip2 2.5 against 0.5.34 | 0.5.33 against 0.5.34 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.249 s | 2.514 s | 0.251 s | \+911.1% (+907.3, +914.9) **slower** | \+1.3% (+0.7, +1.9) **slower** |
| 2 | 0.210 s | 1.331 s | 0.213 s | \+534.9% (+524.0, +545.9) **slower** | \+0.6% (−1.5, +2.8) |
| 4 | 0.081 s | 0.714 s | 0.081 s | \+781.5% (+768.8, +794.4) **slower** | \+1.8% (−0.9, +4.7) |
| 8 | 0.044 s | 0.513 s | 0.045 s | \+1072.4% (+1063.5, +1081.3) **slower** | \+2.6% (+0.8, +4.4) **slower** |
| 10 | 0.042 s | 0.506 s | 0.043 s | \+1097.7% (+1086.6, +1108.9) **slower** | \+1.9% (+0.6, +3.2) **slower** |
| 12 | 0.049 s | 0.508 s | 0.049 s | \+910.1% (+862.5, +960.0) **slower** | −2.5% (−7.3, +2.5) |
| 16 | 0.049 s | 0.501 s | 0.050 s | \+903.8% (+862.6, +946.7) **slower** | \+2.1% (−7.6, +12.9) |
| 20 | 0.048 s | 0.492 s | 0.048 s | \+924.8% (+898.2, +952.1) **slower** | \+1.0% (−2.4, +4.5) |

Every arm's output was the same bytes as the reference's.

### 2026-12-17: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.33** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-17-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.33>)

**`wikidata`**

| threads | 0.5.33 wall (median) | lbzip2 2.5 wall (median) | 0.5.32 wall (median) | lbzip2 2.5 against 0.5.33 | 0.5.32 against 0.5.33 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.253 s | 2.511 s | 0.249 s | \+889.2% (+870.7, +908.1) **slower** | −1.5% (−3.7, +0.7) |
| 2 | 0.210 s | 1.331 s | 0.210 s | \+535.0% (+524.9, +545.2) **slower** | −0.9% (−2.8, +1.1) |
| 4 | 0.080 s | 0.713 s | 0.080 s | \+789.4% (+778.6, +800.3) **slower** | \+1.3% (−1.1, +3.7) |
| 8 | 0.045 s | 0.513 s | 0.044 s | \+1052.3% (+1038.3, +1066.5) **slower** | −0.4% (−1.4, +0.6) |
| 10 | 0.043 s | 0.505 s | 0.043 s | \+1079.6% (+1070.1, +1089.1) **slower** | \+2.7% (−4.2, +10.1) |
| 12 | 0.049 s | 0.508 s | 0.049 s | \+940.7% (+892.5, +991.1) **slower** | −0.3% (−5.2, +5.0) |
| 16 | 0.048 s | 0.501 s | 0.048 s | \+921.7% (+895.5, +948.5) **slower** | \+1.3% (−3.3, +6.2) |
| 20 | 0.048 s | 0.492 s | 0.048 s | \+899.7% (+861.0, +940.0) **slower** | \+3.0% (−5.2, +12.0) |

Every arm's output was the same bytes as the reference's.

### 2026-12-17: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.32** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-17-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.32>)

**`wikidata`**

| threads | 0.5.32 wall (median) | lbzip2 2.5 wall (median) | 0.5.31 wall (median) | lbzip2 2.5 against 0.5.32 | 0.5.31 against 0.5.32 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.252 s | 2.513 s | 0.261 s | \+899.7% (+893.9, +905.6) **slower** | \+3.7% (+2.8, +4.7) **slower** |
| 2 | 0.214 s | 1.339 s | 0.212 s | \+530.0% (+515.1, +545.1) **slower** | −0.1% (−2.4, +2.3) |
| 4 | 0.082 s | 0.713 s | 0.086 s | \+768.7% (+750.6, +787.1) **slower** | \+6.8% (+3.5, +10.2) **slower** |
| 8 | 0.044 s | 0.523 s | 0.047 s | \+1072.4% (+1064.6, +1080.2) **slower** | \+5.9% (+4.4, +7.3) **slower** |
| 10 | 0.043 s | 0.508 s | 0.044 s | \+1079.4% (+1066.2, +1092.8) **slower** | \+2.0% (+0.1, +4.0) **slower** |
| 12 | 0.048 s | 0.514 s | 0.050 s | \+967.0% (+949.7, +984.6) **slower** | \+3.8% (+1.3, +6.3) **slower** |
| 16 | 0.048 s | 0.501 s | 0.054 s | \+898.8% (+849.0, +951.2) **slower** | \+5.3% (−2.2, +13.4) |
| 20 | 0.049 s | 0.492 s | 0.049 s | \+870.7% (+805.4, +940.7) **slower** | −2.4% (−11.9, +8.2) |

Every arm's output was the same bytes as the reference's.

### 2026-12-16: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.31** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-16-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.31>)

**`wikidata`**

| threads | 0.5.31 wall (median) | lbzip2 2.5 wall (median) | 0.5.30 wall (median) | lbzip2 2.5 against 0.5.31 | 0.5.30 against 0.5.31 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.261 s | 2.513 s | 0.260 s | \+857.1% (+842.5, +872.0) **slower** | −0.8% (−2.0, +0.4) |
| 2 | 0.213 s | 1.341 s | 0.209 s | \+530.1% (+516.5, +544.1) **slower** | \+5.8% (−10.2, +24.7) |
| 4 | 0.087 s | 0.714 s | 0.086 s | \+722.4% (+709.8, +735.1) **slower** | −1.0% (−3.0, +1.0) |
| 8 | 0.047 s | 0.514 s | 0.047 s | \+1009.0% (+996.1, +1022.0) **slower** | \+2.3% (−0.6, +5.3) |
| 10 | 0.044 s | 0.515 s | 0.044 s | \+1071.0% (+1061.9, +1080.2) **slower** | −0.1% (−0.9, +0.7) |
| 12 | 0.048 s | 0.509 s | 0.048 s | \+942.1% (+895.1, +991.4) **slower** | −0.6% (−5.6, +4.7) |
| 16 | 0.048 s | 0.501 s | 0.049 s | \+932.4% (+908.3, +957.0) **slower** | \+1.5% (−3.4, +6.7) |
| 20 | 0.049 s | 0.491 s | 0.048 s | \+882.7% (+845.0, +921.9) **slower** | −2.2% (−6.7, +2.5) |

Every arm's output was the same bytes as the reference's.

### 2026-12-15: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.30** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.30>)

**`wikidata`**

| threads | 0.5.30 wall (median) | lbzip2 2.5 wall (median) | 0.5.29 wall (median) | lbzip2 2.5 against 0.5.30 | 0.5.29 against 0.5.30 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.259 s | 2.511 s | 0.258 s | \+867.3% (+863.5, +871.2) **slower** | −0.5% (−1.3, +0.3) |
| 2 | 0.213 s | 1.331 s | 0.212 s | \+528.2% (+513.5, +543.2) **slower** | −0.5% (−2.5, +1.5) |
| 4 | 0.087 s | 0.723 s | 0.087 s | \+724.2% (+714.4, +734.2) **slower** | −0.1% (−2.0, +1.9) |
| 8 | 0.046 s | 0.518 s | 0.047 s | \+1014.3% (+1003.1, +1025.6) **slower** | \+1.1% (−1.2, +3.4) |
| 10 | 0.044 s | 0.510 s | 0.043 s | \+1064.6% (+1051.3, +1078.1) **slower** | −0.9% (−1.9, +0.1) |
| 12 | 0.049 s | 0.510 s | 0.051 s | \+891.3% (+822.2, +965.5) **slower** | \+1.9% (−9.8, +15.1) |
| 16 | 0.050 s | 0.501 s | 0.048 s | \+902.6% (+878.3, +927.6) **slower** | −1.8% (−7.7, +4.5) |
| 20 | 0.049 s | 0.493 s | 0.049 s | \+911.7% (+877.5, +947.2) **slower** | \+5.8% (−1.3, +13.3) |

Every arm's output was the same bytes as the reference's.

### 2026-12-16: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.29** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-16-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.29>)

**`wikidata`**

| threads | 0.5.29 wall (median) | lbzip2 2.5 wall (median) | 0.5.28 wall (median) | lbzip2 2.5 against 0.5.29 | 0.5.28 against 0.5.29 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.260 s | 2.513 s | 0.262 s | \+867.9% (+863.8, +872.0) **slower** | \+0.9% (+0.3, +1.4) **slower** |
| 2 | 0.215 s | 1.339 s | 0.215 s | \+525.4% (+517.0, +533.9) **slower** | \+0.5% (−0.6, +1.6) |
| 4 | 0.086 s | 0.715 s | 0.088 s | \+729.6% (+715.8, +743.6) **slower** | \+1.7% (+0.3, +3.2) **slower** |
| 8 | 0.047 s | 0.514 s | 0.048 s | \+993.4% (+979.4, +1007.5) **slower** | \+2.3% (+0.4, +4.2) **slower** |
| 10 | 0.043 s | 0.515 s | 0.045 s | \+1079.4% (+1065.9, +1093.1) **slower** | \+3.5% (+2.4, +4.6) **slower** |
| 12 | 0.048 s | 0.509 s | 0.049 s | \+944.9% (+902.1, +989.6) **slower** | \+3.6% (−2.8, +10.4) |
| 16 | 0.048 s | 0.501 s | 0.050 s | \+893.7% (+843.8, +946.1) **slower** | \+2.6% (−3.5, +9.0) |
| 20 | 0.048 s | 0.492 s | 0.051 s | \+889.9% (+847.3, +934.5) **slower** | \+2.6% (−1.3, +6.6) |

Every arm's output was the same bytes as the reference's.

### 2026-12-15: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.28** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.28>)

**`wikidata`**

| threads | 0.5.28 wall (median) | lbzip2 2.5 wall (median) | 0.5.27 wall (median) | lbzip2 2.5 against 0.5.28 | 0.5.27 against 0.5.28 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.262 s | 2.512 s | 0.348 s | \+857.4% (+836.1, +879.3) **slower** | \+35.1% (+31.1, +39.2) **slower** |
| 2 | 0.216 s | 1.335 s | 0.208 s | \+518.2% (+508.7, +527.7) **slower** | −3.1% (−4.9, −1.2) **faster** |
| 4 | 0.088 s | 0.715 s | 0.088 s | \+718.4% (+712.2, +724.7) **slower** | \+0.5% (−1.6, +2.7) |
| 8 | 0.047 s | 0.514 s | 0.048 s | \+983.1% (+968.4, +998.0) **slower** | \+0.4% (−1.0, +1.8) |
| 10 | 0.045 s | 0.507 s | 0.045 s | \+1030.3% (+1020.5, +1040.2) **slower** | \+2.4% (−4.2, +9.3) |
| 12 | 0.050 s | 0.509 s | 0.050 s | \+890.8% (+853.7, +929.2) **slower** | −1.3% (−6.4, +4.0) |
| 16 | 0.053 s | 0.501 s | 0.050 s | \+831.0% (+774.5, +891.1) **slower** | −5.4% (−11.6, +1.3) |
| 20 | 0.050 s | 0.493 s | 0.049 s | \+854.7% (+798.9, +914.0) **slower** | −3.6% (−10.2, +3.6) |

Every arm's output was the same bytes as the reference's.

### 2026-12-14: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.27** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.27>)

**`wikidata`**

| threads | 0.5.27 wall (median) | lbzip2 2.5 wall (median) | 0.5.26 wall (median) | lbzip2 2.5 against 0.5.27 | 0.5.26 against 0.5.27 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.357 s | 2.510 s | 0.360 s | \+601.5% (+578.9, +624.8) **slower** | \+0.8% (−2.9, +4.7) |
| 2 | 0.214 s | 1.339 s | 0.215 s | \+528.5% (+517.9, +539.3) **slower** | \+0.0% (−1.6, +1.6) |
| 4 | 0.087 s | 0.719 s | 0.086 s | \+719.1% (+698.7, +740.1) **slower** | −1.2% (−4.3, +1.9) |
| 8 | 0.047 s | 0.516 s | 0.047 s | \+992.3% (+981.0, +1003.7) **slower** | \+0.3% (−1.5, +2.1) |
| 10 | 0.045 s | 0.512 s | 0.045 s | \+1043.1% (+1035.0, +1051.4) **slower** | \+0.4% (−0.2, +0.9) |
| 12 | 0.051 s | 0.518 s | 0.050 s | \+906.1% (+868.4, +945.3) **slower** | −2.2% (−7.3, +3.1) |
| 16 | 0.049 s | 0.501 s | 0.050 s | \+870.8% (+819.6, +924.9) **slower** | −2.3% (−8.4, +4.2) |
| 20 | 0.050 s | 0.492 s | 0.051 s | \+877.6% (+853.0, +902.8) **slower** | \+1.6% (−1.6, +5.0) |

Every arm's output was the same bytes as the reference's.

### 2026-12-14: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.26** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.26>)

**`wikidata`**

| threads | 0.5.26 wall (median) | lbzip2 2.5 wall (median) | 0.5.25 wall (median) | lbzip2 2.5 against 0.5.26 | 0.5.25 against 0.5.26 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.343 s | 2.512 s | 0.349 s | \+620.6% (+600.8, +641.0) **slower** | \+1.4% (−3.0, +5.9) |
| 2 | 0.214 s | 1.335 s | 0.214 s | \+525.3% (+520.4, +530.2) **slower** | −0.2% (−2.9, +2.7) |
| 4 | 0.087 s | 0.718 s | 0.130 s | \+721.5% (+708.2, +735.0) **slower** | \+49.4% (+45.5, +53.3) **slower** |
| 8 | 0.047 s | 0.513 s | 0.047 s | \+990.3% (+979.6, +1001.1) **slower** | \+0.0% (−0.8, +0.9) |
| 10 | 0.045 s | 0.515 s | 0.045 s | \+1037.4% (+1021.6, +1053.3) **slower** | −0.1% (−1.7, +1.6) |
| 12 | 0.049 s | 0.509 s | 0.050 s | \+933.9% (+890.7, +979.1) **slower** | \+5.3% (−2.5, +13.8) |
| 16 | 0.049 s | 0.501 s | 0.049 s | \+877.3% (+838.1, +918.2) **slower** | −0.7% (−7.7, +6.8) |
| 20 | 0.049 s | 0.492 s | 0.050 s | \+884.8% (+862.6, +907.4) **slower** | \+0.6% (−3.2, +4.6) |

Every arm's output was the same bytes as the reference's.

### 2026-12-14: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.25** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.25>)

**`wikidata`**

| threads | 0.5.25 wall (median) | lbzip2 2.5 wall (median) | 0.5.24 wall (median) | lbzip2 2.5 against 0.5.25 | 0.5.24 against 0.5.25 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.355 s | 2.517 s | 0.352 s | \+598.0% (+577.5, +619.0) **slower** | −1.0% (−4.3, +2.4) |
| 2 | 0.216 s | 1.332 s | 0.212 s | \+521.6% (+508.0, +535.5) **slower** | −1.0% (−3.1, +1.0) |
| 4 | 0.133 s | 0.724 s | 0.133 s | \+440.4% (+429.5, +451.6) **slower** | −0.0% (−2.6, +2.7) |
| 8 | 0.048 s | 0.523 s | 0.054 s | \+994.3% (+983.6, +1005.1) **slower** | \+13.7% (+11.6, +15.9) **slower** |
| 10 | 0.045 s | 0.515 s | 0.049 s | \+1050.6% (+1038.3, +1063.0) **slower** | \+8.9% (+8.0, +9.7) **slower** |
| 12 | 0.052 s | 0.518 s | 0.055 s | \+870.4% (+825.8, +917.1) **slower** | \+4.8% (+1.9, +7.7) **slower** |
| 16 | 0.052 s | 0.501 s | 0.053 s | \+848.7% (+808.2, +891.0) **slower** | \+0.8% (−4.9, +6.9) |
| 20 | 0.050 s | 0.494 s | 0.052 s | \+863.2% (+826.8, +901.1) **slower** | \+2.8% (−0.8, +6.5) |

Every arm's output was the same bytes as the reference's.

### 2026-12-09: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.24** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-09-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.24>)

**`wikidata`**

| threads | 0.5.24 wall (median) | lbzip2 2.5 wall (median) | 0.5.23 wall (median) | lbzip2 2.5 against 0.5.24 | 0.5.23 against 0.5.24 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.349 s | 2.513 s | 0.344 s | \+615.5% (+602.3, +628.8) **slower** | −0.3% (−3.3, +2.7) |
| 2 | 0.215 s | 1.331 s | 0.211 s | \+524.0% (+513.2, +534.9) **slower** | −1.3% (−3.6, +1.0) |
| 4 | 0.135 s | 0.713 s | 0.133 s | \+434.9% (+422.8, +447.2) **slower** | −0.4% (−2.8, +2.0) |
| 8 | 0.054 s | 0.513 s | 0.058 s | \+857.2% (+849.0, +865.5) **slower** | \+7.7% (+6.6, +8.8) **slower** |
| 10 | 0.049 s | 0.506 s | 0.052 s | \+933.0% (+912.2, +954.3) **slower** | \+5.7% (+3.4, +8.1) **slower** |
| 12 | 0.051 s | 0.509 s | 0.053 s | \+883.2% (+861.5, +905.3) **slower** | \+3.7% (−0.1, +7.7) |
| 16 | 0.052 s | 0.496 s | 0.057 s | \+856.1% (+839.2, +873.3) **slower** | \+7.8% (+4.3, +11.4) **slower** |
| 20 | 0.051 s | 0.491 s | 0.054 s | \+827.4% (+789.0, +867.5) **slower** | \+3.5% (+0.5, +6.6) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-12-01: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.23** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-12-01-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.23>)

**`wikidata`**

| threads | 0.5.23 wall (median) | lbzip2 2.5 wall (median) | 0.5.22 wall (median) | lbzip2 2.5 against 0.5.23 | 0.5.22 against 0.5.23 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.364 s | 2.512 s | 0.356 s | \+594.9% (+576.5, +613.8) **slower** | −0.3% (−3.4, +2.8) |
| 2 | 0.212 s | 1.331 s | 0.215 s | \+531.3% (+521.8, +540.8) **slower** | \+1.5% (+0.4, +2.6) **slower** |
| 4 | 0.134 s | 0.713 s | 0.135 s | \+434.3% (+425.0, +443.8) **slower** | \+0.5% (−1.9, +2.9) |
| 8 | 0.058 s | 0.514 s | 0.065 s | \+788.7% (+784.5, +792.9) **slower** | \+12.6% (+11.4, +13.9) **slower** |
| 10 | 0.052 s | 0.505 s | 0.058 s | \+877.3% (+867.2, +887.4) **slower** | \+12.1% (+11.5, +12.8) **slower** |
| 12 | 0.055 s | 0.508 s | 0.059 s | \+815.3% (+791.3, +840.0) **slower** | \+9.5% (+3.8, +15.5) **slower** |
| 16 | 0.055 s | 0.501 s | 0.059 s | \+798.2% (+753.6, +845.2) **slower** | \+8.2% (+2.7, +14.1) **slower** |
| 20 | 0.057 s | 0.491 s | 0.058 s | \+747.0% (+701.9, +794.5) **slower** | \+2.4% (−3.6, +8.8) |

Every arm's output was the same bytes as the reference's.

### 2026-11-30: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.22** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.22>)

**`wikidata`**

| threads | 0.5.22 wall (median) | lbzip2 2.5 wall (median) | 0.5.21 wall (median) | lbzip2 2.5 against 0.5.22 | 0.5.21 against 0.5.22 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.365 s | 2.511 s | 0.353 s | \+591.3% (+570.7, +612.6) **slower** | \+0.1% (−4.3, +4.6) |
| 2 | 0.214 s | 1.329 s | 0.213 s | \+524.2% (+510.6, +538.2) **slower** | −1.0% (−3.6, +1.8) |
| 4 | 0.134 s | 0.713 s | 0.133 s | \+430.8% (+420.0, +441.8) **slower** | −0.8% (−3.5, +1.9) |
| 8 | 0.065 s | 0.514 s | 0.065 s | \+688.6% (+681.6, +695.7) **slower** | −0.4% (−1.1, +0.3) |
| 10 | 0.058 s | 0.505 s | 0.058 s | \+770.8% (+761.2, +780.6) **slower** | \+0.3% (−0.5, +1.2) |
| 12 | 0.059 s | 0.508 s | 0.059 s | \+766.6% (+738.4, +795.7) **slower** | −0.4% (−4.0, +3.4) |
| 16 | 0.058 s | 0.500 s | 0.058 s | \+749.1% (+732.7, +765.9) **slower** | \+3.6% (−2.5, +10.1) |
| 20 | 0.058 s | 0.494 s | 0.059 s | \+759.9% (+748.0, +772.0) **slower** | \+2.2% (−0.5, +5.1) |

Every arm's output was the same bytes as the reference's.

### 2026-11-30: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.21** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.21>)

**`wikidata`**

| threads | 0.5.21 wall (median) | lbzip2 2.5 wall (median) | 0.5.20 wall (median) | lbzip2 2.5 against 0.5.21 | 0.5.20 against 0.5.21 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.388 s | 2.521 s | 0.374 s | \+562.9% (+537.0, +589.8) **slower** | −2.0% (−4.1, +0.1) |
| 2 | 0.215 s | 1.330 s | 0.212 s | \+525.9% (+516.9, +534.9) **slower** | −0.8% (−2.2, +0.6) |
| 4 | 0.130 s | 0.714 s | 0.133 s | \+448.5% (+439.5, +457.8) **slower** | \+2.5% (−0.4, +5.5) |
| 8 | 0.065 s | 0.514 s | 0.065 s | \+692.6% (+686.8, +698.4) **slower** | \+0.0% (−0.7, +0.7) |
| 10 | 0.058 s | 0.505 s | 0.059 s | \+769.2% (+761.0, +777.4) **slower** | \+1.0% (−1.0, +3.1) |
| 12 | 0.059 s | 0.509 s | 0.058 s | \+729.8% (+683.4, +779.0) **slower** | −4.7% (−9.8, +0.7) |
| 16 | 0.059 s | 0.501 s | 0.058 s | \+729.4% (+690.1, +770.7) **slower** | −2.1% (−6.7, +2.8) |
| 20 | 0.059 s | 0.492 s | 0.059 s | \+722.9% (+693.5, +753.4) **slower** | −1.3% (−4.3, +1.9) |

Every arm's output was the same bytes as the reference's.

### 2026-11-29: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.20** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-29-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.20>)

**`wikidata`**

| threads | 0.5.20 wall (median) | lbzip2 2.5 wall (median) | 0.5.19 wall (median) | lbzip2 2.5 against 0.5.20 | 0.5.19 against 0.5.20 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.362 s | 2.510 s | 0.356 s | \+589.1% (+561.0, +618.3) **slower** | −1.3% (−7.5, +5.3) |
| 2 | 0.209 s | 1.339 s | 0.212 s | \+533.5% (+518.4, +549.0) **slower** | \+0.5% (−2.7, +3.7) |
| 4 | 0.134 s | 0.714 s | 0.134 s | \+434.5% (+422.8, +446.5) **slower** | −1.2% (−2.9, +0.5) |
| 8 | 0.065 s | 0.513 s | 0.065 s | \+688.8% (+681.0, +696.8) **slower** | −0.2% (−1.1, +0.7) |
| 10 | 0.058 s | 0.505 s | 0.058 s | \+764.6% (+751.0, +778.4) **slower** | \+0.5% (−2.1, +3.2) |
| 12 | 0.059 s | 0.508 s | 0.060 s | \+755.2% (+733.8, +777.1) **slower** | \+3.9% (−0.6, +8.6) |
| 16 | 0.058 s | 0.501 s | 0.060 s | \+736.0% (+701.8, +771.7) **slower** | \+3.7% (−0.8, +8.5) |
| 20 | 0.060 s | 0.490 s | 0.059 s | \+711.0% (+683.9, +739.1) **slower** | \+0.6% (−6.0, +7.6) |

Every arm's output was the same bytes as the reference's.

### 2026-11-29: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.19** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-29-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.19>)

**`wikidata`**

| threads | 0.5.19 wall (median) | lbzip2 2.5 wall (median) | 0.5.18 wall (median) | lbzip2 2.5 against 0.5.19 | 0.5.18 against 0.5.19 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.360 s | 2.510 s | 0.360 s | \+594.1% (+572.4, +616.5) **slower** | \+0.6% (−3.9, +5.4) |
| 2 | 0.214 s | 1.334 s | 0.214 s | \+527.5% (+517.8, +537.3) **slower** | \+0.3% (−2.1, +2.7) |
| 4 | 0.134 s | 0.713 s | 0.135 s | \+433.7% (+420.5, +447.3) **slower** | \+0.8% (−1.2, +2.8) |
| 8 | 0.065 s | 0.513 s | 0.065 s | \+688.1% (+682.9, +693.3) **slower** | \+0.1% (−0.9, +1.1) |
| 10 | 0.058 s | 0.510 s | 0.058 s | \+771.5% (+757.6, +785.6) **slower** | −0.6% (−1.6, +0.5) |
| 12 | 0.062 s | 0.509 s | 0.062 s | \+712.4% (+673.7, +753.1) **slower** | −0.6% (−5.4, +4.6) |
| 16 | 0.059 s | 0.500 s | 0.059 s | \+738.4% (+716.3, +761.1) **slower** | −0.4% (−3.9, +3.3) |
| 20 | 0.059 s | 0.493 s | 0.061 s | \+701.7% (+658.4, +747.4) **slower** | −0.0% (−6.0, +6.3) |

Every arm's output was the same bytes as the reference's.

### 2026-11-28: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.18** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-28-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.18>)

**`wikidata`**

| threads | 0.5.18 wall (median) | lbzip2 2.5 wall (median) | 0.5.17 wall (median) | lbzip2 2.5 against 0.5.18 | 0.5.17 against 0.5.18 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.360 s | 2.511 s | 0.354 s | \+590.4% (+565.9, +615.8) **slower** | \+0.7% (−3.7, +5.4) |
| 2 | 0.215 s | 1.335 s | 0.218 s | \+523.2% (+509.6, +537.0) **slower** | \+0.7% (−1.3, +2.8) |
| 4 | 0.131 s | 0.713 s | 0.132 s | \+439.5% (+429.3, +449.8) **slower** | \+0.6% (−1.9, +3.1) |
| 8 | 0.065 s | 0.513 s | 0.067 s | \+692.6% (+688.4, +696.7) **slower** | \+3.9% (+3.4, +4.4) **slower** |
| 10 | 0.058 s | 0.505 s | 0.061 s | \+769.7% (+763.6, +775.9) **slower** | \+4.1% (+3.6, +4.6) **slower** |
| 12 | 0.061 s | 0.508 s | 0.061 s | \+734.4% (+708.4, +761.3) **slower** | \+3.7% (−3.0, +10.8) |
| 16 | 0.059 s | 0.501 s | 0.063 s | \+722.0% (+685.0, +760.6) **slower** | \+5.8% (−2.9, +15.2) |
| 20 | 0.061 s | 0.492 s | 0.061 s | \+704.5% (+676.1, +733.9) **slower** | −0.5% (−3.4, +2.5) |

Every arm's output was the same bytes as the reference's.

### 2026-11-27: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.17** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-27-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.17>)

**`wikidata`**

| threads | 0.5.17 wall (median) | lbzip2 2.5 wall (median) | 0.5.16 wall (median) | lbzip2 2.5 against 0.5.17 | 0.5.16 against 0.5.17 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.351 s | 2.510 s | 0.352 s | \+597.7% (+573.6, +622.7) **slower** | \+0.3% (−3.7, +4.5) |
| 2 | 0.219 s | 1.335 s | 0.213 s | \+510.5% (+503.3, +517.8) **slower** | −1.9% (−4.7, +1.0) |
| 4 | 0.132 s | 0.714 s | 0.134 s | \+436.3% (+427.2, +445.5) **slower** | \+0.4% (−1.8, +2.5) |
| 8 | 0.067 s | 0.513 s | 0.066 s | \+655.6% (+648.4, +662.9) **slower** | −2.6% (−3.3, −1.8) **faster** |
| 10 | 0.060 s | 0.506 s | 0.059 s | \+742.6% (+737.1, +748.2) **slower** | −1.5% (−2.4, −0.5) **faster** |
| 12 | 0.060 s | 0.508 s | 0.060 s | \+726.6% (+694.8, +759.6) **slower** | −2.0% (−6.6, +2.8) |
| 16 | 0.063 s | 0.501 s | 0.060 s | \+678.0% (+646.2, +711.1) **slower** | −1.6% (−8.0, +5.3) |
| 20 | 0.061 s | 0.492 s | 0.060 s | \+683.7% (+646.2, +723.0) **slower** | −4.1% (−9.0, +1.0) |

Every arm's output was the same bytes as the reference's.

### 2026-11-27: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.16** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-27-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.16>)

**`wikidata`**

| threads | 0.5.16 wall (median) | lbzip2 2.5 wall (median) | 0.5.15 wall (median) | lbzip2 2.5 against 0.5.16 | 0.5.15 against 0.5.16 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.351 s | 2.509 s | 0.352 s | \+604.7% (+586.8, +623.1) **slower** | \+1.2% (−1.1, +3.5) |
| 2 | 0.211 s | 1.340 s | 0.213 s | \+527.8% (+514.6, +541.2) **slower** | \+0.3% (−2.0, +2.6) |
| 4 | 0.132 s | 0.713 s | 0.133 s | \+437.1% (+426.7, +447.8) **slower** | −0.6% (−3.6, +2.5) |
| 8 | 0.066 s | 0.513 s | 0.066 s | \+679.1% (+677.0, +681.2) **slower** | \+0.5% (−0.1, +1.1) |
| 10 | 0.059 s | 0.505 s | 0.059 s | \+750.6% (+746.4, +754.8) **slower** | \+0.7% (−0.8, +2.2) |
| 12 | 0.060 s | 0.508 s | 0.062 s | \+719.2% (+678.1, +762.4) **slower** | −0.5% (−5.8, +5.0) |
| 16 | 0.061 s | 0.497 s | 0.059 s | \+708.9% (+690.4, +727.8) **slower** | −1.6% (−4.5, +1.5) |
| 20 | 0.060 s | 0.492 s | 0.061 s | \+717.1% (+699.5, +735.1) **slower** | \+2.5% (−2.6, +7.9) |

Every arm's output was the same bytes as the reference's.

### 2026-11-27: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.15** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-27-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.15>)

**`wikidata`**

| threads | 0.5.15 wall (median) | lbzip2 2.5 wall (median) | 0.5.14 wall (median) | lbzip2 2.5 against 0.5.15 | 0.5.14 against 0.5.15 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.361 s | 2.511 s | 0.393 s | \+581.8% (+558.3, +606.1) **slower** | \+5.7% (+1.1, +10.4) **slower** |
| 2 | 0.217 s | 1.331 s | 0.226 s | \+517.2% (+509.9, +524.7) **slower** | \+3.4% (+1.2, +5.5) **slower** |
| 4 | 0.133 s | 0.714 s | 0.134 s | \+434.2% (+420.5, +448.3) **slower** | \+0.0% (−2.5, +2.7) |
| 8 | 0.066 s | 0.514 s | 0.066 s | \+677.3% (+670.1, +684.5) **slower** | \+0.2% (−0.6, +1.0) |
| 10 | 0.059 s | 0.506 s | 0.059 s | \+753.7% (+744.9, +762.5) **slower** | −0.4% (−1.3, +0.5) |
| 12 | 0.060 s | 0.509 s | 0.066 s | \+732.7% (+708.8, +757.3) **slower** | \+9.5% (+3.0, +16.4) **slower** |
| 16 | 0.060 s | 0.493 s | 0.061 s | \+703.4% (+668.7, +739.5) **slower** | \+1.2% (−4.6, +7.3) |
| 20 | 0.060 s | 0.491 s | 0.064 s | \+690.5% (+662.8, +719.3) **slower** | \+6.3% (−1.0, +14.2) |

Every arm's output was the same bytes as the reference's.

### 2026-11-25: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.14** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-25-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.14>)

**`wikidata`**

| threads | 0.5.14 wall (median) | lbzip2 2.5 wall (median) | 0.5.13 wall (median) | lbzip2 2.5 against 0.5.14 | 0.5.13 against 0.5.14 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.359 s | 2.510 s | 0.366 s | \+586.7% (+569.4, +604.5) **slower** | \+2.2% (−2.3, +6.9) |
| 2 | 0.222 s | 1.339 s | 0.222 s | \+503.8% (+494.7, +513.0) **slower** | −0.4% (−2.6, +1.8) |
| 4 | 0.135 s | 0.713 s | 0.134 s | \+434.2% (+421.2, +447.5) **slower** | −0.0% (−3.4, +3.5) |
| 8 | 0.066 s | 0.512 s | 0.066 s | \+677.3% (+668.6, +686.0) **slower** | \+0.3% (−1.1, +1.8) |
| 10 | 0.059 s | 0.506 s | 0.059 s | \+753.3% (+748.1, +758.6) **slower** | \+0.5% (−0.3, +1.3) |
| 12 | 0.065 s | 0.508 s | 0.064 s | \+664.5% (+604.4, +729.6) **slower** | −2.0% (−11.1, +8.0) |
| 16 | 0.061 s | 0.501 s | 0.064 s | \+706.5% (+683.5, +730.2) **slower** | \+7.1% (−0.4, +15.2) |
| 20 | 0.064 s | 0.491 s | 0.064 s | \+650.6% (+598.8, +706.1) **slower** | −0.1% (−10.5, +11.6) |

Every arm's output was the same bytes as the reference's.

### 2026-11-22: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.13** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-22-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.13>)

**`wikidata`**

| threads | 0.5.13 wall (median) | lbzip2 2.5 wall (median) | 0.5.12 wall (median) | lbzip2 2.5 against 0.5.13 | 0.5.12 against 0.5.13 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.380 s | 2.512 s | 0.389 s | \+558.6% (+535.2, +582.9) **slower** | \+2.3% (−1.9, +6.6) |
| 2 | 0.222 s | 1.335 s | 0.241 s | \+501.5% (+488.6, +514.6) **slower** | \+8.5% (+5.8, +11.2) **slower** |
| 4 | 0.137 s | 0.714 s | 0.144 s | \+423.4% (+416.8, +430.2) **slower** | \+5.3% (+3.4, +7.1) **slower** |
| 8 | 0.066 s | 0.514 s | 0.071 s | \+674.5% (+671.8, +677.3) **slower** | \+8.0% (+7.2, +8.8) **slower** |
| 10 | 0.059 s | 0.505 s | 0.068 s | \+735.6% (+708.4, +763.6) **slower** | \+11.5% (+8.3, +14.8) **slower** |
| 12 | 0.064 s | 0.509 s | 0.073 s | \+679.6% (+652.8, +707.3) **slower** | \+12.6% (+8.2, +17.1) **slower** |
| 16 | 0.065 s | 0.501 s | 0.073 s | \+675.1% (+667.9, +682.4) **slower** | \+13.0% (+11.5, +14.5) **slower** |
| 20 | 0.064 s | 0.490 s | 0.073 s | \+663.1% (+657.8, +668.4) **slower** | \+13.3% (+12.3, +14.3) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-22: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.12** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-22-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.12>)

**`wikidata`**

| threads | 0.5.12 wall (median) | lbzip2 2.5 wall (median) | 0.5.11 wall (median) | lbzip2 2.5 against 0.5.12 | 0.5.11 against 0.5.12 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.370 s | 2.510 s | 0.372 s | \+563.3% (+545.6, +581.5) **slower** | −0.5% (−3.4, +2.4) |
| 2 | 0.237 s | 1.331 s | 0.239 s | \+463.1% (+456.0, +470.2) **slower** | \+1.4% (−0.8, +3.6) |
| 4 | 0.143 s | 0.713 s | 0.142 s | \+402.1% (+391.0, +413.5) **slower** | −0.2% (−3.1, +2.7) |
| 8 | 0.072 s | 0.513 s | 0.075 s | \+613.9% (+602.2, +625.8) **slower** | \+4.1% (+2.5, +5.8) **slower** |
| 10 | 0.068 s | 0.511 s | 0.070 s | \+654.6% (+647.7, +661.6) **slower** | \+2.7% (+2.3, +3.2) **slower** |
| 12 | 0.073 s | 0.508 s | 0.075 s | \+589.1% (+566.5, +612.6) **slower** | \+0.2% (−3.1, +3.5) |
| 16 | 0.073 s | 0.501 s | 0.075 s | \+579.8% (+571.4, +588.3) **slower** | \+2.2% (+1.4, +3.0) **slower** |
| 20 | 0.073 s | 0.492 s | 0.075 s | \+570.3% (+559.3, +581.4) **slower** | \+4.8% (+0.4, +9.3) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-21: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.11** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-21-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.11>)

**`wikidata`**

| threads | 0.5.11 wall (median) | lbzip2 2.5 wall (median) | 0.5.10 wall (median) | lbzip2 2.5 against 0.5.11 | 0.5.10 against 0.5.11 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.387 s | 2.513 s | 0.386 s | \+544.9% (+523.5, +567.1) **slower** | \+0.2% (−4.1, +4.8) |
| 2 | 0.239 s | 1.331 s | 0.238 s | \+457.1% (+447.8, +466.6) **slower** | −0.4% (−2.5, +1.8) |
| 4 | 0.143 s | 0.714 s | 0.142 s | \+400.3% (+387.7, +413.3) **slower** | −0.0% (−2.0, +2.0) |
| 8 | 0.075 s | 0.514 s | 0.077 s | \+582.9% (+577.2, +588.6) **slower** | \+2.5% (+1.3, +3.6) **slower** |
| 10 | 0.069 s | 0.505 s | 0.072 s | \+634.4% (+629.8, +639.0) **slower** | \+4.1% (+3.6, +4.6) **slower** |
| 12 | 0.075 s | 0.508 s | 0.077 s | \+581.9% (+571.2, +592.6) **slower** | \+3.6% (+1.5, +5.8) **slower** |
| 16 | 0.075 s | 0.501 s | 0.078 s | \+563.1% (+546.0, +580.6) **slower** | \+5.6% (+2.1, +9.2) **slower** |
| 20 | 0.074 s | 0.492 s | 0.078 s | \+558.7% (+552.6, +564.8) **slower** | \+4.6% (+3.8, +5.5) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-21: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.10** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-21-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.10>)

**`wikidata`**

| threads | 0.5.10 wall (median) | lbzip2 2.5 wall (median) | 0.5.9 wall (median) | lbzip2 2.5 against 0.5.10 | 0.5.9 against 0.5.10 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.374 s | 2.510 s | 0.398 s | \+566.1% (+549.4, +583.3) **slower** | \+4.6% (+0.4, +9.0) **slower** |
| 2 | 0.239 s | 1.329 s | 0.237 s | \+454.5% (+445.0, +464.1) **slower** | −0.9% (−2.9, +1.2) |
| 4 | 0.142 s | 0.719 s | 0.141 s | \+406.5% (+392.1, +421.2) **slower** | −1.4% (−4.5, +1.9) |
| 8 | 0.077 s | 0.513 s | 0.082 s | \+568.7% (+567.1, +570.4) **slower** | \+6.3% (+5.1, +7.5) **slower** |
| 10 | 0.072 s | 0.506 s | 0.078 s | \+603.7% (+595.0, +612.6) **slower** | \+8.5% (+7.5, +9.4) **slower** |
| 12 | 0.077 s | 0.508 s | 0.083 s | \+553.5% (+535.5, +572.0) **slower** | \+6.7% (+4.0, +9.6) **slower** |
| 16 | 0.077 s | 0.497 s | 0.083 s | \+542.1% (+533.9, +550.4) **slower** | \+7.3% (+6.2, +8.5) **slower** |
| 20 | 0.078 s | 0.492 s | 0.083 s | \+517.6% (+496.4, +539.6) **slower** | \+5.1% (+1.0, +9.4) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-21: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.9** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-21-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.9>)

**`wikidata`**

| threads | 0.5.9 wall (median) | lbzip2 2.5 wall (median) | 0.5.8 wall (median) | lbzip2 2.5 against 0.5.9 | 0.5.8 against 0.5.9 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.380 s | 2.511 s | 0.398 s | \+555.8% (+537.6, +574.6) **slower** | \+2.2% (−2.5, +7.1) |
| 2 | 0.244 s | 1.339 s | 0.241 s | \+448.5% (+438.0, +459.2) **slower** | −1.9% (−5.5, +1.8) |
| 4 | 0.146 s | 0.718 s | 0.139 s | \+390.4% (+382.0, +398.8) **slower** | −3.6% (−6.5, −0.7) **faster** |
| 8 | 0.082 s | 0.513 s | 0.082 s | \+527.0% (+522.5, +531.5) **slower** | \+0.8% (−0.4, +1.9) |
| 10 | 0.079 s | 0.511 s | 0.079 s | \+543.8% (+535.0, +552.6) **slower** | −0.5% (−2.3, +1.3) |
| 12 | 0.083 s | 0.508 s | 0.084 s | \+514.0% (+504.4, +523.7) **slower** | \+0.7% (−0.3, +1.8) |
| 16 | 0.083 s | 0.501 s | 0.083 s | \+496.0% (+479.6, +512.8) **slower** | \+0.1% (−3.9, +4.3) |
| 20 | 0.083 s | 0.492 s | 0.084 s | \+486.0% (+472.3, +500.1) **slower** | \+0.1% (−3.5, +3.8) |

Every arm's output was the same bytes as the reference's.

### 2026-11-21: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.8** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-21-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.8>)

**`wikidata`**

| threads | 0.5.8 wall (median) | lbzip2 2.5 wall (median) | 0.5.7 wall (median) | lbzip2 2.5 against 0.5.8 | 0.5.7 against 0.5.8 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.390 s | 2.509 s | 0.397 s | \+546.6% (+525.4, +568.4) **slower** | \+0.6% (−4.3, +5.8) |
| 2 | 0.238 s | 1.339 s | 0.236 s | \+468.3% (+456.2, +480.7) **slower** | −0.1% (−2.8, +2.7) |
| 4 | 0.142 s | 0.713 s | 0.142 s | \+399.9% (+387.5, +412.7) **slower** | −0.5% (−3.5, +2.6) |
| 8 | 0.082 s | 0.514 s | 0.088 s | \+527.0% (+522.1, +531.9) **slower** | \+7.1% (+6.0, +8.1) **slower** |
| 10 | 0.079 s | 0.506 s | 0.083 s | \+544.6% (+531.2, +558.2) **slower** | \+5.2% (+2.8, +7.5) **slower** |
| 12 | 0.084 s | 0.509 s | 0.087 s | \+510.4% (+502.8, +518.0) **slower** | \+3.2% (+1.3, +5.1) **slower** |
| 16 | 0.083 s | 0.498 s | 0.086 s | \+492.0% (+481.1, +503.1) **slower** | \+2.7% (+0.2, +5.2) **slower** |
| 20 | 0.084 s | 0.492 s | 0.086 s | \+490.5% (+483.9, +497.3) **slower** | \+3.7% (+1.6, +5.8) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-19: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.7** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-19-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.7>)

**`wikidata`**

| threads | 0.5.7 wall (median) | lbzip2 2.5 wall (median) | 0.5.6 wall (median) | lbzip2 2.5 against 0.5.7 | 0.5.6 against 0.5.7 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.397 s | 2.514 s | 0.391 s | \+536.5% (+517.5, +556.0) **slower** | −1.2% (−4.7, +2.5) |
| 2 | 0.241 s | 1.335 s | 0.240 s | \+454.5% (+444.0, +465.3) **slower** | −0.9% (−4.0, +2.2) |
| 4 | 0.142 s | 0.714 s | 0.142 s | \+403.8% (+394.8, +412.8) **slower** | \+1.1% (−2.0, +4.3) |
| 8 | 0.088 s | 0.513 s | 0.097 s | \+485.7% (+481.3, +490.2) **slower** | \+10.8% (+8.8, +12.7) **slower** |
| 10 | 0.082 s | 0.505 s | 0.089 s | \+518.1% (+513.7, +522.7) **slower** | \+7.3% (+6.1, +8.5) **slower** |
| 12 | 0.087 s | 0.509 s | 0.094 s | \+482.1% (+465.3, +499.3) **slower** | \+8.1% (+4.5, +11.9) **slower** |
| 16 | 0.088 s | 0.501 s | 0.095 s | \+462.8% (+449.5, +476.3) **slower** | \+7.4% (+3.9, +11.0) **slower** |
| 20 | 0.088 s | 0.492 s | 0.094 s | \+460.3% (+457.7, +462.9) **slower** | \+9.1% (+6.1, +12.3) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-18: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.6** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-18-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.6>)

**`wikidata`**

| threads | 0.5.6 wall (median) | lbzip2 2.5 wall (median) | 0.5.5 wall (median) | lbzip2 2.5 against 0.5.6 | 0.5.5 against 0.5.6 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.384 s | 2.519 s | 0.383 s | \+554.8% (+536.7, +573.4) **slower** | \+1.2% (−2.4, +5.0) |
| 2 | 0.236 s | 1.338 s | 0.241 s | \+464.8% (+455.1, +474.7) **slower** | \+1.7% (−0.0, +3.4) |
| 4 | 0.141 s | 0.714 s | 0.145 s | \+406.7% (+400.1, +413.5) **slower** | \+2.1% (−0.6, +4.8) |
| 8 | 0.098 s | 0.515 s | 0.100 s | \+431.9% (+425.5, +438.3) **slower** | \+2.7% (+1.5, +4.0) **slower** |
| 10 | 0.088 s | 0.506 s | 0.088 s | \+468.9% (+449.3, +489.2) **slower** | \+0.1% (−4.3, +4.6) |
| 12 | 0.095 s | 0.509 s | 0.095 s | \+441.4% (+430.3, +452.7) **slower** | \+1.2% (−1.1, +3.5) |
| 16 | 0.094 s | 0.500 s | 0.097 s | \+430.5% (+423.0, +438.1) **slower** | \+1.8% (+0.2, +3.5) **slower** |
| 20 | 0.094 s | 0.495 s | 0.096 s | \+425.7% (+419.5, +432.0) **slower** | \+1.9% (+0.1, +3.8) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-18: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.5** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-18-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.5>)

**`wikidata`**

| threads | 0.5.5 wall (median) | lbzip2 2.5 wall (median) | 0.5.4 wall (median) | lbzip2 2.5 against 0.5.5 | 0.5.4 against 0.5.5 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.413 s | 2.512 s | 0.413 s | \+521.5% (+504.9, +538.7) **slower** | \+0.7% (−2.6, +4.1) |
| 2 | 0.241 s | 1.338 s | 0.238 s | \+455.9% (+447.5, +464.5) **slower** | −0.3% (−2.9, +2.3) |
| 4 | 0.143 s | 0.714 s | 0.145 s | \+399.4% (+386.6, +412.6) **slower** | \+1.1% (−1.6, +3.8) |
| 8 | 0.099 s | 0.514 s | 0.105 s | \+417.4% (+410.1, +424.8) **slower** | \+5.4% (+3.1, +7.8) **slower** |
| 10 | 0.089 s | 0.506 s | 0.100 s | \+474.3% (+467.4, +481.4) **slower** | \+13.5% (+11.9, +15.1) **slower** |
| 12 | 0.095 s | 0.508 s | 0.107 s | \+435.4% (+426.4, +444.7) **slower** | \+12.8% (+10.7, +15.0) **slower** |
| 16 | 0.097 s | 0.493 s | 0.109 s | \+406.2% (+390.5, +422.5) **slower** | \+13.2% (+7.9, +18.8) **slower** |
| 20 | 0.095 s | 0.490 s | 0.108 s | \+411.3% (+396.3, +426.7) **slower** | \+12.1% (+8.6, +15.7) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-17: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.4** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-17-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.4>)

**`wikidata`**

| threads | 0.5.4 wall (median) | lbzip2 2.5 wall (median) | 0.5.3 wall (median) | lbzip2 2.5 against 0.5.4 | 0.5.3 against 0.5.4 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.385 s | 2.510 s | 0.384 s | \+540.3% (+520.8, +560.4) **slower** | −1.1% (−4.1, +2.1) |
| 2 | 0.241 s | 1.339 s | 0.241 s | \+455.7% (+448.3, +463.3) **slower** | −0.9% (−2.0, +0.3) |
| 4 | 0.144 s | 0.714 s | 0.147 s | \+396.7% (+386.0, +407.6) **slower** | \+2.0% (−0.6, +4.8) |
| 8 | 0.105 s | 0.513 s | 0.110 s | \+390.6% (+385.5, +395.8) **slower** | \+4.5% (+3.8, +5.3) **slower** |
| 10 | 0.102 s | 0.505 s | 0.115 s | \+396.9% (+390.8, +403.0) **slower** | \+12.3% (+9.4, +15.2) **slower** |
| 12 | 0.106 s | 0.508 s | 0.105 s | \+377.6% (+368.2, +387.3) **slower** | −0.8% (−2.5, +1.0) |
| 16 | 0.106 s | 0.501 s | 0.106 s | \+371.8% (+367.3, +376.3) **slower** | −0.4% (−2.0, +1.2) |
| 20 | 0.108 s | 0.492 s | 0.107 s | \+352.1% (+333.1, +371.9) **slower** | −2.0% (−6.7, +2.9) |

Every arm's output was the same bytes as the reference's.

### 2026-11-17: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.3** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-17-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.3>)

**`wikidata`**

| threads | 0.5.3 wall (median) | lbzip2 2.5 wall (median) | 0.5.2 wall (median) | lbzip2 2.5 against 0.5.3 | 0.5.2 against 0.5.3 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.387 s | 2.510 s | 0.393 s | \+537.5% (+518.2, +557.4) **slower** | \+0.2% (−1.9, +2.3) |
| 2 | 0.244 s | 1.329 s | 0.239 s | \+450.9% (+443.1, +458.9) **slower** | −1.1% (−3.0, +0.8) |
| 4 | 0.148 s | 0.714 s | 0.147 s | \+385.0% (+378.8, +391.2) **slower** | −0.6% (−1.9, +0.7) |
| 8 | 0.110 s | 0.517 s | 0.108 s | \+370.3% (+365.6, +375.1) **slower** | −1.2% (−2.7, +0.2) |
| 10 | 0.115 s | 0.507 s | 0.113 s | \+342.6% (+337.6, +347.7) **slower** | −1.6% (−4.3, +1.1) |
| 12 | 0.107 s | 0.509 s | 0.113 s | \+380.7% (+369.8, +391.7) **slower** | \+6.9% (+4.4, +9.5) **slower** |
| 16 | 0.107 s | 0.501 s | 0.114 s | \+366.7% (+349.5, +384.6) **slower** | \+6.7% (+2.8, +10.7) **slower** |
| 20 | 0.106 s | 0.491 s | 0.114 s | \+361.0% (+353.5, +368.7) **slower** | \+7.5% (+4.6, +10.4) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-16: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.2** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-16-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.2>)

**`wikidata`**

| threads | 0.5.2 wall (median) | lbzip2 2.5 wall (median) | 0.5.1 wall (median) | lbzip2 2.5 against 0.5.2 | 0.5.1 against 0.5.2 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.410 s | 2.509 s | 0.387 s | \+524.0% (+506.6, +542.0) **slower** | −1.6% (−5.2, +2.1) |
| 2 | 0.244 s | 1.331 s | 0.244 s | \+448.3% (+441.0, +455.8) **slower** | \+0.0% (−1.7, +1.7) |
| 4 | 0.149 s | 0.714 s | 0.147 s | \+382.7% (+377.8, +387.6) **slower** | −0.8% (−2.4, +0.9) |
| 8 | 0.109 s | 0.513 s | 0.110 s | \+370.7% (+365.4, +376.2) **slower** | \+0.8% (−0.7, +2.3) |
| 10 | 0.113 s | 0.506 s | 0.114 s | \+349.5% (+343.9, +355.3) **slower** | \+0.5% (−1.8, +2.9) |
| 12 | 0.115 s | 0.508 s | 0.121 s | \+343.1% (+338.4, +347.8) **slower** | \+4.7% (+2.4, +7.0) **slower** |
| 16 | 0.116 s | 0.501 s | 0.121 s | \+324.2% (+311.0, +337.8) **slower** | \+4.7% (+0.1, +9.5) **slower** |
| 20 | 0.115 s | 0.493 s | 0.121 s | \+327.1% (+317.8, +336.5) **slower** | \+5.0% (+1.2, +8.9) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-16: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.1** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-16-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.1>)

**`wikidata`**

| threads | 0.5.1 wall (median) | lbzip2 2.5 wall (median) | 0.5.0 wall (median) | lbzip2 2.5 against 0.5.1 | 0.5.0 against 0.5.1 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.404 s | 2.510 s | 0.397 s | \+530.3% (+511.5, +549.7) **slower** | −0.7% (−3.2, +1.9) |
| 2 | 0.241 s | 1.331 s | 0.240 s | \+453.2% (+445.7, +460.7) **slower** | −0.9% (−2.5, +0.7) |
| 4 | 0.151 s | 0.714 s | 0.149 s | \+379.5% (+367.3, +392.1) **slower** | −0.8% (−3.4, +1.9) |
| 8 | 0.109 s | 0.513 s | 0.109 s | \+374.6% (+369.0, +380.3) **slower** | \+0.6% (−0.9, +2.2) |
| 10 | 0.113 s | 0.505 s | 0.123 s | \+349.0% (+345.3, +352.8) **slower** | \+7.9% (+6.8, +9.0) **slower** |
| 12 | 0.120 s | 0.508 s | 0.127 s | \+327.9% (+320.9, +334.9) **slower** | \+6.6% (+4.7, +8.5) **slower** |
| 16 | 0.119 s | 0.501 s | 0.129 s | \+317.1% (+309.9, +324.4) **slower** | \+8.4% (+6.4, +10.4) **slower** |
| 20 | 0.121 s | 0.492 s | 0.128 s | \+308.6% (+302.5, +314.9) **slower** | \+8.4% (+3.9, +13.2) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-16: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.5.0** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-16-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.0>)

**`wikidata`**

| threads | 0.5.0 wall (median) | lbzip2 2.5 wall (median) | 0.4.0 wall (median) | lbzip2 2.5 against 0.5.0 | 0.4.0 against 0.5.0 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.386 s | 2.519 s | 0.389 s | \+545.9% (+525.2, +567.3) **slower** | \+0.6% (−3.3, +4.7) |
| 2 | 0.238 s | 1.335 s | 0.237 s | \+461.0% (+452.8, +469.2) **slower** | −0.2% (−1.4, +1.1) |
| 4 | 0.146 s | 0.713 s | 0.148 s | \+388.8% (+382.2, +395.6) **slower** | \+1.5% (−1.0, +4.0) |
| 8 | 0.110 s | 0.514 s | 0.114 s | \+368.6% (+363.7, +373.6) **slower** | \+4.0% (+2.5, +5.5) **slower** |
| 10 | 0.122 s | 0.512 s | 0.121 s | \+319.9% (+314.9, +324.9) **slower** | −0.6% (−2.0, +0.7) |
| 12 | 0.128 s | 0.509 s | 0.128 s | \+293.5% (+285.1, +302.2) **slower** | −2.1% (−5.3, +1.2) |
| 16 | 0.127 s | 0.501 s | 0.128 s | \+288.3% (+284.5, +292.2) **slower** | \+0.1% (−1.7, +1.9) |
| 20 | 0.128 s | 0.493 s | 0.128 s | \+283.8% (+277.6, +290.0) **slower** | −0.1% (−2.4, +2.4) |

Every arm's output was the same bytes as the reference's.

### 2026-11-15: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.3.4** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.3.4>)

**`wikidata`**

| threads | 0.3.4 wall (median) | lbzip2 2.5 wall (median) | 0.3.3 wall (median) | lbzip2 2.5 against 0.3.4 | 0.3.3 against 0.3.4 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.385 s | 2.515 s | 0.399 s | \+541.8% (+522.3, +562.0) **slower** | \+1.4% (−2.0, +4.8) |
| 2 | 0.241 s | 1.339 s | 0.243 s | \+459.0% (+444.8, +473.5) **slower** | \+1.6% (−1.4, +4.8) |
| 4 | 0.149 s | 0.714 s | 0.150 s | \+379.5% (+372.7, +386.5) **slower** | \+1.3% (−0.7, +3.4) |
| 8 | 0.126 s | 0.514 s | 0.135 s | \+311.7% (+305.7, +317.7) **slower** | \+7.8% (+5.7, +10.0) **slower** |
| 10 | 0.121 s | 0.506 s | 0.120 s | \+320.1% (+315.7, +324.5) **slower** | −0.7% (−2.4, +1.1) |
| 12 | 0.127 s | 0.510 s | 0.129 s | \+302.2% (+293.5, +311.1) **slower** | \+1.0% (−1.4, +3.5) |
| 16 | 0.128 s | 0.501 s | 0.127 s | \+291.5% (+284.2, +298.8) **slower** | \+0.4% (−2.0, +2.8) |
| 20 | 0.128 s | 0.494 s | 0.127 s | \+283.1% (+279.0, +287.3) **slower** | −0.7% (−3.6, +2.3) |

Every arm's output was the same bytes as the reference's.

### 2026-11-15: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.3.3** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.3.3>)

**`wikidata`**

| threads | 0.3.3 wall (median) | lbzip2 2.5 wall (median) | 0.3.2 wall (median) | lbzip2 2.5 against 0.3.3 | 0.3.2 against 0.3.3 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.384 s | 2.521 s | 0.398 s | \+553.2% (+543.6, +563.0) **slower** | \+4.3% (+1.3, +7.4) **slower** |
| 2 | 0.242 s | 1.339 s | 0.253 s | \+454.0% (+446.9, +461.2) **slower** | \+4.0% (+1.7, +6.4) **slower** |
| 4 | 0.151 s | 0.713 s | 0.160 s | \+377.5% (+370.1, +385.0) **slower** | \+7.0% (+5.0, +9.0) **slower** |
| 8 | 0.136 s | 0.514 s | 0.135 s | \+280.0% (+277.6, +282.4) **slower** | −0.0% (−1.0, +0.9) |
| 10 | 0.121 s | 0.505 s | 0.121 s | \+316.0% (+312.9, +319.0) **slower** | −0.3% (−1.1, +0.4) |
| 12 | 0.128 s | 0.508 s | 0.129 s | \+298.9% (+288.8, +309.3) **slower** | \+0.5% (−3.5, +4.6) |
| 16 | 0.129 s | 0.501 s | 0.129 s | \+284.7% (+276.5, +293.1) **slower** | −0.4% (−2.3, +1.5) |
| 20 | 0.129 s | 0.494 s | 0.130 s | \+280.3% (+273.1, +287.5) **slower** | −0.0% (−3.0, +3.0) |

Every arm's output was the same bytes as the reference's.

### 2026-11-15: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.3.2** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-15-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.3.2>)

**`wikidata`**

| threads | 0.3.2 wall (median) | lbzip2 2.5 wall (median) | 0.3.1 wall (median) | lbzip2 2.5 against 0.3.2 | 0.3.1 against 0.3.2 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.403 s | 2.520 s | 0.386 s | \+519.6% (+500.3, +539.6) **slower** | −4.5% (−7.7, −1.3) **faster** |
| 2 | 0.253 s | 1.331 s | 0.256 s | \+426.3% (+414.0, +439.0) **slower** | \+1.5% (−1.3, +4.4) |
| 4 | 0.160 s | 0.713 s | 0.163 s | \+348.0% (+340.6, +355.5) **slower** | \+2.7% (+0.9, +4.6) **slower** |
| 8 | 0.136 s | 0.513 s | 0.136 s | \+278.7% (+275.8, +281.6) **slower** | −0.2% (−1.2, +0.7) |
| 10 | 0.121 s | 0.505 s | 0.120 s | \+321.0% (+316.2, +325.9) **slower** | −0.5% (−1.9, +1.0) |
| 12 | 0.128 s | 0.514 s | 0.128 s | \+299.5% (+291.9, +307.4) **slower** | −0.6% (−2.3, +1.2) |
| 16 | 0.131 s | 0.501 s | 0.127 s | \+279.4% (+273.3, +285.5) **slower** | −4.0% (−7.1, −0.8) **faster** |
| 20 | 0.133 s | 0.493 s | 0.128 s | \+274.7% (+265.8, +283.9) **slower** | −4.2% (−6.7, −1.6) **faster** |

Every arm's output was the same bytes as the reference's.

### 2026-11-14: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.3.1** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.3.1>)

**`wikidata`**

| threads | 0.3.1 wall (median) | lbzip2 2.5 wall (median) | 0.3.0 wall (median) | lbzip2 2.5 against 0.3.1 | 0.3.0 against 0.3.1 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.388 s | 2.513 s | 0.416 s | \+534.1% (+509.5, +559.7) **slower** | \+5.1% (−1.0, +11.6) |
| 2 | 0.259 s | 1.335 s | 0.269 s | \+418.8% (+408.2, +429.6) **slower** | \+3.4% (+1.0, +5.9) **slower** |
| 4 | 0.164 s | 0.714 s | 0.173 s | \+332.3% (+323.9, +340.9) **slower** | \+4.2% (+2.2, +6.2) **slower** |
| 8 | 0.134 s | 0.514 s | 0.135 s | \+283.2% (+279.4, +286.9) **slower** | \+0.6% (−0.3, +1.6) |
| 10 | 0.120 s | 0.506 s | 0.120 s | \+321.2% (+318.1, +324.4) **slower** | −0.0% (−1.4, +1.3) |
| 12 | 0.126 s | 0.510 s | 0.130 s | \+307.8% (+298.2, +317.7) **slower** | \+2.4% (−0.4, +5.3) |
| 16 | 0.127 s | 0.501 s | 0.130 s | \+291.1% (+284.6, +297.7) **slower** | \+1.7% (−0.5, +3.9) |
| 20 | 0.128 s | 0.492 s | 0.130 s | \+273.5% (+260.3, +287.3) **slower** | −1.3% (−5.5, +3.1) |

Every arm's output was the same bytes as the reference's.

### 2026-11-14: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.3.0** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.3.0>)

**`wikidata`**

| threads | 0.3.0 wall (median) | lbzip2 2.5 wall (median) | 0.2.9 wall (median) | lbzip2 2.5 against 0.3.0 | 0.2.9 against 0.3.0 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.392 s | 2.514 s | 0.468 s | \+523.9% (+499.2, +549.6) **slower** | \+16.1% (+12.0, +20.4) **slower** |
| 2 | 0.266 s | 1.339 s | 0.274 s | \+405.2% (+399.1, +411.5) **slower** | \+3.4% (+2.2, +4.6) **slower** |
| 4 | 0.173 s | 0.714 s | 0.187 s | \+315.6% (+308.5, +322.9) **slower** | \+9.2% (+7.6, +10.7) **slower** |
| 8 | 0.135 s | 0.514 s | 0.135 s | \+280.9% (+277.3, +284.5) **slower** | −0.2% (−1.2, +0.9) |
| 10 | 0.122 s | 0.506 s | 0.122 s | \+317.1% (+312.6, +321.7) **slower** | −0.4% (−2.1, +1.4) |
| 12 | 0.130 s | 0.508 s | 0.127 s | \+291.4% (+285.6, +297.3) **slower** | −1.7% (−3.4, −0.0) **faster** |
| 16 | 0.131 s | 0.501 s | 0.129 s | \+283.0% (+276.3, +289.9) **slower** | −0.2% (−2.6, +2.2) |
| 20 | 0.129 s | 0.493 s | 0.127 s | \+280.2% (+269.9, +290.7) **slower** | −1.6% (−4.2, +1.1) |

Every arm's output was the same bytes as the reference's.

### 2026-11-10: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.2.9** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-10-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.2.9>)

**`wikidata`**

| threads | 0.2.9 wall (median) | lbzip2 2.5 wall (median) | 0.2.8 wall (median) | lbzip2 2.5 against 0.2.9 | 0.2.8 against 0.2.9 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.469 s | 2.516 s | 0.464 s | \+435.3% (+431.1, +439.5) **slower** | −0.9% (−1.7, −0.2) **faster** |
| 2 | 0.272 s | 1.339 s | 0.271 s | \+391.9% (+385.3, +398.7) **slower** | −0.2% (−2.0, +1.6) |
| 4 | 0.187 s | 0.714 s | 0.186 s | \+284.8% (+281.0, +288.6) **slower** | \+0.1% (−1.0, +1.2) |
| 8 | 0.135 s | 0.514 s | 0.155 s | \+279.4% (+275.7, +283.2) **slower** | \+14.7% (+13.4, +16.0) **slower** |
| 10 | 0.121 s | 0.506 s | 0.139 s | \+319.1% (+312.0, +326.3) **slower** | \+14.5% (+12.7, +16.4) **slower** |
| 12 | 0.129 s | 0.509 s | 0.143 s | \+296.5% (+291.5, +301.5) **slower** | \+11.1% (+9.4, +12.9) **slower** |
| 16 | 0.130 s | 0.501 s | 0.144 s | \+283.8% (+275.9, +291.9) **slower** | \+10.9% (+8.6, +13.3) **slower** |
| 20 | 0.128 s | 0.492 s | 0.141 s | \+286.1% (+280.3, +292.0) **slower** | \+10.2% (+7.5, +13.0) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-10: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.2.8** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-10-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.2.8>)

**`wikidata`**

| threads | 0.2.8 wall (median) | lbzip2 2.5 wall (median) | 0.2.7 wall (median) | lbzip2 2.5 against 0.2.8 | 0.2.7 against 0.2.8 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.468 s | 2.521 s | 0.526 s | \+436.4% (+432.7, +440.2) **slower** | \+12.9% (+11.1, +14.8) **slower** |
| 2 | 0.271 s | 1.331 s | 0.308 s | \+391.5% (+389.5, +393.5) **slower** | \+13.3% (+11.8, +14.8) **slower** |
| 4 | 0.187 s | 0.718 s | 0.201 s | \+282.7% (+277.9, +287.5) **slower** | \+7.0% (+5.3, +8.8) **slower** |
| 8 | 0.155 s | 0.515 s | 0.155 s | \+233.0% (+230.1, +235.8) **slower** | −0.3% (−1.4, +0.7) |
| 10 | 0.138 s | 0.515 s | 0.137 s | \+269.2% (+265.7, +272.8) **slower** | −0.7% (−1.5, +0.1) |
| 12 | 0.143 s | 0.508 s | 0.143 s | \+258.5% (+251.9, +265.3) **slower** | \+0.3% (−1.8, +2.4) |
| 16 | 0.145 s | 0.501 s | 0.142 s | \+244.5% (+234.1, +255.2) **slower** | −1.5% (−4.6, +1.8) |
| 20 | 0.147 s | 0.492 s | 0.142 s | \+233.4% (+221.4, +245.8) **slower** | −3.2% (−6.9, +0.7) |

Every arm's output was the same bytes as the reference's.

### 2026-11-10: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.2.7** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-10-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.2.7>)

**`wikidata`**

| threads | 0.2.7 wall (median) | lbzip2 2.5 wall (median) | 0.2.6 wall (median) | lbzip2 2.5 against 0.2.7 | 0.2.6 against 0.2.7 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.517 s | 2.503 s | 0.522 s | \+381.6% (+374.4, +388.9) **slower** | \+1.4% (−1.0, +3.8) |
| 2 | 0.302 s | 1.300 s | 0.301 s | \+332.5% (+327.4, +337.8) **slower** | −0.2% (−1.2, +0.9) |
| 4 | 0.204 s | 0.715 s | 0.208 s | \+250.5% (+248.1, +253.0) **slower** | \+1.3% (−0.3, +2.9) |
| 8 | 0.163 s | 0.525 s | 0.161 s | \+221.8% (+218.2, +225.4) **slower** | −1.2% (−2.7, +0.3) |
| 10 | 0.139 s | 0.519 s | 0.139 s | \+270.1% (+259.4, +281.1) **slower** | −1.6% (−4.5, +1.4) |
| 12 | 0.145 s | 0.510 s | 0.148 s | \+253.3% (+243.1, +263.9) **slower** | \+1.5% (−2.9, +6.0) |
| 16 | 0.148 s | 0.501 s | 0.144 s | \+239.9% (+231.6, +248.4) **slower** | −2.2% (−4.3, −0.1) **faster** |
| 20 | 0.143 s | 0.494 s | 0.144 s | \+244.5% (+239.8, +249.1) **slower** | \+0.3% (−2.2, +3.0) |

Every arm's output was the same bytes as the reference's.

### 2026-11-07: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.2.6** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-07-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.2.6>)

**`wikidata`**

| threads | 0.2.6 wall (median) | lbzip2 2.5 wall (median) | 0.2.5 wall (median) | lbzip2 2.5 against 0.2.6 | 0.2.5 against 0.2.6 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.524 s | 2.503 s | 0.516 s | \+376.7% (+371.5, +381.9) **slower** | −1.1% (−2.6, +0.5) |
| 2 | 0.300 s | 1.301 s | 0.302 s | \+334.7% (+329.6, +339.8) **slower** | \+0.5% (−0.8, +1.7) |
| 4 | 0.205 s | 0.715 s | 0.205 s | \+250.6% (+246.2, +255.1) **slower** | \+0.5% (−1.0, +1.9) |
| 8 | 0.161 s | 0.524 s | 0.161 s | \+224.3% (+222.2, +226.5) **slower** | −0.7% (−1.7, +0.4) |
| 10 | 0.140 s | 0.518 s | 0.149 s | \+262.1% (+243.4, +281.8) **slower** | \+3.7% (−1.6, +9.3) |
| 12 | 0.145 s | 0.509 s | 0.152 s | \+248.9% (+241.0, +256.9) **slower** | \+4.6% (+2.2, +7.0) **slower** |
| 16 | 0.146 s | 0.501 s | 0.153 s | \+241.3% (+235.0, +247.7) **slower** | \+6.1% (+2.9, +9.5) **slower** |
| 20 | 0.144 s | 0.493 s | 0.153 s | \+242.9% (+235.1, +250.9) **slower** | \+6.5% (+3.1, +10.1) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-06: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.2.5** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-06-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.2.5>)

**`wikidata`**

| threads | 0.2.5 wall (median) | lbzip2 2.5 wall (median) | 0.2.4 wall (median) | lbzip2 2.5 against 0.2.5 | 0.2.4 against 0.2.5 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.520 s | 2.504 s | 0.528 s | \+380.7% (+377.1, +384.4) **slower** | \+1.5% (−0.4, +3.4) |
| 2 | 0.299 s | 1.299 s | 0.299 s | \+334.9% (+330.5, +339.2) **slower** | −0.5% (−2.1, +1.1) |
| 4 | 0.206 s | 0.716 s | 0.205 s | \+246.9% (+243.1, +250.7) **slower** | −0.3% (−1.7, +1.2) |
| 8 | 0.161 s | 0.525 s | 0.162 s | \+225.5% (+223.0, +228.0) **slower** | \+0.8% (+0.0, +1.6) **slower** |
| 10 | 0.148 s | 0.519 s | 0.165 s | \+253.0% (+249.3, +256.8) **slower** | \+11.9% (+10.1, +13.8) **slower** |
| 12 | 0.153 s | 0.509 s | 0.165 s | \+234.7% (+227.2, +242.4) **slower** | \+8.7% (+6.0, +11.4) **slower** |
| 16 | 0.153 s | 0.501 s | 0.165 s | \+224.5% (+219.1, +230.1) **slower** | \+8.1% (+5.7, +10.5) **slower** |
| 20 | 0.154 s | 0.494 s | 0.166 s | \+219.0% (+214.3, +223.8) **slower** | \+8.2% (+5.8, +10.7) **slower** |

Every arm's output was the same bytes as the reference's.

### 2026-11-06: Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

10 cores, 20 threads · 10 paired rounds · the reference arm is **0.2.4** · [the records](<https://github.com/lmmx/mibz2/tree/master/bench/release-scaling/2026-11-06-intel-r-core-tm-i9-10900k-cpu-3-70ghz>)

**`wikidata`**

| threads | 0.2.4 wall (median) | lbzip2 2.5 wall (median) | 0.2.1 wall (median) | lbzip2 2.5 against 0.2.4 | 0.2.1 against 0.2.4 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.521 s | 2.502 s | 0.528 s | \+377.2% (+371.1, +383.5) **slower** | \+0.9% (−0.4, +2.2) |
| 2 | 0.296 s | 1.292 s | 0.327 s | \+334.0% (+328.8, +339.3) **slower** | \+10.1% (+8.8, +11.4) **slower** |
| 4 | 0.204 s | 0.715 s | 0.240 s | \+249.4% (+246.1, +252.7) **slower** | \+18.2% (+16.2, +20.3) **slower** |
| 8 | 0.161 s | 0.525 s | 0.167 s | \+225.4% (+222.3, +228.5) **slower** | \+3.5% (+3.0, +4.0) **slower** |
| 10 | 0.165 s | 0.518 s | 0.165 s | \+215.8% (+212.4, +219.2) **slower** | \+0.6% (−0.9, +2.2) |
| 12 | 0.164 s | 0.509 s | 0.169 s | \+210.8% (+208.2, +213.4) **slower** | \+3.1% (+1.3, +4.9) **slower** |
| 16 | 0.165 s | 0.501 s | 0.169 s | \+202.0% (+196.7, +207.4) **slower** | \+3.0% (+0.0, +6.0) **slower** |
| 20 | 0.166 s | 0.492 s | 0.169 s | \+196.1% (+190.4, +201.9) **slower** | \+2.1% (−0.5, +4.7) |

Every arm's output was the same bytes as the reference's.

## Whole-output decode\_parallel

`decode_parallel` decodes a whole `.bz2` held in memory into one output buffer. It is what Python's `mibz2.decompress` runs. Release scaling, above, does not time it, so changes to it are recorded here, from the same machine's release validation, and never mixed into the streaming reader's curves. Under **Release scaling → Whole-output `decode_parallel`**, the submenu brings together `Wikidata ×4` (`api_s` from 0.5.30, Unrestricted 10T/20T only — both capped at 10 production workers on this 10-core CPU — plus the separately measured Pinned sweep), `Wikidata ×1` (Process wall from 0.5.25 and `api_s` from 0.5.27), and the 0.5.26 in-binary A/B on `text` and `random`. Each multi-release combination defaults to **All releases** on shared axes; single-release mode keeps both releases' MB/s and the paired 95% interval. Timing boundaries are never blended.

From 0.5.27, each release's record comes from `just bench-release-decode-parallel`. That recipe runs the new release's and the last release's own `decode_parallel` from their own harness builds, beside the release-scaling run and with the same thread counts and rounds (release runbook §5). Process wall covers `decode_parallel` returning its buffer plus input reading and output verification hashing; `api_s` (available from 0.5.28 onward, covering 0.5.27–0.5.43) times the `decode_parallel` call alone.

**0.5.26's whole-output first-touch** writes ahead of the decoder into the output buffer, so the page faults of a fresh buffer are taken off the reader's path. On Wikidata at 8 to 20 threads, `decode_parallel` returns its 210 MB about 22% sooner than 0.5.25's assembly: 2.4 GB/s against 1.9 GB/s. On the much smaller text and random outputs (8 MB and 2 MB) it is up to about 3% slower at some thread counts, about half a millisecond per call. That loss failed the release gate and was admitted by the owner for the Wikidata gain ([decision](<https://github.com/lmmx/mibz2/blob/master/docs/journal/decisions.md>)).

This is an in-binary comparison, not two release builds. Both arms ran in one build of 0.5.26's source: the reference arm is 0.5.25's `decode_parallel` body, verbatim, and the other is 0.5.26's. The decoder under both is 0.5.26's, so only the output assembly differs. The records, with their raw samples and evidence checksum, are in [`bench/release-decode-parallel/`](<https://github.com/lmmx/mibz2/tree/master/bench/release-decode-parallel>).

### 0.5.43 against 0.5.42: whole-output `decode_parallel`, 2027-01-02, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.43's and 0.5.42's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.42 MB/s | 0.5.43 MB/s | 0.5.43 wall over 0.5.42 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 498 | 492 | −0.1% (−2.4, +2.3) | \+0.0 MiB |
| 2 | 1,224 | 1,226 | −0.3% (−1.3, +0.8) | −0.9 MiB |
| 4 | 1,856 | 1,852 | −0.5% (−2.2, +1.2) | −0.8 MiB |
| 8 | 2,578 | 2,571 | \+0.6% (−2.7, +4.0) | −0.5 MiB |
| 10 | 2,371 | 2,382 | −4.3% (−9.5, +1.2) | −0.2 MiB |
| 12 | 3,144 | 3,182 | −0.3% (−2.4, +1.8) | \+0.5 MiB |
| 16 | 3,184 | 3,132 | \+4.0% (−2.8, +11.2) | −0.2 MiB |
| 20 | 3,200 | 3,184 | \+3.0% (−3.9, +10.5) | −1.2 MiB |

### 0.5.42 against 0.5.41: whole-output `decode_parallel`, 2026-12-31, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.42's and 0.5.41's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.41 MB/s | 0.5.42 MB/s | 0.5.42 wall over 0.5.41 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 488 | 498 | −0.7% (−3.7, +2.3) | \+0.1 MiB |
| 2 | 1,222 | 1,230 | −0.2% (−1.9, +1.5) | −0.3 MiB |
| 4 | 1,867 | 1,893 | −0.8% (−2.7, +1.1) | \+1.0 MiB |
| 8 | 2,643 | 2,651 | −0.2% (−1.4, +1.1) | −1.4 MiB |
| 10 | 2,384 | 2,380 | −4.2% (−9.4, +1.3) | \+0.0 MiB |
| 12 | 3,170 | 3,224 | −1.6% (−2.1, −1.1) **faster** | \+0.2 MiB |
| 16 | 3,154 | 3,177 | −3.1% (−9.9, +4.3) | \+0.8 MiB |
| 20 | 3,199 | 3,202 | −0.6% (−1.5, +0.4) | \+0.9 MiB |

### 0.5.41 against 0.5.40: whole-output `decode_parallel`, 2026-12-30, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.41's and 0.5.40's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.40 MB/s | 0.5.41 MB/s | 0.5.41 wall over 0.5.40 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 497 | 492 | \+0.0% (−2.6, +2.7) | \+0.3 MiB |
| 2 | 1,207 | 1,206 | \+0.4% (−1.1, +2.0) | \+0.8 MiB |
| 4 | 1,833 | 1,806 | \+1.3% (−0.8, +3.4) | \+1.4 MiB |
| 8 | 2,602 | 2,546 | \+2.3% (+0.1, +4.6) **slower** | \+0.5 MiB |
| 10 | 2,335 | 2,331 | −0.5% (−5.7, +4.9) | \+0.4 MiB |
| 12 | 3,059 | 3,149 | −5.3% (−12.6, +2.5) | \+4.9 MiB |
| 16 | 3,072 | 3,125 | −2.0% (−4.2, +0.2) | \+5.3 MiB |
| 20 | 3,153 | 3,163 | −1.2% (−3.4, +1.0) | \+4.4 MiB |

### 0.5.40 against 0.5.39: whole-output `decode_parallel`, 2026-12-29, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.40's and 0.5.39's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.39 MB/s | 0.5.40 MB/s | 0.5.40 wall over 0.5.39 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 490 | 497 | −0.6% (−2.6, +1.4) | −0.1 MiB |
| 2 | 1,213 | 1,231 | −1.2% (−2.8, +0.5) | −0.8 MiB |
| 4 | 1,834 | 1,844 | −1.2% (−2.8, +0.4) | \+0.4 MiB |
| 8 | 2,560 | 2,595 | −1.4% (−3.6, +0.8) | −0.1 MiB |
| 10 | 2,348 | 2,360 | −1.8% (−7.7, +4.5) | −0.1 MiB |
| 12 | 2,954 | 3,144 | −6.1% (−7.2, −4.9) **faster** | −17.7 MiB |
| 16 | 2,981 | 3,128 | −4.6% (−6.5, −2.8) **faster** | −18.0 MiB |
| 20 | 2,939 | 3,079 | −4.8% (−5.8, −3.8) **faster** | −17.8 MiB |

### 0.5.39 against 0.5.38: whole-output `decode_parallel`, 2026-12-27, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.39's and 0.5.38's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.38 MB/s | 0.5.39 MB/s | 0.5.39 wall over 0.5.38 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 501 | 489 | \+2.0% (−0.2, +4.3) | \+0.1 MiB |
| 2 | 1,157 | 1,191 | −3.0% (−5.3, −0.6) **faster** | \+0.8 MiB |
| 4 | 1,775 | 1,841 | −3.7% (−5.8, −1.6) **faster** | \+1.1 MiB |
| 8 | 2,564 | 2,530 | \+1.0% (−0.7, +2.8) | \+2.2 MiB |
| 10 | 2,379 | 2,364 | −0.5% (−3.0, +2.0) | \+0.7 MiB |
| 12 | 2,956 | 2,896 | −2.4% (−9.7, +5.5) | \+0.5 MiB |
| 16 | 2,935 | 2,939 | −0.2% (−1.3, +0.8) | \+1.1 MiB |
| 20 | 2,925 | 2,917 | \+2.8% (−3.3, +9.3) | \+0.9 MiB |

### 0.5.38 against 0.5.37: whole-output `decode_parallel`, 2026-12-25, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.38's and 0.5.37's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.37 MB/s | 0.5.38 MB/s | 0.5.38 wall over 0.5.37 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 491 | 498 | −1.1% (−3.3, +1.2) | \+0.0 MiB |
| 2 | 1,152 | 1,164 | −1.1% (−3.3, +1.1) | −0.4 MiB |
| 4 | 1,761 | 1,768 | −0.9% (−2.8, +1.1) | −1.1 MiB |
| 8 | 2,486 | 2,496 | −1.2% (−3.3, +1.0) | \+0.1 MiB |
| 10 | 2,320 | 2,315 | −1.8% (−6.8, +3.4) | \+1.8 MiB |
| 12 | 2,779 | 2,877 | −4.3% (−5.9, −2.7) **faster** | \+3.4 MiB |
| 16 | 2,813 | 2,908 | −2.5% (−5.0, +0.0) | \+2.5 MiB |
| 20 | 2,813 | 2,892 | −3.0% (−5.7, −0.2) **faster** | \+2.6 MiB |

### 0.5.37 against 0.5.36: whole-output `decode_parallel`, 2026-12-25, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.37's and 0.5.36's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.36 MB/s | 0.5.37 MB/s | 0.5.37 wall over 0.5.36 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 465 | 463 | \+0.6% (−2.3, +3.7) | \+0.0 MiB |
| 2 | 781 | 1,139 | −31.4% (−32.9, −30.0) **faster** | −22.9 MiB |
| 4 | 1,758 | 1,750 | \+0.4% (−1.7, +2.5) | \+0.9 MiB |
| 8 | 2,499 | 2,456 | \+0.9% (−0.9, +2.8) | \+0.8 MiB |
| 10 | 2,460 | 2,293 | \+5.5% (+1.7, +9.4) **slower** | −2.8 MiB |
| 12 | 2,796 | 2,796 | \+2.7% (−4.0, +9.7) | \+0.2 MiB |
| 16 | 2,805 | 2,802 | −0.8% (−2.5, +0.9) | −0.1 MiB |
| 20 | 2,779 | 2,807 | −0.9% (−2.6, +0.8) | −0.4 MiB |

### 0.5.36 against 0.5.35: whole-output `decode_parallel`, 2026-12-24, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.36's and 0.5.35's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.35 MB/s | 0.5.36 MB/s | 0.5.36 wall over 0.5.35 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 492 | 489 | \+0.3% (−1.6, +2.3) | −0.1 MiB |
| 2 | 794 | 795 | \+0.1% (−1.2, +1.4) | \+0.1 MiB |
| 4 | 1,744 | 1,759 | −1.2% (−3.1, +0.6) | \+0.4 MiB |
| 8 | 2,498 | 2,513 | \+1.0% (−0.9, +2.9) | \+0.9 MiB |
| 10 | 2,537 | 2,464 | \+2.0% (−2.3, +6.4) | \+1.9 MiB |
| 12 | 2,809 | 2,838 | −0.7% (−2.0, +0.5) | −0.3 MiB |
| 16 | 2,813 | 2,826 | −1.2% (−3.2, +0.7) | −1.2 MiB |
| 20 | 2,779 | 2,805 | −0.1% (−1.6, +1.5) | −0.1 MiB |

### 0.5.35 against 0.5.34: whole-output `decode_parallel`, 2026-12-22, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.35's and 0.5.34's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.34 MB/s | 0.5.35 MB/s | 0.5.35 wall over 0.5.34 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 493 | 491 | −0.8% (−3.8, +2.2) | \+0.0 MiB |
| 2 | 796 | 790 | \+0.2% (−1.4, +1.8) | \+1.2 MiB |
| 4 | 1,666 | 1,767 | −5.5% (−7.2, −3.8) **faster** | −0.7 MiB |
| 8 | 2,391 | 2,479 | −3.7% (−6.0, −1.5) **faster** | \+0.4 MiB |
| 10 | 2,440 | 2,479 | −3.3% (−6.0, −0.5) **faster** | \+0.4 MiB |
| 12 | 2,748 | 2,843 | −2.4% (−4.1, −0.7) **faster** | −0.1 MiB |
| 16 | 2,759 | 2,826 | −2.1% (−4.0, −0.1) **faster** | \+0.4 MiB |
| 20 | 2,772 | 2,792 | −1.6% (−3.2, +0.0) | −0.5 MiB |

### 0.5.34 against 0.5.33: whole-output `decode_parallel`, 2026-12-21, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.34's and 0.5.33's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.33 MB/s | 0.5.34 MB/s | 0.5.34 wall over 0.5.33 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 492 | 493 | −0.0% (−1.8, +1.7) | −0.6 MiB |
| 2 | 808 | 802 | \+0.6% (−1.7, +3.0) | −0.8 MiB |
| 4 | 1,661 | 1,682 | −1.3% (−2.6, +0.1) | −0.8 MiB |
| 8 | 2,391 | 2,437 | −1.3% (−4.1, +1.6) | −0.2 MiB |
| 10 | 2,366 | 2,394 | −2.1% (−4.4, +0.2) | \+0.2 MiB |
| 12 | 2,665 | 2,743 | −2.8% (−4.6, −1.0) **faster** | \+0.4 MiB |
| 16 | 2,654 | 2,727 | −3.0% (−6.2, +0.3) | \+0.1 MiB |
| 20 | 2,656 | 2,697 | −1.6% (−4.2, +1.0) | −0.5 MiB |

### 0.5.33 against 0.5.32: whole-output `decode_parallel`, 2026-12-17, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.33's and 0.5.32's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.32 MB/s | 0.5.33 MB/s | 0.5.33 wall over 0.5.32 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 494 | 497 | \+0.5% (−1.7, +2.7) | \+0.1 MiB |
| 2 | 814 | 803 | \+1.8% (+0.7, +3.0) **slower** | \+3.7 MiB |
| 4 | 1,686 | 1,682 | \+0.9% (−1.0, +2.8) | −1.2 MiB |
| 8 | 2,395 | 2,402 | −0.5% (−2.2, +1.2) | −0.1 MiB |
| 10 | 2,401 | 2,430 | −0.2% (−2.3, +2.0) | \+0.6 MiB |
| 12 | 2,570 | 2,750 | −5.8% (−7.8, −3.8) **faster** | −9.5 MiB |
| 16 | 2,578 | 2,723 | −5.8% (−7.3, −4.2) **faster** | −7.6 MiB |
| 20 | 2,546 | 2,695 | −6.5% (−8.7, −4.2) **faster** | −10.2 MiB |

### 0.5.32 against 0.5.31: whole-output `decode_parallel`, 2026-12-17, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.32's and 0.5.31's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.31 MB/s | 0.5.32 MB/s | 0.5.32 wall over 0.5.31 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 496 | 494 | \+1.8% (−1.1, +4.8) | \+0.1 MiB |
| 2 | 802 | 800 | \+0.2% (−1.4, +2.0) | −0.4 MiB |
| 4 | 1,641 | 1,694 | −3.7% (−5.3, −2.0) **faster** | −0.4 MiB |
| 8 | 2,380 | 2,422 | −1.3% (−3.5, +1.0) | \+0.9 MiB |
| 10 | 2,363 | 2,392 | −3.2% (−7.0, +0.8) | −0.3 MiB |
| 12 | 2,491 | 2,584 | −3.6% (−5.5, −1.7) **faster** | \+1.7 MiB |
| 16 | 2,485 | 2,584 | −4.4% (−5.9, −2.8) **faster** | \+0.1 MiB |
| 20 | 2,461 | 2,554 | −4.2% (−5.9, −2.5) **faster** | \+2.3 MiB |

### 0.5.31 against 0.5.30: whole-output `decode_parallel`, 2026-12-16, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.31's and 0.5.30's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.30 MB/s | 0.5.31 MB/s | 0.5.31 wall over 0.5.30 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 485 | 464 | \+2.2% (−0.4, +4.8) | \+0.4 MiB |
| 2 | 792 | 788 | −0.6% (−2.3, +1.2) | \+0.1 MiB |
| 4 | 1,586 | 1,628 | −2.5% (−3.7, −1.2) **faster** | \+0.0 MiB |
| 8 | 2,351 | 2,311 | \+1.4% (−0.8, +3.8) | \+0.9 MiB |
| 10 | 2,330 | 2,321 | \+0.4% (−2.2, +3.0) | −2.3 MiB |
| 12 | 2,368 | 2,420 | \+0.7% (−5.4, +7.1) | \+17.2 MiB |
| 16 | 2,413 | 2,423 | −0.7% (−1.6, +0.1) | \+21.7 MiB |
| 20 | 2,424 | 2,430 | −0.3% (−2.0, +1.4) | \+18.0 MiB |

### 0.5.30 against 0.5.29: whole-output `decode_parallel`, 2026-12-15, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.30's and 0.5.29's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.29 MB/s | 0.5.30 MB/s | 0.5.30 wall over 0.5.29 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 495 | 486 | \+3.1% (+0.2, +6.0) **slower** | \+0.0 MiB |
| 2 | 796 | 791 | \+0.9% (−1.2, +3.0) | \+0.6 MiB |
| 4 | 1,621 | 1,612 | −0.1% (−2.0, +1.8) | −1.0 MiB |
| 8 | 2,351 | 2,306 | \+1.3% (−0.4, +3.0) | \+0.8 MiB |
| 10 | 2,383 | 2,351 | \+1.5% (−0.6, +3.6) | \+0.4 MiB |
| 12 | 2,443 | 2,433 | \+1.2% (−1.8, +4.2) | −1.5 MiB |
| 16 | 2,433 | 2,461 | −1.2% (−2.3, −0.0) **faster** | \+0.3 MiB |
| 20 | 2,417 | 2,430 | \+0.6% (−2.1, +3.4) | \+0.1 MiB |

### 0.5.29 against 0.5.28: whole-output `decode_parallel`, 2026-12-16, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.29's and 0.5.28's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.28 MB/s | 0.5.29 MB/s | 0.5.29 wall over 0.5.28 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 489 | 493 | −1.9% (−4.4, +0.6) | −0.3 MiB |
| 2 | 781 | 802 | −1.6% (−3.3, +0.1) | \+0.1 MiB |
| 4 | 1,605 | 1,619 | −0.9% (−2.6, +0.8) | \+0.0 MiB |
| 8 | 2,327 | 2,356 | −0.8% (−3.3, +1.8) | −1.7 MiB |
| 10 | 2,354 | 2,348 | −0.2% (−1.9, +1.6) | −0.5 MiB |
| 12 | 2,424 | 2,434 | −1.2% (−2.8, +0.4) | −0.4 MiB |
| 16 | 2,362 | 2,444 | −2.2% (−4.1, −0.2) **faster** | −2.9 MiB |
| 20 | 2,398 | 2,448 | −2.5% (−4.0, −0.9) **faster** | −2.8 MiB |

### 0.5.28 against 0.5.27: whole-output `decode_parallel`, 2026-12-15, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.28's and 0.5.27's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.27 MB/s | 0.5.28 MB/s | 0.5.28 wall over 0.5.27 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 496 | 494 | \+0.8% (−1.0, +2.6) | \+0.1 MiB |
| 2 | 794 | 798 | −0.1% (−2.6, +2.5) | −0.8 MiB |
| 4 | 1,579 | 1,586 | −0.3% (−2.4, +1.9) | \+1.3 MiB |
| 8 | 2,308 | 2,324 | −1.0% (−3.0, +1.1) | −0.2 MiB |
| 10 | 2,342 | 2,279 | \+2.6% (+0.5, +4.8) **slower** | \+3.2 MiB |
| 12 | 2,372 | 2,366 | \+0.0% (−1.0, +1.0) | −2.0 MiB |
| 16 | 2,380 | 2,374 | \+1.0% (−0.6, +2.6) | −0.2 MiB |
| 20 | 2,368 | 2,367 | \+0.6% (−1.3, +2.4) | \+0.4 MiB |

### 0.5.27 against 0.5.26: whole-output `decode_parallel`, 2026-12-14, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress). Two release builds: 0.5.27's and 0.5.26's own decode\_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode\_parallel returning its buffer and the harness hashing it, in both arms alike.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.26 MB/s | 0.5.27 MB/s | 0.5.27 wall over 0.5.26 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 492 | 493 | \+0.2% (−1.7, +2.2) | −1.0 MiB |
| 2 | 794 | 782 | \+0.6% (−2.2, +3.5) | \+0.2 MiB |
| 4 | 1,647 | 1,600 | \+1.4% (−1.0, +3.8) | −1.1 MiB |
| 8 | 2,249 | 2,282 | −1.7% (−3.7, +0.4) | \+1.7 MiB |
| 10 | 2,071 | 2,306 | −6.8% (−9.6, −3.9) **faster** | \+3.6 MiB |
| 12 | 2,159 | 2,404 | −9.9% (−11.9, −7.8) **faster** | \+6.9 MiB |
| 16 | 2,143 | 2,383 | −10.0% (−12.1, −7.8) **faster** | \+5.0 MiB |
| 20 | 2,154 | 2,366 | −10.2% (−11.9, −8.5) **faster** | \+5.7 MiB |

### 0.5.26 against 0.5.25: whole-output `decode_parallel`, 2026-12-14, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz

Whole-output decode\_parallel (Python mibz2.decompress), unpinned. An in-binary A/B: both arms run in one ab built at 0.5.26's pin 87364978, whose src the release matches byte for byte, so the decoder under both is 0.5.26's and only the output assembly differs. These are not two release builds. Evidence: `bench-release-0526-decode-parallel-i9/20261214T120933Z-37affa439f22-batch-0001.tar.gz` (sha256 `2027a69e50df…`), scored by `research/composition-probes/release-0526-decode-parallel/score.py`; its frozen verdict: FAIL (text 2/12/20T), admitted by owner exception \#3336.

**wikidata** (209,700,196 bytes of output)

| threads | 0.5.25 MB/s | 0.5.26 MB/s | 0.5.26 wall over 0.5.25 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 1,031 | 1,033 | \+0.9% (−1.0, +2.8) | \+2.6 MiB |
| 4 | 2,124 | 2,227 | −4.1% (−5.5, −2.7) **faster** | \+1.6 MiB |
| 8 | 1,866 | 2,417 | −22.0% (−23.7, −20.2) **faster** | −0.2 MiB |
| 10 | 1,861 | 2,409 | −21.5% (−23.8, −19.2) **faster** | −0.6 MiB |
| 12 | 1,875 | 2,440 | −22.8% (−24.8, −20.7) **faster** | −0.3 MiB |
| 20 | 1,875 | 2,419 | −21.7% (−23.5, −19.8) **faster** | \+0.1 MiB |

**text** (7,937,675 bytes of output)

| threads | 0.5.25 MB/s | 0.5.26 MB/s | 0.5.26 wall over 0.5.25 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 447 | 434 | \+3.2% (+0.9, +5.6) **slower** | \+2.4 MiB |
| 4 | 464 | 460 | −0.5% (−2.1, +1.1) | \+0.2 MiB |
| 8 | 452 | 447 | \+1.7% (−0.2, +3.6) | \+3.1 MiB |
| 10 | 446 | 437 | \+2.6% (−0.0, +5.4) | \+2.9 MiB |
| 12 | 448 | 442 | \+1.4% (+0.1, +2.6) **slower** | \+2.6 MiB |
| 20 | 450 | 438 | \+3.3% (+0.4, +6.2) **slower** | \+3.1 MiB |

**random** (2,000,000 bytes of output)

| threads | 0.5.25 MB/s | 0.5.26 MB/s | 0.5.26 wall over 0.5.25 (95% interval) | peak memory |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 116 | 114 | \+1.5% (+0.3, +2.7) **slower** | \+3.1 MiB |
| 4 | 105 | 103 | \+1.7% (+0.4, +3.0) **slower** | \+2.9 MiB |
| 8 | 103 | 103 | \+0.9% (−0.0, +1.8) | \+3.1 MiB |
| 10 | 104 | 102 | \+2.0% (+1.0, +3.1) **slower** | \+2.9 MiB |
| 12 | 105 | 103 | \+2.4% (+1.2, +3.6) **slower** | \+2.8 MiB |
| 20 | 104 | 102 | \+2.3% (+0.9, +3.7) **slower** | \+2.8 MiB |

## The in-memory reader

[`BzReader::parallel_in_memory`](<https://github.com/lmmx/mibz2/pull/3364>), new in 0.5.27, reads a `.bz2` held whole in memory. Under **Release scaling → In-memory reader**, the view defaults to **All releases** (`0.5.27`–`0.5.43`) on shared axes with **In-memory, lent** selected, and lets you switch among all four reader/delivery variants:

- **All releases overlay.** Select **In-memory, lent** (default), **In-memory, Read**, **`BzReader::parallel`, lent**, or **`BzReader::parallel`, Read** in absolute MB/s or relative to 0.5.27. Point details include each build's within-build paired 95% interval against `BzReader::parallel` for the in-memory arms.
- **Individual-release comparison.** Choosing a release (or the research screen) shows all four arms together — `Read` (dashed) and `fill_buf` lent (solid) — with paired lent and `Read` 95% intervals below.
- **Corpora and research screen.** **Wikidata ×1** (210 MB) and **Wikidata ×4** (838.8 MB) have full release runs from 0.5.27–0.5.43. The frozen 0.5.27 research screen (`bench-pool-lent-bzreader`, pin `c1e36815`, unpinned, hashing outside clock) is kept separately labelled and never blended into release curves; **Text** has only that historical research screen (10 and 20 threads).
- **What a time covers.** Building the reader over input already in memory, decoding, and delivering every byte: in a release run, ab's `last_byte_s − read_s`, every byte hashed as it is delivered; in the frozen research screen, to the last byte after the reader is dropped, with hashing outside the clock.
- **Where the gain is.** Where the in-memory reader runs the whole-block pool depends on the release. Up to 0.5.33 that is ten or more unpinned threads. 0.5.34 adds 8 or more unpinned threads, and one CPU a core from 6 cores. 0.5.36 adds one CPU a core from 1 to 5 threads, and 2 or 3 unpinned threads. Elsewhere it is `BzReader::parallel`, and its curves meet the reference's.

The first record is the frozen research screen that qualified the reader, at the pin 0.5.27 shipped; each release from 0.5.27 on adds a release run (`just bench-release-in-memory`, RELEASING §5). These figures are never combined with the streaming reader's or `decode_parallel`'s. The records are in [`bench/release-in-memory/`](<https://github.com/lmmx/mibz2/tree/master/bench/release-in-memory>).

### 0.5.43: the public in-memory reader, 2027-01-02, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.43), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,078 | 1,051 | 614 | 612 | −41.5% (−44.1, −38.8) **faster** | −41.8% (−45.4, −38.0) **faster** |
| 2 | 2,069 | 2,012 | 1,872 | 1,879 | −6.4% (−7.5, −5.3) **faster** | −9.1% (−10.6, −7.5) **faster** |
| 4 | 4,369 | 4,252 | 3,420 | 3,384 | −21.1% (−23.2, −18.8) **faster** | −22.2% (−23.1, −21.4) **faster** |
| 8 | 6,537 | 6,335 | 5,447 | 5,371 | −15.1% (−16.5, −13.7) **faster** | −16.8% (−17.8, −15.8) **faster** |
| 10 | 7,113 | 6,135 | 5,514 | 5,552 | −10.4% (−11.2, −9.6) **faster** | −22.0% (−23.3, −20.8) **faster** |
| 12 | 6,991 | 5,939 | 5,491 | 5,435 | −13.3% (−18.7, −7.5) **faster** | −21.3% (−22.4, −20.1) **faster** |
| 16 | 6,690 | 6,132 | 5,419 | 5,397 | −13.8% (−18.3, −9.1) **faster** | −16.9% (−24.2, −8.9) **faster** |
| 20 | 6,861 | 6,048 | 5,456 | 5,297 | −16.1% (−20.6, −11.3) **faster** | −21.0% (−23.5, −18.3) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,096 | 1,064 | 643 | 627 | −41.2% (−41.6, −40.8) **faster** | −40.8% (−43.3, −38.3) **faster** |
| 2 | 2,147 | 2,061 | 1,958 | 1,922 | −7.0% (−7.7, −6.3) **faster** | −8.6% (−9.4, −7.8) **faster** |
| 4 | 4,670 | 4,542 | 3,619 | 3,615 | −20.6% (−21.6, −19.6) **faster** | −22.9% (−23.7, −22.0) **faster** |
| 8 | 7,205 | 6,949 | 6,012 | 5,981 | −14.2% (−14.7, −13.6) **faster** | −16.9% (−17.5, −16.2) **faster** |
| 10 | 7,972 | 6,826 | 6,062 | 6,051 | −11.3% (−12.2, −10.5) **faster** | −23.9% (−24.5, −23.2) **faster** |
| 12 | 7,893 | 6,741 | 6,042 | 6,029 | −11.6% (−14.1, −9.1) **faster** | −23.1% (−25.2, −21.0) **faster** |
| 16 | 7,644 | 6,853 | 6,029 | 6,001 | −14.4% (−18.0, −10.7) **faster** | −24.4% (−28.1, −20.6) **faster** |
| 20 | 7,804 | 6,825 | 6,010 | 5,986 | −15.2% (−19.0, −11.2) **faster** | −22.7% (−26.2, −19.0) **faster** |

### 0.5.42: the public in-memory reader, 2026-12-31, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.42), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,074 | 1,054 | 610 | 609 | −43.0% (−44.5, −41.5) **faster** | −43.5% (−44.5, −42.6) **faster** |
| 2 | 2,057 | 2,001 | 1,929 | 1,832 | −8.2% (−9.7, −6.6) **faster** | −4.5% (−10.3, +1.7) |
| 4 | 3,757 | 3,638 | 3,388 | 3,418 | −6.9% (−8.2, −5.5) **faster** | −9.5% (−10.7, −8.2) **faster** |
| 8 | 6,424 | 6,178 | 5,477 | 5,364 | −13.4% (−14.6, −12.2) **faster** | −12.3% (−17.3, −7.1) **faster** |
| 10 | 7,040 | 6,154 | 5,507 | 5,511 | −10.8% (−11.9, −9.7) **faster** | −19.8% (−25.4, −13.8) **faster** |
| 12 | 6,942 | 6,161 | 5,412 | 5,454 | −10.7% (−12.5, −8.8) **faster** | −22.6% (−25.7, −19.5) **faster** |
| 16 | 6,802 | 6,281 | 5,404 | 5,380 | −16.0% (−20.2, −11.5) **faster** | −18.7% (−21.5, −15.8) **faster** |
| 20 | 6,868 | 6,016 | 5,405 | 5,375 | −10.5% (−13.7, −7.2) **faster** | −22.7% (−26.7, −18.4) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,092 | 1,065 | 643 | 631 | −40.8% (−41.4, −40.3) **faster** | −41.4% (−41.9, −40.8) **faster** |
| 2 | 2,138 | 2,077 | 1,970 | 1,917 | −7.6% (−8.5, −6.8) **faster** | −7.6% (−8.5, −6.7) **faster** |
| 4 | 3,967 | 3,871 | 3,635 | 3,618 | −6.5% (−7.5, −5.4) **faster** | −8.1% (−9.2, −7.0) **faster** |
| 8 | 7,220 | 6,960 | 5,980 | 5,940 | −14.8% (−15.4, −14.2) **faster** | −17.3% (−17.8, −16.8) **faster** |
| 10 | 7,936 | 6,775 | 6,048 | 6,032 | −11.7% (−12.8, −10.5) **faster** | −24.0% (−24.3, −23.6) **faster** |
| 12 | 7,596 | 6,979 | 6,014 | 5,998 | −12.3% (−15.1, −9.4) **faster** | −21.7% (−23.4, −20.0) **faster** |
| 16 | 7,956 | 7,009 | 5,988 | 5,974 | −16.1% (−20.4, −11.6) **faster** | −24.1% (−26.5, −21.5) **faster** |
| 20 | 7,617 | 6,907 | 5,989 | 5,984 | −16.5% (−20.6, −12.1) **faster** | −23.7% (−27.4, −19.9) **faster** |

### 0.5.41: the public in-memory reader, 2026-12-30, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.41), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,070 | 1,036 | 604 | 560 | −44.7% (−46.1, −43.3) **faster** | −43.8% (−45.5, −42.1) **faster** |
| 2 | 2,062 | 2,001 | 1,872 | 1,823 | −9.1% (−11.1, −7.0) **faster** | −7.1% (−12.5, −1.2) **faster** |
| 4 | 3,733 | 3,634 | 3,414 | 3,344 | −8.2% (−9.8, −6.6) **faster** | −9.0% (−10.8, −7.2) **faster** |
| 8 | 6,409 | 6,226 | 5,432 | 5,374 | −14.1% (−15.8, −12.3) **faster** | −15.3% (−16.0, −14.5) **faster** |
| 10 | 6,914 | 6,142 | 5,521 | 5,497 | −10.5% (−12.0, −8.8) **faster** | −20.4% (−21.4, −19.4) **faster** |
| 12 | 6,877 | 6,087 | 5,448 | 5,418 | −10.5% (−12.2, −8.8) **faster** | −21.8% (−24.5, −18.9) **faster** |
| 16 | 6,867 | 6,143 | 5,379 | 5,306 | −14.3% (−18.5, −9.9) **faster** | −22.1% (−25.2, −18.9) **faster** |
| 20 | 6,835 | 6,183 | 5,366 | 5,421 | −12.7% (−14.5, −10.9) **faster** | −21.4% (−24.3, −18.3) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,096 | 1,061 | 637 | 631 | −40.8% (−41.5, −40.0) **faster** | −42.2% (−43.4, −40.9) **faster** |
| 2 | 2,145 | 2,063 | 1,962 | 1,915 | −7.5% (−9.0, −6.0) **faster** | −7.6% (−10.1, −5.1) **faster** |
| 4 | 3,941 | 3,829 | 3,554 | 3,568 | −6.8% (−8.7, −4.8) **faster** | −8.8% (−11.0, −6.5) **faster** |
| 8 | 7,185 | 6,914 | 5,982 | 5,922 | −14.1% (−14.7, −13.4) **faster** | −16.6% (−17.2, −15.9) **faster** |
| 10 | 7,940 | 6,917 | 6,049 | 6,040 | −12.4% (−13.2, −11.7) **faster** | −23.4% (−24.6, −22.2) **faster** |
| 12 | 7,847 | 6,794 | 6,009 | 5,986 | −12.0% (−13.9, −10.2) **faster** | −22.6% (−23.9, −21.2) **faster** |
| 16 | 7,509 | 6,948 | 5,664 | 5,933 | −19.4% (−24.0, −14.5) **faster** | −26.1% (−30.7, −21.3) **faster** |
| 20 | 7,657 | 6,920 | 5,950 | 5,914 | −19.7% (−24.8, −14.3) **faster** | −24.0% (−27.3, −20.6) **faster** |

### 0.5.40: the public in-memory reader, 2026-12-29, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.40), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,065 | 1,033 | 608 | 597 | −42.9% (−44.7, −41.1) **faster** | −43.1% (−44.5, −41.6) **faster** |
| 2 | 2,061 | 1,986 | 1,898 | 1,860 | −6.7% (−9.3, −3.9) **faster** | −8.0% (−8.9, −7.1) **faster** |
| 4 | 3,748 | 3,669 | 3,405 | 3,413 | −7.2% (−8.6, −5.8) **faster** | −9.4% (−10.8, −8.0) **faster** |
| 8 | 6,489 | 6,227 | 5,487 | 5,432 | −13.3% (−15.2, −11.5) **faster** | −15.9% (−17.0, −14.7) **faster** |
| 10 | 6,960 | 6,070 | 5,535 | 5,486 | −14.0% (−19.9, −7.6) **faster** | −20.9% (−21.9, −19.8) **faster** |
| 12 | 6,905 | 6,074 | 5,468 | 5,448 | −10.2% (−12.4, −7.8) **faster** | −20.4% (−22.9, −17.9) **faster** |
| 16 | 6,990 | 6,096 | 5,393 | 5,344 | −10.6% (−13.6, −7.5) **faster** | −22.4% (−24.4, −20.4) **faster** |
| 20 | 6,666 | 6,191 | 5,387 | 5,361 | −12.3% (−15.3, −9.3) **faster** | −18.8% (−23.0, −14.5) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,090 | 1,058 | 644 | 626 | −41.1% (−41.9, −40.2) **faster** | −41.1% (−41.5, −40.7) **faster** |
| 2 | 2,112 | 2,053 | 1,956 | 1,907 | −7.0% (−7.9, −6.2) **faster** | −6.9% (−8.1, −5.7) **faster** |
| 4 | 3,923 | 3,822 | 3,637 | 3,572 | −6.4% (−7.3, −5.5) **faster** | −7.6% (−8.5, −6.7) **faster** |
| 8 | 7,200 | 6,933 | 5,997 | 5,946 | −14.3% (−14.9, −13.6) **faster** | −16.7% (−17.2, −16.1) **faster** |
| 10 | 7,928 | 6,868 | 6,051 | 6,038 | −12.0% (−12.6, −11.5) **faster** | −23.8% (−24.2, −23.5) **faster** |
| 12 | 7,556 | 6,949 | 6,012 | 6,001 | −14.1% (−17.2, −10.8) **faster** | −21.1% (−25.4, −16.6) **faster** |
| 16 | 7,709 | 6,912 | 5,993 | 5,946 | −15.6% (−18.8, −12.2) **faster** | −25.2% (−28.9, −21.2) **faster** |
| 20 | 7,704 | 6,882 | 5,950 | 5,973 | −18.4% (−24.3, −12.0) **faster** | −24.8% (−28.2, −21.2) **faster** |

### 0.5.39: the public in-memory reader, 2026-12-27, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.39), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,068 | 1,037 | 590 | 581 | −43.9% (−45.9, −41.7) **faster** | −43.8% (−46.1, −41.4) **faster** |
| 2 | 2,068 | 1,993 | 1,890 | 1,814 | −8.8% (−11.4, −6.1) **faster** | −8.8% (−10.6, −6.9) **faster** |
| 4 | 3,727 | 3,612 | 3,373 | 3,342 | −9.9% (−13.4, −6.3) **faster** | −9.3% (−11.5, −7.1) **faster** |
| 8 | 6,445 | 6,132 | 5,401 | 5,379 | −12.9% (−14.1, −11.7) **faster** | −14.6% (−19.3, −9.7) **faster** |
| 10 | 6,950 | 6,189 | 5,510 | 5,494 | −11.5% (−12.3, −10.8) **faster** | −19.3% (−24.8, −13.4) **faster** |
| 12 | 6,710 | 6,143 | 5,429 | 5,454 | −9.9% (−12.3, −7.4) **faster** | −22.7% (−28.5, −16.4) **faster** |
| 16 | 6,892 | 6,129 | 5,401 | 5,326 | −13.2% (−15.4, −11.0) **faster** | −23.3% (−26.9, −19.6) **faster** |
| 20 | 6,842 | 6,133 | 5,352 | 5,337 | −12.2% (−14.1, −10.2) **faster** | −21.6% (−24.1, −19.1) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,091 | 1,056 | 647 | 630 | −40.7% (−41.3, −40.1) **faster** | −41.4% (−42.5, −40.2) **faster** |
| 2 | 2,114 | 2,050 | 1,957 | 1,901 | −7.3% (−9.0, −5.6) **faster** | −8.0% (−9.5, −6.5) **faster** |
| 4 | 3,871 | 3,838 | 3,627 | 3,596 | −6.7% (−8.1, −5.3) **faster** | −6.9% (−8.6, −5.0) **faster** |
| 8 | 7,163 | 6,897 | 5,987 | 5,941 | −13.9% (−14.9, −12.8) **faster** | −16.0% (−17.0, −15.0) **faster** |
| 10 | 7,887 | 6,840 | 6,043 | 6,027 | −12.1% (−12.9, −11.3) **faster** | −23.6% (−24.2, −23.1) **faster** |
| 12 | 7,728 | 6,928 | 5,998 | 5,978 | −14.6% (−17.4, −11.6) **faster** | −21.4% (−23.9, −18.8) **faster** |
| 16 | 7,828 | 6,906 | 5,985 | 5,953 | −17.8% (−22.9, −12.4) **faster** | −21.8% (−24.4, −19.0) **faster** |
| 20 | 7,532 | 6,824 | 5,964 | 5,943 | −19.8% (−25.9, −13.1) **faster** | −23.5% (−28.0, −18.7) **faster** |

### 0.5.38: the public in-memory reader, 2026-12-25, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.38), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,005 | 968 | 625 | 611 | −37.9% (−39.4, −36.4) **faster** | −38.7% (−40.5, −36.7) **faster** |
| 2 | 1,913 | 1,860 | 1,774 | 1,693 | −7.7% (−9.7, −5.8) **faster** | −7.9% (−9.4, −6.4) **faster** |
| 4 | 3,523 | 3,423 | 3,098 | 3,105 | −9.9% (−11.8, −7.9) **faster** | −12.2% (−13.2, −11.1) **faster** |
| 8 | 6,194 | 6,008 | 5,483 | 5,297 | −11.7% (−12.8, −10.6) **faster** | −12.0% (−13.1, −10.8) **faster** |
| 10 | 6,907 | 6,322 | 5,488 | 5,437 | −11.7% (−16.6, −6.4) **faster** | −20.6% (−21.5, −19.7) **faster** |
| 12 | 6,855 | 6,190 | 5,453 | 5,438 | −12.0% (−13.8, −10.2) **faster** | −19.5% (−21.5, −17.4) **faster** |
| 16 | 6,870 | 6,096 | 5,407 | 5,406 | −12.9% (−16.0, −9.6) **faster** | −19.8% (−22.5, −17.1) **faster** |
| 20 | 6,758 | 6,288 | 5,429 | 5,259 | −19.3% (−23.9, −14.4) **faster** | −18.0% (−21.4, −14.3) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,012 | 986 | 639 | 631 | −36.1% (−36.9, −35.4) **faster** | −36.9% (−37.4, −36.3) **faster** |
| 2 | 1,977 | 1,922 | 1,831 | 1,781 | −7.3% (−8.1, −6.6) **faster** | −7.0% (−8.0, −5.9) **faster** |
| 4 | 3,670 | 3,576 | 3,316 | 3,271 | −8.5% (−9.3, −7.7) **faster** | −9.7% (−10.6, −8.7) **faster** |
| 8 | 6,751 | 6,590 | 5,948 | 5,916 | −10.2% (−10.7, −9.7) **faster** | −11.7% (−12.5, −10.8) **faster** |
| 10 | 7,762 | 7,208 | 6,049 | 6,026 | −16.3% (−17.3, −15.3) **faster** | −22.1% (−22.5, −21.8) **faster** |
| 12 | 7,715 | 7,021 | 6,015 | 5,967 | −14.2% (−17.6, −10.6) **faster** | −22.8% (−25.9, −19.6) **faster** |
| 16 | 7,623 | 6,984 | 5,982 | 5,968 | −14.9% (−19.9, −9.7) **faster** | −21.3% (−24.3, −18.2) **faster** |
| 20 | 7,707 | 7,043 | 5,995 | 5,553 | −21.4% (−26.5, −16.0) **faster** | −23.4% (−27.1, −19.4) **faster** |

### 0.5.37: the public in-memory reader, 2026-12-25, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.37), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 992 | 978 | 598 | 575 | −40.7% (−42.5, −38.9) **faster** | −40.6% (−42.3, −38.9) **faster** |
| 2 | 1,924 | 1,858 | 1,756 | 1,723 | −7.6% (−9.5, −5.5) **faster** | −9.4% (−10.8, −8.1) **faster** |
| 4 | 3,500 | 3,413 | 3,065 | 2,982 | −11.1% (−14.4, −7.6) **faster** | −12.4% (−13.5, −11.4) **faster** |
| 8 | 6,112 | 5,957 | 5,089 | 5,093 | −14.8% (−16.0, −13.5) **faster** | −16.5% (−17.5, −15.4) **faster** |
| 10 | 6,869 | 6,429 | 5,178 | 5,187 | −19.3% (−20.5, −18.1) **faster** | −24.5% (−25.4, −23.5) **faster** |
| 12 | 6,662 | 6,108 | 5,182 | 5,147 | −19.3% (−24.8, −13.4) **faster** | −22.7% (−24.5, −20.8) **faster** |
| 16 | 6,766 | 6,134 | 5,148 | 5,076 | −19.9% (−24.1, −15.5) **faster** | −23.0% (−25.2, −20.7) **faster** |
| 20 | 6,727 | 6,172 | 5,115 | 5,039 | −21.6% (−26.6, −16.2) **faster** | −23.7% (−26.2, −21.1) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,008 | 981 | 628 | 624 | −36.7% (−37.4, −36.1) **faster** | −38.4% (−39.9, −36.8) **faster** |
| 2 | 1,976 | 1,916 | 1,798 | 1,774 | −7.7% (−8.7, −6.8) **faster** | −8.7% (−9.4, −8.0) **faster** |
| 4 | 3,676 | 3,576 | 3,233 | 3,190 | −10.5% (−11.4, −9.5) **faster** | −12.2% (−13.1, −11.3) **faster** |
| 8 | 6,774 | 6,585 | 5,625 | 5,600 | −15.0% (−15.7, −14.3) **faster** | −17.0% (−17.3, −16.8) **faster** |
| 10 | 7,770 | 7,214 | 5,695 | 5,672 | −21.7% (−22.5, −20.9) **faster** | −26.7% (−27.5, −25.9) **faster** |
| 12 | 7,461 | 6,966 | 5,658 | 5,626 | −21.5% (−24.7, −18.2) **faster** | −24.2% (−26.9, −21.5) **faster** |
| 16 | 7,422 | 7,092 | 5,620 | 5,594 | −22.6% (−27.5, −17.4) **faster** | −25.6% (−28.2, −23.0) **faster** |
| 20 | 7,770 | 6,970 | 5,578 | 5,600 | −22.4% (−26.3, −18.2) **faster** | −29.8% (−32.9, −26.5) **faster** |

### 0.5.36: the public in-memory reader, 2026-12-24, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.36), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,006 | 973 | 617 | 599 | −38.5% (−40.4, −36.5) **faster** | −38.9% (−40.4, −37.4) **faster** |
| 2 | 1,918 | 1,871 | 1,061 | 1,052 | −43.1% (−44.5, −41.7) **faster** | −44.2% (−46.1, −42.4) **faster** |
| 4 | 3,518 | 3,420 | 3,068 | 3,036 | −11.3% (−12.3, −10.3) **faster** | −13.1% (−14.5, −11.8) **faster** |
| 8 | 6,107 | 6,007 | 5,136 | 5,111 | −14.9% (−15.5, −14.3) **faster** | −15.8% (−16.5, −15.1) **faster** |
| 10 | 6,958 | 6,389 | 5,253 | 5,210 | −18.2% (−19.6, −16.8) **faster** | −24.2% (−25.3, −23.1) **faster** |
| 12 | 6,757 | 6,203 | 5,107 | 5,042 | −19.9% (−23.6, −15.9) **faster** | −24.9% (−26.9, −22.8) **faster** |
| 16 | 6,757 | 6,017 | 5,131 | 5,080 | −15.1% (−21.5, −8.1) **faster** | −24.3% (−28.3, −20.1) **faster** |
| 20 | 6,811 | 6,234 | 5,072 | 5,080 | −19.0% (−23.5, −14.2) **faster** | −24.3% (−27.2, −21.2) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,012 | 982 | 629 | 624 | −36.5% (−36.7, −36.4) **faster** | −38.0% (−38.9, −37.0) **faster** |
| 2 | 1,962 | 1,909 | 1,090 | 1,082 | −43.1% (−43.9, −42.2) **faster** | −44.2% (−44.9, −43.6) **faster** |
| 4 | 3,661 | 3,536 | 3,251 | 3,184 | −9.9% (−10.6, −9.1) **faster** | −11.4% (−12.1, −10.6) **faster** |
| 8 | 6,743 | 6,572 | 5,628 | 5,598 | −15.4% (−16.8, −13.9) **faster** | −16.5% (−16.9, −16.1) **faster** |
| 10 | 7,753 | 7,262 | 5,694 | 5,666 | −21.7% (−22.8, −20.6) **faster** | −26.7% (−27.0, −26.3) **faster** |
| 12 | 7,685 | 6,951 | 5,634 | 5,597 | −22.1% (−26.2, −17.8) **faster** | −27.1% (−30.8, −23.2) **faster** |
| 16 | 7,719 | 6,954 | 5,567 | 4,924 | −27.4% (−31.5, −23.1) **faster** | −29.4% (−31.9, −26.9) **faster** |
| 20 | 7,700 | 6,899 | 5,664 | 5,621 | −22.4% (−26.3, −18.4) **faster** | −26.5% (−28.3, −24.6) **faster** |

### 0.5.35: the public in-memory reader, 2026-12-22, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.35), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 608 | 588 | 600 | 599 | \+0.9% (−2.7, +4.7) | −0.6% (−4.7, +3.7) |
| 2 | 1,070 | 1,041 | 1,064 | 1,053 | \+1.0% (−1.7, +3.7) | \+0.8% (−1.3, +2.9) |
| 4 | 3,029 | 3,015 | 3,066 | 3,049 | \+1.2% (−0.2, +2.6) | \+2.0% (−1.6, +5.7) |
| 8 | 6,120 | 5,949 | 5,152 | 5,101 | −13.0% (−15.7, −10.3) **faster** | −16.1% (−16.9, −15.3) **faster** |
| 10 | 6,853 | 6,495 | 5,233 | 5,203 | −19.8% (−21.1, −18.5) **faster** | −23.7% (−24.3, −23.1) **faster** |
| 12 | 6,648 | 6,219 | 5,163 | 5,068 | −21.9% (−27.0, −16.4) **faster** | −22.2% (−24.3, −20.1) **faster** |
| 16 | 6,811 | 6,218 | 5,113 | 5,088 | −19.8% (−23.1, −16.3) **faster** | −24.7% (−27.3, −22.0) **faster** |
| 20 | 6,792 | 6,216 | 5,102 | 5,080 | −20.7% (−25.4, −15.6) **faster** | −24.6% (−26.6, −22.4) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 629 | 610 | 632 | 620 | \+1.0% (−1.1, +3.1) | \+0.0% (−1.5, +1.5) |
| 2 | 1,084 | 1,081 | 1,087 | 1,092 | \+1.0% (−0.2, +2.3) | \+0.3% (−0.9, +1.6) |
| 4 | 3,218 | 3,210 | 3,206 | 3,178 | −0.9% (−2.2, +0.4) | −0.6% (−1.7, +0.5) |
| 8 | 6,728 | 6,572 | 5,626 | 5,586 | −15.2% (−16.4, −14.0) **faster** | −16.5% (−16.8, −16.1) **faster** |
| 10 | 7,736 | 7,241 | 5,692 | 5,665 | −21.9% (−22.8, −21.0) **faster** | −26.4% (−26.8, −26.0) **faster** |
| 12 | 7,745 | 7,120 | 5,626 | 5,582 | −23.8% (−27.1, −20.3) **faster** | −27.6% (−32.3, −22.6) **faster** |
| 16 | 7,721 | 7,014 | 5,639 | 5,620 | −22.0% (−25.4, −18.4) **faster** | −25.3% (−28.0, −22.6) **faster** |
| 20 | 7,675 | 7,155 | 5,628 | 5,587 | −23.5% (−28.0, −18.8) **faster** | −27.5% (−31.4, −23.4) **faster** |

### 0.5.34: the public in-memory reader, 2026-12-21, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.34), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 608 | 607 | 600 | 602 | \+0.5% (−3.2, +4.3) | \+0.1% (−3.4, +3.6) |
| 2 | 1,042 | 1,030 | 1,055 | 1,046 | \+2.8% (−2.1, +7.9) | \+1.5% (−2.7, +5.9) |
| 4 | 2,748 | 2,725 | 2,732 | 2,719 | −0.7% (−2.2, +0.8) | \+0.0% (−1.6, +1.7) |
| 8 | 5,469 | 5,421 | 4,994 | 4,927 | −8.9% (−10.2, −7.6) **faster** | −6.5% (−11.9, −0.8) **faster** |
| 10 | 6,365 | 6,055 | 5,199 | 5,155 | −14.4% (−15.4, −13.3) **faster** | −18.6% (−19.3, −17.8) **faster** |
| 12 | 6,295 | 5,945 | 5,025 | 5,080 | −15.0% (−18.1, −11.8) **faster** | −22.7% (−27.1, −18.1) **faster** |
| 16 | 6,340 | 6,056 | 5,090 | 4,993 | −17.5% (−20.0, −14.9) **faster** | −21.8% (−25.6, −17.8) **faster** |
| 20 | 6,281 | 5,965 | 5,036 | 4,358 | −22.0% (−26.8, −16.8) **faster** | −20.5% (−23.3, −17.6) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 638 | 627 | 632 | 627 | \+0.0% (−0.7, +0.7) | −0.7% (−1.3, −0.1) **faster** |
| 2 | 1,082 | 1,078 | 1,092 | 1,084 | \+0.3% (−1.4, +2.0) | \+0.9% (+0.4, +1.4) **slower** |
| 4 | 2,862 | 2,881 | 2,876 | 2,854 | −0.7% (−2.4, +1.0) | \+1.0% (−0.2, +2.2) |
| 8 | 6,054 | 5,935 | 5,430 | 5,402 | −8.8% (−9.5, −8.2) **faster** | −10.1% (−10.6, −9.6) **faster** |
| 10 | 7,102 | 6,845 | 5,658 | 5,635 | −17.5% (−18.3, −16.6) **faster** | −20.4% (−20.8, −20.0) **faster** |
| 12 | 7,106 | 6,739 | 5,416 | 5,614 | −17.1% (−20.5, −13.5) **faster** | −23.9% (−26.3, −21.3) **faster** |
| 16 | 7,062 | 6,773 | 5,602 | 5,577 | −19.2% (−23.0, −15.3) **faster** | −22.7% (−25.5, −19.7) **faster** |
| 20 | 7,083 | 6,756 | 5,592 | 5,582 | −18.0% (−22.0, −13.8) **faster** | −21.4% (−23.9, −18.7) **faster** |

### 0.5.33: the public in-memory reader, 2026-12-17, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.33), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 614 | 594 | 582 | 584 | −2.0% (−5.2, +1.4) | −2.8% (−5.6, −0.0) **faster** |
| 2 | 1,053 | 1,031 | 1,037 | 1,038 | \+1.0% (−0.8, +3.0) | −1.1% (−2.7, +0.6) |
| 4 | 2,665 | 2,638 | 2,682 | 2,673 | \+1.5% (−1.2, +4.4) | \+0.3% (−0.8, +1.5) |
| 8 | 4,892 | 4,778 | 4,867 | 4,834 | \+1.1% (−0.5, +2.8) | −0.5% (−1.3, +0.4) |
| 10 | 5,001 | 4,988 | 5,097 | 5,073 | \+1.6% (+1.2, +2.1) **slower** | \+2.2% (+1.2, +3.2) **slower** |
| 12 | 5,679 | 5,602 | 4,965 | 4,922 | −11.0% (−20.9, +0.1) | −14.2% (−17.0, −11.3) **faster** |
| 16 | 5,685 | 5,517 | 4,967 | 5,004 | −11.8% (−16.6, −6.8) **faster** | −13.7% (−16.1, −11.2) **faster** |
| 20 | 5,565 | 5,580 | 4,756 | 4,911 | −15.1% (−20.5, −9.5) **faster** | −14.6% (−17.4, −11.7) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 632 | 619 | 629 | 620 | \+0.0% (−1.8, +1.9) | −0.6% (−1.9, +0.8) |
| 2 | 1,082 | 1,074 | 1,100 | 1,057 | −1.3% (−2.3, −0.3) **faster** | \+1.9% (+0.2, +3.7) **slower** |
| 4 | 2,841 | 2,808 | 2,839 | 2,807 | \+0.2% (−0.8, +1.2) | −0.3% (−0.8, +0.2) |
| 8 | 5,369 | 5,319 | 5,374 | 5,312 | −0.2% (−1.0, +0.6) | \+0.1% (−0.8, +1.0) |
| 10 | 5,611 | 5,594 | 5,635 | 5,602 | \+0.2% (−0.4, +0.8) | \+0.5% (+0.2, +0.9) **slower** |
| 12 | 6,625 | 6,399 | 5,486 | 5,494 | −15.5% (−18.2, −12.7) **faster** | −18.5% (−21.8, −15.0) **faster** |
| 16 | 6,662 | 6,333 | 5,479 | 5,519 | −15.9% (−20.6, −11.0) **faster** | −18.9% (−21.5, −16.2) **faster** |
| 20 | 6,662 | 6,399 | 5,590 | 5,535 | −16.2% (−20.3, −11.9) **faster** | −17.9% (−20.3, −15.3) **faster** |

### 0.5.32: the public in-memory reader, 2026-12-17, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.32), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 575 | 572 | 579 | 575 | \+1.0% (−1.4, +3.6) | \+0.4% (−3.3, +4.2) |
| 2 | 1,068 | 1,039 | 1,056 | 1,038 | \+0.7% (−1.1, +2.6) | −1.1% (−4.2, +2.2) |
| 4 | 2,695 | 2,609 | 2,660 | 2,651 | \+1.6% (−0.6, +3.8) | −0.9% (−1.8, +0.0) |
| 8 | 4,868 | 4,821 | 4,861 | 4,827 | \+0.2% (−0.8, +1.2) | −0.8% (−2.9, +1.3) |
| 10 | 5,023 | 4,993 | 5,093 | 5,081 | \+1.8% (+0.9, +2.6) **slower** | \+1.3% (+0.7, +1.9) **slower** |
| 12 | 5,603 | 5,600 | 4,993 | 4,979 | −13.3% (−18.1, −8.2) **faster** | −12.1% (−13.8, −10.4) **faster** |
| 16 | 5,651 | 5,600 | 4,991 | 4,992 | −13.0% (−16.6, −9.3) **faster** | −10.6% (−15.8, −5.0) **faster** |
| 20 | 5,651 | 5,625 | 5,004 | 4,962 | −14.4% (−18.3, −10.4) **faster** | −13.3% (−15.6, −11.0) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 632 | 620 | 629 | 621 | \+0.9% (−0.8, +2.7) | −1.3% (−3.8, +1.4) |
| 2 | 1,075 | 1,066 | 1,079 | 1,070 | −0.7% (−2.2, +0.8) | \+1.1% (−0.2, +2.4) |
| 4 | 2,867 | 2,846 | 2,877 | 2,838 | −0.2% (−1.1, +0.8) | \+0.1% (−0.9, +1.1) |
| 8 | 5,411 | 5,358 | 5,407 | 5,344 | −1.0% (−2.5, +0.6) | −0.3% (−0.9, +0.4) |
| 10 | 5,609 | 5,592 | 5,621 | 5,618 | \+0.3% (−0.1, +0.8) | \+0.0% (−0.6, +0.6) |
| 12 | 6,609 | 6,328 | 5,601 | 5,563 | −14.7% (−18.0, −11.4) **faster** | −18.0% (−20.9, −15.0) **faster** |
| 16 | 6,571 | 6,615 | 5,603 | 5,529 | −17.5% (−20.9, −13.9) **faster** | −17.5% (−21.1, −13.7) **faster** |
| 20 | 6,577 | 6,499 | 5,587 | 5,550 | −17.5% (−21.6, −13.2) **faster** | −17.1% (−19.9, −14.2) **faster** |

### 0.5.31: the public in-memory reader, 2026-12-16, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.31), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 614 | 551 | 592 | 596 | \+3.5% (−1.4, +8.7) | −1.2% (−6.3, +4.2) |
| 2 | 1,066 | 1,043 | 1,063 | 1,046 | −0.6% (−2.5, +1.3) | \+0.3% (−1.4, +2.1) |
| 4 | 2,524 | 2,523 | 2,510 | 2,504 | −0.3% (−1.8, +1.2) | −1.7% (−4.8, +1.6) |
| 8 | 4,636 | 4,610 | 4,663 | 4,604 | −0.2% (−1.0, +0.7) | −1.8% (−7.6, +4.3) |
| 10 | 4,929 | 4,903 | 5,026 | 4,994 | \+1.8% (+0.6, +3.0) **slower** | \+4.8% (−1.7, +11.8) |
| 12 | 5,326 | 5,230 | 4,797 | 4,912 | −7.1% (−9.7, −4.3) **faster** | −10.7% (−13.8, −7.4) **faster** |
| 16 | 5,258 | 5,003 | 4,897 | 4,955 | −3.7% (−7.8, +0.6) | −11.2% (−17.8, −4.1) **faster** |
| 20 | 5,327 | 5,038 | 4,834 | 4,945 | −4.6% (−9.0, −0.1) **faster** | −8.6% (−10.3, −6.8) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 629 | 614 | 636 | 623 | \+0.6% (−0.5, +1.7) | \+1.4% (−0.5, +3.2) |
| 2 | 1,087 | 1,080 | 1,078 | 1,080 | \+0.6% (−0.8, +2.0) | −0.7% (−2.6, +1.2) |
| 4 | 2,670 | 2,649 | 2,665 | 2,638 | −0.1% (−1.3, +1.1) | −0.6% (−1.5, +0.3) |
| 8 | 5,124 | 5,060 | 5,103 | 5,080 | \+0.6% (−0.2, +1.3) | −0.5% (−1.4, +0.4) |
| 10 | 5,552 | 5,505 | 5,569 | 5,525 | \+0.4% (+0.0, +0.7) **slower** | \+0.4% (+0.2, +0.5) **slower** |
| 12 | 6,273 | 5,936 | 5,514 | 5,494 | −11.7% (−15.5, −7.8) **faster** | −13.3% (−16.3, −10.1) **faster** |
| 16 | 6,156 | 6,143 | 5,540 | 5,448 | −12.3% (−15.8, −8.7) **faster** | −11.9% (−15.1, −8.6) **faster** |
| 20 | 6,143 | 6,135 | 5,481 | 5,488 | −11.1% (−15.0, −6.9) **faster** | −11.4% (−13.7, −9.0) **faster** |

### 0.5.30: the public in-memory reader, 2026-12-15, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.30), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 619 | 600 | 612 | 598 | −0.4% (−3.4, +2.6) | −1.9% (−4.4, +0.6) |
| 2 | 1,053 | 1,032 | 1,051 | 1,044 | \+0.6% (−1.2, +2.4) | \+0.4% (−1.9, +2.8) |
| 4 | 2,522 | 2,496 | 2,488 | 2,501 | −0.1% (−1.3, +1.0) | −1.8% (−4.8, +1.4) |
| 8 | 4,618 | 4,602 | 4,640 | 4,561 | \+1.3% (−4.1, +6.9) | \+0.3% (−0.8, +1.5) |
| 10 | 4,918 | 4,844 | 4,999 | 4,980 | \+5.3% (−1.3, +12.3) | \+1.8% (+0.8, +2.8) **slower** |
| 12 | 5,284 | 5,214 | 4,960 | 4,944 | −6.7% (−11.4, −1.6) **faster** | −7.4% (−10.6, −4.1) **faster** |
| 16 | 5,200 | 5,215 | 4,902 | 4,949 | −4.5% (−6.9, −2.0) **faster** | −7.1% (−9.9, −4.3) **faster** |
| 20 | 5,252 | 5,117 | 4,950 | 4,866 | −8.7% (−15.3, −1.7) **faster** | −7.1% (−9.8, −4.2) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 632 | 621 | 636 | 626 | \+0.6% (−0.1, +1.4) | \+0.7% (−0.5, +1.9) |
| 2 | 1,096 | 1,070 | 1,093 | 1,090 | \+0.4% (−1.1, +1.9) | −0.1% (−0.6, +0.5) |
| 4 | 2,657 | 2,638 | 2,653 | 2,650 | \+0.7% (+0.0, +1.4) **slower** | −0.7% (−2.0, +0.6) |
| 8 | 5,098 | 5,042 | 5,093 | 5,040 | −0.1% (−0.6, +0.4) | \+0.0% (−0.6, +0.6) |
| 10 | 5,523 | 5,488 | 5,550 | 5,514 | \+0.5% (−0.0, +1.1) | \+0.7% (+0.2, +1.2) **slower** |
| 12 | 6,131 | 6,101 | 5,539 | 5,391 | −12.9% (−17.0, −8.5) **faster** | −10.1% (−10.9, −9.3) **faster** |
| 16 | 6,183 | 6,077 | 5,481 | 5,472 | −11.0% (−13.6, −8.3) **faster** | −11.8% (−13.9, −9.8) **faster** |
| 20 | 6,081 | 6,113 | 5,537 | 5,476 | −13.7% (−18.1, −9.1) **faster** | −11.3% (−14.3, −8.3) **faster** |

### 0.5.29: the public in-memory reader, 2026-12-15, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.29), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 620 | 610 | 619 | 589 | −0.2% (−3.1, +2.6) | \+0.4% (−1.9, +2.7) |
| 2 | 1,062 | 1,041 | 1,061 | 1,043 | −0.3% (−2.7, +2.1) | −0.7% (−2.2, +0.9) |
| 4 | 2,540 | 2,526 | 2,538 | 2,514 | −0.0% (−1.4, +1.4) | \+0.0% (−1.5, +1.6) |
| 8 | 4,652 | 4,618 | 4,687 | 4,618 | \+0.0% (−0.6, +0.7) | \+0.7% (−0.4, +1.9) |
| 10 | 4,978 | 4,908 | 5,045 | 4,984 | \+4.7% (−2.1, +12.0) | \+1.2% (+0.8, +1.8) **slower** |
| 12 | 5,372 | 5,297 | 5,029 | 4,949 | −7.9% (−12.9, −2.7) **faster** | −6.7% (−8.3, −5.1) **faster** |
| 16 | 5,300 | 5,251 | 4,933 | 4,978 | −6.2% (−10.8, −1.3) **faster** | −4.2% (−12.7, +5.0) |
| 20 | 5,340 | 5,212 | 4,945 | 4,947 | −6.4% (−9.9, −2.9) **faster** | −9.1% (−12.1, −5.9) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 635 | 625 | 636 | 620 | \+0.7% (−1.3, +2.7) | −0.1% (−2.4, +2.3) |
| 2 | 1,078 | 1,074 | 1,090 | 1,085 | \+1.2% (−0.9, +3.3) | \+1.4% (−0.1, +2.9) |
| 4 | 2,674 | 2,673 | 2,696 | 2,655 | −0.8% (−1.6, +0.1) | \+0.5% (−0.5, +1.5) |
| 8 | 5,113 | 5,089 | 5,118 | 5,096 | \+0.5% (−0.4, +1.3) | \+0.3% (−0.7, +1.3) |
| 10 | 5,556 | 5,528 | 5,586 | 5,540 | \+0.1% (−0.2, +0.4) | \+0.4% (+0.0, +0.8) **slower** |
| 12 | 6,164 | 6,105 | 5,571 | 5,461 | −9.9% (−11.8, −8.0) **faster** | −12.3% (−15.4, −9.0) **faster** |
| 16 | 6,237 | 5,875 | 5,555 | 5,494 | −10.8% (−14.8, −6.6) **faster** | −12.5% (−14.8, −10.0) **faster** |
| 20 | 6,293 | 6,132 | 5,532 | 5,504 | −12.2% (−16.6, −7.6) **faster** | −14.3% (−17.6, −10.9) **faster** |

### 0.5.28: the public in-memory reader, 2026-12-15, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.28), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered. Its harness is 0.5.28's own examples/ab.rs at 233673b9a921fdf589c1304f24b2674f936a2fc5. Placement: ab's --spread confines a run of 10 threads or fewer to one CPU per core (CPUs 0-9), off the whole machine, where parallel\_in\_memory is BzReader::parallel by design; from 12 threads the run is unpinned and the whole-block pool dispatches. Evidence: `release-scaling/in-memory-20261215T093304Z.tar.gz` (sha256 `00c83b4cd863…`).

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 613 | 590 | 608 | 597 | \+1.6% (−2.5, +6.0) | −1.9% (−6.5, +2.8) |
| 2 | 1,039 | 1,041 | 1,048 | 1,033 | −0.2% (−1.7, +1.3) | \+1.4% (−2.2, +5.1) |
| 4 | 2,490 | 2,425 | 2,504 | 2,451 | \+1.5% (−1.6, +4.7) | \+1.1% (−0.0, +2.2) |
| 8 | 4,594 | 4,519 | 4,592 | 4,521 | −0.9% (−4.0, +2.3) | −0.1% (−0.7, +0.6) |
| 10 | 4,815 | 4,761 | 4,865 | 4,847 | \+1.8% (+1.0, +2.7) **slower** | \+1.2% (+0.2, +2.3) **slower** |
| 12 | 5,184 | 5,105 | 4,719 | 4,697 | −10.5% (−16.1, −4.5) **faster** | −10.0% (−13.0, −7.0) **faster** |
| 16 | 5,183 | 4,902 | 4,696 | 4,848 | −4.0% (−8.5, +0.6) | −10.0% (−12.7, −7.4) **faster** |
| 20 | 5,145 | 4,920 | 4,830 | 4,850 | −3.8% (−8.0, +0.6) | −8.1% (−11.8, −4.2) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 630 | 620 | 632 | 618 | −1.4% (−4.8, +2.1) | −0.3% (−1.7, +1.0) |
| 2 | 1,064 | 1,065 | 1,068 | 1,066 | \+1.0% (−0.8, +2.8) | \+0.1% (−2.5, +2.8) |
| 4 | 2,609 | 2,629 | 2,643 | 2,626 | \+0.1% (−0.8, +1.0) | \+1.0% (−0.8, +2.9) |
| 8 | 5,021 | 4,980 | 5,022 | 4,996 | \+0.5% (−1.0, +2.0) | −0.1% (−1.0, +0.8) |
| 10 | 5,418 | 5,382 | 5,440 | 5,376 | \+0.1% (−0.3, +0.6) | \+0.5% (+0.1, +0.9) **slower** |
| 12 | 6,093 | 5,936 | 5,413 | 5,336 | −12.6% (−17.2, −7.8) **faster** | −12.1% (−14.4, −9.7) **faster** |
| 16 | 6,099 | 5,834 | 5,401 | 5,374 | −8.8% (−11.5, −6.0) **faster** | −11.2% (−15.6, −6.6) **faster** |
| 20 | 6,002 | 5,822 | 5,425 | 5,316 | −12.3% (−17.5, −6.7) **faster** | −13.3% (−16.6, −9.9) **faster** |

### 0.5.27: the public in-memory reader, 2026-12-15, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (release run)

One release build (0.5.27), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last\_byte\_s - read\_s), every byte hashed as it is delivered. Its harness is examples/ab.rs at 638a3bf1bd92f678f25f7d859ed0a31a79c2cab4: 0.5.27's own ab predates the in-memory arms. Placement: ab's --spread confines a run of 10 threads or fewer to one CPU per core (CPUs 0-9), off the whole machine, where parallel\_in\_memory is BzReader::parallel by design; from 12 threads the run is unpinned and the whole-block pool dispatches. The research screen ran unpinned at 10 threads, where its 6.30 GB/s was measured. Evidence: `release-scaling/in-memory-20261214T234612Z.tar.gz` (sha256 `9c6f29a7d73f…`).

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 613 | 580 | 598 | 599 | \+0.9% (−1.8, +3.6) | −0.7% (−5.6, +4.5) |
| 2 | 1,059 | 1,042 | 1,047 | 1,027 | −0.9% (−3.2, +1.4) | −0.8% (−3.6, +2.2) |
| 4 | 2,511 | 2,501 | 2,523 | 2,500 | −1.1% (−4.5, +2.4) | \+0.4% (−0.5, +1.3) |
| 8 | 4,595 | 4,537 | 4,621 | 4,510 | −0.3% (−1.2, +0.6) | \+0.4% (−0.4, +1.3) |
| 10 | 4,824 | 4,801 | 4,906 | 4,876 | \+1.2% (+0.4, +2.0) **slower** | \+1.5% (+0.6, +2.3) **slower** |
| 12 | 5,149 | 5,047 | 4,458 | 4,649 | −8.8% (−12.8, −4.5) **faster** | −8.4% (−15.1, −1.0) **faster** |
| 16 | 5,260 | 4,974 | 4,846 | 4,687 | −6.2% (−9.2, −3.0) **faster** | −8.3% (−10.5, −6.1) **faster** |
| 20 | 5,252 | 4,935 | 4,807 | 4,682 | −8.3% (−13.9, −2.3) **faster** | −8.9% (−11.7, −6.0) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 629 | 625 | 636 | 623 | −0.2% (−2.1, +1.8) | \+1.4% (−0.6, +3.4) |
| 2 | 1,086 | 1,077 | 1,088 | 1,069 | −0.3% (−2.1, +1.5) | \+0.5% (−0.8, +1.9) |
| 4 | 2,661 | 2,653 | 2,653 | 2,649 | −0.3% (−1.2, +0.6) | −0.2% (−1.2, +0.8) |
| 8 | 5,057 | 5,003 | 5,075 | 5,005 | \+0.2% (−0.8, +1.2) | \+0.2% (−0.3, +0.8) |
| 10 | 5,440 | 5,399 | 5,454 | 5,415 | \+0.3% (−0.1, +0.6) | \+0.4% (−0.2, +0.9) |
| 12 | 6,156 | 5,896 | 5,415 | 5,345 | −11.2% (−16.1, −5.9) **faster** | −13.9% (−16.4, −11.2) **faster** |
| 16 | 6,014 | 5,975 | 5,444 | 5,365 | −13.1% (−17.3, −8.7) **faster** | −11.9% (−14.5, −9.2) **faster** |
| 20 | 6,004 | 5,897 | 5,447 | 5,397 | −9.6% (−13.7, −5.2) **faster** | −9.6% (−10.8, −8.4) **faster** |

### 0.5.27: the public in-memory reader, 2026-12-14, Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz (frozen research screen)

The frozen research screen bench-pool-lent-bzreader at the pin, one production build: each arm times building its reader over input already in memory, decoding and delivering every byte, to the last byte after the reader is dropped; every byte is checked against its SHA-256 outside the clock. Unpinned, a fresh process per run, rounds interleaved. Evidence: `pool-lent-bzreader/run-20261214T210141Z.tar.gz` (sha256 `50b85395f674…`); its frozen verdict: VALID: IM/SH ADVANCE; IML/SHL ADVANCE.

**wikidata** (209,700,196 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 5,676 | 5,603 | 4,880 | 4,829 | −15.2% (−18.3, −11.9) **faster** | −15.1% (−16.5, −13.7) **faster** |
| 20 | 5,658 | 5,621 | 4,881 | 4,857 | −14.3% (−15.7, −12.9) **faster** | −13.7% (−14.9, −12.6) **faster** |

**wikidata-x4** (838,800,784 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4 | 3,502 | 3,510 | 3,504 | 3,520 | \+0.1% (−0.7, +1.0) | \+0.0% (−0.9, +0.9) |
| 10 | 6,299 | 6,234 | 5,454 | 5,430 | −12.9% (−13.4, −12.3) **faster** | −13.5% (−13.8, −13.2) **faster** |
| 20 | 6,265 | 6,236 | 5,468 | 5,437 | −12.9% (−13.3, −12.5) **faster** | −13.1% (−14.6, −11.5) **faster** |

**text** (7,937,675 bytes of output)

| threads | parallel\_in\_memory, lent MB/s | parallel\_in\_memory, Read MB/s | BzReader::parallel, lent MB/s | BzReader::parallel, Read MB/s | in-memory over reference, Read (95%) | in-memory over reference, lent (95%) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 541 | 522 | 486 | 515 | −4.2% (−8.6, +0.4) | −7.4% (−12.2, −2.4) **faster** |
| 20 | 507 | 521 | 528 | 522 | −1.4% (−6.7, +4.2) | \+0.9% (−5.0, +7.3) |

To make a release-scaling run, from a checkout of mibz2 with lbzip2 installed:

```sh
just bench-release-scaling                                    # the current release against the last, every CPU
just bench-release-scaling v0.2.4 v0.2.1 10 "1,4,10,20" big.bz2   # releases, rounds, threads, more files
```

With no releases named, it compares the newest release tag with the one before it. It builds both releases in `target/release-scaling/`, runs the rounds, and records the run in `bench/release-scaling/<date>-<machine>-<release>/`. After each release, the release runbook (`docs/RELEASING.md`) asks for one such run, made with `just submit bench-release-scaling`, and commits its record.

## What changed, release by release

Each release's notes, newest first, from [`CHANGELOG.md`](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md>) ([`docs/scripts/release_notes.py`](<https://github.com/lmmx/mibz2/blob/master/docs/scripts/release_notes.py>)): its opening sentence, the first sentence of each summary written for it, its changes with their pull requests, and the blog posts that explain it. A post names the releases it explains in its front matter (`releases: ["0.5.8"]`), and its header links back here. The figures behind each summary are in the CHANGELOG.

### 0.5.43

2 January 2027 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0543---2027-01-02>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.42...v0.5.43>)

- Checked before release against 0.5.42, on an i9-10900K: `BzReader::parallel` shows no Wikidata or text difference beyond noise at 1 to 20 threads, and takes 2.8% longer on `runs` at 10 threads (0.5% to 5.0%, under 1 ms).
- Measured on the released versions, on an i9-10900K: reading one Wikidata copy through `BzReader::parallel_in_memory` takes 21% less time than through `BzReader::parallel` at 4 threads pinned one to a core (19% to 23%), where 0.5.42's own run measured 7% (6% to 8%).

### 0.5.42

31 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0542---2026-12-31>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.41...v0.5.42>)

- Trade-off, checked before release against 0.5.41: in CI's paired benchmark on a Xeon Platinum 8573C, `BzReader::parallel` takes 2.4% longer on text at 1 thread (1.3% to 3.5%, about 1 ms on 16 MB).
- Measured on the released versions, on an i9-10900K against 0.5.41: with every CPU allowed, a `decode_parallel` call on four Wikidata copies takes 0.978 of the time at 10 threads (0.957 to 1.000), which is 8.05 GB/s, and 0.962 at 20 (0.936 to 0.988).

### 0.5.41

30 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0541---2026-12-30>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.40...v0.5.41>)

- Trade-off, checked before release against 0.5.40: `BzReader::parallel` at 2 threads takes 0.4% longer on Wikidata (0.1% to 0.6%, about 0.4 ms on 210 MB), measured on an i9-10900K over 640 rounds.
- Measured on the released versions, on an i9-10900K against 0.5.40: with every CPU allowed, a `decode_parallel` call at 10 threads takes 0.926 of the time on four Wikidata copies (0.903 to 0.950), which is 7.76 GB/s, and 0.935 on one (0.914 to 0.956).

### 0.5.40

29 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0540---2026-12-29>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.39...v0.5.40>)

- Checked before release, against 0.5.39: in CI's paired benchmark (AMD EPYC 9V74), `BzReader::parallel` at 1 thread takes 0.9% longer on Wikidata (0.2% to 1.6%, about 3 ms on 210 MB) and 0.9% longer on records (0.0% to 1.9%).
- Measured on the released versions, on an i9-10900K against 0.5.39: with every CPU allowed, a `decode_parallel` call at 10 threads takes 0.894 of the time on one Wikidata copy (0.878 to 0.911) and 0.916 on four (0.899 to 0.933), which is 7.33 GB/s, and its peak memory is 7% and 2% lower.

### 0.5.39

27 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0539---2026-12-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.38...v0.5.39>)

- Measured on the released versions, on an i9-10900K against 0.5.38: with one Wikidata copy, `BzReader::parallel` takes 0.935 of the time at 1 thread (0.930 to 0.940), 0.951 at 2 (0.941 to 0.961) and 0.949 at 4 (0.920 to 0.979), and is level at 8 and 10; 12, 16 and 20 threads are unresolved, at 0.935 (0.872 to 1.003)…

### 0.5.38

25 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0538---2026-12-25>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.37...v0.5.38>)

- Checked before release: on an i9-10900K against 0.5.37, `BzReader::parallel` first measured 3.1% slower on text at 8 threads (0.1% to 6.2%, over 12 rounds), which failed the release check.
- Measured on the released versions, on an i9-10900K against 0.5.37: with one Wikidata copy, `BzReader::parallel` takes 0.967 of the time at 8 threads (0.952 to 0.983) and 0.957 at 10 (0.953 to 0.962), and 12 threads are unresolved at 1.01 (0.92 to 1.10).

**Read:** [Decoding faster by using what the last stage already knew](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-12-26-using-what-the-last-stage-already-knew/index.md>)

### 0.5.37

25 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0537---2026-12-25>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.36...v0.5.37>)

- Measured on the released versions, on an i9-10900K with one Wikidata copy: against 0.5.36, `BzReader::parallel` takes 0.61 of the time at 2 threads (0.59 to 0.62) and 0.986 at 10 (0.978 to 0.993), and 12 threads stay unresolved at 0.99 (0.92 to 1.06); a `decode_parallel` call takes 0.65 at 2 threads (0.63 to 0.66).

**Read:** [Scaling first-return induction down to two threads](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-12-26-scaling-first-return-induction-down/index.md>)

### 0.5.36

24 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0536---2026-12-24>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.35...v0.5.36>)

**Read:** [Outgrowing the output buffer without starting again](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-12-26-outgrowing-the-output-buffer/index.md>)

### 0.5.35

22 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0535---2026-12-22>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.34...v0.5.35>)

### 0.5.34

21 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0534---2026-12-21>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.33...v0.5.34>)

A decoder release with small Wikidata x4 gains.

- `decode_parallel` (whole output, fresh buffer): x4 267.3 to 265.2 ms (0.994, 0.977–1.011: no clear change), 3.14 to 3.16 GB/s; x1 74.6 to 72.8 ms (0.970, 0.953–0.987).
- `BzReader::parallel_in_memory`: x4 148.4 to 148.1 ms (0.984, 0.959–1.010: no clear change); x1 44.3 to 40.2 ms (0.915, 0.884–0.948), 4.74 to 5.22 GB/s, the release's largest gain.
- `BzReader::parallel_in_memory` read through `fill_buf` (lent blocks): x4 146.1 to 141.0 ms (0.984, 0.944–1.026); x1 42.1 to 38.6 ms (0.917, 0.892–0.943).
- `BzReader::parallel` (streaming; Python's `mibz2.open`): x4 152.8 to 152.5 ms (1.027, 0.990–1.064) and x1 43.5 to 42.8 ms (0.962, 0.924–1.001): no clear change.
- File to file (decode a .bz2 file and write the output to a file): through the streaming reader, x4 1128 to 1159 ms (1.011, 0.996–1.027), and through `decode_parallel`, x4 1243 to 1240 ms (0.997, 0.993–1.001): no clear change either way.

### 0.5.33

17 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0533---2026-12-17>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.32...v0.5.33>)

A decoder release: Wikidata whole-output `decode_parallel` on the i9-10900K takes about 9% less API time at ten or more unpinned threads, from a deferred interval tour that learns each block's length early.

### 0.5.32

17 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0532---2026-12-17>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.31...v0.5.32>)

### 0.5.31

16 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0531---2026-12-16>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.30...v0.5.31>)

### 0.5.30

15 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0530---2026-12-15>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.29...v0.5.30>)

- Less time and memory at five threads. On Wikidata with five threads pinned to five cores of an Intel i9-10900K, decoding took 72 ms, down from 111 ms in 0.5.29.

### 0.5.29

15 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0529---2026-12-15>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.28...v0.5.29>)

- Faster multi-thread decoding and lower peak memory. The decoder moves each block's symbols from the scanner to its workers at one byte each instead of two, and Python's whole-output calls fill their result with several threads.

**Changes:** Symbols travel from scanner to workers at one byte each ([\#3399](<https://github.com/lmmx/mibz2/pull/3399>)).

### 0.5.28

15 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0528---2026-12-15>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.27...v0.5.28>)

- Leaner, faster one-thread and Python decoding. One-thread decoding of the Wikidata dump is 12% faster on an Intel i9-10900K (26% on the release check) and uses 40% less peak memory, and Python's whole-output calls no longer hold the decompressed data twice, cutting their peak memory by 36–45%.
- Streaming reader at high thread counts. `BzReader::parallel` is unchanged by this release, but its two release checks against 0.5.27 each found one high-thread Wikidata cell slower beyond noise, a different one each time and neither repeating in the other run: 20 threads 1.5% slower (1.0150 \[1.0003, 1.0299\]; 1.0060 in…

**Changes:** One-thread decoding routes each block to the cheaper kernel ([\#3047](<https://github.com/lmmx/mibz2/pull/3047>)); Python holds each output once ([\#3394](<https://github.com/lmmx/mibz2/pull/3394>)).

### 0.5.27

14 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0527---2026-12-14>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.26...v0.5.27>)

- 6.30 GB/s through a public API. The new `BzReader::parallel_in_memory` decodes Wikidata at 6.30 GB/s on an Intel i9-10900K with 10 threads, against 5.45 GB/s for `BzReader::parallel` under the same contract.
- `BzReader::parallel_in_memory(data, threads)`, a parallel reader for a `.bz2` held whole in memory: a `Vec`, an `Arc`, a `&'static [u8]` or a memory map (\#3364).
- The 6.30 GB/s milestone. `BzReader::parallel_in_memory(data, 10)` was measured on four copies of the Wikidata corpus: 1,724 blocks decoding to 838,800,784 bytes.
- Streaming reader. The release check of `BzReader::parallel` against 0.5.26 found it unchanged within noise at every thread count but one: Wikidata at 16 threads is 1.3% slower (1.0131 \[1.0011, 1.0252\]).

**Changes:** Faster whole-output decompression ([\#3366](<https://github.com/lmmx/mibz2/pull/3366>)).

### 0.5.26

14 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0526---2026-12-14>) · [its diff](<https://github.com/lmmx/mibz2/compare/py-0.5.25...v0.5.26>)

**Changes:** Faster whole-output decompression of Wikidata-like data ([\#3294](<https://github.com/lmmx/mibz2/pull/3294>)); Faster, leaner streaming on four cores ([\#3312](<https://github.com/lmmx/mibz2/pull/3312>)).

### 0.5.25

14 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0525---2026-12-14>) · [its diff](<https://github.com/lmmx/mibz2/compare/py-0.5.24...v0.5.25>)

- The crate is published again. 0.5.24 reached PyPI but not crates.io: its package had grown past the upload limit by including the repository's research and development records.
- Upgrading from 0.5.23 on crates.io also brings 0.5.24's improvements, notably the guarded output stage that made 0.5.24 up to 7% faster at 8–16 threads (see 0.5.24).

**Changes:** Faster multi-threaded decompression of Wikidata-like data ([\#3253](<https://github.com/lmmx/mibz2/pull/3253>)).

**Read:** [Using a block's unwritten output as its own scratch space](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-12-22-unwritten-output-as-scratch-space/index.md>)

### 0.5.24

7 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0524---2026-12-07>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.23...py-0.5.24>)

The guarded A6a V2 output stage is in the 0.5.24 Python package; crate publication remains incomplete after the package upload exceeded crates.io's size limit.

- 10 and 16 threads: all 10 rounds of both builds ran in fast mode; the within-fast and same-mode paired ratios confirm 1.057 \[1.034, 1.081\] and 1.078 \[1.043, 1.114\].
- 20 threads: all 10 rounds of both builds ran in fast mode; same-mode paired is 1.035 \[1.005, 1.066\], while unpaired within-fast spans 1 at 1.035 \[0.990, 1.082\].
- 12 threads: two 0.5.23 rounds landed in slow mode (8 fast, 2 slow against 10 fast for 0.5.24); same-mode paired is 1.021 \[0.984, 1.060\] (n=8) and within-fast is 1.016 \[0.987, 1.047\], spanning 1.
- 8 threads: the wall-only mode classifier placed every 0.5.23 run in its slow mode and every 0.5.24 run in its fast mode, so it cannot separate mode from decoder there.

**Changes:** price derived-column routing against packed trigram edges ([\#2518](<https://github.com/lmmx/mibz2/pull/2518>)); cooperative lifecycle receipts, completeness-aware submission and recovery ([\#2470](<https://github.com/lmmx/mibz2/pull/2470>)); resume balanced diagnostic batches between queue turns; certify uniform BWT run quotients ([\#2335](<https://github.com/lmmx/mibz2/pull/2335>)); add the performance trade-off and evidential-escalation classifier ([\#2293](<https://github.com/lmmx/mibz2/pull/2293>)); conserve adaptive capacity through terminal dispositions; pursue 10 GB/s through autonomous capability research; refresh workstation queues after each attempt; require complete throttling counter values ([\#2448](<https://github.com/lmmx/mibz2/pull/2448>)); close three fail-open gate paths in the trade-off classifier; run its suite in CI ([\#2323](<https://github.com/lmmx/mibz2/pull/2323>)); holder-attested finish-review for moved-head merges of open claims ([\#2285](<https://github.com/lmmx/mibz2/pull/2285>)); integrate records-only consolidation receipts ([\#2269](<https://github.com/lmmx/mibz2/pull/2269>)); supply pinned text to isolated preflight generator ([\#2272](<https://github.com/lmmx/mibz2/pull/2272>)); re-sense brief recovery on a moved PR snapshot ([\#2236](<https://github.com/lmmx/mibz2/pull/2236>)); reacquire parked consolidation integrations ([\#2202](<https://github.com/lmmx/mibz2/pull/2202>)); support frontier/blog cards in admission\_shaped and take\_review ([\#2107](<https://github.com/lmmx/mibz2/pull/2107>)); unify recovery projection for brief and admission ([\#2112](<https://github.com/lmmx/mibz2/pull/2112>)); admit bounded recovery projection repair; recover inherited merged PR references; gate recovery supply on producer ancestry; pinned 4-thread lazy 3/12 retune, reverted before publication ([\#2703](<https://github.com/lmmx/mibz2/pull/2703>), [\#2709](<https://github.com/lmmx/mibz2/pull/2709>)); guarded A6a V2 for the default decoder, i9-adopted ([\#2663](<https://github.com/lmmx/mibz2/pull/2663>)); read every hold lease in one batched object read ([\#2662](<https://github.com/lmmx/mibz2/pull/2662>)).

### 0.5.23

1 December 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0523---2026-12-01>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.22...v0.5.23>)

Sanity check: since \#1783 the shipped plan at 7 and 9 threads is six and seven lazy workers, so 5 threads is the only count where `mibz2-workers-w` still runs the shipped plan.

- Measured before release.
- 2 threads: within-fast is 1.015 \[0.998, 1.032\], so this pooled step is not a demonstrated decoder change.
- 12 and 16 threads: the same-mode ratios are 1.075 \[1.036, 1.115\] and 1.068 \[1.017, 1.122\].
- 8 and 10 threads: the wall-only mode classifier put every 0.5.22 run in its slow mode and every 0.5.23 run in its fast mode, so it cannot separate mode from decoder there.

**Changes:** support verified terminal retirement for an explicitly requested pulse ([\#1784](<https://github.com/lmmx/mibz2/pull/1784>)); admit independently bounded concurrent pulses; take-review --recover for orphaned undeclared PRs ([\#1758](<https://github.com/lmmx/mibz2/pull/1758>)); band-space disjoint-class online constructor baseline for f1a ([\#1782](<https://github.com/lmmx/mibz2/pull/1782>)); text walk L3 cell for the i9 (fallback-walk-footprint, question 1) ([\#1732](<https://github.com/lmmx/mibz2/pull/1732>)); fetch pinned atlas evidence in shallow clones; recover missing release tags on shallow clones ([\#1809](<https://github.com/lmmx/mibz2/pull/1809>)); verify accepts an exact-head consolidation integration that keeps an idea ([\#1789](<https://github.com/lmmx/mibz2/pull/1789>)); flag and delta headers can no longer lift a flag or pass check ([\#1741](<https://github.com/lmmx/mibz2/pull/1741>)); sensed recovery judges the exact-head card as take-review does ([\#1733](<https://github.com/lmmx/mibz2/pull/1733>)); check names mistyped config.toml settings and the omitted limits\_file ([\#1727](<https://github.com/lmmx/mibz2/pull/1727>)); trim pinned 7T and 9T to six and seven lazy workers on the i9 ([\#1783](<https://github.com/lmmx/mibz2/pull/1783>)); promote bounded-slab 4-lane forward walk to default OpenCells ([\#1775](<https://github.com/lmmx/mibz2/pull/1775>)).

### 0.5.22

30 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0522---2026-11-30>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.21...v0.5.22>)

- The RLE1 run-length decode is a two-load AVX2 kernel (\#1703). On AVX2, `rle::unrle` calls the raw-AVX2 kernel directly: 62-byte strides, two adjacent-byte compares, AVX2 literal copies and run fills, with no `memcpy`, `memset` or `vzeroupper` in its loop.
- The paired run on CI compared `v0.5.21` at `a9616449` with master `91b7d73f` (Benchmark run 46341360671, AMD EPYC 7763 64-Core Processor, 4 CPUs on 2 physical cores, 10 paired rounds, rustc 1.99.1).
- Pre-release physical i9 regression gate: VALID PASS.
- Worker counts: recalibrated, unchanged.
- Features reviewed: `Cargo.toml` and `pyproject.toml` differ from `v0.5.21` only in their version; their features stand as 0.5.21 reviewed them.

**Changes:** sense ideal-parts renewal, permutation atlas and evidence-backed editorial assessment ([\#1663](<https://github.com/lmmx/mibz2/pull/1663>)); name damaged claim, delta, TSV and brief-marker files instead of tracebacks ([\#1720](<https://github.com/lmmx/mibz2/pull/1720>)); check names claim field type and range defects ([\#1712](<https://github.com/lmmx/mibz2/pull/1712>)); mark rewrites exactly the status key; CLI misuse is a usage error ([\#1702](<https://github.com/lmmx/mibz2/pull/1702>)); ship the raw-AVX2 RLE1 unrle as the default AVX2 kernel, switch-free ([\#1703](<https://github.com/lmmx/mibz2/pull/1703>)).

### 0.5.21

30 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0521---2026-11-30>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.20...v0.5.21>)

- The scanner keeps its symbol buffer across a stream's end (\#1594). `Scanner::next` now peeks the 48-bit end-of-stream magic and hands the block reader an empty buffer there, so the 1.80 MiB `syms` allocation survives a stream boundary instead of being freed and reallocated for the next stream (`src/stream.rs` only…
- The paired run on CI compared `v0.5.20` at `6fe898c9` with master `34160f8a` (Benchmark run 46322507590, AMD EPYC 9V74 80-Core Processor, 4 CPUs on 2 physical cores, 10 paired rounds, rustc 1.99.1).
- Pre-release physical i9 regression gate: VALID PASS.
- Worker counts: not required.
- Features reviewed: `Cargo.toml` and `pyproject.toml` differ from `v0.5.20` only in their version; their features stand as 0.5.20 reviewed them.

**Changes:** starved-queue prototype supply and read-only ready-tag hygiene ([\#1676](<https://github.com/lmmx/mibz2/pull/1676>)); pulsed flux generations, rebased from \#1540 onto master ([\#1655](<https://github.com/lmmx/mibz2/pull/1655>)); keep the scanner's syms buffer across a stream's end ([\#1594](<https://github.com/lmmx/mibz2/pull/1594>)).

### 0.5.20

29 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0520---2026-11-29>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.19...v0.5.20>)

- A faster serial scanner (\#1343). The Huffman scanner's lookup table now resolves up to three symbols per root entry from a single `u32` read (10-bit root, three-symbol entries staged as bytes), and the bit reader's refill is pipelined in four steps under the last lookup (`src/huff.rs`, `src/block.rs`, `src/bits.rs`…
- Release tooling (\#1617). The pre-release gate now treats five check-only workflows as non-performance inputs, so editing one no longer voids an exact-pin i9 result; the build, deploy and tag workflows stay fail-closed.
- The paired run on CI compared `v0.5.19` at `d7f1e388` with master `7589e448` (`src/` identical to candidate `513a321d`; Benchmark run 46257510023, Intel Xeon Platinum 8370C @ 2.80GHz, 4 CPUs on 2 physical cores, 10 paired rounds, rustc 1.99.1).
- Pre-release physical i9 regression gate: VALID PASS.
- Worker counts: recalibrated on `513a321d`; shipped trims unchanged.
- Features reviewed: `Cargo.toml` differs from `v0.5.19` only in its version; its features stand as 0.5.19 reviewed them.

**Changes:** add read-only convergence-pressure sensor ([\#1482](<https://github.com/lmmx/mibz2/pull/1482>)); admit regulatory swarm and flux recovery through the sensed recovery projection ([\#1545](<https://github.com/lmmx/mibz2/pull/1545>)); keep release completion pressure persistent at P1 through blocked gates ([\#1341](<https://github.com/lmmx/mibz2/pull/1341>)); treat check-only workflows as non-performance in the preflight ([\#1617](<https://github.com/lmmx/mibz2/pull/1617>)); separate producer and integrator by checkout instance, not agent kind ([\#1562](<https://github.com/lmmx/mibz2/pull/1562>)); make integration deadlocks code-red recovery roots ([\#1566](<https://github.com/lmmx/mibz2/pull/1566>)); bound lease lifetimes, hide pending consolidations, and check owned paths for every zone ([\#1550](<https://github.com/lmmx/mibz2/pull/1550>)); consolidation's excess-idea pool honours Retain obligations ([\#1510](<https://github.com/lmmx/mibz2/pull/1510>)); three-symbol root entries, byte staging and a refill under the last lookup ([\#1343](<https://github.com/lmmx/mibz2/pull/1343>)).

### 0.5.19

29 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0519---2026-11-29>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.18...v0.5.19>)

- Direct Rust `abi3-py310` text mode and streaming `BZ2Decompressor` (\#1397). `mibz2.open()` accepts `"rt"`/`"rb"`/`"r"`; UTF-8 strict text with `newline` in `{None, "", "\n"}` decodes straight from lent `BzReader::fill_buf()` slices into `str` (block-boundary safe, never splitting a multi-byte character or `\r\n`), and…
- Safe direct `BzReader::read_to_end` / `read_to_string` (\#1398).
- No change to the decoder itself. `src/` outside `src/python.rs` and `src/read.rs` is byte-identical to 0.5.18, and the bench binary's machine code differs from 0.5.18's in one function; the worker kernel and trims are unchanged.
- The paired run on CI compared `v0.5.18` at `edf2ceaf` with master `63cd497a` (`src/` identical to candidate `00df0ba3`; Benchmark run 46192094620, AMD EPYC 9V45 96-Core Processor, 4 CPUs on 2 physical cores, 10 paired rounds, rustc 1.99.1).
- Pre-release physical i9 regression gate: VALID PASS.
- Worker counts: recalibrated on `00df0ba3`; shipped trims unchanged.
- Features reviewed: `Cargo.toml` differs from `v0.5.18` only in its version; its features stand as 0.5.18 reviewed them.

**Changes:** direct abi3-py310 text mode and streaming BZ2Decompressor ([\#1397](<https://github.com/lmmx/mibz2/pull/1397>)); brief prints the rule only when this checkout has not seen it ([\#1380](<https://github.com/lmmx/mibz2/pull/1380>)); task-local dependency continuations, no global watcher ([\#1356](<https://github.com/lmmx/mibz2/pull/1356>)); override BzReader read\_to\_end and read\_to\_string with safe direct decode ([\#1398](<https://github.com/lmmx/mibz2/pull/1398>)); v0.5.19's measured bench path is v0.5.18's machine code ([\#1453](<https://github.com/lmmx/mibz2/pull/1453>)).

### 0.5.18

28 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0518---2026-11-28>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.17...v0.5.18>)

- Direct Rust `abi3-py310` Python line and streaming delivery (\#1335). `Reader` in `src/python.rs` tracks `avail_rem` to avoid per-line GIL detach on lent `BzReader::fill_buf()` slices, uses safe 8-byte SWAR newline scanning, and exposes `readline`, block-batched `readlines`, `read_full`, `peek`, `__iter__`, and…
- Skip redundant `within_cap` pre-scan on `[0.10, 0.15)` blocks (\#1246). `OpenCellsOf::invert_runs` skips the separate scalar pre-scan on `lazy_counts_admit` blocks while `Kernel::try_run` enforces the exact same `Cap::dense(n)` inside Pass 1 with `Segmented` fallback (`0` new `unsafe`, 489/489 blocks across all 7 CI…
- Faster block-header scanner (\#1117). Collapses consecutive identical selector runs into `(table, remaining_symbols)` pairs, decodes multiple canonical code-length deltas per LUT lookup, and populates the decode lookup table in a single write pass (`0` new `unsafe`; i9-10900K `phases/wikidata/1` −4.52% wall, 0.9548…
- Safe `Cell` 4× `wire_xor` and overlapping-SIMD register-cursor wire (\#1294). Replaces bounds-checked scalar wiring in `src/open` with safe `Cell` 4× `wire_xor` and overlapping-SIMD register-cursor forward wiring (`0` new `unsafe`).
- AVX2 runs front-end (\#1274). 64-symbol `u64` `vptest` Pass 1 bitmap builder, `[u32; 256]` stack counts (compiling out dead `Runs.per`), and hoisted 128-bit `(f0, f1)` XMM step table (i9 C6 `bench-runs-front-i9` PASS: Wikidata 6T 0.989 \[0.985, 0.993\], zero primary loss, flat peak RSS).
- Clean native `QueuesOf::push_slow` codegen (\#1234).
- The paired run on CI compared `v0.5.17` at `01acd74d` with candidate `7be50513` (Benchmark run 46131501937, AMD EPYC 9V45 96-Core Processor, 4 CPUs on 2 physical cores, 10 rounds, rustc 1.99.1, bench 3.9.0).
- Pre-release physical i9 regression gate: VALID PASS.
- Worker counts: recalibrated on `7be50513`; shipped trims unchanged.
- Features reviewed: none removed in the release; `[features]` holds the same 20 research features as 0.5.17 (\#1268 updated `mtf-fold` and `forward-anchor-lanes` retention notes).

**Changes:** direct Rust abi3-py310 line and streaming delivery ([\#1335](<https://github.com/lmmx/mibz2/pull/1335>)); release merged integration holds at moved descendant PR heads ([\#1303](<https://github.com/lmmx/mibz2/pull/1303>)); release a terminal claim's parked hold after its PR closed unmerged at a moved head ([\#1293](<https://github.com/lmmx/mibz2/pull/1293>)); accept unlimited dict shape from ab env --facts in forward\_adopt ([\#1279](<https://github.com/lmmx/mibz2/pull/1279>)); let take-review resume released or expired PR claims ([\#1215](<https://github.com/lmmx/mibz2/pull/1215>)); bound forward-anchor-lanes Arena to 80 KiB via in-out 4 KiB chunk permutation ([\#1312](<https://github.com/lmmx/mibz2/pull/1312>)); front\_avx2's 64-symbol vptest Pass 1, u32 counts and hoisted XMM steps ([\#1274](<https://github.com/lmmx/mibz2/pull/1274>)); safe Cell 4x wire\_xor and overlapping-SIMD register-cursor wire ([\#1294](<https://github.com/lmmx/mibz2/pull/1294>)); direct selector runs, multi-length code-length LUT and single-write table build ([\#1117](<https://github.com/lmmx/mibz2/pull/1117>)); skip within\_cap pre-scan on \[0.10, 0.15) lazy-admitted blocks, routes unchanged ([\#1246](<https://github.com/lmmx/mibz2/pull/1246>)); clear native push\_slow vzeroupper and record mtf-fold-batch-measure STOP ([\#1234](<https://github.com/lmmx/mibz2/pull/1234>)); the multi-reference scorer recalibration recipes invoke; ab run --unpinned names its CPUs ([\#1353](<https://github.com/lmmx/mibz2/pull/1353>)); bring the mtf-fold and forward-anchor-lanes notes up to their verdicts ([\#1268](<https://github.com/lmmx/mibz2/pull/1268>)).

### 0.5.17

27 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0517---2026-11-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.16...v0.5.17>)

- Recalibrated `OpenCells` admission and direct `Segmented` fallback (\#1222). `OpenCellsOf::cap` in `src/open.rs` now admits run-route blocks in `1/64 = 0.21` (and `< 1/64`) directly to `Segmented` (dropping the dead `[0.21, 0.28)` dense tail and `LazyCells` fallback indirection, `0` new `unsafe`).
- The paired run on CI compared v0.5.16 at `4e261140` with master at `292854d3` (Benchmark run 46069227845, AMD EPYC 7763 64-Core Processor, 4 CPUs on 2 physical cores, 10 rounds, rustc 1.99.1, bench 3.9.0).
- Features reviewed: none was removed; the `[features]` table is unchanged since 0.5.16 (the same 20 research features).
- Worker counts: not recalibrated.

**Changes:** observational agent presence, apart from reservations ([\#1191](<https://github.com/lmmx/mibz2/pull/1191>)); harden run\_requests security and frontier authority gates ([\#1124](<https://github.com/lmmx/mibz2/pull/1124>)); recalibrate OpenCells admission to \[0.10, 0.21) m\<=0.27\*n post-\#1080 ([\#1222](<https://github.com/lmmx/mibz2/pull/1222>)); disjoint 32 KiB slabs, inline LONG fast-path, and noinline run ([\#1217](<https://github.com/lmmx/mibz2/pull/1217>)); L1d-batched packed MTF fold and OutQ16 1008/1024 guard zone, stopped at its local gates ([\#1132](<https://github.com/lmmx/mibz2/pull/1132>)).

### 0.5.16

27 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0516---2026-11-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.15...v0.5.16>)

- Faster decoding of compressible non-Wikidata blocks (\#1175). The Runs route now admits blocks whose alphabet bound is up to three quarters of the block's maximum (from one half), provided at least 12.5% of their symbols are runs in the widened band.
- Faster `BZ2Reader.readall()` from Python (\#1176): read in 1 MiB chunks and joined, with a fast path for `read()`.
- The paired run on CI compared v0.5.15 at `aaaee363` with master at `66511da9` (Benchmark run 46035127124, AMD EPYC 9V74 80-Core Processor, 4 CPUs on 2 physical cores, 10 rounds, rustc 1.99.1, bench 3.9.0).
- Features reviewed: none was removed; the `[features]` table is unchanged since 0.5.15 (the same 20 research features).
- Worker counts: not recalibrated.

**Changes:** widen takes\_runs admission to 75% with 12.5% widened-band guard ([\#1175](<https://github.com/lmmx/mibz2/pull/1175>)); add 1 MiB chunked BZ2Reader.readall() and fast read() path ([\#1176](<https://github.com/lmmx/mibz2/pull/1176>)).

### 0.5.15

27 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0515---2026-11-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.14...v0.5.15>)

- Bounded decoder memory on highly compressible streams (\#1129). Workers now check the 12 MiB ready-output byte cap before starting a block, and the pool of spare output buffers is capped in bytes rather than buffer count.
- Faster fallback inverse BWT construction and precheck on non-Wikidata blocks (\#1080, \#1040). Blocks declined by the open kernel now use a sequential LF column build, unchecked fast fills on verified run records, and AVX2 byte reversal (\#1080), and dense blocks are checked against the open kernel's row and strip caps…
- Single-copy Python reads (\#1033). `Reader::read` copies directly from `BzReader::fill_buf` into Python `bytes`, removing an intermediate buffer allocation and copy (−7.0% at 1 MiB reads and −3.1% at 64 KiB reads at 1 thread on Wikidata ×4, VM).
- Coalesced Huffman scanner (\#1034). Same-selector runs are coalesced with a byte-aligned lookup table, skipped symbol zeroing, and block-level BMI2 dispatch.
- Research features (off by default): `#895` (`ideal-*`), `#1010` (`mtf-fold`), `#1041` (`scan-oracle`), `#1053` (`a6b-endpoint-redesign`), and `#1110` (`forward-anchor-lanes`) leave the default build unchanged.
- The paired run on CI compared v0.5.14 at `7475dafd` with master at `dd935418` (Benchmark run 46008894855, AMD EPYC 9V74 80-Core Processor, 4 CPUs on 2 physical cores, 10 rounds, rustc 1.99.1, bench 3.9.0).
- Stages (1 thread, Wikidata): total 5.92 → 5.85 c/B (−1.1% \[−2.1%, −0.0%\]), led by scanner 0.62 → 0.59 c/B (−5.4% \[−5.8%, −5.1%\]) and MTF + RLE2 1.07 → 1.03 c/B (−4.2% \[−4.8%, −3.6%\]).
- The other corpora: faster on `text` (−3.6% wall / −3.7% CPU at 1T; −2.8% CPU at 2T; −3.6% CPU at 4T), `pattern` (−6.4% / −7.6% / −7.3% wall at 1/2/4T), `random` (−3.9% / −4.2% / −4.2% wall; −3.8% / −5.0% / −5.5% CPU), `records` (−4.0% wall at 1T and 4T; −3.9% / −6.2% CPU), and `runs` (−1.4% CPU at 4T).
- Features reviewed: none was removed in this release.

**Changes:** one-tap copy of a blog post's announcement ([\#1113](<https://github.com/lmmx/mibz2/pull/1113>)); fix mtf\_fold SC oracle store check and shallow-checkout hardening ([\#1138](<https://github.com/lmmx/mibz2/pull/1138>)); gate workers on ready cap and bound free\_out bytes ([\#1129](<https://github.com/lmmx/mibz2/pull/1129>)); reconcile ordinary leases for terminal merged claims ([\#1047](<https://github.com/lmmx/mibz2/pull/1047>)); make submitted work discoverable, transferable and recoverable ([\#974](<https://github.com/lmmx/mibz2/pull/974>)); harden tooling against the initial stress-test gaps; sequential LF column build, trusted fill\_avx2, and AVX2 reverse assembly ([\#1080](<https://github.com/lmmx/mibz2/pull/1080>)); fused endpoint setup, 64K SoA induction and generation-tagged dictionary behind research feature ([\#1053](<https://github.com/lmmx/mibz2/pull/1053>)); single-copy Reader::read via BufRead::fill\_buf ([\#1033](<https://github.com/lmmx/mibz2/pull/1033>)); precheck dense-band cap from run records before first pass ([\#1040](<https://github.com/lmmx/mibz2/pull/1040>)); Forensic L3/RSS dissection and compact-footprint rescue probe of A6b (STOP) ([\#1161](<https://github.com/lmmx/mibz2/pull/1161>)); Walk the open kernel's cycle in four lanes from 16 sampled anchors (research feature) ([\#1110](<https://github.com/lmmx/mibz2/pull/1110>)); coalesced same-selector runs, byte-aligned u8 LUT, zero-skip syms reuse, block-level BMI2 dispatch ([\#1034](<https://github.com/lmmx/mibz2/pull/1034>)); port zero-copy scan oracle and freeze bench-mtf-fold kill-test recipe ([\#1041](<https://github.com/lmmx/mibz2/pull/1041>)); fold MTF/RLE2 front into open kernel first pass behind research feature ([\#1010](<https://github.com/lmmx/mibz2/pull/1010>)); oracles for construction, MTF/RLE2, RLE1/CRC/output and delivery ([\#895](<https://github.com/lmmx/mibz2/pull/895>)).

### 0.5.14

25 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0514---2026-11-25>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.13...v0.5.14>)

- Lazy workers at 5 and 7 threads on the i9 unpinned: 16% and 37% faster, with 58% and 63% less peak memory (\#868).
- Eight lazy workers from 10 threads on the i9 unpinned: 7% faster at 10 and 12 threads (\#878).
- Where it applies: only on the i9-10900K workstation, unpinned.
- The paired run on CI compared v0.5.13 at 4a4a1c22 with master at bb08b983 (Benchmark run 45587502720, Intel Xeon 6973P-C, 4 CPUs on 2 physical cores, 10 rounds, bench 3.9.0).
- Stages: one thread's total is 11.22 c/B in both builds, and no stage moved.
- The other corpora: `records` at 1 and 2 threads and `text` at 4 were marked faster, and nothing slower.
- Features reviewed: none was removed in this release.

**Changes:** eight lazy workers from 10 threads on the i9 unpinned ([\#878](<https://github.com/lmmx/mibz2/pull/878>)); lazy workers at 5 and 7 threads on the i9 unpinned (the plan's own workers) ([\#868](<https://github.com/lmmx/mibz2/pull/868>)); Wikidata block structure against the Open kernel's per-block cost ([\#805](<https://github.com/lmmx/mibz2/pull/805>)).

### 0.5.13

22 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0513---2026-11-22>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.12...v0.5.13>)

- A faster block reader: 2% faster on one thread, and 11–14% faster at 8–10 threads (\#745).
- The worker counts are unchanged. The recalibration ran on master at \#739 and \#745.
- Features reviewed: none was removed in this release.

**Changes:** portable CRC sliced by 16, its lookups XORed as a balanced tree ([\#763](<https://github.com/lmmx/mibz2/pull/763>)); the default path's block reader from Carbon's cycle 37: an L1-resident Huffman decoder and leaner block headers ([\#745](<https://github.com/lmmx/mibz2/pull/745>)); Wormhole's plateau stack: owned run-route output, in-place RLE1, tiled CRC, a 12 MiB ready cap and a ready ring ([\#739](<https://github.com/lmmx/mibz2/pull/739>)).

### 0.5.12

22 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0512---2026-11-22>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.11...v0.5.12>)

- The Open kernel's construction stack (\#719, on \#714): 2–5% faster at 8, 10, 16 and 20 threads on the i9, with about 18% less retained scratch per worker.
- The paired run on CI: within noise on every corpus.
- The worker-count recalibration: no trim moves.
- Release scaling against 0.5.11: +4.3% at 8 threads, +2.7% at 10, +2.3% at 16, +1.9% at 20.

**Changes:** construction stack, GradedHandle/Prefix15 ([\#714](<https://github.com/lmmx/mibz2/pull/714>), [\#719](<https://github.com/lmmx/mibz2/pull/719>)).

### 0.5.11

21 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0511---2026-11-21>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.10...v0.5.11>)

- Dense-block admission (\#703): peak memory about 28% lower from 8 to 20 threads on the i9, and faster too.
- Release scaling against 0.5.10: +2.1% at 8 threads, +4.2% at 10, +3.6% to +4.8% at 12 to 20.

**Changes:** why each release happened: changelog notes and linked posts on the History page ([\#702](<https://github.com/lmmx/mibz2/pull/702>)); admit dense blocks (width certificate) with producer buffers in edges ([\#703](<https://github.com/lmmx/mibz2/pull/703>)).

**Read:** [Admitting dense blocks to the Open kernel: 29% less peak memory](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-21-a-memory-gain-is-a-gain/index.md>)

### 0.5.10

21 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0510---2026-11-21>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.9...v0.5.10>)

- The Open kernel's memory diet (\#692): 5–8% faster from 6 to 10 threads on the i9, at about 0.89 of the peak memory.
- The worker-count recalibration: no trim moves.
- Release scaling against 0.5.9: +6.5% at 8 threads, +9.0% at 10, +5.2% to +7.4% at 12 to 20.

**Changes:** memory diet, Endpoint in edges and queues in out ([\#692](<https://github.com/lmmx/mibz2/pull/692>)).

**Read:** [Besieging hard problems: cheap checks first, after the Riemann proof](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-21-besieging-hard-problems/index.md>)

### 0.5.9

21 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#059---2026-11-21>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.8...v0.5.9>)

- 0.5.8's worker-count recalibration: one change, unpinned at 4 threads on the measured i9.

**Changes:** the lazy kernel at 4 threads on the measured i9, unpinned ([\#678](<https://github.com/lmmx/mibz2/pull/678>)).

**Read:** [Fast alone, slow in a crowd: which speed-ups survive many cores](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-21-fast-alone-slow-in-a-crowd/index.md>)

### 0.5.8

21 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#058---2026-11-21>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.7...v0.5.8>)

**Changes:** fixed-width queue fill, Vec16 queues and the 16-byte emit ([\#668](<https://github.com/lmmx/mibz2/pull/668>)).

**Read:** [Sixteen at a stroke: fixed-width writes that stop the processor guessing](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-21-sixteen-at-a-stroke/index.md>)

### 0.5.7

19 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#057---2026-11-19>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.6...v0.5.7>)

A kernel release. On LazyCells' admitted blocks (r/n from 1/64 to 0.15: Wikidata and other repetitive data), the workers now invert with the open kernel.

- Corpora with no admitted block (27 cells): pooled 1.0003 \[0.9954, 1.0051\], with no cell flagged.
- Guard corpora with admitted blocks (12 cells): no slowdown under Holm; points 0.982–1.006.
- The worker trims were recalibrated for the new kernel.
- The paired run on CI (the last tag against master, Benchmark run 44588824608, AMD EPYC 7763, 4 cores) is neutral.
- 0.5.7's worker-count recalibration: one change, at 6 threads on the measured i9.

**Changes:** the lazy kernel at 6 threads on the measured i9, pinned and unpinned ([\#642](<https://github.com/lmmx/mibz2/pull/642>)); the open kernel as the workers' kernel on LazyCells' admitted blocks ([\#630](<https://github.com/lmmx/mibz2/pull/630>)).

**Read:** [Open Returns: decoding a block from a tenth of its rows](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-19-open-returns/index.md>)

### 0.5.6

18 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#056---2026-11-18>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.5...v0.5.6>)

A kernel release: Cells' writer reads its rules once.

- Cells writes each full-period block in one scan of its rules (study 5, \#579; \#581).
- The worker trims are unchanged, without a recalibration.

**Changes:** write each full-period block in one scan of its rules (study 5, \#579) ([\#581](<https://github.com/lmmx/mibz2/pull/581>)).

### 0.5.5

18 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#055---2026-11-18>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.4...v0.5.5>)

A kernel release: the lazy kernel admits more blocks, so fewer of them take the T-vector walk.

- Wider admission for the lazy kernel (\#559). `LazyCells`, the workers' kernel from `LAZY_FROM_THREADS` threads and on the trimmed i9 plans, admits blocks up to r/n 0.15 (3 run records in 20 rows), not 0.10, with a budget of 0.32 n cells, not 0.16 n; the sparse gate is Cells' own.
- The release check, run 44290437026 on an AMD EPYC 9V74: one primary row flagged, Wikidata at 1 thread, +1.6% (+0.0, +3.1), at the edge of noise; \#559's only footprint at 1 thread is one branch a block.

**Changes:** wider admission for the lazy kernel, to r/n 0.15 with a budget of 0.32 n ([\#559](<https://github.com/lmmx/mibz2/pull/559>)).

### 0.5.4

17 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#054---2026-11-17>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.3...v0.5.4>)

A plan release: on the measured i9, the trimmed workers now fire by how the process is placed.

- The trimmed workers by mode (\#537). Pinned (one CPU on each of exactly the threads asked, no two on a core, as every sweep measured): lazy 7/28 at 10 threads (0.881 to 0.889 of lazy 10/40), lazy 6/24 at 8 (0.925 of lazy 8/32), eager 5/20 at 6 (0.938 of eager 6/24) and eager 3/12 at 4 (0.959 of eager 4/16).
- The machine read once a process (\#545). The machine-wide facts (the L3, cpuinfo's CPU identities and the topology of every CPU present and online) are cached on first use.
- The release check. Its first run, 44095874788 on an Intel Xeon 8370C, caught \#537's per-decoder sysfs and cpuinfo reads at 4 to 8 threads (0.5 to 1 ms a default decoder on a 4-CPU runner): 4-thread small inputs were 3.8–5.8% slower.

**Changes:** read the machine once a process ([\#545](<https://github.com/lmmx/mibz2/pull/545>)); on the measured i9, six lazy workers at 8 threads asked and five at 6 ([\#537](<https://github.com/lmmx/mibz2/pull/537>)).

**Read:** [Modelling the cache to rightsize workers](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-17-modelling-the-cache-to-rightsize-workers/index.md>), [Raising the knee: scaling throughput to the limit of physical cores](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-17-raising-the-knee/index.md>)

### 0.5.3

17 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#053---2026-11-17>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.2...v0.5.3>)

A plan release: on the measured i9, from 10 threads asked, the decoder runs seven lazy workers with 28 blocks in flight.

- Seven lazy workers from 10 threads asked (\#524). It applies only on the measured profile (the i9-10900K: 10 cores, 20 CPUs, a 20 MiB L3, no cpu.max limit), in place of 9 workers with 36 blocks past the cores and 10 with 40 at exactly 10.
- That run's 10-thread row doesn't measure the trim. It pinned the 10-thread cells to CPUs 0–9, and 0.5.3 recognised the machine through the process's affinity, so pinned it declined the trim and built 10 workers (0.5.2 over 0.5.3: 0.984 \[0.957, 1.011\]).

**Changes:** on the measured i9, seven lazy workers from 10 threads asked, with the window sized to them ([\#524](<https://github.com/lmmx/mibz2/pull/524>)); a 12-byte rules arm (W12LazyCells), the lazy induction storing each rule's children packed ([\#506](<https://github.com/lmmx/mibz2/pull/506>)).

### 0.5.2

16 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#052---2026-11-16>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.1...v0.5.2>)

A plan release: past the physical cores, the decoder runs one lazy worker fewer than the cores, and sizes its in-flight window by the workers.

- One lazy worker a core but one, past the cores (\#481). It applies only on the measured profile (10 cores, as on the i9-10900K).
- The toolchain is pinned to rustc 1.99.1 (\#504) for CI, the bench, the wheels and workstation runs.

**Changes:** the lazy kernel's induction, recorded block by block (induction-trace) ([\#486](<https://github.com/lmmx/mibz2/pull/486>)); past the cores, one lazy worker a core but one, with the window sized to the workers ([\#481](<https://github.com/lmmx/mibz2/pull/481>)); Pin the Rust toolchain to 1.99.1 for CI, bench, wheels and workstation runs ([\#504](<https://github.com/lmmx/mibz2/pull/504>)).

### 0.5.1

16 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#051---2026-11-16>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.5.0...v0.5.1>)

A plan release: the decoder now uses one block a thread (workers, with lazy letters) instead of teams at 10 threads, and past the physical cores on machines with 8 to 10 of them.

- Workers at 10 threads (\#462). `WORKERS_BELOW_THREADS` goes from 10 to 11.
- One lazy worker a core past the cores (\#468). With more threads than physical cores, on a machine with 8 to 10 of them, the plan is `Workers(physical cores)`: the hyperthreads stay idle, because two workers on one core share its L1 and L2.
- So on the i9, one block a thread now runs at every thread count from 6 to 20: eager Cells at 6–7, lazy letters from 8.
- The paired runbook bench, CI (4 CPUs, Xeon Platinum 8370C; run 43836782266, v0.5.0 → master 3dff14b): level, as expected for changes that only act at 10 threads or more.
- Research features reviewed: `memory-lever`'s run is read and its lazy arm promoted, so it is to go in its own PR; `trace`, `wait-stats`, `walk-stats`, `dose` and `phase-counters` stay.

**Changes:** Past the physical cores, on 8 to 10 of them: lazy workers, one a core ([\#468](<https://github.com/lmmx/mibz2/pull/468>)); Workers with lazy letters at 10 threads; teams only past the physical cores ([\#462](<https://github.com/lmmx/mibz2/pull/462>)).

### 0.5.0

16 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#050---2026-11-16>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.4.0...v0.5.0>)

- Lazy letters (\#452): from 8 threads, Cells' induction keeps a slot for a letter only while the letter is live, so the pool peaks at about 0.32 of the letters (right-end order) instead of all of them.

**Changes:** Workers invert with lazy letters from 8 threads ([\#452](<https://github.com/lmmx/mibz2/pull/452>)); Lazy letters: just-in-time memory for induction ([\#451](<https://github.com/lmmx/mibz2/pull/451>)).

**Read:** [Lazy letters: just-in-time memory for induction](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-16-lazy-letters/index.md>)

### 0.4.0

15 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#040---2026-11-15>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.3.4...v0.4.0>)

A soundness and memory release.

- The breaking change: `Kernels` can no longer claim a CPU feature from safe code (\#431, below).
- Less memory per block: Cells holds 22% less memory per block than 0.3.4 (\#433), with output, plan and speed unchanged.
- Research features trimmed: \#432 removes `slot24` and trims `phase-counters`.
- The paired runbook bench, CI: v0.3.4 against v0.4.0 (run 43754741304), to follow.
- `Kernels` can no longer claim a feature the CPU lacks from safe code (\#340). Its fields `avx2` and `clmul` were public, so safe code could build `Kernels { avx2: true, .. }` on a CPU without AVX2 and reach `#[target_feature]` code through the public decoders: undefined behaviour.

**Changes:** bottom slots in the dead output buffer, rule positions in the dead top slots ([\#433](<https://github.com/lmmx/mibz2/pull/433>)); Research features: remove slot24, trim phase-counters, retention notes ([\#432](<https://github.com/lmmx/mibz2/pull/432>)); private fields, so safe code can't claim a CPU feature ([\#340](<https://github.com/lmmx/mibz2/pull/340>), [\#431](<https://github.com/lmmx/mibz2/pull/431>)).

### 0.3.4

15 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#034---2026-11-15>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.3.3...v0.3.4>)

A plan release: the team threshold moves (\#425, docs/RELEASING.md §5a, \#426).

- The decision. The 9-thread CPU cost was over the rule's 10%, so the move went to Louis, who chose teams from 10.
- The PR's own CI bench (run 43732867824, AMD EPYC 9V45, 4 vCPU on 2 cores, 10 paired rounds), \#425's head against its base: CI's runners have 2 physical cores, so both arms run the same plan and the bench cannot see the change.
- The release's CI bench (run 43737282330, Intel Xeon Platinum 8573C, 4 vCPU on 2 cores, 10 paired rounds), v0.3.3 (1244d1a9) → master e18ccafc, the v0.3.4 tag commit.

**Changes:** Parallel plan: workers below 10 threads on their own cores; teams from 10 ([\#425](<https://github.com/lmmx/mibz2/pull/425>)); Bench, tooling and runbook changes: the crossover recipe, queued ([\#422](<https://github.com/lmmx/mibz2/pull/422>), [\#424](<https://github.com/lmmx/mibz2/pull/424>), [\#423](<https://github.com/lmmx/mibz2/pull/423>), [\#428](<https://github.com/lmmx/mibz2/pull/428>), [\#426](<https://github.com/lmmx/mibz2/pull/426>), [\#421](<https://github.com/lmmx/mibz2/pull/421>)).

### 0.3.3

15 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#033---2026-11-15>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.3.2...v0.3.3>)

A memory-traffic release for Cells.

- The census (\#414, the bench corpus `wikidata`, 431 blocks, 196 admitted by Cells, counts and no timing): slot bytes in both orders 443.6 → 310.5 MB (0.700), 0.63 B less per output byte; the induction's buffer lines (slots, arena words and rules used) 9.64 M → 7.56 M (0.784).
- The PR's own CI bench (run 43719302600, AMD EPYC 9V45, 4 vCPU on 2 cores, 10 paired rounds), \#414's head against its base: `wikidata` CPU −3.3% (−5.8, −0.8) at 4 threads, and amplification at 4 threads −3.2% (−5.6, −0.8); wall −0.1%, −0.2% and −1.8% at 1, 2 and 4 threads, each interval including no change.
- The release's CI bench (run 43723600944, AMD EPYC 9V45, 4 vCPU on 2 cores, 10 paired rounds), v0.3.2 (42c2aa6e) → master 898535524, which differs from the v0.3.3 tag only in the version bump.

**Changes:** Cells induction: 8-byte bottom slots, a letter's length and word read through its top slot ([\#414](<https://github.com/lmmx/mibz2/pull/414>)); Queue, record and docs changes: 0.3.2's release-scaling queue entry and record ([\#415](<https://github.com/lmmx/mibz2/pull/415>), [\#417](<https://github.com/lmmx/mibz2/pull/417>), [\#416](<https://github.com/lmmx/mibz2/pull/416>), [\#419](<https://github.com/lmmx/mibz2/pull/419>), [\#420](<https://github.com/lmmx/mibz2/pull/420>)).

**Read:** [Removing duplicated interval lengths and text references](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-15-bottom-slots/index.md>)

### 0.3.2

15 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#032---2026-11-15>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.3.1...v0.3.2>)

A memory release for Cells.

- The census (\#408, the bench corpus `wikidata`, 431 blocks, 196 admitted by Cells): slots touched 31.5 M → 22.2 M (−29.7%).
- The paired runbook bench, CI (run 43717843002, Intel Xeon Platinum 8573C, 4 vCPU on 2 cores, 10 paired rounds), v0.3.1 → master: `wikidata` peak RSS 33 → 30 MB, 75 → 62 MB and 118 → 97 MB at 1, 2 and 4 threads (−9.6%, −14.6% and −14.5%); wall −0.2%, +0.5% and −0.4%, each interval including no change.

**Changes:** Cells induction: recycle the dead front slot instead of taking a fresh one ([\#408](<https://github.com/lmmx/mibz2/pull/408>)).

**Read:** [Reduce, reuse, recycle: hand-me-down slots for every fragment of text](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-15-slot-recycling/index.md>)

### 0.3.1

14 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#031---2026-11-14>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.3.0...v0.3.1>)

A memory-traffic release for Cells.

- The paired runbook bench, CI (run 43646276187, AMD EPYC 9V45, 4 vCPU), v0.3.0 → master: `wikidata` −4.3% (−7.5, −1.0), −3.1% (−5.4, −0.6) and −4.0% (−6.0, −2.0) at 1, 2 and 4 threads; peak RSS −4.5%, −3.0% and −12.7%.
- The i9-10900K, forced Workers + Cells: 20 B ÷ 24 B wall 0.980 at 1 thread, 0.957 at 4, 0.926 at 6 and 0.911 at 10.
- Why: the memory-dose and working-set tests (\#387, \#390) showed that Workers + Cells is bound by DRAM traffic at 4 threads and up: 1.25 DRAM bytes per output byte with one block in flight, 15.5 at 4, 24.2 at 10.

**Changes:** the 20-byte slot (buffer diet step 1), and bench-cells-diet ([\#391](<https://github.com/lmmx/mibz2/pull/391>)); Cells memory-dose experiment: dose feature, recipe and analysis ([\#387](<https://github.com/lmmx/mibz2/pull/387>)).

### 0.3.0

14 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#030---2026-11-14>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.9...v0.3.0>)

A speed release for Wikidata-like data on up to 4 decoding threads.

- The paired runbook bench, CI (run 43604267716, Intel Xeon Platinum 8573C, 4 vCPU), v0.2.9 → master: `wikidata` −11.9% (−13.6, −10.2), −10.1% (−11.1, −9.0) and −10.3% (−11.9, −8.8) at 1, 2 and 4 threads; no other corpus slower in any cell.
- The gate it merged under: Wikidata decided.
- Downstream: wikidata-pq\#225 (`BZ2_THREADS_CAP` 4, so the split's decoder runs Cells): the split's release ETA 1h20m56s → 1h16m46s (−5.3% ±1.9%), parity passed.

**Changes:** initialise every MTF base with Rust 1.100 Clippy; iterate checked packet path for Rust 1.100 Clippy; account for AVX2 run fill slack in retained tables; validate retained allocations by worker route history; Cells (Rauzy–Veech induction) as the Workers plan's inverse, with a sparse admission gate ([\#383](<https://github.com/lmmx/mibz2/pull/383>)).

### 0.2.9

10 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#029---2026-11-10>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.8...v0.2.9>)

A speed release for many-core machines.

- Team paths read run records (\#359). Since 0.2.8 the one-thread `Segmented` kernel has built its backward table from run records, without writing the last column.
- Admission by the bound and the share of run symbols (\#353). A short block of high-entropy data keeps the column instead of taking the run records, which cost it 10–11% more instructions.
- The move-to-front list in one page (\#358). `mtf_checkpoints_avx2`'s list is aligned to 512 bytes, so it no longer straddles a page in 4 of its 64 possible layouts.
- Harness only (\#356). `ab summary` reads a record's top-level fields only (bench 3.8.1).
- The paired run against 0.2.8 (CI, Intel Xeon Platinum 8370C, 4 CPUs on 2 cores, run 42858124938, 10 paired rounds): no change detected at 1, 2 and 4 threads on any corpus.

### 0.2.8

10 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#028---2026-11-10>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.7...v0.2.8>)

A speed release. On the Wikidata sample a decode is 12–19% faster on CI's runner, from a new path for blocks of few symbols (\#324) and a faster table build (\#312).

- Blocks of few symbols (\#324). On a block with at most one symbol per two rows of its bound, the default `Segmented` kernel, which decodes a block on one thread, no longer writes the last column.
- The table build (\#312). The T-vector build cuts its 16-row windows into runs, with a cheap classifier for high-entropy windows.
- The i9-10900K (\#316). At 10 threads on exactly that machine (its CPU model and topology, AVX2 and CLMUL, Linux x86-64, an unlimited quota), the default is now the guarded service core.
- Harness only (\#350). The bench harness can hold a spinner on a spare CPU for a workstation run (`ab run --hold-cpu`, bench 3.8.0).

**Changes:** run-record front and LF table on blocks of few symbols, walked backward ([\#324](<https://github.com/lmmx/mibz2/pull/324>)); guarded service core as the default on the i9-10900K, target-gated ([\#316](<https://github.com/lmmx/mibz2/pull/316>)); the build's windows cut into runs, with a cheap classifier for high-entropy windows ([\#312](<https://github.com/lmmx/mibz2/pull/312>)); count the cooperative waits (wait-stats feature, off by default); the spin hypothesis for the i9 slow mode not confirmed ([\#311](<https://github.com/lmmx/mibz2/pull/311>)); optional held spinner for workstation runs (W1) ([\#350](<https://github.com/lmmx/mibz2/pull/350>)).

### 0.2.7

9 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#027---2026-11-09>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.6...v0.2.7>)

A safety release. A parallel `BzReader` whose source panics now fails its next read, instead of waiting for ever (\#278).

- The fix (\#278). A parallel reader reads its source on a thread of its own.
- Tests only (\#275, Guardian D047; and \#273, D042). A deterministic test unwinds a pipelined team's worker at three points and checks what the reader gets, with a mutant that the test kills, a Miri filter, and the provenance of the pipeline's fuzz entry.

**Changes:** a parallel BzReader's source panicking cancels the decode instead of stranding the reader ([\#278](<https://github.com/lmmx/mibz2/pull/278>)); deterministic worker-unwind test for M12, Miri filter, provenance (Guardian D047) ([\#275](<https://github.com/lmmx/mibz2/pull/275>)); pipeline fuzz candidates and invariant-mutation evidence for 0.2.6's default (Guardian D042) ([\#273](<https://github.com/lmmx/mibz2/pull/273>)).

### 0.2.6

7 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#026---2026-11-07>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.5...v0.2.6>)

On a machine with 10 physical cores and a 20 MiB L3, such as the i9-10900K, the decoder now pipelines its three teams of three at 10 or more threads: each team's leader undoes one block's RLE1 and checks its CRC, and runs the next block's move-to-front, while its helpers build and walk the block between (\#247).

**Read:** [Pipelined teams: how mibz2 0.2.6 decodes 7% faster on ten cores](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-07-pipelined-teams/index.md>)

### 0.2.5

6 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#025---2026-11-06>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.4...v0.2.5>)

On a machine with 10 physical cores and a 20 MiB L3, such as the i9-10900K, the decoder now splits 10 or more threads into three teams of three, where it used to split them into four teams of two (\#234).

**Changes:** three teams of three at 10 threads on a 10-core, 20 MiB-L3 machine ([\#234](<https://github.com/lmmx/mibz2/pull/234>)).

**Read:** [Why mibz2 stops scaling at eight threads, and why three teams help](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-07-why-mibz2-stops-scaling/index.md>)

### 0.2.4

5 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#024---2026-11-05>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.3...v0.2.4>)

The move-to-front decode keeps the first 32 bytes of its list in two registers, so a move whose index is below 32 no longer writes the list to memory and reads it back.

**Changes:** libbzip2's two-level list, its first 32 bytes in two registers ([\#207](<https://github.com/lmmx/mibz2/pull/207>)).

### 0.2.3

5 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#023---2026-11-05>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.2...v0.2.3>)

### 0.2.2

5 November 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#022---2026-11-05>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.1...v0.2.2>)

The inverse BWT's walk, the move-to-front decode and the Huffman scanner are each faster, and a decode keeps more blocks in flight per thread.

**Changes:** walk blocks under MIN\_SEGMENTED plainly at every setting, as the decoder does ([\#200](<https://github.com/lmmx/mibz2/pull/200>)); complete traces under a team plan; --teams K, checked in CI ([\#116](<https://github.com/lmmx/mibz2/pull/116>)); the symbol loop keeps the bit reader's state in registers ([\#204](<https://github.com/lmmx/mibz2/pull/204>)); the staged walk tests each lane's start flag, without the deferred flags ([\#181](<https://github.com/lmmx/mibz2/pull/181>)); the default window is 4 blocks a thread, not 2 ([\#180](<https://github.com/lmmx/mibz2/pull/180>)); the move-to-front list holds the bytes, not their indices ([\#172](<https://github.com/lmmx/mibz2/pull/172>)); the room walk tests its flags once an offset and stages its bytes in one tile ([\#171](<https://github.com/lmmx/mibz2/pull/171>)); a run of at most 64 bytes is two vector stores, not a memset call ([\#170](<https://github.com/lmmx/mibz2/pull/170>)); Segmented inverts in place over ll; rle is never allocated ([\#164](<https://github.com/lmmx/mibz2/pull/164>)); the room walk's pass steps eight lanes a turn, handovers after ([\#157](<https://github.com/lmmx/mibz2/pull/157>)).

**Read:** [Huffman decoding in mibz2: keeping the bit buffer in a register](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/blog/2026-11-05-huffman-bit-buffer/index.md>)

### 0.2.1

30 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#021---2026-10-30>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.2.0...v0.2.1>)

The one-core inverse-BWT table build now writes each entry in one pass.

**Changes:** the one-core build in one pass ([\#114](<https://github.com/lmmx/mibz2/pull/114>)).

### 0.2.0

29 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#020---2026-10-29>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.1.6...v0.2.0>)

The parallel decoder now shares each block between two threads on machines that have the cores for it.

- `parallel::Plan`, `StreamDecoder::planned` and `BzReader::parallel_planned` (\#105): choose the plan by hand.
- `mtf::mtf_checkpoints` and `mtf::CHECKPOINT` (\#101).

**Changes:** Cooperative inverse BWT, chosen automatically ([\#101](<https://github.com/lmmx/mibz2/pull/101>), [\#103](<https://github.com/lmmx/mibz2/pull/103>), [\#104](<https://github.com/lmmx/mibz2/pull/104>), [\#105](<https://github.com/lmmx/mibz2/pull/105>), [\#106](<https://github.com/lmmx/mibz2/pull/106>)).

### 0.1.6

29 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#016---2026-10-29>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.1.5...v0.1.6>)

An instrumentation release. Decoding is unchanged from 0.1.5: in one paired run of the two tags on one runner, every corpus decodes to the same bytes, no change in wall time was detected at any thread count, and the resource assessment found no change in CPU or peak memory.

**Changes:** `trace`: the parallel decoder's own timeline ([\#53](<https://github.com/lmmx/mibz2/pull/53>), [\#70](<https://github.com/lmmx/mibz2/pull/70>)); The walk sweep's controls ([\#41](<https://github.com/lmmx/mibz2/pull/41>), [\#49](<https://github.com/lmmx/mibz2/pull/49>)); 0.1.5's walk signatures kept ([\#97](<https://github.com/lmmx/mibz2/pull/97>)).

### 0.1.5

27 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#015---2026-10-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.1.4...v0.1.5>)

The inverse BWT's walk now runs in passes at a shared output offset, after libsais's chain decode.

- The journal: the external research reports and a source-grounded synthesis of them (\#33).

**Changes:** The walk in passes with a shared offset ([\#37](<https://github.com/lmmx/mibz2/pull/37>)); Bench 1.2.0: a paired per-stage table ([\#35](<https://github.com/lmmx/mibz2/pull/35>)).

### 0.1.4

27 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#014---2026-10-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.1.3...v0.1.4>)

**Changes:** 16 equal last-column bytes linked with one 16-wide store ([\#7](<https://github.com/lmmx/mibz2/pull/7>), [\#32](<https://github.com/lmmx/mibz2/pull/32>)).

### 0.1.3

27 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#013---2026-10-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.1.2...v0.1.3>)

**Changes:** every alternative on master's run, single-threaded decoders shown as their 1-thread runs ([\#26](<https://github.com/lmmx/mibz2/pull/26>)); up to two symbols a table lookup, four lookups a refill ([\#8](<https://github.com/lmmx/mibz2/pull/8>), [\#24](<https://github.com/lmmx/mibz2/pull/24>)); each lane's next T-vector entry prefetched as soon as its row is known, 32 lanes and 512 segments ([\#21](<https://github.com/lmmx/mibz2/pull/21>)).

### 0.1.2

27 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#012---2026-10-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.1.1...v0.1.2>)

**Changes:** the segment starts flagged in their own T-vector entries, raw per-lane write pointers, no idle-lane test until the last segments ([\#12](<https://github.com/lmmx/mibz2/pull/12>)).

### 0.1.1

27 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#011---2026-10-27>) · [its diff](<https://github.com/lmmx/mibz2/compare/v0.1.0...v0.1.1>)

### 0.1.0

27 October 2026 · [the CHANGELOG](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#010---2026-10-27>) · [its diff](<https://github.com/lmmx/mibz2/releases/tag/v0.1.0>)

**Changes:** the Python package: `decompress`, `open` (a buffered binary file over a path or a binary file object) and `BZ2Reader.verified`, true only once a read reaches the end with every CRC matched; `DecodeError`; abi3 wheels for Python 3.10+ on Linux x86-64 and aarch64, macOS x86-64 and arm64, and Windows x64 ([\#1](<https://github.com/lmmx/mibz2/pull/1>)).

<!-- mibz2-bench -->
## Benchmark: mibz2 decoder

**head `c9271d2` against base `b7f148a`** (the merge base with master): 10 paired rounds on one runner · [run](https://github.com/lmmx/mibz2/actions/runs/46938755037)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each build at each thread count (`ab run`: the base's harness binary as the arm `mibz2@base/ab`, so both builds run in the same process shape), the builds' order alternating. **Change** is head over base: the geometric mean of the rounds' paired ratios and its 95% interval; − is faster, and **faster** or **slower** where the interval excludes no change. 1-thread runs are pinned to one CPU.

| corpus | threads | wall, base → head (median) | wall change | CPU change | peak RSS, base → head | head MB/s | same bytes |
|---|--:|--:|--:|--:|--:|--:|---|
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.466 → 0.465 s | +1.3% (−2.1%, +4.8%) | +1.2% (−2.2%, +4.7%) | 27 → 24 MB (−11.7% **less**) | 451 | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.262 → 0.259 s | −1.0% (−2.3%, +0.3%) | −1.2% (−1.7%, −0.7%) **faster** | 54 → 52 MB (−3.9%) | 809 | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.220 → 0.218 s | +1.5% (−4.6%, +7.9%) | −0.3% (−1.5%, +0.9%) | 84 → 77 MB (−8.3% **less**) | 961 | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 → 0.018 s | −1.0% (−2.8%, +0.8%) | −0.6% (−2.4%, +1.2%) | 30 → 29 MB (−1.3% **less**) | 1,093 | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 → 0.021 s | −3.0% (−4.9%, −1.2%) **faster** | −3.0% (−4.6%, −1.4%) **faster** | 30 → 29 MB (−1.3% **less**) | 943 | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 → 0.022 s | −2.6% (−4.3%, −1.0%) **faster** | −2.4% (−4.1%, −0.6%) **faster** | 30 → 30 MB (−1.0% **less**) | 920 | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 → 0.031 s | −0.6% (−2.8%, +1.7%) | −0.7% (−2.8%, +1.4%) | 12 → 11 MB (−12.3% **less**) | 637 | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 → 0.020 s | −7.7% (−15.7%, +1.1%) | −10.2% (−12.0%, −8.4%) **faster** | 21 → 18 MB (−12.7% **less**) | 1,000 | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 → 0.021 s | −11.9% (−17.5%, −6.0%) **faster** | −15.7% (−21.4%, −9.5%) **faster** | 36 → 33 MB (−13.0% **less**) | 920 | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.120 → 0.120 s | −0.1% (−0.5%, +0.3%) | −0.0% (−0.4%, +0.3%) | 23 → 20 MB (−11.5% **less**) | 67 | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.073 → 0.070 s | −2.1% (−3.7%, −0.5%) **faster** | −1.8% (−3.3%, −0.3%) **faster** | 38 → 36 MB (−7.6% **less**) | 114 | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 → 0.058 s | −3.5% (−5.5%, −1.4%) **faster** | −4.2% (−5.4%, −2.9%) **faster** | 48 → 43 MB (−9.3% **less**) | 138 | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.133 → 0.134 s | +1.1% (−0.4%, +2.6%) | +1.0% (−0.4%, +2.5%) | 23 → 20 MB (−11.9% **less**) | 72 | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.081 → 0.080 s | −2.4% (−4.8%, −0.0%) **faster** | −2.6% (−4.5%, −0.7%) **faster** | 42 → 38 MB (−9.0% **less**) | 120 | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.070 → 0.066 s | −7.4% (−11.7%, −3.0%) **faster** | −4.2% (−7.0%, −1.2%) **faster** | 54 → 49 MB (−10.0% **less**) | 146 | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 → 0.011 s | +0.3% (−4.8%, +5.6%) | −0.2% (−4.7%, +4.5%) | 19 → 19 MB (−0.6% **less**) | 881 | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 → 0.014 s | −2.0% (−3.3%, −0.7%) **faster** | −2.1% (−2.8%, −1.4%) **faster** | 20 → 20 MB (−0.7% **less**) | 694 | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 → 0.015 s | −4.2% (−6.6%, −1.7%) **faster** | −3.6% (−5.5%, −1.5%) **faster** | 20 → 20 MB (−0.5%) | 683 | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.061 → 0.059 s | −4.3% (−5.4%, −3.3%) **faster** | −4.3% (−5.3%, −3.2%) **faster** | 18 → 15 MB (−16.8% **less**) | 271 | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.048 → 0.046 s | −3.1% (−7.4%, +1.5%) | −4.3% (−6.6%, −1.9%) **faster** | 35 → 32 MB (−9.7% **less**) | 344 | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.042 → 0.043 s | +0.6% (−3.2%, +4.4%) | −5.2% (−8.1%, −2.2%) **faster** | 57 → 51 MB (−10.3% **less**) | 372 | yes |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

### Resources: CPU per byte and scaling, the `wikidata` corpus

**Assessment:** Better (memory), and no measure worse.

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | base MB/s | base CPU ns/B | base amplification | base efficiency | head MB/s | head CPU ns/B | head amplification | head efficiency | amplification, head over base |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 1: pinned to CPU 1 | 450 | 2.23 | 1 | – | 451 | 2.23 | 1 | – |  |
| 2: CPUs 0,2, one a core | 802 | 2.46 | 1.10× (1.09–1.11) | 89% | 809 | 2.43 | 1.08× (1.04–1.12) | 91% | −2.4% (−5.6%, +1.0%) |
| 4: all 4 CPUs, sharing SMT siblings | 953 | 3.89 | 1.75× (1.73–1.76) | 53% | 961 | 3.90 | 1.72× (1.67–1.77) | 53% | −1.5% (−4.8%, +1.9%) |

**Best:** base at 4 threads (953 MB/s); head at 4 threads (961 MB/s); head's best against base's, wall: +1.5% (−4.6%, +7.9%).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

<details><summary>How to read it, and what it cannot show</summary>

- **The four comparisons the assessment reads,** declared in bench/report.py (`assessment`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run.
- **A trade-off is not a failure.** Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting.
- **What it can't show:** which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, #39). The cores' L3 is shared with other tenants and its size unknown.
- **Run-queue wait** (threads' mean count runnable, not running; schedstat): base 1t 0.00, base 2t 0.72, base 4t 0.98, head 1t 0.00, head 2t 0.74, head 4t 0.99. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference.
- **The per-thread split's unattributed CPU** (the process's total that no sampled thread holds, sampled every 10 ms): base 2t 11%, base 4t 10%, head 2t 11%, head 4t 11%.

</details>

### Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
|---|--:|--:|--:|--:|--:|
| head | 0.06 | 0.65 | 0.02 | 0.09 | 0.218 |
| base | 0.06 | 0.66 | 0.02 | 0.08 | 0.220 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

### Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs each build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU, the builds' order alternating: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2445 MHz). **Change** is head over base per stage, paired by round as above; with seven intervals a run, a mark on one stage alone can be chance (about one run in three). Diagnostic only: the decoder's own figures are the tables above. 10 runs, 2m04s of the run.

| stage | base → head c/B (median) | head share | change |
|---|--:|--:|--:|
| scanner (headers, Huffman) | 0.54 → 0.54 | 8.5% | +0.9% (+0.2%, +1.6%) **slower** |
| MTF + RLE2 | 1.19 → 1.14 | 18.0% | −4.4% (−4.8%, −3.9%) **faster** |
| T-vector build | 1.17 → 1.28 | 20.1% | +8.7% (+8.1%, +9.3%) **slower** |
| walk (the one each build uses) | 3.21 → 3.11 | 49.0% | −2.7% (−4.4%, −1.0%) **faster** |
| of which: segment assembly | 0.12 → 0.12 | 2.0% | +3.4% (−3.2%, +10.5%) |
| RLE1 | 0.09 → 0.09 | 1.5% | −0.3% (−1.8%, +1.2%) |
| CRC | 0.19 → 0.19 | 3.0% | −0.4% (−1.1%, +0.3%) |
| **total** | 6.41 → 6.36 |  | −0.5% (−1.5%, +0.5%) |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: base, “walk, room (used)”; head, “walk, room (used)”.

### Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

| | base | head | head over base, paired |
|---|--:|--:|--:|
| 1 thread | 1h07m ± 8m16s | 1h08m ± 8m44s | +1.3% (−2.1%, +4.8%) |
| 4 threads | 32m05s ± 4m30s | 32m39s ± 5m03s | +1.5% (−4.6%, +7.9%) |
| 4 threads, the sample's overlap gap as a fixed cost | 23m47s ± 3m21s | 23m32s ± 3m21s |  |
| the scanner alone (its serial part) | 8m44s ± 0.00s | 8m44s ± 0.00s |  |
| the workers alone, over 4 | 23m47s ± 3m21s | 23m32s ± 3m21s |  |

At 4 threads the workers bound it. Per byte: the scanner 5.1 ns a byte of bz2, the workers 3.08 ns a byte of output at 4 threads (CPU, summed over them), 1.96 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (head).

<details><summary>What the model assumes</summary>

- **Linear in bytes:** the scanner's time in the dump's bz2 bytes, the workers' in its output bytes.
- **The sample stands for the dump:** 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×.
- **The wall at N threads** is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row.
- **The machine is this runner,** reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded.
- The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

</details>

<details><summary>The corpora, the machine and the toolchain</summary>

| corpus | bz2 bytes | output bytes | SHA-256 | source |
|---|--:|--:|---|---|
| `wikidata` | 11,854,933 | 209,700,196 | `82f65ace0731962d…` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) |
| `onebyte` | 51 | 20,000,000 | `22924f5b3187645f…` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 |
| `pattern` | 1,116 | 19,600,000 | `0f07e2a274b91896…` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 |
| `random` | 7,097,921 | 8,000,000 | `10d444e6204289af…` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 |
| `records` | 9,587,840 | 9,600,000 | `ff8b5f6ed3dd4445…` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 |
| `runs` | 37,995 | 10,000,235 | `af3be4d130faf312…` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 |
| `text` | 2,378,190 | 15,875,364 | `dfdb0c7c4c1fc17e…` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 |

- CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2445.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1
- rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source)
- bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

</details>

### Open-route diagnostic (forced open route, 1 thread)

Diagnostic only (outside PERFORMANCE-POLICY section 2's acceptance rule; `mibz2-workers-lazy`, 1 thread, 10 rounds, added wall: 42 s).

#### text, 1 thread (16 MB out; ratios: arm / mibz2-workers-lazy@base/ab, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 10 | 0.073 | 0.074 | 0.075 | 0.076 | 22 MB | 0.977 [0.967, 0.987] | 0.977 [0.967, 0.987] | 0.05 | yes |
| mibz2-workers-lazy@base/ab | 10 | 0.074 | 0.076 | 0.076 | 0.078 | 23 MB | 1 | 1 | 0.04 | yes |

#### wikidata, 1 thread (210 MB out; ratios: arm / mibz2-workers-lazy@base/ab, paired by round)

| arm | n | wall best | wall median | CPU best | CPU median | peak RSS | wall ratio [95% CI] | CPU ratio [95% CI] | others busy | same bytes |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| mibz2-workers-lazy | 10 | 0.469 | 0.472 | 0.471 | 0.474 | 26 MB | 0.997 [0.988, 1.006] | 0.997 [0.988, 1.006] | 0.03 | yes |
| mibz2-workers-lazy@base/ab | 10 | 0.470 | 0.475 | 0.472 | 0.477 | 26 MB | 1 | 1 | 0.02 | yes |

<details><summary>Toolchains</summary>

```
head: 1.99.1-x86_64-unknown-linux-gnu (overridden by '/home/runner/work/mibz2/mibz2/rust-toolchain.toml')
rustc 1.99.1 (58cf8f9c3 2026-10-13)
binary: rustc
commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67
commit-date: 2026-10-13
host: x86_64-unknown-linux-gnu
release: 1.99.1
LLVM version: 23.1.1
cargo 1.99.1 (5f94df478 2026-08-27)

base: 1.99.1
rustc 1.99.1 (58cf8f9c3 2026-10-13)
binary: rustc
commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67
commit-date: 2026-10-13
host: x86_64-unknown-linux-gnu
release: 1.99.1
LLVM version: 23.1.1
cargo 1.99.1 (5f94df478 2026-08-27)
```

</details>


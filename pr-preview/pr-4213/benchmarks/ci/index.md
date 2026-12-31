# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`935b1cc`](<https://github.com/lmmx/mibz2/commit/935b1cc14439eb3ad5f492ee070cd6e0d73d1e71>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52977530663>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.315 s | 666 | 4.9 | 4.77× (4.68–4.85) | 10.94× (10.77–11.12) | 11.33× (11.11–11.55) | 12.24× (12.03–12.45) | 11.16× (10.93–11.40) | 12.01× (11.79–12.24) | 11.06× (10.88–11.25) | 3.54× (3.47–3.61) | 4.06× (3.99–4.13) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.179 s | 1,173 | 5.1 | 4.88× (4.68–5.09) | 10.39× (9.98–10.83) | 11.87× (11.31–12.46) | 11.67× (11.23–12.13) | 10.71× (10.30–11.13) | 21.37× (20.59–22.18) | 19.68× (18.97–20.41) | 6.29× (6.09–6.51) | 7.22× (6.96–7.50) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.134 s | 1,566 | 7.0 | 5.29× (5.21–5.37) | 8.07× (7.91–8.23) | 10.06× (9.70–10.42) | 9.21× (9.07–9.35) | 9.38× (9.18–9.60) | 28.43× (27.94–28.93) | 26.18× (25.82–26.55) | 8.37× (8.25–8.50) | 9.61× (9.45–9.77) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,090 | 3.3 | 0.68× (0.67–0.69) | 4.28× (4.09–4.49) | 5.03× (4.89–5.17) | 4.01× (3.93–4.08) | 6.96× (6.83–7.10) | 3.34× (3.28–3.40) | 2.98× (2.93–3.04) | 1.16× (1.13–1.18) | 1.68× (1.65–1.71) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 968 | 3.9 | 0.59× (0.58–0.60) | 2.96× (2.92–3.01) | 6.07× (5.89–6.25) | 3.55× (3.50–3.61) | 6.07× (5.99–6.14) | 2.95× (2.90–2.99) | 2.63× (2.59–2.67) | 1.02× (0.99–1.04) | 1.48× (1.46–1.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 917 | 4.0 | 0.56× (0.55–0.57) | 2.83× (2.78–2.88) | 5.87× (5.72–6.02) | 3.37× (3.31–3.44) | 5.80× (5.70–5.90) | 2.80× (2.75–2.86) | 2.50× (2.46–2.55) | 0.97× (0.95–0.99) | 1.41× (1.38–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 645 | 5.4 | 3.14× (3.02–3.27) | 3.35× (3.31–3.38) | 4.32× (4.23–4.40) | 4.21× (4.17–4.25) | 4.67× (4.62–4.72) | 2.84× (2.79–2.90) | 2.36× (2.33–2.38) | 2.23× (2.21–2.25) | 3.33× (3.29–3.37) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 954 | 7.0 | 2.21× (1.88–2.59) | 2.78× (2.36–3.26) | 3.93× (3.29–4.70) | 3.49× (3.20–3.80) | 4.72× (4.09–5.45) | 3.78× (3.24–4.42) | 3.13× (2.69–3.65) | 2.97× (2.55–3.45) | 4.43× (3.81–5.16) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 824 | 13.5 | 1.96× (1.88–2.03) | 2.15× (1.99–2.33) | 3.17× (2.92–3.44) | 2.35× (2.28–2.42) | 4.20× (4.05–4.36) | 3.65× (3.50–3.81) | 3.02× (2.90–3.15) | 2.86× (2.75–2.98) | 4.28× (4.11–4.45) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.116 s | 69 | 48.2 | 1.54× (1.52–1.55) | 3.07× (3.04–3.10) | 2.72× (2.68–2.77) | 2.78× (2.76–2.81) | 3.25× (3.22–3.28) | 3.53× (3.50–3.57) | 3.50× (3.47–3.53) | 1.37× (1.35–1.38) | 1.58× (1.55–1.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.070 s | 114 | 53.0 | 1.46× (1.33–1.61) | 2.92× (2.62–3.25) | 2.69× (2.49–2.91) | 3.39× (3.18–3.62) | 3.35× (3.11–3.60) | 5.65× (5.28–6.04) | 5.60× (5.22–6.00) | 2.19× (2.04–2.34) | 2.52× (2.35–2.71) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 74.0 | 1.56× (1.52–1.60) | 2.51× (2.48–2.54) | 2.39× (2.33–2.46) | 2.99× (2.95–3.02) | 3.36× (3.33–3.38) | 6.96× (6.89–7.04) | 6.90× (6.81–6.99) | 2.70× (2.67–2.73) | 3.11× (3.06–3.16) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.132 s | 73 | 45.5 | 1.63× (1.62–1.64) | 3.34× (3.31–3.37) | 2.83× (2.78–2.87) | 2.88× (2.86–2.90) | 3.36× (3.33–3.38) | 3.98× (3.95–4.01) | 4.18× (4.15–4.21) | 1.54× (1.52–1.56) | 1.88× (1.85–1.90) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.078 s | 123 | 50.6 | 1.50× (1.42–1.58) | 3.06× (2.91–3.21) | 2.73× (2.57–2.90) | 3.78× (3.60–3.97) | 3.41× (3.26–3.58) | 6.56× (6.26–6.87) | 6.88× (6.59–7.19) | 2.54× (2.41–2.67) | 3.09× (2.92–3.27) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.068 s | 141 | 72.2 | 1.64× (1.59–1.68) | 2.57× (2.49–2.65) | 2.54× (2.44–2.63) | 3.38× (3.29–3.48) | 3.27× (3.18–3.36) | 7.76× (7.58–7.95) | 8.14× (7.96–8.33) | 3.00× (2.94–3.07) | 3.65× (3.55–3.76) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 893 | 4.3 | 0.82× (0.80–0.84) | 3.65× (3.60–3.69) | 5.32× (5.25–5.38) | 3.75× (3.72–3.78) | 8.26× (8.16–8.36) | 3.06× (3.03–3.10) | 2.81× (2.78–2.84) | 1.19× (1.18–1.21) | 1.83× (1.81–1.85) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 690 | 5.7 | 0.59× (0.57–0.62) | 2.84× (2.77–2.90) | 4.85× (4.73–4.97) | 3.01× (2.94–3.08) | 6.42× (6.30–6.54) | 2.38× (2.33–2.43) | 2.19× (2.14–2.24) | 0.93× (0.91–0.95) | 1.43× (1.39–1.46) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 658 | 5.8 | 0.55× (0.53–0.56) | 2.70× (2.64–2.76) | 4.67× (4.55–4.80) | 2.82× (2.76–2.88) | 6.09× (5.94–6.24) | 2.26× (2.21–2.31) | 2.08× (2.03–2.12) | 0.88× (0.86–0.90) | 1.35× (1.32–1.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 269 | 12.6 | 2.55× (2.53–2.57) | 5.01× (4.97–5.05) | 5.49× (5.45–5.53) | 5.53× (5.49–5.57) | 5.72× (5.66–5.79) | 6.22× (6.17–6.28) | 5.65× (5.60–5.71) | 1.93× (1.91–1.96) | 2.41× (2.39–2.43) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 345 | 17.7 | 1.76× (1.61–1.93) | 3.58× (3.24–3.96) | 4.22× (3.86–4.61) | 4.40× (3.99–4.85) | 4.51× (4.15–4.91) | 7.73× (7.08–8.44) | 7.02× (6.44–7.66) | 2.40× (2.20–2.62) | 3.00× (2.74–3.27) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.042 s | 380 | 28.4 | 1.71× (1.66–1.76) | 2.58× (2.48–2.68) | 3.47× (3.38–3.57) | 3.67× (3.52–3.83) | 3.94× (3.85–4.04) | 8.81× (8.60–9.03) | 8.01× (7.77–8.25) | 2.74× (2.67–2.80) | 3.41× (3.34–3.50) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.74× (4.66–4.82) | 10.86× (10.69–11.04) | 11.24× (11.03–11.46) | 12.16× (11.96–12.38) | 11.10× (10.87–11.33) | 11.94× (11.72–12.16) | 10.99× (10.81–11.18) | 3.52× (3.46–3.59) | 4.02× (3.95–4.09) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.88× (4.86–4.90) | 11.07× (10.99–11.15) | 11.61× (11.50–11.72) | 12.67× (12.61–12.73) | 11.07× (10.99–11.15) | 11.70× (11.64–11.77) | 10.78× (10.72–10.83) | 3.45× (3.42–3.48) | 3.94× (3.92–3.96) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.65× (5.56–5.74) | 9.47× (9.25–9.70) | 10.14× (9.93–10.36) | 10.78× (10.56–11.01) | 9.69× (9.53–9.86) | 8.57× (8.40–8.73) | 7.89× (7.71–8.07) | 2.53× (2.47–2.59) | 2.89× (2.83–2.94) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.62× (3.56–3.69) | 4.49× (4.43–4.55) | 3.70× (3.63–3.76) | 6.35× (6.25–6.46) | 3.10× (3.05–3.15) | 2.78× (2.73–2.83) | 1.14× (1.12–1.17) | 1.20× (1.15–1.24) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.62× (0.61–0.63) | 2.99× (2.95–3.03) | 5.25× (5.17–5.33) | 3.22× (3.16–3.27) | 5.40× (5.32–5.49) | 2.66× (2.62–2.71) | 2.38× (2.35–2.42) | 0.98× (0.96–1.00) | 1.03× (1.00–1.06) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.57–0.59) | 3.19× (3.15–3.22) | 5.11× (5.04–5.17) | 3.12× (3.07–3.17) | 5.24× (5.16–5.33) | 2.58× (2.54–2.63) | 2.31× (2.28–2.35) | 0.95× (0.93–0.97) | 1.00× (0.97–1.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.01× (2.89–3.12) | 3.08× (3.05–3.10) | 3.89× (3.81–3.98) | 4.01× (3.97–4.05) | 4.45× (4.40–4.50) | 2.73× (2.68–2.78) | 2.27× (2.25–2.29) | 2.15× (2.14–2.17) | 2.97× (2.93–3.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.31–2.45) | 2.63× (2.54–2.72) | 3.22× (3.14–3.30) | 3.30× (3.21–3.38) | 3.56× (3.46–3.65) | 2.11× (2.04–2.18) | 1.76× (1.71–1.80) | 1.66× (1.62–1.71) | 2.29× (2.22–2.36) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.10–2.27) | 1.89× (1.82–1.95) | 2.37× (2.28–2.46) | 2.23× (2.18–2.29) | 2.26× (2.19–2.34) | 1.11× (1.06–1.15) | 0.92× (0.89–0.96) | 0.87× (0.84–0.90) | 1.20× (1.16–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.51–1.54) | 2.98× (2.95–3.01) | 2.66× (2.64–2.69) | 2.75× (2.73–2.77) | 3.21× (3.18–3.24) | 3.49× (3.46–3.52) | 3.46× (3.43–3.48) | 1.36× (1.35–1.38) | 1.53× (1.52–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.50× (1.43–1.57) | 2.85× (2.81–2.89) | 2.53× (2.47–2.59) | 3.33× (3.29–3.37) | 3.02× (2.93–3.10) | 3.16× (3.11–3.20) | 3.13× (3.09–3.16) | 1.23× (1.21–1.25) | 1.39× (1.37–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.70× (1.65–1.75) | 2.58× (2.52–2.66) | 2.10× (2.05–2.15) | 2.90× (2.83–2.98) | 2.81× (2.74–2.88) | 2.27× (2.22–2.31) | 2.24× (2.20–2.28) | 0.88× (0.87–0.90) | 0.99× (0.98–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.62× (1.61–1.63) | 3.28× (3.25–3.31) | 2.75× (2.72–2.78) | 2.85× (2.83–2.87) | 3.32× (3.30–3.35) | 3.94× (3.91–3.97) | 4.13× (4.10–4.16) | 1.53× (1.52–1.55) | 1.82× (1.80–1.85) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.52–1.55) | 3.12× (3.08–3.16) | 2.59× (2.57–2.61) | 3.62× (3.58–3.67) | 3.10× (3.07–3.13) | 3.55× (3.52–3.57) | 3.72× (3.69–3.76) | 1.38× (1.36–1.40) | 1.64× (1.61–1.67) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.80–1.83) | 2.83× (2.76–2.91) | 2.17× (2.13–2.22) | 3.17× (3.10–3.24) | 2.89× (2.84–2.95) | 2.50× (2.46–2.55) | 2.63× (2.58–2.68) | 0.98× (0.95–1.00) | 1.16× (1.13–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.83–0.87) | 3.19× (3.14–3.25) | 4.16× (4.11–4.21) | 3.33× (3.30–3.37) | 7.15× (7.06–7.25) | 2.75× (2.72–2.78) | 2.54× (2.51–2.57) | 1.16× (1.15–1.18) | 1.15× (1.11–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.63× (0.61–0.65) | 2.42× (2.37–2.46) | 4.12× (4.04–4.20) | 2.69× (2.64–2.75) | 5.48× (5.39–5.57) | 2.10× (2.06–2.14) | 1.94× (1.90–1.97) | 0.89× (0.87–0.90) | 0.88× (0.85–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.59) | 2.56× (2.53–2.59) | 3.97× (3.90–4.04) | 2.60× (2.55–2.65) | 5.34× (5.22–5.45) | 2.04× (2.01–2.08) | 1.89× (1.86–1.92) | 0.87× (0.85–0.89) | 0.86× (0.83–0.89) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.49× (2.48–2.51) | 4.80× (4.77–4.83) | 5.26× (5.22–5.30) | 5.37× (5.33–5.42) | 5.56× (5.50–5.62) | 6.04× (5.99–6.09) | 5.49× (5.44–5.55) | 1.90× (1.88–1.92) | 2.28× (2.26–2.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.89× (1.86–1.91) | 3.61× (3.55–3.67) | 3.95× (3.90–4.00) | 4.39× (4.34–4.43) | 4.07× (4.02–4.13) | 4.29× (4.24–4.34) | 3.90× (3.86–3.95) | 1.35× (1.33–1.37) | 1.62× (1.60–1.64) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.82× (1.73–1.92) | 2.76× (2.71–2.82) | 3.02× (2.94–3.11) | 3.22× (3.15–3.28) | 3.07× (3.01–3.14) | 2.66× (2.61–2.72) | 2.42× (2.36–2.48) | 0.84× (0.82–0.86) | 1.01× (0.99–1.03) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.50–0.52) | 0.47× (0.45–0.49) | 1.59× (1.58–1.59) | 1.30× (1.29–1.30) | 17.95× (17.88–18.01) | 0.45× (0.44–0.45) | 0.47× (0.46–0.48) | 0.70× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.72) | 0.98× (0.86–1.11) | 1.42× (1.40–1.45) | 1.23× (1.21–1.25) | 11.44× (11.29–11.58) | 0.28× (0.28–0.29) | 0.30× (0.29–0.31) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.87) | 1.59× (1.41–1.78) | 1.52× (1.49–1.55) | 1.37× (1.35–1.40) | 8.92× (8.82–9.01) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.92) | 0.92× (0.91–0.92) | 4.80× (4.79–4.81) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.93) | 4.75× (4.74–4.76) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.00× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.94× (0.93–0.94) | 4.77× (4.75–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.70) | 0.56× (0.56–0.57) | 2.17× (2.15–2.18) | 0.87× (0.85–0.89) | 10.23× (10.16–10.31) | 0.85× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.96) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.72) | 0.76× (0.72–0.80) | 1.65× (1.62–1.68) | 0.86× (0.84–0.87) | 6.00× (5.89–6.11) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.65–0.70) | 0.81× (0.76–0.86) | 1.20× (1.15–1.24) | 0.75× (0.72–0.79) | 3.56× (3.43–3.69) | 0.28× (0.27–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.76× (0.76–0.77) | 5.27× (5.26–5.27) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.59× (0.57–0.60) | 0.45× (0.41–0.49) | 1.03× (1.01–1.05) | 0.85× (0.83–0.87) | 3.57× (3.51–3.63) | 0.23× (0.23–0.23) | 0.24× (0.23–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.69× (0.68–0.70) | 0.49× (0.48–0.49) | 0.92× (0.91–0.93) | 0.86× (0.85–0.88) | 2.69× (2.66–2.72) | 0.17× (0.16–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.26) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.87× (0.86–0.87) | 5.32× (5.30–5.33) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.55× (0.53–0.56) | 0.42× (0.39–0.45) | 0.95× (0.94–0.97) | 0.80× (0.77–0.83) | 3.28× (3.23–3.34) | 0.21× (0.21–0.22) | 0.22× (0.22–0.22) | 0.33× (0.32–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.65× (0.64–0.65) | 0.50× (0.47–0.54) | 0.85× (0.84–0.87) | 0.88× (0.83–0.93) | 2.45× (2.40–2.50) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.26× (1.26–1.26) | 0.92× (0.92–0.92) | 6.29× (6.27–6.30) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.81× (1.81–1.82) | 0.90× (0.90–0.91) | 6.01× (5.99–6.03) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.80–1.82) | 0.91× (0.90–0.91) | 6.01× (5.99–6.04) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.02–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.75× (0.74–0.75) | 6.99× (6.95–7.04) | 0.44× (0.43–0.45) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.54× (0.52–0.57) | 0.49× (0.46–0.53) | 1.19× (1.14–1.24) | 0.82× (0.79–0.86) | 3.98× (3.83–4.13) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.39× (0.37–0.41) | 0.19× (0.18–0.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.51× (0.46–0.56) | 0.93× (0.90–0.96) | 0.76× (0.72–0.79) | 2.39× (2.34–2.45) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 666 | 1.51 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,173 | 1.55 | 1.02× (1.00–1.04) | 89% | 1.04× (1.03–1.05) | 1.05× (1.05–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,566 | 2.14 | 1.39× (1.36–1.43) | 59% | 1.21× (1.21–1.22) | 1.66× (1.65–1.68) |

**Best:** mibz2 at 4 threads (1,566 MB/s); lbzip2 at 4 threads (194 MB/s); pbz2 at 4 threads (295 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.25, lbzip2 1t 0.09, lbzip2 2t 0.32, lbzip2 4t 0.48, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 16%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.30 | 0.02 | 0.07 | 0.134 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3267 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.7% |
| MTF + RLE2 | 1.60 | 19.0% |
| T-vector build | 1.52 | 18.2% |
| walk (the one each build uses) | 4.16 | 49.5% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.26 | 3.1% |
| **total** | 8.39 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.488 | 1.302 | (in its total) | 2.67× (2.66–2.68) |  |
| walk | 1.235 | 2.636 | (in its total) | 2.14× (2.12–2.15) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.054 | (in its total) | 1.21× (1.20–1.23) |  |
| inverse BWT, total | 1.769 | 3.992 | 3.254 | 2.26× (2.25–2.27) | 1.85× (1.83–1.87) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m11s ± 5m29s |
| 4 threads | 19m31s ± 2m45s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m59s ± 1m36s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 10m59s ± 1m36s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 1.44 ns a byte of output at 4 threads (CPU, summed over them), 1.27 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3266.8 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261220.41.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4213/background/journals/index.md>).

## The workload

- **The crate's corpora** (`ab gen`, `tests/common/mod.rs`), at scale 4, each compressed by libbzip2 1.0.8 at level 9: `text` (the crate's own sources and README, repeated: 12 MB), `random` (8 MB), `onebyte` (one byte repeated, 20 MB), `pattern` (a 7-byte pattern, 19.6 MB), `runs` (runs of random lengths, 10 MB) and `records` (binary records, 9.6 MB). The `text` corpus is made from the commit's own sources, so its bytes change a little from commit to commit.
- **The Wikidata dump's own blocks:** 12 byte-range windows of 1 MiB of `wikidata-20261019-all.json.bz2`, at (2i + 1)/24 of the file. `examples/windows.rs` keeps each window's whole blocks, their bits untouched, as a stream of its own, checked against libbzip2 and lbzip2: 431 blocks, 11.85 MB of bz2 → 209.7 MB of JSON (17.69×). `bench/wikidata.json` pins each window's offset, length and SHA-256, and the corpus's. Wikimedia serves a dated dump for about six weeks, so the windows are kept on the repository's `bench-data` branch.

## How it is measured

- **A run** is one process decoding one file from disk, end to end, its output hashed (the same hash for every arm, or the run fails: the same-bytes check). It records the wall time, the CPU time (user + sys), the peak RSS, and each thread's CPU.
- **A round** decodes every corpus once with each arm at each thread count: 1 thread (pinned to one CPU) and the runner's cores. The arms' order is rotated and reversed round to round. There are 10 rounds.
- **Block-parallel or single-threaded:** each arm is classed in its records (`parallel`). A single-threaded decoder (libbzip2, libbz2-rs) runs at 1 thread only, once a round; at the runner's cores its figures are those 1-thread runs, paired with mibz2's at that count, and shown as 1-thread runs, never as a decode on more threads.
- **On a pull request**, the base's own harness binary is an arm (`mibz2@base/ab`), so both builds run in the same process shape on the same runner.
- **Open-route diagnostic:** after the default grid and stage table, each run executes a 1-thread diagnostic on `wikidata` and `text` with `mibz2-workers-lazy`, which forces the open kernel route on a single worker for 10 rounds (`--spread`, `--settle 0.25`). On a pull request it runs paired against the base build (`mibz2-workers-lazy@base/ab`, when the base harness defines that arm); on master pushes and manual dispatches without a base it runs the head build alone. Its table is shown in the pull request comment and workflow summary (and saved as `open-route.jsonl` in the run artifact) strictly as a diagnostic outside the performance policy's acceptance rules, and is not recorded into the master history.
- **Paired ratios:** each round's ratio of one arm's time to the reference arm's (the base; or mibz2, against the alternatives), their geometric mean, and its 95% t-interval over the rounds. A change is called faster or slower only where the interval excludes no change.
- **The bench version** (`bench/report.py`, semver) is stamped on every result. A change to what is measured or how is a new major version, and the history never joins a series across major versions, runner CPU models or sets of corpora.

## The full-dump figure is modelled

Each result also gives a whole dump's decode (103.5 GB of bz2), **modelled, not measured**, from the Wikidata blocks' runs, round by round:

- the scanner's time (the one serial thread: each block's header and Huffman symbols) per byte of bz2, scaled by the dump's bz2 bytes;
- the workers' time per byte of output, scaled by the dump's output, taken as its bz2 bytes times the sample's ratio (17.69×; another sample of the same dump, 24 windows of 25 MB, measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×);
- at N threads, the larger of the scanner's time and the workers' over N, times the sample's own wall over that bound; the same gap read as a fixed cost is given beside it.

It assumes time linear in bytes, the sample's mix standing for the dump's, and the runner's CPU; its interval carries the rounds' spread and the sample ratio's.

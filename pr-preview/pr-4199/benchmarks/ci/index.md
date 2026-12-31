# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4199/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4199/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4199/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4199/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4199/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4199/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`61b5711`](<https://github.com/lmmx/mibz2/commit/61b571187e7e75ecc31210bb005de85738032bfb>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53015810065>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.317 s | 661 | 4.5 | 4.83× (4.78–4.87) | 10.89× (10.82–10.96) | 11.24× (11.14–11.35) | 12.18× (12.09–12.27) | 10.97× (10.88–11.07) | 11.98× (11.90–12.07) | 11.02× (10.93–11.11) | 3.57× (3.54–3.59) | 4.16× (4.11–4.20) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.175 s | 1,196 | 4.6 | 5.10× (4.73–5.50) | 10.28× (9.77–10.82) | 12.00× (11.44–12.59) | 11.71× (11.10–12.36) | 10.59× (10.06–11.14) | 21.45× (20.42–22.53) | 19.73× (18.77–20.73) | 6.38× (6.07–6.72) | 7.44× (7.03–7.87) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.135 s | 1,554 | 6.4 | 5.39× (5.28–5.51) | 8.22× (8.05–8.40) | 10.14× (9.92–10.35) | 9.27× (9.14–9.39) | 9.39× (9.25–9.54) | 28.21× (27.84–28.59) | 25.95× (25.63–26.26) | 8.40× (8.28–8.51) | 9.79× (9.59–9.98) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,102 | 3.0 | 0.68× (0.67–0.69) | 4.12× (3.93–4.32) | 5.15× (4.95–5.36) | 4.06× (4.00–4.12) | 7.03× (6.92–7.13) | 3.37× (3.33–3.41) | 3.02× (2.97–3.06) | 1.16× (1.15–1.18) | 1.70× (1.68–1.73) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 952 | 3.6 | 0.56× (0.54–0.57) | 2.89× (2.81–2.98) | 6.02× (5.77–6.27) | 3.47× (3.36–3.58) | 5.95× (5.80–6.10) | 2.86× (2.77–2.95) | 2.56× (2.48–2.64) | 0.99× (0.96–1.02) | 1.45× (1.40–1.49) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 924 | 3.6 | 0.55× (0.54–0.56) | 2.85× (2.81–2.90) | 5.74× (5.61–5.87) | 3.39× (3.34–3.45) | 5.85× (5.75–5.96) | 2.81× (2.76–2.85) | 2.51× (2.47–2.55) | 0.97× (0.95–0.99) | 1.42× (1.40–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 638 | 5.0 | 2.91× (2.86–2.96) | 3.30× (3.25–3.36) | 4.27× (4.17–4.37) | 4.16× (4.09–4.23) | 4.56× (4.49–4.64) | 2.80× (2.75–2.85) | 2.31× (2.27–2.35) | 2.21× (2.18–2.24) | 3.29× (3.24–3.35) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 883 | 6.5 | 2.27× (2.10–2.46) | 2.66× (2.29–3.08) | 3.82× (3.31–4.41) | 3.43× (3.09–3.81) | 4.51× (3.93–5.19) | 3.61× (3.12–4.18) | 2.98× (2.58–3.44) | 2.85× (2.47–3.29) | 4.25× (3.68–4.90) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.025 s | 797 | 12.8 | 1.91× (1.85–1.96) | 2.15× (2.09–2.21) | 3.16× (3.00–3.32) | 2.37× (2.26–2.49) | 4.15× (4.04–4.26) | 3.55× (3.47–3.63) | 2.93× (2.86–3.00) | 2.80× (2.73–2.87) | 4.17× (4.07–4.27) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.118 s | 68 | 44.7 | 1.53× (1.51–1.55) | 3.02× (2.99–3.04) | 2.71× (2.66–2.76) | 2.74× (2.72–2.76) | 3.18× (3.15–3.20) | 3.49× (3.47–3.52) | 3.45× (3.42–3.47) | 1.36× (1.35–1.37) | 1.57× (1.54–1.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 112 | 49.0 | 1.45× (1.37–1.53) | 2.93× (2.64–3.24) | 2.65× (2.50–2.81) | 3.44× (3.33–3.55) | 3.29× (3.09–3.52) | 5.66× (5.34–6.00) | 5.59× (5.27–5.92) | 2.20× (2.08–2.34) | 2.55× (2.39–2.72) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.060 s | 133 | 66.9 | 1.51× (1.43–1.60) | 2.44× (2.32–2.57) | 2.42× (2.28–2.56) | 2.96× (2.73–3.21) | 3.25× (3.11–3.41) | 6.76× (6.49–7.05) | 6.67× (6.38–6.98) | 2.63× (2.52–2.75) | 3.04× (2.89–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.133 s | 72 | 42.0 | 1.63× (1.61–1.64) | 3.30× (3.26–3.34) | 2.78× (2.74–2.83) | 2.83× (2.81–2.85) | 3.31× (3.28–3.34) | 3.94× (3.91–3.96) | 4.17× (4.13–4.20) | 1.55× (1.53–1.57) | 1.88× (1.86–1.91) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.077 s | 125 | 45.9 | 1.59× (1.56–1.61) | 3.09× (3.03–3.15) | 2.81× (2.71–2.91) | 3.85× (3.76–3.94) | 3.48× (3.39–3.57) | 6.76× (6.62–6.90) | 7.15× (7.01–7.30) | 2.66× (2.61–2.71) | 3.23× (3.14–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.068 s | 141 | 65.6 | 1.65× (1.61–1.69) | 2.59× (2.47–2.71) | 2.51× (2.45–2.58) | 3.40× (3.30–3.50) | 3.24× (3.20–3.29) | 7.77× (7.64–7.89) | 8.22× (8.08–8.36) | 3.06× (3.00–3.11) | 3.71× (3.64–3.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 877 | 4.0 | 0.80× (0.79–0.81) | 3.77× (3.54–4.02) | 5.26× (5.16–5.35) | 3.74× (3.68–3.81) | 8.15× (7.99–8.32) | 3.02× (2.97–3.07) | 2.77× (2.72–2.81) | 1.18× (1.16–1.20) | 1.82× (1.78–1.85) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 694 | 5.1 | 0.56× (0.55–0.57) | 2.86× (2.81–2.92) | 4.96× (4.87–5.05) | 2.98× (2.93–3.04) | 6.49× (6.36–6.63) | 2.39× (2.34–2.44) | 2.19× (2.15–2.24) | 0.93× (0.91–0.96) | 1.44× (1.41–1.47) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 652 | 5.3 | 0.53× (0.52–0.54) | 2.69× (2.63–2.76) | 4.72× (4.56–4.88) | 2.79× (2.74–2.84) | 6.11× (6.01–6.22) | 2.24× (2.19–2.29) | 2.05× (2.01–2.09) | 0.87× (0.85–0.90) | 1.35× (1.32–1.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.060 s | 265 | 11.6 | 2.51× (2.47–2.55) | 4.92× (4.85–4.99) | 5.39× (5.30–5.48) | 5.38× (5.30–5.46) | 5.58× (5.49–5.68) | 6.09× (6.00–6.18) | 5.51× (5.43–5.59) | 1.92× (1.87–1.96) | 2.36× (2.33–2.40) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.047 s | 337 | 16.2 | 1.80× (1.69–1.91) | 3.63× (3.37–3.91) | 4.18× (3.99–4.37) | 4.34× (4.11–4.57) | 4.41× (4.16–4.67) | 7.62× (7.22–8.05) | 6.90× (6.52–7.30) | 2.40× (2.26–2.55) | 2.96× (2.80–3.13) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 387 | 26.3 | 1.71× (1.65–1.77) | 2.62× (2.53–2.72) | 3.62× (3.36–3.91) | 3.65× (3.52–3.78) | 3.99× (3.87–4.12) | 8.86× (8.61–9.12) | 8.02× (7.79–8.26) | 2.79× (2.71–2.88) | 3.44× (3.34–3.54) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.80× (4.76–4.85) | 10.81× (10.74–10.88) | 11.16× (11.05–11.27) | 12.11× (12.03–12.20) | 10.91× (10.81–11.00) | 11.91× (11.82–12.00) | 10.96× (10.87–11.04) | 3.55× (3.53–3.57) | 4.12× (4.08–4.16) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.04× (4.83–5.27) | 10.75× (10.42–11.09) | 11.40× (11.10–11.71) | 12.38× (11.96–12.82) | 10.67× (10.28–11.08) | 11.48× (11.09–11.90) | 10.56× (10.19–10.95) | 3.42× (3.29–3.56) | 3.97× (3.81–4.15) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.71× (5.62–5.79) | 9.44× (9.26–9.63) | 10.19× (10.02–10.36) | 10.78× (10.59–10.97) | 9.64× (9.42–9.86) | 8.43× (8.38–8.49) | 7.76× (7.70–7.82) | 2.51× (2.49–2.54) | 2.92× (2.88–2.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.65× (3.60–3.70) | 4.55× (4.49–4.62) | 3.74× (3.69–3.80) | 6.41× (6.33–6.50) | 3.13× (3.09–3.17) | 2.81× (2.78–2.85) | 1.15× (1.13–1.16) | 1.18× (1.16–1.21) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.57–0.61) | 2.92× (2.84–2.99) | 5.19× (4.97–5.43) | 3.15× (3.06–3.25) | 5.31× (5.18–5.45) | 2.59× (2.52–2.67) | 2.33× (2.26–2.40) | 0.95× (0.92–0.98) | 0.98× (0.94–1.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.57–0.58) | 3.19× (3.13–3.24) | 5.07× (5.01–5.12) | 3.13× (3.08–3.18) | 5.28× (5.19–5.37) | 2.58× (2.54–2.62) | 2.32× (2.29–2.35) | 0.95× (0.93–0.96) | 0.97× (0.95–1.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.79× (2.74–2.83) | 3.03× (2.98–3.08) | 3.86× (3.76–3.97) | 3.96× (3.90–4.03) | 4.34× (4.27–4.41) | 2.69× (2.64–2.73) | 2.23× (2.19–2.26) | 2.13× (2.10–2.17) | 2.96× (2.93–2.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.40× (2.33–2.47) | 2.61× (2.54–2.69) | 3.18× (3.12–3.25) | 3.25× (3.18–3.33) | 3.49× (3.40–3.58) | 2.07× (2.02–2.13) | 1.72× (1.68–1.76) | 1.65× (1.61–1.68) | 2.28× (2.22–2.34) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.06× (1.98–2.14) | 1.79× (1.73–1.85) | 2.24× (2.15–2.32) | 2.09× (2.00–2.18) | 2.16× (2.09–2.23) | 1.04× (1.00–1.08) | 0.86× (0.83–0.89) | 0.83× (0.80–0.85) | 1.14× (1.11–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.50–1.54) | 2.93× (2.91–2.95) | 2.64× (2.60–2.68) | 2.71× (2.69–2.73) | 3.14× (3.12–3.17) | 3.45× (3.42–3.47) | 3.40× (3.38–3.43) | 1.35× (1.34–1.37) | 1.53× (1.51–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.46–1.48) | 2.82× (2.79–2.86) | 2.48× (2.46–2.51) | 3.32× (3.27–3.38) | 2.96× (2.86–3.06) | 3.14× (3.10–3.18) | 3.10× (3.06–3.14) | 1.23× (1.21–1.25) | 1.39× (1.37–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.60–1.77) | 2.65× (2.59–2.71) | 2.15× (2.10–2.19) | 2.92× (2.88–2.96) | 2.83× (2.80–2.85) | 2.30× (2.27–2.32) | 2.27× (2.25–2.29) | 0.90× (0.89–0.91) | 1.02× (1.00–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.62× (1.60–1.63) | 3.24× (3.20–3.27) | 2.73× (2.69–2.77) | 2.81× (2.79–2.82) | 3.27× (3.24–3.31) | 3.89× (3.87–3.92) | 4.12× (4.08–4.15) | 1.54× (1.52–1.56) | 1.83× (1.80–1.85) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.58× (1.56–1.59) | 3.09× (3.06–3.12) | 2.59× (2.56–2.62) | 3.61× (3.56–3.67) | 3.08× (3.05–3.11) | 3.56× (3.53–3.58) | 3.77× (3.73–3.80) | 1.41× (1.39–1.43) | 1.67× (1.65–1.69) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.82× (1.79–1.84) | 2.80× (2.74–2.86) | 2.17× (2.11–2.22) | 3.10× (3.03–3.18) | 2.88× (2.81–2.95) | 2.48× (2.45–2.52) | 2.63× (2.59–2.66) | 0.98× (0.96–1.00) | 1.16× (1.14–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.19× (3.15–3.24) | 4.18× (4.09–4.27) | 3.32× (3.27–3.38) | 7.05× (6.92–7.19) | 2.72× (2.68–2.76) | 2.49× (2.45–2.53) | 1.15× (1.13–1.17) | 1.16× (1.11–1.21) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.62) | 2.41× (2.37–2.46) | 4.16× (4.10–4.21) | 2.67× (2.63–2.71) | 5.54× (5.43–5.64) | 2.11× (2.07–2.15) | 1.94× (1.90–1.97) | 0.89× (0.87–0.92) | 0.90× (0.86–0.94) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.54× (2.47–2.62) | 3.98× (3.93–4.04) | 2.57× (2.53–2.62) | 5.36× (5.28–5.44) | 2.03× (1.99–2.07) | 1.86× (1.83–1.90) | 0.86× (0.84–0.88) | 0.87× (0.82–0.91) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.46× (2.42–2.50) | 4.71× (4.65–4.78) | 5.17× (5.10–5.25) | 5.24× (5.16–5.31) | 5.43× (5.34–5.53) | 5.92× (5.83–6.01) | 5.36× (5.28–5.44) | 1.89× (1.85–1.93) | 2.27× (2.23–2.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.90× (1.86–1.93) | 3.57× (3.51–3.63) | 3.93× (3.86–4.00) | 4.33× (4.26–4.41) | 3.99× (3.93–4.05) | 4.25× (4.18–4.33) | 3.85× (3.78–3.92) | 1.36× (1.34–1.38) | 1.63× (1.60–1.67) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.84× (1.79–1.89) | 2.77× (2.72–2.81) | 3.06× (3.01–3.12) | 3.21× (3.14–3.28) | 3.05× (2.99–3.12) | 2.64× (2.60–2.68) | 2.39× (2.35–2.43) | 0.84× (0.82–0.86) | 1.01× (1.00–1.03) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.49× (0.47–0.51) | 1.59× (1.58–1.59) | 1.29× (1.28–1.30) | 17.92× (17.87–17.98) | 0.45× (0.45–0.45) | 0.46× (0.45–0.47) | 0.70× (0.69–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.72) | 0.99× (0.86–1.15) | 1.43× (1.41–1.46) | 1.22× (1.20–1.24) | 11.39× (11.23–11.56) | 0.28× (0.28–0.29) | 0.29× (0.28–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 35 MB | 0.88× (0.87–0.89) | 1.71× (1.46–2.01) | 1.55× (1.51–1.58) | 1.39× (1.36–1.42) | 8.99× (8.88–9.10) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.92) | 0.92× (0.92–0.92) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.18) | 1.92× (1.91–1.92) | 0.93× (0.92–0.93) | 4.76× (4.74–4.77) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.93) | 4.75× (4.74–4.76) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.56–0.56) | 2.16× (2.15–2.16) | 0.88× (0.87–0.88) | 10.18× (10.15–10.21) | 0.85× (0.85–0.85) | 0.88× (0.88–0.89) | 0.96× (0.96–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.71) | 0.71× (0.66–0.78) | 1.63× (1.61–1.66) | 0.84× (0.83–0.86) | 5.92× (5.83–6.01) | 0.49× (0.48–0.50) | 0.51× (0.50–0.52) | 0.56× (0.55–0.56) | 0.27× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.71) | 0.79× (0.74–0.84) | 1.23× (1.20–1.26) | 0.77× (0.75–0.80) | 3.62× (3.55–3.70) | 0.29× (0.29–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.76–0.77) | 5.26× (5.26–5.27) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.59) | 0.46× (0.42–0.49) | 1.03× (1.02–1.03) | 0.83× (0.80–0.85) | 3.55× (3.51–3.58) | 0.23× (0.23–0.23) | 0.24× (0.23–0.24) | 0.36× (0.35–0.36) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.69× (0.67–0.70) | 0.48× (0.48–0.49) | 0.91× (0.90–0.93) | 0.87× (0.85–0.89) | 2.69× (2.67–2.72) | 0.17× (0.17–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.26) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.86–0.87) | 5.31× (5.29–5.32) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.55× (0.54–0.56) | 0.40× (0.37–0.44) | 0.96× (0.94–0.98) | 0.81× (0.78–0.84) | 3.31× (3.26–3.36) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.64× (0.62–0.65) | 0.51× (0.47–0.55) | 0.85× (0.83–0.86) | 0.87× (0.83–0.90) | 2.45× (2.40–2.49) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.24× (0.24–0.25) | 1.26× (1.26–1.27) | 0.92× (0.92–0.93) | 6.31× (6.28–6.33) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.81× (1.81–1.82) | 0.91× (0.90–0.91) | 6.02× (6.00–6.04) | 0.41× (0.40–0.41) | 0.42× (0.41–0.43) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.80–1.82) | 0.90× (0.90–0.91) | 6.01× (5.99–6.03) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.75× (0.74–0.75) | 6.98× (6.96–7.01) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.51–0.56) | 0.50× (0.45–0.56) | 1.17× (1.13–1.22) | 0.80× (0.77–0.83) | 3.91× (3.77–4.06) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.38× (0.37–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.48–0.52) | 0.48× (0.44–0.52) | 0.92× (0.88–0.96) | 0.75× (0.71–0.79) | 2.36× (2.27–2.45) | 0.15× (0.14–0.15) | 0.15× (0.14–0.16) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 661 | 1.52 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,196 | 1.56 | 1.04× (1.00–1.08) | 90% | 1.03× (1.02–1.04) | 1.09× (1.03–1.15) |
| 4: all 4 CPUs, sharing SMT siblings | 1,554 | 2.15 | 1.41× (1.40–1.43) | 59% | 1.23× (1.22–1.25) | 1.68× (1.66–1.70) |

**Best:** mibz2 at 4 threads (1,554 MB/s); lbzip2 at 4 threads (192 MB/s); pbz2 at 4 threads (291 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.20, lbzip2 1t 0.09, lbzip2 2t 0.30, lbzip2 4t 0.55, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 15%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.31 | 0.02 | 0.07 | 0.135 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2974 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.67 | 8.5% |
| MTF + RLE2 | 1.45 | 18.6% |
| T-vector build | 1.40 | 17.9% |
| walk (the one each build uses) | 3.96 | 50.7% |
| of which: segment assembly | 0.14 | 1.8% |
| RLE1 | 0.11 | 1.5% |
| CRC | 0.24 | 3.0% |
| **total** | 7.82 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.483 | 1.299 | (in its total) | 2.70× (2.68–2.71) |  |
| walk | 1.206 | 2.652 | (in its total) | 2.21× (2.19–2.22) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.043 | 0.057 | (in its total) | 1.36× (1.33–1.38) |  |
| inverse BWT, total | 1.734 | 4.010 | 3.313 | 2.32× (2.31–2.34) | 1.91× (1.91–1.92) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m11s ± 5m28s |
| 4 threads | 19m37s ± 2m46s |
| 4 threads, the sample's overlap gap as a fixed cost | 11m12s ± 1m35s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 11m12s ± 1m35s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.47 ns a byte of output at 4 threads (CPU, summed over them), 1.27 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2973.9 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261220.41.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4199/background/journals/index.md>).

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

# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`970c8c7`](<https://github.com/lmmx/mibz2/commit/970c8c7c5d572916c24299b230d36b170ace6c0e>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52913671329>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.248 s | 845 | 4.4 | 5.14× (5.01–5.26) | 12.02× (11.59–12.46) | 12.29× (12.01–12.58) | 14.09× (13.74–14.46) | 12.43× (12.01–12.87) | 12.85× (12.49–13.23) | 12.14× (11.78–12.51) | 3.81× (3.74–3.89) | 4.23× (4.15–4.32) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.139 s | 1,511 | 4.5 | 5.32× (5.02–5.64) | 10.82× (10.20–11.48) | 12.57× (11.97–13.20) | 12.89× (12.37–13.44) | 11.78× (11.12–12.48) | 22.41× (21.24–23.64) | 21.17× (19.98–22.44) | 6.65× (6.31–7.00) | 7.38× (7.01–7.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.107 s | 1,968 | 6.2 | 5.96× (5.70–6.22) | 9.00× (8.41–9.62) | 11.36× (10.53–12.26) | 10.62× (9.93–11.36) | 11.01× (10.38–11.68) | 29.46× (28.64–30.31) | 27.84× (27.14–28.56) | 8.74× (8.45–9.04) | 9.70× (9.39–10.03) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,312 | 3.2 | 0.70× (0.64–0.76) | 4.00× (3.93–4.07) | 5.32× (5.23–5.41) | 4.20× (4.12–4.27) | 7.34× (7.23–7.46) | 3.10× (3.05–3.16) | 3.11× (3.06–3.16) | 1.15× (1.12–1.18) | 2.37× (2.13–2.65) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,149 | 3.7 | 0.55× (0.54–0.57) | 2.95× (2.89–3.02) | 5.90× (5.78–6.03) | 3.71× (3.66–3.77) | 6.28× (6.18–6.39) | 2.74× (2.69–2.80) | 2.75× (2.69–2.80) | 1.02× (0.99–1.04) | 2.10× (1.91–2.31) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,093 | 3.8 | 0.52× (0.51–0.54) | 2.80× (2.73–2.87) | 5.57× (5.44–5.71) | 3.51× (3.43–3.59) | 6.01× (5.86–6.17) | 2.59× (2.52–2.65) | 2.59× (2.53–2.65) | 0.96× (0.92–0.99) | 1.98× (1.79–2.19) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 820 | 4.9 | 3.01× (2.96–3.06) | 3.39× (3.34–3.44) | 4.23× (4.17–4.29) | 4.53× (4.47–4.60) | 5.03× (4.90–5.16) | 3.05× (3.01–3.10) | 2.51× (2.47–2.54) | 2.35× (2.30–2.40) | 3.37× (3.32–3.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,126 | 6.5 | 2.33× (2.17–2.50) | 2.98× (2.67–3.32) | 4.45× (4.05–4.89) | 3.60× (3.35–3.85) | 5.24× (4.91–5.59) | 4.12× (3.85–4.41) | 3.38× (3.15–3.62) | 3.17× (2.95–3.40) | 4.55× (4.25–4.87) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,003 | 12.5 | 1.93× (1.84–2.02) | 2.03× (1.88–2.18) | 3.10× (2.95–3.26) | 2.29× (2.12–2.46) | 4.20× (3.96–4.46) | 3.65× (3.49–3.81) | 2.99× (2.87–3.12) | 2.80× (2.68–2.93) | 4.03× (3.86–4.20) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 47.0 | 1.57× (1.55–1.58) | 2.96× (2.94–2.99) | 2.70× (2.65–2.74) | 2.81× (2.79–2.83) | 3.16× (3.12–3.19) | 3.37× (3.33–3.40) | 3.44× (3.41–3.47) | 1.44× (1.41–1.47) | 1.63× (1.62–1.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.059 s | 135 | 51.4 | 1.47× (1.36–1.59) | 2.91× (2.74–3.09) | 2.73× (2.51–2.97) | 3.55× (3.27–3.85) | 3.28× (3.05–3.52) | 5.52× (5.13–5.94) | 5.64× (5.24–6.07) | 2.36× (2.18–2.55) | 2.67× (2.48–2.87) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 167 | 67.5 | 1.57× (1.52–1.62) | 2.59× (2.46–2.73) | 2.67× (2.47–2.90) | 3.27× (3.05–3.50) | 3.49× (3.37–3.62) | 6.94× (6.74–7.14) | 7.09× (6.90–7.28) | 2.96× (2.87–3.06) | 3.35× (3.26–3.46) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 88 | 43.1 | 1.69× (1.67–1.71) | 3.36× (3.27–3.46) | 2.93× (2.88–2.99) | 3.07× (3.03–3.10) | 3.42× (3.37–3.46) | 4.05× (3.98–4.13) | 4.37× (4.31–4.42) | 1.77× (1.70–1.84) | 2.01× (1.97–2.05) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 47.7 | 1.54× (1.44–1.64) | 3.10× (2.90–3.31) | 2.86× (2.68–3.04) | 3.89× (3.64–4.15) | 3.42× (3.20–3.66) | 6.68× (6.28–7.11) | 7.20× (6.77–7.66) | 2.91× (2.70–3.14) | 3.31× (3.11–3.52) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 65.2 | 1.71× (1.67–1.75) | 2.76× (2.61–2.91) | 2.88× (2.70–3.06) | 3.64× (3.54–3.73) | 3.47× (3.41–3.54) | 8.26× (8.17–8.35) | 8.89× (8.81–8.98) | 3.60× (3.47–3.74) | 4.09× (4.01–4.16) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,042 | 4.2 | 0.78× (0.77–0.79) | 4.27× (4.21–4.33) | 5.34× (5.27–5.41) | 3.86× (3.81–3.92) | 8.40× (8.30–8.51) | 2.83× (2.79–2.87) | 2.89× (2.85–2.93) | 1.20× (1.17–1.23) | 2.15× (2.12–2.17) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 816 | 5.5 | 0.53× (0.53–0.54) | 2.54× (2.50–2.57) | 5.07× (5.00–5.15) | 3.06× (3.02–3.11) | 6.58× (6.44–6.72) | 2.22× (2.19–2.26) | 2.28× (2.23–2.32) | 0.94× (0.92–0.97) | 1.69× (1.66–1.71) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 772 | 5.7 | 0.51× (0.50–0.52) | 2.42× (2.37–2.47) | 4.90× (4.75–5.06) | 2.92× (2.86–2.98) | 6.16× (6.06–6.27) | 2.12× (2.08–2.16) | 2.17× (2.13–2.21) | 0.90× (0.87–0.93) | 1.61× (1.58–1.64) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 324 | 11.9 | 2.33× (2.30–2.37) | 4.78× (4.74–4.82) | 5.30× (5.20–5.41) | 5.58× (5.50–5.65) | 5.77× (5.67–5.88) | 5.56× (5.43–5.68) | 5.50× (5.38–5.62) | 1.92× (1.89–1.95) | 2.28× (2.26–2.30) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 420 | 16.5 | 1.73× (1.58–1.91) | 3.47× (3.28–3.67) | 4.18× (3.87–4.51) | 4.60× (4.32–4.91) | 4.71× (4.41–5.03) | 7.06× (6.63–7.51) | 6.99× (6.48–7.54) | 2.44× (2.27–2.63) | 2.90× (2.70–3.11) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 486 | 26.2 | 1.71× (1.64–1.78) | 2.74× (2.54–2.97) | 3.63× (3.42–3.84) | 4.07× (3.86–4.30) | 4.27× (4.13–4.43) | 8.24× (7.89–8.62) | 8.16× (7.92–8.41) | 2.85× (2.77–2.93) | 3.38× (3.29–3.47) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.11× (4.99–5.23) | 11.92× (11.50–12.36) | 12.19× (11.91–12.47) | 14.00× (13.65–14.36) | 12.34× (11.93–12.77) | 12.76× (12.40–13.14) | 12.06× (11.71–12.43) | 3.79× (3.72–3.87) | 4.19× (4.11–4.27) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.34× (5.14–5.56) | 11.86× (11.60–12.12) | 12.47× (12.18–12.76) | 14.18× (14.00–14.37) | 12.40× (11.92–12.91) | 12.50× (12.11–12.90) | 11.81× (11.42–12.22) | 3.71× (3.63–3.79) | 4.10× (4.01–4.19) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.50× (6.15–6.86) | 10.90× (10.15–11.71) | 11.83× (11.05–12.67) | 12.82× (11.90–13.82) | 11.88× (11.08–12.74) | 9.16× (8.88–9.44) | 8.65× (8.37–8.94) | 2.72× (2.65–2.79) | 3.00× (2.94–3.06) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.66–0.83) | 3.39× (3.30–3.48) | 4.57× (4.51–4.62) | 3.86× (3.79–3.92) | 6.67× (6.56–6.78) | 2.88× (2.83–2.93) | 2.89× (2.84–2.93) | 1.13× (1.11–1.16) | 1.89× (1.86–1.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.77× (2.72–2.82) | 5.05× (4.95–5.17) | 3.34× (3.30–3.39) | 5.57× (5.49–5.66) | 2.47× (2.43–2.52) | 2.48× (2.43–2.53) | 0.97× (0.95–1.00) | 1.63× (1.60–1.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.53–0.56) | 2.94× (2.86–3.01) | 4.86× (4.75–4.97) | 3.24× (3.17–3.30) | 5.43× (5.31–5.56) | 2.39× (2.34–2.44) | 2.40× (2.34–2.45) | 0.94× (0.91–0.97) | 1.57× (1.54–1.61) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.88× (2.83–2.92) | 3.13× (3.09–3.18) | 3.78× (3.74–3.82) | 4.30× (4.24–4.36) | 4.76× (4.65–4.88) | 2.92× (2.88–2.96) | 2.41× (2.38–2.44) | 2.26× (2.22–2.30) | 2.92× (2.88–2.96) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.28–2.41) | 2.55× (2.47–2.64) | 3.45× (3.36–3.54) | 3.41× (3.35–3.47) | 3.74× (3.66–3.82) | 2.19× (2.14–2.24) | 1.81× (1.77–1.85) | 1.70× (1.66–1.73) | 2.19× (2.15–2.24) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.18× (2.09–2.27) | 1.83× (1.75–1.90) | 2.37× (2.29–2.46) | 2.13× (2.05–2.22) | 2.25× (2.17–2.33) | 1.14× (1.10–1.18) | 0.94× (0.91–0.97) | 0.88× (0.85–0.92) | 1.14× (1.11–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.56× (1.54–1.57) | 2.88× (2.85–2.91) | 2.61× (2.59–2.64) | 2.78× (2.76–2.79) | 3.12× (3.08–3.16) | 3.33× (3.29–3.36) | 3.40× (3.36–3.43) | 1.43× (1.40–1.46) | 1.54× (1.52–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.49× (1.47–1.51) | 2.84× (2.80–2.87) | 2.52× (2.43–2.60) | 3.44× (3.34–3.54) | 2.92× (2.87–2.97) | 3.05× (3.01–3.10) | 3.12× (3.07–3.17) | 1.31× (1.28–1.34) | 1.41× (1.39–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.62–1.76) | 2.79× (2.63–2.96) | 2.39× (2.24–2.54) | 3.21× (3.10–3.33) | 3.01× (2.93–3.09) | 2.33× (2.29–2.37) | 2.37× (2.34–2.41) | 1.00× (0.98–1.02) | 1.07× (1.06–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.68× (1.66–1.69) | 3.30× (3.21–3.40) | 2.86× (2.81–2.91) | 3.03× (3.00–3.07) | 3.38× (3.33–3.42) | 4.01× (3.94–4.07) | 4.31× (4.26–4.37) | 1.76× (1.69–1.82) | 1.95× (1.92–1.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.59× (1.58–1.60) | 3.17× (3.10–3.23) | 2.68× (2.66–2.71) | 3.73× (3.68–3.79) | 3.13× (3.09–3.17) | 3.63× (3.60–3.67) | 3.91× (3.89–3.94) | 1.59× (1.54–1.65) | 1.77× (1.75–1.79) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.88× (1.82–1.93) | 3.02× (2.86–3.19) | 2.52× (2.33–2.73) | 3.39× (3.21–3.58) | 3.15× (3.03–3.27) | 2.66× (2.60–2.73) | 2.87× (2.80–2.93) | 1.17× (1.13–1.21) | 1.30× (1.27–1.33) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.81–0.82) | 2.98× (2.93–3.02) | 4.16× (4.11–4.21) | 3.42× (3.38–3.45) | 7.25× (7.19–7.32) | 2.54× (2.51–2.57) | 2.60× (2.57–2.62) | 1.17× (1.15–1.19) | 1.64× (1.63–1.66) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.58) | 2.25× (2.19–2.31) | 4.03× (3.97–4.09) | 2.71× (2.67–2.75) | 5.56× (5.46–5.67) | 1.95× (1.92–1.98) | 1.99× (1.96–2.03) | 0.89× (0.87–0.91) | 1.26× (1.24–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.53–0.55) | 2.35× (2.29–2.40) | 3.90× (3.81–4.00) | 2.66× (2.59–2.72) | 5.36× (5.26–5.46) | 1.91× (1.87–1.95) | 1.95× (1.91–2.00) | 0.88× (0.85–0.91) | 1.23× (1.20–1.26) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.25–2.32) | 4.55× (4.47–4.63) | 5.05× (4.97–5.12) | 5.41× (5.35–5.48) | 5.60× (5.50–5.71) | 5.39× (5.28–5.51) | 5.34× (5.23–5.45) | 1.89× (1.86–1.92) | 2.07× (2.05–2.09) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.80× (1.76–1.83) | 3.49× (3.43–3.54) | 3.91× (3.83–3.99) | 4.57× (4.43–4.71) | 4.20× (4.07–4.34) | 3.91× (3.80–4.02) | 3.87× (3.76–3.98) | 1.37× (1.35–1.39) | 1.50× (1.47–1.53) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.80× (1.74–1.87) | 2.81× (2.70–2.93) | 3.10× (2.99–3.22) | 3.55× (3.43–3.68) | 3.26× (3.15–3.37) | 2.42× (2.34–2.51) | 2.40× (2.33–2.47) | 0.85× (0.84–0.86) | 0.93× (0.91–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.52) | 0.55× (0.53–0.57) | 1.59× (1.59–1.60) | 1.30× (1.29–1.30) | 18.00× (17.95–18.05) | 0.45× (0.44–0.45) | 0.47× (0.46–0.47) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.70× (0.69–0.71) | 0.95× (0.81–1.11) | 1.41× (1.39–1.44) | 1.24× (1.22–1.25) | 11.35× (11.22–11.48) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.85–0.88) | 1.21× (1.02–1.44) | 1.54× (1.51–1.56) | 1.36× (1.33–1.38) | 8.92× (8.81–9.03) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.80× (4.78–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.93× (0.92–0.93) | 4.77× (4.77–4.78) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.92× (0.92–0.92) | 4.75× (4.74–4.76) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.56× (0.56–0.56) | 2.16× (2.14–2.17) | 0.86× (0.85–0.87) | 10.18× (10.12–10.24) | 0.85× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.68–0.71) | 0.67× (0.60–0.76) | 1.63× (1.59–1.67) | 0.84× (0.82–0.87) | 5.93× (5.79–6.08) | 0.49× (0.48–0.51) | 0.51× (0.50–0.52) | 0.56× (0.54–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.64–0.72) | 0.77× (0.71–0.84) | 1.22× (1.16–1.29) | 0.75× (0.72–0.79) | 3.56× (3.39–3.75) | 0.29× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.43× (0.43–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.19) | 0.76× (0.76–0.76) | 5.29× (5.29–5.30) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.58× (0.57–0.59) | 0.48× (0.47–0.49) | 1.04× (1.03–1.06) | 0.85× (0.84–0.87) | 3.62× (3.57–3.66) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.70× (0.69–0.71) | 0.48× (0.48–0.49) | 0.93× (0.92–0.94) | 0.88× (0.86–0.89) | 2.70× (2.67–2.73) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.43× (0.43–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.86–0.87) | 5.35× (5.33–5.36) | 0.35× (0.35–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.54× (0.53–0.54) | 0.41× (0.39–0.44) | 0.94× (0.92–0.96) | 0.79× (0.76–0.82) | 3.24× (3.18–3.30) | 0.21× (0.21–0.21) | 0.22× (0.21–0.22) | 0.33× (0.32–0.33) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.64–0.67) | 0.51× (0.47–0.54) | 0.86× (0.84–0.88) | 0.87× (0.83–0.90) | 2.48× (2.43–2.53) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.23–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.25× (1.25–1.26) | 0.91× (0.91–0.92) | 6.28× (6.27–6.30) | 0.43× (0.43–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.28–0.30) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.90× (0.90–0.90) | 6.06× (6.05–6.08) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.80–1.82) | 0.89× (0.88–0.90) | 6.01× (5.99–6.03) | 0.41× (0.41–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.50× (1.50–1.50) | 0.74× (0.73–0.74) | 6.96× (6.94–6.98) | 0.44× (0.44–0.44) | 0.47× (0.46–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.51–0.55) | 0.45× (0.42–0.49) | 1.17× (1.12–1.22) | 0.81× (0.77–0.86) | 3.92× (3.76–4.09) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.39× (0.37–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.47× (0.43–0.51) | 0.92× (0.90–0.94) | 0.76× (0.74–0.79) | 2.36× (2.30–2.42) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 845 | 1.19 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,511 | 1.21 | 1.02× (1.01–1.03) | 87% | 1.02× (0.99–1.04) | 1.07× (1.05–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 1,968 | 1.66 | 1.39× (1.37–1.42) | 57% | 1.27× (1.23–1.33) | 1.77× (1.71–1.84) |

**Best:** mibz2 at 4 threads (1,968 MB/s); lbzip2 at 4 threads (220 MB/s); pbz2 at 4 threads (329 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.01, mibz2 4t 1.22, lbzip2 1t 0.07, lbzip2 2t 0.21, lbzip2 4t 0.33, pbz2 1t 0.00, pbz2 2t 0.34, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 21%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.23 | 0.01 | 0.07 | 0.107 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3717 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 51.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.6% |
| MTF + RLE2 | 1.58 | 18.9% |
| T-vector build | 1.49 | 17.8% |
| walk (the one each build uses) | 4.23 | 50.4% |
| of which: segment assembly | 0.19 | 2.3% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.39 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.392 | 1.059 | (in its total) | 2.70× (2.68–2.73) |  |
| walk | 1.055 | 2.056 | (in its total) | 1.95× (1.92–1.97) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.042 | 0.042 | (in its total) | 1.00× (0.95–1.05) |  |
| inverse BWT, total | 1.489 | 3.157 | 1.886 | 2.12× (2.09–2.14) | 1.26× (1.25–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 36m00s ± 4m14s |
| 4 threads | 15m43s ± 2m15s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m00s ± 1m12s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m00s ± 1m12s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.05 ns a byte of output at 4 threads (CPU, summed over them), 0.99 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3717.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4214/background/journals/index.md>).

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

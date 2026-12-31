# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`d0e4714`](<https://github.com/lmmx/mibz2/commit/d0e47145b377a8d807aec845739bbb478ace2731>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53043538457>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.196 s | 1,073 | 2.4 | 4.75× (4.61–4.89) | 11.70× (11.37–12.05) | 12.35× (11.97–12.75) | 14.09× (13.56–14.65) | 12.56× (11.94–13.21) | 12.87× (12.52–13.22) | 12.31× (11.76–12.89) | 3.60× (3.48–3.71) | 4.19× (4.05–4.34) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.110 s | 1,906 | 2.5 | 5.25× (5.08–5.44) | 11.46× (10.87–12.08) | 14.16× (13.18–15.20) | 13.80× (13.05–14.60) | 12.51× (11.79–13.26) | 23.00× (22.39–23.62) | 22.00× (21.31–22.72) | 6.43× (6.32–6.54) | 7.49× (7.27–7.72) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.086 s | 2,440 | 3.4 | 5.77× (5.33–6.26) | 9.26× (8.30–10.32) | 12.96× (11.36–14.80) | 11.34× (10.23–12.57) | 10.92× (10.00–11.94) | 29.43× (28.06–30.86) | 28.16× (26.62–29.78) | 8.22× (7.90–8.56) | 9.59× (9.14–10.05) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,476 | 2.0 | 0.62× (0.57–0.67) | 3.74× (3.36–4.17) | 5.27× (4.68–5.94) | 3.98× (3.69–4.29) | 7.25× (6.58–7.98) | 2.95× (2.72–3.21) | 2.97× (2.73–3.23) | 1.09× (1.01–1.17) | 2.17× (2.00–2.35) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,290 | 2.4 | 0.50× (0.45–0.55) | 3.09× (2.75–3.46) | 5.48× (4.96–6.05) | 3.53× (3.10–4.01) | 5.99× (5.40–6.65) | 2.58× (2.31–2.87) | 2.59× (2.33–2.88) | 0.95× (0.86–1.05) | 1.89× (1.70–2.10) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,223 | 2.4 | 0.47× (0.43–0.51) | 2.99× (2.73–3.28) | 5.42× (5.06–5.81) | 3.26× (2.96–3.59) | 5.68× (5.16–6.26) | 2.44× (2.22–2.67) | 2.45× (2.23–2.69) | 0.90× (0.83–0.97) | 1.79× (1.63–1.96) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.018 s | 1,117 | 2.5 | 3.28× (3.14–3.42) | 4.00× (3.83–4.18) | 4.80× (4.49–5.14) | 5.09× (4.90–5.28) | 5.94× (5.72–6.18) | 3.29× (3.13–3.45) | 2.92× (2.81–3.04) | 2.39× (2.32–2.46) | 3.42× (3.27–3.58) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.015 s | 1,294 | 3.9 | 2.16× (1.94–2.40) | 2.69× (2.42–2.99) | 4.13× (3.70–4.60) | 3.67× (3.13–4.30) | 5.49× (4.83–6.25) | 3.83× (3.43–4.27) | 3.41× (3.07–3.78) | 2.78× (2.51–3.09) | 3.99× (3.58–4.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.017 s | 1,146 | 7.0 | 1.79× (1.69–1.89) | 1.88× (1.75–2.01) | 2.90× (2.71–3.11) | 2.13× (2.02–2.25) | 4.31× (4.09–4.54) | 3.41× (3.23–3.60) | 3.04× (2.87–3.21) | 2.48× (2.35–2.62) | 3.56× (3.36–3.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.080 s | 100 | 26.6 | 1.53× (1.50–1.55) | 3.63× (2.99–4.42) | 3.04× (2.92–3.16) | 2.98× (2.93–3.03) | 3.40× (3.24–3.56) | 3.88× (3.66–4.12) | 3.69× (3.61–3.78) | 1.44× (1.42–1.47) | 1.64× (1.59–1.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.050 s | 161 | 30.0 | 1.39× (1.32–1.45) | 3.41× (2.84–4.08) | 3.35× (2.70–4.15) | 4.13× (3.21–5.32) | 3.69× (3.14–4.34) | 6.21× (5.75–6.70) | 5.91× (5.65–6.17) | 2.31× (2.21–2.40) | 2.62× (2.49–2.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.040 s | 198 | 39.4 | 1.47× (1.42–1.52) | 2.89× (2.62–3.18) | 3.10× (2.55–3.77) | 3.59× (2.92–4.41) | 4.00× (3.33–4.81) | 7.77× (7.26–8.31) | 7.39× (7.14–7.64) | 2.89× (2.82–2.95) | 3.28× (3.18–3.39) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.086 s | 112 | 23.7 | 1.60× (1.57–1.63) | 4.13× (3.63–4.71) | 3.41× (2.99–3.88) | 3.26× (3.22–3.30) | 3.61× (3.54–3.68) | 4.67× (4.59–4.75) | 4.94× (4.88–5.00) | 1.70× (1.67–1.72) | 1.94× (1.89–1.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.054 s | 177 | 27.4 | 1.48× (1.32–1.65) | 3.79× (2.97–4.84) | 3.38× (2.74–4.18) | 4.33× (3.57–5.25) | 3.85× (3.14–4.71) | 7.29× (6.74–7.89) | 7.71× (7.13–8.35) | 2.65× (2.45–2.86) | 3.03× (2.78–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.043 s | 224 | 36.3 | 1.65× (1.50–1.81) | 3.26× (2.95–3.62) | 3.81× (2.83–5.13) | 4.40× (3.70–5.24) | 4.17× (3.56–4.89) | 9.22× (8.99–9.46) | 9.75× (9.53–9.98) | 3.35× (3.26–3.44) | 3.83× (3.75–3.91) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,176 | 2.7 | 0.74× (0.74–0.75) | 3.64× (3.60–3.69) | 5.08× (4.82–5.35) | 3.78× (3.71–3.85) | 8.52× (8.39–8.66) | 2.89× (2.67–3.12) | 2.82× (2.77–2.88) | 1.16× (1.15–1.17) | 2.46× (2.40–2.53) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 943 | 3.5 | 0.52× (0.50–0.53) | 2.92× (2.87–2.96) | 5.14× (4.87–5.42) | 3.02× (2.95–3.10) | 6.79× (6.64–6.94) | 2.30× (2.13–2.48) | 2.25× (2.20–2.30) | 0.93× (0.91–0.95) | 1.96× (1.90–2.03) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 885 | 3.5 | 0.47× (0.44–0.50) | 2.67× (2.50–2.84) | 4.86× (4.38–5.40) | 2.84× (2.59–3.12) | 6.13× (5.73–6.56) | 2.10× (1.89–2.33) | 2.05× (1.93–2.18) | 0.84× (0.79–0.90) | 1.79× (1.67–1.91) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.039 s | 410 | 6.6 | 2.31× (2.29–2.34) | 5.24× (4.98–5.51) | 5.82× (5.54–6.12) | 5.88× (5.76–6.01) | 6.27× (5.85–6.72) | 5.98× (5.79–6.18) | 6.00× (5.43–6.63) | 2.01× (1.92–2.11) | 2.37× (2.30–2.45) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.031 s | 516 | 9.7 | 1.66× (1.58–1.74) | 3.60× (3.45–3.75) | 4.61× (4.43–4.80) | 5.08× (4.59–5.62) | 4.93× (4.80–5.07) | 7.45× (7.19–7.73) | 7.48× (6.86–8.15) | 2.50× (2.43–2.58) | 2.96× (2.83–3.09) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.027 s | 587 | 14.8 | 1.74× (1.57–1.93) | 3.14× (2.80–3.53) | 3.98× (3.67–4.32) | 4.09× (3.88–4.30) | 4.57× (4.30–4.87) | 8.55× (8.31–8.81) | 8.58× (7.86–9.37) | 2.87× (2.76–2.99) | 3.39× (3.27–3.52) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.72× (4.58–4.86) | 11.59× (11.25–11.93) | 12.23× (11.85–12.62) | 13.98× (13.45–14.52) | 12.45× (11.84–13.10) | 12.76× (12.42–13.11) | 12.21× (11.66–12.78) | 3.57× (3.46–3.69) | 4.14× (4.00–4.28) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.92× (4.74–5.10) | 11.81× (11.44–12.20) | 13.13× (12.38–13.93) | 14.74× (13.99–15.52) | 12.75× (11.99–13.55) | 12.46× (12.15–12.77) | 11.92× (11.51–12.35) | 3.49× (3.44–3.54) | 4.04× (3.93–4.16) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.02× (5.56–6.51) | 11.05× (10.04–12.16) | 13.31× (11.81–14.99) | 13.73× (12.55–15.02) | 11.62× (10.69–12.63) | 9.14× (8.95–9.33) | 8.74× (8.47–9.03) | 2.56× (2.51–2.61) | 2.96× (2.87–3.06) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.65× (0.59–0.72) | 3.21× (2.90–3.56) | 4.30× (3.77–4.91) | 3.59× (3.27–3.95) | 6.47× (5.77–7.24) | 2.70× (2.44–2.98) | 2.71× (2.45–3.01) | 1.06× (0.97–1.16) | 1.93× (1.76–2.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.53× (0.47–0.60) | 2.56× (2.27–2.88) | 4.55× (4.05–5.11) | 3.12× (2.70–3.60) | 5.20× (4.60–5.87) | 2.28× (2.01–2.58) | 2.29× (2.03–2.59) | 0.90× (0.80–1.01) | 1.63× (1.44–1.85) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.50× (0.45–0.54) | 2.69× (2.46–2.94) | 4.45× (4.17–4.76) | 2.98× (2.71–3.28) | 5.08× (4.61–5.60) | 2.23× (2.03–2.45) | 2.25× (2.05–2.47) | 0.88× (0.81–0.96) | 1.60× (1.46–1.75) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.08× (2.96–3.20) | 3.44× (3.34–3.55) | 4.35× (4.03–4.70) | 4.73× (4.57–4.89) | 5.51× (5.31–5.71) | 3.08× (2.95–3.22) | 2.76× (2.66–2.86) | 2.27× (2.21–2.32) | 3.03× (2.93–3.13) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.30× (2.21–2.39) | 2.55× (2.45–2.65) | 3.11× (3.00–3.22) | 3.56× (3.21–3.94) | 3.95× (3.67–4.26) | 2.08× (1.97–2.20) | 1.86× (1.77–1.95) | 1.53× (1.47–1.60) | 2.05× (1.96–2.14) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.12× (2.07–2.16) | 1.81× (1.74–1.90) | 2.22× (2.15–2.29) | 2.20× (2.12–2.28) | 2.38× (2.28–2.50) | 1.14× (1.08–1.21) | 1.02× (0.97–1.07) | 0.84× (0.81–0.87) | 1.12× (1.07–1.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.49–1.54) | 3.52× (2.89–4.29) | 2.94× (2.82–3.06) | 2.94× (2.88–2.99) | 3.35× (3.19–3.51) | 3.82× (3.60–4.06) | 3.63× (3.56–3.72) | 1.43× (1.41–1.46) | 1.56× (1.53–1.60) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.43) | 3.35× (2.84–3.96) | 2.99× (2.43–3.68) | 3.91× (3.06–5.00) | 3.33× (2.81–3.94) | 3.42× (3.25–3.59) | 3.25× (3.15–3.34) | 1.28× (1.27–1.30) | 1.40× (1.36–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.60× (1.54–1.66) | 3.13× (2.79–3.52) | 2.71× (2.26–3.25) | 3.52× (2.87–4.32) | 3.57× (2.82–4.51) | 2.60× (2.44–2.77) | 2.47× (2.40–2.55) | 0.98× (0.96–0.99) | 1.06× (1.04–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.56–1.62) | 4.01× (3.52–4.56) | 3.29× (2.88–3.76) | 3.21× (3.17–3.25) | 3.56× (3.49–3.63) | 4.60× (4.52–4.67) | 4.86× (4.80–4.92) | 1.68× (1.66–1.71) | 1.87× (1.84–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.45× (1.37–1.54) | 3.83× (3.00–4.88) | 3.12× (2.51–3.89) | 4.06× (3.38–4.87) | 3.50× (2.83–4.33) | 3.91× (3.68–4.15) | 4.14× (3.89–4.40) | 1.43× (1.35–1.52) | 1.59× (1.50–1.69) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.70–2.02) | 3.61× (3.26–3.99) | 3.40× (2.44–4.73) | 4.18× (3.48–5.01) | 3.89× (3.17–4.76) | 2.98× (2.92–3.04) | 3.15× (3.09–3.22) | 1.09× (1.07–1.11) | 1.21× (1.19–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.78–0.80) | 3.01× (2.92–3.09) | 4.03× (3.89–4.19) | 3.30× (3.24–3.36) | 7.22× (7.12–7.33) | 2.56× (2.37–2.76) | 2.51× (2.46–2.56) | 1.14× (1.12–1.15) | 1.76× (1.69–1.84) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.26× (2.20–2.33) | 3.99× (3.84–4.15) | 2.64× (2.57–2.70) | 5.61× (5.50–5.72) | 1.98× (1.84–2.13) | 1.94× (1.90–1.98) | 0.88× (0.87–0.89) | 1.36× (1.30–1.43) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.51× (0.48–0.54) | 2.25× (2.09–2.41) | 3.81× (3.50–4.16) | 2.56× (2.34–2.79) | 5.25× (4.90–5.62) | 1.87× (1.69–2.07) | 1.84× (1.73–1.95) | 0.83× (0.78–0.89) | 1.29× (1.20–1.39) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.23–2.28) | 4.90× (4.66–5.15) | 5.48× (5.19–5.79) | 5.67× (5.55–5.79) | 6.04× (5.64–6.47) | 5.76× (5.57–5.96) | 5.78× (5.23–6.39) | 1.97× (1.88–2.06) | 2.17× (2.08–2.26) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.70× (1.64–1.76) | 3.59× (3.42–3.78) | 4.04× (3.80–4.30) | 4.63× (4.39–4.88) | 4.23× (4.04–4.42) | 3.97× (3.83–4.11) | 3.99× (3.60–4.41) | 1.36× (1.29–1.43) | 1.49× (1.44–1.55) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.65–1.93) | 3.20× (2.90–3.53) | 3.47× (3.19–3.77) | 3.68× (3.50–3.88) | 3.53× (3.29–3.78) | 2.58× (2.48–2.67) | 2.59× (2.33–2.86) | 0.88× (0.84–0.92) | 0.97× (0.94–1.00) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.56× (0.55–0.58) | 1.59× (1.58–1.59) | 1.30× (1.28–1.31) | 17.94× (17.87–18.00) | 0.45× (0.44–0.45) | 0.47× (0.46–0.48) | 0.70× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 28 MB | 0.70× (0.69–0.71) | 0.89× (0.78–1.02) | 1.44× (1.41–1.47) | 1.21× (1.18–1.23) | 11.28× (11.12–11.44) | 0.28× (0.28–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.21–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.85) | 1.20× (0.96–1.49) | 1.54× (1.51–1.56) | 1.35× (1.33–1.37) | 8.72× (8.66–8.78) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.92× (0.91–0.92) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.91× (1.90–1.92) | 0.93× (0.92–0.93) | 4.75× (4.73–4.78) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.90–1.91) | 0.93× (0.92–0.93) | 4.74× (4.73–4.76) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.00× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.56× (0.56–0.56) | 2.16× (2.15–2.17) | 0.88× (0.86–0.90) | 10.20× (10.13–10.26) | 0.86× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.67× (0.65–0.69) | 0.61× (0.57–0.65) | 1.56× (1.51–1.61) | 0.81× (0.79–0.84) | 5.67× (5.49–5.85) | 0.47× (0.46–0.49) | 0.49× (0.47–0.50) | 0.53× (0.51–0.55) | 0.26× (0.25–0.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.65× (0.62–0.68) | 0.73× (0.67–0.78) | 1.17× (1.12–1.22) | 0.74× (0.72–0.77) | 3.42× (3.29–3.57) | 0.28× (0.26–0.29) | 0.28× (0.27–0.29) | 0.31× (0.30–0.32) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.19× (1.18–1.19) | 0.76× (0.75–0.76) | 5.27× (5.26–5.27) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.58× (0.57–0.59) | 0.46× (0.43–0.49) | 1.04× (1.02–1.05) | 0.84× (0.83–0.86) | 3.59× (3.55–3.62) | 0.23× (0.23–0.23) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.69× (0.67–0.70) | 0.48× (0.47–0.50) | 0.92× (0.91–0.93) | 0.86× (0.84–0.89) | 2.69× (2.67–2.71) | 0.17× (0.16–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.26) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.86× (0.86–0.87) | 5.30× (5.29–5.31) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.55× (0.54–0.56) | 0.44× (0.43–0.44) | 0.95× (0.94–0.97) | 0.80× (0.78–0.83) | 3.25× (3.21–3.30) | 0.21× (0.20–0.21) | 0.22× (0.21–0.22) | 0.33× (0.32–0.33) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.64× (0.63–0.66) | 0.50× (0.47–0.54) | 0.85× (0.83–0.88) | 0.86× (0.83–0.90) | 2.46× (2.41–2.51) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.26× (0.25–0.28) | 1.26× (1.25–1.26) | 0.92× (0.92–0.93) | 6.31× (6.27–6.34) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.08× (1.07–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.80× (1.80–1.81) | 0.90× (0.90–0.91) | 6.00× (5.99–6.01) | 0.40× (0.40–0.41) | 0.42× (0.41–0.43) | 1.02× (1.02–1.03) | 0.14× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.22–0.23) | 1.80× (1.79–1.81) | 0.90× (0.90–0.91) | 5.99× (5.97–6.01) | 0.40× (0.40–0.41) | 0.42× (0.41–0.42) | 1.02× (1.02–1.03) | 0.14× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.41× (0.41–0.42) | 1.50× (1.49–1.50) | 0.74× (0.73–0.75) | 6.96× (6.94–6.98) | 0.44× (0.43–0.44) | 0.46× (0.46–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.51× (0.48–0.53) | 0.44× (0.40–0.49) | 1.12× (1.05–1.20) | 0.78× (0.75–0.82) | 3.70× (3.53–3.89) | 0.23× (0.22–0.24) | 0.24× (0.23–0.26) | 0.36× (0.35–0.38) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.54× (0.53–0.55) | 0.49× (0.46–0.53) | 0.95× (0.93–0.97) | 0.79× (0.76–0.82) | 2.45× (2.40–2.50) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 1,073 | 0.94 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,906 | 0.97 | 1.02× (1.00–1.05) | 89% | 1.04× (1.01–1.08) | 1.07× (1.01–1.12) |
| 4: all 4 CPUs, sharing SMT siblings | 2,440 | 1.33 | 1.40× (1.36–1.44) | 57% | 1.33× (1.21–1.47) | 1.78× (1.63–1.94) |

**Best:** mibz2 at 4 threads (2,440 MB/s); lbzip2 at 4 threads (283 MB/s); pbz2 at 4 threads (426 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.00, mibz2 4t 1.20, lbzip2 1t 0.08, lbzip2 2t 0.31, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.46, pbz2 4t 0.55. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 20%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.18 | 0.01 | 0.06 | 0.086 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 37.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.42 | 10.0% |
| MTF + RLE2 | 0.92 | 22.2% |
| T-vector build | 0.81 | 19.6% |
| walk (the one each build uses) | 1.80 | 43.5% |
| of which: segment assembly | 0.07 | 1.8% |
| RLE1 | 0.05 | 1.2% |
| CRC | 0.16 | 3.8% |
| **total** | 4.15 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.310 | 0.744 | (in its total) | 2.40× (2.38–2.42) |  |
| walk | 0.651 | 1.660 | (in its total) | 2.56× (2.52–2.60) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.029 | 0.031 | (in its total) | 1.10× (1.04–1.16) |  |
| inverse BWT, total | 0.992 | 2.436 | 1.387 | 2.47× (2.43–2.50) | 1.42× (1.36–1.47) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 28m45s ± 3m26s |
| 4 threads | 12m35s ± 1m49s |
| 4 threads, the sample's overlap gap as a fixed cost | 6m29s ± 57.2s |
| the scanner alone (its serial part) | 4m39s ± 26.3s |
| the workers alone, over 4 | 6m28s ± 57.2s |

At 4 threads the workers bound it. Per byte: the scanner 2.7 ns a byte of bz2, the workers 0.85 ns a byte of output at 4 threads (CPU, summed over them), 0.79 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261220.41.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4230/background/journals/index.md>).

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

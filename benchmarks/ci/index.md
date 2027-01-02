# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`18f05d8`](<https://github.com/lmmx/mibz2/commit/18f05d8e55c209239e888fa55a7c1e30fccc7b38>) (2027-01-02).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53311797928>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.314 s | 667 | 4.9 | 4.84× (4.82–4.87) | 10.96× (10.89–11.03) | 11.29× (11.23–11.36) | 12.41× (12.36–12.46) | 10.98× (10.91–11.05) | 12.07× (12.01–12.14) | 11.13× (11.05–11.21) | 3.56× (3.53–3.59) | 4.20× (4.18–4.22) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.175 s | 1,197 | 5.0 | 4.77× (4.50–5.05) | 10.17× (9.66–10.70) | 11.67× (11.05–12.32) | 11.65× (11.00–12.34) | 10.34× (9.78–10.93) | 21.08× (19.93–22.28) | 19.43× (18.40–20.52) | 6.21× (5.87–6.58) | 7.33× (6.94–7.74) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.134 s | 1,568 | 7.0 | 5.31× (5.23–5.38) | 7.99× (7.87–8.11) | 10.01× (9.75–10.28) | 9.09× (8.91–9.28) | 9.08× (8.91–9.25) | 28.17× (27.70–28.65) | 25.97× (25.55–26.40) | 8.31× (8.18–8.43) | 9.80× (9.65–9.94) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,127 | 3.2 | 0.68× (0.67–0.69) | 4.11× (3.94–4.30) | 5.10× (4.98–5.23) | 4.08× (4.01–4.16) | 7.04× (6.91–7.16) | 3.40× (3.33–3.47) | 3.04× (2.98–3.11) | 1.16× (1.15–1.18) | 1.72× (1.69–1.76) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.020 s | 995 | 3.7 | 0.58× (0.57–0.59) | 3.03× (2.97–3.09) | 5.97× (5.86–6.09) | 3.60× (3.54–3.67) | 6.13× (6.02–6.24) | 2.99× (2.93–3.05) | 2.68× (2.62–2.73) | 1.02× (1.00–1.04) | 1.51× (1.49–1.54) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 932 | 3.9 | 0.56× (0.55–0.57) | 2.89× (2.85–2.94) | 5.68× (5.60–5.77) | 3.41× (3.37–3.46) | 5.86× (5.75–5.98) | 2.84× (2.80–2.89) | 2.55× (2.51–2.59) | 0.97× (0.94–1.00) | 1.44× (1.42–1.46) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 652 | 5.3 | 3.12× (3.01–3.23) | 3.38× (3.34–3.43) | 4.40× (4.29–4.51) | 4.39× (4.33–4.45) | 4.62× (4.54–4.69) | 2.85× (2.82–2.89) | 2.36× (2.34–2.39) | 2.27× (2.20–2.35) | 3.37× (3.33–3.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 938 | 6.9 | 2.39× (2.24–2.54) | 2.89× (2.73–3.06) | 4.27× (3.90–4.66) | 3.92× (3.38–4.55) | 5.00× (4.70–5.32) | 4.04× (3.81–4.28) | 3.34× (3.15–3.54) | 3.21× (3.06–3.38) | 4.76× (4.50–5.04) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 813 | 13.1 | 1.94× (1.88–2.01) | 2.07× (1.92–2.24) | 3.14× (2.93–3.37) | 2.31× (2.17–2.46) | 4.06× (3.90–4.22) | 3.58× (3.46–3.72) | 2.97× (2.86–3.07) | 2.85× (2.72–3.00) | 4.23× (4.08–4.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.118 s | 68 | 48.7 | 1.50× (1.49–1.51) | 3.01× (2.98–3.04) | 2.69× (2.65–2.73) | 2.75× (2.73–2.76) | 3.13× (3.11–3.14) | 3.46× (3.44–3.48) | 3.46× (3.43–3.48) | 1.36× (1.35–1.36) | 1.55× (1.54–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.070 s | 115 | 53.8 | 1.47× (1.43–1.50) | 2.87× (2.80–2.94) | 2.72× (2.63–2.81) | 3.58× (3.41–3.75) | 3.32× (3.24–3.41) | 5.78× (5.64–5.93) | 5.78× (5.64–5.91) | 2.27× (2.21–2.33) | 2.58× (2.52–2.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.060 s | 134 | 72.8 | 1.50× (1.46–1.54) | 2.47× (2.39–2.55) | 2.34× (2.26–2.43) | 2.95× (2.88–3.03) | 3.25× (3.19–3.32) | 6.88× (6.76–7.00) | 6.88× (6.77–6.99) | 2.70× (2.66–2.75) | 3.07× (3.02–3.12) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.132 s | 73 | 45.2 | 1.59× (1.57–1.60) | 3.33× (3.28–3.37) | 2.78× (2.74–2.83) | 2.89× (2.86–2.92) | 3.30× (3.26–3.33) | 3.95× (3.91–4.00) | 4.19× (4.15–4.23) | 1.54× (1.53–1.56) | 1.84× (1.82–1.86) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.076 s | 126 | 49.6 | 1.49× (1.43–1.55) | 3.12× (2.99–3.26) | 2.79× (2.63–2.96) | 3.93× (3.72–4.15) | 3.44× (3.31–3.56) | 6.68× (6.43–6.94) | 7.08× (6.80–7.38) | 2.61× (2.50–2.72) | 3.11× (2.99–3.23) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 71.7 | 1.61× (1.57–1.65) | 2.64× (2.56–2.72) | 2.50× (2.44–2.57) | 3.41× (3.34–3.48) | 3.20× (3.14–3.26) | 7.83× (7.73–7.94) | 8.30× (8.19–8.42) | 3.06× (2.99–3.12) | 3.64× (3.59–3.69) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 901 | 4.2 | 0.81× (0.80–0.82) | 3.69× (3.65–3.74) | 5.41× (5.34–5.47) | 3.79× (3.75–3.83) | 8.22× (8.10–8.34) | 3.08× (3.05–3.12) | 2.83× (2.79–2.86) | 1.20× (1.19–1.21) | 1.86× (1.84–1.89) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 712 | 5.5 | 0.56× (0.54–0.58) | 2.88× (2.77–2.99) | 4.93× (4.75–5.12) | 2.98× (2.88–3.09) | 6.47× (6.25–6.70) | 2.40× (2.31–2.49) | 2.20× (2.12–2.28) | 0.93× (0.89–0.97) | 1.45× (1.39–1.50) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 667 | 5.7 | 0.55× (0.54–0.56) | 2.77× (2.73–2.81) | 4.74× (4.67–4.81) | 2.86× (2.82–2.90) | 6.15× (6.04–6.26) | 2.30× (2.27–2.33) | 2.11× (2.08–2.14) | 0.89× (0.88–0.91) | 1.39× (1.37–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.058 s | 274 | 12.3 | 2.60× (2.59–2.62) | 5.09× (5.06–5.12) | 5.56× (5.53–5.59) | 5.60× (5.58–5.63) | 5.70× (5.67–5.74) | 6.30× (6.26–6.34) | 5.71× (5.65–5.78) | 1.94× (1.93–1.95) | 2.45× (2.44–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.043 s | 368 | 16.9 | 1.92× (1.85–1.98) | 3.79× (3.63–3.96) | 4.51× (4.35–4.68) | 4.95× (4.45–5.50) | 4.78× (4.67–4.90) | 8.36× (8.14–8.59) | 7.59× (7.35–7.83) | 2.57× (2.50–2.65) | 3.25× (3.16–3.34) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 389 | 27.6 | 1.76× (1.70–1.82) | 2.74× (2.67–2.81) | 3.56× (3.42–3.71) | 3.72× (3.59–3.84) | 3.98× (3.89–4.06) | 9.06× (8.90–9.22) | 8.22× (8.07–8.37) | 2.79× (2.74–2.84) | 3.52× (3.45–3.59) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.82× (4.80–4.84) | 10.88× (10.81–10.95) | 11.21× (11.15–11.27) | 12.34× (12.29–12.39) | 10.91× (10.85–10.98) | 12.00× (11.94–12.07) | 11.07× (10.99–11.14) | 3.54× (3.52–3.57) | 4.16× (4.14–4.18) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.90× (4.87–4.94) | 10.92× (10.83–11.01) | 11.47× (11.37–11.56) | 12.73× (12.64–12.83) | 10.80× (10.71–10.88) | 11.67× (11.57–11.77) | 10.76× (10.66–10.86) | 3.45× (3.41–3.48) | 4.05× (4.01–4.08) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.58× (5.48–5.69) | 9.37× (9.24–9.52) | 10.15× (9.97–10.33) | 10.66× (10.52–10.80) | 9.37× (9.26–9.48) | 8.48× (8.39–8.57) | 7.82× (7.72–7.92) | 2.50× (2.47–2.54) | 2.94× (2.91–2.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.70–0.73) | 3.68× (3.61–3.74) | 4.59× (4.51–4.68) | 3.77× (3.70–3.84) | 6.43× (6.32–6.55) | 3.16× (3.10–3.22) | 2.84× (2.78–2.89) | 1.14× (1.13–1.16) | 1.21× (1.17–1.25) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.61× (0.60–0.62) | 3.04× (2.99–3.09) | 5.29× (5.21–5.37) | 3.26× (3.21–3.31) | 5.46× (5.38–5.54) | 2.70× (2.66–2.75) | 2.43× (2.39–2.46) | 0.98× (0.96–1.00) | 1.03× (1.00–1.06) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.57–0.59) | 3.25× (3.19–3.31) | 5.15× (5.06–5.23) | 3.15× (3.11–3.19) | 5.29× (5.19–5.39) | 2.61× (2.58–2.65) | 2.35× (2.31–2.38) | 0.95× (0.92–0.98) | 1.00× (0.97–1.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.99× (2.89–3.10) | 3.10× (3.06–3.13) | 3.95× (3.84–4.06) | 4.18× (4.13–4.23) | 4.39× (4.33–4.46) | 2.74× (2.71–2.77) | 2.28× (2.26–2.30) | 2.19× (2.13–2.26) | 3.00× (2.96–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.41× (2.36–2.46) | 2.65× (2.59–2.70) | 3.24× (3.20–3.29) | 3.43× (3.37–3.50) | 3.56× (3.48–3.63) | 2.13× (2.08–2.17) | 1.77× (1.73–1.81) | 1.70× (1.66–1.75) | 2.33× (2.29–2.38) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.17× (2.07–2.28) | 1.91× (1.83–2.00) | 2.40× (2.28–2.52) | 2.23× (2.11–2.35) | 2.26× (2.17–2.36) | 1.12× (1.07–1.17) | 0.93× (0.89–0.97) | 0.90× (0.86–0.94) | 1.23× (1.17–1.29) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.48–1.50) | 2.91× (2.90–2.93) | 2.64× (2.60–2.68) | 2.72× (2.71–2.73) | 3.09× (3.08–3.11) | 3.42× (3.40–3.44) | 3.42× (3.39–3.44) | 1.35× (1.35–1.36) | 1.51× (1.50–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.42–1.45) | 2.79× (2.75–2.82) | 2.46× (2.43–2.49) | 3.29× (3.24–3.34) | 2.88× (2.84–2.91) | 3.10× (3.06–3.13) | 3.10× (3.06–3.13) | 1.23× (1.21–1.24) | 1.37× (1.35–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.67× (1.63–1.72) | 2.60× (2.55–2.65) | 2.11× (2.08–2.15) | 2.93× (2.87–2.98) | 2.76× (2.69–2.83) | 2.30× (2.27–2.33) | 2.30× (2.27–2.33) | 0.91× (0.90–0.92) | 1.01× (1.00–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.56–1.60) | 3.25× (3.21–3.30) | 2.72× (2.69–2.75) | 2.86× (2.83–2.89) | 3.26× (3.23–3.30) | 3.91× (3.87–3.95) | 4.14× (4.10–4.18) | 1.53× (1.52–1.55) | 1.79× (1.77–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.51–1.53) | 3.14× (3.10–3.18) | 2.63× (2.56–2.70) | 3.65× (3.60–3.70) | 3.09× (3.06–3.12) | 3.57× (3.55–3.60) | 3.79× (3.76–3.82) | 1.40× (1.39–1.41) | 1.64× (1.63–1.65) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.75–1.79) | 2.81× (2.77–2.85) | 2.14× (2.10–2.17) | 3.09× (3.04–3.13) | 2.78× (2.75–2.82) | 2.48× (2.44–2.51) | 2.62× (2.59–2.66) | 0.97× (0.96–0.98) | 1.14× (1.12–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.85) | 3.24× (3.20–3.28) | 4.24× (4.22–4.26) | 3.38× (3.35–3.41) | 7.15× (7.06–7.24) | 2.78× (2.75–2.81) | 2.56× (2.53–2.59) | 1.17× (1.16–1.18) | 1.18× (1.14–1.21) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.59–0.62) | 2.43× (2.37–2.49) | 4.12× (4.03–4.23) | 2.67× (2.60–2.74) | 5.54× (5.40–5.67) | 2.11× (2.06–2.17) | 1.94× (1.89–2.00) | 0.89× (0.86–0.92) | 0.89× (0.86–0.93) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.57× (2.53–2.62) | 4.01× (3.96–4.06) | 2.62× (2.58–2.66) | 5.36× (5.27–5.46) | 2.07× (2.04–2.10) | 1.90× (1.87–1.93) | 0.87× (0.85–0.88) | 0.87× (0.84–0.90) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.55× (2.54–2.56) | 4.86× (4.83–4.89) | 5.32× (5.30–5.33) | 5.45× (5.42–5.48) | 5.55× (5.51–5.58) | 6.12× (6.09–6.16) | 5.56× (5.49–5.62) | 1.91× (1.90–1.92) | 2.33× (2.32–2.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.94× (1.92–1.96) | 3.66× (3.63–3.69) | 4.02× (3.98–4.06) | 4.49× (4.43–4.55) | 4.10× (4.06–4.13) | 4.41× (4.36–4.45) | 4.00× (3.95–4.05) | 1.37× (1.36–1.39) | 1.68× (1.66–1.69) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.90× (1.85–1.95) | 2.83× (2.77–2.89) | 3.08× (3.00–3.16) | 3.29× (3.21–3.36) | 3.08× (3.04–3.12) | 2.72× (2.68–2.77) | 2.47× (2.43–2.52) | 0.85× (0.83–0.86) | 1.04× (1.02–1.05) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.50–0.52) | 0.49× (0.47–0.51) | 1.59× (1.59–1.60) | 1.30× (1.29–1.31) | 18.01× (17.94–18.09) | 0.45× (0.45–0.45) | 0.48× (0.47–0.48) | 0.71× (0.70–0.72) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.70× (0.70–0.71) | 1.05× (0.92–1.21) | 1.44× (1.43–1.46) | 1.23× (1.22–1.25) | 11.42× (11.32–11.53) | 0.29× (0.28–0.29) | 0.30× (0.30–0.30) | 0.45× (0.44–0.46) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.86–0.88) | 1.55× (1.39–1.72) | 1.53× (1.50–1.56) | 1.35× (1.33–1.37) | 8.93× (8.81–9.04) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.92× (0.92–0.92) | 4.81× (4.80–4.81) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.93× (0.93–0.94) | 4.76× (4.75–4.77) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.92) | 0.93× (0.93–0.93) | 4.76× (4.75–4.77) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.68) | 0.56× (0.56–0.56) | 2.15× (2.15–2.16) | 0.87× (0.86–0.88) | 10.18× (10.13–10.22) | 0.85× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.95–0.97) | 0.46× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.68–0.72) | 0.70× (0.62–0.77) | 1.65× (1.60–1.70) | 0.86× (0.83–0.89) | 5.98× (5.81–6.16) | 0.50× (0.48–0.51) | 0.51× (0.49–0.53) | 0.56× (0.55–0.58) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.63–0.71) | 0.75× (0.69–0.81) | 1.18× (1.12–1.24) | 0.74× (0.69–0.78) | 3.47× (3.30–3.65) | 0.28× (0.27–0.29) | 0.29× (0.27–0.30) | 0.31× (0.30–0.33) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.76× (0.76–0.77) | 5.28× (5.27–5.29) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.55× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.59× (0.58–0.61) | 0.46× (0.44–0.49) | 1.04× (1.02–1.06) | 0.84× (0.82–0.87) | 3.62× (3.56–3.68) | 0.23× (0.23–0.24) | 0.24× (0.23–0.25) | 0.37× (0.36–0.38) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.68× (0.66–0.70) | 0.48× (0.47–0.49) | 0.92× (0.91–0.93) | 0.88× (0.87–0.89) | 2.68× (2.66–2.71) | 0.17× (0.16–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.87× (0.86–0.87) | 5.34× (5.32–5.35) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.53–0.55) | 0.41× (0.38–0.45) | 0.95× (0.94–0.96) | 0.80× (0.77–0.83) | 3.29× (3.25–3.33) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.32–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.64× (0.63–0.65) | 0.50× (0.47–0.53) | 0.84× (0.83–0.86) | 0.87× (0.83–0.90) | 2.45× (2.41–2.49) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.26× (1.25–1.27) | 0.91× (0.91–0.92) | 6.28× (6.25–6.32) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.81–1.82) | 0.91× (0.90–0.91) | 6.03× (6.01–6.04) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.81–1.82) | 0.91× (0.90–0.91) | 6.03× (6.01–6.06) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.51× (1.50–1.51) | 0.74× (0.73–0.75) | 6.97× (6.96–6.99) | 0.44× (0.43–0.45) | 0.46× (0.45–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.51–0.55) | 0.49× (0.45–0.53) | 1.17× (1.13–1.22) | 0.83× (0.79–0.86) | 3.90× (3.77–4.03) | 0.25× (0.24–0.25) | 0.26× (0.25–0.27) | 0.39× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.51× (0.48–0.55) | 0.93× (0.90–0.96) | 0.79× (0.76–0.81) | 2.40× (2.34–2.47) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 667 | 1.51 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,197 | 1.55 | 1.03× (1.02–1.04) | 87% | 1.03× (1.02–1.04) | 1.05× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,568 | 2.14 | 1.42× (1.40–1.43) | 58% | 1.22× (1.21–1.23) | 1.64× (1.61–1.67) |

**Best:** mibz2 at 4 threads (1,568 MB/s); lbzip2 at 4 threads (195 MB/s); pbz2 at 4 threads (296 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.23, lbzip2 1t 0.09, lbzip2 2t 0.33, lbzip2 4t 0.49, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 15%, mibz2 4t 17%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.30 | 0.02 | 0.07 | 0.134 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3245 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.5% |
| MTF + RLE2 | 1.59 | 18.8% |
| T-vector build | 1.51 | 17.8% |
| walk (the one each build uses) | 4.25 | 50.3% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.13 | 1.5% |
| CRC | 0.26 | 3.0% |
| **total** | 8.46 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.486 | 1.319 | (in its total) | 2.71× (2.70–2.72) |  |
| walk | 1.251 | 2.648 | (in its total) | 2.11× (2.10–2.12) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.055 | (in its total) | 1.14× (1.12–1.15) |  |
| inverse BWT, total | 1.785 | 4.023 | 3.206 | 2.25× (2.24–2.26) | 1.79× (1.78–1.80) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 45m42s ± 5m23s |
| 4 threads | 19m35s ± 2m46s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m55s ± 1m33s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 10m55s ± 1m33s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.43 ns a byte of output at 4 threads (CPU, summed over them), 1.26 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3244.9 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261220.41.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/background/journals/index.md>).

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

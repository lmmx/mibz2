# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4223/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4223/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4223/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4223/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4223/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4223/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`85a8617`](<https://github.com/lmmx/mibz2/commit/85a8617ff54927abf13ea33cc98161854c4cc517>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53001978941>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.223 s | 939 | 4.5 | 5.78× (5.65–5.92) | 13.68× (13.41–13.96) | 14.28× (13.76–14.82) | 15.55× (15.24–15.86) | 15.05× (14.75–15.35) | 15.19× (14.77–15.62) | 14.66× (14.26–15.07) | 4.43× (4.30–4.57) | 4.04× (3.96–4.13) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.124 s | 1,689 | 4.6 | 6.02× (5.83–6.22) | 13.52× (12.88–14.19) | 15.71× (15.07–16.39) | 15.71× (14.97–16.50) | 14.56× (14.06–15.06) | 27.28× (26.07–28.55) | 26.33× (25.08–27.64) | 7.96× (7.69–8.25) | 7.26× (7.01–7.53) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.095 s | 2,203 | 6.2 | 6.46× (6.32–6.60) | 12.47× (12.02–12.93) | 14.22× (13.73–14.74) | 14.05× (13.58–14.53) | 14.19× (13.83–14.56) | 35.26× (33.99–36.58) | 34.03× (33.11–34.98) | 10.29× (9.87–10.73) | 9.39× (9.01–9.79) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,270 | 3.6 | 0.64× (0.63–0.66) | 3.35× (3.16–3.55) | 4.64× (4.51–4.77) | 3.83× (3.68–3.98) | 6.86× (6.64–7.09) | 2.77× (2.63–2.91) | 2.86× (2.71–3.03) | 1.30× (1.26–1.34) | 1.31× (1.28–1.34) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,081 | 4.3 | 0.48× (0.46–0.51) | 2.79× (2.66–2.92) | 5.61× (5.34–5.88) | 3.22× (3.09–3.35) | 5.82× (5.61–6.04) | 2.34× (2.25–2.43) | 2.42× (2.29–2.55) | 1.10× (1.04–1.15) | 1.10× (1.06–1.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,096 | 4.2 | 0.48× (0.47–0.49) | 2.76× (2.71–2.82) | 5.60× (5.49–5.72) | 3.29× (3.20–3.38) | 5.84× (5.72–5.97) | 2.35× (2.28–2.43) | 2.44× (2.35–2.53) | 1.10× (1.09–1.12) | 1.11× (1.09–1.14) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 666 | 6.6 | 2.67× (2.58–2.77) | 3.38× (3.26–3.51) | 3.91× (3.79–4.03) | 4.23× (4.14–4.33) | 5.00× (4.81–5.20) | 3.11× (3.03–3.18) | 2.87× (2.80–2.95) | 2.13× (2.05–2.21) | 2.21× (2.10–2.32) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.020 s | 963 | 8.7 | 2.08× (1.88–2.31) | 2.82× (2.53–3.15) | 4.01× (3.59–4.49) | 3.44× (3.05–3.87) | 5.05× (4.57–5.59) | 4.27× (3.90–4.68) | 3.95× (3.61–4.33) | 2.93× (2.67–3.21) | 3.03× (2.72–3.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 968 | 15.9 | 1.82× (1.74–1.91) | 2.05× (1.97–2.13) | 3.19× (2.94–3.47) | 2.45× (2.29–2.62) | 4.42× (4.23–4.62) | 4.46× (4.31–4.61) | 4.13× (4.00–4.26) | 3.06× (2.96–3.16) | 3.17× (2.95–3.41) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.095 s | 84 | 50.6 | 1.55× (1.48–1.63) | 3.46× (3.33–3.59) | 3.18× (3.05–3.33) | 3.25× (3.10–3.42) | 3.60× (3.43–3.77) | 3.87× (3.70–4.06) | 3.97× (3.81–4.14) | 1.40× (1.31–1.48) | 1.47× (1.42–1.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.055 s | 144 | 55.0 | 1.52× (1.40–1.64) | 3.42× (3.24–3.60) | 3.44× (3.16–3.74) | 4.06× (3.78–4.36) | 3.88× (3.60–4.18) | 6.59× (6.10–7.11) | 6.75× (6.23–7.32) | 2.37× (2.18–2.58) | 2.51× (2.28–2.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 175 | 75.5 | 1.65× (1.59–1.71) | 3.28× (3.15–3.42) | 3.25× (3.09–3.41) | 3.93× (3.71–4.16) | 4.04× (3.89–4.20) | 8.21× (7.95–8.47) | 8.41× (8.18–8.65) | 2.96× (2.82–3.10) | 3.12× (2.99–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 87 | 48.8 | 1.50× (1.43–1.57) | 3.64× (3.48–3.81) | 3.19× (3.05–3.34) | 3.23× (3.08–3.39) | 3.68× (3.49–3.87) | 4.42× (4.18–4.67) | 4.59× (4.37–4.82) | 1.53× (1.45–1.61) | 1.62× (1.55–1.68) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.061 s | 156 | 52.0 | 1.50× (1.42–1.57) | 3.67× (3.33–4.05) | 3.48× (3.07–3.94) | 4.47× (4.18–4.78) | 3.95× (3.74–4.17) | 7.94× (7.39–8.53) | 8.24× (7.69–8.84) | 2.74× (2.57–2.93) | 2.90× (2.74–3.08) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.051 s | 187 | 75.5 | 1.72× (1.68–1.76) | 3.60× (3.49–3.71) | 3.46× (3.36–3.56) | 4.42× (4.35–4.49) | 4.07× (4.02–4.13) | 9.97× (9.59–10.37) | 10.35× (10.02–10.68) | 3.45× (3.36–3.53) | 3.64× (3.50–3.80) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,020 | 4.8 | 0.77× (0.74–0.81) | 3.21× (3.06–3.38) | 4.46× (4.28–4.66) | 3.57× (3.43–3.72) | 8.04× (7.93–8.16) | 2.62× (2.54–2.70) | 2.73× (2.58–2.89) | 1.26× (1.22–1.31) | 1.07× (1.05–1.10) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 816 | 6.1 | 0.49× (0.46–0.52) | 2.51× (2.44–2.59) | 5.24× (4.85–5.66) | 2.86× (2.75–2.97) | 6.41× (6.22–6.61) | 2.10× (2.02–2.18) | 2.19× (2.07–2.31) | 1.01× (0.99–1.04) | 0.86× (0.84–0.88) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 787 | 6.2 | 0.48× (0.46–0.51) | 2.51× (2.38–2.65) | 5.01× (4.76–5.28) | 2.84× (2.66–3.03) | 6.37× (6.11–6.65) | 2.04× (1.92–2.16) | 2.12× (1.98–2.28) | 0.98× (0.93–1.04) | 0.83× (0.80–0.87) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 311 | 13.9 | 2.24× (2.22–2.25) | 4.73× (4.60–4.87) | 5.38× (5.35–5.40) | 5.55× (5.39–5.71) | 5.90× (5.77–6.04) | 5.72× (5.56–5.89) | 5.54× (5.34–5.73) | 1.83× (1.78–1.89) | 1.80× (1.75–1.85) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 433 | 18.5 | 1.68× (1.54–1.84) | 3.67× (3.43–3.92) | 4.64× (4.23–5.09) | 4.72× (4.29–5.20) | 4.96× (4.61–5.33) | 7.63× (6.95–8.38) | 7.38× (6.79–8.03) | 2.45× (2.23–2.68) | 2.40× (2.20–2.63) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 494 | 29.6 | 1.85× (1.80–1.91) | 3.22× (3.12–3.34) | 4.24× (4.11–4.38) | 4.39× (4.32–4.47) | 4.79× (4.66–4.93) | 9.10× (8.56–9.66) | 8.80× (8.37–9.25) | 2.91× (2.75–3.08) | 2.86× (2.71–3.03) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.75× (5.61–5.88) | 13.58× (13.31–13.85) | 14.16× (13.64–14.69) | 15.44× (15.13–15.75) | 14.94× (14.65–15.24) | 15.08× (14.67–15.50) | 14.55× (14.16–14.96) | 4.41× (4.27–4.55) | 4.00× (3.91–4.08) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.91× (5.80–6.01) | 14.10× (13.53–14.70) | 15.02× (14.38–15.68) | 16.57× (15.79–17.38) | 14.80× (14.43–15.18) | 14.61× (14.08–15.17) | 14.10× (13.58–14.64) | 4.27× (4.15–4.39) | 3.87× (3.77–3.98) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.98× (6.87–7.08) | 14.88× (14.23–15.55) | 15.34× (14.68–16.03) | 16.75× (16.16–17.36) | 15.37× (14.90–15.84) | 10.75× (10.35–11.17) | 10.37× (9.99–10.77) | 3.14× (3.02–3.27) | 2.85× (2.72–2.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.66–0.69) | 2.90× (2.75–3.07) | 3.94× (3.83–4.05) | 3.57× (3.43–3.72) | 6.34× (6.14–6.55) | 2.61× (2.47–2.76) | 2.70× (2.56–2.85) | 1.28× (1.24–1.32) | 0.89× (0.86–0.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.52× (0.49–0.56) | 2.44× (2.28–2.62) | 4.68× (4.43–4.95) | 2.97× (2.85–3.09) | 5.28× (5.10–5.47) | 2.16× (2.08–2.25) | 2.23× (2.12–2.36) | 1.06× (1.01–1.11) | 0.74× (0.70–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.53) | 2.85× (2.78–2.92) | 4.71× (4.57–4.85) | 3.07× (2.99–3.16) | 5.35× (5.24–5.47) | 2.21× (2.14–2.28) | 2.28× (2.20–2.37) | 1.08× (1.06–1.10) | 0.75× (0.73–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.59× (2.51–2.68) | 3.07× (2.98–3.15) | 3.63× (3.54–3.73) | 4.07× (3.98–4.17) | 4.80× (4.61–5.00) | 3.00× (2.93–3.08) | 2.78× (2.70–2.86) | 2.08× (2.00–2.15) | 2.08× (2.00–2.16) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.18× (2.10–2.26) | 2.67× (2.52–2.82) | 3.13× (3.01–3.26) | 3.35× (3.22–3.49) | 3.86× (3.73–4.01) | 2.30× (2.25–2.35) | 2.13× (2.09–2.17) | 1.59× (1.54–1.65) | 1.59× (1.51–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.91× (1.82–2.01) | 1.73× (1.64–1.81) | 2.22× (2.14–2.31) | 2.18× (2.05–2.32) | 2.31× (2.20–2.43) | 1.26× (1.21–1.30) | 1.16× (1.13–1.20) | 0.87× (0.84–0.90) | 0.87× (0.81–0.93) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.54× (1.47–1.62) | 3.38× (3.26–3.51) | 3.09× (2.95–3.24) | 3.21× (3.06–3.38) | 3.55× (3.38–3.73) | 3.83× (3.65–4.01) | 3.92× (3.76–4.09) | 1.39× (1.31–1.48) | 1.37× (1.32–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.53× (1.48–1.58) | 3.43× (3.42–3.45) | 3.19× (3.09–3.30) | 3.92× (3.90–3.95) | 3.55× (3.51–3.59) | 3.66× (3.60–3.73) | 3.75× (3.68–3.83) | 1.33× (1.29–1.37) | 1.32× (1.26–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.76× (1.70–1.83) | 3.32× (3.20–3.45) | 2.95× (2.85–3.05) | 3.66× (3.52–3.81) | 3.40× (3.26–3.54) | 2.61× (2.54–2.69) | 2.68× (2.61–2.74) | 0.95× (0.90–1.00) | 0.94× (0.90–0.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.49× (1.42–1.56) | 3.57× (3.42–3.74) | 3.12× (2.98–3.26) | 3.20× (3.05–3.36) | 3.64× (3.46–3.83) | 4.37× (4.14–4.62) | 4.54× (4.32–4.77) | 1.52× (1.44–1.60) | 1.55× (1.49–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.56) | 3.69× (3.57–3.81) | 3.31× (3.03–3.61) | 4.23× (4.09–4.37) | 3.65× (3.60–3.69) | 4.27× (4.09–4.46) | 4.43× (4.28–4.59) | 1.48× (1.44–1.53) | 1.51× (1.45–1.58) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.74–1.88) | 3.73× (3.63–3.83) | 2.92× (2.79–3.05) | 3.94× (3.83–4.05) | 3.47× (3.40–3.54) | 3.00× (2.91–3.09) | 3.11× (3.04–3.19) | 1.04× (1.02–1.06) | 1.06× (1.02–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.77–0.84) | 2.58× (2.53–2.64) | 3.76× (3.64–3.89) | 3.21× (3.09–3.33) | 7.05× (6.95–7.14) | 2.39× (2.33–2.46) | 2.48× (2.33–2.63) | 1.23× (1.19–1.27) | 0.85× (0.82–0.88) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.51–0.58) | 2.03× (1.93–2.13) | 4.06× (3.77–4.38) | 2.58× (2.49–2.68) | 5.57× (5.40–5.73) | 1.89× (1.83–1.96) | 1.96× (1.85–2.07) | 0.97× (0.95–0.99) | 0.67× (0.66–0.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.50–0.54) | 2.37× (2.28–2.47) | 3.93× (3.75–4.13) | 2.63× (2.46–2.80) | 5.66× (5.41–5.91) | 1.88× (1.77–1.99) | 1.94× (1.81–2.09) | 0.96× (0.91–1.02) | 0.67× (0.64–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.20× (2.19–2.22) | 4.56× (4.44–4.68) | 5.18× (5.16–5.21) | 5.42× (5.26–5.58) | 5.77× (5.64–5.90) | 5.59× (5.42–5.75) | 5.40× (5.21–5.60) | 1.81× (1.76–1.86) | 1.69× (1.64–1.74) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.75× (1.66–1.84) | 3.66× (3.48–3.86) | 4.31× (4.06–4.59) | 4.58× (4.29–4.89) | 4.39× (4.18–4.63) | 4.12× (3.88–4.38) | 3.99× (3.79–4.19) | 1.34× (1.26–1.42) | 1.24× (1.17–1.32) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.84× (1.75–1.94) | 3.22× (3.11–3.34) | 3.62× (3.53–3.71) | 3.81× (3.76–3.86) | 3.67× (3.60–3.74) | 2.62× (2.46–2.79) | 2.53× (2.41–2.66) | 0.85× (0.80–0.90) | 0.79× (0.74–0.84) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.52) | 0.45× (0.43–0.47) | 1.59× (1.58–1.59) | 1.30× (1.30–1.31) | 17.94× (17.90–17.99) | 0.45× (0.44–0.45) | 0.47× (0.46–0.48) | 0.70× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 28 MB | 0.70× (0.69–0.70) | 0.94× (0.79–1.12) | 1.41× (1.39–1.42) | 1.22× (1.21–1.24) | 11.30× (11.17–11.42) | 0.28× (0.28–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.85–0.88) | 1.35× (1.15–1.57) | 1.53× (1.50–1.55) | 1.33× (1.30–1.37) | 8.91× (8.79–9.03) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.92× (0.92–0.92) | 4.80× (4.79–4.82) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.24) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.92–0.93) | 4.75× (4.74–4.76) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.93× (0.93–0.94) | 4.76× (4.74–4.77) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.54× (0.53–0.57) | 2.15× (2.15–2.16) | 0.87× (0.86–0.88) | 10.18× (10.15–10.21) | 0.85× (0.85–0.86) | 0.88× (0.88–0.89) | 0.96× (0.95–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.73) | 0.65× (0.59–0.72) | 1.65× (1.61–1.69) | 0.86× (0.83–0.88) | 6.01× (5.86–6.17) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.58) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.68–0.71) | 0.73× (0.69–0.78) | 1.21× (1.18–1.24) | 0.77× (0.75–0.79) | 3.65× (3.55–3.74) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.18–1.19) | 0.76× (0.76–0.77) | 5.27× (5.26–5.28) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.59) | 0.46× (0.42–0.49) | 1.03× (1.02–1.05) | 0.82× (0.79–0.86) | 3.57× (3.52–3.62) | 0.23× (0.23–0.23) | 0.24× (0.24–0.24) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.68× (0.66–0.69) | 0.48× (0.48–0.49) | 0.92× (0.91–0.93) | 0.88× (0.86–0.89) | 2.69× (2.67–2.72) | 0.17× (0.17–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.87× (0.86–0.87) | 5.32× (5.31–5.33) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.55× (0.53–0.56) | 0.39× (0.36–0.43) | 0.96× (0.94–0.97) | 0.79× (0.76–0.81) | 3.28× (3.22–3.34) | 0.21× (0.21–0.22) | 0.22× (0.21–0.23) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.63× (0.62–0.65) | 0.50× (0.46–0.53) | 0.83× (0.82–0.85) | 0.88× (0.85–0.91) | 2.41× (2.37–2.44) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.23–0.26) | 1.26× (1.25–1.26) | 0.92× (0.91–0.93) | 6.31× (6.28–6.34) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.80–1.82) | 0.91× (0.90–0.91) | 6.01× (5.98–6.04) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.22–0.23) | 1.80× (1.80–1.81) | 0.90× (0.89–0.90) | 5.99× (5.97–6.01) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.41× (0.41–0.42) | 1.50× (1.50–1.51) | 0.75× (0.74–0.75) | 6.99× (6.96–7.01) | 0.44× (0.44–0.45) | 0.46× (0.45–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.52–0.55) | 0.49× (0.46–0.52) | 1.17× (1.13–1.21) | 0.80× (0.78–0.82) | 3.89× (3.77–4.02) | 0.25× (0.24–0.25) | 0.26× (0.25–0.26) | 0.38× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.46× (0.42–0.49) | 0.93× (0.91–0.95) | 0.77× (0.74–0.80) | 2.40× (2.35–2.44) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 939 | 1.07 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,689 | 1.10 | 1.03× (1.00–1.07) | 90% | 1.07× (1.04–1.10) | 1.06× (1.03–1.10) |
| 4: all 4 CPUs, sharing SMT siblings | 2,203 | 1.48 | 1.40× (1.33–1.48) | 58% | 1.54× (1.52–1.55) | 1.70× (1.64–1.77) |

**Best:** mibz2 at 4 threads (2,203 MB/s); lbzip2 at 4 threads (173 MB/s); pbz2 at 4 threads (338 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.04, mibz2 4t 1.22, lbzip2 1t 0.04, lbzip2 2t 0.22, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.38, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 21%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.20 | 0.02 | 0.06 | 0.095 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4200 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.0% |
| MTF + RLE2 | 1.68 | 15.7% |
| T-vector build | 1.55 | 14.5% |
| walk (the one each build uses) | 6.41 | 59.7% |
| of which: segment assembly | 0.34 | 3.1% |
| RLE1 | 0.21 | 1.9% |
| CRC | 0.14 | 1.3% |
| **total** | 10.73 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.349 | 0.872 | (in its total) | 2.50× (2.49–2.50) |  |
| walk | 1.431 | 2.738 | (in its total) | 1.92× (1.91–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.072 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 1.859 | 3.682 | 1.912 | 1.98× (1.98–1.99) | 1.03× (1.02–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 32m49s ± 3m52s |
| 4 threads | 14m09s ± 2m03s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m14s ± 1m10s |
| the scanner alone (its serial part) | 5m40s ± 19.7s |
| the workers alone, over 4 | 7m14s ± 1m10s |

At 4 threads the workers bound it. Per byte: the scanner 3.3 ns a byte of bz2, the workers 0.95 ns a byte of output at 4 threads (CPU, summed over them), 0.89 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 4199.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4223/background/journals/index.md>).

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

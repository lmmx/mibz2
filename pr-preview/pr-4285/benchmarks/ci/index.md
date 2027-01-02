# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4285/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4285/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4285/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4285/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4285/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4285/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`2e6cdea`](<https://github.com/lmmx/mibz2/commit/2e6cdeab7967251cef1f68a2b8dd4dd81f7d9ebe>) (2027-01-02).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53248948264>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.246 s | 854 | 4.4 | 4.93× (4.85–5.01) | 11.31× (11.13–11.50) | 11.65× (11.46–11.83) | 13.24× (13.04–13.45) | 11.65× (11.47–11.84) | 12.24× (12.05–12.43) | 11.56× (11.38–11.74) | 3.65× (3.60–3.71) | 4.09× (4.02–4.16) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.135 s | 1,552 | 4.4 | 5.23× (5.03–5.44) | 10.56× (10.17–10.98) | 12.19× (11.74–12.65) | 12.74× (12.33–13.16) | 11.27× (10.86–11.70) | 22.13× (21.32–22.98) | 20.89× (20.15–21.67) | 6.61× (6.37–6.86) | 7.40× (7.15–7.67) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.104 s | 2,017 | 6.1 | 5.40× (5.28–5.51) | 8.15× (7.95–8.35) | 10.07× (9.79–10.36) | 9.87× (9.64–10.11) | 9.68× (9.43–9.94) | 28.84× (28.26–29.42) | 27.22× (26.66–27.79) | 8.61× (8.43–8.79) | 9.64× (9.44–9.84) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,360 | 3.0 | 0.69× (0.69–0.70) | 4.17× (4.12–4.22) | 5.58× (5.51–5.65) | 4.32× (4.27–4.37) | 7.36× (7.22–7.50) | 3.26× (3.20–3.32) | 3.24× (3.20–3.28) | 1.16× (1.15–1.17) | 2.34× (2.09–2.63) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,194 | 3.6 | 0.57× (0.55–0.59) | 3.04× (2.95–3.13) | 6.09× (5.91–6.27) | 3.83× (3.73–3.94) | 6.34× (6.18–6.51) | 2.84× (2.75–2.93) | 2.82× (2.73–2.91) | 1.01× (0.98–1.04) | 2.04× (1.83–2.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,140 | 3.6 | 0.55× (0.55–0.56) | 2.93× (2.90–2.97) | 5.85× (5.78–5.93) | 3.65× (3.60–3.71) | 6.18× (6.08–6.27) | 2.73× (2.68–2.78) | 2.71× (2.68–2.75) | 0.97× (0.95–0.99) | 1.96× (1.77–2.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 854 | 4.7 | 3.10× (3.08–3.12) | 3.55× (3.54–3.57) | 4.40× (4.31–4.49) | 4.73× (4.71–4.75) | 5.15× (5.11–5.19) | 3.21× (3.19–3.23) | 2.62× (2.61–2.63) | 2.40× (2.39–2.41) | 3.54× (3.52–3.55) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,229 | 6.0 | 2.40× (2.21–2.60) | 3.07× (2.88–3.28) | 4.58× (4.15–5.05) | 3.90× (3.60–4.23) | 5.45× (5.07–5.85) | 4.41× (4.12–4.71) | 3.60× (3.37–3.84) | 3.30× (3.09–3.53) | 4.87× (4.56–5.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,060 | 12.1 | 2.03× (1.94–2.11) | 2.10× (1.89–2.32) | 3.17× (2.97–3.38) | 2.38× (2.26–2.51) | 4.43× (4.27–4.59) | 3.99× (3.83–4.16) | 3.26× (3.13–3.39) | 2.99× (2.87–3.11) | 4.40× (4.23–4.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.097 s | 83 | 45.5 | 1.53× (1.47–1.60) | 2.94× (2.81–3.07) | 2.69× (2.58–2.81) | 2.82× (2.71–2.95) | 3.08× (2.96–3.21) | 3.32× (3.19–3.46) | 3.44× (3.30–3.59) | 1.38× (1.33–1.44) | 1.55× (1.48–1.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 139 | 49.9 | 1.47× (1.37–1.57) | 2.81× (2.69–2.94) | 2.68× (2.51–2.87) | 3.57× (3.35–3.81) | 3.25× (3.04–3.47) | 5.51× (5.18–5.86) | 5.70× (5.37–6.06) | 2.29× (2.15–2.45) | 2.57× (2.40–2.75) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 66.0 | 1.54× (1.50–1.57) | 2.45× (2.39–2.51) | 2.48× (2.42–2.54) | 3.03× (2.97–3.09) | 3.32× (3.26–3.37) | 6.81× (6.70–6.93) | 7.06× (6.92–7.20) | 2.84× (2.79–2.89) | 3.18× (3.09–3.28) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.106 s | 90 | 41.5 | 1.70× (1.69–1.71) | 3.39× (3.35–3.43) | 2.99× (2.96–3.02) | 3.12× (3.10–3.13) | 3.42× (3.40–3.43) | 4.13× (4.10–4.15) | 4.42× (4.40–4.45) | 1.65× (1.63–1.67) | 2.00× (1.99–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.062 s | 154 | 45.4 | 1.59× (1.53–1.65) | 3.14× (3.02–3.27) | 2.92× (2.83–3.02) | 4.09× (3.95–4.23) | 3.54× (3.42–3.67) | 6.96× (6.72–7.20) | 7.46× (7.21–7.72) | 2.78× (2.68–2.88) | 3.38× (3.26–3.49) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 177 | 63.3 | 1.64× (1.58–1.71) | 2.65× (2.59–2.70) | 2.58× (2.50–2.66) | 3.50× (3.40–3.60) | 3.26× (3.21–3.32) | 8.06× (7.88–8.24) | 8.64× (8.46–8.82) | 3.22× (3.16–3.29) | 3.91× (3.83–3.99) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,093 | 4.0 | 0.80× (0.79–0.81) | 4.48× (4.43–4.53) | 5.63× (5.56–5.69) | 3.97× (3.93–4.01) | 8.58× (8.44–8.73) | 2.94× (2.91–2.98) | 2.98× (2.95–3.02) | 1.20× (1.19–1.21) | 2.25× (2.23–2.27) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 858 | 5.2 | 0.55× (0.53–0.56) | 2.63× (2.58–2.69) | 5.29× (5.18–5.40) | 3.14× (3.06–3.22) | 6.74× (6.58–6.90) | 2.30× (2.25–2.35) | 2.33× (2.28–2.38) | 0.94× (0.92–0.96) | 1.76× (1.72–1.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 813 | 5.3 | 0.53× (0.53–0.54) | 2.53× (2.50–2.56) | 5.06× (5.00–5.12) | 3.01× (2.97–3.04) | 6.54× (6.17–6.94) | 2.20× (2.17–2.22) | 2.23× (2.20–2.25) | 0.90× (0.88–0.92) | 1.68× (1.66–1.70) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.047 s | 336 | 11.4 | 2.36× (2.34–2.39) | 4.72× (4.67–4.76) | 5.34× (5.29–5.39) | 5.67× (5.62–5.72) | 5.73× (5.69–5.77) | 5.58× (5.53–5.64) | 5.52× (5.49–5.54) | 1.93× (1.91–1.95) | 2.35× (2.33–2.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 448 | 15.5 | 1.74× (1.67–1.82) | 3.72× (3.51–3.95) | 4.34× (4.15–4.53) | 4.83× (4.63–5.04) | 4.86× (4.67–5.07) | 7.47× (7.21–7.74) | 7.39× (7.13–7.65) | 2.58× (2.49–2.68) | 3.15× (3.03–3.26) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 505 | 24.9 | 1.76× (1.69–1.84) | 2.78× (2.62–2.95) | 3.54× (3.40–3.68) | 4.02× (3.89–4.15) | 4.30× (4.19–4.42) | 8.44× (8.30–8.58) | 8.35× (8.17–8.53) | 2.92× (2.87–2.97) | 3.55× (3.50–3.61) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.90× (4.82–4.98) | 11.22× (11.03–11.40) | 11.56× (11.37–11.75) | 13.16× (12.95–13.37) | 11.58× (11.40–11.77) | 12.16× (11.97–12.35) | 11.48× (11.30–11.66) | 3.64× (3.58–3.69) | 4.05× (3.98–4.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.93× (4.90–4.96) | 11.17× (11.10–11.26) | 11.67× (11.59–11.74) | 13.60× (13.50–13.69) | 11.46× (11.38–11.55) | 11.96× (11.88–12.04) | 11.29× (11.22–11.36) | 3.58× (3.55–3.60) | 3.98× (3.95–4.01) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.73× (5.60–5.86) | 9.67× (9.50–9.83) | 10.37× (10.24–10.49) | 11.74× (11.63–11.86) | 10.10× (9.98–10.22) | 8.82× (8.72–8.93) | 8.33× (8.24–8.42) | 2.64× (2.61–2.67) | 2.94× (2.90–2.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.48× (3.43–3.54) | 4.63× (4.58–4.68) | 3.97× (3.93–4.02) | 6.70× (6.58–6.82) | 3.03× (2.97–3.08) | 3.00× (2.97–3.04) | 1.14× (1.13–1.16) | 1.97× (1.94–2.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.58–0.62) | 2.83× (2.75–2.92) | 5.07× (4.94–5.21) | 3.45× (3.36–3.53) | 5.62× (5.49–5.76) | 2.56× (2.48–2.63) | 2.54× (2.47–2.61) | 0.97× (0.94–1.00) | 1.66× (1.62–1.71) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.57–0.58) | 3.07× (3.02–3.13) | 4.96× (4.87–5.05) | 3.37× (3.32–3.42) | 5.58× (5.50–5.67) | 2.52× (2.48–2.56) | 2.50× (2.47–2.53) | 0.95× (0.94–0.97) | 1.64× (1.62–1.66) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.96× (2.94–2.97) | 3.25× (3.23–3.26) | 3.82× (3.80–3.83) | 4.47× (4.45–4.49) | 4.86× (4.82–4.90) | 3.05× (3.04–3.07) | 2.51× (2.50–2.52) | 2.31× (2.30–2.31) | 3.03× (3.01–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.44× (2.39–2.49) | 2.68× (2.63–2.74) | 3.58× (3.52–3.65) | 3.60× (3.53–3.67) | 3.91× (3.84–3.97) | 2.34× (2.30–2.38) | 1.92× (1.89–1.96) | 1.77× (1.73–1.80) | 2.32× (2.27–2.37) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.04–2.22) | 1.84× (1.76–1.93) | 2.36× (2.27–2.44) | 2.21× (2.12–2.30) | 2.26× (2.19–2.32) | 1.17× (1.14–1.21) | 0.96× (0.93–0.99) | 0.88× (0.86–0.91) | 1.16× (1.13–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.46–1.59) | 2.86× (2.75–2.98) | 2.62× (2.51–2.73) | 2.79× (2.68–2.91) | 3.05× (2.93–3.18) | 3.28× (3.15–3.42) | 3.40× (3.26–3.55) | 1.38× (1.32–1.43) | 1.52× (1.46–1.59) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.49× (1.48–1.51) | 2.81× (2.79–2.83) | 2.50× (2.49–2.52) | 3.40× (3.35–3.45) | 2.90× (2.86–2.94) | 3.05× (3.00–3.09) | 3.16× (3.11–3.20) | 1.28× (1.26–1.30) | 1.41× (1.40–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.67× (1.62–1.72) | 2.65× (2.58–2.72) | 2.23× (2.17–2.29) | 3.06× (2.99–3.12) | 2.86× (2.79–2.92) | 2.31× (2.26–2.35) | 2.39× (2.34–2.44) | 0.97× (0.95–0.99) | 1.07× (1.05–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.69× (1.68–1.70) | 3.32× (3.30–3.34) | 2.89× (2.87–2.92) | 3.08× (3.07–3.09) | 3.38× (3.36–3.39) | 4.08× (4.05–4.10) | 4.37× (4.35–4.39) | 1.64× (1.62–1.65) | 1.92× (1.91–1.93) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.61× (1.59–1.62) | 3.20× (3.17–3.22) | 2.72× (2.70–2.74) | 3.85× (3.81–3.90) | 3.19× (3.17–3.20) | 3.72× (3.70–3.75) | 3.99× (3.97–4.02) | 1.50× (1.48–1.51) | 1.75× (1.75–1.76) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.82× (1.76–1.88) | 2.93× (2.89–2.97) | 2.32× (2.29–2.35) | 3.32× (3.28–3.36) | 3.01× (2.98–3.04) | 2.68× (2.65–2.71) | 2.87× (2.83–2.91) | 1.08× (1.07–1.09) | 1.26× (1.24–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.06× (3.03–3.08) | 4.21× (4.17–4.24) | 3.51× (3.48–3.54) | 7.40× (7.28–7.53) | 2.64× (2.62–2.67) | 2.68× (2.65–2.70) | 1.17× (1.16–1.18) | 1.71× (1.69–1.73) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.58–0.61) | 2.29× (2.24–2.33) | 3.98× (3.90–4.06) | 2.77× (2.71–2.83) | 5.70× (5.59–5.82) | 2.02× (1.98–2.05) | 2.04× (2.00–2.08) | 0.90× (0.88–0.91) | 1.30× (1.28–1.33) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.56–0.57) | 2.45× (2.42–2.47) | 3.91× (3.86–3.97) | 2.75× (2.72–2.77) | 5.74× (5.39–6.10) | 2.00× (1.98–2.01) | 2.02× (2.00–2.04) | 0.89× (0.87–0.90) | 1.29× (1.28–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.31× (2.29–2.34) | 4.56× (4.52–4.60) | 5.04× (5.01–5.07) | 5.50× (5.45–5.55) | 5.56× (5.52–5.61) | 5.42× (5.37–5.48) | 5.36× (5.34–5.38) | 1.90× (1.88–1.92) | 2.11× (2.09–2.13) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.77× (1.73–1.81) | 3.49× (3.41–3.57) | 3.86× (3.77–3.95) | 4.59× (4.48–4.71) | 4.15× (4.05–4.26) | 3.95× (3.86–4.05) | 3.91× (3.83–3.99) | 1.38× (1.35–1.42) | 1.54× (1.50–1.57) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.72–1.84) | 2.71× (2.64–2.77) | 3.01× (2.96–3.06) | 3.42× (3.36–3.48) | 3.25× (3.19–3.30) | 2.50× (2.46–2.54) | 2.47× (2.43–2.50) | 0.87× (0.86–0.89) | 0.97× (0.95–0.99) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.52) | 0.55× (0.53–0.57) | 1.59× (1.59–1.60) | 1.30× (1.30–1.31) | 18.02× (17.98–18.07) | 0.44× (0.44–0.45) | 0.47× (0.47–0.48) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.70× (0.70–0.71) | 0.93× (0.81–1.06) | 1.42× (1.40–1.44) | 1.22× (1.20–1.24) | 11.41× (11.32–11.49) | 0.28× (0.28–0.28) | 0.30× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.85–0.88) | 1.37× (1.17–1.62) | 1.51× (1.48–1.54) | 1.36× (1.34–1.38) | 8.90× (8.82–8.99) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.92× (0.92–0.92) | 4.81× (4.79–4.82) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.93) | 4.76× (4.75–4.77) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.93× (0.93–0.93) | 4.76× (4.75–4.77) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.56× (0.56–0.57) | 2.16× (2.14–2.17) | 0.87× (0.86–0.88) | 10.20× (10.13–10.28) | 0.85× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.95–0.98) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.67–0.71) | 0.63× (0.59–0.67) | 1.61× (1.57–1.65) | 0.84× (0.82–0.86) | 5.85× (5.74–5.96) | 0.49× (0.48–0.50) | 0.50× (0.49–0.51) | 0.55× (0.54–0.56) | 0.27× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.67–0.70) | 0.76× (0.71–0.80) | 1.22× (1.19–1.26) | 0.77× (0.75–0.80) | 3.60× (3.51–3.69) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.76–0.77) | 5.30× (5.28–5.31) | 0.35× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.59) | 0.44× (0.41–0.48) | 1.03× (1.02–1.05) | 0.85× (0.84–0.86) | 3.59× (3.55–3.63) | 0.23× (0.23–0.23) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.70× (0.69–0.70) | 0.50× (0.49–0.51) | 0.93× (0.92–0.94) | 0.88× (0.86–0.91) | 2.72× (2.69–2.75) | 0.17× (0.17–0.17) | 0.18× (0.18–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.87) | 5.33× (5.31–5.35) | 0.35× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.54–0.55) | 0.43× (0.41–0.45) | 0.96× (0.94–0.98) | 0.83× (0.80–0.86) | 3.30× (3.24–3.36) | 0.21× (0.21–0.22) | 0.22× (0.21–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 49 MB | 0.67× (0.65–0.68) | 0.52× (0.50–0.54) | 0.87× (0.85–0.88) | 0.88× (0.85–0.90) | 2.51× (2.47–2.56) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.27× (0.26–0.29) | 1.25× (1.25–1.26) | 0.91× (0.91–0.92) | 6.28× (6.26–6.30) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.91× (0.90–0.92) | 6.06× (6.02–6.09) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.81× (1.80–1.81) | 0.91× (0.90–0.91) | 6.03× (6.01–6.04) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.41× (0.41–0.42) | 1.50× (1.50–1.51) | 0.74× (0.73–0.75) | 6.98× (6.94–7.02) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.51× (0.50–0.53) | 0.47× (0.43–0.51) | 1.14× (1.10–1.18) | 0.82× (0.79–0.84) | 3.78× (3.67–3.90) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.37× (0.36–0.39) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.50–0.53) | 0.44× (0.41–0.48) | 0.92× (0.90–0.93) | 0.77× (0.75–0.79) | 2.36× (2.32–2.40) | 0.15× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 854 | 1.18 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,552 | 1.20 | 1.02× (1.00–1.03) | 90% | 1.01× (1.01–1.02) | 1.02× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 2,017 | 1.64 | 1.38× (1.35–1.40) | 59% | 1.19× (1.18–1.20) | 1.61× (1.57–1.65) |

**Best:** mibz2 at 4 threads (2,017 MB/s); lbzip2 at 4 threads (248 MB/s); pbz2 at 4 threads (373 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.01, mibz2 4t 1.22, lbzip2 1t 0.06, lbzip2 2t 0.24, lbzip2 4t 0.39, pbz2 1t 0.00, pbz2 2t 0.42, pbz2 4t 0.50. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.23 | 0.01 | 0.07 | 0.104 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3697 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 49.1s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.8% |
| MTF + RLE2 | 1.57 | 19.4% |
| T-vector build | 1.49 | 18.3% |
| walk (the one each build uses) | 3.99 | 49.2% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.2% |
| **total** | 8.11 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.392 | 1.062 | (in its total) | 2.71× (2.70–2.72) |  |
| walk | 1.038 | 2.033 | (in its total) | 1.96× (1.95–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.037 | 0.040 | (in its total) | 1.07× (1.06–1.09) |  |
| inverse BWT, total | 1.467 | 3.135 | 1.862 | 2.14× (2.13–2.15) | 1.27× (1.27–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 35m53s ± 4m14s |
| 4 threads | 15m14s ± 2m09s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m11s ± 1m10s |
| the scanner alone (its serial part) | 5m58s ± 19.7s |
| the workers alone, over 4 | 8m11s ± 1m10s |

At 4 threads the workers bound it. Per byte: the scanner 3.5 ns a byte of bz2, the workers 1.07 ns a byte of output at 4 threads (CPU, summed over them), 0.98 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3696.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261220.41.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4285/background/journals/index.md>).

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

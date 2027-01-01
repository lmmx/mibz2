# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4245/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4245/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4245/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4245/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4245/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4245/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`d7bb847`](<https://github.com/lmmx/mibz2/commit/d7bb847493d5968cefe5a9c166fd4d39fd197601>) (2027-01-01).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53081748955>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.247 s | 849 | 3.1 | 4.82× (4.53–5.13) | 10.99× (10.34–11.68) | 11.52× (10.80–12.29) | 12.99× (12.22–13.82) | 11.38× (10.69–12.12) | 11.97× (11.30–12.68) | 11.37× (10.64–12.14) | 3.58× (3.38–3.79) | 3.99× (3.76–4.24) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.135 s | 1,555 | 3.1 | 5.38× (5.13–5.65) | 10.78× (10.48–11.10) | 12.43× (12.10–12.77) | 12.82× (12.43–13.22) | 11.33× (11.02–11.66) | 22.11× (21.51–22.72) | 21.00× (20.48–21.52) | 6.61× (6.43–6.80) | 7.37× (7.17–7.57) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.105 s | 2,006 | 4.3 | 5.91× (5.71–6.13) | 8.45× (8.11–8.80) | 10.47× (9.96–11.00) | 10.16× (9.89–10.43) | 10.03× (9.77–10.30) | 28.80× (28.43–29.18) | 27.35× (26.81–27.90) | 8.61× (8.48–8.75) | 9.60× (9.46–9.73) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,342 | 2.2 | 0.68× (0.67–0.69) | 4.07× (3.99–4.15) | 5.43× (5.33–5.53) | 4.32× (4.13–4.53) | 7.23× (7.09–7.37) | 3.16× (3.10–3.22) | 3.16× (3.10–3.22) | 1.14× (1.11–1.17) | 2.49× (2.25–2.75) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,146 | 2.6 | 0.56× (0.54–0.59) | 3.02× (2.84–3.21) | 5.94× (5.79–6.09) | 3.71× (3.62–3.81) | 6.27× (6.12–6.42) | 2.75× (2.68–2.83) | 2.75× (2.68–2.82) | 1.00× (0.97–1.02) | 2.17× (1.96–2.40) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,124 | 2.6 | 0.54× (0.52–0.57) | 2.84× (2.75–2.94) | 5.67× (5.48–5.86) | 3.55× (3.43–3.68) | 6.16× (5.85–6.48) | 2.62× (2.54–2.71) | 2.62× (2.54–2.71) | 0.95× (0.91–0.99) | 2.07× (1.88–2.27) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 832 | 3.3 | 3.04× (3.01–3.07) | 3.47× (3.44–3.50) | 4.34× (4.30–4.37) | 4.63× (4.59–4.67) | 5.10× (5.04–5.16) | 3.13× (3.11–3.14) | 2.56× (2.54–2.58) | 2.38× (2.37–2.39) | 3.45× (3.42–3.48) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,140 | 4.4 | 2.28× (1.86–2.79) | 2.89× (2.49–3.36) | 4.13× (3.48–4.92) | 3.38× (2.90–3.94) | 4.96× (4.25–5.79) | 3.93× (3.37–4.57) | 3.21× (2.76–3.74) | 2.99× (2.57–3.48) | 4.34× (3.73–5.05) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,024 | 8.8 | 2.01× (1.92–2.11) | 2.04× (1.85–2.24) | 3.29× (3.12–3.48) | 2.31× (2.19–2.44) | 4.39× (4.18–4.61) | 3.87× (3.72–4.02) | 3.17× (3.04–3.29) | 2.94× (2.83–3.07) | 4.27× (4.10–4.45) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 32.5 | 1.56× (1.54–1.58) | 2.98× (2.96–3.01) | 2.72× (2.68–2.76) | 2.81× (2.79–2.83) | 3.13× (3.11–3.15) | 3.36× (3.33–3.40) | 3.35× (3.33–3.37) | 1.40× (1.39–1.42) | 1.60× (1.57–1.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 137 | 35.3 | 1.50× (1.45–1.54) | 2.91× (2.70–3.13) | 2.80× (2.73–2.88) | 3.69× (3.55–3.83) | 3.37× (3.28–3.47) | 5.67× (5.53–5.82) | 5.65× (5.50–5.80) | 2.36× (2.30–2.44) | 2.70× (2.61–2.79) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 46.8 | 1.56× (1.54–1.59) | 2.44× (2.39–2.49) | 2.50× (2.39–2.61) | 3.08× (3.03–3.13) | 3.45× (3.40–3.50) | 6.91× (6.80–7.03) | 6.88× (6.79–6.98) | 2.88× (2.83–2.93) | 3.29× (3.22–3.37) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 29.9 | 1.61× (1.50–1.72) | 3.23× (3.02–3.46) | 2.78× (2.59–2.98) | 2.93× (2.73–3.15) | 3.29× (3.04–3.57) | 3.87× (3.61–4.14) | 4.08× (3.81–4.36) | 1.64× (1.53–1.75) | 1.92× (1.81–2.04) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 32.6 | 1.56× (1.43–1.70) | 3.08× (2.89–3.28) | 2.85× (2.67–3.05) | 3.90× (3.71–4.09) | 3.42× (3.27–3.59) | 6.62× (6.31–6.94) | 6.97× (6.66–7.31) | 2.80× (2.67–2.93) | 3.29× (3.13–3.45) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 44.9 | 1.67× (1.62–1.73) | 2.60× (2.49–2.71) | 2.63× (2.50–2.76) | 3.52× (3.42–3.62) | 3.41× (3.29–3.52) | 8.11× (7.84–8.38) | 8.54× (8.28–8.82) | 3.43× (3.30–3.57) | 4.02× (3.88–4.17) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,053 | 2.9 | 0.76× (0.71–0.82) | 4.21× (3.90–4.55) | 5.28× (4.89–5.71) | 3.79× (3.51–4.10) | 8.21× (7.64–8.83) | 2.78× (2.57–3.01) | 2.81× (2.60–3.04) | 1.15× (1.06–1.25) | 2.12× (1.96–2.29) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 840 | 3.7 | 0.55× (0.54–0.56) | 2.62× (2.59–2.66) | 5.26× (5.18–5.35) | 3.21× (3.02–3.41) | 6.68× (6.56–6.80) | 2.30× (2.27–2.34) | 2.33× (2.29–2.36) | 0.95× (0.93–0.97) | 1.75× (1.72–1.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 803 | 3.8 | 0.52× (0.51–0.53) | 2.48× (2.42–2.54) | 4.96× (4.84–5.08) | 2.97× (2.91–3.04) | 6.39× (6.22–6.56) | 2.17× (2.12–2.22) | 2.19× (2.14–2.25) | 0.89× (0.87–0.92) | 1.65× (1.61–1.69) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.048 s | 331 | 8.1 | 2.31× (2.17–2.47) | 4.59× (4.33–4.86) | 5.15× (4.89–5.43) | 5.47× (5.17–5.78) | 5.55× (5.28–5.84) | 5.40× (5.12–5.69) | 5.26× (4.99–5.54) | 1.90× (1.78–2.03) | 2.26× (2.14–2.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 434 | 11.5 | 1.71× (1.59–1.83) | 3.40× (3.10–3.73) | 4.12× (3.80–4.47) | 4.57× (4.24–4.93) | 4.67× (4.31–5.05) | 7.10× (6.60–7.64) | 6.92× (6.42–7.46) | 2.50× (2.28–2.75) | 2.97× (2.76–3.20) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 488 | 18.3 | 1.75× (1.66–1.86) | 2.65× (2.43–2.90) | 3.56× (3.29–3.86) | 3.87× (3.66–4.08) | 4.17× (3.98–4.36) | 8.09× (7.82–8.36) | 7.88× (7.61–8.15) | 2.85× (2.78–2.92) | 3.38× (3.27–3.49) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.79× (4.50–5.10) | 10.91× (10.27–11.59) | 11.43× (10.72–12.19) | 12.91× (12.14–13.72) | 11.31× (10.62–12.04) | 11.89× (11.23–12.59) | 11.29× (10.58–12.05) | 3.56× (3.37–3.77) | 3.94× (3.71–4.18) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.12× (5.01–5.23) | 11.31× (11.23–11.38) | 11.93× (11.80–12.07) | 13.76× (13.61–13.92) | 11.55× (11.46–11.64) | 12.00× (11.90–12.10) | 11.40× (11.27–11.53) | 3.59× (3.56–3.62) | 3.98× (3.95–4.00) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.15× (5.92–6.38) | 9.94× (9.59–10.29) | 10.86× (10.33–11.41) | 12.01× (11.80–12.24) | 10.38× (10.24–10.52) | 8.77× (8.68–8.86) | 8.33× (8.19–8.47) | 2.63× (2.60–2.65) | 2.91× (2.88–2.94) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.73) | 3.44× (3.36–3.53) | 4.57× (4.49–4.65) | 3.99× (3.79–4.20) | 6.58× (6.46–6.70) | 2.94× (2.89–2.99) | 2.93× (2.88–2.99) | 1.13× (1.10–1.15) | 1.94× (1.90–1.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.81× (2.68–2.95) | 5.01× (4.89–5.12) | 3.35× (3.27–3.43) | 5.56× (5.43–5.69) | 2.48× (2.43–2.55) | 2.48× (2.42–2.54) | 0.95× (0.93–0.97) | 1.64× (1.60–1.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.54–0.59) | 2.99× (2.89–3.09) | 4.87× (4.71–5.03) | 3.28× (3.17–3.39) | 5.56× (5.30–5.84) | 2.43× (2.35–2.50) | 2.43× (2.35–2.50) | 0.93× (0.90–0.97) | 1.60× (1.56–1.64) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.87–2.93) | 3.18× (3.15–3.21) | 3.80× (3.78–3.83) | 4.38× (4.35–4.42) | 4.82× (4.76–4.87) | 2.98× (2.96–3.00) | 2.45× (2.44–2.47) | 2.29× (2.27–2.30) | 2.98× (2.96–2.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.30–2.43) | 2.69× (2.51–2.88) | 3.49× (3.36–3.64) | 3.48× (3.38–3.58) | 3.79× (3.68–3.91) | 2.23× (2.17–2.30) | 1.84× (1.79–1.89) | 1.71× (1.66–1.76) | 2.23× (2.17–2.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.14× (2.09–2.19) | 1.76× (1.69–1.84) | 2.35× (2.26–2.43) | 2.14× (2.06–2.23) | 2.23× (2.17–2.29) | 1.13× (1.10–1.16) | 0.93× (0.91–0.96) | 0.87× (0.84–0.89) | 1.13× (1.10–1.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.55× (1.54–1.57) | 2.89× (2.87–2.91) | 2.65× (2.61–2.68) | 2.78× (2.76–2.79) | 3.10× (3.08–3.12) | 3.32× (3.29–3.36) | 3.31× (3.29–3.33) | 1.40× (1.38–1.41) | 1.53× (1.52–1.54) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.49× (1.48–1.49) | 2.84× (2.79–2.89) | 2.49× (2.47–2.51) | 3.42× (3.34–3.50) | 2.95× (2.88–3.03) | 3.06× (3.03–3.09) | 3.05× (3.03–3.06) | 1.29× (1.27–1.30) | 1.41× (1.40–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.72× (1.70–1.74) | 2.65× (2.61–2.69) | 2.25× (2.20–2.30) | 3.06× (3.01–3.11) | 2.94× (2.89–2.99) | 2.31× (2.28–2.34) | 2.30× (2.27–2.32) | 0.97× (0.96–0.98) | 1.06× (1.05–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.49–1.71) | 3.14× (2.94–3.36) | 2.71× (2.54–2.90) | 2.90× (2.70–3.11) | 3.26× (3.01–3.53) | 3.82× (3.58–4.09) | 4.03× (3.77–4.31) | 1.63× (1.52–1.74) | 1.86× (1.75–1.97) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.59× (1.58–1.60) | 3.17× (3.11–3.22) | 2.69× (2.68–2.70) | 3.78× (3.74–3.82) | 3.17× (3.15–3.19) | 3.65× (3.62–3.68) | 3.84× (3.82–3.87) | 1.55× (1.52–1.58) | 1.77× (1.75–1.79) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.86× (1.82–1.90) | 2.89× (2.80–2.99) | 2.31× (2.23–2.40) | 3.28× (3.20–3.37) | 3.08× (3.02–3.15) | 2.64× (2.58–2.70) | 2.78× (2.72–2.85) | 1.12× (1.08–1.17) | 1.28× (1.25–1.32) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.83) | 3.02× (2.98–3.07) | 4.21× (4.13–4.29) | 3.48× (3.43–3.52) | 7.35× (7.25–7.45) | 2.60× (2.56–2.63) | 2.62× (2.58–2.66) | 1.16× (1.14–1.18) | 1.69× (1.66–1.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.59–0.61) | 2.28× (2.24–2.32) | 4.07× (3.99–4.15) | 2.84× (2.67–3.02) | 5.65× (5.54–5.77) | 2.02× (1.98–2.05) | 2.04× (2.00–2.07) | 0.90× (0.89–0.92) | 1.31× (1.28–1.34) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.54–0.57) | 2.42× (2.37–2.46) | 3.94× (3.82–4.05) | 2.71× (2.67–2.76) | 5.58× (5.45–5.71) | 1.97× (1.93–2.01) | 1.98× (1.94–2.03) | 0.88× (0.86–0.90) | 1.28× (1.25–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.13–2.43) | 4.41× (4.19–4.64) | 4.90× (4.65–5.16) | 5.31× (5.04–5.61) | 5.40× (5.14–5.67) | 5.25× (4.99–5.52) | 5.11× (4.86–5.38) | 1.87× (1.76–1.99) | 2.03× (1.93–2.14) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.74× (1.69–1.80) | 3.40× (3.30–3.50) | 3.77× (3.66–3.88) | 4.42× (4.29–4.56) | 4.09× (3.95–4.23) | 3.84× (3.74–3.95) | 3.74× (3.64–3.85) | 1.37× (1.30–1.44) | 1.49× (1.44–1.53) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.79× (1.68–1.90) | 2.78× (2.58–3.00) | 3.08× (2.90–3.28) | 3.45× (3.32–3.58) | 3.22× (3.11–3.33) | 2.44× (2.37–2.51) | 2.38× (2.31–2.45) | 0.87× (0.83–0.91) | 0.94× (0.92–0.97) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.54× (0.51–0.56) | 1.59× (1.58–1.59) | 1.30× (1.29–1.31) | 17.96× (17.90–18.01) | 0.45× (0.44–0.45) | 0.47× (0.47–0.48) | 0.70× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.72) | 0.88× (0.74–1.05) | 1.42× (1.40–1.45) | 1.22× (1.19–1.24) | 11.37× (11.26–11.49) | 0.28× (0.28–0.29) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.85–0.89) | 1.29× (1.10–1.51) | 1.52× (1.49–1.56) | 1.36× (1.32–1.39) | 8.91× (8.76–9.06) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.92× (0.92–0.92) | 4.80× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.90–1.92) | 0.93× (0.93–0.93) | 4.75× (4.73–4.76) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.00× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.91) | 0.93× (0.93–0.93) | 4.75× (4.74–4.76) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.00× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.56–0.57) | 2.16× (2.14–2.18) | 0.88× (0.88–0.89) | 10.22× (10.14–10.31) | 0.86× (0.85–0.87) | 0.89× (0.88–0.90) | 0.96× (0.94–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.73) | 0.67× (0.61–0.74) | 1.62× (1.58–1.67) | 0.85× (0.82–0.87) | 5.91× (5.76–6.06) | 0.49× (0.48–0.51) | 0.51× (0.49–0.52) | 0.55× (0.53–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.70× (0.67–0.73) | 0.74× (0.69–0.81) | 1.23× (1.20–1.27) | 0.77× (0.75–0.80) | 3.61× (3.50–3.73) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.18–1.19) | 0.77× (0.76–0.77) | 5.27× (5.25–5.28) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.59) | 0.47× (0.45–0.49) | 1.03× (1.02–1.05) | 0.85× (0.84–0.86) | 3.60× (3.55–3.65) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.68–0.70) | 0.49× (0.48–0.49) | 0.92× (0.91–0.93) | 0.87× (0.84–0.89) | 2.70× (2.67–2.72) | 0.17× (0.17–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.86× (0.85–0.87) | 5.31× (5.30–5.32) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.55× (0.53–0.57) | 0.43× (0.41–0.46) | 0.96× (0.94–0.97) | 0.83× (0.79–0.86) | 3.31× (3.25–3.36) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.32–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.63–0.67) | 0.51× (0.48–0.53) | 0.85× (0.83–0.86) | 0.88× (0.84–0.91) | 2.46× (2.41–2.51) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.27× (0.25–0.28) | 1.26× (1.25–1.26) | 0.92× (0.92–0.92) | 6.29× (6.28–6.30) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.07–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.80× (1.80–1.81) | 0.91× (0.90–0.91) | 6.01× (5.99–6.03) | 0.40× (0.40–0.41) | 0.42× (0.41–0.43) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.80–1.81) | 0.90× (0.89–0.91) | 6.01× (5.99–6.03) | 0.41× (0.40–0.41) | 0.42× (0.41–0.43) | 1.03× (1.02–1.03) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.41× (0.41–0.42) | 1.50× (1.50–1.51) | 0.74× (0.74–0.75) | 6.97× (6.95–6.98) | 0.44× (0.44–0.44) | 0.46× (0.46–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.52× (0.51–0.53) | 0.48× (0.43–0.53) | 1.14× (1.11–1.18) | 0.79× (0.77–0.82) | 3.78× (3.70–3.86) | 0.24× (0.23–0.24) | 0.25× (0.25–0.26) | 0.37× (0.36–0.38) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.52) | 0.48× (0.45–0.52) | 0.92× (0.89–0.94) | 0.77× (0.74–0.80) | 2.34× (2.27–2.41) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 849 | 1.19 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,555 | 1.20 | 0.99× (0.93–1.05) | 92% | 1.03× (1.02–1.04) | 1.06× (1.03–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 2,006 | 1.65 | 1.36× (1.28–1.44) | 60% | 1.24× (1.19–1.28) | 1.74× (1.68–1.81) |

**Best:** mibz2 at 4 threads (2,006 MB/s); lbzip2 at 4 threads (241 MB/s); pbz2 at 4 threads (336 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.00, mibz2 4t 1.21, lbzip2 1t 0.07, lbzip2 2t 0.25, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.40, pbz2 4t 0.49. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 16%, mibz2 4t 20%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.23 | 0.01 | 0.07 | 0.105 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 49.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.50 | 8.6% |
| MTF + RLE2 | 1.10 | 19.1% |
| T-vector build | 1.04 | 18.1% |
| walk (the one each build uses) | 2.87 | 49.7% |
| of which: segment assembly | 0.10 | 1.8% |
| RLE1 | 0.07 | 1.3% |
| CRC | 0.18 | 3.1% |
| **total** | 5.77 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.396 | 1.062 | (in its total) | 2.68× (2.68–2.69) |  |
| walk | 1.067 | 2.049 | (in its total) | 1.92× (1.91–1.94) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.040 | 0.043 | (in its total) | 1.09× (1.05–1.13) |  |
| inverse BWT, total | 1.502 | 3.155 | 1.884 | 2.10× (2.08–2.12) | 1.26× (1.25–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 36m57s ± 5m01s |
| 4 threads | 15m19s ± 2m09s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m13s ± 1m10s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m13s ± 1m10s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.08 ns a byte of output at 4 threads (CPU, summed over them), 1.02 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4245/background/journals/index.md>).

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

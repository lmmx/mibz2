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

The latest record: [`e625ac3`](<https://github.com/lmmx/mibz2/commit/e625ac3f5cc262a33ba201a929f379c941128399>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52984681719>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.260 s | 805 | 4.5 | 5.41× (5.36–5.47) | 11.94× (11.84–12.04) | 12.77× (12.63–12.90) | 14.30× (14.18–14.42) | 12.89× (12.74–13.04) | 13.75× (13.53–13.97) | 13.14× (13.02–13.27) | 4.19× (4.14–4.23) | 3.82× (3.79–3.86) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.143 s | 1,463 | 4.6 | 5.71× (5.39–6.04) | 11.69× (11.18–12.23) | 13.90× (13.33–14.50) | 14.06× (13.45–14.70) | 12.57× (11.98–13.19) | 24.53× (23.33–25.79) | 23.46× (22.47–24.49) | 7.47× (7.14–7.82) | 6.83× (6.53–7.13) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.111 s | 1,894 | 6.3 | 6.31× (6.19–6.44) | 11.01× (10.85–11.17) | 12.61× (12.34–12.89) | 12.50× (12.28–12.72) | 12.33× (12.15–12.52) | 32.63× (31.80–33.49) | 31.21× (30.70–31.72) | 9.94× (9.79–10.10) | 9.08× (8.94–9.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,176 | 3.4 | 0.62× (0.61–0.63) | 3.59× (3.54–3.64) | 4.79× (4.72–4.86) | 4.01× (3.96–4.07) | 6.78× (6.69–6.88) | 2.96× (2.92–3.00) | 2.95× (2.90–2.99) | 1.25× (1.24–1.27) | 1.21× (1.19–1.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,023 | 3.9 | 0.51× (0.51–0.52) | 2.62× (2.59–2.66) | 5.70× (5.56–5.85) | 3.54× (3.49–3.59) | 5.89× (5.81–5.97) | 2.59× (2.55–2.62) | 2.57× (2.54–2.61) | 1.10× (1.07–1.12) | 1.06× (1.04–1.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.020 s | 1,015 | 3.9 | 0.51× (0.50–0.52) | 2.83× (2.64–3.04) | 5.70× (5.43–5.98) | 3.50× (3.45–3.54) | 5.87× (5.80–5.94) | 2.54× (2.50–2.58) | 2.53× (2.49–2.58) | 1.08× (1.05–1.11) | 1.04× (1.02–1.06) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 646 | 5.9 | 3.08× (3.06–3.10) | 3.67× (3.65–3.69) | 4.34× (4.32–4.37) | 4.79× (4.72–4.87) | 5.26× (5.22–5.30) | 3.92× (3.89–3.96) | 3.21× (3.17–3.24) | 2.32× (2.29–2.34) | 2.34× (2.32–2.35) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 938 | 7.4 | 2.42× (2.30–2.55) | 3.06× (2.76–3.39) | 4.29× (4.08–4.52) | 3.85× (3.66–4.06) | 5.38× (5.09–5.68) | 5.60× (5.30–5.91) | 4.58× (4.31–4.86) | 3.31× (3.14–3.49) | 3.34× (3.15–3.53) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 982 | 13.4 | 2.27× (2.19–2.35) | 2.18× (2.07–2.31) | 3.24× (3.09–3.40) | 2.65× (2.54–2.77) | 4.85× (4.54–5.18) | 5.99× (5.75–6.24) | 4.90× (4.73–5.08) | 3.54× (3.41–3.68) | 3.57× (3.44–3.71) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.108 s | 74 | 49.7 | 1.55× (1.48–1.62) | 3.19× (3.05–3.33) | 2.85× (2.75–2.95) | 2.95× (2.83–3.07) | 3.28× (3.14–3.42) | 3.66× (3.49–3.83) | 3.76× (3.60–3.93) | 1.48× (1.42–1.55) | 1.46× (1.40–1.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.064 s | 125 | 53.6 | 1.58× (1.55–1.62) | 3.22× (3.18–3.27) | 3.06× (3.01–3.12) | 3.93× (3.87–4.00) | 3.64× (3.58–3.70) | 6.36× (6.27–6.46) | 6.54× (6.42–6.67) | 2.57× (2.54–2.61) | 2.55× (2.51–2.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.052 s | 154 | 72.8 | 1.72× (1.67–1.76) | 3.10× (2.98–3.21) | 2.98× (2.91–3.06) | 3.66× (3.57–3.75) | 3.70× (3.60–3.80) | 7.80× (7.58–8.04) | 8.03× (7.79–8.27) | 3.16× (3.07–3.24) | 3.12× (3.05–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.124 s | 77 | 47.4 | 1.60× (1.58–1.61) | 3.62× (3.59–3.65) | 2.99× (2.97–3.01) | 3.15× (3.13–3.17) | 3.53× (3.51–3.55) | 4.39× (4.37–4.41) | 4.59× (4.57–4.61) | 1.72× (1.72–1.73) | 1.75× (1.72–1.78) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.070 s | 138 | 51.0 | 1.55× (1.50–1.60) | 3.62× (3.36–3.91) | 3.19× (3.06–3.33) | 4.40× (4.22–4.58) | 3.78× (3.63–3.93) | 7.72× (7.41–8.05) | 8.08× (7.76–8.42) | 3.03× (2.92–3.16) | 3.08× (2.94–3.23) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.059 s | 162 | 71.2 | 1.71× (1.68–1.74) | 3.26× (3.14–3.39) | 3.02× (2.91–3.14) | 4.05× (3.87–4.24) | 3.68× (3.60–3.76) | 9.18× (9.00–9.35) | 9.60× (9.42–9.79) | 3.60× (3.54–3.67) | 3.66× (3.57–3.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 943 | 4.4 | 0.72× (0.71–0.73) | 3.85× (3.79–3.91) | 4.85× (4.77–4.94) | 3.70× (3.62–3.78) | 7.89× (7.73–8.05) | 2.72× (2.67–2.76) | 2.74× (2.69–2.79) | 1.22× (1.19–1.25) | 1.00× (0.98–1.01) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 769 | 5.5 | 0.51× (0.50–0.52) | 2.43× (2.29–2.59) | 4.72× (4.66–4.79) | 3.02× (2.98–3.07) | 6.38× (6.27–6.49) | 2.21× (2.16–2.25) | 2.23× (2.19–2.26) | 0.99× (0.97–1.01) | 0.81× (0.80–0.82) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.014 s | 733 | 5.6 | 0.50× (0.49–0.50) | 2.62× (2.35–2.91) | 4.53× (4.47–4.59) | 2.96× (2.85–3.08) | 6.19× (6.11–6.28) | 2.11× (2.08–2.14) | 2.13× (2.11–2.16) | 0.95× (0.93–0.97) | 0.78× (0.77–0.79) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.056 s | 284 | 13.1 | 2.29× (2.28–2.30) | 4.74× (4.64–4.84) | 5.32× (5.26–5.37) | 5.53× (5.47–5.59) | 5.61× (5.55–5.67) | 5.74× (5.68–5.79) | 5.63× (5.59–5.67) | 1.91× (1.88–1.93) | 1.83× (1.78–1.87) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.040 s | 393 | 17.5 | 1.82× (1.57–2.10) | 3.65× (3.39–3.93) | 4.61× (4.40–4.83) | 4.96× (4.56–5.39) | 4.78× (4.55–5.02) | 7.73× (7.32–8.17) | 7.59× (7.19–8.00) | 2.57× (2.41–2.73) | 2.46× (2.34–2.59) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 468 | 27.0 | 1.89× (1.83–1.96) | 3.12× (2.97–3.28) | 4.06× (3.91–4.22) | 4.38× (4.24–4.51) | 4.65× (4.51–4.79) | 9.33× (9.08–9.60) | 9.15× (8.89–9.43) | 3.10× (3.01–3.20) | 2.97× (2.86–3.08) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.39× (5.33–5.45) | 11.85× (11.75–11.95) | 12.68× (12.54–12.81) | 14.22× (14.10–14.34) | 12.82× (12.67–12.97) | 13.67× (13.45–13.89) | 13.07× (12.95–13.20) | 4.17× (4.13–4.21) | 3.79× (3.76–3.83) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.49× (5.44–5.54) | 12.33× (12.18–12.48) | 13.52× (13.35–13.69) | 15.03× (14.80–15.27) | 12.96× (12.76–13.17) | 13.34× (13.07–13.61) | 12.75× (12.59–12.92) | 4.07× (4.01–4.12) | 3.70× (3.65–3.74) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.75× (6.65–6.85) | 13.02× (12.79–13.26) | 13.37× (13.17–13.57) | 14.77× (14.56–14.99) | 13.19× (12.99–13.39) | 9.83× (9.67–10.00) | 9.40× (9.26–9.55) | 3.00× (2.96–3.04) | 2.73× (2.69–2.77) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.65× (0.64–0.66) | 3.02× (2.98–3.05) | 4.15× (4.08–4.23) | 3.77× (3.72–3.82) | 6.31× (6.23–6.40) | 2.80× (2.76–2.84) | 2.79× (2.75–2.83) | 1.23× (1.21–1.25) | 0.98× (0.93–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.54–0.56) | 2.61× (2.58–2.65) | 4.81× (4.76–4.87) | 3.29× (3.25–3.33) | 5.41× (5.33–5.48) | 2.41× (2.38–2.44) | 2.40× (2.37–2.43) | 1.06× (1.03–1.09) | 0.84× (0.79–0.89) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.54) | 3.03× (2.98–3.08) | 4.89× (4.63–5.17) | 3.29× (3.24–3.33) | 5.42× (5.35–5.49) | 2.39× (2.35–2.43) | 2.38× (2.34–2.42) | 1.05× (1.02–1.08) | 0.83× (0.79–0.88) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.98× (2.95–3.00) | 3.37× (3.35–3.39) | 3.90× (3.88–3.93) | 4.61× (4.53–4.68) | 5.05× (5.02–5.09) | 3.78× (3.74–3.81) | 3.10× (3.06–3.13) | 2.25× (2.23–2.28) | 2.13× (2.11–2.16) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.57× (2.53–2.61) | 2.94× (2.80–3.09) | 3.46× (3.40–3.52) | 3.77× (3.70–3.84) | 4.20× (4.13–4.27) | 3.02× (2.97–3.07) | 2.47× (2.42–2.53) | 1.80× (1.78–1.83) | 1.70× (1.67–1.74) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.25× (2.15–2.36) | 1.92× (1.88–1.96) | 2.39× (2.33–2.44) | 2.33× (2.26–2.40) | 2.52× (2.41–2.64) | 1.66× (1.61–1.70) | 1.36× (1.32–1.40) | 0.99× (0.96–1.01) | 0.93× (0.91–0.96) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.54× (1.47–1.61) | 3.12× (2.99–3.25) | 2.77× (2.68–2.87) | 2.92× (2.80–3.04) | 3.24× (3.11–3.38) | 3.62× (3.46–3.78) | 3.72× (3.56–3.89) | 1.47× (1.41–1.54) | 1.43× (1.37–1.49) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.54× (1.53–1.55) | 3.18× (3.15–3.21) | 2.81× (2.79–2.84) | 3.73× (3.68–3.77) | 3.23× (3.20–3.26) | 3.43× (3.40–3.47) | 3.53× (3.48–3.58) | 1.40× (1.39–1.41) | 1.36× (1.35–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.82× (1.74–1.91) | 3.28× (3.18–3.39) | 2.71× (2.62–2.80) | 3.60× (3.51–3.69) | 3.20× (3.12–3.29) | 2.53× (2.46–2.60) | 2.60× (2.54–2.66) | 1.03× (1.00–1.06) | 1.00× (0.98–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.57–1.61) | 3.53× (3.50–3.56) | 2.93× (2.92–2.94) | 3.12× (3.10–3.14) | 3.50× (3.48–3.52) | 4.35× (4.33–4.37) | 4.55× (4.53–4.57) | 1.72× (1.71–1.72) | 1.70× (1.69–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.49–1.58) | 3.47× (3.35–3.60) | 2.90× (2.81–3.00) | 4.02× (3.89–4.15) | 3.37× (3.26–3.49) | 4.00× (3.86–4.15) | 4.18× (4.04–4.34) | 1.58× (1.52–1.63) | 1.56× (1.50–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.90× (1.85–1.94) | 3.58× (3.50–3.65) | 2.69× (2.61–2.77) | 3.79× (3.65–3.93) | 3.29× (3.21–3.37) | 2.90× (2.83–2.97) | 3.03× (2.97–3.10) | 1.14× (1.12–1.17) | 1.13× (1.10–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.75× (0.74–0.76) | 2.73× (2.67–2.80) | 3.85× (3.76–3.93) | 3.37× (3.30–3.43) | 7.05× (6.90–7.20) | 2.50× (2.46–2.54) | 2.53× (2.48–2.58) | 1.20× (1.17–1.23) | 0.93× (0.91–0.95) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.18× (2.09–2.28) | 3.97× (3.90–4.04) | 2.76× (2.72–2.80) | 5.61× (5.50–5.71) | 1.99× (1.96–2.02) | 2.02× (1.98–2.05) | 0.95× (0.93–0.98) | 0.74× (0.73–0.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.47× (2.42–2.51) | 3.88× (3.82–3.94) | 2.77× (2.67–2.87) | 5.57× (5.49–5.64) | 1.95× (1.93–1.98) | 1.98× (1.96–2.00) | 0.94× (0.92–0.96) | 0.73× (0.72–0.74) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.25× (2.24–2.27) | 4.55× (4.46–4.65) | 5.10× (5.06–5.15) | 5.41× (5.35–5.46) | 5.49× (5.43–5.55) | 5.61× (5.55–5.66) | 5.50× (5.46–5.54) | 1.88× (1.86–1.90) | 1.76× (1.74–1.78) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.82× (1.80–1.84) | 3.62× (3.57–3.66) | 4.27× (4.24–4.30) | 4.71× (4.64–4.78) | 4.30× (4.27–4.34) | 4.22× (4.18–4.25) | 4.14× (4.11–4.17) | 1.41× (1.39–1.44) | 1.33× (1.32–1.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.99× (1.93–2.05) | 3.18× (3.12–3.24) | 3.52× (3.45–3.60) | 3.82× (3.72–3.91) | 3.59× (3.51–3.67) | 2.71× (2.65–2.77) | 2.66× (2.60–2.72) | 0.91× (0.89–0.92) | 0.85× (0.83–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.42× (0.42–0.42) | 1.58× (1.58–1.59) | 1.30× (1.29–1.30) | 17.92× (17.89–17.96) | 0.45× (0.44–0.45) | 0.46× (0.45–0.47) | 0.70× (0.70–0.70) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.72) | 0.99× (0.89–1.10) | 1.42× (1.40–1.44) | 1.22× (1.20–1.24) | 11.39× (11.27–11.51) | 0.28× (0.28–0.29) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.84–0.87) | 1.31× (1.10–1.57) | 1.51× (1.49–1.53) | 1.36× (1.34–1.38) | 8.87× (8.77–8.97) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.92× (0.92–0.92) | 4.81× (4.80–4.81) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.93) | 4.75× (4.74–4.76) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.92–0.93) | 4.75× (4.74–4.76) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.55–0.56) | 2.15× (2.15–2.16) | 0.88× (0.87–0.88) | 10.17× (10.14–10.20) | 0.85× (0.85–0.86) | 0.88× (0.87–0.89) | 0.95× (0.94–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.73) | 0.67× (0.61–0.72) | 1.67× (1.65–1.68) | 0.86× (0.85–0.87) | 6.08× (6.03–6.14) | 0.51× (0.50–0.51) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.70–0.73) | 0.69× (0.63–0.74) | 1.24× (1.22–1.26) | 0.79× (0.79–0.80) | 3.73× (3.70–3.76) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.76–0.77) | 5.28× (5.26–5.29) | 0.35× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.59) | 0.45× (0.41–0.49) | 1.03× (1.02–1.05) | 0.80× (0.77–0.84) | 3.58× (3.53–3.62) | 0.23× (0.23–0.23) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.67–0.70) | 0.49× (0.48–0.50) | 0.93× (0.91–0.94) | 0.89× (0.88–0.90) | 2.71× (2.67–2.74) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.86× (0.86–0.87) | 5.31× (5.30–5.32) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.54× (0.53–0.54) | 0.41× (0.37–0.44) | 0.94× (0.93–0.96) | 0.77× (0.75–0.80) | 3.25× (3.19–3.30) | 0.21× (0.20–0.21) | 0.22× (0.22–0.22) | 0.33× (0.32–0.33) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.64× (0.63–0.66) | 0.52× (0.48–0.56) | 0.86× (0.84–0.87) | 0.87× (0.84–0.89) | 2.47× (2.42–2.51) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.27) | 1.25× (1.25–1.26) | 0.92× (0.91–0.92) | 6.29× (6.28–6.30) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.81× (1.80–1.82) | 0.91× (0.90–0.91) | 6.03× (6.01–6.06) | 0.41× (0.40–0.41) | 0.42× (0.41–0.43) | 1.03× (1.03–1.04) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.29–0.29) | 0.23× (0.22–0.23) | 1.81× (1.80–1.82) | 0.90× (0.90–0.91) | 6.02× (5.99–6.06) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.41× (0.41–0.42) | 1.50× (1.50–1.51) | 0.75× (0.74–0.75) | 6.97× (6.94–7.00) | 0.44× (0.43–0.44) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.51× (0.50–0.52) | 0.40× (0.37–0.44) | 1.11× (1.09–1.14) | 0.78× (0.75–0.81) | 3.71× (3.65–3.78) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.52× (0.50–0.54) | 0.50× (0.46–0.53) | 0.93× (0.90–0.96) | 0.78× (0.76–0.81) | 2.41× (2.33–2.49) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 805 | 1.25 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,463 | 1.28 | 1.02× (1.01–1.04) | 89% | 1.07× (1.06–1.07) | 1.04× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,894 | 1.74 | 1.39× (1.36–1.42) | 59% | 1.53× (1.51–1.54) | 1.74× (1.72–1.76) |

**Best:** mibz2 at 4 threads (1,894 MB/s); lbzip2 at 4 threads (173 MB/s); pbz2 at 4 threads (303 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.03, mibz2 4t 1.21, lbzip2 1t 0.04, lbzip2 2t 0.26, lbzip2 4t 0.32, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.24 | 0.02 | 0.07 | 0.111 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3629 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.5% |
| MTF + RLE2 | 1.74 | 17.3% |
| T-vector build | 1.62 | 16.2% |
| walk (the one each build uses) | 5.60 | 55.9% |
| of which: segment assembly | 0.29 | 2.9% |
| RLE1 | 0.18 | 1.8% |
| CRC | 0.14 | 1.4% |
| **total** | 10.01 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.436 | 1.139 | (in its total) | 2.61× (2.61–2.62) |  |
| walk | 1.459 | 2.845 | (in its total) | 1.96× (1.94–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.073 | (in its total) | 0.92× (0.92–0.92) |  |
| inverse BWT, total | 1.975 | 4.054 | 2.205 | 2.06× (2.05–2.08) | 1.12× (1.11–1.13) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 38m01s ± 4m24s |
| 4 threads | 16m01s ± 2m16s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m39s ± 1m15s |
| the scanner alone (its serial part) | 6m42s ± 32.2s |
| the workers alone, over 4 | 8m39s ± 1m15s |

At 4 threads the workers bound it. Per byte: the scanner 3.9 ns a byte of bz2, the workers 1.14 ns a byte of output at 4 threads (CPU, summed over them), 1.03 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3629.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

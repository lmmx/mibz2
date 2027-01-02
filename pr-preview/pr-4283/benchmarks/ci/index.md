# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`0f32707`](<https://github.com/lmmx/mibz2/commit/0f327077b0f2930c1800aa18555262743ad95969>) (2027-01-01).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53209604473>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.236 s | 887 | 4.3 | 5.67× (5.65–5.68) | 13.02× (12.97–13.07) | 13.90× (13.85–13.96) | 15.37× (15.31–15.43) | 13.92× (13.86–13.99) | 14.54× (14.50–14.59) | 14.26× (14.22–14.30) | 4.48× (4.47–4.50) | 3.98× (3.95–4.00) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.126 s | 1,664 | 4.3 | 5.80× (5.66–5.95) | 12.71× (12.50–12.92) | 15.52× (15.15–15.89) | 15.20× (14.88–15.53) | 13.78× (13.50–14.06) | 27.13× (26.54–27.74) | 26.60× (26.05–27.16) | 8.36× (8.19–8.53) | 7.42× (7.25–7.59) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.098 s | 2,135 | 5.9 | 6.30× (6.22–6.37) | 11.67× (11.52–11.83) | 13.76× (13.54–13.97) | 13.59× (13.39–13.80) | 13.22× (13.04–13.40) | 34.81× (34.27–35.35) | 34.12× (33.63–34.63) | 10.73× (10.58–10.87) | 9.52× (9.37–9.67) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,384 | 3.1 | 0.71× (0.69–0.73) | 3.54× (3.48–3.60) | 5.04× (4.96–5.13) | 4.18× (4.13–4.23) | 7.14× (7.03–7.26) | 3.18× (3.13–3.24) | 3.22× (3.17–3.27) | 1.27× (1.25–1.29) | 1.43× (1.40–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,190 | 3.6 | 0.54× (0.53–0.55) | 3.02× (2.97–3.07) | 5.98× (5.77–6.20) | 3.59× (3.53–3.66) | 6.08× (5.97–6.18) | 2.72× (2.66–2.77) | 2.75× (2.69–2.80) | 1.08× (1.04–1.12) | 1.22× (1.19–1.24) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,194 | 3.6 | 0.54× (0.54–0.55) | 3.04× (3.00–3.08) | 5.94× (5.76–6.13) | 3.64× (3.60–3.68) | 6.10× (6.02–6.18) | 2.73× (2.70–2.76) | 2.76× (2.72–2.80) | 1.09× (1.05–1.12) | 1.22× (1.21–1.24) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 698 | 5.8 | 2.78× (2.74–2.82) | 3.63× (3.57–3.68) | 4.36× (4.26–4.46) | 4.69× (4.63–4.76) | 5.19× (5.11–5.26) | 3.47× (3.42–3.52) | 3.21× (3.16–3.26) | 2.16× (2.13–2.20) | 2.28× (2.17–2.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,068 | 7.0 | 2.49× (2.32–2.68) | 3.41× (3.13–3.71) | 4.55× (4.26–4.85) | 4.04× (3.78–4.32) | 5.52× (5.18–5.89) | 5.26× (4.95–5.59) | 4.86× (4.58–5.17) | 3.28× (3.10–3.48) | 3.46× (3.16–3.78) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,051 | 12.7 | 1.96× (1.84–2.09) | 2.23× (2.09–2.38) | 3.28× (3.07–3.51) | 2.64× (2.42–2.89) | 4.44× (4.17–4.72) | 5.11× (4.79–5.44) | 4.72× (4.43–5.04) | 3.19× (2.96–3.43) | 3.35× (3.13–3.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.097 s | 82 | 47.0 | 1.59× (1.59–1.60) | 3.51× (3.48–3.55) | 3.19× (3.15–3.23) | 3.27× (3.26–3.29) | 3.56× (3.55–3.57) | 3.97× (3.95–3.98) | 4.13× (4.12–4.14) | 1.45× (1.45–1.46) | 1.46× (1.45–1.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 142 | 49.9 | 1.58× (1.52–1.64) | 3.46× (3.35–3.57) | 3.40× (3.29–3.51) | 4.19× (4.07–4.32) | 3.83× (3.73–3.94) | 6.86× (6.66–7.06) | 7.14× (6.93–7.35) | 2.51× (2.44–2.58) | 2.52× (2.45–2.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 176 | 66.7 | 1.71× (1.66–1.75) | 3.33× (3.21–3.45) | 3.16× (3.07–3.25) | 3.96× (3.85–4.07) | 3.91× (3.79–4.03) | 8.42× (8.21–8.63) | 8.76× (8.52–9.00) | 3.08× (3.00–3.17) | 3.09× (3.01–3.18) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.113 s | 85 | 45.3 | 1.57× (1.57–1.58) | 3.74× (3.71–3.77) | 3.22× (3.19–3.25) | 3.28× (3.27–3.30) | 3.64× (3.63–3.66) | 4.51× (4.49–4.53) | 4.88× (4.86–4.91) | 1.62× (1.61–1.62) | 1.70× (1.69–1.71) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 153 | 47.4 | 1.54× (1.51–1.58) | 3.69× (3.59–3.79) | 3.36× (3.28–3.43) | 4.48× (4.39–4.57) | 3.86× (3.78–3.94) | 8.05× (7.89–8.22) | 8.73× (8.54–8.92) | 2.89× (2.83–2.95) | 3.04× (2.98–3.11) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 185 | 67.9 | 1.72× (1.68–1.76) | 3.62× (3.51–3.75) | 3.25× (3.16–3.35) | 4.31× (4.23–4.40) | 3.82× (3.70–3.94) | 9.79× (9.56–10.02) | 10.61× (10.37–10.85) | 3.51× (3.44–3.59) | 3.70× (3.61–3.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,093 | 4.1 | 0.80× (0.75–0.85) | 3.35× (3.16–3.54) | 4.62× (4.36–4.89) | 3.75× (3.56–3.94) | 8.05× (7.66–8.48) | 2.87× (2.73–3.02) | 2.92× (2.79–3.06) | 1.20× (1.15–1.26) | 1.14× (1.08–1.21) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 870 | 5.2 | 0.53× (0.51–0.54) | 2.67× (2.63–2.71) | 5.43× (5.35–5.51) | 3.04× (3.00–3.08) | 6.53× (6.43–6.64) | 2.29× (2.27–2.31) | 2.33× (2.30–2.36) | 0.96× (0.94–0.98) | 0.91× (0.90–0.93) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 862 | 5.1 | 0.52× (0.51–0.53) | 2.66× (2.62–2.71) | 5.31× (5.08–5.55) | 3.03× (2.97–3.09) | 6.46× (6.34–6.59) | 2.28× (2.24–2.32) | 2.32× (2.27–2.37) | 0.95× (0.92–0.99) | 0.91× (0.90–0.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 309 | 12.6 | 2.31× (2.24–2.38) | 4.89× (4.75–5.03) | 5.53× (5.35–5.71) | 5.63× (5.46–5.79) | 5.67× (5.51–5.84) | 5.86× (5.69–6.04) | 5.84× (5.67–6.02) | 1.87× (1.82–1.92) | 1.76× (1.71–1.81) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 449 | 16.0 | 1.77× (1.61–1.94) | 3.85× (3.48–4.25) | 4.97× (4.67–5.30) | 4.94× (4.51–5.41) | 4.88× (4.42–5.40) | 8.23× (7.46–9.07) | 8.19× (7.43–9.04) | 2.62× (2.38–2.90) | 2.47× (2.24–2.73) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.030 s | 526 | 25.1 | 1.90× (1.86–1.94) | 3.43× (3.38–3.47) | 4.54× (4.39–4.69) | 4.69× (4.62–4.77) | 4.85× (4.78–4.91) | 10.09× (9.95–10.23) | 10.05× (9.93–10.18) | 3.22× (3.17–3.26) | 3.03× (2.99–3.07) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.63× (5.62–5.65) | 12.92× (12.87–12.97) | 13.79× (13.73–13.85) | 15.27× (15.21–15.33) | 13.83× (13.76–13.90) | 14.45× (14.40–14.49) | 14.16× (14.12–14.20) | 4.46× (4.44–4.47) | 3.94× (3.91–3.96) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.74× (5.71–5.76) | 13.35× (13.28–13.41) | 14.70× (14.63–14.78) | 16.01× (15.94–16.08) | 13.86× (13.79–13.93) | 14.36× (14.28–14.44) | 14.08× (14.01–14.14) | 4.43× (4.41–4.45) | 3.91× (3.89–3.94) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.79× (6.72–6.87) | 13.92× (13.69–14.16) | 14.81× (14.59–15.02) | 16.18× (15.99–16.38) | 14.39× (14.24–14.55) | 10.58× (10.46–10.69) | 10.37× (10.26–10.48) | 3.26× (3.23–3.30) | 2.88× (2.85–2.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.72–0.75) | 3.20× (3.14–3.25) | 4.27× (4.22–4.32) | 3.84× (3.81–3.88) | 6.50× (6.40–6.61) | 2.96× (2.91–3.01) | 2.99× (2.95–3.04) | 1.24× (1.21–1.26) | 0.91× (0.89–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.56–0.60) | 2.73× (2.68–2.78) | 5.19× (5.09–5.28) | 3.27× (3.20–3.34) | 5.46× (5.36–5.56) | 2.48× (2.43–2.54) | 2.51× (2.45–2.57) | 1.04× (1.00–1.08) | 0.77× (0.75–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.57) | 3.13× (3.07–3.19) | 5.22× (5.16–5.29) | 3.35× (3.32–3.39) | 5.53× (5.48–5.59) | 2.53× (2.51–2.55) | 2.56× (2.53–2.59) | 1.06× (1.03–1.09) | 0.78× (0.76–0.80) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.68× (2.64–2.73) | 3.34× (3.29–3.40) | 3.92× (3.85–4.00) | 4.49× (4.41–4.56) | 4.96× (4.88–5.04) | 3.34× (3.28–3.39) | 3.09× (3.03–3.14) | 2.10× (2.06–2.14) | 2.07× (2.03–2.10) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.45× (2.39–2.51) | 2.94× (2.86–3.02) | 3.56× (3.47–3.64) | 3.78× (3.70–3.87) | 4.17× (4.08–4.27) | 2.73× (2.67–2.78) | 2.52× (2.47–2.58) | 1.72× (1.69–1.75) | 1.69× (1.65–1.73) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.14× (2.05–2.24) | 2.00× (1.92–2.07) | 2.46× (2.37–2.56) | 2.39× (2.30–2.48) | 2.56× (2.45–2.66) | 1.52× (1.46–1.58) | 1.41× (1.36–1.46) | 0.96× (0.93–0.99) | 0.94× (0.91–0.98) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.58× (1.58–1.59) | 3.40× (3.39–3.42) | 3.10× (3.09–3.11) | 3.23× (3.22–3.25) | 3.52× (3.51–3.53) | 3.91× (3.90–3.93) | 4.07× (4.06–4.08) | 1.44× (1.44–1.45) | 1.43× (1.42–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.55× (1.54–1.57) | 3.39× (3.36–3.42) | 3.09× (3.06–3.12) | 3.92× (3.89–3.94) | 3.40× (3.38–3.42) | 3.69× (3.65–3.72) | 3.84× (3.80–3.87) | 1.36× (1.35–1.37) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.88× (1.85–1.91) | 3.46× (3.37–3.55) | 2.99× (2.94–3.04) | 3.90× (3.84–3.96) | 3.45× (3.40–3.50) | 2.75× (2.71–2.79) | 2.86× (2.82–2.91) | 1.02× (1.00–1.03) | 1.00× (0.99–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.56–1.57) | 3.65× (3.63–3.67) | 3.14× (3.12–3.15) | 3.25× (3.23–3.26) | 3.61× (3.59–3.62) | 4.45× (4.44–4.47) | 4.82× (4.80–4.85) | 1.61× (1.60–1.61) | 1.62× (1.61–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.56× (1.55–1.56) | 3.66× (3.64–3.68) | 3.14× (3.13–3.15) | 4.19× (4.17–4.22) | 3.51× (3.49–3.53) | 4.25× (4.22–4.27) | 4.60× (4.57–4.63) | 1.53× (1.53–1.54) | 1.55× (1.54–1.55) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.78–1.87) | 3.60× (3.48–3.73) | 2.75× (2.67–2.83) | 3.88× (3.77–3.98) | 3.29× (3.22–3.36) | 2.97× (2.89–3.04) | 3.21× (3.14–3.28) | 1.07× (1.05–1.10) | 1.08× (1.05–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.80–0.88) | 2.90× (2.76–3.04) | 3.96× (3.80–4.13) | 3.38× (3.24–3.52) | 7.09× (6.79–7.40) | 2.63× (2.52–2.74) | 2.67× (2.58–2.77) | 1.19× (1.15–1.22) | 0.89× (0.86–0.92) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.60) | 2.20× (2.17–2.23) | 4.22× (4.15–4.30) | 2.71× (2.67–2.76) | 5.61× (5.50–5.73) | 2.03× (2.00–2.06) | 2.07× (2.04–2.09) | 0.92× (0.90–0.94) | 0.69× (0.67–0.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.55× (2.44–2.65) | 4.23× (4.14–4.33) | 2.77× (2.72–2.83) | 5.68× (5.58–5.78) | 2.07× (2.04–2.11) | 2.11× (2.06–2.15) | 0.94× (0.91–0.96) | 0.70× (0.68–0.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.20–2.33) | 4.67× (4.55–4.81) | 5.32× (5.18–5.47) | 5.48× (5.32–5.64) | 5.53× (5.37–5.68) | 5.71× (5.54–5.88) | 5.69× (5.52–5.86) | 1.84× (1.79–1.89) | 1.71× (1.66–1.75) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.89× (1.87–1.92) | 3.93× (3.86–4.00) | 4.64× (4.60–4.69) | 4.91× (4.86–4.95) | 4.48× (4.44–4.52) | 4.55× (4.50–4.60) | 4.53× (4.48–4.58) | 1.47× (1.45–1.48) | 1.36× (1.34–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.97× (1.89–2.06) | 3.40× (3.32–3.48) | 3.81× (3.72–3.90) | 4.12× (4.05–4.20) | 3.80× (3.73–3.88) | 2.93× (2.87–3.00) | 2.92× (2.86–2.99) | 0.95× (0.93–0.97) | 0.88× (0.85–0.90) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.50–0.52) | 0.46× (0.43–0.48) | 1.60× (1.59–1.60) | 1.30× (1.29–1.30) | 18.05× (17.99–18.11) | 0.45× (0.45–0.46) | 0.47× (0.47–0.48) | 0.71× (0.71–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.70× (0.69–0.71) | 1.09× (0.95–1.26) | 1.44× (1.41–1.46) | 1.22× (1.20–1.24) | 11.36× (11.24–11.49) | 0.28× (0.28–0.29) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.87) | 1.32× (1.15–1.52) | 1.50× (1.48–1.52) | 1.33× (1.30–1.37) | 8.81× (8.69–8.94) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.19–0.20) | 0.91× (0.91–0.92) | 0.92× (0.92–0.92) | 4.81× (4.80–4.83) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.90–1.92) | 0.93× (0.93–0.93) | 4.75× (4.73–4.76) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.93) | 4.75× (4.74–4.77) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.54× (0.52–0.56) | 2.16× (2.15–2.18) | 0.87× (0.86–0.88) | 10.20× (10.14–10.26) | 0.85× (0.84–0.86) | 0.89× (0.88–0.89) | 0.96× (0.94–0.97) | 0.46× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.72) | 0.65× (0.60–0.72) | 1.65× (1.60–1.69) | 0.85× (0.83–0.88) | 5.97× (5.81–6.14) | 0.50× (0.48–0.51) | 0.52× (0.50–0.53) | 0.56× (0.54–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.66–0.70) | 0.73× (0.68–0.77) | 1.20× (1.16–1.23) | 0.77× (0.74–0.79) | 3.59× (3.50–3.69) | 0.29× (0.28–0.29) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.76–0.77) | 5.29× (5.27–5.30) | 0.35× (0.35–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.58) | 0.46× (0.43–0.49) | 1.03× (1.02–1.04) | 0.80× (0.77–0.83) | 3.56× (3.53–3.60) | 0.23× (0.23–0.23) | 0.24× (0.24–0.25) | 0.36× (0.36–0.36) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.68× (0.67–0.70) | 0.49× (0.48–0.49) | 0.93× (0.92–0.94) | 0.88× (0.88–0.89) | 2.71× (2.68–2.73) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.86–0.86) | 5.31× (5.30–5.33) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.55× (0.54–0.57) | 0.43× (0.40–0.46) | 0.97× (0.96–0.99) | 0.81× (0.79–0.84) | 3.33× (3.27–3.40) | 0.21× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.63–0.66) | 0.51× (0.48–0.55) | 0.86× (0.84–0.87) | 0.90× (0.87–0.93) | 2.48× (2.42–2.53) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.25× (0.23–0.27) | 1.25× (1.25–1.26) | 0.91× (0.90–0.92) | 6.28× (6.26–6.30) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.08× (1.07–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.81× (1.80–1.81) | 0.90× (0.90–0.91) | 6.01× (5.99–6.04) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.03× (1.02–1.04) | 0.14× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.29–0.29) | 0.23× (0.22–0.23) | 1.81× (1.80–1.82) | 0.91× (0.90–0.91) | 6.01× (5.99–6.04) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.03× (1.02–1.04) | 0.14× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.50× (1.50–1.51) | 0.74× (0.74–0.75) | 6.97× (6.96–6.99) | 0.44× (0.44–0.45) | 0.46× (0.45–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.54× (0.51–0.56) | 0.48× (0.42–0.56) | 1.18× (1.13–1.23) | 0.80× (0.76–0.84) | 3.94× (3.76–4.12) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.39× (0.37–0.41) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.52–0.54) | 0.48× (0.44–0.54) | 0.95× (0.93–0.97) | 0.80× (0.77–0.82) | 2.45× (2.40–2.49) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 887 | 1.14 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 1,664 | 1.15 | 1.01× (1.00–1.01) | 93% | 1.04× (1.03–1.05) | 1.02× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 2,135 | 1.56 | 1.37× (1.35–1.38) | 60% | 1.47× (1.46–1.48) | 1.65× (1.63–1.66) |

**Best:** mibz2 at 4 threads (2,135 MB/s); lbzip2 at 4 threads (181 MB/s); pbz2 at 4 threads (336 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.03, mibz2 4t 1.17, lbzip2 1t 0.04, lbzip2 2t 0.26, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 19%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.21 | 0.02 | 0.06 | 0.098 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3788 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 7.3% |
| MTF + RLE2 | 1.64 | 16.3% |
| T-vector build | 1.51 | 14.9% |
| walk (the one each build uses) | 5.88 | 58.3% |
| of which: segment assembly | 0.31 | 3.0% |
| RLE1 | 0.19 | 1.9% |
| CRC | 0.14 | 1.4% |
| **total** | 10.08 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.374 | 0.940 | (in its total) | 2.51× (2.51–2.52) |  |
| walk | 1.457 | 2.766 | (in its total) | 1.90× (1.89–1.90) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.081 | 0.074 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.912 | 3.781 | 1.990 | 1.98× (1.97–1.98) | 1.04× (1.04–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 34m27s ± 4m01s |
| 4 threads | 14m24s ± 2m02s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m32s ± 1m05s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 7m32s ± 1m05s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 0.99 ns a byte of output at 4 threads (CPU, summed over them), 0.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3787.9 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4283/background/journals/index.md>).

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

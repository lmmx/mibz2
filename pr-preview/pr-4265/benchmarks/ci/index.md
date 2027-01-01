# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4265/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4265/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4265/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4265/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4265/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4265/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`4e66907`](<https://github.com/lmmx/mibz2/commit/4e66907cf1a2787939372e6c981b97a7adc0fd1e>) (2027-01-01).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53161798700>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.237 s | 885 | 3.1 | 5.75× (5.72–5.78) | 13.18× (13.08–13.29) | 14.06× (13.98–14.13) | 15.57× (15.48–15.65) | 14.10× (13.99–14.21) | 14.75× (14.63–14.87) | 14.31× (14.20–14.42) | 4.54× (4.51–4.57) | 4.03× (4.00–4.05) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.127 s | 1,654 | 3.1 | 6.07× (5.99–6.15) | 13.18× (13.01–13.34) | 15.81× (15.58–16.04) | 15.70× (15.52–15.89) | 14.22× (14.05–14.38) | 27.70× (27.34–28.07) | 26.88× (26.53–27.24) | 8.53× (8.43–8.63) | 7.56× (7.47–7.65) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.098 s | 2,136 | 4.2 | 6.60× (6.50–6.70) | 12.14× (11.94–12.34) | 14.22× (14.01–14.44) | 14.12× (13.96–14.27) | 13.77× (13.60–13.94) | 35.50× (35.12–35.88) | 34.44× (34.04–34.85) | 10.93× (10.80–11.05) | 9.69× (9.57–9.81) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,476 | 2.0 | 0.73× (0.68–0.78) | 3.91× (3.66–4.19) | 5.60× (5.23–6.00) | 4.63× (4.35–4.92) | 7.78× (7.29–8.29) | 3.48× (3.25–3.73) | 3.52× (3.29–3.76) | 1.29× (1.20–1.38) | 1.58× (1.47–1.69) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,299 | 2.3 | 0.58× (0.56–0.61) | 3.30× (3.13–3.49) | 6.48× (6.10–6.89) | 3.99× (3.81–4.17) | 6.59× (6.28–6.91) | 2.94× (2.79–3.10) | 2.97× (2.82–3.13) | 1.09× (1.03–1.15) | 1.33× (1.26–1.41) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,227 | 2.4 | 0.57× (0.54–0.60) | 3.24× (3.10–3.38) | 6.16× (5.78–6.56) | 3.94× (3.78–4.10) | 6.43× (6.17–6.70) | 2.88× (2.76–3.01) | 2.91× (2.79–3.04) | 1.07× (1.02–1.11) | 1.31× (1.25–1.37) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.026 s | 745 | 3.8 | 2.93× (2.87–3.00) | 3.81× (3.70–3.91) | 4.52× (4.38–4.66) | 4.97× (4.83–5.11) | 5.39× (5.24–5.55) | 3.60× (3.51–3.70) | 3.34× (3.25–3.44) | 2.26× (2.21–2.31) | 2.32× (2.26–2.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,123 | 4.8 | 2.59× (2.45–2.74) | 3.43× (3.30–3.57) | 4.82× (4.38–5.30) | 4.24× (4.03–4.46) | 5.63× (5.40–5.87) | 5.39× (5.18–5.61) | 5.00× (4.82–5.19) | 3.38× (3.24–3.52) | 3.47× (3.27–3.68) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,101 | 8.8 | 2.16× (2.07–2.26) | 2.40× (2.29–2.51) | 3.25× (3.03–3.49) | 2.75× (2.65–2.85) | 4.70× (4.51–4.89) | 5.48× (5.28–5.68) | 5.08× (4.90–5.26) | 3.43× (3.31–3.56) | 3.53× (3.37–3.68) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 33.4 | 1.54× (1.47–1.62) | 3.44× (3.27–3.62) | 3.16× (3.00–3.33) | 3.20× (3.05–3.37) | 3.53× (3.37–3.71) | 3.91× (3.71–4.11) | 3.99× (3.80–4.20) | 1.41× (1.34–1.49) | 1.42× (1.34–1.49) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 143 | 35.6 | 1.60× (1.58–1.61) | 3.56× (3.48–3.65) | 3.49× (3.43–3.54) | 4.26× (4.20–4.32) | 3.94× (3.88–4.00) | 7.02× (6.93–7.12) | 7.17× (7.07–7.28) | 2.54× (2.51–2.58) | 2.54× (2.51–2.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 173 | 48.1 | 1.68× (1.63–1.74) | 3.27× (3.12–3.43) | 3.22× (3.09–3.36) | 3.98× (3.84–4.12) | 3.92× (3.77–4.08) | 8.38× (8.11–8.66) | 8.56× (8.29–8.85) | 3.03× (2.94–3.13) | 3.04× (2.94–3.14) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.113 s | 85 | 32.1 | 1.57× (1.54–1.59) | 3.76× (3.70–3.81) | 3.21× (3.17–3.26) | 3.32× (3.27–3.37) | 3.73× (3.68–3.77) | 4.54× (4.48–4.60) | 4.82× (4.75–4.89) | 1.62× (1.60–1.65) | 1.70× (1.67–1.72) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 151 | 33.8 | 1.54× (1.50–1.58) | 3.66× (3.59–3.74) | 3.43× (3.38–3.49) | 4.52× (4.42–4.63) | 3.91× (3.84–3.99) | 8.08× (7.92–8.25) | 8.58× (8.42–8.75) | 2.89× (2.83–2.95) | 3.02× (2.96–3.08) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 182 | 47.1 | 1.69× (1.62–1.77) | 3.54× (3.43–3.66) | 3.20× (3.08–3.31) | 4.32× (4.20–4.44) | 3.86× (3.75–3.97) | 9.74× (9.49–10.01) | 10.34× (10.07–10.62) | 3.48× (3.39–3.58) | 3.64× (3.54–3.74) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,163 | 2.7 | 0.81× (0.76–0.87) | 3.83× (3.51–4.18) | 5.32× (4.87–5.82) | 4.25× (3.92–4.60) | 9.07× (8.36–9.84) | 3.22× (2.96–3.49) | 3.22× (2.97–3.50) | 1.25× (1.16–1.35) | 1.30× (1.19–1.41) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 939 | 3.4 | 0.56× (0.54–0.59) | 2.95× (2.80–3.10) | 5.82× (5.58–6.07) | 3.34× (3.21–3.47) | 7.06× (6.75–7.38) | 2.47× (2.37–2.59) | 2.48× (2.37–2.60) | 0.96× (0.94–0.99) | 1.00× (0.95–1.05) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 885 | 3.5 | 0.54× (0.52–0.55) | 2.75× (2.66–2.85) | 5.41× (5.04–5.80) | 3.17× (3.06–3.28) | 6.57× (6.37–6.77) | 2.31× (2.23–2.39) | 2.31× (2.23–2.40) | 0.90× (0.85–0.94) | 0.93× (0.90–0.97) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 311 | 8.9 | 2.36× (2.34–2.39) | 4.98× (4.92–5.05) | 5.68× (5.60–5.76) | 5.78× (5.71–5.85) | 5.81× (5.74–5.88) | 6.03× (5.95–6.10) | 5.87× (5.79–5.94) | 1.91× (1.88–1.93) | 1.79× (1.77–1.82) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 442 | 11.5 | 1.81× (1.65–1.98) | 3.99× (3.50–4.54) | 4.85× (4.53–5.19) | 4.93× (4.59–5.30) | 4.90× (4.55–5.27) | 8.26× (7.66–8.91) | 8.04× (7.46–8.67) | 2.61× (2.42–2.82) | 2.46× (2.28–2.66) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 510 | 18.6 | 1.87× (1.82–1.91) | 3.32× (3.26–3.38) | 4.42× (4.29–4.55) | 4.66× (4.57–4.75) | 4.77× (4.65–4.89) | 9.86× (9.68–10.05) | 9.61× (9.42–9.80) | 3.12× (3.06–3.18) | 2.94× (2.88–3.00) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.71× (5.68–5.75) | 13.08× (12.98–13.19) | 13.95× (13.87–14.03) | 15.47× (15.38–15.56) | 14.01× (13.90–14.13) | 14.65× (14.54–14.77) | 14.22× (14.11–14.33) | 4.52× (4.49–4.54) | 3.99× (3.96–4.01) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.92× (5.89–5.94) | 13.69× (13.56–13.82) | 15.05× (14.99–15.11) | 16.37× (16.30–16.45) | 14.22× (14.16–14.28) | 14.52× (14.44–14.61) | 14.09× (14.01–14.18) | 4.48× (4.46–4.50) | 3.95× (3.93–3.97) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 7.04× (6.92–7.16) | 14.40× (14.23–14.58) | 15.39× (15.20–15.58) | 16.74× (16.50–16.98) | 14.96× (14.77–15.16) | 10.72× (10.55–10.88) | 10.40× (10.25–10.55) | 3.30× (3.26–3.35) | 2.92× (2.88–2.95) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.75× (0.71–0.81) | 3.52× (3.30–3.76) | 4.65× (4.37–4.96) | 4.28× (4.03–4.55) | 7.13× (6.68–7.62) | 3.26× (3.04–3.49) | 3.28× (3.07–3.51) | 1.27× (1.18–1.36) | 0.97× (0.92–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.62× (0.59–0.64) | 2.98× (2.82–3.14) | 5.70× (5.42–6.00) | 3.64× (3.48–3.80) | 5.96× (5.68–6.24) | 2.70× (2.57–2.85) | 2.72× (2.59–2.87) | 1.05× (1.00–1.11) | 0.80× (0.76–0.85) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.59× (0.56–0.62) | 3.22× (3.09–3.36) | 5.47× (5.21–5.74) | 3.62× (3.47–3.78) | 5.83× (5.60–6.07) | 2.67× (2.55–2.79) | 2.69× (2.58–2.80) | 1.04× (1.00–1.08) | 0.79× (0.76–0.83) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.85× (2.78–2.92) | 3.53× (3.42–3.63) | 4.13× (4.01–4.25) | 4.79× (4.65–4.94) | 5.20× (5.04–5.36) | 3.49× (3.40–3.59) | 3.24× (3.15–3.33) | 2.20× (2.15–2.26) | 2.17× (2.10–2.23) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.58× (2.48–2.68) | 2.98× (2.85–3.11) | 3.69× (3.53–3.85) | 3.97× (3.81–4.14) | 4.28× (4.12–4.46) | 2.80× (2.69–2.92) | 2.60× (2.50–2.69) | 1.77× (1.70–1.84) | 1.74× (1.66–1.82) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.12–2.26) | 2.02× (1.94–2.12) | 2.54× (2.43–2.64) | 2.48× (2.38–2.58) | 2.60× (2.50–2.70) | 1.55× (1.49–1.61) | 1.44× (1.38–1.49) | 0.98× (0.94–1.01) | 0.96× (0.92–1.00) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.46–1.61) | 3.35× (3.18–3.52) | 3.06× (2.90–3.22) | 3.17× (3.02–3.33) | 3.50× (3.34–3.67) | 3.87× (3.67–4.07) | 3.95× (3.76–4.15) | 1.41× (1.34–1.48) | 1.39× (1.32–1.46) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.56× (1.55–1.57) | 3.44× (3.41–3.48) | 3.16× (3.12–3.19) | 3.98× (3.94–4.02) | 3.51× (3.48–3.55) | 3.74× (3.70–3.78) | 3.82× (3.78–3.86) | 1.36× (1.35–1.38) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.86× (1.82–1.90) | 3.48× (3.39–3.58) | 3.02× (2.94–3.10) | 3.87× (3.78–3.97) | 3.51× (3.44–3.59) | 2.73× (2.67–2.80) | 2.79× (2.73–2.86) | 1.00× (0.98–1.02) | 0.98× (0.96–1.00) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.54–1.58) | 3.68× (3.64–3.73) | 3.13× (3.09–3.17) | 3.29× (3.25–3.34) | 3.69× (3.65–3.73) | 4.49× (4.43–4.55) | 4.77× (4.70–4.84) | 1.61× (1.59–1.64) | 1.62× (1.60–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.56× (1.55–1.57) | 3.72× (3.69–3.75) | 3.20× (3.18–3.23) | 4.26× (4.22–4.30) | 3.64× (3.61–3.66) | 4.30× (4.26–4.33) | 4.56× (4.53–4.59) | 1.54× (1.53–1.56) | 1.55× (1.53–1.56) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.75–1.91) | 3.82× (3.76–3.88) | 2.91× (2.87–2.96) | 4.05× (3.99–4.11) | 3.55× (3.49–3.62) | 3.08× (3.03–3.14) | 3.27× (3.22–3.33) | 1.11× (1.09–1.13) | 1.11× (1.09–1.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.79–0.89) | 3.18× (2.95–3.44) | 4.35× (4.09–4.63) | 3.80× (3.53–4.08) | 7.94× (7.35–8.57) | 2.91× (2.70–3.14) | 2.91× (2.70–3.14) | 1.22× (1.13–1.31) | 0.97× (0.91–1.04) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.59–0.63) | 2.42× (2.31–2.54) | 4.59× (4.40–4.79) | 2.97× (2.85–3.10) | 6.08× (5.77–6.40) | 2.19× (2.09–2.30) | 2.19× (2.08–2.30) | 0.92× (0.88–0.95) | 0.73× (0.69–0.77) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.59) | 2.65× (2.57–2.74) | 4.35× (4.14–4.57) | 2.92× (2.80–3.05) | 5.83× (5.63–6.04) | 2.11× (2.03–2.20) | 2.11× (2.02–2.20) | 0.88× (0.83–0.93) | 0.70× (0.68–0.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.32× (2.29–2.35) | 4.80× (4.73–4.86) | 5.47× (5.40–5.54) | 5.65× (5.57–5.73) | 5.68× (5.60–5.77) | 5.89× (5.81–5.98) | 5.74× (5.65–5.82) | 1.88× (1.86–1.91) | 1.75× (1.73–1.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.91× (1.88–1.94) | 3.93× (3.86–4.01) | 4.68× (4.61–4.76) | 4.94× (4.85–5.04) | 4.54× (4.47–4.62) | 4.58× (4.50–4.66) | 4.46× (4.38–4.54) | 1.46× (1.44–1.49) | 1.36× (1.34–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.95× (1.89–2.01) | 3.33× (3.26–3.40) | 3.70× (3.61–3.79) | 4.04× (3.96–4.13) | 3.72× (3.64–3.81) | 2.83× (2.78–2.89) | 2.76× (2.70–2.82) | 0.91× (0.89–0.92) | 0.84× (0.83–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.52) | 0.46× (0.44–0.48) | 1.59× (1.58–1.60) | 1.30× (1.29–1.31) | 17.95× (17.88–18.02) | 0.45× (0.45–0.45) | 0.47× (0.47–0.48) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.70× (0.69–0.71) | 1.08× (0.94–1.24) | 1.43× (1.40–1.45) | 1.23× (1.22–1.24) | 11.36× (11.24–11.48) | 0.28× (0.28–0.29) | 0.30× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.84–0.87) | 1.12× (1.01–1.24) | 1.49× (1.46–1.52) | 1.35× (1.32–1.39) | 8.81× (8.70–8.91) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.92× (0.92–0.92) | 4.80× (4.79–4.82) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.93) | 4.75× (4.75–4.76) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.93) | 4.75× (4.73–4.77) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.53× (0.51–0.56) | 2.16× (2.15–2.17) | 0.88× (0.87–0.88) | 10.20× (10.16–10.25) | 0.86× (0.85–0.86) | 0.87× (0.86–0.89) | 0.96× (0.95–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.66–0.71) | 0.58× (0.53–0.64) | 1.60× (1.55–1.65) | 0.83× (0.81–0.86) | 5.81× (5.63–5.99) | 0.48× (0.47–0.50) | 0.49× (0.48–0.51) | 0.54× (0.52–0.56) | 0.26× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.65–0.70) | 0.73× (0.68–0.78) | 1.17× (1.13–1.21) | 0.76× (0.73–0.79) | 3.54× (3.43–3.66) | 0.29× (0.28–0.29) | 0.29× (0.28–0.30) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.43× (0.43–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.77× (0.76–0.77) | 5.27× (5.25–5.29) | 0.35× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.59× (0.59–0.60) | 0.44× (0.40–0.48) | 1.04× (1.03–1.06) | 0.82× (0.79–0.86) | 3.59× (3.55–3.64) | 0.23× (0.23–0.24) | 0.24× (0.23–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.70× (0.68–0.71) | 0.49× (0.49–0.50) | 0.93× (0.93–0.94) | 0.89× (0.87–0.90) | 2.72× (2.70–2.75) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.85–0.87) | 5.31× (5.30–5.32) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.55× (0.54–0.57) | 0.40× (0.37–0.44) | 0.97× (0.94–0.99) | 0.82× (0.78–0.86) | 3.32× (3.24–3.39) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.65× (0.63–0.66) | 0.51× (0.49–0.53) | 0.85× (0.84–0.87) | 0.87× (0.84–0.90) | 2.46× (2.42–2.50) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.23–0.25) | 1.26× (1.25–1.26) | 0.92× (0.92–0.93) | 6.29× (6.28–6.31) | 0.43× (0.43–0.43) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.91× (0.90–0.92) | 6.05× (6.02–6.08) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.22–0.23) | 1.81× (1.80–1.82) | 0.90× (0.90–0.91) | 6.04× (6.00–6.08) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.41× (0.41–0.41) | 1.50× (1.50–1.50) | 0.74× (0.74–0.75) | 6.96× (6.95–6.97) | 0.44× (0.44–0.44) | 0.46× (0.45–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.51–0.55) | 0.44× (0.40–0.48) | 1.16× (1.11–1.21) | 0.83× (0.79–0.87) | 3.87× (3.73–4.02) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.38× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.50–0.54) | 0.46× (0.41–0.50) | 0.94× (0.90–0.98) | 0.77× (0.74–0.80) | 2.40× (2.32–2.48) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 885 | 1.14 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 1,654 | 1.15 | 1.01× (1.00–1.02) | 94% | 1.06× (1.05–1.07) | 1.04× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 2,136 | 1.56 | 1.37× (1.35–1.39) | 60% | 1.51× (1.49–1.52) | 1.68× (1.66–1.71) |

**Best:** mibz2 at 4 threads (2,136 MB/s); lbzip2 at 4 threads (176 MB/s); pbz2 at 4 threads (323 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.03, mibz2 4t 1.22, lbzip2 1t 0.04, lbzip2 2t 0.22, lbzip2 4t 0.26, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 18%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.21 | 0.02 | 0.06 | 0.098 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.1% |
| MTF + RLE2 | 1.17 | 16.1% |
| T-vector build | 1.07 | 14.7% |
| walk (the one each build uses) | 4.26 | 58.7% |
| of which: segment assembly | 0.21 | 3.0% |
| RLE1 | 0.14 | 1.9% |
| CRC | 0.10 | 1.3% |
| **total** | 7.26 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.373 | 0.940 | (in its total) | 2.52× (2.51–2.52) |  |
| walk | 1.488 | 2.837 | (in its total) | 1.91× (1.90–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.074 | (in its total) | 0.92× (0.92–0.93) |  |
| inverse BWT, total | 1.941 | 3.849 | 2.005 | 1.98× (1.98–1.99) | 1.03× (1.03–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 34m27s ± 4m01s |
| 4 threads | 14m19s ± 2m01s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m36s ± 1m06s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 7m36s ± 1m06s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.00 ns a byte of output at 4 threads (CPU, summed over them), 0.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4265/background/journals/index.md>).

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

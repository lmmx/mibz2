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

The latest record: [`7fd99aa`](<https://github.com/lmmx/mibz2/commit/7fd99aa5ce2b8d308a53bddc804e7775aa834c47>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53024817867>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.320 s | 656 | 5.0 | 4.89× (4.78–5.00) | 11.16× (10.92–11.41) | 11.54× (11.27–11.81) | 12.40× (12.12–12.68) | 11.35× (11.02–11.70) | 12.23× (11.88–12.58) | 11.22× (10.94–11.51) | 3.60× (3.49–3.71) | 4.16× (4.06–4.26) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.170 s | 1,236 | 5.1 | 5.42× (5.10–5.74) | 11.11× (10.60–11.64) | 12.66× (12.24–13.08) | 12.39× (12.05–12.74) | 11.37× (11.02–11.73) | 22.69× (21.97–23.43) | 20.83× (20.09–21.59) | 6.68× (6.46–6.91) | 7.72× (7.48–7.97) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.139 s | 1,512 | 6.9 | 5.49× (5.33–5.66) | 8.48× (8.12–8.86) | 10.36× (9.99–10.75) | 9.36× (9.05–9.68) | 9.67× (9.26–10.10) | 28.64× (27.87–29.43) | 26.28× (25.67–26.91) | 8.43× (8.17–8.70) | 9.74× (9.54–9.95) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,087 | 3.3 | 0.67× (0.67–0.68) | 4.16× (3.95–4.39) | 5.12× (4.89–5.35) | 4.00× (3.95–4.05) | 6.98× (6.87–7.09) | 3.32× (3.29–3.36) | 2.97× (2.94–3.00) | 1.17× (1.15–1.19) | 1.68× (1.66–1.70) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 937 | 4.0 | 0.57× (0.55–0.59) | 2.89× (2.83–2.94) | 6.05× (5.87–6.24) | 3.46× (3.40–3.52) | 5.94× (5.85–6.03) | 2.85× (2.80–2.91) | 2.55× (2.50–2.60) | 1.01× (0.99–1.03) | 1.44× (1.41–1.47) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 893 | 4.1 | 0.54× (0.53–0.55) | 2.77× (2.73–2.82) | 5.84× (5.75–5.94) | 3.30× (3.25–3.36) | 5.72× (5.63–5.81) | 2.73× (2.68–2.78) | 2.44× (2.40–2.48) | 0.96× (0.94–0.99) | 1.38× (1.36–1.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 627 | 5.5 | 2.93× (2.89–2.98) | 3.27× (3.21–3.32) | 4.25× (4.13–4.37) | 4.14× (4.07–4.22) | 4.54× (4.47–4.61) | 2.77× (2.73–2.81) | 2.30× (2.26–2.33) | 2.23× (2.20–2.26) | 3.25× (3.20–3.31) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 893 | 7.0 | 2.39× (2.21–2.57) | 2.82× (2.65–2.99) | 4.21× (3.91–4.55) | 3.45× (3.30–3.61) | 4.89× (4.64–5.15) | 3.87× (3.69–4.06) | 3.21× (3.05–3.38) | 3.12× (2.97–3.29) | 4.55× (4.32–4.79) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.025 s | 797 | 13.8 | 1.98× (1.86–2.11) | 2.17× (2.10–2.24) | 3.03× (2.85–3.21) | 2.35× (2.20–2.50) | 4.10× (3.98–4.23) | 3.51× (3.39–3.64) | 2.91× (2.82–3.01) | 2.84× (2.73–2.95) | 4.13× (3.99–4.27) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.118 s | 68 | 48.6 | 1.54× (1.53–1.55) | 3.08× (3.04–3.12) | 2.78× (2.75–2.82) | 2.81× (2.79–2.84) | 3.25× (3.21–3.28) | 3.56× (3.54–3.59) | 3.55× (3.50–3.61) | 1.38× (1.37–1.39) | 1.61× (1.58–1.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.071 s | 113 | 53.7 | 1.50× (1.47–1.54) | 2.99× (2.91–3.07) | 2.81× (2.73–2.88) | 3.55× (3.48–3.62) | 3.44× (3.37–3.53) | 5.95× (5.85–6.05) | 5.93× (5.79–6.07) | 2.30× (2.26–2.35) | 2.69× (2.61–2.77) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 72.2 | 1.53× (1.49–1.57) | 2.53× (2.42–2.63) | 2.44× (2.35–2.53) | 3.00× (2.88–3.11) | 3.38× (3.28–3.49) | 7.03× (6.85–7.23) | 7.01× (6.83–7.20) | 2.72× (2.64–2.81) | 3.18× (3.07–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.135 s | 71 | 46.1 | 1.64× (1.62–1.65) | 3.35× (3.32–3.38) | 2.86× (2.80–2.91) | 2.91× (2.89–2.93) | 3.41× (3.35–3.47) | 4.00× (3.96–4.04) | 4.25× (4.20–4.30) | 1.58× (1.55–1.60) | 1.89× (1.86–1.92) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 122 | 50.5 | 1.56× (1.51–1.60) | 3.20× (3.09–3.31) | 2.84× (2.75–2.93) | 3.91× (3.80–4.01) | 3.58× (3.48–3.69) | 6.84× (6.63–7.05) | 7.27× (7.05–7.49) | 2.70× (2.61–2.79) | 3.23× (3.13–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 72.3 | 1.63× (1.58–1.69) | 2.71× (2.62–2.82) | 2.63× (2.55–2.71) | 3.45× (3.36–3.54) | 3.36× (3.27–3.46) | 7.92× (7.78–8.07) | 8.42× (8.28–8.57) | 3.13× (3.07–3.19) | 3.74× (3.67–3.82) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 870 | 4.4 | 0.80× (0.79–0.82) | 3.93× (3.60–4.28) | 5.23× (5.16–5.31) | 3.76× (3.70–3.81) | 8.26× (8.15–8.37) | 3.05× (3.01–3.09) | 2.79× (2.75–2.82) | 1.19× (1.18–1.21) | 1.81× (1.79–1.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 683 | 5.8 | 0.55× (0.54–0.57) | 2.80× (2.72–2.88) | 4.97× (4.76–5.20) | 2.94× (2.86–3.03) | 6.41× (6.23–6.60) | 2.37× (2.31–2.43) | 2.16× (2.10–2.23) | 0.93× (0.90–0.96) | 1.41× (1.36–1.45) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 656 | 5.8 | 0.55× (0.53–0.57) | 2.72× (2.68–2.75) | 4.76× (4.59–4.94) | 2.84× (2.79–2.90) | 6.19× (6.11–6.27) | 2.29× (2.25–2.33) | 2.09× (2.06–2.13) | 0.90× (0.88–0.91) | 1.36× (1.34–1.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.061 s | 262 | 12.8 | 2.57× (2.53–2.60) | 4.99× (4.91–5.08) | 5.50× (5.40–5.60) | 5.53× (5.42–5.65) | 5.72× (5.63–5.81) | 6.20× (6.14–6.26) | 5.67× (5.57–5.76) | 1.95× (1.92–1.99) | 2.39× (2.33–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 344 | 17.4 | 1.89× (1.78–2.01) | 3.70× (3.53–3.88) | 4.51× (4.29–4.74) | 4.57× (4.34–4.82) | 4.70× (4.51–4.89) | 8.07× (7.78–8.38) | 7.38× (7.07–7.70) | 2.54× (2.45–2.64) | 3.12× (3.00–3.24) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 398 | 27.8 | 1.74× (1.68–1.81) | 2.88× (2.73–3.03) | 3.81× (3.63–3.99) | 3.87× (3.70–4.05) | 4.27× (4.05–4.51) | 9.29× (8.97–9.62) | 8.49× (8.16–8.83) | 2.92× (2.80–3.05) | 3.59× (3.43–3.75) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.86× (4.75–4.98) | 11.08× (10.84–11.33) | 11.45× (11.19–11.72) | 12.32× (12.05–12.60) | 11.28× (10.95–11.62) | 12.15× (11.81–12.50) | 11.16× (10.88–11.44) | 3.58× (3.48–3.69) | 4.13× (4.03–4.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.07× (4.92–5.23) | 11.18× (11.00–11.36) | 11.73× (11.54–11.91) | 12.75× (12.60–12.90) | 11.30× (11.05–11.55) | 11.95× (11.83–12.08) | 10.97× (10.89–11.05) | 3.52× (3.47–3.57) | 4.06× (4.03–4.09) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.82× (5.71–5.93) | 10.05× (9.81–10.31) | 10.70× (10.54–10.86) | 11.14× (11.00–11.29) | 10.16× (9.85–10.47) | 8.78× (8.69–8.86) | 8.06× (7.97–8.14) | 2.59× (2.55–2.62) | 2.98× (2.95–3.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.70–0.71) | 3.59× (3.54–3.64) | 4.51× (4.45–4.57) | 3.69× (3.65–3.74) | 6.38× (6.28–6.47) | 3.09× (3.05–3.12) | 2.77× (2.74–2.80) | 1.15× (1.14–1.17) | 1.18× (1.15–1.20) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.58–0.63) | 2.91× (2.86–2.97) | 5.15× (5.06–5.24) | 3.14× (3.09–3.19) | 5.30× (5.23–5.38) | 2.59× (2.53–2.64) | 2.32× (2.27–2.37) | 0.97× (0.95–0.98) | 0.99× (0.96–1.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 3.15× (3.09–3.20) | 5.02× (4.91–5.14) | 3.06× (3.01–3.11) | 5.17× (5.09–5.26) | 2.52× (2.48–2.56) | 2.26× (2.22–2.30) | 0.94× (0.92–0.97) | 0.96× (0.93–1.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.81× (2.77–2.86) | 3.01× (2.95–3.06) | 3.87× (3.76–3.97) | 3.95× (3.88–4.02) | 4.32× (4.25–4.39) | 2.66× (2.62–2.69) | 2.22× (2.18–2.25) | 2.16× (2.13–2.18) | 2.94× (2.89–2.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.43× (2.39–2.47) | 2.61× (2.56–2.67) | 3.25× (3.21–3.30) | 3.30× (3.25–3.35) | 3.55× (3.50–3.60) | 2.09× (2.07–2.11) | 1.74× (1.72–1.76) | 1.70× (1.68–1.72) | 2.31× (2.28–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.05–2.21) | 1.81× (1.76–1.87) | 2.28× (2.20–2.37) | 2.14× (2.05–2.23) | 2.19× (2.12–2.26) | 1.05× (1.02–1.09) | 0.88× (0.85–0.91) | 0.86× (0.83–0.89) | 1.17× (1.12–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.52–1.54) | 3.00× (2.97–3.02) | 2.71× (2.68–2.74) | 2.78× (2.76–2.80) | 3.21× (3.18–3.24) | 3.52× (3.50–3.54) | 3.51× (3.46–3.56) | 1.37× (1.36–1.39) | 1.55× (1.54–1.56) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.46–1.49) | 2.88× (2.84–2.92) | 2.54× (2.50–2.57) | 3.35× (3.31–3.39) | 2.99× (2.95–3.04) | 3.20× (3.16–3.23) | 3.19× (3.13–3.24) | 1.25× (1.24–1.26) | 1.40× (1.39–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.70× (1.64–1.75) | 2.72× (2.64–2.81) | 2.22× (2.17–2.28) | 2.99× (2.91–3.08) | 2.91× (2.84–2.98) | 2.34× (2.29–2.40) | 2.34× (2.27–2.41) | 0.92× (0.89–0.94) | 1.03× (1.01–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.63× (1.61–1.64) | 3.28× (3.25–3.32) | 2.79× (2.74–2.84) | 2.88× (2.86–2.90) | 3.37× (3.32–3.43) | 3.95× (3.91–3.99) | 4.20× (4.15–4.25) | 1.57× (1.55–1.59) | 1.83× (1.81–1.86) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.56× (1.54–1.58) | 3.17× (3.11–3.22) | 2.64× (2.60–2.68) | 3.65× (3.59–3.72) | 3.19× (3.13–3.26) | 3.61× (3.56–3.67) | 3.84× (3.78–3.90) | 1.43× (1.41–1.46) | 1.68× (1.65–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.76–1.85) | 2.91× (2.83–2.98) | 2.23× (2.17–2.29) | 3.16× (3.11–3.22) | 2.97× (2.89–3.05) | 2.52× (2.48–2.55) | 2.67× (2.64–2.71) | 1.00× (0.98–1.02) | 1.17× (1.15–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.85) | 3.22× (3.16–3.28) | 4.19× (4.12–4.25) | 3.33× (3.28–3.38) | 7.14× (7.03–7.25) | 2.73× (2.69–2.77) | 2.51× (2.47–2.55) | 1.16× (1.15–1.18) | 1.17× (1.11–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.58–0.61) | 2.39× (2.33–2.44) | 4.10× (4.00–4.21) | 2.63× (2.56–2.70) | 5.46× (5.32–5.60) | 2.08× (2.03–2.13) | 1.91× (1.86–1.96) | 0.88× (0.86–0.91) | 0.89× (0.85–0.94) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.60) | 2.58× (2.54–2.63) | 4.08× (3.95–4.21) | 2.61× (2.57–2.66) | 5.42× (5.35–5.48) | 2.07× (2.03–2.11) | 1.90× (1.87–1.93) | 0.88× (0.86–0.90) | 0.89× (0.84–0.94) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.52× (2.48–2.55) | 4.81× (4.74–4.89) | 5.29× (5.21–5.36) | 5.38× (5.28–5.50) | 5.56× (5.47–5.66) | 6.03× (5.97–6.09) | 5.51× (5.42–5.60) | 1.92× (1.89–1.96) | 2.30× (2.26–2.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.94× (1.89–2.00) | 3.70× (3.60–3.81) | 4.10× (3.98–4.22) | 4.44× (4.36–4.52) | 4.14× (4.05–4.23) | 4.37× (4.27–4.46) | 3.99× (3.88–4.10) | 1.39× (1.36–1.42) | 1.66× (1.63–1.69) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.88× (1.83–1.94) | 2.99× (2.87–3.13) | 3.30× (3.16–3.45) | 3.43× (3.31–3.56) | 3.34× (3.18–3.52) | 2.78× (2.71–2.84) | 2.54× (2.46–2.61) | 0.89× (0.86–0.91) | 1.06× (1.03–1.08) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.48× (0.46–0.51) | 1.59× (1.58–1.59) | 1.30× (1.29–1.30) | 17.94× (17.89–17.99) | 0.45× (0.44–0.45) | 0.47× (0.47–0.47) | 0.70× (0.69–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.72× (0.71–0.73) | 1.15× (1.00–1.32) | 1.46× (1.44–1.47) | 1.23× (1.20–1.25) | 11.54× (11.41–11.66) | 0.29× (0.28–0.29) | 0.30× (0.30–0.31) | 0.45× (0.44–0.46) | 0.22× (0.22–0.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.86–0.88) | 1.71× (1.51–1.94) | 1.53× (1.51–1.56) | 1.36× (1.34–1.38) | 8.88× (8.75–9.00) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.92× (0.91–0.92) | 0.92× (0.92–0.93) | 4.81× (4.80–4.82) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.93× (0.93–0.93) | 4.75× (4.74–4.76) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.93) | 0.93× (0.93–0.94) | 4.76× (4.75–4.78) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.56× (0.56–0.57) | 2.17× (2.16–2.18) | 0.88× (0.87–0.88) | 10.23× (10.18–10.28) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.73) | 0.72× (0.65–0.79) | 1.65× (1.61–1.70) | 0.85× (0.83–0.88) | 6.00× (5.84–6.16) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.56× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.65–0.70) | 0.78× (0.72–0.84) | 1.19× (1.13–1.25) | 0.75× (0.72–0.78) | 3.51× (3.35–3.68) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.75–0.77) | 5.26× (5.25–5.28) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.59× (0.58–0.61) | 0.45× (0.42–0.49) | 1.04× (1.02–1.06) | 0.83× (0.79–0.87) | 3.59× (3.54–3.65) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.68× (0.66–0.69) | 0.48× (0.48–0.49) | 0.92× (0.91–0.93) | 0.86× (0.84–0.89) | 2.69× (2.66–2.72) | 0.17× (0.16–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.87) | 5.31× (5.30–5.33) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.55× (0.54–0.56) | 0.43× (0.41–0.46) | 0.96× (0.94–0.97) | 0.82× (0.79–0.85) | 3.29× (3.24–3.35) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.63–0.65) | 0.51× (0.48–0.55) | 0.85× (0.84–0.86) | 0.86× (0.83–0.89) | 2.45× (2.43–2.47) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.46) | 0.24× (0.24–0.24) | 1.26× (1.26–1.26) | 0.92× (0.91–0.93) | 6.29× (6.28–6.30) | 0.42× (0.42–0.43) | 0.44× (0.43–0.45) | 1.08× (1.07–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.81× (1.81–1.82) | 0.91× (0.90–0.91) | 6.01× (5.99–6.03) | 0.40× (0.40–0.41) | 0.42× (0.41–0.42) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.22–0.23) | 1.81× (1.80–1.81) | 0.90× (0.90–0.91) | 6.00× (5.99–6.01) | 0.40× (0.40–0.41) | 0.42× (0.41–0.42) | 1.02× (1.02–1.03) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.75× (0.74–0.75) | 6.99× (6.97–7.02) | 0.44× (0.44–0.45) | 0.45× (0.44–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.51–0.56) | 0.47× (0.42–0.52) | 1.17× (1.12–1.22) | 0.83× (0.78–0.87) | 3.90× (3.75–4.07) | 0.25× (0.24–0.26) | 0.25× (0.24–0.27) | 0.39× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.50–0.54) | 0.47× (0.43–0.52) | 0.93× (0.90–0.96) | 0.78× (0.75–0.82) | 2.39× (2.32–2.47) | 0.15× (0.14–0.15) | 0.15× (0.14–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 656 | 1.53 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,236 | 1.57 | 1.02× (0.99–1.04) | 93% | 1.03× (1.01–1.04) | 1.06× (1.03–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 1,512 | 2.14 | 1.38× (1.35–1.42) | 59% | 1.26× (1.23–1.29) | 1.66× (1.63–1.69) |

**Best:** mibz2 at 4 threads (1,512 MB/s); lbzip2 at 4 threads (182 MB/s); pbz2 at 4 threads (277 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.24, lbzip2 1t 0.09, lbzip2 2t 0.36, lbzip2 4t 0.57, pbz2 1t 0.00, pbz2 2t 0.35, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 15%, mibz2 4t 17%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.30 | 0.02 | 0.07 | 0.139 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3241 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.4% |
| MTF + RLE2 | 1.58 | 18.5% |
| T-vector build | 1.51 | 17.7% |
| walk (the one each build uses) | 4.34 | 50.8% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.26 | 3.0% |
| **total** | 8.54 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.486 | 1.297 | (in its total) | 2.67× (2.66–2.68) |  |
| walk | 1.281 | 2.695 | (in its total) | 2.11× (2.10–2.11) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.047 | 0.053 | (in its total) | 1.14× (1.12–1.16) |  |
| inverse BWT, total | 1.814 | 4.045 | 3.244 | 2.23× (2.23–2.24) | 1.79× (1.79–1.80) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m47s ± 5m37s |
| 4 threads | 19m58s ± 2m49s |
| 4 threads, the sample's overlap gap as a fixed cost | 11m01s ± 1m35s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 11m01s ± 1m35s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 1.45 ns a byte of output at 4 threads (CPU, summed over them), 1.29 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3241.3 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

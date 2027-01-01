# CI evidence

Every merge that can change the decoder's speed is measured on GitHub's runners, on up to 4 threads of whichever CPU the run draws. This page says what those runs are and how to read them. For figures from physical hardware, see the [latest release](<https://lmmx.github.io/mibz2/pr-preview/pr-4252/benchmarks/index.md>) and the [release history](<https://lmmx.github.io/mibz2/pr-preview/pr-4252/benchmarks/history/index.md>), which come from one i9.

- [Merge by merge](<https://lmmx.github.io/mibz2/pr-preview/pr-4252/benchmarks/history/?view=ci>): each merge's own paired change, chained.
- [Absolute figures, one runner at a time](<https://lmmx.github.io/mibz2/pr-preview/pr-4252/benchmarks/history/#absolute-figures-one-runner-at-a-time>): master's own records.
- [Competitors on master's latest commit](<#competitors-on-ci>): every decoder in the same rounds.

## Competitors on CI

These are separate measurements of master's latest commit, on a shared 4-CPU virtual machine, at 1, 2 and 4 threads. They can't be read against the [i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4252/benchmarks/alternatives/#i9-competitors>).

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<#how-it-is-measured>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

**The three separate programs' times are up to 10 ms too long.** For lbzip2, indexed\_bzip2 and bz2ng, the harness stops its own thread sampler before it reads the clock. That always favours mibz2. It is small on Wikidata, but a large share of the time on the files that decode in tens of milliseconds.

The decoders are those [listed on the i9 comparison](<https://lmmx.github.io/mibz2/pr-preview/pr-4252/benchmarks/alternatives/#what-each-decoder-is>).

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`c83763d`](<https://github.com/lmmx/mibz2/commit/c83763d5afe365fd4de2025862cad387a7c0258f>) (2027-01-01).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/53201922779>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.11.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.182 s | 1,150 | 4.0 | 4.61× (4.49–4.73) | 11.24× (10.85–11.64) | 11.89× (11.47–12.32) | 13.40× (12.97–13.84) | 11.97× (11.56–12.40) | 12.34× (11.85–12.85) | 11.74× (11.28–12.23) | 3.54× (3.41–3.67) | 4.08× (3.94–4.23) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.106 s | 1,984 | 4.1 | 4.95× (4.66–5.25) | 10.86× (10.11–11.67) | 12.89× (12.45–13.34) | 12.82× (12.38–13.28) | 11.53× (11.24–11.83) | 21.84× (21.30–22.39) | 20.78× (20.25–21.33) | 6.27× (6.12–6.41) | 7.22× (6.97–7.48) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.080 s | 2,616 | 5.6 | 5.26× (5.13–5.40) | 8.20× (7.99–8.41) | 11.06× (10.44–11.71) | 10.16× (9.77–10.57) | 10.12× (9.92–10.32) | 28.43× (27.87–29.00) | 27.05× (26.50–27.62) | 8.16× (7.97–8.35) | 9.40× (9.18–9.62) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.012 s | 1,606 | 3.2 | 0.64× (0.63–0.65) | 4.07× (3.98–4.16) | 5.09× (4.98–5.20) | 4.16× (4.07–4.25) | 7.64× (7.06–8.27) | 3.14× (3.04–3.24) | 3.09× (3.03–3.16) | 1.12× (1.09–1.14) | 2.44× (2.39–2.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.014 s | 1,408 | 3.8 | 0.56× (0.47–0.67) | 2.88× (2.82–2.94) | 5.88× (5.75–6.01) | 3.71× (3.59–3.83) | 6.35× (6.18–6.53) | 2.77× (2.68–2.86) | 2.73× (2.67–2.78) | 0.98× (0.96–1.01) | 2.15× (2.11–2.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,316 | 3.9 | 0.49× (0.48–0.49) | 2.76× (2.66–2.86) | 5.54× (5.35–5.74) | 3.42× (3.36–3.48) | 6.17× (5.72–6.65) | 2.58× (2.53–2.64) | 2.54× (2.49–2.59) | 0.92× (0.90–0.94) | 2.01× (1.97–2.05) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.016 s | 1,233 | 4.0 | 3.37× (3.30–3.44) | 3.98× (3.77–4.21) | 4.91× (4.66–5.17) | 5.19× (5.04–5.34) | 6.25× (6.11–6.40) | 3.56× (3.23–3.92) | 2.91× (2.85–2.97) | 2.44× (2.37–2.51) | 3.80× (3.70–3.91) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.013 s | 1,519 | 5.8 | 2.21× (1.75–2.79) | 2.96× (2.38–3.69) | 3.99× (3.20–4.97) | 3.63× (2.93–4.49) | 5.44× (4.42–6.70) | 4.04× (3.22–5.07) | 3.31× (2.70–4.05) | 2.77× (2.25–3.41) | 4.32× (3.52–5.30) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.015 s | 1,281 | 11.8 | 1.80× (1.71–1.90) | 2.06× (2.01–2.11) | 2.98× (2.86–3.12) | 2.21× (2.13–2.30) | 4.52× (4.38–4.67) | 3.73× (3.39–4.10) | 3.05× (2.98–3.12) | 2.55× (2.50–2.61) | 3.98× (3.88–4.08) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.073 s | 110 | 42.0 | 1.53× (1.51–1.54) | 3.41× (3.34–3.48) | 3.11× (2.96–3.27) | 2.98× (2.95–3.02) | 3.33× (3.27–3.40) | 3.74× (3.69–3.80) | 3.81× (3.75–3.87) | 1.45× (1.43–1.47) | 1.68× (1.63–1.73) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.045 s | 177 | 47.4 | 1.44× (1.39–1.50) | 3.27× (3.15–3.40) | 3.00× (2.90–3.10) | 3.75× (3.56–3.94) | 3.50× (3.38–3.63) | 6.08× (5.90–6.26) | 6.19× (6.05–6.33) | 2.36× (2.29–2.42) | 2.73× (2.65–2.80) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.037 s | 219 | 62.4 | 1.54× (1.44–1.65) | 2.82× (2.76–2.88) | 2.81× (2.58–3.06) | 3.21× (3.14–3.29) | 3.54× (3.46–3.63) | 7.39× (7.24–7.55) | 7.53× (7.37–7.69) | 2.87× (2.81–2.93) | 3.32× (3.21–3.42) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.078 s | 123 | 37.6 | 1.55× (1.44–1.66) | 3.89× (3.64–4.16) | 3.23× (3.03–3.44) | 3.20× (3.00–3.40) | 3.59× (3.34–3.86) | 4.58× (4.26–4.91) | 4.95× (4.65–5.27) | 1.65× (1.54–1.77) | 1.91× (1.78–2.06) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.048 s | 202 | 42.4 | 1.53× (1.47–1.59) | 3.70× (3.55–3.86) | 3.13× (3.02–3.24) | 4.49× (4.08–4.95) | 3.85× (3.69–4.03) | 7.79× (7.60–7.98) | 8.43× (8.20–8.67) | 2.82× (2.74–2.90) | 3.25× (3.14–3.37) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.040 s | 240 | 57.6 | 1.57× (1.52–1.62) | 3.07× (2.87–3.30) | 2.88× (2.77–3.00) | 3.85× (3.73–3.98) | 3.60× (3.40–3.80) | 9.13× (8.79–9.49) | 9.88× (9.53–10.25) | 3.30× (3.19–3.42) | 3.82× (3.64–4.00) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,274 | 4.3 | 0.75× (0.74–0.76) | 3.98× (3.90–4.05) | 5.52× (5.41–5.63) | 3.81× (3.75–3.87) | 8.69× (8.44–8.94) | 2.83× (2.77–2.89) | 2.87× (2.81–2.93) | 1.18× (1.16–1.21) | 2.66× (2.61–2.71) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 1,026 | 5.5 | 0.51× (0.50–0.52) | 3.14× (3.08–3.20) | 5.41× (5.31–5.51) | 3.06× (3.01–3.11) | 6.77× (6.62–6.93) | 2.24× (2.19–2.28) | 2.27× (2.23–2.30) | 0.94× (0.91–0.97) | 2.10× (2.06–2.15) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.010 s | 966 | 5.6 | 0.49× (0.48–0.50) | 2.98× (2.94–3.03) | 5.03× (4.78–5.28) | 2.90× (2.86–2.94) | 6.42× (6.33–6.51) | 2.12× (2.09–2.14) | 2.15× (2.11–2.18) | 0.89× (0.86–0.91) | 1.99× (1.96–2.02) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.035 s | 451 | 10.4 | 2.30× (2.24–2.37) | 5.21× (5.01–5.42) | 5.67× (5.40–5.94) | 5.99× (5.71–6.28) | 6.11× (5.94–6.29) | 6.01× (5.81–6.21) | 5.87× (5.53–6.24) | 2.01× (1.91–2.11) | 2.34× (2.23–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.029 s | 542 | 15.4 | 1.69× (1.53–1.86) | 3.51× (3.27–3.77) | 4.20× (3.95–4.46) | 4.80× (4.33–5.31) | 4.75× (4.42–5.10) | 7.26× (6.83–7.72) | 7.10× (6.54–7.70) | 2.43× (2.27–2.60) | 2.83× (2.61–3.06) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.026 s | 611 | 24.2 | 1.54× (1.46–1.62) | 2.65× (2.49–2.83) | 3.70× (3.51–3.91) | 3.83× (3.67–3.99) | 4.54× (4.07–5.07) | 8.27× (7.89–8.66) | 8.08× (7.54–8.65) | 2.76× (2.61–2.92) | 3.22× (3.07–3.37) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.58× (4.46–4.70) | 11.12× (10.73–11.52) | 11.77× (11.36–12.19) | 13.29× (12.87–13.73) | 11.88× (11.47–12.30) | 12.24× (11.76–12.74) | 11.65× (11.19–12.13) | 3.52× (3.39–3.65) | 4.03× (3.89–4.17) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.58× (4.52–4.64) | 11.21× (10.80–11.64) | 11.93× (11.52–12.36) | 13.55× (13.29–13.82) | 11.65× (11.39–11.92) | 11.77× (11.57–11.98) | 11.21× (10.99–11.43) | 3.38× (3.32–3.45) | 3.87× (3.77–3.98) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.43× (5.26–5.61) | 9.85× (9.59–10.13) | 11.29× (10.69–11.92) | 12.30× (11.77–12.84) | 10.65× (10.40–10.91) | 8.83× (8.58–9.08) | 8.40× (8.21–8.61) | 2.54× (2.47–2.61) | 2.90× (2.83–2.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.67–0.69) | 3.36× (3.30–3.41) | 4.38× (4.28–4.47) | 3.79× (3.71–3.88) | 6.88× (6.35–7.45) | 2.89× (2.80–2.98) | 2.85× (2.79–2.92) | 1.10× (1.08–1.13) | 2.04× (1.98–2.11) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.61× (0.49–0.75) | 2.73× (2.67–2.79) | 4.86× (4.76–4.96) | 3.30× (3.20–3.40) | 5.54× (5.40–5.68) | 2.46× (2.39–2.53) | 2.43× (2.38–2.47) | 0.94× (0.92–0.96) | 1.74× (1.69–1.79) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.52) | 2.85× (2.80–2.90) | 4.73× (4.51–4.95) | 3.14× (3.10–3.19) | 5.53× (5.13–5.96) | 2.37× (2.32–2.41) | 2.34× (2.30–2.38) | 0.90× (0.88–0.92) | 1.68× (1.63–1.72) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.15× (3.08–3.22) | 3.56× (3.46–3.65) | 4.32× (4.15–4.50) | 4.82× (4.68–4.97) | 5.80× (5.67–5.93) | 3.35× (3.00–3.73) | 2.75× (2.69–2.80) | 2.32× (2.25–2.38) | 3.13× (3.07–3.19) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.17× (1.78–2.65) | 2.52× (2.08–3.06) | 2.98× (2.45–3.62) | 3.30× (2.71–4.02) | 3.85× (3.15–4.70) | 2.15× (1.72–2.68) | 1.76× (1.44–2.14) | 1.49× (1.22–1.82) | 2.01× (1.65–2.44) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.98× (1.88–2.08) | 1.77× (1.70–1.86) | 2.15× (2.07–2.24) | 2.12× (2.04–2.21) | 2.37× (2.27–2.48) | 1.16× (1.04–1.29) | 0.95× (0.90–1.00) | 0.80× (0.76–0.84) | 1.08× (1.03–1.14) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.50–1.53) | 3.28× (3.23–3.33) | 2.99× (2.85–3.14) | 2.94× (2.91–2.98) | 3.28× (3.22–3.35) | 3.68× (3.63–3.74) | 3.75× (3.69–3.81) | 1.44× (1.42–1.46) | 1.58× (1.55–1.62) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.38–1.44) | 3.11× (3.00–3.23) | 2.65× (2.59–2.71) | 3.49× (3.41–3.57) | 3.03× (2.96–3.09) | 3.28× (3.22–3.34) | 3.34× (3.30–3.38) | 1.28× (1.27–1.30) | 1.41× (1.38–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.65× (1.57–1.73) | 2.88× (2.82–2.95) | 2.46× (2.32–2.60) | 3.15× (3.09–3.22) | 2.95× (2.88–3.03) | 2.46× (2.39–2.54) | 2.50× (2.43–2.58) | 0.96× (0.94–0.99) | 1.06× (1.02–1.10) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.53× (1.42–1.66) | 3.75× (3.48–4.05) | 3.10× (2.87–3.34) | 3.14× (2.93–3.37) | 3.53× (3.26–3.82) | 4.49× (4.15–4.85) | 4.86× (4.52–5.21) | 1.64× (1.51–1.77) | 1.83× (1.69–1.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.47–1.54) | 3.56× (3.48–3.64) | 2.83× (2.77–2.89) | 3.96× (3.88–4.05) | 3.35× (3.26–3.45) | 4.09× (4.01–4.17) | 4.43× (4.33–4.53) | 1.49× (1.46–1.52) | 1.67× (1.62–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.73× (1.69–1.76) | 3.34× (3.13–3.57) | 2.47× (2.38–2.56) | 3.51× (3.39–3.64) | 3.17× (3.07–3.27) | 2.96× (2.88–3.04) | 3.20× (3.13–3.28) | 1.08× (1.05–1.11) | 1.21× (1.17–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.78–0.82) | 3.03× (2.99–3.08) | 3.95× (3.86–4.03) | 3.33× (3.27–3.39) | 7.40× (7.16–7.65) | 2.53× (2.46–2.59) | 2.56× (2.50–2.63) | 1.16× (1.13–1.18) | 1.79× (1.73–1.85) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.23× (2.18–2.29) | 3.90× (3.77–4.03) | 2.67× (2.63–2.72) | 5.62× (5.50–5.75) | 1.94× (1.90–1.98) | 1.96× (1.93–2.00) | 0.89× (0.86–0.91) | 1.37× (1.33–1.41) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.30× (2.25–2.35) | 3.73× (3.65–3.80) | 2.62× (2.59–2.66) | 5.53× (5.44–5.61) | 1.90× (1.87–1.93) | 1.93× (1.89–1.97) | 0.87× (0.85–0.89) | 1.35× (1.32–1.37) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.25× (2.19–2.31) | 4.87× (4.69–5.06) | 5.35× (5.12–5.59) | 5.78× (5.52–6.06) | 5.90× (5.74–6.06) | 5.80× (5.61–5.99) | 5.67× (5.34–6.01) | 1.97× (1.88–2.07) | 2.18× (2.09–2.28) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.68× (1.65–1.70) | 3.53× (3.43–3.63) | 3.84× (3.73–3.96) | 4.51× (4.38–4.65) | 4.17× (4.05–4.30) | 3.99× (3.88–4.10) | 3.90× (3.71–4.10) | 1.36× (1.30–1.42) | 1.50× (1.45–1.56) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.64× (1.62–1.66) | 2.69× (2.60–2.79) | 3.15× (3.07–3.24) | 3.45× (3.35–3.55) | 3.41× (3.19–3.65) | 2.51× (2.43–2.59) | 2.45× (2.33–2.59) | 0.85× (0.82–0.88) | 0.95× (0.92–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.52) | 0.54× (0.53–0.56) | 1.60× (1.59–1.60) | 1.30× (1.27–1.32) | 18.08× (18.02–18.15) | 0.45× (0.45–0.45) | 0.47× (0.47–0.48) | 0.71× (0.71–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 28 MB | 0.70× (0.69–0.71) | 1.10× (0.99–1.23) | 1.41× (1.39–1.43) | 1.22× (1.20–1.24) | 11.23× (11.10–11.36) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.43–0.44) | 0.22× (0.21–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.87) | 1.28× (1.03–1.60) | 1.50× (1.47–1.53) | 1.33× (1.30–1.36) | 8.78× (8.69–8.87) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.80× (4.79–4.82) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.24× (0.23–0.24) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.93× (0.93–0.94) | 4.75× (4.73–4.77) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.90–1.91) | 0.93× (0.92–0.93) | 4.74× (4.72–4.75) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.00× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.56× (0.56–0.57) | 2.16× (2.15–2.17) | 0.87× (0.87–0.88) | 10.20× (10.18–10.23) | 0.85× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 24 MB | 0.66× (0.64–0.69) | 0.61× (0.58–0.65) | 1.51× (1.47–1.56) | 0.79× (0.77–0.81) | 5.49× (5.33–5.65) | 0.46× (0.44–0.47) | 0.47× (0.45–0.49) | 0.51× (0.50–0.53) | 0.25× (0.24–0.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.66× (0.62–0.70) | 0.73× (0.68–0.78) | 1.17× (1.10–1.23) | 0.74× (0.70–0.78) | 3.43× (3.25–3.62) | 0.28× (0.26–0.29) | 0.28× (0.27–0.30) | 0.31× (0.29–0.33) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.19× (1.18–1.20) | 0.76× (0.76–0.77) | 5.29× (5.26–5.31) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.60) | 0.44× (0.41–0.48) | 1.03× (1.02–1.05) | 0.84× (0.81–0.87) | 3.59× (3.54–3.65) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.70× (0.68–0.71) | 0.48× (0.48–0.49) | 0.92× (0.92–0.93) | 0.89× (0.88–0.90) | 2.70× (2.69–2.72) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.26) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.85–0.87) | 5.33× (5.31–5.34) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.54× (0.52–0.55) | 0.43× (0.42–0.44) | 0.93× (0.91–0.95) | 0.81× (0.78–0.85) | 3.21× (3.14–3.28) | 0.21× (0.20–0.21) | 0.22× (0.21–0.22) | 0.32× (0.31–0.33) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.63× (0.62–0.65) | 0.49× (0.46–0.51) | 0.83× (0.82–0.84) | 0.88× (0.85–0.91) | 2.40× (2.37–2.44) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.27× (0.26–0.29) | 1.25× (1.25–1.26) | 0.91× (0.91–0.92) | 6.28× (6.27–6.30) | 0.43× (0.43–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.80× (1.80–1.81) | 0.90× (0.90–0.91) | 6.01× (5.99–6.03) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.80× (1.80–1.81) | 0.90× (0.90–0.91) | 6.01× (5.99–6.02) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.50× (1.50–1.51) | 0.74× (0.74–0.75) | 6.99× (6.97–7.01) | 0.44× (0.43–0.45) | 0.47× (0.46–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.49–0.54) | 0.46× (0.42–0.50) | 1.14× (1.08–1.20) | 0.78× (0.74–0.83) | 3.78× (3.62–3.94) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.37× (0.36–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.47× (0.42–0.53) | 0.93× (0.91–0.96) | 0.78× (0.75–0.81) | 2.39× (2.33–2.44) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 1,150 | 0.88 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,984 | 0.92 | 1.04× (1.01–1.07) | 88% | 1.05× (1.01–1.09) | 1.04× (1.01–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 2,616 | 1.24 | 1.39× (1.34–1.43) | 58% | 1.23× (1.20–1.26) | 1.65× (1.59–1.70) |

**Best:** mibz2 at 4 threads (2,616 MB/s); lbzip2 at 4 threads (320 MB/s); pbz2 at 4 threads (498 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.97, mibz2 4t 1.17, lbzip2 1t 0.07, lbzip2 2t 0.38, lbzip2 4t 0.40, pbz2 1t 0.00, pbz2 2t 0.47, pbz2 4t 0.57. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 16%, mibz2 4t 23%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.17 | 0.01 | 0.06 | 0.080 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4516 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 35.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.68 | 10.0% |
| MTF + RLE2 | 1.50 | 22.0% |
| T-vector build | 1.33 | 19.6% |
| walk (the one each build uses) | 2.97 | 43.7% |
| of which: segment assembly | 0.12 | 1.8% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.26 | 3.8% |
| **total** | 6.81 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.289 | 0.694 | (in its total) | 2.42× (2.38–2.46) |  |
| walk | 0.619 | 1.553 | (in its total) | 2.54× (2.48–2.59) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.029 | 0.031 | (in its total) | 1.07× (1.02–1.13) |  |
| inverse BWT, total | 0.937 | 2.278 | 1.288 | 2.45× (2.40–2.50) | 1.37× (1.36–1.39) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 27m00s ± 3m19s |
| 4 threads | 11m43s ± 1m40s |
| 4 threads, the sample's overlap gap as a fixed cost | 5m51s ± 51.6s |
| the scanner alone (its serial part) | 4m22s ± 0.00s |
| the workers alone, over 4 | 5m51s ± 51.6s |

At 4 threads the workers bound it. Per byte: the scanner 2.5 ns a byte of bz2, the workers 0.77 ns a byte of output at 4 threads (CPU, summed over them), 0.74 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4515.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261220.41.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.11.0 (bench/report.py), 10 rounds, threads 1, 2, 4

## What runs when

| event | arms | result |
| --- | --- | --- |
| a pull request that touches the decoder, the harness, the corpora or the bench | its head and its base (the merge base with master), both built on the runner | one comment on the pull request, edited in place on every push |
| a push to master | mibz2 and its [competitors](<#competitors-on-ci>) | the commit's result on the `bench-results` branch, and these pages |
| the Actions tab | either: a base commit given, as a pull request; none, as master | the run's summary, not recorded |

Pull requests never run the alternatives: their runs are the head against the base only. The alternatives that are Rust crates with dependencies of their own (fbz, the `lbzip2` crate, libbz2-rs) are built into a second build of the harness, `bench/alternatives`, so the crate's own dev-dependencies stay as they are.

Only master's commits are recorded. A pull request's runs, and experiments that did not land, are not recorded or shown here; experiments are written up in the [journals](<https://lmmx.github.io/mibz2/pr-preview/pr-4252/background/journals/index.md>).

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

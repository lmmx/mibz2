# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1695/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

| decoder | what runs | threads |
| --- | --- | --- |
| pbz2 | Soof Golan's Rust decoder: `DecoderReader`, or `ParallelDecoder::with_threads` | block-parallel |
| lbzip2 | the C program: `lbzip2 -dc -n T`, read through a pipe | block-parallel |
| indexed\_bzip2 | C++, from Python: `IndexedBzip2File(path, parallelization=T)` (`bench/ib.py`; the interpreter's start left out) | block-parallel |
| fbz | Answer.AI's Rust decoder: `fbz::Reader`, `threads: T` | block-parallel |
| lbzip2-rs | the `lbzip2` crate (pure Rust): `StreamingBz2Read`, on the CPUs it may run on (it takes no thread count) | block-parallel |
| libbzip2 | the reference C library, 1.0.8: the `bzip2` crate's bundled source, `MultiBzDecoder` (as `bzip2 -dc` and Python's `bz2` decode) | single-threaded |
| libbz2-rs | libbz2-rs-sys, the pure-Rust port of libbzip2, through the `bzip2` crate 0.6 | single-threaded |
| bz2ngrs | Softleif's safe-Rust port of bz2-ng, at a pinned commit: `DecompressReader` | single-threaded (one thread a stream) |
| bz2ng | bz2-ng's C, at a pinned commit: its `bzip2 -dc`, read through a pipe (the reference bz2ngrs ports) | single-threaded |

**Single-threaded decoders run at 1 thread only.** libbzip2, libbz2-rs, bz2ngrs and bz2ng have no thread count, so they never decode on 4 threads. At 4 threads, their figures are their 1-thread runs against mibz2's at 4 threads: in the chart, hollow points with dashed whiskers, under "single-threaded (1 thread)"; in the tables, marked ¹.

**mibz2's inverse BWT against bz2ngrs's and libsais's.** Below the decoders' tables, the kernels run on the same Wikidata blocks, with the build, the walk and the output's assembly timed apart where a kernel allows it. libsais 2.12.1 (Ilya Grebnov) is the fastest inverse BWT measured here. It is a library of BWT algorithms, not a bzip2 decoder, so it appears in that table only, never in the chart. Its build and walk happen inside one call, so it shows a total. bz2ngrs and mibz2 store the same successor link in each 32-bit entry, but a different byte beside it: bz2ngrs the row's first-column byte, mibz2 its last-column byte (lbzip2's packing). The table says which phase a whole-decoder difference comes from ([the study](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-29-bz2ngrs.md>)).

Not included: `bzip2 -dc` and Python's `bz2` module, which are libbzip2 itself (its arm stands for them); and bz2k, mibz2's own prototype, which it replaced.

The latest record: [`325e955`](<https://github.com/lmmx/mibz2/commit/325e9558cef91ca2f16d71c52b1038918daf7df4>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46322580768>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.378 s | 554 | 6.7 | 3.25× (3.22–3.28) | 7.55× (7.46–7.64) | 7.84× (7.73–7.94) | 8.96× (8.80–9.12) | 7.86× (7.68–8.05) | 8.30× (8.07–8.54) | 7.98× (7.73–8.23) | 2.44× (2.36–2.52) | 2.66× (2.63–2.69) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.219 s | 959 | 7.3 | 3.34× (3.21–3.48) | 6.86× (6.63–7.09) | 8.06× (7.82–8.30) | 8.27× (8.02–8.52) | 7.41× (7.09–7.73) | 14.31× (13.81–14.83) | 13.75× (13.28–14.24) | 4.20× (4.05–4.37) | 4.59× (4.41–4.77) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.183 s | 1,148 | 11.7 | 3.41× (3.26–3.57) | 5.03× (4.73–5.35) | 6.36× (6.08–6.65) | 6.04× (5.79–6.30) | 6.03× (5.70–6.38) | 17.00× (16.22–17.82) | 16.34× (15.55–17.16) | 4.99× (4.74–5.26) | 5.45× (5.19–5.72) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,205 | 3.4 | 0.62× (0.62–0.63) | 3.68× (3.63–3.74) | 4.96× (4.83–5.08) | 3.87× (3.81–3.92) | 6.66× (6.51–6.81) | 2.86× (2.82–2.90) | 2.86× (2.82–2.91) | 1.07× (1.04–1.11) | 2.13× (1.90–2.38) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.020 s | 998 | 4.2 | 0.48× (0.47–0.49) | 2.57× (2.52–2.62) | 5.14× (5.05–5.24) | 3.25× (3.19–3.31) | 5.47× (5.39–5.57) | 2.38× (2.34–2.43) | 2.39× (2.34–2.43) | 0.90× (0.86–0.93) | 1.78× (1.59–1.98) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.020 s | 985 | 4.2 | 0.51× (0.46–0.57) | 2.55× (2.50–2.61) | 5.18× (4.97–5.40) | 3.21× (3.15–3.28) | 5.62× (5.27–6.00) | 2.36× (2.31–2.41) | 2.36× (2.32–2.41) | 0.89× (0.85–0.93) | 1.76× (1.59–1.94) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 818 | 4.8 | 2.99× (2.96–3.02) | 3.40× (3.37–3.44) | 4.30× (4.24–4.36) | 4.60× (4.47–4.74) | 5.03× (4.97–5.10) | 3.07× (3.04–3.11) | 2.52× (2.50–2.55) | 2.34× (2.31–2.37) | 3.40× (3.37–3.43) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,167 | 6.4 | 2.38× (2.28–2.49) | 3.02× (2.87–3.17) | 4.77× (4.43–5.14) | 3.77× (3.58–3.98) | 5.50× (5.27–5.73) | 4.32× (4.12–4.54) | 3.55× (3.38–3.72) | 3.29× (3.15–3.43) | 4.78× (4.56–5.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,037 | 12.4 | 2.06× (1.93–2.19) | 2.09× (1.94–2.26) | 3.31× (3.12–3.51) | 2.35× (2.20–2.51) | 4.38× (4.17–4.59) | 3.86× (3.70–4.03) | 3.17× (3.03–3.31) | 2.93× (2.80–3.08) | 4.27× (4.10–4.45) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.102 s | 79 | 47.8 | 1.54× (1.48–1.60) | 2.89× (2.84–2.94) | 2.63× (2.56–2.71) | 2.73× (2.69–2.78) | 3.04× (2.98–3.09) | 3.25× (3.19–3.31) | 3.44× (3.38–3.50) | 1.37× (1.35–1.39) | 1.56× (1.51–1.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 133 | 53.2 | 1.48× (1.45–1.51) | 2.81× (2.74–2.89) | 2.70× (2.65–2.76) | 3.51× (3.43–3.59) | 3.29× (3.20–3.38) | 5.47× (5.36–5.57) | 5.78× (5.68–5.89) | 2.30× (2.25–2.35) | 2.62× (2.57–2.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 69.7 | 1.52× (1.49–1.55) | 2.50× (2.40–2.60) | 2.54× (2.42–2.66) | 3.19× (3.06–3.33) | 3.33× (3.26–3.40) | 6.72× (6.63–6.82) | 7.11× (7.02–7.21) | 2.83× (2.79–2.88) | 3.22× (3.15–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 87 | 43.1 | 1.68× (1.67–1.69) | 3.32× (3.29–3.36) | 2.88× (2.83–2.93) | 3.03× (3.02–3.05) | 3.38× (3.34–3.41) | 4.02× (3.99–4.05) | 4.46× (4.43–4.48) | 1.70× (1.67–1.74) | 2.00× (1.97–2.02) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 48.8 | 1.50× (1.46–1.54) | 3.03× (2.96–3.11) | 2.79× (2.68–2.91) | 3.85× (3.78–3.92) | 3.38× (3.26–3.51) | 6.54× (6.42–6.66) | 7.24× (7.10–7.38) | 2.77× (2.71–2.83) | 3.24× (3.17–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 176 | 66.5 | 1.64× (1.60–1.69) | 2.57× (2.49–2.64) | 2.67× (2.57–2.76) | 3.46× (3.39–3.53) | 3.29× (3.22–3.35) | 8.01× (7.84–8.18) | 8.87× (8.70–9.05) | 3.39× (3.34–3.45) | 3.97× (3.91–4.04) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 976 | 4.5 | 0.73× (0.72–0.73) | 4.00× (3.97–4.03) | 5.01× (4.97–5.05) | 3.62× (3.59–3.64) | 7.82× (7.68–7.96) | 2.64× (2.62–2.66) | 2.69× (2.67–2.72) | 1.12× (1.10–1.13) | 2.01× (1.99–2.03) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 763 | 5.8 | 0.49× (0.48–0.50) | 2.34× (2.29–2.39) | 4.70× (4.61–4.80) | 2.83× (2.77–2.88) | 6.11× (5.96–6.26) | 2.05× (2.01–2.09) | 2.09× (2.06–2.13) | 0.87× (0.85–0.88) | 1.56× (1.53–1.59) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 741 | 5.8 | 0.49× (0.48–0.49) | 2.31× (2.28–2.34) | 4.62× (4.56–4.68) | 2.78× (2.74–2.82) | 5.96× (5.87–6.05) | 2.02× (1.99–2.04) | 2.06× (2.03–2.08) | 0.85× (0.84–0.86) | 1.53× (1.52–1.55) | yes |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 1 | 0.052 s | 300 | 12.7 | 2.13× (2.12–2.14) | 4.35× (4.28–4.41) | 4.85× (4.78–4.91) | 5.11× (5.08–5.15) | 5.27× (5.23–5.31) | 5.07× (5.02–5.13) | 5.21× (5.16–5.26) | 1.82× (1.72–1.92) | 2.09× (2.04–2.14) | yes |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 2 | 0.037 s | 424 | 16.7 | 1.68× (1.62–1.74) | 3.40× (3.19–3.63) | 4.18× (4.03–4.33) | 4.66× (4.45–4.88) | 4.63× (4.50–4.76) | 7.04× (6.82–7.27) | 7.23× (6.98–7.48) | 2.52× (2.37–2.69) | 2.90× (2.76–3.04) | yes |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 4 | 0.033 s | 478 | 26.4 | 1.64× (1.57–1.71) | 2.66× (2.52–2.80) | 3.63× (3.37–3.91) | 3.88× (3.68–4.09) | 4.14× (3.99–4.29) | 7.96× (7.72–8.20) | 8.17× (7.91–8.43) | 2.85× (2.67–3.04) | 3.27× (3.15–3.40) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.24× (3.20–3.27) | 7.50× (7.41–7.60) | 7.79× (7.68–7.90) | 8.92× (8.76–9.08) | 7.83× (7.64–8.02) | 8.26× (8.03–8.50) | 7.94× (7.69–8.19) | 2.43× (2.35–2.51) | 2.64× (2.61–2.67) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.15× (3.04–3.27) | 7.06× (6.85–7.26) | 7.44× (7.20–7.70) | 8.56× (8.38–8.75) | 7.33× (7.02–7.65) | 7.51× (7.28–7.75) | 7.22× (6.99–7.45) | 2.21× (2.13–2.29) | 2.40× (2.34–2.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.19× (3.06–3.32) | 5.31× (5.00–5.64) | 5.89× (5.59–6.21) | 6.37× (6.10–6.66) | 5.61× (5.32–5.92) | 4.61× (4.40–4.83) | 4.43× (4.22–4.66) | 1.36× (1.29–1.43) | 1.47× (1.40–1.55) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.66× (0.65–0.66) | 3.11× (3.06–3.16) | 4.34× (4.15–4.54) | 3.59× (3.54–3.64) | 6.11× (5.97–6.24) | 2.68× (2.64–2.72) | 2.68× (2.64–2.72) | 1.07× (1.03–1.10) | 1.78× (1.71–1.85) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.52× (0.51–0.53) | 2.45× (2.41–2.49) | 4.48× (4.42–4.53) | 2.97× (2.93–3.02) | 4.93× (4.85–5.00) | 2.19× (2.15–2.22) | 2.19× (2.15–2.23) | 0.87× (0.84–0.90) | 1.45× (1.40–1.51) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.48–0.61) | 2.71× (2.65–2.77) | 4.55× (4.39–4.72) | 2.99× (2.93–3.06) | 5.13× (4.81–5.48) | 2.21× (2.16–2.25) | 2.21× (2.17–2.25) | 0.88× (0.84–0.91) | 1.47× (1.42–1.51) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.85× (2.83–2.88) | 3.14× (3.10–3.19) | 3.80× (3.70–3.91) | 4.35× (4.24–4.46) | 4.75× (4.69–4.81) | 2.93× (2.90–2.96) | 2.41× (2.39–2.44) | 2.24× (2.22–2.27) | 2.93× (2.91–2.96) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.30–2.43) | 2.59× (2.52–2.66) | 3.50× (3.41–3.59) | 3.46× (3.36–3.57) | 3.79× (3.69–3.90) | 2.23× (2.17–2.29) | 1.84× (1.79–1.89) | 1.71× (1.66–1.75) | 2.23× (2.17–2.30) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.22× (2.12–2.32) | 1.84× (1.75–1.94) | 2.42× (2.34–2.51) | 2.23× (2.14–2.32) | 2.27× (2.19–2.35) | 1.16× (1.11–1.21) | 0.96× (0.92–1.00) | 0.89× (0.85–0.92) | 1.16× (1.11–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.47–1.59) | 2.79× (2.74–2.84) | 2.57× (2.51–2.63) | 2.70× (2.66–2.75) | 3.00× (2.95–3.06) | 3.21× (3.16–3.27) | 3.40× (3.34–3.46) | 1.36× (1.34–1.39) | 1.49× (1.46–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.41–1.46) | 2.67× (2.64–2.69) | 2.38× (2.35–2.40) | 3.23× (3.20–3.25) | 2.80× (2.76–2.85) | 2.90× (2.88–2.92) | 3.07× (3.05–3.09) | 1.23× (1.22–1.24) | 1.35× (1.33–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.64–1.69) | 2.63× (2.52–2.74) | 2.21× (2.16–2.25) | 3.04× (2.91–3.18) | 2.82× (2.77–2.88) | 2.22× (2.19–2.26) | 2.35× (2.31–2.40) | 0.94× (0.93–0.96) | 1.03× (1.01–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.67× (1.66–1.67) | 3.25× (3.22–3.28) | 2.82× (2.78–2.85) | 3.00× (2.98–3.01) | 3.34× (3.30–3.38) | 3.97× (3.95–4.00) | 4.40× (4.38–4.42) | 1.69× (1.66–1.73) | 1.93× (1.92–1.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.56) | 3.02× (2.99–3.06) | 2.61× (2.52–2.69) | 3.63× (3.60–3.66) | 3.05× (2.96–3.14) | 3.50× (3.46–3.55) | 3.88× (3.85–3.91) | 1.49× (1.46–1.53) | 1.70× (1.68–1.73) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.79× (1.74–1.84) | 2.83× (2.75–2.91) | 2.32× (2.22–2.41) | 3.24× (3.19–3.29) | 2.95× (2.90–3.00) | 2.59× (2.54–2.64) | 2.87× (2.81–2.92) | 1.10× (1.08–1.13) | 1.26× (1.24–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.76× (0.76–0.77) | 2.80× (2.76–2.83) | 3.90× (3.85–3.94) | 3.23× (3.21–3.25) | 6.82× (6.71–6.92) | 2.40× (2.38–2.41) | 2.44× (2.43–2.46) | 1.09× (1.08–1.11) | 1.55× (1.54–1.56) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.55) | 2.07× (2.04–2.10) | 3.80× (3.76–3.84) | 2.54× (2.50–2.58) | 5.24× (5.14–5.34) | 1.82× (1.80–1.85) | 1.86× (1.83–1.89) | 0.83× (0.82–0.84) | 1.18× (1.16–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.52–0.53) | 2.29× (2.28–2.31) | 3.74× (3.70–3.79) | 2.56× (2.53–2.60) | 5.26× (5.19–5.34) | 1.85× (1.82–1.87) | 1.88× (1.86–1.90) | 0.84× (0.83–0.86) | 1.20× (1.18–1.21) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 1 | 2.09× (2.08–2.11) | 4.15× (4.12–4.18) | 4.64× (4.57–4.72) | 4.98× (4.95–5.02) | 5.13× (5.09–5.17) | 4.94× (4.89–4.99) | 5.07× (5.02–5.12) | 1.79× (1.69–1.89) | 1.92× (1.90–1.94) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 2 | 1.71× (1.69–1.72) | 3.35× (3.29–3.42) | 3.75× (3.71–3.79) | 4.37× (4.33–4.40) | 4.03× (3.99–4.06) | 3.76× (3.72–3.80) | 3.86× (3.82–3.91) | 1.36× (1.29–1.44) | 1.46× (1.43–1.49) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 4 | 1.76× (1.73–1.79) | 2.67× (2.59–2.74) | 3.15× (2.99–3.31) | 3.36× (3.29–3.43) | 3.17× (3.09–3.25) | 2.37× (2.33–2.41) | 2.43× (2.40–2.47) | 0.86× (0.81–0.91) | 0.92× (0.91–0.94) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.36) | 1.01× (1.01–1.01) | 0.82× (0.81–0.83) | 11.44× (11.42–11.47) | 0.27× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.49× (0.43–0.55) | 0.70× (0.68–0.72) | 0.58× (0.57–0.60) | 5.54× (5.43–5.66) | 0.13× (0.13–0.13) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.35–0.39) | 0.50× (0.45–0.55) | 0.65× (0.63–0.68) | 0.58× (0.55–0.61) | 3.83× (3.67–4.00) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.18× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.59) | 2.24× (2.23–2.25) | 0.88× (0.87–0.89) | 10.58× (10.52–10.63) | 0.86× (0.86–0.87) | 0.91× (0.90–0.91) | 0.99× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.70–0.72) | 0.67× (0.62–0.73) | 1.68× (1.65–1.71) | 0.84× (0.82–0.86) | 6.08× (5.97–6.19) | 0.50× (0.49–0.50) | 0.52× (0.51–0.53) | 0.56× (0.55–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.64–0.72) | 0.73× (0.68–0.79) | 1.22× (1.15–1.29) | 0.74× (0.71–0.78) | 3.55× (3.37–3.75) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.74) | 5.14× (5.13–5.16) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.50× (0.48–0.52) | 0.38× (0.35–0.41) | 0.90× (0.87–0.92) | 0.72× (0.70–0.74) | 3.09× (3.01–3.18) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.65× (0.63–0.66) | 0.46× (0.45–0.47) | 0.87× (0.85–0.88) | 0.82× (0.81–0.84) | 2.54× (2.51–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.19× (5.17–5.20) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.49) | 0.37× (0.34–0.40) | 0.83× (0.80–0.87) | 0.71× (0.67–0.74) | 2.86× (2.74–2.99) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.59–0.62) | 0.49× (0.46–0.52) | 0.80× (0.79–0.81) | 0.84× (0.82–0.86) | 2.29× (2.27–2.32) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.28× (0.26–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.41× (6.38–6.43) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.24× (0.23–0.24) | 1.86× (1.86–1.87) | 0.90× (0.89–0.90) | 6.17× (6.16–6.19) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.24) | 1.85× (1.84–1.86) | 0.89× (0.89–0.90) | 6.14× (6.12–6.16) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.74× (0.74–0.74) | 7.09× (7.07–7.10) | 0.43× (0.42–0.43) | 0.46× (0.46–0.47) | 0.69× (0.69–0.69) | 0.34× (0.33–0.34) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 2 | 36 MB | 0.47× (0.45–0.48) | 0.42× (0.39–0.45) | 1.05× (1.02–1.08) | 0.71× (0.69–0.74) | 3.51× (3.40–3.62) | 0.21× (0.20–0.22) | 0.23× (0.22–0.24) | 0.34× (0.33–0.35) | 0.17× (0.16–0.17) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 4 | 56 MB | 0.49× (0.48–0.50) | 0.44× (0.40–0.48) | 0.91× (0.89–0.93) | 0.75× (0.74–0.77) | 2.31× (2.27–2.36) | 0.13× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 554 | 1.81 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 959 | 1.98 | 1.10× (1.07–1.13) | 86% | 1.03× (1.00–1.07) | 1.07× (1.03–1.11) |
| 4: all 4 CPUs, sharing SMT siblings | 1,148 | 3.16 | 1.79× (1.71–1.88) | 51% | 1.27× (1.21–1.33) | 1.76× (1.72–1.81) |

**Best:** mibz2 at 4 threads (1,148 MB/s); lbzip2 at 4 threads (230 MB/s); pbz2 at 4 threads (336 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.98, lbzip2 1t 0.07, lbzip2 2t 0.23, lbzip2 4t 0.35, pbz2 1t 0.00, pbz2 2t 0.36, pbz2 4t 0.49. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 11%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.53 | 0.02 | 0.08 | 0.183 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 58.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.5% |
| MTF + RLE2 | 1.49 | 17.3% |
| T-vector build | 1.53 | 17.7% |
| walk (the one each build uses) | 4.42 | 51.2% |
| of which: segment assembly | 0.20 | 2.3% |
| RLE1 | 0.20 | 2.3% |
| CRC | 0.26 | 3.0% |
| **total** | 8.63 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.392 | 1.068 | (in its total) | 2.71× (2.68–2.74) |  |
| walk | 1.107 | 2.078 | (in its total) | 1.87× (1.83–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.051 | (in its total) | 1.07× (1.03–1.12) |  |
| inverse BWT, total | 1.547 | 3.196 | 1.893 | 2.06× (2.02–2.10) | 1.22× (1.19–1.24) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 55m13s ± 6m43s |
| 4 threads | 27m01s ± 4m01s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m34s ± 2m55s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 19m34s ± 2m55s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 2.57 ns a byte of output at 4 threads (CPU, summed over them), 1.57 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,363,547 | 15,765,326 | \`b075f48687177fb5…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

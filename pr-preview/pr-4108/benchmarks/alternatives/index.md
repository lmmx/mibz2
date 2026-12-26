# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4108/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`ca0676b`](<https://github.com/lmmx/mibz2/commit/ca0676bb8ab6a9948fd96c63f4680f671d0d1120>) (2026-12-26).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51968402597>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.315 s | 666 | 4.3 | 5.00× (4.95–5.05) | 11.47× (11.40–11.54) | 11.86× (11.74–11.98) | 13.48× (13.37–13.58) | 11.79× (11.71–11.87) | 12.41× (12.32–12.51) | 11.70× (11.62–11.78) | 3.68× (3.65–3.71) | 4.11× (4.08–4.13) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.175 s | 1,196 | 4.5 | 5.01× (4.85–5.17) | 10.81× (10.43–11.20) | 12.21× (11.77–12.67) | 12.98× (12.56–13.41) | 11.32× (10.98–11.67) | 22.41× (21.74–23.09) | 21.12× (20.47–21.80) | 6.64× (6.44–6.85) | 7.41× (7.18–7.66) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.135 s | 1,552 | 6.0 | 5.50× (5.37–5.62) | 8.22× (8.02–8.43) | 9.97× (9.77–10.17) | 10.16× (9.91–10.42) | 9.78× (9.58–9.99) | 29.12× (28.58–29.68) | 27.46× (26.93–27.99) | 8.63× (8.47–8.79) | 9.63× (9.44–9.83) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,099 | 2.9 | 0.73× (0.72–0.74) | 4.32× (4.13–4.53) | 5.48× (5.43–5.53) | 4.48× (4.44–4.52) | 7.48× (7.38–7.59) | 3.36× (3.33–3.40) | 3.37× (3.34–3.40) | 1.18× (1.17–1.19) | 2.25× (2.23–2.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 941 | 3.5 | 0.59× (0.58–0.59) | 2.90× (2.87–2.93) | 6.06× (5.93–6.19) | 3.86× (3.82–3.90) | 6.36× (6.28–6.44) | 2.88× (2.85–2.91) | 2.89× (2.85–2.92) | 1.01× (0.99–1.03) | 1.93× (1.91–1.95) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 899 | 3.6 | 0.57× (0.55–0.60) | 2.77× (2.73–2.80) | 5.54× (5.37–5.71) | 3.66× (3.60–3.71) | 6.10× (5.99–6.22) | 2.74× (2.70–2.77) | 2.74× (2.70–2.78) | 0.96× (0.94–0.98) | 1.83× (1.81–1.86) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 660 | 4.6 | 3.12× (3.10–3.14) | 3.45× (3.43–3.47) | 4.24× (4.04–4.46) | 4.72× (4.69–4.76) | 5.06× (5.03–5.09) | 3.21× (3.19–3.24) | 2.61× (2.60–2.63) | 2.40× (2.39–2.42) | 3.43× (3.41–3.46) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.020 s | 958 | 6.1 | 2.48× (2.32–2.65) | 2.96× (2.81–3.11) | 4.58× (4.29–4.90) | 3.95× (3.64–4.30) | 5.47× (5.19–5.77) | 4.56× (4.34–4.79) | 3.71× (3.52–3.90) | 3.41× (3.24–3.58) | 4.87× (4.63–5.13) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 841 | 11.9 | 2.07× (1.96–2.19) | 1.93× (1.76–2.12) | 3.18× (2.98–3.39) | 2.41× (2.22–2.62) | 4.37× (4.17–4.58) | 4.05× (3.86–4.25) | 3.29× (3.13–3.47) | 3.03× (2.87–3.19) | 4.33× (4.11–4.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.126 s | 64 | 45.9 | 1.57× (1.56–1.58) | 2.95× (2.92–2.98) | 2.69× (2.64–2.75) | 2.74× (2.72–2.76) | 3.08× (3.06–3.11) | 3.39× (3.36–3.42) | 3.38× (3.36–3.40) | 1.41× (1.40–1.42) | 1.61× (1.60–1.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.075 s | 107 | 49.9 | 1.54× (1.46–1.62) | 2.88× (2.85–2.91) | 2.63× (2.56–2.70) | 3.67× (3.46–3.88) | 3.30× (3.19–3.40) | 5.70× (5.61–5.79) | 5.68× (5.59–5.78) | 2.38× (2.33–2.42) | 2.71× (2.67–2.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.061 s | 132 | 66.2 | 1.62× (1.52–1.74) | 2.55× (2.46–2.63) | 2.48× (2.41–2.55) | 3.11× (3.01–3.22) | 3.35× (3.26–3.44) | 7.07× (6.88–7.26) | 7.05× (6.88–7.23) | 2.95× (2.87–3.02) | 3.37× (3.28–3.45) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.137 s | 70 | 41.7 | 1.64× (1.53–1.77) | 3.28× (3.04–3.54) | 2.80× (2.59–3.03) | 3.00× (2.78–3.24) | 3.39× (3.12–3.69) | 3.99× (3.70–4.30) | 4.19× (3.89–4.52) | 1.63× (1.51–1.75) | 1.93× (1.79–2.08) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 122 | 45.3 | 1.62× (1.59–1.66) | 3.28× (3.15–3.42) | 2.94× (2.87–3.02) | 4.33× (4.06–4.63) | 3.63× (3.57–3.70) | 7.17× (7.03–7.32) | 7.53× (7.40–7.67) | 2.92× (2.86–2.99) | 3.47× (3.40–3.53) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 63.2 | 1.68× (1.60–1.77) | 2.64× (2.52–2.76) | 2.59× (2.44–2.75) | 3.60× (3.45–3.75) | 3.38× (3.21–3.55) | 8.31× (7.97–8.67) | 8.73× (8.36–9.11) | 3.38× (3.24–3.54) | 4.02× (3.86–4.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 866 | 3.9 | 0.82× (0.82–0.83) | 3.57× (3.52–3.61) | 5.14× (5.08–5.20) | 4.07× (4.03–4.11) | 8.52× (8.41–8.63) | 3.01× (2.98–3.04) | 3.05× (3.02–3.09) | 1.20× (1.19–1.21) | 2.67× (2.64–2.70) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 678 | 5.1 | 0.56× (0.55–0.57) | 2.86× (2.70–3.02) | 4.93× (4.75–5.12) | 3.18× (3.13–3.24) | 6.73× (6.60–6.87) | 2.35× (2.31–2.40) | 2.39× (2.35–2.43) | 0.94× (0.92–0.95) | 2.09× (2.05–2.13) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 645 | 5.2 | 0.54× (0.53–0.55) | 2.68× (2.66–2.71) | 4.59× (4.45–4.74) | 3.06× (3.04–3.09) | 6.41× (6.31–6.51) | 2.25× (2.22–2.28) | 2.28× (2.26–2.30) | 0.90× (0.89–0.91) | 2.00× (1.98–2.02) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.061 s | 260 | 11.4 | 2.39× (2.38–2.40) | 4.86× (4.83–4.90) | 5.32× (5.26–5.37) | 5.73× (5.69–5.76) | 5.77× (5.74–5.80) | 5.65× (5.59–5.71) | 5.51× (5.47–5.55) | 1.95× (1.93–1.96) | 2.24× (2.17–2.30) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.044 s | 362 | 15.3 | 1.85× (1.81–1.90) | 3.77× (3.66–3.88) | 4.54× (4.43–4.65) | 5.09× (4.94–5.24) | 5.02× (4.95–5.10) | 7.85× (7.76–7.94) | 7.66× (7.55–7.76) | 2.70× (2.67–2.74) | 3.11× (3.03–3.19) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 395 | 24.1 | 1.77× (1.72–1.81) | 2.70× (2.62–2.77) | 3.68× (3.57–3.80) | 4.09× (3.84–4.37) | 4.31× (4.18–4.43) | 8.63× (8.39–8.88) | 8.41× (8.18–8.65) | 2.97× (2.89–3.05) | 3.41× (3.27–3.57) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.97× (4.92–5.02) | 11.39× (11.31–11.46) | 11.77× (11.65–11.89) | 13.39× (13.28–13.50) | 11.72× (11.64–11.80) | 12.34× (12.24–12.43) | 11.63× (11.55–11.71) | 3.66× (3.64–3.69) | 4.07× (4.05–4.10) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.93× (4.83–5.04) | 11.19× (10.96–11.43) | 11.73× (11.49–11.97) | 13.65× (13.36–13.96) | 11.39× (11.14–11.64) | 11.92× (11.68–12.18) | 11.24× (10.99–11.50) | 3.54× (3.46–3.62) | 3.94× (3.84–4.03) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.89× (5.79–5.98) | 9.77× (9.56–9.98) | 10.59× (10.35–10.83) | 11.98× (11.86–12.11) | 10.21× (10.06–10.37) | 8.86× (8.75–8.98) | 8.36× (8.25–8.47) | 2.63× (2.59–2.67) | 2.92× (2.88–2.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.75× (0.75–0.76) | 3.64× (3.61–3.68) | 4.79× (4.76–4.82) | 4.12× (4.09–4.16) | 6.82× (6.74–6.90) | 3.12× (3.10–3.15) | 3.12× (3.11–3.14) | 1.16× (1.15–1.17) | 2.02× (2.00–2.04) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.62× (0.61–0.62) | 2.90× (2.88–2.93) | 5.13× (5.09–5.17) | 3.48× (3.45–3.51) | 5.65× (5.59–5.72) | 2.60× (2.58–2.63) | 2.60× (2.57–2.64) | 0.97× (0.95–0.98) | 1.68× (1.67–1.70) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.59× (0.57–0.62) | 3.08× (3.05–3.11) | 4.95× (4.88–5.03) | 3.38× (3.33–3.42) | 5.53× (5.43–5.63) | 2.53× (2.50–2.56) | 2.53× (2.50–2.57) | 0.94× (0.92–0.96) | 1.64× (1.61–1.66) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.99× (2.97–3.01) | 3.26× (3.25–3.27) | 3.91× (3.77–4.05) | 4.49× (4.46–4.51) | 4.81× (4.78–4.83) | 3.07× (3.05–3.10) | 2.51× (2.50–2.53) | 2.31× (2.30–2.33) | 3.00× (2.99–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.43× (2.32–2.54) | 2.68× (2.55–2.82) | 3.52× (3.35–3.69) | 3.55× (3.39–3.72) | 3.76× (3.60–3.93) | 2.31× (2.21–2.42) | 1.89× (1.81–1.98) | 1.74× (1.66–1.82) | 2.26× (2.16–2.37) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.09–2.30) | 1.86× (1.82–1.90) | 2.41× (2.34–2.48) | 2.27× (2.20–2.33) | 2.27× (2.20–2.34) | 1.20× (1.17–1.24) | 0.98× (0.95–1.01) | 0.90× (0.88–0.93) | 1.17× (1.14–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.56× (1.55–1.57) | 2.88× (2.87–2.90) | 2.62× (2.56–2.67) | 2.71× (2.70–2.73) | 3.05× (3.03–3.08) | 3.35× (3.32–3.38) | 3.34× (3.32–3.36) | 1.41× (1.40–1.42) | 1.55× (1.54–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.50× (1.49–1.51) | 2.81× (2.79–2.83) | 2.44× (2.42–2.46) | 3.37× (3.34–3.39) | 2.91× (2.83–2.99) | 3.09× (3.06–3.13) | 3.09× (3.07–3.11) | 1.30× (1.29–1.31) | 1.43× (1.42–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.69–1.79) | 2.65× (2.58–2.71) | 2.21× (2.16–2.27) | 3.05× (2.97–3.13) | 2.86× (2.80–2.92) | 2.34× (2.28–2.40) | 2.33× (2.28–2.39) | 0.98× (0.96–1.00) | 1.08× (1.06–1.11) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.63× (1.52–1.76) | 3.21× (2.98–3.47) | 2.75× (2.55–2.97) | 2.97× (2.75–3.20) | 3.36× (3.09–3.65) | 3.95× (3.67–4.25) | 4.14× (3.85–4.46) | 1.62× (1.51–1.73) | 1.87× (1.74–2.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.62× (1.60–1.63) | 3.20× (3.17–3.23) | 2.68× (2.66–2.70) | 3.90× (3.85–3.95) | 3.21× (3.19–3.23) | 3.75× (3.71–3.78) | 3.93× (3.91–3.96) | 1.53× (1.51–1.55) | 1.78× (1.76–1.79) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.86× (1.82–1.89) | 2.95× (2.90–3.00) | 2.28× (2.25–2.31) | 3.36× (3.30–3.42) | 3.07× (2.96–3.18) | 2.70× (2.67–2.72) | 2.83× (2.80–2.86) | 1.10× (1.09–1.12) | 1.28× (1.26–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.84–0.85) | 3.13× (3.10–3.17) | 4.32× (4.28–4.37) | 3.60× (3.56–3.65) | 7.38× (7.27–7.49) | 2.71× (2.67–2.74) | 2.75× (2.71–2.78) | 1.17× (1.16–1.18) | 1.73× (1.71–1.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.59–0.62) | 2.38× (2.29–2.47) | 4.04× (3.99–4.08) | 2.82× (2.77–2.87) | 5.72× (5.61–5.84) | 2.07× (2.03–2.11) | 2.10× (2.06–2.14) | 0.90× (0.88–0.91) | 1.32× (1.30–1.35) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.49× (2.46–2.51) | 3.93× (3.89–3.97) | 2.81× (2.78–2.84) | 5.61× (5.52–5.70) | 2.04× (2.02–2.06) | 2.07× (2.05–2.09) | 0.88× (0.87–0.89) | 1.30× (1.29–1.32) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.34× (2.33–2.35) | 4.62× (4.59–4.66) | 5.13× (5.07–5.18) | 5.57× (5.53–5.61) | 5.61× (5.58–5.64) | 5.49× (5.44–5.55) | 5.36× (5.32–5.40) | 1.91× (1.90–1.93) | 2.13× (2.11–2.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.84× (1.83–1.85) | 3.60× (3.56–3.63) | 3.99× (3.95–4.02) | 4.74× (4.70–4.78) | 4.26× (4.22–4.31) | 4.08× (4.04–4.12) | 3.98× (3.94–4.02) | 1.42× (1.41–1.43) | 1.58× (1.57–1.60) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.91× (1.84–2.00) | 2.84× (2.77–2.92) | 3.15× (3.08–3.23) | 3.60× (3.47–3.72) | 3.35× (3.27–3.43) | 2.59× (2.54–2.64) | 2.53× (2.47–2.58) | 0.90× (0.88–0.92) | 1.00× (0.98–1.03) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.50–0.51) | 0.50× (0.48–0.52) | 1.59× (1.59–1.60) | 1.29× (1.28–1.29) | 18.04× (18.01–18.07) | 0.45× (0.45–0.45) | 0.47× (0.47–0.48) | 0.70× (0.69–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.72× (0.70–0.73) | 0.89× (0.79–0.99) | 1.47× (1.45–1.49) | 1.24× (1.22–1.26) | 11.68× (11.55–11.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 0.45× (0.45–0.46) | 0.23× (0.22–0.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 35 MB | 0.87× (0.86–0.88) | 1.24× (1.04–1.48) | 1.52× (1.49–1.56) | 1.37× (1.35–1.40) | 9.02× (8.90–9.15) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.17× (0.17–0.18) | 0.91× (0.91–0.92) | 0.91× (0.91–0.92) | 4.80× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.93) | 4.79× (4.78–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.57) | 2.18× (2.16–2.19) | 0.86× (0.85–0.88) | 10.28× (10.21–10.35) | 0.86× (0.85–0.86) | 0.89× (0.88–0.89) | 0.96× (0.96–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.69–0.72) | 0.71× (0.65–0.76) | 1.67× (1.63–1.71) | 0.85× (0.83–0.87) | 6.04× (5.89–6.20) | 0.50× (0.49–0.51) | 0.52× (0.50–0.53) | 0.56× (0.55–0.58) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.67–0.72) | 0.75× (0.71–0.79) | 1.24× (1.19–1.29) | 0.78× (0.75–0.80) | 3.66× (3.53–3.79) | 0.29× (0.28–0.30) | 0.30× (0.29–0.32) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.75–0.76) | 5.30× (5.28–5.32) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.58× (0.58–0.59) | 0.44× (0.40–0.48) | 1.05× (1.03–1.07) | 0.85× (0.82–0.87) | 3.64× (3.58–3.70) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.70× (0.68–0.72) | 0.49× (0.48–0.49) | 0.93× (0.93–0.94) | 0.88× (0.86–0.90) | 2.72× (2.70–2.74) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.33× (5.31–5.35) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.54× (0.53–0.56) | 0.42× (0.39–0.46) | 0.96× (0.94–0.98) | 0.84× (0.82–0.85) | 3.32× (3.25–3.38) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.64–0.66) | 0.51× (0.48–0.55) | 0.85× (0.84–0.86) | 0.87× (0.85–0.90) | 2.46× (2.44–2.48) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.24× (0.24–0.24) | 1.26× (1.25–1.27) | 0.91× (0.90–0.92) | 6.29× (6.26–6.32) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.89–0.90) | 6.10× (6.08–6.12) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.88–0.90) | 6.06× (6.03–6.09) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.51× (1.50–1.51) | 0.73× (0.73–0.74) | 6.98× (6.96–7.00) | 0.43× (0.43–0.44) | 0.46× (0.46–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.52–0.54) | 0.47× (0.43–0.52) | 1.18× (1.14–1.21) | 0.83× (0.81–0.85) | 3.95× (3.84–4.06) | 0.25× (0.24–0.25) | 0.26× (0.25–0.27) | 0.39× (0.38–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.53) | 0.48× (0.45–0.50) | 0.94× (0.92–0.96) | 0.77× (0.74–0.80) | 2.40× (2.35–2.46) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 666 | 1.51 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,196 | 1.56 | 1.03× (1.01–1.06) | 90% | 1.02× (1.01–1.02) | 1.03× (1.02–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,552 | 2.11 | 1.39× (1.37–1.41) | 59% | 1.19× (1.18–1.21) | 1.65× (1.62–1.68) |

**Best:** mibz2 at 4 threads (1,552 MB/s); lbzip2 at 4 threads (190 MB/s); pbz2 at 4 threads (284 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.18, lbzip2 1t 0.06, lbzip2 2t 0.20, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 16%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.29 | 0.02 | 0.07 | 0.135 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2871 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m04s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.8% |
| MTF + RLE2 | 1.50 | 18.4% |
| T-vector build | 1.48 | 18.1% |
| walk (the one each build uses) | 4.09 | 50.1% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.16 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.503 | 1.372 | (in its total) | 2.73× (2.72–2.74) |  |
| walk | 1.332 | 2.662 | (in its total) | 2.00× (1.99–2.01) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.051 | (in its total) | 1.13× (1.11–1.14) |  |
| inverse BWT, total | 1.880 | 4.087 | 2.497 | 2.17× (2.16–2.18) | 1.33× (1.32–1.35) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 45m53s ± 5m20s |
| 4 threads | 19m34s ± 2m46s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m48s ± 1m33s |
| the scanner alone (its serial part) | 7m51s ± 32.2s |
| the workers alone, over 4 | 10m48s ± 1m33s |

At 4 threads the workers bound it. Per byte: the scanner 4.6 ns a byte of bz2, the workers 1.42 ns a byte of output at 4 threads (CPU, summed over them), 1.25 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2870.7 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

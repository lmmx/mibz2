# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4163/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`92c1187`](<https://github.com/lmmx/mibz2/commit/92c118702b5f2514a68ef3186d1ba54e4405b64d>) (2026-12-28).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52193033102>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.320 s | 656 | 4.5 | 4.80× (4.74–4.86) | 10.96× (10.91–11.01) | 11.32× (11.22–11.42) | 12.26× (12.20–12.33) | 11.00× (10.95–11.05) | 12.03× (11.99–12.07) | 11.05× (11.00–11.10) | 3.52× (3.51–3.54) | 4.06× (4.04–4.08) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.171 s | 1,228 | 4.6 | 4.94× (4.49–5.44) | 10.58× (9.92–11.29) | 11.93× (11.20–12.71) | 11.81× (11.20–12.45) | 10.59× (9.98–11.24) | 21.44× (20.10–22.88) | 19.69× (18.45–21.01) | 6.28× (5.88–6.70) | 7.24× (6.78–7.73) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.136 s | 1,544 | 6.3 | 5.36× (5.27–5.45) | 8.19× (8.05–8.34) | 10.17× (10.05–10.29) | 9.29× (9.15–9.44) | 9.27× (9.12–9.43) | 28.46× (28.03–28.89) | 26.13× (25.74–26.52) | 8.33× (8.21–8.46) | 9.60× (9.46–9.75) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,114 | 2.9 | 0.67× (0.66–0.68) | 4.18× (3.99–4.38) | 5.01× (4.92–5.10) | 4.05× (3.98–4.11) | 7.06× (6.95–7.18) | 3.37× (3.31–3.43) | 3.02× (2.97–3.07) | 1.16× (1.14–1.18) | 1.71× (1.68–1.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 966 | 3.5 | 0.56× (0.55–0.57) | 2.98× (2.93–3.03) | 5.97× (5.80–6.14) | 3.55× (3.49–3.60) | 6.07× (5.97–6.18) | 2.94× (2.89–2.99) | 2.63× (2.59–2.68) | 1.01× (0.99–1.03) | 1.49× (1.47–1.51) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 903 | 3.6 | 0.54× (0.53–0.56) | 2.83× (2.77–2.89) | 5.79× (5.62–5.97) | 3.36× (3.29–3.44) | 5.78× (5.65–5.92) | 2.78× (2.73–2.84) | 2.49× (2.44–2.54) | 0.96× (0.93–0.98) | 1.41× (1.38–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 645 | 4.8 | 2.91× (2.87–2.95) | 3.35× (3.31–3.40) | 4.30× (4.24–4.36) | 4.23× (4.18–4.28) | 4.60× (4.55–4.64) | 2.84× (2.80–2.88) | 2.35× (2.32–2.39) | 2.24× (2.21–2.27) | 3.34× (3.29–3.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 885 | 6.2 | 2.21× (1.92–2.54) | 2.72× (2.38–3.10) | 4.04× (3.48–4.69) | 3.33× (2.93–3.80) | 4.74× (4.11–5.46) | 3.73× (3.26–4.27) | 3.10× (2.71–3.54) | 2.95× (2.58–3.36) | 4.39× (3.85–5.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.025 s | 790 | 12.1 | 1.89× (1.78–2.00) | 1.95× (1.78–2.14) | 3.06× (2.84–3.29) | 2.19× (2.08–2.31) | 3.96× (3.75–4.19) | 3.43× (3.28–3.58) | 2.84× (2.73–2.95) | 2.71× (2.58–2.84) | 4.03× (3.85–4.22) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.120 s | 67 | 44.5 | 1.49× (1.47–1.51) | 2.98× (2.95–3.00) | 2.72× (2.68–2.76) | 2.71× (2.69–2.74) | 3.16× (3.14–3.19) | 3.46× (3.43–3.48) | 3.44× (3.39–3.48) | 1.35× (1.33–1.36) | 1.56× (1.53–1.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.071 s | 113 | 48.8 | 1.46× (1.42–1.50) | 3.03× (2.79–3.29) | 2.72× (2.68–2.77) | 3.49× (3.39–3.59) | 3.36× (3.29–3.44) | 5.81× (5.68–5.95) | 5.78× (5.61–5.94) | 2.26× (2.22–2.30) | 2.62× (2.56–2.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 65.7 | 1.52× (1.49–1.55) | 2.50× (2.43–2.57) | 2.47× (2.38–2.56) | 3.06× (2.88–3.24) | 3.30× (3.24–3.36) | 7.03× (6.87–7.18) | 6.98× (6.77–7.21) | 2.74× (2.68–2.79) | 3.16× (3.08–3.25) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.133 s | 72 | 41.1 | 1.60× (1.58–1.61) | 3.35× (3.30–3.39) | 2.83× (2.81–2.86) | 2.87× (2.86–2.89) | 3.42× (3.35–3.50) | 3.98× (3.95–4.01) | 4.18× (4.16–4.21) | 1.55× (1.52–1.59) | 1.84× (1.82–1.86) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.078 s | 123 | 45.7 | 1.51× (1.48–1.55) | 3.19× (3.14–3.25) | 2.83× (2.75–2.92) | 3.94× (3.73–4.16) | 3.51× (3.42–3.60) | 6.73× (6.54–6.93) | 7.07× (6.88–7.27) | 2.63× (2.53–2.73) | 3.11× (3.01–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 63.3 | 1.60× (1.55–1.65) | 2.65× (2.55–2.75) | 2.58× (2.50–2.66) | 3.43× (3.35–3.51) | 3.24× (3.18–3.31) | 7.93× (7.77–8.09) | 8.33× (8.15–8.51) | 3.10× (3.00–3.20) | 3.66× (3.59–3.73) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 885 | 3.9 | 0.80× (0.79–0.81) | 3.66× (3.61–3.70) | 5.34× (5.28–5.41) | 3.77× (3.73–3.81) | 8.26× (8.15–8.37) | 3.07× (3.03–3.11) | 2.80× (2.77–2.83) | 1.20× (1.18–1.22) | 1.84× (1.82–1.86) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 690 | 5.1 | 0.56× (0.55–0.57) | 2.87× (2.81–2.92) | 4.93× (4.83–5.02) | 3.00× (2.94–3.06) | 6.48× (6.36–6.60) | 2.40× (2.36–2.45) | 2.20× (2.15–2.24) | 0.94× (0.92–0.96) | 1.44× (1.41–1.47) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 662 | 5.2 | 0.54× (0.53–0.55) | 2.75× (2.72–2.77) | 4.70× (4.65–4.75) | 2.86× (2.82–2.89) | 6.15× (6.10–6.21) | 2.29× (2.27–2.31) | 2.09× (2.07–2.11) | 0.90× (0.88–0.92) | 1.37× (1.36–1.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 272 | 11.1 | 2.55× (2.49–2.62) | 4.96× (4.81–5.11) | 5.52× (5.38–5.66) | 5.45× (5.29–5.62) | 5.67× (5.51–5.84) | 6.20× (6.01–6.40) | 5.62× (5.44–5.80) | 1.92× (1.87–1.97) | 2.39× (2.33–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.044 s | 358 | 15.6 | 1.80× (1.62–2.00) | 3.67× (3.30–4.08) | 4.25× (3.84–4.71) | 4.32× (3.88–4.82) | 4.49× (4.06–4.95) | 7.78× (7.02–8.63) | 7.05× (6.41–7.75) | 2.40× (2.19–2.64) | 3.00× (2.75–3.28) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 390 | 25.2 | 1.79× (1.65–1.95) | 2.72× (2.59–2.86) | 3.56× (3.46–3.67) | 3.79× (3.59–4.00) | 4.09× (3.90–4.30) | 9.08× (8.83–9.35) | 8.23× (8.02–8.44) | 2.81× (2.74–2.88) | 3.51× (3.43–3.59) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.77× (4.72–4.83) | 10.88× (10.83–10.93) | 11.24× (11.14–11.34) | 12.19× (12.13–12.25) | 10.94× (10.89–10.98) | 11.96× (11.92–12.00) | 10.98× (10.93–11.03) | 3.51× (3.49–3.52) | 4.02× (4.00–4.05) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.90× (4.84–4.96) | 11.09× (10.88–11.30) | 11.51× (11.41–11.60) | 12.67× (12.52–12.82) | 10.84× (10.73–10.95) | 11.63× (11.53–11.74) | 10.68× (10.60–10.77) | 3.41× (3.38–3.44) | 3.92× (3.88–3.95) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.66× (5.59–5.73) | 9.52× (9.34–9.71) | 10.20× (10.02–10.38) | 10.75× (10.60–10.92) | 9.50× (9.36–9.64) | 8.49× (8.42–8.57) | 7.80× (7.73–7.87) | 2.49× (2.47–2.51) | 2.86× (2.84–2.88) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.71) | 3.65× (3.59–3.71) | 4.54× (4.49–4.58) | 3.73× (3.68–3.78) | 6.44× (6.34–6.53) | 3.12× (3.07–3.17) | 2.81× (2.77–2.85) | 1.14× (1.12–1.16) | 1.20× (1.14–1.25) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.59–0.61) | 3.00× (2.96–3.03) | 5.24× (5.17–5.32) | 3.22× (3.18–3.26) | 5.41× (5.33–5.49) | 2.66× (2.62–2.70) | 2.39× (2.36–2.42) | 0.97× (0.95–0.99) | 1.02× (0.97–1.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 3.19× (3.11–3.27) | 5.10× (4.99–5.22) | 3.11× (3.05–3.17) | 5.23× (5.13–5.34) | 2.57× (2.52–2.61) | 2.31× (2.27–2.35) | 0.94× (0.92–0.96) | 0.98× (0.95–1.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.79× (2.76–2.83) | 3.08× (3.04–3.11) | 3.88× (3.82–3.94) | 4.03× (3.99–4.08) | 4.38× (4.34–4.42) | 2.72× (2.69–2.76) | 2.27× (2.24–2.30) | 2.16× (2.14–2.19) | 3.00× (2.96–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.40× (2.25–2.56) | 2.67× (2.58–2.75) | 3.22× (3.13–3.30) | 3.28× (3.19–3.37) | 3.57× (3.49–3.66) | 2.09× (2.04–2.14) | 1.74× (1.69–1.79) | 1.66× (1.62–1.70) | 2.30× (2.24–2.36) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.07–2.20) | 1.82× (1.75–1.90) | 2.35× (2.25–2.45) | 2.22× (2.16–2.29) | 2.23× (2.16–2.29) | 1.09× (1.05–1.13) | 0.91× (0.88–0.94) | 0.86× (0.83–0.89) | 1.20× (1.15–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.48× (1.46–1.50) | 2.90× (2.88–2.92) | 2.65× (2.60–2.69) | 2.68× (2.66–2.71) | 3.13× (3.10–3.15) | 3.41× (3.39–3.44) | 3.39× (3.35–3.44) | 1.34× (1.32–1.36) | 1.50× (1.49–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.42–1.46) | 2.80× (2.76–2.83) | 2.48× (2.45–2.51) | 3.28× (3.23–3.32) | 2.92× (2.88–2.96) | 3.12× (3.08–3.17) | 3.10× (3.04–3.17) | 1.22× (1.21–1.24) | 1.37× (1.35–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.59–1.73) | 2.65× (2.59–2.72) | 2.13× (2.10–2.16) | 2.90× (2.84–2.96) | 2.76× (2.71–2.80) | 2.31× (2.28–2.34) | 2.30× (2.26–2.34) | 0.91× (0.89–0.92) | 1.02× (1.01–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.58–1.60) | 3.27× (3.24–3.31) | 2.76× (2.74–2.79) | 2.85× (2.83–2.86) | 3.39× (3.31–3.46) | 3.94× (3.91–3.97) | 4.14× (4.11–4.16) | 1.54× (1.52–1.57) | 1.79× (1.78–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.50–1.53) | 3.14× (3.05–3.24) | 2.60× (2.56–2.63) | 3.64× (3.56–3.72) | 3.11× (3.08–3.15) | 3.56× (3.52–3.61) | 3.74× (3.69–3.79) | 1.40× (1.37–1.42) | 1.62× (1.60–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.77–1.83) | 2.91× (2.85–2.98) | 2.22× (2.17–2.28) | 3.18× (3.13–3.24) | 2.89× (2.85–2.93) | 2.56× (2.50–2.62) | 2.69× (2.64–2.74) | 1.00× (0.98–1.03) | 1.17× (1.14–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.20× (3.16–3.24) | 4.19× (4.15–4.24) | 3.35× (3.31–3.39) | 7.15× (7.05–7.26) | 2.75× (2.72–2.79) | 2.53× (2.50–2.56) | 1.17× (1.16–1.19) | 1.13× (1.10–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.62) | 2.43× (2.39–2.47) | 4.15× (4.08–4.22) | 2.68× (2.63–2.73) | 5.54× (5.44–5.63) | 2.12× (2.08–2.15) | 1.94× (1.91–1.98) | 0.90× (0.88–0.92) | 0.87× (0.85–0.88) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.56× (2.52–2.60) | 4.05× (3.98–4.11) | 2.63× (2.59–2.66) | 5.39× (5.33–5.45) | 2.07× (2.05–2.09) | 1.90× (1.88–1.92) | 0.88× (0.86–0.90) | 0.85× (0.83–0.86) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.50× (2.44–2.56) | 4.77× (4.62–4.92) | 5.28× (5.13–5.43) | 5.30× (5.15–5.46) | 5.52× (5.36–5.67) | 6.03× (5.85–6.21) | 5.46× (5.30–5.63) | 1.88× (1.84–1.93) | 2.27× (2.22–2.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.93× (1.91–1.95) | 3.63× (3.58–3.68) | 4.00× (3.96–4.05) | 4.38× (4.35–4.42) | 4.10× (4.06–4.13) | 4.37× (4.32–4.43) | 3.97× (3.91–4.02) | 1.37× (1.36–1.38) | 1.65× (1.63–1.67) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.90× (1.84–1.96) | 2.82× (2.76–2.88) | 3.10× (3.01–3.18) | 3.31× (3.23–3.39) | 3.14× (3.07–3.20) | 2.74× (2.68–2.79) | 2.48× (2.44–2.53) | 0.86× (0.84–0.87) | 1.03× (1.01–1.06) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.50–0.51) | 0.49× (0.47–0.50) | 1.60× (1.59–1.60) | 1.29× (1.28–1.30) | 18.04× (18.00–18.07) | 0.45× (0.44–0.45) | 0.47× (0.46–0.48) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.73) | 1.09× (0.93–1.27) | 1.45× (1.43–1.48) | 1.23× (1.21–1.25) | 11.61× (11.39–11.83) | 0.29× (0.28–0.29) | 0.30× (0.30–0.31) | 0.45× (0.45–0.46) | 0.22× (0.22–0.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.85–0.88) | 1.50× (1.27–1.76) | 1.52× (1.50–1.55) | 1.33× (1.30–1.36) | 8.96× (8.83–9.08) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.92) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.78) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.56–0.57) | 2.17× (2.15–2.18) | 0.86× (0.85–0.86) | 10.22× (10.14–10.30) | 0.85× (0.84–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.76× (0.71–0.82) | 1.67× (1.64–1.70) | 0.85× (0.83–0.87) | 6.06× (5.95–6.18) | 0.50× (0.49–0.51) | 0.52× (0.52–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.66× (0.63–0.69) | 0.71× (0.67–0.76) | 1.16× (1.12–1.20) | 0.72× (0.70–0.75) | 3.43× (3.30–3.56) | 0.27× (0.27–0.28) | 0.29× (0.28–0.30) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.75× (0.75–0.76) | 5.29× (5.27–5.30) | 0.34× (0.34–0.34) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.58× (0.57–0.59) | 0.47× (0.44–0.50) | 1.05× (1.03–1.06) | 0.84× (0.80–0.87) | 3.62× (3.56–3.68) | 0.23× (0.23–0.24) | 0.25× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.68–0.70) | 0.49× (0.48–0.49) | 0.93× (0.92–0.94) | 0.88× (0.86–0.90) | 2.71× (2.69–2.73) | 0.17× (0.17–0.17) | 0.18× (0.18–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.33× (5.31–5.34) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.53–0.55) | 0.42× (0.39–0.45) | 0.96× (0.95–0.98) | 0.81× (0.79–0.84) | 3.30× (3.25–3.35) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.64–0.66) | 0.52× (0.49–0.56) | 0.85× (0.84–0.87) | 0.85× (0.81–0.89) | 2.46× (2.43–2.49) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.24× (0.24–0.24) | 1.26× (1.26–1.27) | 0.91× (0.90–0.91) | 6.30× (6.28–6.32) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.89–0.89) | 6.08× (6.06–6.09) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.88× (0.88–0.89) | 6.04× (6.03–6.06) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.51× (1.50–1.52) | 0.73× (0.72–0.73) | 6.98× (6.95–7.02) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.68× (0.67–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.55× (0.53–0.56) | 0.48× (0.42–0.54) | 1.22× (1.19–1.25) | 0.84× (0.81–0.87) | 4.05× (3.95–4.15) | 0.26× (0.25–0.26) | 0.27× (0.26–0.28) | 0.40× (0.38–0.41) | 0.19× (0.19–0.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.49–0.54) | 0.49× (0.46–0.53) | 0.92× (0.89–0.95) | 0.76× (0.73–0.80) | 2.38× (2.30–2.47) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 656 | 1.53 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,228 | 1.57 | 1.03× (1.02–1.04) | 89% | 1.05× (1.03–1.06) | 1.06× (1.04–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 1,544 | 2.15 | 1.41× (1.40–1.42) | 59% | 1.23× (1.21–1.25) | 1.67× (1.64–1.70) |

**Best:** mibz2 at 4 threads (1,544 MB/s); lbzip2 at 4 threads (190 MB/s); pbz2 at 4 threads (293 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.21, lbzip2 1t 0.09, lbzip2 2t 0.37, lbzip2 4t 0.55, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.39. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 15%, mibz2 4t 16%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.30 | 0.02 | 0.07 | 0.136 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2917 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.63 | 8.4% |
| MTF + RLE2 | 1.36 | 18.0% |
| T-vector build | 1.36 | 18.0% |
| walk (the one each build uses) | 3.86 | 51.1% |
| of which: segment assembly | 0.14 | 1.9% |
| RLE1 | 0.11 | 1.5% |
| CRC | 0.23 | 3.1% |
| **total** | 7.55 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.486 | 1.330 | (in its total) | 2.74× (2.73–2.75) |  |
| walk | 1.266 | 2.667 | (in its total) | 2.10× (2.08–2.11) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.057 | (in its total) | 1.19× (1.18–1.20) |  |
| inverse BWT, total | 1.800 | 4.055 | 3.298 | 2.25× (2.23–2.26) | 1.83× (1.82–1.84) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m28s ± 5m30s |
| 4 threads | 19m39s ± 2m46s |
| 4 threads, the sample's overlap gap as a fixed cost | 11m10s ± 1m36s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 11m10s ± 1m36s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.46 ns a byte of output at 4 threads (CPU, summed over them), 1.28 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2917.0 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

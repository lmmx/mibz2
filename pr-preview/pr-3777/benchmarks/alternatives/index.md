# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3777/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`cf9351b`](<https://github.com/lmmx/mibz2/commit/cf9351b4656fac0da1399e33441004c37bf01add>) (2026-12-19).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50542854637>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.280 s | 748 | 5.0 | 4.36× (4.23–4.49) | 10.11× (9.78–10.45) | 10.57× (10.25–10.90) | 12.01× (11.74–12.29) | 10.85× (10.60–11.10) | 11.18× (11.05–11.31) | 10.41× (10.30–10.52) | 3.28× (3.22–3.35) | 3.65× (3.61–3.68) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.234 s | 898 | 7.7 | 3.29× (3.11–3.49) | 6.93× (6.53–7.36) | 7.98× (7.51–8.49) | 8.11× (7.69–8.56) | 7.45× (7.02–7.91) | 13.97× (13.23–14.76) | 13.01× (12.36–13.70) | 4.10× (3.92–4.30) | 4.56× (4.31–4.81) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.122 s | 1,718 | 7.5 | 5.12× (4.96–5.29) | 7.86× (7.51–8.23) | 9.84× (9.41–10.28) | 9.45× (9.13–9.78) | 9.53× (9.30–9.76) | 26.15× (25.57–26.75) | 24.36× (24.02–24.70) | 7.68× (7.59–7.78) | 8.53× (8.42–8.64) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,242 | 3.4 | 0.67× (0.65–0.69) | 3.90× (3.73–4.07) | 5.30× (5.07–5.55) | 4.17× (4.02–4.31) | 7.44× (7.20–7.68) | 3.08× (2.96–3.20) | 3.06× (2.96–3.17) | 1.19× (1.16–1.21) | 2.52× (2.43–2.61) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,034 | 4.1 | 0.52× (0.50–0.54) | 2.85× (2.64–3.08) | 5.59× (5.43–5.75) | 3.49× (3.36–3.63) | 5.95× (5.78–6.13) | 2.58× (2.45–2.70) | 2.57× (2.47–2.67) | 0.99× (0.98–1.01) | 2.11× (2.01–2.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,028 | 4.1 | 0.53× (0.51–0.55) | 2.82× (2.65–3.01) | 5.66× (5.51–5.81) | 3.50× (3.38–3.63) | 6.21× (6.07–6.35) | 2.59× (2.47–2.71) | 2.58× (2.47–2.69) | 1.00× (0.97–1.03) | 2.12× (2.03–2.21) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 813 | 5.0 | 3.04× (3.00–3.09) | 3.50× (3.40–3.60) | 4.46× (4.25–4.67) | 4.63× (4.56–4.71) | 5.21× (5.14–5.29) | 3.14× (3.10–3.20) | 2.57× (2.53–2.61) | 2.39× (2.35–2.44) | 3.40× (3.36–3.45) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,110 | 6.8 | 2.14× (1.81–2.53) | 2.74× (2.28–3.29) | 4.31× (3.57–5.20) | 3.44× (2.88–4.11) | 5.12× (4.30–6.11) | 3.95× (3.33–4.69) | 3.23× (2.73–3.81) | 3.01× (2.54–3.55) | 4.27× (3.59–5.09) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 1,000 | 13.3 | 2.07× (1.94–2.20) | 2.07× (1.94–2.21) | 3.29× (3.04–3.56) | 2.27× (2.11–2.45) | 4.56× (4.18–4.97) | 3.82× (3.59–4.07) | 3.12× (2.94–3.31) | 2.91× (2.74–3.08) | 4.13× (3.84–4.45) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 47.3 | 1.54× (1.52–1.56) | 2.96× (2.92–2.99) | 2.76× (2.66–2.86) | 2.83× (2.73–2.93) | 3.19× (3.07–3.33) | 3.37× (3.26–3.48) | 3.44× (3.35–3.54) | 1.40× (1.38–1.42) | 1.59× (1.56–1.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.062 s | 130 | 52.6 | 1.43× (1.34–1.53) | 2.86× (2.66–3.08) | 2.67× (2.48–2.87) | 3.40× (3.22–3.60) | 3.23× (3.03–3.44) | 5.42× (5.05–5.82) | 5.54× (5.17–5.94) | 2.25× (2.10–2.42) | 2.56× (2.37–2.77) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 70.2 | 1.57× (1.51–1.63) | 2.58× (2.50–2.66) | 2.62× (2.49–2.76) | 3.11× (3.05–3.16) | 3.47× (3.34–3.60) | 6.98× (6.72–7.24) | 7.13× (6.86–7.42) | 2.90× (2.81–3.00) | 3.30× (3.18–3.43) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.113 s | 85 | 44.7 | 1.65× (1.56–1.75) | 3.27× (3.07–3.48) | 2.90× (2.72–3.09) | 2.99× (2.81–3.17) | 3.34× (3.15–3.54) | 3.97× (3.73–4.22) | 4.26× (4.00–4.54) | 1.66× (1.56–1.77) | 1.95× (1.82–2.09) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.070 s | 136 | 53.3 | 1.54× (1.48–1.60) | 3.12× (2.99–3.26) | 2.87× (2.71–3.04) | 3.89× (3.72–4.07) | 3.52× (3.27–3.78) | 6.65× (6.36–6.96) | 7.14× (6.81–7.49) | 2.78× (2.64–2.93) | 3.27× (3.10–3.43) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.057 s | 169 | 67.4 | 1.69× (1.63–1.75) | 2.72× (2.58–2.88) | 2.70× (2.59–2.81) | 3.59× (3.47–3.72) | 3.47× (3.40–3.54) | 8.24× (8.02–8.46) | 8.85× (8.60–9.10) | 3.45× (3.34–3.56) | 4.04× (3.94–4.14) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,036 | 4.3 | 0.78× (0.76–0.80) | 4.12× (3.92–4.33) | 5.22× (5.02–5.42) | 3.89× (3.79–4.00) | 8.48× (8.21–8.76) | 2.85× (2.78–2.92) | 2.88× (2.82–2.95) | 1.20× (1.17–1.24) | 2.08× (1.98–2.18) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 775 | 5.8 | 0.52× (0.50–0.54) | 2.59× (2.40–2.80) | 4.95× (4.78–5.12) | 2.98× (2.89–3.06) | 6.52× (6.36–6.68) | 2.18× (2.12–2.24) | 2.20× (2.14–2.27) | 0.92× (0.89–0.95) | 1.59× (1.53–1.65) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 775 | 5.7 | 0.52× (0.51–0.53) | 2.58× (2.39–2.79) | 4.92× (4.76–5.10) | 2.99× (2.90–3.09) | 6.48× (6.34–6.63) | 2.17× (2.10–2.23) | 2.19× (2.13–2.26) | 0.92× (0.89–0.94) | 1.58× (1.52–1.64) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 319 | 12.2 | 2.31× (2.28–2.35) | 4.76× (4.69–4.83) | 5.27× (5.18–5.37) | 5.60× (5.53–5.68) | 5.73× (5.66–5.81) | 5.49× (5.40–5.57) | 5.39× (5.34–5.45) | 1.91× (1.89–1.93) | 2.27× (2.24–2.31) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 423 | 17.1 | 1.81× (1.69–1.95) | 3.70× (3.61–3.79) | 4.43× (4.30–4.56) | 4.82× (4.68–4.98) | 4.87× (4.73–5.01) | 7.27× (7.04–7.51) | 7.15× (6.94–7.36) | 2.53× (2.46–2.60) | 3.01× (2.91–3.12) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.035 s | 460 | 28.7 | 1.72× (1.66–1.77) | 2.77× (2.62–2.94) | 3.71× (3.58–3.84) | 3.88× (3.74–4.01) | 4.42× (4.26–4.58) | 8.07× (7.73–8.42) | 7.93× (7.59–8.28) | 2.81× (2.70–2.92) | 3.34× (3.20–3.49) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.34× (4.21–4.46) | 10.04× (9.71–10.38) | 10.50× (10.18–10.82) | 11.94× (11.67–12.22) | 10.79× (10.54–11.04) | 11.11× (10.99–11.24) | 10.35× (10.24–10.46) | 3.27× (3.21–3.33) | 3.61× (3.58–3.64) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.16× (3.13–3.19) | 7.18× (7.07–7.29) | 7.56× (7.43–7.69) | 8.59× (8.49–8.69) | 7.55× (7.38–7.72) | 7.52× (7.35–7.68) | 7.00× (6.89–7.11) | 2.21× (2.18–2.24) | 2.44× (2.40–2.48) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.28× (5.13–5.43) | 8.98× (8.58–9.39) | 9.92× (9.48–10.39) | 10.72× (10.44–11.02) | 9.54× (9.28–9.81) | 7.67× (7.48–7.85) | 7.14× (7.03–7.25) | 2.26× (2.23–2.28) | 2.49× (2.45–2.53) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.68–0.72) | 3.31× (3.20–3.43) | 4.51× (4.34–4.68) | 3.82× (3.69–3.96) | 6.74× (6.53–6.97) | 2.85× (2.74–2.96) | 2.84× (2.75–2.93) | 1.16× (1.13–1.19) | 1.87× (1.82–1.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.53–0.57) | 2.63× (2.49–2.78) | 4.75× (4.61–4.90) | 3.17× (3.06–3.28) | 5.30× (5.16–5.45) | 2.34× (2.23–2.44) | 2.33× (2.24–2.42) | 0.95× (0.94–0.97) | 1.53× (1.48–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.53–0.57) | 2.92× (2.80–3.04) | 4.90× (4.77–5.04) | 3.23× (3.12–3.34) | 5.60× (5.47–5.72) | 2.39× (2.28–2.49) | 2.38× (2.29–2.48) | 0.97× (0.95–0.99) | 1.57× (1.51–1.62) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.85–2.95) | 3.19× (3.14–3.24) | 3.98× (3.78–4.19) | 4.38× (4.31–4.45) | 4.92× (4.86–4.98) | 2.99× (2.95–3.04) | 2.46× (2.43–2.50) | 2.30× (2.26–2.34) | 2.99× (2.93–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.28–2.43) | 2.62× (2.54–2.69) | 3.55× (3.41–3.70) | 3.49× (3.37–3.63) | 3.88× (3.74–4.03) | 2.24× (2.15–2.34) | 1.84× (1.77–1.92) | 1.72× (1.65–1.79) | 2.24× (2.15–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.11–2.26) | 1.77× (1.67–1.87) | 2.34× (2.24–2.45) | 2.11× (2.03–2.20) | 2.27× (2.17–2.38) | 1.13× (1.08–1.18) | 0.93× (0.89–0.97) | 0.86× (0.83–0.90) | 1.12× (1.08–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.51–1.55) | 2.87× (2.84–2.91) | 2.68× (2.60–2.77) | 2.80× (2.70–2.90) | 3.16× (3.03–3.29) | 3.33× (3.22–3.44) | 3.40× (3.31–3.50) | 1.39× (1.37–1.42) | 1.53× (1.51–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.42–1.49) | 2.76× (2.66–2.87) | 2.44× (2.35–2.54) | 3.30× (3.23–3.38) | 2.87× (2.80–2.95) | 3.00× (2.89–3.12) | 3.07× (2.97–3.18) | 1.26× (1.22–1.30) | 1.38× (1.33–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.63–1.75) | 2.66× (2.58–2.75) | 2.31× (2.24–2.38) | 3.01× (2.93–3.10) | 2.90× (2.80–3.00) | 2.29× (2.20–2.37) | 2.34× (2.25–2.43) | 0.96× (0.93–0.99) | 1.05× (1.01–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.64× (1.55–1.74) | 3.20× (3.02–3.39) | 2.83× (2.65–3.02) | 2.95× (2.78–3.14) | 3.30× (3.12–3.50) | 3.92× (3.69–4.16) | 4.21× (3.95–4.48) | 1.65× (1.55–1.76) | 1.89× (1.77–2.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.48–1.57) | 3.05× (2.94–3.16) | 2.63× (2.52–2.73) | 3.61× (3.49–3.74) | 3.10× (2.91–3.31) | 3.49× (3.37–3.61) | 3.75× (3.62–3.88) | 1.47× (1.41–1.53) | 1.68× (1.62–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.78–1.93) | 2.98× (2.88–3.09) | 2.36× (2.30–2.43) | 3.31× (3.21–3.42) | 3.07× (2.94–3.20) | 2.65× (2.57–2.73) | 2.84× (2.76–2.93) | 1.11× (1.08–1.15) | 1.28× (1.24–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.84) | 3.00× (2.90–3.09) | 4.17× (4.06–4.29) | 3.45× (3.37–3.53) | 7.33× (7.15–7.52) | 2.57× (2.52–2.62) | 2.60× (2.55–2.64) | 1.17× (1.14–1.20) | 1.65× (1.62–1.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.23× (2.10–2.37) | 3.96× (3.87–4.06) | 2.65× (2.58–2.72) | 5.54× (5.42–5.67) | 1.92× (1.88–1.97) | 1.95× (1.89–2.00) | 0.88× (0.85–0.91) | 1.24× (1.20–1.27) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.44× (2.37–2.51) | 3.97× (3.86–4.09) | 2.73× (2.64–2.82) | 5.65× (5.53–5.78) | 1.96× (1.90–2.02) | 1.98× (1.92–2.04) | 0.89× (0.87–0.92) | 1.26× (1.23–1.29) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.23–2.30) | 4.52× (4.46–4.59) | 5.03× (4.97–5.10) | 5.44× (5.37–5.51) | 5.57× (5.50–5.64) | 5.33× (5.25–5.41) | 5.24× (5.18–5.29) | 1.88× (1.85–1.90) | 2.08× (2.04–2.12) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.79× (1.69–1.90) | 3.48× (3.37–3.58) | 3.85× (3.77–3.93) | 4.51× (4.38–4.66) | 4.11× (4.03–4.19) | 3.80× (3.71–3.90) | 3.74× (3.66–3.82) | 1.34× (1.31–1.37) | 1.49× (1.44–1.53) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.71× (1.63–1.80) | 2.75× (2.58–2.92) | 3.09× (3.00–3.18) | 3.32× (3.20–3.44) | 3.25× (3.10–3.41) | 2.32× (2.22–2.44) | 2.29× (2.18–2.40) | 0.82× (0.78–0.86) | 0.91× (0.86–0.96) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.57× (0.55–0.60) | 1.69× (1.68–1.70) | 1.37× (1.36–1.38) | 19.09× (18.98–19.21) | 0.47× (0.47–0.48) | 0.49× (0.48–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.36) | 0.44× (0.37–0.53) | 0.73× (0.71–0.75) | 0.61× (0.60–0.62) | 5.80× (5.68–5.92) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.82–0.85) | 1.44× (1.22–1.69) | 1.49× (1.46–1.53) | 1.30× (1.27–1.33) | 8.69× (8.60–8.78) | 0.21× (0.21–0.22) | 0.22× (0.22–0.22) | 0.33× (0.33–0.33) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.92) | 0.91× (0.91–0.92) | 4.82× (4.80–4.84) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.91× (0.91–0.92) | 4.77× (4.76–4.77) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.91× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.57× (0.56–0.57) | 2.19× (2.17–2.21) | 0.87× (0.86–0.88) | 10.34× (10.23–10.45) | 0.86× (0.85–0.87) | 0.89× (0.88–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.71) | 0.71× (0.64–0.79) | 1.65× (1.62–1.69) | 0.83× (0.82–0.85) | 6.00× (5.89–6.12) | 0.50× (0.49–0.51) | 0.51× (0.50–0.52) | 0.56× (0.55–0.56) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.66–0.71) | 0.71× (0.66–0.78) | 1.22× (1.16–1.28) | 0.75× (0.71–0.78) | 3.57× (3.42–3.73) | 0.29× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.75× (0.75–0.76) | 5.27× (5.26–5.29) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.45× (0.43–0.48) | 0.99× (0.97–1.00) | 0.78× (0.75–0.81) | 3.42× (3.38–3.47) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.68–0.74) | 0.51× (0.49–0.52) | 0.96× (0.93–0.99) | 0.89× (0.85–0.94) | 2.80× (2.71–2.90) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.85–0.86) | 5.33× (5.30–5.36) | 0.34× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.51× (0.50–0.52) | 0.39× (0.36–0.42) | 0.91× (0.90–0.92) | 0.77× (0.75–0.79) | 3.12× (3.08–3.15) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.64–0.67) | 0.53× (0.49–0.57) | 0.86× (0.84–0.87) | 0.88× (0.85–0.91) | 2.47× (2.43–2.51) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.26× (0.24–0.27) | 1.26× (1.25–1.26) | 0.91× (0.91–0.91) | 6.30× (6.28–6.33) | 0.42× (0.42–0.43) | 0.44× (0.44–0.44) | 1.08× (1.07–1.08) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.88–0.89) | 6.08× (6.06–6.10) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.88× (0.87–0.88) | 6.06× (6.04–6.08) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.74× (0.73–0.74) | 7.05× (7.01–7.09) | 0.44× (0.43–0.44) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.53) | 0.49× (0.44–0.54) | 1.12× (1.07–1.17) | 0.77× (0.74–0.81) | 3.73× (3.57–3.90) | 0.23× (0.22–0.24) | 0.24× (0.23–0.26) | 0.36× (0.35–0.38) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.44× (0.40–0.48) | 0.93× (0.91–0.95) | 0.74× (0.70–0.78) | 2.38× (2.34–2.42) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 748 | 1.34 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 898 | 2.05 | 1.48× (1.45–1.51) | 62% | 1.06× (1.02–1.09) | 1.08× (1.04–1.11) |
| 4: all 4 CPUs, sharing SMT siblings | 1,718 | 2.00 | 1.45× (1.42–1.48) | 58% | 1.30× (1.20–1.40) | 1.77× (1.67–1.87) |

**Best:** mibz2 at 4 threads (1,718 MB/s); lbzip2 at 4 threads (222 MB/s); pbz2 at 4 threads (336 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 1.18, lbzip2 1t 0.07, lbzip2 2t 0.21, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.37, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 15%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.30 | 0.01 | 0.06 | 0.122 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3742 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 51.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.6% |
| MTF + RLE2 | 1.60 | 18.9% |
| T-vector build | 1.52 | 17.9% |
| walk (the one each build uses) | 4.27 | 50.4% |
| of which: segment assembly | 0.17 | 2.0% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.46 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.062 | (in its total) | 2.73× (2.70–2.76) |  |
| walk | 1.062 | 2.062 | (in its total) | 1.96× (1.94–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.040 | 0.043 | (in its total) | 1.09× (1.05–1.13) |  |
| inverse BWT, total | 1.492 | 3.167 | 1.890 | 2.14× (2.12–2.16) | 1.27× (1.26–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 42m37s ± 5m25s |
| 4 threads | 18m13s ± 2m41s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m57s ± 1m40s |
| the scanner alone (its serial part) | 6m15s ± 30.2s |
| the workers alone, over 4 | 10m57s ± 1m40s |

At 4 threads the workers bound it. Per byte: the scanner 3.6 ns a byte of bz2, the workers 1.44 ns a byte of output at 4 threads (CPU, summed over them), 1.19 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3742.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3364/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`7cfe1c5`](<https://github.com/lmmx/mibz2/commit/7cfe1c5c9405fcc6d336d254dd7c92a5e803ba57>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49333755365>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.478 s | 439 | 6.6 | 3.25× (3.12–3.38) | 7.52× (7.25–7.80) | 7.75× (7.47–8.03) | 8.79× (8.47–9.13) | 7.66× (7.30–8.04) | 8.10× (7.70–8.52) | 7.81× (7.48–8.15) | 2.44× (2.32–2.56) | 2.69× (2.58–2.80) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.268 s | 782 | 7.2 | 3.35× (3.22–3.50) | 7.09× (6.87–7.32) | 8.02× (7.78–8.27) | 8.61× (8.40–8.83) | 7.52× (7.31–7.73) | 14.63× (14.32–14.94) | 14.10× (13.79–14.42) | 4.40× (4.32–4.48) | 4.86× (4.72–5.00) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.223 s | 940 | 11.3 | 3.36× (3.28–3.43) | 5.29× (5.09–5.51) | 6.22× (6.05–6.39) | 6.28× (6.06–6.51) | 6.12× (5.89–6.36) | 17.61× (17.24–17.99) | 16.98× (16.61–17.35) | 5.30× (5.16–5.43) | 5.85× (5.71–5.99) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,050 | 3.0 | 0.70× (0.69–0.71) | 3.98× (3.80–4.17) | 5.25× (5.18–5.33) | 4.33× (4.27–4.39) | 7.27× (7.13–7.42) | 3.23× (3.18–3.27) | 3.22× (3.18–3.28) | 1.17× (1.13–1.22) | 2.16× (2.13–2.19) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 917 | 3.6 | 0.57× (0.56–0.58) | 2.85× (2.72–2.99) | 5.91× (5.76–6.06) | 3.78× (3.69–3.87) | 6.14× (6.00–6.29) | 2.79× (2.74–2.84) | 2.79× (2.73–2.84) | 1.01× (0.97–1.06) | 1.86× (1.83–1.90) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 877 | 3.6 | 0.56× (0.54–0.57) | 2.76× (2.64–2.90) | 5.63× (5.42–5.84) | 3.63× (3.56–3.70) | 6.10× (5.92–6.29) | 2.70× (2.64–2.75) | 2.69× (2.64–2.75) | 0.98× (0.94–1.02) | 1.80× (1.77–1.84) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 650 | 4.7 | 2.98× (2.75–3.24) | 3.31× (3.03–3.61) | 3.97× (3.62–4.36) | 4.50× (4.14–4.88) | 4.87× (4.47–5.30) | 3.13× (2.83–3.45) | 2.49× (2.29–2.70) | 2.30× (2.11–2.50) | 3.26× (3.00–3.54) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 945 | 6.1 | 2.55× (2.31–2.81) | 3.12× (2.75–3.53) | 4.46× (4.15–4.79) | 3.89× (3.75–4.03) | 5.41× (5.10–5.74) | 4.59× (4.31–4.88) | 3.65× (3.47–3.85) | 3.37× (3.19–3.57) | 4.79× (4.55–5.04) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 893 | 12.0 | 2.16× (2.06–2.28) | 1.96× (1.84–2.09) | 3.33× (3.11–3.57) | 2.50× (2.37–2.63) | 4.59× (4.37–4.81) | 4.32× (4.07–4.58) | 3.44× (3.28–3.60) | 3.17× (3.04–3.31) | 4.50× (4.30–4.72) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.128 s | 62 | 46.6 | 1.52× (1.51–1.53) | 2.92× (2.83–3.01) | 2.59× (2.55–2.63) | 2.68× (2.66–2.70) | 3.08× (3.03–3.12) | 3.31× (3.28–3.34) | 3.45× (3.42–3.47) | 1.43× (1.35–1.52) | 1.57× (1.55–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.079 s | 101 | 52.4 | 1.39× (1.30–1.49) | 2.70× (2.51–2.89) | 2.48× (2.34–2.62) | 3.36× (3.07–3.67) | 3.06× (2.88–3.26) | 5.29× (4.94–5.68) | 5.52× (5.14–5.92) | 2.29× (2.24–2.34) | 2.51× (2.34–2.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.062 s | 129 | 68.0 | 1.54× (1.50–1.57) | 2.53× (2.40–2.66) | 2.52× (2.36–2.70) | 3.14× (3.04–3.25) | 3.38× (3.28–3.48) | 6.89× (6.76–7.02) | 7.18× (7.03–7.34) | 2.98× (2.80–3.17) | 3.27× (3.20–3.35) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.139 s | 69 | 42.2 | 1.66× (1.64–1.69) | 3.32× (3.25–3.38) | 2.84× (2.79–2.89) | 3.04× (2.98–3.11) | 3.44× (3.38–3.51) | 4.04× (3.98–4.10) | 4.44× (4.36–4.53) | 1.67× (1.64–1.70) | 1.97× (1.94–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.083 s | 116 | 47.5 | 1.55× (1.52–1.59) | 3.09× (3.03–3.15) | 2.78× (2.73–2.82) | 4.07× (3.96–4.18) | 3.49× (3.40–3.57) | 6.84× (6.69–6.99) | 7.52× (7.35–7.70) | 2.82× (2.77–2.89) | 3.33× (3.26–3.41) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.069 s | 138 | 65.6 | 1.66× (1.62–1.70) | 2.64× (2.54–2.73) | 2.57× (2.53–2.62) | 3.64× (3.55–3.74) | 3.35× (3.29–3.41) | 8.20× (8.07–8.33) | 9.02× (8.88–9.16) | 3.38× (3.31–3.46) | 3.99× (3.92–4.07) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 851 | 4.0 | 0.81× (0.80–0.82) | 3.51× (3.47–3.54) | 5.05× (5.00–5.09) | 4.00× (3.96–4.03) | 8.50× (8.36–8.64) | 2.95× (2.92–2.98) | 3.02× (2.99–3.05) | 1.19× (1.17–1.20) | 2.63× (2.60–2.65) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.016 s | 641 | 5.4 | 0.53× (0.51–0.55) | 2.62× (2.51–2.72) | 4.80× (4.47–5.15) | 3.00× (2.88–3.13) | 6.36× (6.07–6.66) | 2.20× (2.11–2.29) | 2.25× (2.16–2.34) | 0.88× (0.85–0.92) | 1.96× (1.88–2.04) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 647 | 5.2 | 0.54× (0.54–0.55) | 2.73× (2.61–2.86) | 4.69× (4.54–4.86) | 3.05× (3.01–3.09) | 6.55× (6.41–6.68) | 2.23× (2.20–2.27) | 2.29× (2.25–2.32) | 0.90× (0.89–0.91) | 1.99× (1.96–2.02) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.062 s | 255 | 11.6 | 2.32× (2.29–2.36) | 4.74× (4.69–4.78) | 5.20× (5.13–5.28) | 5.61× (5.54–5.68) | 5.71× (5.63–5.79) | 5.49× (5.43–5.56) | 5.69× (5.63–5.75) | 1.89× (1.87–1.92) | 2.20× (2.14–2.26) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.049 s | 327 | 15.9 | 1.63× (1.52–1.74) | 3.37× (3.24–3.51) | 4.02× (3.81–4.24) | 4.44× (4.15–4.76) | 4.49× (4.19–4.82) | 6.93× (6.48–7.41) | 7.18× (6.70–7.69) | 2.39× (2.23–2.56) | 2.78× (2.55–3.03) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 388 | 24.9 | 1.70× (1.65–1.76) | 2.69× (2.56–2.82) | 3.66× (3.54–3.77) | 3.97× (3.86–4.08) | 4.32× (4.21–4.43) | 8.39× (8.16–8.63) | 8.69× (8.37–9.02) | 2.89× (2.81–2.98) | 3.37× (3.18–3.56) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.24× (3.11–3.37) | 7.48× (7.21–7.75) | 7.71× (7.43–7.99) | 8.76× (8.44–9.10) | 7.63× (7.28–8.00) | 8.07× (7.67–8.49) | 7.78× (7.45–8.12) | 2.43× (2.32–2.55) | 2.67× (2.56–2.78) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.17× (3.09–3.24) | 7.24× (7.01–7.48) | 7.48× (7.30–7.67) | 8.75× (8.52–8.99) | 7.34× (7.14–7.54) | 7.55× (7.36–7.74) | 7.28× (7.12–7.44) | 2.27× (2.21–2.34) | 2.50× (2.45–2.54) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.27× (3.18–3.37) | 5.63× (5.40–5.87) | 5.93× (5.72–6.15) | 6.71× (6.46–6.97) | 5.82× (5.60–6.04) | 4.84× (4.72–4.96) | 4.66× (4.57–4.76) | 1.46× (1.42–1.49) | 1.60× (1.58–1.62) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.72–0.74) | 3.50× (3.45–3.55) | 4.64× (4.58–4.70) | 4.00× (3.94–4.05) | 6.65× (6.53–6.78) | 3.01× (2.96–3.05) | 3.01× (2.96–3.05) | 1.15× (1.11–1.20) | 1.95× (1.92–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.59–0.61) | 2.85× (2.76–2.94) | 5.00× (4.92–5.07) | 3.42× (3.35–3.50) | 5.49× (5.37–5.61) | 2.53× (2.49–2.57) | 2.53× (2.49–2.57) | 0.97× (0.93–1.01) | 1.64× (1.61–1.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.56–0.59) | 3.03× (2.97–3.09) | 4.94× (4.83–5.05) | 3.36× (3.30–3.42) | 5.55× (5.39–5.71) | 2.50× (2.46–2.55) | 2.50× (2.46–2.55) | 0.96× (0.92–1.00) | 1.63× (1.60–1.66) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.86× (2.64–3.09) | 3.10× (2.86–3.36) | 3.65× (3.37–3.96) | 4.27× (3.95–4.63) | 4.62× (4.26–5.02) | 2.99× (2.72–3.29) | 2.39× (2.21–2.59) | 2.21× (2.04–2.40) | 2.87× (2.66–3.11) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.46× (2.40–2.51) | 2.68× (2.60–2.76) | 3.54× (3.47–3.61) | 3.59× (3.54–3.65) | 3.80× (3.73–3.88) | 2.38× (2.27–2.49) | 1.91× (1.87–1.94) | 1.76× (1.72–1.80) | 2.29× (2.25–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.10–2.28) | 1.84× (1.77–1.92) | 2.40× (2.32–2.47) | 2.27× (2.18–2.36) | 2.27× (2.19–2.36) | 1.22× (1.16–1.28) | 0.98× (0.94–1.01) | 0.90× (0.87–0.94) | 1.17× (1.13–1.22) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.51–1.52) | 2.86× (2.77–2.95) | 2.52× (2.49–2.55) | 2.65× (2.63–2.67) | 3.04× (3.00–3.09) | 3.27× (3.24–3.30) | 3.41× (3.38–3.44) | 1.42× (1.34–1.51) | 1.51× (1.50–1.53) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.39× (1.31–1.47) | 2.65× (2.52–2.78) | 2.28× (2.17–2.40) | 3.13× (2.96–3.31) | 2.70× (2.57–2.83) | 2.87× (2.70–3.05) | 2.99× (2.81–3.18) | 1.25× (1.23–1.26) | 1.33× (1.25–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.65× (1.62–1.69) | 2.73× (2.50–2.97) | 2.20× (2.15–2.26) | 3.00× (2.93–3.08) | 2.90× (2.78–3.03) | 2.26× (2.24–2.28) | 2.36× (2.34–2.38) | 0.98× (0.92–1.05) | 1.05× (1.03–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.62–1.68) | 3.25× (3.19–3.32) | 2.77× (2.72–2.82) | 3.01× (2.94–3.08) | 3.40× (3.34–3.47) | 3.99× (3.92–4.06) | 4.39× (4.29–4.48) | 1.66× (1.63–1.69) | 1.90× (1.87–1.93) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.52–1.57) | 3.04× (3.01–3.08) | 2.56× (2.54–2.58) | 3.71× (3.66–3.76) | 3.11× (3.03–3.18) | 3.58× (3.53–3.63) | 3.93× (3.86–4.00) | 1.48× (1.45–1.52) | 1.70× (1.67–1.73) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.78–1.87) | 2.92× (2.81–3.05) | 2.24× (2.16–2.32) | 3.28× (3.19–3.37) | 2.97× (2.89–3.06) | 2.61× (2.56–2.66) | 2.87× (2.82–2.92) | 1.08× (1.05–1.11) | 1.24× (1.22–1.27) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.85) | 3.07× (3.03–3.10) | 4.24× (4.19–4.29) | 3.54× (3.51–3.58) | 7.38× (7.26–7.50) | 2.66× (2.63–2.69) | 2.72× (2.70–2.75) | 1.16× (1.15–1.18) | 1.72× (1.70–1.73) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.22× (2.15–2.30) | 3.89× (3.75–4.04) | 2.70× (2.61–2.79) | 5.47× (5.27–5.68) | 1.96× (1.89–2.02) | 2.00× (1.94–2.06) | 0.85× (0.83–0.88) | 1.26× (1.22–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.57× (2.42–2.73) | 3.97× (3.92–4.03) | 2.79× (2.76–2.83) | 5.74× (5.62–5.86) | 2.03× (2.00–2.06) | 2.07× (2.04–2.10) | 0.88× (0.87–0.90) | 1.31× (1.28–1.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.25–2.31) | 4.51× (4.47–4.54) | 5.01× (4.94–5.08) | 5.46× (5.40–5.53) | 5.56× (5.48–5.63) | 5.35× (5.29–5.41) | 5.54× (5.48–5.59) | 1.86× (1.84–1.89) | 2.09× (2.05–2.12) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.76× (1.74–1.79) | 3.48× (3.38–3.59) | 3.86× (3.79–3.92) | 4.52× (4.44–4.61) | 4.14× (4.06–4.23) | 3.89× (3.83–3.96) | 4.03× (3.95–4.11) | 1.36× (1.34–1.38) | 1.52× (1.49–1.55) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.83× (1.79–1.87) | 2.81× (2.71–2.92) | 3.21× (3.05–3.37) | 3.52× (3.46–3.58) | 3.37× (3.23–3.51) | 2.51× (2.47–2.54) | 2.59× (2.54–2.65) | 0.87× (0.86–0.88) | 0.98× (0.95–1.01) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.32× (0.31–0.33) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.41× (11.39–11.43) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.49× (0.42–0.57) | 0.73× (0.71–0.75) | 0.61× (0.60–0.63) | 5.78× (5.63–5.94) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 86 MB | 0.36× (0.34–0.37) | 0.50× (0.41–0.60) | 0.63× (0.60–0.67) | 0.56× (0.54–0.59) | 3.70× (3.54–3.87) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.18× (0.17–0.18) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.83–4.86) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.94× (1.94–1.95) | 0.92× (0.91–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.24× (2.23–2.25) | 0.87× (0.87–0.88) | 10.54× (10.50–10.58) | 0.87× (0.86–0.87) | 0.91× (0.90–0.92) | 0.98× (0.98–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.70× (0.64–0.77) | 1.70× (1.67–1.74) | 0.85× (0.83–0.87) | 6.17× (6.04–6.30) | 0.51× (0.50–0.52) | 0.53× (0.52–0.54) | 0.57× (0.56–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.68–0.72) | 0.74× (0.69–0.80) | 1.25× (1.24–1.27) | 0.78× (0.77–0.79) | 3.72× (3.66–3.78) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.12× (5.11–5.13) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.49× (0.48–0.51) | 0.41× (0.38–0.44) | 0.89× (0.87–0.92) | 0.70× (0.68–0.73) | 3.08× (2.99–3.17) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.64–0.66) | 0.46× (0.45–0.47) | 0.88× (0.87–0.90) | 0.81× (0.79–0.83) | 2.56× (2.51–2.60) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.16× (5.15–5.17) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.46× (0.45–0.48) | 0.35× (0.32–0.38) | 0.83× (0.79–0.86) | 0.68× (0.64–0.72) | 2.83× (2.72–2.95) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.28× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.60) | 0.47× (0.44–0.50) | 0.79× (0.78–0.80) | 0.78× (0.77–0.80) | 2.27× (2.25–2.30) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.25) | 1.29× (1.28–1.29) | 0.92× (0.92–0.93) | 6.42× (6.39–6.44) | 0.43× (0.42–0.43) | 0.45× (0.45–0.46) | 1.10× (1.09–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.89) | 6.13× (6.11–6.14) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.85) | 0.88× (0.88–0.89) | 6.12× (6.11–6.13) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.74× (0.73–0.74) | 7.02× (7.01–7.03) | 0.43× (0.42–0.43) | 0.46× (0.45–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.52) | 0.45× (0.42–0.49) | 1.13× (1.09–1.17) | 0.77× (0.73–0.80) | 3.71× (3.58–3.84) | 0.23× (0.22–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.50) | 0.44× (0.39–0.48) | 0.89× (0.87–0.91) | 0.74× (0.71–0.77) | 2.30× (2.24–2.36) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 439 | 2.29 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 782 | 2.51 | 1.07× (1.02–1.12) | 90% | 1.03× (1.01–1.05) | 1.04× (1.03–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 940 | 3.94 | 1.67× (1.60–1.74) | 54% | 1.26× (1.22–1.29) | 1.69× (1.66–1.71) |

**Best:** mibz2 at 4 threads (940 MB/s); lbzip2 at 4 threads (174 MB/s); pbz2 at 4 threads (278 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.74, mibz2 4t 1.03, lbzip2 1t 0.07, lbzip2 2t 0.23, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 12%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.65 | 0.02 | 0.09 | 0.223 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2868 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m07s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.6% |
| MTF + RLE2 | 1.47 | 17.4% |
| T-vector build | 1.51 | 18.0% |
| walk (the one each build uses) | 4.35 | 51.6% |
| of which: segment assembly | 0.20 | 2.4% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.43 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.513 | 1.368 | (in its total) | 2.66× (2.63–2.68) |  |
| walk | 1.369 | 2.654 | (in its total) | 1.93× (1.90–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.064 | 0.058 | (in its total) | 0.89× (0.85–0.93) |  |
| inverse BWT, total | 1.947 | 4.081 | 2.478 | 2.08× (2.05–2.11) | 1.27× (1.25–1.29) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h11m ± 9m16s |
| 4 threads | 32m44s ± 4m39s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m26s ± 3m20s |
| the scanner alone (its serial part) | 9m19s ± 32.2s |
| the workers alone, over 4 | 23m25s ± 3m20s |

At 4 threads the workers bound it. Per byte: the scanner 5.4 ns a byte of bz2, the workers 3.07 ns a byte of output at 4 threads (CPU, summed over them), 2.03 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2868.0 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

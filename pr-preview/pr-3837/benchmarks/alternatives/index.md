# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3837/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`043e951`](<https://github.com/lmmx/mibz2/commit/043e951af30b9b56882ee4d9a30bb1ebfa545626>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50676610672>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.367 s | 570 | 4.3 | 4.10× (4.07–4.13) | 9.39× (9.28–9.50) | 9.68× (9.59–9.76) | 10.50× (10.41–10.58) | 9.47× (9.40–9.54) | 10.31× (10.21–10.40) | 9.54× (9.42–9.67) | 3.07× (3.05–3.08) | 3.59× (3.56–3.62) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.257 s | 816 | 5.9 | 3.20× (3.05–3.35) | 6.92× (6.52–7.35) | 7.91× (7.61–8.21) | 7.81× (7.48–8.15) | 7.04× (6.70–7.40) | 14.24× (13.58–14.93) | 13.18× (12.62–13.77) | 4.24× (4.04–4.44) | 4.96× (4.73–5.21) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.153 s | 1,369 | 6.2 | 4.64× (4.52–4.75) | 7.13× (6.96–7.29) | 9.17× (8.73–9.63) | 8.21× (7.88–8.56) | 8.18× (8.01–8.36) | 24.73× (24.34–25.13) | 22.90× (22.54–23.26) | 7.36× (7.25–7.47) | 8.62× (8.49–8.75) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,108 | 2.5 | 0.68× (0.67–0.69) | 4.24× (4.03–4.47) | 5.12× (4.97–5.28) | 4.06× (4.03–4.08) | 7.13× (7.08–7.18) | 3.38× (3.36–3.41) | 3.02× (3.00–3.04) | 1.15× (1.13–1.17) | 1.71× (1.70–1.72) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 946 | 2.9 | 0.56× (0.54–0.57) | 2.91× (2.88–2.95) | 5.88× (5.73–6.04) | 3.49× (3.44–3.53) | 5.96× (5.92–6.01) | 2.88× (2.85–2.92) | 2.57× (2.54–2.61) | 0.98× (0.96–1.00) | 1.46× (1.44–1.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 911 | 3.0 | 0.54× (0.53–0.55) | 2.80× (2.76–2.84) | 5.59× (5.46–5.72) | 3.32× (3.28–3.37) | 5.76× (5.68–5.85) | 2.76× (2.72–2.80) | 2.46× (2.43–2.50) | 0.94× (0.92–0.95) | 1.39× (1.37–1.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 648 | 4.0 | 2.89× (2.85–2.94) | 3.34× (3.29–3.40) | 4.28× (4.21–4.35) | 4.21× (4.14–4.28) | 4.61× (4.55–4.68) | 2.82× (2.77–2.87) | 2.34× (2.30–2.38) | 2.23× (2.19–2.27) | 3.33× (3.27–3.39) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 940 | 5.3 | 2.21× (1.91–2.55) | 2.89× (2.50–3.35) | 4.04× (3.50–4.67) | 3.52× (3.32–3.72) | 4.78× (4.15–5.52) | 3.80× (3.30–4.39) | 3.15× (2.73–3.64) | 3.01× (2.60–3.47) | 4.49× (3.89–5.19) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 820 | 10.5 | 1.95× (1.88–2.03) | 2.10× (1.92–2.30) | 3.20× (3.06–3.35) | 2.39× (2.25–2.54) | 4.16× (4.03–4.28) | 3.62× (3.51–3.73) | 3.00× (2.91–3.09) | 2.86× (2.77–2.96) | 4.28× (4.15–4.41) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 68 | 36.9 | 1.48× (1.46–1.49) | 2.97× (2.92–3.02) | 2.65× (2.61–2.69) | 2.70× (2.67–2.72) | 3.15× (3.13–3.17) | 3.44× (3.41–3.47) | 3.43× (3.40–3.46) | 1.34× (1.33–1.35) | 1.55× (1.53–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.071 s | 112 | 40.8 | 1.45× (1.42–1.49) | 2.88× (2.80–2.97) | 2.70× (2.60–2.81) | 3.46× (3.39–3.53) | 3.37× (3.30–3.44) | 5.79× (5.66–5.91) | 5.77× (5.65–5.89) | 2.25× (2.21–2.30) | 2.61× (2.55–2.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 55.0 | 1.51× (1.48–1.54) | 2.50× (2.46–2.54) | 2.41× (2.34–2.48) | 2.98× (2.90–3.06) | 3.34× (3.28–3.39) | 7.01× (6.91–7.10) | 6.99× (6.89–7.08) | 2.73× (2.68–2.78) | 3.16× (3.10–3.22) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.133 s | 72 | 34.4 | 1.56× (1.55–1.58) | 3.32× (3.27–3.37) | 2.80× (2.76–2.83) | 2.85× (2.83–2.86) | 3.36× (3.33–3.38) | 3.95× (3.93–3.97) | 4.18× (4.16–4.20) | 1.53× (1.51–1.54) | 1.84× (1.83–1.85) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 121 | 38.2 | 1.49× (1.45–1.53) | 3.11× (3.03–3.19) | 2.76× (2.68–2.83) | 3.75× (3.65–3.85) | 3.42× (3.35–3.49) | 6.61× (6.47–6.75) | 7.00× (6.86–7.14) | 2.55× (2.50–2.61) | 3.08× (3.01–3.14) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 145 | 54.7 | 1.64× (1.60–1.68) | 2.68× (2.60–2.77) | 2.55× (2.49–2.62) | 3.61× (3.34–3.91) | 3.36× (3.20–3.54) | 7.93× (7.79–8.08) | 8.40× (8.23–8.57) | 3.07× (3.00–3.14) | 3.69× (3.61–3.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 893 | 3.2 | 0.80× (0.78–0.81) | 3.72× (3.52–3.94) | 5.33× (5.23–5.43) | 3.75× (3.67–3.82) | 8.28× (8.12–8.45) | 3.05× (2.99–3.11) | 2.79× (2.74–2.85) | 1.19× (1.18–1.21) | 1.83× (1.80–1.87) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 690 | 4.2 | 0.55× (0.54–0.56) | 2.85× (2.82–2.87) | 4.95× (4.77–5.13) | 2.98× (2.95–3.01) | 6.40× (6.32–6.48) | 2.38× (2.36–2.40) | 2.18× (2.16–2.20) | 0.93× (0.92–0.93) | 1.43× (1.42–1.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 654 | 4.4 | 0.53× (0.52–0.54) | 2.70× (2.64–2.75) | 4.61× (4.52–4.69) | 2.78× (2.74–2.83) | 6.04× (5.94–6.14) | 2.24× (2.20–2.28) | 2.05× (2.02–2.09) | 0.88× (0.86–0.89) | 1.35× (1.32–1.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 269 | 9.4 | 2.49× (2.38–2.61) | 4.91× (4.67–5.16) | 5.38× (5.11–5.66) | 5.35× (5.10–5.61) | 5.58× (5.31–5.87) | 6.07× (5.77–6.38) | 5.52× (5.26–5.80) | 1.89× (1.81–1.98) | 2.37× (2.26–2.50) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.047 s | 338 | 13.0 | 1.79× (1.52–2.11) | 3.50× (3.30–3.72) | 4.25× (3.87–4.65) | 4.42× (3.77–5.19) | 4.38× (3.97–4.83) | 7.47× (6.79–8.22) | 6.80× (6.18–7.49) | 2.33× (2.12–2.57) | 2.92× (2.66–3.22) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 389 | 21.0 | 1.74× (1.66–1.84) | 2.65× (2.54–2.77) | 3.54× (3.35–3.74) | 3.71× (3.54–3.89) | 4.02× (3.90–4.14) | 8.91× (8.65–9.17) | 8.11× (7.86–8.37) | 2.78× (2.70–2.86) | 3.49× (3.37–3.61) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.08× (4.05–4.11) | 9.34× (9.23–9.45) | 9.62× (9.53–9.70) | 10.44× (10.36–10.53) | 9.42× (9.36–9.49) | 10.25× (10.16–10.35) | 9.49× (9.37–9.62) | 3.06× (3.04–3.07) | 3.56× (3.54–3.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.05–3.15) | 6.99× (6.86–7.12) | 7.32× (7.15–7.50) | 8.01× (7.88–8.14) | 6.91× (6.79–7.02) | 7.41× (7.31–7.52) | 6.86× (6.76–6.97) | 2.21× (2.17–2.24) | 2.58× (2.53–2.62) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.75× (4.69–4.82) | 8.01× (7.87–8.16) | 8.74× (8.55–8.93) | 9.13× (8.93–9.34) | 8.12× (7.95–8.30) | 7.16× (7.08–7.24) | 6.63× (6.53–6.74) | 2.13× (2.11–2.16) | 2.49× (2.46–2.52) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.69–0.72) | 3.65× (3.61–3.69) | 4.57× (4.53–4.61) | 3.74× (3.71–3.77) | 6.50× (6.46–6.54) | 3.13× (3.11–3.16) | 2.81× (2.79–2.83) | 1.14× (1.12–1.15) | 1.21× (1.17–1.25) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.94× (2.90–2.98) | 5.19× (5.09–5.30) | 3.18× (3.14–3.22) | 5.35× (5.32–5.38) | 2.62× (2.60–2.65) | 2.35× (2.33–2.38) | 0.95× (0.93–0.97) | 1.01× (0.98–1.04) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 3.14× (3.09–3.19) | 5.04× (4.93–5.15) | 3.08× (3.03–3.13) | 5.23× (5.13–5.33) | 2.55× (2.51–2.59) | 2.29× (2.25–2.32) | 0.92× (0.91–0.94) | 0.98× (0.95–1.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.78× (2.74–2.82) | 3.06× (3.02–3.11) | 3.84× (3.79–3.88) | 4.01× (3.95–4.08) | 4.39× (4.33–4.45) | 2.71× (2.66–2.76) | 2.26× (2.22–2.30) | 2.15× (2.12–2.19) | 2.98× (2.92–3.04) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.32× (2.29–2.35) | 2.59× (2.54–2.65) | 3.19× (3.13–3.24) | 3.27× (3.23–3.31) | 3.52× (3.47–3.57) | 2.08× (2.04–2.12) | 1.73× (1.70–1.77) | 1.65× (1.62–1.68) | 2.29× (2.25–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.07× (2.00–2.15) | 1.82× (1.75–1.89) | 2.27× (2.18–2.37) | 2.16× (2.06–2.26) | 2.17× (2.09–2.25) | 1.06× (1.03–1.10) | 0.89× (0.86–0.91) | 0.84× (0.82–0.87) | 1.17× (1.13–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.45–1.48) | 2.90× (2.86–2.94) | 2.60× (2.56–2.63) | 2.67× (2.64–2.69) | 3.11× (3.09–3.14) | 3.40× (3.37–3.43) | 3.39× (3.36–3.41) | 1.33× (1.32–1.35) | 1.51× (1.50–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.40–1.43) | 2.77× (2.73–2.80) | 2.44× (2.41–2.47) | 3.23× (3.20–3.26) | 2.89× (2.85–2.92) | 3.08× (3.05–3.12) | 3.07× (3.04–3.11) | 1.21× (1.20–1.22) | 1.37× (1.35–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.61× (1.56–1.67) | 2.57× (2.54–2.61) | 2.10× (2.07–2.12) | 2.86× (2.82–2.90) | 2.74× (2.71–2.78) | 2.28× (2.25–2.30) | 2.27× (2.24–2.30) | 0.89× (0.88–0.90) | 1.01× (1.00–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.54–1.57) | 3.25× (3.21–3.29) | 2.74× (2.71–2.78) | 2.82× (2.80–2.84) | 3.32× (3.30–3.35) | 3.90× (3.88–3.92) | 4.13× (4.11–4.16) | 1.52× (1.50–1.53) | 1.79× (1.79–1.80) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.47–1.51) | 3.10× (3.01–3.19) | 2.56× (2.52–2.59) | 3.55× (3.50–3.59) | 3.06× (3.02–3.09) | 3.52× (3.48–3.56) | 3.72× (3.69–3.76) | 1.37× (1.35–1.39) | 1.62× (1.60–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.76× (1.74–1.79) | 2.82× (2.77–2.87) | 2.15× (2.10–2.20) | 3.07× (2.98–3.15) | 2.79× (2.73–2.85) | 2.48× (2.43–2.52) | 2.62× (2.58–2.66) | 0.96× (0.95–0.98) | 1.14× (1.12–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.81–0.84) | 3.21× (3.15–3.28) | 4.19× (4.11–4.28) | 3.34× (3.28–3.40) | 7.21× (7.09–7.33) | 2.75× (2.71–2.80) | 2.53× (2.49–2.57) | 1.17× (1.15–1.18) | 1.15× (1.10–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.60–0.61) | 2.42× (2.39–2.45) | 4.12× (4.07–4.18) | 2.67× (2.64–2.70) | 5.48× (5.42–5.54) | 2.10× (2.09–2.12) | 1.93× (1.92–1.95) | 0.89× (0.88–0.90) | 0.88× (0.84–0.92) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.52× (2.48–2.57) | 3.93× (3.85–4.01) | 2.56× (2.52–2.60) | 5.29× (5.20–5.38) | 2.03× (1.99–2.06) | 1.86× (1.83–1.89) | 0.86× (0.84–0.88) | 0.85× (0.81–0.90) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.44× (2.34–2.55) | 4.69× (4.47–4.92) | 5.14× (4.89–5.40) | 5.20× (4.97–5.45) | 5.43× (5.18–5.70) | 5.90× (5.62–6.19) | 5.37× (5.13–5.63) | 1.86× (1.78–1.95) | 2.26× (2.15–2.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.90× (1.84–1.96) | 3.65× (3.50–3.81) | 4.01× (3.85–4.18) | 4.37× (4.25–4.48) | 4.06× (3.96–4.16) | 4.29× (4.19–4.40) | 3.91× (3.82–4.01) | 1.36× (1.32–1.39) | 1.65× (1.60–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.86× (1.81–1.91) | 2.80× (2.74–2.87) | 3.07× (3.00–3.15) | 3.24× (3.19–3.30) | 3.12× (3.06–3.18) | 2.69× (2.63–2.74) | 2.45× (2.39–2.50) | 0.85× (0.83–0.87) | 1.03× (1.01–1.05) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.52× (0.50–0.54) | 1.68× (1.68–1.69) | 1.36× (1.35–1.37) | 19.03× (18.93–19.14) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.73× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.56× (0.48–0.65) | 0.73× (0.71–0.75) | 0.61× (0.59–0.64) | 5.77× (5.57–5.97) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.83–0.86) | 1.69× (1.41–2.02) | 1.50× (1.49–1.52) | 1.33× (1.27–1.39) | 8.74× (8.61–8.88) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.33) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.92) | 0.91× (0.91–0.92) | 4.80× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.78× (4.77–4.79) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.77–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.68) | 0.56× (0.56–0.57) | 2.17× (2.16–2.19) | 0.86× (0.85–0.87) | 10.26× (10.19–10.34) | 0.86× (0.85–0.86) | 0.87× (0.86–0.88) | 0.95× (0.94–0.96) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.73) | 0.74× (0.69–0.79) | 1.68× (1.64–1.71) | 0.85× (0.83–0.87) | 6.07× (5.95–6.20) | 0.51× (0.49–0.52) | 0.51× (0.50–0.52) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.70× (0.66–0.73) | 0.76× (0.70–0.83) | 1.24× (1.18–1.30) | 0.77× (0.73–0.80) | 3.63× (3.48–3.78) | 0.29× (0.28–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.27× (5.26–5.28) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.57× (0.55–0.58) | 0.46× (0.43–0.48) | 1.00× (0.98–1.02) | 0.80× (0.78–0.82) | 3.47× (3.40–3.53) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.70–0.73) | 0.51× (0.50–0.52) | 0.98× (0.97–0.98) | 0.92× (0.91–0.93) | 2.84× (2.81–2.86) | 0.18× (0.17–0.18) | 0.18× (0.18–0.18) | 0.27× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.85–0.86) | 5.30× (5.30–5.31) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.52–0.55) | 0.40× (0.36–0.43) | 0.92× (0.91–0.93) | 0.78× (0.74–0.81) | 3.16× (3.12–3.21) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.67) | 0.53× (0.51–0.56) | 0.87× (0.85–0.88) | 0.87× (0.85–0.89) | 2.50× (2.46–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.24× (0.24–0.24) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.33× (6.30–6.36) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.30× (0.30–0.30) | 0.23× (0.23–0.24) | 1.85× (1.84–1.86) | 0.90× (0.90–0.91) | 6.13× (6.10–6.17) | 0.41× (0.41–0.42) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.89–0.90) | 6.08× (6.04–6.11) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.74× (0.73–0.74) | 7.02× (7.00–7.04) | 0.44× (0.43–0.44) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.51–0.54) | 0.48× (0.43–0.52) | 1.15× (1.12–1.18) | 0.80× (0.77–0.83) | 3.83× (3.71–3.96) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.37× (0.36–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.54) | 0.54× (0.50–0.57) | 0.93× (0.90–0.96) | 0.77× (0.75–0.79) | 2.39× (2.32–2.47) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 570 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 816 | 2.42 | 1.38× (1.36–1.41) | 69% | 1.04× (1.02–1.05) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,369 | 2.52 | 1.43× (1.41–1.45) | 60% | 1.23× (1.21–1.25) | 1.67× (1.64–1.69) |

**Best:** mibz2 at 4 threads (1,369 MB/s); lbzip2 at 4 threads (193 MB/s); pbz2 at 4 threads (297 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.71, mibz2 4t 1.24, lbzip2 1t 0.09, lbzip2 2t 0.38, lbzip2 4t 0.53, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 14%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.38 | 0.03 | 0.08 | 0.153 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2445 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.53 | 8.4% |
| MTF + RLE2 | 1.14 | 18.0% |
| T-vector build | 1.16 | 18.3% |
| walk (the one each build uses) | 3.22 | 50.8% |
| of which: segment assembly | 0.12 | 1.9% |
| RLE1 | 0.09 | 1.5% |
| CRC | 0.19 | 3.1% |
| **total** | 6.34 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.486 | 1.310 | (in its total) | 2.69× (2.68–2.70) |  |
| walk | 1.253 | 2.655 | (in its total) | 2.13× (2.11–2.14) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.047 | 0.055 | (in its total) | 1.16× (1.14–1.19) |  |
| inverse BWT, total | 1.787 | 4.020 | 3.304 | 2.25× (2.24–2.27) | 1.86× (1.84–1.87) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m32s ± 6m30s |
| 4 threads | 22m19s ± 3m09s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m43s ± 1m56s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 13m43s ± 1m56s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.80 ns a byte of output at 4 threads (CPU, summed over them), 1.52 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 8 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2445.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

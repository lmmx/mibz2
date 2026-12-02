# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2401/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`ff7a43d`](<https://github.com/lmmx/mibz2/commit/ff7a43d2d0d2274a6e41eca021ddb20a7dc7654f>) (2026-12-02).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46954085079>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.471 s | 445 | 6.6 | 3.35× (3.28–3.42) | 7.66× (7.45–7.88) | 7.87× (7.75–7.99) | 8.51× (8.36–8.66) | 7.95× (7.68–8.24) | 8.39× (8.24–8.55) | 7.75× (7.45–8.06) | 2.46× (2.41–2.51) | 2.85× (2.74–2.96) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.273 s | 767 | 7.3 | 3.38× (3.16–3.62) | 7.41× (7.06–7.78) | 8.27× (7.92–8.62) | 8.00× (7.71–8.31) | 7.26× (7.04–7.50) | 14.38× (13.89–14.88) | 13.28× (12.84–13.73) | 4.22× (4.11–4.32) | 4.89× (4.64–5.15) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.220 s | 954 | 11.5 | 3.49× (3.37–3.61) | 5.42× (5.15–5.70) | 6.90× (6.50–7.33) | 6.11× (5.93–6.30) | 6.20× (6.03–6.37) | 17.97× (17.65–18.30) | 16.60× (16.02–17.19) | 5.27× (5.17–5.38) | 6.11× (5.87–6.35) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,047 | 3.1 | 0.66× (0.65–0.68) | 4.24× (4.07–4.42) | 5.21× (5.11–5.32) | 3.93× (3.85–4.02) | 6.80× (6.66–6.93) | 3.26× (3.18–3.35) | 2.92× (2.85–3.00) | 1.18× (1.13–1.24) | 1.64× (1.60–1.68) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 930 | 3.6 | 0.57× (0.55–0.59) | 2.85× (2.77–2.94) | 6.02× (5.81–6.23) | 3.43× (3.34–3.52) | 5.88× (5.75–6.02) | 2.83× (2.75–2.91) | 2.54× (2.47–2.60) | 1.03× (0.98–1.07) | 1.42× (1.38–1.47) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 932 | 3.5 | 0.57× (0.56–0.59) | 2.89× (2.84–2.93) | 6.05× (5.91–6.19) | 3.43× (3.38–3.48) | 5.91× (5.82–6.00) | 2.85× (2.81–2.89) | 2.55× (2.51–2.59) | 1.03× (0.99–1.07) | 1.43× (1.41–1.45) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.032 s | 608 | 5.1 | 2.85× (2.79–2.91) | 3.17× (3.12–3.22) | 4.15× (3.97–4.33) | 4.06× (4.00–4.12) | 4.45× (4.36–4.55) | 2.70× (2.66–2.75) | 2.25× (2.21–2.28) | 2.18× (2.14–2.23) | 3.16× (3.11–3.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 933 | 6.1 | 2.60× (2.41–2.82) | 3.10× (2.84–3.38) | 4.78× (4.50–5.07) | 3.99× (3.41–4.68) | 5.32× (5.03–5.64) | 4.23× (4.02–4.45) | 3.51× (3.31–3.72) | 3.41× (3.22–3.62) | 4.93× (4.66–5.23) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.021 s | 931 | 11.1 | 2.37× (2.19–2.57) | 2.41× (2.25–2.58) | 3.59× (3.38–3.82) | 2.60× (2.39–2.82) | 4.79× (4.48–5.11) | 4.09× (3.80–4.41) | 3.40× (3.16–3.66) | 3.30× (3.04–3.58) | 4.78× (4.43–5.15) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.123 s | 65 | 45.7 | 1.50× (1.47–1.53) | 2.94× (2.88–3.01) | 2.69× (2.61–2.78) | 2.66× (2.60–2.73) | 3.12× (3.06–3.19) | 3.43× (3.38–3.48) | 3.40× (3.33–3.47) | 1.36× (1.33–1.39) | 1.56× (1.53–1.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.070 s | 114 | 49.3 | 1.48× (1.41–1.55) | 3.46× (2.71–4.40) | 2.82× (2.68–2.97) | 3.53× (3.39–3.68) | 3.39× (3.27–3.51) | 5.84× (5.59–6.11) | 5.79× (5.52–6.08) | 2.32× (2.21–2.44) | 2.65× (2.52–2.78) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.058 s | 139 | 65.1 | 1.59× (1.54–1.64) | 2.63× (2.51–2.75) | 2.71× (2.48–2.97) | 3.32× (3.09–3.55) | 3.60× (3.44–3.76) | 7.29× (7.09–7.49) | 7.22× (7.00–7.46) | 2.89× (2.80–2.99) | 3.30× (3.22–3.39) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.137 s | 70 | 42.4 | 1.60× (1.58–1.62) | 3.31× (3.27–3.35) | 2.86× (2.77–2.95) | 2.89× (2.82–2.96) | 3.39× (3.29–3.49) | 3.97× (3.91–4.03) | 4.24× (4.16–4.33) | 1.61× (1.57–1.65) | 1.91× (1.89–1.94) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.081 s | 119 | 46.3 | 1.51× (1.47–1.57) | 3.39× (2.98–3.86) | 2.96× (2.85–3.08) | 4.07× (3.50–4.73) | 3.54× (3.46–3.63) | 6.72× (6.58–6.85) | 7.19× (7.02–7.36) | 2.72× (2.68–2.77) | 3.24× (3.17–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 64.3 | 1.66× (1.62–1.71) | 2.82× (2.67–2.98) | 2.70× (2.60–2.81) | 3.59× (3.34–3.87) | 3.54× (3.30–3.80) | 8.08× (7.85–8.32) | 8.65× (8.45–8.85) | 3.28× (3.20–3.36) | 3.89× (3.80–3.99) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 858 | 4.0 | 0.81× (0.76–0.87) | 3.93× (3.61–4.27) | 5.12× (5.03–5.21) | 3.70× (3.63–3.76) | 8.05× (7.91–8.20) | 3.00× (2.94–3.05) | 2.78× (2.71–2.85) | 1.19× (1.16–1.22) | 1.77× (1.74–1.81) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 660 | 5.3 | 0.56× (0.55–0.58) | 2.75× (2.69–2.80) | 5.23× (5.01–5.46) | 2.90× (2.84–2.96) | 6.34× (6.21–6.47) | 2.33× (2.29–2.38) | 2.16× (2.12–2.20) | 0.92× (0.91–0.94) | 1.38× (1.36–1.41) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 669 | 5.2 | 0.58× (0.54–0.61) | 2.76× (2.71–2.81) | 5.18× (4.98–5.38) | 2.91× (2.84–2.97) | 6.28× (6.16–6.40) | 2.34× (2.28–2.39) | 2.16× (2.11–2.21) | 0.92× (0.90–0.95) | 1.38× (1.35–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.062 s | 256 | 11.8 | 2.55× (2.50–2.60) | 5.01× (4.88–5.15) | 5.41× (5.29–5.53) | 5.56× (5.33–5.79) | 5.70× (5.52–5.89) | 6.18× (5.90–6.47) | 5.64× (5.42–5.87) | 1.96× (1.90–2.01) | 2.43× (2.39–2.47) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.049 s | 326 | 16.5 | 1.86× (1.73–1.99) | 3.66× (3.34–4.00) | 4.41× (4.07–4.78) | 4.48× (4.14–4.86) | 4.48× (4.24–4.73) | 7.76× (7.22–8.34) | 7.09× (6.66–7.54) | 2.46× (2.34–2.58) | 3.06× (2.93–3.19) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.043 s | 370 | 25.3 | 1.79× (1.70–1.87) | 2.71× (2.63–2.80) | 3.71× (3.53–3.91) | 3.82× (3.66–3.98) | 4.05× (3.91–4.20) | 8.85× (8.44–9.28) | 8.08× (7.75–8.44) | 2.80× (2.69–2.92) | 3.49× (3.35–3.63) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.34× (3.27–3.41) | 7.62× (7.41–7.84) | 7.83× (7.71–7.95) | 8.48× (8.33–8.62) | 7.91× (7.64–8.20) | 8.36× (8.20–8.51) | 7.72× (7.42–8.02) | 2.45× (2.41–2.50) | 2.83× (2.72–2.95) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.24× (3.14–3.34) | 7.34× (7.04–7.65) | 7.77× (7.48–8.07) | 8.33× (8.16–8.51) | 7.23× (7.07–7.39) | 7.57× (7.43–7.72) | 6.99× (6.80–7.20) | 2.22× (2.20–2.25) | 2.57× (2.48–2.66) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.24× (3.17–3.30) | 5.63× (5.38–5.89) | 6.20× (5.93–6.48) | 6.32× (6.19–6.45) | 5.74× (5.51–5.98) | 4.81× (4.66–4.96) | 4.44× (4.29–4.59) | 1.41× (1.39–1.43) | 1.63× (1.57–1.69) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.68–0.71) | 3.55× (3.47–3.63) | 4.46× (4.37–4.56) | 3.64× (3.56–3.73) | 6.22× (6.09–6.35) | 3.03× (2.95–3.11) | 2.73× (2.66–2.80) | 1.16× (1.11–1.22) | 1.15× (1.12–1.19) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.59–0.62) | 2.91× (2.84–2.99) | 5.12× (5.00–5.25) | 3.12× (3.04–3.20) | 5.26× (5.15–5.37) | 2.56× (2.50–2.63) | 2.31× (2.26–2.36) | 0.98× (0.94–1.02) | 0.98× (0.94–1.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.60× (0.58–0.61) | 3.30× (3.21–3.38) | 5.28× (5.19–5.38) | 3.17× (3.13–3.22) | 5.35× (5.27–5.43) | 2.62× (2.59–2.65) | 2.36× (2.33–2.39) | 1.00× (0.97–1.04) | 1.00× (0.98–1.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.74× (2.69–2.79) | 2.95× (2.89–3.00) | 3.82× (3.68–3.96) | 3.88× (3.82–3.94) | 4.25× (4.16–4.34) | 2.61× (2.57–2.65) | 2.17× (2.14–2.21) | 2.11× (2.07–2.15) | 2.89× (2.82–2.95) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.61× (2.51–2.73) | 2.76× (2.68–2.84) | 3.49× (3.41–3.58) | 3.48× (3.36–3.60) | 3.73× (3.62–3.84) | 2.20× (2.12–2.27) | 1.83× (1.78–1.89) | 1.78× (1.72–1.85) | 2.43× (2.37–2.50) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.46× (2.37–2.55) | 2.03× (1.97–2.10) | 2.60× (2.55–2.66) | 2.41× (2.34–2.49) | 2.49× (2.43–2.56) | 1.19× (1.15–1.24) | 1.00× (0.97–1.02) | 0.97× (0.93–1.00) | 1.32× (1.29–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.46–1.52) | 2.88× (2.81–2.95) | 2.62× (2.53–2.70) | 2.64× (2.57–2.70) | 3.09× (3.02–3.15) | 3.39× (3.34–3.44) | 3.36× (3.29–3.43) | 1.36× (1.33–1.38) | 1.49× (1.47–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.45–1.49) | 3.11× (2.74–3.52) | 2.57× (2.49–2.64) | 3.34× (3.29–3.40) | 3.01× (2.92–3.10) | 3.16× (3.13–3.20) | 3.13× (3.09–3.18) | 1.27× (1.25–1.29) | 1.39× (1.38–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.75× (1.71–1.80) | 2.78× (2.70–2.86) | 2.40× (2.17–2.66) | 3.23× (3.01–3.47) | 3.15× (2.96–3.35) | 2.40× (2.35–2.45) | 2.37× (2.32–2.43) | 0.96× (0.94–0.98) | 1.06× (1.04–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.57–1.61) | 3.24× (3.20–3.28) | 2.79× (2.72–2.87) | 2.86× (2.80–2.93) | 3.35× (3.26–3.45) | 3.92× (3.86–3.98) | 4.19× (4.11–4.28) | 1.60× (1.56–1.64) | 1.85× (1.84–1.86) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.55) | 3.25× (3.05–3.47) | 2.73× (2.62–2.85) | 3.86× (3.33–4.47) | 3.20× (3.10–3.29) | 3.56× (3.52–3.61) | 3.81× (3.75–3.88) | 1.45× (1.43–1.48) | 1.68× (1.66–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.83–1.88) | 3.04× (2.91–3.18) | 2.36× (2.26–2.47) | 3.37× (3.11–3.66) | 3.23× (2.89–3.59) | 2.60× (2.53–2.67) | 2.78× (2.71–2.85) | 1.06× (1.03–1.09) | 1.23× (1.21–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.78–0.89) | 3.15× (3.09–3.21) | 4.15× (4.08–4.22) | 3.28× (3.23–3.33) | 6.97× (6.86–7.08) | 2.69× (2.65–2.73) | 2.50× (2.45–2.56) | 1.16× (1.13–1.18) | 1.13× (1.08–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.59–0.62) | 2.37× (2.33–2.42) | 4.10× (4.03–4.17) | 2.59× (2.53–2.65) | 5.40× (5.29–5.51) | 2.05× (2.02–2.09) | 1.91× (1.88–1.94) | 0.88× (0.86–0.90) | 0.86× (0.82–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.61× (0.58–0.64) | 2.66× (2.63–2.70) | 4.16× (4.09–4.24) | 2.68× (2.63–2.75) | 5.51× (5.41–5.62) | 2.12× (2.08–2.16) | 1.97× (1.93–2.01) | 0.91× (0.89–0.93) | 0.89× (0.85–0.92) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.50× (2.45–2.55) | 4.82× (4.71–4.94) | 5.22× (5.13–5.30) | 5.41× (5.19–5.63) | 5.54× (5.37–5.73) | 6.00× (5.73–6.29) | 5.49× (5.28–5.70) | 1.92× (1.87–1.97) | 2.30× (2.26–2.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.92× (1.88–1.96) | 3.66× (3.52–3.81) | 4.05× (3.80–4.31) | 4.36× (4.19–4.54) | 4.01× (3.92–4.11) | 4.25× (4.05–4.45) | 3.88× (3.74–4.03) | 1.36× (1.32–1.40) | 1.62× (1.58–1.67) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.02× (1.91–2.14) | 3.02× (2.89–3.15) | 3.40× (3.27–3.53) | 3.56× (3.45–3.68) | 3.36× (3.24–3.49) | 2.79× (2.69–2.89) | 2.55× (2.47–2.63) | 0.89× (0.87–0.92) | 1.07× (1.04–1.09) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 24 MB | 0.36× (0.36–0.36) | 0.33× (0.32–0.34) | 1.14× (1.14–1.15) | 0.92× (0.91–0.92) | 12.92× (12.89–12.94) | 0.31× (0.31–0.32) | 0.33× (0.32–0.33) | 0.50× (0.50–0.50) | 0.25× (0.25–0.25) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 51 MB | 0.37× (0.36–0.39) | 0.54× (0.47–0.62) | 0.77× (0.74–0.79) | 0.65× (0.63–0.67) | 6.10× (5.89–6.31) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 76 MB | 0.41× (0.39–0.42) | 0.76× (0.65–0.90) | 0.73× (0.70–0.76) | 0.63× (0.60–0.67) | 4.20× (4.00–4.42) | 0.10× (0.10–0.11) | 0.10× (0.10–0.11) | 0.16× (0.15–0.17) | 0.08× (0.08–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 29 MB | 0.32× (0.32–0.32) | 0.20× (0.20–0.21) | 0.94× (0.93–0.94) | 0.93× (0.93–0.93) | 4.91× (4.89–4.92) | 0.30× (0.30–0.30) | 0.31× (0.30–0.32) | 1.04× (1.04–1.05) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 29 MB | 0.22× (0.22–0.22) | 0.19× (0.18–0.20) | 1.98× (1.98–1.98) | 0.94× (0.93–0.94) | 4.89× (4.88–4.90) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.04× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 29 MB | 0.23× (0.22–0.23) | 0.19× (0.18–0.20) | 1.98× (1.97–1.99) | 0.94× (0.94–0.94) | 4.90× (4.88–4.91) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.04× (1.03–1.04) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 11 MB | 0.78× (0.78–0.79) | 0.66× (0.66–0.66) | 2.54× (2.53–2.55) | 1.00× (0.98–1.01) | 11.97× (11.94–12.01) | 0.99× (0.98–0.99) | 1.03× (1.02–1.03) | 1.11× (1.10–1.12) | 0.55× (0.55–0.55) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 18 MB | 0.82× (0.78–0.85) | 0.86× (0.81–0.90) | 1.95× (1.88–2.03) | 0.99× (0.95–1.02) | 7.07× (6.80–7.36) | 0.58× (0.56–0.60) | 0.60× (0.58–0.63) | 0.65× (0.63–0.68) | 0.32× (0.31–0.34) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 30 MB | 0.82× (0.77–0.87) | 0.95× (0.86–1.05) | 1.47× (1.39–1.56) | 0.90× (0.85–0.96) | 4.32× (4.07–4.58) | 0.34× (0.32–0.36) | 0.36× (0.33–0.38) | 0.38× (0.36–0.41) | 0.19× (0.18–0.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 20 MB | 0.46× (0.45–0.46) | 0.36× (0.35–0.36) | 1.31× (1.31–1.32) | 0.82× (0.82–0.83) | 5.79× (5.78–5.80) | 0.37× (0.37–0.37) | 0.39× (0.38–0.40) | 0.59× (0.59–0.60) | 0.30× (0.29–0.30) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.55× (0.53–0.57) | 0.45× (0.42–0.48) | 0.99× (0.95–1.02) | 0.79× (0.77–0.82) | 3.42× (3.30–3.54) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.36) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.71× (0.68–0.74) | 0.50× (0.48–0.52) | 0.96× (0.93–0.99) | 0.90× (0.87–0.93) | 2.78× (2.69–2.87) | 0.17× (0.16–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 20 MB | 0.46× (0.46–0.46) | 0.35× (0.35–0.36) | 1.33× (1.33–1.34) | 0.94× (0.94–0.94) | 5.86× (5.84–5.88) | 0.37× (0.36–0.37) | 0.38× (0.38–0.39) | 0.58× (0.58–0.59) | 0.30× (0.30–0.30) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.50–0.54) | 0.42× (0.39–0.45) | 0.92× (0.89–0.96) | 0.79× (0.75–0.83) | 3.16× (3.05–3.28) | 0.20× (0.19–0.21) | 0.21× (0.20–0.22) | 0.31× (0.30–0.33) | 0.16× (0.15–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.67× (0.65–0.68) | 0.55× (0.52–0.59) | 0.89× (0.87–0.90) | 0.89× (0.87–0.91) | 2.55× (2.50–2.60) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.27) | 1.29× (1.29–1.29) | 0.93× (0.92–0.93) | 6.44× (6.43–6.46) | 0.43× (0.42–0.43) | 0.45× (0.44–0.46) | 1.10× (1.10–1.11) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.24× (0.24–0.24) | 1.88× (1.88–1.89) | 0.91× (0.90–0.91) | 6.22× (6.20–6.24) | 0.41× (0.41–0.41) | 0.43× (0.42–0.44) | 1.06× (1.06–1.07) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.88× (1.87–1.89) | 0.91× (0.90–0.91) | 6.22× (6.20–6.24) | 0.41× (0.41–0.41) | 0.43× (0.42–0.44) | 1.06× (1.05–1.07) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 15 MB | 0.60× (0.59–0.60) | 0.51× (0.50–0.51) | 1.83× (1.82–1.83) | 0.88× (0.87–0.88) | 8.43× (8.41–8.45) | 0.51× (0.51–0.52) | 0.55× (0.54–0.56) | 0.82× (0.82–0.83) | 0.40× (0.40–0.41) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.49–0.54) | 0.47× (0.43–0.51) | 1.18× (1.12–1.23) | 0.80× (0.76–0.84) | 3.86× (3.69–4.04) | 0.23× (0.22–0.25) | 0.25× (0.24–0.27) | 0.38× (0.36–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 52 MB | 0.54× (0.52–0.55) | 0.49× (0.45–0.53) | 0.97× (0.93–1.02) | 0.80× (0.76–0.83) | 2.49× (2.42–2.56) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 445 | 2.25 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 767 | 2.49 | 1.10× (1.09–1.12) | 86% | 1.06× (1.03–1.10) | 1.07× (1.04–1.10) |
| 4: all 4 CPUs, sharing SMT siblings | 954 | 3.92 | 1.74× (1.70–1.78) | 54% | 1.28× (1.22–1.35) | 1.68× (1.66–1.71) |

**Best:** mibz2 at 4 threads (954 MB/s); lbzip2 at 4 threads (182 MB/s); pbz2 at 4 threads (277 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.99, lbzip2 1t 0.09, lbzip2 2t 0.39, lbzip2 4t 0.54, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 11%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.66 | 0.02 | 0.09 | 0.220 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2933 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m03s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.65 | 8.5% |
| MTF + RLE2 | 1.37 | 17.9% |
| T-vector build | 1.52 | 20.0% |
| walk (the one each build uses) | 3.74 | 49.1% |
| of which: segment assembly | 0.15 | 2.0% |
| RLE1 | 0.11 | 1.5% |
| CRC | 0.23 | 3.1% |
| **total** | 7.63 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.485 | 1.302 | (in its total) | 2.68× (2.67–2.69) |  |
| walk | 1.231 | 2.651 | (in its total) | 2.16× (2.15–2.17) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.050 | 0.058 | (in its total) | 1.17× (1.15–1.19) |  |
| inverse BWT, total | 1.766 | 4.012 | 3.314 | 2.27× (2.26–2.29) | 1.88× (1.87–1.89) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h08m ± 8m26s |
| 4 threads | 32m02s ± 4m31s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m43s ± 3m22s |
| the scanner alone (its serial part) | 8m35s ± 19.7s |
| the workers alone, over 4 | 23m43s ± 3m22s |

At 4 threads the workers bound it. Per byte: the scanner 5.0 ns a byte of bz2, the workers 3.11 ns a byte of output at 4 threads (CPU, summed over them), 1.97 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2932.6 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

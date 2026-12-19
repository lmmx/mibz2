# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d0a4e4d`](<https://github.com/lmmx/mibz2/commit/d0a4e4d6590b6fd03fcc62f9f51b634dc44d9f1d>) (2026-12-19).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50481386565>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.372 s | 563 | 4.7 | 4.13× (4.11–4.14) | 9.39× (9.33–9.44) | 9.70× (9.64–9.76) | 10.52× (10.48–10.55) | 9.47× (9.42–9.52) | 10.28× (10.23–10.33) | 9.49× (9.44–9.54) | 3.05× (3.01–3.08) | 3.51× (3.48–3.54) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.270 s | 777 | 6.4 | 3.32× (3.08–3.58) | 6.95× (6.66–7.26) | 8.11× (7.79–8.44) | 7.81× (7.52–8.12) | 6.97× (6.74–7.22) | 14.19× (13.69–14.70) | 13.10× (12.63–13.58) | 4.21× (4.05–4.36) | 4.84× (4.66–5.02) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.152 s | 1,380 | 6.7 | 4.85× (4.75–4.95) | 7.35× (7.19–7.51) | 9.12× (8.86–9.40) | 8.17× (8.02–8.32) | 8.35× (8.17–8.54) | 25.10× (24.76–25.45) | 23.17× (22.84–23.51) | 7.44× (7.30–7.58) | 8.56× (8.44–8.69) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,096 | 2.6 | 0.68× (0.66–0.70) | 4.35× (4.17–4.54) | 5.15× (4.98–5.34) | 4.01× (3.93–4.10) | 6.93× (6.81–7.06) | 3.33× (3.26–3.40) | 2.98× (2.92–3.04) | 1.16× (1.13–1.18) | 1.68× (1.65–1.72) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 930 | 3.2 | 0.55× (0.54–0.56) | 2.88× (2.84–2.92) | 6.05× (5.90–6.21) | 3.45× (3.41–3.49) | 5.94× (5.81–6.07) | 2.85× (2.81–2.89) | 2.54× (2.51–2.58) | 0.99× (0.97–1.01) | 1.44× (1.42–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 920 | 3.2 | 0.55× (0.54–0.56) | 2.84× (2.79–2.89) | 5.89× (5.73–6.06) | 3.38× (3.32–3.43) | 5.86× (5.80–5.91) | 2.79× (2.75–2.84) | 2.49× (2.45–2.54) | 0.97× (0.95–0.99) | 1.41× (1.39–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 638 | 4.4 | 3.15× (3.07–3.24) | 3.31× (3.27–3.35) | 4.27× (4.19–4.36) | 4.22× (4.16–4.29) | 4.59× (4.54–4.64) | 2.81× (2.78–2.85) | 2.32× (2.29–2.35) | 2.22× (2.19–2.25) | 3.30× (3.26–3.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 912 | 5.7 | 2.35× (2.13–2.58) | 2.86× (2.61–3.14) | 4.16× (3.87–4.47) | 3.42× (3.20–3.66) | 4.87× (4.53–5.22) | 3.90× (3.62–4.20) | 3.21× (2.99–3.46) | 3.08× (2.86–3.31) | 4.57× (4.25–4.91) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 824 | 11.4 | 1.95× (1.89–2.02) | 2.12× (1.99–2.27) | 3.09× (2.92–3.26) | 2.25× (2.17–2.34) | 4.07× (3.93–4.22) | 3.59× (3.48–3.71) | 2.96× (2.86–3.06) | 2.84× (2.74–2.94) | 4.21× (4.07–4.36) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 67 | 39.5 | 1.53× (1.51–1.54) | 3.00× (2.99–3.02) | 2.75× (2.72–2.77) | 2.78× (2.76–2.79) | 3.19× (3.16–3.21) | 3.50× (3.48–3.51) | 3.48× (3.45–3.52) | 1.37× (1.36–1.39) | 1.56× (1.54–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.071 s | 112 | 43.5 | 1.49× (1.45–1.52) | 2.86× (2.80–2.93) | 2.73× (2.68–2.78) | 3.64× (3.45–3.84) | 3.36× (3.30–3.42) | 5.83× (5.73–5.93) | 5.81× (5.72–5.90) | 2.29× (2.23–2.35) | 2.61× (2.52–2.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 135 | 60.1 | 1.56× (1.52–1.60) | 2.50× (2.41–2.59) | 2.48× (2.38–2.57) | 3.00× (2.94–3.05) | 3.31× (3.25–3.38) | 7.00× (6.88–7.11) | 6.97× (6.89–7.05) | 2.75× (2.69–2.82) | 3.13× (3.05–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.134 s | 72 | 37.0 | 1.62× (1.61–1.63) | 3.34× (3.31–3.38) | 2.80× (2.77–2.84) | 2.89× (2.87–2.91) | 3.37× (3.34–3.40) | 3.98× (3.95–4.02) | 4.23× (4.16–4.29) | 1.55× (1.52–1.57) | 1.85× (1.82–1.88) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.081 s | 118 | 41.2 | 1.52× (1.41–1.66) | 3.04× (2.94–3.13) | 2.72× (2.62–2.82) | 3.72× (3.61–3.83) | 3.34× (3.25–3.44) | 6.51× (6.34–6.70) | 6.91× (6.69–7.14) | 2.53× (2.42–2.64) | 3.03× (2.93–3.13) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.068 s | 142 | 59.2 | 1.64× (1.59–1.68) | 2.61× (2.53–2.69) | 2.56× (2.48–2.64) | 3.38× (3.30–3.47) | 3.19× (3.11–3.27) | 7.91× (7.73–8.09) | 8.38× (8.19–8.59) | 3.07× (2.99–3.15) | 3.67× (3.56–3.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 893 | 3.5 | 0.81× (0.80–0.82) | 3.74× (3.55–3.94) | 5.36× (5.31–5.40) | 3.87× (3.72–4.03) | 8.27× (8.17–8.37) | 3.08× (3.05–3.11) | 2.82× (2.80–2.85) | 1.19× (1.18–1.20) | 1.85× (1.83–1.86) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 687 | 4.6 | 0.54× (0.53–0.56) | 2.80× (2.75–2.85) | 4.85× (4.68–5.02) | 2.94× (2.87–3.01) | 6.33× (6.23–6.43) | 2.35× (2.30–2.39) | 2.15× (2.11–2.19) | 0.91× (0.89–0.93) | 1.41× (1.38–1.43) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 671 | 4.6 | 0.55× (0.54–0.55) | 2.77× (2.73–2.81) | 4.80× (4.70–4.91) | 2.89× (2.84–2.93) | 6.21× (6.16–6.26) | 2.31× (2.28–2.35) | 2.12× (2.09–2.16) | 0.90× (0.88–0.91) | 1.39× (1.37–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.060 s | 264 | 10.2 | 2.53× (2.51–2.56) | 4.97× (4.91–5.04) | 5.40× (5.33–5.46) | 5.48× (5.42–5.54) | 5.65× (5.59–5.72) | 6.19× (6.13–6.26) | 5.56× (5.49–5.63) | 1.91× (1.89–1.93) | 2.37× (2.34–2.40) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 345 | 14.3 | 1.89× (1.82–1.97) | 3.58× (3.47–3.68) | 4.40× (4.31–4.49) | 4.56× (4.43–4.68) | 4.66× (4.60–4.71) | 8.09× (7.98–8.19) | 7.26× (7.12–7.39) | 2.49× (2.46–2.52) | 3.10× (3.05–3.14) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 395 | 22.9 | 1.83× (1.76–1.90) | 2.77× (2.66–2.89) | 3.74× (3.61–3.88) | 3.85× (3.71–3.99) | 4.09× (4.01–4.17) | 9.24× (9.08–9.41) | 8.29× (8.13–8.46) | 2.85× (2.79–2.91) | 3.54× (3.47–3.61) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.11× (4.10–4.13) | 9.33× (9.27–9.38) | 9.64× (9.58–9.70) | 10.46× (10.43–10.50) | 9.43× (9.37–9.48) | 10.23× (10.18–10.28) | 9.44× (9.39–9.50) | 3.04× (3.00–3.07) | 3.48× (3.45–3.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.23× (3.06–3.41) | 7.02× (6.94–7.10) | 7.49× (7.37–7.62) | 8.07× (7.99–8.15) | 6.92× (6.85–7.00) | 7.47× (7.41–7.53) | 6.90× (6.83–6.97) | 2.22× (2.19–2.25) | 2.54× (2.51–2.56) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.82× (4.72–4.92) | 8.06× (7.96–8.16) | 8.72× (8.60–8.84) | 9.03× (8.92–9.14) | 8.14× (8.02–8.25) | 7.13× (7.06–7.20) | 6.59× (6.51–6.66) | 2.12× (2.09–2.15) | 2.42× (2.39–2.45) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.69–0.73) | 3.63× (3.56–3.71) | 4.54× (4.46–4.63) | 3.71× (3.63–3.78) | 6.34× (6.22–6.45) | 3.09× (3.03–3.15) | 2.78× (2.72–2.83) | 1.14× (1.12–1.16) | 1.22× (1.17–1.27) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.90× (2.86–2.93) | 5.13× (5.08–5.18) | 3.14× (3.11–3.17) | 5.31× (5.19–5.43) | 2.58× (2.55–2.61) | 2.31× (2.29–2.34) | 0.95× (0.93–0.97) | 1.02× (0.99–1.05) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.17× (3.11–3.23) | 5.10× (5.02–5.19) | 3.12× (3.07–3.16) | 5.29× (5.26–5.33) | 2.57× (2.54–2.61) | 2.31× (2.27–2.34) | 0.95× (0.93–0.97) | 1.02× (0.98–1.06) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.02× (2.94–3.11) | 3.04× (3.01–3.07) | 3.89× (3.80–3.98) | 4.03× (3.97–4.09) | 4.37× (4.33–4.42) | 2.70× (2.67–2.73) | 2.24× (2.21–2.27) | 2.14× (2.12–2.17) | 2.96× (2.94–2.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.32–2.40) | 2.54× (2.50–2.58) | 3.18× (3.15–3.22) | 3.25× (3.22–3.29) | 3.47× (3.43–3.51) | 2.07× (2.04–2.09) | 1.71× (1.69–1.73) | 1.64× (1.62–1.65) | 2.26× (2.24–2.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.06× (1.99–2.14) | 1.79× (1.72–1.86) | 2.26× (2.16–2.36) | 2.08× (1.98–2.19) | 2.12× (2.04–2.20) | 1.05× (1.01–1.09) | 0.87× (0.84–0.91) | 0.83× (0.80–0.87) | 1.15× (1.11–1.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.51–1.53) | 2.94× (2.92–2.95) | 2.67× (2.64–2.71) | 2.75× (2.73–2.76) | 3.15× (3.13–3.17) | 3.45× (3.44–3.47) | 3.44× (3.41–3.48) | 1.37× (1.35–1.39) | 1.52× (1.51–1.53) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.44–1.47) | 2.77× (2.75–2.80) | 2.47× (2.45–2.49) | 3.32× (3.29–3.36) | 2.91× (2.88–2.95) | 3.12× (3.10–3.15) | 3.11× (3.08–3.14) | 1.24× (1.22–1.26) | 1.37× (1.36–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.63–1.74) | 2.57× (2.50–2.65) | 2.09× (2.04–2.15) | 2.89× (2.81–2.98) | 2.74× (2.67–2.82) | 2.27× (2.21–2.32) | 2.26× (2.21–2.30) | 0.90× (0.87–0.93) | 1.00× (0.97–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.61× (1.60–1.62) | 3.26× (3.23–3.30) | 2.74× (2.70–2.77) | 2.86× (2.84–2.88) | 3.33× (3.30–3.37) | 3.94× (3.90–3.98) | 4.18× (4.11–4.24) | 1.54× (1.51–1.56) | 1.80× (1.79–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.51–1.54) | 3.04× (2.99–3.08) | 2.54× (2.51–2.57) | 3.56× (3.51–3.62) | 3.04× (2.99–3.09) | 3.53× (3.48–3.58) | 3.74× (3.68–3.80) | 1.38× (1.34–1.42) | 1.61× (1.59–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.75× (1.71–1.80) | 2.79× (2.72–2.86) | 2.11× (2.09–2.14) | 3.02× (2.96–3.09) | 2.76× (2.69–2.84) | 2.47× (2.42–2.51) | 2.62× (2.55–2.68) | 0.96× (0.94–0.99) | 1.13× (1.11–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.85) | 3.20× (3.15–3.25) | 4.23× (4.17–4.30) | 3.43× (3.29–3.58) | 7.16× (7.09–7.24) | 2.75× (2.73–2.78) | 2.54× (2.52–2.57) | 1.16× (1.15–1.17) | 1.21× (1.17–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.59–0.60) | 2.39× (2.36–2.43) | 4.12× (4.06–4.18) | 2.65× (2.60–2.70) | 5.46× (5.39–5.53) | 2.08× (2.05–2.11) | 1.92× (1.89–1.95) | 0.88× (0.86–0.90) | 0.92× (0.87–0.96) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.57–0.58) | 2.60× (2.55–2.65) | 4.10× (4.04–4.17) | 2.65× (2.61–2.68) | 5.42× (5.38–5.46) | 2.08× (2.05–2.11) | 1.92× (1.89–1.95) | 0.88× (0.86–0.89) | 0.91× (0.88–0.95) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.48× (2.46–2.50) | 4.78× (4.72–4.83) | 5.21× (5.16–5.26) | 5.34× (5.29–5.40) | 5.51× (5.45–5.57) | 6.03× (5.97–6.09) | 5.42× (5.35–5.48) | 1.88× (1.86–1.90) | 2.28× (2.26–2.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.89× (1.87–1.92) | 3.56× (3.50–3.62) | 3.91× (3.87–3.95) | 4.33× (4.28–4.38) | 4.00× (3.96–4.03) | 4.28× (4.22–4.33) | 3.84× (3.78–3.90) | 1.33× (1.32–1.35) | 1.62× (1.60–1.63) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.84× (1.78–1.91) | 2.78× (2.73–2.84) | 3.08× (3.00–3.17) | 3.23× (3.16–3.29) | 3.06× (3.00–3.11) | 2.67× (2.62–2.73) | 2.40× (2.36–2.44) | 0.83× (0.82–0.85) | 1.01× (0.99–1.03) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.53× (0.50–0.57) | 1.69× (1.68–1.70) | 1.37× (1.36–1.38) | 19.10× (19.00–19.20) | 0.47× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.35× (0.34–0.37) | 0.52× (0.47–0.57) | 0.73× (0.70–0.75) | 0.61× (0.58–0.63) | 5.75× (5.55–5.97) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.86) | 1.68× (1.48–1.92) | 1.50× (1.47–1.52) | 1.34× (1.30–1.38) | 8.74× (8.64–8.84) | 0.21× (0.21–0.22) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.91–0.92) | 0.91× (0.91–0.92) | 4.82× (4.80–4.83) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.01–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.77–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.91× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.70) | 0.57× (0.57–0.57) | 2.20× (2.18–2.21) | 0.87× (0.85–0.88) | 10.37× (10.30–10.44) | 0.87× (0.86–0.87) | 0.88× (0.87–0.89) | 0.96× (0.95–0.97) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.72) | 0.70× (0.64–0.77) | 1.65× (1.61–1.70) | 0.83× (0.81–0.86) | 5.99× (5.83–6.16) | 0.50× (0.48–0.51) | 0.51× (0.50–0.52) | 0.55× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.65–0.69) | 0.78× (0.74–0.83) | 1.21× (1.18–1.24) | 0.75× (0.72–0.77) | 3.55× (3.46–3.64) | 0.29× (0.28–0.29) | 0.29× (0.28–0.30) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.75× (0.75–0.76) | 5.29× (5.26–5.31) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.56–0.57) | 0.42× (0.39–0.46) | 1.00× (0.98–1.02) | 0.80× (0.77–0.82) | 3.45× (3.40–3.50) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.71–0.74) | 0.50× (0.49–0.51) | 0.96× (0.94–0.98) | 0.91× (0.89–0.93) | 2.80× (2.74–2.86) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.85× (0.85–0.86) | 5.31× (5.30–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.52–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.41× (0.38–0.43) | 0.92× (0.91–0.94) | 0.78× (0.76–0.81) | 3.16× (3.12–3.21) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.66× (0.65–0.67) | 0.55× (0.53–0.58) | 0.86× (0.85–0.88) | 0.89× (0.86–0.92) | 2.49× (2.44–2.54) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.24× (0.23–0.25) | 1.26× (1.26–1.27) | 0.90× (0.90–0.91) | 6.30× (6.28–6.32) | 0.42× (0.42–0.43) | 0.44× (0.43–0.44) | 1.08× (1.07–1.08) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.88× (0.88–0.89) | 6.08× (6.06–6.09) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.88× (0.88–0.89) | 6.04× (6.03–6.06) | 0.41× (0.40–0.41) | 0.42× (0.41–0.42) | 1.03× (1.02–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.43) | 1.52× (1.52–1.53) | 0.73× (0.72–0.74) | 7.03× (7.00–7.06) | 0.44× (0.44–0.45) | 0.46× (0.46–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.53) | 0.46× (0.42–0.50) | 1.15× (1.12–1.18) | 0.79× (0.75–0.82) | 3.84× (3.74–3.95) | 0.24× (0.24–0.25) | 0.25× (0.25–0.26) | 0.37× (0.37–0.38) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.52–0.54) | 0.51× (0.47–0.54) | 0.95× (0.93–0.97) | 0.76× (0.73–0.80) | 2.44× (2.39–2.50) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 563 | 1.78 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 777 | 2.43 | 1.37× (1.36–1.38) | 69% | 1.03× (1.02–1.04) | 1.08× (1.02–1.13) |
| 4: all 4 CPUs, sharing SMT siblings | 1,380 | 2.56 | 1.43× (1.42–1.45) | 61% | 1.24× (1.23–1.25) | 1.68× (1.65–1.71) |

**Best:** mibz2 at 4 threads (1,380 MB/s); lbzip2 at 4 threads (187 MB/s); pbz2 at 4 threads (286 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 1.22, lbzip2 1t 0.09, lbzip2 2t 0.38, lbzip2 4t 0.54, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 14%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.39 | 0.03 | 0.07 | 0.152 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2614 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.58 | 8.4% |
| MTF + RLE2 | 1.28 | 18.3% |
| T-vector build | 1.24 | 17.8% |
| walk (the one each build uses) | 3.56 | 51.0% |
| of which: segment assembly | 0.13 | 1.9% |
| RLE1 | 0.10 | 1.5% |
| CRC | 0.21 | 3.0% |
| **total** | 6.97 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.488 | 1.303 | (in its total) | 2.67× (2.66–2.68) |  |
| walk | 1.270 | 2.663 | (in its total) | 2.10× (2.08–2.11) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.056 | (in its total) | 1.17× (1.16–1.19) |  |
| inverse BWT, total | 1.806 | 4.020 | 3.274 | 2.23× (2.21–2.24) | 1.81× (1.80–1.83) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m13s ± 6m32s |
| 4 threads | 22m12s ± 3m07s |
| 4 threads, the sample's overlap gap as a fixed cost | 14m07s ± 2m00s |
| the scanner alone (its serial part) | 7m34s ± 26.3s |
| the workers alone, over 4 | 14m07s ± 2m00s |

At 4 threads the workers bound it. Per byte: the scanner 4.4 ns a byte of bz2, the workers 1.85 ns a byte of output at 4 threads (CPU, summed over them), 1.53 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 8 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2613.9 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

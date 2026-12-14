# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3317/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`161c1ff`](<https://github.com/lmmx/mibz2/commit/161c1ff0bfc02b58fddf6d921bbe65625e89e50f>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49268949417>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.373 s | 562 | 6.2 | 3.32× (3.29–3.36) | 7.64× (7.48–7.81) | 7.90× (7.77–8.03) | 9.04× (8.89–9.20) | 7.89× (7.75–8.03) | 8.36× (8.12–8.62) | 7.90× (7.68–8.12) | 2.46× (2.41–2.51) | 2.71× (2.69–2.74) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.218 s | 961 | 6.9 | 3.39× (3.22–3.57) | 6.92× (6.49–7.37) | 8.19× (7.59–8.83) | 8.48× (7.90–9.10) | 7.50× (6.98–8.07) | 14.23× (13.54–14.97) | 13.44× (12.86–14.05) | 4.19× (4.00–4.39) | 4.62× (4.44–4.81) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.184 s | 1,140 | 10.8 | 3.50× (3.34–3.67) | 5.24× (4.83–5.68) | 6.72× (6.21–7.26) | 6.25× (5.90–6.62) | 6.25× (5.86–6.67) | 17.07× (16.35–17.82) | 16.11× (15.50–16.76) | 5.02× (4.82–5.24) | 5.54× (5.32–5.77) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,320 | 2.9 | 0.68× (0.67–0.69) | 4.03× (3.95–4.11) | 5.38× (5.27–5.48) | 4.22× (4.14–4.31) | 7.28× (7.13–7.44) | 3.13× (3.08–3.20) | 3.13× (3.07–3.19) | 1.16× (1.13–1.18) | 2.26× (2.05–2.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,127 | 3.5 | 0.54× (0.52–0.56) | 2.84× (2.76–2.93) | 5.67× (5.50–5.86) | 3.56× (3.46–3.67) | 6.01× (5.83–6.20) | 2.64× (2.56–2.72) | 2.64× (2.56–2.72) | 0.98× (0.94–1.01) | 1.91× (1.70–2.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,096 | 3.5 | 0.53× (0.52–0.54) | 2.82× (2.78–2.85) | 5.62× (5.55–5.69) | 3.55× (3.50–3.60) | 6.07× (6.00–6.14) | 2.61× (2.58–2.64) | 2.60× (2.57–2.64) | 0.96× (0.94–0.99) | 1.88× (1.70–2.08) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 838 | 4.4 | 3.07× (3.04–3.10) | 3.49× (3.43–3.54) | 4.39× (4.25–4.54) | 4.66× (4.60–4.72) | 5.23× (5.06–5.41) | 3.14× (3.10–3.19) | 2.57× (2.54–2.61) | 2.44× (2.39–2.48) | 3.47× (3.42–3.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,098 | 6.1 | 2.26× (2.15–2.37) | 2.90× (2.69–3.12) | 4.34× (3.98–4.72) | 3.61× (3.43–3.79) | 5.12× (4.91–5.33) | 4.07× (3.89–4.25) | 3.33× (3.19–3.48) | 3.15× (2.98–3.33) | 4.49× (4.30–4.70) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,034 | 12.2 | 2.03× (1.88–2.20) | 1.96× (1.75–2.19) | 3.22× (2.93–3.54) | 2.26× (2.06–2.49) | 4.27× (3.92–4.64) | 3.74× (3.43–4.08) | 3.07× (2.81–3.35) | 2.90× (2.65–3.17) | 4.14× (3.79–4.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.103 s | 77 | 45.4 | 1.50× (1.49–1.51) | 2.87× (2.83–2.91) | 2.60× (2.56–2.64) | 2.69× (2.65–2.72) | 3.06× (3.02–3.11) | 3.24× (3.20–3.29) | 3.25× (3.21–3.29) | 1.35× (1.34–1.36) | 1.55× (1.53–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 130 | 50.5 | 1.46× (1.41–1.52) | 2.77× (2.70–2.85) | 2.66× (2.59–2.74) | 3.42× (3.32–3.51) | 3.22× (3.13–3.31) | 5.39× (5.24–5.54) | 5.40× (5.25–5.55) | 2.24× (2.19–2.30) | 2.57× (2.50–2.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 64.7 | 1.55× (1.51–1.59) | 2.53× (2.46–2.61) | 2.55× (2.46–2.63) | 3.13× (3.01–3.26) | 3.39× (3.30–3.49) | 6.80× (6.61–6.99) | 6.81× (6.65–6.97) | 2.83× (2.75–2.91) | 3.24× (3.14–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 88 | 40.1 | 1.66× (1.66–1.67) | 3.32× (3.28–3.36) | 2.89× (2.85–2.92) | 3.02× (2.98–3.06) | 3.45× (3.33–3.58) | 4.01× (3.97–4.04) | 4.23× (4.17–4.30) | 1.66× (1.63–1.70) | 1.97× (1.94–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 45.8 | 1.50× (1.47–1.54) | 3.10× (3.00–3.21) | 2.77× (2.73–2.82) | 3.87× (3.78–3.95) | 3.41× (3.33–3.48) | 6.55× (6.43–6.66) | 6.92× (6.76–7.08) | 2.72× (2.63–2.81) | 3.22× (3.14–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 62.2 | 1.68× (1.64–1.72) | 2.74× (2.61–2.87) | 2.79× (2.55–3.05) | 3.70× (3.53–3.87) | 3.60× (3.36–3.86) | 8.18× (8.14–8.22) | 8.64× (8.54–8.75) | 3.40× (3.32–3.48) | 4.03× (3.97–4.08) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,031 | 3.9 | 0.78× (0.76–0.79) | 4.24× (4.15–4.32) | 5.30× (5.19–5.42) | 3.83× (3.75–3.90) | 8.35× (8.11–8.60) | 2.82× (2.76–2.87) | 2.86× (2.81–2.92) | 1.18× (1.16–1.20) | 2.13× (2.09–2.17) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 794 | 5.2 | 0.51× (0.50–0.53) | 2.43× (2.35–2.51) | 4.94× (4.83–5.07) | 2.93× (2.84–3.02) | 6.39× (6.23–6.56) | 2.14× (2.09–2.20) | 2.18× (2.13–2.24) | 0.90× (0.87–0.92) | 1.62× (1.57–1.67) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 784 | 5.2 | 0.52× (0.51–0.53) | 2.42× (2.36–2.48) | 4.91× (4.76–5.07) | 2.92× (2.85–2.98) | 6.35× (6.18–6.52) | 2.13× (2.09–2.17) | 2.16× (2.12–2.20) | 0.89× (0.87–0.91) | 1.61× (1.57–1.65) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 315 | 11.3 | 2.27× (2.19–2.35) | 4.61× (4.50–4.73) | 5.14× (5.06–5.23) | 5.36× (5.23–5.49) | 5.50× (5.36–5.65) | 5.29× (5.16–5.44) | 5.27× (5.17–5.38) | 1.90× (1.85–1.96) | 2.24× (2.21–2.28) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.041 s | 392 | 15.9 | 1.52× (1.37–1.67) | 3.16× (2.91–3.43) | 3.95× (3.60–4.35) | 4.20× (3.81–4.62) | 4.17× (3.80–4.56) | 6.31× (5.70–6.99) | 6.28× (5.74–6.88) | 2.26× (2.11–2.43) | 2.67× (2.43–2.94) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 473 | 24.7 | 1.73× (1.62–1.86) | 2.79× (2.60–3.00) | 3.67× (3.45–3.91) | 3.98× (3.70–4.29) | 4.24× (4.13–4.36) | 7.93× (7.63–8.25) | 7.90× (7.60–8.21) | 2.85× (2.76–2.93) | 3.36× (3.24–3.49) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.31× (3.28–3.34) | 7.60× (7.43–7.77) | 7.85× (7.73–7.98) | 9.00× (8.85–9.16) | 7.86× (7.72–8.00) | 8.33× (8.08–8.58) | 7.86× (7.65–8.09) | 2.46× (2.41–2.51) | 2.70× (2.67–2.72) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.18× (3.10–3.26) | 7.18× (6.87–7.51) | 7.64× (7.13–8.18) | 8.76× (8.33–9.21) | 7.44× (7.02–7.89) | 7.48× (7.29–7.68) | 7.06× (6.91–7.22) | 2.21× (2.16–2.25) | 2.42× (2.38–2.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.39× (3.22–3.56) | 5.68× (5.25–6.14) | 6.37× (5.83–6.96) | 6.74× (6.39–7.11) | 5.94× (5.54–6.37) | 4.74× (4.65–4.82) | 4.47× (4.38–4.56) | 1.40× (1.37–1.42) | 1.53× (1.51–1.56) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.39× (3.35–3.43) | 4.56× (4.49–4.62) | 3.88× (3.82–3.95) | 6.63× (6.49–6.76) | 2.91× (2.86–2.96) | 2.91× (2.86–2.96) | 1.14× (1.12–1.16) | 1.90× (1.87–1.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.55–0.59) | 2.67× (2.60–2.75) | 4.83× (4.72–4.94) | 3.22× (3.13–3.31) | 5.35× (5.20–5.51) | 2.39× (2.32–2.46) | 2.39× (2.32–2.46) | 0.94× (0.91–0.97) | 1.56× (1.52–1.60) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.56) | 2.94× (2.90–2.98) | 4.84× (4.74–4.95) | 3.27× (3.23–3.32) | 5.49× (5.43–5.55) | 2.41× (2.38–2.44) | 2.41× (2.38–2.44) | 0.94× (0.92–0.97) | 1.57× (1.55–1.59) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.93× (2.90–2.95) | 3.20× (3.17–3.24) | 3.89× (3.75–4.04) | 4.40× (4.35–4.45) | 4.93× (4.77–5.10) | 2.99× (2.95–3.03) | 2.46× (2.43–2.49) | 2.33× (2.29–2.38) | 2.98× (2.96–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.30× (2.22–2.40) | 2.49× (2.37–2.61) | 3.35× (3.20–3.51) | 3.32× (3.17–3.48) | 3.62× (3.45–3.79) | 2.14× (2.04–2.24) | 1.76× (1.68–1.84) | 1.67× (1.59–1.75) | 2.13× (2.04–2.23) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.09× (1.98–2.21) | 1.73× (1.64–1.83) | 2.25× (2.16–2.34) | 2.06× (1.97–2.15) | 2.14× (2.03–2.25) | 1.09× (1.03–1.14) | 0.90× (0.85–0.94) | 0.85× (0.81–0.89) | 1.08× (1.03–1.14) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.48–1.50) | 2.78× (2.75–2.81) | 2.55× (2.51–2.59) | 2.66× (2.63–2.69) | 3.03× (2.98–3.08) | 3.20× (3.16–3.24) | 3.21× (3.17–3.25) | 1.34× (1.33–1.36) | 1.48× (1.47–1.50) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.40× (1.38–1.41) | 2.64× (2.61–2.67) | 2.35× (2.32–2.38) | 3.16× (3.12–3.20) | 2.76× (2.71–2.80) | 2.86× (2.82–2.90) | 2.87× (2.82–2.91) | 1.20× (1.18–1.22) | 1.32× (1.31–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.59–1.73) | 2.68× (2.57–2.78) | 2.25× (2.17–2.33) | 3.10× (3.00–3.21) | 2.89× (2.79–3.00) | 2.26× (2.21–2.31) | 2.26× (2.22–2.30) | 0.95× (0.92–0.97) | 1.04× (1.02–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.65–1.66) | 3.23× (3.21–3.26) | 2.81× (2.78–2.85) | 2.99× (2.94–3.03) | 3.41× (3.29–3.54) | 3.96× (3.93–4.00) | 4.18× (4.11–4.25) | 1.65× (1.62–1.69) | 1.91× (1.89–1.94) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.52–1.54) | 3.04× (3.01–3.07) | 2.59× (2.57–2.61) | 3.65× (3.59–3.71) | 3.05× (3.02–3.09) | 3.49× (3.46–3.52) | 3.69× (3.64–3.73) | 1.46× (1.42–1.49) | 1.69× (1.66–1.72) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.78× (1.71–1.85) | 2.91× (2.84–2.97) | 2.45× (2.17–2.77) | 3.34× (3.17–3.52) | 3.20× (2.92–3.51) | 2.57× (2.55–2.60) | 2.72× (2.68–2.76) | 1.08× (1.05–1.10) | 1.24× (1.22–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.82) | 2.96× (2.90–3.01) | 4.14× (4.08–4.20) | 3.39× (3.33–3.46) | 7.22× (7.02–7.43) | 2.53× (2.49–2.58) | 2.58× (2.53–2.62) | 1.15× (1.13–1.18) | 1.64× (1.61–1.66) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.58) | 2.16× (2.10–2.21) | 3.92× (3.80–4.04) | 2.61× (2.54–2.69) | 5.46× (5.33–5.59) | 1.90× (1.85–1.94) | 1.93× (1.88–1.97) | 0.86× (0.84–0.88) | 1.23× (1.19–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.37× (2.32–2.42) | 3.91× (3.84–3.99) | 2.67× (2.62–2.72) | 5.57× (5.44–5.70) | 1.93× (1.90–1.97) | 1.97× (1.93–2.00) | 0.88× (0.86–0.90) | 1.25× (1.22–1.27) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.23× (2.15–2.30) | 4.42× (4.31–4.53) | 4.91× (4.84–4.99) | 5.22× (5.09–5.35) | 5.36× (5.22–5.50) | 5.15× (5.02–5.29) | 5.13× (5.03–5.24) | 1.87× (1.82–1.93) | 2.05× (2.02–2.09) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.69× (1.65–1.73) | 3.33× (3.22–3.44) | 3.82× (3.59–4.05) | 4.32× (4.21–4.42) | 3.92× (3.84–4.00) | 3.65× (3.53–3.79) | 3.64× (3.55–3.73) | 1.33× (1.30–1.35) | 1.45× (1.43–1.48) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.71× (1.61–1.82) | 2.89× (2.66–3.15) | 3.17× (2.92–3.44) | 3.47× (3.22–3.73) | 3.29× (3.14–3.44) | 2.35× (2.29–2.42) | 2.34× (2.28–2.41) | 0.85× (0.83–0.88) | 0.94× (0.92–0.96) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.31–0.32) | 0.34× (0.33–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.40× (11.38–11.43) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.43–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.45× (0.40–0.52) | 0.71× (0.68–0.73) | 0.60× (0.58–0.61) | 5.62× (5.47–5.77) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 81 MB | 0.37× (0.36–0.39) | 0.60× (0.49–0.73) | 0.66× (0.64–0.69) | 0.59× (0.56–0.62) | 3.87× (3.69–4.05) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.83–4.86) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.81× (4.81–4.82) | 0.29× (0.29–0.29) | 0.30× (0.30–0.30) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.94× (1.94–1.95) | 0.92× (0.92–0.92) | 4.81× (4.80–4.83) | 0.29× (0.29–0.29) | 0.30× (0.29–0.30) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.24× (2.22–2.25) | 0.88× (0.88–0.89) | 10.54× (10.47–10.61) | 0.87× (0.86–0.88) | 0.90× (0.90–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.68× (0.66–0.71) | 0.63× (0.58–0.68) | 1.61× (1.56–1.67) | 0.81× (0.78–0.84) | 5.86× (5.66–6.07) | 0.48× (0.46–0.50) | 0.50× (0.48–0.52) | 0.54× (0.52–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.68× (0.64–0.72) | 0.72× (0.68–0.77) | 1.22× (1.16–1.29) | 0.75× (0.71–0.78) | 3.57× (3.39–3.77) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.13× (5.13–5.14) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.48–0.51) | 0.40× (0.38–0.43) | 0.88× (0.85–0.90) | 0.71× (0.69–0.73) | 3.05× (2.96–3.13) | 0.19× (0.19–0.20) | 0.20× (0.19–0.21) | 0.31× (0.30–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.65× (0.64–0.66) | 0.46× (0.45–0.47) | 0.87× (0.86–0.88) | 0.82× (0.80–0.84) | 2.53× (2.50–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.83× (0.82–0.83) | 5.16× (5.15–5.17) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.46–0.49) | 0.39× (0.38–0.40) | 0.84× (0.81–0.87) | 0.71× (0.68–0.74) | 2.89× (2.80–2.99) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.46× (0.43–0.49) | 0.80× (0.79–0.81) | 0.80× (0.78–0.82) | 2.29× (2.27–2.32) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.26–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.40× (6.38–6.41) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.13–6.18) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.73× (0.72–0.74) | 7.04× (7.00–7.07) | 0.42× (0.42–0.43) | 0.45× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.49) | 0.43× (0.39–0.48) | 1.10× (1.07–1.13) | 0.75× (0.73–0.77) | 3.57× (3.47–3.67) | 0.22× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.49× (0.47–0.51) | 0.50× (0.45–0.55) | 0.91× (0.87–0.95) | 0.75× (0.71–0.78) | 2.32× (2.23–2.40) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 562 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 961 | 2.00 | 1.11× (1.10–1.13) | 85% | 1.05× (1.02–1.09) | 1.07× (1.03–1.10) |
| 4: all 4 CPUs, sharing SMT siblings | 1,140 | 3.12 | 1.76× (1.72–1.79) | 51% | 1.31× (1.22–1.42) | 1.80× (1.70–1.91) |

**Best:** mibz2 at 4 threads (1,140 MB/s); lbzip2 at 4 threads (228 MB/s); pbz2 at 4 threads (334 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.07, lbzip2 1t 0.07, lbzip2 2t 0.21, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.38, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 10%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.51 | 0.02 | 0.07 | 0.184 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3455 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.4% |
| MTF + RLE2 | 1.38 | 16.4% |
| T-vector build | 1.56 | 18.4% |
| walk (the one each build uses) | 4.45 | 52.5% |
| of which: segment assembly | 0.24 | 2.9% |
| RLE1 | 0.13 | 1.5% |
| CRC | 0.24 | 2.9% |
| **total** | 8.46 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.406 | 1.072 | (in its total) | 2.64× (2.62–2.66) |  |
| walk | 1.117 | 2.157 | (in its total) | 1.93× (1.91–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.060 | 0.058 | (in its total) | 0.96× (0.93–0.99) |  |
| inverse BWT, total | 1.585 | 3.289 | 1.981 | 2.08× (2.06–2.10) | 1.25× (1.24–1.26) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m40s ± 6m42s |
| 4 threads | 26m49s ± 3m54s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m04s ± 2m46s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 19m04s ± 2m46s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.50 ns a byte of output at 4 threads (CPU, summed over them), 1.55 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3455.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

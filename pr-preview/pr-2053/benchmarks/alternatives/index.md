# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2053/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`cc2dfab`](<https://github.com/lmmx/mibz2/commit/cc2dfab6bcea4dea8fcfea4856980b979f5ba907>) (2026-12-01).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46711835221>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.370 s | 566 | 6.6 | 3.33× (3.29–3.37) | 7.65× (7.58–7.71) | 7.88× (7.84–7.93) | 8.98× (8.92–9.04) | 7.92× (7.85–7.99) | 8.25× (8.20–8.30) | 7.78× (7.71–7.84) | 2.45× (2.43–2.46) | 2.74× (2.73–2.76) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.209 s | 1,003 | 7.2 | 3.43× (3.34–3.53) | 7.08× (6.88–7.30) | 8.14× (7.88–8.40) | 8.43× (8.20–8.66) | 7.59× (7.32–7.88) | 14.49× (14.08–14.91) | 13.66× (13.24–14.08) | 4.30× (4.18–4.42) | 4.82× (4.68–4.95) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.178 s | 1,177 | 11.5 | 3.41× (3.28–3.54) | 5.00× (4.76–5.24) | 6.10× (5.83–6.37) | 5.99× (5.78–6.21) | 5.95× (5.76–6.15) | 17.07× (16.50–17.66) | 16.09× (15.51–16.68) | 5.06× (4.90–5.23) | 5.67× (5.49–5.86) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,333 | 3.1 | 0.69× (0.68–0.70) | 4.09× (4.04–4.14) | 5.46× (5.38–5.53) | 4.28× (4.23–4.34) | 7.39× (7.29–7.50) | 3.18× (3.14–3.22) | 3.18× (3.14–3.22) | 1.17× (1.14–1.19) | 2.36× (2.13–2.62) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,124 | 3.8 | 0.53× (0.52–0.55) | 2.84× (2.74–2.95) | 5.69× (5.48–5.90) | 3.58× (3.45–3.71) | 6.03× (5.82–6.24) | 2.64× (2.55–2.74) | 2.64× (2.55–2.74) | 0.97× (0.94–1.00) | 1.96× (1.76–2.18) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,102 | 3.8 | 0.54× (0.53–0.55) | 2.83× (2.78–2.88) | 5.63× (5.53–5.73) | 3.53× (3.47–3.59) | 6.15× (6.00–6.30) | 2.62× (2.57–2.66) | 2.62× (2.57–2.66) | 0.96× (0.94–0.99) | 1.95× (1.72–2.19) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 839 | 4.8 | 3.09× (3.03–3.16) | 3.49× (3.46–3.52) | 4.36× (4.31–4.40) | 4.70× (4.63–4.76) | 5.13× (5.07–5.20) | 3.15× (3.11–3.18) | 2.57× (2.55–2.60) | 2.39× (2.34–2.44) | 3.47× (3.44–3.51) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,167 | 6.4 | 2.24× (1.83–2.74) | 2.75× (2.32–3.25) | 4.20× (3.49–5.05) | 3.39× (2.86–4.01) | 4.94× (4.20–5.82) | 3.93× (3.33–4.64) | 3.22× (2.72–3.80) | 3.00× (2.53–3.55) | 4.35× (3.67–5.14) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,083 | 12.6 | 2.10× (2.03–2.16) | 2.16× (1.93–2.41) | 3.46× (3.29–3.64) | 2.44× (2.33–2.55) | 4.55× (4.37–4.74) | 4.04× (3.91–4.17) | 3.31× (3.20–3.41) | 3.08× (2.95–3.21) | 4.46× (4.32–4.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.8 | 1.52× (1.50–1.53) | 2.91× (2.87–2.95) | 2.63× (2.61–2.66) | 2.74× (2.72–2.76) | 3.10× (3.07–3.13) | 3.29× (3.27–3.32) | 3.29× (3.26–3.31) | 1.38× (1.36–1.39) | 1.56× (1.52–1.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 130 | 53.1 | 1.43× (1.39–1.47) | 2.72× (2.62–2.83) | 2.65× (2.56–2.74) | 3.42× (3.34–3.51) | 3.21× (3.11–3.31) | 5.38× (5.23–5.53) | 5.37× (5.22–5.52) | 2.25× (2.18–2.33) | 2.55× (2.44–2.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 165 | 69.0 | 1.53× (1.49–1.57) | 2.47× (2.39–2.55) | 2.47× (2.36–2.58) | 3.02× (2.92–3.13) | 3.38× (3.31–3.45) | 6.77× (6.59–6.96) | 6.76× (6.57–6.94) | 2.83× (2.75–2.92) | 3.21× (3.10–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 43.0 | 1.68× (1.64–1.71) | 3.34× (3.32–3.37) | 2.89× (2.88–2.90) | 3.03× (3.00–3.05) | 3.41× (3.39–3.43) | 4.03× (4.00–4.07) | 4.24× (4.20–4.27) | 1.67× (1.64–1.70) | 1.95× (1.93–1.97) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 147 | 48.8 | 1.52× (1.49–1.56) | 3.21× (2.97–3.46) | 2.81× (2.73–2.89) | 3.96× (3.80–4.12) | 3.44× (3.35–3.52) | 6.68× (6.55–6.82) | 7.02× (6.84–7.20) | 2.77× (2.66–2.88) | 3.24× (3.14–3.33) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 173 | 66.3 | 1.63× (1.58–1.67) | 2.71× (2.64–2.78) | 2.58× (2.51–2.66) | 3.53× (3.45–3.62) | 3.35× (3.27–3.43) | 7.96× (7.77–8.15) | 8.36× (8.18–8.55) | 3.30× (3.23–3.37) | 3.85× (3.78–3.93) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,047 | 4.2 | 0.78× (0.77–0.79) | 4.30× (4.23–4.37) | 5.40× (5.31–5.48) | 3.87× (3.81–3.94) | 8.38× (8.29–8.47) | 2.85× (2.81–2.89) | 2.89× (2.83–2.94) | 1.19× (1.18–1.21) | 2.16× (2.13–2.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 816 | 5.5 | 0.53× (0.52–0.54) | 2.51× (2.47–2.56) | 5.04× (4.96–5.13) | 3.02× (2.97–3.06) | 6.53× (6.35–6.71) | 2.21× (2.17–2.24) | 2.23× (2.19–2.28) | 0.93× (0.91–0.95) | 1.67× (1.65–1.70) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 784 | 5.6 | 0.52× (0.51–0.53) | 2.45× (2.41–2.50) | 4.91× (4.82–5.01) | 2.96× (2.91–3.02) | 6.33× (6.22–6.44) | 2.15× (2.11–2.19) | 2.18× (2.14–2.23) | 0.90× (0.88–0.92) | 1.63× (1.60–1.66) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 322 | 12.0 | 2.30× (2.27–2.32) | 4.59× (4.51–4.67) | 5.15× (5.10–5.20) | 5.47× (5.42–5.53) | 5.62× (5.57–5.68) | 5.39× (5.34–5.45) | 5.28× (5.23–5.33) | 1.89× (1.85–1.93) | 2.27× (2.24–2.29) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 423 | 16.7 | 1.68× (1.65–1.71) | 3.43× (3.29–3.58) | 4.21× (4.03–4.39) | 4.75× (4.56–4.95) | 4.67× (4.58–4.77) | 7.08× (6.96–7.19) | 6.94× (6.81–7.06) | 2.48× (2.42–2.55) | 2.98× (2.92–3.03) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 482 | 26.5 | 1.68× (1.61–1.75) | 2.73× (2.55–2.92) | 3.52× (3.39–3.66) | 3.86× (3.73–3.99) | 4.18× (4.07–4.29) | 8.05× (7.84–8.26) | 7.89× (7.68–8.10) | 2.82× (2.73–2.92) | 3.38× (3.29–3.48) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.32× (3.28–3.36) | 7.60× (7.53–7.67) | 7.83× (7.79–7.88) | 8.94× (8.88–9.00) | 7.88× (7.82–7.95) | 8.22× (8.16–8.27) | 7.74× (7.68–7.81) | 2.44× (2.43–2.45) | 2.72× (2.71–2.73) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.15× (3.12–3.18) | 7.11× (7.06–7.16) | 7.47× (7.41–7.52) | 8.63× (8.56–8.70) | 7.43× (7.27–7.59) | 7.51× (7.45–7.58) | 7.08× (7.01–7.16) | 2.23× (2.21–2.25) | 2.49× (2.46–2.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.20× (3.07–3.35) | 5.35× (5.11–5.59) | 5.72× (5.50–5.95) | 6.37× (6.17–6.57) | 5.61× (5.43–5.80) | 4.68× (4.53–4.84) | 4.41× (4.26–4.57) | 1.39× (1.35–1.44) | 1.55× (1.50–1.60) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.44× (3.41–3.47) | 4.67× (4.58–4.76) | 3.95× (3.90–3.99) | 6.73× (6.65–6.81) | 2.95× (2.92–2.98) | 2.95× (2.92–2.98) | 1.15× (1.13–1.18) | 1.94× (1.92–1.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.55–0.59) | 2.67× (2.57–2.77) | 4.85× (4.68–5.02) | 3.24× (3.13–3.36) | 5.37× (5.18–5.57) | 2.39× (2.31–2.48) | 2.39× (2.31–2.48) | 0.93× (0.91–0.96) | 1.57× (1.52–1.63) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.99× (2.92–3.05) | 4.92× (4.80–5.05) | 3.27× (3.21–3.32) | 5.56× (5.44–5.68) | 2.42× (2.38–2.46) | 2.42× (2.38–2.46) | 0.94× (0.92–0.97) | 1.59× (1.56–1.63) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.89–3.01) | 3.20× (3.17–3.24) | 3.82× (3.79–3.84) | 4.44× (4.38–4.50) | 4.85× (4.79–4.92) | 3.00× (2.97–3.03) | 2.46× (2.44–2.49) | 2.30× (2.25–2.35) | 2.99× (2.96–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.40× (2.28–2.51) | 2.58× (2.51–2.65) | 3.44× (3.35–3.52) | 3.42× (3.35–3.50) | 3.74× (3.65–3.82) | 2.21× (2.16–2.26) | 1.82× (1.78–1.86) | 1.69× (1.65–1.74) | 2.21× (2.16–2.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.14× (2.04–2.25) | 1.81× (1.71–1.92) | 2.37× (2.26–2.48) | 2.18× (2.11–2.26) | 2.24× (2.14–2.34) | 1.15× (1.10–1.20) | 0.94× (0.90–0.99) | 0.88× (0.84–0.92) | 1.15× (1.10–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.49–1.53) | 2.82× (2.80–2.84) | 2.57× (2.55–2.59) | 2.71× (2.69–2.73) | 3.06× (3.04–3.09) | 3.25× (3.23–3.28) | 3.25× (3.23–3.28) | 1.37× (1.36–1.39) | 1.50× (1.49–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.41–1.44) | 2.71× (2.67–2.76) | 2.40× (2.38–2.43) | 3.24× (3.21–3.27) | 2.82× (2.79–2.85) | 2.93× (2.89–2.96) | 2.92× (2.89–2.96) | 1.23× (1.22–1.25) | 1.35× (1.34–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.62–1.70) | 2.58× (2.51–2.65) | 2.22× (2.14–2.30) | 2.99× (2.91–3.08) | 2.85× (2.75–2.95) | 2.24× (2.19–2.28) | 2.23× (2.19–2.28) | 0.94× (0.92–0.97) | 1.03× (1.01–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.67× (1.63–1.70) | 3.25× (3.23–3.27) | 2.83× (2.81–2.85) | 2.99× (2.97–3.02) | 3.38× (3.35–3.40) | 3.98× (3.95–4.02) | 4.19× (4.16–4.22) | 1.66× (1.63–1.69) | 1.90× (1.88–1.92) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.50–1.55) | 3.04× (3.01–3.07) | 2.59× (2.56–2.63) | 3.68× (3.59–3.76) | 3.04× (3.00–3.07) | 3.52× (3.48–3.57) | 3.70× (3.66–3.75) | 1.47× (1.43–1.51) | 1.68× (1.65–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.84× (1.81–1.86) | 2.93× (2.81–3.06) | 2.29× (2.25–2.33) | 3.34× (3.28–3.40) | 3.04× (2.98–3.10) | 2.60× (2.57–2.63) | 2.73× (2.70–2.76) | 1.08× (1.06–1.11) | 1.24× (1.23–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.82) | 2.99× (2.94–3.04) | 4.12× (4.05–4.18) | 3.43× (3.38–3.49) | 7.25× (7.19–7.31) | 2.56× (2.53–2.59) | 2.60× (2.56–2.64) | 1.16× (1.16–1.17) | 1.65× (1.62–1.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.21× (2.16–2.26) | 3.92× (3.84–4.01) | 2.68× (2.64–2.72) | 5.53× (5.39–5.68) | 1.94× (1.91–1.97) | 1.97× (1.93–2.00) | 0.88× (0.86–0.90) | 1.24× (1.22–1.27) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.42× (2.37–2.47) | 3.89× (3.83–3.95) | 2.71× (2.66–2.76) | 5.54× (5.45–5.64) | 1.95× (1.92–1.99) | 1.98× (1.94–2.02) | 0.89× (0.87–0.91) | 1.25× (1.23–1.28) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.25× (2.23–2.27) | 4.42× (4.37–4.48) | 4.92× (4.87–4.96) | 5.31× (5.26–5.37) | 5.47× (5.41–5.52) | 5.24× (5.19–5.29) | 5.14× (5.09–5.18) | 1.86× (1.82–1.90) | 2.05× (2.02–2.07) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.72× (1.69–1.74) | 3.34× (3.27–3.42) | 3.75× (3.69–3.81) | 4.39× (4.33–4.46) | 4.01× (3.95–4.07) | 3.75× (3.70–3.80) | 3.67× (3.63–3.72) | 1.33× (1.30–1.36) | 1.47× (1.44–1.49) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.80× (1.74–1.85) | 2.72× (2.64–2.80) | 3.05× (2.94–3.15) | 3.34× (3.27–3.41) | 3.16× (3.10–3.22) | 2.37× (2.34–2.41) | 2.32× (2.28–2.37) | 0.84× (0.82–0.86) | 0.93× (0.91–0.94) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.83) | 11.43× (11.40–11.46) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.44× (0.37–0.53) | 0.71× (0.69–0.73) | 0.61× (0.59–0.63) | 5.71× (5.54–5.89) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 80 MB | 0.38× (0.36–0.40) | 0.61× (0.51–0.74) | 0.66× (0.63–0.70) | 0.59× (0.56–0.62) | 3.91× (3.71–4.11) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.16) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.88× (0.88–0.89) | 10.54× (10.48–10.60) | 0.86× (0.85–0.87) | 0.91× (0.89–0.92) | 0.98× (0.97–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.66–0.73) | 0.66× (0.58–0.75) | 1.63× (1.57–1.69) | 0.82× (0.79–0.85) | 5.91× (5.71–6.13) | 0.48× (0.46–0.50) | 0.51× (0.49–0.53) | 0.55× (0.53–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.67–0.74) | 0.78× (0.72–0.84) | 1.26× (1.20–1.32) | 0.77× (0.73–0.81) | 3.71× (3.55–3.88) | 0.29× (0.28–0.31) | 0.31× (0.29–0.32) | 0.33× (0.32–0.35) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.74) | 5.14× (5.12–5.16) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.40× (0.37–0.43) | 0.90× (0.88–0.92) | 0.72× (0.68–0.76) | 3.11× (3.04–3.19) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.65× (0.63–0.66) | 0.46× (0.45–0.47) | 0.88× (0.86–0.90) | 0.83× (0.81–0.85) | 2.55× (2.49–2.60) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.18× (5.17–5.19) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.47× (0.45–0.49) | 0.38× (0.36–0.40) | 0.84× (0.81–0.87) | 0.70× (0.67–0.74) | 2.89× (2.79–2.99) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.47× (0.43–0.50) | 0.78× (0.77–0.80) | 0.80× (0.78–0.82) | 2.27× (2.23–2.30) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.27–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.40× (6.38–6.41) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.14–6.17) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.18) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.73× (0.73–0.74) | 7.04× (7.01–7.07) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.49–0.51) | 0.45× (0.42–0.48) | 1.12× (1.08–1.16) | 0.77× (0.74–0.79) | 3.72× (3.62–3.82) | 0.23× (0.22–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 58 MB | 0.48× (0.47–0.49) | 0.46× (0.43–0.48) | 0.87× (0.85–0.90) | 0.74× (0.72–0.76) | 2.25× (2.19–2.31) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 566 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,003 | 1.94 | 1.09× (1.09–1.10) | 88% | 1.02× (1.01–1.03) | 1.04× (1.02–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,177 | 3.08 | 1.75× (1.70–1.82) | 52% | 1.23× (1.20–1.27) | 1.69× (1.66–1.73) |

**Best:** mibz2 at 4 threads (1,177 MB/s); lbzip2 at 4 threads (236 MB/s); pbz2 at 4 threads (343 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.03, lbzip2 1t 0.07, lbzip2 2t 0.29, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.40, pbz2 4t 0.51. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.50 | 0.02 | 0.08 | 0.178 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3732 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.7% |
| MTF + RLE2 | 1.59 | 18.9% |
| T-vector build | 1.50 | 17.9% |
| walk (the one each build uses) | 4.21 | 50.1% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.41 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.064 | (in its total) | 2.73× (2.71–2.74) |  |
| walk | 1.050 | 2.046 | (in its total) | 1.96× (1.94–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.039 | 0.042 | (in its total) | 1.10× (1.05–1.16) |  |
| inverse BWT, total | 1.479 | 3.152 | 1.874 | 2.14× (2.12–2.16) | 1.27× (1.26–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m51s ± 6m31s |
| 4 threads | 26m03s ± 3m45s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m37s ± 2m45s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 18m37s ± 2m45s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 2.44 ns a byte of output at 4 threads (CPU, summed over them), 1.52 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3731.6 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`1bed2f3`](<https://github.com/lmmx/mibz2/commit/1bed2f389ab0af1b38ea51362e5dea357ea3abb0>) (2026-12-06).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/47675754274>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.373 s | 563 | 6.6 | 3.31× (3.26–3.36) | 7.62× (7.52–7.72) | 7.93× (7.80–8.06) | 8.95× (8.82–9.08) | 7.91× (7.79–8.02) | 8.21× (8.12–8.30) | 8.01× (7.87–8.14) | 2.47× (2.43–2.52) | 2.72× (2.68–2.76) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.214 s | 980 | 7.3 | 3.39× (3.29–3.50) | 6.95× (6.69–7.21) | 8.16× (7.85–8.48) | 8.42× (8.16–8.69) | 7.40× (7.13–7.68) | 14.20× (13.83–14.57) | 13.84× (13.39–14.31) | 4.28× (4.15–4.41) | 4.71× (4.58–4.83) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.181 s | 1,160 | 11.5 | 3.45× (3.31–3.59) | 5.03× (4.82–5.26) | 6.45× (6.17–6.74) | 6.17× (5.99–6.35) | 6.07× (5.93–6.21) | 16.89× (16.35–17.45) | 16.47× (15.89–17.07) | 5.09× (4.90–5.28) | 5.60× (5.41–5.79) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,299 | 3.2 | 0.67× (0.65–0.68) | 3.96× (3.85–4.07) | 5.28× (5.14–5.43) | 4.16× (4.05–4.27) | 7.31× (6.99–7.64) | 3.09× (3.00–3.17) | 3.08× (3.00–3.17) | 1.15× (1.11–1.19) | 2.35× (2.13–2.60) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,102 | 3.8 | 0.53× (0.52–0.54) | 2.83× (2.79–2.88) | 5.67× (5.58–5.75) | 3.56× (3.51–3.60) | 6.05× (5.99–6.10) | 2.64× (2.60–2.68) | 2.63× (2.59–2.67) | 0.98× (0.96–1.01) | 2.01× (1.82–2.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,081 | 3.8 | 0.53× (0.51–0.54) | 2.78× (2.70–2.85) | 5.53× (5.38–5.69) | 3.46× (3.36–3.56) | 6.05× (5.92–6.18) | 2.58× (2.51–2.65) | 2.57× (2.50–2.65) | 0.96× (0.93–0.99) | 1.97× (1.79–2.16) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 827 | 4.8 | 3.05× (3.02–3.08) | 3.44× (3.41–3.48) | 4.34× (4.26–4.41) | 4.60× (4.55–4.65) | 5.17× (5.09–5.24) | 3.11× (3.08–3.14) | 2.54× (2.52–2.57) | 2.39× (2.33–2.46) | 3.43× (3.39–3.46) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,140 | 6.4 | 2.47× (2.32–2.64) | 3.03× (2.87–3.20) | 4.60× (4.26–4.97) | 3.72× (3.55–3.91) | 5.41× (5.12–5.71) | 4.26× (4.07–4.46) | 3.49× (3.33–3.65) | 3.28× (3.15–3.42) | 4.70× (4.49–4.92) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,037 | 12.3 | 1.97× (1.75–2.21) | 1.90× (1.61–2.25) | 3.12× (2.77–3.51) | 2.29× (1.99–2.65) | 4.25× (3.76–4.81) | 3.71× (3.27–4.21) | 3.03× (2.67–3.45) | 2.86× (2.57–3.17) | 4.09× (3.60–4.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.102 s | 78 | 48.1 | 1.52× (1.51–1.54) | 2.88× (2.85–2.90) | 2.66× (2.63–2.69) | 2.75× (2.72–2.77) | 3.08× (3.03–3.14) | 3.25× (3.24–3.27) | 3.45× (3.42–3.48) | 1.37× (1.36–1.38) | 1.56× (1.53–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 53.5 | 1.41× (1.33–1.51) | 2.71× (2.53–2.90) | 2.54× (2.38–2.71) | 3.39× (3.15–3.65) | 3.12× (2.93–3.32) | 5.23× (4.92–5.57) | 5.54× (5.21–5.90) | 2.21× (2.08–2.34) | 2.51× (2.36–2.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 68.6 | 1.52× (1.48–1.57) | 2.45× (2.37–2.54) | 2.46× (2.39–2.54) | 3.01× (2.93–3.08) | 3.43× (3.23–3.63) | 6.71× (6.53–6.89) | 7.11× (6.92–7.30) | 2.83× (2.75–2.91) | 3.22× (3.12–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.111 s | 87 | 43.2 | 1.71× (1.63–1.79) | 3.32× (3.29–3.35) | 2.92× (2.87–2.96) | 3.05× (3.01–3.09) | 3.43× (3.39–3.48) | 4.02× (3.99–4.06) | 4.47× (4.42–4.53) | 1.69× (1.66–1.73) | 1.99× (1.96–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 49.4 | 1.55× (1.49–1.62) | 3.05× (2.98–3.12) | 2.84× (2.76–2.92) | 3.89× (3.81–3.98) | 3.40× (3.35–3.45) | 6.61× (6.49–6.73) | 7.35× (7.21–7.49) | 2.78× (2.71–2.85) | 3.26× (3.20–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.057 s | 169 | 64.7 | 1.62× (1.57–1.68) | 2.59× (2.46–2.73) | 2.56× (2.49–2.64) | 3.50× (3.41–3.59) | 3.33× (3.23–3.43) | 7.88× (7.69–8.08) | 8.76× (8.54–9.00) | 3.32× (3.21–3.42) | 3.89× (3.79–3.99) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,026 | 4.2 | 0.77× (0.77–0.78) | 4.24× (4.19–4.29) | 5.31× (5.24–5.38) | 3.83× (3.78–3.88) | 8.47× (8.21–8.73) | 2.81× (2.77–2.85) | 2.87× (2.83–2.90) | 1.18× (1.17–1.20) | 2.13× (2.10–2.16) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 775 | 5.7 | 0.51× (0.50–0.52) | 2.42× (2.37–2.47) | 4.92× (4.70–5.15) | 2.90× (2.84–2.97) | 6.38× (6.23–6.53) | 2.12× (2.08–2.17) | 2.17× (2.12–2.21) | 0.89× (0.87–0.92) | 1.61× (1.58–1.64) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 772 | 5.6 | 0.52× (0.49–0.55) | 2.46× (2.28–2.66) | 4.79× (4.67–4.91) | 2.86× (2.80–2.92) | 6.47× (6.16–6.80) | 2.09× (2.05–2.14) | 2.14× (2.09–2.18) | 0.88× (0.86–0.91) | 1.59× (1.55–1.63) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 320 | 12.0 | 2.31× (2.27–2.35) | 4.62× (4.55–4.68) | 5.17× (5.10–5.25) | 5.52× (5.45–5.58) | 5.71× (5.62–5.80) | 5.39× (5.32–5.47) | 5.54× (5.47–5.61) | 1.87× (1.84–1.90) | 2.20× (2.14–2.26) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 422 | 17.0 | 1.69× (1.62–1.76) | 3.41× (3.29–3.54) | 4.28× (4.08–4.48) | 4.60× (4.34–4.88) | 4.70× (4.53–4.87) | 7.04× (6.82–7.27) | 7.23× (6.96–7.52) | 2.44× (2.36–2.53) | 2.87× (2.76–2.99) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 468 | 26.5 | 1.69× (1.59–1.79) | 2.68× (2.55–2.82) | 3.70× (3.58–3.82) | 3.80× (3.65–3.96) | 4.24× (4.10–4.38) | 7.89× (7.68–8.10) | 8.10× (7.87–8.33) | 2.74× (2.68–2.79) | 3.21× (3.07–3.36) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.30× (3.25–3.35) | 7.57× (7.47–7.68) | 7.88× (7.75–8.01) | 8.91× (8.78–9.04) | 7.87× (7.76–7.99) | 8.18× (8.09–8.27) | 7.97× (7.84–8.11) | 2.47× (2.42–2.51) | 2.70× (2.67–2.74) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.15× (3.10–3.20) | 7.05× (6.96–7.14) | 7.50× (7.39–7.61) | 8.67× (8.57–8.78) | 7.29× (7.19–7.39) | 7.42× (7.34–7.49) | 7.23× (7.15–7.31) | 2.24× (2.20–2.27) | 2.45× (2.43–2.48) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.27× (3.08–3.47) | 5.42× (5.17–5.69) | 6.08× (5.71–6.48) | 6.64× (6.40–6.89) | 5.76× (5.50–6.03) | 4.67× (4.51–4.82) | 4.55× (4.42–4.68) | 1.41× (1.36–1.46) | 1.54× (1.50–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.72) | 3.35× (3.28–3.43) | 4.52× (4.42–4.63) | 3.84× (3.75–3.93) | 6.66× (6.38–6.96) | 2.87× (2.80–2.95) | 2.87× (2.80–2.94) | 1.14× (1.10–1.17) | 1.88× (1.83–1.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.58) | 2.66× (2.63–2.70) | 4.86× (4.81–4.91) | 3.22× (3.18–3.25) | 5.38× (5.33–5.42) | 2.39× (2.35–2.42) | 2.38× (2.35–2.41) | 0.94× (0.92–0.97) | 1.56× (1.55–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.53–0.57) | 2.91× (2.83–2.99) | 4.85× (4.71–4.99) | 3.20× (3.11–3.29) | 5.47× (5.36–5.58) | 2.38× (2.32–2.45) | 2.38× (2.32–2.45) | 0.94× (0.92–0.97) | 1.56× (1.52–1.60) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.91× (2.88–2.93) | 3.17× (3.14–3.20) | 3.84× (3.71–3.98) | 4.36× (4.32–4.40) | 4.89× (4.82–4.95) | 2.97× (2.94–2.99) | 2.44× (2.42–2.46) | 2.30× (2.24–2.37) | 2.96× (2.92–3.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.43× (2.34–2.53) | 2.67× (2.56–2.78) | 3.50× (3.42–3.58) | 3.46× (3.37–3.56) | 3.80× (3.69–3.92) | 2.23× (2.16–2.31) | 1.84× (1.78–1.90) | 1.73× (1.69–1.78) | 2.23× (2.17–2.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.01× (1.72–2.35) | 1.70× (1.48–1.95) | 2.23× (1.94–2.57) | 2.05× (1.79–2.34) | 2.14× (1.86–2.47) | 1.08× (0.94–1.25) | 0.89× (0.77–1.03) | 0.84× (0.74–0.95) | 1.08× (0.94–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.53) | 2.81× (2.79–2.83) | 2.57× (2.54–2.60) | 2.72× (2.69–2.74) | 3.05× (2.99–3.10) | 3.22× (3.20–3.23) | 3.40× (3.38–3.43) | 1.37× (1.36–1.38) | 1.50× (1.49–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.41–1.44) | 2.69× (2.63–2.75) | 2.38× (2.35–2.40) | 3.24× (3.20–3.27) | 2.78× (2.76–2.80) | 2.88× (2.86–2.90) | 3.05× (3.02–3.08) | 1.23× (1.21–1.24) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.65–1.71) | 2.59× (2.48–2.71) | 2.23× (2.15–2.32) | 3.00× (2.93–3.09) | 2.99× (2.76–3.25) | 2.24× (2.19–2.30) | 2.37× (2.32–2.43) | 0.95× (0.93–0.98) | 1.04× (1.02–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.70× (1.62–1.77) | 3.24× (3.21–3.27) | 2.83× (2.80–2.86) | 3.02× (2.98–3.06) | 3.40× (3.35–3.44) | 3.98× (3.94–4.01) | 4.42× (4.37–4.47) | 1.68× (1.65–1.72) | 1.92× (1.89–1.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.55) | 2.99× (2.95–3.03) | 2.58× (2.53–2.62) | 3.62× (3.57–3.68) | 3.02× (2.98–3.07) | 3.48× (3.43–3.52) | 3.86× (3.82–3.91) | 1.47× (1.45–1.50) | 1.68× (1.66–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.73–1.87) | 2.94× (2.87–3.02) | 2.32× (2.28–2.35) | 3.31× (3.27–3.36) | 3.10× (3.02–3.19) | 2.64× (2.59–2.69) | 2.93× (2.87–3.00) | 1.12× (1.08–1.15) | 1.27× (1.25–1.30) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.82) | 2.96× (2.92–3.00) | 4.15× (4.08–4.23) | 3.40× (3.36–3.44) | 7.34× (7.13–7.56) | 2.54× (2.51–2.57) | 2.59× (2.55–2.62) | 1.16× (1.14–1.17) | 1.64× (1.62–1.66) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.15× (2.11–2.19) | 3.95× (3.76–4.14) | 2.60× (2.55–2.65) | 5.46× (5.34–5.59) | 1.89× (1.85–1.93) | 1.92× (1.89–1.96) | 0.86× (0.84–0.88) | 1.22× (1.20–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.53–0.58) | 2.42× (2.28–2.57) | 3.86× (3.76–3.95) | 2.63× (2.58–2.68) | 5.68× (5.42–5.95) | 1.91× (1.87–1.95) | 1.94× (1.90–1.99) | 0.87× (0.85–0.89) | 1.23× (1.20–1.26) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.23–2.30) | 4.43× (4.37–4.49) | 4.92× (4.86–4.97) | 5.37× (5.30–5.43) | 5.55× (5.47–5.64) | 5.25× (5.18–5.32) | 5.39× (5.32–5.45) | 1.84× (1.82–1.87) | 2.02× (2.00–2.04) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.72× (1.69–1.75) | 3.32× (3.28–3.36) | 3.77× (3.69–3.84) | 4.32× (4.25–4.40) | 4.04× (3.96–4.12) | 3.72× (3.66–3.78) | 3.82× (3.75–3.89) | 1.31× (1.28–1.33) | 1.43× (1.41–1.45) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.81× (1.74–1.89) | 2.77× (2.69–2.85) | 3.16× (3.07–3.26) | 3.42× (3.34–3.50) | 3.31× (3.21–3.41) | 2.38× (2.32–2.43) | 2.44× (2.38–2.50) | 0.83× (0.82–0.85) | 0.92× (0.90–0.94) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.32–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.44× (11.41–11.47) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.44× (0.36–0.52) | 0.71× (0.70–0.73) | 0.61× (0.59–0.62) | 5.70× (5.53–5.88) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 83 MB | 0.36× (0.35–0.38) | 0.53× (0.47–0.61) | 0.64× (0.62–0.67) | 0.57× (0.55–0.59) | 3.75× (3.60–3.90) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.84–4.85) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.59) | 2.23× (2.23–2.24) | 0.88× (0.87–0.89) | 10.54× (10.51–10.56) | 0.87× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.74) | 0.69× (0.64–0.75) | 1.67× (1.62–1.72) | 0.84× (0.82–0.87) | 6.06× (5.89–6.23) | 0.50× (0.48–0.51) | 0.51× (0.50–0.53) | 0.56× (0.54–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.65–0.72) | 0.75× (0.72–0.79) | 1.22× (1.16–1.29) | 0.75× (0.72–0.79) | 3.60× (3.43–3.79) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.16× (1.15–1.16) | 0.73× (0.73–0.73) | 5.13× (5.12–5.15) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.47–0.51) | 0.39× (0.36–0.42) | 0.89× (0.86–0.91) | 0.71× (0.68–0.74) | 3.08× (2.99–3.16) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.63× (0.62–0.65) | 0.45× (0.44–0.46) | 0.86× (0.85–0.88) | 0.81× (0.79–0.84) | 2.51× (2.46–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.17–5.20) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.49) | 0.37× (0.35–0.39) | 0.84× (0.80–0.87) | 0.71× (0.69–0.74) | 2.85× (2.74–2.96) | 0.18× (0.17–0.19) | 0.19× (0.18–0.19) | 0.29× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.62) | 0.51× (0.48–0.54) | 0.80× (0.78–0.82) | 0.82× (0.79–0.85) | 2.31× (2.26–2.36) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.46) | 0.28× (0.27–0.29) | 1.28× (1.28–1.29) | 0.92× (0.91–0.93) | 6.43× (6.40–6.46) | 0.43× (0.42–0.43) | 0.45× (0.44–0.46) | 1.10× (1.10–1.11) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.90–0.90) | 6.17× (6.15–6.19) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.19) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.74× (0.73–0.74) | 7.05× (7.01–7.08) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 36 MB | 0.47× (0.46–0.49) | 0.42× (0.37–0.47) | 1.05× (1.01–1.09) | 0.71× (0.69–0.74) | 3.52× (3.38–3.66) | 0.21× (0.21–0.22) | 0.23× (0.22–0.24) | 0.34× (0.33–0.36) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.48–0.51) | 0.47× (0.44–0.49) | 0.91× (0.89–0.92) | 0.75× (0.73–0.76) | 2.31× (2.27–2.35) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 563 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 980 | 1.97 | 1.10× (1.08–1.12) | 86% | 1.03× (1.01–1.04) | 1.05× (1.03–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,160 | 3.12 | 1.75× (1.69–1.81) | 51% | 1.25× (1.19–1.32) | 1.74× (1.63–1.85) |

**Best:** mibz2 at 4 threads (1,160 MB/s); lbzip2 at 4 threads (230 MB/s); pbz2 at 4 threads (328 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.00, lbzip2 1t 0.07, lbzip2 2t 0.24, lbzip2 4t 0.40, pbz2 1t 0.00, pbz2 2t 0.40, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.51 | 0.02 | 0.08 | 0.181 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.57 | 19.1% |
| T-vector build | 1.49 | 18.1% |
| walk (the one each build uses) | 4.11 | 49.7% |
| of which: segment assembly | 0.16 | 2.0% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.25 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.063 | (in its total) | 2.73× (2.71–2.75) |  |
| walk | 1.044 | 2.054 | (in its total) | 1.97× (1.96–1.99) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.040 | 0.041 | (in its total) | 1.03× (1.01–1.05) |  |
| inverse BWT, total | 1.475 | 3.158 | 1.884 | 2.15× (2.13–2.16) | 1.28× (1.27–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m16s ± 6m38s |
| 4 threads | 26m25s ± 3m49s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m42s ± 2m44s |
| the scanner alone (its serial part) | 7m08s ± 35.4s |
| the workers alone, over 4 | 18m42s ± 2m44s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.45 ns a byte of output at 4 threads (CPU, summed over them), 1.54 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

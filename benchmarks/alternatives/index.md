# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`631ac4b`](<https://github.com/lmmx/mibz2/commit/631ac4bf1da89f204908f27955cd4b8661880d51>) (2026-12-16).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49886312833>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.212 s | 991 | 4.6 | 3.89× (3.88–3.90) | 9.79× (9.74–9.84) | 10.19× (10.15–10.23) | 11.69× (11.65–11.74) | 10.37× (10.32–10.42) | 10.75× (10.72–10.78) | 10.16× (10.11–10.20) | 3.05× (3.02–3.08) | 3.52× (3.51–3.54) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.159 s | 1,316 | 6.3 | 3.13× (3.02–3.25) | 6.82× (6.58–7.05) | 8.06× (7.84–8.28) | 8.27× (8.03–8.53) | 7.25× (7.05–7.46) | 14.18× (13.77–14.60) | 13.40× (13.00–13.81) | 4.03× (3.90–4.15) | 4.65× (4.52–4.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.087 s | 2,403 | 6.4 | 4.70× (4.48–4.92) | 7.22× (7.09–7.36) | 9.29× (9.06–9.54) | 8.89× (8.75–9.03) | 8.87× (8.72–9.02) | 25.91× (25.41–26.42) | 24.49× (24.01–24.98) | 7.36× (7.19–7.53) | 8.50× (8.32–8.67) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.012 s | 1,660 | 3.1 | 0.69× (0.61–0.78) | 4.22× (4.15–4.28) | 5.22× (5.14–5.31) | 4.24× (4.18–4.29) | 7.49× (7.42–7.56) | 3.19× (3.15–3.24) | 3.19× (3.14–3.24) | 1.14× (1.13–1.15) | 2.53× (2.50–2.57) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.014 s | 1,404 | 3.8 | 0.51× (0.50–0.52) | 2.87× (2.82–2.93) | 5.88× (5.77–6.00) | 3.60× (3.53–3.68) | 6.25× (6.14–6.36) | 2.71× (2.66–2.76) | 2.71× (2.66–2.76) | 0.97× (0.95–0.99) | 2.15× (2.11–2.19) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,338 | 3.8 | 0.49× (0.48–0.50) | 2.75× (2.69–2.81) | 5.61× (5.48–5.75) | 3.45× (3.38–3.52) | 6.07× (5.93–6.20) | 2.59× (2.53–2.64) | 2.58× (2.52–2.65) | 0.92× (0.90–0.95) | 2.05× (2.01–2.10) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.016 s | 1,248 | 4.0 | 3.31× (3.27–3.35) | 3.89× (3.84–3.93) | 4.66× (4.60–4.71) | 5.31× (5.20–5.43) | 6.15× (6.06–6.24) | 3.46× (3.43–3.50) | 2.94× (2.90–2.97) | 2.45× (2.42–2.47) | 3.88× (3.85–3.92) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.012 s | 1,640 | 5.6 | 2.33× (2.17–2.50) | 3.30× (3.09–3.52) | 4.40× (4.20–4.60) | 4.24× (3.89–4.63) | 5.98× (5.62–6.37) | 4.38× (4.11–4.66) | 3.72× (3.48–3.97) | 3.09× (2.90–3.30) | 4.91× (4.62–5.22) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.014 s | 1,361 | 10.8 | 1.87× (1.76–1.99) | 2.19× (2.06–2.32) | 3.14× (2.97–3.31) | 2.37× (2.23–2.52) | 4.70× (4.42–5.00) | 3.81× (3.59–4.05) | 3.24× (3.06–3.42) | 2.69× (2.55–2.85) | 4.28× (4.03–4.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.073 s | 110 | 42.2 | 1.47× (1.47–1.48) | 3.35× (3.33–3.37) | 3.06× (3.03–3.09) | 2.97× (2.96–2.98) | 3.35× (3.33–3.37) | 3.79× (3.77–3.81) | 3.77× (3.75–3.79) | 1.44× (1.43–1.45) | 1.67× (1.66–1.68) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.044 s | 180 | 47.3 | 1.42× (1.38–1.46) | 3.17× (3.06–3.28) | 2.92× (2.82–3.03) | 3.69× (3.57–3.81) | 3.44× (3.35–3.52) | 6.21× (6.09–6.34) | 6.19× (6.04–6.33) | 2.36× (2.31–2.41) | 2.74× (2.69–2.79) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.035 s | 226 | 62.3 | 1.45× (1.43–1.47) | 2.85× (2.76–2.93) | 2.76× (2.66–2.86) | 3.23× (3.16–3.29) | 3.57× (3.53–3.61) | 7.73× (7.66–7.80) | 7.70× (7.60–7.80) | 2.94× (2.91–2.97) | 3.41× (3.38–3.44) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.077 s | 125 | 37.1 | 1.58× (1.57–1.58) | 3.99× (3.95–4.03) | 3.34× (3.30–3.39) | 3.34× (3.32–3.37) | 3.75× (3.72–3.78) | 4.79× (4.76–4.82) | 5.06× (5.02–5.10) | 1.74× (1.66–1.82) | 1.98× (1.96–1.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.047 s | 204 | 41.8 | 1.44× (1.39–1.50) | 3.59× (3.37–3.82) | 3.08× (2.95–3.22) | 4.22× (4.08–4.35) | 3.63× (3.50–3.78) | 7.77× (7.47–8.08) | 8.21× (7.91–8.53) | 2.82× (2.67–2.98) | 3.20× (3.08–3.33) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.038 s | 252 | 57.4 | 1.59× (1.54–1.64) | 3.12× (2.92–3.32) | 3.00× (2.87–3.12) | 3.90× (3.79–4.01) | 3.66× (3.57–3.75) | 9.57× (9.21–9.95) | 10.12× (9.74–10.51) | 3.47× (3.29–3.67) | 3.95× (3.80–4.11) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,316 | 4.2 | 0.75× (0.74–0.77) | 4.04× (3.98–4.09) | 5.64× (5.57–5.72) | 3.83× (3.80–3.87) | 8.69× (8.59–8.79) | 2.84× (2.81–2.87) | 2.86× (2.83–2.89) | 1.20× (1.18–1.21) | 2.70× (2.67–2.73) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 1,026 | 5.4 | 0.55× (0.45–0.68) | 3.38× (2.87–3.99) | 5.13× (4.77–5.53) | 3.30× (2.65–4.11) | 7.40× (5.81–9.42) | 2.21× (2.18–2.24) | 2.23× (2.20–2.26) | 0.93× (0.91–0.95) | 2.10× (2.07–2.13) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.010 s | 980 | 5.5 | 0.50× (0.48–0.52) | 3.01× (2.90–3.12) | 4.93× (4.57–5.33) | 2.89× (2.80–2.98) | 5.87× (4.65–7.40) | 1.93× (1.52–2.44) | 1.94× (1.54–2.45) | 0.81× (0.64–1.03) | 1.83× (1.45–2.32) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.034 s | 464 | 10.2 | 2.32× (2.30–2.34) | 5.33× (5.28–5.39) | 5.73× (5.67–5.79) | 6.05× (6.02–6.09) | 6.30× (6.26–6.34) | 6.16× (6.10–6.22) | 5.85× (5.80–5.90) | 1.99× (1.97–2.01) | 2.37× (2.34–2.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.027 s | 588 | 14.6 | 1.51× (1.32–1.73) | 3.54× (3.08–4.07) | 4.22× (3.73–4.78) | 4.55× (4.05–5.10) | 4.65× (4.11–5.26) | 7.20× (6.34–8.18) | 6.84× (6.02–7.76) | 2.33× (2.05–2.64) | 2.77× (2.44–3.15) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.024 s | 652 | 23.2 | 1.56× (1.52–1.61) | 2.75× (2.62–2.89) | 3.66× (3.50–3.83) | 4.01× (3.81–4.23) | 4.54× (4.40–4.69) | 8.79× (8.48–9.11) | 8.35× (8.05–8.65) | 2.84× (2.75–2.94) | 3.38× (3.26–3.50) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.87× (3.86–3.88) | 9.71× (9.66–9.76) | 10.10× (10.06–10.14) | 11.62× (11.57–11.67) | 10.30× (10.26–10.35) | 10.68× (10.65–10.71) | 10.09× (10.04–10.14) | 3.04× (3.01–3.07) | 3.47× (3.46–3.49) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.88× (2.85–2.91) | 7.17× (7.01–7.33) | 7.51× (7.43–7.60) | 8.79× (8.65–8.93) | 7.41× (7.31–7.51) | 7.74× (7.61–7.86) | 7.31× (7.19–7.44) | 2.20× (2.15–2.25) | 2.52× (2.47–2.56) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.51× (4.34–4.69) | 8.38× (8.31–8.44) | 9.10× (9.00–9.20) | 10.31× (10.11–10.52) | 8.96× (8.89–9.03) | 7.74× (7.69–7.79) | 7.31× (7.24–7.39) | 2.20× (2.18–2.23) | 2.52× (2.50–2.54) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.64–0.84) | 3.47× (3.40–3.54) | 4.38× (4.31–4.44) | 3.87× (3.80–3.95) | 6.77× (6.66–6.87) | 2.95× (2.89–3.01) | 2.94× (2.88–3.00) | 1.12× (1.11–1.14) | 2.10× (2.06–2.15) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.54–0.56) | 2.71× (2.66–2.75) | 4.78× (4.70–4.86) | 3.23× (3.17–3.29) | 5.50× (5.42–5.59) | 2.43× (2.40–2.47) | 2.43× (2.39–2.47) | 0.93× (0.91–0.94) | 1.73× (1.70–1.77) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.83× (2.76–2.89) | 4.63× (4.55–4.71) | 3.16× (3.10–3.23) | 5.45× (5.33–5.57) | 2.38× (2.33–2.44) | 2.37× (2.32–2.43) | 0.91× (0.88–0.93) | 1.70× (1.66–1.74) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.11× (3.06–3.16) | 3.57× (3.51–3.63) | 4.25× (4.21–4.30) | 4.94× (4.82–5.07) | 5.71× (5.60–5.82) | 3.25× (3.20–3.30) | 2.77× (2.73–2.82) | 2.32× (2.29–2.36) | 3.15× (3.11–3.18) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.33–2.44) | 2.86× (2.80–2.92) | 3.31× (3.24–3.39) | 3.71× (3.63–3.79) | 4.21× (4.13–4.30) | 2.32× (2.26–2.38) | 1.98× (1.94–2.02) | 1.66× (1.63–1.69) | 2.25× (2.19–2.30) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.09× (2.00–2.19) | 1.85× (1.74–1.97) | 2.22× (2.11–2.34) | 2.23× (2.12–2.34) | 2.48× (2.36–2.59) | 1.21× (1.15–1.27) | 1.03× (0.99–1.08) | 0.86× (0.83–0.91) | 1.17× (1.12–1.23) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.46× (1.46–1.47) | 3.25× (3.24–3.27) | 2.93× (2.92–2.95) | 2.93× (2.92–2.95) | 3.30× (3.28–3.32) | 3.73× (3.71–3.75) | 3.71× (3.69–3.74) | 1.43× (1.42–1.44) | 1.57× (1.55–1.58) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.37× (1.35–1.39) | 3.00× (2.97–3.04) | 2.60× (2.57–2.63) | 3.41× (3.37–3.46) | 2.96× (2.92–2.99) | 3.33× (3.28–3.37) | 3.31× (3.26–3.36) | 1.28× (1.26–1.29) | 1.40× (1.37–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.54× (1.50–1.58) | 2.84× (2.79–2.89) | 2.32× (2.29–2.36) | 3.07× (3.03–3.12) | 2.90× (2.85–2.95) | 2.52× (2.48–2.57) | 2.51× (2.47–2.55) | 0.97× (0.95–0.99) | 1.06× (1.04–1.08) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.56–1.58) | 3.89× (3.86–3.93) | 3.23× (3.18–3.28) | 3.30× (3.27–3.33) | 3.70× (3.67–3.73) | 4.72× (4.68–4.75) | 4.99× (4.94–5.03) | 1.72× (1.65–1.81) | 1.89× (1.87–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.46× (1.45–1.48) | 3.55× (3.52–3.58) | 2.84× (2.82–2.87) | 3.97× (3.92–4.01) | 3.28× (3.25–3.31) | 4.19× (4.14–4.24) | 4.43× (4.38–4.48) | 1.53× (1.46–1.60) | 1.68× (1.66–1.69) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.68× (1.66–1.70) | 3.21× (3.13–3.30) | 2.43× (2.39–2.47) | 3.41× (3.34–3.49) | 3.10× (3.06–3.15) | 3.00× (2.92–3.08) | 3.17× (3.08–3.25) | 1.10× (1.03–1.16) | 1.20× (1.17–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.78–0.80) | 3.00× (2.95–3.05) | 3.96× (3.91–4.01) | 3.40× (3.33–3.46) | 7.47× (7.34–7.61) | 2.56× (2.50–2.62) | 2.57× (2.52–2.62) | 1.17× (1.15–1.19) | 1.79× (1.75–1.83) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.62× (0.49–0.77) | 2.43× (1.98–2.99) | 3.81× (3.75–3.88) | 2.91× (2.34–3.63) | 6.22× (4.89–7.90) | 1.94× (1.91–1.96) | 1.94× (1.92–1.97) | 0.89× (0.87–0.90) | 1.35× (1.32–1.38) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.51–0.59) | 2.37× (2.26–2.49) | 3.78× (3.68–3.89) | 2.61× (2.53–2.69) | 5.07× (4.01–6.41) | 1.74× (1.37–2.21) | 1.74× (1.38–2.21) | 0.79× (0.63–1.00) | 1.21× (0.95–1.55) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.25–2.29) | 5.01× (4.94–5.07) | 5.45× (5.39–5.50) | 5.85× (5.80–5.91) | 6.09× (6.04–6.14) | 5.96× (5.88–6.03) | 5.65× (5.59–5.72) | 1.95× (1.93–1.97) | 2.18× (2.16–2.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.60× (1.40–1.84) | 3.42× (3.00–3.91) | 3.79× (3.32–4.32) | 4.40× (3.84–5.03) | 4.08× (3.57–4.66) | 3.95× (3.45–4.52) | 3.75× (3.28–4.29) | 1.30× (1.13–1.48) | 1.45× (1.27–1.65) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.69× (1.65–1.72) | 2.84× (2.76–2.91) | 3.07× (3.00–3.15) | 3.44× (3.35–3.53) | 3.27× (3.17–3.38) | 2.62× (2.54–2.69) | 2.48× (2.42–2.55) | 0.86× (0.84–0.88) | 0.96× (0.93–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.54) | 0.57× (0.55–0.59) | 1.69× (1.69–1.69) | 1.38× (1.35–1.41) | 19.10× (19.05–19.14) | 0.47× (0.47–0.47) | 0.49× (0.48–0.50) | 0.74× (0.74–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.46× (0.39–0.55) | 0.71× (0.70–0.73) | 0.61× (0.60–0.63) | 5.74× (5.60–5.87) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.11× (0.92–1.35) | 1.48× (1.45–1.50) | 1.31× (1.28–1.33) | 8.67× (8.58–8.77) | 0.21× (0.21–0.21) | 0.22× (0.21–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.77–4.79) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.68) | 0.57× (0.56–0.59) | 2.18× (2.17–2.19) | 0.87× (0.85–0.90) | 10.28× (10.23–10.33) | 0.85× (0.84–0.86) | 0.88× (0.88–0.89) | 0.95× (0.94–0.95) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.67–0.72) | 0.70× (0.65–0.75) | 1.62× (1.59–1.64) | 0.82× (0.81–0.84) | 5.85× (5.76–5.94) | 0.48× (0.47–0.49) | 0.50× (0.49–0.51) | 0.54× (0.53–0.54) | 0.27× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.65× (0.62–0.69) | 0.69× (0.61–0.77) | 1.15× (1.10–1.20) | 0.73× (0.68–0.78) | 3.39× (3.22–3.57) | 0.27× (0.26–0.28) | 0.28× (0.27–0.29) | 0.30× (0.28–0.32) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.75× (0.74–0.76) | 5.28× (5.26–5.30) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 36 MB | 0.55× (0.54–0.56) | 0.45× (0.43–0.47) | 0.98× (0.97–1.00) | 0.80× (0.79–0.81) | 3.41× (3.37–3.45) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.70–0.74) | 0.50× (0.49–0.52) | 0.96× (0.94–0.99) | 0.91× (0.87–0.95) | 2.80× (2.73–2.87) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.32× (5.31–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.52–0.53) | 0.43× (0.42–0.43) | 0.92× (0.91–0.93) | 0.78× (0.74–0.81) | 3.17× (3.13–3.22) | 0.20× (0.20–0.20) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.67× (0.65–0.68) | 0.52× (0.49–0.54) | 0.87× (0.86–0.88) | 0.89× (0.86–0.92) | 2.52× (2.49–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.27× (1.26–1.28) | 0.91× (0.90–0.92) | 6.36× (6.33–6.39) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.89–0.90) | 6.09× (6.06–6.11) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.83× (1.82–1.84) | 0.89× (0.89–0.89) | 6.08× (6.06–6.10) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.53) | 0.74× (0.73–0.74) | 7.08× (7.07–7.10) | 0.44× (0.43–0.44) | 0.47× (0.46–0.47) | 0.69× (0.68–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.51× (0.50–0.52) | 0.45× (0.41–0.48) | 1.14× (1.11–1.17) | 0.77× (0.74–0.79) | 3.78× (3.69–3.86) | 0.23× (0.23–0.24) | 0.25× (0.24–0.26) | 0.37× (0.36–0.38) | 0.18× (0.18–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.51× (0.47–0.54) | 0.92× (0.90–0.95) | 0.78× (0.76–0.79) | 2.36× (2.30–2.43) | 0.14× (0.14–0.14) | 0.15× (0.15–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 991 | 1.02 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,316 | 1.40 | 1.38× (1.36–1.40) | 66% | 1.02× (1.00–1.03) | 1.03× (1.01–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 2,403 | 1.41 | 1.38× (1.37–1.39) | 60% | 1.19× (1.18–1.20) | 1.61× (1.54–1.68) |

**Best:** mibz2 at 4 threads (2,403 MB/s); lbzip2 at 4 threads (330 MB/s); pbz2 at 4 threads (517 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.84, mibz2 4t 1.16, lbzip2 1t 0.07, lbzip2 2t 0.31, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.50, pbz2 4t 0.61. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 22%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.19 | 0.01 | 0.07 | 0.087 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4537 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 34.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.66 | 10.1% |
| MTF + RLE2 | 1.44 | 21.9% |
| T-vector build | 1.30 | 19.8% |
| walk (the one each build uses) | 2.83 | 43.1% |
| of which: segment assembly | 0.11 | 1.7% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.25 | 3.9% |
| **total** | 6.58 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.283 | 0.684 | (in its total) | 2.42× (2.41–2.42) |  |
| walk | 0.603 | 1.534 | (in its total) | 2.55× (2.54–2.55) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.024 | 0.029 | (in its total) | 1.19× (1.19–1.20) |  |
| inverse BWT, total | 0.910 | 2.247 | 1.242 | 2.47× (2.46–2.48) | 1.38× (1.36–1.39) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 30m49s ± 3m44s |
| 4 threads | 12m47s ± 1m49s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m01s ± 1m03s |
| the scanner alone (its serial part) | 4m13s ± 19.7s |
| the workers alone, over 4 | 7m01s ± 1m03s |

At 4 threads the workers bound it. Per byte: the scanner 2.4 ns a byte of bz2, the workers 0.92 ns a byte of output at 4 threads (CPU, summed over them), 0.87 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4536.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

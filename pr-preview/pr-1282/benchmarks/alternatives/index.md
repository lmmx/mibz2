# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1282/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`b4135e2`](<https://github.com/lmmx/mibz2/commit/b4135e21aa41a673bc696cb67cf6efe0e5dcf302>) (2026-11-28).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46184614489>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.284 s | 739 | 5.9 | 2.96× (2.88–3.04) | 7.40× (7.29–7.52) | 7.79× (7.66–7.92) | 8.88× (8.72–9.05) | 7.88× (7.70–8.05) | 8.13× (7.99–8.27) | 7.70× (7.56–7.85) | 2.34× (2.29–2.39) | 2.69× (2.63–2.74) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.165 s | 1,269 | 6.4 | 2.99× (2.89–3.10) | 6.89× (6.61–7.19) | 8.32× (8.07–8.57) | 8.21× (7.80–8.65) | 7.36× (7.03–7.70) | 13.99× (13.39–14.61) | 13.25× (12.77–13.75) | 4.03× (3.89–4.16) | 4.62× (4.41–4.85) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.141 s | 1,489 | 10.3 | 3.09× (2.95–3.24) | 4.85× (4.64–5.07) | 6.32× (6.08–6.57) | 5.81× (5.61–6.02) | 5.87× (5.70–6.04) | 16.29× (15.87–16.71) | 15.43× (14.95–15.92) | 4.69× (4.55–4.83) | 5.38× (5.23–5.55) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,562 | 3.1 | 0.63× (0.62–0.64) | 3.96× (3.88–4.05) | 5.29× (4.76–5.87) | 4.08× (3.99–4.17) | 7.30× (7.10–7.50) | 3.07× (3.00–3.14) | 3.06× (3.01–3.11) | 1.11× (1.10–1.13) | 2.38× (2.33–2.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,351 | 3.7 | 0.50× (0.48–0.52) | 2.81× (2.63–2.99) | 5.60× (5.48–5.72) | 3.56× (3.45–3.66) | 6.15× (6.02–6.28) | 2.65× (2.58–2.72) | 2.64× (2.56–2.71) | 0.96× (0.94–0.98) | 2.05× (2.01–2.10) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,254 | 3.9 | 0.49× (0.45–0.54) | 2.57× (2.51–2.63) | 5.29× (5.09–5.51) | 3.34× (3.25–3.42) | 5.81× (5.64–5.98) | 2.47× (2.40–2.55) | 2.46× (2.39–2.54) | 0.90× (0.87–0.92) | 1.92× (1.87–1.96) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,163 | 4.1 | 3.20× (3.15–3.26) | 4.00× (3.83–4.18) | 4.82× (4.71–4.94) | 5.01× (4.91–5.11) | 5.99× (5.84–6.13) | 3.35× (3.25–3.46) | 2.83× (2.77–2.90) | 2.49× (2.30–2.69) | 3.63× (3.55–3.71) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.013 s | 1,502 | 5.6 | 2.25× (2.06–2.45) | 3.15× (2.83–3.50) | 4.38× (3.99–4.82) | 3.78× (3.43–4.16) | 5.85× (5.36–6.39) | 4.22× (3.94–4.52) | 3.57× (3.30–3.85) | 3.13× (2.79–3.51) | 4.57× (4.24–4.94) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.015 s | 1,356 | 11.1 | 2.01× (1.91–2.11) | 2.24× (2.10–2.40) | 3.16× (2.95–3.39) | 2.47× (2.31–2.65) | 4.94× (4.63–5.26) | 3.97× (3.72–4.24) | 3.36× (3.15–3.58) | 2.94× (2.70–3.21) | 4.30× (4.04–4.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.074 s | 108 | 40.9 | 1.48× (1.47–1.50) | 3.36× (3.25–3.47) | 2.97× (2.92–3.02) | 2.93× (2.87–2.99) | 3.36× (3.26–3.46) | 3.72× (3.64–3.79) | 3.76× (3.65–3.88) | 1.44× (1.40–1.47) | 1.65× (1.60–1.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.047 s | 171 | 47.1 | 1.47× (1.33–1.64) | 3.21× (2.95–3.48) | 2.87× (2.74–3.01) | 3.66× (3.58–3.75) | 3.41× (3.25–3.58) | 5.97× (5.73–6.21) | 6.04× (5.72–6.37) | 2.30× (2.20–2.41) | 2.64× (2.52–2.78) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.038 s | 209 | 64.2 | 1.40× (1.37–1.44) | 2.70× (2.64–2.77) | 2.75× (2.65–2.85) | 3.25× (3.14–3.37) | 3.54× (3.34–3.76) | 7.28× (7.10–7.47) | 7.37× (7.06–7.70) | 2.81× (2.74–2.89) | 3.23× (3.12–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.081 s | 119 | 37.0 | 1.59× (1.57–1.61) | 3.92× (3.84–4.00) | 3.23× (3.20–3.27) | 3.25× (3.19–3.32) | 3.69× (3.64–3.75) | 4.66× (4.58–4.73) | 4.97× (4.88–5.07) | 1.72× (1.68–1.76) | 2.00× (1.91–2.08) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.051 s | 188 | 43.6 | 1.46× (1.19–1.80) | 3.36× (2.96–3.81) | 2.88× (2.60–3.20) | 3.88× (3.48–4.32) | 3.53× (3.07–4.06) | 7.03× (6.33–7.80) | 7.51× (6.80–8.28) | 2.59× (2.33–2.89) | 3.01× (2.72–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.042 s | 229 | 59.1 | 1.51× (1.45–1.56) | 2.93× (2.83–3.04) | 2.86× (2.68–3.05) | 3.77× (3.62–3.92) | 3.48× (3.37–3.60) | 8.90× (8.53–9.29) | 9.51× (9.15–9.88) | 3.28× (3.21–3.36) | 3.82× (3.67–3.97) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,227 | 4.3 | 0.67× (0.57–0.80) | 3.62× (3.00–4.37) | 5.12× (4.15–6.32) | 3.45× (2.89–4.12) | 7.82× (6.59–9.28) | 2.56× (2.14–3.06) | 2.56× (2.14–3.05) | 1.08× (0.91–1.29) | 2.35× (1.98–2.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 962 | 5.6 | 0.49× (0.48–0.50) | 3.01× (2.91–3.12) | 5.18× (5.04–5.33) | 2.94× (2.87–3.01) | 6.59× (6.44–6.75) | 2.18× (2.13–2.23) | 2.18× (2.11–2.25) | 0.92× (0.90–0.95) | 2.01× (1.95–2.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 943 | 5.5 | 0.48× (0.47–0.49) | 2.92× (2.85–2.99) | 5.02× (4.91–5.13) | 2.90× (2.83–2.98) | 6.42× (6.24–6.61) | 2.11× (2.07–2.16) | 2.11× (2.05–2.18) | 0.90× (0.87–0.92) | 1.94× (1.90–1.99) | yes |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 1 | 0.039 s | 392 | 11.5 | 2.02× (1.97–2.07) | 4.58× (4.45–4.72) | 5.02× (4.89–5.16) | 5.16× (5.01–5.32) | 5.46× (5.31–5.61) | 5.22× (5.05–5.40) | 5.00× (4.86–5.13) | 1.75× (1.70–1.81) | 2.07× (2.00–2.14) | yes |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 2 | 0.030 s | 517 | 15.9 | 1.39× (1.19–1.62) | 3.36× (2.81–4.03) | 3.92× (3.33–4.62) | 4.30× (3.67–5.04) | 4.32× (3.70–5.06) | 6.56× (5.63–7.64) | 6.28× (5.36–7.34) | 2.20× (1.88–2.57) | 2.60× (2.22–3.04) | yes |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 4 | 0.026 s | 581 | 24.8 | 1.52× (1.33–1.73) | 2.66× (2.54–2.80) | 3.41× (3.08–3.78) | 3.93× (3.79–4.08) | 4.14× (3.98–4.30) | 7.56× (7.31–7.83) | 7.24× (7.03–7.45) | 2.54× (2.46–2.62) | 3.00× (2.88–3.12) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 2.95× (2.87–3.03) | 7.35× (7.23–7.47) | 7.72× (7.59–7.85) | 8.84× (8.67–9.00) | 7.84× (7.67–8.01) | 8.09× (7.95–8.22) | 7.66× (7.52–7.80) | 2.33× (2.28–2.38) | 2.66× (2.61–2.72) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.82× (2.78–2.85) | 6.95× (6.85–7.05) | 7.50× (7.38–7.62) | 8.65× (8.43–8.87) | 7.36× (7.19–7.53) | 7.46× (7.32–7.60) | 7.07× (6.96–7.17) | 2.15× (2.12–2.19) | 2.46× (2.39–2.53) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 2.97× (2.84–3.10) | 5.26× (5.10–5.43) | 5.85× (5.73–5.97) | 6.37× (6.26–6.49) | 5.59× (5.51–5.67) | 4.61× (4.52–4.70) | 4.37× (4.23–4.50) | 1.33× (1.29–1.37) | 1.52× (1.49–1.55) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.31× (3.24–3.38) | 4.48× (3.98–5.04) | 3.72× (3.64–3.80) | 6.56× (6.39–6.74) | 2.83× (2.77–2.89) | 2.81× (2.77–2.85) | 1.10× (1.08–1.11) | 1.99× (1.95–2.04) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.56) | 2.69× (2.58–2.79) | 4.70× (4.59–4.81) | 3.18× (3.09–3.28) | 5.40× (5.29–5.52) | 2.38× (2.31–2.45) | 2.36× (2.30–2.43) | 0.92× (0.91–0.94) | 1.68× (1.63–1.72) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.48–0.56) | 2.73× (2.68–2.79) | 4.49× (4.37–4.62) | 3.06× (2.98–3.14) | 5.21× (5.06–5.36) | 2.28× (2.21–2.35) | 2.26× (2.20–2.33) | 0.88× (0.86–0.91) | 1.61× (1.56–1.65) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.00× (2.95–3.05) | 3.45× (3.39–3.50) | 4.16× (4.11–4.22) | 4.64× (4.55–4.74) | 5.53× (5.40–5.66) | 3.14× (3.04–3.24) | 2.67× (2.61–2.73) | 2.35× (2.17–2.55) | 3.03× (2.97–3.10) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.34× (2.25–2.43) | 2.70× (2.60–2.81) | 3.28× (3.17–3.39) | 3.58× (3.47–3.69) | 4.18× (4.07–4.29) | 2.28× (2.20–2.36) | 1.93× (1.87–2.00) | 1.71× (1.58–1.84) | 2.20× (2.13–2.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.99× (1.92–2.06) | 1.78× (1.70–1.87) | 2.16× (2.06–2.26) | 2.16× (2.07–2.24) | 2.37× (2.30–2.44) | 1.15× (1.11–1.20) | 0.98× (0.94–1.02) | 0.86× (0.80–0.94) | 1.11× (1.07–1.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.46–1.49) | 3.23× (3.12–3.34) | 2.88× (2.83–2.94) | 2.88× (2.83–2.94) | 3.31× (3.21–3.41) | 3.66× (3.59–3.73) | 3.70× (3.59–3.82) | 1.43× (1.39–1.46) | 1.55× (1.52–1.59) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.33–1.63) | 3.00× (2.92–3.08) | 2.61× (2.55–2.67) | 3.36× (3.30–3.43) | 2.95× (2.87–3.03) | 3.22× (3.16–3.29) | 3.26× (3.14–3.39) | 1.26× (1.23–1.28) | 1.37× (1.34–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.46× (1.40–1.52) | 2.73× (2.68–2.78) | 2.27× (2.17–2.39) | 2.96× (2.82–3.11) | 2.88× (2.75–3.01) | 2.36× (2.32–2.41) | 2.39× (2.30–2.49) | 0.92× (0.90–0.94) | 1.00× (0.99–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.56–1.60) | 3.81× (3.73–3.89) | 3.12× (3.08–3.16) | 3.21× (3.14–3.28) | 3.64× (3.59–3.69) | 4.58× (4.51–4.65) | 4.89× (4.80–4.98) | 1.70× (1.67–1.74) | 1.91× (1.83–1.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.41× (1.23–1.63) | 3.37× (2.96–3.85) | 2.64× (2.38–2.94) | 3.65× (3.26–4.09) | 3.16× (2.74–3.65) | 3.76× (3.38–4.19) | 4.01× (3.63–4.44) | 1.40× (1.25–1.57) | 1.56× (1.40–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.63× (1.55–1.71) | 3.15× (3.05–3.25) | 2.37× (2.31–2.44) | 3.39× (3.24–3.54) | 3.02× (2.96–3.08) | 2.84× (2.77–2.90) | 3.03× (2.95–3.10) | 1.05× (1.04–1.07) | 1.18× (1.13–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.71× (0.60–0.85) | 2.76× (2.29–3.34) | 3.79× (3.05–4.71) | 3.02× (2.53–3.60) | 6.64× (5.60–7.87) | 2.28× (1.91–2.72) | 2.27× (1.91–2.71) | 1.06× (0.89–1.25) | 1.58× (1.33–1.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.20× (2.14–2.26) | 3.78× (3.64–3.92) | 2.57× (2.52–2.62) | 5.49× (5.37–5.61) | 1.90× (1.86–1.94) | 1.89× (1.84–1.95) | 0.88× (0.86–0.90) | 1.32× (1.28–1.36) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.53) | 2.29× (2.22–2.36) | 3.70× (3.57–3.83) | 2.61× (2.54–2.68) | 5.49× (5.35–5.64) | 1.90× (1.86–1.93) | 1.89× (1.84–1.95) | 0.88× (0.85–0.91) | 1.32× (1.28–1.36) |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 1 | 1.98× (1.94–2.03) | 4.29× (4.18–4.41) | 4.70× (4.57–4.83) | 5.00× (4.85–5.15) | 5.28× (5.14–5.43) | 5.05× (4.89–5.22) | 4.83× (4.71–4.97) | 1.72× (1.67–1.78) | 1.89× (1.82–1.96) |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 2 | 1.52× (1.31–1.75) | 3.17× (2.75–3.66) | 3.57× (3.10–4.12) | 4.11× (3.57–4.72) | 3.85× (3.34–4.43) | 3.59× (3.12–4.13) | 3.44× (2.98–3.96) | 1.22× (1.06–1.41) | 1.34× (1.16–1.55) |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 4 | 1.67× (1.46–1.91) | 2.74× (2.61–2.88) | 3.10× (2.87–3.35) | 3.42× (3.26–3.60) | 3.17× (3.05–3.31) | 2.37× (2.26–2.49) | 2.27× (2.17–2.37) | 0.81× (0.78–0.84) | 0.89× (0.84–0.94) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.30× (0.30–0.31) | 0.34× (0.33–0.35) | 0.97× (0.97–0.97) | 0.79× (0.78–0.81) | 11.00× (10.97–11.02) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.33–0.35) | 0.51× (0.42–0.62) | 0.71× (0.69–0.74) | 0.60× (0.59–0.62) | 5.67× (5.52–5.82) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.35–0.37) | 0.58× (0.50–0.68) | 0.65× (0.63–0.67) | 0.58× (0.56–0.60) | 3.77× (3.67–3.88) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.85–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.18× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.69) | 0.58× (0.58–0.58) | 2.23× (2.23–2.24) | 0.87× (0.86–0.88) | 10.55× (10.52–10.58) | 0.86× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.72) | 0.66× (0.63–0.69) | 1.62× (1.58–1.67) | 0.83× (0.80–0.86) | 5.90× (5.73–6.08) | 0.48× (0.47–0.49) | 0.50× (0.49–0.52) | 0.55× (0.53–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.70× (0.66–0.73) | 0.74× (0.68–0.81) | 1.24× (1.20–1.29) | 0.78× (0.76–0.80) | 3.62× (3.51–3.72) | 0.28× (0.28–0.29) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.73–0.73) | 5.14× (5.13–5.16) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.49× (0.48–0.51) | 0.42× (0.40–0.43) | 0.89× (0.87–0.92) | 0.72× (0.70–0.74) | 3.10× (3.02–3.18) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.64× (0.62–0.66) | 0.46× (0.45–0.47) | 0.88× (0.86–0.90) | 0.81× (0.79–0.83) | 2.56× (2.50–2.61) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.18× (1.17–1.18) | 0.83× (0.83–0.84) | 5.21× (5.19–5.22) | 0.32× (0.32–0.33) | 0.35× (0.35–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.48× (0.45–0.50) | 0.37× (0.34–0.41) | 0.84× (0.81–0.88) | 0.72× (0.69–0.75) | 2.89× (2.78–3.01) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.58–0.61) | 0.48× (0.45–0.51) | 0.80× (0.79–0.81) | 0.82× (0.79–0.85) | 2.31× (2.28–2.33) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.28× (1.28–1.28) | 0.92× (0.91–0.92) | 6.42× (6.40–6.43) | 0.42× (0.42–0.42) | 0.44× (0.44–0.45) | 1.10× (1.10–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.24× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.90–0.91) | 6.18× (6.16–6.20) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.18× (6.16–6.20) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.54) | 0.74× (0.73–0.74) | 7.07× (7.06–7.08) | 0.43× (0.43–0.43) | 0.45× (0.45–0.46) | 0.70× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 2 | 35 MB | 0.48× (0.48–0.49) | 0.41× (0.38–0.45) | 1.09× (1.07–1.10) | 0.74× (0.73–0.75) | 3.63× (3.57–3.69) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.36× (0.35–0.36) | 0.17× (0.17–0.18) |
| `text` (2.29 MB → 15.3 MB, 6.7×) | 4 | 54 MB | 0.51× (0.49–0.53) | 0.48× (0.45–0.51) | 0.94× (0.91–0.96) | 0.78× (0.76–0.79) | 2.40× (2.35–2.45) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 739 | 1.36 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,269 | 1.48 | 1.08× (1.06–1.11) | 86% | 1.03× (1.02–1.04) | 1.04× (1.01–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,489 | 2.37 | 1.75× (1.71–1.81) | 50% | 1.26× (1.20–1.32) | 1.77× (1.68–1.86) |

**Best:** mibz2 at 4 threads (1,489 MB/s); lbzip2 at 4 threads (307 MB/s); pbz2 at 4 threads (475 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.85, mibz2 4t 1.02, lbzip2 1t 0.08, lbzip2 2t 0.37, lbzip2 4t 0.44, pbz2 1t 0.00, pbz2 2t 0.45, pbz2 4t 0.56. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 14%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.38 | 0.01 | 0.07 | 0.141 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4325 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 37.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 10.4% |
| MTF + RLE2 | 1.44 | 21.0% |
| T-vector build | 1.28 | 18.6% |
| walk (the one each build uses) | 3.01 | 43.8% |
| of which: segment assembly | 0.13 | 1.9% |
| RLE1 | 0.15 | 2.2% |
| CRC | 0.25 | 3.7% |
| **total** | 6.86 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.298 | 0.724 | (in its total) | 2.44× (2.39–2.48) |  |
| walk | 0.650 | 1.613 | (in its total) | 2.48× (2.44–2.53) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.028 | 0.031 | (in its total) | 1.13× (1.11–1.16) |  |
| inverse BWT, total | 0.976 | 2.369 | 1.310 | 2.43× (2.39–2.48) | 1.34× (1.32–1.35) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 41m30s ± 5m01s |
| 4 threads | 20m44s ± 2m58s |
| 4 threads, the sample's overlap gap as a fixed cost | 14m00s ± 2m04s |
| the scanner alone (its serial part) | 5m58s ± 19.7s |
| the workers alone, over 4 | 14m00s ± 2m04s |

At 4 threads the workers bound it. Per byte: the scanner 3.5 ns a byte of bz2, the workers 1.84 ns a byte of output at 4 threads (CPU, summed over them), 1.17 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 9 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,292,041 | 15,297,850 | \`41057b6efb1542bf…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4325.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

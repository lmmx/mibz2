# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2902/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`19d7b0a`](<https://github.com/lmmx/mibz2/commit/19d7b0af7b7fdd89e087a12e7b53ce564a1ab80b>) (2026-12-08).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/48064061046>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.369 s | 569 | 6.5 | 3.32× (3.29–3.34) | 7.61× (7.57–7.66) | 7.92× (7.86–7.99) | 8.92× (8.87–8.98) | 7.82× (7.76–7.88) | 8.22× (8.18–8.26) | 7.78× (7.74–7.83) | 2.46× (2.44–2.48) | 2.73× (2.72–2.75) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.211 s | 994 | 7.2 | 3.42× (3.28–3.57) | 6.81× (6.56–7.07) | 7.86× (7.53–8.21) | 8.29× (7.93–8.67) | 7.28× (6.96–7.60) | 14.11× (13.57–14.66) | 13.35× (12.83–13.90) | 4.23× (4.05–4.40) | 4.69× (4.50–4.88) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.175 s | 1,198 | 11.4 | 3.41× (3.31–3.50) | 5.05× (4.94–5.16) | 6.18× (6.02–6.34) | 5.99× (5.87–6.13) | 5.97× (5.83–6.11) | 17.29× (17.06–17.51) | 16.36× (16.13–16.59) | 5.18× (5.10–5.25) | 5.74× (5.66–5.83) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,351 | 3.0 | 0.69× (0.68–0.70) | 4.12× (4.05–4.19) | 5.50× (5.41–5.59) | 4.29× (4.22–4.37) | 7.35× (7.14–7.57) | 3.21× (3.14–3.28) | 3.20× (3.14–3.25) | 1.15× (1.12–1.19) | 2.38× (2.14–2.65) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,133 | 3.7 | 0.54× (0.53–0.55) | 2.94× (2.83–3.06) | 5.79× (5.69–5.89) | 3.62× (3.55–3.68) | 6.11× (5.99–6.23) | 2.70× (2.66–2.74) | 2.68× (2.64–2.73) | 0.97× (0.94–0.99) | 2.00× (1.80–2.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,108 | 3.8 | 0.54× (0.53–0.55) | 2.85× (2.78–2.91) | 5.68× (5.55–5.81) | 3.55× (3.47–3.63) | 6.02× (5.91–6.13) | 2.64× (2.58–2.71) | 2.63× (2.57–2.69) | 0.95× (0.93–0.98) | 1.96× (1.75–2.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 845 | 4.7 | 3.12× (3.08–3.15) | 3.53× (3.51–3.55) | 4.50× (4.38–4.62) | 4.70× (4.68–4.73) | 5.11× (5.07–5.16) | 3.18× (3.16–3.20) | 2.60× (2.59–2.62) | 2.39× (2.37–2.41) | 3.51× (3.50–3.53) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,184 | 6.2 | 2.30× (2.11–2.51) | 2.99× (2.71–3.29) | 4.49× (4.22–4.77) | 3.71× (3.32–4.16) | 5.21× (4.82–5.62) | 4.20× (3.90–4.52) | 3.44× (3.19–3.71) | 3.16× (2.93–3.40) | 4.65× (4.31–5.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,077 | 12.1 | 2.03× (1.91–2.15) | 2.16× (1.97–2.37) | 3.38× (3.16–3.62) | 2.42× (2.22–2.63) | 4.47× (4.28–4.66) | 3.93× (3.70–4.18) | 3.22× (3.03–3.42) | 2.95× (2.78–3.13) | 4.35× (4.09–4.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.102 s | 79 | 47.5 | 1.48× (1.43–1.54) | 2.85× (2.74–2.97) | 2.61× (2.51–2.72) | 2.69× (2.60–2.78) | 3.03× (2.90–3.16) | 3.21× (3.09–3.34) | 3.30× (3.19–3.42) | 1.34× (1.29–1.39) | 1.49× (1.45–1.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.062 s | 130 | 53.3 | 1.41× (1.34–1.49) | 2.72× (2.61–2.84) | 2.58× (2.50–2.67) | 3.38× (3.24–3.52) | 3.13× (3.02–3.24) | 5.28× (5.11–5.45) | 5.43× (5.24–5.63) | 2.21× (2.13–2.29) | 2.46× (2.35–2.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 68.3 | 1.55× (1.50–1.60) | 2.50× (2.44–2.56) | 2.50× (2.38–2.63) | 3.11× (2.97–3.26) | 3.32× (3.23–3.40) | 6.81× (6.64–6.98) | 7.01× (6.82–7.19) | 2.85× (2.77–2.92) | 3.17× (3.08–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 88 | 42.5 | 1.65× (1.61–1.69) | 3.34× (3.26–3.42) | 2.91× (2.85–2.97) | 3.01× (2.93–3.08) | 3.38× (3.29–3.48) | 4.03× (3.93–4.14) | 4.29× (4.19–4.40) | 1.64× (1.60–1.68) | 1.94× (1.89–1.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 146 | 47.6 | 1.51× (1.48–1.54) | 3.10× (3.02–3.18) | 2.81× (2.75–2.88) | 3.89× (3.83–3.95) | 3.44× (3.36–3.52) | 6.71× (6.56–6.85) | 7.14× (7.03–7.26) | 2.72× (2.67–2.77) | 3.23× (3.18–3.28) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 173 | 65.7 | 1.61× (1.57–1.65) | 2.61× (2.55–2.68) | 2.54× (2.46–2.62) | 3.49× (3.43–3.55) | 3.25× (3.20–3.30) | 8.02× (7.87–8.16) | 8.54× (8.44–8.64) | 3.25× (3.21–3.29) | 3.86× (3.81–3.90) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,075 | 4.1 | 0.79× (0.76–0.82) | 4.36× (4.22–4.50) | 5.47× (5.29–5.65) | 3.89× (3.76–4.02) | 8.43× (8.13–8.75) | 2.87× (2.79–2.95) | 2.91× (2.82–3.01) | 1.19× (1.15–1.24) | 2.19× (2.12–2.26) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 826 | 5.4 | 0.53× (0.52–0.54) | 2.53× (2.47–2.60) | 5.09× (4.97–5.21) | 3.03× (2.96–3.10) | 6.44× (6.27–6.61) | 2.21× (2.17–2.26) | 2.25× (2.19–2.31) | 0.92× (0.89–0.95) | 1.69× (1.65–1.73) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 816 | 5.3 | 0.53× (0.52–0.55) | 2.52× (2.45–2.58) | 5.04× (4.92–5.17) | 3.02× (2.95–3.10) | 6.44× (6.26–6.63) | 2.19× (2.14–2.25) | 2.23× (2.17–2.28) | 0.91× (0.88–0.94) | 1.67× (1.63–1.71) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 325 | 11.8 | 2.28× (2.24–2.33) | 4.55× (4.48–4.63) | 5.16× (5.07–5.24) | 5.47× (5.38–5.57) | 5.63× (5.52–5.74) | 5.43× (5.33–5.52) | 5.32× (5.23–5.42) | 1.89× (1.83–1.94) | 2.25× (2.19–2.31) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 422 | 16.2 | 1.70× (1.62–1.78) | 3.53× (3.28–3.80) | 4.16× (3.96–4.38) | 4.70× (4.42–5.00) | 4.68× (4.51–4.85) | 7.17× (6.96–7.40) | 7.04× (6.81–7.27) | 2.49× (2.40–2.59) | 2.97× (2.87–3.08) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 477 | 26.2 | 1.67× (1.58–1.76) | 2.61× (2.41–2.82) | 3.44× (3.28–3.62) | 3.77× (3.58–3.98) | 4.07× (3.85–4.31) | 7.99× (7.58–8.43) | 7.84× (7.43–8.28) | 2.78× (2.61–2.96) | 3.31× (3.15–3.48) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.31× (3.28–3.33) | 7.57× (7.53–7.62) | 7.88× (7.81–7.95) | 8.89× (8.83–8.94) | 7.79× (7.73–7.85) | 8.19× (8.15–8.23) | 7.75× (7.71–7.80) | 2.46× (2.44–2.48) | 2.71× (2.69–2.72) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.14× (3.02–3.25) | 7.00× (6.85–7.15) | 7.32× (7.17–7.47) | 8.56× (8.41–8.71) | 7.19× (7.02–7.36) | 7.40× (7.26–7.54) | 7.00× (6.86–7.14) | 2.22× (2.17–2.27) | 2.45× (2.40–2.50) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.20× (3.11–3.30) | 5.37× (5.23–5.51) | 5.69× (5.56–5.82) | 6.39× (6.26–6.52) | 5.58× (5.48–5.69) | 4.72× (4.64–4.80) | 4.46× (4.40–4.53) | 1.41× (1.39–1.43) | 1.56× (1.54–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.46× (3.40–3.52) | 4.66× (4.57–4.75) | 3.95× (3.89–4.02) | 6.70× (6.51–6.90) | 2.98× (2.92–3.05) | 2.97× (2.92–3.02) | 1.14× (1.11–1.17) | 1.95× (1.91–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.59) | 2.76× (2.67–2.85) | 4.89× (4.80–4.99) | 3.28× (3.22–3.34) | 5.45× (5.35–5.56) | 2.45× (2.41–2.48) | 2.44× (2.40–2.48) | 0.93× (0.91–0.96) | 1.60× (1.57–1.62) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.97× (2.91–3.04) | 4.89× (4.81–4.96) | 3.28× (3.21–3.34) | 5.45× (5.36–5.54) | 2.45× (2.40–2.49) | 2.44× (2.39–2.48) | 0.93× (0.91–0.96) | 1.60× (1.56–1.63) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.97× (2.93–3.00) | 3.23× (3.21–3.24) | 3.95× (3.77–4.13) | 4.44× (4.42–4.46) | 4.83× (4.78–4.87) | 3.02× (3.01–3.04) | 2.49× (2.48–2.50) | 2.29× (2.27–2.31) | 3.00× (2.97–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.43× (2.40–2.46) | 2.64× (2.58–2.71) | 3.58× (3.51–3.65) | 3.56× (3.51–3.60) | 3.84× (3.79–3.90) | 2.30× (2.28–2.32) | 1.89× (1.87–1.91) | 1.74× (1.72–1.76) | 2.28× (2.25–2.31) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.05–2.21) | 1.81× (1.75–1.88) | 2.38× (2.31–2.46) | 2.20× (2.10–2.30) | 2.27× (2.17–2.37) | 1.16× (1.12–1.21) | 0.96× (0.92–0.99) | 0.88× (0.85–0.91) | 1.15× (1.11–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.48× (1.43–1.53) | 2.76× (2.65–2.87) | 2.56× (2.47–2.65) | 2.67× (2.58–2.76) | 3.00× (2.87–3.13) | 3.18× (3.06–3.31) | 3.28× (3.17–3.39) | 1.34× (1.29–1.39) | 1.47× (1.41–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.39× (1.34–1.43) | 2.62× (2.54–2.70) | 2.32× (2.25–2.40) | 3.15× (3.06–3.24) | 2.72× (2.64–2.81) | 2.85× (2.77–2.93) | 2.93× (2.84–3.02) | 1.20× (1.16–1.24) | 1.31× (1.27–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.65–1.71) | 2.59× (2.54–2.65) | 2.18× (2.13–2.22) | 2.98× (2.92–3.03) | 2.80× (2.74–2.86) | 2.26× (2.23–2.28) | 2.32× (2.28–2.36) | 0.95× (0.94–0.96) | 1.04× (1.02–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.64× (1.60–1.68) | 3.24× (3.16–3.32) | 2.84× (2.77–2.90) | 2.98× (2.90–3.05) | 3.35× (3.26–3.44) | 3.99× (3.89–4.09) | 4.24× (4.14–4.35) | 1.63× (1.59–1.67) | 1.88× (1.84–1.92) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.53–1.55) | 3.07× (3.05–3.09) | 2.62× (2.60–2.63) | 3.68× (3.65–3.71) | 3.10× (3.03–3.16) | 3.59× (3.55–3.62) | 3.82× (3.79–3.84) | 1.46× (1.45–1.48) | 1.69× (1.68–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.79× (1.75–1.84) | 2.83× (2.76–2.91) | 2.26× (2.20–2.31) | 3.27× (3.19–3.36) | 2.93× (2.87–3.00) | 2.60× (2.54–2.66) | 2.77× (2.71–2.83) | 1.06× (1.04–1.09) | 1.23× (1.20–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.77–0.85) | 2.96× (2.80–3.12) | 4.10× (3.89–4.32) | 3.41× (3.23–3.59) | 7.21× (6.82–7.63) | 2.55× (2.43–2.68) | 2.59× (2.45–2.73) | 1.15× (1.09–1.21) | 1.64× (1.55–1.73) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.56–0.59) | 2.22× (2.17–2.27) | 3.92× (3.83–4.03) | 2.71× (2.64–2.77) | 5.50× (5.36–5.65) | 1.96× (1.92–2.00) | 1.99× (1.94–2.04) | 0.88× (0.86–0.90) | 1.26× (1.22–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.58) | 2.44× (2.39–2.50) | 3.95× (3.85–4.05) | 2.76× (2.70–2.82) | 5.64× (5.49–5.79) | 1.99× (1.94–2.03) | 2.01× (1.97–2.06) | 0.89× (0.87–0.92) | 1.27× (1.24–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.24× (2.20–2.28) | 4.41× (4.34–4.49) | 4.95× (4.86–5.04) | 5.32× (5.24–5.41) | 5.48× (5.38–5.58) | 5.28× (5.19–5.37) | 5.18× (5.09–5.27) | 1.86× (1.80–1.92) | 2.04× (2.00–2.07) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.72× (1.70–1.74) | 3.38× (3.32–3.44) | 3.75× (3.69–3.82) | 4.45× (4.38–4.52) | 4.06× (3.99–4.13) | 3.84× (3.78–3.90) | 3.77× (3.71–3.83) | 1.35× (1.31–1.40) | 1.48× (1.46–1.51) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.74× (1.68–1.80) | 2.67× (2.58–2.76) | 2.94× (2.89–3.00) | 3.33× (3.27–3.40) | 3.13× (3.07–3.18) | 2.40× (2.36–2.43) | 2.35× (2.32–2.39) | 0.84× (0.82–0.87) | 0.93× (0.91–0.94) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.33× (0.32–0.34) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.43× (11.40–11.46) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.48× (0.41–0.56) | 0.72× (0.69–0.74) | 0.61× (0.59–0.63) | 5.73× (5.57–5.90) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.35–0.38) | 0.60× (0.53–0.68) | 0.64× (0.61–0.68) | 0.57× (0.55–0.59) | 3.76× (3.60–3.94) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.69) | 0.58× (0.57–0.58) | 2.23× (2.22–2.23) | 0.88× (0.87–0.89) | 10.50× (10.48–10.52) | 0.86× (0.86–0.86) | 0.90× (0.90–0.91) | 0.97× (0.96–0.98) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.72) | 0.64× (0.59–0.70) | 1.67× (1.62–1.72) | 0.84× (0.82–0.86) | 6.06× (5.89–6.23) | 0.49× (0.48–0.51) | 0.52× (0.50–0.53) | 0.56× (0.54–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.66× (0.63–0.70) | 0.73× (0.67–0.79) | 1.19× (1.12–1.26) | 0.74× (0.70–0.78) | 3.49× (3.32–3.68) | 0.27× (0.26–0.29) | 0.29× (0.27–0.30) | 0.31× (0.30–0.33) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.16× (1.15–1.16) | 0.73× (0.73–0.74) | 5.13× (5.12–5.15) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.48× (0.47–0.50) | 0.38× (0.35–0.42) | 0.88× (0.86–0.90) | 0.70× (0.68–0.73) | 3.04× (2.97–3.11) | 0.19× (0.19–0.20) | 0.20× (0.19–0.21) | 0.30× (0.30–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.67) | 0.46× (0.45–0.48) | 0.87× (0.85–0.88) | 0.82× (0.80–0.84) | 2.53× (2.49–2.57) | 0.15× (0.15–0.16) | 0.16× (0.15–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.17× (5.16–5.18) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 40 MB | 0.49× (0.47–0.50) | 0.37× (0.34–0.41) | 0.87× (0.85–0.89) | 0.75× (0.73–0.77) | 2.99× (2.91–3.06) | 0.19× (0.18–0.19) | 0.20× (0.19–0.20) | 0.30× (0.29–0.30) | 0.15× (0.15–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.59× (0.58–0.61) | 0.47× (0.45–0.50) | 0.80× (0.78–0.81) | 0.81× (0.77–0.85) | 2.30× (2.26–2.34) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.29) | 1.28× (1.27–1.28) | 0.92× (0.92–0.93) | 6.40× (6.39–6.41) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.27–0.30) | 0.23× (0.22–0.24) | 1.83× (1.75–1.90) | 0.89× (0.85–0.93) | 6.06× (5.81–6.32) | 0.40× (0.38–0.42) | 0.42× (0.40–0.43) | 1.03× (0.99–1.08) | 0.14× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.16× (6.13–6.18) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.74) | 7.04× (7.02–7.05) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.52) | 0.45× (0.42–0.49) | 1.11× (1.08–1.15) | 0.76× (0.73–0.79) | 3.71× (3.58–3.84) | 0.23× (0.22–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.38) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 58 MB | 0.48× (0.46–0.50) | 0.44× (0.40–0.47) | 0.87× (0.84–0.90) | 0.73× (0.70–0.75) | 2.24× (2.17–2.31) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 569 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 994 | 1.94 | 1.11× (1.09–1.13) | 86% | 1.02× (1.02–1.03) | 1.05× (1.02–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,198 | 3.07 | 1.74× (1.70–1.77) | 53% | 1.23× (1.21–1.25) | 1.68× (1.64–1.72) |

**Best:** mibz2 at 4 threads (1,198 MB/s); lbzip2 at 4 threads (236 MB/s); pbz2 at 4 threads (352 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.01, lbzip2 1t 0.07, lbzip2 2t 0.27, lbzip2 4t 0.41, pbz2 1t 0.00, pbz2 2t 0.39, pbz2 4t 0.46. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.52 | 0.02 | 0.07 | 0.175 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3699 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.58 | 19.1% |
| T-vector build | 1.50 | 18.1% |
| walk (the one each build uses) | 4.11 | 49.7% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.28 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.059 | (in its total) | 2.69× (2.66–2.73) |  |
| walk | 1.063 | 2.062 | (in its total) | 1.93× (1.90–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.038 | 0.042 | (in its total) | 1.09× (1.05–1.13) |  |
| inverse BWT, total | 1.492 | 3.163 | 1.889 | 2.11× (2.07–2.14) | 1.27× (1.24–1.29) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m46s ± 6m31s |
| 4 threads | 25m35s ± 3m36s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m37s ± 2m38s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 18m37s ± 2m38s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.44 ns a byte of output at 4 threads (CPU, summed over them), 1.52 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3699.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3377/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`69176fa`](<https://github.com/lmmx/mibz2/commit/69176faba26ab5a9d4ef33c3a3b4e7813d8cc84f>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49358142129>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.469 s | 447 | 6.6 | 3.23× (3.20–3.26) | 7.41× (7.34–7.48) | 7.67× (7.57–7.77) | 8.39× (8.30–8.49) | 7.48× (7.39–7.58) | 8.10× (8.00–8.20) | 7.59× (7.50–7.69) | 2.38× (2.35–2.41) | 2.78× (2.76–2.81) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.274 s | 766 | 7.3 | 3.09× (2.92–3.28) | 6.65× (6.30–7.02) | 7.72× (7.26–8.21) | 7.58× (7.14–8.05) | 6.76× (6.39–7.16) | 13.58× (12.75–14.47) | 12.74× (12.02–13.50) | 3.99× (3.78–4.22) | 4.67× (4.42–4.93) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.222 s | 945 | 11.7 | 3.21× (3.14–3.28) | 4.93× (4.86–5.01) | 6.11× (6.04–6.19) | 5.58× (5.52–5.65) | 5.57× (5.51–5.62) | 17.16× (16.91–17.42) | 16.10× (15.90–16.30) | 5.05× (4.96–5.13) | 5.90× (5.80–6.00) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,078 | 3.0 | 0.70× (0.68–0.72) | 4.21× (4.03–4.39) | 5.04× (4.93–5.16) | 3.96× (3.87–4.05) | 6.95× (6.85–7.05) | 3.30× (3.24–3.36) | 2.95× (2.89–3.01) | 1.17× (1.15–1.18) | 1.65× (1.62–1.69) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 907 | 3.7 | 0.58× (0.55–0.60) | 2.75× (2.65–2.87) | 5.81× (5.59–6.03) | 3.34× (3.22–3.47) | 5.79× (5.63–5.96) | 2.75× (2.65–2.86) | 2.46× (2.36–2.56) | 0.97× (0.93–1.01) | 1.38× (1.32–1.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 897 | 3.7 | 0.57× (0.55–0.58) | 2.74× (2.66–2.83) | 5.67× (5.54–5.81) | 3.29× (3.21–3.38) | 5.78× (5.69–5.87) | 2.72× (2.65–2.80) | 2.44× (2.37–2.51) | 0.96× (0.94–0.99) | 1.36× (1.32–1.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 629 | 5.0 | 3.22× (3.09–3.36) | 3.28× (3.21–3.34) | 4.26× (4.11–4.41) | 4.33× (4.27–4.38) | 4.70× (4.62–4.78) | 2.81× (2.77–2.85) | 2.36× (2.34–2.39) | 2.21× (2.18–2.25) | 3.26× (3.20–3.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 907 | 6.5 | 2.54× (2.20–2.94) | 3.12× (2.87–3.40) | 4.43× (4.24–4.63) | 3.67× (3.59–3.75) | 5.17× (5.06–5.28) | 4.05× (3.97–4.13) | 3.40× (3.34–3.47) | 3.19× (3.12–3.26) | 4.70× (4.59–4.81) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 805 | 12.3 | 1.98× (1.91–2.05) | 2.13× (2.01–2.26) | 3.27× (3.09–3.45) | 2.33× (2.27–2.39) | 4.25× (4.12–4.37) | 3.64× (3.54–3.74) | 3.06× (2.98–3.15) | 2.87× (2.79–2.95) | 4.23× (4.08–4.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.120 s | 67 | 44.7 | 1.51× (1.49–1.53) | 3.00× (2.97–3.04) | 2.67× (2.64–2.71) | 2.73× (2.71–2.76) | 3.18× (3.15–3.21) | 3.46× (3.43–3.50) | 3.54× (3.50–3.57) | 1.33× (1.32–1.35) | 1.54× (1.52–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.074 s | 108 | 51.0 | 1.42× (1.38–1.46) | 2.80× (2.72–2.87) | 2.62× (2.53–2.71) | 3.37× (3.26–3.48) | 3.27× (3.14–3.40) | 5.54× (5.36–5.71) | 5.66× (5.48–5.84) | 2.14× (2.07–2.20) | 2.46× (2.39–2.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.062 s | 129 | 71.2 | 1.53× (1.49–1.56) | 2.41× (2.37–2.45) | 2.31× (2.25–2.36) | 2.84× (2.79–2.88) | 3.20× (3.16–3.25) | 6.70× (6.60–6.81) | 6.85× (6.75–6.96) | 2.59× (2.54–2.64) | 2.97× (2.92–3.03) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.134 s | 72 | 41.6 | 1.62× (1.60–1.64) | 3.30× (3.24–3.35) | 2.77× (2.73–2.82) | 2.89× (2.84–2.94) | 3.34× (3.29–3.39) | 3.94× (3.87–4.01) | 4.30× (4.23–4.37) | 1.52× (1.50–1.55) | 1.83× (1.79–1.86) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.083 s | 115 | 47.8 | 1.51× (1.46–1.56) | 3.03× (2.95–3.11) | 2.72× (2.63–2.82) | 3.84× (3.59–4.10) | 3.37× (3.26–3.47) | 6.44× (6.26–6.62) | 7.03× (6.84–7.23) | 2.49× (2.42–2.57) | 2.99× (2.90–3.08) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.070 s | 138 | 69.7 | 1.60× (1.52–1.68) | 2.58× (2.47–2.70) | 2.45× (2.29–2.62) | 3.31× (3.12–3.51) | 3.10× (2.96–3.25) | 7.47× (7.08–7.88) | 8.16× (7.73–8.61) | 2.89× (2.74–3.05) | 3.47× (3.28–3.66) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 855 | 4.1 | 0.81× (0.80–0.83) | 3.91× (3.63–4.21) | 5.08× (4.90–5.27) | 3.67× (3.59–3.75) | 8.14× (7.97–8.31) | 3.01× (2.94–3.07) | 2.77× (2.71–2.83) | 1.19× (1.16–1.22) | 1.76× (1.71–1.82) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 647 | 5.5 | 0.60× (0.57–0.63) | 2.69× (2.61–2.77) | 4.96× (4.82–5.09) | 2.85× (2.79–2.92) | 6.21× (6.08–6.34) | 2.30× (2.25–2.35) | 2.12× (2.07–2.17) | 0.91× (0.89–0.93) | 1.35× (1.31–1.39) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.016 s | 635 | 5.4 | 0.58× (0.56–0.59) | 2.65× (2.57–2.73) | 4.86× (4.75–4.97) | 2.80× (2.74–2.86) | 6.14× (6.03–6.25) | 2.26× (2.22–2.30) | 2.08× (2.04–2.12) | 0.89× (0.88–0.91) | 1.33× (1.28–1.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.062 s | 254 | 11.9 | 2.44× (2.39–2.50) | 4.83× (4.72–4.94) | 5.33× (5.22–5.45) | 5.35× (5.23–5.46) | 5.47× (5.32–5.62) | 5.98× (5.85–6.12) | 5.67× (5.55–5.79) | 1.83× (1.79–1.87) | 2.30× (2.24–2.35) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.048 s | 329 | 17.0 | 1.74× (1.69–1.80) | 3.53× (3.24–3.84) | 4.27× (4.03–4.51) | 4.38× (4.12–4.66) | 4.42× (4.23–4.61) | 7.56× (7.26–7.87) | 7.17× (6.88–7.47) | 2.31× (2.22–2.41) | 2.90× (2.78–3.03) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.043 s | 368 | 27.0 | 1.71× (1.63–1.79) | 2.56× (2.39–2.74) | 3.39× (3.29–3.49) | 3.51× (3.39–3.63) | 3.81× (3.72–3.90) | 8.51× (8.21–8.83) | 8.07× (7.79–8.36) | 2.61× (2.50–2.71) | 3.27× (3.14–3.41) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.22× (3.19–3.25) | 7.37× (7.30–7.44) | 7.63× (7.53–7.73) | 8.36× (8.27–8.46) | 7.45× (7.36–7.55) | 8.06× (7.96–8.16) | 7.56× (7.47–7.65) | 2.37× (2.35–2.40) | 2.76× (2.74–2.79) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.06× (3.04–3.09) | 6.93× (6.88–6.98) | 7.34× (7.29–7.38) | 8.07× (8.03–8.11) | 6.87× (6.83–6.91) | 7.32× (7.24–7.40) | 6.87× (6.80–6.94) | 2.16× (2.13–2.18) | 2.51× (2.49–2.52) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.00× (2.97–3.04) | 5.07× (5.01–5.14) | 5.45× (5.39–5.52) | 5.74× (5.68–5.80) | 5.02× (4.96–5.08) | 4.55× (4.49–4.60) | 4.26× (4.22–4.31) | 1.34× (1.32–1.36) | 1.56× (1.54–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.71–0.76) | 3.60× (3.51–3.68) | 4.45× (4.37–4.54) | 3.66× (3.58–3.76) | 6.35× (6.25–6.45) | 3.07× (3.01–3.13) | 2.76× (2.70–2.81) | 1.15× (1.14–1.17) | 1.17× (1.13–1.22) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.61× (0.59–0.64) | 2.87× (2.79–2.96) | 5.02× (4.88–5.17) | 3.05× (2.94–3.16) | 5.19× (5.06–5.33) | 2.50× (2.41–2.60) | 2.25× (2.17–2.33) | 0.94× (0.90–0.98) | 0.96× (0.92–1.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.59× (0.57–0.60) | 3.22× (3.14–3.30) | 5.04× (4.97–5.11) | 3.05× (2.97–3.13) | 5.22× (5.14–5.31) | 2.51× (2.44–2.58) | 2.26× (2.19–2.32) | 0.94× (0.92–0.97) | 0.96× (0.92–1.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.08× (2.96–3.21) | 3.05× (3.00–3.10) | 3.92× (3.81–4.03) | 4.12× (4.06–4.18) | 4.47× (4.38–4.56) | 2.70× (2.66–2.74) | 2.28× (2.26–2.31) | 2.14× (2.11–2.18) | 2.95× (2.90–2.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.31–2.39) | 2.63× (2.59–2.68) | 3.24× (3.18–3.30) | 3.35× (3.30–3.40) | 3.54× (3.48–3.60) | 2.07× (2.03–2.10) | 1.75× (1.72–1.77) | 1.64× (1.61–1.66) | 2.25× (2.22–2.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.09× (1.95–2.23) | 1.84× (1.80–1.89) | 2.34× (2.28–2.40) | 2.16× (2.10–2.22) | 2.22× (2.15–2.30) | 1.08× (1.04–1.11) | 0.91× (0.88–0.94) | 0.85× (0.82–0.88) | 1.17× (1.14–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.48–1.52) | 2.91× (2.88–2.94) | 2.59× (2.57–2.61) | 2.70× (2.68–2.73) | 3.14× (3.11–3.17) | 3.42× (3.38–3.45) | 3.49× (3.46–3.52) | 1.33× (1.32–1.34) | 1.50× (1.49–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.40–1.44) | 2.73× (2.71–2.75) | 2.40× (2.37–2.43) | 3.19× (3.16–3.22) | 2.84× (2.81–2.87) | 3.01× (2.98–3.05) | 3.08× (3.04–3.11) | 1.17× (1.16–1.19) | 1.32× (1.30–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.60× (1.51–1.69) | 2.49× (2.45–2.54) | 2.01× (1.97–2.05) | 2.75× (2.70–2.81) | 2.61× (2.58–2.65) | 2.18× (2.15–2.21) | 2.23× (2.19–2.26) | 0.85× (0.83–0.86) | 0.95× (0.94–0.97) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.61× (1.59–1.63) | 3.23× (3.18–3.28) | 2.71× (2.66–2.76) | 2.86× (2.82–2.91) | 3.30× (3.26–3.35) | 3.89× (3.82–3.96) | 4.25× (4.18–4.31) | 1.51× (1.49–1.54) | 1.78× (1.76–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.49–1.53) | 2.99× (2.97–3.02) | 2.47× (2.44–2.50) | 3.49× (3.42–3.57) | 2.98× (2.93–3.03) | 3.39× (3.34–3.45) | 3.70× (3.64–3.76) | 1.32× (1.30–1.34) | 1.55× (1.53–1.58) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.69× (1.61–1.78) | 2.66× (2.57–2.75) | 2.00× (1.94–2.06) | 2.91× (2.85–2.98) | 2.65× (2.62–2.68) | 2.33× (2.28–2.38) | 2.55× (2.49–2.60) | 0.91× (0.89–0.93) | 1.07× (1.04–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.86) | 3.13× (3.07–3.20) | 4.07× (4.00–4.15) | 3.26× (3.19–3.33) | 7.05× (6.90–7.20) | 2.70× (2.64–2.76) | 2.50× (2.45–2.54) | 1.16× (1.13–1.19) | 1.15× (1.08–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.64× (0.61–0.66) | 2.38× (2.33–2.43) | 4.04× (3.98–4.11) | 2.56× (2.51–2.61) | 5.30× (5.19–5.40) | 2.03× (1.99–2.07) | 1.87× (1.84–1.91) | 0.87× (0.85–0.90) | 0.86× (0.81–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.60× (0.59–0.62) | 2.58× (2.52–2.64) | 3.99× (3.94–4.04) | 2.58× (2.53–2.63) | 5.36× (5.26–5.47) | 2.04× (2.00–2.08) | 1.88× (1.84–1.92) | 0.88× (0.86–0.90) | 0.87× (0.82–0.92) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.40× (2.35–2.45) | 4.62× (4.52–4.72) | 5.08× (4.96–5.20) | 5.21× (5.10–5.32) | 5.32× (5.18–5.47) | 5.82× (5.69–5.95) | 5.52× (5.40–5.64) | 1.81× (1.77–1.84) | 2.20× (2.16–2.24) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.80× (1.76–1.84) | 3.38× (3.31–3.45) | 3.75× (3.67–3.83) | 4.14× (4.06–4.23) | 3.83× (3.74–3.92) | 4.03× (3.94–4.13) | 3.83× (3.74–3.91) | 1.25× (1.22–1.28) | 1.52× (1.49–1.56) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.83× (1.75–1.92) | 2.59× (2.50–2.68) | 2.87× (2.77–2.98) | 3.07× (2.96–3.18) | 2.90× (2.81–2.99) | 2.52× (2.43–2.62) | 2.39× (2.30–2.49) | 0.78× (0.75–0.82) | 0.95× (0.91–0.99) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.29× (0.28–0.31) | 1.01× (1.01–1.01) | 0.81× (0.80–0.81) | 11.42× (11.39–11.45) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.35× (0.34–0.37) | 0.53× (0.47–0.61) | 0.73× (0.70–0.76) | 0.61× (0.59–0.63) | 5.80× (5.59–6.01) | 0.14× (0.14–0.15) | 0.15× (0.14–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 88 MB | 0.35× (0.33–0.37) | 0.67× (0.60–0.76) | 0.63× (0.60–0.66) | 0.55× (0.52–0.57) | 3.65× (3.48–3.83) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.84–4.85) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.22× (2.22–2.23) | 0.87× (0.87–0.87) | 10.50× (10.47–10.53) | 0.86× (0.86–0.87) | 0.90× (0.90–0.91) | 0.97× (0.96–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.73) | 0.74× (0.70–0.78) | 1.70× (1.67–1.74) | 0.86× (0.84–0.88) | 6.18× (6.05–6.30) | 0.50× (0.49–0.52) | 0.53× (0.52–0.54) | 0.57× (0.56–0.58) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.67× (0.65–0.70) | 0.80× (0.75–0.85) | 1.23× (1.18–1.28) | 0.75× (0.72–0.79) | 3.59× (3.44–3.75) | 0.28× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.31) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.13× (5.11–5.14) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.50× (0.49–0.51) | 0.40× (0.37–0.43) | 0.89× (0.87–0.92) | 0.71× (0.69–0.74) | 3.08× (3.00–3.16) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.66× (0.64–0.68) | 0.47× (0.46–0.48) | 0.89× (0.88–0.90) | 0.83× (0.81–0.85) | 2.60× (2.56–2.63) | 0.16× (0.16–0.16) | 0.17× (0.17–0.17) | 0.25× (0.25–0.26) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.16× (5.15–5.18) | 0.33× (0.33–0.33) | 0.34× (0.34–0.34) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.48× (0.47–0.49) | 0.38× (0.36–0.41) | 0.85× (0.83–0.88) | 0.69× (0.66–0.73) | 2.91× (2.83–2.99) | 0.18× (0.18–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 53 MB | 0.63× (0.61–0.64) | 0.48× (0.46–0.51) | 0.82× (0.80–0.84) | 0.83× (0.80–0.86) | 2.36× (2.31–2.42) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.12× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.27) | 1.28× (1.28–1.29) | 0.92× (0.92–0.92) | 6.40× (6.38–6.42) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.24× (0.23–0.25) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.14× (6.13–6.15) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.89) | 6.13× (6.12–6.15) | 0.41× (0.41–0.41) | 0.42× (0.41–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.73–0.73) | 7.03× (7.01–7.05) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.47–0.51) | 0.45× (0.41–0.48) | 1.11× (1.06–1.16) | 0.74× (0.70–0.78) | 3.65× (3.51–3.80) | 0.22× (0.22–0.23) | 0.24× (0.23–0.25) | 0.36× (0.34–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.50–0.51) | 0.48× (0.44–0.52) | 0.91× (0.89–0.93) | 0.76× (0.74–0.78) | 2.34× (2.31–2.38) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 447 | 2.25 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 766 | 2.49 | 1.10× (1.09–1.11) | 84% | 1.04× (1.03–1.04) | 1.05× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 945 | 3.99 | 1.77× (1.75–1.80) | 53% | 1.22× (1.21–1.23) | 1.65× (1.63–1.67) |

**Best:** mibz2 at 4 threads (945 MB/s); lbzip2 at 4 threads (192 MB/s); pbz2 at 4 threads (295 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.72, mibz2 4t 0.93, lbzip2 1t 0.09, lbzip2 2t 0.36, lbzip2 4t 0.56, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 11%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.67 | 0.02 | 0.09 | 0.222 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2930 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.64 | 8.6% |
| MTF + RLE2 | 1.36 | 18.3% |
| T-vector build | 1.39 | 18.5% |
| walk (the one each build uses) | 3.74 | 50.0% |
| of which: segment assembly | 0.13 | 1.8% |
| RLE1 | 0.11 | 1.5% |
| CRC | 0.23 | 3.1% |
| **total** | 7.48 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.484 | 1.304 | (in its total) | 2.69× (2.69–2.70) |  |
| walk | 1.195 | 2.619 | (in its total) | 2.19× (2.18–2.20) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.055 | (in its total) | 1.22× (1.20–1.24) |  |
| inverse BWT, total | 1.723 | 3.978 | 3.253 | 2.31× (2.30–2.32) | 1.89× (1.88–1.90) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h08m ± 8m24s |
| 4 threads | 32m19s ± 4m33s |
| 4 threads, the sample's overlap gap as a fixed cost | 24m18s ± 3m26s |
| the scanner alone (its serial part) | 8m35s ± 19.7s |
| the workers alone, over 4 | 24m18s ± 3m26s |

At 4 threads the workers bound it. Per byte: the scanner 5.0 ns a byte of bz2, the workers 3.19 ns a byte of output at 4 threads (CPU, summed over them), 1.96 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2930.2 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

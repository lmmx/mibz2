# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3801/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d04e28c`](<https://github.com/lmmx/mibz2/commit/d04e28c0f3070441367ea5233bad07f3a7aa1c6b>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50603719618>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.367 s | 572 | 5.7 | 4.19× (4.17–4.21) | 9.45× (9.40–9.49) | 9.73× (9.67–9.78) | 10.70× (10.63–10.76) | 9.53× (9.49–9.58) | 10.37× (10.33–10.40) | 9.68× (9.65–9.72) | 3.09× (3.07–3.11) | 3.54× (3.51–3.56) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.267 s | 787 | 7.9 | 3.27× (3.15–3.40) | 6.95× (6.73–7.18) | 7.99× (7.64–8.36) | 7.99× (7.72–8.27) | 7.09× (6.88–7.32) | 14.23× (13.81–14.66) | 13.29× (12.93–13.66) | 4.24× (4.12–4.37) | 4.86× (4.69–5.02) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.155 s | 1,352 | 8.2 | 4.70× (4.60–4.80) | 7.30× (7.06–7.55) | 8.84× (8.57–9.11) | 8.00× (7.84–8.16) | 8.16× (8.00–8.33) | 24.56× (24.13–25.01) | 22.94× (22.55–23.34) | 7.33× (7.20–7.46) | 8.38× (8.21–8.56) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,111 | 3.3 | 0.68× (0.67–0.69) | 4.24× (4.06–4.43) | 5.13× (4.99–5.27) | 4.05× (3.99–4.11) | 7.09× (6.96–7.23) | 3.38× (3.34–3.44) | 3.02× (2.98–3.07) | 1.18× (1.16–1.20) | 1.71× (1.69–1.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 917 | 4.0 | 0.54× (0.53–0.55) | 2.84× (2.79–2.89) | 5.78× (5.57–6.01) | 3.41× (3.36–3.46) | 5.80× (5.71–5.89) | 2.81× (2.76–2.86) | 2.51× (2.47–2.56) | 0.98× (0.96–0.99) | 1.42× (1.40–1.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 907 | 4.0 | 0.54× (0.53–0.55) | 2.80× (2.77–2.83) | 5.59× (5.49–5.70) | 3.33× (3.29–3.36) | 5.77× (5.69–5.84) | 2.76× (2.73–2.79) | 2.47× (2.44–2.49) | 0.96× (0.94–0.98) | 1.39× (1.38–1.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 652 | 5.3 | 3.03× (2.97–3.10) | 3.36× (3.31–3.42) | 4.31× (4.24–4.39) | 4.37× (4.29–4.44) | 4.63× (4.56–4.70) | 2.84× (2.80–2.88) | 2.34× (2.31–2.38) | 2.29× (2.26–2.32) | 3.35× (3.29–3.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 903 | 7.2 | 2.38× (2.32–2.44) | 2.94× (2.76–3.13) | 4.26× (4.14–4.39) | 3.65× (3.57–3.72) | 5.00× (4.90–5.10) | 3.97× (3.90–4.05) | 3.28× (3.21–3.35) | 3.20× (3.14–3.27) | 4.69× (4.59–4.78) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 812 | 14.3 | 1.97× (1.89–2.07) | 2.00× (1.86–2.16) | 3.33× (3.06–3.61) | 2.31× (2.12–2.52) | 4.12× (4.00–4.24) | 3.54× (3.46–3.61) | 2.92× (2.86–2.98) | 2.85× (2.80–2.91) | 4.17× (4.08–4.25) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.117 s | 68 | 48.6 | 1.52× (1.51–1.54) | 3.04× (3.02–3.07) | 2.72× (2.68–2.76) | 2.79× (2.77–2.80) | 3.24× (3.20–3.28) | 3.53× (3.52–3.54) | 3.57× (3.55–3.59) | 1.38× (1.37–1.39) | 1.57× (1.55–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.070 s | 114 | 53.8 | 1.49× (1.45–1.52) | 2.93× (2.89–2.98) | 2.77× (2.71–2.83) | 3.55× (3.49–3.62) | 3.39× (3.34–3.45) | 5.88× (5.76–5.99) | 5.94× (5.83–6.06) | 2.30× (2.26–2.34) | 2.61× (2.55–2.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.058 s | 137 | 73.6 | 1.53× (1.50–1.56) | 2.55× (2.46–2.65) | 2.44× (2.40–2.49) | 3.10× (3.00–3.20) | 3.36× (3.28–3.44) | 7.05× (6.92–7.18) | 7.13× (7.01–7.26) | 2.76× (2.71–2.81) | 3.13× (3.09–3.18) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.134 s | 72 | 46.2 | 1.59× (1.57–1.61) | 3.32× (3.25–3.40) | 2.78× (2.75–2.82) | 2.88× (2.85–2.92) | 3.37× (3.34–3.41) | 3.96× (3.92–4.00) | 4.34× (4.31–4.37) | 1.54× (1.52–1.56) | 1.86× (1.84–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 122 | 51.6 | 1.52× (1.46–1.58) | 3.12× (2.98–3.27) | 2.75× (2.69–2.82) | 3.86× (3.74–3.97) | 3.44× (3.35–3.53) | 6.65× (6.49–6.81) | 7.29× (7.14–7.43) | 2.59× (2.54–2.64) | 3.12× (3.07–3.17) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 72.7 | 1.65× (1.58–1.72) | 2.63× (2.58–2.67) | 2.56× (2.48–2.63) | 3.43× (3.35–3.52) | 3.25× (3.19–3.31) | 7.87× (7.77–7.98) | 8.63× (8.52–8.74) | 3.06× (3.00–3.12) | 3.69× (3.62–3.77) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 889 | 4.3 | 0.81× (0.79–0.83) | 3.63× (3.58–3.68) | 5.31× (5.25–5.38) | 3.75× (3.70–3.80) | 8.18× (8.06–8.30) | 3.04× (2.99–3.08) | 2.80× (2.76–2.85) | 1.18× (1.16–1.20) | 1.83× (1.81–1.85) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 676 | 5.8 | 0.55× (0.55–0.56) | 2.78× (2.75–2.81) | 4.77× (4.72–4.82) | 2.90× (2.87–2.94) | 6.29× (6.19–6.40) | 2.32× (2.30–2.35) | 2.14× (2.12–2.17) | 0.90× (0.89–0.91) | 1.40× (1.38–1.41) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 649 | 6.0 | 0.53× (0.52–0.54) | 2.67× (2.62–2.72) | 4.63× (4.46–4.80) | 2.76× (2.71–2.81) | 5.99× (5.89–6.09) | 2.22× (2.18–2.26) | 2.05× (2.01–2.08) | 0.86× (0.84–0.88) | 1.34× (1.31–1.36) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 268 | 12.7 | 2.57× (2.54–2.60) | 4.98× (4.92–5.04) | 5.48× (5.41–5.54) | 5.51× (5.43–5.60) | 5.67× (5.60–5.75) | 6.17× (6.10–6.25) | 5.81× (5.73–5.88) | 1.91× (1.87–1.94) | 2.39× (2.36–2.42) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 346 | 17.8 | 1.90× (1.84–1.95) | 3.56× (3.44–3.69) | 4.38× (4.25–4.52) | 4.53× (4.40–4.67) | 4.69× (4.57–4.82) | 8.01× (7.77–8.25) | 7.53× (7.32–7.75) | 2.47× (2.40–2.55) | 3.10× (3.01–3.20) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 387 | 28.7 | 1.80× (1.67–1.93) | 2.70× (2.47–2.95) | 3.50× (3.33–3.67) | 3.65× (3.49–3.83) | 3.98× (3.80–4.17) | 8.85× (8.49–9.24) | 8.33× (7.98–8.70) | 2.73× (2.62–2.85) | 3.43× (3.29–3.58) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.17× (4.15–4.20) | 9.38× (9.33–9.43) | 9.67× (9.62–9.72) | 10.65× (10.58–10.71) | 9.49× (9.44–9.53) | 10.31× (10.28–10.35) | 9.63× (9.60–9.67) | 3.08× (3.06–3.10) | 3.51× (3.49–3.54) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.14× (3.06–3.22) | 6.98× (6.84–7.12) | 7.34× (7.18–7.50) | 8.12× (7.95–8.28) | 6.97× (6.81–7.13) | 7.41× (7.27–7.55) | 6.92× (6.80–7.04) | 2.21× (2.17–2.26) | 2.52× (2.47–2.58) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.90× (4.82–4.98) | 8.26× (8.10–8.41) | 8.68× (8.54–8.82) | 9.14× (9.02–9.27) | 8.26× (8.14–8.38) | 7.23× (7.14–7.32) | 6.75× (6.67–6.84) | 2.16× (2.13–2.19) | 2.46× (2.42–2.50) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.67× (3.63–3.71) | 4.58× (4.53–4.63) | 3.74× (3.69–3.80) | 6.50× (6.35–6.65) | 3.14× (3.10–3.19) | 2.82× (2.78–2.87) | 1.16× (1.14–1.18) | 1.19× (1.15–1.25) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.56–0.59) | 2.88× (2.83–2.93) | 5.06× (4.97–5.15) | 3.11× (3.07–3.16) | 5.21× (5.14–5.28) | 2.56× (2.52–2.60) | 2.30× (2.26–2.33) | 0.94× (0.93–0.96) | 0.97× (0.94–1.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.56–0.57) | 3.14× (3.07–3.22) | 5.03× (4.97–5.08) | 3.08× (3.05–3.11) | 5.23× (5.15–5.30) | 2.55× (2.52–2.57) | 2.29× (2.26–2.31) | 0.94× (0.92–0.96) | 0.97× (0.94–1.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.91× (2.85–2.97) | 3.08× (3.04–3.13) | 3.88× (3.80–3.95) | 4.16× (4.09–4.23) | 4.41× (4.35–4.48) | 2.73× (2.69–2.77) | 2.26× (2.23–2.30) | 2.21× (2.18–2.24) | 2.97× (2.92–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.34× (2.29–2.40) | 2.57× (2.49–2.66) | 3.14× (3.06–3.22) | 3.28× (3.21–3.35) | 3.45× (3.37–3.52) | 2.03× (1.99–2.08) | 1.69× (1.64–1.73) | 1.65× (1.61–1.69) | 2.21× (2.16–2.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.04× (1.93–2.16) | 1.73× (1.65–1.83) | 2.20× (2.11–2.30) | 2.04× (1.90–2.20) | 2.15× (2.05–2.25) | 1.03× (0.98–1.08) | 0.85× (0.82–0.90) | 0.84× (0.80–0.88) | 1.12× (1.07–1.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.50–1.53) | 2.96× (2.94–2.97) | 2.66× (2.63–2.69) | 2.75× (2.74–2.77) | 3.20× (3.16–3.24) | 3.49× (3.47–3.50) | 3.53× (3.51–3.55) | 1.38× (1.36–1.39) | 1.54× (1.52–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.44–1.48) | 2.84× (2.80–2.88) | 2.49× (2.45–2.53) | 3.34× (3.30–3.37) | 2.93× (2.90–2.97) | 3.15× (3.10–3.19) | 3.18× (3.14–3.22) | 1.24× (1.23–1.25) | 1.39× (1.36–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.63–1.69) | 2.57× (2.48–2.65) | 2.13× (2.08–2.18) | 2.92× (2.84–2.99) | 2.78× (2.71–2.86) | 2.29× (2.25–2.33) | 2.32× (2.28–2.35) | 0.90× (0.89–0.92) | 1.01× (0.99–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.56–1.60) | 3.26× (3.19–3.34) | 2.72× (2.69–2.74) | 2.86× (2.82–2.89) | 3.34× (3.31–3.37) | 3.91× (3.87–3.95) | 4.29× (4.26–4.32) | 1.53× (1.51–1.55) | 1.81× (1.79–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.47–1.52) | 3.05× (3.01–3.08) | 2.54× (2.50–2.58) | 3.59× (3.49–3.68) | 3.05× (2.98–3.11) | 3.50× (3.44–3.57) | 3.84× (3.78–3.90) | 1.37× (1.34–1.40) | 1.62× (1.60–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.71–1.83) | 2.81× (2.74–2.89) | 2.16× (2.11–2.20) | 3.08× (3.01–3.15) | 2.84× (2.78–2.92) | 2.49× (2.45–2.54) | 2.73× (2.69–2.78) | 0.98× (0.95–1.00) | 1.15× (1.13–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.82–0.86) | 3.19× (3.15–3.23) | 4.22× (4.14–4.30) | 3.35× (3.31–3.40) | 7.14× (7.04–7.24) | 2.74× (2.70–2.78) | 2.55× (2.52–2.58) | 1.16× (1.14–1.18) | 1.15× (1.11–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.59–0.61) | 2.36× (2.35–2.38) | 4.05× (4.00–4.09) | 2.61× (2.59–2.64) | 5.42× (5.34–5.50) | 2.06× (2.04–2.07) | 1.91× (1.89–1.93) | 0.87× (0.86–0.88) | 0.87× (0.83–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.52× (2.47–2.56) | 3.92× (3.85–3.99) | 2.54× (2.50–2.58) | 5.24× (5.15–5.33) | 2.00× (1.96–2.03) | 1.86× (1.83–1.89) | 0.85× (0.83–0.86) | 0.84× (0.81–0.88) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.51× (2.48–2.54) | 4.76× (4.71–4.81) | 5.22× (5.17–5.28) | 5.35× (5.28–5.43) | 5.51× (5.44–5.58) | 5.99× (5.92–6.06) | 5.64× (5.57–5.70) | 1.87× (1.84–1.91) | 2.28× (2.25–2.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.93× (1.90–1.96) | 3.52× (3.46–3.58) | 3.91× (3.86–3.97) | 4.33× (4.25–4.41) | 4.04× (3.98–4.10) | 4.23× (4.16–4.29) | 3.98× (3.92–4.04) | 1.32× (1.29–1.35) | 1.61× (1.59–1.63) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.84× (1.75–1.93) | 2.80× (2.64–2.98) | 3.00× (2.92–3.08) | 3.19× (3.06–3.32) | 3.04× (2.94–3.14) | 2.61× (2.54–2.68) | 2.46× (2.39–2.53) | 0.82× (0.79–0.84) | 0.99× (0.97–1.02) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.55) | 0.52× (0.48–0.56) | 1.69× (1.68–1.70) | 1.36× (1.36–1.37) | 19.14× (19.04–19.24) | 0.48× (0.47–0.48) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.56× (0.48–0.65) | 0.74× (0.72–0.77) | 0.62× (0.60–0.64) | 5.86× (5.68–6.05) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.85× (0.84–0.85) | 1.49× (1.32–1.68) | 1.50× (1.48–1.52) | 1.30× (1.28–1.32) | 8.68× (8.60–8.77) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.92× (0.91–0.92) | 0.91× (0.91–0.92) | 4.82× (4.80–4.83) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.78–4.81) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.91–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.57) | 2.18× (2.17–2.19) | 0.86× (0.85–0.87) | 10.30× (10.25–10.35) | 0.86× (0.85–0.87) | 0.88× (0.88–0.89) | 0.96× (0.95–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.74× (0.69–0.80) | 1.67× (1.64–1.71) | 0.85× (0.83–0.87) | 6.08× (5.96–6.21) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.71) | 0.74× (0.68–0.81) | 1.23× (1.18–1.29) | 0.75× (0.72–0.78) | 3.59× (3.45–3.75) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.75× (0.75–0.76) | 5.28× (5.27–5.29) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.43× (0.39–0.47) | 1.01× (1.00–1.03) | 0.81× (0.80–0.82) | 3.48× (3.44–3.52) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.35–0.36) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.69–0.72) | 0.50× (0.49–0.52) | 0.97× (0.94–0.99) | 0.91× (0.88–0.95) | 2.81× (2.73–2.89) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.27–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.85× (0.85–0.86) | 5.33× (5.31–5.35) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.41× (0.39–0.43) | 0.92× (0.91–0.94) | 0.76× (0.74–0.79) | 3.17× (3.13–3.22) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.32× (0.32–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.68) | 0.51× (0.49–0.54) | 0.86× (0.85–0.88) | 0.87× (0.84–0.91) | 2.49× (2.45–2.53) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.27× (1.26–1.27) | 0.91× (0.91–0.92) | 6.32× (6.30–6.33) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.88–0.89) | 6.10× (6.07–6.13) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.88–0.89) | 6.08× (6.05–6.10) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.74× (0.73–0.74) | 7.04× (7.00–7.08) | 0.44× (0.43–0.44) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.51× (0.49–0.53) | 0.43× (0.39–0.48) | 1.14× (1.10–1.18) | 0.77× (0.75–0.80) | 3.79× (3.67–3.91) | 0.24× (0.23–0.24) | 0.25× (0.24–0.26) | 0.37× (0.36–0.38) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.49× (0.46–0.52) | 0.93× (0.90–0.95) | 0.76× (0.73–0.79) | 2.39× (2.34–2.45) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 572 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 787 | 2.42 | 1.39× (1.37–1.42) | 69% | 1.03× (1.02–1.05) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,352 | 2.52 | 1.43× (1.41–1.45) | 59% | 1.26× (1.23–1.28) | 1.68× (1.64–1.71) |

**Best:** mibz2 at 4 threads (1,352 MB/s); lbzip2 at 4 threads (189 MB/s); pbz2 at 4 threads (292 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 1.23, lbzip2 1t 0.09, lbzip2 2t 0.36, lbzip2 4t 0.55, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 14%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.37 | 0.03 | 0.08 | 0.155 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3264 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.4% |
| MTF + RLE2 | 1.52 | 18.0% |
| T-vector build | 1.55 | 18.4% |
| walk (the one each build uses) | 4.29 | 50.7% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.26 | 3.1% |
| **total** | 8.45 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.484 | 1.305 | (in its total) | 2.70× (2.68–2.71) |  |
| walk | 1.229 | 2.653 | (in its total) | 2.15× (2.14–2.17) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.057 | (in its total) | 1.25× (1.23–1.27) |  |
| inverse BWT, total | 1.759 | 4.016 | 3.335 | 2.28× (2.27–2.29) | 1.89× (1.88–1.91) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m18s ± 6m27s |
| 4 threads | 22m30s ± 3m11s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m34s ± 1m57s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 13m34s ± 1m57s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.78 ns a byte of output at 4 threads (CPU, summed over them), 1.51 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3264.1 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3923/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`2f6c01a`](<https://github.com/lmmx/mibz2/commit/2f6c01a64fa442e94b44cc42e5538728e59b8640>) (2026-12-25).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51828652072>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.299 s | 702 | 4.6 | 5.23× (5.21–5.25) | 11.64× (11.56–11.72) | 12.37× (12.31–12.43) | 13.82× (13.73–13.90) | 12.48× (12.40–12.56) | 13.29× (13.23–13.35) | 12.73× (12.65–12.81) | 4.08× (4.07–4.09) | 3.73× (3.72–3.74) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.158 s | 1,324 | 4.7 | 5.39× (4.90–5.94) | 11.14× (10.31–12.04) | 13.14× (12.24–14.11) | 13.47× (12.55–14.45) | 11.98× (11.18–12.83) | 24.24× (22.63–25.97) | 23.22× (21.64–24.91) | 7.44× (6.94–7.99) | 6.81× (6.35–7.30) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.126 s | 1,660 | 6.5 | 5.90× (5.78–6.01) | 10.29× (10.09–10.50) | 11.62× (11.38–11.86) | 11.72× (11.51–11.93) | 11.59× (11.36–11.83) | 31.61× (31.03–32.19) | 30.27× (29.65–30.91) | 9.71× (9.53–9.88) | 8.87× (8.70–9.05) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,111 | 3.1 | 0.64× (0.63–0.65) | 3.39× (3.37–3.42) | 5.05× (5.01–5.09) | 4.18× (4.14–4.22) | 6.99× (6.90–7.07) | 3.09× (3.06–3.11) | 3.07× (3.04–3.11) | 1.27× (1.26–1.29) | 1.14× (1.14–1.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.020 s | 988 | 3.6 | 0.53× (0.52–0.54) | 3.01× (2.97–3.06) | 5.79× (5.62–5.96) | 3.72× (3.66–3.77) | 6.11× (6.03–6.18) | 2.74× (2.70–2.77) | 2.72× (2.69–2.76) | 1.13× (1.11–1.15) | 1.01× (1.00–1.03) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 955 | 3.7 | 0.53× (0.52–0.53) | 2.94× (2.90–2.98) | 5.53× (5.35–5.72) | 3.60× (3.55–3.65) | 6.00× (5.91–6.09) | 2.66× (2.62–2.70) | 2.65× (2.60–2.69) | 1.09× (1.08–1.11) | 0.98× (0.97–1.00) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.033 s | 592 | 5.7 | 3.13× (3.09–3.17) | 3.66× (3.63–3.70) | 4.26× (4.22–4.30) | 4.80× (4.75–4.86) | 5.31× (5.24–5.38) | 3.97× (3.91–4.03) | 3.23× (3.20–3.26) | 2.34× (2.31–2.36) | 2.44× (2.42–2.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 914 | 7.0 | 2.54× (2.37–2.72) | 3.33× (3.05–3.63) | 4.39× (4.01–4.80) | 4.09× (3.86–4.34) | 5.63× (5.31–5.97) | 5.99× (5.67–6.33) | 4.87× (4.61–5.14) | 3.52× (3.33–3.73) | 3.69× (3.48–3.90) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 881 | 12.7 | 2.14× (2.05–2.23) | 2.08× (1.95–2.22) | 3.22× (3.09–3.34) | 2.59× (2.49–2.70) | 4.48× (4.34–4.64) | 5.81× (5.61–6.01) | 4.72× (4.57–4.89) | 3.42× (3.30–3.54) | 3.57× (3.45–3.71) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 67 | 48.1 | 1.58× (1.57–1.59) | 3.26× (3.23–3.29) | 2.90× (2.87–2.93) | 3.03× (3.01–3.05) | 3.37× (3.35–3.40) | 3.76× (3.73–3.78) | 3.83× (3.81–3.86) | 1.52× (1.51–1.54) | 1.53× (1.53–1.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.067 s | 119 | 51.4 | 1.55× (1.43–1.67) | 3.16× (2.92–3.41) | 3.01× (2.78–3.26) | 3.88× (3.64–4.15) | 3.50× (3.26–3.77) | 6.42× (5.99–6.89) | 6.55× (6.12–7.02) | 2.60× (2.43–2.79) | 2.62× (2.44–2.81) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.057 s | 141 | 70.0 | 1.70× (1.67–1.73) | 2.98× (2.89–3.08) | 2.90× (2.77–3.04) | 3.62× (3.54–3.70) | 3.56× (3.49–3.63) | 7.85× (7.70–8.00) | 8.01× (7.85–8.17) | 3.18× (3.12–3.25) | 3.20× (3.14–3.27) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.137 s | 70 | 46.1 | 1.59× (1.57–1.61) | 3.60× (3.55–3.65) | 3.05× (2.98–3.11) | 3.14× (3.11–3.17) | 3.52× (3.49–3.55) | 4.40× (4.37–4.43) | 4.60× (4.56–4.63) | 1.72× (1.71–1.74) | 1.77× (1.76–1.79) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.076 s | 126 | 48.6 | 1.63× (1.54–1.73) | 3.56× (3.32–3.81) | 3.09× (2.98–3.19) | 4.31× (4.21–4.42) | 3.66× (3.57–3.75) | 7.86× (7.69–8.02) | 8.21× (8.00–8.42) | 3.08× (3.00–3.16) | 3.16× (3.09–3.24) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.064 s | 150 | 69.8 | 1.71× (1.65–1.77) | 3.22× (3.10–3.35) | 2.90× (2.79–3.01) | 3.98× (3.85–4.13) | 3.57× (3.45–3.69) | 9.32× (9.01–9.63) | 9.74× (9.43–10.05) | 3.65× (3.53–3.77) | 3.75× (3.63–3.88) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 877 | 4.2 | 0.71× (0.64–0.78) | 3.46× (3.16–3.79) | 4.27× (3.90–4.68) | 3.62× (3.29–3.98) | 7.68× (7.05–8.38) | 2.68× (2.46–2.93) | 2.71× (2.47–2.96) | 1.21× (1.09–1.35) | 1.63× (1.38–1.93) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 722 | 5.2 | 0.52× (0.51–0.54) | 2.80× (2.56–3.05) | 5.12× (5.06–5.19) | 3.10× (3.05–3.15) | 6.47× (6.37–6.57) | 2.29× (2.25–2.32) | 2.30× (2.27–2.34) | 1.03× (0.98–1.09) | 1.39× (1.18–1.63) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.014 s | 714 | 5.1 | 0.53× (0.52–0.54) | 2.93× (2.89–2.97) | 5.07× (5.00–5.13) | 3.08× (3.04–3.13) | 6.57× (6.20–6.97) | 2.26× (2.22–2.29) | 2.28× (2.24–2.31) | 1.02× (0.98–1.06) | 1.37× (1.18–1.59) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.061 s | 260 | 12.6 | 2.33× (2.31–2.34) | 4.81× (4.75–4.86) | 5.32× (5.24–5.40) | 5.62× (5.52–5.72) | 5.68× (5.62–5.74) | 5.81× (5.73–5.89) | 5.68× (5.61–5.76) | 1.90× (1.88–1.93) | 1.82× (1.80–1.84) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.043 s | 368 | 16.3 | 1.74× (1.65–1.82) | 3.68× (3.51–3.87) | 4.59× (4.37–4.82) | 4.95× (4.60–5.32) | 4.77× (4.52–5.05) | 7.98× (7.56–8.43) | 7.80× (7.41–8.21) | 2.61× (2.47–2.77) | 2.50× (2.38–2.64) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.038 s | 414 | 24.8 | 1.83× (1.77–1.89) | 2.99× (2.89–3.10) | 3.93× (3.76–4.11) | 4.21× (4.08–4.35) | 4.44× (4.28–4.60) | 9.29× (8.97–9.62) | 9.08× (8.80–9.37) | 3.04× (2.96–3.13) | 2.91× (2.83–3.00) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.21× (5.19–5.23) | 11.56× (11.48–11.65) | 12.29× (12.23–12.35) | 13.75× (13.66–13.84) | 12.42× (12.34–12.50) | 13.22× (13.16–13.28) | 12.66× (12.58–12.74) | 4.06× (4.05–4.08) | 3.70× (3.68–3.71) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.20× (5.09–5.31) | 11.63× (11.51–11.75) | 12.64× (12.57–12.72) | 14.24× (14.07–14.42) | 12.14× (12.05–12.22) | 12.94× (12.87–13.01) | 12.39× (12.29–12.50) | 3.98× (3.94–4.01) | 3.62× (3.59–3.64) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.12× (6.04–6.21) | 11.83× (11.72–11.94) | 12.13× (11.99–12.27) | 13.48× (13.34–13.63) | 12.05× (11.89–12.21) | 9.27× (9.17–9.38) | 8.88× (8.76–9.00) | 2.85× (2.82–2.88) | 2.59× (2.56–2.62) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.12× (3.09–3.15) | 4.30× (4.26–4.33) | 3.91× (3.88–3.94) | 6.48× (6.41–6.55) | 2.91× (2.89–2.93) | 2.90× (2.87–2.92) | 1.25× (1.23–1.27) | 0.99× (0.98–1.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.75× (2.71–2.79) | 5.03× (4.96–5.11) | 3.43× (3.38–3.47) | 5.58× (5.51–5.64) | 2.53× (2.50–2.56) | 2.52× (2.49–2.55) | 1.09× (1.07–1.11) | 0.87× (0.85–0.88) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.56) | 3.09× (3.05–3.13) | 4.87× (4.80–4.95) | 3.37× (3.32–3.41) | 5.52× (5.43–5.60) | 2.48× (2.45–2.52) | 2.48× (2.44–2.51) | 1.07× (1.05–1.09) | 0.85× (0.84–0.86) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.04× (3.00–3.08) | 3.42× (3.37–3.46) | 3.98× (3.95–4.01) | 4.63× (4.57–4.69) | 5.11× (5.05–5.18) | 3.84× (3.78–3.89) | 3.13× (3.10–3.16) | 2.28× (2.26–2.29) | 2.15× (2.12–2.18) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.56× (2.50–2.61) | 2.93× (2.85–3.01) | 3.47× (3.38–3.56) | 3.84× (3.73–3.94) | 4.25× (4.15–4.35) | 3.10× (3.04–3.16) | 2.53× (2.47–2.58) | 1.84× (1.80–1.88) | 1.74× (1.71–1.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.27× (2.19–2.37) | 2.00× (1.93–2.06) | 2.44× (2.39–2.50) | 2.42× (2.35–2.49) | 2.53× (2.48–2.58) | 1.70× (1.65–1.75) | 1.39× (1.36–1.42) | 1.01× (0.99–1.03) | 0.95× (0.93–0.98) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.57× (1.56–1.58) | 3.18× (3.16–3.21) | 2.84× (2.80–2.87) | 3.00× (2.99–3.02) | 3.34× (3.31–3.36) | 3.72× (3.69–3.74) | 3.79× (3.77–3.82) | 1.51× (1.50–1.53) | 1.47× (1.46–1.48) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.53× (1.52–1.55) | 3.12× (3.08–3.15) | 2.77× (2.74–2.79) | 3.66× (3.62–3.69) | 3.14× (3.10–3.17) | 3.48× (3.45–3.51) | 3.55× (3.52–3.58) | 1.42× (1.40–1.43) | 1.37× (1.36–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.85× (1.80–1.89) | 3.18× (3.09–3.27) | 2.62× (2.55–2.69) | 3.52× (3.41–3.63) | 3.09× (3.02–3.17) | 2.54× (2.48–2.61) | 2.60× (2.53–2.66) | 1.04× (1.01–1.07) | 1.00× (0.98–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.56–1.60) | 3.53× (3.49–3.57) | 2.98× (2.91–3.05) | 3.11× (3.08–3.15) | 3.49× (3.46–3.52) | 4.36× (4.32–4.39) | 4.55× (4.52–4.59) | 1.71× (1.70–1.73) | 1.70× (1.69–1.72) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.61× (1.53–1.69) | 3.48× (3.44–3.53) | 2.88× (2.85–2.91) | 4.01× (3.97–4.05) | 3.33× (3.31–3.36) | 4.13× (4.09–4.17) | 4.31× (4.26–4.37) | 1.62× (1.61–1.64) | 1.61× (1.60–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.84× (1.81–1.87) | 3.46× (3.39–3.52) | 2.54× (2.50–2.59) | 3.61× (3.52–3.70) | 3.12× (3.07–3.17) | 2.86× (2.82–2.91) | 2.99× (2.94–3.05) | 1.13× (1.11–1.15) | 1.12× (1.10–1.14) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.74× (0.68–0.81) | 2.64× (2.42–2.88) | 3.78× (3.48–4.11) | 3.29× (3.01–3.59) | 6.85× (6.31–7.44) | 2.47× (2.27–2.69) | 2.49× (2.28–2.72) | 1.18× (1.07–1.31) | 0.91× (0.83–0.99) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.21× (2.18–2.24) | 4.05× (3.99–4.10) | 2.82× (2.78–2.86) | 5.68× (5.59–5.79) | 2.07× (2.04–2.09) | 2.09× (2.06–2.11) | 0.99× (0.94–1.04) | 0.76× (0.75–0.77) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.59× (2.54–2.63) | 4.06× (4.02–4.10) | 2.86× (2.83–2.89) | 5.87× (5.56–6.20) | 2.08× (2.05–2.10) | 2.10× (2.07–2.12) | 0.99× (0.96–1.03) | 0.76× (0.75–0.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.27–2.31) | 4.59× (4.53–4.64) | 5.15× (5.10–5.21) | 5.49× (5.40–5.59) | 5.56× (5.50–5.61) | 5.69× (5.61–5.76) | 5.56× (5.49–5.62) | 1.88× (1.86–1.91) | 1.76× (1.74–1.79) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.82× (1.73–1.91) | 3.61× (3.44–3.80) | 4.26× (4.05–4.47) | 4.76× (4.45–5.09) | 4.29× (4.09–4.49) | 4.32× (4.10–4.55) | 4.22× (4.03–4.42) | 1.43× (1.36–1.50) | 1.34× (1.28–1.40) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.05× (1.95–2.15) | 3.29× (3.20–3.38) | 3.67× (3.56–3.77) | 3.99× (3.86–4.12) | 3.72× (3.62–3.82) | 2.91× (2.83–2.99) | 2.84× (2.76–2.93) | 0.96× (0.94–0.99) | 0.90× (0.88–0.93) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.54) | 0.44× (0.44–0.45) | 1.68× (1.68–1.68) | 1.36× (1.36–1.37) | 18.98× (18.95–19.02) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 26 MB | 0.74× (0.73–0.75) | 0.97× (0.84–1.12) | 1.50× (1.48–1.52) | 1.28× (1.26–1.30) | 12.09× (11.99–12.19) | 0.30× (0.30–0.30) | 0.32× (0.31–0.32) | 0.47× (0.47–0.48) | 0.23× (0.23–0.24) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 34 MB | 0.91× (0.89–0.93) | 1.34× (1.18–1.53) | 1.60× (1.56–1.64) | 1.43× (1.38–1.49) | 9.46× (9.30–9.62) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.81× (4.80–4.82) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.93× (0.92–0.93) | 4.78× (4.77–4.79) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.76–4.80) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.51× (0.49–0.53) | 2.16× (2.15–2.17) | 0.86× (0.85–0.87) | 10.21× (10.17–10.26) | 0.85× (0.84–0.86) | 0.88× (0.88–0.89) | 0.96× (0.95–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.72–0.73) | 0.64× (0.59–0.71) | 1.70× (1.67–1.72) | 0.87× (0.86–0.89) | 6.21× (6.14–6.28) | 0.51× (0.51–0.52) | 0.53× (0.53–0.54) | 0.58× (0.57–0.59) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.65–0.70) | 0.74× (0.70–0.78) | 1.19× (1.15–1.23) | 0.74× (0.71–0.76) | 3.55× (3.43–3.67) | 0.28× (0.27–0.29) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.75–0.76) | 5.29× (5.27–5.30) | 0.35× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.59× (0.58–0.61) | 0.44× (0.40–0.48) | 1.06× (1.04–1.07) | 0.83× (0.80–0.86) | 3.66× (3.61–3.70) | 0.24× (0.23–0.24) | 0.25× (0.24–0.25) | 0.37× (0.36–0.37) | 0.19× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.67–0.70) | 0.49× (0.48–0.50) | 0.93× (0.92–0.94) | 0.87× (0.85–0.90) | 2.71× (2.67–2.76) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.85–0.86) | 5.34× (5.32–5.35) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.55× (0.54–0.57) | 0.41× (0.38–0.45) | 0.96× (0.94–0.99) | 0.82× (0.79–0.84) | 3.29× (3.23–3.35) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.32–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.62× (0.61–0.64) | 0.49× (0.46–0.52) | 0.84× (0.83–0.86) | 0.85× (0.82–0.88) | 2.44× (2.41–2.48) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.34× (6.32–6.36) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.90–0.91) | 6.09× (6.06–6.12) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.89× (0.89–0.90) | 6.06× (6.04–6.09) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.74× (0.73–0.74) | 7.02× (6.99–7.04) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.51–0.55) | 0.43× (0.39–0.48) | 1.18× (1.14–1.22) | 0.82× (0.78–0.85) | 3.94× (3.80–4.08) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.39× (0.37–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.53) | 0.47× (0.44–0.51) | 0.93× (0.91–0.94) | 0.77× (0.76–0.78) | 2.40× (2.36–2.45) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 702 | 1.43 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,324 | 1.46 | 1.02× (1.01–1.03) | 91% | 1.03× (1.02–1.04) | 1.02× (1.00–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,660 | 2.04 | 1.43× (1.41–1.44) | 59% | 1.46× (1.45–1.47) | 1.68× (1.65–1.70) |

**Best:** mibz2 at 4 threads (1,660 MB/s); lbzip2 at 4 threads (163 MB/s); pbz2 at 4 threads (284 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.01, mibz2 4t 1.23, lbzip2 1t 0.04, lbzip2 2t 0.23, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.39. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 16%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.29 | 0.02 | 0.07 | 0.126 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3201 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m02s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.74 | 7.6% |
| MTF + RLE2 | 1.62 | 16.8% |
| T-vector build | 1.58 | 16.3% |
| walk (the one each build uses) | 5.45 | 56.2% |
| of which: segment assembly | 0.28 | 2.9% |
| RLE1 | 0.18 | 1.9% |
| CRC | 0.13 | 1.4% |
| **total** | 9.70 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.483 | 1.253 | (in its total) | 2.59× (2.58–2.60) |  |
| walk | 1.602 | 3.177 | (in its total) | 1.99× (1.98–1.99) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.088 | 0.087 | (in its total) | 0.99× (0.98–0.99) |  |
| inverse BWT, total | 2.173 | 4.518 | 2.360 | 2.08× (2.07–2.09) | 1.09× (1.08–1.09) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 43m21s ± 5m05s |
| 4 threads | 18m14s ± 2m35s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m35s ± 1m31s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 10m35s ± 1m31s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 1.39 ns a byte of output at 4 threads (CPU, summed over them), 1.19 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3200.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

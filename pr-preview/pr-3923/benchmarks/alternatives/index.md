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

The latest record: [`24c75b1`](<https://github.com/lmmx/mibz2/commit/24c75b11588908ac39a310ca4069f28cc2302273>) (2026-12-25).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51720750480>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.209 s | 1,004 | 4.3 | 4.28× (4.21–4.35) | 10.82× (10.46–11.20) | 11.45× (11.15–11.76) | 13.15× (12.74–13.57) | 11.66× (11.14–12.20) | 11.92× (11.60–12.26) | 11.27× (10.98–11.58) | 3.35× (3.27–3.43) | 3.82× (3.74–3.91) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.118 s | 1,770 | 4.5 | 4.62× (4.31–4.96) | 10.39× (9.90–10.90) | 12.52× (11.56–13.56) | 12.33× (11.87–12.80) | 11.04× (10.53–11.57) | 21.01× (20.14–21.92) | 19.87× (18.95–20.83) | 5.90× (5.77–6.03) | 6.73× (6.47–7.00) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.089 s | 2,358 | 6.0 | 5.04× (4.64–5.48) | 8.43× (7.42–9.59) | 11.19× (9.74–12.85) | 9.83× (8.90–10.87) | 10.38× (8.97–12.01) | 26.87× (25.68–28.11) | 25.40× (24.29–26.57) | 7.55× (7.13–7.99) | 8.61× (8.13–9.12) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,509 | 3.2 | 0.63× (0.62–0.64) | 3.79× (3.70–3.89) | 5.08× (4.87–5.30) | 4.13× (4.03–4.22) | 7.31× (7.12–7.49) | 3.12× (2.97–3.27) | 3.07× (3.00–3.14) | 1.13× (1.11–1.15) | 2.28× (2.23–2.34) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,286 | 3.8 | 0.50× (0.49–0.51) | 3.08× (2.70–3.51) | 5.79× (5.47–6.13) | 3.52× (3.41–3.63) | 6.19× (5.96–6.44) | 2.67× (2.56–2.78) | 2.63× (2.55–2.70) | 0.97× (0.93–1.00) | 1.95× (1.90–2.01) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,220 | 3.9 | 0.48× (0.47–0.49) | 2.87× (2.65–3.12) | 5.52× (5.33–5.72) | 3.37× (3.29–3.45) | 6.07× (5.75–6.41) | 2.56× (2.46–2.68) | 2.52× (2.46–2.59) | 0.93× (0.90–0.96) | 1.88× (1.83–1.92) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,160 | 4.0 | 3.19× (3.11–3.27) | 4.14× (3.99–4.31) | 4.86× (4.71–5.02) | 5.19× (5.06–5.32) | 6.08× (5.89–6.28) | 3.47× (3.32–3.63) | 2.90× (2.82–2.98) | 2.49× (2.31–2.69) | 3.60× (3.38–3.83) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.014 s | 1,426 | 5.6 | 2.13× (1.91–2.38) | 2.95× (2.54–3.42) | 4.06× (3.69–4.46) | 3.75× (3.33–4.22) | 5.73× (5.09–6.45) | 4.11× (3.65–4.61) | 3.42× (3.06–3.83) | 2.94× (2.53–3.43) | 4.25× (3.70–4.89) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.017 s | 1,170 | 11.7 | 1.82× (1.68–1.98) | 1.91× (1.81–2.02) | 2.91× (2.72–3.12) | 2.17× (2.04–2.30) | 4.42× (4.16–4.71) | 3.61× (3.39–3.84) | 3.01× (2.84–3.20) | 2.59× (2.42–2.77) | 3.74× (3.49–4.01) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.076 s | 106 | 41.0 | 1.50× (1.48–1.51) | 3.35× (3.30–3.39) | 3.06× (2.99–3.13) | 3.01× (2.93–3.08) | 3.37× (3.31–3.43) | 3.84× (3.78–3.90) | 3.85× (3.80–3.91) | 1.46× (1.44–1.49) | 1.70× (1.65–1.74) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.047 s | 169 | 46.0 | 1.40× (1.36–1.45) | 3.29× (3.15–3.43) | 3.00× (2.89–3.12) | 3.85× (3.61–4.10) | 3.56× (3.40–3.73) | 6.19× (5.94–6.46) | 6.21× (5.97–6.46) | 2.36× (2.27–2.44) | 2.74× (2.62–2.86) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.037 s | 214 | 61.6 | 1.49× (1.43–1.56) | 2.93× (2.71–3.17) | 2.94× (2.69–3.23) | 3.41× (3.18–3.65) | 3.85× (3.48–4.25) | 7.75× (7.50–8.02) | 7.78× (7.53–8.03) | 2.95× (2.88–3.02) | 3.43× (3.27–3.59) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.081 s | 119 | 36.6 | 1.61× (1.57–1.65) | 4.02× (3.90–4.15) | 3.29× (3.23–3.36) | 3.34× (3.29–3.38) | 3.80× (3.68–3.91) | 4.79× (4.69–4.89) | 5.15× (5.07–5.23) | 1.71× (1.70–1.73) | 2.03× (1.94–2.11) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.050 s | 192 | 41.4 | 1.48× (1.42–1.54) | 3.62× (3.46–3.78) | 3.16× (3.06–3.27) | 4.20× (4.09–4.31) | 3.76× (3.70–3.82) | 7.81× (7.59–8.04) | 8.40× (8.09–8.71) | 2.79× (2.70–2.89) | 3.30× (3.13–3.48) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.044 s | 220 | 56.6 | 1.54× (1.52–1.57) | 3.15× (2.75–3.62) | 3.04× (2.63–3.52) | 3.79× (3.62–3.96) | 3.73× (3.47–4.01) | 9.18× (8.96–9.40) | 9.87× (9.60–10.15) | 3.28× (3.21–3.35) | 3.88× (3.73–4.05) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,198 | 4.3 | 0.75× (0.73–0.76) | 3.72× (3.62–3.81) | 5.11× (4.96–5.26) | 3.80× (3.74–3.86) | 8.91× (8.70–9.12) | 2.81× (2.76–2.87) | 2.83× (2.77–2.90) | 1.20× (1.19–1.21) | 2.49× (2.42–2.55) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 939 | 5.6 | 0.49× (0.47–0.50) | 2.86× (2.75–2.97) | 5.11× (4.76–5.50) | 2.93× (2.83–3.02) | 6.67× (6.48–6.86) | 2.16× (2.10–2.22) | 2.17× (2.11–2.24) | 0.92× (0.89–0.94) | 1.91× (1.83–1.98) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 877 | 5.8 | 0.47× (0.46–0.49) | 2.69× (2.62–2.76) | 4.67× (4.52–4.83) | 2.79× (2.68–2.92) | 6.31× (6.12–6.51) | 2.03× (1.97–2.08) | 2.04× (1.99–2.09) | 0.86× (0.85–0.88) | 1.79× (1.74–1.84) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.037 s | 424 | 10.4 | 2.29× (2.25–2.34) | 5.25× (5.04–5.47) | 5.87× (5.58–6.16) | 6.08× (5.86–6.31) | 6.24× (6.09–6.40) | 6.12× (5.87–6.37) | 5.84× (5.62–6.07) | 1.99× (1.93–2.04) | 2.37× (2.28–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.030 s | 533 | 15.4 | 1.51× (1.36–1.68) | 3.60× (3.12–4.15) | 4.14× (3.63–4.72) | 4.52× (3.90–5.24) | 4.73× (4.05–5.52) | 7.05× (6.17–8.06) | 6.73× (5.79–7.82) | 2.29× (1.98–2.65) | 2.73× (2.35–3.17) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.028 s | 562 | 23.9 | 1.58× (1.46–1.71) | 3.00× (2.61–3.44) | 4.01× (3.51–4.58) | 4.17× (3.77–4.60) | 4.53× (4.20–4.88) | 8.38× (7.87–8.93) | 8.00× (7.47–8.56) | 2.72× (2.56–2.89) | 3.25× (3.02–3.49) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.25× (4.19–4.32) | 10.72× (10.37–11.09) | 11.35× (11.05–11.66) | 13.05× (12.65–13.47) | 11.57× (11.05–12.10) | 11.84× (11.52–12.17) | 11.19× (10.90–11.49) | 3.33× (3.26–3.41) | 3.77× (3.69–3.85) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.31× (4.08–4.54) | 10.59× (10.09–11.12) | 11.57× (10.70–12.50) | 12.87× (12.41–13.34) | 11.01× (10.58–11.45) | 11.18× (10.79–11.58) | 10.57× (10.16–10.99) | 3.14× (3.09–3.20) | 3.56× (3.44–3.68) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.26× (4.85–5.69) | 10.15× (8.81–11.70) | 11.44× (9.83–13.30) | 11.86× (10.69–13.16) | 11.02× (9.22–13.17) | 8.32× (7.99–8.66) | 7.86× (7.56–8.18) | 2.34× (2.24–2.44) | 2.65× (2.55–2.76) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.34× (3.24–3.44) | 4.27× (4.17–4.37) | 3.80× (3.69–3.91) | 6.64× (6.44–6.85) | 2.91× (2.76–3.06) | 2.85× (2.78–2.93) | 1.12× (1.09–1.14) | 2.01× (1.96–2.06) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.56) | 2.76× (2.44–3.13) | 4.79× (4.63–4.95) | 3.16× (3.07–3.24) | 5.45× (5.25–5.65) | 2.40× (2.29–2.51) | 2.35× (2.30–2.41) | 0.92× (0.89–0.95) | 1.66× (1.62–1.70) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.52) | 2.76× (2.71–2.81) | 4.62× (4.53–4.71) | 3.09× (3.03–3.16) | 5.46× (5.18–5.75) | 2.37× (2.26–2.48) | 2.32× (2.27–2.37) | 0.91× (0.88–0.93) | 1.63× (1.60–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.01× (2.93–3.09) | 3.53× (3.44–3.61) | 4.23× (4.12–4.35) | 4.84× (4.71–4.98) | 5.66× (5.48–5.85) | 3.27× (3.13–3.42) | 2.74× (2.66–2.82) | 2.38× (2.19–2.59) | 3.11× (2.95–3.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.28× (2.20–2.37) | 2.68× (2.55–2.82) | 3.20× (3.06–3.33) | 3.56× (3.38–3.75) | 4.16× (3.94–4.40) | 2.26× (2.13–2.39) | 1.89× (1.79–2.00) | 1.65× (1.49–1.82) | 2.15× (2.00–2.30) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.92× (1.78–2.08) | 1.70× (1.61–1.78) | 2.09× (2.00–2.18) | 2.05× (1.96–2.14) | 2.27× (2.15–2.41) | 1.12× (1.05–1.19) | 0.94× (0.89–0.99) | 0.82× (0.74–0.90) | 1.06× (0.99–1.14) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.47–1.50) | 3.26× (3.21–3.30) | 2.98× (2.92–3.05) | 2.96× (2.89–3.04) | 3.32× (3.26–3.38) | 3.78× (3.73–3.84) | 3.79× (3.74–3.85) | 1.45× (1.42–1.49) | 1.61× (1.57–1.66) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.43) | 3.11× (3.06–3.17) | 2.70× (2.66–2.73) | 3.56× (3.48–3.63) | 3.07× (3.04–3.10) | 3.37× (3.33–3.41) | 3.38× (3.33–3.43) | 1.30× (1.28–1.32) | 1.44× (1.40–1.47) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.55× (1.46–1.64) | 2.96× (2.70–3.25) | 2.48× (2.28–2.70) | 3.22× (3.01–3.45) | 3.15× (2.74–3.63) | 2.49× (2.39–2.59) | 2.49× (2.40–2.60) | 0.96× (0.93–0.99) | 1.06× (1.01–1.11) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.56–1.63) | 3.93× (3.81–4.05) | 3.19× (3.12–3.25) | 3.29× (3.25–3.34) | 3.74× (3.63–3.86) | 4.72× (4.62–4.82) | 5.07× (4.99–5.15) | 1.70× (1.68–1.71) | 1.94× (1.87–2.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.46–1.51) | 3.64× (3.56–3.73) | 2.90× (2.86–2.95) | 3.98× (3.86–4.10) | 3.37× (3.32–3.41) | 4.19× (4.09–4.29) | 4.50× (4.38–4.62) | 1.51× (1.48–1.54) | 1.72× (1.67–1.78) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.76× (1.70–1.81) | 3.54× (3.07–4.09) | 2.77× (2.33–3.29) | 3.61× (3.42–3.82) | 3.39× (3.09–3.71) | 3.05× (2.95–3.16) | 3.28× (3.20–3.36) | 1.10× (1.08–1.12) | 1.26× (1.21–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.78–0.81) | 3.01× (2.92–3.11) | 4.04× (3.84–4.24) | 3.36× (3.27–3.45) | 7.65× (7.44–7.87) | 2.54× (2.46–2.62) | 2.55× (2.47–2.62) | 1.17× (1.16–1.18) | 1.74× (1.67–1.81) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.56) | 2.17× (2.12–2.22) | 3.92× (3.61–4.24) | 2.56× (2.48–2.64) | 5.52× (5.39–5.66) | 1.88× (1.82–1.93) | 1.88× (1.83–1.94) | 0.86× (0.84–0.89) | 1.29× (1.23–1.34) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.51× (0.50–0.53) | 2.26× (2.21–2.31) | 3.69× (3.58–3.81) | 2.55× (2.44–2.67) | 5.48× (5.32–5.65) | 1.84× (1.79–1.89) | 1.85× (1.81–1.89) | 0.84× (0.83–0.86) | 1.26× (1.22–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.25× (2.21–2.28) | 4.99× (4.81–5.17) | 5.55× (5.30–5.81) | 5.89× (5.70–6.10) | 6.05× (5.91–6.19) | 5.93× (5.72–6.16) | 5.66× (5.45–5.87) | 1.95× (1.91–1.99) | 2.16× (2.12–2.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.62× (1.56–1.68) | 3.59× (3.44–3.75) | 3.94× (3.79–4.11) | 4.56× (4.43–4.69) | 4.27× (4.06–4.50) | 3.98× (3.81–4.16) | 3.80× (3.60–4.01) | 1.31× (1.26–1.37) | 1.45× (1.39–1.51) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.62× (1.52–1.72) | 3.03× (2.64–3.48) | 3.50× (3.08–3.98) | 3.78× (3.44–4.15) | 3.46× (3.17–3.78) | 2.55× (2.42–2.69) | 2.43× (2.28–2.60) | 0.84× (0.80–0.88) | 0.93× (0.88–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.57× (0.55–0.59) | 1.68× (1.68–1.68) | 1.37× (1.35–1.39) | 18.99× (18.95–19.03) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 30 MB | 0.65× (0.64–0.66) | 0.83× (0.77–0.90) | 1.33× (1.30–1.35) | 1.11× (1.10–1.13) | 10.51× (10.38–10.63) | 0.26× (0.26–0.26) | 0.27× (0.27–0.28) | 0.41× (0.41–0.42) | 0.20× (0.20–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.83× (0.82–0.84) | 1.40× (1.17–1.68) | 1.50× (1.47–1.52) | 1.32× (1.30–1.34) | 8.65× (8.53–8.76) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.79) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.56–0.57) | 2.16× (2.15–2.18) | 0.85× (0.84–0.86) | 10.24× (10.17–10.30) | 0.86× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.95–0.96) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.67× (0.65–0.70) | 0.63× (0.57–0.70) | 1.54× (1.48–1.60) | 0.79× (0.76–0.82) | 5.60× (5.38–5.82) | 0.47× (0.45–0.48) | 0.48× (0.46–0.50) | 0.52× (0.50–0.54) | 0.26× (0.25–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.66× (0.63–0.69) | 0.71× (0.66–0.75) | 1.18× (1.12–1.24) | 0.74× (0.70–0.78) | 3.42× (3.27–3.59) | 0.27× (0.26–0.29) | 0.28× (0.27–0.30) | 0.31× (0.29–0.32) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.76–0.76) | 5.31× (5.29–5.32) | 0.34× (0.34–0.35) | 0.37× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.43× (0.40–0.47) | 0.99× (0.98–1.00) | 0.80× (0.77–0.82) | 3.44× (3.39–3.48) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.67–0.73) | 0.50× (0.49–0.51) | 0.95× (0.91–0.98) | 0.90× (0.88–0.93) | 2.78× (2.72–2.85) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.27–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.34× (5.32–5.36) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.54) | 0.41× (0.40–0.43) | 0.92× (0.90–0.93) | 0.78× (0.76–0.81) | 3.16× (3.10–3.22) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.63–0.66) | 0.50× (0.46–0.53) | 0.86× (0.85–0.86) | 0.85× (0.83–0.87) | 2.48× (2.45–2.50) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.28) | 1.27× (1.26–1.27) | 0.91× (0.91–0.92) | 6.35× (6.33–6.36) | 0.42× (0.42–0.43) | 0.45× (0.44–0.46) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.88–0.89) | 6.08× (6.05–6.12) | 0.40× (0.40–0.41) | 0.43× (0.42–0.44) | 1.04× (1.03–1.05) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.88× (0.88–0.89) | 6.06× (6.02–6.09) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.51× (1.50–1.52) | 0.74× (0.73–0.74) | 7.02× (6.98–7.05) | 0.44× (0.43–0.45) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.51–0.54) | 0.48× (0.43–0.53) | 1.18× (1.14–1.22) | 0.80× (0.77–0.84) | 3.90× (3.78–4.02) | 0.24× (0.24–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.54) | 0.43× (0.40–0.46) | 0.94× (0.91–0.97) | 0.76× (0.74–0.79) | 2.38× (2.32–2.44) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 1,004 | 1.00 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,770 | 1.05 | 1.06× (1.02–1.10) | 88% | 1.05× (1.01–1.08) | 1.07× (1.02–1.12) |
| 4: all 4 CPUs, sharing SMT siblings | 2,358 | 1.42 | 1.42× (1.38–1.47) | 56% | 1.35× (1.19–1.52) | 1.76× (1.65–1.88) |

**Best:** mibz2 at 4 threads (2,358 MB/s); lbzip2 at 4 threads (304 MB/s); pbz2 at 4 threads (478 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.96, mibz2 4t 1.20, lbzip2 1t 0.07, lbzip2 2t 0.28, lbzip2 4t 0.39, pbz2 1t 0.00, pbz2 2t 0.44, pbz2 4t 0.52. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 16%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.19 | 0.01 | 0.06 | 0.089 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4251 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 43.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.68 | 9.5% |
| MTF + RLE2 | 1.49 | 20.8% |
| T-vector build | 1.35 | 18.9% |
| walk (the one each build uses) | 3.30 | 46.2% |
| of which: segment assembly | 0.17 | 2.4% |
| RLE1 | 0.09 | 1.3% |
| CRC | 0.26 | 3.6% |
| **total** | 7.14 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.306 | 0.733 | (in its total) | 2.34× (2.27–2.42) |  |
| walk | 0.697 | 1.634 | (in its total) | 2.29× (2.19–2.39) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.034 | 0.041 | (in its total) | 1.16× (1.08–1.25) |  |
| inverse BWT, total | 1.037 | 2.409 | 1.366 | 2.27× (2.18–2.36) | 1.29× (1.23–1.35) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 30m22s ± 3m37s |
| 4 threads | 13m30s ± 2m00s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m10s ± 1m05s |
| the scanner alone (its serial part) | 4m57s ± 32.2s |
| the workers alone, over 4 | 7m10s ± 1m05s |

At 4 threads the workers bound it. Per byte: the scanner 2.9 ns a byte of bz2, the workers 0.94 ns a byte of output at 4 threads (CPU, summed over them), 0.83 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4251.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

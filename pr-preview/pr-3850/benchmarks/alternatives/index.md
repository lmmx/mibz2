# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3850/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`555be6a`](<https://github.com/lmmx/mibz2/commit/555be6ab7ce1f1199573c66101035953e94edb42>) (2026-12-21).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50726100125>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.296 s | 708 | 5.1 | 4.87× (4.83–4.92) | 10.87× (10.76–10.97) | 11.45× (11.35–11.56) | 12.86× (12.79–12.93) | 11.71× (11.63–11.80) | 12.35× (12.27–12.43) | 11.99× (11.87–12.10) | 3.81× (3.79–3.83) | 3.46× (3.43–3.49) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.220 s | 955 | 7.4 | 3.67× (3.49–3.86) | 7.69× (7.41–7.99) | 9.09× (8.72–9.48) | 9.24× (8.92–9.56) | 8.26× (7.95–8.58) | 16.50× (15.96–17.06) | 16.02× (15.44–16.62) | 5.09× (4.91–5.28) | 4.62× (4.46–4.79) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.125 s | 1,672 | 7.4 | 5.55× (5.49–5.62) | 9.68× (9.55–9.81) | 10.88× (10.70–11.05) | 10.96× (10.82–11.11) | 10.97× (10.71–11.23) | 29.30× (28.79–29.81) | 28.43× (28.04–28.83) | 9.04× (8.93–9.16) | 8.20× (8.07–8.34) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,190 | 3.3 | 0.63× (0.62–0.65) | 3.70× (3.59–3.82) | 4.97× (4.81–5.13) | 4.11× (3.96–4.26) | 6.95× (6.71–7.19) | 3.04× (2.94–3.14) | 3.03× (2.94–3.12) | 1.26× (1.21–1.30) | 1.25× (1.21–1.29) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,023 | 3.9 | 0.51× (0.49–0.53) | 2.67× (2.54–2.81) | 5.36× (5.18–5.55) | 3.49× (3.37–3.60) | 5.80× (5.60–6.01) | 2.57× (2.50–2.65) | 2.56× (2.49–2.64) | 1.06× (1.04–1.09) | 1.06× (1.03–1.09) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.020 s | 1,000 | 3.9 | 0.51× (0.49–0.52) | 2.71× (2.53–2.90) | 5.31× (5.03–5.60) | 3.43× (3.31–3.55) | 5.72× (5.55–5.90) | 2.51× (2.43–2.59) | 2.50× (2.42–2.58) | 1.04× (1.01–1.07) | 1.03× (1.00–1.06) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 660 | 5.7 | 3.21× (3.14–3.27) | 3.74× (3.65–3.83) | 4.37× (4.24–4.50) | 4.83× (4.71–4.94) | 5.43× (5.28–5.59) | 4.06× (3.90–4.23) | 3.23× (3.16–3.31) | 2.32× (2.26–2.38) | 2.38× (2.32–2.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 958 | 7.2 | 2.44× (2.30–2.59) | 3.07× (2.62–3.60) | 3.98× (3.71–4.27) | 3.96× (3.69–4.24) | 5.29× (4.94–5.67) | 5.72× (5.38–6.07) | 4.55× (4.27–4.83) | 3.26× (3.06–3.48) | 3.35× (3.15–3.56) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 995 | 12.9 | 2.23× (2.12–2.35) | 2.15× (2.03–2.28) | 3.27× (3.06–3.49) | 2.70× (2.45–2.98) | 4.67× (4.40–4.96) | 6.06× (5.76–6.37) | 4.82× (4.58–5.06) | 3.46× (3.28–3.64) | 3.55× (3.37–3.74) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.108 s | 74 | 49.1 | 1.58× (1.57–1.59) | 3.33× (3.28–3.37) | 3.00× (2.97–3.02) | 3.14× (3.09–3.20) | 3.47× (3.45–3.50) | 3.81× (3.78–3.84) | 3.95× (3.93–3.98) | 1.52× (1.51–1.53) | 1.51× (1.49–1.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.064 s | 125 | 52.7 | 1.53× (1.42–1.66) | 3.14× (2.97–3.33) | 3.02× (2.87–3.19) | 4.08× (3.60–4.63) | 3.54× (3.35–3.73) | 6.34× (6.03–6.66) | 6.58× (6.25–6.93) | 2.53× (2.40–2.67) | 2.51× (2.37–2.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.051 s | 156 | 72.3 | 1.72× (1.65–1.80) | 3.03× (2.97–3.10) | 2.95× (2.85–3.05) | 3.70× (3.60–3.79) | 3.66× (3.58–3.74) | 7.93× (7.80–8.06) | 8.23× (8.08–8.39) | 3.17× (3.11–3.23) | 3.14× (3.07–3.22) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.123 s | 78 | 46.9 | 1.60× (1.59–1.61) | 3.72× (3.68–3.75) | 3.10× (3.08–3.13) | 3.26× (3.24–3.27) | 3.67× (3.64–3.70) | 4.56× (4.49–4.63) | 4.81× (4.79–4.83) | 1.74× (1.73–1.75) | 1.74× (1.71–1.77) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.069 s | 138 | 50.3 | 1.56× (1.52–1.61) | 3.64× (3.33–3.98) | 3.19× (3.12–3.27) | 4.42× (4.34–4.50) | 3.81× (3.73–3.89) | 8.01× (7.79–8.25) | 8.46× (8.28–8.65) | 3.06× (3.00–3.12) | 3.06× (2.98–3.15) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.058 s | 166 | 70.3 | 1.77× (1.73–1.80) | 3.40× (3.22–3.59) | 3.10× (3.02–3.19) | 4.07× (3.98–4.16) | 3.78× (3.73–3.82) | 9.79× (9.67–9.90) | 10.33× (10.16–10.51) | 3.74× (3.67–3.81) | 3.74× (3.65–3.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 962 | 4.2 | 0.72× (0.70–0.74) | 3.98× (3.85–4.10) | 5.09× (4.85–5.34) | 3.72× (3.60–3.85) | 8.05× (7.76–8.35) | 2.76× (2.69–2.84) | 2.80× (2.71–2.89) | 1.23× (1.19–1.27) | 1.03× (0.99–1.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 760 | 5.5 | 0.50× (0.48–0.53) | 2.35× (2.24–2.47) | 4.72× (4.49–4.96) | 2.97× (2.81–3.13) | 6.30× (5.97–6.66) | 2.16× (2.06–2.28) | 2.19× (2.09–2.30) | 0.97× (0.92–1.01) | 0.80× (0.77–0.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.014 s | 727 | 5.6 | 0.49× (0.48–0.50) | 2.54× (2.30–2.80) | 4.53× (4.46–4.60) | 2.86× (2.80–2.91) | 6.01× (5.93–6.09) | 2.07× (2.03–2.11) | 2.10× (2.06–2.14) | 0.92× (0.90–0.94) | 0.77× (0.76–0.78) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.056 s | 285 | 12.9 | 2.34× (2.30–2.39) | 4.79× (4.70–4.87) | 5.44× (5.40–5.49) | 5.66× (5.55–5.77) | 5.72× (5.66–5.78) | 5.82× (5.75–5.89) | 5.79× (5.74–5.85) | 1.93× (1.90–1.96) | 1.81× (1.80–1.83) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.040 s | 401 | 17.0 | 1.87× (1.68–2.08) | 4.00× (3.41–4.70) | 4.95× (4.43–5.52) | 5.23× (4.82–5.67) | 5.05× (4.90–5.20) | 8.25× (8.03–8.48) | 8.21× (7.99–8.44) | 2.73× (2.66–2.81) | 2.57× (2.50–2.65) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 466 | 26.4 | 1.86× (1.79–1.94) | 3.18× (2.96–3.41) | 3.98× (3.80–4.17) | 4.46× (4.28–4.65) | 4.57× (4.42–4.73) | 9.41× (9.12–9.71) | 9.37× (9.08–9.67) | 3.12× (2.99–3.25) | 2.93× (2.83–3.04) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.85× (4.81–4.90) | 10.80× (10.70–10.90) | 11.39× (11.28–11.50) | 12.80× (12.73–12.87) | 11.66× (11.58–11.74) | 12.29× (12.21–12.37) | 11.93× (11.82–12.04) | 3.80× (3.78–3.82) | 3.43× (3.40–3.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.44× (3.37–3.52) | 7.75× (7.62–7.87) | 8.39× (8.31–8.48) | 9.35× (9.27–9.44) | 8.08× (8.00–8.16) | 8.51× (8.45–8.58) | 8.26× (8.17–8.35) | 2.63× (2.60–2.66) | 2.37× (2.35–2.40) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.75× (5.65–5.85) | 11.08× (10.86–11.30) | 11.32× (11.14–11.51) | 12.56× (12.38–12.75) | 11.34× (11.16–11.53) | 8.55× (8.42–8.69) | 8.30× (8.14–8.46) | 2.64× (2.60–2.69) | 2.38× (2.35–2.42) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.66× (0.65–0.67) | 3.09× (3.01–3.18) | 4.23× (4.10–4.36) | 3.86× (3.73–4.00) | 6.48× (6.27–6.69) | 2.88× (2.79–2.97) | 2.87× (2.79–2.95) | 1.24× (1.20–1.28) | 0.98× (0.96–1.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.52–0.56) | 2.62× (2.54–2.70) | 4.74× (4.61–4.88) | 3.24× (3.14–3.34) | 5.33× (5.15–5.51) | 2.40× (2.33–2.47) | 2.39× (2.32–2.46) | 1.03× (1.01–1.06) | 0.82× (0.80–0.83) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.53× (0.52–0.55) | 3.01× (2.92–3.10) | 4.75× (4.56–4.94) | 3.24× (3.14–3.34) | 5.32× (5.17–5.47) | 2.37× (2.31–2.44) | 2.36× (2.30–2.43) | 1.02× (0.99–1.05) | 0.81× (0.78–0.83) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.11× (3.04–3.18) | 3.44× (3.36–3.52) | 4.01× (3.90–4.12) | 4.67× (4.55–4.78) | 5.24× (5.09–5.40) | 3.94× (3.78–4.10) | 3.14× (3.06–3.21) | 2.26× (2.21–2.33) | 2.18× (2.13–2.22) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.63× (2.52–2.74) | 2.90× (2.79–3.01) | 3.46× (3.35–3.56) | 3.83× (3.71–3.96) | 4.23× (4.10–4.36) | 3.13× (3.02–3.26) | 2.50× (2.42–2.57) | 1.80× (1.75–1.86) | 1.73× (1.69–1.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.38× (2.29–2.47) | 1.97× (1.88–2.07) | 2.45× (2.31–2.59) | 2.40× (2.29–2.51) | 2.61× (2.48–2.74) | 1.76× (1.70–1.83) | 1.40× (1.34–1.47) | 1.01× (0.97–1.06) | 0.97× (0.94–1.01) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.57× (1.57–1.58) | 3.25× (3.22–3.27) | 2.91× (2.88–2.93) | 3.12× (3.06–3.17) | 3.44× (3.41–3.46) | 3.77× (3.74–3.80) | 3.91× (3.89–3.94) | 1.51× (1.50–1.52) | 1.47× (1.46–1.48) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.53× (1.48–1.58) | 3.15× (3.07–3.22) | 2.81× (2.74–2.89) | 3.77× (3.65–3.90) | 3.22× (3.15–3.28) | 3.48× (3.41–3.55) | 3.61× (3.53–3.69) | 1.40× (1.36–1.43) | 1.36× (1.33–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.86× (1.78–1.94) | 3.18× (3.06–3.31) | 2.69× (2.64–2.75) | 3.58× (3.51–3.66) | 3.16× (3.11–3.21) | 2.56× (2.53–2.60) | 2.66× (2.61–2.70) | 1.03× (1.01–1.05) | 1.00× (0.98–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.59–1.61) | 3.64× (3.61–3.67) | 3.04× (3.02–3.07) | 3.23× (3.21–3.25) | 3.64× (3.61–3.67) | 4.51× (4.44–4.58) | 4.76× (4.74–4.79) | 1.73× (1.72–1.74) | 1.70× (1.70–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.54–1.57) | 3.55× (3.49–3.60) | 2.94× (2.92–2.97) | 4.10× (4.07–4.13) | 3.46× (3.43–3.50) | 4.21× (4.12–4.30) | 4.44× (4.40–4.49) | 1.62× (1.60–1.63) | 1.59× (1.58–1.60) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.93× (1.87–1.98) | 3.57× (3.45–3.70) | 2.72× (2.64–2.80) | 3.76× (3.64–3.87) | 3.38× (3.28–3.49) | 3.05× (2.94–3.16) | 3.22× (3.13–3.31) | 1.17× (1.14–1.20) | 1.15× (1.12–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.75× (0.73–0.78) | 2.83× (2.71–2.95) | 4.05× (3.80–4.31) | 3.40× (3.27–3.53) | 7.21× (6.93–7.51) | 2.56× (2.48–2.63) | 2.59× (2.50–2.69) | 1.21× (1.17–1.25) | 0.96× (0.92–1.00) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.52–0.57) | 2.13× (2.03–2.24) | 3.95× (3.77–4.13) | 2.73× (2.60–2.87) | 5.59× (5.31–5.88) | 1.98× (1.88–2.07) | 2.00× (1.92–2.09) | 0.93× (0.89–0.97) | 0.74× (0.71–0.77) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.52–0.53) | 2.46× (2.41–2.51) | 3.81× (3.75–3.86) | 2.68× (2.63–2.74) | 5.42× (5.35–5.50) | 1.93× (1.89–1.97) | 1.95× (1.92–1.99) | 0.91× (0.89–0.93) | 0.72× (0.71–0.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.31× (2.27–2.36) | 4.64× (4.58–4.70) | 5.22× (5.16–5.28) | 5.55× (5.44–5.66) | 5.61× (5.55–5.67) | 5.71× (5.64–5.77) | 5.68× (5.62–5.74) | 1.91× (1.88–1.93) | 1.78× (1.76–1.79) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.83× (1.79–1.87) | 3.67× (3.57–3.77) | 4.42× (4.13–4.72) | 4.76× (4.65–4.87) | 4.39× (4.31–4.48) | 4.34× (4.28–4.41) | 4.32× (4.25–4.39) | 1.45× (1.42–1.48) | 1.35× (1.33–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.98× (1.93–2.04) | 3.14× (3.07–3.21) | 3.57× (3.51–3.62) | 3.90× (3.82–3.98) | 3.64× (3.59–3.69) | 2.80× (2.74–2.85) | 2.78× (2.73–2.84) | 0.94× (0.92–0.95) | 0.87× (0.86–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.45× (0.44–0.46) | 1.69× (1.68–1.70) | 1.37× (1.36–1.37) | 19.08× (19.00–19.16) | 0.47× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.37× (0.36–0.38) | 0.50× (0.42–0.61) | 0.75× (0.72–0.78) | 0.64× (0.61–0.66) | 6.00× (5.80–6.22) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.86) | 1.08× (0.98–1.19) | 1.48× (1.45–1.51) | 1.34× (1.32–1.36) | 8.80× (8.68–8.92) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.19–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.82) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.93× (0.92–0.93) | 4.79× (4.78–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.93× (0.92–0.93) | 4.79× (4.78–4.79) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.56× (0.54–0.57) | 2.18× (2.16–2.20) | 0.87× (0.86–0.88) | 10.29× (10.21–10.37) | 0.86× (0.85–0.86) | 0.88× (0.88–0.89) | 0.95× (0.94–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.73) | 0.63× (0.55–0.72) | 1.64× (1.58–1.70) | 0.84× (0.82–0.88) | 6.00× (5.79–6.21) | 0.50× (0.48–0.52) | 0.51× (0.49–0.53) | 0.55× (0.53–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.68× (0.65–0.71) | 0.68× (0.60–0.77) | 1.21× (1.16–1.27) | 0.76× (0.73–0.80) | 3.60× (3.44–3.77) | 0.29× (0.28–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.75–0.76) | 5.28× (5.26–5.29) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.44× (0.41–0.48) | 0.99× (0.97–1.01) | 0.78× (0.75–0.82) | 3.44× (3.38–3.50) | 0.22× (0.22–0.23) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.69× (0.67–0.71) | 0.49× (0.48–0.51) | 0.94× (0.91–0.96) | 0.89× (0.86–0.92) | 2.73× (2.65–2.82) | 0.17× (0.16–0.18) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.86× (0.85–0.86) | 5.31× (5.29–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.51–0.54) | 0.41× (0.39–0.44) | 0.92× (0.90–0.93) | 0.76× (0.74–0.78) | 3.15× (3.09–3.21) | 0.20× (0.20–0.21) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.64–0.66) | 0.49× (0.46–0.52) | 0.86× (0.84–0.87) | 0.86× (0.84–0.88) | 2.48× (2.44–2.52) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.26× (0.24–0.27) | 1.26× (1.26–1.27) | 0.92× (0.91–0.92) | 6.34× (6.30–6.37) | 0.43× (0.43–0.43) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.90× (0.90–0.90) | 6.09× (6.07–6.11) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.90× (0.89–0.90) | 6.09× (6.08–6.10) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.74× (0.73–0.74) | 7.02× (6.99–7.05) | 0.44× (0.44–0.45) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.51–0.53) | 0.41× (0.38–0.44) | 1.16× (1.13–1.20) | 0.79× (0.77–0.82) | 3.84× (3.76–3.91) | 0.24× (0.24–0.25) | 0.25× (0.25–0.26) | 0.37× (0.37–0.38) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.47× (0.43–0.50) | 0.93× (0.91–0.96) | 0.78× (0.76–0.80) | 2.40× (2.35–2.46) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 708 | 1.42 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 955 | 2.05 | 1.44× (1.43–1.46) | 67% | 1.04× (1.02–1.05) | 1.02× (1.00–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,672 | 2.06 | 1.44× (1.41–1.46) | 59% | 1.47× (1.46–1.48) | 1.70× (1.68–1.73) |

**Best:** mibz2 at 4 threads (1,672 MB/s); lbzip2 at 4 threads (174 MB/s); pbz2 at 4 threads (302 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.18, lbzip2 1t 0.04, lbzip2 2t 0.24, lbzip2 4t 0.26, pbz2 1t 0.00, pbz2 2t 0.34, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.29 | 0.02 | 0.08 | 0.125 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3598 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 57.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.74 | 7.4% |
| MTF + RLE2 | 1.62 | 16.2% |
| T-vector build | 1.62 | 16.1% |
| walk (the one each build uses) | 5.73 | 57.1% |
| of which: segment assembly | 0.29 | 2.9% |
| RLE1 | 0.19 | 1.9% |
| CRC | 0.14 | 1.4% |
| **total** | 10.04 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.438 | 1.149 | (in its total) | 2.63× (2.61–2.65) |  |
| walk | 1.499 | 3.002 | (in its total) | 2.01× (2.00–2.02) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.081 | 0.076 | (in its total) | 0.94× (0.94–0.95) |  |
| inverse BWT, total | 2.017 | 4.228 | 2.173 | 2.10× (2.09–2.11) | 1.08× (1.07–1.08) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 43m12s ± 5m07s |
| 4 threads | 18m13s ± 2m34s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m44s ± 1m32s |
| the scanner alone (its serial part) | 6m42s ± 32.2s |
| the workers alone, over 4 | 10m44s ± 1m32s |

At 4 threads the workers bound it. Per byte: the scanner 3.9 ns a byte of bz2, the workers 1.41 ns a byte of output at 4 threads (CPU, summed over them), 1.20 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3597.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

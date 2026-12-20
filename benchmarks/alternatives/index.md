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

The latest record: [`a65ee40`](<https://github.com/lmmx/mibz2/commit/a65ee40f25db23453a7c90813093d726789ff6ba>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50610132620>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.340 s | 617 | 1.3 | 4.68× (4.67–4.70) | 10.41× (10.36–10.46) | 11.05× (10.98–11.13) | 12.49× (12.44–12.54) | 11.20× (11.12–11.29) | 12.02× (11.93–12.11) | 11.55× (11.48–11.61) | 3.63× (3.62–3.65) | 3.36× (3.35–3.37) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.253 s | 830 | 1.9 | 3.45× (3.30–3.60) | 7.19× (7.01–7.38) | 8.71× (8.35–9.08) | 8.78× (8.42–9.15) | 7.90× (7.54–8.28) | 15.78× (15.16–16.43) | 15.16× (14.60–15.74) | 4.77× (4.58–4.97) | 4.41× (4.24–4.59) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.143 s | 1,463 | 1.9 | 5.37× (5.29–5.45) | 9.18× (9.06–9.30) | 10.46× (10.30–10.62) | 10.54× (10.38–10.70) | 10.34× (10.20–10.48) | 28.36× (27.88–28.84) | 27.23× (26.80–27.68) | 8.57× (8.45–8.69) | 7.93× (7.81–8.05) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,078 | 0.8 | 0.66× (0.65–0.67) | 3.86× (3.81–3.90) | 4.90× (4.84–4.96) | 4.25× (4.19–4.31) | 7.15× (7.09–7.22) | 3.19× (3.15–3.23) | 3.16× (3.11–3.21) | 1.28× (1.27–1.30) | 1.12× (1.10–1.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 926 | 1.0 | 0.51× (0.47–0.55) | 2.75× (2.57–2.93) | 5.43× (5.09–5.79) | 3.56× (3.32–3.82) | 5.78× (5.41–6.17) | 2.64× (2.46–2.83) | 2.62× (2.44–2.80) | 1.06× (0.99–1.13) | 0.92× (0.87–0.99) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 899 | 1.0 | 0.52× (0.51–0.53) | 2.77× (2.71–2.82) | 5.46× (5.35–5.57) | 3.59× (3.50–3.68) | 5.88× (5.74–6.03) | 2.65× (2.59–2.71) | 2.63× (2.58–2.69) | 1.07× (1.04–1.09) | 0.93× (0.91–0.95) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.035 s | 569 | 1.5 | 3.12× (3.09–3.16) | 3.83× (3.80–3.86) | 4.39× (4.35–4.42) | 4.89× (4.84–4.93) | 5.37× (5.33–5.42) | 4.01× (3.96–4.06) | 3.28× (3.25–3.30) | 2.31× (2.29–2.33) | 2.36× (2.34–2.37) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.023 s | 860 | 1.9 | 2.51× (2.40–2.61) | 3.11× (2.94–3.30) | 4.31× (4.13–4.49) | 4.32× (3.75–4.97) | 5.56× (5.36–5.77) | 5.93× (5.72–6.15) | 4.84× (4.66–5.03) | 3.41× (3.29–3.53) | 3.48× (3.35–3.62) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 871 | 3.2 | 2.22× (2.13–2.31) | 2.22× (2.07–2.39) | 3.38× (3.19–3.58) | 2.78× (2.59–2.98) | 4.64× (4.44–4.85) | 6.05× (5.83–6.27) | 4.94× (4.75–5.14) | 3.48× (3.35–3.61) | 3.55× (3.41–3.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.124 s | 64 | 12.6 | 1.57× (1.56–1.58) | 3.17× (3.13–3.21) | 2.77× (2.74–2.79) | 2.86× (2.84–2.88) | 3.25× (3.22–3.28) | 3.67× (3.63–3.70) | 3.83× (3.80–3.87) | 1.48× (1.47–1.50) | 1.52× (1.50–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 110 | 13.5 | 1.57× (1.53–1.62) | 3.34× (2.99–3.72) | 2.92× (2.87–2.98) | 3.85× (3.76–3.94) | 3.51× (3.46–3.56) | 6.39× (6.29–6.49) | 6.68× (6.57–6.80) | 2.58× (2.54–2.63) | 2.65× (2.60–2.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.058 s | 138 | 18.1 | 1.72× (1.69–1.75) | 3.00× (2.95–3.06) | 2.87× (2.78–2.96) | 3.56× (3.48–3.65) | 3.58× (3.51–3.66) | 7.85× (7.69–8.01) | 8.21× (8.07–8.36) | 3.17× (3.12–3.23) | 3.26× (3.17–3.35) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.143 s | 67 | 12.1 | 1.53× (1.45–1.61) | 3.40× (3.20–3.61) | 2.79× (2.64–2.95) | 2.95× (2.77–3.13) | 3.33× (3.14–3.53) | 4.18× (3.94–4.44) | 4.50× (4.23–4.77) | 1.64× (1.55–1.75) | 1.71× (1.62–1.81) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.081 s | 119 | 13.0 | 1.49× (1.43–1.55) | 3.31× (3.17–3.45) | 2.93× (2.80–3.05) | 4.10× (3.94–4.27) | 3.52× (3.37–3.68) | 7.43× (7.14–7.74) | 7.98× (7.65–8.33) | 2.92× (2.81–3.04) | 3.04× (2.91–3.17) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 145 | 18.2 | 1.74× (1.71–1.78) | 3.34× (3.26–3.41) | 2.97× (2.88–3.06) | 3.97× (3.89–4.04) | 3.59× (3.51–3.68) | 9.33× (9.11–9.55) | 10.02× (9.78–10.26) | 3.66× (3.57–3.76) | 3.81× (3.74–3.89) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 862 | 1.1 | 0.75× (0.74–0.76) | 3.51× (3.46–3.56) | 4.99× (4.71–5.28) | 3.83× (3.78–3.88) | 8.08× (7.96–8.20) | 2.84× (2.80–2.89) | 2.87× (2.83–2.92) | 1.24× (1.21–1.27) | 1.77× (1.75–1.80) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 685 | 1.4 | 0.52× (0.51–0.53) | 2.81× (2.76–2.87) | 4.84× (4.76–4.93) | 3.10× (3.04–3.16) | 6.46× (6.31–6.61) | 2.27× (2.22–2.32) | 2.29× (2.25–2.33) | 0.99× (0.96–1.02) | 1.41× (1.39–1.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 667 | 1.4 | 0.51× (0.51–0.52) | 2.75× (2.72–2.77) | 4.80× (4.62–5.00) | 3.02× (2.99–3.05) | 6.25× (6.17–6.32) | 2.21× (2.19–2.23) | 2.24× (2.21–2.26) | 0.96× (0.95–0.98) | 1.38× (1.37–1.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.062 s | 254 | 3.2 | 2.35× (2.32–2.38) | 4.77× (4.72–4.83) | 5.44× (5.37–5.51) | 5.65× (5.61–5.70) | 5.70× (5.66–5.74) | 5.89× (5.85–5.92) | 5.89× (5.84–5.93) | 1.92× (1.92–1.93) | 1.95× (1.94–1.96) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.044 s | 361 | 4.2 | 1.84× (1.78–1.90) | 3.83× (3.69–3.97) | 4.85× (4.64–5.06) | 5.15× (5.00–5.31) | 5.03× (4.93–5.12) | 8.33× (8.18–8.49) | 8.34× (8.17–8.50) | 2.72× (2.67–2.78) | 2.76× (2.71–2.81) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.039 s | 411 | 6.8 | 1.88× (1.83–1.93) | 3.08× (2.98–3.18) | 3.97× (3.88–4.06) | 4.33× (4.25–4.41) | 4.58× (4.50–4.66) | 9.52× (9.32–9.72) | 9.52× (9.33–9.71) | 3.11× (3.05–3.17) | 3.15× (3.09–3.21) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.67× (4.65–4.68) | 10.35× (10.30–10.40) | 10.99× (10.91–11.07) | 12.44× (12.39–12.48) | 11.15× (11.07–11.24) | 11.96× (11.88–12.05) | 11.49× (11.43–11.56) | 3.62× (3.61–3.63) | 3.33× (3.32–3.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.27× (3.21–3.33) | 7.35× (7.22–7.47) | 8.09× (7.92–8.26) | 9.07× (8.91–9.24) | 7.81× (7.61–8.02) | 8.22× (8.08–8.35) | 7.89× (7.78–8.01) | 2.49× (2.44–2.53) | 2.29× (2.25–2.33) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.52× (5.42–5.62) | 10.55× (10.38–10.73) | 10.88× (10.74–11.03) | 12.09× (11.92–12.25) | 10.73× (10.58–10.87) | 8.30× (8.22–8.39) | 7.97× (7.87–8.08) | 2.51× (2.48–2.55) | 2.31× (2.28–2.34) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.68–0.69) | 3.19× (3.15–3.23) | 4.35× (4.30–4.40) | 3.97× (3.91–4.02) | 6.62× (6.56–6.69) | 3.00× (2.95–3.04) | 2.97× (2.93–3.02) | 1.25× (1.24–1.27) | 1.02× (1.00–1.04) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.51–0.58) | 2.63× (2.46–2.82) | 4.78× (4.48–5.10) | 3.30× (3.08–3.54) | 5.29× (4.96–5.65) | 2.45× (2.28–2.63) | 2.43× (2.27–2.60) | 1.03× (0.96–1.10) | 0.83× (0.78–0.89) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.56) | 3.07× (3.00–3.13) | 4.89× (4.79–4.99) | 3.37× (3.30–3.44) | 5.44× (5.31–5.56) | 2.49× (2.44–2.54) | 2.47× (2.43–2.52) | 1.04× (1.03–1.06) | 0.85× (0.83–0.87) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.03× (3.00–3.05) | 3.46× (3.43–3.49) | 4.04× (4.00–4.08) | 4.71× (4.67–4.74) | 5.17× (5.13–5.21) | 3.88× (3.83–3.92) | 3.17× (3.15–3.20) | 2.25× (2.23–2.27) | 2.15× (2.14–2.17) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.52× (2.49–2.56) | 2.93× (2.87–2.99) | 3.46× (3.41–3.52) | 3.82× (3.76–3.87) | 4.19× (4.13–4.25) | 3.06× (3.01–3.12) | 2.51× (2.47–2.54) | 1.78× (1.75–1.80) | 1.70× (1.68–1.72) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.39× (2.33–2.45) | 2.03× (1.97–2.10) | 2.51× (2.45–2.58) | 2.47× (2.40–2.54) | 2.61× (2.56–2.67) | 1.77× (1.72–1.81) | 1.45× (1.41–1.48) | 1.02× (1.00–1.05) | 0.98× (0.96–1.00) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.56× (1.55–1.57) | 3.11× (3.06–3.15) | 2.70× (2.67–2.73) | 2.84× (2.82–2.86) | 3.22× (3.19–3.25) | 3.63× (3.60–3.67) | 3.80× (3.77–3.83) | 1.48× (1.46–1.49) | 1.46× (1.45–1.48) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.53× (1.51–1.54) | 3.06× (3.02–3.10) | 2.63× (2.60–2.66) | 3.57× (3.54–3.59) | 3.06× (3.03–3.09) | 3.40× (3.36–3.43) | 3.55× (3.52–3.58) | 1.38× (1.37–1.39) | 1.37× (1.35–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.87× (1.81–1.92) | 3.17× (3.09–3.25) | 2.55× (2.45–2.65) | 3.48× (3.42–3.55) | 3.08× (3.00–3.16) | 2.54× (2.47–2.60) | 2.65× (2.59–2.72) | 1.03× (1.01–1.06) | 1.02× (1.00–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.52× (1.44–1.61) | 3.34× (3.15–3.54) | 2.73× (2.58–2.90) | 2.93× (2.76–3.11) | 3.30× (3.12–3.50) | 4.15× (3.91–4.40) | 4.45× (4.20–4.73) | 1.64× (1.54–1.74) | 1.65× (1.56–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.45–1.55) | 3.30× (3.21–3.40) | 2.70× (2.62–2.79) | 3.84× (3.71–3.96) | 3.18× (3.07–3.29) | 3.90× (3.79–4.02) | 4.19× (4.06–4.33) | 1.54× (1.49–1.59) | 1.55× (1.50–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.86× (1.83–1.89) | 3.45× (3.39–3.52) | 2.52× (2.46–2.57) | 3.60× (3.52–3.69) | 3.10× (3.05–3.15) | 2.83× (2.79–2.88) | 3.04× (3.00–3.09) | 1.12× (1.10–1.14) | 1.13× (1.11–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.76–0.80) | 2.79× (2.75–2.84) | 3.96× (3.90–4.02) | 3.47× (3.42–3.51) | 7.19× (7.08–7.30) | 2.62× (2.58–2.65) | 2.64× (2.62–2.67) | 1.21× (1.19–1.24) | 0.96× (0.95–0.98) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.57) | 2.19× (2.16–2.22) | 4.01× (3.95–4.07) | 2.83× (2.78–2.87) | 5.66× (5.54–5.79) | 2.05× (2.01–2.09) | 2.07× (2.04–2.10) | 0.95× (0.92–0.98) | 0.75× (0.74–0.77) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.48× (2.44–2.52) | 4.06× (3.88–4.25) | 2.81× (2.79–2.84) | 5.62× (5.57–5.67) | 2.05× (2.03–2.07) | 2.07× (2.05–2.09) | 0.95× (0.94–0.96) | 0.75× (0.75–0.76) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.31× (2.28–2.34) | 4.60× (4.58–4.62) | 5.24× (5.20–5.28) | 5.53× (5.49–5.57) | 5.58× (5.54–5.62) | 5.76× (5.72–5.79) | 5.76× (5.72–5.80) | 1.90× (1.89–1.91) | 1.78× (1.77–1.79) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.85× (1.82–1.88) | 3.70× (3.63–3.76) | 4.34× (4.28–4.40) | 4.82× (4.75–4.89) | 4.36× (4.29–4.42) | 4.40× (4.33–4.47) | 4.40× (4.33–4.48) | 1.45× (1.43–1.47) | 1.36× (1.34–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.00× (1.95–2.05) | 3.13× (3.06–3.20) | 3.50× (3.42–3.58) | 3.81× (3.73–3.89) | 3.56× (3.49–3.64) | 2.77× (2.73–2.82) | 2.78× (2.73–2.82) | 0.92× (0.90–0.93) | 0.86× (0.84–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.55) | 0.45× (0.45–0.45) | 1.69× (1.69–1.70) | 1.37× (1.36–1.37) | 19.17× (19.09–19.24) | 0.48× (0.47–0.48) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.38) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.37) | 0.45× (0.39–0.53) | 0.74× (0.70–0.77) | 0.62× (0.60–0.64) | 5.86× (5.64–6.09) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.87) | 1.15× (0.97–1.36) | 1.47× (1.44–1.50) | 1.33× (1.31–1.34) | 8.80× (8.67–8.93) | 0.22× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.18× (0.17–0.19) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.83) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.91–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.54× (0.51–0.56) | 2.18× (2.17–2.19) | 0.86× (0.86–0.87) | 10.32× (10.27–10.36) | 0.86× (0.85–0.86) | 0.89× (0.89–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.71) | 0.66× (0.63–0.69) | 1.64× (1.59–1.69) | 0.83× (0.81–0.85) | 5.97× (5.82–6.12) | 0.49× (0.48–0.51) | 0.51× (0.50–0.53) | 0.55× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.66–0.71) | 0.71× (0.65–0.78) | 1.21× (1.17–1.26) | 0.75× (0.73–0.78) | 3.63× (3.51–3.75) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.19) | 0.75× (0.74–0.75) | 5.28× (5.26–5.29) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.45× (0.42–0.48) | 1.00× (0.99–1.01) | 0.77× (0.74–0.79) | 3.47× (3.42–3.51) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.68–0.73) | 0.50× (0.49–0.52) | 0.96× (0.93–0.99) | 0.91× (0.88–0.93) | 2.79× (2.71–2.87) | 0.17× (0.17–0.18) | 0.18× (0.17–0.19) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.85) | 5.32× (5.31–5.33) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.38× (0.36–0.41) | 0.91× (0.89–0.93) | 0.76× (0.73–0.79) | 3.13× (3.07–3.18) | 0.20× (0.20–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.63–0.66) | 0.52× (0.49–0.55) | 0.86× (0.84–0.87) | 0.88× (0.85–0.90) | 2.48× (2.44–2.51) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.23–0.24) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.33× (6.30–6.36) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.89–0.90) | 6.10× (6.08–6.13) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.89–0.90) | 6.09× (6.07–6.12) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.74× (0.74–0.74) | 7.03× (7.02–7.04) | 0.44× (0.43–0.44) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.52–0.54) | 0.47× (0.43–0.51) | 1.19× (1.16–1.22) | 0.82× (0.80–0.84) | 3.94× (3.86–4.01) | 0.25× (0.24–0.25) | 0.26× (0.25–0.26) | 0.39× (0.38–0.39) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.54) | 0.48× (0.43–0.53) | 0.94× (0.92–0.96) | 0.77× (0.74–0.80) | 2.43× (2.39–2.48) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 617 | 1.63 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 830 | 2.35 | 1.46× (1.43–1.48) | 66% | 1.03× (1.02–1.04) | 1.02× (1.02–1.02) |
| 4: all 4 CPUs, sharing SMT siblings | 1,463 | 2.35 | 1.44× (1.42–1.46) | 59% | 1.47× (1.46–1.48) | 1.71× (1.67–1.74) |

**Best:** mibz2 at 4 threads (1,463 MB/s); lbzip2 at 4 threads (158 MB/s); pbz2 at 4 threads (271 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.20, lbzip2 1t 0.04, lbzip2 2t 0.19, lbzip2 4t 0.27, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.45. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 14%, lbzip2 2t 2%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.35 | 0.02 | 0.07 | 0.143 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (800 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m04s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.19 | 7.7% |
| MTF + RLE2 | 0.42 | 16.8% |
| T-vector build | 0.41 | 16.5% |
| walk (the one each build uses) | 1.39 | 55.6% |
| of which: segment assembly | 0.07 | 2.9% |
| RLE1 | 0.05 | 1.9% |
| CRC | 0.04 | 1.4% |
| **total** | 2.49 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.503 | 1.316 | (in its total) | 2.61× (2.60–2.62) |  |
| walk | 1.639 | 3.170 | (in its total) | 1.94× (1.93–1.94) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.090 | 0.079 | (in its total) | 0.88× (0.88–0.89) |  |
| inverse BWT, total | 2.234 | 4.565 | 2.371 | 2.05× (2.04–2.05) | 1.06× (1.06–1.07) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 49m30s ± 5m50s |
| 4 threads | 20m59s ± 2m57s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m44s ± 1m49s |
| the scanner alone (its serial part) | 7m51s ± 32.2s |
| the workers alone, over 4 | 12m44s ± 1m49s |

At 4 threads the workers bound it. Per byte: the scanner 4.6 ns a byte of bz2, the workers 1.67 ns a byte of output at 4 threads (CPU, summed over them), 1.36 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 800.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

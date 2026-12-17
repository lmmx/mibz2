# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3616/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`18b265d`](<https://github.com/lmmx/mibz2/commit/18b265d167b3834ef9564ab4b0349bf72f58d6a2>) (2026-12-17).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49984505093>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.353 s | 594 | 1.4 | 4.61× (4.56–4.65) | 10.26× (10.17–10.35) | 11.01× (10.88–11.14) | 12.37× (12.20–12.54) | 10.96× (10.84–11.08) | 11.86× (11.71–12.00) | 11.19× (11.06–11.32) | 3.54× (3.51–3.57) | 3.30× (3.25–3.35) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.282 s | 744 | 2.0 | 3.25× (3.12–3.39) | 6.84× (6.51–7.19) | 8.18× (7.84–8.53) | 8.32× (8.02–8.62) | 7.33× (7.08–7.59) | 14.88× (14.31–15.48) | 14.05× (13.51–14.60) | 4.44× (4.28–4.61) | 4.14× (4.00–4.29) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.146 s | 1,432 | 2.0 | 5.49× (5.40–5.58) | 9.45× (9.30–9.61) | 10.92× (10.64–11.20) | 10.99× (10.73–11.25) | 10.43× (10.30–10.56) | 28.44× (28.06–28.83) | 26.85× (26.55–27.14) | 8.49× (8.39–8.59) | 7.92× (7.76–8.09) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,047 | 0.8 | 0.65× (0.63–0.66) | 3.71× (3.65–3.78) | 4.80× (4.62–4.98) | 4.21× (4.14–4.29) | 6.97× (6.84–7.10) | 3.14× (3.09–3.20) | 3.13× (3.07–3.18) | 1.28× (1.26–1.31) | 1.08× (1.06–1.11) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 917 | 1.0 | 0.53× (0.52–0.54) | 2.79× (2.75–2.84) | 5.51× (5.43–5.60) | 3.69× (3.63–3.76) | 6.04× (5.93–6.15) | 2.75× (2.71–2.79) | 2.74× (2.70–2.78) | 1.12× (1.10–1.14) | 0.95× (0.93–0.97) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 893 | 1.0 | 0.53× (0.51–0.54) | 2.86× (2.72–3.02) | 5.48× (5.37–5.59) | 3.62× (3.55–3.68) | 5.97× (5.85–6.09) | 2.69× (2.64–2.74) | 2.67× (2.62–2.72) | 1.09× (1.08–1.11) | 0.93× (0.91–0.95) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.035 s | 553 | 1.5 | 3.13× (3.09–3.17) | 3.72× (3.70–3.74) | 4.25× (4.23–4.28) | 4.91× (4.88–4.94) | 5.32× (5.29–5.35) | 4.04× (4.00–4.09) | 3.24× (3.22–3.26) | 2.34× (2.31–2.37) | 2.29× (2.27–2.30) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.023 s | 847 | 1.9 | 2.54× (2.34–2.76) | 3.27× (2.78–3.84) | 4.39× (4.11–4.69) | 4.12× (3.88–4.38) | 5.50× (5.17–5.85) | 5.99× (5.60–6.40) | 4.80× (4.50–5.12) | 3.46× (3.23–3.71) | 3.39× (3.18–3.61) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 820 | 3.6 | 2.24× (2.19–2.30) | 2.25× (2.20–2.30) | 3.25× (3.08–3.43) | 2.85× (2.65–3.07) | 4.59× (4.49–4.69) | 6.07× (5.92–6.22) | 4.87× (4.75–4.99) | 3.51× (3.41–3.61) | 3.43× (3.35–3.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.133 s | 60 | 13.4 | 1.51× (1.45–1.57) | 3.00× (2.87–3.13) | 2.62× (2.52–2.72) | 2.69× (2.58–2.81) | 3.07× (2.95–3.20) | 3.47× (3.32–3.63) | 3.57× (3.41–3.73) | 1.48× (1.42–1.54) | 1.49× (1.42–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.076 s | 105 | 14.2 | 1.51× (1.46–1.57) | 2.96× (2.83–3.10) | 2.77× (2.66–2.89) | 3.70× (3.53–3.88) | 3.34× (3.21–3.47) | 6.07× (5.84–6.32) | 6.24× (6.00–6.48) | 2.59× (2.48–2.71) | 2.60× (2.48–2.73) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.061 s | 132 | 19.2 | 1.78× (1.71–1.85) | 2.98× (2.87–3.09) | 2.84× (2.76–2.93) | 3.54× (3.46–3.62) | 3.57× (3.48–3.66) | 7.69× (7.52–7.86) | 7.90× (7.74–8.07) | 3.28× (3.18–3.38) | 3.29× (3.17–3.42) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.150 s | 64 | 12.7 | 1.59× (1.57–1.61) | 3.46× (3.43–3.49) | 2.84× (2.82–2.87) | 2.96× (2.94–2.99) | 3.34× (3.32–3.37) | 4.24× (4.21–4.27) | 4.51× (4.48–4.54) | 1.76× (1.75–1.78) | 1.79× (1.76–1.81) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.088 s | 109 | 13.5 | 1.48× (1.38–1.58) | 3.21× (2.96–3.48) | 2.78× (2.62–2.96) | 4.04× (3.80–4.31) | 3.35× (3.15–3.57) | 7.11× (6.69–7.55) | 7.56× (7.11–8.04) | 2.96× (2.77–3.15) | 2.99× (2.81–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.069 s | 140 | 19.0 | 1.79× (1.76–1.83) | 3.18× (3.08–3.28) | 2.94× (2.85–3.04) | 3.98× (3.90–4.06) | 3.56× (3.47–3.66) | 9.19× (8.97–9.42) | 9.78× (9.55–10.02) | 3.83× (3.74–3.91) | 3.87× (3.81–3.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 837 | 1.1 | 0.74× (0.73–0.75) | 3.43× (3.38–3.48) | 5.02× (4.95–5.10) | 3.86× (3.81–3.91) | 8.01× (7.90–8.12) | 2.87× (2.83–2.91) | 2.88× (2.84–2.92) | 1.24× (1.22–1.25) | 1.73× (1.71–1.76) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 660 | 1.4 | 0.52× (0.51–0.53) | 2.75× (2.70–2.80) | 4.71× (4.62–4.80) | 3.10× (3.04–3.15) | 6.48× (6.36–6.59) | 2.29× (2.25–2.34) | 2.30× (2.26–2.35) | 0.99× (0.96–1.02) | 1.39× (1.36–1.41) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 654 | 1.4 | 0.52× (0.51–0.53) | 2.69× (2.65–2.72) | 4.65× (4.50–4.81) | 3.02× (2.98–3.06) | 6.22× (6.13–6.32) | 2.23× (2.21–2.26) | 2.24× (2.22–2.27) | 0.96× (0.94–0.98) | 1.35× (1.33–1.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.065 s | 244 | 3.4 | 2.32× (2.30–2.34) | 4.69× (4.65–4.72) | 5.37× (5.31–5.43) | 5.55× (5.52–5.58) | 5.55× (5.52–5.58) | 5.87× (5.69–6.05) | 5.64× (5.60–5.68) | 1.90× (1.89–1.91) | 1.87× (1.86–1.88) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 351 | 4.3 | 1.83× (1.75–1.91) | 3.89× (3.52–4.29) | 4.90× (4.67–5.13) | 5.21× (4.96–5.47) | 4.96× (4.82–5.10) | 8.29× (7.87–8.72) | 7.97× (7.64–8.31) | 2.68× (2.57–2.80) | 2.64× (2.52–2.76) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 397 | 6.9 | 1.88× (1.76–2.01) | 3.06× (2.89–3.23) | 4.01× (3.75–4.29) | 4.32× (4.08–4.58) | 4.50× (4.16–4.88) | 9.36× (8.80–9.95) | 9.00× (8.50–9.52) | 3.03× (2.86–3.21) | 2.98× (2.82–3.15) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.59× (4.54–4.63) | 10.20× (10.11–10.30) | 10.94× (10.82–11.07) | 12.31× (12.14–12.48) | 10.91× (10.78–11.03) | 11.80× (11.65–11.95) | 11.14× (11.01–11.27) | 3.53× (3.49–3.56) | 3.27× (3.22–3.32) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.18× (3.15–3.20) | 7.15× (7.02–7.27) | 7.85× (7.80–7.90) | 8.79× (8.71–8.87) | 7.42× (7.38–7.46) | 7.93× (7.85–8.01) | 7.49× (7.43–7.54) | 2.37× (2.36–2.38) | 2.20× (2.18–2.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.65× (5.57–5.73) | 10.63× (10.50–10.76) | 11.05× (10.88–11.23) | 12.30× (12.10–12.50) | 10.66× (10.57–10.75) | 8.18× (8.12–8.23) | 7.72× (7.66–7.77) | 2.44× (2.43–2.46) | 2.27× (2.23–2.30) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.17× (3.12–3.22) | 4.38× (4.31–4.44) | 3.95× (3.89–4.01) | 6.47× (6.37–6.58) | 2.96× (2.92–3.01) | 2.95× (2.91–2.99) | 1.26× (1.23–1.28) | 1.00× (0.98–1.02) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.57) | 2.75× (2.71–2.79) | 4.96× (4.89–5.03) | 3.42× (3.37–3.48) | 5.52× (5.44–5.61) | 2.55× (2.51–2.58) | 2.54× (2.50–2.57) | 1.08× (1.06–1.10) | 0.86× (0.85–0.87) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.56) | 3.07× (3.02–3.12) | 4.93× (4.83–5.04) | 3.39× (3.33–3.46) | 5.50× (5.39–5.62) | 2.52× (2.47–2.57) | 2.51× (2.46–2.56) | 1.07× (1.05–1.09) | 0.85× (0.84–0.86) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.03× (2.99–3.06) | 3.46× (3.43–3.49) | 4.04× (4.01–4.06) | 4.73× (4.70–4.76) | 5.12× (5.09–5.14) | 3.90× (3.86–3.95) | 3.14× (3.12–3.16) | 2.28× (2.25–2.30) | 2.13× (2.10–2.15) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.56× (2.51–2.61) | 2.98× (2.90–3.05) | 3.48× (3.44–3.53) | 3.89× (3.78–3.99) | 4.20× (4.12–4.27) | 3.12× (3.05–3.20) | 2.51× (2.47–2.56) | 1.82× (1.79–1.86) | 1.70× (1.67–1.74) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.29× (2.23–2.35) | 1.95× (1.89–2.01) | 2.44× (2.36–2.53) | 2.40× (2.30–2.50) | 2.46× (2.39–2.53) | 1.68× (1.63–1.74) | 1.35× (1.31–1.39) | 0.98× (0.95–1.02) | 0.92× (0.89–0.94) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.44–1.57) | 2.92× (2.80–3.05) | 2.56× (2.46–2.67) | 2.67× (2.56–2.79) | 3.05× (2.92–3.18) | 3.44× (3.29–3.59) | 3.53× (3.38–3.69) | 1.47× (1.42–1.54) | 1.45× (1.38–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.50× (1.48–1.53) | 2.96× (2.92–3.01) | 2.57× (2.53–2.61) | 3.46× (3.39–3.53) | 2.98× (2.94–3.02) | 3.29× (3.23–3.35) | 3.38× (3.32–3.44) | 1.41× (1.38–1.44) | 1.39× (1.35–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.90× (1.80–2.00) | 3.11× (3.06–3.16) | 2.59× (2.54–2.64) | 3.41× (3.36–3.45) | 3.02× (2.97–3.08) | 2.45× (2.42–2.48) | 2.52× (2.49–2.55) | 1.05× (1.03–1.08) | 1.03× (1.00–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.57–1.60) | 3.39× (3.35–3.43) | 2.80× (2.77–2.82) | 2.94× (2.91–2.96) | 3.31× (3.29–3.34) | 4.20× (4.17–4.23) | 4.47× (4.44–4.50) | 1.75× (1.74–1.77) | 1.73× (1.71–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.49–1.59) | 3.31× (3.15–3.48) | 2.69× (2.60–2.78) | 3.78× (3.67–3.90) | 3.14× (3.03–3.24) | 3.87× (3.76–3.99) | 4.12× (3.99–4.25) | 1.62× (1.57–1.67) | 1.59× (1.54–1.65) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.89× (1.85–1.93) | 3.41× (3.33–3.49) | 2.57× (2.51–2.63) | 3.63× (3.54–3.72) | 3.07× (3.02–3.12) | 2.80× (2.74–2.85) | 2.97× (2.92–3.03) | 1.17× (1.14–1.19) | 1.15× (1.13–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.75–0.78) | 2.79× (2.74–2.84) | 4.05× (4.00–4.10) | 3.47× (3.43–3.52) | 7.08× (6.98–7.18) | 2.62× (2.58–2.65) | 2.63× (2.60–2.66) | 1.20× (1.18–1.22) | 0.96× (0.95–0.97) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.20× (2.17–2.24) | 4.06× (3.99–4.13) | 2.83× (2.78–2.87) | 5.69× (5.59–5.78) | 2.07× (2.04–2.11) | 2.08× (2.05–2.12) | 0.95× (0.93–0.98) | 0.76× (0.75–0.78) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.55–0.56) | 2.51× (2.46–2.56) | 4.07× (3.99–4.15) | 2.82× (2.78–2.85) | 5.59× (5.49–5.68) | 2.07× (2.04–2.09) | 2.07× (2.04–2.10) | 0.95× (0.93–0.97) | 0.76× (0.75–0.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.27–2.30) | 4.53× (4.49–4.58) | 5.21× (5.17–5.25) | 5.43× (5.40–5.46) | 5.43× (5.41–5.45) | 5.74× (5.57–5.91) | 5.52× (5.48–5.55) | 1.87× (1.86–1.88) | 1.76× (1.75–1.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.88× (1.87–1.90) | 3.74× (3.68–3.80) | 4.42× (4.36–4.48) | 4.87× (4.81–4.93) | 4.36× (4.33–4.39) | 4.47× (4.33–4.61) | 4.29× (4.26–4.32) | 1.46× (1.45–1.47) | 1.37× (1.36–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.05× (1.99–2.11) | 3.20× (3.12–3.27) | 3.58× (3.49–3.66) | 3.90× (3.82–3.97) | 3.56× (3.47–3.65) | 2.79× (2.69–2.90) | 2.68× (2.62–2.75) | 0.91× (0.89–0.93) | 0.86× (0.84–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.45× (0.45–0.45) | 1.69× (1.69–1.70) | 1.37× (1.36–1.37) | 19.14× (19.07–19.21) | 0.47× (0.46–0.47) | 0.50× (0.49–0.50) | 0.74× (0.74–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.36× (0.34–0.37) | 0.46× (0.40–0.54) | 0.72× (0.69–0.75) | 0.61× (0.59–0.64) | 5.79× (5.58–6.02) | 0.14× (0.13–0.15) | 0.15× (0.14–0.16) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.83–0.85) | 1.23× (1.06–1.43) | 1.48× (1.45–1.51) | 1.33× (1.30–1.35) | 8.77× (8.68–8.86) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.18× (0.17–0.19) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.91× (0.91–0.92) | 4.77× (4.76–4.79) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.68) | 0.54× (0.52–0.56) | 2.19× (2.18–2.19) | 0.86× (0.85–0.87) | 10.33× (10.30–10.36) | 0.85× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.96) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.73) | 0.69× (0.64–0.73) | 1.67× (1.63–1.70) | 0.85× (0.83–0.87) | 6.10× (5.96–6.24) | 0.50× (0.49–0.52) | 0.52× (0.51–0.54) | 0.56× (0.55–0.57) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.67–0.72) | 0.75× (0.69–0.80) | 1.23× (1.19–1.26) | 0.76× (0.74–0.78) | 3.69× (3.58–3.80) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.75× (0.75–0.76) | 5.27× (5.27–5.28) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.45× (0.43–0.48) | 0.99× (0.98–1.01) | 0.77× (0.74–0.80) | 3.44× (3.39–3.49) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.67–0.74) | 0.50× (0.48–0.52) | 0.95× (0.91–0.98) | 0.89× (0.86–0.93) | 2.76× (2.66–2.86) | 0.17× (0.16–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.85× (0.85–0.86) | 5.33× (5.32–5.35) | 0.34× (0.33–0.34) | 0.35× (0.34–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.51× (0.50–0.52) | 0.37× (0.33–0.40) | 0.91× (0.89–0.93) | 0.76× (0.73–0.79) | 3.13× (3.07–3.19) | 0.20× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.66× (0.64–0.68) | 0.51× (0.49–0.54) | 0.87× (0.84–0.89) | 0.88× (0.85–0.91) | 2.51× (2.45–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.24× (0.23–0.24) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.38× (6.35–6.41) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.09× (1.08–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.82–1.85) | 0.89× (0.88–0.89) | 6.09× (6.05–6.13) | 0.41× (0.40–0.41) | 0.42× (0.41–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.88× (0.88–0.88) | 6.06× (6.04–6.09) | 0.40× (0.40–0.41) | 0.42× (0.41–0.42) | 1.03× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.52–1.54) | 0.74× (0.73–0.75) | 7.08× (7.05–7.12) | 0.43× (0.43–0.44) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.54× (0.53–0.55) | 0.46× (0.43–0.50) | 1.18× (1.16–1.20) | 0.81× (0.78–0.84) | 3.95× (3.88–4.03) | 0.24× (0.24–0.25) | 0.26× (0.25–0.26) | 0.39× (0.38–0.39) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.53) | 0.46× (0.43–0.50) | 0.92× (0.89–0.95) | 0.76× (0.73–0.80) | 2.38× (2.30–2.46) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 594 | 1.69 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 744 | 2.52 | 1.49× (1.47–1.50) | 63% | 1.04× (1.03–1.06) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,432 | 2.45 | 1.44× (1.43–1.46) | 60% | 1.50× (1.49–1.52) | 1.78× (1.75–1.81) |

**Best:** mibz2 at 4 threads (1,432 MB/s); lbzip2 at 4 threads (150 MB/s); pbz2 at 4 threads (259 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.21, lbzip2 1t 0.05, lbzip2 2t 0.21, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.33, pbz2 4t 0.34. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 9%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.36 | 0.02 | 0.07 | 0.146 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (800 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m06s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.20 | 7.6% |
| MTF + RLE2 | 0.43 | 16.5% |
| T-vector build | 0.42 | 16.2% |
| walk (the one each build uses) | 1.47 | 56.3% |
| of which: segment assembly | 0.08 | 3.0% |
| RLE1 | 0.05 | 1.9% |
| CRC | 0.04 | 1.4% |
| **total** | 2.61 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.516 | 1.340 | (in its total) | 2.60× (2.59–2.60) |  |
| walk | 1.685 | 3.165 | (in its total) | 1.88× (1.86–1.89) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.095 | 0.090 | (in its total) | 0.95× (0.93–0.98) |  |
| inverse BWT, total | 2.296 | 4.596 | 2.440 | 2.00× (1.99–2.01) | 1.06× (1.05–1.07) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 51m32s ± 6m03s |
| 4 threads | 21m29s ± 3m01s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m14s ± 1m52s |
| the scanner alone (its serial part) | 8m26s ± 26.3s |
| the workers alone, over 4 | 13m14s ± 1m52s |

At 4 threads the workers bound it. Per byte: the scanner 4.9 ns a byte of bz2, the workers 1.74 ns a byte of output at 4 threads (CPU, summed over them), 1.41 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 800.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

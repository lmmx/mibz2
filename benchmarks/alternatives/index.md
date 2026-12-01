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

The latest record: [`be28d4d`](<https://github.com/lmmx/mibz2/commit/be28d4d9b95c3a3cdbf66fd5a4a85b8daca60314>) (2026-12-01).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46545390012>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.395 s | 531 | 7.0 | 3.64× (3.58–3.70) | 8.27× (8.11–8.43) | 8.87× (8.62–9.13) | 9.81× (9.50–10.14) | 8.90× (8.64–9.18) | 9.20× (8.97–9.45) | 8.97× (8.73–9.22) | 2.72× (2.66–2.78) | 2.55× (2.47–2.63) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.245 s | 857 | 8.2 | 3.36× (3.10–3.64) | 6.97× (6.59–7.39) | 8.59× (8.13–9.09) | 8.30× (7.78–8.85) | 7.43× (7.02–7.86) | 14.22× (13.41–15.09) | 13.87× (13.05–14.73) | 4.20× (3.96–4.46) | 3.94× (3.72–4.18) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.197 s | 1,067 | 12.9 | 3.56× (3.46–3.66) | 6.23× (6.12–6.33) | 7.69× (7.53–7.85) | 7.41× (7.27–7.56) | 7.14× (7.02–7.27) | 18.21× (17.93–18.48) | 17.75× (17.48–18.01) | 5.38× (5.28–5.48) | 5.04× (4.97–5.12) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,216 | 3.4 | 0.69× (0.66–0.72) | 3.57× (3.40–3.75) | 4.83× (4.68–4.99) | 3.88× (3.74–4.03) | 6.96× (6.82–7.10) | 2.90× (2.80–3.01) | 2.97× (2.86–3.07) | 1.33× (1.29–1.38) | 1.25× (1.23–1.28) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,031 | 4.0 | 0.51× (0.49–0.52) | 2.61× (2.48–2.75) | 5.72× (5.55–5.89) | 3.34× (3.25–3.42) | 5.74× (5.53–5.97) | 2.44× (2.35–2.53) | 2.49× (2.40–2.58) | 1.12× (1.09–1.16) | 1.05× (1.00–1.11) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.020 s | 978 | 4.2 | 0.51× (0.49–0.53) | 2.68× (2.53–2.84) | 5.51× (5.29–5.73) | 3.25× (3.14–3.35) | 5.68× (5.51–5.85) | 2.41× (2.31–2.51) | 2.46× (2.39–2.54) | 1.11× (1.07–1.14) | 1.04× (0.99–1.09) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 633 | 6.2 | 2.98× (2.88–3.08) | 3.61× (3.48–3.76) | 4.23× (4.06–4.41) | 4.54× (4.33–4.76) | 5.14× (4.95–5.33) | 3.35× (3.23–3.46) | 3.08× (2.97–3.20) | 2.10× (2.03–2.17) | 2.33× (2.26–2.39) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 879 | 8.2 | 2.30× (2.15–2.47) | 2.80× (2.51–3.12) | 4.07× (3.74–4.43) | 3.46× (3.22–3.72) | 4.95× (4.60–5.34) | 4.52× (4.16–4.92) | 4.16× (3.84–4.52) | 2.83× (2.63–3.05) | 3.14× (3.01–3.29) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 820 | 14.7 | 1.82× (1.66–2.00) | 1.80× (1.63–1.99) | 2.90× (2.67–3.15) | 2.29× (2.12–2.46) | 3.98× (3.63–4.36) | 4.36× (4.01–4.75) | 4.02× (3.67–4.40) | 2.73× (2.52–2.97) | 3.03× (2.74–3.36) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.115 s | 69 | 54.0 | 1.48× (1.42–1.54) | 3.17× (3.02–3.32) | 2.93× (2.78–3.08) | 2.97× (2.84–3.10) | 3.27× (3.12–3.44) | 3.63× (3.46–3.80) | 3.70× (3.52–3.89) | 1.40× (1.33–1.47) | 1.42× (1.37–1.47) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.067 s | 120 | 58.1 | 1.45× (1.36–1.55) | 3.24× (3.11–3.38) | 3.08× (2.93–3.24) | 3.75× (3.59–3.93) | 3.58× (3.48–3.68) | 6.16× (5.84–6.49) | 6.27× (5.93–6.63) | 2.37× (2.20–2.56) | 2.40× (2.24–2.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.054 s | 147 | 76.0 | 1.57× (1.53–1.62) | 3.02× (2.89–3.16) | 2.96× (2.87–3.06) | 3.51× (3.40–3.63) | 3.61× (3.46–3.77) | 7.58× (7.32–7.85) | 7.73× (7.39–8.08) | 2.92× (2.78–3.06) | 2.96× (2.84–3.09) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.126 s | 76 | 49.0 | 1.54× (1.52–1.55) | 3.61× (3.50–3.71) | 3.16× (3.07–3.24) | 3.18× (3.10–3.26) | 3.52× (3.41–3.64) | 4.34× (4.23–4.44) | 4.61× (4.45–4.77) | 1.63× (1.58–1.69) | 1.67× (1.63–1.72) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.073 s | 131 | 54.2 | 1.47× (1.43–1.52) | 3.36× (3.23–3.49) | 3.19× (3.02–3.36) | 4.13× (3.96–4.31) | 3.65× (3.49–3.81) | 7.39× (7.11–7.67) | 7.85× (7.52–8.19) | 2.78× (2.64–2.94) | 2.85× (2.71–3.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.062 s | 156 | 76.9 | 1.62× (1.58–1.66) | 3.25× (3.07–3.45) | 3.01× (2.89–3.15) | 3.93× (3.77–4.10) | 3.55× (3.38–3.72) | 8.80× (8.46–9.16) | 9.36× (8.95–9.77) | 3.32× (3.11–3.55) | 3.40× (3.20–3.61) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 995 | 4.3 | 0.82× (0.80–0.84) | 3.63× (3.35–3.94) | 4.81× (4.54–5.10) | 3.66× (3.50–3.82) | 8.26× (8.05–8.49) | 2.81× (2.71–2.92) | 2.83× (2.73–2.94) | 1.31× (1.28–1.35) | 1.05× (1.01–1.10) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 744 | 5.8 | 0.49× (0.47–0.51) | 2.32× (2.23–2.41) | 5.16× (5.00–5.33) | 2.74× (2.67–2.81) | 6.20× (6.09–6.31) | 2.10× (2.04–2.17) | 2.12× (2.06–2.18) | 0.98× (0.95–1.01) | 0.79× (0.76–0.82) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 741 | 5.7 | 0.49× (0.48–0.51) | 2.58× (2.32–2.87) | 4.89× (4.73–5.06) | 2.78× (2.72–2.85) | 6.27× (6.00–6.55) | 2.09× (2.02–2.16) | 2.10× (2.04–2.16) | 0.97× (0.96–0.99) | 0.78× (0.76–0.81) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.058 s | 276 | 13.8 | 2.28× (2.20–2.37) | 4.69× (4.50–4.88) | 5.36× (5.14–5.59) | 5.39× (5.15–5.65) | 5.50× (5.26–5.76) | 5.57× (5.32–5.82) | 5.50× (5.27–5.73) | 1.82× (1.75–1.89) | 1.76× (1.69–1.82) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.041 s | 392 | 18.3 | 1.80× (1.74–1.86) | 3.73× (3.61–3.86) | 4.83× (4.69–4.96) | 4.90× (4.70–5.12) | 4.86× (4.77–4.96) | 7.81× (7.69–7.93) | 7.71× (7.61–7.81) | 2.55× (2.51–2.60) | 2.46× (2.38–2.55) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.036 s | 438 | 29.1 | 1.78× (1.71–1.86) | 3.17× (2.98–3.38) | 4.16× (3.97–4.36) | 4.25× (4.09–4.41) | 4.47× (4.32–4.63) | 8.80× (8.58–9.03) | 8.69× (8.48–8.91) | 2.87× (2.79–2.96) | 2.77× (2.64–2.92) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.63× (3.57–3.68) | 8.23× (8.07–8.39) | 8.82× (8.56–9.08) | 9.77× (9.46–10.09) | 8.86× (8.60–9.13) | 9.16× (8.93–9.40) | 8.93× (8.70–9.17) | 2.71× (2.65–2.77) | 2.53× (2.45–2.60) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.22× (3.17–3.28) | 7.30× (7.11–7.50) | 8.11× (7.99–8.24) | 8.78× (8.64–8.92) | 7.58× (7.42–7.74) | 7.66× (7.49–7.83) | 7.46× (7.30–7.63) | 2.27× (2.22–2.31) | 2.11× (2.06–2.16) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.30× (3.22–3.38) | 6.48× (6.36–6.60) | 7.11× (7.01–7.22) | 7.70× (7.56–7.84) | 6.74× (6.60–6.88) | 4.83× (4.75–4.92) | 4.71× (4.63–4.80) | 1.43× (1.40–1.46) | 1.33× (1.31–1.36) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.69–0.74) | 2.97× (2.89–3.06) | 4.17× (4.05–4.30) | 3.62× (3.50–3.74) | 6.40× (6.29–6.50) | 2.73× (2.65–2.82) | 2.78× (2.70–2.87) | 1.31× (1.27–1.35) | 0.93× (0.90–0.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.53–0.57) | 2.54× (2.42–2.66) | 4.78× (4.64–4.92) | 3.07× (2.99–3.15) | 5.20× (5.01–5.40) | 2.25× (2.17–2.33) | 2.30× (2.21–2.38) | 1.08× (1.04–1.12) | 0.77× (0.74–0.80) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.52–0.56) | 2.86× (2.79–2.93) | 4.70× (4.60–4.81) | 3.03× (2.94–3.12) | 5.19× (5.04–5.34) | 2.26× (2.18–2.34) | 2.30× (2.23–2.37) | 1.08× (1.05–1.12) | 0.77× (0.74–0.80) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.87× (2.77–2.96) | 3.27× (3.13–3.43) | 3.87× (3.71–4.03) | 4.34× (4.14–4.54) | 4.90× (4.72–5.08) | 3.21× (3.10–3.32) | 2.96× (2.86–3.07) | 2.03× (1.96–2.10) | 2.09× (2.05–2.13) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.31× (2.26–2.35) | 2.55× (2.44–2.67) | 3.21× (3.09–3.33) | 3.29× (3.17–3.42) | 3.75× (3.64–3.86) | 2.38× (2.28–2.49) | 2.20× (2.11–2.29) | 1.51× (1.46–1.56) | 1.55× (1.52–1.58) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.04× (1.97–2.12) | 1.74× (1.67–1.81) | 2.28× (2.19–2.37) | 2.19× (2.11–2.28) | 2.32× (2.23–2.41) | 1.35× (1.30–1.40) | 1.24× (1.20–1.29) | 0.85× (0.83–0.88) | 0.88× (0.84–0.92) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.42–1.53) | 3.09× (2.95–3.23) | 2.85× (2.72–2.99) | 2.93× (2.81–3.06) | 3.24× (3.09–3.40) | 3.58× (3.42–3.75) | 3.65× (3.48–3.84) | 1.39× (1.32–1.46) | 1.34× (1.29–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.41–1.46) | 3.05× (2.99–3.11) | 2.80× (2.73–2.87) | 3.53× (3.46–3.60) | 3.19× (3.01–3.38) | 3.34× (3.25–3.43) | 3.40× (3.30–3.51) | 1.30× (1.24–1.35) | 1.25× (1.22–1.29) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.75× (1.71–1.79) | 3.12× (2.97–3.28) | 2.79× (2.72–2.86) | 3.52× (3.44–3.61) | 3.18× (3.07–3.29) | 2.51× (2.44–2.58) | 2.56× (2.46–2.66) | 0.97× (0.93–1.02) | 0.94× (0.91–0.97) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.53× (1.51–1.54) | 3.52× (3.43–3.62) | 3.07× (3.00–3.15) | 3.15× (3.07–3.23) | 3.48× (3.37–3.60) | 4.29× (4.18–4.39) | 4.55× (4.40–4.71) | 1.62× (1.57–1.68) | 1.62× (1.58–1.67) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.44–1.49) | 3.33× (3.24–3.42) | 2.91× (2.83–2.98) | 3.84× (3.74–3.95) | 3.28× (3.16–3.40) | 3.88× (3.78–3.98) | 4.12× (3.97–4.28) | 1.47× (1.41–1.54) | 1.47× (1.42–1.52) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.74× (1.69–1.80) | 3.41× (3.25–3.58) | 2.66× (2.55–2.78) | 3.67× (3.53–3.82) | 3.11× (2.98–3.26) | 2.73× (2.64–2.83) | 2.90× (2.79–3.02) | 1.04× (0.97–1.10) | 1.03× (0.98–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.82–0.88) | 2.74× (2.65–2.84) | 3.91× (3.80–4.01) | 3.25× (3.13–3.37) | 7.16× (6.98–7.35) | 2.54× (2.44–2.64) | 2.56× (2.47–2.64) | 1.27× (1.24–1.29) | 0.89× (0.86–0.92) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.56) | 2.03× (1.99–2.08) | 4.02× (3.95–4.09) | 2.51× (2.45–2.57) | 5.42× (5.30–5.55) | 1.92× (1.86–1.98) | 1.93× (1.88–1.98) | 0.96× (0.93–0.98) | 0.67× (0.65–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.55) | 2.42× (2.30–2.54) | 3.93× (3.85–4.02) | 2.59× (2.53–2.66) | 5.57× (5.34–5.81) | 1.93× (1.87–1.99) | 1.94× (1.88–2.01) | 0.96× (0.95–0.98) | 0.68× (0.66–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.24× (2.16–2.33) | 4.48× (4.30–4.66) | 5.18× (4.98–5.39) | 5.26× (5.02–5.51) | 5.36× (5.13–5.61) | 5.43× (5.19–5.68) | 5.36× (5.14–5.58) | 1.79× (1.72–1.86) | 1.66× (1.60–1.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.81× (1.78–1.84) | 3.65× (3.56–3.74) | 4.31× (4.22–4.41) | 4.57× (4.47–4.66) | 4.19× (4.10–4.28) | 4.09× (4.02–4.16) | 4.04× (3.98–4.09) | 1.35× (1.33–1.38) | 1.25× (1.21–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.87× (1.81–1.93) | 3.14× (3.08–3.21) | 3.51× (3.44–3.59) | 3.72× (3.62–3.83) | 3.44× (3.35–3.52) | 2.55× (2.50–2.61) | 2.52× (2.46–2.57) | 0.84× (0.82–0.86) | 0.78× (0.75–0.81) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.28× (0.27–0.29) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.41× (11.38–11.43) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.53× (0.43–0.65) | 0.72× (0.70–0.75) | 0.61× (0.59–0.62) | 5.76× (5.63–5.89) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 87 MB | 0.36× (0.35–0.38) | 0.44× (0.39–0.49) | 0.64× (0.61–0.66) | 0.56× (0.53–0.60) | 3.74× (3.58–3.90) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.84–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.21–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.81–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.59) | 2.23× (2.23–2.24) | 0.88× (0.87–0.89) | 10.53× (10.51–10.55) | 0.86× (0.86–0.87) | 0.90× (0.89–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.65× (0.56–0.75) | 1.68× (1.65–1.72) | 0.85× (0.84–0.87) | 6.16× (6.04–6.29) | 0.50× (0.49–0.51) | 0.53× (0.51–0.54) | 0.57× (0.56–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.68× (0.66–0.71) | 0.67× (0.62–0.73) | 1.23× (1.17–1.28) | 0.76× (0.73–0.79) | 3.65× (3.51–3.81) | 0.29× (0.28–0.30) | 0.30× (0.29–0.32) | 0.33× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.50× (0.49–0.51) | 0.39× (0.36–0.42) | 0.90× (0.88–0.92) | 0.70× (0.66–0.74) | 3.09× (3.01–3.16) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.62–0.65) | 0.46× (0.45–0.47) | 0.87× (0.85–0.89) | 0.82× (0.81–0.84) | 2.54× (2.49–2.59) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.17× (5.15–5.18) | 0.32× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.49) | 0.36× (0.33–0.39) | 0.83× (0.80–0.86) | 0.68× (0.65–0.71) | 2.86× (2.77–2.96) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.59× (0.58–0.61) | 0.46× (0.43–0.49) | 0.80× (0.78–0.81) | 0.81× (0.78–0.84) | 2.30× (2.27–2.33) | 0.14× (0.14–0.14) | 0.14× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.39× (6.38–6.40) | 0.42× (0.42–0.43) | 0.44× (0.43–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.26–0.29) | 0.23× (0.22–0.24) | 1.82× (1.75–1.90) | 0.88× (0.84–0.92) | 6.05× (5.81–6.31) | 0.40× (0.38–0.42) | 0.42× (0.40–0.44) | 1.03× (0.99–1.07) | 0.14× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.14–6.17) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.73× (0.72–0.74) | 7.03× (7.01–7.05) | 0.42× (0.42–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.48–0.50) | 0.44× (0.40–0.49) | 1.09× (1.06–1.11) | 0.74× (0.71–0.77) | 3.64× (3.55–3.73) | 0.22× (0.21–0.23) | 0.24× (0.23–0.24) | 0.36× (0.35–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.48–0.52) | 0.48× (0.44–0.52) | 0.91× (0.88–0.95) | 0.76× (0.73–0.78) | 2.34× (2.27–2.42) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 531 | 1.89 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 857 | 2.24 | 1.20× (1.16–1.24) | 77% | 1.06× (1.03–1.09) | 1.06× (1.03–1.10) |
| 4: all 4 CPUs, sharing SMT siblings | 1,067 | 3.51 | 1.90× (1.85–1.95) | 49% | 1.49× (1.47–1.52) | 1.73× (1.68–1.77) |

**Best:** mibz2 at 4 threads (1,067 MB/s); lbzip2 at 4 threads (173 MB/s); pbz2 at 4 threads (301 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 0.95, lbzip2 1t 0.05, lbzip2 2t 0.29, lbzip2 4t 0.25, pbz2 1t 0.00, pbz2 2t 0.38, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 10%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.59 | 0.02 | 0.07 | 0.197 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3685 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 57.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 7.2% |
| MTF + RLE2 | 1.62 | 16.0% |
| T-vector build | 1.48 | 14.7% |
| walk (the one each build uses) | 5.94 | 58.8% |
| of which: segment assembly | 0.31 | 3.0% |
| RLE1 | 0.19 | 1.9% |
| CRC | 0.13 | 1.3% |
| **total** | 10.10 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.372 | 0.935 | (in its total) | 2.51× (2.49–2.52) |  |
| walk | 1.504 | 2.779 | (in its total) | 1.85× (1.84–1.86) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.082 | 0.080 | (in its total) | 0.97× (0.96–0.98) |  |
| inverse BWT, total | 1.959 | 3.795 | 2.002 | 1.94× (1.93–1.95) | 1.02× (1.01–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 56m02s ± 7m05s |
| 4 threads | 28m19s ± 4m03s |
| 4 threads, the sample's overlap gap as a fixed cost | 21m23s ± 3m08s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 21m23s ± 3m08s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.80 ns a byte of output at 4 threads (CPU, summed over them), 1.60 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 3684.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

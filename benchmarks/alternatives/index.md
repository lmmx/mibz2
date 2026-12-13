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

The latest record: [`fdf1961`](<https://github.com/lmmx/mibz2/commit/fdf19612af85eff1c8f907eb50bf3e61224d2567>) (2026-12-13).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49126820269>)

Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.521 s | 402 | 8.7 | 3.37× (3.32–3.41) | 7.34× (7.11–7.58) | 8.38× (8.21–8.56) | 8.60× (8.40–8.80) | 8.05× (7.71–8.41) | 8.79× (8.55–9.04) | 8.12× (7.83–8.42) | 2.43× (2.41–2.45) | 2.34× (2.30–2.37) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.292 s | 718 | 9.5 | 3.52× (3.30–3.77) | 6.90× (6.52–7.30) | 9.08× (8.63–9.56) | 8.32× (7.96–8.70) | 7.66× (7.28–8.07) | 15.46× (15.00–15.93) | 14.28× (13.75–14.82) | 4.27× (4.12–4.44) | 4.11× (3.92–4.31) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.254 s | 827 | 16.1 | 3.76× (3.69–3.83) | 5.86× (5.55–6.19) | 7.76× (7.47–8.05) | 6.67× (6.43–6.92) | 6.79× (6.46–7.14) | 18.10× (17.46–18.77) | 16.72× (15.98–17.49) | 5.00× (4.92–5.09) | 4.81× (4.72–4.91) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,055 | 3.6 | 0.76× (0.73–0.79) | 3.27× (3.20–3.34) | 5.85× (5.72–5.98) | 3.84× (3.76–3.93) | 7.01× (6.87–7.15) | 2.98× (2.92–3.04) | 2.94× (2.88–3.00) | 1.37× (1.33–1.41) | 1.16× (1.06–1.26) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 901 | 4.3 | 0.59× (0.57–0.62) | 2.76× (2.67–2.85) | 6.48× (6.25–6.73) | 3.27× (3.17–3.37) | 5.87× (5.73–6.02) | 2.51× (2.43–2.59) | 2.47× (2.40–2.55) | 1.16× (1.12–1.20) | 0.98× (0.91–1.04) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 879 | 4.4 | 0.59× (0.58–0.61) | 2.70× (2.65–2.74) | 6.39× (6.19–6.60) | 3.17× (3.11–3.22) | 5.86× (5.76–5.97) | 2.45× (2.41–2.48) | 2.41× (2.38–2.45) | 1.13× (1.10–1.16) | 0.95× (0.88–1.03) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.036 s | 546 | 6.7 | 3.21× (3.14–3.29) | 3.41× (3.32–3.50) | 4.70× (4.61–4.79) | 4.34× (4.24–4.45) | 4.94× (4.83–5.06) | 3.91× (3.80–4.02) | 3.07× (2.99–3.15) | 2.33× (2.29–2.37) | 2.33× (2.28–2.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.025 s | 787 | 8.7 | 2.48× (2.31–2.66) | 2.82× (2.64–3.02) | 4.51× (4.14–4.91) | 3.53× (3.27–3.81) | 5.08× (4.74–5.44) | 5.50× (5.15–5.88) | 4.32× (4.04–4.62) | 3.28× (3.07–3.50) | 3.28× (3.05–3.53) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.026 s | 766 | 16.9 | 2.71× (2.61–2.80) | 2.05× (1.96–2.14) | 3.46× (3.25–3.68) | 2.47× (2.35–2.59) | 4.50× (4.31–4.70) | 5.47× (5.24–5.71) | 4.30× (4.11–4.49) | 3.26× (3.12–3.40) | 3.26× (3.10–3.42) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.136 s | 59 | 60.1 | 1.54× (1.52–1.55) | 2.98× (2.92–3.05) | 2.81× (2.72–2.89) | 2.77× (2.72–2.81) | 3.14× (3.06–3.22) | 3.60× (3.52–3.68) | 3.45× (3.42–3.48) | 1.50× (1.49–1.51) | 1.51× (1.47–1.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.079 s | 101 | 64.5 | 1.50× (1.48–1.53) | 3.01× (2.66–3.42) | 3.00× (2.81–3.19) | 3.54× (3.44–3.64) | 3.33× (3.25–3.41) | 6.11× (5.92–6.31) | 5.86× (5.77–5.95) | 2.54× (2.50–2.58) | 2.56× (2.49–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.066 s | 121 | 89.9 | 1.74× (1.69–1.79) | 2.78× (2.58–2.99) | 2.85× (2.63–3.08) | 3.43× (3.13–3.77) | 3.62× (3.39–3.87) | 7.35× (7.04–7.68) | 7.05× (6.81–7.30) | 3.06× (2.95–3.17) | 3.08× (2.94–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.155 s | 62 | 57.1 | 1.57× (1.55–1.60) | 3.28× (3.22–3.34) | 2.89× (2.85–2.93) | 2.93× (2.87–3.00) | 3.41× (3.31–3.50) | 4.22× (4.17–4.28) | 4.26× (4.20–4.32) | 1.68× (1.67–1.70) | 1.71× (1.70–1.73) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.088 s | 108 | 62.0 | 1.44× (1.34–1.54) | 3.18× (2.86–3.54) | 2.85× (2.65–3.06) | 3.80× (3.51–4.11) | 3.41× (3.14–3.70) | 7.10× (6.61–7.62) | 7.16× (6.66–7.69) | 2.83× (2.64–3.03) | 2.88× (2.68–3.09) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.076 s | 126 | 90.6 | 1.89× (1.86–1.92) | 2.89× (2.72–3.07) | 3.00× (2.84–3.16) | 3.62× (3.50–3.76) | 3.57× (3.46–3.69) | 8.59× (8.40–8.78) | 8.66× (8.51–8.81) | 3.42× (3.36–3.48) | 3.48× (3.41–3.56) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 844 | 4.8 | 0.86× (0.84–0.89) | 3.45× (3.35–3.54) | 5.86× (5.71–6.02) | 3.57× (3.49–3.67) | 8.36× (8.16–8.56) | 2.80× (2.70–2.89) | 2.78× (2.70–2.85) | 1.32× (1.29–1.35) | 1.74× (1.69–1.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.016 s | 629 | 6.5 | 0.60× (0.59–0.62) | 2.63× (2.56–2.70) | 5.61× (5.36–5.88) | 2.74× (2.67–2.82) | 6.43× (6.21–6.67) | 2.13× (2.06–2.20) | 2.11× (2.05–2.18) | 1.00× (0.96–1.04) | 1.32× (1.29–1.36) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.016 s | 637 | 6.3 | 0.61× (0.60–0.62) | 2.63× (2.60–2.67) | 5.62× (5.44–5.79) | 2.76× (2.71–2.82) | 6.42× (6.30–6.54) | 2.12× (2.09–2.16) | 2.11× (2.08–2.13) | 1.00× (0.98–1.02) | 1.32× (1.30–1.34) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.073 s | 217 | 16.6 | 2.22× (2.16–2.28) | 4.23× (4.07–4.39) | 5.20× (5.06–5.35) | 5.15× (5.02–5.28) | 5.15× (5.03–5.28) | 5.44× (5.30–5.59) | 5.02× (4.88–5.16) | 1.74× (1.68–1.80) | 1.67× (1.63–1.71) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.049 s | 326 | 20.9 | 1.88× (1.73–2.03) | 3.57× (3.37–3.78) | 4.68× (4.36–5.02) | 5.13× (4.50–5.85) | 4.71× (4.54–4.89) | 7.99× (7.59–8.41) | 7.38× (7.00–7.77) | 2.55× (2.38–2.73) | 2.45× (2.31–2.60) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.044 s | 360 | 33.2 | 2.02× (1.94–2.10) | 3.11× (2.90–3.32) | 4.08× (3.78–4.41) | 4.20× (3.96–4.46) | 4.61× (4.45–4.77) | 8.78× (8.22–9.38) | 8.10× (7.61–8.63) | 2.80× (2.62–3.00) | 2.69× (2.53–2.86) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.36× (3.32–3.40) | 7.31× (7.08–7.54) | 8.34× (8.17–8.52) | 8.57× (8.37–8.77) | 8.03× (7.69–8.38) | 8.76× (8.52–9.01) | 8.09× (7.80–8.39) | 2.42× (2.40–2.45) | 2.32× (2.29–2.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.34× (3.28–3.39) | 7.09× (6.90–7.29) | 8.64× (8.16–9.15) | 8.62× (8.28–8.97) | 7.65× (7.31–8.00) | 8.10× (7.93–8.28) | 7.48× (7.25–7.72) | 2.24× (2.22–2.27) | 2.15× (2.10–2.20) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.57× (3.53–3.62) | 6.01× (5.76–6.26) | 7.36× (7.10–7.63) | 6.83× (6.66–7.00) | 6.39× (6.09–6.70) | 4.75× (4.59–4.92) | 4.39× (4.21–4.58) | 1.32× (1.29–1.34) | 1.26× (1.23–1.29) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.78× (0.75–0.81) | 3.01× (2.95–3.07) | 5.33× (5.23–5.44) | 3.58× (3.51–3.66) | 6.47× (6.34–6.60) | 2.79× (2.74–2.85) | 2.76× (2.71–2.82) | 1.34× (1.30–1.37) | 1.07× (1.04–1.09) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.62× (0.60–0.65) | 2.50× (2.44–2.56) | 5.72× (5.58–5.86) | 3.04× (2.97–3.11) | 5.36× (5.25–5.47) | 2.33× (2.26–2.39) | 2.30× (2.24–2.36) | 1.11× (1.08–1.15) | 0.89× (0.86–0.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.61× (0.60–0.62) | 2.81× (2.75–2.87) | 5.64× (5.55–5.74) | 2.97× (2.92–3.02) | 5.39× (5.28–5.49) | 2.29× (2.26–2.33) | 2.27× (2.23–2.30) | 1.10× (1.07–1.12) | 0.87× (0.86–0.89) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.10× (3.03–3.18) | 3.09× (3.01–3.17) | 4.35× (4.26–4.44) | 4.18× (4.08–4.28) | 4.75× (4.64–4.85) | 3.77× (3.67–3.87) | 2.97× (2.89–3.05) | 2.26× (2.22–2.30) | 2.18× (2.14–2.23) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.59× (2.48–2.71) | 2.57× (2.42–2.72) | 3.70× (3.51–3.91) | 3.32× (3.16–3.50) | 3.78× (3.59–3.98) | 2.91× (2.77–3.06) | 2.29× (2.18–2.41) | 1.75× (1.66–1.84) | 1.69× (1.60–1.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.69× (2.56–2.83) | 1.78× (1.72–1.84) | 2.58× (2.48–2.69) | 2.10× (2.00–2.21) | 2.36× (2.25–2.47) | 1.51× (1.45–1.58) | 1.19× (1.14–1.25) | 0.91× (0.87–0.95) | 0.87× (0.84–0.91) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.52–1.54) | 2.92× (2.86–2.98) | 2.74× (2.67–2.83) | 2.74× (2.70–2.79) | 3.11× (3.03–3.19) | 3.57× (3.49–3.65) | 3.42× (3.39–3.45) | 1.49× (1.48–1.50) | 1.47× (1.46–1.49) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.45–1.49) | 2.86× (2.71–3.03) | 2.72× (2.56–2.89) | 3.31× (3.23–3.39) | 2.96× (2.91–3.01) | 3.30× (3.20–3.39) | 3.16× (3.12–3.21) | 1.38× (1.36–1.40) | 1.36× (1.34–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.91× (1.88–1.94) | 2.99× (2.80–3.20) | 2.65× (2.43–2.87) | 3.31× (3.07–3.57) | 3.20× (2.98–3.44) | 2.38× (2.33–2.44) | 2.29× (2.26–2.32) | 1.00× (0.98–1.01) | 0.98× (0.97–1.00) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.55–1.59) | 3.21× (3.15–3.27) | 2.83× (2.79–2.88) | 2.91× (2.85–2.97) | 3.38× (3.28–3.47) | 4.18× (4.13–4.24) | 4.22× (4.16–4.28) | 1.68× (1.66–1.69) | 1.68× (1.67–1.69) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.44–1.53) | 3.13× (2.98–3.29) | 2.70× (2.58–2.83) | 3.61× (3.47–3.76) | 3.18× (3.03–3.35) | 3.82× (3.69–3.95) | 3.85× (3.71–3.99) | 1.53× (1.48–1.58) | 1.53× (1.48–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 2.02× (1.97–2.07) | 3.11× (2.94–3.29) | 2.71× (2.52–2.91) | 3.32× (3.21–3.43) | 3.22× (3.09–3.35) | 2.66× (2.59–2.73) | 2.68× (2.62–2.75) | 1.06× (1.04–1.09) | 1.07× (1.04–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.88× (0.85–0.91) | 2.85× (2.80–2.90) | 4.75× (4.63–4.87) | 3.22× (3.15–3.31) | 7.37× (7.19–7.55) | 2.55× (2.47–2.64) | 2.54× (2.48–2.59) | 1.28× (1.25–1.30) | 1.04× (1.00–1.07) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.64× (0.62–0.65) | 2.12× (2.05–2.19) | 4.57× (4.38–4.77) | 2.51× (2.45–2.58) | 5.64× (5.44–5.85) | 1.92× (1.86–1.98) | 1.91× (1.85–1.98) | 0.96× (0.93–1.00) | 0.78× (0.76–0.80) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.64× (0.63–0.65) | 2.47× (2.41–2.53) | 4.63× (4.55–4.71) | 2.59× (2.54–2.64) | 5.75× (5.65–5.85) | 1.96× (1.92–2.00) | 1.95× (1.93–1.96) | 0.98× (0.96–1.00) | 0.80× (0.78–0.81) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.18× (2.13–2.24) | 4.08× (3.95–4.22) | 5.03× (4.89–5.17) | 5.04× (4.92–5.17) | 5.05× (4.93–5.17) | 5.32× (5.19–5.47) | 4.91× (4.78–5.05) | 1.72× (1.66–1.78) | 1.60× (1.57–1.64) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.84–1.90) | 3.61× (3.43–3.81) | 4.34× (4.19–4.49) | 4.63× (4.44–4.83) | 4.16× (4.01–4.31) | 4.26× (4.17–4.36) | 3.93× (3.87–4.00) | 1.37× (1.34–1.41) | 1.28× (1.27–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.10× (2.02–2.19) | 3.22× (2.97–3.49) | 3.68× (3.40–3.98) | 3.74× (3.53–3.97) | 3.73× (3.56–3.91) | 2.60× (2.44–2.77) | 2.40× (2.27–2.54) | 0.84× (0.79–0.89) | 0.78× (0.74–0.83) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.27× (0.27–0.27) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.44× (11.41–11.47) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.35× (0.34–0.36) | 0.41× (0.34–0.50) | 0.74× (0.72–0.76) | 0.61× (0.59–0.63) | 5.83× (5.65–6.01) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.34–0.38) | 0.51× (0.43–0.59) | 0.64× (0.61–0.68) | 0.56× (0.53–0.59) | 3.72× (3.50–3.96) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.85) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.95–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.83× (4.81–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.56× (0.54–0.58) | 2.23× (2.23–2.24) | 0.88× (0.87–0.88) | 10.53× (10.51–10.55) | 0.86× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.68× (0.61–0.76) | 1.69× (1.65–1.73) | 0.85× (0.83–0.87) | 6.14× (6.00–6.29) | 0.50× (0.49–0.51) | 0.52× (0.51–0.54) | 0.57× (0.55–0.59) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.70–0.73) | 0.79× (0.74–0.84) | 1.26× (1.24–1.27) | 0.77× (0.76–0.79) | 3.75× (3.72–3.79) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 0.34× (0.33–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.74) | 5.14× (5.13–5.15) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 41 MB | 0.48× (0.47–0.50) | 0.35× (0.33–0.38) | 0.86× (0.84–0.88) | 0.68× (0.66–0.70) | 2.97× (2.91–3.03) | 0.19× (0.18–0.19) | 0.20× (0.19–0.20) | 0.30× (0.29–0.30) | 0.15× (0.15–0.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.66) | 0.47× (0.46–0.48) | 0.88× (0.86–0.90) | 0.83× (0.81–0.84) | 2.56× (2.52–2.61) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.83× (0.83–0.83) | 5.16× (5.15–5.18) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 45 MB | 0.45× (0.43–0.47) | 0.34× (0.31–0.38) | 0.79× (0.77–0.82) | 0.69× (0.67–0.71) | 2.72× (2.63–2.82) | 0.17× (0.17–0.18) | 0.18× (0.17–0.19) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 53 MB | 0.61× (0.60–0.63) | 0.48× (0.45–0.51) | 0.81× (0.80–0.83) | 0.81× (0.80–0.82) | 2.35× (2.31–2.39) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.28× (1.28–1.28) | 0.92× (0.92–0.92) | 6.40× (6.39–6.41) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.15–6.18) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.89× (0.89–0.90) | 6.15× (6.12–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.74) | 7.03× (7.00–7.06) | 0.43× (0.42–0.43) | 0.45× (0.44–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.50) | 0.40× (0.36–0.45) | 1.10× (1.06–1.14) | 0.75× (0.71–0.79) | 3.61× (3.50–3.73) | 0.22× (0.21–0.23) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.48–0.52) | 0.44× (0.40–0.49) | 0.90× (0.87–0.92) | 0.74× (0.70–0.77) | 2.33× (2.27–2.40) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 402 | 2.49 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 718 | 2.71 | 1.08× (1.07–1.10) | 88% | 1.05× (1.01–1.09) | 1.08× (1.06–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 827 | 4.61 | 1.84× (1.81–1.87) | 51% | 1.52× (1.45–1.59) | 1.96× (1.93–1.99) |

**Best:** mibz2 at 4 threads (827 MB/s); lbzip2 at 4 threads (140 MB/s); pbz2 at 4 threads (220 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 0.90, lbzip2 1t 0.05, lbzip2 2t 0.16, lbzip2 4t 0.31, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.33. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 9%, mibz2 4t 8%, lbzip2 2t 2%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 2%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.81 | 0.03 | 0.08 | 0.254 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3496 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m17s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.84 | 6.8% |
| MTF + RLE2 | 1.81 | 14.6% |
| T-vector build | 1.80 | 14.5% |
| walk (the one each build uses) | 7.47 | 60.4% |
| of which: segment assembly | 0.44 | 3.5% |
| RLE1 | 0.31 | 2.5% |
| CRC | 0.16 | 1.3% |
| **total** | 12.37 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.490 | 1.264 | (in its total) | 2.62× (2.56–2.67) |  |
| walk | 1.942 | 3.043 | (in its total) | 1.60× (1.56–1.64) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.120 | 0.145 | (in its total) | 1.20× (1.14–1.26) |  |
| inverse BWT, total | 2.553 | 4.450 | 2.582 | 1.77× (1.73–1.82) | 1.02× (1.01–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h16m ± 9m33s |
| 4 threads | 37m00s ± 5m12s |
| 4 threads, the sample's overlap gap as a fixed cost | 29m04s ± 4m10s |
| the scanner alone (its serial part) | 8m44s ± 0.00s |
| the workers alone, over 4 | 29m04s ± 4m10s |

At 4 threads the workers bound it. Per byte: the scanner 5.1 ns a byte of bz2, the workers 3.81 ns a byte of output at 4 threads (CPU, summed over them), 2.21 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 13 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores, reported clock 3496.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

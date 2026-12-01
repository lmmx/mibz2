# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1990/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`83507c5`](<https://github.com/lmmx/mibz2/commit/83507c52485d8be2b72612ea696f54d74192f9a3>) (2026-12-01).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46620836261>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.369 s | 568 | 6.5 | 3.38× (3.29–3.47) | 7.76× (7.56–7.97) | 8.07× (7.85–8.30) | 9.27× (8.92–9.63) | 8.00× (7.74–8.27) | 8.49× (8.19–8.80) | 7.93× (7.78–8.09) | 2.52× (2.43–2.61) | 2.75× (2.72–2.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.213 s | 986 | 7.2 | 3.42× (3.23–3.62) | 7.16× (6.81–7.53) | 8.15× (7.81–8.51) | 8.42× (8.09–8.77) | 7.40× (7.11–7.70) | 14.59× (13.80–15.43) | 13.64× (13.17–14.13) | 4.33× (4.11–4.57) | 4.73× (4.58–4.88) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.177 s | 1,184 | 11.4 | 3.43× (3.28–3.59) | 5.06× (4.89–5.24) | 6.52× (6.15–6.92) | 6.20× (5.96–6.45) | 6.07× (5.86–6.29) | 17.65× (17.10–18.20) | 16.49× (16.13–16.87) | 5.24× (5.09–5.39) | 5.71× (5.65–5.78) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,333 | 3.1 | 0.68× (0.67–0.70) | 4.09× (4.04–4.14) | 5.47× (5.40–5.54) | 4.27× (4.22–4.32) | 7.28× (7.16–7.40) | 3.17× (3.13–3.22) | 3.17× (3.13–3.22) | 1.15× (1.11–1.18) | 2.30× (2.06–2.56) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,136 | 3.7 | 0.54× (0.53–0.55) | 2.89× (2.82–2.95) | 5.78× (5.65–5.92) | 3.61× (3.52–3.70) | 6.11× (5.98–6.24) | 2.68× (2.62–2.74) | 2.68× (2.62–2.74) | 0.97× (0.93–1.00) | 1.94× (1.72–2.18) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,108 | 3.7 | 0.54× (0.53–0.55) | 2.84× (2.78–2.91) | 5.67× (5.53–5.82) | 3.55× (3.46–3.63) | 6.06× (5.94–6.19) | 2.62× (2.56–2.69) | 2.63× (2.56–2.69) | 0.95× (0.91–0.98) | 1.90× (1.70–2.12) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 829 | 4.8 | 3.03× (2.99–3.07) | 3.44× (3.39–3.49) | 4.30× (4.23–4.36) | 4.60× (4.54–4.66) | 5.02× (4.95–5.09) | 3.10× (3.05–3.15) | 2.54× (2.50–2.58) | 2.35× (2.33–2.37) | 3.43× (3.38–3.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,146 | 6.5 | 2.35× (2.24–2.47) | 2.94× (2.79–3.11) | 4.56× (4.23–4.92) | 3.67× (3.43–3.93) | 5.23× (4.96–5.53) | 4.22× (3.99–4.46) | 3.45× (3.27–3.65) | 3.20× (3.04–3.37) | 4.66× (4.42–4.92) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,029 | 12.1 | 1.98× (1.88–2.09) | 2.06× (1.91–2.22) | 3.26× (3.07–3.47) | 2.37× (2.20–2.54) | 4.22× (3.98–4.48) | 3.79× (3.56–4.04) | 3.10× (2.91–3.30) | 2.87× (2.70–3.05) | 4.19× (3.93–4.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 47.1 | 1.52× (1.52–1.53) | 2.92× (2.88–2.96) | 2.67× (2.63–2.71) | 2.76× (2.74–2.78) | 3.09× (3.06–3.12) | 3.30× (3.28–3.32) | 3.31× (3.28–3.33) | 1.38× (1.37–1.39) | 1.54× (1.52–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 52.5 | 1.43× (1.38–1.48) | 2.71× (2.58–2.84) | 2.65× (2.48–2.82) | 3.42× (3.28–3.57) | 3.19× (3.05–3.33) | 5.37× (5.14–5.62) | 5.38× (5.14–5.63) | 2.24× (2.14–2.35) | 2.50× (2.38–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 164 | 68.4 | 1.54× (1.51–1.56) | 2.51× (2.38–2.65) | 2.51× (2.42–2.60) | 3.09× (3.00–3.17) | 3.42× (3.36–3.48) | 6.89× (6.80–6.97) | 6.89× (6.79–7.00) | 2.87× (2.83–2.91) | 3.21× (3.15–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.5 | 1.67× (1.66–1.68) | 3.36× (3.30–3.42) | 2.93× (2.86–3.00) | 3.02× (3.00–3.04) | 3.43× (3.35–3.51) | 4.03× (3.99–4.06) | 4.24× (4.20–4.28) | 1.69× (1.64–1.74) | 1.98× (1.95–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 145 | 48.2 | 1.52× (1.48–1.55) | 3.11× (2.99–3.23) | 2.84× (2.75–2.93) | 3.90× (3.79–4.02) | 3.39× (3.30–3.49) | 6.63× (6.46–6.81) | 6.98× (6.80–7.17) | 2.78× (2.65–2.92) | 3.26× (3.16–3.36) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 176 | 64.6 | 1.63× (1.58–1.69) | 2.70× (2.49–2.94) | 2.71× (2.53–2.91) | 3.62× (3.37–3.87) | 3.33× (3.23–3.44) | 8.06× (7.82–8.31) | 8.48× (8.24–8.74) | 3.38× (3.20–3.57) | 3.96× (3.83–4.10) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,081 | 4.1 | 0.78× (0.75–0.81) | 4.32× (4.15–4.50) | 5.43× (5.22–5.65) | 3.86× (3.72–4.01) | 8.28× (7.92–8.65) | 2.85× (2.74–2.96) | 2.91× (2.79–3.02) | 1.19× (1.15–1.24) | 2.17× (2.09–2.26) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 820 | 5.5 | 0.53× (0.52–0.54) | 2.53× (2.48–2.58) | 5.07× (4.97–5.17) | 3.03× (2.97–3.09) | 6.45× (6.31–6.60) | 2.21× (2.17–2.25) | 2.26× (2.21–2.31) | 0.93× (0.91–0.94) | 1.69× (1.65–1.72) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 806 | 5.4 | 0.52× (0.52–0.53) | 2.50× (2.46–2.55) | 5.00× (4.91–5.10) | 3.00× (2.95–3.05) | 6.39× (6.23–6.55) | 2.18× (2.15–2.21) | 2.22× (2.18–2.27) | 0.91× (0.90–0.93) | 1.66× (1.64–1.69) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 322 | 11.9 | 2.28× (2.22–2.34) | 4.60× (4.47–4.74) | 5.18× (5.03–5.34) | 5.47× (5.31–5.63) | 5.56× (5.41–5.71) | 5.41× (5.27–5.55) | 5.28× (5.12–5.44) | 1.89× (1.82–1.96) | 2.24× (2.19–2.30) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 413 | 16.5 | 1.61× (1.45–1.78) | 3.35× (3.03–3.70) | 4.05× (3.66–4.47) | 4.42× (4.01–4.86) | 4.41× (4.02–4.84) | 6.77× (6.17–7.43) | 6.61× (6.00–7.28) | 2.36× (2.15–2.60) | 2.81× (2.56–3.08) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 479 | 25.9 | 1.70× (1.62–1.79) | 2.69× (2.59–2.79) | 3.78× (3.39–4.22) | 3.85× (3.71–4.00) | 4.25× (4.02–4.49) | 8.08× (7.84–8.33) | 7.89× (7.66–8.12) | 2.82× (2.73–2.92) | 3.35× (3.24–3.47) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.37× (3.28–3.46) | 7.71× (7.51–7.93) | 8.02× (7.80–8.25) | 9.23× (8.88–9.59) | 7.97× (7.71–8.24) | 8.45× (8.15–8.77) | 7.90× (7.75–8.06) | 2.51× (2.43–2.60) | 2.73× (2.70–2.76) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.20× (3.08–3.32) | 7.24× (6.95–7.54) | 7.54× (7.30–7.79) | 8.72× (8.55–8.89) | 7.29× (7.14–7.45) | 7.63× (7.32–7.95) | 7.13× (6.99–7.27) | 2.27× (2.19–2.35) | 2.46× (2.43–2.50) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.26× (3.15–3.36) | 5.37× (5.25–5.50) | 6.00× (5.73–6.28) | 6.55× (6.39–6.71) | 5.68× (5.53–5.83) | 4.80× (4.67–4.93) | 4.48× (4.39–4.58) | 1.43× (1.39–1.46) | 1.55× (1.52–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.45× (3.40–3.50) | 4.59× (4.54–4.65) | 3.93× (3.89–3.97) | 6.63× (6.52–6.74) | 2.95× (2.91–2.99) | 2.95× (2.91–2.99) | 1.13× (1.10–1.16) | 1.93× (1.90–1.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.56–0.59) | 2.72× (2.65–2.78) | 4.90× (4.77–5.03) | 3.28× (3.20–3.35) | 5.46× (5.34–5.57) | 2.43× (2.38–2.49) | 2.43× (2.38–2.49) | 0.93× (0.90–0.97) | 1.59× (1.55–1.63) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.98× (2.90–3.05) | 4.93× (4.84–5.03) | 3.28× (3.21–3.35) | 5.49× (5.39–5.60) | 2.43× (2.37–2.49) | 2.43× (2.38–2.49) | 0.93× (0.90–0.96) | 1.59× (1.55–1.63) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.89× (2.85–2.93) | 3.16× (3.12–3.20) | 3.77× (3.73–3.80) | 4.35× (4.29–4.41) | 4.75× (4.68–4.81) | 2.96× (2.91–3.00) | 2.43× (2.40–2.47) | 2.26× (2.24–2.28) | 2.94× (2.91–2.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.33–2.43) | 2.55× (2.49–2.61) | 3.48× (3.41–3.54) | 3.44× (3.37–3.51) | 3.72× (3.64–3.81) | 2.22× (2.17–2.27) | 1.83× (1.79–1.87) | 1.70× (1.66–1.73) | 2.21× (2.17–2.25) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.00–2.27) | 1.79× (1.68–1.91) | 2.35× (2.20–2.50) | 2.13× (1.99–2.29) | 2.21× (2.07–2.35) | 1.14× (1.06–1.22) | 0.93× (0.87–1.00) | 0.87× (0.81–0.93) | 1.13× (1.06–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.51–1.52) | 2.84× (2.82–2.86) | 2.61× (2.57–2.65) | 2.73× (2.71–2.75) | 3.05× (3.03–3.08) | 3.27× (3.25–3.29) | 3.27× (3.24–3.30) | 1.37× (1.36–1.38) | 1.51× (1.49–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.41–1.44) | 2.71× (2.68–2.74) | 2.41× (2.37–2.46) | 3.27× (3.21–3.34) | 2.82× (2.79–2.85) | 2.94× (2.91–2.96) | 2.94× (2.91–2.96) | 1.23× (1.22–1.25) | 1.35× (1.33–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.65× (1.61–1.69) | 2.66× (2.49–2.84) | 2.20× (2.12–2.28) | 3.00× (2.94–3.07) | 2.90× (2.79–3.00) | 2.26× (2.22–2.29) | 2.26× (2.23–2.30) | 0.95× (0.93–0.96) | 1.04× (1.02–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.66× (1.65–1.67) | 3.28× (3.22–3.33) | 2.85× (2.79–2.90) | 2.99× (2.97–3.01) | 3.39× (3.32–3.47) | 3.98× (3.95–4.01) | 4.19× (4.16–4.22) | 1.68× (1.63–1.73) | 1.91× (1.89–1.93) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.53–1.56) | 3.09× (3.03–3.15) | 2.63× (2.59–2.67) | 3.65× (3.58–3.72) | 3.05× (3.02–3.09) | 3.54× (3.50–3.58) | 3.73× (3.69–3.77) | 1.49× (1.45–1.54) | 1.70× (1.68–1.72) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.75–1.85) | 2.99× (2.72–3.27) | 2.37× (2.20–2.55) | 3.43× (3.16–3.72) | 3.04× (2.94–3.15) | 2.62× (2.58–2.65) | 2.75× (2.72–2.79) | 1.10× (1.06–1.15) | 1.26× (1.23–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.79–0.84) | 3.02× (2.96–3.09) | 4.17× (4.06–4.28) | 3.43× (3.32–3.54) | 7.19× (6.91–7.47) | 2.57× (2.49–2.66) | 2.62× (2.53–2.71) | 1.16× (1.12–1.21) | 1.66× (1.61–1.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.23× (2.19–2.26) | 3.97× (3.85–4.08) | 2.69× (2.64–2.74) | 5.49× (5.37–5.61) | 1.95× (1.92–1.99) | 1.99× (1.95–2.03) | 0.88× (0.87–0.90) | 1.26× (1.24–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.47× (2.43–2.52) | 3.97× (3.88–4.06) | 2.74× (2.70–2.79) | 5.60× (5.47–5.74) | 1.98× (1.96–2.01) | 2.02× (1.98–2.06) | 0.90× (0.88–0.91) | 1.28× (1.26–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.23× (2.18–2.29) | 4.41× (4.29–4.53) | 4.93× (4.77–5.08) | 5.32× (5.17–5.48) | 5.41× (5.26–5.55) | 5.26× (5.13–5.39) | 5.13× (4.98–5.29) | 1.86× (1.79–1.93) | 2.04× (1.99–2.10) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.73× (1.70–1.75) | 3.44× (3.30–3.58) | 3.79× (3.69–3.90) | 4.40× (4.33–4.47) | 4.04× (3.97–4.10) | 3.81× (3.72–3.89) | 3.72× (3.63–3.81) | 1.35× (1.32–1.37) | 1.48× (1.46–1.50) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.77× (1.71–1.84) | 2.74× (2.61–2.89) | 3.34× (2.92–3.82) | 3.47× (3.33–3.62) | 3.30× (3.06–3.57) | 2.42× (2.39–2.45) | 2.36× (2.33–2.40) | 0.86× (0.83–0.88) | 0.94× (0.93–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.32–0.36) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.42× (11.38–11.45) | 0.28× (0.27–0.28) | 0.29× (0.28–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.46× (0.38–0.55) | 0.70× (0.68–0.73) | 0.60× (0.58–0.61) | 5.61× (5.46–5.77) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.34–0.38) | 0.54× (0.46–0.63) | 0.64× (0.61–0.67) | 0.57× (0.54–0.59) | 3.72× (3.56–3.89) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.84–4.85) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.94× (1.94–1.95) | 0.93× (0.92–0.93) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.59) | 2.23× (2.22–2.24) | 0.88× (0.88–0.89) | 10.55× (10.50–10.59) | 0.87× (0.87–0.87) | 0.90× (0.89–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.74) | 0.63× (0.58–0.68) | 1.69× (1.65–1.74) | 0.85× (0.83–0.87) | 6.14× (5.98–6.30) | 0.50× (0.49–0.52) | 0.52× (0.51–0.54) | 0.57× (0.55–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.66–0.72) | 0.72× (0.68–0.77) | 1.22× (1.17–1.27) | 0.75× (0.71–0.79) | 3.56× (3.41–3.72) | 0.28× (0.27–0.30) | 0.29× (0.28–0.30) | 0.32× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.13× (5.12–5.15) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.48–0.51) | 0.42× (0.41–0.43) | 0.90× (0.87–0.92) | 0.73× (0.71–0.75) | 3.11× (3.03–3.20) | 0.20× (0.19–0.20) | 0.21× (0.20–0.22) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.62–0.65) | 0.46× (0.45–0.47) | 0.87× (0.86–0.88) | 0.82× (0.80–0.84) | 2.53× (2.50–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.18× (5.17–5.19) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.47× (0.45–0.50) | 0.37× (0.34–0.41) | 0.85× (0.81–0.89) | 0.71× (0.68–0.74) | 2.91× (2.78–3.04) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.31) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.61) | 0.47× (0.45–0.50) | 0.81× (0.80–0.81) | 0.82× (0.79–0.84) | 2.31× (2.30–2.33) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.39× (6.38–6.40) | 0.42× (0.42–0.42) | 0.44× (0.43–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.17× (6.15–6.18) | 0.40× (0.40–0.41) | 0.43× (0.42–0.44) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.86× (1.85–1.87) | 0.89× (0.89–0.90) | 6.16× (6.13–6.19) | 0.40× (0.40–0.41) | 0.43× (0.41–0.44) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.04× (7.01–7.06) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.47–0.51) | 0.46× (0.44–0.48) | 1.11× (1.08–1.14) | 0.74× (0.70–0.77) | 3.65× (3.52–3.78) | 0.22× (0.22–0.23) | 0.24× (0.23–0.25) | 0.35× (0.34–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.50× (0.48–0.51) | 0.43× (0.40–0.46) | 0.87× (0.85–0.90) | 0.69× (0.67–0.72) | 2.27× (2.21–2.33) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 568 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 986 | 1.94 | 1.11× (1.09–1.12) | 86% | 1.04× (0.99–1.10) | 1.05× (1.02–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,184 | 3.08 | 1.76× (1.72–1.80) | 52% | 1.23× (1.18–1.28) | 1.71× (1.65–1.77) |

**Best:** mibz2 at 4 threads (1,184 MB/s); lbzip2 at 4 threads (235 MB/s); pbz2 at 4 threads (350 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.01, lbzip2 1t 0.07, lbzip2 2t 0.24, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.39, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.52 | 0.02 | 0.07 | 0.177 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.57 | 19.2% |
| T-vector build | 1.49 | 18.1% |
| walk (the one each build uses) | 4.04 | 49.3% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.19 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.390 | 1.069 | (in its total) | 2.74× (2.73–2.74) |  |
| walk | 1.065 | 2.050 | (in its total) | 1.92× (1.91–1.93) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.037 | 0.042 | (in its total) | 1.12× (1.09–1.15) |  |
| inverse BWT, total | 1.493 | 3.160 | 1.878 | 2.11× (2.10–2.13) | 1.26× (1.25–1.26) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m41s ± 6m30s |
| 4 threads | 25m50s ± 3m39s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m46s ± 2m42s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 18m46s ± 2m42s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.46 ns a byte of output at 4 threads (CPU, summed over them), 1.52 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

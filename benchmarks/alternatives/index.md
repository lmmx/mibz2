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

The latest record: [`b9ea8b2`](<https://github.com/lmmx/mibz2/commit/b9ea8b2033bc618044b1076fa0706d73ed959e46>) (2026-12-21).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50723127896>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.275 s | 764 | 3.4 | 4.40× (4.39–4.41) | 10.06× (10.03–10.09) | 10.39× (10.36–10.43) | 11.89× (11.84–11.94) | 10.45× (10.40–10.49) | 10.93× (10.89–10.98) | 10.52× (10.48–10.56) | 3.28× (3.26–3.30) | 3.67× (3.65–3.69) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.221 s | 949 | 5.0 | 3.17× (3.01–3.33) | 6.60× (6.33–6.88) | 7.59× (7.25–7.94) | 7.89× (7.47–8.33) | 6.97× (6.62–7.32) | 13.60× (12.94–14.29) | 13.08× (12.45–13.75) | 4.08× (3.88–4.29) | 4.56× (4.34–4.79) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.117 s | 1,792 | 4.9 | 4.88× (4.77–4.99) | 7.31× (7.23–7.39) | 8.88× (8.75–9.00) | 8.82× (8.71–8.92) | 8.79× (8.56–9.03) | 25.79× (25.52–26.06) | 24.81× (24.58–25.05) | 7.74× (7.66–7.81) | 8.65× (8.58–8.72) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,375 | 2.1 | 0.70× (0.69–0.71) | 4.23× (4.17–4.29) | 5.65× (5.57–5.72) | 4.39× (4.34–4.44) | 7.63× (7.47–7.79) | 3.28× (3.24–3.32) | 3.28× (3.24–3.32) | 1.17× (1.15–1.19) | 2.31× (2.09–2.55) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,159 | 2.6 | 0.55× (0.54–0.56) | 2.95× (2.88–3.03) | 5.91× (5.77–6.05) | 3.69× (3.61–3.78) | 6.25× (6.11–6.40) | 2.74× (2.67–2.80) | 2.74× (2.67–2.80) | 0.98× (0.96–1.00) | 1.93× (1.73–2.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,105 | 2.6 | 0.53× (0.52–0.54) | 2.84× (2.79–2.89) | 5.67× (5.57–5.77) | 3.53× (3.47–3.59) | 6.03× (5.95–6.12) | 2.62× (2.58–2.67) | 2.62× (2.58–2.67) | 0.94× (0.92–0.96) | 1.85× (1.69–2.02) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 841 | 3.3 | 3.08× (3.06–3.10) | 3.50× (3.48–3.51) | 4.33× (4.22–4.45) | 4.65× (4.63–4.67) | 5.11× (5.05–5.17) | 3.15× (3.13–3.16) | 2.59× (2.57–2.60) | 2.36× (2.35–2.38) | 3.49× (3.47–3.50) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,217 | 4.3 | 2.39× (2.25–2.55) | 3.13× (2.90–3.39) | 4.47× (4.23–4.72) | 3.88× (3.63–4.14) | 5.64× (5.21–6.10) | 4.40× (4.14–4.67) | 3.62× (3.40–3.85) | 3.30× (3.11–3.51) | 4.87× (4.59–5.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,034 | 8.4 | 1.93× (1.82–2.05) | 1.96× (1.75–2.20) | 3.14× (2.87–3.44) | 2.28× (2.14–2.43) | 4.34× (4.13–4.56) | 3.83× (3.63–4.03) | 3.14× (2.99–3.31) | 2.87× (2.73–3.03) | 4.24× (4.03–4.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.097 s | 82 | 32.0 | 1.55× (1.53–1.57) | 2.97× (2.92–3.03) | 2.70× (2.67–2.72) | 2.84× (2.81–2.86) | 3.15× (3.12–3.19) | 3.37× (3.33–3.40) | 3.55× (3.52–3.59) | 1.40× (1.38–1.41) | 1.56× (1.53–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 134 | 35.4 | 1.45× (1.35–1.54) | 2.77× (2.49–3.09) | 2.55× (2.37–2.74) | 3.46× (3.26–3.67) | 3.15× (2.97–3.34) | 5.32× (5.00–5.65) | 5.61× (5.29–5.96) | 2.21× (2.08–2.34) | 2.47× (2.34–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 173 | 46.3 | 1.59× (1.56–1.61) | 2.50× (2.42–2.58) | 2.50× (2.42–2.58) | 3.15× (3.08–3.22) | 3.49× (3.37–3.60) | 7.10× (6.96–7.24) | 7.50× (7.35–7.64) | 2.95× (2.90–3.00) | 3.30× (3.24–3.36) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.107 s | 90 | 29.4 | 1.69× (1.68–1.70) | 3.39× (3.36–3.42) | 2.96× (2.93–3.00) | 3.09× (3.08–3.11) | 3.46× (3.45–3.47) | 4.10× (4.09–4.11) | 4.55× (4.53–4.56) | 1.66× (1.65–1.67) | 1.99× (1.98–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.064 s | 149 | 32.5 | 1.54× (1.47–1.61) | 3.14× (2.99–3.30) | 2.87× (2.74–3.00) | 3.97× (3.81–4.13) | 3.47× (3.32–3.62) | 6.77× (6.48–7.06) | 7.51× (7.19–7.84) | 2.74× (2.63–2.86) | 3.29× (3.15–3.43) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 182 | 44.4 | 1.68× (1.61–1.75) | 2.65× (2.55–2.76) | 2.67× (2.55–2.78) | 3.59× (3.49–3.70) | 3.39× (3.29–3.50) | 8.28× (8.09–8.48) | 9.19× (8.97–9.42) | 3.36× (3.27–3.44) | 4.02× (3.93–4.12) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,099 | 2.8 | 0.81× (0.80–0.81) | 4.49× (4.47–4.51) | 5.65× (5.62–5.67) | 4.00× (3.97–4.02) | 8.71× (8.59–8.84) | 2.96× (2.94–2.98) | 3.01× (3.00–3.02) | 1.22× (1.20–1.23) | 2.26× (2.25–2.27) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 830 | 3.8 | 0.53× (0.53–0.54) | 2.57× (2.53–2.62) | 5.17× (5.08–5.26) | 3.06× (3.01–3.11) | 6.57× (6.41–6.72) | 2.25× (2.21–2.29) | 2.29× (2.25–2.33) | 0.93× (0.91–0.95) | 1.72× (1.69–1.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 800 | 3.8 | 0.52× (0.51–0.53) | 2.47× (2.44–2.51) | 4.95× (4.88–5.03) | 2.95× (2.91–3.00) | 6.30× (6.20–6.40) | 2.16× (2.12–2.19) | 2.20× (2.16–2.23) | 0.89× (0.87–0.91) | 1.64× (1.62–1.67) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.047 s | 335 | 8.0 | 2.33× (2.28–2.39) | 4.67× (4.55–4.78) | 5.29× (5.16–5.42) | 5.62× (5.49–5.76) | 5.74× (5.59–5.88) | 5.54× (5.40–5.67) | 5.65× (5.52–5.79) | 1.91× (1.86–1.96) | 2.33× (2.27–2.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 458 | 10.9 | 1.77× (1.64–1.92) | 3.58× (3.35–3.83) | 4.26× (4.06–4.47) | 4.76× (4.52–5.01) | 4.88× (4.63–5.14) | 7.45× (7.09–7.83) | 7.61× (7.22–8.02) | 2.57× (2.44–2.70) | 3.13× (2.98–3.29) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 482 | 17.6 | 1.64× (1.56–1.72) | 2.61× (2.49–2.73) | 3.43× (3.26–3.60) | 3.87× (3.74–4.00) | 4.16× (4.03–4.29) | 8.16× (7.91–8.43) | 8.34× (8.08–8.60) | 2.81× (2.72–2.90) | 3.43× (3.32–3.54) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.38× (4.37–4.39) | 9.99× (9.96–10.02) | 10.32× (10.29–10.36) | 11.82× (11.78–11.87) | 10.38× (10.34–10.43) | 10.87× (10.82–10.91) | 10.46× (10.42–10.49) | 3.27× (3.25–3.28) | 3.63× (3.61–3.65) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.00× (2.91–3.10) | 6.82× (6.58–7.07) | 7.10× (6.87–7.33) | 8.29× (8.02–8.56) | 6.98× (6.76–7.20) | 7.24× (7.01–7.47) | 6.97× (6.75–7.19) | 2.17× (2.11–2.25) | 2.42× (2.34–2.50) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.94× (4.81–5.07) | 8.44× (8.35–8.53) | 8.96× (8.89–9.04) | 10.16× (10.08–10.23) | 8.85× (8.72–8.98) | 7.63× (7.58–7.68) | 7.34× (7.30–7.39) | 2.29× (2.28–2.31) | 2.55× (2.53–2.57) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.72–0.74) | 3.53× (3.48–3.58) | 4.73× (4.64–4.82) | 4.03× (3.98–4.07) | 6.91× (6.77–7.06) | 3.03× (2.99–3.07) | 3.03× (3.00–3.07) | 1.15× (1.14–1.17) | 1.98× (1.96–2.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.60) | 2.77× (2.70–2.83) | 4.92× (4.84–5.00) | 3.33× (3.27–3.40) | 5.55× (5.43–5.68) | 2.47× (2.42–2.53) | 2.47× (2.42–2.53) | 0.94× (0.92–0.96) | 1.62× (1.58–1.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.96× (2.91–3.00) | 4.89× (4.80–4.97) | 3.27× (3.22–3.31) | 5.47× (5.40–5.55) | 2.43× (2.39–2.47) | 2.43× (2.39–2.47) | 0.92× (0.91–0.94) | 1.59× (1.57–1.61) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.93× (2.91–2.95) | 3.20× (3.19–3.21) | 3.77× (3.75–3.79) | 4.40× (4.38–4.42) | 4.83× (4.77–4.88) | 3.00× (2.98–3.01) | 2.47× (2.46–2.49) | 2.27× (2.25–2.28) | 2.97× (2.95–2.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.45× (2.43–2.48) | 2.70× (2.64–2.76) | 3.56× (3.53–3.59) | 3.58× (3.55–3.62) | 4.01× (3.83–4.20) | 2.32× (2.29–2.34) | 1.91× (1.89–1.94) | 1.75× (1.73–1.77) | 2.30× (2.27–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.11–2.28) | 1.90× (1.81–1.99) | 2.43× (2.31–2.56) | 2.25× (2.13–2.38) | 2.34× (2.22–2.46) | 1.20× (1.14–1.25) | 0.99× (0.94–1.04) | 0.91× (0.86–0.95) | 1.19× (1.13–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.54× (1.53–1.56) | 2.90× (2.87–2.92) | 2.64× (2.61–2.66) | 2.81× (2.79–2.84) | 3.13× (3.10–3.15) | 3.34× (3.30–3.37) | 3.52× (3.49–3.55) | 1.40× (1.38–1.41) | 1.54× (1.53–1.56) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.38–1.49) | 2.72× (2.62–2.83) | 2.41× (2.32–2.51) | 3.29× (3.16–3.42) | 2.83× (2.72–2.94) | 2.96× (2.84–3.08) | 3.13× (3.01–3.25) | 1.24× (1.19–1.29) | 1.37× (1.32–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.70× (1.65–1.76) | 2.62× (2.57–2.68) | 2.24× (2.20–2.27) | 3.06× (3.00–3.11) | 2.88× (2.83–2.94) | 2.32× (2.29–2.35) | 2.45× (2.41–2.49) | 0.97× (0.95–0.99) | 1.07× (1.05–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.68× (1.67–1.69) | 3.31× (3.30–3.33) | 2.89× (2.84–2.93) | 3.06× (3.05–3.07) | 3.42× (3.41–3.43) | 4.05× (4.04–4.06) | 4.49× (4.47–4.51) | 1.65× (1.64–1.66) | 1.91× (1.91–1.92) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.50–1.59) | 3.09× (2.99–3.19) | 2.63× (2.55–2.72) | 3.71× (3.62–3.81) | 3.09× (2.99–3.19) | 3.59× (3.48–3.71) | 3.98× (3.86–4.11) | 1.46× (1.42–1.51) | 1.70× (1.64–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.78–1.89) | 2.92× (2.88–2.97) | 2.33× (2.28–2.37) | 3.31× (3.23–3.39) | 3.02× (2.96–3.08) | 2.68× (2.64–2.73) | 2.98× (2.93–3.02) | 1.09× (1.08–1.11) | 1.27× (1.25–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.83–0.84) | 3.05× (3.03–3.08) | 4.22× (4.19–4.25) | 3.52× (3.50–3.53) | 7.48× (7.36–7.59) | 2.64× (2.63–2.65) | 2.69× (2.67–2.70) | 1.18× (1.17–1.20) | 1.71× (1.69–1.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.57–0.60) | 2.25× (2.22–2.29) | 3.94× (3.87–4.01) | 2.73× (2.69–2.77) | 5.61× (5.48–5.73) | 1.99× (1.96–2.02) | 2.02× (1.99–2.05) | 0.89× (0.87–0.91) | 1.28× (1.26–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.55–0.56) | 2.41× (2.38–2.45) | 3.90× (3.84–3.96) | 2.71× (2.68–2.75) | 5.54× (5.46–5.62) | 1.96× (1.94–1.99) | 2.00× (1.97–2.03) | 0.88× (0.86–0.90) | 1.27× (1.25–1.29) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.23–2.34) | 4.51× (4.41–4.62) | 5.00× (4.88–5.12) | 5.47× (5.34–5.60) | 5.58× (5.44–5.71) | 5.38× (5.26–5.51) | 5.50× (5.38–5.62) | 1.88× (1.83–1.92) | 2.09× (2.04–2.14) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.81× (1.79–1.84) | 3.57× (3.51–3.63) | 3.94× (3.88–3.99) | 4.68× (4.62–4.76) | 4.29× (4.23–4.35) | 4.04× (3.98–4.10) | 4.13× (4.07–4.19) | 1.41× (1.39–1.43) | 1.57× (1.55–1.59) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.79× (1.76–1.83) | 2.70× (2.66–2.74) | 3.02× (2.96–3.07) | 3.44× (3.36–3.53) | 3.23× (3.18–3.28) | 2.49× (2.45–2.54) | 2.55× (2.50–2.59) | 0.87× (0.85–0.88) | 0.97× (0.95–0.99) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.56× (0.54–0.59) | 1.69× (1.68–1.70) | 1.37× (1.35–1.38) | 19.06× (18.95–19.16) | 0.47× (0.47–0.48) | 0.49× (0.48–0.50) | 0.74× (0.73–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.37) | 0.45× (0.40–0.51) | 0.73× (0.70–0.76) | 0.62× (0.60–0.64) | 5.81× (5.60–6.03) | 0.14× (0.14–0.15) | 0.15× (0.14–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.83–0.86) | 1.40× (1.09–1.82) | 1.49× (1.47–1.51) | 1.33× (1.30–1.35) | 8.76× (8.66–8.85) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.93× (0.92–0.93) | 4.78× (4.77–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.93) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.57× (0.56–0.57) | 2.18× (2.17–2.18) | 0.86× (0.85–0.88) | 10.28× (10.24–10.32) | 0.86× (0.86–0.87) | 0.88× (0.88–0.89) | 0.95× (0.94–0.96) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.68–0.71) | 0.65× (0.59–0.72) | 1.61× (1.57–1.65) | 0.83× (0.81–0.85) | 5.86× (5.72–6.00) | 0.49× (0.48–0.50) | 0.50× (0.49–0.51) | 0.54× (0.53–0.55) | 0.27× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.66× (0.62–0.71) | 0.75× (0.70–0.80) | 1.20× (1.14–1.25) | 0.75× (0.71–0.79) | 3.54× (3.36–3.73) | 0.29× (0.27–0.30) | 0.29× (0.28–0.31) | 0.31× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.18–1.19) | 0.76× (0.75–0.76) | 5.26× (5.25–5.27) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.53) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.43× (0.40–0.46) | 0.99× (0.97–1.00) | 0.81× (0.80–0.82) | 3.42× (3.38–3.47) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.69–0.75) | 0.51× (0.49–0.52) | 0.96× (0.94–0.99) | 0.90× (0.86–0.94) | 2.81× (2.74–2.89) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.87) | 5.33× (5.31–5.35) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.53× (0.53–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.52× (0.51–0.53) | 0.42× (0.41–0.43) | 0.91× (0.90–0.93) | 0.77× (0.75–0.79) | 3.15× (3.09–3.21) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.31× (0.30–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.65–0.66) | 0.50× (0.47–0.53) | 0.85× (0.85–0.86) | 0.87× (0.85–0.89) | 2.47× (2.46–2.49) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.27× (0.26–0.29) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.32× (6.30–6.35) | 0.43× (0.42–0.43) | 0.44× (0.43–0.44) | 1.08× (1.07–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.24) | 1.84× (1.83–1.85) | 0.91× (0.90–0.91) | 6.13× (6.10–6.16) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.89× (0.89–0.90) | 6.05× (6.03–6.08) | 0.41× (0.40–0.41) | 0.42× (0.41–0.42) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.73× (0.73–0.74) | 7.02× (7.01–7.03) | 0.45× (0.44–0.45) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.50–0.56) | 0.48× (0.43–0.53) | 1.17× (1.12–1.23) | 0.82× (0.76–0.88) | 3.92× (3.72–4.12) | 0.25× (0.24–0.26) | 0.25× (0.24–0.27) | 0.38× (0.36–0.40) | 0.19× (0.18–0.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.53× (0.50–0.55) | 0.46× (0.43–0.49) | 0.93× (0.91–0.96) | 0.77× (0.74–0.80) | 2.42× (2.35–2.48) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 764 | 1.32 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 949 | 1.93 | 1.50× (1.45–1.55) | 62% | 1.02× (1.02–1.03) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,792 | 1.88 | 1.42× (1.41–1.44) | 59% | 1.20× (1.19–1.21) | 1.61× (1.57–1.64) |

**Best:** mibz2 at 4 threads (1,792 MB/s); lbzip2 at 4 threads (246 MB/s); pbz2 at 4 threads (368 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.15, lbzip2 1t 0.06, lbzip2 2t 0.24, lbzip2 4t 0.45, pbz2 1t 0.00, pbz2 2t 0.40, pbz2 4t 0.51. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.27 | 0.01 | 0.07 | 0.117 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 49.0s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.50 | 8.8% |
| MTF + RLE2 | 1.02 | 18.1% |
| T-vector build | 1.04 | 18.4% |
| walk (the one each build uses) | 2.85 | 50.3% |
| of which: segment assembly | 0.10 | 1.7% |
| RLE1 | 0.07 | 1.3% |
| CRC | 0.18 | 3.2% |
| **total** | 5.67 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.389 | 1.059 | (in its total) | 2.72× (2.72–2.72) |  |
| walk | 1.050 | 2.051 | (in its total) | 1.95× (1.94–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.036 | 0.041 | (in its total) | 1.14× (1.13–1.15) |  |
| inverse BWT, total | 1.475 | 3.152 | 1.882 | 2.13× (2.13–2.14) | 1.27× (1.27–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 40m00s ± 4m47s |
| 4 threads | 16m57s ± 2m23s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m47s ± 1m25s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 9m47s ± 1m25s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.28 ns a byte of output at 4 threads (CPU, summed over them), 1.12 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

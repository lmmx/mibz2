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

The latest record: [`f34fc79`](<https://github.com/lmmx/mibz2/commit/f34fc79cc0101eb4823f25d2fc64525e1f526bcd>) (2026-11-28).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46196061742>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.478 s | 438 | 7.4 | 3.17× (3.15–3.18) | 7.19× (7.16–7.22) | 7.32× (7.30–7.35) | 8.03× (8.00–8.05) | 7.24× (7.21–7.26) | 7.88× (7.86–7.91) | 7.25× (7.23–7.28) | 2.32× (2.31–2.33) | 2.71× (2.71–2.72) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.279 s | 753 | 8.0 | 3.01× (2.85–3.18) | 6.39× (6.00–6.81) | 7.20× (6.77–7.67) | 7.25× (6.83–7.71) | 6.56× (6.15–6.99) | 13.28× (12.53–14.07) | 12.22× (11.53–12.95) | 3.90× (3.69–4.13) | 4.57× (4.31–4.84) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.221 s | 950 | 12.6 | 3.14× (3.11–3.16) | 4.77× (4.69–4.85) | 5.90× (5.85–5.96) | 5.41× (5.34–5.48) | 5.46× (5.39–5.52) | 17.05× (16.83–17.27) | 15.69× (15.50–15.88) | 5.01× (4.95–5.07) | 5.86× (5.81–5.92) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,108 | 3.2 | 0.67× (0.67–0.68) | 4.07× (3.90–4.24) | 5.01× (4.98–5.04) | 4.00× (3.98–4.02) | 7.03× (6.96–7.10) | 3.37× (3.34–3.39) | 3.00× (2.98–3.02) | 1.12× (1.11–1.14) | 1.71× (1.69–1.72) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 939 | 3.9 | 0.55× (0.54–0.56) | 2.87× (2.83–2.92) | 5.72× (5.61–5.84) | 3.41× (3.35–3.47) | 5.88× (5.80–5.96) | 2.84× (2.79–2.88) | 2.53× (2.49–2.57) | 0.95× (0.93–0.96) | 1.44× (1.42–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 907 | 4.0 | 0.54× (0.53–0.55) | 2.81× (2.78–2.84) | 5.57× (5.43–5.71) | 3.32× (3.29–3.35) | 5.78× (5.71–5.84) | 2.76× (2.73–2.79) | 2.46× (2.44–2.49) | 0.92× (0.91–0.94) | 1.40× (1.39–1.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 651 | 5.3 | 2.96× (2.93–2.98) | 3.39× (3.38–3.40) | 4.25× (4.14–4.37) | 4.28× (4.27–4.29) | 4.68× (4.65–4.70) | 2.85× (2.84–2.86) | 2.35× (2.35–2.36) | 2.24× (2.22–2.25) | 3.38× (3.37–3.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 952 | 6.8 | 2.38× (2.17–2.61) | 2.91× (2.68–3.15) | 4.34× (3.92–4.81) | 3.58× (3.32–3.87) | 5.10× (4.71–5.52) | 4.04× (3.73–4.38) | 3.33× (3.08–3.61) | 3.17× (2.92–3.44) | 4.78× (4.42–5.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 871 | 13.3 | 2.04× (1.98–2.10) | 2.21× (2.06–2.38) | 3.22× (3.11–3.32) | 2.39× (2.30–2.48) | 4.41× (4.21–4.61) | 3.79× (3.68–3.90) | 3.12× (3.04–3.22) | 2.97× (2.89–3.05) | 4.48× (4.36–4.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.122 s | 66 | 50.1 | 1.45× (1.44–1.45) | 2.89× (2.86–2.92) | 2.57× (2.56–2.58) | 2.66× (2.65–2.67) | 3.07× (3.06–3.08) | 3.36× (3.35–3.38) | 3.34× (3.33–3.35) | 1.30× (1.30–1.31) | 1.50× (1.50–1.50) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.073 s | 109 | 55.8 | 1.36× (1.27–1.46) | 2.65× (2.49–2.82) | 2.51× (2.36–2.67) | 3.28× (3.09–3.49) | 3.12× (2.94–3.31) | 5.40× (5.09–5.73) | 5.36× (5.05–5.69) | 2.10× (1.98–2.22) | 2.41× (2.27–2.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.062 s | 129 | 77.8 | 1.43× (1.39–1.48) | 2.27× (2.18–2.36) | 2.20× (2.12–2.28) | 2.79× (2.71–2.87) | 3.07× (3.00–3.14) | 6.54× (6.40–6.69) | 6.49× (6.35–6.64) | 2.54× (2.48–2.60) | 2.92× (2.85–2.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.135 s | 71 | 46.0 | 1.57× (1.56–1.57) | 3.26× (3.25–3.27) | 2.73× (2.70–2.76) | 2.84× (2.83–2.85) | 3.33× (3.31–3.35) | 3.89× (3.87–3.91) | 4.11× (4.09–4.13) | 1.50× (1.49–1.51) | 1.82× (1.80–1.84) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.082 s | 116 | 52.2 | 1.38× (1.32–1.45) | 2.89× (2.75–3.05) | 2.62× (2.46–2.79) | 3.62× (3.41–3.85) | 3.24× (3.11–3.39) | 6.26× (6.00–6.54) | 6.62× (6.33–6.92) | 2.42× (2.32–2.52) | 2.92× (2.79–3.06) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.072 s | 132 | 75.1 | 1.50× (1.46–1.54) | 2.38× (2.29–2.48) | 2.35× (2.27–2.44) | 3.20× (3.12–3.28) | 3.01× (2.93–3.08) | 7.33× (7.17–7.50) | 7.75× (7.59–7.90) | 2.83× (2.77–2.90) | 3.42× (3.35–3.50) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 889 | 4.2 | 0.79× (0.78–0.80) | 3.65× (3.59–3.70) | 5.34× (5.26–5.42) | 3.71× (3.65–3.77) | 8.28× (8.16–8.40) | 3.05× (3.00–3.10) | 2.78× (2.73–2.82) | 1.17× (1.15–1.19) | 1.85× (1.80–1.91) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 671 | 5.7 | 0.54× (0.53–0.54) | 2.79× (2.74–2.84) | 4.80× (4.72–4.88) | 2.90× (2.84–2.96) | 6.32× (6.22–6.42) | 2.33× (2.30–2.37) | 2.12× (2.09–2.15) | 0.89× (0.88–0.90) | 1.42× (1.37–1.46) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 667 | 5.7 | 0.54× (0.53–0.55) | 2.75× (2.71–2.79) | 4.71× (4.64–4.78) | 2.84× (2.80–2.88) | 6.23× (6.13–6.33) | 2.29× (2.26–2.33) | 2.09× (2.06–2.12) | 0.88× (0.86–0.89) | 1.39× (1.36–1.42) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 0.062 s | 248 | 13.4 | 2.33× (2.32–2.34) | 4.58× (4.57–4.59) | 5.01× (4.98–5.04) | 5.03× (5.00–5.05) | 5.24× (5.22–5.26) | 5.66× (5.63–5.68) | 5.13× (5.10–5.15) | 1.74× (1.74–1.75) | 2.27× (2.23–2.30) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 0.046 s | 332 | 18.0 | 1.65× (1.54–1.78) | 3.38× (3.09–3.69) | 4.03× (3.69–4.40) | 4.32× (4.01–4.66) | 4.27× (3.95–4.61) | 7.46× (6.93–8.02) | 6.76× (6.29–7.28) | 2.30× (2.14–2.47) | 2.99× (2.78–3.20) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 0.043 s | 363 | 28.9 | 1.56× (1.50–1.61) | 2.46× (2.42–2.50) | 3.11× (2.99–3.24) | 3.51× (3.47–3.55) | 3.79× (3.75–3.84) | 8.28× (8.15–8.41) | 7.51× (7.41–7.61) | 2.55× (2.51–2.59) | 3.32× (3.25–3.39) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.16× (3.14–3.18) | 7.16× (7.13–7.18) | 7.29× (7.26–7.31) | 8.00× (7.98–8.02) | 7.21× (7.19–7.24) | 7.86× (7.83–7.88) | 7.23× (7.21–7.25) | 2.31× (2.30–2.32) | 2.70× (2.69–2.70) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.05× (3.03–3.07) | 6.82× (6.77–6.88) | 7.09× (7.05–7.13) | 7.85× (7.81–7.89) | 6.76× (6.72–6.80) | 7.32× (7.27–7.37) | 6.73× (6.69–6.78) | 2.15× (2.14–2.17) | 2.51× (2.49–2.53) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.02× (2.97–3.06) | 5.03× (4.98–5.09) | 5.39× (5.33–5.45) | 5.71× (5.66–5.77) | 5.04× (4.98–5.10) | 4.62× (4.57–4.67) | 4.25× (4.21–4.30) | 1.36× (1.35–1.38) | 1.59× (1.57–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.67× (3.64–3.70) | 4.54× (4.51–4.57) | 3.73× (3.71–3.74) | 6.49× (6.43–6.54) | 3.16× (3.14–3.17) | 2.82× (2.80–2.83) | 1.11× (1.10–1.13) | 1.21× (1.16–1.25) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.59) | 2.90× (2.87–2.94) | 5.07× (5.03–5.12) | 3.13× (3.09–3.17) | 5.29× (5.24–5.35) | 2.59× (2.56–2.62) | 2.31× (2.28–2.34) | 0.91× (0.90–0.93) | 0.99× (0.95–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.57) | 3.13× (3.09–3.17) | 5.01× (4.92–5.10) | 3.08× (3.05–3.11) | 5.25× (5.20–5.30) | 2.56× (2.53–2.59) | 2.28× (2.26–2.31) | 0.90× (0.89–0.92) | 0.98× (0.94–1.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.85× (2.83–2.87) | 3.11× (3.10–3.12) | 3.87× (3.85–3.88) | 4.10× (4.09–4.11) | 4.47× (4.45–4.50) | 2.76× (2.74–2.77) | 2.28× (2.27–2.29) | 2.17× (2.16–2.18) | 3.00× (2.98–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.35–2.42) | 2.65× (2.58–2.72) | 3.23× (3.18–3.28) | 3.36× (3.31–3.41) | 3.61× (3.56–3.67) | 2.13× (2.10–2.16) | 1.77× (1.74–1.79) | 1.68× (1.65–1.70) | 2.33× (2.30–2.35) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.12× (2.04–2.21) | 1.84× (1.80–1.88) | 2.34× (2.26–2.42) | 2.18× (2.07–2.29) | 2.24× (2.16–2.32) | 1.09× (1.06–1.13) | 0.90× (0.88–0.93) | 0.86× (0.83–0.89) | 1.19× (1.15–1.23) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.44× (1.43–1.45) | 2.82× (2.81–2.84) | 2.51× (2.50–2.52) | 2.64× (2.63–2.64) | 3.04× (3.03–3.05) | 3.33× (3.31–3.34) | 3.30× (3.29–3.31) | 1.30× (1.29–1.31) | 1.46× (1.46–1.46) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.36× (1.35–1.38) | 2.65× (2.62–2.69) | 2.34× (2.31–2.37) | 3.14× (3.11–3.18) | 2.78× (2.75–2.82) | 2.98× (2.95–3.02) | 2.96× (2.92–3.00) | 1.17× (1.15–1.18) | 1.31× (1.29–1.32) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.52× (1.45–1.60) | 2.38× (2.36–2.40) | 1.95× (1.92–1.97) | 2.70× (2.66–2.74) | 2.55× (2.52–2.58) | 2.14× (2.12–2.16) | 2.12× (2.10–2.14) | 0.84× (0.83–0.84) | 0.94× (0.93–0.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.56–1.57) | 3.19× (3.18–3.21) | 2.67× (2.64–2.70) | 2.82× (2.80–2.83) | 3.30× (3.27–3.32) | 3.85× (3.83–3.87) | 4.07× (4.05–4.09) | 1.50× (1.49–1.50) | 1.77× (1.75–1.78) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.42× (1.36–1.47) | 2.91× (2.79–3.02) | 2.44× (2.33–2.56) | 3.43× (3.27–3.61) | 2.91× (2.80–3.03) | 3.35× (3.22–3.48) | 3.54× (3.40–3.69) | 1.30× (1.25–1.35) | 1.54× (1.48–1.60) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.67× (1.64–1.71) | 2.63× (2.58–2.67) | 2.02× (1.98–2.07) | 2.95× (2.85–3.05) | 2.66× (2.61–2.70) | 2.36× (2.31–2.40) | 2.49× (2.45–2.53) | 0.92× (0.90–0.93) | 1.08× (1.07–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.83) | 3.18× (3.15–3.21) | 4.16× (4.10–4.23) | 3.33× (3.28–3.37) | 7.26× (7.17–7.36) | 2.77× (2.73–2.81) | 2.52× (2.49–2.56) | 1.14× (1.12–1.16) | 1.16× (1.13–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.58–0.59) | 2.37× (2.34–2.40) | 4.04× (3.98–4.09) | 2.63× (2.59–2.67) | 5.47× (5.41–5.54) | 2.08× (2.06–2.11) | 1.90× (1.87–1.92) | 0.86× (0.85–0.87) | 0.87× (0.85–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.55× (2.51–2.59) | 3.97× (3.92–4.03) | 2.61× (2.57–2.66) | 5.46× (5.37–5.56) | 2.07× (2.04–2.11) | 1.89× (1.85–1.92) | 0.86× (0.84–0.87) | 0.87× (0.84–0.90) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 2.29× (2.28–2.30) | 4.39× (4.37–4.40) | 4.78× (4.76–4.80) | 4.92× (4.90–4.95) | 5.13× (5.10–5.15) | 5.53× (5.51–5.56) | 5.02× (4.99–5.04) | 1.73× (1.72–1.73) | 2.10× (2.09–2.12) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 1.79× (1.75–1.83) | 3.40× (3.33–3.48) | 3.73× (3.65–3.82) | 4.17× (4.08–4.26) | 3.89× (3.81–3.98) | 4.11× (4.02–4.21) | 3.73× (3.64–3.82) | 1.28× (1.25–1.31) | 1.56× (1.53–1.60) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 1.74× (1.68–1.80) | 2.62× (2.55–2.70) | 2.91× (2.84–2.98) | 3.14× (3.08–3.20) | 2.98× (2.91–3.04) | 2.58× (2.52–2.65) | 2.34× (2.29–2.40) | 0.81× (0.79–0.82) | 0.98× (0.96–1.01) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.31–0.31) | 0.29× (0.27–0.31) | 0.97× (0.97–0.98) | 0.78× (0.78–0.79) | 11.01× (10.99–11.03) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.53× (0.48–0.59) | 0.72× (0.69–0.75) | 0.60× (0.58–0.63) | 5.71× (5.51–5.93) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 88 MB | 0.35× (0.34–0.37) | 0.70× (0.60–0.81) | 0.63× (0.60–0.65) | 0.55× (0.52–0.58) | 3.65× (3.51–3.80) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.14) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.93) | 0.92× (0.91–0.92) | 4.86× (4.85–4.86) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.96× (1.95–1.96) | 0.93× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.69) | 0.58× (0.58–0.58) | 2.24× (2.23–2.24) | 0.87× (0.85–0.88) | 10.54× (10.52–10.56) | 0.86× (0.86–0.87) | 0.90× (0.90–0.91) | 0.99× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.71× (0.67–0.76) | 1.70× (1.66–1.75) | 0.86× (0.84–0.88) | 6.17× (6.01–6.33) | 0.50× (0.49–0.51) | 0.53× (0.51–0.54) | 0.57× (0.56–0.59) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.68–0.73) | 0.82× (0.76–0.88) | 1.25× (1.21–1.28) | 0.77× (0.75–0.79) | 3.69× (3.60–3.77) | 0.29× (0.28–0.30) | 0.30× (0.30–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.17× (1.16–1.17) | 0.73× (0.72–0.73) | 5.14× (5.13–5.16) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.53× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.51) | 0.37× (0.35–0.40) | 0.88× (0.85–0.91) | 0.70× (0.68–0.73) | 3.04× (2.94–3.14) | 0.19× (0.18–0.20) | 0.20× (0.19–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.66× (0.65–0.67) | 0.46× (0.45–0.47) | 0.89× (0.88–0.90) | 0.85× (0.83–0.86) | 2.59× (2.55–2.62) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.25–0.26) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.32) | 1.18× (1.18–1.18) | 0.83× (0.82–0.84) | 5.20× (5.18–5.21) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.46–0.48) | 0.37× (0.35–0.40) | 0.84× (0.83–0.85) | 0.69× (0.66–0.72) | 2.89× (2.84–2.93) | 0.18× (0.18–0.18) | 0.19× (0.19–0.19) | 0.29× (0.28–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.62) | 0.48× (0.45–0.52) | 0.80× (0.79–0.82) | 0.79× (0.78–0.81) | 2.32× (2.27–2.38) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.25) | 1.29× (1.29–1.29) | 0.92× (0.91–0.93) | 6.43× (6.42–6.45) | 0.42× (0.42–0.43) | 0.45× (0.45–0.45) | 1.11× (1.10–1.11) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.87× (1.86–1.88) | 0.91× (0.90–0.91) | 6.20× (6.18–6.22) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.06× (1.05–1.07) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.24) | 1.86× (1.86–1.87) | 0.90× (0.90–0.91) | 6.18× (6.16–6.21) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.06× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.43× (0.42–0.43) | 1.54× (1.54–1.54) | 0.73× (0.72–0.74) | 7.08× (7.07–7.09) | 0.43× (0.42–0.43) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 33 MB | 0.50× (0.49–0.52) | 0.44× (0.40–0.47) | 1.12× (1.10–1.15) | 0.76× (0.74–0.79) | 3.75× (3.66–3.84) | 0.23× (0.22–0.23) | 0.24× (0.24–0.25) | 0.37× (0.36–0.38) | 0.18× (0.17–0.18) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 53 MB | 0.52× (0.51–0.54) | 0.53× (0.49–0.56) | 0.97× (0.95–0.99) | 0.79× (0.77–0.81) | 2.48× (2.44–2.53) | 0.14× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 438 | 2.29 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 753 | 2.46 | 1.07× (1.07–1.08) | 84% | 1.02× (1.02–1.03) | 1.04× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 950 | 3.90 | 1.70× (1.68–1.72) | 54% | 1.20× (1.18–1.21) | 1.62× (1.60–1.64) |

**Best:** mibz2 at 4 threads (950 MB/s); lbzip2 at 4 threads (198 MB/s); pbz2 at 4 threads (303 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.04, lbzip2 1t 0.09, lbzip2 2t 0.34, lbzip2 4t 0.57, pbz2 1t 0.00, pbz2 2t 0.33, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 10%, lbzip2 2t 4%, lbzip2 4t 6%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.65 | 0.02 | 0.08 | 0.221 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3244 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.80 | 9.5% |
| MTF + RLE2 | 1.53 | 18.1% |
| T-vector build | 1.50 | 17.7% |
| walk (the one each build uses) | 4.10 | 48.4% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.28 | 3.3% |
| CRC | 0.26 | 3.0% |
| **total** | 8.47 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.511 | 1.302 | (in its total) | 2.55× (2.54–2.56) |  |
| walk | 1.206 | 2.604 | (in its total) | 2.17× (2.15–2.18) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.053 | (in its total) | 1.20× (1.18–1.22) |  |
| inverse BWT, total | 1.762 | 3.960 | 3.239 | 2.25× (2.24–2.27) | 1.84× (1.83–1.85) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h09m ± 8m27s |
| 4 threads | 32m09s ± 4m31s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m26s ± 3m18s |
| the scanner alone (its serial part) | 9m10s ± 30.2s |
| the workers alone, over 4 | 23m25s ± 3m18s |

At 4 threads the workers bound it. Per byte: the scanner 5.3 ns a byte of bz2, the workers 3.07 ns a byte of output at 4 threads (CPU, summed over them), 1.98 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,301,789 | 15,417,936 | \`1e1cd4f0f001de11…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3243.5 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

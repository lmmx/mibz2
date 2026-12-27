# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4111/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`f10d99c`](<https://github.com/lmmx/mibz2/commit/f10d99c7cbc05b7772a71a757bd94b23adbdbcf6>) (2026-12-27).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52029404948>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.320 s | 656 | 4.2 | 4.71× (4.68–4.74) | 10.76× (10.66–10.85) | 11.26× (10.89–11.64) | 12.04× (11.88–12.20) | 10.86× (10.65–11.08) | 11.91× (11.60–12.23) | 10.85× (10.73–10.97) | 3.57× (3.45–3.69) | 4.11× (4.01–4.22) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.183 s | 1,143 | 4.3 | 4.82× (4.53–5.13) | 10.40× (9.42–11.49) | 11.89× (10.84–13.06) | 11.52× (10.75–12.36) | 10.46× (9.55–11.46) | 20.71× (19.62–21.86) | 18.86× (17.93–19.84) | 6.21× (5.88–6.55) | 7.15× (6.78–7.54) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.136 s | 1,538 | 5.9 | 5.35× (5.10–5.61) | 8.15× (7.65–8.70) | 10.08× (9.75–10.43) | 8.93× (8.71–9.16) | 9.11× (8.45–9.81) | 27.84× (27.11–28.59) | 25.35× (24.66–26.06) | 8.34× (8.09–8.61) | 9.61× (9.37–9.86) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,105 | 2.8 | 0.68× (0.67–0.69) | 4.30× (4.10–4.50) | 5.06× (4.94–5.18) | 4.05× (4.00–4.11) | 7.03× (6.94–7.13) | 3.38× (3.33–3.43) | 3.03× (2.98–3.07) | 1.15× (1.13–1.16) | 1.76× (1.65–1.87) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 971 | 3.2 | 0.58× (0.57–0.58) | 2.99× (2.95–3.04) | 6.03× (5.92–6.13) | 3.57× (3.52–3.62) | 6.08× (6.00–6.16) | 2.96× (2.91–3.00) | 2.65× (2.61–2.69) | 1.00× (0.99–1.02) | 1.54× (1.43–1.65) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 920 | 3.4 | 0.55× (0.54–0.55) | 2.84× (2.81–2.87) | 5.67× (5.54–5.80) | 3.38× (3.35–3.41) | 5.76× (5.73–5.79) | 2.80× (2.77–2.83) | 2.51× (2.48–2.53) | 0.95× (0.94–0.96) | 1.45× (1.36–1.56) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 648 | 4.5 | 3.32× (3.20–3.43) | 3.38× (3.35–3.40) | 4.36× (4.27–4.46) | 4.24× (4.20–4.28) | 4.65× (4.61–4.69) | 2.86× (2.83–2.89) | 2.36× (2.34–2.39) | 2.24× (2.23–2.26) | 3.37× (3.34–3.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 938 | 5.9 | 2.31× (2.16–2.48) | 2.89× (2.51–3.31) | 4.19× (3.68–4.76) | 3.62× (2.98–4.40) | 4.86× (4.28–5.51) | 3.92× (3.46–4.44) | 3.24× (2.87–3.65) | 3.07× (2.71–3.47) | 4.61× (4.08–5.21) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 824 | 11.4 | 1.96× (1.88–2.04) | 2.13× (1.97–2.31) | 3.08× (2.94–3.21) | 2.31× (2.20–2.43) | 4.10× (3.97–4.25) | 3.62× (3.50–3.75) | 2.99× (2.89–3.10) | 2.84× (2.74–2.94) | 4.26× (4.12–4.41) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 67 | 41.6 | 1.51× (1.49–1.52) | 2.98× (2.96–3.01) | 2.68× (2.62–2.74) | 2.72× (2.68–2.77) | 3.15× (3.12–3.17) | 3.47× (3.45–3.49) | 3.41× (3.39–3.43) | 1.34× (1.33–1.35) | 1.53× (1.52–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.071 s | 113 | 45.6 | 1.42× (1.33–1.52) | 2.79× (2.59–3.00) | 2.65× (2.47–2.85) | 3.52× (3.35–3.70) | 3.28× (3.04–3.53) | 5.69× (5.28–6.13) | 5.59× (5.18–6.03) | 2.19× (2.03–2.36) | 2.52× (2.34–2.71) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 61.9 | 1.53× (1.48–1.58) | 2.45× (2.39–2.52) | 2.42× (2.33–2.51) | 2.94× (2.87–3.02) | 3.26× (3.19–3.33) | 6.95× (6.81–7.09) | 6.83× (6.69–6.98) | 2.68× (2.63–2.73) | 3.08× (3.02–3.13) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.134 s | 72 | 39.1 | 1.60× (1.58–1.62) | 3.27× (3.21–3.32) | 2.76× (2.70–2.82) | 2.81× (2.77–2.85) | 3.30× (3.26–3.34) | 3.90× (3.85–3.96) | 4.12× (4.07–4.18) | 1.53× (1.51–1.54) | 1.84× (1.80–1.88) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.078 s | 122 | 42.8 | 1.51× (1.45–1.57) | 3.11× (2.83–3.41) | 2.69× (2.54–2.86) | 3.77× (3.55–4.00) | 3.36× (3.18–3.54) | 6.55× (6.21–6.92) | 6.92× (6.56–7.30) | 2.56× (2.43–2.70) | 3.09× (2.93–3.25) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 59.6 | 1.64× (1.61–1.68) | 2.69× (2.61–2.76) | 2.55× (2.45–2.64) | 3.39× (3.31–3.47) | 3.16× (3.09–3.23) | 7.80× (7.66–7.94) | 8.24× (8.08–8.39) | 3.05× (3.01–3.10) | 3.67× (3.56–3.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 885 | 3.6 | 0.80× (0.79–0.81) | 3.80× (3.55–4.06) | 5.31× (5.26–5.36) | 3.74× (3.70–3.78) | 8.09× (8.01–8.17) | 3.04× (3.02–3.07) | 2.79× (2.76–2.81) | 1.19× (1.17–1.20) | 1.83× (1.81–1.85) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 687 | 4.8 | 0.56× (0.55–0.57) | 2.87× (2.83–2.92) | 4.92× (4.84–5.00) | 3.00× (2.96–3.05) | 6.50× (6.36–6.65) | 2.40× (2.36–2.44) | 2.20× (2.16–2.24) | 0.94× (0.92–0.96) | 1.44× (1.42–1.46) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 660 | 4.9 | 0.54× (0.53–0.55) | 2.73× (2.71–2.75) | 4.66× (4.63–4.70) | 2.83× (2.81–2.86) | 6.13× (6.08–6.18) | 2.27× (2.25–2.29) | 2.08× (2.06–2.10) | 0.89× (0.87–0.90) | 1.36× (1.35–1.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.060 s | 265 | 10.7 | 2.51× (2.48–2.55) | 4.97× (4.90–5.04) | 5.44× (5.37–5.51) | 5.42× (5.36–5.48) | 5.56× (5.46–5.67) | 6.14× (6.06–6.22) | 5.56× (5.49–5.64) | 1.92× (1.89–1.94) | 2.42× (2.33–2.52) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 351 | 14.8 | 1.76× (1.59–1.95) | 3.57× (3.16–4.03) | 4.39× (3.80–5.07) | 4.46× (4.01–4.97) | 4.39× (3.98–4.85) | 7.61× (6.88–8.42) | 6.89× (6.22–7.64) | 2.37× (2.14–2.63) | 3.00× (2.68–3.36) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.042 s | 381 | 24.1 | 1.72× (1.66–1.80) | 2.70× (2.49–2.91) | 3.57× (3.48–3.65) | 3.60× (3.49–3.71) | 3.90× (3.79–4.00) | 8.76× (8.55–8.97) | 7.93× (7.74–8.13) | 2.73× (2.67–2.80) | 3.45× (3.33–3.59) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.69× (4.65–4.72) | 10.68× (10.58–10.78) | 11.18× (10.81–11.56) | 11.97× (11.81–12.13) | 10.80× (10.59–11.02) | 11.84× (11.54–12.16) | 10.78× (10.67–10.90) | 3.55× (3.43–3.68) | 4.08× (3.97–4.19) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.90× (4.68–5.12) | 11.16× (10.17–12.26) | 11.73× (10.79–12.74) | 12.64× (11.99–13.32) | 11.01× (10.16–11.93) | 11.55× (11.36–11.74) | 10.52× (10.44–10.59) | 3.47× (3.37–3.56) | 3.97× (3.91–4.04) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.64× (5.40–5.89) | 9.58× (8.94–10.28) | 10.34× (9.86–10.85) | 10.53× (10.35–10.71) | 9.27× (9.14–9.40) | 8.45× (8.22–8.68) | 7.69× (7.59–7.79) | 2.53× (2.44–2.63) | 2.91× (2.83–2.99) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.66× (3.62–3.71) | 4.57× (4.52–4.61) | 3.75× (3.70–3.80) | 6.43× (6.34–6.52) | 3.14× (3.10–3.18) | 2.82× (2.78–2.86) | 1.13× (1.12–1.14) | 1.25× (1.14–1.37) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.61× (0.60–0.62) | 3.01× (2.98–3.05) | 5.28× (5.23–5.33) | 3.24× (3.20–3.28) | 5.42× (5.37–5.48) | 2.67× (2.64–2.71) | 2.41× (2.38–2.44) | 0.97× (0.95–0.98) | 1.07× (0.97–1.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.57–0.57) | 3.17× (3.13–3.20) | 5.07× (5.01–5.14) | 3.12× (3.09–3.15) | 5.19× (5.16–5.23) | 2.57× (2.55–2.60) | 2.31× (2.29–2.34) | 0.93× (0.92–0.94) | 1.02× (0.93–1.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.18× (3.07–3.29) | 3.10× (3.07–3.12) | 3.91× (3.83–4.00) | 4.04× (4.00–4.08) | 4.43× (4.39–4.46) | 2.75× (2.72–2.77) | 2.28× (2.26–2.30) | 2.17× (2.15–2.18) | 3.01× (2.97–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.35–2.41) | 2.64× (2.61–2.68) | 3.25× (3.22–3.28) | 3.31× (3.28–3.35) | 3.55× (3.51–3.58) | 2.12× (2.09–2.14) | 1.76× (1.73–1.78) | 1.67× (1.65–1.69) | 2.32× (2.28–2.35) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.04× (1.96–2.13) | 1.82× (1.76–1.89) | 2.27× (2.19–2.35) | 2.17× (2.09–2.24) | 2.17× (2.10–2.24) | 1.07× (1.04–1.11) | 0.89× (0.86–0.92) | 0.85× (0.82–0.88) | 1.17× (1.13–1.22) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.49–1.51) | 2.90× (2.88–2.92) | 2.62× (2.58–2.67) | 2.69× (2.65–2.74) | 3.11× (3.09–3.14) | 3.43× (3.41–3.45) | 3.37× (3.35–3.39) | 1.33× (1.32–1.34) | 1.51× (1.49–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.42–1.46) | 2.79× (2.75–2.83) | 2.45× (2.43–2.48) | 3.30× (3.23–3.37) | 2.90× (2.87–2.94) | 3.13× (3.09–3.17) | 3.07× (3.03–3.11) | 1.21× (1.20–1.23) | 1.37× (1.35–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.71× (1.67–1.75) | 2.60× (2.56–2.64) | 2.11× (2.07–2.15) | 2.91× (2.85–2.97) | 2.75× (2.71–2.79) | 2.31× (2.27–2.35) | 2.27× (2.23–2.31) | 0.90× (0.88–0.91) | 1.01× (1.00–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.57–1.61) | 3.20× (3.15–3.25) | 2.71× (2.65–2.76) | 2.79× (2.75–2.83) | 3.26× (3.23–3.30) | 3.86× (3.81–3.92) | 4.07× (4.02–4.13) | 1.52× (1.50–1.53) | 1.79× (1.76–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.52–1.56) | 3.09× (3.05–3.12) | 2.56× (2.54–2.58) | 3.58× (3.54–3.62) | 3.04× (3.01–3.07) | 3.54× (3.50–3.57) | 3.73× (3.69–3.77) | 1.39× (1.37–1.41) | 1.64× (1.62–1.66) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.79–1.88) | 2.81× (2.73–2.90) | 2.17× (2.12–2.22) | 3.13× (3.07–3.20) | 2.81× (2.77–2.86) | 2.51× (2.47–2.56) | 2.65× (2.60–2.71) | 0.99× (0.97–1.01) | 1.17× (1.15–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.83) | 3.22× (3.18–3.26) | 4.21× (4.14–4.27) | 3.34× (3.30–3.37) | 7.03× (6.95–7.12) | 2.74× (2.72–2.77) | 2.52× (2.50–2.55) | 1.16× (1.15–1.18) | 1.15× (1.12–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.61) | 2.43× (2.39–2.47) | 4.15× (4.10–4.19) | 2.67× (2.65–2.70) | 5.54× (5.43–5.64) | 2.11× (2.08–2.13) | 1.94× (1.92–1.97) | 0.89× (0.88–0.91) | 0.88× (0.86–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.56–0.57) | 2.55× (2.52–2.59) | 4.01× (3.93–4.09) | 2.61× (2.59–2.64) | 5.37× (5.32–5.42) | 2.05× (2.04–2.07) | 1.89× (1.87–1.91) | 0.87× (0.86–0.88) | 0.86× (0.84–0.89) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.46× (2.43–2.50) | 4.74× (4.69–4.80) | 5.19× (5.13–5.26) | 5.27× (5.21–5.33) | 5.41× (5.31–5.52) | 5.97× (5.89–6.05) | 5.41× (5.34–5.48) | 1.88× (1.86–1.91) | 2.30× (2.23–2.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.90× (1.88–1.93) | 3.59× (3.55–3.64) | 3.94× (3.91–3.97) | 4.34× (4.31–4.38) | 4.02× (3.98–4.06) | 4.29× (4.25–4.33) | 3.89× (3.86–3.92) | 1.35× (1.34–1.37) | 1.66× (1.62–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.81× (1.75–1.87) | 2.70× (2.61–2.80) | 3.00× (2.91–3.09) | 3.20× (3.12–3.29) | 3.03× (2.96–3.10) | 2.65× (2.59–2.71) | 2.40× (2.34–2.46) | 0.84× (0.82–0.85) | 1.02× (0.99–1.05) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.50–0.51) | 0.48× (0.46–0.50) | 1.60× (1.60–1.61) | 1.30× (1.30–1.30) | 18.09× (18.04–18.15) | 0.45× (0.44–0.45) | 0.47× (0.47–0.48) | 0.70× (0.69–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.72) | 0.99× (0.85–1.15) | 1.46× (1.44–1.48) | 1.22× (1.20–1.24) | 11.55× (11.46–11.64) | 0.29× (0.28–0.29) | 0.30× (0.30–0.31) | 0.45× (0.44–0.45) | 0.22× (0.22–0.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 35 MB | 0.87× (0.86–0.89) | 1.66× (1.38–1.99) | 1.55× (1.52–1.59) | 1.37× (1.33–1.40) | 9.01× (8.88–9.15) | 0.22× (0.21–0.22) | 0.23× (0.23–0.24) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.92) | 0.91× (0.91–0.91) | 4.81× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.18× (0.17–0.18) | 1.93× (1.92–1.94) | 0.93× (0.92–0.93) | 4.79× (4.77–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.77× (4.76–4.79) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.68) | 0.57× (0.56–0.57) | 2.18× (2.17–2.20) | 0.87× (0.85–0.88) | 10.29× (10.23–10.35) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.97× (0.96–0.98) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.69–0.72) | 0.72× (0.68–0.75) | 1.67× (1.64–1.71) | 0.85× (0.83–0.87) | 6.07× (5.94–6.20) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.68–0.74) | 0.81× (0.74–0.88) | 1.24× (1.20–1.28) | 0.76× (0.73–0.80) | 3.65× (3.52–3.78) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.75× (0.75–0.76) | 5.30× (5.29–5.31) | 0.34× (0.34–0.34) | 0.36× (0.35–0.37) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.59× (0.57–0.60) | 0.45× (0.41–0.48) | 1.05× (1.03–1.07) | 0.84× (0.82–0.86) | 3.64× (3.58–3.70) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.68× (0.67–0.69) | 0.49× (0.48–0.49) | 0.93× (0.92–0.93) | 0.87× (0.83–0.90) | 2.70× (2.68–2.72) | 0.17× (0.16–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.32× (5.30–5.34) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.54× (0.53–0.55) | 0.43× (0.41–0.45) | 0.96× (0.95–0.97) | 0.82× (0.79–0.84) | 3.31× (3.28–3.35) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.17–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.62–0.66) | 0.53× (0.50–0.56) | 0.85× (0.84–0.87) | 0.86× (0.84–0.89) | 2.47× (2.43–2.51) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.25× (0.24–0.26) | 1.26× (1.26–1.27) | 0.92× (0.91–0.92) | 6.32× (6.28–6.35) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.90× (0.89–0.90) | 6.11× (6.08–6.13) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.89–0.89) | 6.06× (6.04–6.09) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.01× (6.98–7.05) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.51–0.55) | 0.47× (0.41–0.53) | 1.18× (1.13–1.22) | 0.80× (0.76–0.84) | 3.89× (3.74–4.04) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.38× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.53) | 0.48× (0.45–0.52) | 0.93× (0.90–0.97) | 0.77× (0.74–0.80) | 2.38× (2.30–2.47) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 656 | 1.53 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,143 | 1.57 | 1.03× (1.01–1.04) | 87% | 1.07× (0.97–1.19) | 1.07× (1.01–1.13) |
| 4: all 4 CPUs, sharing SMT siblings | 1,538 | 2.16 | 1.40× (1.39–1.42) | 58% | 1.26× (1.18–1.34) | 1.69× (1.61–1.76) |

**Best:** mibz2 at 4 threads (1,538 MB/s); lbzip2 at 4 threads (194 MB/s); pbz2 at 4 threads (292 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.27, lbzip2 1t 0.09, lbzip2 2t 0.31, lbzip2 4t 0.57, pbz2 1t 0.00, pbz2 2t 0.33, pbz2 4t 0.51. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 15%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.31 | 0.02 | 0.07 | 0.136 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2755 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.60 | 8.5% |
| MTF + RLE2 | 1.30 | 18.4% |
| T-vector build | 1.31 | 18.6% |
| walk (the one each build uses) | 3.53 | 49.8% |
| of which: segment assembly | 0.13 | 1.8% |
| RLE1 | 0.10 | 1.5% |
| CRC | 0.22 | 3.1% |
| **total** | 7.08 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.485 | 1.305 | (in its total) | 2.69× (2.68–2.70) |  |
| walk | 1.229 | 2.626 | (in its total) | 2.14× (2.13–2.16) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.046 | 0.054 | (in its total) | 1.20× (1.17–1.22) |  |
| inverse BWT, total | 1.760 | 3.985 | 3.258 | 2.27× (2.26–2.28) | 1.85× (1.84–1.86) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m40s ± 5m32s |
| 4 threads | 19m59s ± 2m52s |
| 4 threads, the sample's overlap gap as a fixed cost | 11m14s ± 1m36s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 11m14s ± 1m36s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.47 ns a byte of output at 4 threads (CPU, summed over them), 1.29 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2754.6 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4184/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`f2e188c`](<https://github.com/lmmx/mibz2/commit/f2e188c32d5a79e3d7740bf2f8c37c588a8413c6>) (2026-12-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52765251623>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.245 s | 855 | 4.4 | 5.09× (4.97–5.21) | 11.61× (11.46–11.77) | 12.00× (11.83–12.17) | 13.71× (13.46–13.96) | 11.92× (11.76–12.09) | 12.47× (12.31–12.63) | 11.78× (11.66–11.90) | 3.77× (3.67–3.87) | 4.18× (4.12–4.24) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.141 s | 1,484 | 4.5 | 5.24× (4.84–5.67) | 10.79× (10.18–11.43) | 12.24× (11.71–12.79) | 12.67× (12.07–13.29) | 11.08× (10.52–11.66) | 21.55× (20.44–22.72) | 20.35× (19.34–21.41) | 6.51× (6.13–6.92) | 7.21× (6.82–7.63) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.107 s | 1,968 | 6.1 | 5.74× (5.55–5.94) | 8.44× (8.17–8.72) | 10.48× (10.08–10.89) | 10.14× (9.91–10.37) | 10.20× (9.78–10.63) | 28.70× (28.44–28.96) | 27.10× (26.82–27.38) | 8.67× (8.53–8.81) | 9.61× (9.49–9.73) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,360 | 3.0 | 0.70× (0.68–0.71) | 4.15× (4.07–4.23) | 5.54× (5.42–5.66) | 4.34× (4.26–4.42) | 7.37× (7.26–7.48) | 3.23× (3.16–3.29) | 3.22× (3.16–3.29) | 1.18× (1.14–1.22) | 2.33× (2.12–2.56) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,146 | 3.7 | 0.55× (0.53–0.57) | 2.93× (2.82–3.04) | 5.86× (5.65–6.08) | 3.66× (3.52–3.79) | 6.11× (5.90–6.32) | 2.72× (2.62–2.82) | 2.72× (2.62–2.82) | 1.00× (0.95–1.05) | 1.97× (1.76–2.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,108 | 3.7 | 0.53× (0.52–0.54) | 2.84× (2.80–2.89) | 5.67× (5.59–5.76) | 3.54× (3.49–3.60) | 5.98× (5.87–6.09) | 2.63× (2.59–2.67) | 2.63× (2.59–2.67) | 0.96× (0.92–1.01) | 1.90× (1.71–2.11) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 839 | 4.7 | 3.18× (2.97–3.40) | 3.49× (3.45–3.53) | 4.44× (4.29–4.60) | 4.67× (4.63–4.71) | 5.08× (5.03–5.12) | 3.15× (3.12–3.18) | 2.58× (2.55–2.61) | 2.38× (2.36–2.40) | 3.48× (3.44–3.51) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,221 | 6.1 | 2.47× (2.29–2.67) | 3.22× (2.92–3.56) | 4.87× (4.49–5.28) | 3.91× (3.65–4.19) | 5.50× (5.14–5.90) | 4.45× (4.14–4.79) | 3.65× (3.39–3.92) | 3.37× (3.15–3.61) | 4.92× (4.57–5.30) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,051 | 12.2 | 2.08× (1.98–2.17) | 2.05× (1.90–2.20) | 3.20× (3.02–3.39) | 2.37× (2.28–2.47) | 4.42× (4.29–4.55) | 3.95× (3.82–4.08) | 3.23× (3.13–3.34) | 2.99× (2.88–3.10) | 4.36× (4.22–4.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 46.2 | 1.56× (1.54–1.57) | 3.01× (2.99–3.04) | 2.73× (2.68–2.78) | 2.84× (2.81–2.86) | 3.14× (3.13–3.16) | 3.38× (3.37–3.40) | 3.48× (3.46–3.50) | 1.42× (1.41–1.43) | 1.59× (1.55–1.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 134 | 50.5 | 1.46× (1.42–1.50) | 2.86× (2.72–3.01) | 2.70× (2.64–2.77) | 3.57× (3.48–3.67) | 3.24× (3.17–3.32) | 5.51× (5.39–5.64) | 5.67× (5.55–5.79) | 2.31× (2.25–2.38) | 2.59× (2.50–2.68) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 164 | 66.0 | 1.58× (1.52–1.63) | 2.51× (2.44–2.58) | 2.49× (2.38–2.61) | 3.12× (2.99–3.26) | 3.36× (3.31–3.42) | 6.88× (6.75–7.02) | 7.08× (6.94–7.22) | 2.89× (2.83–2.95) | 3.23× (3.13–3.33) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 89 | 42.5 | 1.68× (1.66–1.70) | 3.36× (3.31–3.42) | 2.93× (2.88–2.98) | 3.07× (3.03–3.12) | 3.40× (3.36–3.45) | 4.07× (4.01–4.12) | 4.36× (4.31–4.41) | 1.70× (1.66–1.74) | 2.00× (1.97–2.03) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.062 s | 154 | 46.6 | 1.59× (1.55–1.62) | 3.28× (3.18–3.39) | 2.93× (2.85–3.01) | 4.10× (3.98–4.23) | 3.63× (3.48–3.79) | 7.02× (6.86–7.19) | 7.53× (7.34–7.73) | 2.94× (2.84–3.04) | 3.46× (3.39–3.53) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 177 | 64.7 | 1.64× (1.58–1.69) | 2.64× (2.54–2.75) | 2.66× (2.55–2.78) | 3.58× (3.45–3.70) | 3.32× (3.24–3.40) | 8.12× (7.91–8.32) | 8.71× (8.50–8.92) | 3.39× (3.25–3.55) | 4.00× (3.87–4.13) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,064 | 4.1 | 0.79× (0.77–0.80) | 4.35× (4.27–4.44) | 5.46× (5.35–5.58) | 3.90× (3.83–3.96) | 8.38× (8.28–8.49) | 2.89× (2.83–2.94) | 2.92× (2.87–2.97) | 1.18× (1.16–1.20) | 2.19× (2.15–2.23) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 862 | 5.2 | 0.55× (0.54–0.56) | 2.63× (2.55–2.71) | 5.28× (5.12–5.44) | 3.14× (3.06–3.23) | 6.73× (6.56–6.89) | 2.31× (2.24–2.38) | 2.34× (2.27–2.41) | 0.94× (0.92–0.97) | 1.75× (1.70–1.81) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 797 | 5.4 | 0.52× (0.51–0.53) | 2.60× (2.31–2.92) | 4.93× (4.85–5.00) | 2.94× (2.91–2.97) | 6.28× (6.21–6.34) | 2.16× (2.13–2.19) | 2.18× (2.15–2.21) | 0.88× (0.87–0.89) | 1.64× (1.62–1.66) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 325 | 11.8 | 2.27× (2.15–2.39) | 4.58× (4.37–4.81) | 5.10× (4.84–5.38) | 5.46× (5.17–5.76) | 5.56× (5.27–5.86) | 5.38× (5.11–5.68) | 5.28× (5.01–5.57) | 1.88× (1.77–2.00) | 2.24× (2.13–2.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 451 | 15.8 | 1.79× (1.72–1.87) | 3.91× (3.45–4.43) | 4.45× (4.23–4.69) | 5.00× (4.66–5.35) | 4.90× (4.76–5.05) | 7.51× (7.29–7.73) | 7.36× (7.15–7.58) | 2.62× (2.53–2.72) | 3.13× (3.03–3.23) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 498 | 25.2 | 1.71× (1.66–1.76) | 2.72× (2.60–2.84) | 3.61× (3.47–3.74) | 4.00× (3.85–4.15) | 4.37× (4.21–4.54) | 8.39× (8.18–8.60) | 8.23× (8.03–8.43) | 2.93× (2.83–3.03) | 3.50× (3.41–3.59) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.06× (4.94–5.19) | 11.52× (11.36–11.67) | 11.90× (11.74–12.07) | 13.62× (13.38–13.87) | 11.85× (11.69–12.01) | 12.39× (12.24–12.55) | 11.70× (11.58–11.82) | 3.75× (3.65–3.85) | 4.13× (4.07–4.19) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.18× (4.97–5.41) | 11.51× (11.34–11.68) | 12.13× (11.84–12.41) | 13.97× (13.72–14.23) | 11.73× (11.55–11.91) | 12.10× (11.94–12.26) | 11.43× (11.31–11.55) | 3.66× (3.56–3.76) | 4.04× (3.97–4.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.11× (5.88–6.35) | 10.17× (9.74–10.62) | 11.01× (10.34–11.72) | 12.22× (11.82–12.62) | 10.87× (10.28–11.49) | 8.87× (8.72–9.02) | 8.38× (8.27–8.49) | 2.68× (2.60–2.77) | 2.96× (2.90–3.02) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.74) | 3.46× (3.39–3.54) | 4.71× (4.60–4.82) | 3.99× (3.91–4.06) | 6.70× (6.59–6.81) | 2.99× (2.93–3.05) | 2.99× (2.93–3.05) | 1.16× (1.13–1.20) | 1.95× (1.92–1.99) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.56–0.60) | 2.74× (2.65–2.84) | 4.94× (4.78–5.10) | 3.30× (3.19–3.41) | 5.42× (5.26–5.60) | 2.46× (2.38–2.54) | 2.46× (2.38–2.54) | 0.96× (0.92–1.00) | 1.61× (1.55–1.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.97× (2.92–3.02) | 4.84× (4.76–4.91) | 3.27× (3.22–3.32) | 5.41× (5.31–5.50) | 2.43× (2.39–2.47) | 2.43× (2.39–2.47) | 0.95× (0.91–0.99) | 1.59× (1.56–1.62) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.03× (2.84–3.23) | 3.20× (3.17–3.22) | 3.87× (3.74–4.01) | 4.42× (4.38–4.45) | 4.79× (4.75–4.83) | 2.99× (2.97–3.02) | 2.47× (2.44–2.49) | 2.29× (2.27–2.31) | 3.00× (2.96–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.42× (2.28–2.56) | 2.61× (2.44–2.80) | 3.49× (3.27–3.72) | 3.49× (3.26–3.74) | 3.77× (3.53–4.03) | 2.25× (2.10–2.42) | 1.86× (1.73–1.99) | 1.72× (1.61–1.84) | 2.26× (2.11–2.42) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.18× (2.13–2.23) | 1.82× (1.75–1.89) | 2.39× (2.30–2.48) | 2.18× (2.11–2.25) | 2.25× (2.16–2.34) | 1.16× (1.12–1.21) | 0.96× (0.92–1.00) | 0.89× (0.86–0.92) | 1.16× (1.12–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.55× (1.53–1.56) | 2.90× (2.88–2.92) | 2.67× (2.61–2.72) | 2.80× (2.78–2.83) | 3.11× (3.09–3.12) | 3.34× (3.33–3.35) | 3.43× (3.41–3.45) | 1.41× (1.40–1.42) | 1.55× (1.53–1.56) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.48–1.49) | 2.81× (2.80–2.83) | 2.49× (2.47–2.51) | 3.40× (3.37–3.43) | 2.91× (2.88–2.93) | 3.06× (3.03–3.08) | 3.14× (3.11–3.17) | 1.29× (1.28–1.31) | 1.41× (1.40–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.70× (1.62–1.78) | 2.66× (2.59–2.74) | 2.25× (2.21–2.30) | 3.08× (3.00–3.16) | 2.91× (2.84–2.99) | 2.32× (2.27–2.36) | 2.38× (2.34–2.43) | 0.98× (0.96–1.00) | 1.07× (1.05–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.67× (1.65–1.69) | 3.29× (3.24–3.33) | 2.85× (2.81–2.90) | 3.04× (2.99–3.08) | 3.37× (3.32–3.41) | 4.02× (3.97–4.07) | 4.31× (4.26–4.36) | 1.69× (1.65–1.72) | 1.93× (1.90–1.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.59× (1.58–1.60) | 3.16× (3.13–3.20) | 2.70× (2.68–2.73) | 3.80× (3.76–3.85) | 3.19× (3.12–3.27) | 3.68× (3.65–3.71) | 3.95× (3.91–3.99) | 1.55× (1.51–1.59) | 1.77× (1.75–1.78) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.87× (1.82–1.93) | 2.96× (2.88–3.03) | 2.42× (2.34–2.50) | 3.33× (3.21–3.47) | 3.06× (2.98–3.15) | 2.69× (2.62–2.76) | 2.88× (2.81–2.96) | 1.13× (1.10–1.16) | 1.29× (1.27–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.80–0.84) | 3.00× (2.95–3.04) | 4.14× (4.08–4.21) | 3.45× (3.39–3.50) | 7.25× (7.15–7.34) | 2.59× (2.55–2.64) | 2.62× (2.57–2.67) | 1.15× (1.14–1.17) | 1.69× (1.65–1.74) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.58–0.61) | 2.28× (2.22–2.35) | 4.03× (3.98–4.09) | 2.78× (2.71–2.85) | 5.69× (5.55–5.82) | 2.02× (1.97–2.08) | 2.04× (1.99–2.10) | 0.90× (0.88–0.92) | 1.32× (1.29–1.35) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.54× (2.24–2.87) | 3.84× (3.81–3.87) | 2.68× (2.65–2.72) | 5.50× (5.43–5.56) | 1.96× (1.93–1.99) | 1.98× (1.95–2.01) | 0.87× (0.86–0.88) | 1.28× (1.25–1.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.22× (2.11–2.34) | 4.39× (4.18–4.61) | 4.87× (4.62–5.12) | 5.31× (5.04–5.59) | 5.41× (5.14–5.69) | 5.24× (4.98–5.51) | 5.14× (4.88–5.41) | 1.85× (1.75–1.96) | 2.04× (1.94–2.14) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.81× (1.78–1.85) | 3.52× (3.44–3.61) | 3.90× (3.85–3.95) | 4.64× (4.57–4.71) | 4.22× (4.15–4.28) | 3.97× (3.90–4.03) | 3.89× (3.83–3.96) | 1.40× (1.38–1.43) | 1.55× (1.52–1.57) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.82× (1.76–1.88) | 2.78× (2.73–2.83) | 3.14× (3.03–3.25) | 3.51× (3.44–3.57) | 3.35× (3.27–3.44) | 2.48× (2.42–2.54) | 2.44× (2.38–2.50) | 0.88× (0.86–0.89) | 0.97× (0.95–0.99) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.53× (0.51–0.55) | 1.59× (1.58–1.59) | 1.29× (1.28–1.31) | 17.97× (17.92–18.03) | 0.45× (0.45–0.45) | 0.47× (0.46–0.47) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.72) | 0.95× (0.83–1.09) | 1.43× (1.41–1.45) | 1.22× (1.21–1.24) | 11.46× (11.36–11.55) | 0.29× (0.28–0.29) | 0.30× (0.29–0.30) | 0.45× (0.44–0.46) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.88) | 1.14× (1.02–1.29) | 1.52× (1.50–1.54) | 1.34× (1.31–1.37) | 8.85× (8.75–8.96) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.79× (4.78–4.81) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.93× (0.92–0.93) | 4.76× (4.75–4.78) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.92× (0.92–0.92) | 4.76× (4.75–4.77) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.56–0.56) | 2.15× (2.14–2.16) | 0.86× (0.85–0.86) | 10.16× (10.09–10.22) | 0.85× (0.85–0.86) | 0.87× (0.87–0.88) | 0.96× (0.95–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.73) | 0.67× (0.61–0.74) | 1.66× (1.63–1.70) | 0.86× (0.84–0.87) | 6.07× (5.94–6.19) | 0.51× (0.50–0.52) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.65–0.72) | 0.74× (0.70–0.78) | 1.22× (1.17–1.26) | 0.76× (0.74–0.78) | 3.56× (3.44–3.69) | 0.29× (0.28–0.30) | 0.29× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.76–0.77) | 5.29× (5.28–5.30) | 0.35× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.59× (0.58–0.60) | 0.48× (0.46–0.50) | 1.05× (1.03–1.06) | 0.86× (0.85–0.88) | 3.64× (3.58–3.70) | 0.24× (0.23–0.24) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.68–0.71) | 0.49× (0.48–0.49) | 0.93× (0.92–0.94) | 0.88× (0.86–0.90) | 2.71× (2.68–2.74) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.32× (5.31–5.33) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.53–0.56) | 0.42× (0.40–0.45) | 0.96× (0.94–0.98) | 0.83× (0.80–0.86) | 3.30× (3.23–3.37) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 49 MB | 0.66× (0.64–0.68) | 0.52× (0.50–0.54) | 0.87× (0.85–0.89) | 0.89× (0.86–0.92) | 2.51× (2.45–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.27× (0.26–0.29) | 1.26× (1.25–1.26) | 0.91× (0.90–0.92) | 6.31× (6.29–6.33) | 0.43× (0.43–0.43) | 0.44× (0.44–0.44) | 1.09× (1.08–1.09) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.90× (0.89–0.90) | 6.05× (6.03–6.07) | 0.41× (0.41–0.41) | 0.42× (0.42–0.42) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.80× (1.80–1.81) | 0.89× (0.88–0.89) | 6.00× (5.99–6.02) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.03) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.41× (0.41–0.41) | 1.50× (1.50–1.50) | 0.73× (0.73–0.74) | 6.96× (6.95–6.97) | 0.44× (0.44–0.44) | 0.46× (0.46–0.46) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.51–0.56) | 0.48× (0.43–0.55) | 1.18× (1.12–1.24) | 0.82× (0.78–0.85) | 3.91× (3.76–4.05) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.39× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.51–0.53) | 0.45× (0.43–0.47) | 0.92× (0.91–0.94) | 0.77× (0.75–0.79) | 2.38× (2.35–2.42) | 0.15× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 855 | 1.18 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,484 | 1.21 | 1.02× (1.02–1.03) | 86% | 1.02× (1.02–1.03) | 1.05× (1.03–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 1,968 | 1.65 | 1.40× (1.38–1.41) | 58% | 1.23× (1.19–1.28) | 1.69× (1.62–1.76) |

**Best:** mibz2 at 4 threads (1,968 MB/s); lbzip2 at 4 threads (234 MB/s); pbz2 at 4 threads (340 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.01, mibz2 4t 1.19, lbzip2 1t 0.07, lbzip2 2t 0.30, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.46. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 20%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.22 | 0.01 | 0.07 | 0.107 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3705 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.5% |
| MTF + RLE2 | 1.58 | 18.7% |
| T-vector build | 1.52 | 18.0% |
| walk (the one each build uses) | 4.27 | 50.5% |
| of which: segment assembly | 0.17 | 2.0% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.45 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.394 | 1.068 | (in its total) | 2.72× (2.70–2.74) |  |
| walk | 1.109 | 2.093 | (in its total) | 1.90× (1.88–1.93) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.051 | 0.046 | (in its total) | 0.91× (0.89–0.94) |  |
| inverse BWT, total | 1.551 | 3.207 | 1.904 | 2.08× (2.05–2.10) | 1.23× (1.22–1.23) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 35m41s ± 4m11s |
| 4 threads | 15m31s ± 2m11s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m09s ± 1m10s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m09s ± 1m10s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.07 ns a byte of output at 4 threads (CPU, summed over them), 0.98 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3704.9 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

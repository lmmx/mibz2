# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4052/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`6ea9d4e`](<https://github.com/lmmx/mibz2/commit/6ea9d4e0bc38cecf38baa075ea9140d6bd8f2e3d>) (2026-12-25).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51701333330>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.213 s | 984 | 4.3 | 4.28× (4.17–4.40) | 11.08× (10.72–11.45) | 11.80× (11.47–12.15) | 13.32× (12.83–13.82) | 11.81× (11.43–12.21) | 12.10× (11.77–12.44) | 11.52× (11.14–11.91) | 3.37× (3.27–3.47) | 3.87× (3.76–3.98) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.122 s | 1,713 | 4.5 | 4.99× (4.72–5.27) | 10.75× (10.26–11.26) | 13.11× (12.63–13.61) | 12.71× (12.21–13.24) | 11.14× (10.80–11.50) | 21.26× (20.93–21.59) | 20.23× (19.77–20.71) | 5.92× (5.80–6.04) | 6.79× (6.67–6.92) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.097 s | 2,156 | 6.2 | 5.40× (5.11–5.71) | 8.76× (8.37–9.18) | 11.95× (11.38–12.55) | 10.49× (9.93–11.08) | 10.31× (9.90–10.74) | 26.94× (26.18–27.73) | 25.65× (24.92–26.40) | 7.50× (7.30–7.71) | 8.61× (8.39–8.85) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,454 | 3.2 | 0.63× (0.61–0.65) | 3.70× (3.60–3.79) | 5.24× (5.11–5.37) | 4.04× (3.96–4.12) | 7.37× (7.20–7.54) | 3.12× (2.94–3.30) | 3.04× (2.95–3.13) | 1.14× (1.11–1.17) | 2.29× (2.13–2.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,231 | 3.9 | 0.51× (0.48–0.54) | 3.08× (2.92–3.26) | 5.66× (5.51–5.82) | 3.50× (3.39–3.61) | 6.13× (5.95–6.33) | 2.65× (2.53–2.76) | 2.58× (2.53–2.64) | 0.97× (0.94–1.00) | 1.95× (1.82–2.09) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,173 | 4.0 | 0.47× (0.46–0.48) | 3.02× (2.92–3.13) | 5.48× (5.29–5.68) | 3.32× (3.21–3.43) | 5.91× (5.78–6.05) | 2.53× (2.40–2.67) | 2.47× (2.38–2.57) | 0.93× (0.89–0.97) | 1.86× (1.77–1.95) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.018 s | 1,065 | 4.3 | 3.14× (3.02–3.27) | 3.92× (3.81–4.04) | 4.59× (4.41–4.77) | 5.11× (4.93–5.29) | 5.90× (5.72–6.08) | 3.32× (3.18–3.46) | 2.91× (2.69–3.15) | 2.40× (2.32–2.47) | 3.51× (3.32–3.71) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,221 | 6.4 | 1.85× (1.54–2.22) | 2.67× (2.27–3.15) | 3.66× (3.03–4.42) | 3.14× (2.61–3.78) | 4.75× (4.01–5.63) | 3.40× (2.84–4.07) | 2.98× (2.44–3.64) | 2.46× (2.06–2.93) | 3.59× (3.11–4.16) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,114 | 12.4 | 1.80× (1.69–1.92) | 1.81× (1.70–1.94) | 3.08× (2.90–3.27) | 2.10× (1.97–2.25) | 4.29× (4.09–4.51) | 3.40× (3.18–3.62) | 2.98× (2.76–3.21) | 2.45× (2.31–2.61) | 3.59× (3.37–3.83) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.081 s | 99 | 42.9 | 1.60× (1.48–1.73) | 3.49× (3.40–3.58) | 3.28× (3.12–3.44) | 3.02× (2.95–3.08) | 3.42× (3.36–3.49) | 3.97× (3.85–4.10) | 3.98× (3.82–4.14) | 1.47× (1.45–1.49) | 1.66× (1.62–1.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.049 s | 163 | 48.6 | 1.48× (1.42–1.55) | 3.25× (3.06–3.46) | 3.10× (2.81–3.42) | 3.73× (3.64–3.82) | 3.52× (3.42–3.62) | 6.46× (6.18–6.75) | 6.47× (6.16–6.79) | 2.39× (2.34–2.44) | 2.70× (2.61–2.79) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.042 s | 193 | 65.4 | 1.46× (1.42–1.50) | 2.81× (2.61–3.02) | 2.93× (2.68–3.22) | 3.29× (3.07–3.52) | 3.63× (3.52–3.75) | 7.72× (7.35–8.10) | 7.73× (7.35–8.13) | 2.86× (2.80–2.91) | 3.23× (3.11–3.35) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.086 s | 111 | 38.1 | 1.61× (1.58–1.65) | 4.10× (3.93–4.28) | 3.34× (3.13–3.56) | 3.35× (3.23–3.48) | 3.86× (3.69–4.04) | 4.77× (4.67–4.87) | 5.17× (5.05–5.30) | 1.70× (1.68–1.73) | 1.95× (1.91–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.052 s | 184 | 44.2 | 1.59× (1.48–1.70) | 3.99× (3.55–4.49) | 3.28× (3.12–3.45) | 4.29× (4.15–4.43) | 3.86× (3.70–4.03) | 7.86× (7.66–8.08) | 8.53× (8.24–8.83) | 2.81× (2.74–2.88) | 3.22× (3.11–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.044 s | 216 | 60.5 | 1.58× (1.52–1.63) | 3.11× (2.96–3.26) | 3.08× (2.92–3.25) | 3.95× (3.84–4.06) | 3.90× (3.72–4.09) | 9.17× (8.90–9.45) | 9.95× (9.67–10.24) | 3.28× (3.17–3.38) | 3.76× (3.66–3.86) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,150 | 4.3 | 0.75× (0.71–0.79) | 3.68× (3.43–3.95) | 4.99× (4.74–5.25) | 3.71× (3.65–3.78) | 8.53× (8.34–8.72) | 2.76× (2.73–2.80) | 2.77× (2.72–2.83) | 1.20× (1.16–1.24) | 2.39× (2.34–2.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 897 | 5.7 | 0.49× (0.47–0.50) | 2.78× (2.72–2.84) | 4.90× (4.62–5.20) | 2.90× (2.83–2.97) | 6.53× (6.37–6.69) | 2.14× (2.10–2.18) | 2.15× (2.10–2.20) | 0.93× (0.90–0.97) | 1.86× (1.81–1.90) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 858 | 5.8 | 0.48× (0.46–0.49) | 2.66× (2.61–2.70) | 4.66× (4.44–4.89) | 2.80× (2.73–2.86) | 6.28× (6.19–6.37) | 2.04× (2.00–2.08) | 2.05× (2.01–2.09) | 0.89× (0.86–0.92) | 1.77× (1.73–1.80) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.040 s | 399 | 10.9 | 2.31× (2.25–2.37) | 5.26× (5.15–5.38) | 5.82× (5.55–6.09) | 5.96× (5.83–6.09) | 6.29× (6.08–6.50) | 6.20× (5.94–6.47) | 5.87× (5.71–6.04) | 2.00× (1.91–2.08) | 2.38× (2.28–2.48) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.033 s | 480 | 16.5 | 1.55× (1.42–1.70) | 3.53× (3.34–3.74) | 4.49× (3.82–5.27) | 4.49× (4.06–4.96) | 4.62× (4.23–5.04) | 7.15× (6.63–7.70) | 6.76× (6.37–7.19) | 2.30× (2.09–2.53) | 2.74× (2.56–2.94) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 516 | 26.6 | 1.56× (1.44–1.68) | 3.15× (2.86–3.47) | 4.00× (3.65–4.38) | 3.95× (3.71–4.22) | 4.37× (4.02–4.75) | 7.90× (7.26–8.59) | 7.48× (7.02–7.97) | 2.54× (2.41–2.68) | 3.03× (2.82–3.26) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.25× (4.13–4.37) | 10.96× (10.59–11.34) | 11.67× (11.32–12.04) | 13.19× (12.70–13.71) | 11.70× (11.31–12.10) | 11.99× (11.64–12.34) | 11.41× (11.02–11.82) | 3.34× (3.24–3.45) | 3.81× (3.69–3.93) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.46× (4.32–4.60) | 11.09× (10.75–11.44) | 12.18× (11.85–12.51) | 13.33× (13.03–13.63) | 11.21× (10.93–11.51) | 11.39× (11.22–11.56) | 10.84× (10.64–11.04) | 3.18× (3.13–3.22) | 3.62× (3.56–3.69) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.77× (5.57–5.99) | 10.59× (10.01–11.20) | 12.54× (12.01–13.08) | 12.66× (11.98–13.38) | 11.01× (10.58–11.45) | 8.37× (8.11–8.63) | 7.96× (7.65–8.29) | 2.33× (2.24–2.44) | 2.66× (2.60–2.72) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.64–0.69) | 3.30× (3.20–3.40) | 4.28× (4.14–4.42) | 3.68× (3.61–3.76) | 6.64× (6.48–6.80) | 2.87× (2.71–3.04) | 2.81× (2.72–2.89) | 1.12× (1.10–1.15) | 2.01× (1.96–2.06) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.52–0.58) | 2.61× (2.56–2.66) | 4.66× (4.59–4.74) | 3.13× (3.03–3.23) | 5.39× (5.23–5.56) | 2.37× (2.28–2.47) | 2.32× (2.27–2.37) | 0.93× (0.90–0.96) | 1.66× (1.63–1.69) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.50× (0.49–0.51) | 2.73× (2.64–2.82) | 4.56× (4.46–4.67) | 3.04× (2.95–3.13) | 5.29× (5.19–5.40) | 2.32× (2.21–2.45) | 2.27× (2.19–2.36) | 0.91× (0.87–0.95) | 1.63× (1.59–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.96× (2.86–3.07) | 3.41× (3.30–3.53) | 4.15× (4.02–4.27) | 4.77× (4.62–4.92) | 5.48× (5.34–5.62) | 3.10× (3.01–3.21) | 2.74× (2.53–2.97) | 2.28× (2.22–2.33) | 3.11× (3.02–3.20) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.15× (2.07–2.24) | 2.52× (2.41–2.64) | 3.04× (2.94–3.15) | 3.32× (3.20–3.44) | 3.79× (3.65–3.93) | 2.04× (1.96–2.13) | 1.80× (1.63–1.99) | 1.50× (1.43–1.57) | 2.05× (1.95–2.14) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.94× (1.79–2.11) | 1.72× (1.60–1.86) | 2.10× (1.97–2.24) | 2.06× (1.93–2.19) | 2.24× (2.11–2.38) | 1.05× (1.00–1.11) | 0.93× (0.84–1.02) | 0.77× (0.72–0.82) | 1.05× (0.99–1.12) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.58× (1.47–1.71) | 3.36× (3.27–3.45) | 3.17× (3.03–3.32) | 2.97× (2.91–3.04) | 3.37× (3.31–3.43) | 3.90× (3.78–4.03) | 3.91× (3.76–4.07) | 1.46× (1.43–1.49) | 1.59× (1.57–1.61) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.40–1.48) | 3.18× (3.00–3.36) | 2.77× (2.54–3.03) | 3.47× (3.39–3.55) | 3.04× (2.96–3.12) | 3.45× (3.32–3.57) | 3.45× (3.32–3.58) | 1.29× (1.27–1.31) | 1.41× (1.39–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.58× (1.53–1.64) | 3.00× (2.81–3.20) | 2.53× (2.29–2.78) | 3.16× (2.95–3.38) | 3.15× (2.92–3.39) | 2.56× (2.44–2.67) | 2.56× (2.45–2.68) | 0.96× (0.93–0.98) | 1.04× (1.02–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.57–1.63) | 3.99× (3.83–4.16) | 3.24× (3.04–3.46) | 3.31× (3.19–3.43) | 3.80× (3.64–3.98) | 4.69× (4.59–4.79) | 5.08× (4.96–5.21) | 1.69× (1.66–1.71) | 1.87× (1.84–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.46–1.54) | 3.72× (3.52–3.94) | 2.90× (2.77–3.03) | 3.93× (3.80–4.05) | 3.37× (3.17–3.60) | 4.07× (3.98–4.15) | 4.41× (4.28–4.55) | 1.47× (1.44–1.49) | 1.62× (1.59–1.66) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.72–1.82) | 3.40× (3.25–3.55) | 2.75× (2.54–2.98) | 3.69× (3.47–3.94) | 3.56× (3.26–3.88) | 2.96× (2.89–3.02) | 3.21× (3.13–3.29) | 1.06× (1.05–1.08) | 1.18× (1.16–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.75–0.83) | 3.00× (2.84–3.16) | 4.01× (3.86–4.16) | 3.26× (3.19–3.32) | 7.27× (7.10–7.45) | 2.47× (2.44–2.51) | 2.48× (2.43–2.53) | 1.17× (1.13–1.21) | 1.75× (1.71–1.78) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.53–0.57) | 2.15× (2.09–2.21) | 3.83× (3.69–3.97) | 2.54× (2.49–2.60) | 5.43× (5.32–5.54) | 1.86× (1.84–1.89) | 1.87× (1.83–1.91) | 0.88× (0.86–0.91) | 1.31× (1.28–1.35) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.50–0.54) | 2.27× (2.21–2.34) | 3.73× (3.64–3.81) | 2.54× (2.48–2.59) | 5.41× (5.34–5.48) | 1.84× (1.80–1.88) | 1.84× (1.81–1.88) | 0.87× (0.84–0.90) | 1.30× (1.26–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.25× (2.20–2.31) | 4.96× (4.86–5.05) | 5.48× (5.26–5.72) | 5.75× (5.63–5.87) | 6.06× (5.87–6.26) | 5.98× (5.73–6.24) | 5.66× (5.51–5.82) | 1.95× (1.87–2.04) | 2.16× (2.10–2.23) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.63× (1.58–1.69) | 3.59× (3.41–3.77) | 4.13× (3.57–4.77) | 4.39× (4.20–4.60) | 4.08× (3.90–4.28) | 3.91× (3.76–4.06) | 3.70× (3.64–3.76) | 1.28× (1.23–1.33) | 1.41× (1.37–1.45) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.63× (1.50–1.76) | 3.32× (2.95–3.73) | 3.54× (3.24–3.86) | 3.61× (3.32–3.93) | 3.44× (3.14–3.77) | 2.41× (2.25–2.58) | 2.28× (2.19–2.38) | 0.79× (0.74–0.84) | 0.87× (0.83–0.92) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.59× (0.57–0.61) | 1.68× (1.68–1.69) | 1.37× (1.34–1.39) | 19.02× (18.96–19.08) | 0.47× (0.47–0.47) | 0.50× (0.50–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 30 MB | 0.65× (0.64–0.65) | 0.92× (0.85–1.01) | 1.34× (1.32–1.36) | 1.11× (1.09–1.13) | 10.52× (10.42–10.63) | 0.26× (0.26–0.26) | 0.28× (0.27–0.28) | 0.41× (0.41–0.42) | 0.20× (0.20–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.84–0.85) | 1.15× (1.00–1.33) | 1.52× (1.50–1.55) | 1.32× (1.29–1.34) | 8.67× (8.58–8.75) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.24) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.92× (0.91–0.92) | 4.77× (4.75–4.78) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.57× (0.55–0.59) | 2.16× (2.15–2.17) | 0.86× (0.85–0.86) | 10.23× (10.17–10.29) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.94–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.66× (0.63–0.69) | 0.68× (0.62–0.75) | 1.55× (1.50–1.60) | 0.79× (0.76–0.81) | 5.62× (5.43–5.81) | 0.47× (0.45–0.48) | 0.49× (0.47–0.51) | 0.52× (0.50–0.54) | 0.26× (0.25–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.68× (0.64–0.71) | 0.73× (0.67–0.80) | 1.20× (1.15–1.26) | 0.74× (0.70–0.78) | 3.50× (3.33–3.67) | 0.28× (0.27–0.29) | 0.29× (0.28–0.31) | 0.31× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.33× (0.32–0.33) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.30× (5.28–5.31) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.55–0.56) | 0.45× (0.43–0.48) | 0.99× (0.98–1.00) | 0.79× (0.77–0.81) | 3.44× (3.40–3.47) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.71× (0.68–0.74) | 0.50× (0.48–0.51) | 0.94× (0.91–0.97) | 0.88× (0.83–0.94) | 2.75× (2.66–2.84) | 0.17× (0.16–0.18) | 0.18× (0.17–0.19) | 0.27× (0.26–0.28) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.21× (1.21–1.21) | 0.86× (0.85–0.86) | 5.35× (5.34–5.36) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.38× (0.35–0.42) | 0.91× (0.90–0.92) | 0.75× (0.73–0.78) | 3.13× (3.08–3.18) | 0.20× (0.20–0.20) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.63–0.67) | 0.51× (0.49–0.54) | 0.87× (0.85–0.89) | 0.87× (0.85–0.90) | 2.48× (2.43–2.52) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.27) | 1.27× (1.26–1.27) | 0.92× (0.91–0.92) | 6.36× (6.33–6.39) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.83× (1.82–1.84) | 0.89× (0.89–0.90) | 6.09× (6.06–6.12) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.88× (0.88–0.89) | 6.05× (6.02–6.08) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.04× (7.00–7.07) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.53) | 0.46× (0.42–0.51) | 1.17× (1.12–1.21) | 0.79× (0.76–0.82) | 3.82× (3.72–3.93) | 0.24× (0.24–0.25) | 0.25× (0.25–0.26) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.52× (0.50–0.55) | 0.45× (0.40–0.50) | 0.95× (0.90–0.99) | 0.76× (0.72–0.81) | 2.39× (2.31–2.48) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 984 | 1.02 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,713 | 1.09 | 1.05× (1.03–1.08) | 88% | 1.07× (1.04–1.10) | 1.10× (1.07–1.14) |
| 4: all 4 CPUs, sharing SMT siblings | 2,156 | 1.50 | 1.43× (1.38–1.48) | 56% | 1.38× (1.33–1.44) | 1.95× (1.90–2.00) |

**Best:** mibz2 at 4 threads (2,156 MB/s); lbzip2 at 4 threads (246 MB/s); pbz2 at 4 threads (400 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.98, mibz2 4t 1.25, lbzip2 1t 0.08, lbzip2 2t 0.30, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.49, pbz2 4t 0.48. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 16%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.20 | 0.01 | 0.06 | 0.097 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4158 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 42.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.67 | 9.4% |
| MTF + RLE2 | 1.46 | 20.4% |
| T-vector build | 1.34 | 18.8% |
| walk (the one each build uses) | 3.30 | 46.2% |
| of which: segment assembly | 0.16 | 2.2% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.25 | 3.5% |
| **total** | 7.13 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.307 | 0.740 | (in its total) | 2.41× (2.39–2.43) |  |
| walk | 0.713 | 1.681 | (in its total) | 2.36× (2.34–2.39) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.035 | 0.041 | (in its total) | 1.19× (1.10–1.29) |  |
| inverse BWT, total | 1.054 | 2.462 | 1.385 | 2.34× (2.31–2.36) | 1.32× (1.30–1.34) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 31m23s ± 3m45s |
| 4 threads | 14m06s ± 2m02s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m23s ± 1m08s |
| the scanner alone (its serial part) | 5m14s ± 32.2s |
| the workers alone, over 4 | 7m23s ± 1m08s |

At 4 threads the workers bound it. Per byte: the scanner 3.0 ns a byte of bz2, the workers 0.97 ns a byte of output at 4 threads (CPU, summed over them), 0.86 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4158.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

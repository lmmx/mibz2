# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4190/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`c41a803`](<https://github.com/lmmx/mibz2/commit/c41a803fabd6b777a0674dc8a1f7254e06c5a817>) (2026-12-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52795145608>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.195 s | 1,073 | 3.9 | 4.73× (4.60–4.87) | 11.96× (11.35–12.60) | 12.78× (12.18–13.41) | 13.98× (13.73–14.23) | 12.99× (12.56–13.44) | 12.99× (12.36–13.66) | 12.28× (11.81–12.78) | 3.64× (3.56–3.73) | 4.23× (4.14–4.33) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.116 s | 1,814 | 4.1 | 5.20× (4.77–5.68) | 10.90× (10.19–11.65) | 13.72× (12.45–15.11) | 13.34× (12.36–14.39) | 12.14× (11.03–13.37) | 21.57× (19.96–23.31) | 20.39× (18.96–21.93) | 6.05× (5.63–6.49) | 7.03× (6.56–7.54) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.089 s | 2,351 | 5.6 | 6.29× (5.90–6.69) | 10.71× (9.68–11.84) | 15.02× (13.57–16.62) | 12.88× (11.60–14.32) | 13.04× (11.21–15.16) | 28.47× (26.90–30.14) | 26.92× (25.72–28.17) | 7.98× (7.77–8.20) | 9.28× (9.12–9.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,413 | 3.3 | 0.59× (0.53–0.66) | 3.49× (3.16–3.85) | 4.94× (4.48–5.44) | 3.77× (3.40–4.19) | 6.78× (6.14–7.49) | 2.84× (2.54–3.17) | 2.85× (2.57–3.17) | 1.08× (0.97–1.20) | 2.16× (1.91–2.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,278 | 3.8 | 0.51× (0.50–0.52) | 3.11× (2.93–3.30) | 5.84× (5.66–6.02) | 3.52× (3.43–3.62) | 6.29× (6.05–6.54) | 2.63× (2.56–2.70) | 2.64× (2.59–2.70) | 1.00× (0.97–1.04) | 2.00× (1.88–2.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,201 | 3.9 | 0.49× (0.48–0.50) | 3.05× (2.96–3.15) | 5.89× (5.47–6.33) | 3.38× (3.31–3.45) | 6.04× (5.94–6.13) | 2.52× (2.47–2.57) | 2.53× (2.48–2.59) | 0.96× (0.92–0.99) | 1.92× (1.79–2.06) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.018 s | 1,077 | 4.2 | 3.12× (3.00–3.25) | 3.91× (3.82–4.00) | 4.61× (4.44–4.78) | 5.00× (4.85–5.15) | 6.00× (5.88–6.13) | 3.29× (3.22–3.37) | 2.74× (2.69–2.80) | 2.38× (2.32–2.44) | 3.34× (3.26–3.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,233 | 6.6 | 1.88× (1.54–2.28) | 2.40× (1.97–2.91) | 3.53× (2.95–4.23) | 3.15× (2.65–3.75) | 4.86× (4.08–5.80) | 3.42× (2.85–4.10) | 2.85× (2.38–3.42) | 2.47× (2.07–2.94) | 3.47× (2.90–4.14) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,123 | 12.8 | 1.79× (1.70–1.89) | 1.78× (1.70–1.86) | 3.05× (2.91–3.20) | 2.07× (1.95–2.19) | 4.31× (4.11–4.51) | 3.38× (3.20–3.56) | 2.81× (2.68–2.96) | 2.44× (2.33–2.55) | 3.42× (3.26–3.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.084 s | 95 | 44.7 | 1.44× (1.42–1.45) | 3.19× (3.14–3.25) | 2.89× (2.75–3.04) | 2.82× (2.76–2.87) | 3.20× (3.14–3.26) | 3.63× (3.52–3.74) | 3.60× (3.47–3.73) | 1.38× (1.35–1.42) | 1.56× (1.54–1.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.052 s | 153 | 50.1 | 1.37× (1.31–1.43) | 2.93× (2.81–3.05) | 2.74× (2.64–2.85) | 3.40× (3.20–3.61) | 3.27× (3.17–3.36) | 5.75× (5.52–6.00) | 5.71× (5.48–5.95) | 2.20× (2.11–2.29) | 2.48× (2.39–2.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.042 s | 191 | 65.9 | 1.39× (1.36–1.43) | 2.93× (2.56–3.35) | 2.97× (2.61–3.38) | 3.21× (2.93–3.50) | 3.66× (3.42–3.93) | 7.18× (6.95–7.42) | 7.13× (6.86–7.40) | 2.74× (2.65–2.83) | 3.09× (3.02–3.17) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.089 s | 108 | 39.5 | 1.56× (1.54–1.58) | 3.87× (3.74–4.00) | 3.30× (3.01–3.61) | 3.15× (3.05–3.26) | 3.62× (3.53–3.71) | 4.50× (4.44–4.57) | 4.85× (4.67–5.04) | 1.63× (1.61–1.65) | 1.87× (1.85–1.90) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.055 s | 174 | 45.7 | 1.49× (1.41–1.58) | 3.63× (3.24–4.08) | 3.33× (3.02–3.66) | 4.17× (3.78–4.60) | 3.79× (3.52–4.09) | 7.31× (7.14–7.48) | 7.87× (7.50–8.26) | 2.64× (2.57–2.72) | 3.04× (2.95–3.13) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.046 s | 209 | 62.5 | 1.52× (1.48–1.56) | 3.32× (2.77–3.97) | 3.22× (2.76–3.76) | 4.02× (3.56–4.54) | 3.71× (3.32–4.15) | 8.78× (8.54–9.04) | 9.47× (8.98–9.97) | 3.18× (3.07–3.29) | 3.65× (3.53–3.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,176 | 4.3 | 0.73× (0.72–0.74) | 3.73× (3.48–3.99) | 5.06× (4.83–5.30) | 3.70× (3.63–3.76) | 8.61× (8.48–8.73) | 2.92× (2.58–3.29) | 2.98× (2.50–3.57) | 1.18× (1.15–1.22) | 2.42× (2.37–2.47) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 939 | 5.5 | 0.50× (0.49–0.51) | 2.91× (2.84–2.98) | 5.05× (4.81–5.29) | 2.97× (2.91–3.03) | 6.72× (6.57–6.87) | 2.33× (2.06–2.64) | 2.38× (1.99–2.86) | 0.95× (0.91–0.99) | 1.94× (1.89–1.99) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 893 | 5.5 | 0.47× (0.46–0.48) | 2.85× (2.63–3.09) | 4.86× (4.62–5.11) | 2.84× (2.79–2.89) | 6.49× (6.37–6.63) | 2.21× (1.94–2.51) | 2.26× (1.88–2.71) | 0.90× (0.88–0.91) | 1.83× (1.80–1.87) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.040 s | 394 | 11.0 | 2.33× (2.28–2.39) | 5.35× (5.01–5.71) | 5.66× (5.44–5.88) | 5.93× (5.72–6.15) | 6.25× (5.99–6.52) | 6.02× (5.79–6.27) | 5.74× (5.43–6.07) | 2.03× (1.93–2.13) | 2.37× (2.30–2.43) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.031 s | 507 | 16.0 | 1.80× (1.70–1.91) | 3.80× (3.60–4.01) | 4.87× (4.49–5.29) | 5.01× (4.78–5.26) | 5.12× (4.84–5.42) | 7.62× (7.20–8.07) | 7.26× (6.77–7.79) | 2.57× (2.40–2.74) | 2.99× (2.84–3.16) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.030 s | 531 | 26.4 | 1.60× (1.51–1.70) | 3.26× (2.89–3.67) | 4.59× (3.87–5.45) | 4.24× (3.83–4.70) | 4.69× (4.17–5.29) | 8.01× (7.64–8.38) | 7.62× (7.23–8.04) | 2.69× (2.54–2.86) | 3.14× (2.98–3.32) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.70× (4.57–4.83) | 11.84× (11.24–12.47) | 12.66× (12.07–13.28) | 13.86× (13.62–14.11) | 12.89× (12.46–13.33) | 12.89× (12.26–13.54) | 12.18× (11.71–12.67) | 3.62× (3.53–3.71) | 4.17× (4.08–4.26) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.76× (4.30–5.26) | 11.52× (10.51–12.62) | 12.98× (11.54–14.61) | 14.28× (13.05–15.63) | 12.37× (11.04–13.87) | 11.67× (10.57–12.88) | 11.03× (10.07–12.08) | 3.28× (3.00–3.58) | 3.77× (3.47–4.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.72× (6.29–7.17) | 13.06× (11.76–14.52) | 15.74× (14.35–17.27) | 15.80× (14.30–17.47) | 14.37× (12.08–17.10) | 8.97× (8.47–9.51) | 8.48× (8.06–8.92) | 2.52× (2.43–2.61) | 2.90× (2.83–2.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.63× (0.58–0.70) | 3.11× (2.82–3.42) | 4.02× (3.66–4.42) | 3.46× (3.15–3.81) | 6.13× (5.60–6.72) | 2.63× (2.38–2.91) | 2.64× (2.40–2.91) | 1.07× (0.97–1.17) | 1.90× (1.74–2.09) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.53–0.56) | 2.66× (2.59–2.73) | 4.74× (4.65–4.83) | 3.15× (3.07–3.23) | 5.51× (5.31–5.72) | 2.35× (2.29–2.41) | 2.37× (2.32–2.41) | 0.96× (0.93–0.99) | 1.70× (1.66–1.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.80× (2.74–2.86) | 4.87× (4.52–5.25) | 3.10× (3.04–3.16) | 5.40× (5.32–5.47) | 2.31× (2.27–2.36) | 2.33× (2.28–2.38) | 0.94× (0.91–0.97) | 1.68× (1.62–1.74) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.93× (2.82–3.04) | 3.35× (3.27–3.42) | 4.11× (4.02–4.20) | 4.65× (4.51–4.80) | 5.56× (5.44–5.68) | 3.09× (3.02–3.15) | 2.59× (2.54–2.64) | 2.26× (2.20–2.31) | 2.99× (2.93–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.01× (1.74–2.32) | 2.34× (2.00–2.74) | 2.83× (2.46–3.24) | 3.02× (2.63–3.47) | 3.61× (3.18–4.09) | 1.91× (1.65–2.21) | 1.60× (1.39–1.84) | 1.40× (1.22–1.60) | 1.85× (1.60–2.13) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.01× (1.97–2.05) | 1.68× (1.59–1.77) | 2.10× (2.06–2.14) | 1.99× (1.93–2.06) | 2.27× (2.20–2.34) | 1.05× (1.02–1.08) | 0.88× (0.85–0.91) | 0.77× (0.74–0.79) | 1.01× (0.98–1.05) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.43× (1.42–1.45) | 3.09× (3.04–3.15) | 2.81× (2.68–2.94) | 2.78× (2.73–2.83) | 3.15× (3.09–3.21) | 3.57× (3.47–3.68) | 3.54× (3.42–3.67) | 1.38× (1.34–1.41) | 1.50× (1.48–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.37× (1.34–1.40) | 2.90× (2.86–2.95) | 2.51× (2.45–2.57) | 3.32× (3.16–3.49) | 2.92× (2.84–3.00) | 3.19× (3.09–3.29) | 3.17× (3.06–3.28) | 1.23× (1.20–1.26) | 1.34× (1.32–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.52× (1.47–1.58) | 3.28× (2.79–3.86) | 2.68× (2.28–3.16) | 3.24× (2.93–3.58) | 3.32× (3.01–3.66) | 2.41× (2.34–2.49) | 2.39× (2.32–2.47) | 0.93× (0.91–0.95) | 1.01× (1.00–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.52–1.57) | 3.76× (3.63–3.89) | 3.21× (2.93–3.52) | 3.11× (3.01–3.22) | 3.57× (3.48–3.65) | 4.43× (4.37–4.50) | 4.78× (4.60–4.96) | 1.62× (1.60–1.64) | 1.80× (1.78–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.41–1.60) | 3.61× (3.23–4.05) | 2.98× (2.71–3.28) | 3.89× (3.53–4.28) | 3.39× (3.11–3.70) | 3.87× (3.83–3.90) | 4.16× (3.99–4.34) | 1.41× (1.38–1.43) | 1.57× (1.54–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.68× (1.65–1.72) | 3.67× (3.06–4.39) | 2.89× (2.39–3.50) | 3.92× (3.38–4.54) | 3.29× (2.90–3.74) | 2.82× (2.77–2.86) | 3.03× (2.89–3.18) | 1.03× (1.00–1.05) | 1.14× (1.12–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.77–0.78) | 2.96× (2.83–3.09) | 4.01× (3.83–4.19) | 3.22× (3.18–3.27) | 7.29× (7.20–7.38) | 2.58× (2.31–2.89) | 2.66× (2.22–3.19) | 1.15× (1.12–1.19) | 1.72× (1.68–1.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.58) | 2.25× (2.18–2.31) | 3.99× (3.87–4.12) | 2.59× (2.54–2.64) | 5.56× (5.45–5.68) | 2.01× (1.79–2.26) | 2.07× (1.72–2.49) | 0.90× (0.86–0.94) | 1.33× (1.30–1.37) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.51× (0.50–0.52) | 2.41× (2.19–2.66) | 3.88× (3.75–4.01) | 2.57× (2.52–2.62) | 5.57× (5.46–5.69) | 1.98× (1.75–2.23) | 2.03× (1.68–2.46) | 0.88× (0.86–0.90) | 1.31× (1.29–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.22–2.33) | 5.07× (4.75–5.40) | 5.35× (5.13–5.58) | 5.72× (5.52–5.93) | 6.03× (5.78–6.29) | 5.81× (5.58–6.04) | 5.54× (5.24–5.85) | 1.98× (1.89–2.08) | 2.15× (2.12–2.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.73× (1.68–1.78) | 3.68× (3.46–3.91) | 4.18× (3.89–4.49) | 4.59× (4.44–4.74) | 4.32× (4.01–4.65) | 3.96× (3.77–4.17) | 3.78× (3.54–4.03) | 1.35× (1.27–1.44) | 1.47× (1.42–1.52) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.72× (1.66–1.79) | 3.46× (3.07–3.90) | 4.25× (3.59–5.03) | 3.93× (3.56–4.33) | 3.79× (3.37–4.26) | 2.44× (2.33–2.55) | 2.32× (2.19–2.47) | 0.83× (0.79–0.88) | 0.90× (0.88–0.93) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.55× (0.53–0.56) | 1.59× (1.58–1.59) | 1.29× (1.27–1.30) | 17.94× (17.90–17.98) | 0.45× (0.45–0.45) | 0.47× (0.46–0.47) | 0.70× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 28 MB | 0.70× (0.69–0.71) | 0.85× (0.70–1.04) | 1.43× (1.42–1.44) | 1.22× (1.20–1.23) | 11.28× (11.17–11.39) | 0.28× (0.28–0.29) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.87) | 1.29× (1.13–1.48) | 1.58× (1.56–1.60) | 1.38× (1.35–1.40) | 8.83× (8.78–8.88) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.80× (4.79–4.80) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.24× (0.23–0.24) | 0.17× (0.17–0.17) | 1.92× (1.91–1.93) | 0.92× (0.92–0.93) | 4.77× (4.75–4.79) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.91× (1.91–1.92) | 0.92× (0.92–0.92) | 4.75× (4.74–4.76) | 0.29× (0.29–0.30) | 0.30× (0.30–0.30) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.56× (0.56–0.57) | 2.16× (2.15–2.17) | 0.86× (0.85–0.86) | 10.20× (10.14–10.26) | 0.85× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.96–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.69× (0.66–0.72) | 0.61× (0.57–0.65) | 1.54× (1.50–1.57) | 0.79× (0.77–0.81) | 5.59× (5.45–5.73) | 0.47× (0.45–0.48) | 0.48× (0.47–0.49) | 0.52× (0.51–0.54) | 0.25× (0.25–0.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.66–0.70) | 0.73× (0.68–0.77) | 1.22× (1.18–1.25) | 0.76× (0.73–0.79) | 3.54× (3.45–3.62) | 0.28× (0.28–0.29) | 0.29× (0.28–0.30) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.76–0.76) | 5.29× (5.28–5.31) | 0.35× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.59× (0.58–0.60) | 0.46× (0.43–0.50) | 1.03× (1.02–1.04) | 0.84× (0.82–0.86) | 3.58× (3.54–3.63) | 0.23× (0.23–0.23) | 0.24× (0.23–0.24) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.67–0.70) | 0.48× (0.48–0.49) | 0.92× (0.90–0.94) | 0.87× (0.85–0.89) | 2.69× (2.67–2.72) | 0.17× (0.17–0.17) | 0.17× (0.17–0.17) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.86) | 5.33× (5.31–5.35) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.53–0.55) | 0.43× (0.41–0.45) | 0.96× (0.94–0.98) | 0.83× (0.80–0.85) | 3.27× (3.22–3.32) | 0.21× (0.21–0.21) | 0.22× (0.21–0.22) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.64× (0.63–0.66) | 0.50× (0.48–0.52) | 0.85× (0.83–0.86) | 0.87× (0.84–0.91) | 2.44× (2.39–2.48) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.26× (0.24–0.27) | 1.25× (1.25–1.26) | 0.91× (0.90–0.91) | 6.29× (6.28–6.30) | 0.43× (0.42–0.43) | 0.44× (0.44–0.44) | 1.09× (1.08–1.09) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.90× (0.89–0.90) | 6.05× (6.03–6.07) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.80× (1.80–1.81) | 0.88× (0.87–0.89) | 5.99× (5.97–6.01) | 0.40× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.02–1.03) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.50× (1.49–1.51) | 0.73× (0.73–0.74) | 6.96× (6.94–6.99) | 0.44× (0.44–0.45) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.51× (0.50–0.53) | 0.47× (0.45–0.50) | 1.16× (1.09–1.23) | 0.79× (0.75–0.83) | 3.78× (3.64–3.93) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.37× (0.36–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.49–0.52) | 0.42× (0.40–0.45) | 0.91× (0.87–0.96) | 0.75× (0.72–0.77) | 2.32× (2.24–2.41) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 1,073 | 0.94 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,814 | 0.99 | 1.10× (1.02–1.20) | 83% | 1.07× (1.03–1.12) | 1.12× (1.07–1.17) |
| 4: all 4 CPUs, sharing SMT siblings | 2,351 | 1.35 | 1.44× (1.41–1.46) | 55% | 1.59× (1.44–1.74) | 2.05× (1.92–2.20) |

**Best:** mibz2 at 4 threads (2,351 MB/s); lbzip2 at 4 threads (228 MB/s); pbz2 at 4 threads (377 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.98, mibz2 4t 1.19, lbzip2 1t 0.08, lbzip2 2t 0.24, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.46, pbz2 4t 0.49. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 25%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.17 | 0.01 | 0.07 | 0.089 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4156 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.69 | 9.0% |
| MTF + RLE2 | 1.49 | 19.1% |
| T-vector build | 1.43 | 18.4% |
| walk (the one each build uses) | 3.77 | 48.6% |
| of which: segment assembly | 0.20 | 2.6% |
| RLE1 | 0.11 | 1.5% |
| CRC | 0.26 | 3.4% |
| **total** | 7.76 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.313 | 0.742 | (in its total) | 2.43× (2.35–2.50) |  |
| walk | 0.752 | 1.702 | (in its total) | 2.34× (2.24–2.45) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.040 | 0.049 | (in its total) | 1.23× (1.15–1.31) |  |
| inverse BWT, total | 1.106 | 2.492 | 1.401 | 2.32× (2.23–2.42) | 1.30× (1.26–1.35) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 28m31s ± 3m22s |
| 4 threads | 13m01s ± 1m50s |
| 4 threads, the sample's overlap gap as a fixed cost | 6m24s ± 55.9s |
| the scanner alone (its serial part) | 4m39s ± 26.3s |
| the workers alone, over 4 | 6m24s ± 55.9s |

At 4 threads the workers bound it. Per byte: the scanner 2.7 ns a byte of bz2, the workers 0.84 ns a byte of output at 4 threads (CPU, summed over them), 0.78 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4156.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

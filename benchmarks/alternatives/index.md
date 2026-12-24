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

The latest record: [`2c31359`](<https://github.com/lmmx/mibz2/commit/2c31359e6e0589d1bc6bab1344c6971ae66de713>) (2026-12-24).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51624264997>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.341 s | 615 | 4.0 | 4.43× (4.41–4.45) | 10.08× (10.04–10.12) | 10.37× (10.34–10.40) | 11.28× (11.24–11.32) | 10.20× (10.14–10.26) | 11.10× (11.04–11.15) | 10.38× (10.33–10.43) | 3.27× (3.25–3.28) | 3.82× (3.81–3.84) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.269 s | 779 | 5.9 | 3.16× (2.98–3.34) | 6.67× (6.43–6.93) | 7.84× (7.40–8.31) | 7.59× (7.24–7.95) | 6.83× (6.53–7.14) | 13.85× (13.22–14.50) | 12.95× (12.39–13.55) | 4.08× (3.90–4.26) | 4.77× (4.56–5.00) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.143 s | 1,468 | 5.8 | 4.93× (4.88–4.98) | 7.49× (7.44–7.55) | 9.36× (9.26–9.46) | 8.48× (8.37–8.58) | 8.51× (8.42–8.60) | 26.30× (25.94–26.66) | 24.61× (24.25–24.96) | 7.74× (7.65–7.83) | 9.07× (8.96–9.17) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,130 | 2.4 | 0.69× (0.68–0.69) | 4.14× (3.96–4.33) | 5.20× (5.04–5.37) | 4.11× (4.08–4.13) | 7.18× (7.10–7.27) | 3.43× (3.40–3.46) | 3.06× (3.03–3.08) | 1.16× (1.14–1.17) | 1.73× (1.72–1.75) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 955 | 2.9 | 0.56× (0.55–0.58) | 2.93× (2.89–2.96) | 5.82× (5.69–5.95) | 3.49× (3.45–3.52) | 6.00× (5.95–6.05) | 2.89× (2.86–2.93) | 2.58× (2.55–2.61) | 0.98× (0.96–1.00) | 1.46× (1.45–1.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 915 | 3.0 | 0.54× (0.53–0.55) | 2.82× (2.77–2.86) | 5.67× (5.49–5.85) | 3.35× (3.30–3.40) | 5.84× (5.74–5.93) | 2.77× (2.73–2.81) | 2.47× (2.43–2.51) | 0.94× (0.92–0.96) | 1.40× (1.38–1.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 650 | 4.0 | 3.25× (3.12–3.38) | 3.36× (3.30–3.41) | 4.30× (4.23–4.36) | 4.21× (4.15–4.28) | 4.63× (4.55–4.72) | 2.84× (2.79–2.89) | 2.34× (2.30–2.38) | 2.23× (2.20–2.26) | 3.34× (3.29–3.39) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 922 | 5.2 | 2.44× (2.22–2.68) | 2.95× (2.76–3.16) | 4.28× (4.09–4.47) | 3.59× (3.30–3.89) | 5.02× (4.78–5.28) | 3.99× (3.81–4.19) | 3.30× (3.14–3.46) | 3.14× (2.99–3.29) | 4.71× (4.48–4.94) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 805 | 10.3 | 1.93× (1.87–2.00) | 2.12× (2.02–2.22) | 3.09× (2.98–3.21) | 2.33× (2.23–2.45) | 4.12× (4.01–4.24) | 3.59× (3.49–3.68) | 2.96× (2.88–3.04) | 2.82× (2.74–2.89) | 4.22× (4.12–4.33) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.118 s | 68 | 36.6 | 1.48× (1.46–1.49) | 3.01× (2.98–3.04) | 2.66× (2.61–2.70) | 2.71× (2.68–2.74) | 3.15× (3.12–3.18) | 3.46× (3.43–3.48) | 3.54× (3.50–3.57) | 1.35× (1.34–1.37) | 1.57× (1.53–1.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.069 s | 116 | 40.3 | 1.47× (1.42–1.52) | 2.92× (2.85–2.99) | 2.74× (2.66–2.82) | 3.53× (3.38–3.68) | 3.38× (3.30–3.47) | 5.80× (5.64–5.96) | 5.93× (5.77–6.10) | 2.27× (2.21–2.34) | 2.63× (2.55–2.71) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.060 s | 133 | 55.6 | 1.48× (1.45–1.52) | 2.44× (2.36–2.52) | 2.42× (2.29–2.56) | 2.92× (2.87–2.97) | 3.26× (3.20–3.31) | 6.84× (6.74–6.94) | 7.00× (6.89–7.11) | 2.68× (2.63–2.73) | 3.10× (3.02–3.18) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.132 s | 73 | 34.1 | 1.56× (1.54–1.59) | 3.41× (3.36–3.47) | 2.78× (2.73–2.83) | 2.86× (2.82–2.91) | 3.36× (3.30–3.42) | 3.95× (3.88–4.02) | 4.30× (4.24–4.36) | 1.52× (1.50–1.55) | 1.83× (1.80–1.86) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 121 | 38.1 | 1.45× (1.40–1.51) | 3.14× (3.03–3.26) | 2.72× (2.60–2.84) | 3.86× (3.74–3.99) | 3.39× (3.28–3.51) | 6.54× (6.32–6.77) | 7.11× (6.87–7.37) | 2.52× (2.43–2.61) | 3.03× (2.93–3.14) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 145 | 54.4 | 1.62× (1.58–1.66) | 2.61× (2.54–2.69) | 2.57× (2.51–2.64) | 3.43× (3.37–3.48) | 3.24× (3.17–3.30) | 7.93× (7.79–8.07) | 8.62× (8.46–8.79) | 3.05× (3.00–3.11) | 3.67× (3.61–3.74) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 889 | 3.2 | 0.80× (0.79–0.81) | 3.72× (3.52–3.93) | 5.32× (5.23–5.41) | 3.74× (3.68–3.81) | 8.24× (8.08–8.40) | 3.05× (3.00–3.10) | 2.81× (2.76–2.85) | 1.19× (1.17–1.22) | 1.83× (1.80–1.87) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 687 | 4.2 | 0.55× (0.54–0.56) | 2.83× (2.78–2.88) | 4.91× (4.78–5.04) | 2.95× (2.89–3.00) | 6.41× (6.26–6.56) | 2.36× (2.32–2.41) | 2.18× (2.14–2.22) | 0.92× (0.91–0.94) | 1.42× (1.40–1.45) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 658 | 4.3 | 0.54× (0.52–0.56) | 2.73× (2.70–2.75) | 4.66× (4.62–4.70) | 2.83× (2.80–2.85) | 6.11× (6.05–6.18) | 2.27× (2.25–2.29) | 2.09× (2.07–2.11) | 0.89× (0.87–0.90) | 1.36× (1.35–1.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.058 s | 272 | 9.3 | 2.57× (2.55–2.60) | 5.07× (5.00–5.14) | 5.53× (5.47–5.59) | 5.51× (5.47–5.56) | 5.74× (5.69–5.80) | 6.28× (6.24–6.32) | 5.93× (5.88–5.97) | 1.94× (1.92–1.95) | 2.43× (2.41–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 354 | 12.9 | 1.78× (1.57–2.00) | 3.52× (3.22–3.85) | 4.15× (3.79–4.55) | 4.32× (3.88–4.81) | 4.42× (3.97–4.92) | 7.65× (6.88–8.50) | 7.22× (6.47–8.05) | 2.36× (2.12–2.63) | 2.96× (2.65–3.31) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 392 | 21.2 | 1.70× (1.64–1.76) | 2.64× (2.53–2.76) | 3.50× (3.41–3.59) | 3.67× (3.58–3.77) | 4.00× (3.93–4.08) | 8.98× (8.78–9.18) | 8.47× (8.29–8.66) | 2.77× (2.71–2.83) | 3.48× (3.40–3.55) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.41× (4.39–4.43) | 10.02× (9.98–10.06) | 10.30× (10.27–10.33) | 11.22× (11.18–11.26) | 10.14× (10.09–10.20) | 11.03× (10.98–11.09) | 10.33× (10.28–10.37) | 3.25× (3.24–3.27) | 3.80× (3.78–3.81) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.14× (3.12–3.15) | 7.02× (6.96–7.08) | 7.44× (7.32–7.56) | 8.09× (8.03–8.14) | 6.96× (6.93–7.00) | 7.49× (7.46–7.53) | 7.01× (6.97–7.05) | 2.21× (2.20–2.22) | 2.58× (2.56–2.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.07× (5.00–5.14) | 8.50× (8.38–8.63) | 9.23× (9.06–9.40) | 9.65× (9.53–9.78) | 8.54× (8.41–8.66) | 7.71× (7.63–7.79) | 7.22× (7.14–7.29) | 2.27× (2.24–2.30) | 2.65× (2.62–2.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.74× (3.70–3.78) | 4.67× (4.61–4.72) | 3.81× (3.79–3.83) | 6.59× (6.53–6.66) | 3.19× (3.17–3.22) | 2.86× (2.84–2.89) | 1.15× (1.13–1.16) | 1.23× (1.19–1.27) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.58–0.62) | 2.96× (2.92–3.00) | 5.18× (5.12–5.24) | 3.18× (3.15–3.21) | 5.38× (5.33–5.44) | 2.63× (2.60–2.66) | 2.35× (2.32–2.38) | 0.94× (0.93–0.96) | 1.01× (0.97–1.05) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 3.14× (3.08–3.20) | 5.01× (4.94–5.09) | 3.09× (3.04–3.14) | 5.27× (5.18–5.37) | 2.55× (2.51–2.59) | 2.28× (2.25–2.32) | 0.92× (0.90–0.94) | 0.98× (0.95–1.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.12× (3.00–3.24) | 3.07× (3.03–3.12) | 3.85× (3.79–3.91) | 4.02× (3.96–4.08) | 4.42× (4.34–4.50) | 2.73× (2.68–2.78) | 2.26× (2.23–2.29) | 2.16× (2.13–2.18) | 3.01× (2.96–3.06) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.36–2.43) | 2.71× (2.66–2.77) | 3.26× (3.21–3.31) | 3.42× (3.24–3.61) | 3.60× (3.55–3.65) | 2.13× (2.09–2.16) | 1.76× (1.74–1.78) | 1.68× (1.66–1.71) | 2.35× (2.31–2.40) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.12× (2.03–2.21) | 1.85× (1.77–1.94) | 2.29× (2.19–2.40) | 2.18× (2.10–2.26) | 2.20× (2.12–2.29) | 1.08× (1.03–1.12) | 0.89× (0.86–0.93) | 0.85× (0.82–0.88) | 1.19× (1.14–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.46–1.49) | 2.92× (2.89–2.95) | 2.61× (2.57–2.64) | 2.68× (2.65–2.71) | 3.12× (3.09–3.15) | 3.42× (3.39–3.44) | 3.49× (3.46–3.53) | 1.35× (1.33–1.36) | 1.52× (1.50–1.54) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.41–1.43) | 2.82× (2.77–2.87) | 2.46× (2.44–2.49) | 3.27× (3.24–3.31) | 2.91× (2.88–2.94) | 3.10× (3.07–3.14) | 3.17× (3.13–3.21) | 1.22× (1.21–1.24) | 1.38× (1.36–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.63× (1.59–1.67) | 2.58× (2.54–2.61) | 2.10× (2.07–2.13) | 2.87× (2.82–2.92) | 2.72× (2.69–2.75) | 2.26× (2.23–2.29) | 2.31× (2.28–2.34) | 0.89× (0.88–0.91) | 1.01× (0.99–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.53–1.58) | 3.34× (3.29–3.40) | 2.72× (2.67–2.77) | 2.83× (2.79–2.88) | 3.32× (3.26–3.38) | 3.91× (3.84–3.98) | 4.25× (4.19–4.31) | 1.51× (1.49–1.54) | 1.79× (1.76–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.45–1.49) | 3.13× (3.08–3.17) | 2.55× (2.51–2.59) | 3.56× (3.49–3.62) | 3.04× (3.00–3.07) | 3.50× (3.46–3.55) | 3.81× (3.75–3.86) | 1.36× (1.34–1.38) | 1.60× (1.58–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.75× (1.71–1.79) | 2.77× (2.71–2.83) | 2.12× (2.08–2.17) | 3.05× (2.98–3.12) | 2.76× (2.70–2.83) | 2.46× (2.41–2.52) | 2.68× (2.62–2.74) | 0.95× (0.93–0.97) | 1.13× (1.10–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.85) | 3.20× (3.16–3.25) | 4.20× (4.11–4.28) | 3.34× (3.29–3.38) | 7.16× (7.04–7.27) | 2.75× (2.71–2.79) | 2.54× (2.51–2.57) | 1.16× (1.14–1.18) | 1.14× (1.10–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.59–0.61) | 2.39× (2.35–2.43) | 4.08× (4.02–4.15) | 2.63× (2.59–2.67) | 5.48× (5.36–5.61) | 2.08× (2.05–2.12) | 1.93× (1.90–1.96) | 0.88× (0.87–0.90) | 0.87× (0.84–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.55–0.59) | 2.55× (2.51–2.60) | 3.95× (3.91–4.00) | 2.60× (2.56–2.63) | 5.36× (5.30–5.42) | 2.05× (2.03–2.07) | 1.90× (1.88–1.92) | 0.87× (0.85–0.89) | 0.85× (0.83–0.88) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.52× (2.50–2.55) | 4.84× (4.78–4.89) | 5.28× (5.24–5.33) | 5.37× (5.32–5.41) | 5.59× (5.54–5.65) | 6.11× (6.07–6.14) | 5.77× (5.72–5.81) | 1.91× (1.89–1.92) | 2.32× (2.31–2.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.92× (1.91–1.93) | 3.66× (3.61–3.72) | 4.03× (3.94–4.12) | 4.43× (4.38–4.48) | 4.13× (4.10–4.16) | 4.39× (4.35–4.43) | 4.14× (4.10–4.18) | 1.37× (1.35–1.38) | 1.67× (1.66–1.68) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.80× (1.74–1.86) | 2.76× (2.70–2.82) | 3.02× (2.96–3.09) | 3.24× (3.17–3.31) | 3.08× (3.02–3.15) | 2.69× (2.64–2.74) | 2.54× (2.49–2.59) | 0.84× (0.82–0.86) | 1.02× (1.01–1.04) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.51× (0.50–0.53) | 1.68× (1.67–1.68) | 1.36× (1.35–1.36) | 18.96× (18.92–19.01) | 0.47× (0.46–0.47) | 0.50× (0.49–0.50) | 0.74× (0.73–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.34–0.37) | 0.53× (0.45–0.63) | 0.74× (0.71–0.77) | 0.62× (0.59–0.64) | 5.83× (5.61–6.07) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.83–0.86) | 1.57× (1.32–1.88) | 1.51× (1.49–1.53) | 1.33× (1.29–1.36) | 8.75× (8.65–8.86) | 0.21× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.91–0.92) | 0.91× (0.91–0.92) | 4.81× (4.80–4.83) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.93) | 4.80× (4.78–4.82) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.77–4.80) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.57) | 2.18× (2.16–2.20) | 0.87× (0.86–0.88) | 10.30× (10.20–10.41) | 0.86× (0.85–0.87) | 0.89× (0.88–0.91) | 0.96× (0.95–0.98) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.78× (0.72–0.83) | 1.67× (1.63–1.72) | 0.85× (0.82–0.87) | 6.06× (5.90–6.23) | 0.50× (0.49–0.52) | 0.52× (0.51–0.54) | 0.56× (0.55–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.70) | 0.77× (0.73–0.81) | 1.22× (1.17–1.27) | 0.75× (0.72–0.79) | 3.54× (3.40–3.69) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.33× (0.32–0.33) | 1.20× (1.20–1.20) | 0.76× (0.76–0.76) | 5.30× (5.29–5.32) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.55× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.58) | 0.44× (0.41–0.47) | 0.99× (0.98–1.01) | 0.79× (0.77–0.82) | 3.45× (3.39–3.51) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.71–0.74) | 0.50× (0.50–0.51) | 0.97× (0.95–0.98) | 0.92× (0.90–0.94) | 2.82× (2.76–2.87) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.28× (0.27–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.21–1.22) | 0.86× (0.85–0.87) | 5.36× (5.33–5.39) | 0.34× (0.34–0.35) | 0.36× (0.35–0.37) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.52–0.55) | 0.42× (0.40–0.44) | 0.93× (0.92–0.95) | 0.78× (0.75–0.80) | 3.21× (3.16–3.26) | 0.21× (0.20–0.21) | 0.22× (0.21–0.22) | 0.32× (0.32–0.33) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.67) | 0.52× (0.49–0.56) | 0.87× (0.85–0.89) | 0.85× (0.81–0.89) | 2.50× (2.43–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.27× (1.26–1.28) | 0.91× (0.91–0.92) | 6.35× (6.32–6.38) | 0.43× (0.43–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.90× (0.89–0.90) | 6.11× (6.07–6.14) | 0.41× (0.41–0.41) | 0.43× (0.43–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.88× (0.88–0.89) | 6.07× (6.04–6.09) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.74× (0.73–0.74) | 7.00× (6.97–7.03) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.51–0.54) | 0.46× (0.42–0.50) | 1.16× (1.12–1.19) | 0.80× (0.76–0.83) | 3.87× (3.75–4.00) | 0.24× (0.24–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.49–0.51) | 0.49× (0.45–0.54) | 0.91× (0.88–0.93) | 0.75× (0.72–0.78) | 2.33× (2.28–2.38) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 615 | 1.64 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 779 | 2.41 | 1.47× (1.46–1.48) | 62% | 1.03× (1.02–1.04) | 1.05× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,468 | 2.36 | 1.43× (1.41–1.45) | 59% | 1.22× (1.21–1.22) | 1.65× (1.62–1.67) |

**Best:** mibz2 at 4 threads (1,468 MB/s); lbzip2 at 4 threads (195 MB/s); pbz2 at 4 threads (296 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.72, mibz2 4t 1.20, lbzip2 1t 0.09, lbzip2 2t 0.37, lbzip2 4t 0.54, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 14%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.34 | 0.03 | 0.07 | 0.143 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2445 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.55 | 8.6% |
| MTF + RLE2 | 1.20 | 18.9% |
| T-vector build | 1.15 | 18.1% |
| walk (the one each build uses) | 3.17 | 50.0% |
| of which: segment assembly | 0.11 | 1.8% |
| RLE1 | 0.09 | 1.5% |
| CRC | 0.19 | 3.1% |
| **total** | 6.34 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.484 | 1.303 | (in its total) | 2.70× (2.67–2.72) |  |
| walk | 1.237 | 2.639 | (in its total) | 2.14× (2.12–2.16) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.057 | (in its total) | 1.28× (1.26–1.29) |  |
| inverse BWT, total | 1.766 | 3.999 | 3.297 | 2.27× (2.25–2.29) | 1.87× (1.85–1.88) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 49m42s ± 5m56s |
| 4 threads | 20m58s ± 2m57s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m22s ± 1m47s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 12m22s ± 1m47s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 1.62 ns a byte of output at 4 threads (CPU, summed over them), 1.39 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2445.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

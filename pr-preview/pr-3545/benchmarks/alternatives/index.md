# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3545/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`6c86a96`](<https://github.com/lmmx/mibz2/commit/6c86a9648a027c5ef7c033a6648f069cf6577511>) (2026-12-16).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49680948919>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.284 s | 737 | 3.7 | 4.68× (4.63–4.73) | 10.81× (10.70–10.92) | 11.51× (11.37–11.65) | 12.74× (12.61–12.87) | 11.51× (11.41–11.62) | 12.10× (11.96–12.25) | 11.72× (11.60–11.85) | 3.70× (3.65–3.74) | 3.29× (3.25–3.32) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.218 s | 962 | 5.5 | 3.33× (3.17–3.50) | 7.28× (6.92–7.66) | 8.77× (8.33–9.23) | 8.73× (8.31–9.18) | 7.87× (7.49–8.26) | 15.54× (14.79–16.31) | 15.05× (14.33–15.81) | 4.74× (4.52–4.98) | 4.22× (4.02–4.42) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.133 s | 1,583 | 6.2 | 4.74× (4.68–4.79) | 8.79× (8.73–8.86) | 10.27× (10.17–10.37) | 10.26× (10.15–10.38) | 10.04× (9.95–10.14) | 26.19× (25.88–26.50) | 25.37× (25.09–25.65) | 8.00× (7.91–8.08) | 7.11× (7.05–7.18) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,379 | 2.2 | 0.70× (0.68–0.72) | 3.50× (3.44–3.57) | 4.98× (4.88–5.09) | 4.17× (4.12–4.23) | 7.22× (7.13–7.32) | 3.15× (3.10–3.20) | 3.19× (3.14–3.24) | 1.28× (1.25–1.32) | 1.42× (1.39–1.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,140 | 2.7 | 0.52× (0.51–0.53) | 2.91× (2.85–2.97) | 5.76× (5.52–6.00) | 3.49× (3.42–3.56) | 5.95× (5.80–6.10) | 2.62× (2.57–2.67) | 2.65× (2.60–2.70) | 1.07× (1.04–1.09) | 1.18× (1.15–1.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,159 | 2.6 | 0.53× (0.51–0.54) | 2.94× (2.86–3.02) | 5.74× (5.50–6.00) | 3.52× (3.44–3.60) | 5.98× (5.83–6.15) | 2.64× (2.56–2.71) | 2.67× (2.60–2.74) | 1.07× (1.05–1.10) | 1.19× (1.15–1.22) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 698 | 4.1 | 2.82× (2.76–2.88) | 3.61× (3.54–3.68) | 4.37× (4.29–4.46) | 4.68× (4.60–4.76) | 5.15× (5.06–5.24) | 3.45× (3.40–3.50) | 3.18× (3.13–3.23) | 2.15× (2.12–2.19) | 2.23× (2.14–2.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,034 | 5.2 | 2.32× (2.21–2.44) | 3.28× (2.95–3.64) | 4.37× (4.16–4.58) | 3.87× (3.63–4.12) | 5.27× (5.01–5.55) | 5.00× (4.76–5.25) | 4.61× (4.38–4.85) | 3.12× (2.97–3.28) | 3.23× (3.07–3.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,077 | 9.1 | 2.05× (1.96–2.14) | 2.31× (2.22–2.41) | 3.35× (3.12–3.59) | 2.70× (2.51–2.91) | 4.72× (4.48–4.97) | 5.34× (5.10–5.59) | 4.92× (4.71–5.15) | 3.33× (3.15–3.52) | 3.45× (3.21–3.72) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 34.2 | 1.56× (1.55–1.56) | 3.42× (3.39–3.45) | 3.13× (3.09–3.17) | 3.20× (3.19–3.22) | 3.52× (3.51–3.54) | 3.88× (3.87–3.90) | 3.98× (3.95–4.01) | 1.42× (1.41–1.42) | 1.42× (1.42–1.43) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 141 | 36.4 | 1.57× (1.54–1.60) | 3.57× (3.26–3.90) | 3.40× (3.31–3.50) | 4.24× (4.08–4.40) | 3.85× (3.79–3.92) | 6.83× (6.72–6.95) | 7.00× (6.87–7.13) | 2.49× (2.45–2.54) | 2.50× (2.46–2.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.047 s | 172 | 49.5 | 1.66× (1.63–1.69) | 3.30× (3.22–3.39) | 3.17× (3.06–3.28) | 3.88× (3.81–3.96) | 3.93× (3.84–4.02) | 8.31× (8.12–8.51) | 8.51× (8.28–8.75) | 3.03× (2.96–3.10) | 3.04× (2.97–3.12) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 83 | 32.8 | 1.55× (1.54–1.56) | 3.69× (3.65–3.73) | 3.16× (3.12–3.20) | 3.24× (3.22–3.26) | 3.64× (3.61–3.67) | 4.43× (4.41–4.46) | 4.69× (4.66–4.73) | 1.59× (1.58–1.60) | 1.67× (1.66–1.68) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 35.1 | 1.50× (1.44–1.56) | 3.58× (3.42–3.74) | 3.26× (3.15–3.38) | 4.43× (4.25–4.61) | 3.77× (3.64–3.92) | 7.77× (7.50–8.05) | 8.22× (7.93–8.52) | 2.79× (2.69–2.89) | 2.92× (2.82–3.03) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 180 | 49.5 | 1.69× (1.63–1.74) | 3.49× (3.43–3.56) | 3.15× (3.04–3.28) | 4.20× (4.09–4.32) | 3.80× (3.71–3.88) | 9.56× (9.33–9.78) | 10.11× (9.88–10.35) | 3.43× (3.35–3.51) | 3.60× (3.52–3.67) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,093 | 2.9 | 0.81× (0.79–0.84) | 3.32× (3.22–3.43) | 4.68× (4.38–5.00) | 3.75× (3.63–3.89) | 8.16× (7.88–8.45) | 2.86× (2.77–2.95) | 2.91× (2.82–3.01) | 1.22× (1.16–1.28) | 1.14× (1.10–1.17) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 848 | 3.8 | 0.50× (0.50–0.51) | 2.60× (2.56–2.64) | 5.27× (5.19–5.36) | 2.94× (2.89–2.99) | 6.34× (6.24–6.45) | 2.23× (2.20–2.26) | 2.27× (2.24–2.31) | 0.95× (0.93–0.97) | 0.89× (0.87–0.90) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 851 | 3.7 | 0.51× (0.51–0.52) | 2.62× (2.58–2.67) | 5.05× (4.78–5.34) | 3.00× (2.95–3.05) | 6.42× (6.30–6.55) | 2.25× (2.21–2.29) | 2.29× (2.25–2.34) | 0.96× (0.93–0.99) | 0.89× (0.88–0.91) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 309 | 9.0 | 2.31× (2.26–2.35) | 4.88× (4.77–4.99) | 5.53× (5.43–5.64) | 5.62× (5.51–5.74) | 5.70× (5.58–5.82) | 5.87× (5.75–6.00) | 5.72× (5.59–5.85) | 1.85× (1.82–1.89) | 1.76× (1.72–1.80) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 448 | 11.7 | 1.85× (1.78–1.92) | 4.01× (3.72–4.33) | 4.88× (4.64–5.13) | 5.02× (4.78–5.26) | 5.04× (4.85–5.24) | 8.40× (8.06–8.75) | 8.18× (7.86–8.51) | 2.65× (2.55–2.76) | 2.52× (2.42–2.61) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 518 | 18.3 | 1.89× (1.84–1.95) | 3.34× (3.27–3.43) | 4.35× (4.21–4.51) | 4.62× (4.51–4.73) | 4.80× (4.68–4.93) | 9.87× (9.60–10.15) | 9.62× (9.35–9.88) | 3.12× (3.03–3.20) | 2.96× (2.88–3.04) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.66× (4.61–4.71) | 10.74× (10.63–10.85) | 11.43× (11.30–11.56) | 12.67× (12.54–12.80) | 11.45× (11.35–11.55) | 12.03× (11.89–12.17) | 11.66× (11.54–11.78) | 3.68× (3.64–3.72) | 3.26× (3.22–3.30) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.23× (3.19–3.28) | 7.52× (7.39–7.65) | 8.25× (8.13–8.38) | 9.03× (8.88–9.17) | 7.78× (7.67–7.90) | 8.08× (7.94–8.22) | 7.83× (7.70–7.96) | 2.47× (2.43–2.51) | 2.19× (2.16–2.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.67× (4.62–4.72) | 9.52× (9.42–9.62) | 10.19× (10.11–10.27) | 11.11× (11.00–11.21) | 9.91× (9.82–10.01) | 7.24× (7.16–7.32) | 7.01× (6.94–7.09) | 2.21× (2.19–2.24) | 1.96× (1.94–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.72–0.75) | 3.18× (3.12–3.24) | 4.30× (4.24–4.35) | 3.86× (3.81–3.90) | 6.59× (6.51–6.67) | 2.93× (2.89–2.98) | 2.97× (2.93–3.02) | 1.26× (1.23–1.29) | 0.91× (0.89–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.64× (2.60–2.68) | 5.04× (4.95–5.14) | 3.17× (3.13–3.22) | 5.34× (5.24–5.44) | 2.39× (2.36–2.43) | 2.42× (2.39–2.46) | 1.02× (1.00–1.05) | 0.74× (0.73–0.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.54–0.57) | 3.03× (2.95–3.11) | 5.13× (5.00–5.27) | 3.26× (3.19–3.33) | 5.46× (5.33–5.60) | 2.46× (2.40–2.53) | 2.49× (2.43–2.55) | 1.05× (1.03–1.08) | 0.76× (0.74–0.79) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.72× (2.66–2.78) | 3.32× (3.26–3.39) | 3.90× (3.83–3.97) | 4.48× (4.39–4.56) | 4.91× (4.82–5.01) | 3.32× (3.26–3.38) | 3.06× (3.00–3.11) | 2.09× (2.06–2.12) | 2.08× (2.04–2.11) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.37× (2.33–2.42) | 2.85× (2.79–2.91) | 3.39× (3.33–3.44) | 3.65× (3.59–3.70) | 4.03× (3.96–4.10) | 2.63× (2.59–2.67) | 2.42× (2.39–2.46) | 1.66× (1.62–1.69) | 1.65× (1.62–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.05–2.21) | 2.01× (1.92–2.09) | 2.43× (2.34–2.53) | 2.38× (2.29–2.47) | 2.56× (2.47–2.64) | 1.51× (1.46–1.56) | 1.39× (1.34–1.44) | 0.95× (0.91–0.99) | 0.94× (0.91–0.98) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.55× (1.54–1.55) | 3.32× (3.31–3.34) | 3.04× (3.02–3.05) | 3.17× (3.15–3.18) | 3.48× (3.46–3.49) | 3.83× (3.82–3.85) | 3.93× (3.90–3.95) | 1.41× (1.40–1.41) | 1.39× (1.38–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.53× (1.52–1.53) | 3.31× (3.30–3.32) | 3.02× (3.00–3.04) | 3.88× (3.85–3.90) | 3.36× (3.35–3.37) | 3.61× (3.59–3.62) | 3.69× (3.67–3.72) | 1.33× (1.32–1.33) | 1.31× (1.30–1.31) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.79× (1.73–1.85) | 3.39× (3.29–3.49) | 2.88× (2.80–2.96) | 3.74× (3.62–3.87) | 3.37× (3.28–3.47) | 2.65× (2.57–2.73) | 2.71× (2.63–2.80) | 0.97× (0.95–1.00) | 0.96× (0.93–0.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.53–1.55) | 3.60× (3.56–3.64) | 3.08× (3.05–3.12) | 3.21× (3.18–3.23) | 3.60× (3.57–3.63) | 4.38× (4.36–4.41) | 4.64× (4.60–4.67) | 1.58× (1.57–1.59) | 1.59× (1.58–1.60) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.44–1.53) | 3.50× (3.40–3.59) | 3.00× (2.91–3.09) | 4.05× (3.94–4.16) | 3.40× (3.30–3.50) | 4.05× (3.94–4.17) | 4.29× (4.17–4.41) | 1.46× (1.42–1.51) | 1.47× (1.43–1.51) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.76–1.86) | 3.62× (3.55–3.69) | 2.76× (2.70–2.82) | 3.83× (3.72–3.94) | 3.32× (3.26–3.39) | 2.91× (2.86–2.97) | 3.08× (3.02–3.14) | 1.05× (1.03–1.07) | 1.06× (1.04–1.08) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.83–0.86) | 2.83× (2.78–2.88) | 3.94× (3.84–4.03) | 3.33× (3.24–3.43) | 7.05× (6.88–7.23) | 2.57× (2.51–2.64) | 2.62× (2.55–2.68) | 1.19× (1.14–1.24) | 0.87× (0.84–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.14× (2.11–2.17) | 4.14× (4.08–4.20) | 2.62× (2.57–2.67) | 5.44× (5.35–5.54) | 1.98× (1.96–2.01) | 2.01× (1.98–2.05) | 0.91× (0.89–0.94) | 0.67× (0.65–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.58) | 2.53× (2.43–2.64) | 4.16× (4.08–4.24) | 2.75× (2.69–2.80) | 5.67× (5.57–5.78) | 2.06× (2.03–2.10) | 2.10× (2.06–2.14) | 0.95× (0.92–0.98) | 0.70× (0.69–0.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.22–2.31) | 4.67× (4.58–4.76) | 5.32× (5.21–5.43) | 5.47× (5.37–5.58) | 5.55× (5.44–5.66) | 5.72× (5.60–5.84) | 5.57× (5.45–5.69) | 1.83× (1.79–1.86) | 1.70× (1.67–1.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.85–1.89) | 3.86× (3.78–3.94) | 4.56× (4.48–4.64) | 4.84× (4.76–4.92) | 4.45× (4.38–4.52) | 4.47× (4.40–4.53) | 4.35× (4.29–4.42) | 1.43× (1.41–1.45) | 1.33× (1.31–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.99× (1.93–2.05) | 3.37× (3.29–3.45) | 3.71× (3.61–3.83) | 4.06× (3.96–4.16) | 3.78× (3.69–3.87) | 2.87× (2.81–2.94) | 2.80× (2.74–2.86) | 0.92× (0.90–0.94) | 0.85× (0.84–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.55× (0.54–0.55) | 0.51× (0.49–0.53) | 1.70× (1.69–1.70) | 1.37× (1.36–1.38) | 19.14× (19.11–19.18) | 0.47× (0.47–0.47) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 51 MB | 0.37× (0.36–0.38) | 0.58× (0.51–0.66) | 0.76× (0.74–0.79) | 0.64× (0.62–0.66) | 6.05× (5.88–6.23) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.83–0.85) | 1.19× (1.03–1.37) | 1.47× (1.45–1.49) | 1.32× (1.29–1.34) | 8.79× (8.70–8.89) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.92) | 0.91× (0.91–0.91) | 4.81× (4.80–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.92) | 4.80× (4.79–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.54× (0.52–0.57) | 2.19× (2.18–2.21) | 0.87× (0.86–0.87) | 10.36× (10.31–10.40) | 0.86× (0.85–0.86) | 0.89× (0.89–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.68–0.72) | 0.70× (0.65–0.75) | 1.67× (1.63–1.71) | 0.84× (0.82–0.86) | 6.04× (5.90–6.19) | 0.50× (0.48–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.66–0.72) | 0.74× (0.69–0.79) | 1.21× (1.18–1.25) | 0.76× (0.74–0.78) | 3.63× (3.51–3.76) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.76× (0.76–0.76) | 5.29× (5.28–5.30) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.42× (0.39–0.46) | 1.01× (0.99–1.03) | 0.80× (0.78–0.82) | 3.47× (3.42–3.52) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.70–0.73) | 0.52× (0.51–0.52) | 0.98× (0.97–0.98) | 0.91× (0.88–0.93) | 2.84× (2.82–2.86) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.28× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.33× (5.31–5.34) | 0.34× (0.33–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.50–0.53) | 0.40× (0.38–0.43) | 0.92× (0.90–0.93) | 0.76× (0.73–0.79) | 3.14× (3.09–3.19) | 0.20× (0.19–0.20) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.67) | 0.51× (0.48–0.54) | 0.88× (0.86–0.89) | 0.89× (0.86–0.92) | 2.52× (2.48–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.46× (0.45–0.46) | 0.26× (0.25–0.28) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.36× (6.34–6.38) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.84–1.85) | 0.89× (0.89–0.90) | 6.12× (6.10–6.14) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.88× (0.88–0.88) | 6.05× (6.04–6.07) | 0.40× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.52) | 0.42× (0.42–0.43) | 1.53× (1.53–1.54) | 0.74× (0.74–0.75) | 7.10× (7.07–7.13) | 0.44× (0.43–0.44) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.51–0.55) | 0.47× (0.42–0.53) | 1.21× (1.16–1.26) | 0.81× (0.78–0.83) | 3.95× (3.80–4.10) | 0.24× (0.23–0.25) | 0.26× (0.25–0.27) | 0.39× (0.37–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.53× (0.51–0.54) | 0.49× (0.45–0.54) | 0.95× (0.93–0.98) | 0.79× (0.76–0.82) | 2.44× (2.37–2.50) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 737 | 1.36 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 962 | 2.04 | 1.49× (1.46–1.52) | 64% | 1.04× (1.03–1.05) | 1.03× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,583 | 2.28 | 1.66× (1.64–1.69) | 54% | 1.47× (1.47–1.48) | 1.66× (1.65–1.68) |

**Best:** mibz2 at 4 threads (1,583 MB/s); lbzip2 at 4 threads (181 MB/s); pbz2 at 4 threads (334 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.19, lbzip2 1t 0.04, lbzip2 2t 0.24, lbzip2 4t 0.27, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 15%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.36 | 0.01 | 0.07 | 0.133 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.3% |
| MTF + RLE2 | 1.12 | 15.8% |
| T-vector build | 1.06 | 14.9% |
| walk (the one each build uses) | 4.16 | 58.6% |
| of which: segment assembly | 0.21 | 3.0% |
| RLE1 | 0.13 | 1.8% |
| CRC | 0.10 | 1.3% |
| **total** | 7.09 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.371 | 0.935 | (in its total) | 2.52× (2.51–2.52) |  |
| walk | 1.447 | 2.761 | (in its total) | 1.91× (1.91–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.072 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.897 | 3.770 | 1.987 | 1.99× (1.98–1.99) | 1.05× (1.04–1.05) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 41m36s ± 5m02s |
| 4 threads | 19m14s ± 2m42s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m59s ± 1m51s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 12m59s ± 1m51s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.70 ns a byte of output at 4 threads (CPU, summed over them), 1.17 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 9 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

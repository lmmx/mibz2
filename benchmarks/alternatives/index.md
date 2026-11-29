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

The latest record: [`a63c63c`](<https://github.com/lmmx/mibz2/commit/a63c63c6b2a7353a302bfbe7dd95dc1602cd8af9>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46290194708>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.370 s | 566 | 6.9 | 3.63× (3.61–3.65) | 8.32× (8.25–8.39) | 8.86× (8.81–8.91) | 9.82× (9.77–9.87) | 8.91× (8.85–8.96) | 9.32× (9.28–9.37) | 9.04× (8.98–9.09) | 2.83× (2.82–2.85) | 2.53× (2.51–2.55) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.223 s | 941 | 8.0 | 3.30× (3.23–3.37) | 7.27× (7.04–7.52) | 8.60× (8.38–8.83) | 8.55× (8.35–8.75) | 7.76× (7.59–7.93) | 15.31× (14.97–15.65) | 14.84× (14.52–15.17) | 4.65× (4.55–4.76) | 4.16× (4.07–4.26) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.182 s | 1,150 | 12.7 | 3.44× (3.41–3.47) | 6.34× (6.25–6.42) | 7.42× (7.32–7.53) | 7.37× (7.26–7.49) | 7.20× (7.12–7.29) | 18.94× (18.75–19.13) | 18.36× (18.15–18.58) | 5.76× (5.69–5.82) | 5.15× (5.09–5.21) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,370 | 3.1 | 0.70× (0.68–0.71) | 3.50× (3.46–3.54) | 5.00× (4.94–5.06) | 4.14× (4.08–4.20) | 7.13× (7.05–7.21) | 3.13× (3.10–3.17) | 3.18× (3.14–3.22) | 1.23× (1.21–1.25) | 1.41× (1.40–1.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,156 | 3.8 | 0.53× (0.52–0.53) | 2.93× (2.88–2.98) | 5.92× (5.81–6.03) | 3.49× (3.43–3.56) | 5.96× (5.89–6.03) | 2.62× (2.58–2.67) | 2.66× (2.61–2.71) | 1.03× (1.01–1.05) | 1.18× (1.16–1.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,127 | 3.7 | 0.53× (0.52–0.54) | 2.91× (2.85–2.97) | 5.75× (5.56–5.95) | 3.47× (3.41–3.54) | 5.91× (5.82–6.01) | 2.60× (2.55–2.65) | 2.64× (2.58–2.69) | 1.02× (1.00–1.05) | 1.17× (1.15–1.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 679 | 6.0 | 2.90× (2.84–2.96) | 3.57× (3.50–3.63) | 4.29× (4.17–4.42) | 4.60× (4.52–4.68) | 5.08× (4.99–5.18) | 3.41× (3.35–3.47) | 3.12× (3.06–3.17) | 2.12× (2.06–2.18) | 2.18× (2.08–2.28) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,048 | 7.3 | 2.34× (2.02–2.70) | 3.22× (3.04–3.41) | 4.26× (3.63–4.99) | 3.93× (3.72–4.15) | 5.07× (4.39–5.84) | 4.86× (4.22–5.60) | 4.45× (3.85–5.13) | 3.02× (2.61–3.48) | 3.10× (2.67–3.60) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,077 | 12.5 | 2.15× (2.09–2.22) | 2.33× (2.26–2.41) | 3.42× (3.19–3.66) | 2.75× (2.63–2.88) | 4.67× (4.47–4.87) | 5.37× (5.18–5.57) | 4.91× (4.74–5.09) | 3.33× (3.20–3.47) | 3.43× (3.26–3.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.103 s | 78 | 50.6 | 1.50× (1.49–1.50) | 3.30× (3.27–3.34) | 2.97× (2.96–2.98) | 3.07× (3.07–3.08) | 3.40× (3.40–3.41) | 3.76× (3.75–3.77) | 3.89× (3.89–3.90) | 1.37× (1.37–1.37) | 1.38× (1.37–1.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 54.3 | 1.42× (1.33–1.51) | 3.27× (2.87–3.71) | 3.08× (2.89–3.27) | 3.76× (3.56–3.97) | 3.50× (3.30–3.72) | 6.22× (5.85–6.61) | 6.45× (6.08–6.84) | 2.27× (2.14–2.41) | 2.28× (2.15–2.42) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 165 | 73.5 | 1.58× (1.53–1.63) | 3.13× (3.06–3.21) | 2.99× (2.90–3.10) | 3.70× (3.62–3.77) | 3.70× (3.62–3.79) | 7.92× (7.73–8.11) | 8.21× (8.02–8.41) | 2.89× (2.82–2.96) | 2.91× (2.84–2.97) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.116 s | 83 | 47.5 | 1.52× (1.52–1.53) | 3.60× (3.58–3.62) | 3.10× (3.07–3.13) | 3.19× (3.18–3.20) | 3.59× (3.58–3.60) | 4.39× (4.38–4.40) | 4.69× (4.68–4.71) | 1.57× (1.57–1.58) | 1.66× (1.65–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 146 | 50.9 | 1.49× (1.46–1.53) | 3.72× (3.38–4.09) | 3.19× (3.11–3.27) | 4.33× (4.26–4.41) | 3.77× (3.73–3.81) | 7.77× (7.65–7.88) | 8.30× (8.18–8.42) | 2.78× (2.74–2.83) | 2.93× (2.89–2.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 177 | 71.5 | 1.64× (1.60–1.67) | 3.38× (3.31–3.45) | 3.07× (3.00–3.14) | 4.17× (4.02–4.33) | 3.68× (3.59–3.78) | 9.36× (9.17–9.56) | 10.01× (9.80–10.22) | 3.36× (3.29–3.43) | 3.53× (3.46–3.61) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,099 | 4.1 | 0.80× (0.78–0.82) | 3.37× (3.32–3.41) | 4.66× (4.61–4.72) | 3.74× (3.69–3.79) | 8.13× (8.01–8.25) | 2.86× (2.82–2.90) | 2.89× (2.85–2.94) | 1.22× (1.20–1.24) | 1.15× (1.13–1.16) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 855 | 5.4 | 0.51× (0.50–0.52) | 2.62× (2.55–2.68) | 5.33× (5.20–5.47) | 2.95× (2.88–3.03) | 6.31× (6.14–6.49) | 2.22× (2.17–2.27) | 2.24× (2.20–2.29) | 0.94× (0.92–0.97) | 0.89× (0.87–0.91) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 855 | 5.3 | 0.52× (0.51–0.54) | 2.65× (2.59–2.72) | 5.29× (5.02–5.57) | 2.99× (2.92–3.06) | 6.42× (6.26–6.58) | 2.24× (2.19–2.29) | 2.27× (2.22–2.32) | 0.95× (0.93–0.98) | 0.90× (0.88–0.92) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 0.054 s | 288 | 13.8 | 2.16× (2.15–2.16) | 4.53× (4.47–4.58) | 5.21× (5.17–5.25) | 5.24× (5.22–5.25) | 5.31× (5.29–5.34) | 5.50× (5.48–5.52) | 5.35× (5.33–5.37) | 1.72× (1.72–1.73) | 1.68× (1.67–1.68) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 0.035 s | 442 | 16.8 | 1.77× (1.64–1.91) | 3.70× (3.52–3.89) | 4.80× (4.46–5.18) | 5.04× (4.63–5.47) | 4.83× (4.49–5.20) | 8.22× (7.64–8.85) | 7.99× (7.44–8.60) | 2.58× (2.40–2.77) | 2.50× (2.33–2.69) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 0.031 s | 502 | 25.8 | 1.80× (1.75–1.86) | 3.21× (3.11–3.31) | 4.05× (3.88–4.22) | 4.53× (4.40–4.65) | 4.68× (4.54–4.82) | 9.61× (9.32–9.91) | 9.34× (9.06–9.64) | 3.01× (2.92–3.10) | 2.93× (2.84–3.02) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.62× (3.60–3.64) | 8.27× (8.21–8.34) | 8.81× (8.76–8.87) | 9.78× (9.73–9.83) | 8.87× (8.81–8.92) | 9.28× (9.23–9.33) | 9.00× (8.94–9.05) | 2.82× (2.81–2.84) | 2.51× (2.49–2.53) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.19× (3.16–3.21) | 7.40× (7.31–7.49) | 8.05× (7.98–8.13) | 8.80× (8.72–8.88) | 7.64× (7.57–7.70) | 7.91× (7.85–7.98) | 7.67× (7.60–7.75) | 2.41× (2.39–2.43) | 2.14× (2.12–2.16) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.22× (3.18–3.26) | 6.56× (6.47–6.65) | 7.01× (6.93–7.10) | 7.67× (7.57–7.77) | 6.84× (6.77–6.92) | 5.02× (4.95–5.09) | 4.87× (4.81–4.93) | 1.53× (1.51–1.55) | 1.36× (1.34–1.37) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.72–0.75) | 3.17× (3.14–3.19) | 4.26× (4.21–4.31) | 3.83× (3.78–3.87) | 6.52× (6.46–6.59) | 2.92× (2.89–2.96) | 2.96× (2.93–3.00) | 1.21× (1.19–1.22) | 0.90× (0.89–0.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.65× (2.60–2.69) | 5.07× (4.98–5.16) | 3.18× (3.13–3.23) | 5.36× (5.30–5.43) | 2.40× (2.36–2.44) | 2.43× (2.39–2.47) | 0.99× (0.97–1.01) | 0.74× (0.73–0.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 3.01× (2.92–3.10) | 5.14× (5.05–5.24) | 3.24× (3.18–3.31) | 5.44× (5.35–5.53) | 2.45× (2.40–2.49) | 2.48× (2.42–2.53) | 1.01× (0.98–1.04) | 0.75× (0.73–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.80× (2.74–2.85) | 3.29× (3.23–3.35) | 3.86× (3.78–3.94) | 4.40× (4.32–4.48) | 4.86× (4.77–4.95) | 3.28× (3.23–3.34) | 3.01× (2.96–3.06) | 2.06× (2.00–2.12) | 2.02× (1.97–2.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.49× (2.43–2.55) | 2.85× (2.80–2.91) | 3.46× (3.35–3.57) | 3.69× (3.60–3.78) | 4.06× (3.97–4.16) | 2.67× (2.61–2.73) | 2.45× (2.39–2.51) | 1.68× (1.63–1.73) | 1.65× (1.61–1.69) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.26× (2.19–2.34) | 2.01× (1.93–2.09) | 2.53× (2.44–2.62) | 2.46× (2.38–2.55) | 2.58× (2.49–2.68) | 1.55× (1.49–1.61) | 1.42× (1.37–1.48) | 0.97× (0.93–1.02) | 0.95× (0.91–1.00) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.49–1.49) | 3.21× (3.20–3.22) | 2.92× (2.90–2.93) | 3.04× (3.03–3.05) | 3.36× (3.36–3.37) | 3.71× (3.70–3.72) | 3.85× (3.84–3.86) | 1.36× (1.36–1.37) | 1.34× (1.34–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.45–1.46) | 3.16× (3.14–3.19) | 2.87× (2.86–2.89) | 3.66× (3.64–3.68) | 3.21× (3.19–3.22) | 3.45× (3.43–3.47) | 3.58× (3.56–3.60) | 1.27× (1.26–1.27) | 1.25× (1.24–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.72× (1.66–1.78) | 3.24× (3.15–3.33) | 2.75× (2.68–2.83) | 3.59× (3.51–3.67) | 3.22× (3.15–3.29) | 2.54× (2.49–2.60) | 2.64× (2.58–2.70) | 0.94× (0.91–0.96) | 0.92× (0.90–0.94) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.51× (1.51–1.52) | 3.53× (3.53–3.54) | 3.03× (3.02–3.04) | 3.16× (3.15–3.16) | 3.55× (3.54–3.56) | 4.34× (4.33–4.35) | 4.64× (4.62–4.65) | 1.57× (1.56–1.57) | 1.57× (1.57–1.57) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.46–1.51) | 3.47× (3.44–3.50) | 2.97× (2.95–2.99) | 4.00× (3.97–4.03) | 3.38× (3.36–3.40) | 4.04× (4.02–4.07) | 4.32× (4.30–4.34) | 1.46× (1.45–1.47) | 1.46× (1.45–1.47) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.78× (1.73–1.82) | 3.54× (3.45–3.62) | 2.67× (2.61–2.74) | 3.78× (3.66–3.92) | 3.28× (3.22–3.33) | 2.88× (2.83–2.94) | 3.08× (3.02–3.14) | 1.04× (1.02–1.06) | 1.04× (1.02–1.06) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.82–0.85) | 2.86× (2.81–2.90) | 3.95× (3.90–4.00) | 3.35× (3.29–3.40) | 7.09× (6.96–7.22) | 2.59× (2.55–2.64) | 2.63× (2.58–2.68) | 1.19× (1.17–1.21) | 0.88× (0.86–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.54–0.57) | 2.16× (2.12–2.20) | 4.15× (4.06–4.24) | 2.64× (2.58–2.71) | 5.45× (5.30–5.61) | 1.98× (1.94–2.03) | 2.01× (1.97–2.05) | 0.91× (0.89–0.94) | 0.67× (0.66–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.58× (2.47–2.70) | 4.25× (4.16–4.34) | 2.75× (2.69–2.81) | 5.69× (5.55–5.82) | 2.05× (2.01–2.10) | 2.08× (2.04–2.12) | 0.94× (0.92–0.97) | 0.70× (0.68–0.72) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 2.12× (2.12–2.13) | 4.36× (4.34–4.37) | 4.97× (4.95–4.98) | 5.11× (5.10–5.12) | 5.19× (5.16–5.21) | 5.37× (5.35–5.39) | 5.22× (5.20–5.24) | 1.70× (1.70–1.71) | 1.59× (1.59–1.60) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 1.84× (1.83–1.86) | 3.73× (3.70–3.77) | 4.50× (4.46–4.54) | 4.76× (4.69–4.83) | 4.38× (4.34–4.43) | 4.43× (4.39–4.48) | 4.31× (4.27–4.35) | 1.41× (1.39–1.42) | 1.32× (1.30–1.33) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 1.97× (1.93–2.01) | 3.32× (3.25–3.40) | 3.77× (3.69–3.85) | 4.04× (3.94–4.14) | 3.78× (3.69–3.87) | 2.89× (2.82–2.95) | 2.81× (2.75–2.87) | 0.92× (0.90–0.93) | 0.86× (0.84–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.28× (0.27–0.29) | 0.97× (0.97–0.98) | 0.78× (0.78–0.78) | 10.99× (10.98–11.01) | 0.26× (0.26–0.26) | 0.28× (0.28–0.29) | 0.43× (0.42–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.37) | 0.59× (0.52–0.65) | 0.73× (0.70–0.75) | 0.61× (0.59–0.63) | 5.81× (5.63–5.99) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 87 MB | 0.35× (0.34–0.36) | 0.48× (0.41–0.56) | 0.61× (0.59–0.63) | 0.55× (0.53–0.56) | 3.62× (3.50–3.74) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.14) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.86× (4.85–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.56× (0.54–0.59) | 2.25× (2.24–2.26) | 0.88× (0.88–0.89) | 10.60× (10.56–10.65) | 0.86× (0.86–0.87) | 0.91× (0.90–0.92) | 0.99× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.72) | 0.65× (0.60–0.71) | 1.68× (1.64–1.73) | 0.84× (0.82–0.86) | 6.11× (5.98–6.25) | 0.50× (0.48–0.51) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.66–0.71) | 0.74× (0.68–0.80) | 1.22× (1.16–1.27) | 0.75× (0.72–0.79) | 3.61× (3.46–3.76) | 0.28× (0.27–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.72–0.73) | 5.14× (5.12–5.16) | 0.32× (0.32–0.33) | 0.35× (0.35–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.48–0.51) | 0.40× (0.37–0.43) | 0.90× (0.88–0.93) | 0.70× (0.67–0.73) | 3.11× (3.03–3.19) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.62–0.65) | 0.46× (0.46–0.47) | 0.88× (0.86–0.89) | 0.82× (0.81–0.84) | 2.54× (2.51–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.17× (5.16–5.19) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.47× (0.46–0.49) | 0.36× (0.33–0.40) | 0.84× (0.81–0.88) | 0.68× (0.64–0.71) | 2.88× (2.77–2.99) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.59–0.62) | 0.47× (0.44–0.50) | 0.80× (0.79–0.82) | 0.82× (0.79–0.85) | 2.31× (2.28–2.34) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.25× (0.24–0.26) | 1.28× (1.28–1.29) | 0.92× (0.92–0.92) | 6.42× (6.41–6.43) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.15–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.14× (6.12–6.16) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 18 MB | 0.49× (0.49–0.50) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.72× (0.71–0.72) | 7.00× (6.99–7.01) | 0.42× (0.42–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 34 MB | 0.49× (0.48–0.50) | 0.40× (0.37–0.44) | 1.10× (1.06–1.13) | 0.75× (0.72–0.78) | 3.65× (3.54–3.76) | 0.22× (0.22–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.17× (0.17–0.18) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 54 MB | 0.53× (0.52–0.54) | 0.47× (0.43–0.52) | 0.95× (0.93–0.96) | 0.79× (0.77–0.81) | 2.44× (2.40–2.49) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 566 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 941 | 2.08 | 1.17× (1.17–1.18) | 82% | 1.05× (1.04–1.06) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,150 | 3.29 | 1.85× (1.83–1.87) | 51% | 1.47× (1.45–1.48) | 1.65× (1.62–1.67) |

**Best:** mibz2 at 4 threads (1,150 MB/s); lbzip2 at 4 threads (183 MB/s); pbz2 at 4 threads (334 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 0.97, lbzip2 1t 0.04, lbzip2 2t 0.36, lbzip2 4t 0.27, pbz2 1t 0.00, pbz2 2t 0.27, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.55 | 0.02 | 0.07 | 0.182 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3865 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.78 | 7.4% |
| MTF + RLE2 | 1.76 | 16.8% |
| T-vector build | 1.56 | 14.9% |
| walk (the one each build uses) | 5.96 | 57.0% |
| of which: segment assembly | 0.31 | 2.9% |
| RLE1 | 0.26 | 2.5% |
| CRC | 0.14 | 1.3% |
| **total** | 10.45 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.371 | 0.943 | (in its total) | 2.55× (2.54–2.55) |  |
| walk | 1.443 | 2.753 | (in its total) | 1.91× (1.91–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.072 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 1.892 | 3.769 | 1.978 | 1.99× (1.99–1.99) | 1.05× (1.04–1.05) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m49s ± 6m31s |
| 4 threads | 26m29s ± 3m43s |
| 4 threads, the sample's overlap gap as a fixed cost | 20m00s ± 2m49s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 20m00s ± 2m49s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.62 ns a byte of output at 4 threads (CPU, summed over them), 1.53 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,342,920 | 15,684,538 | \`6b51b87d50bfb705…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3865.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

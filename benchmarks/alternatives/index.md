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

The latest record: [`be72491`](<https://github.com/lmmx/mibz2/commit/be7249100de10df066563fb279bf4a78ede3d9d6>) (2026-12-26).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51892454779>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.250 s | 840 | 3.2 | 5.47× (5.32–5.63) | 12.53× (12.16–12.92) | 13.32× (12.92–13.72) | 14.71× (14.26–15.17) | 13.32× (12.91–13.74) | 13.94× (13.54–14.36) | 13.51× (13.14–13.90) | 4.33× (4.20–4.46) | 3.82× (3.71–3.93) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.132 s | 1,589 | 3.2 | 5.82× (5.73–5.93) | 12.48× (12.24–12.73) | 15.06× (14.80–15.34) | 14.93× (14.69–15.19) | 13.52× (13.31–13.74) | 26.65× (26.25–27.06) | 25.83× (25.38–26.29) | 8.27× (8.14–8.40) | 7.30× (7.17–7.43) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.103 s | 2,032 | 4.5 | 6.26× (6.19–6.34) | 11.61× (11.53–11.69) | 13.76× (13.59–13.93) | 13.48× (13.36–13.59) | 13.15× (13.05–13.26) | 34.30× (33.97–34.62) | 33.24× (32.89–33.60) | 10.64× (10.54–10.74) | 9.39× (9.31–9.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,370 | 2.2 | 0.70× (0.68–0.72) | 3.49× (3.40–3.57) | 4.96× (4.84–5.08) | 4.15× (4.04–4.26) | 7.10× (6.90–7.31) | 3.13× (3.06–3.21) | 3.18× (3.11–3.26) | 1.25× (1.21–1.29) | 1.41× (1.37–1.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,190 | 2.6 | 0.56× (0.54–0.59) | 3.12× (2.98–3.26) | 6.16× (5.92–6.40) | 3.72× (3.58–3.87) | 6.29× (6.05–6.53) | 2.80× (2.68–2.92) | 2.84× (2.73–2.96) | 1.12× (1.08–1.16) | 1.26× (1.20–1.31) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,159 | 2.6 | 0.54× (0.52–0.55) | 3.00× (2.89–3.10) | 5.97× (5.73–6.23) | 3.59× (3.47–3.70) | 6.01× (5.83–6.21) | 2.69× (2.60–2.77) | 2.73× (2.65–2.81) | 1.07× (1.04–1.11) | 1.21× (1.17–1.25) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 670 | 4.2 | 2.75× (2.71–2.79) | 3.48× (3.44–3.53) | 4.22× (4.16–4.28) | 4.53× (4.48–4.59) | 4.99× (4.94–5.04) | 3.34× (3.30–3.38) | 3.10× (3.06–3.14) | 2.18× (2.14–2.21) | 2.19× (2.06–2.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,024 | 5.2 | 2.46× (2.25–2.68) | 3.16× (3.05–3.29) | 4.43× (4.16–4.72) | 3.90× (3.82–3.99) | 5.24× (5.04–5.45) | 5.03× (4.85–5.21) | 4.67× (4.50–4.83) | 3.28× (3.14–3.42) | 3.29× (3.05–3.56) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,062 | 9.0 | 1.98× (1.85–2.12) | 2.24× (2.11–2.37) | 3.16× (2.87–3.48) | 2.58× (2.38–2.79) | 4.51× (4.25–4.79) | 5.15× (4.84–5.47) | 4.78× (4.49–5.08) | 3.36× (3.13–3.59) | 3.37× (3.15–3.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 34.2 | 1.58× (1.57–1.58) | 3.49× (3.45–3.53) | 3.21× (3.18–3.25) | 3.29× (3.28–3.30) | 3.61× (3.60–3.62) | 3.99× (3.97–4.00) | 4.05× (4.04–4.06) | 1.44× (1.44–1.45) | 1.42× (1.42–1.43) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 140 | 36.3 | 1.57× (1.55–1.59) | 3.53× (3.48–3.57) | 3.39× (3.34–3.44) | 4.20× (4.11–4.29) | 3.89× (3.83–3.96) | 6.93× (6.82–7.04) | 7.05× (6.94–7.17) | 2.51× (2.48–2.55) | 2.47× (2.44–2.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.047 s | 171 | 49.1 | 1.66× (1.62–1.70) | 3.25× (3.15–3.36) | 3.18× (3.06–3.30) | 3.94× (3.79–4.09) | 3.91× (3.78–4.05) | 8.37× (8.13–8.62) | 8.52× (8.28–8.76) | 3.03× (2.94–3.13) | 2.99× (2.90–3.08) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 83 | 32.9 | 1.56× (1.55–1.57) | 3.77× (3.73–3.80) | 3.19× (3.16–3.22) | 3.32× (3.31–3.33) | 3.71× (3.69–3.72) | 4.52× (4.49–4.54) | 4.78× (4.76–4.80) | 1.62× (1.61–1.62) | 1.67× (1.66–1.67) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.064 s | 150 | 34.6 | 1.53× (1.51–1.55) | 3.80× (3.58–4.03) | 3.40× (3.32–3.49) | 4.55× (4.48–4.63) | 3.95× (3.91–4.00) | 8.13× (8.02–8.24) | 8.60× (8.48–8.71) | 2.91× (2.87–2.95) | 3.00× (2.96–3.04) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 179 | 49.6 | 1.67× (1.64–1.71) | 3.54× (3.44–3.64) | 3.23× (3.12–3.35) | 4.38× (4.29–4.47) | 3.86× (3.78–3.94) | 9.78× (9.56–10.00) | 10.34× (10.12–10.57) | 3.50× (3.42–3.58) | 3.61× (3.53–3.69) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,099 | 2.9 | 0.82× (0.80–0.84) | 3.37× (3.31–3.44) | 4.65× (4.56–4.75) | 3.80× (3.74–3.87) | 8.16× (7.98–8.33) | 2.91× (2.85–2.97) | 2.96× (2.89–3.02) | 1.23× (1.21–1.25) | 1.15× (1.13–1.17) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 870 | 3.7 | 0.52× (0.52–0.53) | 2.70× (2.64–2.76) | 5.48× (5.37–5.60) | 3.09× (3.01–3.17) | 6.52× (6.39–6.66) | 2.32× (2.28–2.37) | 2.36× (2.31–2.41) | 0.98× (0.96–1.01) | 0.92× (0.90–0.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 840 | 3.8 | 0.51× (0.50–0.52) | 2.58× (2.52–2.66) | 5.14× (4.92–5.37) | 2.94× (2.87–3.02) | 6.27× (6.12–6.43) | 2.22× (2.16–2.28) | 2.25× (2.19–2.32) | 0.94× (0.91–0.97) | 0.88× (0.85–0.90) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.053 s | 299 | 9.3 | 2.31× (2.30–2.32) | 4.90× (4.83–4.97) | 5.56× (5.53–5.59) | 5.59× (5.55–5.62) | 5.66× (5.63–5.68) | 5.84× (5.81–5.87) | 5.69× (5.66–5.72) | 1.86× (1.85–1.87) | 1.91× (1.90–1.93) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 447 | 11.7 | 1.83× (1.68–1.99) | 3.97× (3.58–4.40) | 5.07× (4.60–5.58) | 5.03× (4.60–5.50) | 4.98× (4.57–5.43) | 8.35× (7.67–9.10) | 8.14× (7.47–8.87) | 2.66× (2.45–2.89) | 2.74× (2.51–2.98) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 507 | 18.2 | 1.85× (1.82–1.89) | 3.33× (3.25–3.42) | 4.40× (4.23–4.57) | 4.63× (4.53–4.73) | 4.77× (4.66–4.89) | 9.90× (9.66–10.14) | 9.65× (9.42–9.89) | 3.16× (3.08–3.24) | 3.25× (3.16–3.33) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.44× (5.29–5.60) | 12.43× (12.07–12.81) | 13.22× (12.83–13.61) | 14.61× (14.17–15.07) | 13.24× (12.83–13.65) | 13.85× (13.45–14.27) | 13.43× (13.06–13.80) | 4.30× (4.18–4.43) | 3.78× (3.67–3.89) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.66× (5.65–5.67) | 12.99× (12.87–13.11) | 14.33× (14.28–14.38) | 15.60× (15.54–15.66) | 13.51× (13.47–13.55) | 13.99× (13.93–14.04) | 13.56× (13.48–13.64) | 4.35× (4.33–4.36) | 3.82× (3.80–3.83) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.61× (6.50–6.72) | 13.54× (13.38–13.70) | 14.42× (14.27–14.56) | 15.73× (15.56–15.90) | 14.03× (13.88–14.18) | 10.18× (10.09–10.28) | 9.87× (9.79–9.95) | 3.16× (3.13–3.20) | 2.78× (2.75–2.80) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.71–0.75) | 3.17× (3.11–3.24) | 4.25× (4.17–4.33) | 3.83× (3.75–3.91) | 6.48× (6.34–6.63) | 2.92× (2.86–2.97) | 2.96× (2.90–3.02) | 1.23× (1.19–1.26) | 0.90× (0.88–0.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.58–0.62) | 2.81× (2.69–2.94) | 5.36× (5.15–5.58) | 3.37× (3.25–3.50) | 5.61× (5.41–5.83) | 2.54× (2.44–2.65) | 2.58× (2.48–2.69) | 1.07× (1.03–1.10) | 0.79× (0.75–0.83) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.58) | 3.06× (2.96–3.16) | 5.23× (5.05–5.42) | 3.31× (3.22–3.41) | 5.47× (5.31–5.64) | 2.50× (2.43–2.57) | 2.53× (2.46–2.61) | 1.05× (1.02–1.08) | 0.77× (0.75–0.80) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.66× (2.62–2.70) | 3.24× (3.20–3.27) | 3.81× (3.76–3.85) | 4.35× (4.30–4.40) | 4.78× (4.73–4.84) | 3.22× (3.18–3.26) | 2.99× (2.95–3.03) | 2.12× (2.08–2.16) | 2.01× (1.96–2.06) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.41× (2.34–2.47) | 2.84× (2.75–2.94) | 3.43× (3.32–3.55) | 3.65× (3.54–3.77) | 4.00× (3.88–4.13) | 2.63× (2.54–2.72) | 2.44× (2.37–2.52) | 1.73× (1.67–1.79) | 1.64× (1.58–1.71) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.14× (2.06–2.23) | 1.95× (1.85–2.06) | 2.44× (2.32–2.57) | 2.38× (2.25–2.51) | 2.54× (2.42–2.68) | 1.50× (1.43–1.59) | 1.40× (1.33–1.47) | 0.99× (0.94–1.05) | 0.94× (0.89–0.99) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.57× (1.56–1.57) | 3.42× (3.40–3.44) | 3.12× (3.11–3.14) | 3.25× (3.24–3.26) | 3.57× (3.55–3.58) | 3.94× (3.92–3.95) | 4.00× (3.99–4.01) | 1.44× (1.43–1.44) | 1.41× (1.40–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.55× (1.54–1.55) | 3.41× (3.40–3.42) | 3.10× (3.08–3.11) | 3.95× (3.93–3.97) | 3.45× (3.43–3.46) | 3.71× (3.69–3.72) | 3.77× (3.76–3.79) | 1.35× (1.35–1.36) | 1.32× (1.32–1.33) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.84× (1.80–1.87) | 3.50× (3.43–3.57) | 2.95× (2.88–3.02) | 3.88× (3.79–3.98) | 3.48× (3.41–3.54) | 2.75× (2.69–2.80) | 2.79× (2.74–2.85) | 1.00× (0.99–1.02) | 0.98× (0.96–1.00) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.54–1.56) | 3.68× (3.65–3.71) | 3.13× (3.10–3.16) | 3.28× (3.27–3.30) | 3.66× (3.65–3.68) | 4.46× (4.44–4.49) | 4.72× (4.69–4.74) | 1.61× (1.60–1.61) | 1.60× (1.59–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.53–1.55) | 3.66× (3.66–3.67) | 3.15× (3.14–3.16) | 4.23× (4.20–4.26) | 3.57× (3.55–3.59) | 4.25× (4.23–4.27) | 4.49× (4.47–4.51) | 1.53× (1.52–1.54) | 1.52× (1.52–1.53) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.78× (1.76–1.80) | 3.62× (3.53–3.71) | 2.82× (2.77–2.88) | 3.95× (3.85–4.05) | 3.38× (3.34–3.43) | 2.97× (2.93–3.01) | 3.14× (3.09–3.18) | 1.07× (1.05–1.08) | 1.06× (1.05–1.08) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.83–0.87) | 2.90× (2.84–2.96) | 3.98× (3.89–4.07) | 3.38× (3.31–3.45) | 7.06× (6.89–7.23) | 2.62× (2.56–2.68) | 2.65× (2.59–2.72) | 1.20× (1.17–1.22) | 0.89× (0.87–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.20× (2.16–2.24) | 4.30× (4.23–4.37) | 2.74× (2.68–2.80) | 5.57× (5.46–5.68) | 2.05× (2.02–2.09) | 2.07× (2.04–2.11) | 0.94× (0.91–0.96) | 0.69× (0.68–0.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.53–0.56) | 2.50× (2.43–2.58) | 4.16× (4.08–4.23) | 2.69× (2.63–2.74) | 5.52× (5.41–5.64) | 2.02× (1.98–2.07) | 2.05× (2.01–2.09) | 0.93× (0.89–0.96) | 0.68× (0.67–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.26–2.28) | 4.67× (4.64–4.70) | 5.32× (5.28–5.36) | 5.44× (5.41–5.48) | 5.51× (5.49–5.54) | 5.69× (5.66–5.72) | 5.55× (5.52–5.57) | 1.83× (1.82–1.85) | 1.70× (1.69–1.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.88× (1.86–1.91) | 3.90× (3.82–3.98) | 4.61× (4.54–4.68) | 4.84× (4.79–4.90) | 4.45× (4.38–4.52) | 4.49× (4.42–4.55) | 4.37× (4.31–4.44) | 1.45× (1.42–1.47) | 1.34× (1.32–1.37) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.97× (1.91–2.04) | 3.37× (3.29–3.45) | 3.82× (3.73–3.91) | 4.12× (4.02–4.22) | 3.82× (3.75–3.90) | 2.90× (2.85–2.96) | 2.83× (2.78–2.89) | 0.94× (0.92–0.96) | 0.87× (0.85–0.89) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.48× (0.46–0.50) | 1.68× (1.68–1.69) | 1.36× (1.35–1.37) | 18.99× (18.92–19.05) | 0.47× (0.47–0.47) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 26 MB | 0.73× (0.72–0.75) | 1.08× (0.92–1.27) | 1.49× (1.45–1.54) | 1.27× (1.25–1.30) | 11.89× (11.64–12.15) | 0.29× (0.29–0.30) | 0.31× (0.30–0.32) | 0.47× (0.45–0.48) | 0.23× (0.23–0.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 34 MB | 0.91× (0.89–0.93) | 1.37× (1.25–1.51) | 1.61× (1.58–1.64) | 1.43× (1.38–1.47) | 9.47× (9.31–9.64) | 0.23× (0.23–0.23) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.18) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.92× (0.91–0.92) | 4.76× (4.74–4.77) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.54× (0.51–0.56) | 2.18× (2.17–2.19) | 0.87× (0.86–0.87) | 10.29× (10.23–10.35) | 0.86× (0.85–0.87) | 0.89× (0.89–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.71) | 0.66× (0.63–0.70) | 1.65× (1.62–1.69) | 0.84× (0.82–0.85) | 6.02× (5.91–6.13) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.66–0.72) | 0.75× (0.70–0.81) | 1.24× (1.20–1.27) | 0.77× (0.74–0.80) | 3.67× (3.56–3.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.32) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.76–0.77) | 5.30× (5.28–5.32) | 0.35× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.60) | 0.48× (0.48–0.49) | 1.04× (1.03–1.05) | 0.83× (0.81–0.85) | 3.59× (3.55–3.63) | 0.23× (0.23–0.23) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.68× (0.67–0.69) | 0.49× (0.48–0.50) | 0.93× (0.92–0.94) | 0.85× (0.83–0.87) | 2.70× (2.67–2.73) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.86) | 5.33× (5.32–5.34) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.54× (0.53–0.55) | 0.43× (0.41–0.45) | 0.96× (0.94–0.99) | 0.79× (0.76–0.82) | 3.29× (3.21–3.36) | 0.21× (0.21–0.22) | 0.22× (0.21–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.63× (0.62–0.65) | 0.49× (0.47–0.52) | 0.85× (0.84–0.87) | 0.88× (0.85–0.92) | 2.46× (2.41–2.51) | 0.15× (0.15–0.16) | 0.16× (0.15–0.16) | 0.24× (0.23–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.26× (0.24–0.28) | 1.27× (1.26–1.27) | 0.92× (0.91–0.93) | 6.35× (6.32–6.37) | 0.43× (0.43–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.88–0.89) | 6.08× (6.05–6.10) | 0.41× (0.41–0.41) | 0.43× (0.43–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.89× (0.88–0.89) | 6.06× (6.04–6.07) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.74× (0.73–0.74) | 7.01× (6.98–7.05) | 0.44× (0.44–0.45) | 0.47× (0.46–0.47) | 0.69× (0.68–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.50–0.56) | 0.49× (0.44–0.54) | 1.20× (1.14–1.26) | 0.81× (0.77–0.84) | 3.94× (3.72–4.16) | 0.25× (0.24–0.26) | 0.26× (0.25–0.28) | 0.39× (0.37–0.41) | 0.19× (0.18–0.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.53) | 0.46× (0.42–0.50) | 0.94× (0.93–0.95) | 0.78× (0.76–0.80) | 2.43× (2.41–2.45) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 840 | 1.20 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 1,589 | 1.20 | 0.99× (0.96–1.02) | 96% | 1.03× (1.02–1.05) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 2,032 | 1.67 | 1.36× (1.32–1.40) | 61% | 1.48× (1.47–1.49) | 1.65× (1.64–1.67) |

**Best:** mibz2 at 4 threads (2,032 MB/s); lbzip2 at 4 threads (175 MB/s); pbz2 at 4 threads (325 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.02, mibz2 4t 1.18, lbzip2 1t 0.04, lbzip2 2t 0.23, lbzip2 4t 0.31, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 20%, mibz2 4t 17%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.23 | 0.02 | 0.06 | 0.103 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.1% |
| MTF + RLE2 | 1.12 | 15.3% |
| T-vector build | 1.08 | 14.7% |
| walk (the one each build uses) | 4.39 | 59.8% |
| of which: segment assembly | 0.22 | 3.0% |
| RLE1 | 0.14 | 1.8% |
| CRC | 0.10 | 1.3% |
| **total** | 7.34 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.377 | 0.936 | (in its total) | 2.48× (2.48–2.49) |  |
| walk | 1.539 | 2.913 | (in its total) | 1.89× (1.89–1.90) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.081 | 0.075 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 1.998 | 3.924 | 2.034 | 1.97× (1.96–1.97) | 1.02× (1.02–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 36m51s ± 4m30s |
| 4 threads | 14m58s ± 2m06s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m13s ± 1m11s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m13s ± 1m11s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.08 ns a byte of output at 4 threads (CPU, summed over them), 1.02 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

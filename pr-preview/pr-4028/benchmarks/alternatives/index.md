# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4028/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`0b84598`](<https://github.com/lmmx/mibz2/commit/0b845988af982f1660138a36dc9152d2a9376f30>) (2026-12-24).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51566197103>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.238 s | 882 | 3.7 | 5.58× (5.54–5.62) | 13.18× (13.04–13.32) | 13.63× (13.44–13.82) | 14.99× (14.81–15.17) | 14.28× (14.14–14.43) | 14.31× (14.18–14.45) | 14.06× (13.92–14.20) | 4.22× (4.18–4.26) | 3.94× (3.88–4.01) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.214 s | 980 | 6.1 | 3.60× (3.52–3.69) | 7.79× (7.54–8.05) | 9.15× (8.81–9.50) | 9.03× (8.75–9.32) | 8.52× (8.22–8.83) | 15.95× (15.36–16.55) | 15.66× (15.11–16.23) | 4.70× (4.54–4.87) | 4.39× (4.20–4.59) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.106 s | 1,978 | 5.2 | 5.91× (5.74–6.09) | 11.07× (10.76–11.38) | 12.87× (12.46–13.29) | 12.55× (12.28–12.84) | 12.74× (12.39–13.11) | 31.82× (30.93–32.74) | 31.26× (30.41–32.13) | 9.38× (9.13–9.63) | 8.77× (8.45–9.10) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,320 | 2.7 | 0.69× (0.65–0.73) | 3.64× (3.37–3.94) | 5.10× (4.78–5.43) | 4.05× (3.80–4.32) | 7.28× (6.80–7.78) | 3.01× (2.84–3.19) | 3.04× (2.89–3.21) | 1.36× (1.28–1.45) | 1.40× (1.31–1.49) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,067 | 3.3 | 0.50× (0.48–0.52) | 2.77× (2.66–2.87) | 5.63× (5.41–5.87) | 3.26× (3.09–3.45) | 5.84× (5.58–6.11) | 2.41× (2.26–2.56) | 2.43× (2.33–2.54) | 1.09× (1.04–1.13) | 1.12× (1.07–1.16) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,067 | 3.3 | 0.51× (0.48–0.54) | 2.74× (2.64–2.84) | 5.49× (5.15–5.86) | 3.27× (3.09–3.46) | 5.81× (5.59–6.05) | 2.38× (2.24–2.52) | 2.40× (2.31–2.50) | 1.07× (1.03–1.12) | 1.10× (1.06–1.14) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 713 | 4.7 | 3.02× (2.91–3.13) | 3.67× (3.53–3.81) | 4.19× (3.97–4.43) | 4.70× (4.44–4.97) | 5.33× (5.06–5.61) | 3.38× (3.27–3.49) | 3.11× (2.97–3.25) | 2.21× (2.12–2.30) | 2.34× (2.19–2.51) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 952 | 6.5 | 2.32× (2.19–2.46) | 2.95× (2.74–3.19) | 4.17× (3.93–4.43) | 3.81× (3.50–4.15) | 5.16× (4.88–5.46) | 4.59× (4.31–4.90) | 4.23× (4.01–4.45) | 3.00× (2.84–3.17) | 3.19× (3.02–3.36) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 990 | 11.3 | 1.93× (1.84–2.03) | 2.11× (1.97–2.25) | 3.22× (2.98–3.49) | 2.51× (2.37–2.65) | 4.51× (4.25–4.79) | 4.70× (4.41–5.01) | 4.33× (4.02–4.66) | 3.07× (2.88–3.28) | 3.26× (2.95–3.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 40.1 | 1.53× (1.49–1.58) | 3.46× (3.35–3.58) | 3.20× (3.11–3.29) | 3.26× (3.17–3.35) | 3.63× (3.52–3.75) | 3.86× (3.77–3.96) | 4.03× (3.93–4.13) | 1.42× (1.38–1.46) | 1.45× (1.41–1.49) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 143 | 43.0 | 1.54× (1.45–1.63) | 3.44× (3.26–3.62) | 3.42× (3.22–3.63) | 4.44× (3.95–4.99) | 3.92× (3.75–4.09) | 6.69× (6.40–6.99) | 6.98× (6.69–7.27) | 2.45× (2.34–2.57) | 2.50× (2.38–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 174 | 57.8 | 1.63× (1.53–1.72) | 3.28× (3.12–3.45) | 3.16× (3.03–3.30) | 3.89× (3.68–4.12) | 3.98× (3.81–4.16) | 8.15× (7.78–8.53) | 8.50× (8.11–8.90) | 2.98× (2.81–3.17) | 3.05× (2.88–3.23) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.112 s | 86 | 37.9 | 1.54× (1.49–1.60) | 3.77× (3.66–3.90) | 3.27× (3.19–3.35) | 3.35× (3.25–3.44) | 3.78× (3.68–3.89) | 4.52× (4.37–4.67) | 4.86× (4.69–5.04) | 1.59× (1.53–1.65) | 1.61× (1.56–1.65) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 41.1 | 1.47× (1.40–1.56) | 3.50× (3.31–3.69) | 3.27× (3.08–3.46) | 4.40× (4.14–4.68) | 3.84× (3.60–4.08) | 7.73× (7.20–8.29) | 8.32× (7.78–8.89) | 2.72× (2.54–2.92) | 2.75× (2.58–2.92) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 181 | 57.0 | 1.65× (1.60–1.70) | 3.53× (3.40–3.67) | 3.22× (3.13–3.32) | 4.25× (4.14–4.37) | 3.93× (3.84–4.02) | 9.72× (9.50–9.95) | 10.46× (10.20–10.73) | 3.42× (3.29–3.56) | 3.46× (3.38–3.54) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,020 | 3.6 | 0.77× (0.74–0.81) | 3.17× (3.08–3.26) | 4.53× (4.20–4.88) | 3.53× (3.44–3.63) | 8.21× (8.04–8.38) | 2.68× (2.57–2.80) | 2.67× (2.60–2.74) | 1.25× (1.21–1.29) | 1.08× (1.05–1.12) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 816 | 4.6 | 0.51× (0.48–0.53) | 2.56× (2.44–2.69) | 5.17× (4.92–5.44) | 2.89× (2.72–3.07) | 6.57× (6.25–6.91) | 2.15× (2.04–2.27) | 2.14× (2.04–2.25) | 1.00× (0.95–1.06) | 0.87× (0.83–0.91) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 758 | 4.8 | 0.48× (0.46–0.50) | 2.42× (2.26–2.59) | 4.77× (4.67–4.87) | 2.61× (2.55–2.67) | 5.94× (5.79–6.10) | 1.98× (1.90–2.07) | 1.98× (1.91–2.05) | 0.93× (0.89–0.97) | 0.80× (0.78–0.82) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 309 | 10.7 | 2.28× (2.22–2.33) | 4.88× (4.73–5.04) | 5.53× (5.35–5.71) | 5.53× (5.34–5.72) | 5.91× (5.72–6.11) | 5.85× (5.58–6.13) | 5.78× (5.53–6.03) | 1.90× (1.81–2.00) | 1.82× (1.72–1.94) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 417 | 14.2 | 1.80× (1.69–1.92) | 3.81× (3.64–3.99) | 4.75× (4.42–5.11) | 4.78× (4.41–5.18) | 4.99× (4.71–5.30) | 7.97× (7.55–8.40) | 7.87× (7.42–8.35) | 2.59× (2.45–2.74) | 2.48× (2.33–2.65) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 510 | 22.8 | 1.78× (1.71–1.86) | 3.26× (3.12–3.41) | 4.24× (4.01–4.49) | 4.51× (4.30–4.74) | 4.85× (4.65–5.05) | 9.51× (9.01–10.04) | 9.40× (8.90–9.92) | 3.09× (2.93–3.26) | 2.97× (2.78–3.16) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.55× (5.51–5.59) | 13.08× (12.94–13.22) | 13.52× (13.34–13.71) | 14.89× (14.72–15.07) | 14.19× (14.05–14.34) | 14.22× (14.09–14.35) | 13.97× (13.83–14.11) | 4.20× (4.16–4.23) | 3.90× (3.84–3.96) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.46× (3.38–3.54) | 8.13× (8.04–8.22) | 8.64× (8.54–8.75) | 9.46× (9.28–9.65) | 8.62× (8.48–8.77) | 8.49× (8.37–8.62) | 8.34× (8.22–8.47) | 2.51× (2.47–2.54) | 2.33× (2.29–2.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.35× (6.17–6.54) | 13.08× (12.50–13.69) | 13.68× (12.92–14.49) | 14.99× (14.46–15.53) | 13.81× (13.17–14.49) | 9.67× (9.21–10.15) | 9.50× (9.04–9.97) | 2.85× (2.73–2.98) | 2.65× (2.50–2.81) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.67–0.76) | 3.16× (2.96–3.37) | 4.35× (4.09–4.62) | 3.79× (3.54–4.06) | 6.74× (6.29–7.23) | 2.85× (2.69–3.02) | 2.88× (2.73–3.04) | 1.34× (1.26–1.42) | 0.95× (0.90–1.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.52–0.56) | 2.47× (2.36–2.59) | 4.70× (4.51–4.90) | 3.02× (2.87–3.17) | 5.31× (5.11–5.53) | 2.23× (2.10–2.37) | 2.25× (2.16–2.35) | 1.05× (1.00–1.10) | 0.74× (0.71–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.53× (0.50–0.56) | 2.81× (2.71–2.91) | 4.72× (4.50–4.94) | 3.07× (2.91–3.24) | 5.36× (5.16–5.58) | 2.24× (2.11–2.38) | 2.26× (2.18–2.35) | 1.05× (1.01–1.10) | 0.75× (0.71–0.78) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.92× (2.82–3.03) | 3.27× (3.16–3.38) | 3.91× (3.72–4.12) | 4.53× (4.27–4.79) | 5.12× (4.86–5.40) | 3.27× (3.16–3.38) | 3.01× (2.87–3.16) | 2.15× (2.06–2.25) | 2.11× (2.03–2.19) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.41× (2.31–2.52) | 2.73× (2.61–2.85) | 3.24× (3.10–3.39) | 3.48× (3.31–3.65) | 3.92× (3.77–4.08) | 2.44× (2.33–2.55) | 2.25× (2.15–2.34) | 1.60× (1.54–1.67) | 1.57× (1.51–1.64) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.14× (2.07–2.21) | 1.86× (1.78–1.94) | 2.40× (2.33–2.48) | 2.33× (2.25–2.42) | 2.50× (2.42–2.58) | 1.40× (1.36–1.44) | 1.29× (1.24–1.34) | 0.92× (0.89–0.96) | 0.90× (0.87–0.93) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.48–1.57) | 3.37× (3.27–3.48) | 3.11× (3.03–3.20) | 3.22× (3.14–3.31) | 3.59× (3.48–3.71) | 3.82× (3.72–3.91) | 3.98× (3.88–4.08) | 1.41× (1.37–1.45) | 1.37× (1.33–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.42–1.53) | 3.31× (3.20–3.43) | 3.06× (2.92–3.20) | 3.87× (3.70–4.04) | 3.41× (3.30–3.53) | 3.55× (3.42–3.67) | 3.70× (3.58–3.82) | 1.31× (1.26–1.36) | 1.27× (1.22–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.78× (1.66–1.91) | 3.36× (3.20–3.53) | 2.96× (2.84–3.10) | 3.84× (3.62–4.07) | 3.46× (3.32–3.61) | 2.67× (2.55–2.80) | 2.79× (2.65–2.93) | 0.99× (0.93–1.05) | 0.96× (0.91–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.53× (1.48–1.59) | 3.69× (3.57–3.82) | 3.18× (3.10–3.27) | 3.32× (3.22–3.41) | 3.75× (3.64–3.85) | 4.47× (4.33–4.62) | 4.81× (4.64–4.98) | 1.58× (1.52–1.65) | 1.57× (1.53–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.44–1.56) | 3.55× (3.41–3.69) | 3.09× (2.96–3.23) | 4.04× (3.83–4.27) | 3.49× (3.32–3.67) | 4.10× (3.88–4.34) | 4.42× (4.19–4.66) | 1.45× (1.37–1.54) | 1.44× (1.38–1.51) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.75–1.86) | 3.68× (3.56–3.79) | 2.87× (2.77–2.96) | 3.91× (3.79–4.04) | 3.44× (3.38–3.50) | 3.02× (2.93–3.10) | 3.25× (3.15–3.34) | 1.07× (1.03–1.11) | 1.06× (1.04–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.76–0.85) | 2.69× (2.59–2.81) | 3.87× (3.67–4.09) | 3.21× (3.09–3.32) | 7.29× (7.09–7.49) | 2.47× (2.35–2.59) | 2.45× (2.37–2.54) | 1.22× (1.19–1.26) | 0.87× (0.84–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.53–0.58) | 2.10× (2.01–2.19) | 4.07× (3.89–4.26) | 2.62× (2.47–2.78) | 5.73× (5.44–6.03) | 1.94× (1.83–2.05) | 1.92× (1.82–2.03) | 0.96× (0.90–1.02) | 0.68× (0.64–0.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.51× (0.50–0.53) | 2.34× (2.23–2.46) | 3.72× (3.62–3.83) | 2.43× (2.37–2.50) | 5.32× (5.17–5.46) | 1.83× (1.75–1.92) | 1.82× (1.76–1.89) | 0.91× (0.86–0.96) | 0.64× (0.62–0.67) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.24× (2.19–2.30) | 4.68× (4.53–4.84) | 5.32× (5.13–5.52) | 5.41× (5.22–5.60) | 5.78× (5.59–5.98) | 5.72× (5.45–6.00) | 5.65× (5.41–5.91) | 1.88× (1.78–1.98) | 1.74× (1.65–1.84) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.84× (1.73–1.95) | 3.72× (3.52–3.92) | 4.43× (4.21–4.65) | 4.62× (4.34–4.93) | 4.41× (4.23–4.60) | 4.26× (4.09–4.44) | 4.21× (4.01–4.43) | 1.40× (1.33–1.47) | 1.30× (1.24–1.36) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.86× (1.79–1.93) | 3.25× (3.16–3.35) | 3.54× (3.48–3.61) | 3.88× (3.77–4.00) | 3.68× (3.60–3.77) | 2.72× (2.62–2.82) | 2.68× (2.58–2.79) | 0.89× (0.86–0.92) | 0.83× (0.79–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.54) | 0.49× (0.48–0.50) | 1.68× (1.67–1.69) | 1.37× (1.35–1.39) | 19.03× (18.93–19.13) | 0.47× (0.47–0.48) | 0.50× (0.50–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.38) | 0.46× (0.38–0.56) | 0.74× (0.71–0.77) | 0.63× (0.60–0.65) | 5.91× (5.69–6.15) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.15× (1.01–1.30) | 1.46× (1.45–1.48) | 1.29× (1.26–1.31) | 8.66× (8.58–8.75) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.94) | 0.92× (0.91–0.92) | 4.78× (4.77–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.76–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.55× (0.53–0.57) | 2.18× (2.17–2.18) | 0.86× (0.85–0.87) | 10.29× (10.27–10.32) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.97× (0.96–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.66× (0.58–0.74) | 1.69× (1.68–1.71) | 0.86× (0.85–0.87) | 6.17× (6.12–6.21) | 0.51× (0.51–0.52) | 0.53× (0.52–0.54) | 0.58× (0.57–0.59) | 0.28× (0.28–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.70) | 0.68× (0.62–0.74) | 1.18× (1.13–1.23) | 0.75× (0.71–0.78) | 3.55× (3.40–3.70) | 0.28× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.33× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.75–0.76) | 5.31× (5.29–5.34) | 0.35× (0.34–0.35) | 0.36× (0.36–0.37) | 0.55× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.58) | 0.46× (0.46–0.47) | 0.99× (0.98–1.01) | 0.79× (0.76–0.81) | 3.45× (3.40–3.50) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.35–0.36) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.67–0.72) | 0.50× (0.48–0.51) | 0.94× (0.92–0.97) | 0.90× (0.87–0.92) | 2.75× (2.68–2.83) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.86) | 5.34× (5.33–5.35) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.50–0.53) | 0.40× (0.37–0.43) | 0.91× (0.89–0.93) | 0.78× (0.75–0.80) | 3.14× (3.07–3.21) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.63–0.66) | 0.50× (0.48–0.53) | 0.86× (0.84–0.88) | 0.89× (0.86–0.93) | 2.49× (2.44–2.54) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.27) | 1.27× (1.26–1.27) | 0.92× (0.91–0.92) | 6.36× (6.34–6.38) | 0.43× (0.42–0.43) | 0.45× (0.45–0.45) | 1.09× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.88–0.89) | 6.08× (6.07–6.09) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.89× (0.88–0.89) | 6.05× (6.03–6.07) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.74× (0.73–0.74) | 7.02× (7.00–7.03) | 0.44× (0.44–0.45) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.53) | 0.45× (0.40–0.50) | 1.15× (1.12–1.19) | 0.78× (0.76–0.80) | 3.81× (3.73–3.90) | 0.24× (0.24–0.25) | 0.25× (0.25–0.26) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.53) | 0.46× (0.43–0.49) | 0.93× (0.89–0.96) | 0.79× (0.76–0.81) | 2.39× (2.31–2.48) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 882 | 1.14 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 980 | 1.91 | 1.67× (1.66–1.69) | 56% | 1.04× (1.03–1.06) | 1.05× (1.01–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,978 | 1.63 | 1.47× (1.40–1.55) | 56% | 1.47× (1.46–1.48) | 1.68× (1.63–1.74) |

**Best:** mibz2 at 4 threads (1,978 MB/s); lbzip2 at 4 threads (178 MB/s); pbz2 at 4 threads (334 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.18, lbzip2 1t 0.04, lbzip2 2t 0.22, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.39, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 20%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.23 | 0.02 | 0.07 | 0.106 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3213 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.59 | 7.0% |
| MTF + RLE2 | 1.32 | 15.9% |
| T-vector build | 1.22 | 14.7% |
| walk (the one each build uses) | 4.92 | 59.1% |
| of which: segment assembly | 0.26 | 3.1% |
| RLE1 | 0.15 | 1.9% |
| CRC | 0.11 | 1.3% |
| **total** | 8.32 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.356 | 0.894 | (in its total) | 2.55× (2.49–2.61) |  |
| walk | 1.445 | 2.744 | (in its total) | 1.92× (1.89–1.94) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.074 | (in its total) | 0.92× (0.92–0.93) |  |
| inverse BWT, total | 1.880 | 3.709 | 1.954 | 1.99× (1.96–2.03) | 1.04× (1.02–1.06) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 34m39s ± 4m01s |
| 4 threads | 15m36s ± 2m14s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m09s ± 1m18s |
| the scanner alone (its serial part) | 5m58s ± 19.7s |
| the workers alone, over 4 | 8m09s ± 1m18s |

At 4 threads the workers bound it. Per byte: the scanner 3.5 ns a byte of bz2, the workers 1.07 ns a byte of output at 4 threads (CPU, summed over them), 0.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 3213.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

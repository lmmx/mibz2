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

The latest record: [`c9b39dd`](<https://github.com/lmmx/mibz2/commit/c9b39dd826691eebb91624c05e9111fea8f0a5bd>) (2026-12-13).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49176168458>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.374 s | 560 | 6.6 | 3.31× (3.28–3.35) | 7.61× (7.50–7.73) | 7.92× (7.79–8.05) | 8.92× (8.82–9.02) | 7.89× (7.75–8.02) | 8.26× (8.15–8.38) | 7.75× (7.66–7.84) | 2.44× (2.42–2.45) | 2.70× (2.69–2.72) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.218 s | 962 | 7.2 | 3.36× (3.19–3.53) | 6.70× (6.34–7.08) | 7.83× (7.36–8.33) | 7.99× (7.50–8.52) | 7.06× (6.67–7.47) | 13.87× (13.16–14.61) | 13.01× (12.33–13.72) | 4.09× (3.88–4.31) | 4.54× (4.31–4.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.179 s | 1,171 | 11.6 | 3.42× (3.34–3.50) | 5.00× (4.84–5.16) | 6.21× (6.05–6.37) | 5.98× (5.84–6.12) | 6.02× (5.79–6.25) | 17.28× (16.85–17.73) | 16.21× (15.90–16.54) | 5.10× (4.99–5.21) | 5.66× (5.53–5.78) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,299 | 3.2 | 0.67× (0.66–0.68) | 3.96× (3.90–4.03) | 5.28× (5.18–5.38) | 4.17× (4.12–4.23) | 7.26× (7.17–7.34) | 3.12× (3.03–3.21) | 3.09× (3.04–3.14) | 1.17× (1.13–1.20) | 2.23× (2.00–2.47) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,087 | 3.9 | 0.51× (0.46–0.57) | 2.71× (2.45–3.00) | 5.42× (4.90–5.98) | 3.42× (3.08–3.78) | 5.78× (5.22–6.41) | 2.55× (2.29–2.83) | 2.52× (2.28–2.79) | 0.95× (0.86–1.06) | 1.82× (1.65–2.00) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,090 | 3.8 | 0.54× (0.52–0.55) | 2.83× (2.76–2.90) | 5.69× (5.52–5.87) | 3.56× (3.49–3.64) | 6.09× (5.93–6.25) | 2.65× (2.58–2.72) | 2.62× (2.56–2.69) | 0.99× (0.95–1.03) | 1.89× (1.69–2.12) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 830 | 4.8 | 3.03× (2.98–3.08) | 3.43× (3.37–3.48) | 4.28× (4.21–4.35) | 4.60× (4.53–4.68) | 5.09× (5.00–5.19) | 3.10× (3.05–3.15) | 2.54× (2.50–2.58) | 2.34× (2.30–2.38) | 3.41× (3.36–3.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,177 | 6.4 | 2.31× (2.12–2.51) | 2.94× (2.70–3.20) | 4.55× (4.13–5.01) | 3.89× (3.30–4.59) | 5.33× (4.90–5.80) | 4.23× (3.88–4.60) | 3.46× (3.18–3.77) | 3.19× (2.94–3.47) | 4.66× (4.28–5.06) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,032 | 12.5 | 2.02× (1.92–2.11) | 2.07× (1.87–2.30) | 3.35× (3.21–3.50) | 2.32× (2.20–2.45) | 4.34× (4.16–4.52) | 3.84× (3.70–3.99) | 3.15× (3.03–3.27) | 2.90× (2.80–3.01) | 4.23× (4.08–4.39) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.103 s | 78 | 48.3 | 1.45× (1.33–1.59) | 2.77× (2.54–3.03) | 2.53× (2.31–2.79) | 2.59× (2.37–2.82) | 2.92× (2.68–3.19) | 3.12× (2.86–3.40) | 3.13× (2.86–3.42) | 1.33× (1.22–1.45) | 1.48× (1.36–1.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.062 s | 129 | 53.7 | 1.40× (1.32–1.50) | 2.67× (2.56–2.78) | 2.67× (2.44–2.92) | 3.38× (3.15–3.62) | 3.13× (2.95–3.32) | 5.25× (4.96–5.57) | 5.27× (4.99–5.57) | 2.24× (2.12–2.36) | 2.49× (2.36–2.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 164 | 68.7 | 1.52× (1.46–1.58) | 2.50× (2.41–2.60) | 2.55× (2.44–2.67) | 3.06× (2.95–3.18) | 3.35× (3.26–3.44) | 6.73× (6.57–6.89) | 6.75× (6.58–6.93) | 2.87× (2.78–2.95) | 3.19× (3.07–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 87 | 43.0 | 1.66× (1.65–1.68) | 3.34× (3.32–3.37) | 2.90× (2.85–2.95) | 3.00× (2.97–3.02) | 3.44× (3.33–3.57) | 4.01× (3.97–4.05) | 4.22× (4.18–4.26) | 1.67× (1.63–1.70) | 1.96× (1.93–1.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 145 | 48.8 | 1.51× (1.49–1.54) | 3.18× (3.01–3.36) | 2.83× (2.77–2.88) | 3.86× (3.80–3.92) | 3.45× (3.40–3.50) | 6.67× (6.57–6.77) | 7.02× (6.92–7.12) | 2.77× (2.70–2.85) | 3.25× (3.20–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 174 | 65.8 | 1.64× (1.59–1.68) | 2.62× (2.52–2.72) | 2.59× (2.48–2.70) | 3.56× (3.40–3.73) | 3.38× (3.24–3.52) | 8.01× (7.88–8.14) | 8.43× (8.25–8.62) | 3.33× (3.20–3.46) | 3.91× (3.81–4.01) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,036 | 4.2 | 0.78× (0.76–0.80) | 4.25× (4.14–4.36) | 5.32× (5.18–5.47) | 3.83× (3.74–3.93) | 8.35× (8.13–8.58) | 2.81× (2.73–2.89) | 2.85× (2.77–2.92) | 1.18× (1.15–1.22) | 2.14× (2.08–2.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 772 | 5.7 | 0.50× (0.49–0.52) | 2.42× (2.36–2.47) | 4.84× (4.73–4.95) | 2.91× (2.85–2.97) | 6.27× (6.15–6.40) | 2.12× (2.07–2.17) | 2.15× (2.10–2.20) | 0.89× (0.88–0.91) | 1.61× (1.57–1.65) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 784 | 5.5 | 0.52× (0.50–0.53) | 2.44× (2.39–2.50) | 4.93× (4.77–5.10) | 2.94× (2.88–3.00) | 6.41× (6.30–6.52) | 2.14× (2.09–2.18) | 2.17× (2.12–2.21) | 0.90× (0.88–0.93) | 1.62× (1.59–1.66) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 318 | 12.0 | 2.28× (2.22–2.34) | 4.54× (4.48–4.59) | 5.10× (5.01–5.19) | 5.44× (5.37–5.52) | 5.56× (5.48–5.64) | 5.34× (5.25–5.43) | 5.23× (5.16–5.31) | 1.86× (1.84–1.88) | 2.23× (2.19–2.28) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 424 | 16.8 | 1.69× (1.62–1.75) | 3.48× (3.27–3.70) | 4.11× (3.94–4.29) | 4.69× (4.51–4.88) | 4.63× (4.45–4.81) | 6.99× (6.71–7.28) | 6.85× (6.59–7.12) | 2.43× (2.35–2.52) | 2.92× (2.80–3.05) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 476 | 26.5 | 1.65× (1.58–1.73) | 2.64× (2.47–2.82) | 3.49× (3.37–3.63) | 3.77× (3.60–3.96) | 4.20× (3.95–4.47) | 7.94× (7.67–8.21) | 7.78× (7.51–8.06) | 2.76× (2.66–2.87) | 3.32× (3.21–3.44) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.30× (3.27–3.34) | 7.57× (7.45–7.68) | 7.87× (7.75–8.00) | 8.88× (8.78–8.99) | 7.85× (7.72–7.99) | 8.22× (8.11–8.34) | 7.72× (7.63–7.80) | 2.43× (2.41–2.44) | 2.68× (2.66–2.70) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.11× (3.07–3.15) | 7.01× (6.94–7.09) | 7.43× (7.29–7.57) | 8.49× (8.39–8.60) | 7.16× (7.07–7.25) | 7.47× (7.40–7.55) | 7.01× (6.96–7.07) | 2.21× (2.18–2.23) | 2.44× (2.40–2.47) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.21× (3.12–3.31) | 5.29× (5.14–5.43) | 5.71× (5.54–5.89) | 6.34× (6.19–6.50) | 5.59× (5.39–5.79) | 4.72× (4.64–4.79) | 4.42× (4.34–4.51) | 1.39× (1.37–1.41) | 1.54× (1.51–1.56) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.71) | 3.34× (3.29–3.39) | 4.51× (4.46–4.56) | 3.85× (3.80–3.90) | 6.61× (6.54–6.69) | 2.90× (2.81–3.00) | 2.88× (2.82–2.93) | 1.15× (1.12–1.19) | 1.88× (1.85–1.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.49–0.60) | 2.55× (2.30–2.83) | 4.63× (4.17–5.12) | 3.09× (2.79–3.43) | 5.15× (4.64–5.72) | 2.31× (2.07–2.57) | 2.29× (2.06–2.54) | 0.92× (0.82–1.02) | 1.49× (1.35–1.65) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.96× (2.89–3.04) | 4.95× (4.81–5.11) | 3.29× (3.23–3.35) | 5.52× (5.38–5.65) | 2.46× (2.39–2.52) | 2.43× (2.38–2.49) | 0.97× (0.94–1.01) | 1.59× (1.55–1.62) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.88× (2.84–2.93) | 3.14× (3.10–3.19) | 3.76× (3.70–3.82) | 4.35× (4.28–4.42) | 4.81× (4.72–4.90) | 2.95× (2.90–3.00) | 2.43× (2.39–2.47) | 2.25× (2.21–2.29) | 2.94× (2.90–2.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.28–2.43) | 2.58× (2.48–2.69) | 3.50× (3.39–3.61) | 3.46× (3.35–3.57) | 3.78× (3.66–3.91) | 2.23× (2.16–2.31) | 1.84× (1.77–1.90) | 1.70× (1.65–1.75) | 2.22× (2.17–2.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.14× (2.09–2.21) | 1.79× (1.73–1.84) | 2.38× (2.32–2.44) | 2.15× (2.08–2.22) | 2.24× (2.18–2.31) | 1.14× (1.11–1.18) | 0.94× (0.91–0.97) | 0.87× (0.85–0.90) | 1.14× (1.11–1.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.44× (1.32–1.58) | 2.68× (2.46–2.92) | 2.47× (2.25–2.71) | 2.56× (2.35–2.79) | 2.89× (2.65–3.15) | 3.08× (2.83–3.36) | 3.09× (2.84–3.37) | 1.32× (1.22–1.44) | 1.43× (1.31–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.42) | 2.63× (2.61–2.66) | 2.36× (2.34–2.38) | 3.17× (3.15–3.20) | 2.75× (2.73–2.77) | 2.87× (2.84–2.90) | 2.88× (2.85–2.91) | 1.23× (1.21–1.25) | 1.33× (1.31–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.67× (1.63–1.71) | 2.64× (2.59–2.71) | 2.22× (2.15–2.29) | 3.01× (2.94–3.08) | 2.85× (2.79–2.92) | 2.24× (2.21–2.28) | 2.25× (2.22–2.28) | 0.96× (0.94–0.98) | 1.04× (1.02–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.64–1.67) | 3.24× (3.23–3.26) | 2.83× (2.79–2.87) | 2.97× (2.94–2.99) | 3.41× (3.29–3.53) | 3.96× (3.92–4.00) | 4.17× (4.13–4.21) | 1.66× (1.62–1.69) | 1.90× (1.88–1.92) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.49–1.53) | 3.01× (2.97–3.04) | 2.57× (2.53–2.61) | 3.58× (3.54–3.62) | 3.02× (2.99–3.06) | 3.49× (3.43–3.54) | 3.67× (3.61–3.74) | 1.46× (1.42–1.50) | 1.68× (1.65–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.80–1.86) | 2.84× (2.79–2.90) | 2.29× (2.23–2.36) | 3.26× (3.19–3.34) | 3.05× (2.94–3.16) | 2.59× (2.54–2.65) | 2.73× (2.68–2.78) | 1.08× (1.06–1.11) | 1.25× (1.22–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.79–0.83) | 2.95× (2.88–3.02) | 4.07× (3.96–4.18) | 3.38× (3.30–3.47) | 7.19× (7.00–7.39) | 2.52× (2.45–2.58) | 2.55× (2.49–2.62) | 1.15× (1.12–1.18) | 1.62× (1.59–1.66) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.15× (2.10–2.19) | 3.87× (3.79–3.95) | 2.60× (2.56–2.64) | 5.37× (5.26–5.47) | 1.88× (1.85–1.91) | 1.91× (1.87–1.94) | 0.86× (0.84–0.88) | 1.21× (1.19–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.39× (2.35–2.44) | 3.94× (3.77–4.10) | 2.69× (2.65–2.73) | 5.60× (5.53–5.68) | 1.94× (1.90–1.97) | 1.96× (1.93–2.00) | 0.89× (0.87–0.91) | 1.25× (1.23–1.27) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.24× (2.18–2.30) | 4.36× (4.30–4.42) | 4.86× (4.80–4.93) | 5.29× (5.22–5.36) | 5.41× (5.33–5.48) | 5.19× (5.10–5.27) | 5.09× (5.02–5.16) | 1.83× (1.81–1.85) | 2.02× (1.99–2.05) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.69× (1.66–1.73) | 3.31× (3.23–3.39) | 3.70× (3.64–3.77) | 4.37× (4.27–4.46) | 3.96× (3.86–4.06) | 3.69× (3.59–3.80) | 3.62× (3.53–3.72) | 1.30× (1.27–1.33) | 1.44× (1.40–1.48) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.72–1.84) | 2.68× (2.60–2.76) | 3.01× (2.91–3.10) | 3.33× (3.25–3.40) | 3.23× (3.06–3.42) | 2.37× (2.31–2.43) | 2.32× (2.27–2.37) | 0.83× (0.82–0.85) | 0.92× (0.90–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.36) | 1.01× (1.01–1.01) | 0.82× (0.81–0.83) | 11.42× (11.39–11.45) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.35× (0.34–0.37) | 0.43× (0.36–0.51) | 0.73× (0.70–0.76) | 0.62× (0.60–0.64) | 5.82× (5.64–6.01) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.36–0.39) | 0.62× (0.49–0.78) | 0.66× (0.63–0.69) | 0.57× (0.54–0.60) | 3.86× (3.69–4.03) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.94–1.94) | 0.92× (0.92–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.30× (0.29–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.59) | 2.24× (2.23–2.25) | 0.88× (0.87–0.89) | 10.56× (10.51–10.62) | 0.87× (0.86–0.87) | 0.91× (0.90–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.67–0.73) | 0.66× (0.61–0.70) | 1.65× (1.58–1.72) | 0.83× (0.79–0.87) | 5.98× (5.72–6.24) | 0.49× (0.47–0.51) | 0.51× (0.49–0.53) | 0.55× (0.53–0.58) | 0.27× (0.26–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.64–0.72) | 0.75× (0.67–0.85) | 1.21× (1.15–1.28) | 0.74× (0.71–0.78) | 3.55× (3.37–3.74) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.12–5.16) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.49–0.52) | 0.38× (0.35–0.42) | 0.90× (0.88–0.92) | 0.73× (0.71–0.74) | 3.12× (3.05–3.18) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.63× (0.61–0.65) | 0.45× (0.45–0.46) | 0.86× (0.85–0.87) | 0.81× (0.79–0.83) | 2.51× (2.47–2.54) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.18× (5.16–5.20) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.48× (0.46–0.50) | 0.36× (0.33–0.39) | 0.85× (0.83–0.88) | 0.71× (0.67–0.75) | 2.94× (2.85–3.02) | 0.18× (0.18–0.19) | 0.20× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.45× (0.43–0.48) | 0.80× (0.78–0.81) | 0.80× (0.78–0.82) | 2.29× (2.25–2.34) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.26× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.40× (6.38–6.43) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.10× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.30) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.89× (0.89–0.90) | 6.14× (6.12–6.17) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.49× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.74) | 7.03× (7.02–7.05) | 0.43× (0.42–0.43) | 0.45× (0.44–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.47–0.50) | 0.46× (0.41–0.51) | 1.10× (1.07–1.12) | 0.76× (0.73–0.79) | 3.61× (3.52–3.70) | 0.22× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.50) | 0.45× (0.42–0.48) | 0.89× (0.87–0.92) | 0.73× (0.70–0.76) | 2.29× (2.23–2.35) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 560 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 962 | 1.96 | 1.10× (1.09–1.11) | 84% | 1.02× (1.01–1.03) | 1.04× (1.02–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,171 | 3.13 | 1.74× (1.71–1.78) | 52% | 1.22× (1.19–1.24) | 1.70× (1.66–1.74) |

**Best:** mibz2 at 4 threads (1,171 MB/s); lbzip2 at 4 threads (240 MB/s); pbz2 at 4 threads (347 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.00, lbzip2 1t 0.07, lbzip2 2t 0.26, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.44, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 13%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.51 | 0.02 | 0.09 | 0.179 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 51.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.46 | 17.6% |
| T-vector build | 1.49 | 18.0% |
| walk (the one each build uses) | 4.27 | 51.4% |
| of which: segment assembly | 0.18 | 2.2% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.31 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.397 | 1.064 | (in its total) | 2.67× (2.65–2.69) |  |
| walk | 1.062 | 2.072 | (in its total) | 1.95× (1.94–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.047 | 0.044 | (in its total) | 0.95× (0.93–0.97) |  |
| inverse BWT, total | 1.506 | 3.180 | 1.886 | 2.11× (2.10–2.12) | 1.25× (1.24–1.26) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m28s ± 6m40s |
| 4 threads | 26m03s ± 3m41s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m31s ± 2m39s |
| the scanner alone (its serial part) | 6m59s ± 26.3s |
| the workers alone, over 4 | 18m31s ± 2m39s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.43 ns a byte of output at 4 threads (CPU, summed over them), 1.56 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

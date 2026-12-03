# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2475/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d3d795c`](<https://github.com/lmmx/mibz2/commit/d3d795c3ed79688d592bfac0d3232b909b3e9681>) (2026-12-03).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/47166197445>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.379 s | 553 | 6.7 | 3.48× (3.35–3.62) | 8.13× (7.67–8.62) | 8.58× (8.00–9.21) | 9.28× (9.07–9.51) | 8.58× (8.04–9.16) | 8.81× (8.40–9.24) | 8.57× (8.12–9.04) | 2.65× (2.49–2.82) | 2.86× (2.77–2.95) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.228 s | 918 | 7.5 | 3.58× (3.31–3.88) | 7.28× (6.84–7.74) | 8.27× (7.89–8.66) | 8.39× (8.09–8.72) | 7.58× (7.21–7.98) | 14.64× (13.99–15.33) | 14.24× (13.43–15.10) | 4.40× (4.12–4.71) | 4.75× (4.50–5.02) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.192 s | 1,092 | 12.1 | 3.50× (3.28–3.74) | 5.59× (4.91–6.35) | 7.03× (6.35–7.77) | 6.64× (6.15–7.16) | 6.41× (5.94–6.92) | 17.59× (17.12–18.07) | 17.11× (16.62–17.61) | 5.29× (5.05–5.55) | 5.71× (5.58–5.84) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,250 | 3.3 | 0.65× (0.62–0.68) | 3.77× (3.65–3.90) | 5.02× (4.86–5.20) | 4.02× (3.91–4.14) | 7.09× (6.86–7.32) | 2.97× (2.87–3.08) | 2.97× (2.86–3.08) | 1.12× (1.09–1.16) | 2.38× (2.19–2.58) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,047 | 4.0 | 0.52× (0.50–0.54) | 2.71× (2.61–2.80) | 5.51× (5.32–5.70) | 3.43× (3.33–3.54) | 5.90× (5.72–6.09) | 2.55× (2.45–2.65) | 2.54× (2.47–2.62) | 0.96× (0.93–1.00) | 2.03× (1.87–2.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,031 | 4.0 | 0.51× (0.50–0.52) | 2.65× (2.59–2.72) | 5.27× (5.14–5.42) | 3.38× (3.30–3.46) | 5.88× (5.73–6.04) | 2.48× (2.41–2.56) | 2.48× (2.41–2.55) | 0.94× (0.91–0.97) | 1.99× (1.81–2.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 817 | 4.9 | 3.05× (3.01–3.08) | 3.41× (3.36–3.46) | 4.25× (4.18–4.31) | 4.59× (4.55–4.63) | 5.19× (5.09–5.30) | 3.09× (3.05–3.13) | 2.54× (2.50–2.57) | 2.41× (2.37–2.46) | 3.39× (3.35–3.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,098 | 6.7 | 2.29× (2.20–2.38) | 3.03× (2.75–3.33) | 4.54× (4.30–4.78) | 3.54× (3.34–3.76) | 5.24× (4.94–5.55) | 4.07× (3.83–4.32) | 3.34× (3.14–3.55) | 3.18× (3.02–3.34) | 4.46× (4.20–4.75) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,021 | 12.8 | 2.07× (1.96–2.19) | 2.04× (1.82–2.28) | 3.32× (3.13–3.52) | 2.35× (2.21–2.50) | 4.57× (4.37–4.78) | 3.84× (3.62–4.08) | 3.15× (2.98–3.34) | 3.00× (2.88–3.13) | 4.22× (3.98–4.47) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.105 s | 76 | 49.4 | 1.50× (1.44–1.57) | 2.84× (2.74–2.94) | 2.59× (2.48–2.70) | 2.71× (2.61–2.81) | 3.11× (2.99–3.24) | 3.22× (3.11–3.34) | 3.41× (3.27–3.56) | 1.36× (1.30–1.42) | 1.53× (1.48–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.062 s | 129 | 53.5 | 1.47× (1.39–1.54) | 2.84× (2.72–2.96) | 2.82× (2.62–3.04) | 3.48× (3.36–3.60) | 3.39× (3.09–3.71) | 5.41× (5.24–5.60) | 5.74× (5.52–5.97) | 2.28× (2.20–2.37) | 2.58× (2.49–2.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.050 s | 160 | 68.8 | 1.53× (1.48–1.59) | 2.62× (2.39–2.86) | 2.98× (2.40–3.70) | 3.51× (3.10–3.98) | 3.74× (3.26–4.30) | 6.78× (6.68–6.87) | 7.18× (6.97–7.40) | 2.86× (2.80–2.92) | 3.22× (3.13–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 84 | 44.8 | 1.61× (1.57–1.65) | 3.29× (3.10–3.49) | 2.80× (2.72–2.88) | 2.95× (2.86–3.04) | 3.38× (3.22–3.55) | 3.86× (3.75–3.96) | 4.35× (4.18–4.52) | 1.66× (1.61–1.71) | 1.93× (1.87–1.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.069 s | 140 | 50.2 | 1.55× (1.46–1.65) | 3.04× (2.93–3.15) | 2.87× (2.76–2.99) | 4.17× (3.57–4.88) | 3.43× (3.34–3.53) | 6.52× (6.39–6.65) | 7.35× (7.16–7.54) | 2.80× (2.72–2.89) | 3.26× (3.15–3.37) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.057 s | 168 | 67.6 | 1.60× (1.56–1.65) | 2.80× (2.54–3.09) | 2.73× (2.53–2.96) | 3.64× (3.44–3.84) | 3.58× (3.32–3.85) | 7.89× (7.71–8.06) | 8.89× (8.57–9.21) | 3.39× (3.24–3.55) | 3.94× (3.78–4.11) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,015 | 4.3 | 0.77× (0.75–0.79) | 4.13× (4.05–4.21) | 5.15× (5.05–5.25) | 3.73× (3.66–3.81) | 8.53× (8.37–8.69) | 2.79× (2.71–2.86) | 2.82× (2.76–2.89) | 1.17× (1.14–1.20) | 2.08× (2.03–2.12) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 769 | 5.8 | 0.50× (0.47–0.53) | 2.37× (2.23–2.52) | 5.01× (4.59–5.47) | 2.87× (2.70–3.05) | 6.33× (5.91–6.77) | 2.12× (2.03–2.22) | 2.15× (2.03–2.28) | 0.89× (0.85–0.94) | 1.58× (1.49–1.68) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 760 | 5.7 | 0.50× (0.48–0.51) | 2.42× (2.31–2.53) | 4.76× (4.56–4.97) | 2.86× (2.78–2.95) | 6.40× (6.28–6.52) | 2.10× (2.03–2.18) | 2.13× (2.07–2.19) | 0.89× (0.86–0.92) | 1.57× (1.52–1.61) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 308 | 12.4 | 2.32× (2.29–2.34) | 4.87× (4.58–5.18) | 5.58× (5.11–6.09) | 5.56× (5.32–5.81) | 5.92× (5.50–6.37) | 5.50× (5.32–5.70) | 5.87× (5.44–6.33) | 1.95× (1.86–2.04) | 2.25× (2.18–2.33) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.039 s | 408 | 17.2 | 1.75× (1.60–1.90) | 3.65× (3.35–3.97) | 4.62× (4.17–5.13) | 4.60× (4.33–4.89) | 4.87× (4.57–5.19) | 7.08× (6.63–7.55) | 7.55× (7.21–7.90) | 2.51× (2.41–2.61) | 2.90× (2.72–3.08) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.035 s | 447 | 28.2 | 1.61× (1.52–1.71) | 2.93× (2.59–3.32) | 4.02× (3.47–4.65) | 3.99× (3.69–4.32) | 4.64× (4.12–5.22) | 7.98× (7.47–8.51) | 8.51× (7.79–9.29) | 2.83× (2.63–3.04) | 3.27× (3.12–3.42) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.47× (3.33–3.61) | 8.08× (7.63–8.57) | 8.53× (7.95–9.16) | 9.24× (9.03–9.46) | 8.54× (8.00–9.12) | 8.77× (8.36–9.20) | 8.53× (8.09–9.00) | 2.64× (2.49–2.81) | 2.84× (2.75–2.93) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.44× (3.23–3.67) | 7.66× (7.16–8.20) | 7.83× (7.30–8.39) | 8.81× (8.42–9.23) | 7.65× (7.23–8.10) | 7.82× (7.57–8.08) | 7.61× (7.32–7.92) | 2.36× (2.25–2.47) | 2.53× (2.48–2.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.36× (3.14–3.60) | 5.99× (5.19–6.91) | 6.61× (5.86–7.45) | 7.13× (6.53–7.79) | 6.13× (5.54–6.78) | 4.85× (4.68–5.02) | 4.72× (4.55–4.89) | 1.46× (1.39–1.53) | 1.57× (1.53–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.65–0.70) | 3.21× (3.08–3.35) | 4.31× (4.14–4.48) | 3.70× (3.56–3.84) | 6.44× (6.17–6.72) | 2.76× (2.64–2.88) | 2.75× (2.64–2.88) | 1.10× (1.07–1.14) | 1.82× (1.74–1.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.54–0.57) | 2.58× (2.49–2.68) | 4.74× (4.62–4.86) | 3.12× (3.03–3.22) | 5.28× (5.12–5.44) | 2.32× (2.23–2.41) | 2.31× (2.25–2.38) | 0.93× (0.90–0.96) | 1.53× (1.49–1.57) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.53× (0.52–0.54) | 2.85× (2.80–2.90) | 4.69× (4.59–4.79) | 3.14× (3.07–3.20) | 5.35× (5.22–5.48) | 2.31× (2.25–2.38) | 2.31× (2.25–2.36) | 0.93× (0.90–0.96) | 1.53× (1.48–1.57) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.87–2.94) | 3.16× (3.11–3.20) | 3.79× (3.74–3.83) | 4.34× (4.30–4.38) | 4.90× (4.80–5.01) | 2.94× (2.90–2.98) | 2.43× (2.40–2.46) | 2.32× (2.28–2.35) | 2.95× (2.90–3.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.31–2.40) | 2.55× (2.47–2.63) | 3.44× (3.35–3.54) | 3.37× (3.26–3.49) | 3.72× (3.59–3.85) | 2.16× (2.08–2.24) | 1.78× (1.71–1.85) | 1.70× (1.66–1.73) | 2.16× (2.09–2.24) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.16× (2.08–2.25) | 1.77× (1.68–1.86) | 2.33× (2.24–2.42) | 2.14× (2.03–2.26) | 2.26× (2.15–2.38) | 1.12× (1.07–1.17) | 0.92× (0.88–0.96) | 0.88× (0.85–0.91) | 1.12× (1.07–1.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.43–1.55) | 2.76× (2.67–2.85) | 2.52× (2.43–2.62) | 2.68× (2.58–2.78) | 3.08× (2.95–3.20) | 3.18× (3.07–3.30) | 3.37× (3.23–3.52) | 1.35× (1.29–1.41) | 1.47× (1.43–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.43–1.48) | 2.74× (2.65–2.82) | 2.50× (2.37–2.64) | 3.29× (3.23–3.35) | 3.02× (2.77–3.29) | 2.93× (2.90–2.96) | 3.11× (3.05–3.16) | 1.24× (1.22–1.27) | 1.36× (1.34–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.71× (1.64–1.79) | 2.90× (2.59–3.25) | 2.76× (2.15–3.55) | 3.51× (3.06–4.02) | 3.46× (2.91–4.11) | 2.28× (2.23–2.34) | 2.42× (2.36–2.48) | 0.97× (0.94–1.00) | 1.06× (1.03–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.56–1.64) | 3.23× (3.05–3.42) | 2.73× (2.66–2.80) | 2.92× (2.83–3.01) | 3.34× (3.19–3.51) | 3.81× (3.71–3.92) | 4.29× (4.13–4.47) | 1.65× (1.60–1.70) | 1.88× (1.83–1.93) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.56× (1.48–1.65) | 3.02× (2.96–3.07) | 2.62× (2.54–2.69) | 3.93× (3.35–4.61) | 3.11× (2.99–3.23) | 3.45× (3.43–3.47) | 3.88× (3.82–3.95) | 1.49× (1.45–1.54) | 1.70× (1.66–1.74) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.79–1.83) | 3.11× (2.83–3.43) | 2.43× (2.24–2.63) | 3.45× (3.27–3.65) | 3.31× (3.08–3.55) | 2.56× (2.53–2.58) | 2.88× (2.83–2.93) | 1.11× (1.08–1.14) | 1.26× (1.23–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.79–0.83) | 2.95× (2.85–3.05) | 4.12× (4.01–4.23) | 3.33× (3.27–3.39) | 7.42× (7.30–7.55) | 2.52× (2.46–2.59) | 2.56× (2.51–2.61) | 1.16× (1.13–1.18) | 1.63× (1.57–1.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.51–0.58) | 2.10× (1.98–2.24) | 3.98× (3.71–4.27) | 2.55× (2.40–2.71) | 5.37× (5.01–5.76) | 1.87× (1.79–1.95) | 1.89× (1.79–2.00) | 0.85× (0.81–0.90) | 1.20× (1.13–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.55) | 2.40× (2.32–2.47) | 3.95× (3.79–4.12) | 2.62× (2.55–2.70) | 5.60× (5.49–5.71) | 1.91× (1.84–1.98) | 1.93× (1.88–1.99) | 0.87× (0.84–0.91) | 1.23× (1.19–1.28) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.24–2.30) | 4.69× (4.43–4.96) | 5.30× (4.83–5.82) | 5.41× (5.17–5.65) | 5.75× (5.35–6.19) | 5.33× (5.15–5.52) | 5.70× (5.29–6.14) | 1.92× (1.83–2.01) | 2.06× (2.01–2.11) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.74× (1.68–1.80) | 3.58× (3.32–3.85) | 4.14× (3.74–4.58) | 4.45× (4.32–4.58) | 4.32× (4.05–4.61) | 3.78× (3.60–3.98) | 4.04× (3.77–4.33) | 1.36× (1.29–1.44) | 1.46× (1.41–1.51) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.75× (1.65–1.85) | 3.04× (2.72–3.40) | 3.46× (2.98–4.01) | 3.60× (3.34–3.88) | 3.73× (3.22–4.33) | 2.38× (2.25–2.50) | 2.54× (2.35–2.74) | 0.85× (0.81–0.90) | 0.92× (0.89–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.33× (0.32–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.44× (11.41–11.47) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.41× (0.36–0.47) | 0.72× (0.70–0.75) | 0.60× (0.59–0.62) | 5.71× (5.58–5.84) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.35–0.39) | 0.50× (0.44–0.56) | 0.67× (0.64–0.70) | 0.58× (0.55–0.61) | 3.84× (3.66–4.02) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.23) | 0.88× (0.87–0.89) | 10.51× (10.50–10.53) | 0.86× (0.86–0.87) | 0.89× (0.88–0.90) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.73× (0.64–0.82) | 1.69× (1.64–1.73) | 0.85× (0.83–0.87) | 6.11× (5.95–6.28) | 0.50× (0.49–0.51) | 0.52× (0.50–0.53) | 0.57× (0.55–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.66–0.73) | 0.73× (0.68–0.77) | 1.23× (1.18–1.28) | 0.76× (0.73–0.79) | 3.60× (3.46–3.75) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.48–0.52) | 0.42× (0.41–0.43) | 0.90× (0.87–0.93) | 0.72× (0.69–0.75) | 3.11× (3.01–3.21) | 0.20× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.63–0.66) | 0.46× (0.45–0.46) | 0.87× (0.85–0.88) | 0.81× (0.78–0.84) | 2.52× (2.48–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.17× (5.16–5.19) | 0.32× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.46–0.49) | 0.36× (0.33–0.39) | 0.84× (0.82–0.86) | 0.70× (0.67–0.73) | 2.85× (2.78–2.93) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.29× (0.28–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.47× (0.43–0.50) | 0.80× (0.79–0.81) | 0.82× (0.79–0.85) | 2.30× (2.27–2.33) | 0.14× (0.14–0.14) | 0.14× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.28) | 1.28× (1.28–1.28) | 0.92× (0.92–0.93) | 6.41× (6.39–6.42) | 0.42× (0.42–0.43) | 0.44× (0.43–0.45) | 1.10× (1.10–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.30) | 0.24× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.90–0.91) | 6.17× (6.15–6.19) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.14× (6.13–6.16) | 0.40× (0.40–0.41) | 0.42× (0.41–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.74× (0.73–0.74) | 7.05× (7.03–7.08) | 0.43× (0.43–0.43) | 0.46× (0.45–0.47) | 0.69× (0.68–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 36 MB | 0.47× (0.45–0.49) | 0.45× (0.41–0.49) | 1.08× (1.03–1.13) | 0.70× (0.68–0.73) | 3.51× (3.37–3.65) | 0.21× (0.21–0.22) | 0.23× (0.22–0.24) | 0.34× (0.33–0.36) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.48× (0.47–0.50) | 0.40× (0.37–0.43) | 0.90× (0.86–0.93) | 0.71× (0.69–0.74) | 2.28× (2.22–2.34) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 553 | 1.82 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 918 | 2.02 | 1.12× (1.10–1.15) | 83% | 1.06× (1.00–1.13) | 1.11× (1.06–1.17) |
| 4: all 4 CPUs, sharing SMT siblings | 1,092 | 3.28 | 1.81× (1.76–1.86) | 50% | 1.34× (1.17–1.53) | 1.75× (1.63–1.89) |

**Best:** mibz2 at 4 threads (1,092 MB/s); lbzip2 at 4 threads (228 MB/s); pbz2 at 4 threads (321 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.02, lbzip2 1t 0.07, lbzip2 2t 0.15, lbzip2 4t 0.35, pbz2 1t 0.00, pbz2 2t 0.35, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 11%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.54 | 0.02 | 0.08 | 0.192 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.0s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.74 | 8.5% |
| MTF + RLE2 | 1.59 | 18.3% |
| T-vector build | 1.55 | 17.9% |
| walk (the one each build uses) | 4.45 | 51.0% |
| of which: segment assembly | 0.19 | 2.2% |
| RLE1 | 0.12 | 1.3% |
| CRC | 0.26 | 3.0% |
| **total** | 8.71 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.393 | 1.060 | (in its total) | 2.70× (2.67–2.72) |  |
| walk | 1.094 | 2.067 | (in its total) | 1.89× (1.86–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.049 | 0.048 | (in its total) | 0.98× (0.92–1.03) |  |
| inverse BWT, total | 1.538 | 3.180 | 1.893 | 2.06× (2.04–2.09) | 1.23× (1.22–1.24) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m56s ± 6m44s |
| 4 threads | 27m34s ± 4m05s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m49s ± 2m53s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 19m49s ± 2m53s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.60 ns a byte of output at 4 threads (CPU, summed over them), 1.57 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

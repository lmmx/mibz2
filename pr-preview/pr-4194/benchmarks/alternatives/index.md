# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4194/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`1d0a904`](<https://github.com/lmmx/mibz2/commit/1d0a904d9a32698ae1407976174f469305b76d19>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52905250108>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.313 s | 671 | 4.9 | 4.79× (4.76–4.82) | 11.00× (10.95–11.05) | 11.29× (11.22–11.36) | 12.46× (12.40–12.52) | 11.09× (11.04–11.14) | 12.04× (11.99–12.10) | 11.10× (11.03–11.17) | 3.59× (3.57–3.61) | 4.19× (4.17–4.22) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.173 s | 1,215 | 5.0 | 5.00× (4.65–5.37) | 10.53× (9.97–11.14) | 11.91× (11.37–12.47) | 11.89× (11.31–12.50) | 10.69× (10.23–11.16) | 21.53× (20.55–22.55) | 19.84× (18.95–20.77) | 6.42× (6.11–6.74) | 7.49× (7.14–7.87) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.133 s | 1,578 | 7.0 | 5.28× (5.19–5.37) | 8.03× (7.86–8.21) | 9.95× (9.69–10.22) | 9.20× (8.93–9.48) | 9.21× (8.99–9.44) | 28.20× (27.68–28.72) | 25.99× (25.49–26.50) | 8.41× (8.22–8.59) | 9.81× (9.63–10.01) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,124 | 3.2 | 0.68× (0.67–0.69) | 4.17× (3.99–4.35) | 5.17× (5.02–5.33) | 4.09× (4.04–4.14) | 7.04× (6.93–7.15) | 3.41× (3.37–3.45) | 3.05× (3.01–3.08) | 1.16× (1.13–1.18) | 1.72× (1.70–1.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 968 | 3.8 | 0.56× (0.55–0.57) | 2.99× (2.93–3.04) | 5.94× (5.81–6.07) | 3.57× (3.51–3.63) | 6.06× (5.96–6.17) | 2.95× (2.90–3.01) | 2.64× (2.59–2.69) | 1.00× (0.98–1.02) | 1.49× (1.47–1.52) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 932 | 3.9 | 0.55× (0.54–0.55) | 2.89× (2.86–2.93) | 5.73× (5.66–5.80) | 3.42× (3.39–3.46) | 5.87× (5.79–5.95) | 2.84× (2.80–2.88) | 2.54× (2.51–2.57) | 0.96× (0.95–0.98) | 1.44× (1.42–1.45) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 653 | 5.3 | 2.95× (2.93–2.97) | 3.40× (3.37–3.42) | 4.36× (4.33–4.39) | 4.40× (4.37–4.43) | 4.64× (4.61–4.67) | 2.87× (2.85–2.90) | 2.37× (2.35–2.38) | 2.31× (2.30–2.33) | 3.38× (3.36–3.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 945 | 6.8 | 2.34× (2.24–2.45) | 3.05× (2.76–3.36) | 4.25× (3.96–4.55) | 3.75× (3.32–4.23) | 4.99× (4.70–5.29) | 4.01× (3.78–4.24) | 3.30× (3.11–3.50) | 3.23× (3.04–3.42) | 4.72× (4.45–5.00) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 856 | 13.3 | 2.01× (1.95–2.07) | 2.11× (1.99–2.25) | 3.22× (3.07–3.38) | 2.45× (2.29–2.63) | 4.26× (4.14–4.39) | 3.72× (3.60–3.85) | 3.07× (2.96–3.18) | 3.00× (2.90–3.10) | 4.39× (4.24–4.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.116 s | 69 | 47.8 | 1.52× (1.51–1.52) | 3.06× (3.02–3.09) | 2.76× (2.71–2.80) | 2.80× (2.78–2.81) | 3.26× (3.20–3.32) | 3.54× (3.51–3.56) | 3.52× (3.50–3.54) | 1.39× (1.38–1.41) | 1.58× (1.56–1.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.068 s | 118 | 52.5 | 1.48× (1.45–1.51) | 3.00× (2.91–3.09) | 2.87× (2.75–3.00) | 3.64× (3.56–3.73) | 3.47× (3.41–3.53) | 5.99× (5.86–6.12) | 5.97× (5.85–6.09) | 2.36× (2.30–2.42) | 2.69× (2.62–2.75) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.058 s | 138 | 72.8 | 1.50× (1.47–1.54) | 2.48× (2.39–2.57) | 2.38× (2.32–2.44) | 2.97× (2.91–3.04) | 3.29× (3.23–3.36) | 6.99× (6.84–7.14) | 6.96× (6.82–7.10) | 2.75× (2.68–2.82) | 3.13× (3.06–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.131 s | 74 | 44.8 | 1.59× (1.58–1.60) | 3.36× (3.34–3.37) | 2.81× (2.77–2.85) | 2.93× (2.92–2.95) | 3.40× (3.37–3.42) | 4.00× (3.98–4.02) | 4.25× (4.23–4.27) | 1.56× (1.55–1.57) | 1.86× (1.86–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.078 s | 124 | 49.4 | 1.49× (1.45–1.52) | 3.20× (3.06–3.34) | 2.80× (2.73–2.88) | 3.90× (3.81–4.00) | 3.47× (3.40–3.54) | 6.72× (6.60–6.85) | 7.14× (6.99–7.30) | 2.62× (2.57–2.67) | 3.13× (3.07–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 142 | 72.4 | 1.57× (1.53–1.60) | 2.58× (2.50–2.66) | 2.52× (2.46–2.58) | 3.36× (3.30–3.43) | 3.17× (3.10–3.23) | 7.73× (7.61–7.85) | 8.21× (8.08–8.35) | 3.01× (2.97–3.05) | 3.59× (3.54–3.65) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 897 | 4.3 | 0.80× (0.79–0.81) | 3.84× (3.60–4.11) | 5.36× (5.30–5.43) | 3.77× (3.73–3.82) | 8.18× (8.11–8.25) | 3.08× (3.04–3.12) | 2.81× (2.78–2.85) | 1.19× (1.17–1.21) | 1.85× (1.83–1.88) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 699 | 5.5 | 0.56× (0.55–0.57) | 2.89× (2.86–2.92) | 5.03× (4.88–5.19) | 3.01× (2.97–3.04) | 6.49× (6.39–6.60) | 2.42× (2.39–2.45) | 2.21× (2.18–2.24) | 0.94× (0.92–0.95) | 1.45× (1.44–1.47) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 669 | 5.7 | 0.54× (0.54–0.55) | 2.77× (2.73–2.81) | 4.75× (4.68–4.81) | 2.87× (2.82–2.91) | 6.25× (6.08–6.43) | 2.31× (2.28–2.35) | 2.11× (2.08–2.14) | 0.89× (0.88–0.91) | 1.39× (1.37–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.057 s | 278 | 12.1 | 2.57× (2.53–2.60) | 5.12× (5.05–5.20) | 5.61× (5.52–5.70) | 5.63× (5.54–5.73) | 5.79× (5.70–5.89) | 6.33× (6.24–6.42) | 5.74× (5.65–5.84) | 1.96× (1.93–1.98) | 2.46× (2.42–2.50) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.044 s | 361 | 17.2 | 1.87× (1.74–2.01) | 3.68× (3.40–3.99) | 4.41× (4.09–4.74) | 4.65× (4.33–4.98) | 4.69× (4.38–5.02) | 8.10× (7.58–8.66) | 7.35× (6.87–7.86) | 2.50× (2.35–2.67) | 3.15× (2.95–3.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.039 s | 402 | 27.7 | 1.76× (1.71–1.80) | 2.70× (2.64–2.76) | 3.62× (3.54–3.70) | 3.80× (3.71–3.89) | 4.09× (4.00–4.17) | 9.15× (8.94–9.35) | 8.30× (8.10–8.50) | 2.83× (2.78–2.88) | 3.56× (3.48–3.64) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.76× (4.74–4.79) | 10.92× (10.88–10.97) | 11.21× (11.15–11.28) | 12.39× (12.33–12.44) | 11.03× (10.98–11.08) | 11.97× (11.92–12.03) | 11.04× (10.97–11.11) | 3.57× (3.56–3.59) | 4.15× (4.13–4.18) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.96× (4.76–5.18) | 10.94× (10.88–11.00) | 11.44× (11.38–11.50) | 12.74× (12.69–12.79) | 10.85× (10.81–10.90) | 11.66× (11.60–11.71) | 10.74× (10.68–10.81) | 3.48× (3.44–3.52) | 4.04× (4.02–4.07) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.49× (5.38–5.60) | 9.31× (9.21–9.42) | 10.02× (9.88–10.16) | 10.63× (10.50–10.77) | 9.44× (9.34–9.55) | 8.43× (8.30–8.56) | 7.77× (7.64–7.89) | 2.52× (2.48–2.55) | 2.92× (2.88–2.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.69× (3.66–3.73) | 4.61× (4.57–4.66) | 3.77× (3.74–3.81) | 6.43× (6.35–6.52) | 3.17× (3.13–3.20) | 2.84× (2.81–2.87) | 1.14× (1.12–1.16) | 1.21× (1.16–1.26) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.59–0.60) | 3.00× (2.96–3.05) | 5.22× (5.16–5.29) | 3.23× (3.18–3.27) | 5.40× (5.32–5.47) | 2.66× (2.62–2.70) | 2.39× (2.35–2.43) | 0.96× (0.94–0.97) | 1.02× (0.97–1.06) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.57–0.58) | 3.25× (3.19–3.30) | 5.11× (5.06–5.16) | 3.17× (3.13–3.20) | 5.31× (5.24–5.38) | 2.62× (2.59–2.65) | 2.35× (2.32–2.38) | 0.94× (0.93–0.95) | 1.00× (0.96–1.04) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.83× (2.81–2.85) | 3.12× (3.09–3.16) | 3.89× (3.86–3.91) | 4.19× (4.16–4.22) | 4.41× (4.38–4.44) | 2.76× (2.73–2.78) | 2.28× (2.27–2.30) | 2.24× (2.22–2.25) | 3.02× (2.98–3.06) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.37× (2.33–2.41) | 2.64× (2.58–2.70) | 3.23× (3.18–3.27) | 3.42× (3.37–3.47) | 3.56× (3.50–3.62) | 2.12× (2.10–2.14) | 1.76× (1.73–1.78) | 1.72× (1.69–1.74) | 2.33× (2.28–2.37) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.08× (1.99–2.18) | 1.86× (1.80–1.91) | 2.33× (2.24–2.43) | 2.16× (2.10–2.23) | 2.25× (2.17–2.34) | 1.09× (1.06–1.13) | 0.91× (0.87–0.94) | 0.89× (0.86–0.92) | 1.20× (1.15–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.52) | 2.97× (2.95–2.98) | 2.69× (2.66–2.72) | 2.76× (2.75–2.78) | 3.22× (3.17–3.28) | 3.49× (3.46–3.52) | 3.48× (3.46–3.49) | 1.39× (1.37–1.40) | 1.54× (1.53–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.43–1.46) | 2.84× (2.81–2.88) | 2.52× (2.50–2.54) | 3.38× (3.35–3.41) | 2.97× (2.94–2.99) | 3.18× (3.14–3.22) | 3.16× (3.14–3.19) | 1.26× (1.24–1.28) | 1.40× (1.39–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.65× (1.62–1.68) | 2.59× (2.55–2.63) | 2.13× (2.10–2.15) | 2.93× (2.91–2.96) | 2.74× (2.72–2.77) | 2.30× (2.27–2.33) | 2.29× (2.27–2.31) | 0.91× (0.90–0.93) | 1.01× (1.00–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.57–1.59) | 3.29× (3.28–3.30) | 2.75× (2.73–2.78) | 2.91× (2.89–2.92) | 3.36× (3.34–3.38) | 3.96× (3.94–3.98) | 4.20× (4.18–4.22) | 1.55× (1.54–1.56) | 1.82× (1.81–1.83) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.49–1.51) | 3.13× (3.07–3.19) | 2.59× (2.57–2.61) | 3.69× (3.65–3.73) | 3.11× (3.08–3.14) | 3.58× (3.55–3.61) | 3.80× (3.77–3.82) | 1.40× (1.39–1.42) | 1.64× (1.63–1.66) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.71× (1.69–1.74) | 2.75× (2.70–2.80) | 2.12× (2.08–2.16) | 3.07× (3.01–3.13) | 2.76× (2.72–2.80) | 2.45× (2.41–2.49) | 2.60× (2.57–2.63) | 0.96× (0.94–0.98) | 1.12× (1.11–1.14) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.23× (3.19–3.27) | 4.24× (4.17–4.31) | 3.36× (3.33–3.40) | 7.12× (7.07–7.16) | 2.77× (2.74–2.80) | 2.55× (2.52–2.58) | 1.17× (1.16–1.18) | 1.21× (1.16–1.27) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.62) | 2.44× (2.41–2.47) | 4.19× (4.10–4.28) | 2.69× (2.66–2.72) | 5.55× (5.46–5.64) | 2.13× (2.11–2.16) | 1.96× (1.94–1.98) | 0.90× (0.89–0.91) | 0.93× (0.90–0.97) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.59× (2.54–2.63) | 4.01× (3.93–4.10) | 2.63× (2.59–2.67) | 5.46× (5.33–5.61) | 2.08× (2.05–2.12) | 1.91× (1.88–1.95) | 0.88× (0.86–0.89) | 0.91× (0.88–0.94) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.51× (2.48–2.55) | 4.89× (4.82–4.96) | 5.36× (5.28–5.43) | 5.48× (5.39–5.56) | 5.63× (5.54–5.72) | 6.15× (6.07–6.24) | 5.58× (5.50–5.67) | 1.93× (1.90–1.95) | 2.35× (2.32–2.37) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.91× (1.87–1.94) | 3.64× (3.59–3.70) | 4.00× (3.93–4.07) | 4.48× (4.40–4.57) | 4.11× (4.04–4.19) | 4.37× (4.30–4.45) | 3.97× (3.91–4.03) | 1.37× (1.34–1.40) | 1.67× (1.64–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.87× (1.81–1.93) | 2.78× (2.72–2.83) | 3.07× (3.01–3.14) | 3.31× (3.23–3.39) | 3.14× (3.08–3.21) | 2.71× (2.66–2.77) | 2.46× (2.41–2.51) | 0.85× (0.83–0.87) | 1.03× (1.01–1.05) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.52) | 0.49× (0.46–0.52) | 1.59× (1.59–1.59) | 1.29× (1.28–1.29) | 17.96× (17.93–17.99) | 0.45× (0.45–0.45) | 0.47× (0.46–0.47) | 0.70× (0.70–0.71) | 0.35× (0.34–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.72× (0.71–0.73) | 1.08× (0.97–1.21) | 1.48× (1.47–1.49) | 1.23× (1.21–1.26) | 11.58× (11.42–11.74) | 0.29× (0.28–0.29) | 0.30× (0.29–0.31) | 0.45× (0.45–0.46) | 0.22× (0.22–0.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 35 MB | 0.87× (0.86–0.89) | 1.62× (1.41–1.85) | 1.54× (1.50–1.58) | 1.34× (1.31–1.37) | 8.98× (8.83–9.14) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.79× (4.78–4.80) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.18) | 1.92× (1.92–1.93) | 0.93× (0.92–0.93) | 4.77× (4.75–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.92–0.93) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.55–0.56) | 2.15× (2.14–2.16) | 0.85× (0.84–0.86) | 10.16× (10.11–10.20) | 0.85× (0.85–0.86) | 0.87× (0.87–0.88) | 0.95× (0.95–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.71× (0.66–0.77) | 1.67× (1.65–1.69) | 0.86× (0.85–0.87) | 6.08× (6.01–6.14) | 0.51× (0.50–0.51) | 0.52× (0.51–0.53) | 0.57× (0.56–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.66–0.70) | 0.74× (0.70–0.79) | 1.20× (1.17–1.24) | 0.76× (0.73–0.78) | 3.57× (3.45–3.68) | 0.29× (0.28–0.30) | 0.29× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.76× (0.75–0.76) | 5.28× (5.26–5.30) | 0.35× (0.35–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.59× (0.58–0.59) | 0.45× (0.41–0.49) | 1.05× (1.03–1.06) | 0.86× (0.84–0.87) | 3.63× (3.57–3.69) | 0.24× (0.23–0.24) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.69× (0.69–0.70) | 0.48× (0.48–0.49) | 0.92× (0.92–0.93) | 0.87× (0.85–0.90) | 2.69× (2.68–2.71) | 0.17× (0.17–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.26) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.86–0.86) | 5.32× (5.30–5.34) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.55× (0.53–0.56) | 0.41× (0.38–0.44) | 0.95× (0.93–0.96) | 0.80× (0.76–0.83) | 3.27× (3.21–3.33) | 0.21× (0.21–0.21) | 0.22× (0.21–0.22) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.64× (0.63–0.65) | 0.52× (0.49–0.55) | 0.84× (0.83–0.86) | 0.87× (0.84–0.89) | 2.44× (2.40–2.48) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.26× (1.26–1.26) | 0.91× (0.90–0.92) | 6.30× (6.29–6.31) | 0.43× (0.43–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.90× (0.90–0.90) | 6.04× (6.02–6.06) | 0.41× (0.41–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.81–1.82) | 0.89× (0.88–0.89) | 6.01× (6.00–6.02) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.02–1.03) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.50× (1.50–1.51) | 0.73× (0.72–0.74) | 6.96× (6.94–6.97) | 0.44× (0.44–0.44) | 0.46× (0.46–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.51–0.54) | 0.46× (0.43–0.50) | 1.15× (1.12–1.18) | 0.79× (0.76–0.81) | 3.84× (3.73–3.95) | 0.24× (0.24–0.25) | 0.25× (0.25–0.26) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.49× (0.45–0.53) | 0.92× (0.90–0.95) | 0.77× (0.75–0.79) | 2.38× (2.32–2.43) | 0.15× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 671 | 1.50 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,215 | 1.55 | 1.03× (1.02–1.04) | 89% | 1.03× (1.02–1.03) | 1.07× (1.02–1.12) |
| 4: all 4 CPUs, sharing SMT siblings | 1,578 | 2.15 | 1.42× (1.40–1.44) | 59% | 1.21× (1.20–1.22) | 1.64× (1.59–1.68) |

**Best:** mibz2 at 4 threads (1,578 MB/s); lbzip2 at 4 threads (196 MB/s); pbz2 at 4 threads (296 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.99, mibz2 4t 1.21, lbzip2 1t 0.09, lbzip2 2t 0.40, lbzip2 4t 0.60, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 15%, mibz2 4t 16%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.31 | 0.02 | 0.07 | 0.133 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3243 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 59.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.58 | 19.0% |
| T-vector build | 1.51 | 18.2% |
| walk (the one each build uses) | 4.13 | 49.6% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.26 | 3.1% |
| **total** | 8.33 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.479 | 1.303 | (in its total) | 2.72× (2.71–2.73) |  |
| walk | 1.194 | 2.623 | (in its total) | 2.20× (2.19–2.21) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.044 | 0.054 | (in its total) | 1.23× (1.21–1.25) |  |
| inverse BWT, total | 1.718 | 3.979 | 3.231 | 2.32× (2.31–2.33) | 1.88× (1.87–1.89) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 45m33s ± 5m22s |
| 4 threads | 19m28s ± 2m45s |
| 4 threads, the sample's overlap gap as a fixed cost | 11m04s ± 1m35s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 11m03s ± 1m35s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.45 ns a byte of output at 4 threads (CPU, summed over them), 1.25 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3243.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261220.41.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

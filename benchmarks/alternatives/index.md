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

The latest record: [`c9b7af7`](<https://github.com/lmmx/mibz2/commit/c9b7af750102bc10a5e224b393819e883d0ba761>) (2026-12-16).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49844507956>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.382 s | 550 | 5.2 | 4.11× (4.04–4.19) | 9.25× (9.12–9.39) | 9.55× (9.40–9.70) | 10.28× (10.18–10.38) | 9.40× (9.23–9.58) | 10.12× (9.97–10.26) | 9.46× (9.30–9.63) | 3.01× (2.97–3.06) | 3.45× (3.42–3.48) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.264 s | 794 | 6.9 | 3.15× (3.01–3.30) | 6.96× (6.69–7.25) | 7.79× (7.41–8.19) | 7.66× (7.21–8.14) | 7.04× (6.66–7.45) | 13.73× (12.92–14.60) | 12.85× (12.12–13.63) | 4.09× (3.84–4.35) | 4.68× (4.36–5.02) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.156 s | 1,348 | 7.7 | 4.79× (4.60–4.99) | 7.61× (6.88–8.40) | 9.24× (8.67–9.84) | 8.33× (7.88–8.81) | 8.47× (7.95–9.04) | 24.68× (24.37–24.99) | 23.09× (22.77–23.40) | 7.35× (7.24–7.46) | 8.41× (8.33–8.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,093 | 2.9 | 0.68× (0.67–0.68) | 4.21× (4.03–4.40) | 5.07× (4.95–5.19) | 3.99× (3.92–4.06) | 6.95× (6.85–7.06) | 3.32× (3.26–3.38) | 2.96× (2.91–3.01) | 1.18× (1.15–1.21) | 1.68× (1.64–1.71) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 920 | 3.5 | 0.56× (0.53–0.59) | 2.83× (2.78–2.89) | 5.89× (5.76–6.02) | 3.40× (3.33–3.47) | 5.85× (5.75–5.96) | 2.80× (2.75–2.86) | 2.50× (2.45–2.55) | 1.00× (0.97–1.02) | 1.41× (1.38–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 915 | 3.5 | 0.55× (0.54–0.56) | 2.84× (2.79–2.89) | 5.84× (5.69–6.00) | 3.39× (3.34–3.44) | 5.89× (5.80–5.98) | 2.80× (2.76–2.85) | 2.50× (2.46–2.54) | 1.00× (0.97–1.02) | 1.41× (1.39–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 630 | 4.8 | 2.87× (2.82–2.93) | 3.25× (3.15–3.35) | 4.16× (4.03–4.30) | 4.13× (4.04–4.23) | 4.54× (4.44–4.65) | 2.76× (2.67–2.85) | 2.28× (2.22–2.34) | 2.28× (2.22–2.34) | 3.23× (3.13–3.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 945 | 6.1 | 2.30× (2.04–2.59) | 2.84× (2.48–3.26) | 4.16× (3.58–4.84) | 3.59× (2.99–4.31) | 4.92× (4.38–5.53) | 3.87× (3.46–4.33) | 3.20× (2.84–3.59) | 3.20× (2.83–3.61) | 4.54× (4.03–5.10) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 839 | 12.3 | 2.05× (1.93–2.17) | 2.21× (2.11–2.31) | 3.26× (3.06–3.48) | 2.32× (2.21–2.43) | 4.32× (4.12–4.53) | 3.70× (3.53–3.88) | 3.06× (2.92–3.21) | 3.06× (2.86–3.27) | 4.34× (4.14–4.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 67 | 42.7 | 1.54× (1.52–1.56) | 3.02× (2.98–3.05) | 2.70× (2.65–2.75) | 2.75× (2.72–2.77) | 3.19× (3.16–3.21) | 3.52× (3.48–3.55) | 3.60× (3.57–3.63) | 1.38× (1.37–1.40) | 1.57× (1.55–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 112 | 48.0 | 1.50× (1.47–1.54) | 2.93× (2.82–3.04) | 2.74× (2.64–2.85) | 3.54× (3.34–3.74) | 3.37× (3.28–3.47) | 5.81× (5.64–5.98) | 5.95× (5.79–6.11) | 2.29× (2.22–2.35) | 2.59× (2.51–2.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.058 s | 138 | 63.8 | 1.62× (1.51–1.75) | 2.62× (2.37–2.89) | 2.52× (2.31–2.76) | 3.08× (2.84–3.35) | 3.47× (3.15–3.81) | 7.03× (6.61–7.47) | 7.20× (6.78–7.64) | 2.77× (2.59–2.95) | 3.13× (2.94–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.134 s | 72 | 40.1 | 1.64× (1.63–1.65) | 3.29× (3.26–3.32) | 2.75× (2.72–2.77) | 2.86× (2.83–2.89) | 3.35× (3.26–3.45) | 3.93× (3.90–3.96) | 4.35× (4.31–4.39) | 1.57× (1.53–1.60) | 1.87× (1.84–1.91) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.080 s | 120 | 44.7 | 1.54× (1.51–1.58) | 3.12× (3.04–3.20) | 2.81× (2.72–2.91) | 3.87× (3.73–4.03) | 3.53× (3.27–3.81) | 6.60× (6.45–6.76) | 7.31× (7.13–7.50) | 2.63× (2.54–2.73) | 3.15× (3.04–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 145 | 63.4 | 1.68× (1.64–1.72) | 2.76× (2.59–2.94) | 2.70× (2.60–2.81) | 3.56× (3.46–3.66) | 3.36× (3.26–3.47) | 7.96× (7.82–8.10) | 8.81× (8.68–8.95) | 3.17× (3.12–3.23) | 3.79× (3.73–3.86) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 873 | 3.8 | 0.80× (0.78–0.81) | 3.82× (3.60–4.07) | 5.22× (5.12–5.32) | 3.71× (3.67–3.76) | 8.15× (8.04–8.26) | 3.03× (2.99–3.07) | 2.78× (2.74–2.82) | 1.19× (1.17–1.21) | 1.80× (1.77–1.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 673 | 5.0 | 0.55× (0.54–0.56) | 2.76× (2.70–2.83) | 4.93× (4.69–5.18) | 2.90× (2.83–2.97) | 6.29× (6.14–6.45) | 2.33× (2.29–2.38) | 2.15× (2.10–2.19) | 0.92× (0.89–0.95) | 1.39× (1.35–1.42) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 664 | 5.0 | 0.55× (0.54–0.56) | 2.75× (2.69–2.80) | 5.01× (4.79–5.24) | 2.86× (2.81–2.91) | 6.21× (6.10–6.32) | 2.31× (2.27–2.35) | 2.12× (2.08–2.16) | 0.91× (0.89–0.94) | 1.37× (1.34–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.060 s | 263 | 11.1 | 2.54× (2.52–2.56) | 4.94× (4.87–5.02) | 5.44× (5.36–5.52) | 5.44× (5.38–5.50) | 5.67× (5.58–5.75) | 6.13× (6.07–6.19) | 5.83× (5.77–5.90) | 1.92× (1.88–1.96) | 2.41× (2.37–2.45) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.048 s | 332 | 15.9 | 1.84× (1.78–1.90) | 3.80× (3.26–4.43) | 4.35× (4.16–4.56) | 4.45× (4.34–4.55) | 4.55× (4.41–4.69) | 7.78× (7.56–8.01) | 7.41× (7.17–7.64) | 2.44× (2.36–2.51) | 3.05× (2.95–3.16) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 388 | 25.4 | 1.85× (1.78–1.92) | 2.77× (2.63–2.92) | 3.68× (3.48–3.89) | 3.78× (3.65–3.90) | 4.06× (3.95–4.18) | 9.08× (8.95–9.22) | 8.64× (8.51–8.77) | 2.84× (2.76–2.93) | 3.56× (3.47–3.66) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.09× (4.02–4.17) | 9.20× (9.06–9.33) | 9.49× (9.34–9.64) | 10.23× (10.13–10.32) | 9.35× (9.18–9.53) | 10.06× (9.92–10.21) | 9.42× (9.26–9.58) | 3.00× (2.96–3.05) | 3.42× (3.40–3.45) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.18× (3.11–3.25) | 7.21× (7.06–7.36) | 7.49× (7.33–7.65) | 8.12× (7.92–8.33) | 7.19× (7.00–7.39) | 7.43× (7.27–7.59) | 6.95× (6.82–7.07) | 2.21× (2.15–2.28) | 2.53× (2.45–2.60) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.62× (4.40–4.86) | 8.12× (7.37–8.94) | 8.58× (7.98–9.23) | 8.94× (8.44–9.48) | 8.07× (7.50–8.68) | 6.80× (6.73–6.88) | 6.36× (6.27–6.45) | 2.03× (2.00–2.05) | 2.31× (2.29–2.33) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.61× (3.55–3.66) | 4.51× (4.45–4.57) | 3.69× (3.63–3.75) | 6.36× (6.28–6.45) | 3.09× (3.04–3.15) | 2.77× (2.72–2.81) | 1.16× (1.13–1.19) | 1.17× (1.15–1.19) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.60) | 2.87× (2.81–2.92) | 5.07× (4.99–5.15) | 3.10× (3.05–3.16) | 5.25× (5.16–5.34) | 2.55× (2.51–2.60) | 2.28× (2.25–2.32) | 0.96× (0.94–0.98) | 0.97× (0.94–1.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.57–0.58) | 3.23× (3.17–3.29) | 5.12× (5.04–5.21) | 3.14× (3.10–3.18) | 5.33× (5.25–5.41) | 2.58× (2.54–2.63) | 2.31× (2.28–2.35) | 0.97× (0.95–0.99) | 0.98× (0.96–1.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.76× (2.71–2.80) | 3.00× (2.92–3.08) | 3.77× (3.70–3.85) | 3.94× (3.85–4.03) | 4.32× (4.23–4.42) | 2.65× (2.57–2.73) | 2.20× (2.15–2.25) | 2.20× (2.15–2.25) | 2.91× (2.84–2.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.34–2.42) | 2.62× (2.54–2.69) | 3.20× (3.11–3.29) | 3.26× (3.17–3.35) | 3.54× (3.46–3.63) | 2.06× (2.01–2.12) | 1.71× (1.67–1.76) | 1.72× (1.67–1.76) | 2.27× (2.21–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.06× (2.00–2.13) | 1.75× (1.69–1.82) | 2.23× (2.15–2.32) | 2.07× (2.02–2.12) | 2.15× (2.08–2.22) | 1.03× (1.00–1.06) | 0.86× (0.83–0.88) | 0.86× (0.81–0.90) | 1.13× (1.10–1.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.51–1.55) | 2.94× (2.91–2.97) | 2.63× (2.59–2.68) | 2.72× (2.69–2.74) | 3.15× (3.13–3.17) | 3.47× (3.44–3.51) | 3.56× (3.53–3.59) | 1.38× (1.36–1.39) | 1.53× (1.52–1.54) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.45–1.48) | 2.82× (2.75–2.90) | 2.48× (2.41–2.56) | 3.28× (3.21–3.35) | 2.92× (2.85–2.98) | 3.10× (3.04–3.16) | 3.17× (3.12–3.22) | 1.23× (1.20–1.26) | 1.36× (1.34–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.75× (1.70–1.80) | 2.78× (2.57–3.00) | 2.24× (2.10–2.39) | 3.01× (2.87–3.15) | 2.95× (2.69–3.24) | 2.31× (2.25–2.36) | 2.36× (2.31–2.41) | 0.92× (0.89–0.94) | 1.02× (0.99–1.04) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.63× (1.62–1.64) | 3.23× (3.20–3.25) | 2.70× (2.67–2.72) | 2.84× (2.81–2.87) | 3.32× (3.22–3.41) | 3.88× (3.86–3.91) | 4.30× (4.26–4.34) | 1.56× (1.52–1.59) | 1.81× (1.79–1.83) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.54–1.57) | 3.11× (3.06–3.15) | 2.58× (2.55–2.62) | 3.60× (3.48–3.71) | 3.16× (2.93–3.40) | 3.49× (3.47–3.52) | 3.87× (3.83–3.91) | 1.40× (1.38–1.43) | 1.63× (1.61–1.65) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.75–1.87) | 2.96× (2.78–3.14) | 2.27× (2.14–2.41) | 3.24× (3.12–3.37) | 2.93× (2.81–3.05) | 2.48× (2.45–2.51) | 2.75× (2.71–2.79) | 1.00× (0.97–1.02) | 1.16× (1.14–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.18× (3.14–3.23) | 4.19× (4.12–4.26) | 3.30× (3.26–3.35) | 7.07× (6.97–7.18) | 2.72× (2.68–2.76) | 2.51× (2.48–2.55) | 1.17× (1.15–1.19) | 1.13× (1.10–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.59–0.62) | 2.37× (2.30–2.43) | 4.06× (3.94–4.19) | 2.61× (2.53–2.69) | 5.40× (5.24–5.56) | 2.06× (2.01–2.12) | 1.91× (1.86–1.96) | 0.89× (0.85–0.92) | 0.86× (0.82–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.59) | 2.63× (2.58–2.68) | 4.13× (4.06–4.21) | 2.63× (2.58–2.68) | 5.44× (5.34–5.54) | 2.08× (2.04–2.13) | 1.92× (1.89–1.96) | 0.90× (0.87–0.92) | 0.86× (0.84–0.89) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.49× (2.47–2.51) | 4.76× (4.68–4.83) | 5.24× (5.15–5.32) | 5.30× (5.24–5.35) | 5.52× (5.44–5.60) | 5.97× (5.91–6.02) | 5.68× (5.62–5.74) | 1.89× (1.85–1.93) | 2.28× (2.26–2.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.82–1.92) | 3.50× (3.40–3.62) | 3.89× (3.76–4.02) | 4.22× (4.15–4.30) | 3.92× (3.83–4.00) | 4.11× (4.02–4.20) | 3.91× (3.82–4.01) | 1.30× (1.27–1.33) | 1.57× (1.54–1.61) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.86× (1.81–1.92) | 2.83× (2.72–2.95) | 3.12× (2.95–3.31) | 3.27× (3.14–3.40) | 3.05× (2.94–3.17) | 2.63× (2.58–2.69) | 2.51× (2.45–2.56) | 0.83× (0.81–0.86) | 1.01× (0.99–1.03) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.55) | 0.51× (0.48–0.54) | 1.70× (1.69–1.71) | 1.37× (1.37–1.38) | 19.20× (19.10–19.29) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.36× (0.35–0.37) | 0.55× (0.50–0.62) | 0.75× (0.73–0.77) | 0.63× (0.61–0.65) | 5.90× (5.72–6.09) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.83–0.87) | 1.50× (1.36–1.65) | 1.52× (1.48–1.55) | 1.32× (1.29–1.35) | 8.78× (8.64–8.92) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.20–0.20) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.82× (4.81–4.84) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.93) | 4.80× (4.79–4.82) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.94× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.78–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.57–0.58) | 2.20× (2.19–2.22) | 0.87× (0.86–0.88) | 10.40× (10.32–10.49) | 0.86× (0.85–0.87) | 0.89× (0.88–0.90) | 0.97× (0.95–0.98) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.75× (0.72–0.78) | 1.70× (1.68–1.72) | 0.86× (0.85–0.87) | 6.16× (6.09–6.23) | 0.51× (0.50–0.51) | 0.53× (0.52–0.53) | 0.57× (0.56–0.58) | 0.28× (0.28–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.68–0.73) | 0.77× (0.72–0.82) | 1.26× (1.22–1.30) | 0.78× (0.76–0.81) | 3.69× (3.58–3.80) | 0.29× (0.28–0.30) | 0.30× (0.30–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.28× (5.27–5.29) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.57× (0.56–0.58) | 0.45× (0.43–0.48) | 1.00× (0.98–1.01) | 0.81× (0.80–0.82) | 3.45× (3.41–3.50) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.70–0.75) | 0.51× (0.50–0.52) | 0.97× (0.95–0.99) | 0.90× (0.87–0.93) | 2.82× (2.77–2.88) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.27–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.85× (0.85–0.86) | 5.32× (5.31–5.33) | 0.34× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.51–0.54) | 0.40× (0.37–0.44) | 0.93× (0.91–0.94) | 0.78× (0.75–0.81) | 3.19× (3.13–3.25) | 0.20× (0.20–0.20) | 0.21× (0.21–0.22) | 0.32× (0.31–0.33) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.67) | 0.53× (0.51–0.55) | 0.87× (0.85–0.88) | 0.88× (0.84–0.92) | 2.50× (2.46–2.54) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.26) | 1.28× (1.27–1.28) | 0.91× (0.91–0.92) | 6.37× (6.36–6.38) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.90× (0.89–0.90) | 6.11× (6.10–6.12) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.84× (1.83–1.84) | 0.89× (0.89–0.90) | 6.09× (6.07–6.11) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.43× (0.42–0.43) | 1.54× (1.54–1.54) | 0.74× (0.74–0.75) | 7.10× (7.09–7.12) | 0.44× (0.44–0.44) | 0.47× (0.47–0.47) | 0.69× (0.68–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.54) | 0.46× (0.42–0.51) | 1.16× (1.12–1.20) | 0.78× (0.75–0.82) | 3.85× (3.69–4.02) | 0.24× (0.23–0.25) | 0.25× (0.24–0.27) | 0.37× (0.36–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.53) | 0.50× (0.47–0.53) | 0.94× (0.92–0.96) | 0.77× (0.73–0.81) | 2.42× (2.38–2.46) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 550 | 1.83 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 794 | 2.44 | 1.36× (1.31–1.40) | 68% | 1.06× (1.03–1.10) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,348 | 2.71 | 1.48× (1.47–1.49) | 61% | 1.31× (1.20–1.42) | 1.67× (1.60–1.75) |

**Best:** mibz2 at 4 threads (1,348 MB/s); lbzip2 at 4 threads (188 MB/s); pbz2 at 4 threads (282 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 1.22, lbzip2 1t 0.09, lbzip2 2t 0.39, lbzip2 4t 0.55, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 14%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.41 | 0.03 | 0.08 | 0.156 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2827 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.62 | 8.6% |
| MTF + RLE2 | 1.34 | 18.5% |
| T-vector build | 1.32 | 18.2% |
| walk (the one each build uses) | 3.63 | 50.1% |
| of which: segment assembly | 0.13 | 1.8% |
| RLE1 | 0.11 | 1.5% |
| CRC | 0.22 | 3.1% |
| **total** | 7.24 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.484 | 1.300 | (in its total) | 2.68× (2.65–2.70) |  |
| walk | 1.215 | 2.648 | (in its total) | 2.16× (2.13–2.19) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.058 | (in its total) | 1.19× (1.14–1.24) |  |
| inverse BWT, total | 1.746 | 4.007 | 3.313 | 2.27× (2.25–2.30) | 1.89× (1.86–1.91) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 55m31s ± 6m45s |
| 4 threads | 22m46s ± 3m12s |
| 4 threads, the sample's overlap gap as a fixed cost | 14m55s ± 2m06s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 14m55s ± 2m06s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 1.96 ns a byte of output at 4 threads (CPU, summed over them), 1.58 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 8 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2827.0 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

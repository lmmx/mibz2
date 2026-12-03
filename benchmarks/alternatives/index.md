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

The latest record: [`a41b9f4`](<https://github.com/lmmx/mibz2/commit/a41b9f425be558e88c8500c5826e09911b43f724>) (2026-12-03).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/47073341649>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.368 s | 570 | 6.5 | 3.25× (3.12–3.39) | 7.47× (7.16–7.78) | 7.66× (7.34–8.00) | 8.80× (8.44–9.18) | 7.71× (7.41–8.03) | 8.09× (7.78–8.42) | 7.62× (7.33–7.92) | 2.41× (2.32–2.51) | 2.70× (2.59–2.81) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.207 s | 1,012 | 7.0 | 3.46× (3.33–3.58) | 7.00× (6.81–7.19) | 8.04× (7.86–8.22) | 8.40× (8.26–8.54) | 7.41× (7.23–7.60) | 14.51× (14.21–14.82) | 13.66× (13.37–13.96) | 4.33× (4.23–4.42) | 4.84× (4.73–4.95) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.172 s | 1,220 | 11.2 | 3.33× (3.27–3.40) | 5.02× (4.94–5.10) | 6.22× (6.07–6.37) | 6.11× (6.00–6.21) | 6.01× (5.89–6.12) | 17.66× (17.55–17.78) | 16.63× (16.51–16.75) | 5.27× (5.24–5.29) | 5.89× (5.86–5.93) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,342 | 3.0 | 0.69× (0.68–0.70) | 4.12× (4.05–4.18) | 5.50× (5.42–5.59) | 4.31× (4.25–4.38) | 7.39× (7.28–7.51) | 3.19× (3.15–3.24) | 3.19× (3.15–3.24) | 1.14× (1.12–1.17) | 2.41× (2.16–2.68) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,159 | 3.6 | 0.55× (0.54–0.56) | 2.94× (2.89–3.00) | 5.90× (5.79–6.01) | 3.68× (3.61–3.75) | 6.19× (6.06–6.32) | 2.73× (2.68–2.78) | 2.73× (2.68–2.78) | 0.98× (0.95–1.00) | 2.06× (1.85–2.29) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,117 | 3.7 | 0.54× (0.53–0.56) | 2.87× (2.79–2.94) | 5.73× (5.58–5.87) | 3.57× (3.47–3.66) | 6.10× (5.92–6.29) | 2.65× (2.58–2.72) | 2.65× (2.58–2.72) | 0.95× (0.92–0.98) | 2.00× (1.77–2.25) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 848 | 4.7 | 3.10× (3.08–3.12) | 3.52× (3.51–3.53) | 4.36× (4.26–4.46) | 4.70× (4.67–4.72) | 5.12× (5.08–5.16) | 3.17× (3.16–3.19) | 2.60× (2.58–2.61) | 2.38× (2.37–2.40) | 3.51× (3.49–3.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,184 | 6.1 | 2.35× (2.16–2.55) | 2.90× (2.51–3.36) | 4.39× (3.72–5.18) | 3.61× (3.10–4.19) | 5.19× (4.49–5.99) | 4.16× (3.60–4.81) | 3.41× (2.95–3.95) | 3.13× (2.70–3.62) | 4.60× (3.97–5.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,117 | 12.0 | 2.05× (1.96–2.15) | 2.16× (1.95–2.39) | 3.49× (3.27–3.73) | 2.39× (2.28–2.51) | 4.59× (4.42–4.76) | 4.04× (3.86–4.23) | 3.31× (3.16–3.48) | 3.04× (2.89–3.19) | 4.47× (4.26–4.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 46.5 | 1.52× (1.51–1.53) | 2.95× (2.90–2.99) | 2.68× (2.63–2.74) | 2.76× (2.74–2.77) | 3.10× (3.08–3.12) | 3.30× (3.28–3.32) | 3.31× (3.29–3.33) | 1.37× (1.36–1.38) | 1.54× (1.52–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.059 s | 135 | 51.6 | 1.47× (1.40–1.54) | 2.89× (2.70–3.08) | 2.72× (2.63–2.81) | 3.58× (3.40–3.77) | 3.27× (3.16–3.38) | 5.49× (5.31–5.68) | 5.51× (5.34–5.69) | 2.28× (2.20–2.36) | 2.57× (2.46–2.68) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 66.9 | 1.51× (1.47–1.55) | 2.39× (2.28–2.50) | 2.42× (2.34–2.50) | 2.98× (2.91–3.06) | 3.28× (3.19–3.36) | 6.66× (6.52–6.81) | 6.68× (6.54–6.83) | 2.76× (2.70–2.83) | 3.12× (3.04–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 89 | 42.0 | 1.67× (1.66–1.68) | 3.39× (3.38–3.41) | 2.92× (2.90–2.95) | 3.05× (3.04–3.06) | 3.49× (3.37–3.61) | 4.06× (4.05–4.07) | 4.28× (4.25–4.30) | 1.64× (1.63–1.65) | 1.97× (1.96–1.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 145 | 47.2 | 1.50× (1.46–1.54) | 3.15× (2.92–3.41) | 2.78× (2.70–2.86) | 3.98× (3.78–4.19) | 3.39× (3.30–3.48) | 6.59× (6.42–6.77) | 6.95× (6.74–7.16) | 2.66× (2.59–2.74) | 3.20× (3.11–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 64.6 | 1.67× (1.64–1.71) | 2.62× (2.54–2.69) | 2.63× (2.54–2.72) | 3.56× (3.46–3.67) | 3.36× (3.31–3.41) | 8.17× (8.06–8.28) | 8.61× (8.49–8.73) | 3.30× (3.26–3.34) | 3.97× (3.91–4.02) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,070 | 4.1 | 0.79× (0.78–0.80) | 4.26× (4.01–4.52) | 5.51× (5.45–5.58) | 3.91× (3.87–3.96) | 8.50× (8.37–8.63) | 2.89× (2.85–2.92) | 2.92× (2.89–2.96) | 1.20× (1.17–1.23) | 2.20× (2.18–2.22) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 830 | 5.3 | 0.53× (0.52–0.54) | 2.53× (2.47–2.59) | 5.07× (4.95–5.20) | 3.02× (2.95–3.10) | 6.48× (6.31–6.66) | 2.21× (2.16–2.26) | 2.24× (2.18–2.30) | 0.92× (0.89–0.95) | 1.69× (1.64–1.73) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 806 | 5.3 | 0.52× (0.51–0.53) | 2.49× (2.45–2.53) | 4.99× (4.90–5.08) | 2.97× (2.92–3.02) | 6.39× (6.29–6.49) | 2.17× (2.13–2.21) | 2.20× (2.16–2.24) | 0.90× (0.87–0.93) | 1.66× (1.63–1.68) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 327 | 11.6 | 2.27× (2.16–2.39) | 4.59× (4.34–4.85) | 5.13× (4.88–5.39) | 5.44× (5.18–5.72) | 5.57× (5.29–5.85) | 5.38× (5.12–5.65) | 5.26× (5.00–5.53) | 1.86× (1.77–1.95) | 2.26× (2.15–2.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 421 | 16.0 | 1.73× (1.55–1.93) | 3.52× (3.33–3.72) | 4.16× (4.02–4.30) | 4.56× (4.39–4.74) | 4.65× (4.49–4.82) | 7.10× (6.84–7.36) | 6.94× (6.68–7.21) | 2.45× (2.37–2.54) | 2.98× (2.87–3.09) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 492 | 25.2 | 1.66× (1.62–1.71) | 2.63× (2.49–2.79) | 3.52× (3.40–3.65) | 3.81× (3.70–3.93) | 4.14× (4.03–4.25) | 8.16× (7.95–8.38) | 7.98× (7.78–8.19) | 2.82× (2.74–2.90) | 3.42× (3.34–3.51) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.24× (3.11–3.38) | 7.43× (7.12–7.74) | 7.62× (7.31–7.95) | 8.77× (8.41–9.14) | 7.68× (7.38–8.00) | 8.06× (7.75–8.39) | 7.59× (7.30–7.89) | 2.41× (2.31–2.50) | 2.68× (2.57–2.79) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.13× (3.11–3.15) | 7.07× (7.02–7.12) | 7.39× (7.35–7.42) | 8.61× (8.57–8.65) | 7.27× (7.23–7.30) | 7.55× (7.51–7.58) | 7.11× (7.08–7.14) | 2.25× (2.24–2.26) | 2.51× (2.50–2.52) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.10× (3.07–3.14) | 5.24× (5.20–5.29) | 5.61× (5.56–5.67) | 6.36× (6.30–6.41) | 5.47× (5.43–5.51) | 4.74× (4.71–4.77) | 4.46× (4.43–4.49) | 1.41× (1.41–1.42) | 1.57× (1.56–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.44× (3.39–3.50) | 4.61× (4.54–4.68) | 3.97× (3.92–4.03) | 6.74× (6.65–6.84) | 2.97× (2.93–3.01) | 2.97× (2.93–3.01) | 1.13× (1.11–1.15) | 1.94× (1.91–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.57–0.60) | 2.77× (2.72–2.82) | 4.95× (4.88–5.01) | 3.33× (3.27–3.39) | 5.52× (5.41–5.63) | 2.48× (2.43–2.52) | 2.48× (2.43–2.52) | 0.94× (0.92–0.96) | 1.62× (1.58–1.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 3.00× (2.93–3.08) | 4.91× (4.77–5.07) | 3.30× (3.21–3.38) | 5.53× (5.37–5.69) | 2.45× (2.39–2.52) | 2.45× (2.40–2.52) | 0.93× (0.91–0.96) | 1.60× (1.56–1.65) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.93–2.97) | 3.22× (3.20–3.24) | 3.80× (3.78–3.81) | 4.44× (4.42–4.46) | 4.84× (4.80–4.87) | 3.02× (3.01–3.03) | 2.49× (2.47–2.50) | 2.29× (2.28–2.30) | 3.00× (2.99–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.45× (2.37–2.53) | 2.64× (2.58–2.71) | 3.55× (3.47–3.63) | 3.54× (3.45–3.63) | 3.85× (3.75–3.96) | 2.29× (2.23–2.35) | 1.89× (1.84–1.93) | 1.73× (1.69–1.78) | 2.27× (2.21–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.15× (2.01–2.30) | 1.84× (1.75–1.94) | 2.39× (2.29–2.50) | 2.24× (2.11–2.37) | 2.32× (2.22–2.41) | 1.17× (1.11–1.24) | 0.97× (0.92–1.02) | 0.89× (0.85–0.93) | 1.16× (1.10–1.23) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.51–1.52) | 2.84× (2.82–2.86) | 2.62× (2.58–2.66) | 2.73× (2.71–2.74) | 3.07× (3.05–3.09) | 3.26× (3.24–3.28) | 3.27× (3.25–3.29) | 1.36× (1.35–1.37) | 1.51× (1.50–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.42–1.44) | 2.71× (2.69–2.74) | 2.41× (2.39–2.43) | 3.28× (3.24–3.33) | 2.84× (2.81–2.87) | 2.95× (2.92–2.97) | 2.96× (2.93–2.98) | 1.23× (1.22–1.24) | 1.36× (1.35–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.65–1.71) | 2.62× (2.57–2.67) | 2.19× (2.15–2.24) | 3.02× (2.95–3.08) | 2.86× (2.81–2.91) | 2.27× (2.23–2.31) | 2.28× (2.24–2.32) | 0.95× (0.93–0.97) | 1.05× (1.03–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.66× (1.65–1.66) | 3.28× (3.27–3.30) | 2.84× (2.82–2.86) | 3.02× (3.01–3.03) | 3.45× (3.33–3.57) | 4.01× (4.00–4.02) | 4.22× (4.20–4.25) | 1.63× (1.62–1.64) | 1.90× (1.89–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.52–1.54) | 3.07× (3.06–3.08) | 2.62× (2.60–2.63) | 3.72× (3.66–3.78) | 3.08× (3.05–3.10) | 3.56× (3.54–3.58) | 3.75× (3.72–3.78) | 1.45× (1.44–1.45) | 1.69× (1.68–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.77–1.85) | 2.85× (2.81–2.89) | 2.26× (2.21–2.30) | 3.19× (3.12–3.26) | 2.97× (2.92–3.02) | 2.60× (2.56–2.63) | 2.74× (2.70–2.78) | 1.06× (1.04–1.07) | 1.23× (1.21–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.83) | 2.99× (2.96–3.02) | 4.14× (4.09–4.19) | 3.46× (3.42–3.50) | 7.34× (7.23–7.46) | 2.59× (2.57–2.62) | 2.63× (2.60–2.65) | 1.17× (1.15–1.19) | 1.69× (1.66–1.71) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.22× (2.17–2.26) | 3.92× (3.83–4.01) | 2.69× (2.64–2.75) | 5.53× (5.40–5.66) | 1.95× (1.91–1.99) | 1.98× (1.94–2.02) | 0.88× (0.85–0.90) | 1.27× (1.25–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.44× (2.39–2.48) | 3.92× (3.85–4.00) | 2.73× (2.68–2.77) | 5.62× (5.53–5.71) | 1.98× (1.95–2.01) | 2.00× (1.97–2.03) | 0.89× (0.87–0.91) | 1.28× (1.26–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.23× (2.12–2.34) | 4.41× (4.20–4.63) | 4.86× (4.63–5.10) | 5.29× (5.04–5.55) | 5.41× (5.15–5.68) | 5.23× (4.99–5.49) | 5.12× (4.87–5.37) | 1.83× (1.74–1.92) | 2.03× (1.94–2.13) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.73× (1.71–1.75) | 3.41× (3.36–3.47) | 3.76× (3.73–3.80) | 4.47× (4.40–4.54) | 4.09× (4.03–4.14) | 3.84× (3.78–3.90) | 3.75× (3.69–3.82) | 1.34× (1.32–1.36) | 1.49× (1.47–1.51) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.82× (1.77–1.87) | 2.70× (2.63–2.78) | 3.00× (2.93–3.07) | 3.39× (3.33–3.46) | 3.21× (3.15–3.27) | 2.46× (2.42–2.50) | 2.41× (2.37–2.45) | 0.86× (0.84–0.88) | 0.95× (0.94–0.97) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.42× (11.39–11.45) | 0.28× (0.27–0.28) | 0.29× (0.28–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.35–0.36) | 0.44× (0.36–0.53) | 0.73× (0.71–0.74) | 0.62× (0.60–0.63) | 5.80× (5.67–5.94) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.37× (0.35–0.39) | 0.59× (0.47–0.75) | 0.64× (0.61–0.68) | 0.58× (0.54–0.61) | 3.79× (3.61–3.99) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.83–4.85) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.18× (0.17–0.19) | 1.95× (1.94–1.96) | 0.93× (0.93–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.93–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.22× (2.22–2.23) | 0.86× (0.85–0.88) | 10.50× (10.47–10.53) | 0.86× (0.86–0.86) | 0.90× (0.89–0.90) | 0.97× (0.96–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.68× (0.65–0.71) | 0.65× (0.61–0.68) | 1.61× (1.54–1.67) | 0.81× (0.78–0.85) | 5.84× (5.61–6.08) | 0.48× (0.46–0.50) | 0.50× (0.48–0.52) | 0.54× (0.52–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.67× (0.64–0.71) | 0.74× (0.69–0.80) | 1.22× (1.15–1.29) | 0.75× (0.71–0.81) | 3.60× (3.40–3.81) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.74) | 5.15× (5.13–5.17) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.48–0.51) | 0.40× (0.37–0.43) | 0.90× (0.87–0.92) | 0.73× (0.71–0.75) | 3.11× (3.02–3.19) | 0.20× (0.19–0.20) | 0.20× (0.19–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.62–0.66) | 0.46× (0.45–0.47) | 0.87× (0.85–0.89) | 0.82× (0.80–0.85) | 2.54× (2.48–2.59) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.16–5.19) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 40 MB | 0.49× (0.47–0.50) | 0.39× (0.37–0.41) | 0.86× (0.85–0.88) | 0.74× (0.72–0.76) | 2.97× (2.92–3.03) | 0.19× (0.18–0.19) | 0.20× (0.19–0.20) | 0.30× (0.29–0.30) | 0.15× (0.15–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.61) | 0.46× (0.44–0.48) | 0.79× (0.78–0.80) | 0.79× (0.76–0.82) | 2.29× (2.26–2.32) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.28× (1.28–1.28) | 0.92× (0.91–0.92) | 6.40× (6.39–6.41) | 0.42× (0.42–0.42) | 0.44× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.18) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.18) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.73× (0.72–0.74) | 7.05× (7.02–7.08) | 0.43× (0.43–0.43) | 0.45× (0.44–0.47) | 0.69× (0.68–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.47–0.50) | 0.46× (0.42–0.50) | 1.09× (1.04–1.14) | 0.77× (0.74–0.80) | 3.63× (3.50–3.76) | 0.22× (0.21–0.23) | 0.23× (0.22–0.24) | 0.35× (0.34–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.49× (0.48–0.50) | 0.49× (0.45–0.54) | 0.90× (0.88–0.92) | 0.74× (0.70–0.78) | 2.31× (2.27–2.36) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 570 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,012 | 1.92 | 1.07× (1.03–1.11) | 90% | 1.02× (1.01–1.02) | 1.03× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,220 | 3.06 | 1.70× (1.64–1.77) | 55% | 1.20× (1.19–1.22) | 1.63× (1.61–1.65) |

**Best:** mibz2 at 4 threads (1,220 MB/s); lbzip2 at 4 threads (244 MB/s); pbz2 at 4 threads (369 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.01, lbzip2 1t 0.06, lbzip2 2t 0.21, lbzip2 4t 0.47, pbz2 1t 0.00, pbz2 2t 0.42, pbz2 4t 0.48. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.51 | 0.01 | 0.07 | 0.172 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3674 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.7% |
| MTF + RLE2 | 1.57 | 19.2% |
| T-vector build | 1.49 | 18.2% |
| walk (the one each build uses) | 4.05 | 49.5% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.25 | 3.1% |
| **total** | 8.18 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.390 | 1.062 | (in its total) | 2.72× (2.71–2.73) |  |
| walk | 1.069 | 2.080 | (in its total) | 1.94× (1.93–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.043 | 0.042 | (in its total) | 0.97× (0.94–1.00) |  |
| inverse BWT, total | 1.504 | 3.184 | 1.903 | 2.12× (2.11–2.13) | 1.27× (1.26–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m39s ± 7m03s |
| 4 threads | 25m00s ± 3m30s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m22s ± 2m36s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 18m22s ± 2m36s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.41 ns a byte of output at 4 threads (CPU, summed over them), 1.56 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3674.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

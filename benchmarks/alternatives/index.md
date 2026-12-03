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

The latest record: [`df05650`](<https://github.com/lmmx/mibz2/commit/df056504ffb743a71af75cdc61e2bb38e45c2285>) (2026-12-03).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/47142695617>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.466 s | 450 | 6.5 | 3.27× (3.25–3.28) | 7.55× (7.52–7.59) | 7.74× (7.70–7.79) | 8.44× (8.40–8.48) | 7.62× (7.53–7.71) | 8.27× (8.24–8.30) | 7.61× (7.57–7.66) | 2.43× (2.42–2.44) | 2.87× (2.85–2.88) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.262 s | 800 | 7.1 | 3.21× (3.05–3.37) | 6.95× (6.60–7.33) | 7.96× (7.72–8.21) | 7.80× (7.46–8.16) | 7.03× (6.74–7.34) | 14.30× (13.73–14.90) | 13.17× (12.62–13.74) | 4.20× (4.03–4.38) | 4.96× (4.76–5.18) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.218 s | 964 | 11.3 | 3.30× (3.23–3.36) | 5.06× (4.97–5.14) | 6.23× (6.15–6.31) | 5.70× (5.61–5.80) | 5.74× (5.70–5.79) | 17.62× (17.49–17.75) | 16.23× (16.09–16.36) | 5.18× (5.13–5.23) | 6.11× (6.05–6.18) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,093 | 2.9 | 0.69× (0.68–0.70) | 4.22× (4.04–4.41) | 5.08× (4.92–5.24) | 4.00× (3.94–4.06) | 6.94× (6.83–7.05) | 3.32× (3.27–3.38) | 2.98× (2.93–3.02) | 1.14× (1.12–1.16) | 1.68× (1.65–1.70) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 922 | 3.6 | 0.56× (0.55–0.57) | 2.85× (2.80–2.91) | 5.85× (5.69–6.00) | 3.41× (3.35–3.47) | 5.87× (5.76–5.98) | 2.82× (2.77–2.87) | 2.53× (2.48–2.58) | 0.97× (0.95–0.98) | 1.42× (1.40–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 911 | 3.5 | 0.56× (0.54–0.57) | 2.84× (2.79–2.89) | 5.80× (5.60–6.02) | 3.38× (3.31–3.44) | 5.89× (5.78–6.01) | 2.80× (2.75–2.85) | 2.51× (2.46–2.56) | 0.96× (0.94–0.98) | 1.41× (1.39–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 643 | 4.8 | 2.95× (2.89–3.01) | 3.33× (3.29–3.37) | 4.30× (4.22–4.38) | 4.21× (4.16–4.26) | 4.63× (4.59–4.68) | 2.82× (2.78–2.86) | 2.34× (2.31–2.36) | 2.23× (2.21–2.25) | 3.31× (3.28–3.35) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 920 | 6.2 | 2.34× (2.25–2.44) | 3.01× (2.76–3.28) | 4.35× (4.04–4.68) | 3.57× (3.41–3.74) | 5.08× (4.88–5.29) | 4.03× (3.83–4.24) | 3.34× (3.19–3.50) | 3.19× (3.04–3.35) | 4.74× (4.52–4.97) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 869 | 12.1 | 2.07× (1.97–2.18) | 2.20× (2.05–2.37) | 3.16× (2.99–3.33) | 2.43× (2.28–2.60) | 4.37× (4.19–4.55) | 3.74× (3.56–3.93) | 3.10× (2.95–3.25) | 2.96× (2.82–3.10) | 4.40× (4.19–4.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 67 | 43.6 | 1.48× (1.47–1.50) | 3.00× (2.97–3.02) | 2.72× (2.70–2.73) | 2.76× (2.73–2.79) | 3.18× (3.16–3.21) | 3.51× (3.48–3.54) | 3.45× (3.42–3.47) | 1.34× (1.33–1.35) | 1.54× (1.52–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.070 s | 114 | 48.5 | 1.53× (1.40–1.66) | 2.89× (2.83–2.94) | 2.75× (2.68–2.82) | 3.56× (3.42–3.69) | 3.39× (3.31–3.47) | 5.88× (5.77–6.00) | 5.77× (5.68–5.87) | 2.24× (2.20–2.28) | 2.58× (2.55–2.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 66.0 | 1.53× (1.49–1.57) | 2.51× (2.43–2.58) | 2.57× (2.45–2.70) | 2.99× (2.91–3.07) | 3.34× (3.25–3.43) | 7.09× (6.93–7.25) | 6.96× (6.82–7.10) | 2.70× (2.64–2.76) | 3.11× (3.04–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.132 s | 73 | 40.4 | 1.56× (1.54–1.59) | 3.39× (3.30–3.47) | 2.82× (2.78–2.86) | 2.89× (2.85–2.93) | 3.37× (3.32–3.43) | 3.99× (3.92–4.06) | 4.18× (4.11–4.24) | 1.55× (1.51–1.58) | 1.85× (1.82–1.88) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 122 | 45.7 | 1.43× (1.35–1.53) | 3.04× (2.91–3.19) | 2.75× (2.55–2.97) | 3.75× (3.49–4.03) | 3.33× (3.11–3.57) | 6.52× (6.10–6.98) | 6.83× (6.39–7.30) | 2.53× (2.35–2.72) | 3.03× (2.85–3.22) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.068 s | 142 | 64.3 | 1.58× (1.54–1.61) | 2.59× (2.53–2.65) | 2.54× (2.48–2.61) | 3.40× (3.36–3.45) | 3.21× (3.16–3.26) | 7.89× (7.81–7.96) | 8.26× (8.16–8.35) | 3.06× (3.00–3.12) | 3.66× (3.60–3.72) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 877 | 3.9 | 0.80× (0.80–0.81) | 3.78× (3.54–4.04) | 5.28× (5.22–5.34) | 3.76× (3.72–3.79) | 8.22× (8.13–8.30) | 3.06× (3.04–3.07) | 2.80× (2.77–2.82) | 1.19× (1.18–1.21) | 1.82× (1.81–1.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 673 | 5.1 | 0.56× (0.55–0.56) | 2.77× (2.73–2.81) | 4.81× (4.69–4.93) | 2.90× (2.86–2.93) | 6.31× (6.25–6.37) | 2.33× (2.30–2.36) | 2.13× (2.11–2.16) | 0.91× (0.90–0.92) | 1.39× (1.37–1.41) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 667 | 5.1 | 0.57× (0.54–0.60) | 2.83× (2.67–3.00) | 4.73× (4.66–4.80) | 2.88× (2.85–2.92) | 6.22× (6.15–6.30) | 2.32× (2.29–2.35) | 2.12× (2.10–2.15) | 0.91× (0.89–0.92) | 1.39× (1.36–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.061 s | 261 | 11.5 | 2.46× (2.44–2.48) | 4.85× (4.80–4.91) | 5.33× (5.26–5.40) | 5.38× (5.33–5.44) | 5.58× (5.52–5.64) | 6.07× (6.00–6.14) | 5.53× (5.45–5.60) | 1.88× (1.86–1.90) | 2.35× (2.31–2.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.048 s | 332 | 16.3 | 1.68× (1.53–1.84) | 3.34× (3.04–3.67) | 3.98× (3.72–4.26) | 4.21× (3.84–4.62) | 4.25× (3.92–4.60) | 7.38× (6.77–8.04) | 6.72× (6.15–7.33) | 2.29× (2.10–2.50) | 2.86× (2.61–3.12) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.042 s | 375 | 25.4 | 1.70× (1.62–1.78) | 2.60× (2.45–2.76) | 3.46× (3.29–3.64) | 3.51× (3.37–3.67) | 3.81× (3.68–3.94) | 8.64× (8.39–8.90) | 7.86× (7.62–8.12) | 2.68× (2.60–2.76) | 3.34× (3.25–3.44) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.26× (3.24–3.27) | 7.52× (7.48–7.55) | 7.71× (7.66–7.75) | 8.41× (8.37–8.45) | 7.59× (7.50–7.68) | 8.23× (8.20–8.26) | 7.58× (7.54–7.63) | 2.42× (2.41–2.44) | 2.85× (2.83–2.86) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.07–3.13) | 7.02× (6.97–7.07) | 7.41× (7.30–7.51) | 8.10× (7.97–8.23) | 6.97× (6.91–7.04) | 7.52× (7.47–7.57) | 6.92× (6.88–6.97) | 2.21× (2.20–2.23) | 2.60× (2.58–2.61) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.07× (3.01–3.14) | 5.22× (5.19–5.25) | 5.59× (5.55–5.64) | 5.90× (5.86–5.94) | 5.26× (5.23–5.28) | 4.71× (4.68–4.74) | 4.34× (4.31–4.37) | 1.39× (1.38–1.40) | 1.63× (1.62–1.64) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.70–0.73) | 3.61× (3.56–3.66) | 4.51× (4.45–4.57) | 3.69× (3.64–3.74) | 6.34× (6.24–6.43) | 3.08× (3.04–3.13) | 2.77× (2.74–2.81) | 1.12× (1.10–1.14) | 1.21× (1.17–1.25) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.89× (2.83–2.95) | 5.06× (4.97–5.14) | 3.11× (3.05–3.16) | 5.26× (5.16–5.37) | 2.56× (2.51–2.61) | 2.31× (2.26–2.35) | 0.93× (0.91–0.95) | 1.01× (0.96–1.05) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.57–0.59) | 3.18× (3.12–3.24) | 5.10× (5.03–5.17) | 3.13× (3.08–3.18) | 5.34× (5.24–5.44) | 2.58× (2.54–2.62) | 2.32× (2.29–2.36) | 0.94× (0.92–0.96) | 1.01× (0.97–1.06) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.83× (2.78–2.88) | 3.06× (3.03–3.09) | 3.87× (3.79–3.96) | 4.01× (3.97–4.05) | 4.41× (4.37–4.45) | 2.71× (2.67–2.75) | 2.25× (2.23–2.27) | 2.15× (2.13–2.17) | 2.99× (2.96–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.34× (2.28–2.40) | 2.62× (2.57–2.67) | 3.21× (3.14–3.29) | 3.27× (3.19–3.35) | 3.54× (3.48–3.61) | 2.08× (2.02–2.15) | 1.73× (1.69–1.78) | 1.66× (1.62–1.70) | 2.30× (2.25–2.36) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.12× (1.98–2.27) | 1.83× (1.77–1.90) | 2.33× (2.26–2.40) | 2.17× (2.09–2.25) | 2.28× (2.20–2.36) | 1.09× (1.05–1.13) | 0.91× (0.88–0.94) | 0.87× (0.84–0.90) | 1.21× (1.17–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.46–1.49) | 2.94× (2.91–2.96) | 2.63× (2.61–2.65) | 2.73× (2.70–2.76) | 3.15× (3.12–3.17) | 3.47× (3.44–3.50) | 3.40× (3.38–3.43) | 1.33× (1.32–1.34) | 1.51× (1.49–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.38–1.49) | 2.80× (2.75–2.84) | 2.45× (2.44–2.47) | 3.29× (3.22–3.37) | 2.89× (2.86–2.91) | 3.12× (3.09–3.15) | 3.06× (3.05–3.08) | 1.20× (1.19–1.21) | 1.36× (1.35–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.63× (1.59–1.68) | 2.57× (2.54–2.61) | 2.10× (2.05–2.15) | 2.89× (2.83–2.95) | 2.74× (2.70–2.79) | 2.29× (2.26–2.33) | 2.25× (2.22–2.28) | 0.88× (0.87–0.89) | 1.00× (0.98–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.54–1.58) | 3.30× (3.22–3.37) | 2.75× (2.71–2.79) | 2.86× (2.82–2.90) | 3.34× (3.29–3.39) | 3.94× (3.88–4.01) | 4.13× (4.07–4.19) | 1.54× (1.50–1.58) | 1.81× (1.78–1.84) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.45–1.49) | 3.06× (3.00–3.12) | 2.54× (2.51–2.57) | 3.55× (3.50–3.59) | 3.01× (2.97–3.05) | 3.50× (3.46–3.55) | 3.67× (3.62–3.72) | 1.37× (1.34–1.40) | 1.60× (1.59–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.75× (1.73–1.78) | 2.80× (2.74–2.85) | 2.15× (2.12–2.18) | 3.08× (3.04–3.12) | 2.81× (2.76–2.87) | 2.51× (2.47–2.54) | 2.62× (2.59–2.66) | 0.98× (0.96–1.00) | 1.15× (1.13–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.84) | 3.18× (3.15–3.21) | 4.18× (4.13–4.22) | 3.34× (3.31–3.38) | 7.13× (7.07–7.21) | 2.75× (2.73–2.77) | 2.53× (2.51–2.56) | 1.17× (1.15–1.19) | 1.17× (1.13–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.62) | 2.36× (2.33–2.39) | 4.05× (4.00–4.10) | 2.61× (2.58–2.64) | 5.43× (5.38–5.48) | 2.07× (2.04–2.09) | 1.90× (1.88–1.93) | 0.88× (0.87–0.89) | 0.88× (0.86–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.59× (0.57–0.61) | 2.69× (2.54–2.84) | 4.06× (3.99–4.12) | 2.64× (2.61–2.68) | 5.44× (5.37–5.51) | 2.09× (2.06–2.12) | 1.93× (1.90–1.95) | 0.89× (0.87–0.90) | 0.89× (0.87–0.92) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.41× (2.39–2.42) | 4.68× (4.64–4.73) | 5.13× (5.08–5.19) | 5.24× (5.19–5.29) | 5.43× (5.37–5.48) | 5.90× (5.84–5.96) | 5.38× (5.30–5.45) | 1.85× (1.83–1.87) | 2.25× (2.23–2.27) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.82× (1.80–1.84) | 3.49× (3.44–3.54) | 3.81× (3.74–3.88) | 4.24× (4.15–4.32) | 3.92× (3.83–4.00) | 4.17× (4.10–4.25) | 3.80× (3.72–3.88) | 1.31× (1.29–1.33) | 1.59× (1.57–1.62) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.81× (1.73–1.89) | 2.71× (2.67–2.75) | 3.01× (2.96–3.05) | 3.21× (3.14–3.28) | 3.03× (2.97–3.08) | 2.66× (2.62–2.70) | 2.42× (2.39–2.46) | 0.83× (0.82–0.85) | 1.01× (1.00–1.03) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.31× (0.30–0.32) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.43× (11.40–11.46) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.33–0.36) | 0.49× (0.41–0.57) | 0.73× (0.70–0.75) | 0.61× (0.58–0.63) | 5.73× (5.54–5.93) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 89 MB | 0.34× (0.33–0.36) | 0.63× (0.58–0.69) | 0.61× (0.59–0.64) | 0.54× (0.51–0.57) | 3.57× (3.39–3.76) | 0.08× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.14) | 0.07× (0.06–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.93) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.30–0.32) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.18× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.93–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.23) | 0.87× (0.87–0.88) | 10.52× (10.50–10.54) | 0.87× (0.87–0.87) | 0.90× (0.89–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.73× (0.68–0.78) | 1.72× (1.70–1.75) | 0.87× (0.86–0.87) | 6.23× (6.16–6.30) | 0.51× (0.51–0.52) | 0.53× (0.52–0.54) | 0.58× (0.57–0.59) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.68× (0.64–0.71) | 0.76× (0.68–0.84) | 1.23× (1.17–1.29) | 0.76× (0.71–0.80) | 3.60× (3.43–3.77) | 0.29× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.14) | 0.33× (0.32–0.33) | 0.35× (0.34–0.36) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 37 MB | 0.51× (0.49–0.53) | 0.40× (0.37–0.43) | 0.91× (0.88–0.94) | 0.74× (0.71–0.76) | 3.15× (3.05–3.25) | 0.20× (0.19–0.20) | 0.21× (0.20–0.22) | 0.32× (0.31–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.66× (0.64–0.68) | 0.46× (0.45–0.47) | 0.88× (0.86–0.90) | 0.84× (0.82–0.85) | 2.57× (2.51–2.63) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.17× (5.16–5.19) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.46–0.49) | 0.37× (0.34–0.40) | 0.84× (0.81–0.87) | 0.69× (0.65–0.73) | 2.86× (2.77–2.97) | 0.18× (0.17–0.19) | 0.19× (0.18–0.19) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.59× (0.58–0.60) | 0.49× (0.46–0.52) | 0.80× (0.78–0.82) | 0.79× (0.76–0.81) | 2.29× (2.25–2.34) | 0.14× (0.14–0.14) | 0.14× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.28× (1.28–1.29) | 0.92× (0.91–0.92) | 6.40× (6.39–6.41) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.27–0.29) | 0.23× (0.22–0.24) | 1.83× (1.75–1.91) | 0.88× (0.85–0.92) | 6.06× (5.81–6.31) | 0.40× (0.38–0.42) | 0.42× (0.40–0.44) | 1.03× (0.99–1.07) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.90–0.90) | 6.15× (6.13–6.18) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.43) | 1.53× (1.52–1.53) | 0.74× (0.73–0.74) | 7.04× (7.01–7.07) | 0.43× (0.43–0.43) | 0.46× (0.45–0.47) | 0.68× (0.67–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.47–0.52) | 0.46× (0.42–0.50) | 1.11× (1.06–1.17) | 0.76× (0.72–0.80) | 3.69× (3.54–3.86) | 0.23× (0.22–0.24) | 0.24× (0.23–0.25) | 0.36× (0.34–0.38) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.51) | 0.45× (0.41–0.50) | 0.90× (0.86–0.94) | 0.73× (0.71–0.76) | 2.29× (2.22–2.36) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 450 | 2.23 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 800 | 2.44 | 1.10× (1.09–1.10) | 86% | 1.02× (1.02–1.03) | 1.04× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 964 | 3.90 | 1.75× (1.73–1.76) | 53% | 1.21× (1.20–1.22) | 1.65× (1.61–1.69) |

**Best:** mibz2 at 4 threads (964 MB/s); lbzip2 at 4 threads (192 MB/s); pbz2 at 4 threads (291 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.74, mibz2 4t 0.97, lbzip2 1t 0.09, lbzip2 2t 0.35, lbzip2 4t 0.56, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.45. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 10%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.66 | 0.02 | 0.09 | 0.218 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2891 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.64 | 8.3% |
| MTF + RLE2 | 1.42 | 18.6% |
| T-vector build | 1.38 | 18.1% |
| walk (the one each build uses) | 3.85 | 50.5% |
| of which: segment assembly | 0.14 | 1.9% |
| RLE1 | 0.11 | 1.5% |
| CRC | 0.23 | 3.0% |
| **total** | 7.62 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.485 | 1.301 | (in its total) | 2.68× (2.66–2.71) |  |
| walk | 1.265 | 2.649 | (in its total) | 2.09× (2.07–2.11) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.058 | (in its total) | 1.20× (1.18–1.22) |  |
| inverse BWT, total | 1.796 | 4.006 | 3.289 | 2.23× (2.21–2.24) | 1.83× (1.81–1.84) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h07m ± 8m17s |
| 4 threads | 31m45s ± 4m27s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m47s ± 3m22s |
| the scanner alone (its serial part) | 8m35s ± 19.7s |
| the workers alone, over 4 | 23m47s ± 3m22s |

At 4 threads the workers bound it. Per byte: the scanner 5.0 ns a byte of bz2, the workers 3.12 ns a byte of output at 4 threads (CPU, summed over them), 1.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2891.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

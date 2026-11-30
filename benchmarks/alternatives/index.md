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

The latest record: [`829ff1c`](<https://github.com/lmmx/mibz2/commit/829ff1c72964e6833024c6c51ac9f912ccafc404>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46368871139>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.464 s | 452 | 5.4 | 3.25× (3.21–3.28) | 7.52× (7.44–7.60) | 7.76× (7.68–7.84) | 8.40× (8.32–8.48) | 7.58× (7.51–7.66) | 8.24× (8.16–8.32) | 7.56× (7.49–7.62) | 2.40× (2.37–2.42) | 2.84× (2.81–2.88) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.266 s | 788 | 6.0 | 3.26× (3.10–3.44) | 6.80× (6.55–7.06) | 7.70× (7.37–8.05) | 7.85× (7.53–8.19) | 7.01× (6.69–7.34) | 14.20× (13.66–14.75) | 13.02× (12.53–13.54) | 4.13× (3.98–4.29) | 4.90× (4.71–5.10) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.219 s | 958 | 9.5 | 3.24× (3.17–3.31) | 5.00× (4.82–5.20) | 6.14× (6.02–6.27) | 5.61× (5.51–5.72) | 5.68× (5.54–5.82) | 17.40× (17.09–17.72) | 15.96× (15.72–16.20) | 5.06× (4.98–5.15) | 6.00× (5.88–6.12) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,117 | 2.4 | 0.68× (0.67–0.70) | 4.12× (3.91–4.36) | 5.00× (4.92–5.09) | 4.04× (3.97–4.11) | 7.07× (6.93–7.21) | 3.37× (3.31–3.44) | 3.02× (2.96–3.07) | 1.16× (1.13–1.19) | 1.71× (1.68–1.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 950 | 2.9 | 0.56× (0.55–0.57) | 2.92× (2.86–2.98) | 5.94× (5.73–6.15) | 3.57× (3.38–3.77) | 5.99× (5.87–6.12) | 2.88× (2.82–2.94) | 2.58× (2.53–2.63) | 0.99× (0.97–1.01) | 1.46× (1.43–1.49) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 920 | 3.0 | 0.55× (0.54–0.56) | 2.86× (2.81–2.90) | 5.70× (5.55–5.86) | 3.38× (3.33–3.44) | 5.85× (5.74–5.97) | 2.81× (2.76–2.86) | 2.51× (2.47–2.55) | 0.97× (0.93–1.00) | 1.42× (1.40–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 650 | 4.0 | 2.92× (2.88–2.96) | 3.37× (3.33–3.41) | 4.36× (4.25–4.46) | 4.26× (4.20–4.31) | 4.67× (4.60–4.74) | 2.86× (2.81–2.90) | 2.37× (2.35–2.40) | 2.25× (2.22–2.28) | 3.36× (3.31–3.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 936 | 5.2 | 2.17× (1.84–2.56) | 2.67× (2.30–3.10) | 3.88× (3.28–4.60) | 3.24× (2.77–3.78) | 4.63× (3.97–5.39) | 3.68× (3.17–4.27) | 3.06× (2.63–3.56) | 2.90× (2.50–3.36) | 4.32× (3.73–5.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 865 | 10.0 | 2.08× (2.00–2.17) | 2.29× (2.16–2.44) | 3.30× (3.15–3.45) | 2.41× (2.30–2.53) | 4.43× (4.26–4.62) | 3.82× (3.68–3.96) | 3.17× (3.04–3.31) | 3.01× (2.88–3.14) | 4.48× (4.31–4.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.118 s | 68 | 36.6 | 1.53× (1.50–1.55) | 3.03× (3.02–3.04) | 2.74× (2.69–2.78) | 2.77× (2.72–2.82) | 3.18× (3.14–3.23) | 3.52× (3.48–3.56) | 3.47× (3.41–3.53) | 1.37× (1.35–1.40) | 1.56× (1.54–1.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.070 s | 115 | 40.5 | 1.46× (1.42–1.50) | 2.90× (2.83–2.97) | 2.75× (2.67–2.83) | 3.52× (3.41–3.63) | 3.36× (3.29–3.44) | 5.89× (5.76–6.03) | 5.80× (5.67–5.94) | 2.30× (2.24–2.36) | 2.61× (2.53–2.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 55.9 | 1.56× (1.51–1.60) | 2.48× (2.43–2.53) | 2.37× (2.26–2.47) | 3.05× (2.88–3.24) | 3.31× (3.23–3.38) | 7.07× (6.94–7.21) | 6.96× (6.80–7.13) | 2.76× (2.68–2.84) | 3.13× (3.05–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.130 s | 74 | 33.7 | 1.64× (1.62–1.66) | 3.40× (3.35–3.45) | 2.88× (2.86–2.91) | 2.93× (2.90–2.97) | 3.44× (3.35–3.53) | 4.04× (3.98–4.09) | 4.24× (4.18–4.31) | 1.54× (1.52–1.56) | 1.86× (1.83–1.89) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.080 s | 120 | 38.3 | 1.49× (1.45–1.53) | 3.18× (2.87–3.51) | 2.68× (2.60–2.78) | 3.77× (3.64–3.91) | 3.36× (3.25–3.47) | 6.59× (6.38–6.80) | 6.92× (6.69–7.16) | 2.51× (2.43–2.59) | 3.04× (2.94–3.14) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 146 | 53.5 | 1.65× (1.64–1.67) | 2.61× (2.51–2.71) | 2.57× (2.49–2.66) | 3.47× (3.41–3.53) | 3.25× (3.20–3.31) | 7.98× (7.81–8.16) | 8.39× (8.20–8.59) | 3.04× (2.99–3.10) | 3.68× (3.60–3.76) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 897 | 3.2 | 0.81× (0.80–0.81) | 3.66× (3.62–3.71) | 5.34× (5.27–5.42) | 3.78× (3.74–3.83) | 8.47× (8.08–8.87) | 3.08× (3.03–3.12) | 2.81× (2.77–2.84) | 1.19× (1.18–1.21) | 1.85× (1.83–1.87) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 683 | 4.3 | 0.56× (0.55–0.56) | 2.83× (2.80–2.87) | 4.85× (4.79–4.91) | 2.94× (2.91–2.98) | 6.38× (6.28–6.48) | 2.37× (2.34–2.41) | 2.17× (2.14–2.19) | 0.92× (0.91–0.93) | 1.42× (1.41–1.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 680 | 4.2 | 0.55× (0.54–0.56) | 2.80× (2.74–2.85) | 4.84× (4.66–5.04) | 3.01× (2.75–3.29) | 6.30× (6.16–6.45) | 2.33× (2.28–2.39) | 2.13× (2.09–2.17) | 0.91× (0.88–0.93) | 1.40× (1.37–1.43) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 270 | 9.4 | 2.52× (2.50–2.55) | 5.03× (4.88–5.18) | 5.45× (5.33–5.58) | 5.50× (5.40–5.59) | 5.67× (5.58–5.76) | 6.22× (6.13–6.31) | 5.60× (5.50–5.71) | 1.91× (1.88–1.94) | 2.38× (2.35–2.42) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 346 | 13.4 | 1.72× (1.55–1.92) | 3.45× (3.13–3.79) | 4.26× (3.98–4.57) | 4.32× (3.87–4.83) | 4.37× (3.97–4.82) | 7.57× (6.86–8.34) | 6.81× (6.16–7.53) | 2.32× (2.11–2.57) | 2.90× (2.63–3.19) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 385 | 21.1 | 1.72× (1.65–1.81) | 2.61× (2.51–2.71) | 3.54× (3.44–3.64) | 3.65× (3.56–3.74) | 3.96× (3.84–4.08) | 8.92× (8.65–9.19) | 8.03× (7.77–8.30) | 2.74× (2.65–2.83) | 3.42× (3.31–3.52) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.24× (3.20–3.27) | 7.48× (7.40–7.56) | 7.72× (7.65–7.80) | 8.37× (8.29–8.45) | 7.55× (7.48–7.63) | 8.21× (8.13–8.29) | 7.53× (7.46–7.59) | 2.39× (2.37–2.42) | 2.82× (2.78–2.86) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.07× (2.99–3.15) | 6.93× (6.74–7.12) | 7.26× (7.07–7.45) | 8.09× (7.84–8.34) | 6.91× (6.70–7.12) | 7.43× (7.25–7.61) | 6.81× (6.66–6.97) | 2.16× (2.11–2.22) | 2.56× (2.49–2.62) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.08× (2.99–3.17) | 5.32× (5.19–5.46) | 5.61× (5.48–5.74) | 5.96× (5.80–6.11) | 5.33× (5.22–5.45) | 4.77× (4.66–4.88) | 4.37× (4.26–4.49) | 1.39× (1.36–1.42) | 1.64× (1.60–1.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.65× (3.58–3.72) | 4.55× (4.48–4.62) | 3.73× (3.67–3.80) | 6.46× (6.33–6.59) | 3.13× (3.08–3.19) | 2.82× (2.77–2.86) | 1.15× (1.12–1.17) | 1.20× (1.16–1.24) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.59–0.61) | 2.93× (2.88–2.99) | 5.19× (5.06–5.33) | 3.26× (3.08–3.44) | 5.38× (5.28–5.48) | 2.62× (2.58–2.67) | 2.36× (2.31–2.40) | 0.96× (0.94–0.98) | 1.01× (0.97–1.04) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.57–0.58) | 3.20× (3.12–3.28) | 5.10× (5.02–5.19) | 3.13× (3.09–3.18) | 5.31× (5.21–5.40) | 2.60× (2.56–2.63) | 2.33× (2.30–2.37) | 0.95× (0.92–0.98) | 0.99× (0.96–1.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.80× (2.77–2.83) | 3.09× (3.05–3.12) | 3.91× (3.82–4.00) | 4.05× (4.01–4.10) | 4.44× (4.39–4.50) | 2.74× (2.70–2.78) | 2.29× (2.26–2.32) | 2.17× (2.15–2.19) | 3.02× (2.98–3.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.26–2.54) | 2.64× (2.60–2.69) | 3.19× (3.10–3.28) | 3.29× (3.22–3.36) | 3.55× (3.48–3.63) | 2.10× (2.05–2.15) | 1.76× (1.71–1.80) | 1.66× (1.63–1.70) | 2.32× (2.26–2.38) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.20× (2.15–2.25) | 1.86× (1.81–1.92) | 2.30× (2.25–2.35) | 2.20× (2.16–2.24) | 2.27× (2.21–2.33) | 1.09× (1.07–1.12) | 0.91× (0.89–0.94) | 0.87× (0.84–0.89) | 1.21× (1.17–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.49–1.54) | 2.95× (2.93–2.97) | 2.66× (2.62–2.70) | 2.74× (2.69–2.79) | 3.15× (3.10–3.19) | 3.48× (3.44–3.52) | 3.43× (3.37–3.49) | 1.37× (1.34–1.39) | 1.51× (1.49–1.53) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.42–1.45) | 2.79× (2.77–2.81) | 2.46× (2.44–2.48) | 3.30× (3.25–3.36) | 2.90× (2.87–2.93) | 3.15× (3.12–3.17) | 3.10× (3.07–3.13) | 1.24× (1.22–1.26) | 1.37× (1.35–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.65× (1.59–1.71) | 2.55× (2.48–2.61) | 2.08× (2.04–2.12) | 2.84× (2.78–2.89) | 2.71× (2.66–2.77) | 2.29× (2.25–2.33) | 2.25× (2.20–2.30) | 0.90× (0.87–0.93) | 0.99× (0.97–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.63× (1.61–1.65) | 3.32× (3.28–3.36) | 2.81× (2.78–2.84) | 2.90× (2.87–2.94) | 3.40× (3.31–3.50) | 3.99× (3.94–4.05) | 4.19× (4.13–4.26) | 1.53× (1.52–1.55) | 1.82× (1.79–1.84) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.50–1.54) | 3.09× (3.05–3.12) | 2.56× (2.54–2.58) | 3.57× (3.51–3.63) | 3.04× (3.02–3.06) | 3.54× (3.52–3.57) | 3.72× (3.67–3.78) | 1.36× (1.35–1.37) | 1.61× (1.60–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.73–1.81) | 2.83× (2.76–2.91) | 2.16× (2.09–2.23) | 3.17× (3.09–3.25) | 2.86× (2.80–2.92) | 2.54× (2.49–2.59) | 2.67× (2.63–2.72) | 0.98× (0.96–0.99) | 1.16× (1.14–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.84) | 3.21× (3.16–3.26) | 4.19× (4.13–4.25) | 3.37× (3.33–3.40) | 7.35× (7.05–7.67) | 2.77× (2.73–2.81) | 2.54× (2.51–2.57) | 1.16× (1.15–1.18) | 1.15× (1.10–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.62) | 2.40× (2.37–2.43) | 4.10× (4.05–4.16) | 2.64× (2.61–2.67) | 5.47× (5.39–5.55) | 2.10× (2.07–2.13) | 1.92× (1.90–1.95) | 0.88× (0.87–0.89) | 0.87× (0.84–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.60) | 2.61× (2.53–2.68) | 4.09× (3.96–4.23) | 2.76× (2.52–3.02) | 5.51× (5.38–5.66) | 2.10× (2.05–2.16) | 1.93× (1.88–1.97) | 0.88× (0.86–0.91) | 0.87× (0.84–0.91) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.47× (2.45–2.50) | 4.84× (4.71–4.97) | 5.23× (5.13–5.33) | 5.35× (5.26–5.44) | 5.52× (5.43–5.61) | 6.05× (5.96–6.14) | 5.45× (5.35–5.56) | 1.88× (1.85–1.91) | 2.28× (2.24–2.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.82× (1.73–1.93) | 3.46× (3.28–3.64) | 3.81× (3.59–4.03) | 4.20× (4.00–4.41) | 3.91× (3.71–4.12) | 4.17× (3.98–4.37) | 3.76× (3.59–3.93) | 1.30× (1.23–1.36) | 1.57× (1.49–1.65) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.83× (1.75–1.92) | 2.79× (2.70–2.89) | 3.08× (3.01–3.16) | 3.27× (3.19–3.36) | 3.09× (3.02–3.17) | 2.71× (2.65–2.77) | 2.45× (2.40–2.50) | 0.84× (0.82–0.86) | 1.02× (1.00–1.04) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.31× (0.30–0.32) | 1.01× (1.01–1.02) | 0.81× (0.81–0.82) | 11.45× (11.43–11.47) | 0.27× (0.27–0.27) | 0.30× (0.30–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.48× (0.43–0.54) | 0.72× (0.70–0.74) | 0.59× (0.58–0.61) | 5.69× (5.53–5.84) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.36× (0.35–0.37) | 0.72× (0.66–0.80) | 0.65× (0.63–0.68) | 0.57× (0.55–0.59) | 3.76× (3.61–3.91) | 0.09× (0.08–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.93× (0.92–0.93) | 0.92× (0.92–0.92) | 4.86× (4.86–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.96× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.96× (1.95–1.96) | 0.92× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.69–0.69) | 0.58× (0.58–0.59) | 2.24× (2.24–2.25) | 0.89× (0.88–0.89) | 10.59× (10.56–10.61) | 0.86× (0.86–0.87) | 0.91× (0.90–0.91) | 0.98× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.68–0.72) | 0.76× (0.69–0.84) | 1.69× (1.65–1.73) | 0.85× (0.83–0.87) | 6.10× (5.96–6.25) | 0.50× (0.48–0.51) | 0.52× (0.51–0.53) | 0.57× (0.55–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.67–0.72) | 0.78× (0.75–0.81) | 1.26× (1.22–1.31) | 0.77× (0.75–0.80) | 3.70× (3.60–3.81) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.72–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.32) | 0.35× (0.35–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.51× (0.50–0.52) | 0.41× (0.39–0.44) | 0.91× (0.88–0.93) | 0.72× (0.70–0.75) | 3.14× (3.05–3.22) | 0.19× (0.19–0.20) | 0.21× (0.20–0.22) | 0.32× (0.31–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.66× (0.65–0.67) | 0.46× (0.46–0.47) | 0.89× (0.88–0.90) | 0.82× (0.79–0.84) | 2.59× (2.55–2.62) | 0.15× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.25–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.18× (5.17–5.19) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.48× (0.46–0.49) | 0.36× (0.34–0.38) | 0.85× (0.82–0.88) | 0.71× (0.69–0.72) | 2.92× (2.83–3.02) | 0.18× (0.18–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.62) | 0.49× (0.47–0.50) | 0.80× (0.79–0.82) | 0.80× (0.77–0.82) | 2.31× (2.27–2.35) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.25) | 1.29× (1.28–1.29) | 0.92× (0.92–0.92) | 6.43× (6.42–6.45) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.09–1.11) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.87× (1.87–1.88) | 0.89× (0.89–0.90) | 6.19× (6.18–6.20) | 0.40× (0.40–0.40) | 0.43× (0.43–0.44) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.87× (1.86–1.87) | 0.89× (0.89–0.90) | 6.17× (6.15–6.19) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.43× (0.42–0.43) | 1.54× (1.54–1.54) | 0.74× (0.74–0.74) | 7.11× (7.10–7.12) | 0.43× (0.42–0.43) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.46–0.49) | 0.43× (0.40–0.46) | 1.07× (1.03–1.10) | 0.73× (0.71–0.75) | 3.55× (3.45–3.65) | 0.21× (0.21–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.48–0.52) | 0.46× (0.42–0.50) | 0.91× (0.88–0.94) | 0.75× (0.72–0.78) | 2.34× (2.28–2.41) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 452 | 2.22 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 788 | 2.44 | 1.10× (1.08–1.13) | 86% | 1.02× (1.01–1.03) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 958 | 3.90 | 1.72× (1.68–1.76) | 53% | 1.22× (1.19–1.26) | 1.64× (1.60–1.67) |

**Best:** mibz2 at 4 threads (958 MB/s); lbzip2 at 4 threads (193 MB/s); pbz2 at 4 threads (291 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.72, mibz2 4t 0.97, lbzip2 1t 0.09, lbzip2 2t 0.29, lbzip2 4t 0.59, pbz2 1t 0.00, pbz2 2t 0.33, pbz2 4t 0.53. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 10%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.65 | 0.02 | 0.08 | 0.219 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2445 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.54 | 8.4% |
| MTF + RLE2 | 1.19 | 18.6% |
| T-vector build | 1.16 | 18.1% |
| walk (the one each build uses) | 3.22 | 50.2% |
| of which: segment assembly | 0.12 | 1.9% |
| RLE1 | 0.09 | 1.5% |
| CRC | 0.19 | 3.0% |
| **total** | 6.40 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.483 | 1.340 | (in its total) | 2.78× (2.77–2.78) |  |
| walk | 1.245 | 2.674 | (in its total) | 2.16× (2.14–2.17) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.050 | 0.056 | (in its total) | 1.13× (1.10–1.15) |  |
| inverse BWT, total | 1.778 | 4.068 | 3.298 | 2.30× (2.29–2.31) | 1.86× (1.85–1.87) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h07m ± 8m18s |
| 4 threads | 32m08s ± 4m32s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m19s ± 3m21s |
| the scanner alone (its serial part) | 8m44s ± 0.00s |
| the workers alone, over 4 | 23m19s ± 3m21s |

At 4 threads the workers bound it. Per byte: the scanner 5.1 ns a byte of bz2, the workers 3.06 ns a byte of output at 4 threads (CPU, summed over them), 1.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,382,576 | 15,891,136 | \`cdd78d6295e70d77…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2445.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

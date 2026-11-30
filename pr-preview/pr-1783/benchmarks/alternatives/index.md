# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1783/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`2aec2cd`](<https://github.com/lmmx/mibz2/commit/2aec2cde8d6485812a4071f244bf88338afa5baf>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46397894233>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.368 s | 570 | 6.5 | 3.34× (3.32–3.37) | 7.67× (7.64–7.71) | 7.93× (7.90–7.96) | 8.97× (8.93–9.00) | 7.94× (7.92–7.96) | 8.34× (8.26–8.43) | 8.01× (7.97–8.04) | 2.47× (2.45–2.48) | 2.76× (2.74–2.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.213 s | 985 | 7.2 | 3.38× (3.24–3.52) | 6.83× (6.66–7.00) | 7.95× (7.69–8.21) | 8.24× (8.04–8.45) | 7.29× (7.07–7.51) | 14.30× (13.86–14.77) | 13.72× (13.30–14.17) | 4.23× (4.11–4.35) | 4.73× (4.59–4.87) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.175 s | 1,198 | 11.4 | 3.35× (3.28–3.42) | 4.97× (4.86–5.08) | 6.00× (5.88–6.11) | 5.95× (5.86–6.04) | 5.91× (5.81–6.01) | 17.49× (17.16–17.83) | 16.78× (16.53–17.04) | 5.17× (5.10–5.24) | 5.79× (5.70–5.87) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,338 | 3.1 | 0.68× (0.66–0.69) | 4.06× (3.96–4.16) | 5.42× (5.29–5.56) | 4.26× (4.16–4.37) | 7.26× (7.05–7.47) | 3.15× (3.07–3.23) | 3.15× (3.08–3.23) | 1.14× (1.10–1.18) | 2.21× (2.00–2.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,127 | 3.7 | 0.54× (0.52–0.55) | 2.86× (2.78–2.94) | 5.73× (5.57–5.90) | 3.59× (3.49–3.69) | 6.05× (5.89–6.23) | 2.65× (2.58–2.73) | 2.66× (2.58–2.74) | 0.96× (0.93–0.99) | 1.87× (1.68–2.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,114 | 3.7 | 0.54× (0.52–0.55) | 2.85× (2.77–2.93) | 5.69× (5.52–5.85) | 3.58× (3.48–3.69) | 6.07× (5.87–6.28) | 2.63× (2.56–2.71) | 2.63× (2.56–2.71) | 0.95× (0.92–0.99) | 1.85× (1.68–2.03) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 845 | 4.7 | 3.07× (3.05–3.09) | 3.51× (3.49–3.53) | 4.39× (4.37–4.42) | 4.69× (4.67–4.71) | 5.14× (5.09–5.20) | 3.18× (3.15–3.20) | 2.59× (2.58–2.60) | 2.40× (2.39–2.41) | 3.50× (3.48–3.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,195 | 6.2 | 2.32× (2.12–2.55) | 2.97× (2.73–3.23) | 4.73× (4.36–5.13) | 3.71× (3.41–4.03) | 5.35× (4.94–5.79) | 4.27× (3.93–4.64) | 3.49× (3.21–3.79) | 3.23× (2.97–3.50) | 4.70× (4.33–5.11) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,057 | 12.3 | 2.03× (1.95–2.12) | 2.16× (2.02–2.31) | 3.38× (3.21–3.55) | 2.36× (2.19–2.54) | 4.41× (4.27–4.55) | 3.97× (3.80–4.14) | 3.24× (3.10–3.38) | 3.00× (2.88–3.13) | 4.37× (4.18–4.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.6 | 1.46× (1.39–1.53) | 2.83× (2.70–2.96) | 2.56× (2.42–2.70) | 2.66× (2.54–2.79) | 2.96× (2.84–3.09) | 3.19× (3.04–3.36) | 3.31× (3.16–3.47) | 1.33× (1.25–1.42) | 1.48× (1.40–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 132 | 52.7 | 1.43× (1.40–1.47) | 2.83× (2.74–2.93) | 2.66× (2.56–2.75) | 3.50× (3.38–3.61) | 3.21× (3.14–3.30) | 5.46× (5.32–5.60) | 5.66× (5.53–5.80) | 2.28× (2.19–2.37) | 2.54× (2.47–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 167 | 68.1 | 1.54× (1.50–1.58) | 2.50× (2.42–2.58) | 2.48× (2.39–2.57) | 3.04× (2.98–3.10) | 3.37× (3.29–3.45) | 6.93× (6.80–7.06) | 7.19× (7.00–7.37) | 2.89× (2.80–2.99) | 3.22× (3.11–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.7 | 1.67× (1.66–1.68) | 3.36× (3.34–3.38) | 2.95× (2.91–2.99) | 3.08× (3.05–3.10) | 3.40× (3.38–3.41) | 4.04× (4.01–4.06) | 4.44× (4.41–4.46) | 1.64× (1.62–1.66) | 1.95× (1.94–1.96) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 141 | 48.5 | 1.45× (1.39–1.52) | 3.02× (2.79–3.28) | 2.73× (2.61–2.86) | 3.78× (3.59–3.97) | 3.30× (3.14–3.46) | 6.43× (6.14–6.73) | 7.07× (6.74–7.41) | 2.61× (2.50–2.73) | 3.11× (2.97–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 179 | 65.9 | 1.67× (1.62–1.71) | 2.66× (2.60–2.71) | 2.64× (2.57–2.70) | 3.54× (3.45–3.63) | 3.34× (3.26–3.43) | 8.11× (7.96–8.27) | 8.92× (8.74–9.09) | 3.29× (3.21–3.38) | 3.92× (3.85–4.00) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,064 | 4.1 | 0.79× (0.78–0.80) | 4.37× (4.29–4.44) | 5.49× (5.40–5.58) | 3.90× (3.84–3.97) | 8.56× (8.39–8.73) | 2.89× (2.84–2.93) | 2.94× (2.89–2.99) | 1.20× (1.17–1.22) | 2.20× (2.16–2.23) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 823 | 5.4 | 0.53× (0.52–0.54) | 2.54× (2.51–2.57) | 5.10× (5.04–5.16) | 3.04× (3.00–3.08) | 6.48× (6.41–6.56) | 2.23× (2.20–2.25) | 2.27× (2.24–2.30) | 0.92× (0.91–0.94) | 1.70× (1.68–1.72) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 816 | 5.3 | 0.53× (0.52–0.54) | 2.52× (2.49–2.55) | 5.05× (5.00–5.11) | 3.04× (2.97–3.10) | 6.46× (6.37–6.56) | 2.20× (2.18–2.23) | 2.25× (2.22–2.28) | 0.91× (0.90–0.93) | 1.68× (1.66–1.70) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 327 | 11.7 | 2.31× (2.30–2.32) | 4.68× (4.62–4.74) | 5.27× (5.20–5.35) | 5.58× (5.50–5.65) | 5.70× (5.66–5.74) | 5.49× (5.46–5.52) | 5.64× (5.59–5.70) | 1.88× (1.87–1.89) | 2.28× (2.23–2.32) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 424 | 16.2 | 1.74× (1.54–1.97) | 3.63× (3.24–4.06) | 4.18× (3.99–4.38) | 4.60× (4.37–4.84) | 4.65× (4.44–4.88) | 7.09× (6.78–7.42) | 7.29× (6.95–7.65) | 2.43× (2.33–2.55) | 2.94× (2.82–3.08) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 493 | 25.5 | 1.71× (1.61–1.80) | 2.63× (2.55–2.71) | 3.63× (3.48–3.79) | 3.87× (3.77–3.97) | 4.21× (4.11–4.31) | 8.26× (8.08–8.44) | 8.49× (8.31–8.68) | 2.83× (2.77–2.89) | 3.43× (3.33–3.53) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.33× (3.31–3.36) | 7.63× (7.59–7.66) | 7.88× (7.85–7.91) | 8.93× (8.90–8.97) | 7.91× (7.89–7.93) | 8.31× (8.22–8.39) | 7.97× (7.94–8.00) | 2.46× (2.44–2.48) | 2.74× (2.72–2.76) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.19× (3.12–3.26) | 7.07× (6.98–7.15) | 7.42× (7.32–7.53) | 8.56× (8.48–8.63) | 7.25× (7.18–7.32) | 7.55× (7.45–7.65) | 7.24× (7.17–7.32) | 2.23× (2.21–2.26) | 2.49× (2.46–2.52) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.21× (3.15–3.28) | 5.25× (5.18–5.32) | 5.58× (5.50–5.65) | 6.31× (6.24–6.37) | 5.52× (5.46–5.58) | 4.76× (4.68–4.85) | 4.57× (4.52–4.63) | 1.41× (1.39–1.43) | 1.57× (1.55–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.40× (3.33–3.48) | 4.56× (4.46–4.66) | 3.92× (3.84–4.01) | 6.61× (6.44–6.79) | 2.93× (2.86–3.00) | 2.93× (2.87–2.99) | 1.13× (1.09–1.16) | 1.91× (1.87–1.95) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.59) | 2.70× (2.63–2.77) | 4.87× (4.77–4.98) | 3.26× (3.18–3.35) | 5.42× (5.28–5.56) | 2.42× (2.35–2.48) | 2.42× (2.35–2.48) | 0.93× (0.91–0.96) | 1.58× (1.54–1.62) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.58) | 3.01× (2.92–3.09) | 4.87× (4.74–5.01) | 3.31× (3.22–3.41) | 5.51× (5.34–5.70) | 2.44× (2.38–2.51) | 2.45× (2.38–2.51) | 0.94× (0.91–0.97) | 1.60× (1.55–1.64) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.93× (2.91–2.94) | 3.21× (3.19–3.23) | 3.83× (3.80–3.87) | 4.43× (4.41–4.46) | 4.86× (4.80–4.91) | 3.03× (3.00–3.05) | 2.48× (2.47–2.50) | 2.31× (2.29–2.32) | 2.99× (2.96–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.41× (2.37–2.45) | 2.65× (2.61–2.70) | 3.62× (3.55–3.70) | 3.57× (3.51–3.64) | 3.88× (3.80–3.95) | 2.30× (2.26–2.34) | 1.89× (1.86–1.92) | 1.75× (1.72–1.78) | 2.27× (2.23–2.31) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.06–2.20) | 1.85× (1.80–1.90) | 2.36× (2.29–2.42) | 2.18× (2.11–2.26) | 2.24× (2.18–2.29) | 1.16× (1.13–1.19) | 0.95× (0.93–0.98) | 0.88× (0.86–0.91) | 1.15× (1.12–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.45× (1.38–1.52) | 2.72× (2.60–2.86) | 2.51× (2.38–2.64) | 2.64× (2.51–2.77) | 2.93× (2.81–3.06) | 3.16× (3.00–3.32) | 3.27× (3.12–3.43) | 1.33× (1.25–1.41) | 1.45× (1.38–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.40–1.42) | 2.68× (2.66–2.69) | 2.37× (2.35–2.38) | 3.23× (3.21–3.26) | 2.78× (2.76–2.80) | 2.93× (2.90–2.95) | 3.04× (3.02–3.05) | 1.23× (1.20–1.27) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.63–1.70) | 2.60× (2.55–2.65) | 2.20× (2.15–2.25) | 2.98× (2.94–3.02) | 2.80× (2.77–2.84) | 2.27× (2.23–2.31) | 2.35× (2.32–2.39) | 0.96× (0.93–0.98) | 1.04× (1.03–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.64–1.66) | 3.25× (3.22–3.27) | 2.86× (2.83–2.90) | 3.04× (3.01–3.07) | 3.35× (3.34–3.37) | 3.98× (3.96–4.01) | 4.37× (4.35–4.40) | 1.63× (1.61–1.64) | 1.89× (1.88–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.50–1.54) | 3.03× (2.99–3.07) | 2.58× (2.56–2.60) | 3.63× (3.60–3.67) | 3.03× (3.00–3.06) | 3.52× (3.48–3.55) | 3.86× (3.83–3.90) | 1.44× (1.42–1.46) | 1.67× (1.66–1.69) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.75× (1.68–1.83) | 2.84× (2.79–2.89) | 2.26× (2.23–2.28) | 3.21× (3.16–3.25) | 2.94× (2.91–2.98) | 2.58× (2.54–2.62) | 2.83× (2.79–2.88) | 1.05× (1.04–1.07) | 1.23× (1.21–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.83) | 3.01× (2.96–3.06) | 4.16× (4.10–4.23) | 3.45× (3.40–3.50) | 7.39× (7.25–7.53) | 2.59× (2.56–2.63) | 2.65× (2.61–2.69) | 1.17× (1.15–1.19) | 1.67× (1.64–1.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.23× (2.20–2.26) | 3.92× (3.86–3.98) | 2.70× (2.66–2.75) | 5.53× (5.43–5.62) | 1.96× (1.93–1.99) | 2.00× (1.97–2.03) | 0.88× (0.87–0.90) | 1.26× (1.24–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.46× (2.43–2.49) | 3.92× (3.85–3.99) | 2.77× (2.72–2.83) | 5.66× (5.56–5.75) | 2.00× (1.97–2.02) | 2.04× (2.01–2.07) | 0.90× (0.89–0.91) | 1.29× (1.27–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.26–2.27) | 4.50× (4.47–4.53) | 5.01× (4.94–5.08) | 5.42× (5.35–5.50) | 5.54× (5.50–5.57) | 5.34× (5.31–5.37) | 5.49× (5.44–5.53) | 1.85× (1.84–1.86) | 2.07× (2.06–2.08) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.73× (1.69–1.78) | 3.39× (3.33–3.46) | 3.75× (3.70–3.80) | 4.45× (4.38–4.51) | 4.06× (4.00–4.12) | 3.83× (3.77–3.88) | 3.93× (3.87–4.00) | 1.33× (1.31–1.35) | 1.48× (1.46–1.51) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.73–1.83) | 2.66× (2.61–2.71) | 3.04× (2.90–3.19) | 3.38× (3.32–3.44) | 3.18× (3.13–3.24) | 2.44× (2.41–2.48) | 2.51× (2.48–2.55) | 0.85× (0.84–0.86) | 0.95× (0.93–0.96) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.35× (0.34–0.37) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.45× (11.42–11.48) | 0.28× (0.28–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.46× (0.38–0.56) | 0.72× (0.70–0.73) | 0.61× (0.59–0.62) | 5.75× (5.63–5.88) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 83 MB | 0.37× (0.35–0.38) | 0.53× (0.41–0.67) | 0.64× (0.61–0.67) | 0.57× (0.54–0.60) | 3.77× (3.59–3.95) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.24× (2.23–2.24) | 0.89× (0.88–0.89) | 10.55× (10.51–10.59) | 0.86× (0.86–0.87) | 0.90× (0.89–0.91) | 0.97× (0.96–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.71) | 0.65× (0.61–0.70) | 1.66× (1.63–1.69) | 0.83× (0.82–0.85) | 6.04× (5.93–6.15) | 0.49× (0.48–0.50) | 0.51× (0.50–0.52) | 0.55× (0.54–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.66–0.71) | 0.76× (0.72–0.80) | 1.23× (1.18–1.27) | 0.76× (0.73–0.79) | 3.61× (3.48–3.74) | 0.28× (0.27–0.29) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.74× (0.73–0.74) | 5.15× (5.14–5.16) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.41× (0.39–0.43) | 0.90× (0.88–0.92) | 0.72× (0.71–0.74) | 3.10× (3.03–3.18) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.62× (0.61–0.63) | 0.45× (0.44–0.46) | 0.86× (0.84–0.87) | 0.81× (0.78–0.84) | 2.50× (2.45–2.54) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.18× (5.17–5.19) | 0.33× (0.32–0.33) | 0.35× (0.35–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.46× (0.44–0.48) | 0.38× (0.37–0.40) | 0.82× (0.79–0.86) | 0.68× (0.65–0.72) | 2.84× (2.72–2.96) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.28× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.48× (0.45–0.51) | 0.79× (0.78–0.80) | 0.80× (0.77–0.83) | 2.27× (2.25–2.30) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.28–0.29) | 1.28× (1.28–1.28) | 0.92× (0.91–0.93) | 6.41× (6.39–6.43) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.27–0.29) | 0.23× (0.22–0.24) | 1.83× (1.76–1.91) | 0.88× (0.85–0.92) | 6.08× (5.84–6.33) | 0.40× (0.39–0.42) | 0.42× (0.40–0.44) | 1.03× (0.99–1.07) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.85) | 0.89× (0.89–0.90) | 6.15× (6.14–6.16) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.52) | 0.74× (0.74–0.74) | 7.05× (7.03–7.07) | 0.43× (0.43–0.43) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.46–0.49) | 0.42× (0.39–0.46) | 1.07× (1.04–1.11) | 0.74× (0.71–0.76) | 3.56× (3.46–3.67) | 0.22× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.16–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.47–0.51) | 0.44× (0.40–0.47) | 0.89× (0.86–0.91) | 0.73× (0.70–0.77) | 2.28× (2.22–2.35) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 570 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 985 | 1.94 | 1.10× (1.09–1.11) | 86% | 1.02× (1.01–1.03) | 1.05× (1.02–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,198 | 3.09 | 1.74× (1.72–1.77) | 52% | 1.20× (1.18–1.22) | 1.68× (1.65–1.72) |

**Best:** mibz2 at 4 threads (1,198 MB/s); lbzip2 at 4 threads (243 MB/s); pbz2 at 4 threads (360 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.02, lbzip2 1t 0.07, lbzip2 2t 0.24, lbzip2 4t 0.41, pbz2 1t 0.00, pbz2 2t 0.39, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.51 | 0.01 | 0.08 | 0.175 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.58 | 19.2% |
| T-vector build | 1.49 | 18.1% |
| walk (the one each build uses) | 4.09 | 49.8% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.22 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.389 | 1.062 | (in its total) | 2.73× (2.73–2.73) |  |
| walk | 1.064 | 2.095 | (in its total) | 1.97× (1.96–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.043 | 0.043 | (in its total) | 1.00× (0.98–1.03) |  |
| inverse BWT, total | 1.496 | 3.199 | 1.897 | 2.14× (2.13–2.15) | 1.27× (1.26–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m29s ± 6m29s |
| 4 threads | 25m31s ± 3m36s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m18s ± 2m36s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 18m18s ± 2m36s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.40 ns a byte of output at 4 threads (CPU, summed over them), 1.51 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

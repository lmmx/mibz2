# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1594/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`8394891`](<https://github.com/lmmx/mibz2/commit/83948916ebd4f99e285b34d38d344d86f5952f39>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46262606409>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.374 s | 561 | 6.6 | 3.26× (3.23–3.28) | 7.45× (7.43–7.47) | 7.71× (7.66–7.75) | 8.79× (8.76–8.81) | 7.72× (7.67–7.77) | 8.07× (8.05–8.10) | 7.62× (7.57–7.67) | 2.41× (2.40–2.42) | 2.69× (2.67–2.70) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.210 s | 999 | 7.1 | 3.36× (3.25–3.47) | 6.76× (6.59–6.94) | 8.00× (7.81–8.19) | 8.31× (8.09–8.53) | 7.35× (7.12–7.59) | 14.33× (13.95–14.71) | 13.53× (13.19–13.88) | 4.27× (4.16–4.39) | 4.77× (4.64–4.89) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.174 s | 1,207 | 11.3 | 3.33× (3.28–3.38) | 4.91× (4.78–5.05) | 6.05× (5.93–6.16) | 5.97× (5.82–6.13) | 5.86× (5.71–6.01) | 17.20× (16.80–17.61) | 16.24× (15.88–16.61) | 5.13× (5.01–5.25) | 5.72× (5.59–5.86) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,235 | 3.3 | 0.64× (0.62–0.66) | 3.78× (3.71–3.84) | 5.04× (4.93–5.14) | 3.96× (3.88–4.03) | 6.73× (6.58–6.87) | 2.93× (2.88–2.99) | 2.95× (2.88–3.03) | 1.08× (1.05–1.12) | 2.12× (1.91–2.36) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,034 | 4.0 | 0.49× (0.48–0.50) | 2.63× (2.58–2.69) | 5.28× (5.17–5.38) | 3.31× (3.25–3.38) | 5.59× (5.47–5.70) | 2.45× (2.40–2.50) | 2.46× (2.40–2.53) | 0.90× (0.88–0.93) | 1.77× (1.58–1.98) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,023 | 4.0 | 0.49× (0.49–0.50) | 2.61× (2.58–2.65) | 5.22× (5.14–5.30) | 3.27× (3.22–3.31) | 5.57× (5.47–5.67) | 2.42× (2.38–2.45) | 2.43× (2.37–2.50) | 0.89× (0.87–0.91) | 1.75× (1.58–1.94) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 832 | 4.8 | 3.04× (3.03–3.05) | 3.46× (3.44–3.48) | 4.37× (4.26–4.47) | 4.62× (4.59–4.64) | 5.11× (5.05–5.17) | 3.13× (3.10–3.16) | 2.55× (2.53–2.56) | 2.35× (2.33–2.37) | 3.44× (3.43–3.46) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,221 | 6.2 | 2.40× (2.07–2.77) | 3.11× (2.63–3.68) | 4.42× (3.78–5.16) | 3.74× (3.27–4.28) | 5.40× (4.71–6.20) | 4.32× (3.78–4.94) | 3.52× (3.06–4.04) | 3.24× (2.83–3.71) | 4.75× (4.14–5.46) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,092 | 12.0 | 2.08× (1.99–2.18) | 2.11× (1.88–2.36) | 3.33× (3.11–3.58) | 2.38× (2.30–2.46) | 4.57× (4.43–4.73) | 4.07× (3.94–4.21) | 3.32× (3.21–3.42) | 3.06× (2.96–3.16) | 4.48× (4.34–4.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.5 | 1.50× (1.50–1.51) | 2.87× (2.83–2.90) | 2.63× (2.60–2.66) | 2.74× (2.73–2.75) | 3.06× (3.04–3.08) | 3.25× (3.24–3.26) | 3.25× (3.24–3.27) | 1.35× (1.35–1.36) | 1.51× (1.49–1.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 134 | 52.5 | 1.44× (1.38–1.50) | 2.74× (2.62–2.87) | 2.60× (2.50–2.70) | 3.46× (3.35–3.57) | 3.21× (3.09–3.33) | 5.38× (5.19–5.58) | 5.38× (5.19–5.58) | 2.24× (2.17–2.31) | 2.50× (2.40–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 168 | 68.2 | 1.60× (1.54–1.66) | 2.46× (2.38–2.54) | 2.49× (2.40–2.58) | 3.07× (2.99–3.16) | 3.38× (3.33–3.43) | 6.88× (6.76–7.00) | 6.88× (6.76–7.00) | 2.86× (2.82–2.91) | 3.20× (3.13–3.28) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.5 | 1.66× (1.65–1.66) | 3.33× (3.29–3.36) | 2.90× (2.88–2.92) | 3.04× (3.02–3.06) | 3.45× (3.34–3.57) | 4.03× (4.02–4.03) | 4.23× (4.22–4.24) | 1.64× (1.63–1.66) | 1.96× (1.95–1.96) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 147 | 47.7 | 1.51× (1.46–1.55) | 3.09× (2.98–3.21) | 2.79× (2.72–2.86) | 3.95× (3.74–4.17) | 3.40× (3.32–3.48) | 6.63× (6.45–6.81) | 6.96× (6.79–7.13) | 2.70× (2.63–2.77) | 3.22× (3.14–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 179 | 65.1 | 1.66× (1.62–1.71) | 2.61× (2.50–2.73) | 2.61× (2.53–2.70) | 3.53× (3.44–3.61) | 3.35× (3.28–3.42) | 8.11× (7.98–8.24) | 8.51× (8.39–8.64) | 3.31× (3.25–3.37) | 3.94× (3.87–4.00) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 990 | 4.4 | 0.76× (0.69–0.83) | 4.05× (4.01–4.10) | 5.09× (5.04–5.15) | 3.66× (3.61–3.71) | 7.94× (7.84–8.05) | 2.67× (2.64–2.70) | 2.70× (2.68–2.73) | 1.12× (1.10–1.15) | 2.04× (2.01–2.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 775 | 5.7 | 0.50× (0.49–0.51) | 2.39× (2.35–2.43) | 4.80× (4.73–4.88) | 2.86× (2.82–2.89) | 6.12× (6.02–6.22) | 2.09× (2.06–2.12) | 2.12× (2.09–2.15) | 0.88× (0.86–0.90) | 1.59× (1.57–1.62) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 763 | 5.7 | 0.46× (0.40–0.54) | 2.21× (1.88–2.58) | 4.42× (3.77–5.18) | 2.65× (2.26–3.10) | 5.74× (4.96–6.64) | 1.92× (1.64–2.25) | 1.95× (1.66–2.28) | 0.81× (0.69–0.95) | 1.47× (1.25–1.72) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 0.051 s | 309 | 12.4 | 2.17× (2.16–2.18) | 4.44× (4.39–4.49) | 4.89× (4.79–4.99) | 5.27× (5.18–5.36) | 5.35× (5.32–5.38) | 5.14× (5.12–5.15) | 5.00× (4.98–5.02) | 1.77× (1.77–1.78) | 2.02× (1.98–2.07) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 0.035 s | 440 | 16.1 | 1.65× (1.58–1.73) | 3.35× (3.23–3.49) | 4.09× (3.86–4.34) | 4.75× (4.53–4.99) | 4.61× (4.43–4.79) | 7.12× (6.85–7.39) | 6.92× (6.66–7.20) | 2.46× (2.37–2.55) | 2.80× (2.67–2.94) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 0.034 s | 465 | 25.6 | 1.56× (1.52–1.60) | 2.49× (2.45–2.54) | 3.29× (3.19–3.41) | 3.71× (3.62–3.80) | 3.98× (3.90–4.07) | 7.70× (7.57–7.84) | 7.49× (7.36–7.63) | 2.66× (2.61–2.72) | 3.03× (2.96–3.11) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.25× (3.22–3.27) | 7.41× (7.39–7.43) | 7.66× (7.62–7.70) | 8.75× (8.73–8.78) | 7.69× (7.64–7.74) | 8.04× (8.01–8.07) | 7.59× (7.54–7.64) | 2.40× (2.39–2.41) | 2.67× (2.65–2.68) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.11× (3.09–3.13) | 6.98× (6.94–7.02) | 7.36× (7.31–7.40) | 8.57× (8.53–8.61) | 7.23× (7.17–7.30) | 7.49× (7.45–7.53) | 7.07× (7.05–7.10) | 2.24× (2.23–2.25) | 2.48× (2.47–2.49) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.20× (3.11–3.29) | 5.30× (5.12–5.48) | 5.72× (5.54–5.90) | 6.43× (6.22–6.65) | 5.56× (5.38–5.75) | 4.76× (4.60–4.93) | 4.50× (4.34–4.66) | 1.42× (1.37–1.47) | 1.58× (1.52–1.64) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.20× (3.15–3.24) | 4.27× (4.20–4.35) | 3.67× (3.61–3.74) | 6.18× (6.05–6.31) | 2.75× (2.70–2.80) | 2.77× (2.70–2.84) | 1.07× (1.04–1.11) | 1.80× (1.77–1.83) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.53× (0.52–0.54) | 2.50× (2.44–2.55) | 4.50× (4.42–4.59) | 3.03× (2.96–3.10) | 5.02× (4.92–5.13) | 2.24× (2.19–2.29) | 2.25× (2.19–2.32) | 0.88× (0.86–0.89) | 1.47× (1.43–1.50) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.52) | 2.73× (2.68–2.78) | 4.53× (4.47–4.59) | 3.04× (2.99–3.08) | 5.08× (4.99–5.17) | 2.25× (2.22–2.29) | 2.27× (2.22–2.33) | 0.88× (0.87–0.90) | 1.48× (1.46–1.50) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.89–2.91) | 3.17× (3.15–3.19) | 3.81× (3.69–3.94) | 4.37× (4.35–4.39) | 4.83× (4.77–4.89) | 2.99× (2.96–3.02) | 2.45× (2.43–2.46) | 2.26× (2.24–2.28) | 2.96× (2.91–3.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.46× (2.40–2.53) | 2.77× (2.55–3.01) | 3.53× (3.46–3.60) | 3.55× (3.50–3.60) | 3.87× (3.80–3.94) | 2.30× (2.27–2.33) | 1.89× (1.86–1.91) | 1.74× (1.72–1.77) | 2.28× (2.24–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.20× (2.09–2.30) | 1.88× (1.83–1.93) | 2.43× (2.36–2.51) | 2.24× (2.17–2.30) | 2.31× (2.24–2.39) | 1.19× (1.16–1.22) | 0.97× (0.95–1.00) | 0.90× (0.87–0.93) | 1.18× (1.15–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.49–1.50) | 2.79× (2.78–2.80) | 2.57× (2.53–2.60) | 2.71× (2.70–2.72) | 3.02× (3.01–3.04) | 3.21× (3.20–3.23) | 3.22× (3.20–3.23) | 1.35× (1.34–1.35) | 1.49× (1.48–1.49) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.38–1.43) | 2.67× (2.62–2.72) | 2.36× (2.34–2.38) | 3.22× (3.19–3.25) | 2.78× (2.75–2.81) | 2.89× (2.86–2.92) | 2.89× (2.86–2.92) | 1.21× (1.20–1.22) | 1.34× (1.32–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.70× (1.62–1.79) | 2.58× (2.54–2.62) | 2.17× (2.15–2.20) | 2.97× (2.94–3.01) | 2.82× (2.78–2.86) | 2.25× (2.22–2.28) | 2.25× (2.23–2.28) | 0.94× (0.93–0.96) | 1.04× (1.03–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.64–1.65) | 3.25× (3.23–3.27) | 2.83× (2.80–2.86) | 3.01× (2.99–3.03) | 3.41× (3.30–3.53) | 3.98× (3.97–3.99) | 4.18× (4.17–4.19) | 1.63× (1.62–1.65) | 1.89× (1.88–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.52–1.55) | 3.06× (3.03–3.08) | 2.60× (2.58–2.62) | 3.72× (3.56–3.89) | 3.06× (3.04–3.08) | 3.54× (3.51–3.57) | 3.72× (3.69–3.75) | 1.45× (1.44–1.46) | 1.68× (1.67–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.82× (1.79–1.85) | 2.79× (2.72–2.87) | 2.26× (2.22–2.31) | 3.21× (3.16–3.27) | 2.95× (2.91–2.99) | 2.59× (2.56–2.63) | 2.72× (2.68–2.76) | 1.06× (1.05–1.08) | 1.23× (1.21–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.75–0.80) | 2.81× (2.77–2.85) | 3.88× (3.83–3.94) | 3.27× (3.23–3.31) | 6.94× (6.84–7.04) | 2.42× (2.39–2.46) | 2.46× (2.43–2.49) | 1.11× (1.08–1.13) | 1.57× (1.55–1.58) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.12× (2.08–2.15) | 3.73× (3.68–3.79) | 2.57× (2.54–2.60) | 5.27× (5.20–5.35) | 1.86× (1.84–1.88) | 1.89× (1.86–1.91) | 0.85× (0.84–0.86) | 1.20× (1.18–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.50× (0.43–0.58) | 2.16× (1.85–2.53) | 3.49× (2.98–4.07) | 2.44× (2.09–2.85) | 5.09× (4.42–5.86) | 1.76× (1.51–2.06) | 1.79× (1.53–2.09) | 0.80× (0.69–0.94) | 1.14× (0.97–1.33) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 2.13× (2.12–2.14) | 4.22× (4.17–4.26) | 4.71× (4.64–4.78) | 5.13× (5.04–5.22) | 5.21× (5.18–5.24) | 5.00× (4.99–5.02) | 4.87× (4.85–4.89) | 1.75× (1.74–1.76) | 1.95× (1.94–1.96) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 1.72× (1.70–1.74) | 3.37× (3.34–3.41) | 3.76× (3.73–3.79) | 4.49× (4.39–4.59) | 4.07× (4.03–4.11) | 3.83× (3.81–3.86) | 3.73× (3.70–3.76) | 1.34× (1.33–1.35) | 1.49× (1.48–1.51) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 1.76× (1.72–1.81) | 2.66× (2.59–2.73) | 2.98× (2.91–3.05) | 3.38× (3.31–3.45) | 3.17× (3.12–3.23) | 2.43× (2.39–2.48) | 2.37× (2.32–2.41) | 0.85× (0.84–0.87) | 0.95× (0.93–0.96) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.31–0.31) | 0.34× (0.32–0.35) | 0.97× (0.97–0.98) | 0.79× (0.78–0.79) | 11.03× (11.02–11.04) | 0.26× (0.26–0.27) | 0.29× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.33–0.36) | 0.38× (0.35–0.40) | 0.72× (0.69–0.75) | 0.60× (0.58–0.63) | 5.70× (5.49–5.92) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.34–0.38) | 0.56× (0.46–0.68) | 0.63× (0.60–0.66) | 0.56× (0.54–0.59) | 3.73× (3.56–3.90) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.95–1.95) | 0.92× (0.92–0.92) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.83× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.87× (0.87–0.88) | 10.55× (10.50–10.59) | 0.86× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.72) | 0.73× (0.68–0.78) | 1.67× (1.63–1.71) | 0.84× (0.82–0.86) | 6.07× (5.94–6.21) | 0.50× (0.48–0.51) | 0.52× (0.50–0.53) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.67× (0.63–0.71) | 0.74× (0.68–0.80) | 1.19× (1.14–1.25) | 0.74× (0.71–0.77) | 3.55× (3.39–3.71) | 0.28× (0.27–0.29) | 0.29× (0.28–0.31) | 0.32× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.38× (0.35–0.42) | 0.89× (0.86–0.93) | 0.72× (0.70–0.74) | 3.10× (2.99–3.20) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.62–0.66) | 0.46× (0.45–0.47) | 0.87× (0.85–0.89) | 0.83× (0.81–0.84) | 2.54× (2.49–2.59) | 0.15× (0.15–0.15) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.17× (5.16–5.18) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 40 MB | 0.49× (0.47–0.50) | 0.39× (0.37–0.42) | 0.87× (0.85–0.89) | 0.73× (0.70–0.76) | 2.98× (2.92–3.05) | 0.18× (0.18–0.19) | 0.20× (0.19–0.20) | 0.30× (0.29–0.31) | 0.15× (0.15–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.46× (0.43–0.50) | 0.80× (0.79–0.81) | 0.80× (0.76–0.85) | 2.29× (2.26–2.33) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.28× (0.26–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.41× (6.38–6.43) | 0.42× (0.41–0.42) | 0.45× (0.45–0.45) | 1.10× (1.10–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.86–1.87) | 0.90× (0.89–0.90) | 6.18× (6.16–6.20) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.06× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.89× (0.88–0.89) | 6.14× (6.12–6.16) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.72–0.73) | 7.04× (7.01–7.07) | 0.42× (0.42–0.43) | 0.46× (0.46–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 33 MB | 0.51× (0.50–0.52) | 0.45× (0.42–0.48) | 1.14× (1.11–1.17) | 0.77× (0.75–0.78) | 3.77× (3.69–3.84) | 0.23× (0.22–0.23) | 0.25× (0.24–0.25) | 0.37× (0.36–0.38) | 0.18× (0.17–0.18) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 53 MB | 0.52× (0.51–0.54) | 0.47× (0.43–0.51) | 0.96× (0.94–0.97) | 0.79× (0.75–0.82) | 2.48× (2.44–2.51) | 0.14× (0.14–0.15) | 0.16× (0.16–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 561 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 999 | 1.93 | 1.07× (1.07–1.08) | 89% | 1.01× (1.01–1.02) | 1.03× (1.02–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,207 | 3.05 | 1.69× (1.63–1.75) | 53% | 1.21× (1.19–1.23) | 1.66× (1.64–1.69) |

**Best:** mibz2 at 4 threads (1,207 MB/s); lbzip2 at 4 threads (245 MB/s); pbz2 at 4 threads (360 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.02, lbzip2 1t 0.06, lbzip2 2t 0.17, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 12%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.50 | 0.01 | 0.08 | 0.174 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.6% |
| MTF + RLE2 | 1.57 | 18.9% |
| T-vector build | 1.49 | 17.9% |
| walk (the one each build uses) | 4.09 | 49.2% |
| of which: segment assembly | 0.17 | 2.0% |
| RLE1 | 0.19 | 2.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.31 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.059 | (in its total) | 2.72× (2.70–2.73) |  |
| walk | 1.042 | 2.038 | (in its total) | 1.95× (1.94–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.042 | 0.041 | (in its total) | 0.98× (0.96–1.00) |  |
| inverse BWT, total | 1.475 | 3.138 | 1.874 | 2.13× (2.12–2.14) | 1.27× (1.26–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m27s ± 6m39s |
| 4 threads | 25m35s ± 3m38s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m05s ± 2m38s |
| the scanner alone (its serial part) | 6m59s ± 26.3s |
| the workers alone, over 4 | 18m05s ± 2m38s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.37 ns a byte of output at 4 threads (CPU, summed over them), 1.56 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,330,495 | 15,633,720 | \`64581191cf9936bb…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3695.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1940/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`213a597`](<https://github.com/lmmx/mibz2/commit/213a59798a39886d5ab6194ebf3fe7391874e478>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46484751526>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.465 s | 451 | 7.2 | 3.22× (3.11–3.34) | 7.41× (7.11–7.72) | 8.08× (7.07–9.22) | 8.47× (7.86–9.13) | 7.60× (7.10–8.14) | 8.25× (7.80–8.72) | 7.64× (7.18–8.13) | 2.41× (2.30–2.52) | 2.79× (2.69–2.89) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.274 s | 765 | 7.9 | 3.24× (3.08–3.41) | 6.96× (6.66–7.28) | 7.82× (7.41–8.26) | 7.60× (7.28–7.94) | 6.87× (6.56–7.20) | 14.06× (13.44–14.70) | 13.02× (12.41–13.66) | 4.10× (3.97–4.23) | 4.75× (4.55–4.96) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.216 s | 973 | 12.5 | 3.34× (3.28–3.40) | 5.23× (4.99–5.48) | 6.45× (6.17–6.74) | 5.79× (5.61–5.98) | 5.92× (5.58–6.27) | 17.94× (17.48–18.41) | 16.61× (16.12–17.13) | 5.23× (5.11–5.36) | 6.06× (5.96–6.17) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,102 | 3.3 | 0.68× (0.67–0.69) | 4.31× (4.13–4.50) | 5.06× (4.93–5.20) | 4.03× (3.94–4.11) | 6.97× (6.86–7.08) | 3.35× (3.27–3.42) | 2.99× (2.93–3.06) | 1.16× (1.14–1.18) | 1.69× (1.65–1.73) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 952 | 3.9 | 0.56× (0.54–0.57) | 2.88× (2.78–2.97) | 5.77× (5.65–5.90) | 3.45× (3.34–3.56) | 5.94× (5.78–6.11) | 2.85× (2.76–2.94) | 2.54× (2.46–2.63) | 0.98× (0.96–1.01) | 1.44× (1.39–1.49) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 909 | 4.0 | 0.55× (0.54–0.56) | 2.82× (2.77–2.86) | 5.65× (5.49–5.83) | 3.35× (3.30–3.40) | 5.86× (5.78–5.93) | 2.77× (2.73–2.82) | 2.48× (2.44–2.52) | 0.96× (0.93–0.99) | 1.40× (1.38–1.43) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 644 | 5.4 | 3.05× (2.91–3.20) | 3.30× (3.21–3.40) | 4.26× (4.11–4.43) | 4.17× (4.06–4.29) | 4.59× (4.46–4.72) | 2.79× (2.73–2.86) | 2.31× (2.25–2.37) | 2.23× (2.19–2.28) | 3.32× (3.26–3.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 927 | 6.9 | 2.37× (2.23–2.53) | 3.00× (2.81–3.21) | 4.30× (4.11–4.49) | 3.62× (3.38–3.89) | 5.07× (4.80–5.35) | 4.02× (3.77–4.27) | 3.32× (3.13–3.52) | 3.21× (3.08–3.34) | 4.77× (4.46–5.10) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 843 | 13.9 | 2.04× (1.97–2.11) | 2.15× (1.98–2.33) | 3.33× (3.08–3.60) | 2.43× (2.31–2.56) | 4.33× (4.22–4.45) | 3.72× (3.62–3.82) | 3.08× (2.99–3.17) | 2.97× (2.89–3.06) | 4.42× (4.33–4.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.118 s | 68 | 48.7 | 1.51× (1.49–1.53) | 2.98× (2.93–3.04) | 2.69× (2.64–2.73) | 2.71× (2.65–2.76) | 3.14× (3.08–3.19) | 3.46× (3.40–3.53) | 3.43× (3.37–3.48) | 1.34× (1.32–1.37) | 1.54× (1.53–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 111 | 54.1 | 1.42× (1.34–1.52) | 2.82× (2.65–3.00) | 2.62× (2.47–2.78) | 3.41× (3.23–3.60) | 3.30× (3.10–3.51) | 5.62× (5.31–5.94) | 5.55× (5.26–5.87) | 2.18× (2.06–2.30) | 2.50× (2.37–2.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.060 s | 134 | 74.3 | 1.55× (1.51–1.59) | 2.52× (2.39–2.67) | 2.41× (2.24–2.61) | 2.97× (2.86–3.08) | 3.26× (3.20–3.32) | 6.91× (6.86–6.97) | 6.83× (6.78–6.89) | 2.68× (2.65–2.72) | 3.08× (3.05–3.11) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.131 s | 73 | 45.0 | 1.66× (1.64–1.67) | 3.36× (3.34–3.38) | 2.81× (2.78–2.84) | 2.90× (2.88–2.93) | 3.40× (3.35–3.46) | 4.02× (3.98–4.05) | 4.21× (4.17–4.24) | 1.56× (1.53–1.60) | 1.88× (1.85–1.91) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 122 | 51.0 | 1.56× (1.52–1.61) | 3.15× (3.04–3.26) | 2.80× (2.64–2.97) | 3.85× (3.75–3.94) | 3.43× (3.35–3.52) | 6.71× (6.55–6.88) | 7.03× (6.85–7.21) | 2.61× (2.54–2.69) | 3.14× (3.05–3.23) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 142 | 71.8 | 1.68× (1.62–1.73) | 2.65× (2.60–2.71) | 2.66× (2.41–2.94) | 3.42× (3.34–3.49) | 3.37× (3.12–3.65) | 7.90× (7.76–8.05) | 8.28× (8.13–8.42) | 3.08× (3.01–3.14) | 3.70× (3.62–3.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 881 | 4.3 | 0.80× (0.79–0.81) | 3.83× (3.57–4.11) | 5.23× (5.09–5.36) | 3.71× (3.65–3.78) | 8.24× (8.06–8.43) | 3.03× (2.97–3.09) | 2.77× (2.72–2.82) | 1.18× (1.16–1.21) | 1.81× (1.76–1.85) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 671 | 5.8 | 0.53× (0.51–0.56) | 2.71× (2.56–2.87) | 4.81× (4.50–5.16) | 2.84× (2.70–2.98) | 6.21× (5.87–6.58) | 2.28× (2.16–2.41) | 2.09× (1.98–2.20) | 0.89× (0.84–0.94) | 1.36× (1.29–1.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 671 | 5.7 | 0.55× (0.54–0.56) | 2.75× (2.68–2.83) | 4.82× (4.68–4.96) | 2.85× (2.79–2.92) | 6.24× (6.09–6.40) | 2.31× (2.26–2.36) | 2.11× (2.06–2.16) | 0.90× (0.88–0.92) | 1.37× (1.34–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 268 | 12.5 | 2.55× (2.51–2.59) | 4.96× (4.69–5.25) | 5.42× (5.25–5.59) | 5.51× (5.35–5.68) | 5.62× (5.53–5.71) | 6.26× (6.05–6.47) | 5.64× (5.46–5.84) | 1.89× (1.86–1.93) | 2.37× (2.30–2.43) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 344 | 18.0 | 1.85× (1.77–1.94) | 3.84× (3.50–4.22) | 4.45× (4.11–4.81) | 4.60× (4.36–4.86) | 4.55× (4.37–4.74) | 8.12× (7.54–8.75) | 7.33× (6.82–7.88) | 2.46× (2.35–2.57) | 3.07× (2.96–3.18) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.042 s | 380 | 28.4 | 1.72× (1.63–1.82) | 2.62× (2.46–2.78) | 3.63× (3.33–3.97) | 3.73× (3.41–4.07) | 3.93× (3.78–4.09) | 9.03× (8.30–9.82) | 8.14× (7.49–8.86) | 2.73× (2.62–2.85) | 3.41× (3.30–3.54) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.21× (3.10–3.33) | 7.38× (7.08–7.69) | 8.04× (7.04–9.18) | 8.44× (7.83–9.09) | 7.57× (7.07–8.11) | 8.22× (7.77–8.68) | 7.61× (7.15–8.10) | 2.40× (2.29–2.52) | 2.77× (2.68–2.87) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.17× (3.06–3.28) | 7.21× (6.87–7.57) | 7.46× (7.15–7.78) | 8.10× (7.92–8.27) | 6.96× (6.82–7.11) | 7.55× (7.35–7.75) | 6.99× (6.77–7.22) | 2.20× (2.15–2.26) | 2.54× (2.50–2.58) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.15× (3.08–3.23) | 5.39× (5.06–5.75) | 5.80× (5.49–6.12) | 6.03× (5.78–6.29) | 5.42× (5.09–5.77) | 4.81× (4.64–4.99) | 4.46× (4.27–4.65) | 1.41× (1.36–1.45) | 1.62× (1.61–1.64) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.64× (3.56–3.71) | 4.53× (4.44–4.63) | 3.71× (3.63–3.79) | 6.35× (6.25–6.46) | 3.10× (3.03–3.18) | 2.79× (2.73–2.85) | 1.14× (1.12–1.16) | 1.18× (1.15–1.21) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.57–0.61) | 2.89× (2.81–2.98) | 5.07× (4.95–5.20) | 3.13× (3.04–3.23) | 5.31× (5.18–5.46) | 2.58× (2.50–2.66) | 2.32× (2.25–2.39) | 0.95× (0.93–0.97) | 0.98× (0.94–1.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.19× (3.14–3.25) | 5.10× (5.00–5.20) | 3.11× (3.07–3.15) | 5.32× (5.25–5.38) | 2.57× (2.53–2.60) | 2.30× (2.27–2.34) | 0.94× (0.91–0.97) | 0.97× (0.95–0.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.93× (2.80–3.06) | 3.04× (2.97–3.11) | 3.84× (3.71–3.98) | 3.98× (3.88–4.08) | 4.37× (4.26–4.49) | 2.68× (2.62–2.74) | 2.23× (2.18–2.29) | 2.16× (2.12–2.20) | 2.97× (2.93–3.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.30–2.43) | 2.62× (2.50–2.74) | 3.21× (3.12–3.30) | 3.28× (3.17–3.39) | 3.54× (3.43–3.66) | 2.08× (2.00–2.17) | 1.73× (1.67–1.80) | 1.68× (1.63–1.72) | 2.30× (2.22–2.39) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.14× (2.09–2.19) | 1.80× (1.72–1.88) | 2.28× (2.22–2.35) | 2.09× (2.01–2.17) | 2.21× (2.15–2.27) | 1.06× (1.02–1.10) | 0.88× (0.86–0.91) | 0.85× (0.83–0.88) | 1.17× (1.13–1.22) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.49–1.52) | 2.90× (2.85–2.95) | 2.63× (2.59–2.66) | 2.68× (2.63–2.73) | 3.10× (3.05–3.16) | 3.42× (3.36–3.48) | 3.38× (3.33–3.44) | 1.34× (1.31–1.37) | 1.50× (1.48–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.41–1.46) | 2.77× (2.72–2.82) | 2.44× (2.40–2.48) | 3.25× (3.18–3.32) | 2.91× (2.85–2.97) | 3.08× (3.02–3.14) | 3.05× (3.00–3.10) | 1.21× (1.18–1.23) | 1.35× (1.33–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.65–1.73) | 2.63× (2.46–2.81) | 2.13× (2.01–2.27) | 2.90× (2.82–2.98) | 2.75× (2.67–2.82) | 2.27× (2.25–2.29) | 2.24× (2.22–2.27) | 0.89× (0.88–0.90) | 0.99× (0.98–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.63–1.66) | 3.29× (3.27–3.31) | 2.75× (2.72–2.78) | 2.87× (2.85–2.90) | 3.36× (3.31–3.42) | 3.97× (3.94–4.00) | 4.16× (4.12–4.19) | 1.56× (1.53–1.59) | 1.84× (1.81–1.86) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.53–1.57) | 3.06× (3.02–3.10) | 2.61× (2.48–2.74) | 3.59× (3.54–3.64) | 3.03× (3.00–3.05) | 3.53× (3.50–3.56) | 3.70× (3.66–3.73) | 1.38× (1.36–1.41) | 1.63× (1.61–1.65) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.75–1.85) | 2.88× (2.79–2.98) | 2.29× (2.04–2.57) | 3.11× (3.06–3.17) | 2.96× (2.72–3.23) | 2.50× (2.47–2.53) | 2.62× (2.59–2.65) | 0.98× (0.96–1.00) | 1.16× (1.13–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.17× (3.11–3.22) | 4.15× (4.06–4.24) | 3.29× (3.24–3.34) | 7.13× (6.98–7.29) | 2.71× (2.66–2.76) | 2.50× (2.45–2.54) | 1.16× (1.13–1.18) | 1.12× (1.08–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.55–0.61) | 2.35× (2.21–2.49) | 4.02× (3.79–4.27) | 2.55× (2.43–2.68) | 5.34× (5.05–5.66) | 2.02× (1.92–2.13) | 1.86× (1.77–1.96) | 0.86× (0.81–0.91) | 0.84× (0.79–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.59) | 2.62× (2.54–2.69) | 4.09× (4.03–4.16) | 2.62× (2.58–2.67) | 5.47× (5.35–5.59) | 2.08× (2.04–2.12) | 1.92× (1.88–1.95) | 0.89× (0.87–0.91) | 0.86× (0.83–0.90) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.50× (2.46–2.54) | 4.75× (4.50–5.01) | 5.19× (5.04–5.35) | 5.36× (5.21–5.52) | 5.47× (5.38–5.56) | 6.08× (5.88–6.29) | 5.49× (5.31–5.67) | 1.86× (1.82–1.90) | 2.26× (2.21–2.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.83–1.90) | 3.66× (3.45–3.88) | 4.00× (3.79–4.23) | 4.39× (4.17–4.63) | 3.98× (3.87–4.09) | 4.34× (4.08–4.62) | 3.92× (3.68–4.17) | 1.33× (1.30–1.36) | 1.61× (1.58–1.65) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.82× (1.75–1.90) | 2.85× (2.67–3.05) | 3.18× (2.95–3.43) | 3.29× (3.16–3.43) | 3.09× (2.96–3.23) | 2.74× (2.54–2.94) | 2.47× (2.30–2.66) | 0.84× (0.81–0.87) | 1.02× (0.99–1.05) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.81× (0.81–0.82) | 11.43× (11.39–11.46) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.35) | 0.52× (0.46–0.59) | 0.72× (0.70–0.74) | 0.60× (0.59–0.62) | 5.67× (5.52–5.83) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.37× (0.35–0.38) | 0.77× (0.70–0.84) | 0.66× (0.64–0.67) | 0.58× (0.56–0.60) | 3.81× (3.70–3.93) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.93) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.92× (0.92–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.59) | 2.24× (2.22–2.25) | 0.88× (0.87–0.89) | 10.54× (10.48–10.60) | 0.87× (0.86–0.88) | 0.91× (0.90–0.91) | 0.99× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.73) | 0.74× (0.67–0.82) | 1.71× (1.69–1.74) | 0.86× (0.85–0.87) | 6.19× (6.10–6.29) | 0.51× (0.50–0.52) | 0.53× (0.52–0.54) | 0.58× (0.57–0.59) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.67–0.71) | 0.75× (0.73–0.77) | 1.26× (1.22–1.31) | 0.77× (0.74–0.80) | 3.70× (3.58–3.83) | 0.29× (0.28–0.30) | 0.31× (0.30–0.32) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.13× (5.12–5.14) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.49–0.52) | 0.39× (0.36–0.42) | 0.90× (0.88–0.93) | 0.69× (0.65–0.74) | 3.11× (3.03–3.19) | 0.20× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.66× (0.65–0.67) | 0.46× (0.46–0.47) | 0.88× (0.87–0.89) | 0.82× (0.80–0.84) | 2.57× (2.54–2.60) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.25–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.82–0.83) | 5.17× (5.15–5.19) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.48× (0.47–0.49) | 0.37× (0.34–0.40) | 0.85× (0.83–0.86) | 0.70× (0.68–0.73) | 2.91× (2.86–2.95) | 0.18× (0.18–0.18) | 0.19× (0.19–0.20) | 0.29× (0.29–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.62) | 0.49× (0.46–0.52) | 0.79× (0.78–0.80) | 0.80× (0.78–0.82) | 2.28× (2.25–2.31) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.24× (0.24–0.24) | 1.28× (1.28–1.28) | 0.92× (0.92–0.92) | 6.39× (6.38–6.40) | 0.42× (0.42–0.42) | 0.45× (0.45–0.46) | 1.09× (1.08–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.86× (1.85–1.87) | 0.90× (0.89–0.90) | 6.16× (6.15–6.17) | 0.40× (0.40–0.41) | 0.43× (0.43–0.44) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.86× (1.86–1.87) | 0.90× (0.89–0.90) | 6.16× (6.14–6.18) | 0.40× (0.40–0.41) | 0.43× (0.43–0.44) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.73× (0.73–0.74) | 7.04× (7.02–7.06) | 0.43× (0.43–0.43) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.52) | 0.48× (0.44–0.51) | 1.11× (1.07–1.16) | 0.76× (0.72–0.80) | 3.72× (3.58–3.87) | 0.23× (0.22–0.24) | 0.24× (0.23–0.25) | 0.36× (0.35–0.38) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.51) | 0.47× (0.44–0.49) | 0.89× (0.86–0.91) | 0.74× (0.72–0.76) | 2.28× (2.23–2.34) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 451 | 2.23 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 765 | 2.44 | 1.09× (1.05–1.13) | 85% | 1.06× (1.01–1.12) | 1.07× (1.03–1.12) |
| 4: all 4 CPUs, sharing SMT siblings | 973 | 3.86 | 1.71× (1.65–1.77) | 54% | 1.25× (1.18–1.32) | 1.68× (1.64–1.72) |

**Best:** mibz2 at 4 threads (973 MB/s); lbzip2 at 4 threads (193 MB/s); pbz2 at 4 threads (291 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.97, lbzip2 1t 0.09, lbzip2 2t 0.37, lbzip2 4t 0.58, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 11%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.65 | 0.02 | 0.09 | 0.216 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3243 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m13s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.0% |
| MTF + RLE2 | 1.61 | 17.7% |
| T-vector build | 1.59 | 17.5% |
| walk (the one each build uses) | 4.72 | 52.1% |
| of which: segment assembly | 0.24 | 2.7% |
| RLE1 | 0.16 | 1.7% |
| CRC | 0.26 | 2.9% |
| **total** | 9.07 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.490 | 1.345 | (in its total) | 2.74× (2.73–2.74) |  |
| walk | 1.317 | 2.796 | (in its total) | 2.13× (2.10–2.15) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.072 | 0.079 | (in its total) | 1.11× (1.08–1.15) |  |
| inverse BWT, total | 1.881 | 4.218 | 3.561 | 2.25× (2.23–2.26) | 1.89× (1.86–1.91) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h08m ± 8m49s |
| 4 threads | 31m39s ± 4m29s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m28s ± 3m18s |
| the scanner alone (its serial part) | 8m26s ± 26.3s |
| the workers alone, over 4 | 23m28s ± 3m18s |

At 4 threads the workers bound it. Per byte: the scanner 4.9 ns a byte of bz2, the workers 3.08 ns a byte of output at 4 threads (CPU, summed over them), 1.98 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3242.9 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

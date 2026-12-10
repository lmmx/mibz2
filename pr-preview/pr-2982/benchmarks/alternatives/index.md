# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2982/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`1497fb0`](<https://github.com/lmmx/mibz2/commit/1497fb042606bc62ad2580fcf16b6cc0680762ae>) (2026-12-09).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/48294736048>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.473 s | 443 | 6.3 | 3.35× (3.32–3.39) | 7.87× (7.61–8.13) | 8.10× (7.95–8.24) | 9.11× (9.00–9.22) | 7.99× (7.90–8.08) | 8.37× (8.31–8.43) | 7.92× (7.81–8.04) | 2.49× (2.46–2.51) | 2.78× (2.75–2.81) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.270 s | 776 | 7.0 | 3.29× (3.19–3.40) | 7.06× (6.83–7.29) | 7.83× (7.60–8.08) | 8.45× (8.12–8.80) | 7.27× (7.06–7.50) | 14.35× (13.85–14.88) | 13.59× (13.12–14.07) | 4.26× (4.12–4.41) | 4.77× (4.61–4.94) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.221 s | 948 | 10.9 | 3.42× (3.34–3.49) | 5.18× (5.04–5.33) | 6.37× (6.19–6.56) | 6.37× (6.20–6.55) | 6.17× (5.96–6.39) | 17.88× (17.67–18.09) | 16.92× (16.61–17.23) | 5.31× (5.24–5.38) | 5.94× (5.86–6.02) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,081 | 2.9 | 0.72× (0.71–0.74) | 4.06× (3.86–4.26) | 5.54× (5.37–5.70) | 4.48× (4.40–4.55) | 7.47× (7.32–7.63) | 3.33× (3.29–3.37) | 3.33× (3.29–3.38) | 1.18× (1.15–1.21) | 2.23× (2.20–2.26) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 920 | 3.5 | 0.57× (0.56–0.58) | 2.87× (2.78–2.97) | 5.90× (5.72–6.09) | 3.76× (3.70–3.83) | 6.18× (6.05–6.31) | 2.81× (2.76–2.86) | 2.81× (2.76–2.86) | 0.99× (0.96–1.02) | 1.88× (1.85–1.91) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 903 | 3.4 | 0.57× (0.56–0.58) | 2.89× (2.73–3.05) | 5.75× (5.62–5.89) | 3.73× (3.67–3.78) | 6.18× (6.05–6.31) | 2.77× (2.73–2.81) | 2.77× (2.73–2.81) | 0.98× (0.95–1.01) | 1.85× (1.82–1.88) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 660 | 4.5 | 3.11× (3.08–3.14) | 3.43× (3.40–3.46) | 4.20× (4.08–4.31) | 4.73× (4.67–4.80) | 5.06× (5.02–5.11) | 3.23× (3.15–3.32) | 2.60× (2.58–2.63) | 2.39× (2.38–2.40) | 3.41× (3.39–3.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 905 | 6.0 | 2.32× (2.13–2.53) | 2.86× (2.57–3.18) | 4.24× (3.90–4.62) | 3.63× (3.36–3.92) | 5.16× (4.77–5.59) | 4.31× (3.95–4.70) | 3.47× (3.19–3.77) | 3.19× (2.93–3.47) | 4.55× (4.18–4.95) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 869 | 11.6 | 2.10× (2.01–2.19) | 1.91× (1.79–2.03) | 3.14× (2.97–3.31) | 2.44× (2.31–2.58) | 4.45× (4.24–4.68) | 4.16× (3.90–4.43) | 3.35× (3.19–3.52) | 3.08× (2.93–3.23) | 4.39× (4.18–4.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.130 s | 61 | 46.0 | 1.51× (1.50–1.53) | 2.85× (2.82–2.88) | 2.56× (2.53–2.59) | 2.64× (2.62–2.66) | 3.00× (2.97–3.04) | 3.29× (3.25–3.32) | 3.35× (3.33–3.37) | 1.38× (1.36–1.39) | 1.56× (1.54–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.078 s | 102 | 50.8 | 1.44× (1.40–1.48) | 2.81× (2.70–2.94) | 2.52× (2.46–2.57) | 3.37× (3.27–3.48) | 3.15× (3.09–3.20) | 5.46× (5.31–5.61) | 5.56× (5.41–5.71) | 2.29× (2.22–2.36) | 2.58× (2.52–2.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.062 s | 128 | 65.7 | 1.55× (1.50–1.60) | 2.46× (2.41–2.51) | 2.42× (2.31–2.53) | 3.07× (2.94–3.20) | 3.30× (3.21–3.40) | 6.86× (6.66–7.06) | 6.99× (6.82–7.16) | 2.88× (2.82–2.94) | 3.25× (3.17–3.33) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.139 s | 69 | 41.0 | 1.68× (1.66–1.71) | 3.29× (3.26–3.33) | 2.83× (2.79–2.88) | 3.03× (2.99–3.06) | 3.49× (3.37–3.61) | 4.05× (4.01–4.10) | 4.36× (4.31–4.40) | 1.67× (1.65–1.70) | 1.96× (1.94–1.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.083 s | 115 | 46.4 | 1.54× (1.50–1.57) | 3.11× (3.00–3.22) | 2.79× (2.68–2.91) | 4.01× (3.88–4.14) | 3.43× (3.34–3.51) | 6.78× (6.61–6.95) | 7.29× (7.09–7.48) | 2.80× (2.71–2.88) | 3.27× (3.19–3.36) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.069 s | 140 | 62.6 | 1.66× (1.57–1.75) | 2.57× (2.44–2.72) | 2.53× (2.37–2.70) | 3.52× (3.33–3.72) | 3.30× (3.09–3.52) | 8.08× (7.62–8.57) | 8.69× (8.19–9.23) | 3.34× (3.12–3.57) | 3.91× (3.68–4.14) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 851 | 3.9 | 0.81× (0.80–0.82) | 3.51× (3.46–3.55) | 5.05× (4.98–5.12) | 4.00× (3.96–4.05) | 8.45× (8.32–8.58) | 2.97× (2.93–3.01) | 3.02× (2.97–3.06) | 1.20× (1.18–1.22) | 2.63× (2.59–2.66) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 664 | 5.0 | 0.55× (0.54–0.56) | 2.73× (2.69–2.77) | 5.02× (4.81–5.23) | 3.13× (3.08–3.17) | 6.58× (6.49–6.67) | 2.30× (2.27–2.34) | 2.34× (2.31–2.37) | 0.93× (0.92–0.94) | 2.04× (2.01–2.07) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 649 | 5.0 | 0.55× (0.53–0.56) | 2.69× (2.63–2.74) | 4.72× (4.52–4.94) | 3.08× (3.02–3.14) | 6.45× (6.32–6.59) | 2.26× (2.21–2.31) | 2.30× (2.25–2.34) | 0.91× (0.90–0.93) | 2.00× (1.96–2.04) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.063 s | 253 | 11.3 | 2.33× (2.31–2.35) | 4.74× (4.69–4.78) | 5.21× (5.15–5.28) | 5.55× (5.50–5.60) | 5.66× (5.62–5.70) | 5.53× (5.47–5.60) | 5.41× (5.36–5.46) | 1.92× (1.87–1.96) | 2.13× (2.09–2.17) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.047 s | 341 | 15.6 | 1.74× (1.68–1.81) | 3.64× (3.46–3.82) | 4.21× (4.04–4.38) | 4.70× (4.53–4.87) | 4.70× (4.55–4.85) | 7.35× (7.10–7.61) | 7.19× (6.96–7.43) | 2.55× (2.43–2.67) | 2.83× (2.73–2.95) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.042 s | 378 | 24.5 | 1.67× (1.56–1.80) | 2.71× (2.55–2.89) | 3.47× (3.22–3.74) | 3.94× (3.65–4.25) | 4.13× (3.83–4.46) | 8.16× (7.66–8.69) | 7.98× (7.52–8.47) | 2.83× (2.64–3.03) | 3.15× (2.97–3.34) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.34× (3.31–3.38) | 7.83× (7.58–8.09) | 8.05× (7.91–8.19) | 9.07× (8.96–9.18) | 7.95× (7.86–8.05) | 8.34× (8.28–8.39) | 7.89× (7.78–8.01) | 2.48× (2.45–2.51) | 2.76× (2.73–2.79) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.17× (3.10–3.24) | 7.17× (7.04–7.29) | 7.44× (7.27–7.62) | 8.71× (8.52–8.90) | 7.20× (7.08–7.32) | 7.52× (7.38–7.66) | 7.11× (6.93–7.30) | 2.24× (2.19–2.29) | 2.49× (2.43–2.55) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.28× (3.22–3.35) | 5.48× (5.35–5.62) | 6.01× (5.79–6.23) | 6.69× (6.50–6.90) | 5.78× (5.59–5.98) | 4.85× (4.75–4.96) | 4.59× (4.50–4.68) | 1.44× (1.41–1.47) | 1.61× (1.58–1.64) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.75× (0.74–0.76) | 3.60× (3.55–3.64) | 4.80× (4.74–4.87) | 4.10× (4.05–4.15) | 6.78× (6.68–6.87) | 3.09× (3.06–3.13) | 3.10× (3.06–3.14) | 1.16× (1.13–1.19) | 2.03× (2.00–2.05) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.61× (0.60–0.62) | 2.84× (2.79–2.89) | 5.01× (4.94–5.09) | 3.41× (3.35–3.46) | 5.50× (5.38–5.61) | 2.54× (2.50–2.59) | 2.54× (2.50–2.59) | 0.96× (0.93–0.98) | 1.67× (1.64–1.69) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.59× (0.58–0.60) | 3.12× (3.08–3.17) | 5.04× (4.94–5.14) | 3.42× (3.37–3.47) | 5.60× (5.48–5.71) | 2.56× (2.52–2.59) | 2.56× (2.53–2.60) | 0.96× (0.93–0.99) | 1.68× (1.66–1.70) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.97× (2.94–3.00) | 3.23× (3.21–3.26) | 3.83× (3.81–3.85) | 4.48× (4.43–4.54) | 4.80× (4.76–4.83) | 3.08× (3.00–3.16) | 2.50× (2.48–2.52) | 2.30× (2.29–2.31) | 3.00× (2.98–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.43× (2.36–2.50) | 2.68× (2.59–2.78) | 3.52× (3.42–3.62) | 3.54× (3.44–3.64) | 3.76× (3.66–3.86) | 2.32× (2.23–2.42) | 1.88× (1.83–1.93) | 1.73× (1.68–1.78) | 2.26× (2.20–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.25× (2.18–2.33) | 1.89× (1.81–1.97) | 2.42× (2.32–2.52) | 2.30× (2.22–2.39) | 2.30× (2.22–2.38) | 1.22× (1.17–1.28) | 0.99× (0.96–1.03) | 0.91× (0.88–0.95) | 1.19× (1.15–1.23) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.49–1.52) | 2.80× (2.78–2.82) | 2.50× (2.47–2.52) | 2.61× (2.59–2.63) | 2.97× (2.94–3.00) | 3.25× (3.21–3.29) | 3.31× (3.29–3.33) | 1.37× (1.36–1.39) | 1.49× (1.48–1.50) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.42–1.44) | 2.68× (2.66–2.69) | 2.32× (2.31–2.34) | 3.19× (3.17–3.20) | 2.76× (2.73–2.78) | 2.95× (2.92–2.97) | 3.00× (2.98–3.02) | 1.24× (1.23–1.26) | 1.35× (1.34–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.59–1.74) | 2.63× (2.54–2.71) | 2.17× (2.14–2.20) | 3.01× (2.93–3.10) | 2.84× (2.77–2.92) | 2.28× (2.24–2.32) | 2.32× (2.30–2.35) | 0.96× (0.95–0.98) | 1.05× (1.03–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.67× (1.65–1.69) | 3.24× (3.22–3.27) | 2.78× (2.74–2.82) | 3.00× (2.97–3.03) | 3.45× (3.34–3.57) | 4.01× (3.97–4.05) | 4.31× (4.27–4.35) | 1.66× (1.64–1.69) | 1.91× (1.89–1.93) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.53–1.55) | 3.09× (3.02–3.16) | 2.59× (2.52–2.65) | 3.68× (3.63–3.74) | 3.05× (3.03–3.08) | 3.57× (3.54–3.59) | 3.83× (3.80–3.86) | 1.48× (1.46–1.50) | 1.70× (1.69–1.72) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.84× (1.77–1.91) | 2.89× (2.82–2.97) | 2.28× (2.21–2.35) | 3.34× (3.28–3.40) | 3.04× (2.89–3.21) | 2.64× (2.60–2.69) | 2.84× (2.79–2.89) | 1.10× (1.07–1.12) | 1.26× (1.24–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.84) | 3.07× (3.04–3.10) | 4.26× (4.22–4.30) | 3.55× (3.52–3.58) | 7.32× (7.21–7.43) | 2.67× (2.64–2.70) | 2.71× (2.68–2.74) | 1.17× (1.15–1.18) | 1.71× (1.69–1.73) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.59–0.60) | 2.31× (2.29–2.33) | 4.01× (3.98–4.04) | 2.78× (2.75–2.82) | 5.61× (5.55–5.67) | 2.03× (2.01–2.06) | 2.06× (2.04–2.08) | 0.89× (0.88–0.90) | 1.30× (1.29–1.32) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.51× (2.46–2.56) | 3.97× (3.89–4.05) | 2.81× (2.75–2.87) | 5.64× (5.52–5.77) | 2.04× (2.00–2.09) | 2.07× (2.03–2.12) | 0.89× (0.88–0.91) | 1.31× (1.28–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.27–2.30) | 4.51× (4.46–4.57) | 5.01× (4.95–5.06) | 5.41× (5.36–5.45) | 5.51× (5.47–5.55) | 5.38× (5.32–5.45) | 5.27× (5.22–5.31) | 1.89× (1.84–1.93) | 2.06× (2.04–2.07) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.76× (1.74–1.78) | 3.49× (3.38–3.60) | 3.85× (3.77–3.92) | 4.54× (4.47–4.62) | 4.09× (4.03–4.15) | 3.92× (3.87–3.97) | 3.83× (3.80–3.87) | 1.37× (1.33–1.41) | 1.50× (1.49–1.51) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.82× (1.77–1.86) | 2.86× (2.72–3.00) | 3.09× (2.97–3.22) | 3.48× (3.37–3.60) | 3.28× (3.14–3.44) | 2.49× (2.43–2.54) | 2.43× (2.39–2.47) | 0.87× (0.85–0.90) | 0.95× (0.93–0.97) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.31× (0.30–0.33) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.42× (11.39–11.45) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.43–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.35× (0.34–0.37) | 0.48× (0.43–0.55) | 0.73× (0.69–0.76) | 0.61× (0.59–0.63) | 5.79× (5.56–6.03) | 0.14× (0.13–0.15) | 0.15× (0.14–0.16) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.35× (0.33–0.37) | 0.49× (0.42–0.57) | 0.62× (0.58–0.66) | 0.54× (0.51–0.58) | 3.63× (3.42–3.86) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.06–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.18× (0.17–0.18) | 0.92× (0.92–0.93) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.95–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.81–4.85) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.88× (0.87–0.89) | 10.54× (10.49–10.58) | 0.86× (0.86–0.87) | 0.90× (0.90–0.91) | 0.98× (0.97–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.68–0.73) | 0.69× (0.63–0.75) | 1.67× (1.61–1.73) | 0.84× (0.81–0.87) | 6.06× (5.85–6.27) | 0.49× (0.48–0.51) | 0.52× (0.50–0.54) | 0.56× (0.54–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.65–0.72) | 0.78× (0.70–0.86) | 1.25× (1.20–1.30) | 0.77× (0.73–0.80) | 3.68× (3.53–3.84) | 0.29× (0.28–0.30) | 0.30× (0.29–0.32) | 0.33× (0.32–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.72–0.74) | 5.14× (5.12–5.16) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.49× (0.48–0.51) | 0.37× (0.34–0.40) | 0.89× (0.87–0.92) | 0.72× (0.69–0.74) | 3.09× (3.00–3.19) | 0.20× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.64–0.67) | 0.46× (0.45–0.47) | 0.87× (0.85–0.89) | 0.81× (0.77–0.85) | 2.53× (2.46–2.60) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.18× (5.17–5.19) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.46× (0.45–0.48) | 0.36× (0.33–0.39) | 0.83× (0.81–0.85) | 0.71× (0.68–0.74) | 2.85× (2.78–2.92) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.28–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.59–0.62) | 0.46× (0.45–0.48) | 0.81× (0.80–0.82) | 0.82× (0.80–0.85) | 2.34× (2.32–2.36) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.28× (1.28–1.28) | 0.92× (0.92–0.92) | 6.39× (6.39–6.40) | 0.42× (0.42–0.43) | 0.44× (0.43–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.90–0.90) | 6.17× (6.15–6.19) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.14–6.17) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.74× (0.73–0.74) | 7.05× (7.01–7.08) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.52) | 0.45× (0.40–0.49) | 1.11× (1.07–1.17) | 0.79× (0.76–0.82) | 3.73× (3.56–3.91) | 0.23× (0.22–0.24) | 0.24× (0.23–0.25) | 0.36× (0.35–0.38) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 59 MB | 0.49× (0.47–0.51) | 0.46× (0.43–0.50) | 0.89× (0.85–0.92) | 0.72× (0.68–0.77) | 2.27× (2.18–2.37) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 443 | 2.27 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 776 | 2.50 | 1.11× (1.09–1.13) | 86% | 1.02× (0.99–1.04) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 948 | 3.91 | 1.72× (1.69–1.75) | 53% | 1.20× (1.17–1.24) | 1.69× (1.66–1.72) |

**Best:** mibz2 at 4 threads (948 MB/s); lbzip2 at 4 threads (184 MB/s); pbz2 at 4 threads (276 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.74, mibz2 4t 1.00, lbzip2 1t 0.06, lbzip2 2t 0.25, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 11%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.65 | 0.02 | 0.09 | 0.221 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2780 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m10s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.6% |
| MTF + RLE2 | 1.53 | 18.8% |
| T-vector build | 1.47 | 18.0% |
| walk (the one each build uses) | 4.10 | 50.3% |
| of which: segment assembly | 0.17 | 2.0% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.25 | 3.1% |
| **total** | 8.16 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.505 | 1.374 | (in its total) | 2.72× (2.71–2.73) |  |
| walk | 1.388 | 2.685 | (in its total) | 1.93× (1.92–1.95) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.057 | 0.055 | (in its total) | 0.97× (0.92–1.03) |  |
| inverse BWT, total | 1.951 | 4.117 | 2.469 | 2.11× (2.09–2.12) | 1.27× (1.26–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h08m ± 8m24s |
| 4 threads | 32m16s ± 4m33s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m32s ± 3m21s |
| the scanner alone (its serial part) | 9m01s ± 26.3s |
| the workers alone, over 4 | 23m32s ± 3m21s |

At 4 threads the workers bound it. Per byte: the scanner 5.2 ns a byte of bz2, the workers 3.08 ns a byte of output at 4 threads (CPU, summed over them), 1.96 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2779.9 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

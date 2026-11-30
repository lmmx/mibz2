# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1807/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`4c676a5`](<https://github.com/lmmx/mibz2/commit/4c676a5dd64a9c133431213c0616ec23d30068cd>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46426293782>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.364 s | 576 | 6.6 | 3.72× (3.71–3.73) | 8.59× (8.53–8.64) | 9.11× (9.08–9.15) | 10.10× (10.04–10.16) | 9.09× (9.04–9.15) | 9.55× (9.50–9.60) | 9.26× (9.21–9.31) | 2.93× (2.92–2.94) | 2.60× (2.58–2.62) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.223 s | 939 | 7.9 | 3.31× (3.27–3.35) | 7.23× (7.08–7.37) | 8.92× (8.77–9.08) | 8.71× (8.62–8.80) | 7.84× (7.76–7.93) | 15.53× (15.39–15.67) | 15.06× (14.88–15.23) | 4.76× (4.71–4.82) | 4.22× (4.18–4.27) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.182 s | 1,152 | 12.6 | 3.47× (3.43–3.52) | 6.41× (6.35–6.47) | 7.57× (7.48–7.66) | 7.49× (7.42–7.56) | 7.29× (7.24–7.34) | 19.11× (18.91–19.32) | 18.53× (18.32–18.74) | 5.86× (5.81–5.92) | 5.20× (5.14–5.26) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,384 | 3.1 | 0.72× (0.70–0.73) | 3.59× (3.42–3.77) | 5.03× (4.91–5.16) | 4.22× (4.13–4.31) | 7.27× (7.12–7.41) | 3.20× (3.14–3.27) | 3.25× (3.18–3.31) | 1.26× (1.24–1.28) | 1.43× (1.39–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,159 | 3.7 | 0.53× (0.52–0.54) | 2.95× (2.88–3.02) | 5.94× (5.79–6.10) | 3.54× (3.46–3.63) | 6.02× (5.91–6.13) | 2.67× (2.61–2.73) | 2.71× (2.66–2.76) | 1.05× (1.03–1.07) | 1.19× (1.16–1.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,153 | 3.7 | 0.53× (0.52–0.54) | 2.95× (2.89–3.00) | 5.76× (5.57–5.95) | 3.55× (3.49–3.61) | 5.98× (5.91–6.06) | 2.67× (2.63–2.71) | 2.70× (2.66–2.74) | 1.05× (1.03–1.06) | 1.19× (1.16–1.21) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 684 | 5.9 | 2.81× (2.78–2.84) | 3.56× (3.53–3.59) | 4.32× (4.29–4.35) | 4.66× (4.61–4.70) | 5.11× (5.07–5.16) | 3.44× (3.41–3.47) | 3.19× (3.16–3.22) | 2.14× (2.11–2.16) | 2.27× (2.16–2.39) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,032 | 7.3 | 2.34× (2.23–2.47) | 3.25× (3.10–3.41) | 4.65× (4.42–4.89) | 4.04× (3.85–4.25) | 5.37× (5.12–5.63) | 5.13× (4.90–5.37) | 4.76× (4.54–4.98) | 3.19× (3.02–3.36) | 3.39× (3.14–3.66) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,083 | 12.8 | 2.10× (2.05–2.15) | 2.32× (2.25–2.39) | 3.35× (3.15–3.57) | 2.68× (2.60–2.77) | 4.75× (4.63–4.88) | 5.39× (5.27–5.52) | 5.00× (4.90–5.10) | 3.35× (3.25–3.46) | 3.56× (3.34–3.81) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.105 s | 76 | 50.5 | 1.50× (1.49–1.50) | 3.30× (3.27–3.32) | 3.02× (2.99–3.05) | 3.07× (3.06–3.09) | 3.38× (3.36–3.39) | 3.74× (3.73–3.75) | 3.81× (3.79–3.83) | 1.37× (1.36–1.37) | 1.36× (1.35–1.36) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 54.6 | 1.51× (1.39–1.65) | 3.19× (3.08–3.29) | 3.14× (3.06–3.23) | 3.84× (3.73–3.96) | 3.55× (3.45–3.64) | 6.32× (6.15–6.49) | 6.44× (6.29–6.60) | 2.31× (2.24–2.37) | 2.29× (2.23–2.36) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 162 | 73.0 | 1.61× (1.56–1.66) | 3.12× (3.04–3.20) | 2.98× (2.92–3.05) | 3.68× (3.58–3.77) | 3.68× (3.60–3.77) | 7.88× (7.69–8.07) | 8.04× (7.83–8.24) | 2.88× (2.82–2.94) | 2.86× (2.79–2.93) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.117 s | 82 | 46.9 | 1.54× (1.53–1.55) | 3.66× (3.64–3.67) | 3.13× (3.11–3.15) | 3.24× (3.23–3.25) | 3.59× (3.58–3.61) | 4.42× (4.40–4.44) | 4.67× (4.65–4.69) | 1.58× (1.58–1.59) | 1.65× (1.64–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 50.8 | 1.46× (1.41–1.50) | 3.45× (3.32–3.58) | 3.16× (3.07–3.25) | 4.26× (4.13–4.38) | 3.67× (3.57–3.78) | 7.58× (7.38–7.79) | 8.01× (7.78–8.24) | 2.72× (2.64–2.80) | 2.83× (2.75–2.92) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 176 | 71.8 | 1.63× (1.59–1.68) | 3.36× (3.22–3.50) | 3.04× (2.94–3.14) | 4.12× (4.02–4.22) | 3.65× (3.56–3.75) | 9.36× (9.12–9.61) | 9.88× (9.63–10.14) | 3.35× (3.28–3.43) | 3.50× (3.41–3.59) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,117 | 4.0 | 0.82× (0.80–0.85) | 3.40× (3.34–3.46) | 4.68× (4.59–4.77) | 3.80× (3.75–3.85) | 8.33× (8.21–8.44) | 2.93× (2.89–2.98) | 2.98× (2.94–3.02) | 1.25× (1.22–1.28) | 1.16× (1.14–1.18) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 844 | 5.4 | 0.51× (0.50–0.52) | 2.61× (2.57–2.66) | 5.31× (5.21–5.42) | 2.95× (2.90–3.00) | 6.40× (6.25–6.56) | 2.25× (2.21–2.29) | 2.29× (2.25–2.33) | 0.96× (0.93–0.98) | 0.89× (0.87–0.91) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 813 | 5.4 | 0.51× (0.49–0.52) | 2.56× (2.49–2.64) | 5.11× (4.86–5.38) | 2.93× (2.85–3.02) | 6.29× (6.14–6.44) | 2.20× (2.14–2.27) | 2.24× (2.18–2.30) | 0.94× (0.91–0.97) | 0.87× (0.84–0.90) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 302 | 13.0 | 2.29× (2.29–2.30) | 4.83× (4.81–4.85) | 5.54× (5.48–5.61) | 5.59× (5.56–5.61) | 5.64× (5.62–5.67) | 5.82× (5.80–5.85) | 5.71× (5.64–5.78) | 1.85× (1.84–1.86) | 1.74× (1.73–1.74) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 432 | 16.9 | 1.76× (1.58–1.97) | 3.67× (3.34–4.04) | 4.75× (4.26–5.30) | 4.72× (4.27–5.22) | 4.71× (4.27–5.18) | 7.89× (7.17–8.68) | 7.73× (7.01–8.53) | 2.51× (2.28–2.76) | 2.36× (2.14–2.59) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 495 | 26.2 | 1.81× (1.76–1.85) | 3.22× (3.15–3.28) | 4.23× (4.13–4.33) | 4.44× (4.32–4.56) | 4.62× (4.55–4.69) | 9.55× (9.37–9.75) | 9.36× (9.15–9.58) | 3.03× (2.98–3.09) | 2.85× (2.79–2.91) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.70× (3.69–3.71) | 8.53× (8.48–8.59) | 9.06× (9.03–9.10) | 10.05× (9.99–10.11) | 9.05× (9.00–9.11) | 9.51× (9.46–9.56) | 9.22× (9.17–9.27) | 2.92× (2.91–2.93) | 2.58× (2.56–2.60) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.17× (3.14–3.20) | 7.34× (7.22–7.46) | 8.14× (8.06–8.22) | 8.86× (8.78–8.94) | 7.63× (7.56–7.70) | 7.95× (7.87–8.02) | 7.70× (7.62–7.79) | 2.44× (2.42–2.46) | 2.15× (2.13–2.18) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.23× (3.18–3.27) | 6.57× (6.50–6.64) | 7.06× (7.01–7.11) | 7.69× (7.64–7.75) | 6.85× (6.78–6.91) | 5.01× (4.96–5.07) | 4.86× (4.80–4.92) | 1.54× (1.53–1.55) | 1.36× (1.34–1.37) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.75× (0.73–0.77) | 3.23× (3.15–3.31) | 4.34× (4.25–4.43) | 3.88× (3.79–3.97) | 6.60× (6.46–6.73) | 2.97× (2.91–3.04) | 3.01× (2.95–3.07) | 1.23× (1.21–1.25) | 0.91× (0.89–0.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.59) | 2.69× (2.63–2.76) | 5.19× (5.10–5.29) | 3.24× (3.17–3.30) | 5.42× (5.32–5.51) | 2.45× (2.40–2.50) | 2.48× (2.43–2.53) | 1.01× (0.99–1.03) | 0.75× (0.73–0.76) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.57) | 3.04× (2.96–3.12) | 5.13× (5.04–5.23) | 3.28× (3.22–3.33) | 5.44× (5.37–5.52) | 2.48× (2.44–2.52) | 2.51× (2.47–2.55) | 1.03× (1.01–1.04) | 0.76× (0.75–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.71× (2.68–2.74) | 3.31× (3.28–3.34) | 3.90× (3.86–3.94) | 4.45× (4.40–4.50) | 4.88× (4.83–4.93) | 3.30× (3.27–3.33) | 3.06× (3.03–3.10) | 2.07× (2.05–2.10) | 2.05× (2.03–2.08) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.37× (2.33–2.42) | 2.87× (2.80–2.94) | 3.48× (3.41–3.55) | 3.67× (3.61–3.74) | 4.05× (3.98–4.12) | 2.65× (2.63–2.68) | 2.47× (2.43–2.50) | 1.67× (1.63–1.70) | 1.65× (1.63–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.08–2.19) | 1.98× (1.93–2.04) | 2.44× (2.37–2.52) | 2.40× (2.35–2.46) | 2.53× (2.47–2.60) | 1.51× (1.47–1.54) | 1.40× (1.37–1.43) | 0.95× (0.92–0.97) | 0.94× (0.91–0.96) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.49–1.50) | 3.20× (3.18–3.21) | 2.93× (2.91–2.96) | 3.04× (3.03–3.06) | 3.34× (3.33–3.35) | 3.69× (3.68–3.71) | 3.77× (3.75–3.79) | 1.36× (1.35–1.37) | 1.34× (1.33–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.43–1.44) | 3.12× (3.09–3.15) | 2.85× (2.83–2.87) | 3.62× (3.59–3.64) | 3.17× (3.14–3.19) | 3.42× (3.39–3.44) | 3.49× (3.46–3.51) | 1.26× (1.25–1.27) | 1.24× (1.23–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.69–1.80) | 3.25× (3.16–3.35) | 2.78× (2.69–2.86) | 3.59× (3.49–3.69) | 3.21× (3.12–3.30) | 2.55× (2.48–2.62) | 2.60× (2.53–2.67) | 0.94× (0.91–0.96) | 0.92× (0.90–0.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.53× (1.53–1.54) | 3.56× (3.55–3.58) | 3.06× (3.04–3.07) | 3.20× (3.19–3.22) | 3.55× (3.54–3.57) | 4.37× (4.34–4.39) | 4.61× (4.59–4.63) | 1.57× (1.57–1.58) | 1.58× (1.57–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.46–1.48) | 3.45× (3.42–3.48) | 2.96× (2.94–2.98) | 3.99× (3.95–4.02) | 3.36× (3.34–3.38) | 4.03× (4.00–4.07) | 4.26× (4.23–4.29) | 1.45× (1.44–1.47) | 1.46× (1.45–1.47) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.74–1.80) | 3.51× (3.41–3.62) | 2.69× (2.63–2.75) | 3.77× (3.71–3.85) | 3.23× (3.18–3.28) | 2.88× (2.83–2.92) | 3.04× (2.99–3.08) | 1.04× (1.02–1.05) | 1.04× (1.03–1.06) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.83–0.88) | 2.89× (2.85–2.92) | 4.02× (3.96–4.08) | 3.37× (3.33–3.41) | 7.19× (7.09–7.28) | 2.64× (2.60–2.68) | 2.68× (2.63–2.72) | 1.20× (1.18–1.23) | 0.88× (0.87–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.16× (2.11–2.21) | 4.21× (4.11–4.31) | 2.64× (2.59–2.70) | 5.50× (5.34–5.67) | 2.01× (1.96–2.05) | 2.03× (1.98–2.08) | 0.91× (0.89–0.94) | 0.67× (0.66–0.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.53–0.57) | 2.42× (2.31–2.53) | 4.13× (3.98–4.29) | 2.70× (2.62–2.77) | 5.55× (5.41–5.69) | 2.02× (1.96–2.08) | 2.05× (1.99–2.11) | 0.92× (0.89–0.95) | 0.67× (0.65–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.25× (2.24–2.26) | 4.64× (4.62–4.66) | 5.30× (5.26–5.33) | 5.44× (5.41–5.47) | 5.50× (5.47–5.53) | 5.67× (5.64–5.69) | 5.56× (5.49–5.62) | 1.82× (1.81–1.83) | 1.69× (1.69–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.83× (1.81–1.84) | 3.75× (3.69–3.80) | 4.47× (4.42–4.51) | 4.71× (4.66–4.76) | 4.32× (4.27–4.38) | 4.37× (4.32–4.42) | 4.28× (4.22–4.35) | 1.40× (1.39–1.42) | 1.31× (1.29–1.32) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.92× (1.87–1.96) | 3.27× (3.22–3.32) | 3.68× (3.64–3.73) | 3.96× (3.90–4.02) | 3.70× (3.65–3.74) | 2.81× (2.78–2.84) | 2.76× (2.71–2.81) | 0.90× (0.89–0.91) | 0.84× (0.83–0.85) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.31× (0.29–0.32) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.42× (11.38–11.46) | 0.28× (0.28–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.50× (0.41–0.61) | 0.73× (0.70–0.76) | 0.62× (0.60–0.64) | 5.77× (5.58–5.97) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 79 MB | 0.38× (0.36–0.40) | 0.55× (0.46–0.67) | 0.67× (0.64–0.70) | 0.60× (0.58–0.63) | 3.99× (3.82–4.17) | 0.10× (0.09–0.10) | 0.10× (0.10–0.11) | 0.15× (0.14–0.16) | 0.08× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.85) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.21–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.94) | 0.92× (0.91–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.55× (0.52–0.58) | 2.23× (2.23–2.24) | 0.88× (0.86–0.89) | 10.52× (10.48–10.56) | 0.87× (0.86–0.87) | 0.91× (0.90–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.67× (0.59–0.76) | 1.70× (1.66–1.73) | 0.85× (0.83–0.87) | 6.14× (6.01–6.26) | 0.50× (0.49–0.51) | 0.53× (0.51–0.54) | 0.57× (0.56–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.70–0.71) | 0.78× (0.74–0.81) | 1.26× (1.23–1.29) | 0.78× (0.76–0.80) | 3.74× (3.66–3.82) | 0.30× (0.29–0.30) | 0.31× (0.30–0.32) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.73–0.74) | 5.14× (5.12–5.17) | 0.33× (0.33–0.33) | 0.35× (0.35–0.36) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.38× (0.35–0.42) | 0.89× (0.86–0.91) | 0.70× (0.67–0.73) | 3.06× (2.98–3.14) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.66) | 0.47× (0.45–0.48) | 0.88× (0.85–0.90) | 0.83× (0.80–0.85) | 2.56× (2.49–2.63) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.17× (5.16–5.18) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.47× (0.45–0.49) | 0.37× (0.34–0.40) | 0.83× (0.79–0.87) | 0.69× (0.66–0.73) | 2.84× (2.71–2.97) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.61) | 0.46× (0.43–0.48) | 0.80× (0.78–0.81) | 0.82× (0.79–0.85) | 2.29× (2.26–2.33) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.27) | 1.28× (1.28–1.29) | 0.92× (0.92–0.93) | 6.41× (6.39–6.43) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.10× (1.09–1.11) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.16) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.89× (0.88–0.90) | 6.12× (6.09–6.14) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.52× (1.52–1.52) | 0.73× (0.73–0.73) | 7.02× (7.02–7.03) | 0.43× (0.42–0.43) | 0.45× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.47–0.51) | 0.43× (0.39–0.47) | 1.10× (1.05–1.16) | 0.74× (0.70–0.77) | 3.65× (3.49–3.83) | 0.22× (0.21–0.23) | 0.24× (0.23–0.25) | 0.36× (0.34–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.50) | 0.44× (0.41–0.48) | 0.89× (0.87–0.90) | 0.74× (0.72–0.76) | 2.29× (2.25–2.32) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 576 | 1.74 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 939 | 2.08 | 1.20× (1.19–1.21) | 81% | 1.03× (1.02–1.04) | 1.02× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,152 | 3.31 | 1.90× (1.88–1.91) | 50% | 1.46× (1.44–1.48) | 1.65× (1.64–1.67) |

**Best:** mibz2 at 4 threads (1,152 MB/s); lbzip2 at 4 threads (181 MB/s); pbz2 at 4 threads (334 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.98, lbzip2 1t 0.04, lbzip2 2t 0.21, lbzip2 4t 0.29, pbz2 1t 0.00, pbz2 2t 0.27, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.55 | 0.02 | 0.08 | 0.182 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3800 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.74 | 7.3% |
| MTF + RLE2 | 1.66 | 16.4% |
| T-vector build | 1.52 | 14.9% |
| walk (the one each build uses) | 5.92 | 58.2% |
| of which: segment assembly | 0.30 | 3.0% |
| RLE1 | 0.19 | 1.8% |
| CRC | 0.14 | 1.3% |
| **total** | 10.17 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.376 | 0.945 | (in its total) | 2.51× (2.51–2.52) |  |
| walk | 1.471 | 2.800 | (in its total) | 1.90× (1.90–1.90) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.073 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.928 | 3.815 | 2.008 | 1.98× (1.98–1.98) | 1.04× (1.04–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 52m52s ± 6m28s |
| 4 threads | 26m26s ± 3m43s |
| 4 threads, the sample's overlap gap as a fixed cost | 20m00s ± 2m50s |
| the scanner alone (its serial part) | 6m42s ± 32.2s |
| the workers alone, over 4 | 20m00s ± 2m50s |

At 4 threads the workers bound it. Per byte: the scanner 3.9 ns a byte of bz2, the workers 2.62 ns a byte of output at 4 threads (CPU, summed over them), 1.51 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3800.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

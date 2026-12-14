# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3337/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`31eadd1`](<https://github.com/lmmx/mibz2/commit/31eadd1ab541a9553b5f14b329761875fc0d008e>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49289446537>)

Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.499 s | 420 | 1.9 | 3.22× (3.16–3.28) | 6.94× (6.80–7.08) | 8.10× (7.95–8.26) | 8.19× (8.07–8.32) | 7.53× (7.38–7.69) | 8.42× (8.26–8.58) | 7.58× (7.45–7.71) | 2.34× (2.30–2.37) | 2.36× (2.32–2.39) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.283 s | 740 | 2.1 | 3.32× (3.21–3.44) | 6.44× (6.19–6.70) | 8.54× (8.24–8.84) | 7.74× (7.44–8.05) | 7.05× (6.81–7.30) | 14.70× (14.08–15.34) | 13.23× (12.64–13.84) | 4.08× (3.91–4.26) | 4.12× (3.97–4.26) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.239 s | 876 | 3.5 | 3.67× (3.58–3.76) | 5.13× (4.93–5.35) | 6.77× (6.60–6.94) | 6.03× (5.93–6.12) | 6.04× (5.85–6.24) | 17.39× (16.86–17.95) | 15.66× (15.19–16.14) | 4.83× (4.70–4.95) | 4.87× (4.75–5.00) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,166 | 0.8 | 0.74× (0.71–0.77) | 3.60× (3.42–3.80) | 6.53× (6.23–6.83) | 4.17× (4.00–4.36) | 7.59× (7.33–7.86) | 3.17× (3.05–3.29) | 3.15× (3.02–3.27) | 1.41× (1.32–1.51) | 1.20× (1.16–1.25) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 957 | 0.9 | 0.59× (0.56–0.62) | 2.88× (2.74–3.02) | 6.82× (6.37–7.29) | 3.37× (3.22–3.54) | 6.08× (5.83–6.35) | 2.56× (2.43–2.71) | 2.55× (2.41–2.69) | 1.14× (1.04–1.25) | 0.97× (0.93–1.02) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 920 | 1.0 | 0.57× (0.54–0.61) | 2.84× (2.77–2.91) | 6.53× (6.38–6.68) | 3.32× (3.24–3.41) | 6.04× (5.90–6.18) | 2.52× (2.47–2.57) | 2.51× (2.42–2.59) | 1.12× (1.06–1.19) | 0.96× (0.94–0.98) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.034 s | 583 | 1.4 | 3.28× (3.21–3.34) | 3.63× (3.56–3.70) | 4.85× (4.72–4.99) | 4.53× (4.44–4.62) | 5.23× (5.12–5.33) | 4.16× (4.06–4.26) | 3.24× (3.17–3.32) | 2.30× (2.23–2.36) | 2.45× (2.36–2.53) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 885 | 1.8 | 2.75× (2.57–2.94) | 3.20× (3.09–3.30) | 4.97× (4.80–5.14) | 3.84× (3.69–4.01) | 5.73× (5.51–5.95) | 6.24× (6.06–6.44) | 4.87× (4.70–5.05) | 3.45× (3.31–3.60) | 3.68× (3.48–3.88) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 827 | 3.4 | 2.54× (2.47–2.62) | 2.24× (2.17–2.32) | 3.69× (3.53–3.85) | 2.58× (2.43–2.73) | 4.78× (4.64–4.93) | 5.91× (5.74–6.08) | 4.61× (4.50–4.72) | 3.26× (3.13–3.40) | 3.48× (3.34–3.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.133 s | 60 | 13.5 | 1.53× (1.51–1.56) | 2.82× (2.76–2.87) | 2.58× (2.52–2.65) | 2.57× (2.51–2.64) | 3.01× (2.95–3.08) | 3.40× (3.35–3.45) | 3.30× (3.25–3.36) | 1.47× (1.45–1.49) | 1.47× (1.44–1.49) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.078 s | 103 | 14.4 | 1.56× (1.45–1.69) | 2.79× (2.69–2.90) | 2.67× (2.61–2.73) | 3.42× (3.32–3.51) | 3.26× (3.20–3.33) | 5.84× (5.71–5.96) | 5.66× (5.55–5.78) | 2.52× (2.45–2.60) | 2.52× (2.46–2.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.065 s | 123 | 20.1 | 1.70× (1.64–1.77) | 2.53× (2.45–2.60) | 2.57× (2.43–2.71) | 3.12× (3.02–3.22) | 3.31× (3.20–3.43) | 7.01× (6.74–7.30) | 6.81× (6.59–7.03) | 3.03× (2.89–3.18) | 3.02× (2.90–3.15) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.152 s | 63 | 12.8 | 1.60× (1.57–1.62) | 3.09× (3.04–3.14) | 2.73× (2.66–2.81) | 2.75× (2.70–2.81) | 3.14× (3.08–3.20) | 4.07× (3.98–4.15) | 4.14× (4.06–4.23) | 1.65× (1.62–1.68) | 1.70× (1.67–1.73) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.088 s | 109 | 14.0 | 1.51× (1.40–1.63) | 2.91× (2.68–3.15) | 2.68× (2.51–2.87) | 3.76× (3.49–4.04) | 3.22× (3.00–3.45) | 6.82× (6.34–7.34) | 6.95× (6.47–7.46) | 2.76× (2.57–2.97) | 2.85× (2.64–3.07) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.075 s | 128 | 20.3 | 1.87× (1.83–1.90) | 2.73× (2.65–2.80) | 2.61× (2.55–2.67) | 3.56× (3.47–3.66) | 3.30× (3.23–3.38) | 8.26× (8.14–8.39) | 8.42× (8.22–8.62) | 3.34× (3.26–3.42) | 3.45× (3.37–3.53) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 881 | 1.0 | 0.80× (0.77–0.83) | 3.65× (3.54–3.77) | 6.17× (5.92–6.43) | 3.74× (3.61–3.87) | 8.78× (8.48–9.10) | 2.86× (2.76–2.97) | 2.86× (2.76–2.97) | 1.29× (1.24–1.33) | 1.84× (1.78–1.90) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 694 | 1.4 | 0.58× (0.54–0.63) | 2.85× (2.74–2.96) | 5.59× (5.36–5.83) | 3.00× (2.86–3.15) | 6.94× (6.70–7.18) | 2.23× (2.16–2.31) | 2.23× (2.17–2.30) | 1.00× (0.95–1.06) | 1.43× (1.38–1.49) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 676 | 1.4 | 0.58× (0.53–0.63) | 2.76× (2.66–2.87) | 5.49× (5.21–5.79) | 2.85× (2.73–2.97) | 6.76× (6.47–7.06) | 2.16× (2.07–2.25) | 2.16× (2.07–2.25) | 0.97× (0.93–1.01) | 1.39× (1.33–1.44) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.068 s | 233 | 3.5 | 2.24× (2.20–2.27) | 4.20× (4.12–4.29) | 5.05× (4.94–5.16) | 5.00× (4.94–5.06) | 5.21× (5.10–5.32) | 5.39× (5.29–5.49) | 5.02× (4.91–5.14) | 1.72× (1.69–1.75) | 1.78× (1.73–1.84) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.049 s | 325 | 4.5 | 1.76× (1.58–1.95) | 3.34× (2.92–3.82) | 4.30× (3.98–4.63) | 4.44× (4.16–4.74) | 4.56× (4.22–4.94) | 7.34× (6.84–7.87) | 6.84× (6.32–7.39) | 2.34× (2.18–2.51) | 2.43× (2.26–2.60) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.043 s | 374 | 7.3 | 1.99× (1.93–2.04) | 2.80× (2.71–2.90) | 3.97× (3.78–4.17) | 4.10× (3.84–4.38) | 4.32× (4.21–4.43) | 8.61× (8.40–8.82) | 8.02× (7.76–8.29) | 2.74× (2.69–2.80) | 2.85× (2.71–2.99) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.21× (3.15–3.27) | 6.91× (6.77–7.05) | 8.07× (7.91–8.22) | 8.17× (8.04–8.30) | 7.51× (7.36–7.66) | 8.39× (8.23–8.56) | 7.56× (7.43–7.69) | 2.33× (2.29–2.37) | 2.34× (2.31–2.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.14× (3.09–3.18) | 6.62× (6.52–6.72) | 8.02× (7.88–8.17) | 8.04× (7.95–8.13) | 7.01× (6.90–7.12) | 7.70× (7.56–7.85) | 6.94× (6.81–7.06) | 2.14× (2.10–2.18) | 2.15× (2.12–2.18) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.50× (3.42–3.57) | 5.35× (5.19–5.52) | 6.41× (6.28–6.55) | 6.29× (6.11–6.48) | 5.66× (5.48–5.85) | 4.64× (4.54–4.74) | 4.18× (4.07–4.29) | 1.29× (1.26–1.32) | 1.29× (1.27–1.32) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.76× (0.73–0.79) | 3.23× (3.14–3.32) | 5.87× (5.63–6.11) | 3.90× (3.74–4.08) | 7.02× (6.78–7.26) | 2.98× (2.86–3.09) | 2.96× (2.85–3.08) | 1.38× (1.29–1.47) | 1.12× (1.08–1.16) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.62× (0.59–0.65) | 2.57× (2.46–2.67) | 5.95× (5.64–6.28) | 3.12× (2.99–3.26) | 5.54× (5.33–5.77) | 2.37× (2.25–2.49) | 2.36× (2.24–2.49) | 1.10× (1.01–1.19) | 0.89× (0.85–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.59× (0.56–0.62) | 2.92× (2.85–2.99) | 5.87× (5.74–6.01) | 3.12× (3.03–3.20) | 5.55× (5.42–5.69) | 2.36× (2.31–2.41) | 2.35× (2.28–2.43) | 1.10× (1.04–1.16) | 0.89× (0.86–0.91) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.17× (3.10–3.23) | 3.30× (3.23–3.37) | 4.60× (4.49–4.71) | 4.36× (4.27–4.45) | 5.03× (4.92–5.14) | 4.01× (3.91–4.11) | 3.14× (3.06–3.21) | 2.24× (2.17–2.30) | 2.28× (2.22–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.73× (2.63–2.83) | 2.79× (2.71–2.86) | 3.97× (3.86–4.08) | 3.58× (3.47–3.68) | 4.12× (4.00–4.23) | 3.19× (3.10–3.28) | 2.50× (2.43–2.57) | 1.78× (1.71–1.85) | 1.81× (1.74–1.89) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.70× (2.52–2.89) | 1.95× (1.84–2.07) | 2.88× (2.71–3.07) | 2.34× (2.19–2.49) | 2.61× (2.50–2.73) | 1.70× (1.61–1.79) | 1.33× (1.26–1.40) | 0.95× (0.90–1.00) | 0.97× (0.91–1.02) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.50–1.55) | 2.75× (2.69–2.81) | 2.52× (2.46–2.59) | 2.56× (2.49–2.62) | 2.99× (2.93–3.05) | 3.37× (3.32–3.42) | 3.27× (3.22–3.33) | 1.46× (1.45–1.48) | 1.43× (1.41–1.46) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.52× (1.50–1.54) | 2.73× (2.69–2.77) | 2.47× (2.42–2.51) | 3.19× (3.12–3.26) | 2.88× (2.84–2.92) | 3.17× (3.12–3.21) | 3.07× (3.02–3.13) | 1.38× (1.34–1.41) | 1.34× (1.32–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.86× (1.82–1.91) | 2.67× (2.60–2.75) | 2.32× (2.25–2.39) | 3.03× (2.94–3.12) | 2.80× (2.74–2.86) | 2.27× (2.21–2.32) | 2.20× (2.17–2.23) | 0.98× (0.95–1.02) | 0.96× (0.94–0.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.56–1.62) | 3.04× (2.99–3.08) | 2.69× (2.62–2.77) | 2.73× (2.68–2.79) | 3.12× (3.06–3.17) | 4.03× (3.95–4.12) | 4.11× (4.03–4.20) | 1.64× (1.61–1.67) | 1.66× (1.64–1.69) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.52–1.57) | 2.94× (2.88–3.01) | 2.54× (2.49–2.59) | 3.53× (3.45–3.61) | 2.95× (2.89–3.02) | 3.68× (3.59–3.77) | 3.75× (3.67–3.83) | 1.50× (1.47–1.52) | 1.52× (1.48–1.55) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 2.01× (1.96–2.06) | 2.85× (2.76–2.95) | 2.27× (2.15–2.40) | 3.24× (3.11–3.37) | 2.89× (2.80–3.00) | 2.56× (2.50–2.61) | 2.60× (2.55–2.66) | 1.04× (1.02–1.06) | 1.05× (1.02–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.80–0.86) | 2.86× (2.77–2.95) | 4.91× (4.77–5.05) | 3.40× (3.30–3.50) | 7.79× (7.56–8.03) | 2.63× (2.55–2.71) | 2.63× (2.55–2.71) | 1.26× (1.21–1.31) | 1.03× (0.99–1.07) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.62× (0.57–0.66) | 2.22× (2.14–2.31) | 4.70× (4.53–4.88) | 2.72× (2.60–2.84) | 6.04× (5.85–6.23) | 2.00× (1.94–2.07) | 2.00× (1.94–2.07) | 0.96× (0.90–1.02) | 0.78× (0.75–0.82) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.60× (0.55–0.65) | 2.47× (2.36–2.59) | 4.72× (4.48–4.97) | 2.66× (2.56–2.77) | 6.06× (5.79–6.33) | 1.99× (1.91–2.08) | 1.99× (1.90–2.09) | 0.95× (0.91–1.00) | 0.78× (0.74–0.82) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.21× (2.17–2.24) | 4.06× (3.99–4.13) | 4.87× (4.76–4.98) | 4.90× (4.84–4.96) | 5.10× (4.99–5.21) | 5.28× (5.18–5.38) | 4.92× (4.82–5.03) | 1.70× (1.67–1.73) | 1.67× (1.64–1.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.86× (1.83–1.90) | 3.37× (3.24–3.51) | 4.11× (3.98–4.24) | 4.45× (4.37–4.53) | 4.14× (4.04–4.25) | 4.11× (4.07–4.15) | 3.83× (3.72–3.94) | 1.32× (1.31–1.34) | 1.30× (1.27–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.14× (2.08–2.20) | 2.91× (2.83–2.99) | 3.44× (3.35–3.53) | 3.61× (3.45–3.77) | 3.35× (3.24–3.46) | 2.55× (2.48–2.62) | 2.37× (2.29–2.46) | 0.82× (0.80–0.84) | 0.81× (0.78–0.84) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.27× (0.27–0.27) | 1.01× (1.01–1.01) | 0.81× (0.81–0.81) | 11.40× (11.38–11.42) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.42× (0.34–0.52) | 0.71× (0.69–0.73) | 0.59× (0.57–0.61) | 5.64× (5.52–5.77) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 83 MB | 0.37× (0.35–0.39) | 0.59× (0.53–0.67) | 0.65× (0.61–0.69) | 0.57× (0.54–0.60) | 3.79× (3.58–4.01) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.85) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.82) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.80–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.59) | 2.23× (2.22–2.24) | 0.88× (0.86–0.89) | 10.54× (10.49–10.59) | 0.87× (0.86–0.87) | 0.91× (0.90–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.67× (0.61–0.73) | 1.71× (1.70–1.73) | 0.86× (0.85–0.87) | 6.21× (6.16–6.27) | 0.51× (0.50–0.51) | 0.53× (0.53–0.54) | 0.58× (0.57–0.58) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.66–0.71) | 0.76× (0.71–0.80) | 1.22× (1.18–1.25) | 0.75× (0.73–0.77) | 3.65× (3.55–3.76) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.16× (1.15–1.16) | 0.73× (0.73–0.73) | 5.14× (5.12–5.15) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 41 MB | 0.48× (0.46–0.50) | 0.39× (0.35–0.42) | 0.87× (0.84–0.90) | 0.69× (0.66–0.72) | 2.99× (2.90–3.08) | 0.19× (0.18–0.19) | 0.20× (0.19–0.21) | 0.30× (0.29–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.62× (0.60–0.64) | 0.45× (0.44–0.46) | 0.85× (0.83–0.88) | 0.79× (0.76–0.81) | 2.49× (2.43–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.82× (0.82–0.83) | 5.16× (5.14–5.17) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.47× (0.45–0.48) | 0.35× (0.33–0.38) | 0.82× (0.80–0.84) | 0.69× (0.67–0.71) | 2.82× (2.76–2.89) | 0.18× (0.17–0.18) | 0.19× (0.19–0.19) | 0.28× (0.28–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 53 MB | 0.60× (0.58–0.62) | 0.48× (0.45–0.51) | 0.81× (0.79–0.82) | 0.81× (0.78–0.84) | 2.33× (2.28–2.38) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.25) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.41× (6.38–6.43) | 0.42× (0.42–0.43) | 0.45× (0.44–0.46) | 1.10× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.14× (6.12–6.16) | 0.40× (0.40–0.41) | 0.43× (0.42–0.44) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.89× (0.89–0.90) | 6.12× (6.10–6.14) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.03× (7.02–7.05) | 0.42× (0.42–0.43) | 0.46× (0.46–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.47–0.51) | 0.42× (0.38–0.47) | 1.09× (1.06–1.14) | 0.73× (0.70–0.76) | 3.66× (3.53–3.79) | 0.22× (0.21–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.52) | 0.46× (0.44–0.49) | 0.92× (0.90–0.95) | 0.76× (0.74–0.79) | 2.36× (2.31–2.42) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 420 | 2.39 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 740 | 2.60 | 1.09× (1.08–1.10) | 87% | 1.04× (1.02–1.07) | 1.06× (1.04–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 876 | 4.35 | 1.81× (1.77–1.85) | 52% | 1.40× (1.35–1.45) | 1.97× (1.92–2.02) |

**Best:** mibz2 at 4 threads (876 MB/s); lbzip2 at 4 threads (171 MB/s); pbz2 at 4 threads (236 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 0.93, lbzip2 1t 0.05, lbzip2 2t 0.17, lbzip2 4t 0.35, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.35. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 9%, mibz2 4t 9%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 2%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.74 | 0.02 | 0.08 | 0.239 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (800 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m04s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.18 | 7.1% |
| MTF + RLE2 | 0.39 | 15.2% |
| T-vector build | 0.40 | 15.6% |
| walk (the one each build uses) | 1.50 | 58.6% |
| of which: segment assembly | 0.07 | 2.9% |
| RLE1 | 0.05 | 2.0% |
| CRC | 0.04 | 1.4% |
| **total** | 2.57 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.487 | 1.261 | (in its total) | 2.60× (2.57–2.63) |  |
| walk | 1.748 | 2.734 | (in its total) | 1.59× (1.53–1.65) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.088 | 0.090 | (in its total) | 1.04× (0.96–1.13) |  |
| inverse BWT, total | 2.324 | 4.084 | 2.508 | 1.78× (1.72–1.84) | 1.10× (1.05–1.15) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h12m ± 9m00s |
| 4 threads | 35m12s ± 5m00s |
| 4 threads, the sample's overlap gap as a fixed cost | 27m02s ± 3m50s |
| the scanner alone (its serial part) | 8m35s ± 19.7s |
| the workers alone, over 4 | 27m02s ± 3m50s |

At 4 threads the workers bound it. Per byte: the scanner 5.0 ns a byte of bz2, the workers 3.54 ns a byte of output at 4 threads (CPU, summed over them), 2.10 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 13 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores, reported clock 800.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

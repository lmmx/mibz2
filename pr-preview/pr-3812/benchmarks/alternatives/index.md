# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3812/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`7adb4a0`](<https://github.com/lmmx/mibz2/commit/7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50615698119>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.254 s | 827 | 5.0 | 4.89× (4.77–5.01) | 11.75× (11.51–12.00) | 11.96× (11.52–12.41) | 13.30× (12.80–13.82) | 12.73× (12.24–13.24) | 12.88× (12.38–13.41) | 12.60× (11.96–13.26) | 3.82× (3.70–3.95) | 3.56× (3.47–3.66) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.221 s | 948 | 7.9 | 3.24× (2.95–3.57) | 7.12× (6.51–7.79) | 8.47× (7.65–9.39) | 8.36× (7.52–9.30) | 7.79× (7.10–8.54) | 14.68× (13.27–16.25) | 14.36× (13.05–15.79) | 4.36× (3.91–4.85) | 4.06× (3.63–4.54) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.109 s | 1,928 | 7.2 | 5.49× (5.26–5.72) | 10.65× (10.16–11.17) | 12.19× (11.66–12.74) | 11.92× (11.45–12.40) | 12.31× (11.75–12.89) | 30.43× (28.92–32.01) | 29.75× (28.81–30.72) | 9.03× (8.53–9.57) | 8.42× (7.95–8.91) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,299 | 3.6 | 0.66× (0.62–0.69) | 3.41× (3.25–3.58) | 4.80× (4.66–4.95) | 3.86× (3.76–3.97) | 6.95× (6.77–7.13) | 2.80× (2.72–2.89) | 2.87× (2.77–2.97) | 1.30× (1.27–1.34) | 1.33× (1.31–1.36) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,081 | 4.3 | 0.49× (0.46–0.51) | 2.78× (2.70–2.87) | 5.66× (5.43–5.90) | 3.28× (3.14–3.42) | 5.78× (5.59–5.99) | 2.36× (2.25–2.47) | 2.41× (2.32–2.50) | 1.09× (1.06–1.14) | 1.12× (1.09–1.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,061 | 4.3 | 0.49× (0.47–0.51) | 2.75× (2.64–2.85) | 5.61× (5.37–5.87) | 3.28× (3.15–3.41) | 5.77× (5.54–6.01) | 2.32× (2.20–2.45) | 2.38× (2.27–2.49) | 1.08× (1.03–1.13) | 1.10× (1.06–1.15) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 681 | 6.5 | 2.64× (2.53–2.75) | 3.30× (3.18–3.43) | 4.02× (3.93–4.12) | 4.40× (4.31–4.49) | 5.11× (5.02–5.20) | 3.22× (3.15–3.29) | 2.95× (2.87–3.02) | 2.12× (2.07–2.17) | 2.17× (2.12–2.22) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.020 s | 970 | 8.4 | 2.06× (1.82–2.33) | 2.60× (2.25–3.00) | 3.71× (3.38–4.06) | 3.39× (3.03–3.78) | 4.84× (4.37–5.36) | 4.25× (3.87–4.66) | 3.89× (3.56–4.25) | 2.80× (2.55–3.08) | 2.86× (2.62–3.13) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.021 s | 914 | 15.4 | 1.67× (1.57–1.79) | 1.97× (1.86–2.08) | 2.81× (2.61–3.03) | 2.32× (2.14–2.51) | 4.08× (3.82–4.36) | 4.21× (3.88–4.56) | 3.86× (3.57–4.17) | 2.78× (2.59–2.97) | 2.83× (2.62–3.07) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.095 s | 84 | 50.0 | 1.52× (1.47–1.57) | 3.43× (3.30–3.57) | 3.15× (3.02–3.30) | 3.21× (3.08–3.35) | 3.64× (3.52–3.77) | 3.94× (3.78–4.12) | 4.09× (3.92–4.27) | 1.46× (1.41–1.52) | 1.48× (1.42–1.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 143 | 54.3 | 1.53× (1.47–1.59) | 3.48× (3.37–3.60) | 3.32× (3.17–3.48) | 4.24× (3.97–4.53) | 3.96× (3.81–4.12) | 6.77× (6.49–7.06) | 7.02× (6.74–7.31) | 2.51× (2.41–2.62) | 2.53× (2.43–2.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 165 | 75.9 | 1.60× (1.53–1.68) | 3.10× (2.87–3.35) | 3.09× (2.90–3.30) | 3.69× (3.46–3.93) | 3.82× (3.55–4.11) | 7.89× (7.30–8.52) | 8.18× (7.56–8.84) | 2.92× (2.67–3.19) | 2.95× (2.76–3.16) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 89 | 47.5 | 1.55× (1.54–1.55) | 3.84× (3.77–3.91) | 3.34× (3.29–3.39) | 3.37× (3.35–3.40) | 3.90× (3.84–3.96) | 4.67× (4.53–4.82) | 4.96× (4.83–5.10) | 1.60× (1.59–1.61) | 1.68× (1.67–1.69) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.062 s | 154 | 51.4 | 1.44× (1.37–1.52) | 3.62× (3.32–3.95) | 3.35× (3.15–3.55) | 4.47× (4.13–4.83) | 3.93× (3.72–4.16) | 7.92× (7.38–8.51) | 8.41× (7.87–8.99) | 2.71× (2.56–2.87) | 2.85× (2.69–3.02) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 183 | 72.8 | 1.63× (1.59–1.67) | 3.44× (3.25–3.65) | 3.18× (3.07–3.29) | 4.15× (4.05–4.25) | 3.92× (3.83–4.02) | 9.64× (9.27–10.03) | 10.24× (9.88–10.62) | 3.30× (3.24–3.37) | 3.47× (3.39–3.54) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,064 | 4.6 | 0.78× (0.75–0.82) | 3.32× (3.15–3.50) | 4.53× (4.38–4.68) | 3.58× (3.47–3.70) | 8.32× (7.97–8.69) | 2.65× (2.57–2.73) | 2.67× (2.61–2.74) | 1.29× (1.25–1.33) | 1.11× (1.08–1.15) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 803 | 6.1 | 0.48× (0.46–0.49) | 2.49× (2.39–2.58) | 5.04× (4.87–5.23) | 2.76× (2.66–2.86) | 6.29× (6.05–6.55) | 2.03× (1.98–2.07) | 2.05× (2.01–2.09) | 0.99× (0.95–1.02) | 0.85× (0.82–0.88) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 772 | 6.2 | 0.46× (0.45–0.48) | 2.38× (2.31–2.45) | 4.82× (4.68–4.97) | 2.63× (2.56–2.70) | 6.13× (5.92–6.34) | 1.93× (1.89–1.98) | 1.95× (1.90–2.00) | 0.94× (0.92–0.96) | 0.81× (0.79–0.83) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 319 | 13.4 | 2.26× (2.22–2.29) | 4.90× (4.79–5.00) | 5.57× (5.43–5.72) | 5.60× (5.41–5.78) | 5.98× (5.84–6.12) | 5.84× (5.62–6.07) | 5.65× (5.48–5.82) | 1.85× (1.79–1.90) | 1.82× (1.80–1.85) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 432 | 18.3 | 1.84× (1.75–1.95) | 3.96× (3.49–4.51) | 4.73× (4.49–4.99) | 4.83× (4.56–5.11) | 4.97× (4.79–5.15) | 7.69× (7.22–8.18) | 7.43× (7.05–7.82) | 2.43× (2.31–2.55) | 2.40× (2.29–2.52) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 480 | 28.9 | 1.71× (1.65–1.76) | 3.03× (2.92–3.15) | 3.97× (3.76–4.20) | 4.13× (3.97–4.29) | 4.69× (4.51–4.86) | 8.87× (8.55–9.21) | 8.58× (8.36–8.80) | 2.80× (2.74–2.87) | 2.77× (2.71–2.84) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.86× (4.75–4.98) | 11.67× (11.43–11.91) | 11.87× (11.43–12.32) | 13.22× (12.73–13.74) | 12.66× (12.17–13.17) | 12.80× (12.30–13.33) | 12.52× (11.90–13.18) | 3.81× (3.68–3.93) | 3.53× (3.44–3.62) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.28× (3.24–3.33) | 7.81× (7.63–7.98) | 8.40× (8.05–8.77) | 9.27× (8.88–9.67) | 8.33× (8.02–8.64) | 8.27× (7.94–8.62) | 8.09× (7.75–8.44) | 2.46× (2.33–2.59) | 2.28× (2.16–2.41) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.80× (5.61–6.00) | 12.36× (11.91–12.83) | 12.94× (12.43–13.48) | 14.00× (13.42–14.59) | 13.10× (12.57–13.64) | 9.11× (8.67–9.57) | 8.91× (8.63–9.20) | 2.71× (2.57–2.86) | 2.51× (2.38–2.65) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.65–0.73) | 2.90× (2.79–3.01) | 4.01× (3.87–4.16) | 3.60× (3.50–3.71) | 6.40× (6.22–6.58) | 2.64× (2.56–2.72) | 2.70× (2.60–2.81) | 1.28× (1.24–1.32) | 0.90× (0.87–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.52× (0.50–0.55) | 2.38× (2.32–2.44) | 4.66× (4.43–4.91) | 3.02× (2.90–3.16) | 5.26× (5.11–5.42) | 2.19× (2.10–2.28) | 2.24× (2.16–2.32) | 1.06× (1.03–1.10) | 0.75× (0.72–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.50–0.53) | 2.83× (2.73–2.93) | 4.76× (4.55–4.98) | 3.07× (2.95–3.19) | 5.30× (5.09–5.51) | 2.18× (2.07–2.31) | 2.24× (2.13–2.35) | 1.06× (1.01–1.11) | 0.75× (0.71–0.78) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.55× (2.44–2.67) | 3.13× (3.04–3.22) | 3.71× (3.63–3.79) | 4.21× (4.12–4.30) | 4.88× (4.80–4.97) | 3.09× (3.02–3.16) | 2.84× (2.76–2.91) | 2.06× (2.01–2.11) | 2.03× (1.99–2.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.15× (2.05–2.25) | 2.55× (2.43–2.68) | 3.06× (2.99–3.13) | 3.31× (3.20–3.43) | 3.80× (3.71–3.89) | 2.35× (2.25–2.45) | 2.16× (2.07–2.25) | 1.57× (1.52–1.61) | 1.54× (1.49–1.60) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.87× (1.77–1.99) | 1.77× (1.66–1.89) | 2.25× (2.14–2.36) | 2.19× (2.05–2.34) | 2.35× (2.24–2.47) | 1.30× (1.23–1.38) | 1.20× (1.13–1.27) | 0.87× (0.83–0.91) | 0.86× (0.82–0.90) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.47–1.56) | 3.32× (3.19–3.45) | 3.05× (2.92–3.19) | 3.18× (3.04–3.32) | 3.60× (3.48–3.72) | 3.90× (3.73–4.07) | 4.04× (3.87–4.21) | 1.45× (1.40–1.51) | 1.42× (1.37–1.47) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.50× (1.43–1.57) | 3.33× (3.24–3.42) | 3.02× (2.92–3.13) | 3.90× (3.70–4.10) | 3.45× (3.34–3.56) | 3.60× (3.45–3.75) | 3.73× (3.58–3.88) | 1.34× (1.30–1.39) | 1.31× (1.27–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.69–1.79) | 3.26× (3.08–3.45) | 2.81× (2.68–2.96) | 3.64× (3.43–3.86) | 3.28× (3.08–3.50) | 2.57× (2.39–2.75) | 2.66× (2.48–2.85) | 0.96× (0.89–1.03) | 0.93× (0.87–1.00) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.53–1.55) | 3.74× (3.68–3.80) | 3.26× (3.22–3.30) | 3.34× (3.31–3.37) | 3.86× (3.80–3.91) | 4.62× (4.48–4.77) | 4.91× (4.77–5.04) | 1.59× (1.59–1.60) | 1.59× (1.58–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.49–1.51) | 3.61× (3.58–3.63) | 3.15× (3.13–3.17) | 4.27× (4.05–4.49) | 3.62× (3.61–3.64) | 4.26× (4.13–4.40) | 4.53× (4.40–4.66) | 1.47× (1.46–1.48) | 1.47× (1.46–1.47) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.79× (1.75–1.83) | 3.52× (3.40–3.64) | 2.84× (2.78–2.91) | 3.84× (3.76–3.93) | 3.46× (3.40–3.52) | 3.01× (2.91–3.11) | 3.20× (3.11–3.29) | 1.04× (1.02–1.06) | 1.04× (1.02–1.06) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.78–0.84) | 2.64× (2.58–2.69) | 3.74× (3.64–3.84) | 3.19× (3.11–3.28) | 7.23× (6.96–7.52) | 2.40× (2.34–2.45) | 2.42× (2.38–2.46) | 1.24× (1.20–1.27) | 0.86× (0.84–0.88) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.52–0.56) | 1.98× (1.90–2.05) | 3.92× (3.77–4.07) | 2.51× (2.43–2.59) | 5.50× (5.30–5.69) | 1.84× (1.80–1.87) | 1.86× (1.82–1.90) | 0.95× (0.91–0.98) | 0.66× (0.64–0.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.50× (0.49–0.52) | 2.30× (2.21–2.39) | 3.72× (3.57–3.88) | 2.44× (2.38–2.50) | 5.42× (5.26–5.59) | 1.79× (1.74–1.84) | 1.81× (1.75–1.87) | 0.92× (0.90–0.95) | 0.64× (0.62–0.66) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.22× (2.18–2.25) | 4.68× (4.58–4.79) | 5.28× (5.14–5.43) | 5.45× (5.27–5.64) | 5.82× (5.69–5.96) | 5.69× (5.47–5.92) | 5.50× (5.34–5.68) | 1.82× (1.77–1.87) | 1.68× (1.66–1.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.77× (1.75–1.79) | 3.69× (3.55–3.84) | 4.29× (4.13–4.46) | 4.50× (4.37–4.63) | 4.35× (4.25–4.46) | 4.10× (3.89–4.31) | 3.96× (3.82–4.11) | 1.31× (1.27–1.35) | 1.21× (1.17–1.26) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.81× (1.74–1.87) | 3.19× (3.10–3.28) | 3.51× (3.38–3.65) | 3.73× (3.61–3.85) | 3.69× (3.56–3.82) | 2.65× (2.50–2.81) | 2.56× (2.44–2.69) | 0.85× (0.81–0.89) | 0.78× (0.76–0.81) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.49× (0.46–0.53) | 1.68× (1.68–1.69) | 1.36× (1.35–1.37) | 19.02× (18.95–19.09) | 0.47× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.74–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.37) | 0.42× (0.34–0.51) | 0.72× (0.70–0.74) | 0.62× (0.60–0.64) | 5.79× (5.63–5.95) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.83× (0.83–0.84) | 1.22× (1.02–1.46) | 1.47× (1.44–1.50) | 1.32× (1.30–1.34) | 8.70× (8.65–8.74) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.33–0.33) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.79× (4.78–4.81) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.93× (0.93–0.93) | 4.80× (4.79–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.55× (0.53–0.57) | 2.18× (2.17–2.18) | 0.87× (0.86–0.87) | 10.29× (10.25–10.32) | 0.86× (0.85–0.86) | 0.88× (0.88–0.89) | 0.96× (0.95–0.96) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.73) | 0.66× (0.58–0.76) | 1.64× (1.59–1.70) | 0.84× (0.81–0.86) | 5.98× (5.81–6.16) | 0.50× (0.48–0.51) | 0.51× (0.49–0.53) | 0.55× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.63–0.70) | 0.69× (0.63–0.76) | 1.18× (1.13–1.24) | 0.74× (0.71–0.77) | 3.52× (3.37–3.68) | 0.28× (0.27–0.29) | 0.29× (0.28–0.30) | 0.31× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.18–1.19) | 0.75× (0.75–0.76) | 5.27× (5.25–5.28) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.56× (0.55–0.57) | 0.46× (0.43–0.48) | 1.00× (0.99–1.02) | 0.78× (0.74–0.81) | 3.47× (3.42–3.52) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.68–0.73) | 0.51× (0.49–0.53) | 0.96× (0.94–0.99) | 0.89× (0.86–0.93) | 2.81× (2.73–2.88) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.27–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.85× (0.85–0.86) | 5.30× (5.29–5.31) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.52× (0.50–0.53) | 0.36× (0.33–0.39) | 0.91× (0.89–0.92) | 0.77× (0.74–0.80) | 3.12× (3.06–3.17) | 0.20× (0.19–0.20) | 0.21× (0.21–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.63–0.66) | 0.48× (0.46–0.51) | 0.86× (0.84–0.87) | 0.88× (0.85–0.92) | 2.48× (2.44–2.52) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.27) | 1.26× (1.26–1.26) | 0.91× (0.90–0.91) | 6.31× (6.29–6.32) | 0.42× (0.42–0.43) | 0.44× (0.44–0.44) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.89–0.90) | 6.10× (6.07–6.12) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.90× (0.89–0.90) | 6.10× (6.07–6.12) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.03× (7.02–7.04) | 0.44× (0.43–0.44) | 0.46× (0.46–0.47) | 0.68× (0.67–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.52–0.54) | 0.43× (0.40–0.47) | 1.18× (1.14–1.21) | 0.80× (0.78–0.82) | 3.90× (3.82–3.99) | 0.24× (0.24–0.25) | 0.26× (0.25–0.26) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.50–0.53) | 0.46× (0.41–0.51) | 0.91× (0.89–0.93) | 0.76× (0.74–0.78) | 2.36× (2.31–2.42) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 827 | 1.22 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 948 | 1.90 | 1.55× (1.46–1.64) | 57% | 1.04× (1.01–1.06) | 1.04× (1.01–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,928 | 1.73 | 1.41× (1.33–1.49) | 59% | 1.49× (1.46–1.52) | 1.68× (1.60–1.75) |

**Best:** mibz2 at 4 threads (1,928 MB/s); lbzip2 at 4 threads (182 MB/s); pbz2 at 4 threads (352 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.84, mibz2 4t 1.17, lbzip2 1t 0.04, lbzip2 2t 0.16, lbzip2 4t 0.28, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 17%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.25 | 0.02 | 0.06 | 0.109 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4148 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 52.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.2% |
| MTF + RLE2 | 1.60 | 15.4% |
| T-vector build | 1.56 | 15.0% |
| walk (the one each build uses) | 6.11 | 59.0% |
| of which: segment assembly | 0.32 | 3.1% |
| RLE1 | 0.20 | 2.0% |
| CRC | 0.14 | 1.3% |
| **total** | 10.37 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.345 | 0.870 | (in its total) | 2.56× (2.51–2.62) |  |
| walk | 1.393 | 2.606 | (in its total) | 1.89× (1.87–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.078 | 0.072 | (in its total) | 0.93× (0.92–0.93) |  |
| inverse BWT, total | 1.817 | 3.548 | 1.864 | 1.98× (1.95–2.01) | 1.04× (1.02–1.07) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 37m50s ± 4m44s |
| 4 threads | 16m01s ± 2m20s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m59s ± 1m20s |
| the scanner alone (its serial part) | 5m49s ± 29.4s |
| the workers alone, over 4 | 8m59s ± 1m20s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.18 ns a byte of output at 4 threads (CPU, summed over them), 1.05 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 4148.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

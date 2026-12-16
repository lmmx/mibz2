# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3577/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`13192fb`](<https://github.com/lmmx/mibz2/commit/13192fb699e600fa4a9b2e30237ce247cd11455d>) (2026-12-16).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49851004090>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.231 s | 908 | 4.7 | 3.82× (3.75–3.89) | 9.34× (9.14–9.55) | 9.81× (9.59–10.03) | 11.34× (11.04–11.65) | 10.13× (9.93–10.33) | 10.28× (10.13–10.44) | 9.72× (9.63–9.82) | 2.94× (2.89–2.99) | 3.39× (3.35–3.43) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.170 s | 1,231 | 6.3 | 3.06× (2.93–3.20) | 6.70× (6.45–6.95) | 8.26× (7.69–8.87) | 8.16× (7.82–8.50) | 7.34× (7.02–7.67) | 13.87× (13.20–14.58) | 13.12× (12.50–13.78) | 3.96× (3.76–4.17) | 4.58× (4.37–4.80) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.099 s | 2,116 | 6.7 | 4.27× (4.00–4.56) | 6.80× (6.32–7.32) | 8.87× (8.23–9.56) | 8.31× (7.72–8.94) | 8.34× (7.78–8.94) | 23.68× (22.02–25.47) | 22.40× (20.86–24.05) | 6.77× (6.31–7.26) | 7.81× (7.23–8.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,562 | 3.0 | 0.65× (0.63–0.67) | 4.04× (3.84–4.25) | 5.09× (4.85–5.34) | 4.23× (4.15–4.31) | 7.49× (7.33–7.65) | 3.22× (3.16–3.27) | 3.23× (3.12–3.34) | 1.16× (1.11–1.22) | 2.38× (2.34–2.42) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,320 | 3.7 | 0.54× (0.48–0.61) | 3.20× (2.90–3.53) | 5.82× (5.15–6.58) | 3.75× (3.50–4.01) | 6.20× (6.03–6.37) | 2.73× (2.65–2.80) | 2.73× (2.61–2.86) | 0.98× (0.94–1.03) | 2.02× (1.96–2.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,258 | 3.8 | 0.50× (0.49–0.51) | 3.23× (2.83–3.68) | 5.50× (5.26–5.74) | 3.46× (3.38–3.55) | 6.32× (5.94–6.73) | 2.64× (2.56–2.72) | 2.64× (2.53–2.76) | 0.95× (0.90–1.01) | 1.95× (1.90–2.00) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,181 | 3.9 | 3.38× (3.33–3.42) | 4.22× (4.09–4.34) | 4.97× (4.86–5.08) | 5.27× (5.15–5.39) | 6.28× (5.91–6.67) | 3.54× (3.40–3.68) | 2.97× (2.92–3.03) | 2.44× (2.40–2.49) | 3.72× (3.57–3.87) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.013 s | 1,562 | 5.5 | 2.53× (2.37–2.70) | 3.30× (3.05–3.56) | 4.96× (4.60–5.36) | 4.32× (3.75–4.98) | 6.31× (6.03–6.60) | 4.63× (4.39–4.88) | 3.89× (3.69–4.10) | 3.19× (3.06–3.34) | 4.86× (4.56–5.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.015 s | 1,290 | 10.7 | 1.89× (1.77–2.02) | 2.13× (1.98–2.29) | 2.99× (2.79–3.20) | 2.39× (2.17–2.63) | 4.75× (4.43–5.09) | 3.94× (3.64–4.26) | 3.31× (3.08–3.55) | 2.72× (2.53–2.92) | 4.13× (3.81–4.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.077 s | 104 | 41.5 | 1.46× (1.41–1.51) | 3.34× (3.19–3.50) | 3.02× (2.89–3.16) | 2.96× (2.82–3.10) | 3.34× (3.21–3.47) | 3.74× (3.60–3.88) | 3.75× (3.60–3.92) | 1.44× (1.37–1.51) | 1.63× (1.57–1.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.047 s | 172 | 45.8 | 1.45× (1.34–1.58) | 3.12× (2.94–3.31) | 2.85× (2.74–2.98) | 3.60× (3.36–3.86) | 3.47× (3.29–3.67) | 6.00× (5.72–6.29) | 6.02× (5.71–6.35) | 2.31× (2.16–2.47) | 2.62× (2.49–2.75) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.038 s | 212 | 61.3 | 1.46× (1.40–1.52) | 2.84× (2.65–3.04) | 2.76× (2.63–2.91) | 3.25× (3.15–3.34) | 3.70× (3.47–3.95) | 7.63× (7.34–7.92) | 7.66× (7.33–7.99) | 2.93× (2.77–3.11) | 3.33× (3.19–3.47) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.082 s | 117 | 37.0 | 1.57× (1.53–1.61) | 3.96× (3.84–4.08) | 3.25× (3.15–3.35) | 3.31× (3.24–3.39) | 3.70× (3.59–3.82) | 4.68× (4.55–4.81) | 4.98× (4.84–5.12) | 1.68× (1.64–1.73) | 1.95× (1.90–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.049 s | 195 | 41.3 | 1.52× (1.44–1.59) | 3.63× (3.40–3.88) | 3.12× (3.02–3.22) | 4.36× (4.10–4.62) | 3.84× (3.61–4.09) | 7.84× (7.66–8.02) | 8.34× (8.14–8.54) | 2.82× (2.78–2.85) | 3.26× (3.20–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.040 s | 240 | 56.9 | 1.57× (1.54–1.61) | 3.11× (3.03–3.19) | 2.94× (2.83–3.05) | 3.94× (3.84–4.04) | 3.70× (3.64–3.76) | 9.55× (9.38–9.72) | 10.16× (9.97–10.35) | 3.43× (3.36–3.51) | 3.97× (3.89–4.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,235 | 4.1 | 0.73× (0.70–0.76) | 3.83× (3.50–4.19) | 5.11× (4.85–5.38) | 3.72× (3.56–3.90) | 8.41× (7.99–8.84) | 2.75× (2.63–2.88) | 2.79× (2.68–2.91) | 1.16× (1.11–1.21) | 2.48× (2.35–2.61) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 966 | 5.4 | 0.51× (0.49–0.52) | 2.97× (2.90–3.05) | 5.22× (5.00–5.46) | 3.15× (2.93–3.38) | 6.75× (6.48–7.02) | 2.20× (2.14–2.27) | 2.24× (2.19–2.28) | 0.93× (0.91–0.95) | 1.99× (1.94–2.03) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 935 | 5.3 | 0.50× (0.48–0.51) | 2.91× (2.86–2.95) | 4.98× (4.91–5.05) | 2.91× (2.85–2.97) | 6.52× (6.41–6.63) | 2.15× (2.09–2.21) | 2.18× (2.14–2.22) | 0.91× (0.88–0.93) | 1.94× (1.91–1.96) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.036 s | 437 | 10.1 | 2.34× (2.30–2.39) | 5.26× (5.21–5.32) | 5.74× (5.65–5.82) | 6.11× (5.93–6.30) | 6.36× (6.15–6.57) | 6.14× (6.03–6.25) | 5.80× (5.70–5.89) | 2.03× (1.96–2.10) | 2.40× (2.31–2.49) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.028 s | 561 | 14.5 | 1.69× (1.56–1.82) | 3.75× (3.55–3.95) | 4.46× (4.21–4.73) | 4.85× (4.56–5.16) | 5.07× (4.85–5.31) | 7.72× (7.36–8.10) | 7.29× (7.01–7.59) | 2.55× (2.40–2.71) | 3.02× (2.83–3.22) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.026 s | 611 | 23.7 | 1.55× (1.52–1.58) | 2.71× (2.58–2.86) | 3.80× (3.56–4.06) | 3.85× (3.74–3.97) | 4.41× (4.29–4.53) | 8.49× (8.22–8.78) | 8.02× (7.72–8.33) | 2.81× (2.73–2.89) | 3.32× (3.14–3.51) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.80× (3.73–3.87) | 9.27× (9.06–9.48) | 9.72× (9.50–9.93) | 11.26× (10.97–11.57) | 10.06× (9.87–10.26) | 10.21× (10.06–10.37) | 9.66× (9.56–9.76) | 2.92× (2.88–2.97) | 3.36× (3.31–3.40) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.94× (2.88–3.00) | 7.10× (6.96–7.24) | 7.74× (7.38–8.12) | 8.69× (8.55–8.84) | 7.45× (7.30–7.61) | 7.55× (7.35–7.76) | 7.14× (6.96–7.33) | 2.16× (2.10–2.22) | 2.48× (2.41–2.55) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.26× (4.02–4.51) | 7.87× (7.51–8.24) | 8.70× (8.11–9.34) | 9.67× (9.21–10.15) | 8.42× (8.08–8.78) | 7.07× (6.76–7.40) | 6.69× (6.40–6.99) | 2.02× (1.94–2.11) | 2.32× (2.21–2.44) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.68–0.71) | 3.52× (3.42–3.62) | 4.39× (4.31–4.48) | 3.90× (3.82–3.98) | 6.83× (6.68–6.98) | 3.00× (2.95–3.05) | 3.00× (2.91–3.10) | 1.16× (1.10–1.22) | 2.08× (2.03–2.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.50–0.69) | 2.76× (2.59–2.94) | 4.93× (4.39–5.54) | 3.37× (3.13–3.63) | 5.46× (5.32–5.60) | 2.45× (2.39–2.51) | 2.45× (2.35–2.55) | 0.95× (0.90–0.99) | 1.69× (1.65–1.74) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.53× (0.52–0.54) | 3.02× (2.60–3.52) | 4.70× (4.58–4.82) | 3.16× (3.09–3.24) | 5.66× (5.32–6.02) | 2.42× (2.35–2.49) | 2.42× (2.33–2.53) | 0.94× (0.88–1.00) | 1.68× (1.63–1.72) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.16× (3.12–3.21) | 3.60× (3.53–3.68) | 4.27× (4.20–4.35) | 4.90× (4.78–5.01) | 5.82× (5.46–6.20) | 3.32× (3.19–3.46) | 2.80× (2.73–2.88) | 2.31× (2.27–2.36) | 3.15× (3.04–3.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.43× (2.38–2.48) | 2.79× (2.72–2.87) | 3.39× (3.28–3.51) | 3.71× (3.62–3.80) | 4.28× (4.18–4.38) | 2.37× (2.29–2.46) | 2.00× (1.95–2.06) | 1.65× (1.62–1.69) | 2.25× (2.18–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.05× (1.95–2.16) | 1.86× (1.78–1.95) | 2.18× (2.06–2.31) | 2.24× (2.13–2.36) | 2.41× (2.27–2.56) | 1.20× (1.13–1.27) | 1.01× (0.95–1.07) | 0.83× (0.79–0.88) | 1.14× (1.07–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.45× (1.40–1.50) | 3.23× (3.08–3.38) | 2.90× (2.78–3.02) | 2.92× (2.78–3.06) | 3.29× (3.16–3.43) | 3.68× (3.54–3.83) | 3.69× (3.54–3.86) | 1.43× (1.36–1.51) | 1.55× (1.50–1.61) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.40× (1.35–1.44) | 3.09× (2.92–3.27) | 2.64× (2.57–2.71) | 3.42× (3.29–3.57) | 3.10× (2.95–3.25) | 3.33× (3.22–3.44) | 3.34× (3.22–3.47) | 1.30× (1.22–1.37) | 1.40× (1.34–1.46) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.56× (1.54–1.59) | 2.90× (2.74–3.07) | 2.41× (2.35–2.47) | 3.18× (3.12–3.24) | 3.04× (2.97–3.11) | 2.52× (2.46–2.58) | 2.53× (2.45–2.60) | 0.98× (0.93–1.03) | 1.06× (1.02–1.10) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.52–1.59) | 3.83× (3.72–3.95) | 3.14× (3.05–3.24) | 3.27× (3.20–3.35) | 3.65× (3.54–3.77) | 4.61× (4.49–4.74) | 4.90× (4.77–5.05) | 1.67× (1.63–1.72) | 1.87× (1.83–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.45–1.52) | 3.60× (3.40–3.81) | 2.82× (2.77–2.88) | 3.98× (3.88–4.09) | 3.37× (3.21–3.53) | 4.14× (4.07–4.20) | 4.40× (4.30–4.50) | 1.50× (1.47–1.52) | 1.68× (1.66–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.71× (1.67–1.76) | 3.27× (3.17–3.38) | 2.42× (2.36–2.47) | 3.49× (3.44–3.55) | 3.15× (3.09–3.21) | 3.00× (2.95–3.05) | 3.19× (3.13–3.25) | 1.09× (1.07–1.11) | 1.22× (1.20–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.74–0.81) | 3.03× (2.72–3.38) | 3.91× (3.68–4.15) | 3.28× (3.11–3.46) | 7.20× (6.82–7.61) | 2.47× (2.35–2.59) | 2.50× (2.38–2.62) | 1.13× (1.07–1.19) | 1.71× (1.61–1.82) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.19× (2.13–2.25) | 3.91× (3.62–4.22) | 2.77× (2.57–2.98) | 5.63× (5.43–5.84) | 1.92× (1.86–1.98) | 1.94× (1.90–1.98) | 0.88× (0.86–0.90) | 1.33× (1.29–1.36) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.55) | 2.35× (2.32–2.38) | 3.77× (3.67–3.86) | 2.64× (2.59–2.70) | 5.64× (5.55–5.74) | 1.94× (1.89–1.99) | 1.96× (1.93–2.00) | 0.89× (0.86–0.91) | 1.35× (1.31–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.24–2.33) | 4.93× (4.87–4.99) | 5.42× (5.35–5.48) | 5.90× (5.73–6.07) | 6.13× (5.93–6.35) | 5.92× (5.81–6.03) | 5.59× (5.50–5.69) | 1.98× (1.92–2.05) | 2.17× (2.14–2.21) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.71× (1.64–1.79) | 3.57× (3.51–3.64) | 3.93× (3.85–4.00) | 4.57× (4.44–4.70) | 4.33× (4.11–4.55) | 4.11× (4.01–4.20) | 3.88× (3.80–3.97) | 1.38× (1.33–1.43) | 1.51× (1.47–1.54) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.64× (1.56–1.73) | 2.68× (2.58–2.79) | 3.07× (2.90–3.24) | 3.36× (3.27–3.46) | 3.27× (3.16–3.37) | 2.51× (2.44–2.59) | 2.38× (2.30–2.46) | 0.84× (0.80–0.88) | 0.92× (0.89–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.55× (0.55–0.55) | 0.60× (0.58–0.62) | 1.70× (1.69–1.71) | 1.38× (1.36–1.40) | 19.24× (19.12–19.37) | 0.47× (0.47–0.48) | 0.50× (0.50–0.50) | 0.75× (0.74–0.76) | 0.37× (0.37–0.38) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.47× (0.39–0.57) | 0.71× (0.69–0.73) | 0.61× (0.59–0.63) | 5.72× (5.58–5.87) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.87) | 1.15× (0.97–1.36) | 1.52× (1.50–1.55) | 1.34× (1.33–1.36) | 8.82× (8.71–8.93) | 0.21× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.93) | 4.79× (4.79–4.80) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.57) | 2.20× (2.18–2.21) | 0.87× (0.86–0.88) | 10.36× (10.30–10.42) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.68× (0.66–0.70) | 0.63× (0.60–0.67) | 1.58× (1.55–1.61) | 0.81× (0.78–0.83) | 5.72× (5.58–5.87) | 0.47× (0.46–0.48) | 0.49× (0.48–0.50) | 0.53× (0.51–0.55) | 0.26× (0.25–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.66× (0.63–0.71) | 0.75× (0.68–0.83) | 1.18× (1.11–1.25) | 0.73× (0.69–0.78) | 3.47× (3.27–3.69) | 0.28× (0.26–0.29) | 0.29× (0.27–0.30) | 0.31× (0.29–0.33) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.29× (5.27–5.31) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.44× (0.41–0.47) | 0.98× (0.97–0.99) | 0.80× (0.79–0.81) | 3.42× (3.38–3.46) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.71× (0.69–0.73) | 0.50× (0.49–0.51) | 0.94× (0.91–0.97) | 0.88× (0.85–0.92) | 2.77× (2.70–2.85) | 0.17× (0.16–0.17) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.35× (5.33–5.36) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.54) | 0.42× (0.41–0.43) | 0.91× (0.89–0.93) | 0.78× (0.75–0.81) | 3.15× (3.09–3.21) | 0.20× (0.19–0.20) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.64–0.67) | 0.52× (0.50–0.54) | 0.87× (0.85–0.88) | 0.88× (0.85–0.92) | 2.50× (2.46–2.54) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.27× (0.25–0.28) | 1.27× (1.27–1.27) | 0.91× (0.91–0.92) | 6.37× (6.35–6.38) | 0.43× (0.42–0.43) | 0.45× (0.45–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.90–0.91) | 6.12× (6.10–6.14) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.89× (0.89–0.89) | 6.08× (6.06–6.10) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.54) | 0.74× (0.74–0.75) | 7.11× (7.08–7.14) | 0.43× (0.43–0.44) | 0.47× (0.46–0.47) | 0.69× (0.69–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.50× (0.48–0.53) | 0.43× (0.39–0.48) | 1.12× (1.08–1.16) | 0.77× (0.73–0.81) | 3.71× (3.52–3.90) | 0.23× (0.22–0.24) | 0.24× (0.23–0.26) | 0.36× (0.34–0.38) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.52) | 0.49× (0.44–0.54) | 0.92× (0.89–0.95) | 0.75× (0.72–0.77) | 2.35× (2.30–2.40) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 908 | 1.11 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,231 | 1.50 | 1.35× (1.32–1.39) | 67% | 1.04× (1.00–1.07) | 1.04× (1.01–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 2,116 | 1.58 | 1.44× (1.38–1.51) | 58% | 1.23× (1.20–1.26) | 1.62× (1.57–1.67) |

**Best:** mibz2 at 4 threads (2,116 MB/s); lbzip2 at 4 threads (306 MB/s); pbz2 at 4 threads (496 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.82, mibz2 4t 1.19, lbzip2 1t 0.07, lbzip2 2t 0.29, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.44, pbz2 4t 0.56. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 15%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.23 | 0.01 | 0.07 | 0.099 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4232 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 37.1s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.66 | 10.1% |
| MTF + RLE2 | 1.45 | 22.1% |
| T-vector build | 1.29 | 19.6% |
| walk (the one each build uses) | 2.82 | 42.8% |
| of which: segment assembly | 0.11 | 1.7% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.25 | 3.8% |
| **total** | 6.58 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.300 | 0.718 | (in its total) | 2.40× (2.32–2.48) |  |
| walk | 0.632 | 1.599 | (in its total) | 2.56× (2.47–2.65) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.027 | 0.030 | (in its total) | 1.12× (1.06–1.18) |  |
| inverse BWT, total | 0.962 | 2.348 | 1.326 | 2.47× (2.38–2.55) | 1.37× (1.35–1.40) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 33m39s ± 4m06s |
| 4 threads | 14m41s ± 2m21s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m24s ± 1m16s |
| the scanner alone (its serial part) | 4m39s ± 26.3s |
| the workers alone, over 4 | 8m24s ± 1m16s |

At 4 threads the workers bound it. Per byte: the scanner 2.7 ns a byte of bz2, the workers 1.10 ns a byte of output at 4 threads (CPU, summed over them), 0.95 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4231.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

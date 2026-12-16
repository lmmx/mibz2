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

The latest record: [`dc28adb`](<https://github.com/lmmx/mibz2/commit/dc28adb045164c28c08209299baa3682e052413e>) (2026-12-16).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49774381152>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.219 s | 959 | 4.7 | 3.87× (3.81–3.93) | 9.50× (9.39–9.60) | 9.92× (9.77–10.07) | 11.29× (11.14–11.44) | 10.09× (9.97–10.21) | 10.44× (10.31–10.57) | 9.88× (9.75–10.00) | 2.96× (2.92–3.00) | 3.42× (3.37–3.47) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.159 s | 1,321 | 6.4 | 3.19× (3.01–3.39) | 6.96× (6.64–7.30) | 8.27× (8.01–8.54) | 8.36× (8.15–8.58) | 7.57× (7.39–7.75) | 14.47× (14.08–14.87) | 13.69× (13.32–14.07) | 4.11× (3.98–4.23) | 4.74× (4.58–4.90) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.092 s | 2,270 | 6.7 | 4.31× (4.25–4.37) | 7.09× (6.95–7.23) | 9.06× (8.84–9.30) | 8.62× (8.47–8.76) | 8.76× (8.66–8.86) | 24.91× (24.43–25.40) | 23.57× (23.27–23.87) | 7.07× (6.96–7.18) | 8.16× (8.01–8.31) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.012 s | 1,613 | 3.1 | 0.64× (0.63–0.65) | 4.14× (4.05–4.22) | 5.12× (5.01–5.22) | 4.25× (4.14–4.36) | 7.45× (7.26–7.65) | 3.15× (3.09–3.21) | 3.15× (3.09–3.21) | 1.13× (1.11–1.15) | 2.48× (2.43–2.54) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,351 | 3.9 | 0.51× (0.50–0.52) | 2.79× (2.73–2.85) | 5.71× (5.58–5.84) | 3.60× (3.43–3.77) | 6.16× (6.03–6.29) | 2.65× (2.57–2.72) | 2.65× (2.59–2.71) | 0.95× (0.92–0.98) | 2.09× (2.04–2.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,333 | 3.8 | 0.49× (0.48–0.50) | 2.75× (2.70–2.80) | 5.61× (5.50–5.71) | 3.53× (3.44–3.63) | 6.14× (6.05–6.23) | 2.60× (2.55–2.66) | 2.60× (2.55–2.66) | 0.94× (0.92–0.95) | 2.05× (2.02–2.09) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.016 s | 1,240 | 4.0 | 3.39× (3.34–3.45) | 3.96× (3.79–4.14) | 4.94× (4.57–5.34) | 5.23× (5.14–5.32) | 6.10× (6.03–6.18) | 3.42× (3.38–3.47) | 3.01× (2.84–3.20) | 2.44× (2.39–2.49) | 3.83× (3.78–3.87) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.012 s | 1,640 | 5.6 | 2.23× (2.00–2.49) | 3.32× (2.98–3.70) | 4.17× (3.76–4.62) | 3.93× (3.52–4.38) | 5.78× (5.13–6.52) | 4.16× (3.73–4.65) | 3.66× (3.34–4.01) | 2.97× (2.64–3.34) | 4.65× (4.17–5.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.015 s | 1,324 | 10.7 | 1.75× (1.62–1.89) | 2.12× (1.97–2.28) | 3.11× (2.70–3.58) | 2.35× (2.17–2.54) | 4.58× (4.22–4.97) | 3.63× (3.36–3.92) | 3.19× (2.88–3.55) | 2.59× (2.41–2.78) | 4.06× (3.76–4.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.072 s | 111 | 41.5 | 1.48× (1.45–1.51) | 3.37× (3.29–3.45) | 3.09× (3.02–3.16) | 3.02× (2.94–3.11) | 3.44× (3.37–3.52) | 3.81× (3.73–3.90) | 3.88× (3.77–3.98) | 1.42× (1.39–1.45) | 1.69× (1.63–1.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.044 s | 180 | 46.2 | 1.40× (1.29–1.51) | 3.11× (2.90–3.34) | 2.94× (2.73–3.16) | 3.70× (3.43–3.99) | 3.45× (3.21–3.70) | 6.11× (5.68–6.57) | 6.22× (5.77–6.70) | 2.28× (2.13–2.43) | 2.71× (2.50–2.94) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.035 s | 227 | 61.9 | 1.40× (1.20–1.64) | 2.72× (2.34–3.16) | 2.61× (2.28–2.98) | 3.12× (2.72–3.59) | 3.42× (3.00–3.90) | 7.28× (6.37–8.32) | 7.40× (6.49–8.44) | 2.71× (2.40–3.07) | 3.23× (2.90–3.60) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.077 s | 124 | 37.0 | 1.60× (1.56–1.63) | 4.00× (3.96–4.04) | 3.34× (3.29–3.39) | 3.35× (3.31–3.39) | 3.80× (3.74–3.87) | 4.73× (4.66–4.81) | 5.07× (4.98–5.16) | 1.70× (1.64–1.76) | 1.98× (1.96–1.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.047 s | 202 | 41.7 | 1.42× (1.30–1.56) | 3.55× (3.27–3.87) | 3.00× (2.74–3.28) | 4.12× (3.85–4.41) | 3.55× (3.22–3.90) | 7.31× (6.62–8.09) | 7.83× (7.08–8.67) | 2.63× (2.36–2.92) | 3.05× (2.76–3.38) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.038 s | 255 | 57.0 | 1.58× (1.48–1.69) | 3.09× (2.91–3.28) | 2.97× (2.78–3.17) | 3.96× (3.73–4.22) | 3.66× (3.42–3.92) | 9.49× (8.90–10.13) | 10.17× (9.53–10.85) | 3.41× (3.18–3.65) | 3.96× (3.71–4.23) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,299 | 4.2 | 0.75× (0.73–0.76) | 3.98× (3.92–4.04) | 5.50× (5.32–5.69) | 3.80× (3.74–3.86) | 9.16× (8.24–10.18) | 2.85× (2.77–2.92) | 2.88× (2.82–2.93) | 1.21× (1.18–1.23) | 2.66× (2.62–2.70) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 1,015 | 5.5 | 0.50× (0.48–0.52) | 3.08× (2.97–3.19) | 5.22× (4.95–5.50) | 2.97× (2.87–3.08) | 6.66× (6.42–6.91) | 2.20× (2.13–2.28) | 2.22× (2.17–2.28) | 0.93× (0.89–0.97) | 2.05× (1.98–2.13) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.010 s | 976 | 5.5 | 0.51× (0.49–0.52) | 3.02× (2.97–3.06) | 5.19× (5.12–5.26) | 2.94× (2.89–2.99) | 6.65× (6.36–6.95) | 2.15× (2.09–2.21) | 2.17× (2.12–2.23) | 0.91× (0.89–0.93) | 2.00× (1.97–2.04) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.035 s | 460 | 10.3 | 2.27× (2.14–2.42) | 5.11× (4.77–5.47) | 5.48× (5.09–5.91) | 5.80× (5.42–6.21) | 6.09× (5.69–6.52) | 5.95× (5.56–6.37) | 5.78× (5.37–6.23) | 1.94× (1.80–2.09) | 2.28× (2.12–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.028 s | 576 | 14.3 | 1.68× (1.53–1.85) | 3.72× (3.43–4.03) | 4.49× (4.25–4.75) | 4.70× (4.34–5.09) | 4.96× (4.65–5.29) | 7.60× (7.08–8.15) | 7.38× (6.86–7.94) | 2.48× (2.30–2.67) | 2.91× (2.78–3.05) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.025 s | 641 | 23.8 | 1.57× (1.44–1.72) | 2.85× (2.67–3.04) | 3.65× (3.46–3.86) | 3.89× (3.75–4.03) | 4.39× (4.24–4.55) | 8.62× (8.29–8.96) | 8.37× (8.07–8.69) | 2.81× (2.71–2.91) | 3.30× (3.16–3.45) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.85× (3.79–3.91) | 9.41× (9.30–9.51) | 9.84× (9.69–9.99) | 11.22× (11.06–11.37) | 10.03× (9.90–10.15) | 10.37× (10.24–10.50) | 9.81× (9.69–9.93) | 2.95× (2.91–2.99) | 3.37× (3.32–3.43) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.91× (2.87–2.94) | 7.18× (7.11–7.24) | 7.60× (7.53–7.68) | 8.80× (8.73–8.88) | 7.59× (7.52–7.67) | 7.76× (7.65–7.87) | 7.34× (7.28–7.40) | 2.21× (2.18–2.23) | 2.52× (2.49–2.56) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.22× (4.10–4.35) | 8.03× (7.84–8.23) | 8.87× (8.64–9.10) | 9.94× (9.77–10.12) | 8.82× (8.68–8.96) | 7.39× (7.22–7.56) | 6.99× (6.87–7.12) | 2.10× (2.07–2.14) | 2.40× (2.35–2.46) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.68–0.70) | 3.42× (3.35–3.50) | 4.29× (4.23–4.35) | 3.90× (3.80–4.00) | 6.75× (6.59–6.91) | 2.92× (2.87–2.96) | 2.91× (2.86–2.96) | 1.11× (1.09–1.13) | 2.06× (2.02–2.10) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.53–0.56) | 2.63× (2.57–2.69) | 4.65× (4.53–4.78) | 3.22× (3.07–3.38) | 5.41× (5.29–5.53) | 2.37× (2.31–2.44) | 2.37× (2.32–2.42) | 0.91× (0.88–0.93) | 1.68× (1.65–1.71) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.54) | 2.85× (2.81–2.89) | 4.73× (4.62–4.85) | 3.23× (3.16–3.31) | 5.50× (5.42–5.58) | 2.39× (2.35–2.44) | 2.39× (2.35–2.43) | 0.91× (0.90–0.93) | 1.69× (1.66–1.73) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.19× (3.14–3.24) | 3.57× (3.51–3.62) | 4.37× (4.09–4.67) | 4.86× (4.78–4.95) | 5.66× (5.59–5.73) | 3.22× (3.17–3.26) | 2.85× (2.67–3.04) | 2.32× (2.27–2.37) | 3.10× (3.06–3.15) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.37× (2.23–2.51) | 2.93× (2.74–3.14) | 3.28× (3.06–3.51) | 3.64× (3.44–3.85) | 4.17× (3.89–4.47) | 2.26× (2.13–2.40) | 2.01× (1.97–2.04) | 1.63× (1.53–1.74) | 2.18× (2.05–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.02× (1.93–2.10) | 1.95× (1.85–2.04) | 2.38× (2.10–2.69) | 2.31× (2.27–2.36) | 2.51× (2.42–2.61) | 1.21× (1.16–1.25) | 1.07× (1.00–1.14) | 0.87× (0.84–0.90) | 1.16× (1.13–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.45–1.50) | 3.28× (3.20–3.35) | 2.97× (2.90–3.04) | 2.98× (2.90–3.07) | 3.40× (3.32–3.47) | 3.75× (3.67–3.84) | 3.82× (3.71–3.92) | 1.41× (1.38–1.44) | 1.60× (1.54–1.66) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.39–1.45) | 3.08× (3.05–3.11) | 2.71× (2.67–2.74) | 3.56× (3.50–3.62) | 3.07× (3.05–3.09) | 3.40× (3.35–3.45) | 3.46× (3.40–3.51) | 1.28× (1.26–1.29) | 1.45× (1.41–1.49) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.45× (1.27–1.64) | 2.73× (2.38–3.14) | 2.26× (2.02–2.52) | 2.97× (2.65–3.33) | 2.76× (2.45–3.12) | 2.38× (2.12–2.67) | 2.42× (2.16–2.71) | 0.89× (0.80–1.00) | 1.01× (0.93–1.11) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.55–1.62) | 3.91× (3.89–3.93) | 3.24× (3.19–3.29) | 3.31× (3.27–3.35) | 3.75× (3.68–3.81) | 4.66× (4.58–4.73) | 4.99× (4.90–5.08) | 1.69× (1.63–1.75) | 1.88× (1.86–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.46× (1.44–1.47) | 3.58× (3.52–3.63) | 2.90× (2.85–2.95) | 4.03× (3.96–4.09) | 3.35× (3.30–3.40) | 4.14× (4.08–4.21) | 4.44× (4.38–4.50) | 1.50× (1.45–1.56) | 1.67× (1.64–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.65× (1.54–1.77) | 3.22× (3.03–3.42) | 2.41× (2.27–2.56) | 3.50× (3.27–3.73) | 3.09× (2.87–3.33) | 2.95× (2.75–3.17) | 3.16× (2.94–3.40) | 1.07× (0.98–1.16) | 1.19× (1.11–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.79–0.81) | 3.03× (2.97–3.09) | 4.04× (3.86–4.23) | 3.37× (3.31–3.43) | 7.90× (7.10–8.79) | 2.57× (2.51–2.64) | 2.60× (2.54–2.66) | 1.19× (1.17–1.21) | 1.83× (1.74–1.92) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.54–0.58) | 2.21× (2.12–2.30) | 3.73× (3.63–3.84) | 2.61× (2.54–2.69) | 5.59× (5.42–5.76) | 1.93× (1.87–1.98) | 1.94× (1.90–1.98) | 0.89× (0.86–0.92) | 1.37× (1.29–1.46) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.53–0.56) | 2.45× (2.21–2.71) | 3.74× (3.65–3.84) | 2.66× (2.62–2.71) | 5.74× (5.51–5.99) | 1.94× (1.89–1.99) | 1.95× (1.90–2.01) | 0.90× (0.88–0.91) | 1.38× (1.31–1.45) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.21× (2.08–2.36) | 4.79× (4.45–5.15) | 5.19× (4.83–5.58) | 5.59× (5.20–6.00) | 5.86× (5.46–6.29) | 5.73× (5.34–6.15) | 5.57× (5.15–6.01) | 1.90× (1.76–2.05) | 2.11× (1.96–2.28) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.71× (1.69–1.74) | 3.71× (3.56–3.86) | 4.01× (3.91–4.11) | 4.66× (4.58–4.75) | 4.38× (4.25–4.52) | 4.20× (4.08–4.32) | 4.08× (3.95–4.21) | 1.39× (1.36–1.42) | 1.55× (1.50–1.60) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.66× (1.53–1.80) | 2.76× (2.71–2.81) | 3.02× (2.93–3.10) | 3.43× (3.32–3.54) | 3.28× (3.18–3.37) | 2.59× (2.51–2.66) | 2.51× (2.44–2.58) | 0.86× (0.84–0.88) | 0.95× (0.92–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.55) | 0.59× (0.58–0.61) | 1.69× (1.69–1.70) | 1.39× (1.36–1.43) | 19.14× (19.10–19.18) | 0.47× (0.47–0.47) | 0.49× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.33–0.36) | 0.58× (0.48–0.69) | 0.71× (0.68–0.73) | 0.61× (0.59–0.63) | 5.67× (5.48–5.86) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.83–0.85) | 1.22× (1.02–1.47) | 1.48× (1.45–1.51) | 1.31× (1.28–1.34) | 8.69× (8.59–8.80) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.81–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.93) | 4.79× (4.78–4.79) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.58× (0.56–0.59) | 2.19× (2.18–2.21) | 0.86× (0.85–0.87) | 10.36× (10.29–10.43) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.68× (0.65–0.70) | 0.71× (0.64–0.78) | 1.58× (1.54–1.62) | 0.80× (0.78–0.83) | 5.73× (5.59–5.88) | 0.47× (0.46–0.48) | 0.49× (0.48–0.50) | 0.53× (0.52–0.55) | 0.26× (0.25–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.63× (0.59–0.68) | 0.72× (0.69–0.75) | 1.15× (1.10–1.20) | 0.71× (0.68–0.74) | 3.35× (3.20–3.50) | 0.26× (0.25–0.28) | 0.28× (0.26–0.29) | 0.30× (0.29–0.31) | 0.15× (0.14–0.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.29× (5.28–5.30) | 0.34× (0.33–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.46× (0.45–0.47) | 0.98× (0.97–1.00) | 0.79× (0.77–0.81) | 3.42× (3.38–3.46) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.71× (0.69–0.73) | 0.50× (0.48–0.51) | 0.95× (0.93–0.97) | 0.92× (0.89–0.94) | 2.78× (2.73–2.83) | 0.17× (0.16–0.17) | 0.18× (0.18–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.32× (5.30–5.33) | 0.34× (0.33–0.34) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.42× (0.41–0.43) | 0.92× (0.90–0.94) | 0.78× (0.75–0.81) | 3.16× (3.10–3.22) | 0.20× (0.20–0.20) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 49 MB | 0.66× (0.64–0.67) | 0.53× (0.50–0.57) | 0.88× (0.86–0.89) | 0.89× (0.85–0.93) | 2.52× (2.48–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.46× (0.45–0.46) | 0.26× (0.25–0.27) | 1.28× (1.27–1.28) | 0.92× (0.92–0.92) | 6.40× (6.38–6.42) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.90× (0.90–0.91) | 6.12× (6.11–6.14) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.22–0.24) | 1.83× (1.82–1.84) | 0.88× (0.88–0.89) | 6.08× (6.05–6.10) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.52) | 0.42× (0.42–0.43) | 1.54× (1.53–1.55) | 0.74× (0.74–0.75) | 7.13× (7.09–7.18) | 0.44× (0.44–0.44) | 0.47× (0.46–0.47) | 0.70× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.53) | 0.48× (0.43–0.53) | 1.16× (1.12–1.20) | 0.78× (0.75–0.81) | 3.83× (3.70–3.95) | 0.24× (0.23–0.24) | 0.25× (0.24–0.26) | 0.37× (0.36–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.48–0.52) | 0.46× (0.43–0.50) | 0.91× (0.89–0.93) | 0.75× (0.73–0.77) | 2.34× (2.28–2.40) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 959 | 1.05 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,321 | 1.41 | 1.34× (1.32–1.36) | 69% | 1.02× (1.01–1.03) | 1.01× (1.00–1.02) |
| 4: all 4 CPUs, sharing SMT siblings | 2,270 | 1.48 | 1.40× (1.37–1.44) | 60% | 1.20× (1.19–1.21) | 1.54× (1.51–1.57) |

**Best:** mibz2 at 4 threads (2,270 MB/s); lbzip2 at 4 threads (322 MB/s); pbz2 at 4 threads (525 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.85, mibz2 4t 1.17, lbzip2 1t 0.07, lbzip2 2t 0.31, lbzip2 4t 0.43, pbz2 1t 0.00, pbz2 2t 0.48, pbz2 4t 0.57. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 20%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.21 | 0.01 | 0.06 | 0.092 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4509 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 35.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.68 | 10.2% |
| MTF + RLE2 | 1.47 | 22.1% |
| T-vector build | 1.30 | 19.6% |
| walk (the one each build uses) | 2.87 | 43.3% |
| of which: segment assembly | 0.11 | 1.7% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.25 | 3.8% |
| **total** | 6.64 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.284 | 0.691 | (in its total) | 2.45× (2.42–2.49) |  |
| walk | 0.608 | 1.560 | (in its total) | 2.58× (2.54–2.62) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.025 | 0.029 | (in its total) | 1.17× (1.14–1.19) |  |
| inverse BWT, total | 0.916 | 2.279 | 1.246 | 2.50× (2.47–2.54) | 1.37× (1.35–1.38) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 32m07s ± 3m55s |
| 4 threads | 13m27s ± 1m54s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m38s ± 1m06s |
| the scanner alone (its serial part) | 4m22s ± 0.00s |
| the workers alone, over 4 | 7m38s ± 1m06s |

At 4 threads the workers bound it. Per byte: the scanner 2.5 ns a byte of bz2, the workers 1.00 ns a byte of output at 4 threads (CPU, summed over them), 0.91 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4508.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

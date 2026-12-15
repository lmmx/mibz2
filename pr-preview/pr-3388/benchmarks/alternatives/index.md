# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3388/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`bfb96a7`](<https://github.com/lmmx/mibz2/commit/bfb96a76bc671e38e7f077a4c6016e1bb5fd8fee>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49422099230>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.477 s | 440 | 7.1 | 3.49× (3.45–3.54) | 7.65× (7.51–7.78) | 8.20× (8.02–8.37) | 9.23× (9.11–9.34) | 8.18× (8.06–8.30) | 8.78× (8.72–8.85) | 8.35× (8.23–8.47) | 2.65× (2.60–2.70) | 2.43× (2.40–2.46) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.283 s | 741 | 8.0 | 3.29× (3.13–3.45) | 6.82× (6.40–7.26) | 8.31× (7.94–8.69) | 8.35× (8.04–8.68) | 7.39× (7.10–7.69) | 14.58× (13.84–15.37) | 13.87× (13.19–14.58) | 4.40× (4.19–4.62) | 4.03× (3.83–4.25) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.230 s | 912 | 12.8 | 3.78× (3.62–3.94) | 6.54× (6.29–6.81) | 7.66× (7.39–7.94) | 7.51× (7.20–7.83) | 7.24× (6.98–7.51) | 18.35× (18.07–18.64) | 17.45× (17.27–17.63) | 5.54× (5.46–5.62) | 5.08× (5.01–5.14) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,031 | 3.3 | 0.64× (0.62–0.65) | 3.63× (3.52–3.74) | 4.89× (4.73–5.05) | 4.11× (4.01–4.22) | 6.86× (6.71–7.00) | 3.07× (3.00–3.14) | 3.07× (2.99–3.15) | 1.30× (1.28–1.33) | 1.05× (1.02–1.09) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 893 | 3.9 | 0.53× (0.52–0.54) | 2.72× (2.66–2.79) | 5.68× (5.55–5.82) | 3.63× (3.55–3.70) | 5.91× (5.78–6.05) | 2.68× (2.63–2.73) | 2.68× (2.62–2.73) | 1.14× (1.10–1.18) | 0.92× (0.90–0.94) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 862 | 4.0 | 0.52× (0.51–0.54) | 2.75× (2.65–2.86) | 5.55× (5.41–5.70) | 3.53× (3.48–3.58) | 5.83× (5.76–5.90) | 2.62× (2.58–2.65) | 2.61× (2.57–2.66) | 1.11× (1.08–1.14) | 0.90× (0.88–0.92) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.036 s | 549 | 5.9 | 3.11× (3.08–3.14) | 3.64× (3.54–3.75) | 4.21× (4.12–4.30) | 4.84× (4.76–4.92) | 5.21× (5.10–5.32) | 3.96× (3.88–4.04) | 3.20× (3.13–3.28) | 2.38× (2.34–2.42) | 2.27× (2.24–2.30) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 820 | 7.5 | 2.43× (2.13–2.78) | 3.13× (2.75–3.57) | 4.25× (3.75–4.83) | 4.09× (3.44–4.86) | 5.23× (4.60–5.94) | 5.64× (4.94–6.44) | 4.56× (4.00–5.21) | 3.39× (2.97–3.88) | 3.23× (2.83–3.69) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 812 | 13.6 | 2.35× (2.26–2.45) | 2.20× (2.10–2.30) | 3.26× (3.09–3.44) | 2.80× (2.61–3.01) | 4.55× (4.40–4.71) | 5.91× (5.70–6.13) | 4.78× (4.62–4.95) | 3.56× (3.44–3.68) | 3.38× (3.29–3.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.139 s | 57 | 54.7 | 1.49× (1.48–1.50) | 2.95× (2.91–3.00) | 2.65× (2.59–2.71) | 2.66× (2.64–2.69) | 3.00× (2.97–3.02) | 3.39× (3.35–3.43) | 3.47× (3.43–3.51) | 1.52× (1.50–1.54) | 1.52× (1.49–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.082 s | 98 | 59.1 | 1.43× (1.35–1.51) | 2.84× (2.68–3.00) | 2.68× (2.54–2.84) | 3.45× (3.23–3.67) | 3.18× (3.01–3.36) | 5.67× (5.35–6.01) | 5.79× (5.48–6.13) | 2.55× (2.39–2.71) | 2.54× (2.37–2.73) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.065 s | 123 | 78.5 | 1.66× (1.63–1.70) | 2.84× (2.77–2.92) | 2.79× (2.68–2.90) | 3.40× (3.31–3.50) | 3.43× (3.34–3.53) | 7.28× (7.11–7.46) | 7.44× (7.28–7.60) | 3.27× (3.18–3.36) | 3.27× (3.17–3.36) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.153 s | 63 | 50.1 | 1.52× (1.44–1.60) | 3.33× (3.15–3.51) | 2.75× (2.62–2.89) | 2.86× (2.72–3.01) | 3.21× (3.05–3.39) | 4.09× (3.87–4.32) | 4.26× (4.04–4.50) | 1.75× (1.66–1.85) | 1.75× (1.65–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.087 s | 111 | 54.7 | 1.53× (1.47–1.60) | 3.33× (3.25–3.42) | 2.99× (2.93–3.05) | 4.10× (4.01–4.19) | 3.50× (3.45–3.54) | 7.36× (7.25–7.47) | 7.67× (7.55–7.80) | 3.15× (3.09–3.20) | 3.16× (3.10–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.071 s | 134 | 76.1 | 1.73× (1.66–1.81) | 3.20× (3.07–3.34) | 2.98× (2.80–3.18) | 3.85× (3.69–4.02) | 3.51× (3.36–3.66) | 8.88× (8.54–9.22) | 9.25× (8.90–9.61) | 3.79× (3.65–3.94) | 3.81× (3.64–3.97) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 826 | 4.3 | 0.73× (0.72–0.75) | 3.38× (3.33–3.43) | 4.94× (4.87–5.02) | 3.83× (3.78–3.87) | 8.02× (7.91–8.13) | 2.86× (2.82–2.89) | 2.88× (2.83–2.92) | 1.25× (1.23–1.27) | 1.71× (1.68–1.74) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 649 | 5.5 | 0.51× (0.50–0.52) | 2.66× (2.60–2.73) | 4.88× (4.68–5.08) | 3.02× (2.96–3.09) | 6.31× (6.18–6.44) | 2.24× (2.20–2.28) | 2.26× (2.21–2.30) | 0.98× (0.96–1.00) | 1.34× (1.31–1.37) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.016 s | 639 | 5.5 | 0.51× (0.50–0.52) | 2.63× (2.60–2.67) | 4.87× (4.64–5.12) | 2.97× (2.93–3.01) | 6.14× (6.05–6.24) | 2.21× (2.18–2.23) | 2.23× (2.19–2.26) | 0.97× (0.95–0.98) | 1.32× (1.30–1.34) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.068 s | 234 | 13.6 | 2.23× (2.17–2.30) | 4.44× (4.30–4.58) | 5.16× (5.00–5.33) | 5.34× (5.17–5.51) | 5.30× (5.13–5.46) | 5.52× (5.34–5.71) | 5.37× (5.21–5.54) | 1.82× (1.77–1.88) | 1.76× (1.71–1.82) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.048 s | 331 | 18.0 | 1.78× (1.72–1.85) | 3.61× (3.49–3.74) | 4.68× (4.50–4.86) | 4.99× (4.74–5.25) | 4.71× (4.58–4.84) | 7.88× (7.65–8.11) | 7.66× (7.42–7.90) | 2.60× (2.51–2.68) | 2.52× (2.44–2.59) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 388 | 27.7 | 1.90× (1.86–1.95) | 3.37× (3.02–3.76) | 4.31× (4.13–4.49) | 4.52× (4.38–4.67) | 4.66× (4.54–4.78) | 9.30× (9.10–9.51) | 9.05× (8.88–9.22) | 3.07× (3.01–3.12) | 2.97× (2.92–3.02) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.48× (3.44–3.53) | 7.61× (7.48–7.75) | 8.16× (7.99–8.34) | 9.20× (9.08–9.31) | 8.16× (8.04–8.28) | 8.75× (8.69–8.82) | 8.32× (8.20–8.45) | 2.64× (2.60–2.69) | 2.41× (2.38–2.44) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.23× (3.19–3.28) | 7.15× (7.05–7.24) | 8.05× (7.83–8.28) | 8.90× (8.69–9.10) | 7.54× (7.37–7.71) | 7.83× (7.73–7.93) | 7.45× (7.36–7.54) | 2.37× (2.32–2.42) | 2.16× (2.13–2.18) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.57× (3.46–3.68) | 6.83× (6.55–7.13) | 7.22× (6.93–7.53) | 7.83× (7.49–8.18) | 6.91× (6.61–7.22) | 4.89× (4.80–4.98) | 4.65× (4.57–4.73) | 1.48× (1.45–1.50) | 1.35× (1.33–1.37) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.65–0.69) | 3.10× (3.04–3.17) | 4.32× (4.23–4.40) | 3.85× (3.75–3.95) | 6.37× (6.23–6.51) | 2.90× (2.83–2.96) | 2.89× (2.82–2.97) | 1.28× (1.25–1.30) | 0.98× (0.95–1.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.70× (2.64–2.75) | 4.93× (4.84–5.03) | 3.36× (3.29–3.43) | 5.42× (5.30–5.55) | 2.49× (2.44–2.54) | 2.49× (2.43–2.54) | 1.10× (1.06–1.13) | 0.84× (0.83–0.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.56) | 3.04× (2.99–3.09) | 4.86× (4.78–4.94) | 3.31× (3.26–3.37) | 5.39× (5.31–5.46) | 2.46× (2.43–2.49) | 2.46× (2.42–2.50) | 1.08× (1.05–1.11) | 0.83× (0.81–0.85) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.01× (2.99–3.04) | 3.38× (3.30–3.46) | 3.99× (3.92–4.06) | 4.66× (4.59–4.74) | 5.02× (4.91–5.12) | 3.82× (3.74–3.90) | 3.10× (3.03–3.17) | 2.32× (2.28–2.36) | 2.13× (2.08–2.17) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.51× (2.42–2.60) | 2.87× (2.76–2.99) | 3.37× (3.23–3.52) | 3.71× (3.57–3.87) | 4.03× (3.88–4.20) | 2.98× (2.84–3.11) | 2.42× (2.31–2.53) | 1.81× (1.73–1.88) | 1.66× (1.59–1.73) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.28× (2.18–2.39) | 1.92× (1.84–2.00) | 2.40× (2.32–2.49) | 2.46× (2.28–2.66) | 2.44× (2.33–2.55) | 1.64× (1.58–1.71) | 1.33× (1.28–1.39) | 1.00× (0.96–1.03) | 0.91× (0.88–0.95) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.47–1.50) | 2.90× (2.86–2.95) | 2.59× (2.53–2.64) | 2.64× (2.62–2.67) | 2.97× (2.95–3.00) | 3.36× (3.32–3.40) | 3.44× (3.39–3.48) | 1.52× (1.50–1.54) | 1.48× (1.46–1.50) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.42–1.45) | 2.84× (2.82–2.86) | 2.50× (2.47–2.52) | 3.30× (3.24–3.35) | 2.85× (2.81–2.88) | 3.11× (3.07–3.16) | 3.18× (3.15–3.21) | 1.41× (1.39–1.43) | 1.37× (1.35–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.78× (1.74–1.83) | 3.04× (2.98–3.11) | 2.57× (2.48–2.67) | 3.32× (3.24–3.40) | 2.98× (2.88–3.09) | 2.35× (2.29–2.41) | 2.40× (2.35–2.45) | 1.06× (1.03–1.09) | 1.03× (1.00–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.51× (1.44–1.59) | 3.27× (3.09–3.46) | 2.70× (2.57–2.84) | 2.84× (2.71–2.99) | 3.19× (3.02–3.36) | 4.06× (3.84–4.28) | 4.23× (4.00–4.46) | 1.74× (1.65–1.84) | 1.71× (1.62–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.45–1.58) | 3.27× (3.23–3.31) | 2.72× (2.65–2.79) | 3.76× (3.71–3.81) | 3.09× (3.08–3.11) | 3.80× (3.76–3.84) | 3.96× (3.91–4.01) | 1.63× (1.61–1.65) | 1.60× (1.58–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.88× (1.82–1.94) | 3.49× (3.37–3.62) | 2.72× (2.57–2.88) | 3.60× (3.47–3.73) | 3.15× (3.02–3.28) | 2.78× (2.69–2.87) | 2.89× (2.80–2.99) | 1.19× (1.15–1.23) | 1.17× (1.14–1.21) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.75–0.78) | 2.78× (2.75–2.82) | 4.05× (3.99–4.11) | 3.48× (3.43–3.52) | 7.14× (7.02–7.26) | 2.63× (2.59–2.66) | 2.64× (2.60–2.69) | 1.22× (1.20–1.25) | 0.96× (0.94–0.98) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.57) | 2.14× (2.09–2.19) | 4.03× (3.97–4.09) | 2.76× (2.70–2.81) | 5.54× (5.44–5.65) | 2.03× (1.99–2.06) | 2.04× (2.00–2.08) | 0.94× (0.93–0.96) | 0.74× (0.73–0.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.53–0.55) | 2.47× (2.43–2.51) | 4.03× (3.97–4.09) | 2.78× (2.75–2.81) | 5.53× (5.46–5.60) | 2.04× (2.02–2.07) | 2.06× (2.03–2.08) | 0.95× (0.94–0.97) | 0.74× (0.73–0.75) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.20× (2.13–2.27) | 4.32× (4.18–4.46) | 4.99× (4.84–5.15) | 5.23× (5.07–5.40) | 5.19× (5.03–5.35) | 5.41× (5.23–5.59) | 5.26× (5.11–5.42) | 1.80× (1.75–1.86) | 1.67× (1.63–1.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.81× (1.79–1.83) | 3.56× (3.49–3.62) | 4.25× (4.20–4.31) | 4.71× (4.65–4.76) | 4.12× (4.08–4.16) | 4.17× (4.11–4.24) | 4.06× (3.99–4.12) | 1.39× (1.37–1.41) | 1.29× (1.27–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.01× (1.97–2.05) | 3.44× (3.19–3.71) | 3.78× (3.66–3.90) | 4.00× (3.89–4.11) | 3.68× (3.58–3.77) | 2.71× (2.66–2.76) | 2.63× (2.59–2.68) | 0.90× (0.89–0.92) | 0.84× (0.82–0.85) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.27× (0.27–0.27) | 1.01× (1.00–1.01) | 0.81× (0.81–0.81) | 11.38× (11.36–11.40) | 0.28× (0.28–0.28) | 0.30× (0.30–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.43× (0.37–0.49) | 0.73× (0.71–0.75) | 0.63× (0.61–0.64) | 5.86× (5.71–6.01) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 81 MB | 0.37× (0.35–0.39) | 0.53× (0.45–0.61) | 0.65× (0.62–0.69) | 0.58× (0.55–0.61) | 3.83× (3.66–4.01) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.83× (4.83–4.84) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.93–0.93) | 4.80× (4.79–4.81) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.93× (0.92–0.93) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.69–0.70) | 0.56× (0.53–0.58) | 2.23× (2.21–2.25) | 0.87× (0.85–0.88) | 10.53× (10.45–10.61) | 0.87× (0.86–0.88) | 0.90× (0.89–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.78× (0.71–0.85) | 1.70× (1.67–1.73) | 0.87× (0.85–0.88) | 6.18× (6.07–6.30) | 0.51× (0.50–0.52) | 0.53× (0.51–0.54) | 0.57× (0.56–0.58) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.68–0.73) | 0.74× (0.68–0.82) | 1.24× (1.19–1.28) | 0.77× (0.74–0.79) | 3.73× (3.64–3.83) | 0.30× (0.29–0.31) | 0.31× (0.30–0.32) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.15× (1.15–1.16) | 0.72× (0.72–0.73) | 5.11× (5.10–5.12) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.50) | 0.39× (0.37–0.41) | 0.86× (0.84–0.87) | 0.66× (0.64–0.68) | 2.97× (2.93–3.02) | 0.19× (0.19–0.19) | 0.20× (0.20–0.20) | 0.30× (0.29–0.30) | 0.15× (0.15–0.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.65× (0.63–0.68) | 0.46× (0.45–0.47) | 0.88× (0.86–0.90) | 0.83× (0.81–0.85) | 2.57× (2.50–2.63) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.16× (1.16–1.17) | 0.83× (0.82–0.83) | 5.16× (5.14–5.17) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 44 MB | 0.45× (0.44–0.46) | 0.33× (0.31–0.36) | 0.80× (0.78–0.81) | 0.66× (0.63–0.68) | 2.72× (2.69–2.76) | 0.17× (0.17–0.18) | 0.18× (0.18–0.18) | 0.27× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.49) | 0.80× (0.79–0.81) | 0.80× (0.78–0.83) | 2.30× (2.27–2.33) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.46× (0.45–0.46) | 0.24× (0.24–0.24) | 1.27× (1.27–1.28) | 0.91× (0.91–0.92) | 6.39× (6.37–6.41) | 0.43× (0.43–0.43) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.91× (0.91–0.91) | 6.13× (6.11–6.15) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.90× (0.89–0.91) | 6.13× (6.10–6.16) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.73× (0.72–0.74) | 7.02× (6.99–7.05) | 0.44× (0.43–0.44) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.46–0.50) | 0.42× (0.38–0.47) | 1.06× (1.01–1.10) | 0.73× (0.69–0.77) | 3.55× (3.40–3.71) | 0.22× (0.21–0.23) | 0.23× (0.22–0.24) | 0.35× (0.33–0.36) | 0.17× (0.16–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.49–0.52) | 0.49× (0.44–0.55) | 0.91× (0.89–0.94) | 0.76× (0.72–0.79) | 2.35× (2.27–2.42) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 440 | 2.28 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 741 | 2.58 | 1.12× (1.10–1.13) | 83% | 1.05× (1.03–1.07) | 1.04× (1.02–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 912 | 4.12 | 1.79× (1.76–1.83) | 52% | 1.61× (1.52–1.70) | 1.83× (1.76–1.91) |

**Best:** mibz2 at 4 threads (912 MB/s); lbzip2 at 4 threads (142 MB/s); pbz2 at 4 threads (249 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 0.97, lbzip2 1t 0.05, lbzip2 2t 0.18, lbzip2 4t 0.32, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.39. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 8%, mibz2 4t 9%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.07 | 0.70 | 0.02 | 0.08 | 0.230 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3103 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m09s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.77 | 7.5% |
| MTF + RLE2 | 1.67 | 16.2% |
| T-vector build | 1.66 | 16.1% |
| walk (the one each build uses) | 5.85 | 56.8% |
| of which: segment assembly | 0.32 | 3.1% |
| RLE1 | 0.22 | 2.1% |
| CRC | 0.14 | 1.4% |
| **total** | 10.30 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.513 | 1.341 | (in its total) | 2.62× (2.61–2.63) |  |
| walk | 1.701 | 3.132 | (in its total) | 1.84× (1.83–1.86) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.099 | 0.102 | (in its total) | 1.03× (1.00–1.06) |  |
| inverse BWT, total | 2.313 | 4.575 | 2.422 | 1.98× (1.96–2.00) | 1.06× (1.03–1.10) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h09m ± 8m30s |
| 4 threads | 33m28s ± 4m43s |
| 4 threads, the sample's overlap gap as a fixed cost | 25m28s ± 3m38s |
| the scanner alone (its serial part) | 9m36s ± 32.2s |
| the workers alone, over 4 | 25m28s ± 3m38s |

At 4 threads the workers bound it. Per byte: the scanner 5.6 ns a byte of bz2, the workers 3.34 ns a byte of output at 4 threads (CPU, summed over them), 1.98 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3103.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

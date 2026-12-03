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

The latest record: [`2fceb66`](<https://github.com/lmmx/mibz2/commit/2fceb6690fcb89e128d815e7789464fede10ce3e>) (2026-12-03).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/47185936353>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.338 s | 621 | 6.8 | 3.88× (3.85–3.91) | 9.22× (9.14–9.30) | 9.47× (9.26–9.69) | 10.49× (10.34–10.65) | 10.01× (9.94–10.08) | 10.08× (9.90–10.26) | 9.85× (9.72–9.98) | 2.95× (2.91–2.98) | 2.70× (2.69–2.71) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.208 s | 1,007 | 7.8 | 3.59× (3.38–3.82) | 7.95× (7.60–8.32) | 9.49× (9.05–9.94) | 9.10× (8.74–9.48) | 8.57× (8.26–8.89) | 16.34× (15.49–17.24) | 15.96× (15.34–16.61) | 4.78× (4.57–5.00) | 4.38× (4.19–4.58) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.168 s | 1,249 | 12.2 | 3.60× (3.48–3.72) | 6.94× (6.73–7.16) | 7.87× (7.64–8.10) | 7.74× (7.52–7.97) | 7.96× (7.73–8.20) | 20.05× (19.36–20.77) | 19.59× (19.04–20.16) | 5.86× (5.69–6.04) | 5.38× (5.23–5.53) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.010 s | 2,010 | 2.3 | 0.79× (0.71–0.89) | 4.74× (4.25–5.29) | 5.99× (5.31–6.76) | 5.03× (4.50–5.62) | 9.11× (8.14–10.19) | 3.93× (3.52–4.38) | 3.96× (3.55–4.42) | 1.45× (1.27–1.65) | 1.92× (1.72–2.14) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,227 | 3.8 | 0.54× (0.50–0.58) | 3.20× (2.96–3.46) | 5.99× (5.50–6.52) | 3.50× (3.23–3.80) | 6.27× (5.77–6.81) | 2.63× (2.43–2.85) | 2.65× (2.46–2.87) | 0.97× (0.90–1.04) | 1.28× (1.19–1.39) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,324 | 3.5 | 0.58× (0.55–0.61) | 3.40× (3.21–3.60) | 6.27× (5.88–6.70) | 3.70× (3.50–3.92) | 6.53× (6.14–6.94) | 2.79× (2.64–2.96) | 2.82× (2.66–2.98) | 1.03× (0.94–1.12) | 1.36× (1.29–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.025 s | 787 | 5.6 | 3.10× (2.99–3.21) | 3.67× (3.62–3.72) | 4.45× (4.33–4.58) | 4.92× (4.74–5.12) | 5.55× (5.46–5.64) | 3.59× (3.51–3.67) | 3.30× (3.23–3.36) | 2.35× (2.32–2.39) | 2.50× (2.43–2.57) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,057 | 7.1 | 2.32× (2.06–2.62) | 3.23× (2.59–4.02) | 4.19× (3.68–4.77) | 3.94× (3.43–4.54) | 5.25× (4.69–5.89) | 4.86× (4.29–5.51) | 4.47× (3.94–5.05) | 3.19× (2.85–3.58) | 3.38× (3.05–3.75) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.016 s | 1,225 | 11.9 | 2.25× (2.15–2.36) | 2.32× (2.11–2.56) | 3.69× (3.40–3.99) | 3.01× (2.78–3.26) | 4.99× (4.72–5.28) | 5.61× (5.19–6.06) | 5.15× (4.75–5.59) | 3.68× (3.42–3.96) | 3.91× (3.58–4.26) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.096 s | 84 | 50.7 | 1.51× (1.47–1.54) | 3.51× (3.42–3.61) | 3.19× (3.10–3.28) | 3.30× (3.22–3.39) | 3.66× (3.55–3.78) | 3.96× (3.88–4.05) | 4.08× (4.00–4.17) | 1.37× (1.35–1.40) | 1.37× (1.34–1.40) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 138 | 56.0 | 1.43× (1.29–1.60) | 3.22× (2.94–3.52) | 3.09× (2.81–3.40) | 3.84× (3.48–4.23) | 3.58× (3.27–3.93) | 6.35× (5.82–6.93) | 6.54× (5.96–7.18) | 2.20× (2.01–2.41) | 2.19× (1.99–2.41) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.045 s | 177 | 75.7 | 1.59× (1.53–1.66) | 3.20× (3.10–3.29) | 3.16× (3.04–3.29) | 3.94× (3.75–4.13) | 3.88× (3.75–4.01) | 8.43× (8.19–8.67) | 8.68× (8.43–8.94) | 2.92× (2.84–3.00) | 2.91× (2.83–2.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.107 s | 90 | 47.2 | 1.56× (1.55–1.58) | 3.87× (3.84–3.90) | 3.39× (3.36–3.42) | 3.50× (3.47–3.52) | 3.87× (3.83–3.92) | 4.68× (4.65–4.71) | 5.01× (4.99–5.04) | 1.61× (1.60–1.61) | 1.63× (1.60–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 152 | 52.6 | 1.54× (1.33–1.79) | 3.58× (3.41–3.77) | 3.33× (3.15–3.52) | 4.49× (4.19–4.82) | 3.81× (3.61–4.02) | 7.86× (7.50–8.24) | 8.42× (8.03–8.83) | 2.70× (2.57–2.83) | 2.74× (2.59–2.89) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 183 | 74.7 | 1.57× (1.53–1.62) | 3.31× (3.10–3.52) | 3.11× (2.97–3.26) | 4.08× (3.89–4.29) | 3.69× (3.48–3.91) | 9.36× (8.94–9.81) | 10.03× (9.57–10.51) | 3.21× (3.07–3.36) | 3.26× (3.12–3.42) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.007 s | 1,471 | 3.2 | 0.89× (0.84–0.93) | 4.56× (4.34–4.79) | 6.42× (6.09–6.76) | 4.77× (4.51–5.05) | 10.74× (10.17–11.35) | 3.63× (3.44–3.83) | 3.69× (3.50–3.88) | 1.41× (1.35–1.47) | 1.55× (1.48–1.63) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 893 | 5.3 | 0.54× (0.49–0.58) | 2.88× (2.69–3.07) | 5.34× (4.92–5.81) | 2.99× (2.78–3.21) | 6.78× (6.32–7.26) | 2.27× (2.08–2.48) | 2.31× (2.11–2.52) | 0.88× (0.80–0.96) | 0.97× (0.91–1.04) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 943 | 5.1 | 0.55× (0.52–0.58) | 2.99× (2.74–3.26) | 5.35× (4.95–5.78) | 3.07× (2.87–3.29) | 6.82× (6.50–7.15) | 2.28× (2.16–2.41) | 2.32× (2.20–2.44) | 0.88× (0.84–0.93) | 0.98× (0.93–1.03) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.048 s | 332 | 12.9 | 2.38× (2.35–2.40) | 5.17× (5.00–5.34) | 5.73× (5.66–5.80) | 5.79× (5.71–5.87) | 6.15× (6.07–6.23) | 5.99× (5.92–6.06) | 5.97× (5.90–6.04) | 1.91× (1.89–1.92) | 1.90× (1.88–1.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 449 | 17.7 | 1.67× (1.47–1.90) | 3.94× (3.40–4.55) | 4.42× (3.94–4.96) | 4.74× (4.18–5.37) | 4.81× (4.29–5.39) | 7.68× (6.84–8.63) | 7.65× (6.80–8.60) | 2.45× (2.18–2.74) | 2.44× (2.17–2.74) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.029 s | 540 | 27.2 | 1.87× (1.81–1.93) | 3.52× (3.35–3.70) | 4.42× (4.27–4.59) | 4.68× (4.53–4.84) | 4.98× (4.85–5.10) | 9.84× (9.61–10.08) | 9.80× (9.57–10.04) | 3.13× (3.07–3.20) | 3.12× (3.05–3.20) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.87× (3.84–3.90) | 9.18× (9.10–9.26) | 9.43× (9.22–9.65) | 10.46× (10.31–10.62) | 9.98× (9.91–10.05) | 10.05× (9.88–10.23) | 9.82× (9.69–9.95) | 2.94× (2.91–2.97) | 2.69× (2.67–2.70) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.51× (3.42–3.60) | 8.34× (8.24–8.43) | 8.90× (8.73–9.07) | 9.63× (9.48–9.78) | 8.78× (8.68–8.88) | 8.78× (8.60–8.95) | 8.57× (8.46–8.70) | 2.57× (2.54–2.60) | 2.35× (2.33–2.36) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.48× (3.38–3.59) | 7.62× (7.33–7.93) | 7.83× (7.54–8.14) | 8.54× (8.23–8.86) | 8.03× (7.79–8.27) | 5.63× (5.41–5.87) | 5.50× (5.27–5.75) | 1.65× (1.59–1.71) | 1.51× (1.45–1.56) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.81× (0.73–0.91) | 3.96× (3.57–4.40) | 5.31× (4.76–5.92) | 4.66× (4.20–5.19) | 8.37× (7.51–9.33) | 3.66× (3.30–4.07) | 3.70× (3.32–4.11) | 1.42× (1.25–1.61) | 1.19× (1.08–1.30) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.53–0.61) | 2.78× (2.59–2.99) | 5.14× (4.76–5.55) | 3.28× (3.04–3.54) | 5.80× (5.36–6.28) | 2.47× (2.29–2.66) | 2.49× (2.32–2.68) | 0.95× (0.89–1.02) | 0.80× (0.75–0.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.60× (0.57–0.64) | 3.39× (3.19–3.60) | 5.36× (5.04–5.71) | 3.46× (3.28–3.65) | 5.99× (5.66–6.35) | 2.61× (2.47–2.75) | 2.63× (2.50–2.78) | 1.01× (0.92–1.11) | 0.85× (0.80–0.90) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.01× (2.90–3.12) | 3.47× (3.41–3.52) | 4.05× (3.98–4.12) | 4.75× (4.58–4.93) | 5.35× (5.27–5.44) | 3.48× (3.40–3.55) | 3.20× (3.14–3.26) | 2.30× (2.26–2.33) | 2.24× (2.21–2.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.46× (2.31–2.62) | 2.91× (2.75–3.08) | 3.48× (3.30–3.67) | 3.80× (3.61–4.01) | 4.24× (4.01–4.47) | 2.70× (2.52–2.91) | 2.49× (2.31–2.67) | 1.78× (1.67–1.90) | 1.74× (1.62–1.87) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.42× (2.29–2.57) | 2.11× (1.98–2.25) | 2.69× (2.53–2.87) | 2.64× (2.47–2.83) | 2.75× (2.61–2.89) | 1.62× (1.52–1.73) | 1.49× (1.40–1.58) | 1.07× (1.02–1.13) | 1.04× (0.99–1.10) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.47–1.54) | 3.44× (3.36–3.52) | 3.13× (3.05–3.22) | 3.28× (3.19–3.36) | 3.63× (3.52–3.75) | 3.93× (3.85–4.01) | 4.05× (3.96–4.13) | 1.37× (1.34–1.39) | 1.34× (1.32–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.39–1.46) | 3.25× (3.15–3.36) | 2.96× (2.87–3.06) | 3.74× (3.63–3.86) | 3.37× (3.30–3.45) | 3.58× (3.47–3.70) | 3.69× (3.58–3.81) | 1.25× (1.21–1.29) | 1.22× (1.19–1.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.72× (1.67–1.76) | 3.33× (3.30–3.35) | 2.86× (2.81–2.92) | 3.67× (3.57–3.77) | 3.33× (3.29–3.37) | 2.67× (2.63–2.70) | 2.75× (2.71–2.78) | 0.93× (0.92–0.94) | 0.91× (0.90–0.92) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.54–1.57) | 3.82× (3.79–3.85) | 3.31× (3.28–3.35) | 3.47× (3.44–3.50) | 3.85× (3.80–3.89) | 4.64× (4.61–4.68) | 4.97× (4.94–5.00) | 1.60× (1.59–1.61) | 1.60× (1.58–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.46× (1.41–1.51) | 3.59× (3.47–3.72) | 3.10× (2.99–3.21) | 4.11× (3.93–4.31) | 3.51× (3.39–3.64) | 4.16× (4.03–4.30) | 4.46× (4.32–4.60) | 1.43× (1.39–1.48) | 1.43× (1.39–1.48) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.74× (1.69–1.79) | 3.48× (3.30–3.66) | 2.74× (2.62–2.87) | 3.76× (3.53–4.01) | 3.33× (3.16–3.50) | 2.92× (2.77–3.07) | 3.12× (2.96–3.29) | 1.00× (0.95–1.06) | 1.00× (0.95–1.05) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.91× (0.87–0.96) | 3.58× (3.45–3.72) | 4.78× (4.58–4.99) | 4.24× (4.00–4.50) | 9.36× (8.87–9.89) | 3.26× (3.10–3.43) | 3.31× (3.16–3.46) | 1.35× (1.30–1.40) | 1.18× (1.14–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.53–0.63) | 2.29× (2.11–2.49) | 4.23× (3.97–4.51) | 2.78× (2.60–2.97) | 6.08× (5.71–6.47) | 2.09× (1.92–2.28) | 2.12× (1.95–2.30) | 0.87× (0.79–0.94) | 0.75× (0.69–0.82) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.55–0.61) | 2.79× (2.59–2.99) | 4.25× (4.05–4.45) | 2.86× (2.69–3.04) | 6.10× (5.85–6.37) | 2.10× (2.00–2.21) | 2.13× (2.03–2.23) | 0.87× (0.83–0.90) | 0.76× (0.73–0.79) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.35× (2.32–2.37) | 5.01× (4.87–5.15) | 5.47× (5.41–5.54) | 5.69× (5.62–5.77) | 6.04× (5.96–6.11) | 5.89× (5.82–5.95) | 5.86× (5.80–5.92) | 1.89× (1.87–1.90) | 1.76× (1.74–1.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.82× (1.77–1.87) | 3.81× (3.65–3.98) | 4.42× (4.27–4.57) | 4.73× (4.57–4.90) | 4.56× (4.41–4.72) | 4.36× (4.22–4.51) | 4.35× (4.21–4.49) | 1.40× (1.36–1.45) | 1.30× (1.26–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.94× (1.85–2.03) | 3.38× (3.29–3.46) | 3.74× (3.60–3.89) | 4.01× (3.87–4.15) | 3.89× (3.79–4.00) | 2.83× (2.75–2.90) | 2.81× (2.74–2.89) | 0.91× (0.89–0.93) | 0.84× (0.82–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.29× (0.27–0.31) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.42× (11.40–11.45) | 0.28× (0.27–0.28) | 0.29× (0.28–0.30) | 0.44× (0.44–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.49× (0.40–0.59) | 0.74× (0.71–0.77) | 0.62× (0.60–0.64) | 5.86× (5.66–6.07) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 87 MB | 0.35× (0.33–0.37) | 0.51× (0.43–0.61) | 0.62× (0.58–0.66) | 0.55× (0.51–0.59) | 3.65× (3.44–3.88) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.19–0.20) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.93–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.56× (0.53–0.58) | 2.23× (2.22–2.23) | 0.87× (0.87–0.88) | 10.51× (10.49–10.53) | 0.86× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.66–0.72) | 0.71× (0.65–0.78) | 1.64× (1.58–1.71) | 0.83× (0.80–0.86) | 5.98× (5.76–6.21) | 0.49× (0.47–0.51) | 0.51× (0.49–0.53) | 0.56× (0.53–0.58) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.70) | 0.75× (0.70–0.81) | 1.19× (1.14–1.25) | 0.75× (0.71–0.79) | 3.55× (3.40–3.72) | 0.28× (0.27–0.29) | 0.29× (0.28–0.31) | 0.32× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.13× (5.11–5.15) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.51× (0.50–0.53) | 0.40× (0.37–0.43) | 0.90× (0.87–0.92) | 0.69× (0.66–0.71) | 3.10× (3.03–3.18) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.66) | 0.46× (0.46–0.47) | 0.88× (0.87–0.89) | 0.82× (0.81–0.84) | 2.56× (2.53–2.60) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.83× (0.83–0.83) | 5.16× (5.15–5.18) | 0.32× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.46–0.49) | 0.37× (0.34–0.40) | 0.83× (0.80–0.86) | 0.68× (0.65–0.72) | 2.85× (2.75–2.95) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.28× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.59× (0.58–0.61) | 0.46× (0.43–0.50) | 0.79× (0.77–0.81) | 0.80× (0.77–0.83) | 2.28× (2.23–2.33) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.26) | 1.28× (1.27–1.29) | 0.92× (0.92–0.93) | 6.41× (6.38–6.44) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.10× (1.10–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.90–0.90) | 6.17× (6.14–6.19) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.90× (0.89–0.90) | 6.15× (6.12–6.19) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.03× (7.02–7.04) | 0.43× (0.43–0.43) | 0.46× (0.44–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.49) | 0.38× (0.35–0.42) | 1.07× (1.04–1.10) | 0.72× (0.69–0.74) | 3.59× (3.49–3.70) | 0.22× (0.21–0.23) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 58 MB | 0.49× (0.47–0.51) | 0.42× (0.40–0.44) | 0.89× (0.86–0.92) | 0.72× (0.70–0.75) | 2.28× (2.20–2.36) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 621 | 1.62 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,007 | 1.86 | 1.15× (1.14–1.15) | 81% | 1.04× (1.02–1.06) | 1.04× (1.01–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 1,249 | 2.89 | 1.78× (1.72–1.85) | 50% | 1.48× (1.46–1.50) | 1.61× (1.58–1.63) |

**Best:** mibz2 at 4 threads (1,249 MB/s); lbzip2 at 4 threads (179 MB/s); pbz2 at 4 threads (344 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.03, lbzip2 1t 0.04, lbzip2 2t 0.24, lbzip2 4t 0.29, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.48. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.47 | 0.01 | 0.08 | 0.168 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4200 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 6.9% |
| MTF + RLE2 | 1.69 | 15.7% |
| T-vector build | 1.56 | 14.5% |
| walk (the one each build uses) | 6.46 | 59.8% |
| of which: segment assembly | 0.33 | 3.1% |
| RLE1 | 0.20 | 1.9% |
| CRC | 0.14 | 1.3% |
| **total** | 10.79 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.350 | 0.877 | (in its total) | 2.52× (2.44–2.60) |  |
| walk | 1.472 | 2.832 | (in its total) | 1.93× (1.89–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.073 | (in its total) | 0.92× (0.91–0.93) |  |
| inverse BWT, total | 1.902 | 3.782 | 1.910 | 1.99× (1.96–2.03) | 1.00× (0.99–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 49m13s ± 6m00s |
| 4 threads | 24m45s ± 3m32s |
| 4 threads, the sample's overlap gap as a fixed cost | 17m06s ± 2m30s |
| the scanner alone (its serial part) | 6m24s ± 43.7s |
| the workers alone, over 4 | 17m06s ± 2m30s |

At 4 threads the workers bound it. Per byte: the scanner 3.7 ns a byte of bz2, the workers 2.24 ns a byte of output at 4 threads (CPU, summed over them), 1.40 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 4200.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

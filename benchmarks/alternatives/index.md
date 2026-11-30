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

The latest record: [`b36232c`](<https://github.com/lmmx/mibz2/commit/b36232cd04a41b962e0e7afd30d51d30b981f180>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46421688543>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.461 s | 455 | 6.8 | 3.47× (3.42–3.53) | 7.73× (7.60–7.85) | 8.23× (8.09–8.38) | 9.25× (9.09–9.41) | 8.26× (8.11–8.41) | 8.80× (8.64–8.96) | 8.39× (8.26–8.53) | 2.69× (2.64–2.74) | 2.48× (2.43–2.53) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.260 s | 806 | 7.5 | 3.43× (3.30–3.57) | 7.35× (7.09–7.62) | 8.70× (8.40–9.00) | 8.75× (8.42–9.08) | 7.74× (7.45–8.05) | 15.42× (14.82–16.03) | 14.71× (14.16–15.27) | 4.71× (4.52–4.90) | 4.34× (4.17–4.52) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.213 s | 984 | 12.0 | 3.65× (3.48–3.83) | 6.27× (5.96–6.59) | 7.25× (6.85–7.68) | 7.18× (6.86–7.52) | 6.94× (6.62–7.27) | 18.64× (17.83–19.50) | 17.78× (17.05–18.56) | 5.69× (5.44–5.96) | 5.25× (5.01–5.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,064 | 3.2 | 0.64× (0.63–0.65) | 3.77× (3.71–3.84) | 4.79× (4.71–4.88) | 4.18× (4.10–4.25) | 6.94× (6.83–7.05) | 3.09× (3.04–3.14) | 3.09× (3.03–3.15) | 1.30× (1.25–1.34) | 1.09× (1.08–1.11) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 922 | 3.8 | 0.52× (0.51–0.54) | 2.83× (2.76–2.91) | 5.61× (5.47–5.75) | 3.64× (3.56–3.73) | 5.97× (5.82–6.12) | 2.69× (2.63–2.77) | 2.69× (2.63–2.76) | 1.13× (1.09–1.17) | 0.95× (0.93–0.98) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 899 | 3.8 | 0.52× (0.51–0.52) | 2.77× (2.73–2.81) | 5.46× (5.38–5.55) | 3.55× (3.48–3.61) | 5.85× (5.75–5.95) | 2.62× (2.59–2.66) | 2.62× (2.59–2.65) | 1.10× (1.07–1.14) | 0.93× (0.92–0.94) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.035 s | 562 | 5.8 | 3.08× (3.06–3.11) | 3.78× (3.73–3.82) | 4.33× (4.27–4.39) | 4.82× (4.77–4.87) | 5.27× (5.19–5.34) | 3.96× (3.90–4.02) | 3.23× (3.19–3.27) | 2.30× (2.28–2.33) | 2.32× (2.29–2.35) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 810 | 7.2 | 2.45× (2.31–2.60) | 3.07× (2.88–3.28) | 4.36× (4.13–4.60) | 3.99× (3.71–4.30) | 5.39× (5.11–5.68) | 5.78× (5.47–6.10) | 4.71× (4.47–4.96) | 3.36× (3.19–3.54) | 3.39× (3.22–3.57) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 845 | 13.0 | 2.26× (2.18–2.34) | 2.27× (2.21–2.34) | 3.32× (3.17–3.48) | 2.69× (2.52–2.88) | 4.55× (4.41–4.69) | 5.96× (5.81–6.13) | 4.86× (4.74–4.99) | 3.47× (3.36–3.58) | 3.50× (3.41–3.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.133 s | 60 | 52.3 | 1.47× (1.44–1.51) | 3.00× (2.85–3.16) | 2.58× (2.56–2.60) | 2.70× (2.62–2.78) | 3.07× (2.90–3.25) | 3.41× (3.31–3.51) | 3.44× (3.35–3.53) | 1.43× (1.40–1.46) | 1.43× (1.41–1.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.077 s | 104 | 56.3 | 1.48× (1.45–1.51) | 2.98× (2.89–3.07) | 2.77× (2.70–2.84) | 3.60× (3.49–3.73) | 3.30× (3.24–3.35) | 5.96× (5.87–6.07) | 6.02× (5.92–6.13) | 2.50× (2.44–2.56) | 2.51× (2.45–2.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.063 s | 127 | 75.8 | 1.62× (1.59–1.65) | 2.80× (2.72–2.88) | 2.70× (2.62–2.78) | 3.35× (3.27–3.44) | 3.39× (3.31–3.46) | 7.30× (7.15–7.45) | 7.37× (7.23–7.52) | 3.06× (2.99–3.13) | 3.07× (3.01–3.14) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.146 s | 66 | 47.8 | 1.56× (1.55–1.57) | 3.50× (3.44–3.56) | 2.86× (2.84–2.89) | 2.97× (2.94–3.00) | 3.35× (3.31–3.40) | 4.24× (4.20–4.28) | 4.42× (4.38–4.45) | 1.72× (1.70–1.75) | 1.74× (1.71–1.77) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.084 s | 115 | 52.3 | 1.56× (1.47–1.66) | 3.33× (3.25–3.40) | 2.89× (2.81–2.98) | 4.22× (4.03–4.41) | 3.45× (3.35–3.56) | 7.36× (7.15–7.57) | 7.67× (7.45–7.89) | 2.99× (2.89–3.10) | 3.03× (2.91–3.15) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.070 s | 137 | 74.3 | 1.69× (1.65–1.74) | 3.18× (3.13–3.23) | 2.87× (2.80–2.94) | 3.86× (3.76–3.97) | 3.42× (3.36–3.48) | 8.87× (8.68–9.07) | 9.24× (9.07–9.41) | 3.61× (3.53–3.69) | 3.65× (3.56–3.74) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 851 | 4.2 | 0.74× (0.73–0.75) | 3.50× (3.45–3.55) | 5.15× (5.08–5.22) | 3.83× (3.78–3.88) | 7.99× (7.92–8.07) | 2.83× (2.80–2.87) | 2.86× (2.82–2.90) | 1.24× (1.22–1.25) | 1.77× (1.74–1.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 685 | 5.3 | 0.52× (0.51–0.53) | 2.80× (2.76–2.85) | 4.82× (4.74–4.90) | 3.08× (3.02–3.14) | 6.43× (6.33–6.53) | 2.26× (2.23–2.29) | 2.28× (2.25–2.31) | 0.99× (0.97–1.01) | 1.41× (1.38–1.43) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 664 | 5.3 | 0.51× (0.50–0.53) | 2.72× (2.67–2.77) | 4.74× (4.64–4.84) | 2.99× (2.93–3.04) | 6.20× (6.09–6.32) | 2.19× (2.16–2.23) | 2.22× (2.18–2.25) | 0.96× (0.94–0.98) | 1.37× (1.34–1.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.065 s | 246 | 12.9 | 2.29× (2.27–2.31) | 4.65× (4.60–4.70) | 5.31× (5.25–5.38) | 5.48× (5.43–5.52) | 5.52× (5.47–5.56) | 5.68× (5.62–5.74) | 5.55× (5.50–5.60) | 1.89× (1.84–1.94) | 1.88× (1.87–1.89) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 344 | 17.2 | 1.82× (1.72–1.92) | 3.82× (3.57–4.09) | 4.73× (4.58–4.90) | 4.94× (4.71–5.18) | 4.80× (4.64–4.95) | 7.93× (7.71–8.16) | 7.76× (7.53–7.99) | 2.65× (2.58–2.71) | 2.63× (2.56–2.70) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.039 s | 409 | 26.0 | 1.88× (1.82–1.95) | 3.06× (2.94–3.17) | 4.01× (3.87–4.15) | 4.44× (4.19–4.69) | 4.56× (4.40–4.73) | 9.28× (8.97–9.60) | 9.07× (8.77–9.38) | 3.09× (2.95–3.24) | 3.07× (2.97–3.18) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.46× (3.41–3.52) | 7.69× (7.57–7.82) | 8.20× (8.06–8.34) | 9.22× (9.06–9.38) | 8.23× (8.08–8.38) | 8.77× (8.61–8.93) | 8.36× (8.23–8.50) | 2.68× (2.63–2.73) | 2.46× (2.42–2.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.29× (3.25–3.33) | 7.46× (7.34–7.57) | 8.17× (8.06–8.28) | 9.04× (8.92–9.17) | 7.66× (7.59–7.72) | 8.06× (7.99–8.14) | 7.69× (7.62–7.77) | 2.47× (2.44–2.49) | 2.27× (2.24–2.29) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.44× (3.27–3.61) | 6.55× (6.20–6.92) | 6.80× (6.45–7.16) | 7.48× (7.11–7.88) | 6.56× (6.23–6.91) | 4.96× (4.72–5.22) | 4.74× (4.52–4.97) | 1.52× (1.44–1.60) | 1.40× (1.33–1.47) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.15× (3.08–3.22) | 4.31× (4.25–4.38) | 3.91× (3.84–3.98) | 6.45× (6.36–6.54) | 2.92× (2.88–2.96) | 2.91× (2.86–2.97) | 1.27× (1.23–1.31) | 1.00× (0.98–1.02) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.54–0.57) | 2.70× (2.64–2.77) | 4.92× (4.81–5.02) | 3.37× (3.29–3.45) | 5.46× (5.33–5.60) | 2.50× (2.44–2.57) | 2.50× (2.43–2.56) | 1.09× (1.05–1.13) | 0.86× (0.84–0.88) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.55) | 3.07× (3.02–3.13) | 4.84× (4.74–4.95) | 3.33× (3.27–3.40) | 5.40× (5.31–5.50) | 2.47× (2.43–2.50) | 2.46× (2.43–2.49) | 1.08× (1.04–1.11) | 0.84× (0.83–0.86) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.99× (2.97–3.01) | 3.39× (3.36–3.43) | 3.96× (3.92–4.00) | 4.64× (4.60–4.69) | 5.07× (5.01–5.13) | 3.83× (3.77–3.88) | 3.13× (3.09–3.16) | 2.25× (2.22–2.27) | 2.14× (2.10–2.18) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.55× (2.46–2.65) | 2.91× (2.78–3.04) | 3.46× (3.33–3.59) | 3.80× (3.66–3.94) | 4.16× (4.02–4.31) | 3.06× (2.94–3.18) | 2.50× (2.41–2.58) | 1.80× (1.73–1.86) | 1.71× (1.66–1.76) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.32× (2.19–2.46) | 1.99× (1.92–2.07) | 2.44× (2.34–2.55) | 2.38× (2.29–2.47) | 2.51× (2.43–2.59) | 1.70× (1.64–1.77) | 1.39× (1.34–1.44) | 1.00× (0.97–1.04) | 0.95× (0.92–0.99) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.43–1.50) | 2.93× (2.79–3.08) | 2.53× (2.51–2.55) | 2.68× (2.60–2.76) | 3.05× (2.88–3.22) | 3.37× (3.28–3.47) | 3.41× (3.32–3.50) | 1.42× (1.39–1.45) | 1.38× (1.35–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.44–1.45) | 2.88× (2.84–2.91) | 2.50× (2.46–2.55) | 3.36× (3.30–3.42) | 2.88× (2.87–2.89) | 3.17× (3.14–3.20) | 3.20× (3.18–3.22) | 1.34× (1.32–1.35) | 1.30× (1.28–1.32) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.75× (1.70–1.80) | 2.98× (2.89–3.07) | 2.47× (2.38–2.57) | 3.27× (3.17–3.36) | 2.91× (2.81–3.02) | 2.35× (2.28–2.41) | 2.37× (2.31–2.43) | 0.99× (0.96–1.02) | 0.96× (0.94–0.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.55–1.56) | 3.43× (3.37–3.50) | 2.80× (2.77–2.83) | 2.95× (2.92–2.98) | 3.33× (3.29–3.37) | 4.20× (4.16–4.24) | 4.38× (4.34–4.41) | 1.72× (1.69–1.74) | 1.70× (1.67–1.72) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.45–1.60) | 3.29× (3.26–3.32) | 2.70× (2.68–2.71) | 3.76× (3.70–3.82) | 3.11× (3.09–3.14) | 3.85× (3.80–3.90) | 4.01× (3.97–4.05) | 1.57× (1.54–1.60) | 1.55× (1.53–1.58) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.74–1.87) | 3.37× (3.31–3.43) | 2.53× (2.47–2.59) | 3.50× (3.39–3.61) | 3.02× (2.96–3.09) | 2.74× (2.68–2.80) | 2.85× (2.81–2.90) | 1.12× (1.09–1.14) | 1.11× (1.08–1.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.76–0.78) | 2.77× (2.74–2.80) | 4.03× (3.97–4.10) | 3.47× (3.43–3.51) | 7.11× (7.03–7.18) | 2.61× (2.57–2.64) | 2.63× (2.60–2.65) | 1.21× (1.20–1.22) | 0.95× (0.94–0.97) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.19× (2.17–2.21) | 4.07× (4.03–4.11) | 2.81× (2.76–2.86) | 5.66× (5.58–5.74) | 2.05× (2.02–2.07) | 2.06× (2.04–2.09) | 0.95× (0.94–0.97) | 0.75× (0.74–0.76) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.53–0.56) | 2.49× (2.44–2.55) | 4.01× (3.90–4.13) | 2.79× (2.74–2.85) | 5.58× (5.48–5.67) | 2.03× (2.00–2.07) | 2.05× (2.01–2.08) | 0.94× (0.93–0.96) | 0.74× (0.73–0.76) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.24–2.28) | 4.48× (4.45–4.51) | 5.12× (5.07–5.17) | 5.36× (5.32–5.40) | 5.40× (5.35–5.44) | 5.55× (5.50–5.61) | 5.43× (5.39–5.47) | 1.87× (1.82–1.92) | 1.73× (1.71–1.75) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.80× (1.78–1.83) | 3.60× (3.52–3.69) | 4.28× (4.15–4.41) | 4.65× (4.59–4.72) | 4.18× (4.13–4.23) | 4.20× (4.14–4.26) | 4.10× (4.06–4.15) | 1.41× (1.37–1.45) | 1.31× (1.29–1.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.97× (1.89–2.06) | 3.21× (3.15–3.27) | 3.60× (3.54–3.67) | 3.91× (3.84–3.98) | 3.62× (3.55–3.70) | 2.75× (2.70–2.81) | 2.69× (2.64–2.74) | 0.93× (0.89–0.96) | 0.86× (0.84–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.27× (0.27–0.27) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.41× (11.39–11.44) | 0.28× (0.28–0.28) | 0.29× (0.28–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.51× (0.44–0.59) | 0.70× (0.67–0.72) | 0.60× (0.58–0.61) | 5.61× (5.46–5.75) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.36× (0.35–0.38) | 0.52× (0.45–0.59) | 0.64× (0.62–0.67) | 0.57× (0.54–0.59) | 3.78× (3.62–3.94) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.95–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.54× (0.51–0.56) | 2.23× (2.22–2.24) | 0.87× (0.86–0.88) | 10.54× (10.48–10.60) | 0.87× (0.86–0.88) | 0.90× (0.90–0.91) | 0.98× (0.96–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.68× (0.60–0.78) | 1.70× (1.67–1.74) | 0.86× (0.84–0.88) | 6.22× (6.10–6.34) | 0.51× (0.50–0.52) | 0.53× (0.52–0.54) | 0.57× (0.56–0.59) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.69–0.72) | 0.75× (0.70–0.80) | 1.24× (1.21–1.28) | 0.77× (0.75–0.79) | 3.73× (3.64–3.83) | 0.30× (0.29–0.30) | 0.31× (0.30–0.32) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.13–5.16) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.49× (0.48–0.51) | 0.41× (0.38–0.44) | 0.89× (0.86–0.92) | 0.68× (0.66–0.71) | 3.09× (2.99–3.20) | 0.19× (0.19–0.20) | 0.21× (0.20–0.22) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.61–0.67) | 0.46× (0.44–0.47) | 0.87× (0.85–0.89) | 0.81× (0.78–0.84) | 2.53× (2.47–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.17–5.19) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.48) | 0.36× (0.33–0.39) | 0.83× (0.80–0.85) | 0.69× (0.66–0.73) | 2.84× (2.76–2.92) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.28–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.62) | 0.45× (0.43–0.48) | 0.80× (0.78–0.81) | 0.82× (0.79–0.85) | 2.30× (2.26–2.34) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.24× (0.24–0.24) | 1.28× (1.28–1.28) | 0.92× (0.91–0.92) | 6.40× (6.39–6.41) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.14–6.18) | 0.41× (0.40–0.41) | 0.43× (0.42–0.44) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.85) | 0.89× (0.89–0.89) | 6.14× (6.12–6.15) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.73× (0.72–0.74) | 7.03× (7.02–7.05) | 0.43× (0.42–0.43) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.48–0.50) | 0.43× (0.39–0.47) | 1.10× (1.06–1.14) | 0.75× (0.72–0.78) | 3.65× (3.55–3.76) | 0.22× (0.22–0.23) | 0.24× (0.23–0.24) | 0.36× (0.35–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.53) | 0.48× (0.44–0.52) | 0.92× (0.90–0.94) | 0.75× (0.72–0.79) | 2.37× (2.30–2.43) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 455 | 2.21 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 806 | 2.40 | 1.09× (1.07–1.11) | 88% | 1.05× (1.04–1.07) | 1.03× (1.02–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 984 | 3.86 | 1.77× (1.71–1.83) | 53% | 1.50× (1.48–1.53) | 1.76× (1.72–1.79) |

**Best:** mibz2 at 4 threads (984 MB/s); lbzip2 at 4 threads (153 MB/s); pbz2 at 4 threads (263 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 0.97, lbzip2 1t 0.05, lbzip2 2t 0.30, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.33, pbz2 4t 0.39. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 8%, mibz2 4t 10%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.65 | 0.02 | 0.08 | 0.213 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3100 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m06s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.74 | 7.5% |
| MTF + RLE2 | 1.72 | 17.3% |
| T-vector build | 1.60 | 16.2% |
| walk (the one each build uses) | 5.53 | 55.8% |
| of which: segment assembly | 0.29 | 2.9% |
| RLE1 | 0.19 | 1.9% |
| CRC | 0.14 | 1.4% |
| **total** | 9.91 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.501 | 1.311 | (in its total) | 2.62× (2.60–2.64) |  |
| walk | 1.691 | 3.203 | (in its total) | 1.90× (1.88–1.93) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.094 | 0.092 | (in its total) | 0.97× (0.95–0.98) |  |
| inverse BWT, total | 2.287 | 4.604 | 2.390 | 2.02× (2.00–2.04) | 1.04× (1.04–1.05) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h07m ± 8m18s |
| 4 threads | 31m52s ± 4m42s |
| 4 threads, the sample's overlap gap as a fixed cost | 24m07s ± 3m41s |
| the scanner alone (its serial part) | 8m44s ± 0.00s |
| the workers alone, over 4 | 24m07s ± 3m41s |

At 4 threads the workers bound it. Per byte: the scanner 5.1 ns a byte of bz2, the workers 3.16 ns a byte of output at 4 threads (CPU, summed over them), 1.92 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3099.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

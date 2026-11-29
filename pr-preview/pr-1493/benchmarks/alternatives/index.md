# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1493/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`a59556a`](<https://github.com/lmmx/mibz2/commit/a59556a4a6085b842b9b9154299019304a6a5e92>) (2026-11-28).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46203019852>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.287 s | 730 | 6.1 | 2.95× (2.90–3.01) | 7.41× (7.26–7.56) | 7.72× (7.51–7.93) | 8.77× (8.57–8.98) | 7.79× (7.63–7.94) | 8.06× (7.90–8.22) | 7.74× (7.60–7.88) | 2.33× (2.28–2.39) | 2.68× (2.64–2.71) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.165 s | 1,272 | 6.6 | 3.23× (2.94–3.55) | 6.79× (6.29–7.32) | 8.07× (7.56–8.62) | 8.13× (7.68–8.61) | 7.20× (6.79–7.64) | 13.84× (13.03–14.71) | 13.29× (12.46–14.17) | 4.01× (3.78–4.25) | 4.60× (4.34–4.86) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.136 s | 1,545 | 9.9 | 3.00× (2.93–3.07) | 4.89× (4.69–5.10) | 6.36× (6.15–6.57) | 5.95× (5.80–6.11) | 5.98× (5.82–6.13) | 17.25× (16.74–17.77) | 16.55× (15.92–17.21) | 4.99× (4.80–5.19) | 5.72× (5.53–5.93) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,569 | 3.1 | 0.63× (0.62–0.64) | 3.98× (3.85–4.11) | 4.97× (4.77–5.18) | 4.10× (4.02–4.18) | 7.16× (6.98–7.35) | 3.09× (3.00–3.17) | 3.05× (2.95–3.15) | 1.11× (1.09–1.14) | 2.38× (2.31–2.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,286 | 4.0 | 0.49× (0.47–0.51) | 2.79× (2.59–2.99) | 5.50× (5.30–5.70) | 3.48× (3.37–3.58) | 6.02× (5.82–6.22) | 2.59× (2.50–2.67) | 2.55× (2.46–2.65) | 0.93× (0.90–0.97) | 2.00× (1.93–2.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,278 | 3.9 | 0.48× (0.47–0.49) | 2.88× (2.70–3.08) | 5.50× (5.28–5.74) | 3.43× (3.35–3.51) | 6.02× (5.89–6.15) | 2.56× (2.49–2.62) | 2.52× (2.44–2.60) | 0.92× (0.90–0.94) | 1.97× (1.91–2.04) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,188 | 4.1 | 3.26× (3.17–3.35) | 4.08× (3.75–4.43) | 4.69× (4.53–4.84) | 5.18× (5.09–5.28) | 6.06× (5.93–6.19) | 3.46× (3.32–3.59) | 2.91× (2.82–3.01) | 2.48× (2.39–2.57) | 3.71× (3.61–3.81) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.012 s | 1,581 | 5.6 | 2.28× (1.95–2.67) | 3.29× (2.76–3.93) | 4.32× (3.80–4.90) | 4.17× (3.38–5.14) | 5.85× (5.13–6.67) | 4.28× (3.73–4.91) | 3.60× (3.16–4.11) | 3.07× (2.66–3.54) | 4.59× (4.03–5.23) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.015 s | 1,277 | 11.3 | 1.79× (1.68–1.91) | 2.09× (1.97–2.21) | 3.02× (2.86–3.18) | 2.35× (2.17–2.54) | 4.63× (4.29–4.99) | 3.74× (3.51–4.00) | 3.15× (2.99–3.33) | 2.69× (2.52–2.86) | 4.02× (3.80–4.25) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.073 s | 110 | 41.4 | 1.50× (1.49–1.51) | 3.38× (3.32–3.44) | 3.04× (2.99–3.09) | 3.02× (2.99–3.06) | 3.41× (3.34–3.47) | 3.87× (3.77–3.97) | 3.83× (3.74–3.91) | 1.48× (1.45–1.50) | 1.66× (1.62–1.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.046 s | 175 | 47.7 | 1.51× (1.35–1.69) | 3.30× (3.10–3.52) | 3.01× (2.90–3.13) | 3.79× (3.65–3.92) | 3.53× (3.47–3.60) | 6.22× (6.12–6.33) | 6.16× (6.01–6.30) | 2.38× (2.31–2.44) | 2.67× (2.58–2.75) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.037 s | 214 | 63.6 | 1.47× (1.42–1.52) | 2.81× (2.72–2.91) | 2.79× (2.71–2.86) | 3.30× (3.12–3.48) | 3.57× (3.46–3.70) | 7.73× (7.52–7.94) | 7.64× (7.37–7.92) | 2.95× (2.85–3.05) | 3.31× (3.21–3.41) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.081 s | 119 | 38.0 | 1.60× (1.54–1.67) | 3.96× (3.92–4.01) | 3.29× (3.25–3.32) | 3.33× (3.28–3.38) | 3.75× (3.70–3.80) | 4.72× (4.67–4.77) | 5.00× (4.94–5.06) | 1.72× (1.70–1.75) | 1.98× (1.96–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.051 s | 187 | 43.5 | 1.33× (1.25–1.42) | 3.65× (3.46–3.84) | 2.92× (2.69–3.16) | 4.25× (3.94–4.59) | 3.47× (3.24–3.71) | 7.14× (6.67–7.64) | 7.56× (7.08–8.08) | 2.61× (2.44–2.79) | 3.00× (2.80–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.042 s | 231 | 60.3 | 1.50× (1.40–1.61) | 2.91× (2.68–3.16) | 2.76× (2.58–2.96) | 3.82× (3.67–3.98) | 3.43× (3.24–3.64) | 8.85× (8.32–9.43) | 9.38× (8.82–9.98) | 3.23× (3.06–3.42) | 3.72× (3.51–3.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,258 | 4.2 | 0.74× (0.73–0.74) | 3.87× (3.79–3.95) | 5.37× (5.25–5.50) | 4.06× (3.59–4.58) | 8.66× (8.27–9.06) | 2.82× (2.72–2.93) | 2.86× (2.79–2.93) | 1.18× (1.16–1.19) | 2.58× (2.54–2.63) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 971 | 5.5 | 0.49× (0.48–0.51) | 2.99× (2.91–3.06) | 5.16× (5.04–5.29) | 2.96× (2.86–3.06) | 6.70× (6.50–6.89) | 2.18× (2.09–2.27) | 2.21× (2.13–2.29) | 0.91× (0.88–0.94) | 1.99× (1.94–2.05) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 930 | 5.7 | 0.48× (0.47–0.49) | 2.88× (2.84–2.92) | 4.96× (4.88–5.04) | 2.86× (2.81–2.90) | 6.40× (6.29–6.51) | 2.09× (2.05–2.13) | 2.12× (2.06–2.18) | 0.87× (0.85–0.89) | 1.91× (1.89–1.94) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 0.038 s | 409 | 11.3 | 2.01× (1.86–2.18) | 4.54× (4.17–4.94) | 5.03× (4.64–5.45) | 5.24× (4.82–5.71) | 5.45× (4.95–6.00) | 5.31× (4.88–5.77) | 5.09× (4.67–5.54) | 1.82× (1.60–2.06) | 2.05× (1.88–2.23) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 0.030 s | 511 | 15.3 | 1.58× (1.27–1.95) | 3.37× (2.95–3.84) | 4.08× (3.74–4.44) | 4.52× (3.91–5.22) | 4.49× (4.07–4.95) | 6.84× (6.21–7.53) | 6.55× (5.91–7.26) | 2.34× (2.10–2.60) | 2.64× (2.40–2.89) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 0.025 s | 611 | 24.9 | 1.54× (1.48–1.59) | 2.88× (2.75–3.01) | 3.46× (3.35–3.57) | 4.03× (3.82–4.25) | 4.29× (4.21–4.38) | 8.19× (8.00–8.39) | 7.85× (7.66–8.05) | 2.80× (2.58–3.05) | 3.16× (3.06–3.26) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 2.94× (2.89–3.00) | 7.35× (7.20–7.51) | 7.66× (7.46–7.87) | 8.73× (8.53–8.93) | 7.74× (7.59–7.90) | 8.02× (7.86–8.18) | 7.70× (7.56–7.84) | 2.32× (2.27–2.38) | 2.65× (2.62–2.68) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.79× (2.61–2.99) | 6.89× (6.47–7.33) | 7.24× (6.78–7.72) | 8.36× (7.83–8.93) | 7.14× (6.70–7.62) | 7.32× (6.88–7.80) | 7.03× (6.58–7.51) | 2.12× (2.00–2.26) | 2.42× (2.28–2.56) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 2.79× (2.70–2.89) | 5.35× (5.10–5.62) | 5.88× (5.69–6.07) | 6.65× (6.45–6.85) | 5.80× (5.60–6.01) | 4.94× (4.77–5.11) | 4.74× (4.55–4.94) | 1.43× (1.37–1.49) | 1.63× (1.58–1.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.65–0.70) | 3.36× (3.24–3.48) | 4.26× (4.15–4.39) | 3.76× (3.63–3.90) | 6.49× (6.22–6.78) | 2.86× (2.73–3.00) | 2.82× (2.69–2.96) | 1.10× (1.07–1.12) | 2.04× (1.97–2.11) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.53× (0.51–0.56) | 2.62× (2.55–2.69) | 4.64× (4.50–4.79) | 3.13× (3.04–3.22) | 5.32× (5.16–5.49) | 2.33× (2.26–2.41) | 2.30× (2.22–2.38) | 0.89× (0.86–0.93) | 1.66× (1.62–1.70) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.52) | 2.84× (2.78–2.91) | 4.68× (4.57–4.80) | 3.16× (3.09–3.23) | 5.43× (5.32–5.54) | 2.36× (2.30–2.43) | 2.33× (2.26–2.40) | 0.91× (0.88–0.93) | 1.68× (1.65–1.71) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.08× (3.00–3.16) | 3.62× (3.37–3.88) | 4.18× (4.12–4.25) | 4.85× (4.76–4.94) | 5.65× (5.52–5.79) | 3.26× (3.14–3.39) | 2.76× (2.67–2.85) | 2.36× (2.27–2.46) | 3.10× (3.03–3.17) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.41× (2.38–2.43) | 2.79× (2.72–2.86) | 3.38× (3.31–3.44) | 3.72× (3.62–3.82) | 4.27× (4.19–4.34) | 2.37× (2.30–2.44) | 2.00× (1.95–2.05) | 1.71× (1.65–1.78) | 2.25× (2.22–2.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.03× (1.91–2.16) | 1.83× (1.70–1.96) | 2.18× (2.06–2.31) | 2.23× (2.09–2.37) | 2.44× (2.30–2.59) | 1.19× (1.12–1.27) | 1.01× (0.95–1.07) | 0.86× (0.82–0.91) | 1.13× (1.07–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.48–1.50) | 3.29× (3.24–3.34) | 2.94× (2.89–2.99) | 2.99× (2.95–3.02) | 3.36× (3.29–3.43) | 3.81× (3.71–3.91) | 3.77× (3.69–3.85) | 1.47× (1.45–1.49) | 1.57× (1.56–1.59) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.37× (1.33–1.41) | 3.01× (2.94–3.08) | 2.67× (2.60–2.75) | 3.46× (3.34–3.58) | 3.02× (2.94–3.11) | 3.33× (3.28–3.38) | 3.29× (3.18–3.40) | 1.28× (1.24–1.32) | 1.37× (1.34–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.52× (1.46–1.57) | 2.80× (2.71–2.90) | 2.35× (2.28–2.41) | 3.08× (2.97–3.18) | 2.89× (2.81–2.97) | 2.52× (2.43–2.60) | 2.49× (2.41–2.57) | 0.97× (0.94–1.00) | 1.04× (1.01–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.53–1.66) | 3.86× (3.80–3.92) | 3.18× (3.15–3.22) | 3.28× (3.23–3.34) | 3.70× (3.65–3.75) | 4.65× (4.60–4.69) | 4.92× (4.86–4.98) | 1.71× (1.68–1.74) | 1.89× (1.86–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.44× (1.42–1.46) | 3.53× (3.46–3.60) | 2.81× (2.74–2.89) | 3.98× (3.87–4.10) | 3.28× (3.17–3.38) | 4.03× (3.94–4.12) | 4.27× (4.19–4.36) | 1.48× (1.46–1.51) | 1.64× (1.61–1.67) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.66× (1.63–1.69) | 3.25× (3.07–3.43) | 2.41× (2.35–2.47) | 3.53× (3.30–3.77) | 3.08× (3.01–3.15) | 2.91× (2.84–2.99) | 3.09× (3.02–3.16) | 1.07× (1.04–1.11) | 1.18× (1.15–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.77–0.80) | 3.05× (3.00–3.09) | 4.00× (3.92–4.08) | 3.63× (3.22–4.10) | 7.53× (7.18–7.91) | 2.59× (2.46–2.73) | 2.59× (2.52–2.65) | 1.16× (1.15–1.17) | 1.78× (1.75–1.81) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.57) | 2.18× (2.12–2.25) | 3.76× (3.63–3.89) | 2.62× (2.54–2.70) | 5.65× (5.49–5.81) | 1.93× (1.83–2.04) | 1.93× (1.86–2.00) | 0.86× (0.84–0.89) | 1.33× (1.28–1.37) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.53) | 2.28× (2.21–2.35) | 3.64× (3.56–3.73) | 2.59× (2.53–2.65) | 5.54× (5.41–5.68) | 1.91× (1.85–1.97) | 1.90× (1.84–1.96) | 0.85× (0.83–0.88) | 1.31× (1.27–1.35) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 1.97× (1.82–2.13) | 4.33× (4.00–4.70) | 4.71× (4.35–5.10) | 5.08× (4.68–5.53) | 5.28× (4.80–5.80) | 5.14× (4.74–5.58) | 4.93× (4.54–5.36) | 1.78× (1.58–2.02) | 1.89× (1.74–2.05) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 1.60× (1.56–1.65) | 3.41× (3.30–3.52) | 3.82× (3.69–3.96) | 4.39× (4.24–4.54) | 4.18× (4.03–4.34) | 3.91× (3.80–4.03) | 3.75× (3.61–3.90) | 1.36× (1.28–1.44) | 1.44× (1.38–1.50) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 1.60× (1.55–1.64) | 2.65× (2.59–2.71) | 2.94× (2.88–3.00) | 3.29× (3.21–3.36) | 3.14× (3.10–3.19) | 2.44× (2.39–2.49) | 2.34× (2.29–2.39) | 0.85× (0.78–0.92) | 0.90× (0.87–0.92) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.34× (0.33–0.35) | 0.97× (0.97–0.97) | 0.79× (0.78–0.80) | 10.98× (10.96–11.01) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.37) | 0.50× (0.42–0.61) | 0.72× (0.68–0.76) | 0.62× (0.59–0.65) | 5.78× (5.52–6.06) | 0.14× (0.13–0.15) | 0.15× (0.14–0.16) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 86 MB | 0.36× (0.35–0.38) | 0.45× (0.40–0.51) | 0.65× (0.62–0.68) | 0.57× (0.55–0.59) | 3.76× (3.61–3.92) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.93–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.59× (0.57–0.61) | 2.24× (2.23–2.25) | 0.88× (0.86–0.90) | 10.59× (10.54–10.63) | 0.87× (0.86–0.87) | 0.90× (0.90–0.91) | 0.98× (0.97–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.67× (0.65–0.70) | 0.60× (0.54–0.67) | 1.56× (1.53–1.60) | 0.79× (0.77–0.82) | 5.68× (5.57–5.79) | 0.46× (0.45–0.47) | 0.48× (0.47–0.49) | 0.52× (0.51–0.54) | 0.26× (0.25–0.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.65× (0.61–0.69) | 0.70× (0.66–0.75) | 1.15× (1.10–1.21) | 0.72× (0.68–0.76) | 3.38× (3.23–3.54) | 0.27× (0.25–0.28) | 0.28× (0.26–0.29) | 0.30× (0.29–0.31) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.12–5.15) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.49–0.52) | 0.41× (0.39–0.43) | 0.90× (0.87–0.93) | 0.73× (0.70–0.76) | 3.12× (3.01–3.23) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.67) | 0.46× (0.45–0.48) | 0.87× (0.86–0.89) | 0.82× (0.80–0.84) | 2.54× (2.50–2.58) | 0.15× (0.15–0.15) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.32) | 1.17× (1.17–1.18) | 0.83× (0.82–0.83) | 5.20× (5.19–5.22) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.48× (0.46–0.50) | 0.39× (0.38–0.41) | 0.85× (0.82–0.89) | 0.74× (0.71–0.76) | 2.94× (2.82–3.06) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.31) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.50) | 0.80× (0.79–0.81) | 0.82× (0.78–0.86) | 2.31× (2.28–2.35) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.26–0.29) | 1.28× (1.28–1.28) | 0.91× (0.91–0.92) | 6.42× (6.41–6.44) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.10–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.86–1.87) | 0.90× (0.90–0.91) | 6.19× (6.17–6.21) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.06× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.90–0.91) | 6.16× (6.14–6.18) | 0.40× (0.40–0.40) | 0.42× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.54) | 0.75× (0.74–0.75) | 7.07× (7.06–7.09) | 0.43× (0.43–0.43) | 0.46× (0.45–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 37 MB | 0.46× (0.45–0.47) | 0.43× (0.39–0.47) | 1.03× (1.00–1.06) | 0.69× (0.68–0.71) | 3.40× (3.32–3.48) | 0.21× (0.20–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.48× (0.44–0.52) | 0.92× (0.89–0.94) | 0.76× (0.73–0.79) | 2.36× (2.31–2.42) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 730 | 1.38 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,272 | 1.49 | 1.09× (1.03–1.16) | 86% | 1.03× (1.01–1.04) | 1.04× (0.99–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 1,545 | 2.21 | 1.62× (1.57–1.68) | 53% | 1.18× (1.16–1.21) | 1.54× (1.50–1.58) |

**Best:** mibz2 at 4 threads (1,545 MB/s); lbzip2 at 4 threads (323 MB/s); pbz2 at 4 threads (524 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.83, mibz2 4t 1.08, lbzip2 1t 0.07, lbzip2 2t 0.30, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.52, pbz2 4t 0.65. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 16%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.35 | 0.01 | 0.07 | 0.136 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4450 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 36.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 10.7% |
| MTF + RLE2 | 1.45 | 21.7% |
| T-vector build | 1.29 | 19.3% |
| walk (the one each build uses) | 2.83 | 42.3% |
| of which: segment assembly | 0.11 | 1.7% |
| RLE1 | 0.15 | 2.2% |
| CRC | 0.25 | 3.7% |
| **total** | 6.69 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.289 | 0.691 | (in its total) | 2.39× (2.38–2.41) |  |
| walk | 0.613 | 1.550 | (in its total) | 2.52× (2.50–2.54) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.025 | 0.029 | (in its total) | 1.12× (1.09–1.15) |  |
| inverse BWT, total | 0.926 | 2.270 | 1.255 | 2.44× (2.43–2.46) | 1.35× (1.34–1.36) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 42m19s ± 5m16s |
| 4 threads | 19m47s ± 2m50s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m53s ± 1m59s |
| the scanner alone (its serial part) | 5m40s ± 19.7s |
| the workers alone, over 4 | 12m53s ± 1m59s |

At 4 threads the workers bound it. Per byte: the scanner 3.3 ns a byte of bz2, the workers 1.69 ns a byte of output at 4 threads (CPU, summed over them), 1.20 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 9 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,304,669 | 15,428,054 | \`2dd75e5a9751b501…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4450.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

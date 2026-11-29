# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1660/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`aa30b8f`](<https://github.com/lmmx/mibz2/commit/aa30b8f8dc6d304b15ff6cf49dccc46af1217c43>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46298742934>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.282 s | 744 | 3.5 | 3.03× (2.99–3.06) | 7.57× (7.49–7.64) | 7.89× (7.81–7.98) | 9.04× (8.92–9.15) | 7.97× (7.84–8.10) | 8.29× (8.22–8.36) | 7.86× (7.79–7.92) | 2.36× (2.34–2.38) | 2.70× (2.67–2.73) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.161 s | 1,306 | 3.9 | 3.04× (2.90–3.19) | 6.86× (6.63–7.10) | 8.33× (7.94–8.75) | 8.37× (8.05–8.70) | 7.43× (7.08–7.80) | 14.23× (13.61–14.88) | 13.49× (12.88–14.14) | 4.05× (3.88–4.23) | 4.64× (4.46–4.82) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.135 s | 1,554 | 6.0 | 3.07× (3.00–3.15) | 4.91× (4.79–5.04) | 6.28× (6.03–6.55) | 5.91× (5.78–6.04) | 5.96× (5.82–6.10) | 17.28× (16.86–17.71) | 16.39× (15.93–16.85) | 4.92× (4.79–5.05) | 5.63× (5.49–5.78) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,581 | 1.8 | 0.63× (0.62–0.65) | 4.01× (3.89–4.13) | 4.94× (4.79–5.10) | 4.16× (4.05–4.27) | 7.28× (7.05–7.52) | 3.18× (3.08–3.27) | 3.17× (3.08–3.26) | 1.13× (1.10–1.15) | 2.41× (2.34–2.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,316 | 2.3 | 0.50× (0.49–0.51) | 2.75× (2.58–2.93) | 5.61× (5.51–5.72) | 3.53× (3.43–3.63) | 6.18× (6.04–6.32) | 2.66× (2.58–2.73) | 2.65× (2.58–2.72) | 0.94× (0.91–0.97) | 2.01× (1.95–2.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,282 | 2.3 | 0.49× (0.48–0.50) | 2.93× (2.65–3.24) | 5.41× (5.32–5.50) | 3.44× (3.38–3.50) | 6.07× (5.97–6.17) | 2.59× (2.54–2.64) | 2.58× (2.54–2.63) | 0.92× (0.90–0.93) | 1.96× (1.92–2.00) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,181 | 2.4 | 3.25× (3.20–3.30) | 4.08× (3.90–4.27) | 4.74× (4.54–4.95) | 5.13× (5.04–5.22) | 6.02× (5.91–6.14) | 3.41× (3.30–3.52) | 2.86× (2.81–2.91) | 2.38× (2.32–2.44) | 3.66× (3.58–3.74) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.012 s | 1,607 | 3.3 | 2.42× (2.32–2.52) | 3.33× (3.21–3.46) | 4.48× (4.24–4.73) | 4.15× (3.96–4.35) | 6.43× (6.16–6.71) | 4.61× (4.34–4.90) | 3.87× (3.71–4.04) | 3.22× (3.08–3.37) | 4.95× (4.77–5.14) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.015 s | 1,281 | 6.3 | 1.83× (1.70–1.96) | 2.09× (1.94–2.25) | 2.98× (2.77–3.20) | 2.29× (2.10–2.48) | 4.73× (4.43–5.05) | 3.77× (3.50–4.07) | 3.17× (2.96–3.40) | 2.63× (2.47–2.81) | 4.05× (3.77–4.35) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.075 s | 107 | 24.7 | 1.49× (1.48–1.50) | 3.35× (3.29–3.40) | 3.02× (2.96–3.08) | 2.97× (2.92–3.03) | 3.35× (3.30–3.40) | 3.82× (3.77–3.87) | 3.81× (3.79–3.84) | 1.46× (1.45–1.47) | 1.64× (1.62–1.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.047 s | 171 | 27.9 | 1.41× (1.35–1.47) | 3.18× (3.00–3.38) | 2.90× (2.80–3.00) | 3.71× (3.54–3.89) | 3.45× (3.33–3.59) | 6.04× (5.84–6.25) | 6.03× (5.82–6.26) | 2.31× (2.23–2.40) | 2.60× (2.51–2.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.037 s | 216 | 37.3 | 1.46× (1.42–1.50) | 2.79× (2.71–2.87) | 2.81× (2.73–2.90) | 3.30× (3.11–3.49) | 3.61× (3.53–3.70) | 7.62× (7.43–7.80) | 7.61× (7.40–7.82) | 2.92× (2.83–3.01) | 3.28× (3.19–3.37) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.080 s | 120 | 22.0 | 1.59× (1.58–1.60) | 3.96× (3.92–4.00) | 3.29× (3.25–3.33) | 3.31× (3.28–3.35) | 3.74× (3.66–3.83) | 4.73× (4.69–4.78) | 5.06× (5.02–5.09) | 1.70× (1.69–1.72) | 2.01× (1.99–2.03) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.049 s | 196 | 25.3 | 1.44× (1.38–1.51) | 3.54× (3.44–3.65) | 3.11× (3.00–3.22) | 4.18× (4.07–4.29) | 3.68× (3.59–3.76) | 7.57× (7.37–7.78) | 8.09× (7.90–8.28) | 2.73× (2.66–2.80) | 3.21× (3.13–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.041 s | 236 | 34.1 | 1.51× (1.45–1.56) | 2.94× (2.83–3.05) | 2.91× (2.80–3.02) | 4.07× (3.41–4.86) | 3.55× (3.47–3.63) | 9.11× (8.87–9.34) | 9.73× (9.48–9.98) | 3.28× (3.19–3.37) | 3.86× (3.76–3.96) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,266 | 2.4 | 0.73× (0.72–0.74) | 3.87× (3.82–3.92) | 5.40× (5.32–5.48) | 3.79× (3.72–3.86) | 8.59× (8.46–8.73) | 2.84× (2.80–2.88) | 2.85× (2.79–2.91) | 1.16× (1.15–1.18) | 2.59× (2.56–2.62) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 952 | 3.4 | 0.48× (0.47–0.49) | 2.91× (2.84–2.98) | 5.02× (4.89–5.15) | 2.87× (2.80–2.94) | 6.41× (6.29–6.52) | 2.13× (2.08–2.18) | 2.14× (2.08–2.19) | 0.87× (0.85–0.90) | 1.94× (1.90–1.99) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 935 | 3.3 | 0.48× (0.47–0.49) | 2.88× (2.86–2.91) | 4.97× (4.91–5.02) | 2.85× (2.81–2.89) | 6.33× (6.23–6.44) | 2.11× (2.08–2.14) | 2.11× (2.07–2.16) | 0.86× (0.85–0.88) | 1.92× (1.90–1.94) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 0.039 s | 402 | 6.7 | 2.08× (2.06–2.10) | 4.69× (4.61–4.77) | 5.14× (5.09–5.20) | 5.38× (5.33–5.43) | 5.63× (5.55–5.71) | 5.47× (5.41–5.53) | 5.30× (5.24–5.37) | 1.80× (1.78–1.81) | 2.08× (2.04–2.12) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 0.028 s | 567 | 8.8 | 1.62× (1.60–1.64) | 4.00× (3.55–4.52) | 4.62× (4.47–4.78) | 5.15× (4.95–5.36) | 5.08× (5.01–5.16) | 7.73× (7.59–7.88) | 7.49× (7.33–7.65) | 2.54× (2.49–2.58) | 2.94× (2.88–3.00) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 0.027 s | 591 | 14.2 | 1.47× (1.39–1.55) | 2.70× (2.55–2.87) | 3.45× (3.27–3.64) | 3.89× (3.73–4.05) | 4.24× (4.01–4.47) | 8.11× (7.68–8.56) | 7.86× (7.45–8.29) | 2.66× (2.53–2.80) | 3.09× (2.93–3.25) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.02× (2.98–3.05) | 7.51× (7.44–7.58) | 7.84× (7.75–7.92) | 8.99× (8.88–9.10) | 7.93× (7.80–8.06) | 8.24× (8.18–8.31) | 7.82× (7.75–7.88) | 2.35× (2.33–2.37) | 2.67× (2.64–2.70) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.84× (2.82–2.87) | 7.02× (6.93–7.12) | 7.48× (7.35–7.61) | 8.63× (8.46–8.79) | 7.30× (7.15–7.46) | 7.49× (7.34–7.64) | 7.10× (6.93–7.27) | 2.14× (2.10–2.18) | 2.43× (2.39–2.47) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 2.94× (2.86–3.03) | 5.35× (5.24–5.47) | 5.80× (5.64–5.96) | 6.47× (6.36–6.59) | 5.65× (5.53–5.77) | 4.84× (4.74–4.95) | 4.59× (4.49–4.70) | 1.38× (1.35–1.41) | 1.57× (1.53–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.67–0.70) | 3.42× (3.31–3.54) | 4.37× (4.24–4.49) | 3.84× (3.74–3.96) | 6.65× (6.43–6.88) | 2.97× (2.88–3.06) | 2.96× (2.88–3.04) | 1.12× (1.10–1.14) | 2.06× (2.01–2.11) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.55) | 2.64× (2.57–2.72) | 4.69× (4.60–4.79) | 3.17× (3.09–3.24) | 5.44× (5.33–5.55) | 2.38× (2.32–2.44) | 2.38× (2.32–2.43) | 0.90× (0.88–0.92) | 1.65× (1.61–1.70) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.53) | 2.94× (2.67–3.22) | 4.66× (4.60–4.72) | 3.15× (3.10–3.21) | 5.45× (5.36–5.54) | 2.38× (2.34–2.43) | 2.37× (2.34–2.41) | 0.90× (0.88–0.92) | 1.65× (1.62–1.69) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.05× (3.00–3.11) | 3.50× (3.43–3.57) | 4.16× (4.09–4.22) | 4.77× (4.67–4.86) | 5.58× (5.46–5.71) | 3.20× (3.09–3.31) | 2.70× (2.65–2.75) | 2.25× (2.20–2.31) | 3.05× (2.99–3.11) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.31–2.45) | 2.78× (2.67–2.89) | 3.31× (3.22–3.39) | 3.67× (3.55–3.80) | 4.26× (4.12–4.41) | 2.32× (2.20–2.45) | 1.96× (1.89–2.03) | 1.64× (1.58–1.70) | 2.21× (2.15–2.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.06× (1.95–2.18) | 1.87× (1.77–1.97) | 2.25× (2.14–2.35) | 2.22× (2.12–2.33) | 2.50× (2.38–2.62) | 1.20× (1.15–1.26) | 1.02× (0.96–1.07) | 0.85× (0.81–0.89) | 1.15× (1.09–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.48× (1.47–1.50) | 3.23× (3.19–3.28) | 2.93× (2.89–2.97) | 2.93× (2.88–2.99) | 3.30× (3.25–3.35) | 3.76× (3.71–3.82) | 3.76× (3.73–3.78) | 1.45× (1.45–1.46) | 1.59× (1.58–1.60) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.39× (1.37–1.41) | 3.09× (2.99–3.19) | 2.65× (2.60–2.70) | 3.43× (3.37–3.50) | 3.01× (2.94–3.08) | 3.28× (3.21–3.36) | 3.28× (3.20–3.36) | 1.27× (1.24–1.30) | 1.39× (1.35–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.50× (1.45–1.56) | 2.81× (2.77–2.85) | 2.33× (2.26–2.40) | 3.09× (3.01–3.17) | 2.92× (2.87–2.96) | 2.47× (2.41–2.53) | 2.47× (2.42–2.51) | 0.96× (0.93–0.98) | 1.04× (1.02–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.57–1.59) | 3.86× (3.83–3.89) | 3.19× (3.15–3.23) | 3.27× (3.23–3.31) | 3.69× (3.61–3.77) | 4.66× (4.61–4.71) | 4.98× (4.95–5.01) | 1.69× (1.68–1.70) | 1.90× (1.88–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.44× (1.43–1.45) | 3.52× (3.46–3.59) | 2.84× (2.78–2.90) | 3.95× (3.87–4.03) | 3.28× (3.24–3.32) | 4.03× (3.98–4.08) | 4.31× (4.24–4.37) | 1.46× (1.44–1.48) | 1.64× (1.62–1.66) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.70× (1.66–1.75) | 3.26× (3.18–3.35) | 2.46× (2.42–2.52) | 3.82× (3.16–4.62) | 3.17× (3.07–3.26) | 3.00× (2.92–3.07) | 3.20× (3.13–3.28) | 1.09× (1.06–1.11) | 1.22× (1.19–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.78–0.80) | 3.01× (2.96–3.06) | 3.91× (3.83–3.99) | 3.38× (3.31–3.44) | 7.46× (7.32–7.62) | 2.59× (2.54–2.64) | 2.58× (2.52–2.63) | 1.15× (1.12–1.18) | 1.76× (1.72–1.79) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.55) | 2.12× (2.08–2.17) | 3.66× (3.60–3.72) | 2.54× (2.49–2.60) | 5.40× (5.32–5.48) | 1.87× (1.83–1.91) | 1.86× (1.83–1.90) | 0.83× (0.81–0.85) | 1.27× (1.24–1.30) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.53) | 2.30× (2.28–2.33) | 3.65× (3.60–3.71) | 2.59× (2.56–2.62) | 5.50× (5.42–5.58) | 1.91× (1.88–1.94) | 1.90× (1.87–1.94) | 0.85× (0.83–0.87) | 1.30× (1.28–1.32) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 2.05× (2.03–2.07) | 4.45× (4.41–4.50) | 4.87× (4.81–4.93) | 5.24× (5.18–5.29) | 5.48× (5.39–5.56) | 5.32× (5.26–5.38) | 5.16× (5.09–5.23) | 1.77× (1.75–1.79) | 1.97× (1.95–1.98) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 1.66× (1.65–1.67) | 3.61× (3.57–3.66) | 3.95× (3.92–3.98) | 4.56× (4.53–4.59) | 4.27× (4.22–4.32) | 4.03× (3.98–4.09) | 3.91× (3.85–3.97) | 1.34× (1.33–1.36) | 1.49× (1.47–1.51) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 1.59× (1.53–1.65) | 2.75× (2.69–2.82) | 3.02× (2.96–3.08) | 3.43× (3.36–3.51) | 3.23× (3.14–3.32) | 2.51× (2.44–2.59) | 2.44× (2.36–2.52) | 0.84× (0.82–0.86) | 0.93× (0.90–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.31–0.31) | 0.33× (0.32–0.34) | 0.97× (0.97–0.98) | 0.79× (0.77–0.81) | 11.02× (10.99–11.04) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.42–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.34–0.35) | 0.47× (0.40–0.54) | 0.71× (0.69–0.73) | 0.60× (0.59–0.62) | 5.65× (5.52–5.78) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.36× (0.34–0.38) | 0.54× (0.49–0.60) | 0.64× (0.61–0.67) | 0.56× (0.53–0.60) | 3.72× (3.54–3.92) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.21× (0.21–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.86–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.18× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.59) | 2.25× (2.24–2.26) | 0.88× (0.87–0.89) | 10.60× (10.56–10.64) | 0.87× (0.86–0.87) | 0.91× (0.91–0.91) | 0.98× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.68× (0.65–0.71) | 0.65× (0.59–0.72) | 1.60× (1.55–1.66) | 0.81× (0.78–0.83) | 5.81× (5.61–6.02) | 0.47× (0.46–0.49) | 0.50× (0.48–0.51) | 0.54× (0.52–0.56) | 0.26× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.65× (0.62–0.69) | 0.70× (0.64–0.77) | 1.18× (1.13–1.23) | 0.73× (0.69–0.77) | 3.42× (3.27–3.57) | 0.27× (0.26–0.28) | 0.28× (0.27–0.29) | 0.31× (0.29–0.32) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.73–0.74) | 5.15× (5.13–5.17) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.48–0.52) | 0.42× (0.41–0.43) | 0.90× (0.87–0.92) | 0.71× (0.68–0.74) | 3.11× (3.03–3.20) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.66× (0.65–0.67) | 0.46× (0.46–0.47) | 0.89× (0.87–0.90) | 0.84× (0.82–0.86) | 2.59× (2.55–2.63) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.25–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.16–5.19) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.49) | 0.37× (0.35–0.40) | 0.83× (0.79–0.86) | 0.69× (0.65–0.73) | 2.84× (2.73–2.95) | 0.18× (0.17–0.18) | 0.19× (0.18–0.20) | 0.28× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.50) | 0.80× (0.79–0.81) | 0.83× (0.81–0.86) | 2.30× (2.28–2.33) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.26–0.29) | 1.28× (1.28–1.28) | 0.92× (0.92–0.93) | 6.42× (6.41–6.44) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.10–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.86–1.87) | 0.90× (0.89–0.90) | 6.18× (6.15–6.20) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.16× (6.14–6.17) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.72× (0.71–0.73) | 7.00× (6.99–7.01) | 0.42× (0.42–0.42) | 0.46× (0.46–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 35 MB | 0.49× (0.48–0.51) | 0.45× (0.41–0.48) | 1.10× (1.07–1.13) | 0.74× (0.71–0.77) | 3.64× (3.54–3.75) | 0.22× (0.21–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.17× (0.17–0.18) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 54 MB | 0.53× (0.52–0.54) | 0.52× (0.47–0.58) | 0.95× (0.93–0.97) | 0.79× (0.78–0.80) | 2.44× (2.41–2.47) | 0.14× (0.14–0.14) | 0.16× (0.15–0.16) | 0.23× (0.23–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 744 | 1.35 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,306 | 1.49 | 1.10× (1.08–1.12) | 86% | 1.03× (1.02–1.04) | 1.04× (1.02–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,554 | 2.30 | 1.70× (1.66–1.75) | 52% | 1.21× (1.19–1.23) | 1.66× (1.60–1.72) |

**Best:** mibz2 at 4 threads (1,554 MB/s); lbzip2 at 4 threads (314 MB/s); pbz2 at 4 threads (499 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.84, mibz2 4t 1.05, lbzip2 1t 0.07, lbzip2 2t 0.23, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.44, pbz2 4t 0.53. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 15%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.37 | 0.01 | 0.07 | 0.135 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 35.0s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.39 | 10.1% |
| MTF + RLE2 | 0.86 | 22.4% |
| T-vector build | 0.75 | 19.6% |
| walk (the one each build uses) | 1.59 | 41.5% |
| of which: segment assembly | 0.07 | 1.7% |
| RLE1 | 0.09 | 2.3% |
| CRC | 0.15 | 3.8% |
| **total** | 3.83 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.286 | 0.690 | (in its total) | 2.42× (2.40–2.43) |  |
| walk | 0.598 | 1.537 | (in its total) | 2.58× (2.57–2.60) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.025 | 0.028 | (in its total) | 1.15× (1.14–1.16) |  |
| inverse BWT, total | 0.908 | 2.256 | 1.261 | 2.49× (2.48–2.51) | 1.40× (1.38–1.41) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 41m11s ± 5m08s |
| 4 threads | 19m45s ± 2m48s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m28s ± 1m57s |
| the scanner alone (its serial part) | 5m06s ± 32.9s |
| the workers alone, over 4 | 13m27s ± 1m57s |

At 4 threads the workers bound it. Per byte: the scanner 3.0 ns a byte of bz2, the workers 1.76 ns a byte of output at 4 threads (CPU, summed over them), 1.18 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,342,920 | 15,684,538 | \`6b51b87d50bfb705…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

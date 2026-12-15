# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3397/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`e930751`](<https://github.com/lmmx/mibz2/commit/e9307512ee5956a86d2d1beb338f7f0059f8fe7e>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49431056294>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.369 s | 568 | 5.6 | 3.85× (3.84–3.86) | 8.72× (8.66–8.78) | 9.26× (9.21–9.31) | 10.22× (10.18–10.26) | 9.29× (9.25–9.34) | 9.69× (9.66–9.73) | 9.42× (9.38–9.46) | 3.02× (3.01–3.02) | 2.65× (2.64–2.66) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.220 s | 954 | 6.5 | 3.52× (3.46–3.58) | 7.54× (7.41–7.68) | 9.00× (8.89–9.11) | 8.96× (8.89–9.03) | 8.12× (8.05–8.19) | 16.20× (16.04–16.35) | 15.73× (15.56–15.91) | 5.04× (5.00–5.08) | 4.43× (4.39–4.47) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.182 s | 1,149 | 10.4 | 3.48× (3.42–3.54) | 6.45× (6.35–6.55) | 7.59× (7.46–7.72) | 7.51× (7.36–7.66) | 7.34× (7.20–7.49) | 19.36× (18.98–19.75) | 18.81× (18.40–19.22) | 6.03× (5.92–6.14) | 5.29× (5.20–5.39) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,394 | 2.5 | 0.73× (0.72–0.75) | 3.54× (3.48–3.60) | 5.04× (4.96–5.13) | 4.22× (4.17–4.29) | 7.24× (7.12–7.36) | 3.20× (3.16–3.25) | 3.24× (3.19–3.29) | 1.29× (1.28–1.31) | 1.43× (1.41–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,163 | 3.1 | 0.54× (0.54–0.55) | 2.97× (2.93–3.02) | 6.00× (5.90–6.10) | 3.59× (3.53–3.65) | 6.06× (5.96–6.17) | 2.69× (2.64–2.74) | 2.72× (2.68–2.76) | 1.09× (1.06–1.11) | 1.20× (1.18–1.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,170 | 3.0 | 0.55× (0.54–0.56) | 2.97× (2.93–3.01) | 5.80× (5.61–6.00) | 3.56× (3.50–3.61) | 6.00× (5.91–6.09) | 2.68× (2.64–2.72) | 2.71× (2.68–2.75) | 1.08× (1.06–1.10) | 1.20× (1.18–1.21) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 663 | 5.0 | 3.05× (3.02–3.08) | 3.45× (3.43–3.48) | 4.18× (4.15–4.22) | 4.49× (4.45–4.53) | 4.94× (4.89–4.99) | 3.32× (3.30–3.34) | 3.09× (3.06–3.12) | 2.17× (2.15–2.20) | 2.34× (2.24–2.45) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,034 | 6.2 | 2.55× (2.41–2.71) | 3.18× (2.98–3.39) | 4.57× (4.11–5.08) | 3.86× (3.63–4.10) | 5.23× (4.99–5.49) | 5.00× (4.74–5.27) | 4.64× (4.41–4.89) | 3.27× (3.10–3.45) | 3.52× (3.29–3.77) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,071 | 10.6 | 2.10× (2.07–2.13) | 2.28× (2.23–2.34) | 3.45× (3.32–3.58) | 2.65× (2.58–2.72) | 4.59× (4.50–4.69) | 5.30× (5.19–5.42) | 4.93× (4.82–5.03) | 3.47× (3.39–3.55) | 3.74× (3.51–3.98) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.105 s | 76 | 42.1 | 1.52× (1.51–1.53) | 3.38× (3.37–3.40) | 3.11× (3.09–3.13) | 3.16× (3.15–3.17) | 3.49× (3.48–3.50) | 3.82× (3.81–3.82) | 3.90× (3.88–3.91) | 1.38× (1.37–1.38) | 1.38× (1.35–1.41) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 133 | 45.5 | 1.56× (1.46–1.67) | 3.37× (3.29–3.46) | 3.28× (3.20–3.36) | 3.97× (3.92–4.02) | 3.70× (3.64–3.77) | 6.66× (6.55–6.77) | 6.80× (6.69–6.92) | 2.40× (2.37–2.44) | 2.41× (2.35–2.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.050 s | 160 | 61.5 | 1.60× (1.56–1.64) | 3.18× (3.10–3.25) | 2.99× (2.91–3.08) | 3.73× (3.64–3.82) | 3.69× (3.63–3.76) | 8.04× (7.90–8.19) | 8.22× (8.08–8.36) | 2.91× (2.85–2.96) | 2.91× (2.83–2.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.117 s | 82 | 39.2 | 1.55× (1.54–1.55) | 3.74× (3.72–3.76) | 3.23× (3.20–3.26) | 3.33× (3.32–3.35) | 3.74× (3.71–3.77) | 4.50× (4.48–4.51) | 4.76× (4.74–4.78) | 1.60× (1.59–1.60) | 1.64× (1.63–1.65) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 42.2 | 1.43× (1.33–1.55) | 3.39× (3.12–3.68) | 3.15× (2.93–3.40) | 4.24× (3.89–4.63) | 3.66× (3.38–3.97) | 7.61× (7.05–8.22) | 8.06× (7.44–8.72) | 2.70× (2.51–2.91) | 2.78× (2.56–3.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 172 | 59.1 | 1.62× (1.58–1.66) | 3.38× (3.30–3.46) | 3.08× (3.01–3.14) | 4.10× (4.02–4.18) | 3.64× (3.59–3.69) | 9.34× (9.20–9.47) | 9.88× (9.73–10.04) | 3.31× (3.27–3.36) | 3.41× (3.34–3.47) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,111 | 3.4 | 0.84× (0.82–0.86) | 3.40× (3.35–3.46) | 4.89× (4.64–5.14) | 3.86× (3.79–3.92) | 8.32× (8.18–8.47) | 2.95× (2.90–3.00) | 3.00× (2.95–3.04) | 1.25× (1.24–1.27) | 1.16× (1.14–1.18) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 855 | 4.4 | 0.53× (0.51–0.54) | 2.63× (2.57–2.70) | 5.34× (5.21–5.47) | 3.01× (2.94–3.08) | 6.44× (6.31–6.58) | 2.28× (2.23–2.32) | 2.31× (2.26–2.36) | 0.97× (0.95–0.99) | 0.90× (0.87–0.92) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 848 | 4.4 | 0.53× (0.53–0.54) | 2.63× (2.62–2.65) | 5.33× (5.30–5.37) | 3.01× (2.99–3.04) | 6.41× (6.30–6.52) | 2.28× (2.25–2.30) | 2.31× (2.29–2.34) | 0.97× (0.95–0.98) | 0.90× (0.89–0.91) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.054 s | 295 | 11.0 | 2.31× (2.27–2.35) | 4.89× (4.81–4.96) | 5.48× (5.38–5.58) | 5.57× (5.47–5.67) | 5.65× (5.55–5.74) | 5.79× (5.70–5.88) | 5.65× (5.56–5.74) | 1.86× (1.83–1.89) | 1.88× (1.85–1.91) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 427 | 14.2 | 1.84× (1.78–1.90) | 3.88× (3.74–4.03) | 4.95× (4.89–5.02) | 4.95× (4.84–5.07) | 4.99× (4.86–5.12) | 8.41× (8.21–8.60) | 8.21× (8.01–8.40) | 2.70× (2.63–2.77) | 2.73× (2.67–2.80) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 498 | 22.1 | 1.81× (1.75–1.88) | 3.21× (3.10–3.33) | 4.26× (4.11–4.41) | 4.51× (4.35–4.68) | 4.65× (4.53–4.78) | 9.72× (9.43–10.03) | 9.49× (9.21–9.78) | 3.12× (3.03–3.21) | 3.16× (3.06–3.26) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.83× (3.82–3.84) | 8.67× (8.61–8.73) | 9.21× (9.16–9.25) | 10.18× (10.14–10.22) | 9.25× (9.21–9.30) | 9.65× (9.61–9.68) | 9.37× (9.33–9.41) | 3.01× (3.00–3.01) | 2.63× (2.62–2.64) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.31× (3.30–3.32) | 7.59× (7.51–7.67) | 8.31× (8.27–8.35) | 9.07× (9.04–9.11) | 7.87× (7.85–7.90) | 8.24× (8.19–8.29) | 8.01× (7.95–8.07) | 2.57× (2.56–2.58) | 2.24× (2.23–2.25) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.41× (3.28–3.54) | 6.92× (6.70–7.15) | 7.44× (7.18–7.70) | 8.10× (7.84–8.37) | 7.23× (7.00–7.46) | 5.31× (5.15–5.48) | 5.16× (5.01–5.31) | 1.66× (1.60–1.71) | 1.45× (1.40–1.49) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.76× (0.74–0.78) | 3.19× (3.14–3.25) | 4.31× (4.24–4.39) | 3.87× (3.82–3.93) | 6.56× (6.44–6.67) | 2.96× (2.92–3.00) | 3.00× (2.95–3.05) | 1.26× (1.25–1.27) | 0.91× (0.90–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.59) | 2.68× (2.64–2.72) | 5.16× (5.08–5.24) | 3.25× (3.20–3.30) | 5.42× (5.33–5.51) | 2.44× (2.40–2.48) | 2.48× (2.44–2.51) | 1.04× (1.02–1.06) | 0.75× (0.74–0.76) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.02× (2.94–3.11) | 5.17× (5.09–5.25) | 3.29× (3.24–3.33) | 5.45× (5.36–5.53) | 2.48× (2.45–2.52) | 2.52× (2.49–2.55) | 1.06× (1.03–1.08) | 0.77× (0.76–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.94× (2.92–2.96) | 3.21× (3.19–3.23) | 3.76× (3.73–3.79) | 4.30× (4.27–4.33) | 4.73× (4.69–4.76) | 3.19× (3.18–3.21) | 2.97× (2.95–3.00) | 2.11× (2.08–2.14) | 2.03× (2.00–2.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.53× (2.49–2.57) | 2.78× (2.74–2.81) | 3.41× (3.33–3.49) | 3.61× (3.56–3.66) | 3.97× (3.91–4.04) | 2.60× (2.57–2.64) | 2.42× (2.38–2.45) | 1.72× (1.70–1.74) | 1.66× (1.62–1.69) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.18× (2.13–2.23) | 1.98× (1.93–2.04) | 2.46× (2.40–2.51) | 2.38× (2.33–2.44) | 2.51× (2.46–2.56) | 1.50× (1.47–1.54) | 1.40× (1.37–1.43) | 0.99× (0.96–1.02) | 0.96× (0.93–0.99) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.52) | 3.30× (3.28–3.31) | 3.01× (2.99–3.03) | 3.12× (3.11–3.13) | 3.45× (3.44–3.46) | 3.77× (3.76–3.78) | 3.85× (3.84–3.87) | 1.37× (1.37–1.38) | 1.34× (1.34–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.45–1.47) | 3.18× (3.15–3.21) | 2.91× (2.88–2.93) | 3.68× (3.65–3.71) | 3.24× (3.22–3.26) | 3.50× (3.47–3.53) | 3.58× (3.55–3.61) | 1.27× (1.27–1.28) | 1.25× (1.24–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.70–1.78) | 3.20× (3.07–3.34) | 2.80× (2.73–2.86) | 3.62× (3.55–3.68) | 3.25× (3.19–3.31) | 2.59× (2.54–2.63) | 2.64× (2.60–2.69) | 0.94× (0.93–0.96) | 0.92× (0.91–0.94) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.53–1.54) | 3.67× (3.65–3.68) | 3.14× (3.11–3.18) | 3.30× (3.29–3.31) | 3.70× (3.67–3.73) | 4.44× (4.43–4.46) | 4.70× (4.68–4.72) | 1.59× (1.58–1.59) | 1.58× (1.58–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.47–1.50) | 3.49× (3.45–3.53) | 3.02× (2.99–3.04) | 4.03× (3.98–4.09) | 3.44× (3.40–3.48) | 4.10× (4.06–4.14) | 4.34× (4.29–4.39) | 1.47× (1.45–1.48) | 1.46× (1.45–1.47) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.73–1.81) | 3.59× (3.52–3.67) | 2.78× (2.73–2.82) | 3.75× (3.68–3.81) | 3.30× (3.24–3.37) | 2.91× (2.85–2.98) | 3.08× (3.02–3.15) | 1.04× (1.02–1.07) | 1.04× (1.02–1.06) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.86× (0.86–0.87) | 2.91× (2.88–2.94) | 4.06× (4.02–4.10) | 3.40× (3.36–3.45) | 7.15× (7.07–7.22) | 2.64× (2.61–2.67) | 2.68× (2.65–2.70) | 1.21× (1.19–1.22) | 0.90× (0.89–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.16× (2.11–2.21) | 4.20× (4.12–4.29) | 2.67× (2.61–2.74) | 5.51× (5.38–5.64) | 2.01× (1.97–2.06) | 2.05× (2.00–2.09) | 0.92× (0.90–0.95) | 0.69× (0.67–0.71) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.48× (2.38–2.57) | 4.27× (4.20–4.35) | 2.75× (2.72–2.78) | 5.62× (5.51–5.74) | 2.07× (2.04–2.10) | 2.10× (2.07–2.13) | 0.95× (0.93–0.97) | 0.71× (0.70–0.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.24–2.30) | 4.64× (4.56–4.71) | 5.29× (5.22–5.37) | 5.42× (5.33–5.51) | 5.50× (5.42–5.59) | 5.64× (5.56–5.72) | 5.50× (5.42–5.59) | 1.83× (1.80–1.86) | 1.69× (1.67–1.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.85× (1.83–1.86) | 3.75× (3.69–3.82) | 4.47× (4.43–4.52) | 4.70× (4.65–4.76) | 4.34× (4.29–4.39) | 4.40× (4.35–4.45) | 4.29× (4.24–4.34) | 1.43× (1.41–1.45) | 1.32× (1.30–1.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.91× (1.87–1.95) | 3.31× (3.27–3.35) | 3.68× (3.65–3.72) | 3.99× (3.92–4.07) | 3.69× (3.64–3.73) | 2.83× (2.80–2.86) | 2.76× (2.73–2.79) | 0.92× (0.91–0.93) | 0.85× (0.84–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.33) | 0.29× (0.28–0.31) | 1.01× (1.00–1.01) | 0.81× (0.81–0.81) | 11.38× (11.36–11.41) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.37) | 0.50× (0.44–0.58) | 0.72× (0.69–0.75) | 0.62× (0.59–0.65) | 5.77× (5.53–6.01) | 0.14× (0.14–0.15) | 0.15× (0.14–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 86 MB | 0.36× (0.34–0.37) | 0.50× (0.41–0.60) | 0.63× (0.60–0.66) | 0.56× (0.53–0.59) | 3.70× (3.52–3.88) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.84× (4.82–4.85) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.79–4.81) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.79× (4.78–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.70) | 0.57× (0.55–0.59) | 2.23× (2.21–2.24) | 0.87× (0.85–0.88) | 10.51× (10.43–10.58) | 0.88× (0.87–0.88) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.72) | 0.63× (0.57–0.69) | 1.68× (1.65–1.72) | 0.86× (0.84–0.88) | 6.12× (6.00–6.24) | 0.51× (0.50–0.52) | 0.52× (0.50–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.68–0.71) | 0.76× (0.71–0.80) | 1.25× (1.22–1.29) | 0.79× (0.77–0.82) | 3.74× (3.64–3.83) | 0.30× (0.29–0.31) | 0.31× (0.30–0.31) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.13× (5.11–5.14) | 0.33× (0.33–0.33) | 0.35× (0.35–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.40× (0.38–0.42) | 0.89× (0.86–0.92) | 0.71× (0.68–0.74) | 3.07× (2.98–3.17) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.63× (0.61–0.64) | 0.45× (0.44–0.47) | 0.86× (0.85–0.88) | 0.82× (0.80–0.84) | 2.51× (2.46–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.23–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.82× (0.82–0.83) | 5.16× (5.15–5.17) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.46× (0.44–0.48) | 0.34× (0.31–0.37) | 0.82× (0.79–0.86) | 0.70× (0.67–0.73) | 2.82× (2.70–2.94) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.58–0.61) | 0.48× (0.45–0.51) | 0.79× (0.79–0.80) | 0.82× (0.80–0.84) | 2.29× (2.27–2.31) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.26) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.38× (6.35–6.40) | 0.43× (0.43–0.43) | 0.44× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.90–0.91) | 6.10× (6.08–6.12) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.90–0.91) | 6.08× (6.06–6.11) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.41× (0.41–0.42) | 1.51× (1.51–1.51) | 0.73× (0.72–0.73) | 7.00× (6.98–7.01) | 0.43× (0.43–0.44) | 0.46× (0.46–0.46) | 0.68× (0.67–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.48–0.51) | 0.43× (0.39–0.48) | 1.11× (1.06–1.17) | 0.75× (0.72–0.78) | 3.65× (3.55–3.76) | 0.23× (0.22–0.23) | 0.24× (0.24–0.25) | 0.36× (0.34–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.51) | 0.48× (0.44–0.52) | 0.89× (0.86–0.92) | 0.75× (0.73–0.78) | 2.30× (2.23–2.38) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 568 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 954 | 2.07 | 1.17× (1.17–1.17) | 84% | 1.02× (1.01–1.04) | 1.01× (1.01–1.01) |
| 4: all 4 CPUs, sharing SMT siblings | 1,149 | 3.28 | 1.82× (1.76–1.88) | 50% | 1.45× (1.43–1.47) | 1.61× (1.60–1.63) |

**Best:** mibz2 at 4 threads (1,149 MB/s); lbzip2 at 4 threads (177 MB/s); pbz2 at 4 threads (326 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 0.95, lbzip2 1t 0.04, lbzip2 2t 0.22, lbzip2 4t 0.29, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.55 | 0.02 | 0.08 | 0.182 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3156 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 57.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.61 | 7.0% |
| MTF + RLE2 | 1.31 | 15.1% |
| T-vector build | 1.26 | 14.5% |
| walk (the one each build uses) | 5.21 | 60.3% |
| of which: segment assembly | 0.26 | 2.9% |
| RLE1 | 0.16 | 1.8% |
| CRC | 0.11 | 1.3% |
| **total** | 8.65 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.374 | 0.946 | (in its total) | 2.53× (2.53–2.54) |  |
| walk | 1.559 | 3.015 | (in its total) | 1.93× (1.93–1.94) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.081 | 0.074 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 2.014 | 4.035 | 2.056 | 2.00× (2.00–2.01) | 1.02× (1.02–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m39s ± 6m35s |
| 4 threads | 26m52s ± 3m48s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m21s ± 2m49s |
| the scanner alone (its serial part) | 6m42s ± 32.2s |
| the workers alone, over 4 | 19m21s ± 2m49s |

At 4 threads the workers bound it. Per byte: the scanner 3.9 ns a byte of bz2, the workers 2.54 ns a byte of output at 4 threads (CPU, summed over them), 1.54 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3156.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

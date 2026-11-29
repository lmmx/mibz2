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

The latest record: [`8904c6a`](<https://github.com/lmmx/mibz2/commit/8904c6a975ea277feaafdbc34109408e7a56fb41>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46291459429>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.298 s | 702 | 6.2 | 2.94× (2.85–3.03) | 7.33× (7.13–7.55) | 7.68× (7.44–7.92) | 8.71× (8.47–8.96) | 7.82× (7.57–8.08) | 7.99× (7.79–8.20) | 7.57× (7.39–7.76) | 2.30× (2.26–2.33) | 2.68× (2.61–2.74) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.172 s | 1,221 | 7.0 | 3.16× (3.05–3.27) | 6.68× (6.31–7.07) | 8.03× (7.63–8.46) | 8.08× (7.68–8.51) | 7.33× (6.91–7.77) | 13.53× (12.81–14.29) | 12.82× (12.17–13.50) | 3.89× (3.73–4.05) | 4.53× (4.30–4.77) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.152 s | 1,380 | 11.2 | 3.13× (3.03–3.23) | 4.82× (4.69–4.95) | 6.61× (6.27–6.98) | 5.97× (5.75–6.19) | 6.00× (5.69–6.33) | 15.86× (15.49–16.23) | 15.03× (14.69–15.37) | 4.56× (4.46–4.66) | 5.31× (5.21–5.42) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,487 | 3.3 | 0.63× (0.62–0.64) | 3.88× (3.68–4.09) | 5.11× (4.88–5.36) | 4.10× (4.02–4.18) | 7.22× (7.11–7.33) | 3.04× (2.98–3.10) | 3.08× (3.01–3.15) | 1.12× (1.10–1.14) | 2.29× (2.23–2.35) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,227 | 4.1 | 0.49× (0.47–0.50) | 2.84× (2.65–3.06) | 5.48× (5.33–5.64) | 3.40× (3.33–3.47) | 5.91× (5.77–6.04) | 2.52× (2.47–2.58) | 2.56× (2.49–2.63) | 0.93× (0.90–0.96) | 1.91× (1.85–1.96) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,220 | 4.0 | 0.48× (0.47–0.48) | 2.86× (2.64–3.10) | 5.38× (5.21–5.56) | 3.46× (3.24–3.69) | 5.90× (5.75–6.05) | 2.48× (2.40–2.56) | 2.51× (2.44–2.59) | 0.91× (0.88–0.95) | 1.87× (1.83–1.92) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.018 s | 1,107 | 4.3 | 3.11× (3.04–3.18) | 3.93× (3.79–4.08) | 4.63× (4.47–4.80) | 4.91× (4.77–5.05) | 5.78× (5.57–6.00) | 3.23× (3.10–3.36) | 2.81× (2.67–2.96) | 2.35× (2.29–2.40) | 3.41× (3.30–3.53) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.014 s | 1,420 | 6.3 | 2.18× (2.03–2.33) | 2.95× (2.64–3.30) | 4.20× (3.79–4.65) | 3.69× (3.42–3.99) | 5.48× (5.09–5.90) | 3.96× (3.64–4.30) | 3.45× (3.19–3.72) | 2.87× (2.63–3.14) | 4.18× (3.86–4.54) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.016 s | 1,206 | 12.2 | 1.88× (1.77–2.01) | 2.00× (1.86–2.15) | 3.15× (2.87–3.45) | 2.24× (2.10–2.39) | 4.41× (4.12–4.72) | 3.53× (3.34–3.74) | 3.08× (2.90–3.27) | 2.57× (2.39–2.75) | 3.73× (3.52–3.96) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.079 s | 102 | 43.9 | 1.48× (1.36–1.62) | 3.22× (2.96–3.50) | 2.89× (2.68–3.12) | 2.81× (2.61–3.02) | 3.20× (2.96–3.47) | 3.59× (3.34–3.87) | 3.62× (3.34–3.93) | 1.40× (1.30–1.51) | 1.61× (1.50–1.74) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.051 s | 158 | 50.4 | 1.42× (1.30–1.54) | 3.04× (2.91–3.17) | 2.84× (2.64–3.06) | 3.56× (3.45–3.67) | 3.36× (3.15–3.59) | 5.78× (5.55–6.01) | 5.82× (5.60–6.06) | 2.25× (2.16–2.34) | 2.59× (2.48–2.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.041 s | 194 | 68.7 | 1.43× (1.39–1.47) | 2.73× (2.53–2.95) | 2.68× (2.52–2.84) | 3.23× (2.99–3.50) | 3.41× (3.28–3.54) | 7.11× (6.94–7.29) | 7.17× (6.98–7.36) | 2.77× (2.70–2.84) | 3.19× (3.08–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.083 s | 116 | 38.5 | 1.58× (1.56–1.60) | 3.90× (3.86–3.94) | 3.19× (3.13–3.26) | 3.21× (3.15–3.27) | 3.63× (3.56–3.70) | 4.61× (4.53–4.69) | 4.93× (4.83–5.03) | 1.68× (1.65–1.72) | 1.94× (1.89–1.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.053 s | 181 | 46.0 | 1.47× (1.38–1.57) | 3.58× (3.12–4.11) | 3.00× (2.85–3.16) | 4.02× (3.82–4.23) | 3.47× (3.34–3.61) | 7.16× (6.81–7.52) | 7.65× (7.27–8.05) | 2.61× (2.48–2.76) | 3.01× (2.88–3.16) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.045 s | 214 | 63.6 | 1.54× (1.49–1.59) | 2.92× (2.82–3.03) | 2.85× (2.69–3.01) | 3.69× (3.58–3.82) | 3.50× (3.27–3.74) | 8.67× (8.42–8.92) | 9.26× (9.02–9.52) | 3.17× (3.07–3.26) | 3.65× (3.58–3.72) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,190 | 4.4 | 0.73× (0.71–0.74) | 3.66× (3.62–3.70) | 5.03× (4.98–5.09) | 3.67× (3.59–3.76) | 8.41× (8.25–8.58) | 2.72× (2.68–2.77) | 2.74× (2.69–2.80) | 1.16× (1.13–1.18) | 2.45× (2.42–2.47) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 943 | 5.8 | 0.50× (0.44–0.57) | 2.84× (2.69–3.00) | 4.88× (4.61–5.16) | 2.84× (2.71–2.97) | 6.49× (6.13–6.88) | 2.11× (2.00–2.22) | 2.12× (2.02–2.23) | 0.90× (0.85–0.94) | 1.89× (1.79–2.00) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 913 | 5.7 | 0.45× (0.38–0.53) | 2.65× (2.25–3.11) | 4.52× (3.85–5.29) | 2.69× (2.30–3.14) | 5.95× (5.06–7.00) | 1.96× (1.68–2.28) | 1.97× (1.69–2.31) | 0.83× (0.71–0.98) | 1.76× (1.50–2.06) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 0.042 s | 373 | 12.2 | 2.02× (1.96–2.09) | 4.54× (4.37–4.72) | 4.99× (4.78–5.21) | 5.24× (4.94–5.55) | 5.38× (5.21–5.56) | 5.24× (5.05–5.44) | 5.12× (4.83–5.42) | 1.72× (1.66–1.79) | 2.10× (2.04–2.15) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 0.031 s | 500 | 16.7 | 1.58× (1.51–1.65) | 3.64× (3.32–3.99) | 4.28× (3.94–4.65) | 4.48× (4.24–4.72) | 4.60× (4.44–4.77) | 6.99× (6.73–7.25) | 6.82× (6.37–7.31) | 2.30× (2.21–2.39) | 2.79× (2.67–2.92) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 0.031 s | 501 | 27.1 | 1.46× (1.38–1.53) | 2.66× (2.43–2.90) | 3.44× (3.12–3.81) | 3.56× (3.34–3.79) | 3.93× (3.73–4.13) | 7.28× (6.83–7.76) | 7.11× (6.52–7.74) | 2.39× (2.26–2.53) | 2.91× (2.69–3.14) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 2.93× (2.84–3.01) | 7.28× (7.08–7.50) | 7.62× (7.39–7.86) | 8.66× (8.43–8.91) | 7.78× (7.53–8.04) | 7.95× (7.75–8.15) | 7.53× (7.36–7.72) | 2.29× (2.25–2.33) | 2.66× (2.60–2.72) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.91× (2.84–2.97) | 6.87× (6.70–7.04) | 7.38× (7.21–7.54) | 8.42× (8.24–8.61) | 7.21× (7.03–7.39) | 7.11× (6.93–7.30) | 6.74× (6.59–6.89) | 2.05× (2.00–2.09) | 2.38× (2.32–2.43) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.03× (2.92–3.15) | 5.30× (5.17–5.43) | 6.10× (5.90–6.30) | 6.57× (6.33–6.82) | 5.73× (5.52–5.95) | 4.49× (4.37–4.61) | 4.25× (4.15–4.36) | 1.29× (1.25–1.34) | 1.50× (1.45–1.55) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.32× (3.22–3.43) | 4.26× (4.17–4.35) | 3.74× (3.67–3.81) | 6.50× (6.40–6.60) | 2.80× (2.74–2.86) | 2.83× (2.77–2.90) | 1.11× (1.08–1.13) | 2.02× (1.98–2.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.53× (0.51–0.54) | 2.56× (2.51–2.60) | 4.57× (4.51–4.64) | 3.05× (2.99–3.11) | 5.19× (5.07–5.31) | 2.27× (2.22–2.32) | 2.30× (2.24–2.36) | 0.90× (0.87–0.93) | 1.64× (1.60–1.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.52) | 2.76× (2.70–2.82) | 4.56× (4.48–4.63) | 3.17× (2.97–3.38) | 5.30× (5.17–5.43) | 2.29× (2.22–2.35) | 2.32× (2.25–2.39) | 0.91× (0.88–0.93) | 1.65× (1.62–1.69) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.92× (2.85–2.99) | 3.36× (3.27–3.45) | 4.04× (3.90–4.18) | 4.58× (4.46–4.70) | 5.38× (5.20–5.57) | 3.04× (2.93–3.16) | 2.64× (2.50–2.79) | 2.21× (2.15–2.27) | 2.97× (2.90–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.23× (2.14–2.32) | 2.59× (2.50–2.68) | 3.12× (2.99–3.25) | 3.38× (3.25–3.52) | 3.84× (3.71–3.98) | 2.09× (2.00–2.19) | 1.81× (1.71–1.93) | 1.52× (1.46–1.58) | 2.04× (1.95–2.13) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.05× (1.97–2.14) | 1.75× (1.68–1.82) | 2.12× (2.05–2.21) | 2.05× (1.94–2.16) | 2.24× (2.16–2.32) | 1.07× (1.03–1.13) | 0.93× (0.87–1.00) | 0.78× (0.75–0.81) | 1.05× (1.01–1.09) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.48× (1.35–1.61) | 3.10× (2.87–3.34) | 2.80× (2.59–3.02) | 2.77× (2.57–2.98) | 3.16× (2.92–3.41) | 3.54× (3.29–3.81) | 3.57× (3.30–3.86) | 1.39× (1.29–1.50) | 1.53× (1.43–1.63) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.32–1.53) | 2.95× (2.89–3.02) | 2.55× (2.49–2.61) | 3.38× (3.20–3.56) | 2.94× (2.83–3.06) | 3.15× (3.08–3.23) | 3.18× (3.12–3.24) | 1.24× (1.21–1.27) | 1.36× (1.33–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.54× (1.49–1.58) | 2.89× (2.68–3.12) | 2.36× (2.28–2.45) | 3.17× (2.92–3.44) | 2.87× (2.75–3.01) | 2.35× (2.29–2.43) | 2.37× (2.31–2.44) | 0.92× (0.89–0.96) | 1.01× (0.98–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.55–1.59) | 3.78× (3.74–3.82) | 3.09× (3.04–3.14) | 3.16× (3.11–3.22) | 3.58× (3.51–3.64) | 4.54× (4.46–4.62) | 4.85× (4.76–4.94) | 1.67× (1.64–1.70) | 1.86× (1.83–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.35–1.67) | 3.39× (3.28–3.50) | 2.69× (2.61–2.77) | 3.65× (3.55–3.75) | 3.10× (3.00–3.20) | 3.81× (3.70–3.92) | 4.07× (3.94–4.20) | 1.40× (1.37–1.43) | 1.56× (1.52–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.67× (1.62–1.73) | 3.15× (3.08–3.23) | 2.39× (2.29–2.50) | 3.40× (3.27–3.52) | 3.10× (2.87–3.34) | 2.78× (2.71–2.84) | 2.97× (2.89–3.05) | 1.02× (0.99–1.05) | 1.14× (1.11–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.76–0.78) | 2.89× (2.83–2.96) | 3.85× (3.79–3.91) | 3.22× (3.16–3.29) | 7.17× (7.05–7.28) | 2.43× (2.39–2.47) | 2.45× (2.41–2.49) | 1.13× (1.11–1.15) | 1.71× (1.68–1.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.50–0.63) | 2.13× (2.02–2.24) | 3.69× (3.56–3.83) | 2.49× (2.38–2.59) | 5.40× (5.12–5.70) | 1.83× (1.75–1.92) | 1.84× (1.76–1.93) | 0.85× (0.81–0.89) | 1.29× (1.22–1.36) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.49× (0.42–0.57) | 2.23× (1.88–2.65) | 3.51× (3.05–4.05) | 2.44× (2.11–2.83) | 5.14× (4.42–5.98) | 1.77× (1.54–2.04) | 1.78× (1.54–2.06) | 0.82× (0.71–0.96) | 1.25× (1.08–1.44) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 1.97× (1.89–2.06) | 4.27× (4.07–4.47) | 4.70× (4.47–4.94) | 5.05× (4.73–5.38) | 5.19× (4.97–5.41) | 5.05× (4.82–5.29) | 4.93× (4.63–5.26) | 1.69× (1.61–1.77) | 1.92× (1.86–1.98) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 1.63× (1.57–1.68) | 3.49× (3.21–3.79) | 3.78× (3.57–3.99) | 4.22× (4.10–4.35) | 3.96× (3.87–4.05) | 3.71× (3.61–3.81) | 3.62× (3.42–3.83) | 1.24× (1.21–1.27) | 1.41× (1.37–1.45) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 1.64× (1.58–1.71) | 2.87× (2.64–3.11) | 3.13× (2.92–3.36) | 3.27× (3.16–3.38) | 3.12× (2.98–3.26) | 2.31× (2.21–2.41) | 2.25× (2.13–2.38) | 0.77× (0.75–0.80) | 0.87× (0.84–0.91) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.33× (0.32–0.34) | 0.97× (0.97–0.97) | 0.80× (0.79–0.81) | 11.00× (10.98–11.02) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.42–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 57 MB | 0.34× (0.33–0.35) | 0.47× (0.39–0.57) | 0.69× (0.67–0.71) | 0.59× (0.57–0.61) | 5.57× (5.42–5.72) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.35–0.39) | 0.61× (0.49–0.76) | 0.66× (0.63–0.69) | 0.59× (0.56–0.62) | 3.82× (3.65–3.99) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.86× (4.86–4.87) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.59× (0.58–0.61) | 2.25× (2.24–2.25) | 0.88× (0.88–0.89) | 10.61× (10.57–10.64) | 0.87× (0.86–0.87) | 0.91× (0.91–0.92) | 0.99× (0.99–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.68–0.71) | 0.68× (0.65–0.71) | 1.64× (1.62–1.67) | 0.82× (0.81–0.84) | 5.97× (5.87–6.06) | 0.49× (0.48–0.50) | 0.51× (0.50–0.52) | 0.55× (0.55–0.56) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.63–0.71) | 0.76× (0.69–0.84) | 1.21× (1.14–1.28) | 0.75× (0.71–0.79) | 3.51× (3.33–3.69) | 0.28× (0.26–0.29) | 0.29× (0.28–0.30) | 0.31× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.13–5.16) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.47–0.51) | 0.41× (0.40–0.42) | 0.88× (0.85–0.91) | 0.71× (0.69–0.73) | 3.05× (2.96–3.15) | 0.19× (0.18–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.66× (0.64–0.68) | 0.46× (0.45–0.47) | 0.89× (0.87–0.91) | 0.83× (0.80–0.85) | 2.58× (2.53–2.64) | 0.15× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.82× (0.82–0.83) | 5.17× (5.16–5.19) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.44–0.48) | 0.37× (0.35–0.39) | 0.82× (0.79–0.86) | 0.70× (0.66–0.74) | 2.83× (2.71–2.96) | 0.18× (0.17–0.18) | 0.19× (0.18–0.20) | 0.28× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.59–0.62) | 0.47× (0.45–0.49) | 0.80× (0.79–0.82) | 0.84× (0.82–0.86) | 2.32× (2.29–2.34) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.27–0.30) | 1.28× (1.28–1.29) | 0.92× (0.91–0.92) | 6.44× (6.42–6.45) | 0.42× (0.42–0.42) | 0.45× (0.44–0.46) | 1.10× (1.10–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.14–6.18) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.18) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.72× (0.72–0.73) | 7.02× (7.00–7.03) | 0.42× (0.42–0.43) | 0.46× (0.46–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 34 MB | 0.50× (0.49–0.50) | 0.44× (0.41–0.48) | 1.11× (1.09–1.13) | 0.75× (0.73–0.78) | 3.68× (3.63–3.73) | 0.22× (0.22–0.23) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.17× (0.17–0.18) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 54 MB | 0.52× (0.52–0.53) | 0.46× (0.43–0.49) | 0.95× (0.93–0.96) | 0.76× (0.74–0.79) | 2.42× (2.40–2.44) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.23× (0.23–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 702 | 1.43 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,221 | 1.60 | 1.12× (1.09–1.15) | 85% | 1.05× (1.04–1.07) | 1.11× (1.07–1.15) |
| 4: all 4 CPUs, sharing SMT siblings | 1,380 | 2.56 | 1.77× (1.70–1.85) | 50% | 1.29× (1.26–1.32) | 1.84× (1.78–1.89) |

**Best:** mibz2 at 4 threads (1,380 MB/s); lbzip2 at 4 threads (288 MB/s); pbz2 at 4 threads (444 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.82, mibz2 4t 1.03, lbzip2 1t 0.08, lbzip2 2t 0.26, lbzip2 4t 0.42, pbz2 1t 0.00, pbz2 2t 0.45, pbz2 4t 0.51. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 15%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.42 | 0.01 | 0.07 | 0.152 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4365 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 37.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.69 | 9.8% |
| MTF + RLE2 | 1.50 | 21.5% |
| T-vector build | 1.33 | 19.1% |
| walk (the one each build uses) | 3.06 | 43.8% |
| of which: segment assembly | 0.12 | 1.7% |
| RLE1 | 0.16 | 2.3% |
| CRC | 0.26 | 3.7% |
| **total** | 6.99 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.306 | 0.732 | (in its total) | 2.39× (2.37–2.41) |  |
| walk | 0.667 | 1.630 | (in its total) | 2.45× (2.42–2.47) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.028 | 0.032 | (in its total) | 1.12× (1.08–1.15) |  |
| inverse BWT, total | 1.003 | 2.392 | 1.360 | 2.39× (2.37–2.42) | 1.36× (1.34–1.37) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 43m40s ± 5m23s |
| 4 threads | 22m00s ± 3m06s |
| 4 threads, the sample's overlap gap as a fixed cost | 15m10s ± 2m11s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 15m10s ± 2m11s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.99 ns a byte of output at 4 threads (CPU, summed over them), 1.24 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,342,920 | 15,684,538 | \`6b51b87d50bfb705…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4364.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

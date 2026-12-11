# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3042/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`a3694a8`](<https://github.com/lmmx/mibz2/commit/a3694a8a4ab6f89eb43177329f43ff07bc4ab84e>) (2026-12-11).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/48758546091>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.371 s | 565 | 6.6 | 3.27× (3.16–3.38) | 7.54× (7.27–7.82) | 7.86× (7.57–8.16) | 8.84× (8.53–9.16) | 7.73× (7.49–7.97) | 8.09× (7.85–8.33) | 7.67× (7.42–7.92) | 2.42× (2.34–2.50) | 2.69× (2.60–2.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.219 s | 958 | 7.3 | 3.26× (3.17–3.37) | 6.71× (6.55–6.87) | 7.82× (7.67–7.97) | 8.15× (7.87–8.44) | 7.18× (6.95–7.42) | 13.85× (13.53–14.19) | 13.14× (12.80–13.49) | 4.15× (4.03–4.26) | 4.61× (4.50–4.72) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.176 s | 1,194 | 11.5 | 3.41× (3.32–3.50) | 5.00× (4.88–5.13) | 6.31× (6.06–6.57) | 6.13× (6.02–6.24) | 6.11× (5.95–6.27) | 17.14× (16.66–17.64) | 16.26× (15.78–16.75) | 5.13× (4.97–5.29) | 5.70× (5.52–5.88) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,290 | 3.2 | 0.67× (0.66–0.68) | 3.99× (3.91–4.07) | 5.31× (5.21–5.42) | 4.23× (4.12–4.34) | 7.31× (7.18–7.45) | 3.10× (3.04–3.16) | 3.10× (3.04–3.16) | 1.15× (1.12–1.18) | 2.30× (2.06–2.57) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,081 | 3.9 | 0.52× (0.51–0.54) | 2.80× (2.71–2.89) | 5.60× (5.42–5.78) | 3.51× (3.41–3.62) | 6.03× (5.88–6.17) | 2.60× (2.52–2.68) | 2.59× (2.51–2.68) | 0.97× (0.93–1.00) | 1.93× (1.75–2.14) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,081 | 3.8 | 0.52× (0.51–0.54) | 2.77× (2.68–2.86) | 5.53× (5.34–5.72) | 3.47× (3.36–3.58) | 6.04× (5.85–6.24) | 2.56× (2.48–2.65) | 2.56× (2.48–2.65) | 0.95× (0.91–1.00) | 1.91× (1.69–2.15) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 834 | 4.8 | 3.06× (2.98–3.13) | 3.46× (3.39–3.54) | 4.36× (4.31–4.41) | 4.62× (4.52–4.73) | 5.16× (5.05–5.27) | 3.15× (3.05–3.25) | 2.56× (2.50–2.62) | 2.39× (2.30–2.47) | 3.44× (3.36–3.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,048 | 6.5 | 2.14× (1.93–2.36) | 2.89× (2.58–3.24) | 4.06× (3.63–4.54) | 3.42× (3.04–3.85) | 4.96× (4.52–5.44) | 3.95× (3.57–4.37) | 3.21× (2.92–3.54) | 3.00× (2.75–3.27) | 4.33× (3.93–4.75) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,003 | 12.2 | 2.00× (1.92–2.08) | 2.08× (1.86–2.31) | 3.21× (3.02–3.40) | 2.36× (2.22–2.51) | 4.37× (4.16–4.60) | 3.83× (3.66–4.01) | 3.11× (2.98–3.26) | 2.91× (2.75–3.08) | 4.19× (4.01–4.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.102 s | 78 | 48.0 | 1.51× (1.50–1.52) | 2.87× (2.83–2.90) | 2.64× (2.59–2.70) | 2.71× (2.68–2.73) | 3.10× (3.05–3.14) | 3.28× (3.24–3.32) | 3.35× (3.31–3.38) | 1.38× (1.36–1.40) | 1.56× (1.53–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.062 s | 130 | 52.9 | 1.42× (1.38–1.47) | 2.75× (2.65–2.86) | 2.68× (2.59–2.77) | 3.43× (3.28–3.58) | 3.25× (3.11–3.39) | 5.39× (5.20–5.59) | 5.51× (5.34–5.68) | 2.26× (2.19–2.34) | 2.57× (2.49–2.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 162 | 69.0 | 1.51× (1.47–1.56) | 2.43× (2.34–2.52) | 2.44× (2.36–2.52) | 3.06× (2.94–3.19) | 3.32× (3.23–3.41) | 6.69× (6.55–6.84) | 6.84× (6.67–7.01) | 2.81× (2.74–2.88) | 3.19× (3.08–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 87 | 43.0 | 1.67× (1.66–1.68) | 3.36× (3.32–3.40) | 2.87× (2.84–2.89) | 3.01× (2.98–3.05) | 3.50× (3.37–3.64) | 4.02× (3.98–4.06) | 4.30× (4.26–4.35) | 1.68× (1.64–1.72) | 1.97× (1.94–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.067 s | 143 | 49.1 | 1.49× (1.47–1.51) | 3.05× (2.97–3.12) | 2.78× (2.71–2.85) | 3.84× (3.76–3.92) | 3.38× (3.32–3.44) | 6.56× (6.44–6.67) | 7.02× (6.90–7.15) | 2.74× (2.67–2.82) | 3.21× (3.15–3.28) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 174 | 66.1 | 1.63× (1.59–1.68) | 2.61× (2.51–2.72) | 2.58× (2.47–2.69) | 3.50× (3.40–3.61) | 3.32× (3.23–3.42) | 8.02× (7.83–8.22) | 8.59× (8.41–8.78) | 3.36× (3.28–3.44) | 3.93× (3.84–4.03) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,042 | 4.2 | 0.77× (0.76–0.79) | 4.25× (4.17–4.34) | 5.34× (5.23–5.45) | 3.81× (3.73–3.89) | 8.53× (8.29–8.77) | 2.81× (2.75–2.86) | 2.84× (2.78–2.90) | 1.19× (1.16–1.22) | 2.14× (2.09–2.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 797 | 5.5 | 0.51× (0.50–0.52) | 2.53× (2.35–2.72) | 4.92× (4.82–5.02) | 2.96× (2.90–3.02) | 6.45× (6.27–6.64) | 2.15× (2.10–2.19) | 2.18× (2.13–2.22) | 0.91× (0.89–0.94) | 1.64× (1.60–1.67) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 775 | 5.6 | 0.51× (0.50–0.51) | 2.41× (2.37–2.44) | 4.81× (4.74–4.88) | 2.88× (2.84–2.93) | 6.34× (6.14–6.55) | 2.10× (2.07–2.13) | 2.13× (2.10–2.15) | 0.89× (0.87–0.91) | 1.60× (1.58–1.62) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 319 | 12.0 | 2.28× (2.25–2.31) | 4.56× (4.49–4.63) | 5.14× (5.07–5.21) | 5.47× (5.38–5.55) | 5.78× (5.64–5.93) | 5.37× (5.33–5.42) | 5.26× (5.20–5.32) | 1.86× (1.84–1.88) | 2.22× (2.18–2.27) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 418 | 16.8 | 1.64× (1.56–1.73) | 3.43× (3.14–3.74) | 3.94× (3.70–4.20) | 4.45× (4.18–4.75) | 4.49× (4.24–4.76) | 6.84× (6.44–7.27) | 6.70× (6.31–7.12) | 2.37× (2.23–2.52) | 2.83× (2.62–3.06) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 470 | 26.4 | 1.65× (1.57–1.73) | 2.72× (2.44–3.03) | 3.42× (3.29–3.57) | 3.76× (3.61–3.92) | 4.08× (3.98–4.18) | 7.79× (7.57–8.02) | 7.63× (7.38–7.89) | 2.70× (2.61–2.79) | 3.22× (3.12–3.33) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.26× (3.15–3.37) | 7.49× (7.22–7.77) | 7.81× (7.53–8.11) | 8.81× (8.50–9.12) | 7.70× (7.46–7.94) | 8.05× (7.82–8.30) | 7.64× (7.39–7.89) | 2.41× (2.33–2.50) | 2.67× (2.59–2.75) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.11× (3.08–3.15) | 6.99× (6.90–7.08) | 7.38× (7.23–7.54) | 8.51× (8.39–8.65) | 7.17× (7.11–7.23) | 7.35× (7.28–7.43) | 6.97× (6.90–7.05) | 2.20× (2.18–2.23) | 2.44× (2.41–2.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.24× (3.13–3.35) | 5.31× (5.15–5.46) | 5.84× (5.69–6.00) | 6.49× (6.32–6.66) | 5.67× (5.50–5.86) | 4.67× (4.56–4.78) | 4.43× (4.31–4.55) | 1.40× (1.36–1.44) | 1.55× (1.51–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.72) | 3.36× (3.28–3.44) | 4.53× (4.46–4.61) | 3.90× (3.80–3.99) | 6.66× (6.55–6.77) | 2.89× (2.83–2.94) | 2.88× (2.83–2.94) | 1.13× (1.11–1.16) | 1.89× (1.85–1.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.58) | 2.65× (2.57–2.74) | 4.82× (4.71–4.93) | 3.20× (3.11–3.29) | 5.40× (5.28–5.53) | 2.37× (2.30–2.44) | 2.37× (2.30–2.44) | 0.93× (0.90–0.97) | 1.55× (1.50–1.60) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.53–0.57) | 2.91× (2.82–3.00) | 4.84× (4.71–4.96) | 3.21× (3.12–3.31) | 5.49× (5.31–5.66) | 2.38× (2.31–2.46) | 2.38× (2.31–2.45) | 0.94× (0.90–0.98) | 1.56× (1.51–1.61) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.91× (2.85–2.98) | 3.18× (3.12–3.25) | 3.84× (3.78–3.91) | 4.37× (4.28–4.46) | 4.87× (4.78–4.96) | 3.00× (2.90–3.10) | 2.45× (2.40–2.50) | 2.29× (2.21–2.37) | 2.95× (2.89–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.34× (2.28–2.40) | 2.59× (2.50–2.68) | 3.45× (3.33–3.56) | 3.41× (3.31–3.51) | 3.74× (3.63–3.85) | 2.22× (2.13–2.31) | 1.81× (1.75–1.87) | 1.69× (1.63–1.76) | 2.18× (2.12–2.24) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.23× (2.15–2.31) | 1.85× (1.76–1.95) | 2.42× (2.33–2.51) | 2.18× (2.09–2.27) | 2.30× (2.20–2.40) | 1.18× (1.13–1.23) | 0.96× (0.93–1.00) | 0.90× (0.86–0.94) | 1.16× (1.11–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.49–1.51) | 2.79× (2.76–2.81) | 2.58× (2.54–2.62) | 2.68× (2.65–2.70) | 3.06× (3.02–3.10) | 3.24× (3.20–3.28) | 3.31× (3.27–3.34) | 1.37× (1.35–1.39) | 1.50× (1.49–1.50) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.41–1.43) | 2.67× (2.64–2.69) | 2.40× (2.36–2.44) | 3.23× (3.16–3.29) | 2.85× (2.77–2.93) | 2.92× (2.88–2.96) | 2.98× (2.96–3.00) | 1.23× (1.22–1.25) | 1.35× (1.33–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.62× (1.54–1.70) | 2.60× (2.52–2.69) | 2.20× (2.14–2.27) | 2.98× (2.91–3.04) | 2.92× (2.82–3.03) | 2.26× (2.19–2.33) | 2.31× (2.26–2.36) | 0.96× (0.93–0.98) | 1.04× (1.02–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.66× (1.65–1.67) | 3.27× (3.24–3.31) | 2.80× (2.77–2.83) | 2.98× (2.94–3.02) | 3.47× (3.34–3.60) | 3.97× (3.93–4.01) | 4.25× (4.21–4.29) | 1.67× (1.63–1.71) | 1.91× (1.89–1.94) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.50–1.53) | 3.01× (2.96–3.07) | 2.56× (2.54–2.58) | 3.60× (3.55–3.65) | 3.04× (3.01–3.07) | 3.49× (3.46–3.52) | 3.74× (3.70–3.77) | 1.47× (1.44–1.50) | 1.68× (1.65–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.76× (1.70–1.82) | 2.84× (2.74–2.94) | 2.24× (2.21–2.28) | 3.19× (3.12–3.27) | 3.00× (2.93–3.07) | 2.58× (2.54–2.61) | 2.76× (2.72–2.80) | 1.08× (1.05–1.12) | 1.24× (1.22–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.82) | 2.95× (2.90–3.00) | 4.10× (4.02–4.17) | 3.37× (3.31–3.44) | 7.38× (7.20–7.56) | 2.53× (2.49–2.57) | 2.56× (2.52–2.60) | 1.16× (1.14–1.18) | 1.63× (1.60–1.66) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.20× (2.10–2.31) | 3.92× (3.80–4.05) | 2.64× (2.59–2.70) | 5.52× (5.37–5.67) | 1.90× (1.86–1.94) | 1.93× (1.89–1.96) | 0.87× (0.85–0.89) | 1.23× (1.20–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.53–0.54) | 2.35× (2.30–2.40) | 3.88× (3.79–3.98) | 2.63× (2.59–2.68) | 5.55× (5.36–5.74) | 1.90× (1.87–1.93) | 1.93× (1.90–1.96) | 0.87× (0.85–0.89) | 1.23× (1.21–1.25) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.24× (2.21–2.27) | 4.40× (4.35–4.45) | 4.88× (4.84–4.93) | 5.31× (5.23–5.40) | 5.62× (5.48–5.77) | 5.22× (5.18–5.27) | 5.12× (5.06–5.18) | 1.83× (1.81–1.85) | 2.03× (2.01–2.05) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.70× (1.67–1.73) | 3.37× (3.28–3.47) | 3.69× (3.64–3.73) | 4.36× (4.30–4.43) | 3.99× (3.96–4.02) | 3.73× (3.68–3.79) | 3.66× (3.60–3.72) | 1.31× (1.29–1.32) | 1.45× (1.43–1.47) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.79× (1.75–1.83) | 2.74× (2.53–2.97) | 3.00× (2.87–3.14) | 3.39× (3.27–3.51) | 3.19× (3.09–3.30) | 2.37× (2.32–2.41) | 2.32× (2.28–2.35) | 0.83× (0.82–0.84) | 0.92× (0.90–0.93) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.35× (0.34–0.36) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.43× (11.40–11.46) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.33–0.36) | 0.47× (0.38–0.57) | 0.71× (0.69–0.74) | 0.61× (0.58–0.63) | 5.70× (5.47–5.93) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 86 MB | 0.36× (0.34–0.38) | 0.48× (0.42–0.54) | 0.63× (0.59–0.67) | 0.56× (0.54–0.59) | 3.70× (3.52–3.89) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.59) | 2.23× (2.22–2.24) | 0.89× (0.88–0.89) | 10.54× (10.49–10.60) | 0.87× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.66–0.72) | 0.70× (0.63–0.78) | 1.62× (1.57–1.67) | 0.82× (0.79–0.84) | 5.87× (5.68–6.06) | 0.48× (0.47–0.50) | 0.50× (0.48–0.52) | 0.54× (0.52–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.63–0.71) | 0.73× (0.68–0.77) | 1.20× (1.14–1.27) | 0.74× (0.70–0.79) | 3.51× (3.34–3.70) | 0.28× (0.26–0.29) | 0.29× (0.27–0.30) | 0.31× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.73–0.74) | 5.15× (5.13–5.17) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.49× (0.48–0.51) | 0.39× (0.36–0.42) | 0.90× (0.88–0.93) | 0.72× (0.70–0.75) | 3.12× (3.03–3.21) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.63–0.65) | 0.45× (0.45–0.45) | 0.86× (0.85–0.86) | 0.81× (0.80–0.82) | 2.49× (2.47–2.51) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.32) | 1.17× (1.17–1.18) | 0.83× (0.83–0.84) | 5.19× (5.16–5.22) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.44–0.48) | 0.35× (0.32–0.38) | 0.83× (0.79–0.86) | 0.69× (0.66–0.73) | 2.83× (2.73–2.94) | 0.18× (0.17–0.19) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.58–0.61) | 0.49× (0.46–0.52) | 0.79× (0.78–0.80) | 0.79× (0.77–0.80) | 2.28× (2.26–2.31) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.92–0.93) | 6.40× (6.39–6.41) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.13–6.17) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.85) | 0.89× (0.89–0.89) | 6.13× (6.12–6.15) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.74) | 7.02× (7.01–7.03) | 0.43× (0.42–0.43) | 0.45× (0.44–0.46) | 0.68× (0.67–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.50) | 0.46× (0.43–0.49) | 1.09× (1.05–1.13) | 0.75× (0.72–0.78) | 3.61× (3.49–3.73) | 0.22× (0.21–0.23) | 0.23× (0.22–0.24) | 0.35× (0.34–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.51) | 0.44× (0.39–0.49) | 0.88× (0.86–0.91) | 0.73× (0.70–0.76) | 2.30× (2.23–2.36) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 565 | 1.78 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 958 | 1.98 | 1.10× (1.06–1.13) | 86% | 1.02× (1.00–1.04) | 1.05× (1.02–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 1,194 | 3.10 | 1.72× (1.67–1.78) | 53% | 1.22× (1.19–1.26) | 1.71× (1.64–1.79) |

**Best:** mibz2 at 4 threads (1,194 MB/s); lbzip2 at 4 threads (238 MB/s); pbz2 at 4 threads (348 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.01, lbzip2 1t 0.07, lbzip2 2t 0.24, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.38, pbz2 4t 0.46. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.51 | 0.01 | 0.07 | 0.176 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.58 | 19.2% |
| T-vector build | 1.49 | 18.1% |
| walk (the one each build uses) | 4.07 | 49.6% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.20 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.390 | 1.062 | (in its total) | 2.73× (2.72–2.74) |  |
| walk | 1.071 | 2.058 | (in its total) | 1.93× (1.91–1.95) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.043 | 0.043 | (in its total) | 1.00× (0.95–1.05) |  |
| inverse BWT, total | 1.503 | 3.163 | 1.909 | 2.11× (2.09–2.13) | 1.28× (1.26–1.30) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m47s ± 6m55s |
| 4 threads | 25m50s ± 3m41s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m37s ± 2m41s |
| the scanner alone (its serial part) | 6m59s ± 26.3s |
| the workers alone, over 4 | 18m37s ± 2m41s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.44 ns a byte of output at 4 threads (CPU, summed over them), 1.57 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

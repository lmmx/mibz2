# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3253/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`628eb52`](<https://github.com/lmmx/mibz2/commit/628eb52d564be004a290eeb3f18bcb03bbd6649f>) (2026-12-13).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49157442628>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.391 s | 537 | 1.5 | 3.53× (3.50–3.56) | 7.86× (7.79–7.92) | 8.30× (8.27–8.34) | 9.36× (9.31–9.42) | 8.46× (8.40–8.53) | 8.97× (8.89–9.04) | 8.63× (8.58–8.69) | 2.72× (2.71–2.73) | 2.52× (2.50–2.53) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.227 s | 925 | 1.6 | 3.57× (3.46–3.70) | 7.41× (7.08–7.75) | 8.69× (8.35–9.03) | 8.89× (8.59–9.20) | 7.94× (7.67–8.22) | 15.37× (14.88–15.88) | 14.80× (14.34–15.27) | 4.67× (4.51–4.84) | 4.32× (4.17–4.47) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.182 s | 1,152 | 2.6 | 3.77× (3.73–3.81) | 6.64× (6.57–6.72) | 7.54× (7.45–7.64) | 7.55× (7.44–7.66) | 7.43× (7.36–7.51) | 19.22× (19.04–19.41) | 18.51× (18.40–18.62) | 5.84× (5.79–5.89) | 5.40× (5.34–5.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,212 | 0.7 | 0.63× (0.62–0.64) | 3.71× (3.64–3.78) | 4.97× (4.87–5.06) | 4.07× (4.01–4.14) | 6.81× (6.69–6.93) | 3.03× (2.98–3.08) | 3.01× (2.96–3.07) | 1.22× (1.20–1.25) | 1.25× (1.23–1.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,053 | 0.8 | 0.52× (0.50–0.53) | 2.76× (2.60–2.92) | 5.42× (5.25–5.60) | 3.58× (3.47–3.70) | 5.94× (5.76–6.13) | 2.64× (2.56–2.72) | 2.63× (2.55–2.71) | 1.07× (1.04–1.10) | 1.09× (1.06–1.12) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,036 | 0.8 | 0.51× (0.50–0.52) | 2.84× (2.65–3.04) | 5.33× (5.21–5.45) | 3.51× (3.48–3.54) | 5.81× (5.77–5.85) | 2.57× (2.54–2.60) | 2.55× (2.52–2.59) | 1.04× (1.02–1.06) | 1.06× (1.05–1.07) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 676 | 1.2 | 3.18× (3.12–3.24) | 3.84× (3.77–3.91) | 4.30× (4.17–4.43) | 4.94× (4.85–5.04) | 5.45× (5.35–5.56) | 4.06× (3.97–4.16) | 3.26× (3.21–3.32) | 2.44× (2.19–2.72) | 2.44× (2.39–2.49) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.020 s | 966 | 1.6 | 2.55× (2.45–2.66) | 3.13× (2.97–3.30) | 4.32× (4.08–4.57) | 4.30× (3.74–4.94) | 5.53× (5.33–5.73) | 5.85× (5.66–6.05) | 4.70× (4.54–4.86) | 3.51× (3.10–3.98) | 3.51× (3.39–3.64) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,013 | 2.9 | 2.29× (2.16–2.42) | 2.15× (2.06–2.26) | 3.36× (3.17–3.55) | 2.71× (2.53–2.91) | 4.74× (4.54–4.95) | 6.08× (5.77–6.40) | 4.88× (4.66–5.12) | 3.65× (3.23–4.12) | 3.65× (3.47–3.83) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.112 s | 72 | 11.3 | 1.50× (1.49–1.51) | 3.08× (3.06–3.10) | 2.72× (2.70–2.73) | 2.85× (2.83–2.86) | 3.19× (3.17–3.21) | 3.54× (3.52–3.56) | 3.66× (3.63–3.69) | 1.44× (1.43–1.45) | 1.45× (1.44–1.45) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.066 s | 121 | 12.3 | 1.49× (1.37–1.62) | 3.08× (2.91–3.27) | 2.91× (2.76–3.07) | 3.67× (3.48–3.87) | 3.36× (3.19–3.54) | 5.88× (5.59–6.20) | 6.09× (5.78–6.43) | 2.39× (2.27–2.51) | 2.41× (2.28–2.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.052 s | 153 | 16.7 | 1.63× (1.58–1.69) | 2.96× (2.81–3.11) | 2.92× (2.82–3.03) | 3.54× (3.44–3.65) | 3.52× (3.42–3.63) | 7.44× (7.21–7.68) | 7.71× (7.47–7.95) | 3.03× (2.93–3.12) | 3.04× (2.95–3.14) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.124 s | 77 | 10.5 | 1.56× (1.55–1.56) | 3.52× (3.49–3.55) | 2.95× (2.92–2.98) | 3.11× (3.09–3.13) | 3.49× (3.45–3.53) | 4.36× (4.28–4.44) | 4.61× (4.58–4.64) | 1.70× (1.69–1.71) | 1.71× (1.70–1.72) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.073 s | 132 | 11.6 | 1.45× (1.34–1.57) | 3.24× (3.00–3.49) | 2.96× (2.75–3.19) | 4.35× (4.19–4.53) | 3.44× (3.21–3.69) | 7.12× (6.62–7.66) | 7.53× (7.03–8.07) | 2.77× (2.59–2.97) | 2.79× (2.61–2.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.059 s | 162 | 16.1 | 1.75× (1.68–1.82) | 3.31× (3.18–3.44) | 3.04× (2.89–3.19) | 4.02× (3.93–4.11) | 3.62× (3.53–3.72) | 9.14× (8.89–9.40) | 9.67× (9.44–9.90) | 3.56× (3.48–3.64) | 3.58× (3.51–3.66) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 980 | 0.9 | 0.74× (0.73–0.75) | 3.66× (3.32–4.03) | 5.03× (4.94–5.13) | 3.79× (3.70–3.87) | 7.95× (7.85–8.05) | 2.77× (2.71–2.83) | 2.79× (2.73–2.85) | 1.20× (1.18–1.22) | 1.03× (1.01–1.05) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 763 | 1.2 | 0.50× (0.48–0.53) | 2.34× (2.28–2.41) | 4.77× (4.56–5.00) | 2.99× (2.88–3.10) | 6.19× (5.98–6.40) | 2.16× (2.09–2.22) | 2.17× (2.11–2.24) | 0.94× (0.91–0.96) | 0.80× (0.78–0.82) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 772 | 1.2 | 0.52× (0.50–0.53) | 2.59× (2.33–2.88) | 4.75× (4.65–4.86) | 3.02× (2.92–3.12) | 6.23× (6.08–6.39) | 2.18× (2.11–2.25) | 2.20× (2.12–2.28) | 0.94× (0.92–0.97) | 0.81× (0.79–0.83) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.055 s | 290 | 2.8 | 2.29× (2.27–2.32) | 4.69× (4.61–4.77) | 5.36× (5.31–5.40) | 5.54× (5.50–5.59) | 5.61× (5.58–5.64) | 5.75× (5.68–5.81) | 5.65× (5.61–5.69) | 1.88× (1.86–1.90) | 1.85× (1.83–1.86) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.040 s | 394 | 3.9 | 1.75× (1.64–1.88) | 3.62× (3.41–3.84) | 4.50× (4.22–4.80) | 4.83× (4.51–5.18) | 4.67× (4.40–4.96) | 7.59× (7.20–8.01) | 7.46× (7.05–7.90) | 2.49× (2.35–2.63) | 2.44× (2.31–2.58) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.035 s | 460 | 6.0 | 1.84× (1.77–1.91) | 3.02× (2.93–3.11) | 3.90× (3.75–4.05) | 4.40× (4.31–4.49) | 4.49× (4.35–4.63) | 9.06× (8.84–9.28) | 8.90× (8.65–9.16) | 2.97× (2.88–3.05) | 2.91× (2.83–2.99) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.52× (3.49–3.55) | 7.82× (7.75–7.88) | 8.26× (8.23–8.30) | 9.33× (9.28–9.39) | 8.44× (8.37–8.50) | 8.93× (8.86–9.01) | 8.60× (8.55–8.65) | 2.72× (2.70–2.73) | 2.50× (2.48–2.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.41× (3.39–3.43) | 7.66× (7.55–7.78) | 8.34× (8.29–8.39) | 9.35× (9.26–9.44) | 8.01× (7.98–8.05) | 8.17× (8.10–8.24) | 7.87× (7.82–7.91) | 2.48× (2.47–2.50) | 2.28× (2.27–2.29) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.54× (3.51–3.57) | 6.92× (6.83–7.03) | 7.08× (6.99–7.18) | 7.85× (7.76–7.94) | 7.03× (6.97–7.10) | 5.13× (5.07–5.18) | 4.93× (4.87–5.00) | 1.56× (1.54–1.58) | 1.43× (1.42–1.45) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.66× (0.65–0.68) | 3.09× (3.04–3.14) | 4.22× (4.15–4.29) | 3.83× (3.77–3.90) | 6.36× (6.25–6.48) | 2.88× (2.83–2.93) | 2.86× (2.81–2.91) | 1.21× (1.18–1.23) | 0.98× (0.96–1.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.54–0.57) | 2.68× (2.59–2.77) | 4.84× (4.72–4.96) | 3.32× (3.22–3.42) | 5.45× (5.29–5.60) | 2.46× (2.39–2.52) | 2.44× (2.37–2.51) | 1.03× (1.01–1.06) | 0.84× (0.81–0.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.54) | 3.05× (3.01–3.09) | 4.80× (4.76–4.85) | 3.31× (3.28–3.34) | 5.39× (5.35–5.43) | 2.43× (2.41–2.45) | 2.41× (2.38–2.44) | 1.02× (1.00–1.04) | 0.83× (0.82–0.84) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.07× (3.01–3.13) | 3.49× (3.42–3.56) | 4.05× (3.97–4.13) | 4.75× (4.66–4.85) | 5.24× (5.13–5.35) | 3.91× (3.82–4.01) | 3.15× (3.10–3.21) | 2.37× (2.12–2.64) | 2.16× (2.13–2.20) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.56× (2.50–2.62) | 2.88× (2.81–2.96) | 3.40× (3.32–3.49) | 3.78× (3.70–3.86) | 4.17× (4.08–4.26) | 3.02× (2.96–3.09) | 2.44× (2.39–2.49) | 1.83× (1.64–2.05) | 1.67× (1.64–1.71) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.36× (2.30–2.42) | 1.99× (1.90–2.07) | 2.42× (2.36–2.48) | 2.39× (2.33–2.46) | 2.55× (2.49–2.62) | 1.70× (1.65–1.75) | 1.37× (1.33–1.41) | 1.03× (0.91–1.16) | 0.94× (0.91–0.97) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.48–1.50) | 3.00× (2.98–3.02) | 2.67× (2.65–2.68) | 2.82× (2.81–2.84) | 3.16× (3.14–3.18) | 3.50× (3.48–3.53) | 3.63× (3.60–3.66) | 1.43× (1.42–1.44) | 1.40× (1.38–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.37–1.49) | 2.94× (2.81–3.07) | 2.61× (2.50–2.73) | 3.45× (3.30–3.61) | 3.00× (2.88–3.14) | 3.15× (3.01–3.29) | 3.26× (3.12–3.40) | 1.29× (1.23–1.34) | 1.25× (1.20–1.30) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.75× (1.70–1.79) | 3.04× (2.98–3.10) | 2.57× (2.51–2.63) | 3.40× (3.33–3.47) | 3.03× (2.97–3.08) | 2.36× (2.32–2.40) | 2.44× (2.40–2.49) | 0.96× (0.95–0.98) | 0.94× (0.92–0.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.55–1.56) | 3.44× (3.42–3.46) | 2.87× (2.83–2.92) | 3.08× (3.06–3.11) | 3.46× (3.42–3.50) | 4.32× (4.24–4.40) | 4.57× (4.54–4.59) | 1.69× (1.68–1.70) | 1.67× (1.66–1.67) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.49–1.50) | 3.38× (3.35–3.41) | 2.85× (2.81–2.89) | 4.02× (3.79–4.27) | 3.31× (3.30–3.32) | 3.91× (3.84–3.97) | 4.13× (4.11–4.15) | 1.53× (1.52–1.53) | 1.51× (1.50–1.51) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.82× (1.75–1.90) | 3.50× (3.44–3.56) | 2.70× (2.52–2.90) | 3.71× (3.63–3.79) | 3.22× (3.17–3.26) | 2.82× (2.75–2.88) | 2.98× (2.94–3.02) | 1.10× (1.09–1.12) | 1.09× (1.07–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.76–0.78) | 2.79× (2.72–2.87) | 3.96× (3.89–4.03) | 3.45× (3.36–3.55) | 7.12× (7.00–7.24) | 2.56× (2.51–2.61) | 2.58× (2.52–2.64) | 1.18× (1.16–1.20) | 0.95× (0.93–0.97) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.52–0.56) | 2.10× (2.05–2.15) | 3.93× (3.80–4.05) | 2.73× (2.65–2.83) | 5.46× (5.28–5.65) | 1.96× (1.91–2.01) | 1.97× (1.92–2.03) | 0.90× (0.88–0.92) | 0.73× (0.71–0.74) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.53–0.57) | 2.55× (2.45–2.65) | 4.00× (3.88–4.12) | 2.82× (2.72–2.92) | 5.58× (5.43–5.75) | 2.01× (1.94–2.08) | 2.03× (1.95–2.11) | 0.93× (0.90–0.96) | 0.75× (0.73–0.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.24–2.28) | 4.53× (4.49–4.58) | 5.13× (5.08–5.19) | 5.42× (5.38–5.47) | 5.49× (5.46–5.52) | 5.62× (5.56–5.69) | 5.53× (5.49–5.57) | 1.86× (1.84–1.88) | 1.76× (1.75–1.78) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.80× (1.78–1.83) | 3.58× (3.54–3.62) | 4.22× (4.18–4.26) | 4.64× (4.59–4.69) | 4.26× (4.20–4.31) | 4.14× (4.09–4.19) | 4.07× (4.02–4.12) | 1.37× (1.35–1.39) | 1.30× (1.29–1.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.92× (1.84–2.01) | 3.15× (3.06–3.25) | 3.50× (3.40–3.60) | 3.84× (3.73–3.95) | 3.58× (3.48–3.69) | 2.68× (2.61–2.76) | 2.64× (2.58–2.70) | 0.89× (0.86–0.91) | 0.84× (0.82–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.27× (0.26–0.28) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.42× (11.40–11.44) | 0.28× (0.27–0.28) | 0.29× (0.28–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.36× (0.34–0.38) | 0.48× (0.41–0.56) | 0.75× (0.71–0.79) | 0.62× (0.59–0.66) | 5.93× (5.63–6.25) | 0.14× (0.14–0.15) | 0.15× (0.14–0.16) | 0.23× (0.22–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 83 MB | 0.37× (0.35–0.39) | 0.51× (0.44–0.58) | 0.65× (0.62–0.68) | 0.58× (0.55–0.61) | 3.85× (3.68–4.03) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.85) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.56× (0.54–0.59) | 2.23× (2.22–2.24) | 0.88× (0.87–0.89) | 10.53× (10.50–10.57) | 0.87× (0.87–0.87) | 0.90× (0.88–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.74) | 0.69× (0.63–0.76) | 1.70× (1.65–1.75) | 0.86× (0.84–0.88) | 6.19× (6.02–6.36) | 0.51× (0.49–0.52) | 0.52× (0.51–0.54) | 0.57× (0.56–0.59) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.68–0.71) | 0.71× (0.65–0.78) | 1.23× (1.20–1.26) | 0.77× (0.75–0.78) | 3.68× (3.61–3.74) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 0.33× (0.32–0.33) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.13× (5.12–5.14) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.50× (0.48–0.51) | 0.38× (0.35–0.41) | 0.88× (0.86–0.91) | 0.70× (0.68–0.73) | 3.07× (3.00–3.14) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.64–0.66) | 0.46× (0.46–0.47) | 0.88× (0.87–0.89) | 0.80× (0.78–0.83) | 2.56× (2.52–2.59) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.84) | 5.18× (5.17–5.19) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 44 MB | 0.46× (0.44–0.48) | 0.34× (0.32–0.37) | 0.81× (0.78–0.84) | 0.66× (0.64–0.69) | 2.76× (2.67–2.85) | 0.17× (0.17–0.18) | 0.18× (0.17–0.19) | 0.28× (0.27–0.29) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.59–0.63) | 0.49× (0.45–0.52) | 0.81× (0.79–0.82) | 0.84× (0.81–0.86) | 2.33× (2.29–2.38) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.92–0.93) | 6.40× (6.38–6.42) | 0.42× (0.41–0.43) | 0.44× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.85) | 0.90× (0.89–0.90) | 6.15× (6.14–6.16) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.89× (0.89–0.90) | 6.14× (6.12–6.16) | 0.40× (0.39–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.74× (0.74–0.74) | 7.04× (7.02–7.07) | 0.43× (0.42–0.43) | 0.45× (0.44–0.46) | 0.68× (0.67–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.49) | 0.40× (0.37–0.43) | 1.09× (1.06–1.12) | 0.74× (0.71–0.77) | 3.60× (3.50–3.71) | 0.22× (0.21–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.49–0.52) | 0.46× (0.42–0.51) | 0.91× (0.88–0.93) | 0.74× (0.72–0.77) | 2.33× (2.27–2.39) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 537 | 1.87 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 925 | 2.05 | 1.09× (1.09–1.10) | 86% | 1.07× (1.06–1.09) | 1.06× (1.05–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 1,152 | 3.27 | 1.74× (1.72–1.77) | 54% | 1.54× (1.53–1.56) | 1.75× (1.73–1.78) |

**Best:** mibz2 at 4 threads (1,152 MB/s); lbzip2 at 4 threads (174 MB/s); pbz2 at 4 threads (305 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.00, lbzip2 1t 0.04, lbzip2 2t 0.20, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.34, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.55 | 0.02 | 0.08 | 0.182 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (800 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.17 | 7.6% |
| MTF + RLE2 | 0.38 | 17.6% |
| T-vector build | 0.35 | 16.4% |
| walk (the one each build uses) | 1.19 | 55.1% |
| of which: segment assembly | 0.06 | 2.9% |
| RLE1 | 0.04 | 1.8% |
| CRC | 0.03 | 1.4% |
| **total** | 2.16 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.431 | 1.127 | (in its total) | 2.61× (2.60–2.63) |  |
| walk | 1.408 | 2.733 | (in its total) | 1.94× (1.93–1.95) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.077 | 0.071 | (in its total) | 0.92× (0.92–0.93) |  |
| inverse BWT, total | 1.915 | 3.933 | 2.083 | 2.05× (2.04–2.06) | 1.09× (1.08–1.09) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 56m54s ± 6m57s |
| 4 threads | 26m32s ± 3m43s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m32s ± 2m46s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 19m32s ± 2m46s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.56 ns a byte of output at 4 threads (CPU, summed over them), 1.63 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 800.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

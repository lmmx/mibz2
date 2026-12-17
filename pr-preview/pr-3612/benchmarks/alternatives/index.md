# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3612/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`3e530cb`](<https://github.com/lmmx/mibz2/commit/3e530cb6ff3b1783ce9f8f9ff4f06637ef984bc1>) (2026-12-17).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50047057030>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.212 s | 990 | 4.6 | 3.92× (3.90–3.94) | 9.83× (9.78–9.88) | 10.21× (10.16–10.26) | 11.70× (11.65–11.75) | 10.42× (10.31–10.52) | 10.80× (10.76–10.85) | 10.21× (10.15–10.28) | 3.06× (3.04–3.08) | 3.52× (3.50–3.53) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.152 s | 1,383 | 6.3 | 3.28× (3.19–3.37) | 7.34× (7.08–7.61) | 8.65× (8.34–8.96) | 8.68× (8.46–8.90) | 7.69× (7.48–7.91) | 14.91× (14.51–15.32) | 14.09× (13.69–14.51) | 4.22× (4.11–4.34) | 4.85× (4.73–4.98) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.089 s | 2,354 | 6.3 | 4.41× (4.33–4.50) | 7.31× (7.11–7.51) | 9.24× (9.01–9.49) | 8.82× (8.63–9.02) | 8.87× (8.70–9.05) | 25.90× (25.42–26.39) | 24.49× (24.04–24.96) | 7.33× (7.17–7.50) | 8.43× (8.26–8.60) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.012 s | 1,695 | 2.9 | 0.66× (0.65–0.67) | 4.31× (4.25–4.38) | 5.34× (5.26–5.43) | 4.30× (4.24–4.37) | 7.63× (7.57–7.69) | 3.27× (3.21–3.32) | 3.26× (3.21–3.31) | 1.25× (1.02–1.53) | 2.59× (2.55–2.63) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.014 s | 1,389 | 3.7 | 0.47× (0.40–0.56) | 2.65× (2.22–3.17) | 5.53× (4.57–6.67) | 3.32× (2.78–3.96) | 5.80× (4.82–6.98) | 2.50× (2.09–3.00) | 2.50× (2.09–2.98) | 0.96× (0.71–1.28) | 1.99× (1.66–2.38) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,360 | 3.8 | 0.50× (0.49–0.50) | 2.80× (2.76–2.84) | 5.72× (5.64–5.81) | 3.51× (3.47–3.56) | 6.14× (6.02–6.26) | 2.64× (2.60–2.68) | 2.63× (2.59–2.67) | 1.01× (0.81–1.25) | 2.09× (2.07–2.12) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.015 s | 1,273 | 3.8 | 3.36× (3.32–3.40) | 3.94× (3.90–3.97) | 4.77× (4.68–4.85) | 5.31× (5.25–5.36) | 6.22× (6.15–6.29) | 3.58× (3.49–3.68) | 2.98× (2.95–3.00) | 2.49× (2.47–2.52) | 3.93× (3.90–3.97) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.012 s | 1,594 | 5.4 | 2.21× (1.92–2.54) | 3.24× (2.93–3.58) | 4.23× (3.66–4.89) | 4.07× (3.80–4.36) | 5.77× (5.04–6.60) | 4.30× (3.71–4.98) | 3.57× (3.11–4.11) | 2.99× (2.60–3.44) | 4.72× (4.10–5.43) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.014 s | 1,436 | 10.5 | 1.90× (1.73–2.08) | 2.28× (2.11–2.47) | 3.21× (2.98–3.45) | 2.49× (2.22–2.80) | 4.95× (4.56–5.36) | 4.02× (3.68–4.39) | 3.34× (3.08–3.63) | 2.80× (2.58–3.04) | 4.41× (4.07–4.79) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.072 s | 111 | 41.6 | 1.48× (1.47–1.49) | 3.38× (3.35–3.40) | 3.06× (3.00–3.12) | 3.01× (2.98–3.04) | 3.37× (3.34–3.41) | 3.81× (3.78–3.85) | 3.80× (3.77–3.83) | 1.44× (1.43–1.45) | 1.68× (1.66–1.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.044 s | 184 | 46.1 | 1.35× (1.24–1.47) | 3.17× (2.88–3.48) | 2.89× (2.65–3.14) | 3.68× (3.45–3.92) | 3.39× (3.11–3.70) | 6.05× (5.58–6.56) | 6.03× (5.54–6.56) | 2.29× (2.11–2.49) | 2.66× (2.45–2.89) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.034 s | 232 | 60.9 | 1.48× (1.42–1.54) | 2.90× (2.77–3.03) | 2.87× (2.72–3.04) | 3.34× (3.20–3.48) | 3.67× (3.52–3.83) | 7.95× (7.62–8.28) | 7.92× (7.59–8.25) | 3.00× (2.88–3.13) | 3.49× (3.35–3.64) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.076 s | 126 | 36.6 | 1.58× (1.57–1.59) | 4.07× (3.96–4.18) | 3.35× (3.32–3.39) | 3.39× (3.36–3.41) | 3.84× (3.76–3.91) | 4.83× (4.80–4.85) | 5.11× (5.08–5.13) | 1.72× (1.70–1.73) | 1.99× (1.98–2.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.046 s | 210 | 41.3 | 1.49× (1.42–1.55) | 3.75× (3.65–3.85) | 3.23× (3.08–3.38) | 4.43× (4.31–4.55) | 3.85× (3.62–4.09) | 7.99× (7.82–8.16) | 8.46× (8.29–8.63) | 2.84× (2.78–2.91) | 3.29× (3.22–3.36) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.038 s | 255 | 57.1 | 1.58× (1.52–1.64) | 3.07× (2.95–3.20) | 2.99× (2.89–3.10) | 3.98× (3.88–4.09) | 3.72× (3.58–3.86) | 9.72× (9.45–10.00) | 10.29× (10.01–10.58) | 3.46× (3.35–3.57) | 4.00× (3.89–4.12) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.007 s | 1,351 | 3.9 | 0.76× (0.75–0.77) | 4.12× (4.07–4.17) | 5.76× (5.68–5.84) | 3.87× (3.81–3.92) | 8.75× (8.62–8.89) | 2.89× (2.86–2.93) | 2.91× (2.87–2.94) | 1.20× (1.18–1.22) | 2.74× (2.71–2.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 1,031 | 5.3 | 0.50× (0.50–0.51) | 3.18× (3.13–3.23) | 5.20× (4.83–5.58) | 3.00× (2.95–3.06) | 6.69× (6.54–6.83) | 2.24× (2.21–2.27) | 2.24× (2.21–2.28) | 0.93× (0.91–0.95) | 2.12× (2.09–2.15) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.010 s | 990 | 5.4 | 0.49× (0.48–0.50) | 3.08× (3.04–3.12) | 5.31× (5.24–5.39) | 2.93× (2.88–2.98) | 6.53× (6.40–6.66) | 2.16× (2.13–2.19) | 2.16× (2.13–2.19) | 0.89× (0.88–0.91) | 2.04× (2.02–2.07) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.034 s | 470 | 10.0 | 2.35× (2.34–2.37) | 5.39× (5.35–5.42) | 5.73× (5.70–5.77) | 6.10× (6.06–6.14) | 6.39× (6.22–6.56) | 6.26× (6.21–6.31) | 5.96× (5.91–6.02) | 2.03× (2.00–2.06) | 2.39× (2.37–2.40) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.026 s | 609 | 14.1 | 1.52× (1.32–1.74) | 3.60× (3.13–4.15) | 4.18× (3.64–4.80) | 4.47× (3.91–5.11) | 4.66× (4.08–5.33) | 7.24× (6.34–8.27) | 6.90× (6.05–7.86) | 2.35× (2.07–2.67) | 2.76× (2.42–3.15) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.024 s | 649 | 22.9 | 1.56× (1.48–1.64) | 2.69× (2.60–2.77) | 3.66× (3.47–3.87) | 4.04× (3.89–4.20) | 4.53× (4.27–4.81) | 8.72× (8.42–9.04) | 8.31× (8.02–8.62) | 2.83× (2.75–2.92) | 3.33× (3.21–3.45) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.90× (3.89–3.92) | 9.76× (9.71–9.80) | 10.14× (10.08–10.19) | 11.64× (11.59–11.69) | 10.36× (10.27–10.46) | 10.75× (10.71–10.79) | 10.16× (10.10–10.22) | 3.05× (3.02–3.07) | 3.48× (3.47–3.49) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.95× (2.89–3.02) | 7.35× (7.27–7.44) | 7.72× (7.64–7.80) | 8.96× (8.90–9.03) | 7.59× (7.55–7.63) | 7.84× (7.80–7.89) | 7.42× (7.35–7.49) | 2.22× (2.21–2.24) | 2.54× (2.52–2.55) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.41× (4.32–4.49) | 8.42× (8.30–8.55) | 9.13× (9.03–9.24) | 10.38× (10.29–10.48) | 9.11× (8.95–9.27) | 7.83× (7.73–7.93) | 7.40× (7.31–7.49) | 2.22× (2.19–2.25) | 2.53× (2.50–2.56) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.60× (3.53–3.67) | 4.50× (4.42–4.59) | 4.01× (3.95–4.07) | 7.04× (6.98–7.09) | 3.08× (3.03–3.13) | 3.05× (3.00–3.10) | 1.23× (1.01–1.50) | 2.21× (2.14–2.27) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.50× (0.42–0.60) | 2.50× (2.08–3.00) | 4.47× (3.68–5.42) | 2.99× (2.50–3.58) | 5.14× (4.26–6.20) | 2.26× (1.89–2.72) | 2.24× (1.87–2.68) | 0.91× (0.68–1.21) | 1.62× (1.35–1.95) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.52–0.53) | 2.88× (2.85–2.92) | 4.73× (4.68–4.78) | 3.22× (3.18–3.26) | 5.52× (5.41–5.63) | 2.43× (2.40–2.47) | 2.41× (2.37–2.44) | 0.97× (0.79–1.20) | 1.74× (1.70–1.78) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.20× (3.15–3.25) | 3.66× (3.60–3.71) | 4.35× (4.28–4.41) | 5.01× (4.94–5.08) | 5.85× (5.77–5.94) | 3.42× (3.33–3.51) | 2.84× (2.81–2.88) | 2.39× (2.36–2.42) | 3.22× (3.18–3.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.44× (2.38–2.50) | 2.85× (2.78–2.92) | 3.35× (3.28–3.43) | 3.79× (3.68–3.90) | 4.33× (4.22–4.44) | 2.44× (2.34–2.53) | 2.02× (1.98–2.07) | 1.70× (1.66–1.75) | 2.29× (2.24–2.35) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.07× (1.98–2.17) | 1.93× (1.83–2.04) | 2.24× (2.15–2.33) | 2.36× (2.15–2.59) | 2.51× (2.42–2.61) | 1.24× (1.18–1.29) | 1.03× (0.99–1.07) | 0.86× (0.83–0.90) | 1.16× (1.12–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.46–1.48) | 3.28× (3.25–3.30) | 2.94× (2.91–2.96) | 2.98× (2.95–3.01) | 3.34× (3.30–3.37) | 3.77× (3.73–3.81) | 3.75× (3.72–3.79) | 1.43× (1.42–1.45) | 1.57× (1.56–1.59) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.40× (1.39–1.41) | 3.09× (3.07–3.10) | 2.68× (2.66–2.69) | 3.53× (3.51–3.56) | 3.07× (3.02–3.11) | 3.41× (3.40–3.43) | 3.40× (3.39–3.41) | 1.30× (1.29–1.31) | 1.42× (1.41–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.57× (1.54–1.59) | 2.88× (2.84–2.93) | 2.38× (2.35–2.42) | 3.20× (3.15–3.24) | 2.97× (2.92–3.01) | 2.58× (2.53–2.62) | 2.56× (2.53–2.60) | 0.98× (0.96–1.00) | 1.07× (1.06–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.56–1.59) | 3.98× (3.88–4.09) | 3.25× (3.21–3.28) | 3.35× (3.32–3.38) | 3.79× (3.72–3.87) | 4.77× (4.74–4.79) | 5.04× (5.02–5.07) | 1.71× (1.69–1.72) | 1.89× (1.88–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.46× (1.44–1.49) | 3.59× (3.53–3.64) | 2.96× (2.81–3.12) | 4.07× (4.01–4.13) | 3.39× (3.21–3.57) | 4.21× (4.16–4.27) | 4.46× (4.39–4.52) | 1.51× (1.49–1.53) | 1.67× (1.65–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.73× (1.68–1.78) | 3.30× (3.20–3.40) | 2.49× (2.41–2.57) | 3.59× (3.46–3.73) | 3.21× (3.14–3.28) | 3.08× (3.01–3.16) | 3.26× (3.18–3.34) | 1.10× (1.07–1.13) | 1.22× (1.20–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.78–0.81) | 3.12× (3.09–3.14) | 4.06× (3.97–4.15) | 3.47× (3.41–3.52) | 7.68× (7.54–7.82) | 2.66× (2.63–2.70) | 2.64× (2.60–2.69) | 1.17× (1.14–1.20) | 1.83× (1.81–1.86) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.25× (2.21–2.29) | 3.82× (3.75–3.89) | 2.66× (2.62–2.70) | 5.64× (5.52–5.76) | 1.97× (1.94–2.00) | 1.95× (1.92–1.98) | 0.86× (0.85–0.88) | 1.36× (1.33–1.38) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.53) | 2.38× (2.34–2.41) | 3.75× (3.70–3.80) | 2.65× (2.61–2.69) | 5.66× (5.55–5.76) | 1.95× (1.92–1.98) | 1.93× (1.91–1.96) | 0.85× (0.84–0.86) | 1.34× (1.32–1.36) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.31× (2.29–2.32) | 5.09× (5.03–5.14) | 5.49× (5.44–5.53) | 5.93× (5.89–5.96) | 6.20× (6.04–6.37) | 6.09× (6.04–6.14) | 5.79× (5.74–5.84) | 2.00× (1.96–2.04) | 2.21× (2.19–2.22) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.68× (1.56–1.81) | 3.65× (3.39–3.92) | 4.00× (3.70–4.31) | 4.66× (4.32–5.03) | 4.33× (4.01–4.67) | 4.19× (3.89–4.52) | 3.99× (3.71–4.29) | 1.38× (1.27–1.49) | 1.52× (1.41–1.64) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.70× (1.67–1.74) | 2.87× (2.82–2.93) | 3.11× (3.06–3.15) | 3.59× (3.52–3.66) | 3.44× (3.34–3.53) | 2.69× (2.64–2.73) | 2.56× (2.50–2.61) | 0.88× (0.86–0.90) | 0.97× (0.96–0.99) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.57× (0.55–0.59) | 1.69× (1.68–1.70) | 1.39× (1.38–1.41) | 19.11× (19.03–19.19) | 0.47× (0.46–0.47) | 0.49× (0.48–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.37) | 0.55× (0.47–0.65) | 0.72× (0.70–0.75) | 0.61× (0.59–0.63) | 5.77× (5.59–5.95) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.86) | 1.02× (0.90–1.15) | 1.48× (1.45–1.52) | 1.32× (1.29–1.35) | 8.73× (8.62–8.84) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.90–0.91) | 4.80× (4.79–4.81) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.30) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.91–0.92) | 4.78× (4.77–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.30) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.68) | 0.60× (0.58–0.63) | 2.19× (2.18–2.19) | 0.86× (0.85–0.87) | 10.32× (10.28–10.35) | 0.86× (0.85–0.86) | 0.88× (0.88–0.89) | 0.95× (0.95–0.96) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.67× (0.63–0.71) | 0.61× (0.57–0.66) | 1.53× (1.47–1.58) | 0.78× (0.74–0.81) | 5.54× (5.33–5.75) | 0.46× (0.44–0.47) | 0.47× (0.45–0.49) | 0.51× (0.49–0.53) | 0.25× (0.24–0.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.67× (0.64–0.70) | 0.75× (0.71–0.80) | 1.19× (1.14–1.24) | 0.75× (0.71–0.79) | 3.48× (3.35–3.62) | 0.28× (0.27–0.29) | 0.29× (0.27–0.30) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.75× (0.74–0.75) | 5.27× (5.25–5.29) | 0.34× (0.33–0.34) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.46× (0.45–0.46) | 0.99× (0.97–1.00) | 0.79× (0.77–0.82) | 3.42× (3.36–3.47) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.69–0.74) | 0.50× (0.48–0.52) | 0.96× (0.93–0.98) | 0.90× (0.87–0.93) | 2.78× (2.71–2.86) | 0.17× (0.16–0.17) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.85) | 5.31× (5.29–5.32) | 0.34× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.54) | 0.40× (0.38–0.43) | 0.91× (0.89–0.93) | 0.79× (0.78–0.81) | 3.14× (3.08–3.20) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.67× (0.66–0.68) | 0.49× (0.47–0.52) | 0.87× (0.86–0.88) | 0.89× (0.86–0.92) | 2.51× (2.48–2.54) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.28) | 1.27× (1.26–1.28) | 0.92× (0.91–0.92) | 6.36× (6.33–6.39) | 0.42× (0.42–0.42) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.24) | 1.84× (1.83–1.84) | 0.89× (0.89–0.89) | 6.10× (6.09–6.12) | 0.40× (0.40–0.40) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.88× (0.88–0.89) | 6.08× (6.06–6.10) | 0.40× (0.40–0.40) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.52–1.54) | 0.75× (0.74–0.75) | 7.10× (7.06–7.14) | 0.44× (0.43–0.44) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.54) | 0.46× (0.43–0.51) | 1.16× (1.10–1.22) | 0.78× (0.74–0.83) | 3.83× (3.67–4.00) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.37× (0.36–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.52) | 0.47× (0.43–0.51) | 0.91× (0.89–0.93) | 0.76× (0.73–0.78) | 2.35× (2.28–2.41) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 990 | 1.02 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,383 | 1.40 | 1.37× (1.36–1.38) | 69% | 1.03× (1.02–1.04) | 1.04× (1.01–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 2,354 | 1.40 | 1.37× (1.35–1.39) | 60% | 1.19× (1.17–1.20) | 1.55× (1.52–1.58) |

**Best:** mibz2 at 4 threads (2,354 MB/s); lbzip2 at 4 threads (329 MB/s); pbz2 at 4 threads (540 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.83, mibz2 4t 1.14, lbzip2 1t 0.07, lbzip2 2t 0.37, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.50, pbz2 4t 0.58. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 15%, mibz2 4t 20%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.20 | 0.01 | 0.06 | 0.089 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4534 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 34.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.67 | 10.1% |
| MTF + RLE2 | 1.44 | 21.8% |
| T-vector build | 1.31 | 19.9% |
| walk (the one each build uses) | 2.85 | 43.2% |
| of which: segment assembly | 0.11 | 1.7% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.26 | 3.9% |
| **total** | 6.60 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.286 | 0.687 | (in its total) | 2.39× (2.36–2.42) |  |
| walk | 0.609 | 1.542 | (in its total) | 2.53× (2.50–2.55) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.024 | 0.029 | (in its total) | 1.20× (1.19–1.22) |  |
| inverse BWT, total | 0.919 | 2.259 | 1.260 | 2.45× (2.42–2.47) | 1.37× (1.35–1.40) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 30m52s ± 3m43s |
| 4 threads | 12m53s ± 1m49s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m10s ± 1m03s |
| the scanner alone (its serial part) | 4m22s ± 0.00s |
| the workers alone, over 4 | 7m10s ± 1m03s |

At 4 threads the workers bound it. Per byte: the scanner 2.5 ns a byte of bz2, the workers 0.94 ns a byte of output at 4 threads (CPU, summed over them), 0.87 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4534.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

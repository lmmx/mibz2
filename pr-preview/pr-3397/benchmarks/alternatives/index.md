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

The latest record: [`8bd575c`](<https://github.com/lmmx/mibz2/commit/8bd575c0670bbfc889a126acad87c618c3c8d850>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49520098827>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.229 s | 916 | 4.8 | 3.82× (3.80–3.85) | 9.32× (9.19–9.44) | 9.68× (9.58–9.79) | 11.05× (10.90–11.20) | 9.99× (9.82–10.15) | 10.22× (10.04–10.41) | 9.66× (9.49–9.83) | 2.94× (2.88–3.00) | 3.38× (3.30–3.45) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.158 s | 1,328 | 6.3 | 3.16× (2.95–3.38) | 7.11× (6.72–7.53) | 8.29× (7.82–8.79) | 8.47× (7.93–9.05) | 7.58× (7.14–8.04) | 14.36× (13.55–15.23) | 13.57× (12.83–14.36) | 4.13× (3.89–4.39) | 4.74× (4.49–5.01) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.132 s | 1,589 | 9.7 | 3.07× (2.98–3.16) | 5.07× (4.94–5.20) | 6.52× (6.28–6.76) | 6.11× (5.96–6.25) | 6.31× (6.10–6.53) | 17.80× (17.39–18.23) | 16.83× (16.50–17.16) | 5.12× (4.99–5.26) | 5.88× (5.74–6.03) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,600 | 3.0 | 0.65× (0.64–0.66) | 4.11× (4.05–4.16) | 5.06× (4.99–5.13) | 4.22× (4.19–4.26) | 7.60× (7.51–7.70) | 3.21× (3.16–3.27) | 3.22× (3.16–3.28) | 1.14× (1.11–1.17) | 2.46× (2.43–2.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,324 | 3.8 | 0.53× (0.46–0.61) | 2.85× (2.64–3.07) | 5.56× (5.37–5.76) | 3.53× (3.42–3.64) | 6.11× (5.93–6.30) | 2.65× (2.57–2.73) | 2.66× (2.57–2.75) | 0.94× (0.90–0.98) | 2.04× (1.97–2.11) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,316 | 3.7 | 0.49× (0.48–0.51) | 2.85× (2.53–3.21) | 6.01× (5.24–6.88) | 3.59× (3.33–3.87) | 6.07× (5.90–6.25) | 2.60× (2.51–2.68) | 2.61× (2.51–2.70) | 0.92× (0.89–0.96) | 1.99× (1.93–2.06) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.016 s | 1,214 | 3.9 | 3.43× (3.38–3.48) | 4.30× (4.13–4.46) | 5.09× (4.95–5.25) | 5.28× (5.20–5.36) | 6.72× (6.16–7.33) | 3.66× (3.50–3.82) | 2.98× (2.93–3.04) | 2.47× (2.44–2.51) | 3.79× (3.72–3.86) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.012 s | 1,613 | 5.4 | 2.61× (2.23–3.06) | 3.36× (3.25–3.47) | 4.50× (4.19–4.84) | 4.15× (3.77–4.56) | 6.53× (5.78–7.38) | 4.71× (4.35–5.10) | 3.84× (3.58–4.12) | 3.18× (2.97–3.41) | 4.87× (4.53–5.25) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.014 s | 1,356 | 10.5 | 1.85× (1.71–2.00) | 2.19× (2.00–2.40) | 3.06× (2.82–3.32) | 2.44× (2.24–2.66) | 4.92× (4.55–5.32) | 4.08× (3.72–4.48) | 3.33× (3.05–3.63) | 2.76× (2.53–3.00) | 4.23× (3.88–4.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.076 s | 106 | 41.7 | 1.51× (1.51–1.52) | 3.37× (3.31–3.43) | 2.99× (2.93–3.05) | 2.98× (2.93–3.03) | 3.37× (3.31–3.42) | 3.78× (3.74–3.83) | 3.82× (3.79–3.84) | 1.46× (1.44–1.48) | 1.63× (1.60–1.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.046 s | 174 | 45.8 | 1.46× (1.44–1.49) | 3.25× (3.11–3.40) | 2.99× (2.91–3.06) | 3.74× (3.62–3.86) | 3.53× (3.45–3.62) | 6.25× (6.10–6.41) | 6.31× (6.17–6.45) | 2.41× (2.36–2.47) | 2.70× (2.63–2.77) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.036 s | 222 | 60.6 | 1.51× (1.46–1.57) | 3.00× (2.78–3.24) | 2.81× (2.70–2.91) | 3.30× (3.21–3.39) | 3.76× (3.55–3.97) | 7.92× (7.71–8.14) | 7.99× (7.79–8.19) | 3.06× (2.96–3.15) | 3.42× (3.30–3.54) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.080 s | 121 | 36.5 | 1.62× (1.59–1.64) | 4.04× (3.88–4.21) | 3.30× (3.23–3.37) | 3.32× (3.25–3.40) | 3.77× (3.72–3.83) | 4.73× (4.62–4.84) | 5.12× (5.02–5.22) | 1.74× (1.70–1.78) | 1.97× (1.93–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.049 s | 195 | 41.9 | 1.46× (1.24–1.72) | 3.48× (2.96–4.09) | 2.97× (2.70–3.26) | 4.17× (3.71–4.68) | 3.52× (3.18–3.91) | 7.26× (6.53–8.06) | 7.86× (7.10–8.71) | 2.67× (2.41–2.97) | 3.02× (2.73–3.35) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.040 s | 241 | 57.0 | 1.61× (1.58–1.64) | 3.14× (2.94–3.37) | 2.88× (2.77–3.00) | 3.95× (3.81–4.09) | 3.66× (3.60–3.73) | 9.52× (9.29–9.75) | 10.32× (10.06–10.59) | 3.51× (3.42–3.60) | 3.97× (3.88–4.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,266 | 4.0 | 0.75× (0.74–0.76) | 3.91× (3.83–4.00) | 5.43× (5.30–5.56) | 3.96× (3.70–4.24) | 8.69× (8.57–8.81) | 2.86× (2.80–2.93) | 2.87× (2.82–2.93) | 1.19× (1.17–1.21) | 2.62× (2.56–2.67) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 990 | 5.3 | 0.51× (0.50–0.52) | 3.05× (3.00–3.09) | 5.15× (4.93–5.37) | 2.98× (2.94–3.03) | 6.63× (6.48–6.79) | 2.23× (2.19–2.26) | 2.23× (2.21–2.26) | 0.93× (0.92–0.94) | 2.03× (2.01–2.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.010 s | 962 | 5.4 | 0.50× (0.49–0.50) | 2.96× (2.91–3.00) | 4.97× (4.78–5.17) | 2.93× (2.87–2.99) | 6.55× (6.41–6.68) | 2.16× (2.13–2.18) | 2.17× (2.14–2.19) | 0.90× (0.88–0.91) | 1.97× (1.94–2.00) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.035 s | 450 | 10.0 | 2.33× (2.25–2.40) | 5.23× (5.08–5.39) | 5.66× (5.44–5.89) | 5.95× (5.77–6.14) | 6.31× (6.10–6.54) | 6.22× (6.01–6.44) | 5.91× (5.75–6.07) | 1.99× (1.93–2.04) | 2.27× (2.21–2.33) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.027 s | 586 | 14.2 | 1.76× (1.60–1.93) | 3.79× (3.56–4.03) | 4.69× (4.29–5.14) | 5.01× (4.66–5.40) | 5.17× (4.90–5.46) | 8.02× (7.49–8.59) | 7.61× (7.19–8.05) | 2.56× (2.42–2.71) | 2.93× (2.76–3.10) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.025 s | 644 | 22.6 | 1.57× (1.52–1.62) | 2.85× (2.70–3.01) | 3.85× (3.69–4.02) | 4.05× (3.96–4.14) | 4.61× (4.53–4.70) | 9.01× (8.63–9.41) | 8.55× (8.33–8.78) | 2.88× (2.79–2.97) | 3.29× (3.18–3.40) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.80× (3.78–3.83) | 9.24× (9.11–9.38) | 9.60× (9.50–9.71) | 10.98× (10.82–11.14) | 9.92× (9.76–10.10) | 10.15× (9.97–10.34) | 9.60× (9.42–9.78) | 2.93× (2.87–2.98) | 3.34× (3.26–3.41) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.96× (2.93–2.99) | 7.28× (7.15–7.41) | 7.63× (7.50–7.77) | 8.91× (8.76–9.06) | 7.62× (7.53–7.70) | 7.70× (7.62–7.78) | 7.28× (7.16–7.39) | 2.22× (2.16–2.27) | 2.53× (2.49–2.57) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 2.85× (2.80–2.90) | 5.47× (5.34–5.61) | 6.01× (5.85–6.17) | 6.67× (6.58–6.76) | 5.96× (5.80–6.12) | 4.98× (4.90–5.06) | 4.70× (4.66–4.75) | 1.43× (1.40–1.47) | 1.64× (1.60–1.67) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.72) | 3.50× (3.42–3.58) | 4.45× (4.36–4.54) | 3.93× (3.89–3.96) | 6.99× (6.89–7.09) | 3.02× (2.96–3.08) | 3.01× (2.95–3.07) | 1.13× (1.10–1.16) | 2.16× (2.12–2.20) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.51–0.64) | 2.70× (2.61–2.80) | 4.68× (4.56–4.80) | 3.18× (3.10–3.26) | 5.41× (5.28–5.55) | 2.39× (2.33–2.46) | 2.39× (2.32–2.46) | 0.89× (0.86–0.93) | 1.71× (1.67–1.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.50–0.53) | 2.95× (2.70–3.22) | 5.09× (4.57–5.68) | 3.28× (3.05–3.54) | 5.44× (5.31–5.58) | 2.39× (2.32–2.45) | 2.38× (2.30–2.46) | 0.89× (0.86–0.92) | 1.71× (1.66–1.76) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.25× (3.20–3.29) | 3.70× (3.56–3.85) | 4.36× (4.29–4.43) | 4.97× (4.89–5.05) | 6.30× (5.77–6.88) | 3.47× (3.33–3.62) | 2.84× (2.79–2.89) | 2.36× (2.33–2.40) | 3.23× (3.15–3.31) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.64× (2.26–3.08) | 2.91× (2.73–3.10) | 3.35× (3.28–3.42) | 3.76× (3.68–3.84) | 4.62× (4.14–5.15) | 2.48× (2.39–2.57) | 2.02× (1.98–2.07) | 1.68× (1.65–1.72) | 2.30× (2.23–2.38) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.08× (1.99–2.17) | 1.92× (1.84–1.99) | 2.28× (2.18–2.38) | 2.31× (2.17–2.46) | 2.61× (2.49–2.73) | 1.27× (1.20–1.35) | 1.04× (1.00–1.08) | 0.87× (0.83–0.91) | 1.18× (1.12–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.51) | 3.26× (3.20–3.33) | 2.90× (2.86–2.95) | 2.95× (2.90–3.00) | 3.33× (3.28–3.38) | 3.74× (3.70–3.78) | 3.77× (3.75–3.79) | 1.45× (1.43–1.48) | 1.58× (1.56–1.60) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.41–1.45) | 3.10× (3.03–3.17) | 2.67× (2.63–2.70) | 3.47× (3.44–3.51) | 3.06× (3.03–3.10) | 3.38× (3.32–3.43) | 3.40× (3.35–3.46) | 1.31× (1.29–1.34) | 1.43× (1.41–1.45) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.59× (1.56–1.62) | 2.86× (2.75–2.97) | 2.39× (2.34–2.44) | 3.14× (3.10–3.17) | 3.01× (2.88–3.14) | 2.55× (2.52–2.58) | 2.57× (2.54–2.60) | 0.99× (0.97–1.01) | 1.08× (1.07–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.61× (1.58–1.63) | 3.95× (3.80–4.12) | 3.19× (3.13–3.25) | 3.29× (3.21–3.36) | 3.73× (3.67–3.78) | 4.67× (4.56–4.78) | 5.05× (4.96–5.16) | 1.73× (1.69–1.77) | 1.89× (1.85–1.92) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.43× (1.30–1.58) | 3.38× (3.05–3.75) | 2.75× (2.50–3.03) | 3.91× (3.47–4.41) | 3.20× (2.89–3.54) | 3.93× (3.53–4.37) | 4.25× (3.84–4.71) | 1.45× (1.31–1.61) | 1.59× (1.43–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.71× (1.64–1.78) | 3.24× (3.13–3.34) | 2.45× (2.39–2.50) | 3.49× (3.38–3.60) | 3.14× (3.09–3.19) | 3.01× (2.92–3.10) | 3.26× (3.17–3.35) | 1.11× (1.09–1.14) | 1.21× (1.18–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.79–0.82) | 3.08× (3.03–3.14) | 4.06× (3.98–4.15) | 3.57× (3.32–3.85) | 7.62× (7.47–7.78) | 2.64× (2.57–2.70) | 2.62× (2.56–2.69) | 1.17× (1.14–1.20) | 1.82× (1.78–1.87) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.27× (2.14–2.40) | 3.77× (3.70–3.84) | 2.62× (2.57–2.67) | 5.56× (5.41–5.70) | 1.95× (1.92–1.98) | 1.94× (1.90–1.97) | 0.86× (0.85–0.88) | 1.35× (1.33–1.36) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.34× (2.31–2.38) | 3.72× (3.65–3.79) | 2.65× (2.59–2.71) | 5.66× (5.55–5.78) | 1.95× (1.93–1.98) | 1.94× (1.91–1.97) | 0.86× (0.85–0.88) | 1.35× (1.32–1.37) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.18–2.37) | 4.94× (4.79–5.10) | 5.37× (5.12–5.63) | 5.76× (5.54–5.98) | 6.10× (5.85–6.37) | 6.02× (5.77–6.28) | 5.70× (5.50–5.91) | 1.94× (1.88–2.02) | 2.15× (2.08–2.23) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.80× (1.65–1.96) | 3.72× (3.66–3.78) | 4.12× (4.06–4.18) | 4.81× (4.74–4.88) | 4.48× (4.43–4.53) | 4.33× (4.19–4.47) | 4.10× (4.05–4.15) | 1.40× (1.38–1.42) | 1.55× (1.53–1.57) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.68× (1.64–1.72) | 2.83× (2.77–2.90) | 3.13× (3.08–3.18) | 3.53× (3.47–3.59) | 3.42× (3.35–3.49) | 2.71× (2.63–2.78) | 2.56× (2.53–2.60) | 0.87× (0.86–0.89) | 0.97× (0.95–0.99) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.54) | 0.57× (0.55–0.59) | 1.69× (1.68–1.69) | 1.38× (1.36–1.40) | 19.06× (19.00–19.11) | 0.47× (0.47–0.47) | 0.50× (0.49–0.50) | 0.74× (0.73–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.37) | 0.49× (0.40–0.60) | 0.72× (0.69–0.74) | 0.62× (0.61–0.64) | 5.82× (5.64–6.00) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.35–0.38) | 0.63× (0.53–0.74) | 0.64× (0.62–0.66) | 0.57× (0.54–0.59) | 3.72× (3.59–3.86) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.92) | 0.91× (0.91–0.92) | 4.82× (4.80–4.83) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.79× (4.78–4.81) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.79× (4.78–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.67× (0.67–0.68) | 0.57× (0.57–0.57) | 2.19× (2.18–2.19) | 0.86× (0.85–0.86) | 10.32× (10.28–10.35) | 0.86× (0.85–0.86) | 0.89× (0.88–0.89) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.67× (0.66–0.69) | 0.67× (0.61–0.73) | 1.58× (1.56–1.61) | 0.81× (0.79–0.82) | 5.75× (5.66–5.84) | 0.47× (0.46–0.48) | 0.49× (0.48–0.50) | 0.53× (0.52–0.54) | 0.26× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.65× (0.61–0.70) | 0.72× (0.68–0.77) | 1.18× (1.11–1.26) | 0.73× (0.69–0.77) | 3.43× (3.24–3.64) | 0.27× (0.26–0.29) | 0.28× (0.27–0.30) | 0.31× (0.29–0.33) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.18–1.19) | 0.75× (0.74–0.75) | 5.27× (5.24–5.30) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.45× (0.43–0.48) | 1.00× (0.98–1.01) | 0.80× (0.77–0.83) | 3.45× (3.39–3.52) | 0.22× (0.22–0.23) | 0.23× (0.23–0.23) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.73× (0.71–0.75) | 0.51× (0.50–0.51) | 0.97× (0.96–0.98) | 0.92× (0.91–0.94) | 2.84× (2.82–2.87) | 0.18× (0.17–0.18) | 0.18× (0.18–0.18) | 0.28× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.19–1.21) | 0.85× (0.84–0.86) | 5.31× (5.28–5.34) | 0.34× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.51–0.54) | 0.41× (0.38–0.44) | 0.93× (0.91–0.95) | 0.80× (0.78–0.81) | 3.19× (3.13–3.25) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.67× (0.66–0.69) | 0.51× (0.47–0.54) | 0.87× (0.86–0.89) | 0.88× (0.85–0.91) | 2.52× (2.48–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.27× (1.27–1.27) | 0.91× (0.91–0.91) | 6.36× (6.35–6.37) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.10) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.84–1.84) | 0.89× (0.89–0.90) | 6.12× (6.11–6.13) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.89–0.90) | 6.09× (6.07–6.11) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.53) | 0.73× (0.73–0.74) | 7.08× (7.07–7.09) | 0.43× (0.43–0.44) | 0.46× (0.46–0.47) | 0.70× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.52) | 0.45× (0.41–0.50) | 1.10× (1.06–1.15) | 0.76× (0.71–0.81) | 3.69× (3.55–3.84) | 0.23× (0.22–0.24) | 0.24× (0.23–0.25) | 0.36× (0.35–0.38) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.47× (0.43–0.51) | 0.92× (0.90–0.94) | 0.77× (0.75–0.80) | 2.37× (2.31–2.43) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 916 | 1.10 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,328 | 1.46 | 1.32× (1.29–1.35) | 70% | 1.04× (1.03–1.05) | 1.03× (1.01–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,589 | 2.23 | 2.04× (2.00–2.08) | 44% | 1.21× (1.18–1.23) | 1.53× (1.50–1.55) |

**Best:** mibz2 at 4 threads (1,589 MB/s); lbzip2 at 4 threads (315 MB/s); pbz2 at 4 threads (517 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.03, lbzip2 1t 0.07, lbzip2 2t 0.31, lbzip2 4t 0.43, pbz2 1t 0.00, pbz2 2t 0.44, pbz2 4t 0.60. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 15%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.35 | 0.01 | 0.07 | 0.132 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4335 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 36.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.67 | 10.1% |
| MTF + RLE2 | 1.43 | 21.5% |
| T-vector build | 1.32 | 19.9% |
| walk (the one each build uses) | 2.89 | 43.5% |
| of which: segment assembly | 0.12 | 1.9% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.25 | 3.8% |
| **total** | 6.64 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.298 | 0.725 | (in its total) | 2.44× (2.41–2.46) |  |
| walk | 0.656 | 1.620 | (in its total) | 2.48× (2.45–2.51) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.030 | 0.034 | (in its total) | 1.11× (1.06–1.16) |  |
| inverse BWT, total | 0.986 | 2.380 | 1.325 | 2.43× (2.40–2.45) | 1.38× (1.34–1.42) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 33m14s ± 4m00s |
| 4 threads | 19m05s ± 2m42s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m46s ± 1m50s |
| the scanner alone (its serial part) | 4m48s ± 30.2s |
| the workers alone, over 4 | 12m46s ± 1m50s |

At 4 threads the workers bound it. Per byte: the scanner 2.8 ns a byte of bz2, the workers 1.67 ns a byte of output at 4 threads (CPU, summed over them), 0.93 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4335.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

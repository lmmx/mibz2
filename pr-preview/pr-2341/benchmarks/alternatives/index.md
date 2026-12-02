# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2341/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`bc2a864`](<https://github.com/lmmx/mibz2/commit/bc2a864242f5897e71c47de5adda3749952fd7b9>) (2026-12-02).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46917216667>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.374 s | 560 | 4.7 | 3.48× (3.36–3.60) | 8.05× (7.72–8.38) | 8.13× (7.97–8.30) | 9.48× (9.12–9.85) | 8.39× (7.91–8.90) | 8.75× (8.42–9.09) | 8.32× (7.97–8.69) | 2.60× (2.50–2.72) | 2.80× (2.68–2.94) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.217 s | 965 | 5.2 | 3.54× (3.33–3.76) | 7.25× (6.88–7.64) | 8.06× (7.65–8.51) | 8.48× (8.05–8.93) | 7.50× (7.12–7.89) | 14.76× (14.14–15.40) | 14.04× (13.29–14.84) | 4.39× (4.18–4.62) | 4.73× (4.43–5.05) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.186 s | 1,126 | 8.3 | 3.54× (3.34–3.76) | 5.28× (4.79–5.81) | 6.44× (5.92–7.01) | 6.23× (5.79–6.72) | 6.22× (5.85–6.62) | 17.61× (16.75–18.51) | 16.76× (16.06–17.48) | 5.24× (4.95–5.55) | 5.64× (5.36–5.95) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,299 | 2.2 | 0.68× (0.66–0.69) | 3.99× (3.90–4.07) | 5.31× (5.19–5.43) | 4.19× (4.10–4.28) | 7.25× (7.08–7.43) | 3.10× (3.03–3.17) | 3.10× (3.04–3.17) | 1.18× (1.16–1.21) | 2.37× (2.16–2.60) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,105 | 2.7 | 0.54× (0.53–0.54) | 2.84× (2.82–2.87) | 5.68× (5.63–5.73) | 3.56× (3.53–3.59) | 6.03× (5.97–6.09) | 2.64× (2.61–2.67) | 2.64× (2.62–2.67) | 1.01× (0.98–1.03) | 2.02× (1.83–2.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,093 | 2.7 | 0.54× (0.52–0.55) | 2.82× (2.77–2.87) | 5.60× (5.49–5.71) | 3.59× (3.45–3.74) | 6.08× (5.90–6.26) | 2.61× (2.56–2.66) | 2.61× (2.56–2.66) | 1.00× (0.96–1.03) | 1.99× (1.80–2.21) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 830 | 3.4 | 3.04× (3.02–3.07) | 3.44× (3.39–3.49) | 4.30× (4.24–4.36) | 4.60× (4.54–4.67) | 5.10× (5.03–5.16) | 3.10× (3.05–3.15) | 2.54× (2.51–2.58) | 2.42× (2.31–2.53) | 3.43× (3.38–3.48) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,150 | 4.5 | 2.45× (2.21–2.71) | 2.94× (2.73–3.16) | 4.60× (4.12–5.14) | 3.73× (3.44–4.06) | 5.28× (4.89–5.71) | 4.21× (3.90–4.53) | 3.45× (3.20–3.71) | 3.28× (3.06–3.53) | 4.65× (4.32–5.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,018 | 8.7 | 2.05× (1.95–2.15) | 2.03× (1.88–2.20) | 3.22× (3.04–3.42) | 2.31× (2.15–2.49) | 4.39× (4.21–4.58) | 3.82× (3.68–3.97) | 3.13× (3.01–3.26) | 2.98× (2.78–3.20) | 4.22× (4.05–4.40) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.102 s | 78 | 33.7 | 1.53× (1.52–1.54) | 2.92× (2.88–2.97) | 2.65× (2.59–2.71) | 2.73× (2.71–2.75) | 3.07× (3.04–3.10) | 3.29× (3.26–3.32) | 3.27× (3.24–3.31) | 1.39× (1.36–1.41) | 1.58× (1.55–1.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.064 s | 126 | 37.4 | 1.42× (1.34–1.49) | 2.67× (2.59–2.76) | 2.67× (2.51–2.83) | 3.48× (3.12–3.88) | 3.15× (3.05–3.25) | 5.29× (5.14–5.43) | 5.26× (5.10–5.42) | 2.23× (2.15–2.30) | 2.54× (2.44–2.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.050 s | 161 | 47.9 | 1.48× (1.38–1.59) | 2.45× (2.25–2.66) | 2.58× (2.28–2.91) | 2.98× (2.74–3.23) | 3.34× (3.03–3.69) | 6.58× (6.13–7.07) | 6.55× (6.10–7.03) | 2.77× (2.57–3.00) | 3.16× (2.91–3.43) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.111 s | 86 | 30.6 | 1.62× (1.53–1.73) | 3.26× (3.04–3.50) | 2.83× (2.66–3.02) | 2.94× (2.74–3.14) | 3.29× (3.10–3.49) | 3.90× (3.66–4.16) | 4.12× (3.86–4.40) | 1.64× (1.53–1.76) | 1.92× (1.80–2.04) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 141 | 35.0 | 1.45× (1.37–1.55) | 2.96× (2.78–3.16) | 2.73× (2.55–2.93) | 3.78× (3.53–4.04) | 3.32× (3.10–3.55) | 6.39× (6.02–6.79) | 6.75× (6.35–7.18) | 2.69× (2.51–2.88) | 3.14× (2.94–3.35) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 172 | 46.2 | 1.62× (1.50–1.74) | 2.91× (2.29–3.70) | 2.78× (2.41–3.20) | 3.52× (3.33–3.73) | 3.28× (3.05–3.53) | 7.86× (7.36–8.40) | 8.30× (7.80–8.84) | 3.30× (3.07–3.56) | 3.86× (3.59–4.14) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,031 | 3.0 | 0.78× (0.77–0.79) | 4.26× (4.21–4.31) | 5.33× (5.27–5.39) | 3.97× (3.75–4.20) | 8.40× (8.25–8.54) | 2.82× (2.79–2.85) | 2.88× (2.84–2.92) | 1.19× (1.17–1.20) | 2.14× (2.11–2.16) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 810 | 3.9 | 0.53× (0.52–0.53) | 2.61× (2.45–2.77) | 5.04× (4.97–5.12) | 3.03× (3.00–3.07) | 6.48× (6.38–6.57) | 2.21× (2.18–2.24) | 2.26× (2.23–2.29) | 0.93× (0.92–0.95) | 1.68× (1.65–1.70) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 778 | 3.9 | 0.51× (0.49–0.52) | 2.41× (2.33–2.49) | 4.81× (4.65–4.97) | 2.90× (2.81–3.00) | 6.23× (6.05–6.40) | 2.11× (2.04–2.18) | 2.15× (2.08–2.22) | 0.89× (0.86–0.91) | 1.60× (1.55–1.65) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 314 | 8.6 | 2.37× (2.26–2.49) | 4.58× (4.45–4.70) | 5.14× (5.04–5.25) | 5.44× (5.33–5.55) | 5.58× (5.48–5.68) | 5.56× (5.27–5.86) | 5.29× (5.13–5.45) | 1.96× (1.77–2.17) | 2.22× (2.17–2.28) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 414 | 11.9 | 1.66× (1.55–1.77) | 3.44× (3.20–3.71) | 4.38× (3.97–4.84) | 4.75× (4.35–5.18) | 4.54× (4.31–4.80) | 7.18× (6.64–7.76) | 6.84× (6.42–7.28) | 2.53× (2.24–2.86) | 2.87× (2.72–3.03) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.035 s | 455 | 18.8 | 1.69× (1.56–1.83) | 2.67× (2.54–2.80) | 3.63× (3.36–3.93) | 3.83× (3.61–4.06) | 4.29× (3.96–4.64) | 8.15× (7.65–8.68) | 7.76× (7.39–8.14) | 2.87× (2.57–3.21) | 3.26× (3.11–3.41) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.47× (3.35–3.59) | 8.00× (7.68–8.34) | 8.09× (7.92–8.26) | 9.44× (9.09–9.81) | 8.36× (7.87–8.87) | 8.71× (8.39–9.05) | 8.29× (7.94–8.65) | 2.60× (2.49–2.71) | 2.78× (2.66–2.91) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.35× (3.22–3.48) | 7.42× (7.10–7.75) | 7.53× (7.26–7.81) | 8.74× (8.44–9.05) | 7.44× (7.20–7.68) | 7.75× (7.48–8.04) | 7.38× (7.06–7.71) | 2.31× (2.22–2.41) | 2.48× (2.37–2.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.39× (3.30–3.48) | 5.64× (5.27–6.03) | 6.17× (5.72–6.66) | 6.75× (6.37–7.15) | 6.00× (5.69–6.33) | 4.90× (4.70–5.10) | 4.66× (4.49–4.84) | 1.46× (1.40–1.52) | 1.56× (1.51–1.62) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.38× (3.31–3.44) | 4.56× (4.47–4.66) | 3.85× (3.78–3.92) | 6.60× (6.46–6.74) | 2.88× (2.82–2.93) | 2.88× (2.83–2.94) | 1.17× (1.15–1.18) | 1.90× (1.86–1.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.57–0.58) | 2.68× (2.66–2.69) | 4.87× (4.82–4.91) | 3.22× (3.20–3.24) | 5.37× (5.33–5.42) | 2.39× (2.37–2.41) | 2.39× (2.37–2.42) | 0.97× (0.95–0.99) | 1.58× (1.57–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.96× (2.91–3.01) | 4.95× (4.85–5.04) | 3.32× (3.19–3.45) | 5.50× (5.36–5.65) | 2.42× (2.37–2.46) | 2.42× (2.38–2.46) | 0.98× (0.95–1.01) | 1.59× (1.57–1.62) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.88–2.92) | 3.17× (3.14–3.21) | 3.81× (3.78–3.84) | 4.35× (4.30–4.41) | 4.82× (4.76–4.88) | 2.96× (2.91–3.00) | 2.44× (2.41–2.47) | 2.32× (2.22–2.44) | 2.98× (2.94–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.44× (2.28–2.62) | 2.57× (2.50–2.64) | 3.45× (3.37–3.54) | 3.42× (3.32–3.53) | 3.72× (3.60–3.84) | 2.20× (2.13–2.26) | 1.81× (1.76–1.86) | 1.73× (1.66–1.80) | 2.21× (2.16–2.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.23× (2.14–2.33) | 1.83× (1.73–1.94) | 2.40× (2.30–2.50) | 2.20× (2.10–2.30) | 2.29× (2.19–2.38) | 1.15× (1.10–1.21) | 0.95× (0.91–0.99) | 0.91× (0.85–0.97) | 1.16× (1.12–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.51–1.53) | 2.83× (2.79–2.87) | 2.59× (2.53–2.66) | 2.70× (2.68–2.73) | 3.04× (3.01–3.07) | 3.25× (3.22–3.28) | 3.23× (3.20–3.27) | 1.38× (1.35–1.41) | 1.51× (1.47–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.38–1.51) | 2.70× (2.66–2.73) | 2.48× (2.33–2.63) | 3.28× (3.12–3.46) | 2.81× (2.78–2.84) | 2.92× (2.90–2.94) | 2.90× (2.88–2.93) | 1.24× (1.22–1.26) | 1.36× (1.32–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.55–1.79) | 2.68× (2.43–2.96) | 2.34× (2.06–2.67) | 3.04× (2.78–3.32) | 2.94× (2.61–3.32) | 2.22× (2.06–2.40) | 2.21× (2.05–2.39) | 0.94× (0.87–1.03) | 1.03× (0.95–1.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.61× (1.52–1.72) | 3.18× (2.97–3.39) | 2.77× (2.61–2.95) | 2.91× (2.71–3.11) | 3.25× (3.07–3.45) | 3.86× (3.62–4.12) | 4.08× (3.82–4.35) | 1.63× (1.52–1.74) | 1.86× (1.74–1.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.49–1.53) | 2.99× (2.95–3.04) | 2.58× (2.52–2.64) | 3.61× (3.52–3.70) | 3.04× (2.94–3.14) | 3.47× (3.42–3.51) | 3.66× (3.60–3.72) | 1.46× (1.43–1.50) | 1.67× (1.64–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.75× (1.62–1.90) | 3.25× (2.52–4.21) | 2.48× (2.07–2.98) | 3.33× (3.09–3.60) | 2.96× (2.71–3.24) | 2.56× (2.36–2.77) | 2.70× (2.50–2.91) | 1.08× (0.99–1.18) | 1.23× (1.13–1.34) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.82) | 3.01× (2.93–3.09) | 4.15× (4.10–4.21) | 3.51× (3.32–3.70) | 7.25× (7.14–7.36) | 2.53× (2.51–2.56) | 2.58× (2.54–2.62) | 1.15× (1.14–1.17) | 1.64× (1.63–1.65) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.28× (2.18–2.39) | 4.00× (3.94–4.06) | 2.70× (2.67–2.74) | 5.51× (5.44–5.59) | 1.95× (1.93–1.98) | 1.99× (1.96–2.02) | 0.89× (0.87–0.91) | 1.26× (1.25–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.52–0.56) | 2.39× (2.31–2.47) | 3.90× (3.76–4.04) | 2.65× (2.57–2.73) | 5.46× (5.31–5.60) | 1.92× (1.86–1.97) | 1.95× (1.90–2.01) | 0.87× (0.85–0.90) | 1.24× (1.20–1.28) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.32× (2.21–2.44) | 4.39× (4.30–4.49) | 4.93× (4.85–5.01) | 5.29× (5.18–5.39) | 5.42× (5.33–5.52) | 5.40× (5.12–5.70) | 5.14× (4.99–5.30) | 1.93× (1.74–2.13) | 2.05× (2.01–2.08) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.71× (1.68–1.73) | 3.48× (3.35–3.62) | 3.96× (3.69–4.26) | 4.55× (4.37–4.74) | 4.00× (3.94–4.07) | 3.89× (3.70–4.08) | 3.70× (3.57–3.83) | 1.39× (1.26–1.52) | 1.47× (1.44–1.51) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.79× (1.69–1.90) | 2.75× (2.67–2.82) | 3.15× (2.93–3.39) | 3.47× (3.28–3.66) | 3.38× (3.11–3.68) | 2.45× (2.34–2.56) | 2.33× (2.28–2.38) | 0.87× (0.79–0.96) | 0.93× (0.91–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.36) | 1.01× (1.01–1.01) | 0.82× (0.81–0.83) | 11.42× (11.40–11.45) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.43–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.33–0.36) | 0.48× (0.39–0.58) | 0.71× (0.68–0.74) | 0.60× (0.58–0.63) | 5.65× (5.44–5.87) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 89 MB | 0.35× (0.33–0.36) | 0.51× (0.45–0.58) | 0.62× (0.59–0.65) | 0.54× (0.52–0.57) | 3.59× (3.42–3.76) | 0.09× (0.08–0.09) | 0.09× (0.09–0.09) | 0.14× (0.13–0.14) | 0.07× (0.06–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.84× (4.84–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.83× (4.81–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.23–2.23) | 0.88× (0.88–0.89) | 10.52× (10.50–10.54) | 0.87× (0.86–0.87) | 0.90× (0.88–0.91) | 0.97× (0.97–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.66–0.71) | 0.65× (0.60–0.71) | 1.62× (1.57–1.68) | 0.82× (0.80–0.85) | 5.88× (5.69–6.08) | 0.48× (0.47–0.50) | 0.50× (0.48–0.52) | 0.54× (0.52–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.67× (0.63–0.72) | 0.71× (0.65–0.78) | 1.20× (1.13–1.28) | 0.74× (0.69–0.79) | 3.54× (3.33–3.76) | 0.28× (0.26–0.30) | 0.29× (0.27–0.31) | 0.31× (0.30–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.15–1.16) | 0.73× (0.72–0.73) | 5.12× (5.11–5.13) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 37 MB | 0.51× (0.49–0.52) | 0.41× (0.38–0.43) | 0.91× (0.89–0.93) | 0.72× (0.68–0.75) | 3.15× (3.07–3.23) | 0.20× (0.19–0.20) | 0.21× (0.20–0.22) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.66) | 0.46× (0.45–0.47) | 0.87× (0.86–0.89) | 0.83× (0.81–0.84) | 2.54× (2.50–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.17–5.20) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.46× (0.44–0.48) | 0.37× (0.35–0.40) | 0.82× (0.79–0.86) | 0.70× (0.67–0.73) | 2.82× (2.72–2.93) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.59–0.62) | 0.47× (0.44–0.50) | 0.81× (0.79–0.82) | 0.83× (0.81–0.86) | 2.32× (2.28–2.36) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.28× (1.28–1.28) | 0.92× (0.91–0.92) | 6.40× (6.39–6.41) | 0.42× (0.42–0.42) | 0.44× (0.44–0.45) | 1.10× (1.10–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.90–0.90) | 6.16× (6.14–6.17) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.03× (7.02–7.05) | 0.43× (0.42–0.43) | 0.45× (0.44–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 36 MB | 0.46× (0.45–0.48) | 0.41× (0.37–0.46) | 1.04× (1.00–1.08) | 0.71× (0.68–0.75) | 3.47× (3.34–3.60) | 0.21× (0.20–0.22) | 0.22× (0.21–0.23) | 0.34× (0.33–0.35) | 0.16× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.47–0.51) | 0.47× (0.42–0.52) | 0.89× (0.85–0.94) | 0.71× (0.68–0.74) | 2.29× (2.20–2.38) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 560 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 965 | 2.02 | 1.12× (1.11–1.14) | 84% | 1.04× (1.01–1.08) | 1.08× (1.06–1.11) |
| 4: all 4 CPUs, sharing SMT siblings | 1,126 | 3.18 | 1.78× (1.74–1.81) | 50% | 1.25× (1.19–1.32) | 1.74× (1.68–1.80) |

**Best:** mibz2 at 4 threads (1,126 MB/s); lbzip2 at 4 threads (221 MB/s); pbz2 at 4 threads (318 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.04, lbzip2 1t 0.07, lbzip2 2t 0.25, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.36, pbz2 4t 0.46. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 12%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.53 | 0.02 | 0.08 | 0.186 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 51.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.51 | 8.6% |
| MTF + RLE2 | 1.11 | 18.9% |
| T-vector build | 1.05 | 18.0% |
| walk (the one each build uses) | 2.93 | 50.1% |
| of which: segment assembly | 0.11 | 1.8% |
| RLE1 | 0.07 | 1.3% |
| CRC | 0.18 | 3.1% |
| **total** | 5.84 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.064 | (in its total) | 2.72× (2.68–2.75) |  |
| walk | 1.067 | 2.059 | (in its total) | 1.91× (1.86–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.040 | 0.043 | (in its total) | 1.03× (0.96–1.11) |  |
| inverse BWT, total | 1.498 | 3.163 | 1.892 | 2.09× (2.05–2.14) | 1.26× (1.23–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m38s ± 6m41s |
| 4 threads | 27m10s ± 3m57s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m59s ± 2m42s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 18m59s ± 2m42s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.49 ns a byte of output at 4 threads (CPU, summed over them), 1.56 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

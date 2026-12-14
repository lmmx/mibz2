# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3340/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`29b8a2b`](<https://github.com/lmmx/mibz2/commit/29b8a2ba127c4f29c82165809afaade43ebadf49>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49314386394>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.366 s | 573 | 6.5 | 3.33× (3.32–3.34) | 7.61× (7.59–7.62) | 7.86× (7.84–7.89) | 8.97× (8.95–9.00) | 7.89× (7.86–7.93) | 8.24× (8.22–8.26) | 7.79× (7.77–7.82) | 2.46× (2.46–2.47) | 2.76× (2.74–2.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.213 s | 986 | 7.1 | 3.26× (3.10–3.43) | 6.74× (6.38–7.12) | 7.65× (7.18–8.14) | 8.14× (7.64–8.66) | 7.03× (6.62–7.47) | 13.77× (12.98–14.61) | 13.03× (12.29–13.81) | 4.12× (3.88–4.37) | 4.62× (4.34–4.92) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.171 s | 1,224 | 11.1 | 3.25× (3.13–3.38) | 4.89× (4.71–5.08) | 6.07× (5.81–6.35) | 6.01× (5.75–6.28) | 5.82× (5.60–6.05) | 17.39× (16.77–18.03) | 16.45× (15.87–17.05) | 5.20× (5.02–5.39) | 5.83× (5.60–6.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,389 | 3.0 | 0.71× (0.70–0.72) | 4.25× (4.21–4.30) | 5.67× (5.63–5.71) | 4.40× (4.37–4.43) | 7.56× (7.48–7.64) | 3.29× (3.27–3.31) | 3.29× (3.27–3.32) | 1.16× (1.15–1.18) | 2.13× (2.11–2.14) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,173 | 3.6 | 0.57× (0.56–0.58) | 3.02× (2.97–3.07) | 6.06× (5.95–6.16) | 3.76× (3.69–3.82) | 6.29× (6.18–6.39) | 2.80× (2.75–2.85) | 2.80× (2.75–2.85) | 0.99× (0.97–1.01) | 1.81× (1.78–1.84) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,149 | 3.6 | 0.56× (0.55–0.56) | 2.94× (2.91–2.98) | 5.88× (5.81–5.96) | 3.66× (3.62–3.70) | 6.15× (6.07–6.22) | 2.72× (2.68–2.75) | 2.72× (2.69–2.75) | 0.96× (0.95–0.98) | 1.76× (1.74–1.78) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 854 | 4.7 | 3.12× (3.10–3.15) | 3.54× (3.52–3.57) | 4.34× (4.14–4.55) | 4.72× (4.69–4.75) | 5.16× (5.11–5.22) | 3.18× (3.17–3.20) | 2.62× (2.60–2.63) | 2.40× (2.37–2.42) | 3.53× (3.51–3.55) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,210 | 6.0 | 2.43× (2.27–2.59) | 3.23× (2.92–3.57) | 4.71× (4.39–5.05) | 3.85× (3.66–4.05) | 5.46× (5.22–5.72) | 4.46× (4.26–4.68) | 3.67× (3.49–3.85) | 3.36× (3.21–3.52) | 4.94× (4.71–5.19) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.017 s | 1,133 | 11.9 | 2.12× (2.06–2.19) | 2.24× (2.01–2.49) | 3.44× (3.22–3.67) | 2.51× (2.37–2.65) | 4.64× (4.50–4.78) | 4.19× (4.06–4.32) | 3.44× (3.34–3.55) | 3.15× (3.05–3.26) | 4.64× (4.50–4.79) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 46.7 | 1.53× (1.50–1.56) | 2.96× (2.93–2.98) | 2.72× (2.57–2.87) | 2.79× (2.78–2.79) | 3.10× (3.08–3.13) | 3.30× (3.29–3.32) | 3.40× (3.38–3.41) | 1.38× (1.37–1.38) | 1.53× (1.52–1.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 51.6 | 1.42× (1.35–1.49) | 2.77× (2.63–2.92) | 2.58× (2.51–2.65) | 3.45× (3.28–3.63) | 3.17× (3.05–3.30) | 5.37× (5.18–5.58) | 5.52× (5.32–5.73) | 2.24× (2.16–2.33) | 2.48× (2.39–2.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 65.6 | 1.51× (1.47–1.55) | 2.39× (2.32–2.47) | 2.49× (2.33–2.67) | 3.02× (2.90–3.15) | 3.28× (3.20–3.36) | 6.77× (6.60–6.94) | 6.95× (6.78–7.13) | 2.82× (2.75–2.90) | 3.13× (3.05–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 89 | 42.1 | 1.68× (1.67–1.68) | 3.39× (3.37–3.42) | 2.93× (2.91–2.95) | 3.08× (3.07–3.09) | 3.47× (3.36–3.59) | 4.07× (4.05–4.08) | 4.37× (4.36–4.39) | 1.65× (1.64–1.66) | 1.99× (1.96–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.064 s | 149 | 47.8 | 1.54× (1.43–1.65) | 3.06× (2.96–3.15) | 2.82× (2.72–2.92) | 4.05× (3.86–4.25) | 3.40× (3.28–3.52) | 6.68× (6.44–6.93) | 7.19× (6.93–7.45) | 2.71× (2.61–2.81) | 3.26× (3.14–3.39) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 65.2 | 1.62× (1.59–1.65) | 2.68× (2.56–2.81) | 2.59× (2.52–2.66) | 3.54× (3.46–3.63) | 3.29× (3.21–3.37) | 8.12× (7.99–8.24) | 8.73× (8.61–8.86) | 3.29× (3.24–3.33) | 3.96× (3.91–4.02) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,099 | 4.0 | 0.81× (0.81–0.82) | 4.39× (4.12–4.68) | 5.68× (5.64–5.72) | 4.01× (3.99–4.04) | 8.52× (8.39–8.66) | 2.97× (2.95–3.00) | 3.02× (2.99–3.05) | 1.22× (1.20–1.23) | 2.27× (2.26–2.28) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 837 | 5.3 | 0.54× (0.53–0.55) | 2.58× (2.54–2.62) | 5.19× (5.11–5.27) | 3.07× (3.02–3.12) | 6.52× (6.41–6.62) | 2.26× (2.23–2.29) | 2.29× (2.26–2.33) | 0.92× (0.91–0.94) | 1.72× (1.70–1.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 833 | 5.2 | 0.55× (0.53–0.56) | 2.58× (2.54–2.63) | 5.18× (5.08–5.28) | 3.07× (3.01–3.13) | 6.54× (6.42–6.66) | 2.25× (2.21–2.30) | 2.29× (2.25–2.33) | 0.92× (0.90–0.94) | 1.72× (1.69–1.75) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.048 s | 331 | 11.5 | 2.34× (2.33–2.34) | 4.67× (4.66–4.69) | 5.30× (5.28–5.31) | 5.64× (5.62–5.66) | 5.73× (5.71–5.76) | 5.56× (5.52–5.60) | 5.45× (5.43–5.47) | 1.91× (1.90–1.92) | 2.31× (2.25–2.36) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 433 | 15.9 | 1.70× (1.62–1.78) | 3.37× (3.11–3.64) | 4.12× (3.90–4.35) | 4.54× (4.23–4.88) | 4.59× (4.28–4.92) | 7.09× (6.65–7.55) | 6.94× (6.49–7.43) | 2.43× (2.27–2.61) | 2.94× (2.75–3.14) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 502 | 25.2 | 1.71× (1.65–1.77) | 2.69× (2.56–2.83) | 3.51× (3.37–3.66) | 3.94× (3.78–4.12) | 4.22× (4.14–4.29) | 8.39× (8.21–8.56) | 8.22× (8.06–8.38) | 2.88× (2.83–2.94) | 3.48× (3.40–3.56) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.32× (3.30–3.33) | 7.56× (7.54–7.58) | 7.82× (7.79–7.84) | 8.94× (8.91–8.96) | 7.86× (7.83–7.89) | 8.20× (8.18–8.23) | 7.76× (7.74–7.78) | 2.46× (2.45–2.46) | 2.74× (2.72–2.75) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.12× (3.10–3.14) | 7.07× (7.01–7.12) | 7.32× (7.30–7.35) | 8.60× (8.55–8.65) | 7.24× (7.21–7.26) | 7.52× (7.48–7.55) | 7.11× (7.08–7.14) | 2.25× (2.24–2.26) | 2.51× (2.50–2.52) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.20× (3.04–3.37) | 5.38× (5.15–5.63) | 5.73× (5.47–6.00) | 6.51× (6.20–6.83) | 5.62× (5.38–5.88) | 4.90× (4.68–5.13) | 4.63× (4.42–4.85) | 1.47× (1.40–1.54) | 1.63× (1.56–1.71) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.73–0.74) | 3.56× (3.52–3.61) | 4.73× (4.65–4.80) | 4.04× (4.01–4.07) | 6.87× (6.81–6.94) | 3.05× (3.03–3.07) | 3.05× (3.03–3.08) | 1.15× (1.13–1.16) | 1.98× (1.97–1.99) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.60× (0.59–0.61) | 2.84× (2.79–2.88) | 5.02× (4.95–5.10) | 3.40× (3.35–3.46) | 5.60× (5.51–5.70) | 2.54× (2.50–2.58) | 2.54× (2.50–2.58) | 0.95× (0.94–0.97) | 1.65× (1.62–1.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.57–0.59) | 3.07× (3.03–3.10) | 5.00× (4.92–5.08) | 3.39× (3.36–3.41) | 5.58× (5.52–5.65) | 2.52× (2.50–2.55) | 2.53× (2.50–2.55) | 0.95× (0.94–0.96) | 1.64× (1.62–1.65) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.98× (2.96–3.01) | 3.24× (3.23–3.26) | 3.86× (3.73–3.99) | 4.47× (4.45–4.49) | 4.89× (4.84–4.93) | 3.04× (3.03–3.05) | 2.51× (2.50–2.52) | 2.30× (2.29–2.32) | 3.02× (3.00–3.04) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.46× (2.41–2.50) | 2.69× (2.64–2.75) | 3.59× (3.53–3.64) | 3.62× (3.55–3.69) | 3.87× (3.80–3.93) | 2.33× (2.29–2.37) | 1.92× (1.89–1.96) | 1.77× (1.74–1.80) | 2.32× (2.27–2.36) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.18× (2.15–2.21) | 1.87× (1.82–1.92) | 2.42× (2.37–2.48) | 2.20× (2.14–2.26) | 2.29× (2.25–2.34) | 1.19× (1.17–1.22) | 0.98× (0.96–1.00) | 0.90× (0.88–0.92) | 1.18× (1.16–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.49–1.55) | 2.84× (2.83–2.85) | 2.64× (2.50–2.79) | 2.76× (2.75–2.77) | 3.07× (3.04–3.10) | 3.27× (3.25–3.28) | 3.36× (3.34–3.37) | 1.37× (1.37–1.38) | 1.51× (1.50–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.41–1.43) | 2.72× (2.68–2.75) | 2.40× (2.38–2.41) | 3.26× (3.23–3.29) | 2.81× (2.79–2.83) | 2.94× (2.92–2.96) | 3.02× (3.00–3.05) | 1.24× (1.23–1.24) | 1.36× (1.35–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.65–1.74) | 2.61× (2.56–2.67) | 2.20× (2.13–2.26) | 3.05× (2.99–3.11) | 2.85× (2.79–2.90) | 2.30× (2.26–2.35) | 2.37× (2.32–2.42) | 0.97× (0.95–0.99) | 1.06× (1.04–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.67× (1.66–1.67) | 3.29× (3.28–3.30) | 2.84× (2.82–2.86) | 3.05× (3.03–3.06) | 3.43× (3.32–3.55) | 4.02× (4.00–4.03) | 4.32× (4.30–4.34) | 1.64× (1.63–1.65) | 1.91× (1.88–1.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.48–1.62) | 3.03× (3.00–3.07) | 2.60× (2.57–2.63) | 3.64× (3.61–3.68) | 3.03× (3.01–3.06) | 3.54× (3.51–3.58) | 3.81× (3.77–3.85) | 1.44× (1.43–1.46) | 1.69× (1.65–1.73) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.79× (1.76–1.83) | 2.84× (2.77–2.91) | 2.24× (2.20–2.28) | 3.24× (3.19–3.29) | 2.94× (2.89–2.98) | 2.61× (2.57–2.65) | 2.81× (2.77–2.85) | 1.06× (1.05–1.08) | 1.24× (1.22–1.27) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.83–0.84) | 3.07× (3.05–3.10) | 4.20× (4.19–4.22) | 3.54× (3.52–3.55) | 7.34× (7.23–7.44) | 2.66× (2.65–2.68) | 2.70× (2.68–2.71) | 1.18× (1.17–1.19) | 1.71× (1.70–1.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.58–0.59) | 2.25× (2.22–2.29) | 3.91× (3.85–3.97) | 2.73× (2.68–2.78) | 5.56× (5.47–5.64) | 1.99× (1.96–2.02) | 2.02× (1.99–2.05) | 0.88× (0.87–0.90) | 1.28× (1.26–1.30) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.59) | 2.49× (2.46–2.53) | 3.98× (3.93–4.03) | 2.81× (2.77–2.86) | 5.74× (5.66–5.83) | 2.05× (2.01–2.08) | 2.07× (2.04–2.11) | 0.91× (0.89–0.92) | 1.32× (1.29–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.28–2.30) | 4.52× (4.51–4.53) | 5.00× (4.98–5.03) | 5.48× (5.46–5.49) | 5.57× (5.54–5.59) | 5.40× (5.36–5.44) | 5.29× (5.27–5.31) | 1.88× (1.87–1.89) | 2.09× (2.08–2.10) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.74× (1.73–1.76) | 3.44× (3.41–3.47) | 3.80× (3.76–3.85) | 4.54× (4.49–4.58) | 4.12× (4.08–4.16) | 3.92× (3.88–3.95) | 3.84× (3.81–3.87) | 1.36× (1.35–1.37) | 1.51× (1.50–1.52) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.76× (1.69–1.84) | 2.72× (2.64–2.80) | 2.96× (2.92–3.00) | 3.38× (3.32–3.44) | 3.20× (3.15–3.25) | 2.49× (2.46–2.52) | 2.44× (2.41–2.47) | 0.87× (0.85–0.88) | 0.96× (0.95–0.97) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.33× (0.32–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.41× (11.38–11.45) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.45× (0.37–0.54) | 0.70× (0.68–0.73) | 0.59× (0.57–0.61) | 5.60× (5.42–5.78) | 0.13× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 86 MB | 0.36× (0.34–0.38) | 0.56× (0.47–0.68) | 0.64× (0.61–0.67) | 0.56× (0.54–0.58) | 3.70× (3.52–3.89) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.94) | 0.92× (0.92–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.88× (0.88–0.89) | 10.54× (10.48–10.59) | 0.87× (0.86–0.87) | 0.91× (0.90–0.91) | 0.98× (0.97–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.67× (0.65–0.70) | 0.63× (0.58–0.69) | 1.60× (1.54–1.67) | 0.80× (0.77–0.84) | 5.82× (5.59–6.06) | 0.48× (0.46–0.50) | 0.50× (0.48–0.52) | 0.54× (0.52–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.67–0.72) | 0.79× (0.73–0.85) | 1.25× (1.19–1.31) | 0.76× (0.72–0.79) | 3.66× (3.51–3.82) | 0.29× (0.28–0.30) | 0.30× (0.29–0.32) | 0.33× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.31) | 1.15× (1.15–1.16) | 0.73× (0.73–0.73) | 5.12× (5.11–5.12) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.50× (0.48–0.51) | 0.41× (0.39–0.43) | 0.90× (0.87–0.92) | 0.71× (0.68–0.74) | 3.09× (3.01–3.17) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.62–0.65) | 0.45× (0.44–0.46) | 0.86× (0.85–0.87) | 0.80× (0.78–0.83) | 2.50× (2.47–2.53) | 0.15× (0.15–0.15) | 0.16× (0.16–0.17) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.16× (1.16–1.17) | 0.83× (0.83–0.83) | 5.15× (5.15–5.16) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.49) | 0.34× (0.32–0.38) | 0.83× (0.80–0.87) | 0.72× (0.68–0.75) | 2.87× (2.75–3.00) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.27–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.58–0.62) | 0.47× (0.44–0.51) | 0.79× (0.78–0.80) | 0.78× (0.75–0.81) | 2.27× (2.25–2.30) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.26–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.40× (6.38–6.41) | 0.42× (0.42–0.43) | 0.45× (0.44–0.46) | 1.10× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.24) | 1.85× (1.84–1.86) | 0.89× (0.89–0.90) | 6.14× (6.12–6.16) | 0.40× (0.40–0.41) | 0.43× (0.42–0.44) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.27) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.89× (0.89–0.89) | 6.12× (6.09–6.14) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.73) | 7.03× (7.01–7.05) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 37 MB | 0.47× (0.46–0.49) | 0.44× (0.42–0.47) | 1.08× (1.02–1.13) | 0.73× (0.70–0.77) | 3.52× (3.39–3.64) | 0.21× (0.21–0.22) | 0.23× (0.22–0.24) | 0.34× (0.33–0.36) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 58 MB | 0.48× (0.47–0.49) | 0.48× (0.45–0.51) | 0.88× (0.87–0.90) | 0.72× (0.70–0.75) | 2.27× (2.23–2.31) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 573 | 1.75 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 986 | 1.92 | 1.09× (1.09–1.10) | 84% | 1.02× (1.01–1.03) | 1.03× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,224 | 3.00 | 1.68× (1.60–1.76) | 53% | 1.19× (1.19–1.20) | 1.62× (1.59–1.64) |

**Best:** mibz2 at 4 threads (1,224 MB/s); lbzip2 at 4 threads (247 MB/s); pbz2 at 4 threads (372 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.81, mibz2 4t 1.03, lbzip2 1t 0.06, lbzip2 2t 0.27, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.43, pbz2 4t 0.46. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.50 | 0.01 | 0.07 | 0.171 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 49.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.8% |
| MTF + RLE2 | 1.46 | 18.1% |
| T-vector build | 1.49 | 18.4% |
| walk (the one each build uses) | 4.07 | 50.3% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.25 | 3.1% |
| **total** | 8.09 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.396 | 1.060 | (in its total) | 2.68× (2.67–2.69) |  |
| walk | 1.060 | 2.086 | (in its total) | 1.97× (1.96–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.039 | 0.041 | (in its total) | 1.05× (1.05–1.06) |  |
| inverse BWT, total | 1.494 | 3.186 | 1.892 | 2.13× (2.13–2.14) | 1.26× (1.26–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m16s ± 6m29s |
| 4 threads | 25m16s ± 3m40s |
| 4 threads, the sample's overlap gap as a fixed cost | 17m30s ± 2m41s |
| the scanner alone (its serial part) | 6m59s ± 26.3s |
| the workers alone, over 4 | 17m30s ± 2m41s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.29 ns a byte of output at 4 threads (CPU, summed over them), 1.52 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

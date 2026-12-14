# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3317/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`95641ac`](<https://github.com/lmmx/mibz2/commit/95641ac1070d15a879475feb6574a1aa1c6b8e0c>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49259128845>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.323 s | 649 | 6.1 | 3.00× (2.92–3.09) | 7.52× (7.36–7.68) | 7.86× (7.66–8.07) | 9.03× (8.80–9.26) | 7.97× (7.80–8.14) | 8.22× (7.99–8.46) | 7.78× (7.53–8.04) | 2.37× (2.32–2.42) | 2.71× (2.66–2.77) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.183 s | 1,144 | 6.7 | 3.14× (3.00–3.29) | 6.82× (6.52–7.13) | 8.28× (7.95–8.63) | 8.49× (8.04–8.98) | 7.54× (7.14–7.95) | 14.15× (13.44–14.91) | 13.41× (12.75–14.09) | 4.09× (3.89–4.29) | 4.67× (4.44–4.92) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.153 s | 1,367 | 10.5 | 3.16× (3.08–3.24) | 5.04× (4.95–5.14) | 6.56× (6.41–6.71) | 6.18× (6.02–6.34) | 6.15× (6.07–6.23) | 16.96× (16.26–17.69) | 16.07× (15.41–16.75) | 4.90× (4.72–5.08) | 5.60× (5.41–5.80) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,365 | 3.2 | 0.65× (0.63–0.67) | 4.10× (3.96–4.25) | 5.09× (4.85–5.33) | 4.16× (4.02–4.30) | 7.30× (7.05–7.56) | 3.11× (3.00–3.23) | 3.12× (3.03–3.21) | 1.13× (1.10–1.15) | 2.70× (2.57–2.84) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,149 | 4.0 | 0.51× (0.49–0.52) | 3.00× (2.89–3.12) | 5.72× (5.57–5.88) | 3.56× (3.48–3.64) | 6.08× (5.99–6.18) | 2.68× (2.62–2.74) | 2.68× (2.61–2.76) | 0.97× (0.94–0.99) | 2.32× (2.20–2.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,149 | 3.9 | 0.50× (0.49–0.51) | 2.94× (2.83–3.06) | 5.60× (5.48–5.72) | 3.52× (3.43–3.60) | 6.15× (5.99–6.32) | 2.62× (2.57–2.67) | 2.62× (2.57–2.68) | 0.95× (0.93–0.97) | 2.27× (2.16–2.39) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.019 s | 1,045 | 4.1 | 3.26× (3.20–3.33) | 4.05× (3.90–4.21) | 4.84× (4.70–4.98) | 5.21× (5.10–5.32) | 6.14× (5.99–6.29) | 3.52× (3.42–3.62) | 3.05× (2.99–3.11) | 2.44× (2.39–2.49) | 3.77× (3.67–3.88) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.015 s | 1,277 | 6.0 | 2.21× (2.00–2.44) | 3.36× (3.00–3.78) | 4.15× (3.71–4.63) | 3.80× (3.37–4.28) | 5.69× (5.20–6.22) | 4.27× (3.86–4.71) | 3.69× (3.35–4.07) | 2.96× (2.69–3.26) | 4.57× (4.15–5.04) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,107 | 12.1 | 1.86× (1.74–1.98) | 1.88× (1.72–2.06) | 3.17× (2.95–3.40) | 2.41× (2.24–2.59) | 4.55× (4.26–4.85) | 3.78× (3.50–4.08) | 3.27× (3.07–3.49) | 2.62× (2.46–2.80) | 4.05× (3.80–4.33) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.086 s | 93 | 43.1 | 1.49× (1.47–1.51) | 3.32× (3.28–3.37) | 2.98× (2.94–3.02) | 2.94× (2.92–2.97) | 3.34× (3.30–3.38) | 3.78× (3.73–3.84) | 3.72× (3.67–3.77) | 1.45× (1.43–1.47) | 1.63× (1.60–1.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.055 s | 146 | 49.0 | 1.39× (1.32–1.45) | 3.29× (3.07–3.54) | 2.87× (2.72–3.02) | 3.55× (3.37–3.73) | 3.37× (3.22–3.52) | 6.00× (5.77–6.23) | 5.89× (5.66–6.13) | 2.30× (2.20–2.39) | 2.59× (2.47–2.71) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.043 s | 184 | 63.6 | 1.44× (1.39–1.49) | 2.74× (2.66–2.82) | 2.74× (2.60–2.89) | 3.28× (3.16–3.41) | 3.61× (3.49–3.72) | 7.52× (7.36–7.69) | 7.39× (7.19–7.59) | 2.88× (2.81–2.96) | 3.25× (3.15–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.090 s | 106 | 37.7 | 1.60× (1.58–1.62) | 3.94× (3.90–3.98) | 3.27× (3.22–3.32) | 3.32× (3.26–3.38) | 3.78× (3.70–3.86) | 4.77× (4.70–4.84) | 4.99× (4.92–5.07) | 1.73× (1.70–1.75) | 1.97× (1.93–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.058 s | 167 | 44.5 | 1.43× (1.39–1.46) | 3.60× (3.48–3.73) | 3.01× (2.92–3.09) | 4.05× (3.94–4.17) | 3.66× (3.51–3.82) | 7.48× (7.26–7.70) | 7.82× (7.63–8.02) | 2.71× (2.61–2.80) | 3.09× (2.99–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.047 s | 204 | 61.1 | 1.54× (1.48–1.60) | 2.97× (2.89–3.05) | 2.84× (2.77–2.91) | 3.77× (3.67–3.88) | 3.59× (3.49–3.69) | 9.19× (8.93–9.46) | 9.62× (9.35–9.89) | 3.33× (3.23–3.43) | 3.79× (3.68–3.91) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,111 | 4.2 | 0.74× (0.73–0.76) | 3.93× (3.57–4.32) | 5.22× (4.90–5.55) | 3.84× (3.77–3.90) | 8.60× (8.41–8.79) | 2.84× (2.80–2.88) | 2.87× (2.82–2.92) | 1.19× (1.16–1.21) | 2.28× (2.22–2.34) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 844 | 5.7 | 0.49× (0.48–0.50) | 2.61× (2.55–2.66) | 4.98× (4.72–5.26) | 2.95× (2.90–3.00) | 6.53× (6.41–6.66) | 2.17× (2.12–2.22) | 2.19× (2.15–2.24) | 0.91× (0.89–0.93) | 1.74× (1.70–1.78) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 826 | 5.7 | 0.50× (0.49–0.51) | 2.60× (2.53–2.67) | 4.94× (4.71–5.18) | 2.95× (2.89–3.01) | 6.50× (6.36–6.64) | 2.16× (2.12–2.19) | 2.18× (2.13–2.22) | 0.90× (0.88–0.93) | 1.73× (1.68–1.78) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.042 s | 374 | 10.9 | 2.24× (2.22–2.26) | 5.05× (4.98–5.12) | 5.49× (5.39–5.59) | 5.79× (5.69–5.89) | 5.98× (5.89–6.09) | 5.89× (5.81–5.97) | 5.60× (5.51–5.69) | 1.94× (1.91–1.96) | 2.30× (2.25–2.35) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.033 s | 479 | 15.7 | 1.59× (1.53–1.65) | 3.59× (3.44–3.75) | 4.63× (4.23–5.07) | 4.90× (4.49–5.34) | 4.88× (4.73–5.04) | 7.42× (7.15–7.69) | 7.05× (6.82–7.30) | 2.44× (2.36–2.52) | 2.90× (2.77–3.03) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.030 s | 523 | 25.5 | 1.54× (1.45–1.63) | 2.66× (2.54–2.77) | 3.65× (3.42–3.88) | 3.83× (3.65–4.01) | 4.24× (4.06–4.43) | 8.17× (7.88–8.46) | 7.76× (7.45–8.08) | 2.69× (2.60–2.78) | 3.19× (3.07–3.31) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 2.99× (2.91–3.08) | 7.46× (7.31–7.62) | 7.81× (7.61–8.02) | 8.98× (8.75–9.21) | 7.93× (7.76–8.10) | 8.17× (7.94–8.41) | 7.74× (7.50–8.00) | 2.37× (2.32–2.42) | 2.69× (2.64–2.75) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.83× (2.79–2.88) | 7.02× (6.89–7.14) | 7.54× (7.36–7.72) | 8.67× (8.50–8.84) | 7.39× (7.21–7.57) | 7.41× (7.22–7.60) | 7.02× (6.82–7.22) | 2.14× (2.11–2.18) | 2.44× (2.39–2.48) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.02× (2.95–3.08) | 5.41× (5.26–5.56) | 6.06× (5.83–6.31) | 6.64× (6.39–6.90) | 5.78× (5.64–5.92) | 4.68× (4.52–4.86) | 4.44× (4.27–4.62) | 1.36× (1.31–1.40) | 1.54× (1.49–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.67–0.71) | 3.44× (3.32–3.56) | 4.33× (4.17–4.50) | 3.80× (3.67–3.93) | 6.59× (6.36–6.82) | 2.87× (2.77–2.98) | 2.88× (2.80–2.97) | 1.11× (1.09–1.14) | 2.06× (1.99–2.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.53–0.56) | 2.70× (2.66–2.75) | 4.74× (4.66–4.83) | 3.19× (3.13–3.25) | 5.35× (5.27–5.42) | 2.40× (2.35–2.45) | 2.41× (2.35–2.47) | 0.93× (0.91–0.95) | 1.72× (1.68–1.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.53× (0.52–0.54) | 2.87× (2.82–2.93) | 4.71× (4.61–4.82) | 3.22× (3.15–3.30) | 5.51× (5.38–5.65) | 2.40× (2.36–2.45) | 2.41× (2.36–2.46) | 0.93× (0.92–0.95) | 1.72× (1.69–1.75) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.07× (3.01–3.12) | 3.55× (3.50–3.61) | 4.29× (4.22–4.36) | 4.84× (4.75–4.93) | 5.69× (5.57–5.81) | 3.30× (3.21–3.39) | 2.87× (2.82–2.92) | 2.32× (2.27–2.36) | 3.14× (3.09–3.19) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.28× (2.20–2.36) | 2.79× (2.61–2.97) | 3.22× (3.11–3.33) | 3.52× (3.38–3.65) | 4.00× (3.87–4.14) | 2.26× (2.15–2.37) | 1.96× (1.89–2.05) | 1.59× (1.53–1.65) | 2.15× (2.06–2.24) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.99× (1.86–2.13) | 1.78× (1.69–1.88) | 2.14× (2.04–2.24) | 2.16× (2.03–2.30) | 2.31× (2.18–2.44) | 1.15× (1.07–1.23) | 1.00× (0.94–1.05) | 0.80× (0.76–0.85) | 1.09× (1.03–1.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.48× (1.46–1.50) | 3.24× (3.20–3.29) | 2.90× (2.87–2.93) | 2.90× (2.88–2.93) | 3.29× (3.26–3.33) | 3.73× (3.68–3.77) | 3.66× (3.61–3.71) | 1.44× (1.42–1.46) | 1.57× (1.55–1.60) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.38× (1.37–1.39) | 3.01× (2.97–3.04) | 2.59× (2.56–2.63) | 3.34× (3.29–3.39) | 2.94× (2.90–2.98) | 3.27× (3.22–3.32) | 3.21× (3.17–3.26) | 1.26× (1.25–1.28) | 1.38× (1.36–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.55× (1.50–1.61) | 2.89× (2.82–2.96) | 2.43× (2.36–2.50) | 3.22× (3.08–3.35) | 3.06× (2.93–3.19) | 2.52× (2.46–2.58) | 2.47× (2.41–2.53) | 0.97× (0.94–1.00) | 1.06× (1.02–1.10) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.57–1.60) | 3.84× (3.81–3.87) | 3.18× (3.13–3.23) | 3.27× (3.22–3.33) | 3.72× (3.65–3.80) | 4.69× (4.63–4.76) | 4.91× (4.84–4.99) | 1.71× (1.69–1.74) | 1.89× (1.88–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.44× (1.42–1.47) | 3.52× (3.47–3.56) | 2.77× (2.74–2.81) | 3.87× (3.80–3.94) | 3.23× (3.19–3.28) | 4.01× (3.94–4.09) | 4.20× (4.13–4.27) | 1.46× (1.43–1.50) | 1.62× (1.59–1.65) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.69× (1.66–1.72) | 3.21× (3.17–3.25) | 2.40× (2.35–2.46) | 3.43× (3.35–3.51) | 3.12× (3.08–3.16) | 2.94× (2.89–2.98) | 3.07× (3.04–3.11) | 1.07× (1.06–1.09) | 1.19× (1.17–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.77–0.81) | 3.01× (2.94–3.08) | 4.01× (3.94–4.09) | 3.38× (3.31–3.44) | 7.35× (7.20–7.51) | 2.54× (2.51–2.57) | 2.57× (2.53–2.60) | 1.16× (1.14–1.18) | 1.79× (1.75–1.84) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.19× (2.16–2.22) | 3.77× (3.71–3.83) | 2.60× (2.56–2.65) | 5.48× (5.37–5.60) | 1.90× (1.85–1.94) | 1.92× (1.87–1.96) | 0.86× (0.84–0.88) | 1.34× (1.31–1.36) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.52–0.55) | 2.37× (2.32–2.43) | 3.80× (3.71–3.90) | 2.66× (2.60–2.72) | 5.58× (5.45–5.71) | 1.93× (1.90–1.97) | 1.95× (1.91–1.99) | 0.88× (0.86–0.90) | 1.36× (1.32–1.41) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.19× (2.17–2.21) | 4.78× (4.73–4.83) | 5.21× (5.13–5.28) | 5.58× (5.49–5.68) | 5.77× (5.68–5.87) | 5.68× (5.61–5.76) | 5.40× (5.32–5.48) | 1.90× (1.87–1.92) | 2.12× (2.09–2.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.62× (1.59–1.65) | 3.46× (3.39–3.54) | 3.87× (3.79–3.96) | 4.49× (4.37–4.60) | 4.14× (4.06–4.22) | 3.93× (3.85–4.01) | 3.73× (3.66–3.81) | 1.31× (1.29–1.33) | 1.47× (1.43–1.50) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.61× (1.57–1.65) | 2.69× (2.65–2.74) | 3.09× (2.93–3.26) | 3.37× (3.30–3.45) | 3.19× (3.11–3.27) | 2.46× (2.41–2.50) | 2.33× (2.28–2.38) | 0.82× (0.80–0.84) | 0.92× (0.90–0.93) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.31–0.32) | 0.35× (0.34–0.37) | 1.01× (1.01–1.01) | 0.83× (0.82–0.84) | 11.43× (11.41–11.46) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.49× (0.43–0.57) | 0.71× (0.68–0.73) | 0.60× (0.59–0.62) | 5.68× (5.53–5.83) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.36× (0.34–0.38) | 0.51× (0.44–0.60) | 0.65× (0.61–0.69) | 0.57× (0.54–0.59) | 3.77× (3.58–3.98) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.87) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.18× (0.17–0.19) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.94× (1.93–1.95) | 0.92× (0.92–0.92) | 4.81× (4.80–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.87× (0.86–0.89) | 10.51× (10.46–10.56) | 0.87× (0.86–0.87) | 0.90× (0.89–0.91) | 0.97× (0.96–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.68× (0.65–0.71) | 0.70× (0.65–0.76) | 1.59× (1.52–1.67) | 0.80× (0.76–0.84) | 5.78× (5.51–6.06) | 0.47× (0.45–0.50) | 0.49× (0.47–0.52) | 0.53× (0.51–0.56) | 0.26× (0.25–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.70) | 0.72× (0.69–0.76) | 1.20× (1.16–1.24) | 0.75× (0.71–0.78) | 3.51× (3.38–3.63) | 0.28× (0.27–0.29) | 0.29× (0.28–0.30) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.13–5.16) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.49–0.52) | 0.40× (0.38–0.43) | 0.91× (0.89–0.93) | 0.73× (0.72–0.75) | 3.14× (3.07–3.21) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.62–0.65) | 0.45× (0.44–0.45) | 0.86× (0.84–0.87) | 0.79× (0.77–0.81) | 2.49× (2.46–2.52) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.19× (5.17–5.20) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.48) | 0.36× (0.33–0.38) | 0.83× (0.80–0.85) | 0.69× (0.66–0.73) | 2.84× (2.75–2.93) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.46× (0.44–0.49) | 0.79× (0.78–0.80) | 0.80× (0.78–0.82) | 2.27× (2.24–2.30) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.27× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.91–0.93) | 6.41× (6.39–6.44) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.89× (0.89–0.90) | 6.13× (6.12–6.14) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.74× (0.73–0.74) | 7.04× (7.01–7.07) | 0.43× (0.42–0.43) | 0.46× (0.45–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.50) | 0.44× (0.40–0.48) | 1.08× (1.05–1.12) | 0.73× (0.71–0.75) | 3.59× (3.48–3.70) | 0.22× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 58 MB | 0.48× (0.46–0.50) | 0.45× (0.41–0.49) | 0.88× (0.85–0.90) | 0.72× (0.70–0.74) | 2.24× (2.18–2.30) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.20–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 649 | 1.55 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,144 | 1.70 | 1.10× (1.08–1.13) | 86% | 1.04× (1.02–1.06) | 1.05× (1.02–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,367 | 2.67 | 1.74× (1.68–1.81) | 52% | 1.26× (1.21–1.32) | 1.76× (1.67–1.85) |

**Best:** mibz2 at 4 threads (1,367 MB/s); lbzip2 at 4 threads (272 MB/s); pbz2 at 4 threads (426 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.81, mibz2 4t 1.01, lbzip2 1t 0.07, lbzip2 2t 0.26, lbzip2 4t 0.42, pbz2 1t 0.00, pbz2 2t 0.48, pbz2 4t 0.50. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 14%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.43 | 0.01 | 0.08 | 0.153 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3923 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 41.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.69 | 10.1% |
| MTF + RLE2 | 1.47 | 21.6% |
| T-vector build | 1.36 | 20.0% |
| walk (the one each build uses) | 2.95 | 43.3% |
| of which: segment assembly | 0.12 | 1.8% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.26 | 3.8% |
| **total** | 6.80 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.335 | 0.799 | (in its total) | 2.38× (2.37–2.40) |  |
| walk | 0.702 | 1.776 | (in its total) | 2.53× (2.50–2.57) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.032 | 0.034 | (in its total) | 1.06× (1.02–1.10) |  |
| inverse BWT, total | 1.071 | 2.610 | 1.460 | 2.44× (2.42–2.47) | 1.36× (1.35–1.38) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m57s ± 5m50s |
| 4 threads | 22m46s ± 3m20s |
| 4 threads, the sample's overlap gap as a fixed cost | 15m54s ± 2m20s |
| the scanner alone (its serial part) | 6m07s ± 26.3s |
| the workers alone, over 4 | 15m54s ± 2m20s |

At 4 threads the workers bound it. Per byte: the scanner 3.5 ns a byte of bz2, the workers 2.08 ns a byte of output at 4 threads (CPU, summed over them), 1.34 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 3923.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

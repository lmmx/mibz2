# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4038/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`fbc9590`](<https://github.com/lmmx/mibz2/commit/fbc959009975b558292b758d7c287ce168fe9512>) (2026-12-24).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51658190530>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.209 s | 1,002 | 4.3 | 4.30× (4.16–4.44) | 10.68× (10.32–11.04) | 11.22× (10.80–11.65) | 12.81× (12.40–13.24) | 11.24× (10.87–11.63) | 11.59× (11.26–11.94) | 11.10× (10.70–11.51) | 3.29× (3.19–3.41) | 3.77× (3.66–3.88) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.121 s | 1,738 | 4.5 | 4.61× (4.42–4.80) | 10.11× (9.72–10.52) | 12.06× (11.49–12.66) | 11.92× (11.40–12.45) | 10.53× (10.18–10.89) | 20.47× (19.60–21.38) | 19.59× (18.88–20.33) | 5.82× (5.58–6.06) | 6.66× (6.34–6.98) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.089 s | 2,347 | 5.9 | 5.16× (4.95–5.39) | 8.16× (7.89–8.44) | 10.55× (10.14–10.99) | 9.61× (9.41–9.82) | 9.47× (9.22–9.72) | 27.07× (26.29–27.87) | 25.91× (25.40–26.43) | 7.69× (7.51–7.88) | 8.80× (8.59–9.02) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,527 | 3.2 | 0.64× (0.62–0.65) | 3.87× (3.82–3.92) | 5.26× (5.02–5.52) | 4.15× (4.11–4.20) | 7.37× (7.24–7.49) | 3.21× (2.97–3.46) | 3.09× (3.05–3.13) | 1.14× (1.12–1.16) | 2.33× (2.30–2.36) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,299 | 3.8 | 0.49× (0.47–0.51) | 2.91× (2.65–3.20) | 5.48× (5.21–5.77) | 3.50× (3.38–3.62) | 6.06× (5.82–6.30) | 2.69× (2.46–2.94) | 2.59× (2.47–2.71) | 0.95× (0.92–0.99) | 1.95× (1.87–2.03) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,212 | 4.0 | 0.47× (0.46–0.48) | 2.77× (2.53–3.03) | 5.26× (4.98–5.55) | 3.35× (3.26–3.44) | 5.77× (5.59–5.96) | 2.55× (2.34–2.78) | 2.46× (2.40–2.51) | 0.90× (0.88–0.93) | 1.85× (1.81–1.89) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,143 | 4.1 | 3.35× (3.28–3.41) | 4.16× (4.06–4.25) | 4.81× (4.70–4.93) | 5.15× (5.05–5.26) | 6.10× (5.92–6.28) | 3.42× (3.30–3.54) | 2.88× (2.82–2.95) | 2.40× (2.35–2.46) | 3.55× (3.47–3.63) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.014 s | 1,400 | 6.0 | 2.11× (1.86–2.38) | 3.01× (2.50–3.62) | 4.01× (3.62–4.45) | 3.57× (3.08–4.14) | 5.24× (4.61–5.95) | 3.86× (3.37–4.42) | 3.25× (2.87–3.68) | 2.71× (2.38–3.08) | 4.00× (3.52–4.56) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.017 s | 1,146 | 11.6 | 1.75× (1.63–1.87) | 1.84× (1.72–1.96) | 2.82× (2.53–3.13) | 2.11× (1.93–2.31) | 4.23× (4.00–4.49) | 3.40× (3.22–3.59) | 2.86× (2.70–3.04) | 2.39× (2.24–2.55) | 3.53× (3.31–3.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.076 s | 105 | 41.3 | 1.53× (1.51–1.54) | 3.45× (3.37–3.53) | 3.07× (3.00–3.14) | 3.06× (2.99–3.14) | 3.43× (3.33–3.52) | 3.88× (3.80–3.96) | 3.90× (3.82–3.99) | 1.50× (1.40–1.61) | 1.68× (1.63–1.73) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.048 s | 168 | 47.6 | 1.39× (1.22–1.58) | 3.20× (2.70–3.78) | 2.82× (2.48–3.21) | 3.51× (3.05–4.05) | 3.35× (2.89–3.89) | 5.97× (5.28–6.75) | 6.01× (5.28–6.83) | 2.31× (1.98–2.69) | 2.58× (2.27–2.94) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.038 s | 208 | 63.6 | 1.50× (1.46–1.55) | 2.93× (2.79–3.09) | 2.90× (2.73–3.07) | 3.39× (3.18–3.62) | 3.74× (3.59–3.89) | 7.86× (7.65–8.07) | 7.90× (7.70–8.11) | 3.04× (2.80–3.30) | 3.40× (3.25–3.56) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.085 s | 113 | 38.1 | 1.61× (1.58–1.65) | 3.96× (3.88–4.04) | 3.31× (3.25–3.37) | 3.34× (3.25–3.43) | 3.76× (3.69–3.83) | 4.76× (4.68–4.85) | 5.13× (5.00–5.26) | 1.69× (1.65–1.72) | 1.92× (1.88–1.97) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.051 s | 189 | 42.9 | 1.54× (1.49–1.58) | 3.65× (3.53–3.77) | 3.16× (3.05–3.26) | 4.21× (4.08–4.35) | 3.70× (3.60–3.79) | 7.86× (7.61–8.12) | 8.46× (8.17–8.76) | 2.78× (2.71–2.86) | 3.18× (3.06–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.042 s | 231 | 58.2 | 1.61× (1.59–1.63) | 3.02× (2.91–3.13) | 2.98× (2.84–3.13) | 3.86× (3.78–3.94) | 3.72× (3.54–3.91) | 9.53× (9.30–9.75) | 10.25× (10.01–10.49) | 3.37× (3.31–3.44) | 3.85× (3.72–3.98) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,212 | 4.2 | 0.75× (0.73–0.77) | 3.74× (3.68–3.80) | 5.13× (5.04–5.23) | 3.98× (3.57–4.44) | 8.60× (8.46–8.74) | 2.80× (2.77–2.83) | 2.79× (2.75–2.83) | 1.19× (1.17–1.21) | 2.50× (2.46–2.54) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 922 | 5.7 | 0.49× (0.47–0.51) | 2.88× (2.79–2.97) | 5.21× (4.58–5.92) | 2.95× (2.90–3.01) | 6.61× (6.49–6.73) | 2.15× (2.09–2.21) | 2.14× (2.09–2.20) | 0.91× (0.89–0.93) | 1.92× (1.86–1.98) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 889 | 5.7 | 0.47× (0.46–0.48) | 2.81× (2.59–3.04) | 4.72× (4.51–4.95) | 2.83× (2.74–2.93) | 6.21× (6.01–6.41) | 2.03× (1.97–2.08) | 2.02× (1.95–2.09) | 0.86× (0.84–0.89) | 1.81× (1.76–1.86) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.038 s | 420 | 10.6 | 2.34× (2.29–2.39) | 5.10× (4.99–5.20) | 5.70× (5.53–5.88) | 5.96× (5.87–6.04) | 6.14× (6.01–6.28) | 5.97× (5.88–6.06) | 5.71× (5.61–5.82) | 1.93× (1.90–1.97) | 2.41× (2.37–2.45) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.031 s | 506 | 15.8 | 1.61× (1.27–2.04) | 3.18× (2.61–3.87) | 3.87× (3.23–4.63) | 4.25× (3.53–5.11) | 4.23× (3.44–5.19) | 6.45× (5.29–7.88) | 6.18× (5.07–7.54) | 2.09× (1.73–2.53) | 2.61× (2.14–3.18) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.028 s | 577 | 24.7 | 1.51× (1.44–1.59) | 2.66× (2.52–2.81) | 3.72× (3.35–4.13) | 3.65× (3.47–3.83) | 4.22× (4.06–4.38) | 7.88× (7.44–8.35) | 7.54× (7.08–8.04) | 2.55× (2.41–2.71) | 3.18× (2.99–3.39) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.27× (4.13–4.41) | 10.58× (10.23–10.94) | 11.11× (10.70–11.54) | 12.72× (12.31–13.14) | 11.16× (10.80–11.54) | 11.51× (11.17–11.85) | 11.01× (10.63–11.42) | 3.28× (3.17–3.39) | 3.73× (3.61–3.84) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.32× (4.24–4.41) | 10.55× (10.39–10.72) | 11.26× (10.96–11.56) | 12.84× (12.62–13.06) | 10.69× (10.52–10.85) | 11.14× (10.92–11.36) | 10.66× (10.49–10.83) | 3.17× (3.12–3.22) | 3.61× (3.53–3.69) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.25× (5.07–5.42) | 9.61× (9.13–10.11) | 10.78× (10.16–11.44) | 11.48× (11.19–11.77) | 9.83× (9.59–10.09) | 8.29× (8.11–8.48) | 7.94× (7.76–8.12) | 2.36× (2.31–2.42) | 2.69× (2.62–2.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.66–0.69) | 3.34× (3.26–3.42) | 4.35× (4.27–4.42) | 3.78× (3.73–3.84) | 6.62× (6.52–6.73) | 2.95× (2.74–3.18) | 2.84× (2.80–2.89) | 1.12× (1.10–1.14) | 2.06× (2.02–2.09) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.53× (0.51–0.56) | 2.59× (2.49–2.69) | 4.61× (4.43–4.79) | 3.13× (3.03–3.24) | 5.32× (5.12–5.53) | 2.41× (2.20–2.63) | 2.32× (2.22–2.42) | 0.91× (0.88–0.95) | 1.68× (1.61–1.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.50× (0.49–0.51) | 2.70× (2.62–2.77) | 4.50× (4.37–4.64) | 3.07× (2.99–3.15) | 5.18× (5.02–5.34) | 2.34× (2.15–2.55) | 2.26× (2.20–2.31) | 0.89× (0.87–0.91) | 1.63× (1.59–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.13× (3.08–3.19) | 3.51× (3.44–3.59) | 4.22× (4.15–4.30) | 4.78× (4.68–4.87) | 5.63× (5.47–5.80) | 3.20× (3.10–3.31) | 2.71× (2.65–2.77) | 2.28× (2.23–2.33) | 3.09× (3.04–3.15) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.32× (2.26–2.38) | 2.73× (2.48–3.01) | 3.17× (3.09–3.26) | 3.51× (3.41–3.61) | 3.92× (3.80–4.05) | 2.18× (2.07–2.29) | 1.84× (1.77–1.92) | 1.55× (1.50–1.60) | 2.10× (2.03–2.18) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.02× (1.94–2.09) | 1.78× (1.68–1.87) | 2.14× (2.05–2.23) | 2.10× (2.01–2.19) | 2.32× (2.20–2.44) | 1.12× (1.06–1.18) | 0.94× (0.90–0.99) | 0.79× (0.76–0.83) | 1.08× (1.03–1.13) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.50–1.53) | 3.33× (3.25–3.41) | 2.98× (2.92–3.04) | 3.02× (2.95–3.10) | 3.37× (3.29–3.46) | 3.82× (3.74–3.90) | 3.84× (3.76–3.92) | 1.49× (1.39–1.60) | 1.58× (1.55–1.62) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.34× (1.18–1.52) | 2.88× (2.53–3.29) | 2.50× (2.20–2.84) | 3.28× (2.87–3.75) | 2.90× (2.50–3.36) | 3.20× (2.83–3.61) | 3.22× (2.83–3.66) | 1.25× (1.07–1.45) | 1.33× (1.16–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.55× (1.49–1.61) | 2.94× (2.75–3.13) | 2.44× (2.34–2.55) | 3.21× (3.05–3.38) | 3.00× (2.87–3.15) | 2.53× (2.46–2.60) | 2.54× (2.47–2.61) | 0.99× (0.92–1.06) | 1.05× (1.01–1.08) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.57–1.64) | 3.84× (3.77–3.91) | 3.19× (3.14–3.24) | 3.29× (3.21–3.38) | 3.70× (3.64–3.77) | 4.69× (4.61–4.77) | 5.05× (4.91–5.19) | 1.67× (1.64–1.71) | 1.86× (1.83–1.89) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.48–1.52) | 3.52× (3.45–3.58) | 2.81× (2.73–2.89) | 3.87× (3.77–3.97) | 3.22× (3.16–3.29) | 4.10× (4.00–4.20) | 4.41× (4.28–4.54) | 1.46× (1.43–1.49) | 1.63× (1.59–1.66) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.71× (1.64–1.78) | 3.23× (3.14–3.33) | 2.52× (2.40–2.64) | 3.48× (3.35–3.63) | 3.19× (3.03–3.35) | 3.01× (2.93–3.09) | 3.24× (3.14–3.34) | 1.07× (1.05–1.10) | 1.19× (1.16–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.77–0.81) | 2.95× (2.88–3.03) | 3.93× (3.86–4.01) | 3.48× (3.09–3.92) | 7.27× (7.16–7.38) | 2.48× (2.46–2.51) | 2.48× (2.45–2.50) | 1.16× (1.14–1.17) | 1.75× (1.72–1.79) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.53–0.56) | 2.17× (2.10–2.23) | 3.99× (3.54–4.50) | 2.58× (2.54–2.62) | 5.50× (5.40–5.59) | 1.86× (1.82–1.91) | 1.86× (1.82–1.91) | 0.87× (0.85–0.89) | 1.32× (1.28–1.35) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.52) | 2.38× (2.11–2.68) | 3.77× (3.54–4.02) | 2.57× (2.50–2.65) | 5.37× (5.21–5.53) | 1.83× (1.79–1.88) | 1.83× (1.77–1.89) | 0.85× (0.83–0.88) | 1.29× (1.24–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.24–2.33) | 4.84× (4.76–4.92) | 5.39× (5.22–5.56) | 5.74× (5.66–5.83) | 5.92× (5.79–6.05) | 5.75× (5.67–5.84) | 5.51× (5.41–5.61) | 1.89× (1.86–1.92) | 2.15× (2.11–2.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.57× (1.39–1.77) | 3.27× (2.91–3.68) | 3.62× (3.19–4.10) | 4.20× (3.72–4.74) | 3.83× (3.35–4.38) | 3.66× (3.22–4.16) | 3.51× (3.08–3.99) | 1.21× (1.07–1.36) | 1.37× (1.21–1.54) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.69× (1.60–1.79) | 2.74× (2.64–2.84) | 3.19× (2.91–3.48) | 3.35× (3.22–3.48) | 3.32× (3.18–3.47) | 2.46× (2.39–2.54) | 2.36× (2.28–2.43) | 0.81× (0.78–0.84) | 0.92× (0.89–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.58× (0.56–0.60) | 1.68× (1.68–1.68) | 1.35× (1.34–1.37) | 19.02× (18.97–19.06) | 0.47× (0.47–0.48) | 0.50× (0.49–0.51) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 30 MB | 0.64× (0.64–0.65) | 0.97× (0.84–1.12) | 1.31× (1.29–1.32) | 1.11× (1.09–1.12) | 10.46× (10.35–10.56) | 0.26× (0.26–0.26) | 0.27× (0.27–0.28) | 0.41× (0.40–0.41) | 0.20× (0.20–0.20) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.82–0.85) | 1.40× (1.17–1.68) | 1.49× (1.47–1.50) | 1.28× (1.25–1.30) | 8.62× (8.52–8.72) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.81× (4.79–4.82) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.78× (4.76–4.80) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.76–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.56× (0.56–0.57) | 2.17× (2.16–2.18) | 0.86× (0.85–0.87) | 10.26× (10.22–10.30) | 0.86× (0.85–0.87) | 0.89× (0.87–0.90) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.66× (0.63–0.69) | 0.64× (0.59–0.68) | 1.53× (1.48–1.59) | 0.79× (0.75–0.82) | 5.58× (5.38–5.78) | 0.46× (0.45–0.48) | 0.48× (0.46–0.50) | 0.52× (0.50–0.54) | 0.25× (0.24–0.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.66× (0.63–0.68) | 0.68× (0.61–0.76) | 1.16× (1.10–1.22) | 0.72× (0.68–0.77) | 3.39× (3.23–3.56) | 0.27× (0.26–0.29) | 0.28× (0.27–0.30) | 0.30× (0.29–0.32) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.75–0.76) | 5.30× (5.29–5.32) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.57× (0.56–0.58) | 0.45× (0.42–0.47) | 1.00× (0.98–1.02) | 0.81× (0.78–0.83) | 3.46× (3.41–3.51) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.69–0.74) | 0.50× (0.49–0.51) | 0.95× (0.92–0.98) | 0.89× (0.85–0.94) | 2.79× (2.71–2.87) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.86) | 5.33× (5.32–5.35) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.41× (0.40–0.43) | 0.92× (0.91–0.93) | 0.79× (0.77–0.81) | 3.16× (3.12–3.20) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.32–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.68) | 0.50× (0.47–0.52) | 0.87× (0.85–0.88) | 0.88× (0.85–0.90) | 2.49× (2.44–2.54) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.26) | 1.27× (1.26–1.27) | 0.91× (0.91–0.91) | 6.35× (6.33–6.37) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.09) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.30) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.89–0.90) | 6.09× (6.07–6.12) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.88× (0.88–0.89) | 6.06× (6.03–6.08) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.51× (1.51–1.52) | 0.74× (0.74–0.74) | 7.03× (7.00–7.07) | 0.44× (0.43–0.44) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.52) | 0.49× (0.43–0.55) | 1.13× (1.06–1.20) | 0.78× (0.75–0.82) | 3.74× (3.56–3.93) | 0.23× (0.22–0.25) | 0.25× (0.23–0.26) | 0.37× (0.35–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.53) | 0.45× (0.42–0.48) | 0.95× (0.91–0.99) | 0.77× (0.74–0.81) | 2.39× (2.33–2.46) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 1,002 | 1.00 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,738 | 1.05 | 1.03× (0.99–1.08) | 88% | 1.03× (1.00–1.06) | 1.05× (1.02–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 2,347 | 1.40 | 1.39× (1.34–1.44) | 58% | 1.26× (1.20–1.32) | 1.70× (1.65–1.77) |

**Best:** mibz2 at 4 threads (2,347 MB/s); lbzip2 at 4 threads (292 MB/s); pbz2 at 4 threads (463 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.98, mibz2 4t 1.21, lbzip2 1t 0.08, lbzip2 2t 0.36, lbzip2 4t 0.44, pbz2 1t 0.00, pbz2 2t 0.46, pbz2 4t 0.54. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 18%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.20 | 0.01 | 0.06 | 0.089 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4238 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 38.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.67 | 9.9% |
| MTF + RLE2 | 1.49 | 21.9% |
| T-vector build | 1.32 | 19.5% |
| walk (the one each build uses) | 2.97 | 43.9% |
| of which: segment assembly | 0.12 | 1.7% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.26 | 3.8% |
| **total** | 6.78 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.310 | 0.742 | (in its total) | 2.41× (2.39–2.43) |  |
| walk | 0.670 | 1.679 | (in its total) | 2.53× (2.50–2.55) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.029 | 0.031 | (in its total) | 1.10× (1.05–1.15) |  |
| inverse BWT, total | 1.009 | 2.451 | 1.383 | 2.45× (2.43–2.47) | 1.36× (1.35–1.38) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 30m39s ± 3m48s |
| 4 threads | 13m07s ± 1m53s |
| 4 threads, the sample's overlap gap as a fixed cost | 6m59s ± 1m03s |
| the scanner alone (its serial part) | 4m39s ± 26.3s |
| the workers alone, over 4 | 6m59s ± 1m03s |

At 4 threads the workers bound it. Per byte: the scanner 2.7 ns a byte of bz2, the workers 0.92 ns a byte of output at 4 threads (CPU, summed over them), 0.85 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4238.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

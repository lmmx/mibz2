# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`78ce516`](<https://github.com/lmmx/mibz2/commit/78ce5166de80df8682400c6548d147f14c6f5b6b>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46371431516>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.464 s | 452 | 5.4 | 3.29× (3.26–3.32) | 7.53× (7.50–7.56) | 7.71× (7.67–7.74) | 8.40× (8.36–8.44) | 7.60× (7.54–7.67) | 8.25× (8.23–8.27) | 7.58× (7.56–7.61) | 2.46× (2.40–2.52) | 2.84× (2.82–2.85) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.274 s | 764 | 5.9 | 3.21× (3.10–3.32) | 6.79× (6.62–6.97) | 7.82× (7.51–8.14) | 7.68× (7.42–7.94) | 6.94× (6.68–7.22) | 14.05× (13.65–14.47) | 12.91× (12.51–13.32) | 4.18× (4.00–4.38) | 4.83× (4.68–4.99) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.216 s | 970 | 9.4 | 3.33× (3.28–3.38) | 5.16× (5.05–5.28) | 6.35× (6.23–6.47) | 5.84× (5.57–6.12) | 5.82× (5.71–5.94) | 17.64× (17.41–17.88) | 16.21× (15.98–16.45) | 5.25× (5.10–5.41) | 6.07× (5.97–6.17) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,108 | 2.5 | 0.69× (0.67–0.70) | 4.29× (4.05–4.54) | 5.06× (4.90–5.23) | 4.04× (3.98–4.11) | 6.99× (6.88–7.10) | 3.37× (3.32–3.43) | 3.02× (2.97–3.07) | 1.16× (1.14–1.17) | 1.71× (1.68–1.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 939 | 3.0 | 0.55× (0.54–0.56) | 2.88× (2.84–2.92) | 5.77× (5.64–5.91) | 3.44× (3.39–3.49) | 5.89× (5.80–5.97) | 2.84× (2.80–2.89) | 2.54× (2.51–2.58) | 0.98× (0.96–1.00) | 1.44× (1.42–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 922 | 3.0 | 0.55× (0.54–0.55) | 2.86× (2.82–2.89) | 5.75× (5.62–5.88) | 3.39× (3.35–3.44) | 5.88× (5.81–5.96) | 2.81× (2.77–2.85) | 2.51× (2.48–2.55) | 0.96× (0.95–0.98) | 1.42× (1.41–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 649 | 4.0 | 2.92× (2.90–2.95) | 3.36× (3.33–3.39) | 4.34× (4.25–4.44) | 4.25× (4.21–4.29) | 4.64× (4.60–4.69) | 2.85× (2.82–2.88) | 2.35× (2.33–2.37) | 2.27× (2.25–2.29) | 3.34× (3.31–3.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 924 | 5.3 | 2.34× (2.24–2.44) | 3.01× (2.77–3.28) | 4.31× (4.02–4.62) | 3.66× (3.29–4.08) | 5.06× (4.87–5.25) | 4.04× (3.89–4.19) | 3.34× (3.21–3.47) | 3.22× (3.10–3.35) | 4.74× (4.56–4.93) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 838 | 10.1 | 2.04× (1.96–2.13) | 2.16× (1.99–2.35) | 3.14× (3.01–3.26) | 2.43× (2.29–2.57) | 4.30× (4.14–4.47) | 3.72× (3.59–3.85) | 3.07× (2.96–3.19) | 2.97× (2.87–3.07) | 4.36× (4.21–4.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 67 | 37.0 | 1.51× (1.50–1.52) | 2.99× (2.97–3.01) | 2.70× (2.65–2.75) | 2.72× (2.71–2.73) | 3.14× (3.12–3.17) | 3.47× (3.45–3.50) | 3.42× (3.40–3.44) | 1.36× (1.35–1.37) | 1.55× (1.53–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.071 s | 112 | 40.8 | 1.53× (1.37–1.71) | 2.96× (2.77–3.16) | 2.67× (2.61–2.74) | 3.57× (3.35–3.81) | 3.30× (3.23–3.38) | 5.75× (5.62–5.89) | 5.66× (5.54–5.79) | 2.24× (2.19–2.30) | 2.56× (2.50–2.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 55.1 | 1.58× (1.55–1.60) | 2.56× (2.45–2.67) | 2.44× (2.37–2.51) | 3.03× (2.97–3.09) | 3.34× (3.28–3.41) | 7.08× (6.98–7.20) | 6.97× (6.85–7.09) | 2.76× (2.71–2.81) | 3.15× (3.09–3.22) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.132 s | 73 | 34.1 | 1.63× (1.62–1.65) | 3.35× (3.31–3.38) | 2.84× (2.79–2.89) | 2.89× (2.86–2.92) | 3.37× (3.32–3.42) | 3.99× (3.95–4.03) | 4.21× (4.17–4.24) | 1.57× (1.55–1.59) | 1.87× (1.86–1.89) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.081 s | 119 | 38.9 | 1.56× (1.33–1.82) | 3.02× (2.85–3.19) | 2.55× (2.31–2.81) | 3.46× (3.14–3.82) | 3.15× (2.84–3.48) | 6.12× (5.57–6.73) | 6.46× (5.85–7.13) | 2.41× (2.17–2.68) | 2.88× (2.59–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 145 | 53.9 | 1.66× (1.63–1.69) | 2.71× (2.61–2.82) | 2.69× (2.59–2.80) | 3.47× (3.41–3.52) | 3.30× (3.23–3.38) | 7.98× (7.89–8.07) | 8.42× (8.28–8.56) | 3.14× (3.07–3.22) | 3.75× (3.67–3.83) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 873 | 3.3 | 0.80× (0.79–0.80) | 3.68× (3.50–3.86) | 5.26× (5.19–5.33) | 3.72× (3.68–3.76) | 8.18× (8.05–8.30) | 3.02× (2.98–3.06) | 2.77× (2.73–2.80) | 1.19× (1.17–1.22) | 1.81× (1.79–1.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 685 | 4.3 | 0.55× (0.54–0.56) | 2.82× (2.78–2.86) | 4.90× (4.76–5.03) | 2.94× (2.91–2.98) | 6.37× (6.29–6.46) | 2.36× (2.32–2.39) | 2.16× (2.13–2.19) | 0.93× (0.91–0.95) | 1.42× (1.39–1.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 671 | 4.2 | 0.55× (0.54–0.55) | 2.78× (2.77–2.80) | 4.77× (4.73–4.80) | 2.90× (2.87–2.92) | 6.30× (6.23–6.37) | 2.32× (2.30–2.34) | 2.13× (2.11–2.15) | 0.92× (0.90–0.93) | 1.39× (1.38–1.40) | yes |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 271 | 9.3 | 2.55× (2.54–2.57) | 5.00× (4.95–5.05) | 5.47× (5.42–5.53) | 5.55× (5.50–5.60) | 5.67× (5.60–5.74) | 6.24× (6.18–6.31) | 5.64× (5.59–5.69) | 1.94× (1.92–1.95) | 2.41× (2.38–2.43) | yes |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 2 | 0.047 s | 341 | 13.1 | 1.74× (1.59–1.90) | 3.39× (3.08–3.72) | 4.07× (3.71–4.47) | 4.24× (3.80–4.72) | 4.35× (3.95–4.79) | 7.51× (6.79–8.32) | 6.79× (6.13–7.52) | 2.33× (2.11–2.59) | 2.90× (2.62–3.21) | yes |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 4 | 0.043 s | 371 | 21.0 | 1.66× (1.59–1.73) | 2.62× (2.44–2.81) | 3.51× (3.34–3.69) | 3.52× (3.40–3.65) | 3.86× (3.72–4.00) | 8.58× (8.37–8.80) | 7.75× (7.56–7.95) | 2.66× (2.60–2.73) | 3.31× (3.23–3.39) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.28× (3.25–3.31) | 7.49× (7.46–7.52) | 7.67× (7.64–7.71) | 8.37× (8.33–8.41) | 7.57× (7.51–7.63) | 8.22× (8.20–8.24) | 7.55× (7.53–7.58) | 2.45× (2.39–2.51) | 2.82× (2.80–2.84) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.16× (3.12–3.20) | 7.04× (6.94–7.14) | 7.44× (7.37–7.52) | 8.15× (8.05–8.24) | 7.02× (6.92–7.12) | 7.53× (7.50–7.57) | 6.92× (6.88–6.96) | 2.25× (2.20–2.30) | 2.58× (2.56–2.61) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.18× (3.13–3.23) | 5.40× (5.25–5.56) | 5.77× (5.64–5.91) | 6.06× (5.94–6.18) | 5.38× (5.31–5.45) | 4.76× (4.71–4.82) | 4.38× (4.32–4.44) | 1.42× (1.39–1.45) | 1.63× (1.61–1.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.73) | 3.66× (3.60–3.73) | 4.54× (4.46–4.62) | 3.73× (3.67–3.79) | 6.39× (6.29–6.49) | 3.13× (3.08–3.18) | 2.81× (2.77–2.86) | 1.14× (1.13–1.15) | 1.19× (1.16–1.23) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.91× (2.87–2.94) | 5.12× (5.06–5.18) | 3.15× (3.10–3.19) | 5.29× (5.22–5.36) | 2.59× (2.56–2.62) | 2.33× (2.30–2.36) | 0.94× (0.93–0.96) | 0.99× (0.95–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.22× (3.18–3.26) | 5.13× (5.09–5.16) | 3.15× (3.11–3.18) | 5.34× (5.29–5.40) | 2.60× (2.57–2.63) | 2.33× (2.31–2.36) | 0.95× (0.93–0.96) | 0.99× (0.96–1.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.80× (2.78–2.83) | 3.08× (3.05–3.11) | 3.91× (3.81–4.01) | 4.05× (4.01–4.10) | 4.42× (4.38–4.47) | 2.74× (2.70–2.77) | 2.27× (2.25–2.29) | 2.20× (2.18–2.22) | 3.01× (2.97–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.32–2.38) | 2.65× (2.61–2.69) | 3.22× (3.18–3.26) | 3.30× (3.24–3.35) | 3.55× (3.49–3.60) | 2.10× (2.06–2.14) | 1.74× (1.71–1.78) | 1.69× (1.66–1.72) | 2.31× (2.28–2.35) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.08–2.31) | 1.85× (1.76–1.95) | 2.34× (2.22–2.46) | 2.19× (2.11–2.27) | 2.28× (2.18–2.38) | 1.10× (1.05–1.15) | 0.91× (0.87–0.95) | 0.88× (0.84–0.92) | 1.21× (1.15–1.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.49–1.51) | 2.91× (2.89–2.93) | 2.63× (2.59–2.67) | 2.69× (2.68–2.71) | 3.11× (3.09–3.13) | 3.43× (3.41–3.46) | 3.38× (3.36–3.40) | 1.35× (1.34–1.36) | 1.51× (1.50–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.42–1.46) | 2.77× (2.73–2.81) | 2.44× (2.40–2.49) | 3.28× (3.20–3.36) | 2.87× (2.83–2.92) | 3.11× (3.06–3.15) | 3.06× (3.01–3.10) | 1.22× (1.20–1.24) | 1.36× (1.34–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.71× (1.68–1.73) | 2.55× (2.48–2.62) | 2.13× (2.08–2.18) | 2.92× (2.89–2.95) | 2.77× (2.73–2.81) | 2.31× (2.28–2.34) | 2.27× (2.25–2.30) | 0.91× (0.90–0.92) | 1.01× (1.00–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.62× (1.61–1.64) | 3.27× (3.24–3.31) | 2.77× (2.72–2.82) | 2.86× (2.83–2.89) | 3.34× (3.29–3.38) | 3.94× (3.90–3.99) | 4.16× (4.12–4.19) | 1.56× (1.54–1.58) | 1.83× (1.81–1.85) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.50–1.54) | 3.05× (3.02–3.08) | 2.54× (2.51–2.57) | 3.52× (3.47–3.57) | 3.01× (2.98–3.04) | 3.48× (3.44–3.52) | 3.67× (3.64–3.70) | 1.38× (1.36–1.40) | 1.61× (1.59–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.79× (1.75–1.84) | 2.81× (2.76–2.86) | 2.18× (2.15–2.22) | 3.12× (3.07–3.17) | 2.86× (2.83–2.90) | 2.50× (2.48–2.52) | 2.63× (2.60–2.67) | 0.99× (0.97–1.01) | 1.16× (1.14–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.82–0.83) | 3.19× (3.15–3.22) | 4.13× (4.06–4.21) | 3.31× (3.28–3.34) | 7.09× (7.01–7.18) | 2.71× (2.68–2.74) | 2.50× (2.47–2.53) | 1.16× (1.14–1.18) | 1.16× (1.11–1.21) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.59–0.60) | 2.39× (2.36–2.42) | 4.09× (4.05–4.12) | 2.64× (2.61–2.67) | 5.47× (5.40–5.54) | 2.08× (2.05–2.11) | 1.92× (1.90–1.94) | 0.89× (0.88–0.91) | 0.89× (0.86–0.93) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.58) | 2.60× (2.58–2.61) | 4.09× (4.03–4.15) | 2.65× (2.62–2.67) | 5.49× (5.41–5.56) | 2.08× (2.06–2.10) | 1.92× (1.90–1.94) | 0.89× (0.88–0.90) | 0.89× (0.86–0.92) |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 1 | 2.50× (2.48–2.52) | 4.81× (4.77–4.86) | 5.26× (5.22–5.30) | 5.40× (5.35–5.45) | 5.51× (5.45–5.58) | 6.07× (6.00–6.13) | 5.49× (5.44–5.54) | 1.91× (1.89–1.92) | 2.31× (2.29–2.33) |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 2 | 1.90× (1.86–1.94) | 3.59× (3.53–3.65) | 3.93× (3.87–3.99) | 4.38× (4.31–4.44) | 4.05× (3.99–4.11) | 4.31× (4.25–4.38) | 3.90× (3.84–3.96) | 1.36× (1.34–1.38) | 1.64× (1.61–1.67) |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 4 | 1.89× (1.83–1.95) | 2.82× (2.76–2.88) | 3.13× (3.02–3.23) | 3.30× (3.22–3.38) | 3.14× (3.06–3.22) | 2.71× (2.67–2.75) | 2.45× (2.42–2.49) | 0.85× (0.84–0.86) | 1.03× (1.01–1.05) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.32× (0.31–0.33) | 1.01× (1.01–1.02) | 0.82× (0.81–0.82) | 11.45× (11.43–11.47) | 0.27× (0.27–0.27) | 0.30× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.33–0.36) | 0.50× (0.42–0.59) | 0.71× (0.69–0.74) | 0.60× (0.58–0.62) | 5.71× (5.51–5.92) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 86 MB | 0.36× (0.34–0.37) | 0.67× (0.61–0.75) | 0.64× (0.61–0.66) | 0.57× (0.54–0.60) | 3.69× (3.53–3.86) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.21× (0.20–0.21) | 0.93× (0.92–0.93) | 0.92× (0.91–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.69–0.69) | 0.58× (0.58–0.59) | 2.24× (2.23–2.25) | 0.88× (0.87–0.89) | 10.58× (10.54–10.62) | 0.86× (0.86–0.86) | 0.91× (0.90–0.91) | 0.98× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.68–0.73) | 0.72× (0.67–0.77) | 1.68× (1.64–1.73) | 0.84× (0.81–0.86) | 6.09× (5.93–6.26) | 0.49× (0.48–0.51) | 0.52× (0.51–0.54) | 0.56× (0.54–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.66–0.72) | 0.78× (0.73–0.83) | 1.24× (1.21–1.28) | 0.77× (0.74–0.80) | 3.65× (3.54–3.75) | 0.29× (0.28–0.29) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.13× (5.12–5.14) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.48–0.51) | 0.39× (0.36–0.42) | 0.88× (0.85–0.91) | 0.70× (0.66–0.73) | 3.03× (2.94–3.13) | 0.19× (0.18–0.19) | 0.20× (0.20–0.21) | 0.31× (0.30–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.66× (0.65–0.67) | 0.46× (0.45–0.47) | 0.89× (0.88–0.90) | 0.83× (0.81–0.86) | 2.59× (2.56–2.62) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.25–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.17× (5.17–5.18) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.45–0.48) | 0.35× (0.33–0.38) | 0.82× (0.79–0.85) | 0.70× (0.66–0.73) | 2.81× (2.72–2.91) | 0.17× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.49× (0.47–0.51) | 0.80× (0.79–0.81) | 0.79× (0.77–0.81) | 2.30× (2.27–2.33) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.25) | 1.29× (1.28–1.29) | 0.92× (0.92–0.92) | 6.42× (6.41–6.43) | 0.42× (0.42–0.42) | 0.45× (0.45–0.45) | 1.10× (1.10–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.28) | 0.24× (0.23–0.24) | 1.87× (1.86–1.87) | 0.89× (0.89–0.90) | 6.18× (6.16–6.20) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.06× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.86× (1.86–1.87) | 0.89× (0.89–0.90) | 6.17× (6.14–6.19) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.43× (0.43–0.43) | 1.54× (1.54–1.54) | 0.74× (0.73–0.74) | 7.11× (7.09–7.12) | 0.43× (0.43–0.43) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.51) | 0.47× (0.44–0.51) | 1.12× (1.09–1.15) | 0.78× (0.74–0.81) | 3.73× (3.63–3.83) | 0.22× (0.22–0.23) | 0.25× (0.24–0.25) | 0.36× (0.35–0.38) | 0.18× (0.17–0.18) |
| `text` (2.39 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.51–0.55) | 0.48× (0.45–0.52) | 0.97× (0.94–0.99) | 0.78× (0.76–0.81) | 2.47× (2.41–2.52) | 0.14× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 452 | 2.22 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 764 | 2.43 | 1.09× (1.09–1.10) | 85% | 1.03× (1.01–1.04) | 1.05× (1.04–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 970 | 3.86 | 1.73× (1.70–1.75) | 53% | 1.24× (1.22–1.27) | 1.67× (1.65–1.70) |

**Best:** mibz2 at 4 threads (970 MB/s); lbzip2 at 4 threads (190 MB/s); pbz2 at 4 threads (288 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 0.99, lbzip2 1t 0.09, lbzip2 2t 0.34, lbzip2 4t 0.56, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 9%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.66 | 0.02 | 0.07 | 0.216 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2445 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m02s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.54 | 8.3% |
| MTF + RLE2 | 1.20 | 18.5% |
| T-vector build | 1.16 | 17.9% |
| walk (the one each build uses) | 3.30 | 50.9% |
| of which: segment assembly | 0.12 | 1.9% |
| RLE1 | 0.10 | 1.5% |
| CRC | 0.19 | 3.0% |
| **total** | 6.49 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.484 | 1.346 | (in its total) | 2.78× (2.78–2.79) |  |
| walk | 1.276 | 2.700 | (in its total) | 2.11× (2.10–2.12) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.057 | (in its total) | 1.19× (1.17–1.21) |  |
| inverse BWT, total | 1.808 | 4.107 | 3.309 | 2.27× (2.26–2.28) | 1.83× (1.82–1.84) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h07m ± 8m16s |
| 4 threads | 31m36s ± 4m26s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m30s ± 3m20s |
| the scanner alone (its serial part) | 8m35s ± 19.7s |
| the workers alone, over 4 | 23m30s ± 3m20s |

At 4 threads the workers bound it. Per byte: the scanner 5.0 ns a byte of bz2, the workers 3.08 ns a byte of output at 4 threads (CPU, summed over them), 1.93 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,385,410 | 15,904,188 | \`34673e2f30e5649e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2445.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

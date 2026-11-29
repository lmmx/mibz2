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

The latest record: [`c1d7242`](<https://github.com/lmmx/mibz2/commit/c1d72426549e116b8c5225b0d79125d345ffe8b8>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46275874805>)

Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.520 s | 403 | 6.1 | 3.42× (3.35–3.49) | 7.45× (7.29–7.61) | 8.53× (8.36–8.70) | 8.66× (8.48–8.85) | 8.10× (7.91–8.30) | 8.99× (8.79–9.19) | 8.12× (7.91–8.34) | 2.48× (2.44–2.53) | 2.36× (2.33–2.38) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.290 s | 722 | 6.5 | 3.44× (3.26–3.62) | 7.04× (6.68–7.43) | 9.15× (8.80–9.51) | 8.19× (7.86–8.54) | 7.50× (7.28–7.73) | 15.99× (15.28–16.74) | 14.45× (13.77–15.17) | 4.42× (4.28–4.57) | 4.19× (4.02–4.37) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.249 s | 843 | 11.0 | 3.80× (3.74–3.86) | 5.84× (5.54–6.17) | 7.61× (7.29–7.94) | 6.60× (6.39–6.81) | 6.61× (6.36–6.87) | 18.84× (18.50–19.20) | 17.03× (16.51–17.56) | 5.21× (5.07–5.35) | 4.94× (4.83–5.05) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,039 | 2.6 | 0.72× (0.70–0.74) | 3.21× (3.15–3.27) | 5.78× (5.68–5.89) | 3.76× (3.69–3.83) | 6.92× (6.78–7.06) | 2.91× (2.86–2.97) | 2.85× (2.80–2.90) | 1.30× (1.26–1.35) | 1.09× (1.07–1.11) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 901 | 3.0 | 0.56× (0.53–0.59) | 2.73× (2.62–2.84) | 6.39× (6.14–6.65) | 3.24× (3.08–3.40) | 5.81× (5.55–6.07) | 2.47× (2.37–2.58) | 2.42× (2.32–2.52) | 1.11× (1.06–1.15) | 0.93× (0.89–0.97) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 917 | 2.9 | 0.59× (0.57–0.61) | 2.78× (2.71–2.85) | 6.47× (6.32–6.62) | 3.26× (3.18–3.35) | 6.02× (5.85–6.20) | 2.51× (2.44–2.58) | 2.46× (2.39–2.52) | 1.12× (1.09–1.17) | 0.94× (0.92–0.97) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.036 s | 544 | 4.7 | 3.19× (3.14–3.24) | 3.38× (3.33–3.44) | 4.67× (4.58–4.75) | 4.27× (4.20–4.34) | 4.92× (4.85–5.00) | 3.89× (3.83–3.95) | 3.04× (3.00–3.08) | 2.31× (2.26–2.36) | 2.30× (2.23–2.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 808 | 5.8 | 2.61× (2.42–2.81) | 2.86× (2.63–3.10) | 4.64× (4.32–4.98) | 3.52× (3.28–3.77) | 5.19× (4.89–5.49) | 5.69× (5.35–6.05) | 4.44× (4.19–4.71) | 3.38× (3.14–3.64) | 3.37× (3.11–3.64) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.025 s | 776 | 11.7 | 2.55× (2.47–2.64) | 2.09× (2.02–2.17) | 3.43× (3.30–3.57) | 2.52× (2.36–2.69) | 4.54× (4.42–4.67) | 5.57× (5.38–5.75) | 4.35× (4.20–4.50) | 3.31× (3.18–3.44) | 3.29× (3.12–3.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.136 s | 59 | 42.1 | 1.56× (1.55–1.58) | 3.02× (2.91–3.14) | 2.82× (2.72–2.92) | 2.80× (2.76–2.85) | 3.22× (3.04–3.40) | 3.67× (3.54–3.82) | 3.55× (3.49–3.61) | 1.51× (1.49–1.52) | 1.53× (1.51–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.079 s | 102 | 45.3 | 1.53× (1.49–1.57) | 2.91× (2.81–3.02) | 3.05× (2.93–3.18) | 3.66× (3.45–3.88) | 3.38× (3.30–3.47) | 6.32× (6.09–6.56) | 6.10× (5.95–6.26) | 2.59× (2.54–2.64) | 2.63× (2.58–2.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.065 s | 124 | 62.5 | 1.79× (1.75–1.83) | 2.96× (2.74–3.18) | 3.01× (2.77–3.26) | 3.49× (3.29–3.72) | 3.81× (3.67–3.96) | 7.72× (7.44–8.01) | 7.45× (7.33–7.58) | 3.16× (3.10–3.23) | 3.22× (3.14–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.155 s | 62 | 40.0 | 1.60× (1.58–1.61) | 3.37× (3.29–3.45) | 3.00× (2.92–3.08) | 3.03× (2.91–3.15) | 3.38× (3.31–3.45) | 4.31× (4.22–4.39) | 4.29× (4.23–4.36) | 1.70× (1.68–1.72) | 1.73× (1.71–1.75) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.089 s | 108 | 42.9 | 1.53× (1.50–1.56) | 3.14× (3.07–3.22) | 3.07× (2.93–3.21) | 3.98× (3.90–4.07) | 3.56× (3.49–3.63) | 7.59× (7.47–7.72) | 7.57× (7.47–7.67) | 2.99× (2.93–3.05) | 3.05× (3.00–3.11) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.074 s | 129 | 63.2 | 1.91× (1.85–1.98) | 2.96× (2.75–3.18) | 2.88× (2.69–3.08) | 3.79× (3.48–4.12) | 3.69× (3.42–3.97) | 8.84× (8.50–9.20) | 8.81× (8.52–9.12) | 3.48× (3.38–3.59) | 3.55× (3.44–3.67) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 826 | 3.5 | 0.83× (0.80–0.86) | 3.40× (3.34–3.47) | 5.78× (5.68–5.88) | 3.53× (3.46–3.60) | 8.32× (8.13–8.52) | 2.73× (2.67–2.79) | 2.70× (2.64–2.76) | 1.27× (1.23–1.31) | 1.72× (1.68–1.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 667 | 4.3 | 0.60× (0.58–0.63) | 2.77× (2.67–2.88) | 5.79× (5.51–6.09) | 2.89× (2.78–3.00) | 6.79× (6.53–7.07) | 2.21× (2.13–2.30) | 2.19× (2.11–2.26) | 1.03× (0.99–1.07) | 1.39× (1.34–1.45) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.016 s | 641 | 4.3 | 0.59× (0.57–0.61) | 2.63× (2.58–2.69) | 5.59× (5.33–5.85) | 2.75× (2.69–2.81) | 6.39× (6.23–6.56) | 2.11× (2.06–2.15) | 2.08× (2.03–2.13) | 0.98× (0.95–1.02) | 1.32× (1.30–1.35) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 0.074 s | 212 | 11.8 | 2.21× (2.18–2.25) | 4.19× (4.05–4.34) | 4.90× (4.75–5.05) | 4.93× (4.82–5.05) | 5.04× (4.89–5.19) | 5.32× (5.16–5.48) | 4.78× (4.70–4.86) | 1.67× (1.63–1.71) | 1.66× (1.61–1.71) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 0.049 s | 322 | 14.4 | 1.83× (1.59–2.11) | 3.32× (2.95–3.75) | 4.46× (4.01–4.97) | 4.62× (4.09–5.21) | 4.47× (4.06–4.92) | 7.72× (6.97–8.56) | 6.94× (6.29–7.66) | 2.43× (2.19–2.69) | 2.41× (2.18–2.68) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 0.042 s | 371 | 22.3 | 2.03× (1.98–2.08) | 3.00× (2.92–3.08) | 4.23× (3.97–4.51) | 4.46× (4.26–4.67) | 4.80× (4.62–4.98) | 9.35× (9.14–9.56) | 8.40× (8.19–8.63) | 2.94× (2.86–3.02) | 2.92× (2.83–3.01) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.41× (3.34–3.48) | 7.41× (7.26–7.57) | 8.49× (8.32–8.66) | 8.64× (8.45–8.82) | 8.07× (7.88–8.27) | 8.96× (8.76–9.16) | 8.10× (7.89–8.31) | 2.48× (2.43–2.53) | 2.34× (2.32–2.36) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.39× (3.30–3.49) | 7.27× (7.05–7.49) | 8.77× (8.47–9.07) | 8.61× (8.46–8.77) | 7.57× (7.42–7.74) | 8.49× (8.30–8.68) | 7.67× (7.46–7.89) | 2.35× (2.31–2.39) | 2.22× (2.20–2.24) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.67× (3.59–3.74) | 6.01× (5.69–6.35) | 7.19× (6.80–7.60) | 6.81× (6.60–7.03) | 6.21× (5.94–6.48) | 4.97× (4.86–5.08) | 4.49× (4.35–4.64) | 1.38× (1.34–1.41) | 1.30× (1.28–1.32) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.75× (0.73–0.77) | 2.94× (2.88–2.99) | 5.28× (5.19–5.37) | 3.52× (3.46–3.58) | 6.40× (6.29–6.53) | 2.75× (2.70–2.80) | 2.69× (2.64–2.74) | 1.28× (1.24–1.32) | 1.04× (1.02–1.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.56–0.62) | 2.47× (2.37–2.56) | 5.62× (5.41–5.85) | 2.98× (2.84–3.12) | 5.27× (5.05–5.50) | 2.28× (2.19–2.37) | 2.23× (2.15–2.32) | 1.06× (1.02–1.10) | 0.87× (0.83–0.90) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.61× (0.59–0.63) | 2.90× (2.80–3.00) | 5.80× (5.68–5.93) | 3.07× (2.99–3.14) | 5.54× (5.39–5.70) | 2.36× (2.30–2.43) | 2.31× (2.26–2.37) | 1.10× (1.06–1.14) | 0.90× (0.88–0.92) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.08× (3.03–3.12) | 3.05× (3.01–3.10) | 4.31× (4.27–4.36) | 4.10× (4.03–4.17) | 4.73× (4.66–4.79) | 3.75× (3.70–3.80) | 2.93× (2.90–2.97) | 2.24× (2.19–2.30) | 2.15× (2.12–2.17) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.76× (2.65–2.87) | 2.70× (2.65–2.76) | 3.90× (3.77–4.04) | 3.44× (3.37–3.51) | 3.94× (3.85–4.03) | 3.06× (2.99–3.14) | 2.40× (2.34–2.45) | 1.83× (1.78–1.89) | 1.75× (1.72–1.79) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.56× (2.46–2.67) | 1.79× (1.72–1.87) | 2.60× (2.52–2.68) | 2.12× (2.02–2.22) | 2.40× (2.31–2.49) | 1.55× (1.49–1.62) | 1.21× (1.16–1.27) | 0.93× (0.89–0.97) | 0.89× (0.85–0.93) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.55× (1.54–1.57) | 2.97× (2.85–3.09) | 2.76× (2.67–2.85) | 2.78× (2.73–2.82) | 3.19× (3.01–3.37) | 3.64× (3.50–3.78) | 3.51× (3.45–3.58) | 1.50× (1.48–1.52) | 1.49× (1.48–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.49× (1.47–1.52) | 2.89× (2.79–3.00) | 2.76× (2.60–2.92) | 3.34× (3.23–3.46) | 2.99× (2.90–3.07) | 3.37× (3.24–3.49) | 3.25× (3.19–3.31) | 1.39× (1.36–1.41) | 1.38× (1.35–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.93× (1.89–1.97) | 3.16× (2.93–3.41) | 2.78× (2.54–3.04) | 3.30× (3.15–3.45) | 3.33× (3.14–3.52) | 2.46× (2.37–2.55) | 2.38× (2.33–2.42) | 1.01× (0.99–1.03) | 1.01× (0.99–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.57–1.60) | 3.32× (3.24–3.39) | 2.95× (2.87–3.03) | 3.00× (2.89–3.12) | 3.35× (3.28–3.42) | 4.27× (4.18–4.35) | 4.25× (4.19–4.32) | 1.69× (1.67–1.71) | 1.69× (1.68–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.55) | 3.13× (3.05–3.20) | 2.82× (2.68–2.97) | 3.71× (3.62–3.81) | 3.21× (3.14–3.28) | 3.97× (3.91–4.04) | 3.96× (3.91–4.01) | 1.57× (1.55–1.60) | 1.58× (1.56–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.98× (1.91–2.06) | 3.12× (2.87–3.39) | 2.49× (2.30–2.71) | 3.38× (3.12–3.66) | 3.22× (2.96–3.50) | 2.67× (2.56–2.79) | 2.67× (2.57–2.77) | 1.06× (1.02–1.09) | 1.06× (1.03–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.82–0.88) | 2.74× (2.66–2.83) | 4.61× (4.48–4.75) | 3.18× (3.11–3.25) | 7.33× (7.13–7.53) | 2.49× (2.43–2.56) | 2.46× (2.41–2.52) | 1.23× (1.19–1.27) | 1.04× (0.94–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.64× (0.62–0.66) | 2.19× (2.10–2.28) | 4.78× (4.58–4.99) | 2.64× (2.54–2.74) | 5.94× (5.71–6.18) | 2.00× (1.92–2.08) | 1.97× (1.90–2.05) | 0.98× (0.95–1.02) | 0.83× (0.75–0.92) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.61× (0.59–0.63) | 2.39× (2.32–2.45) | 4.61× (4.50–4.73) | 2.57× (2.52–2.63) | 5.72× (5.57–5.88) | 1.94× (1.90–1.99) | 1.92× (1.87–1.97) | 0.96× (0.93–0.99) | 0.81× (0.74–0.89) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 2.19× (2.15–2.22) | 4.06× (3.92–4.19) | 4.76× (4.62–4.90) | 4.84× (4.73–4.95) | 4.94× (4.79–5.10) | 5.21× (5.06–5.37) | 4.69× (4.61–4.76) | 1.65× (1.62–1.69) | 1.57× (1.54–1.61) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 1.89× (1.82–1.97) | 3.49× (3.27–3.73) | 4.28× (4.06–4.50) | 4.44× (4.27–4.61) | 4.10× (3.98–4.23) | 4.26× (4.08–4.45) | 3.83× (3.72–3.95) | 1.35× (1.31–1.40) | 1.28× (1.24–1.33) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 2.15× (2.08–2.21) | 3.14× (3.04–3.25) | 3.84× (3.59–4.10) | 3.84× (3.65–4.04) | 3.77× (3.61–3.94) | 2.75× (2.69–2.82) | 2.48× (2.42–2.54) | 0.87× (0.85–0.90) | 0.83× (0.80–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.31–0.31) | 0.26× (0.26–0.26) | 0.98× (0.97–0.98) | 0.78× (0.78–0.79) | 11.03× (11.01–11.04) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.48× (0.43–0.53) | 0.72× (0.70–0.75) | 0.60× (0.58–0.62) | 5.74× (5.56–5.92) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.37× (0.35–0.39) | 0.51× (0.45–0.58) | 0.65× (0.62–0.69) | 0.57× (0.53–0.60) | 3.81× (3.61–4.01) | 0.09× (0.08–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.92) | 4.83× (4.82–4.83) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.18× (0.17–0.19) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.68) | 0.56× (0.53–0.58) | 2.24× (2.23–2.25) | 0.87× (0.86–0.88) | 10.56× (10.51–10.60) | 0.86× (0.85–0.86) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.73) | 0.70× (0.63–0.77) | 1.71× (1.67–1.74) | 0.85× (0.83–0.87) | 6.18× (6.06–6.32) | 0.50× (0.49–0.51) | 0.53× (0.51–0.54) | 0.57× (0.56–0.59) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.69–0.72) | 0.76× (0.70–0.82) | 1.25× (1.21–1.28) | 0.77× (0.75–0.79) | 3.74× (3.65–3.84) | 0.29× (0.28–0.30) | 0.31× (0.30–0.32) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.32) | 0.35× (0.35–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.50) | 0.38× (0.35–0.41) | 0.88× (0.86–0.90) | 0.69× (0.67–0.71) | 3.01× (2.94–3.07) | 0.19× (0.18–0.19) | 0.20× (0.20–0.21) | 0.30× (0.30–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.62–0.66) | 0.47× (0.46–0.48) | 0.88× (0.87–0.90) | 0.82× (0.80–0.85) | 2.57× (2.53–2.62) | 0.15× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.19× (5.17–5.21) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 46 MB | 0.44× (0.43–0.46) | 0.34× (0.32–0.36) | 0.79× (0.76–0.81) | 0.66× (0.63–0.69) | 2.69× (2.60–2.78) | 0.17× (0.16–0.17) | 0.18× (0.17–0.19) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.61× (0.59–0.63) | 0.49× (0.47–0.51) | 0.81× (0.79–0.84) | 0.79× (0.75–0.84) | 2.35× (2.27–2.42) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.25) | 1.28× (1.27–1.29) | 0.92× (0.91–0.92) | 6.42× (6.39–6.45) | 0.42× (0.42–0.43) | 0.45× (0.45–0.45) | 1.10× (1.09–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.26–0.29) | 0.23× (0.22–0.24) | 1.83× (1.76–1.91) | 0.88× (0.84–0.92) | 6.06× (5.82–6.32) | 0.40× (0.38–0.41) | 0.42× (0.41–0.44) | 1.04× (0.99–1.08) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.72× (0.72–0.73) | 7.03× (7.00–7.05) | 0.42× (0.42–0.43) | 0.46× (0.45–0.46) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.49) | 0.38× (0.35–0.41) | 1.09× (1.05–1.13) | 0.72× (0.70–0.75) | 3.58× (3.48–3.68) | 0.22× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.16–0.17) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 54 MB | 0.51× (0.50–0.52) | 0.46× (0.43–0.49) | 0.92× (0.89–0.95) | 0.75× (0.73–0.77) | 2.38× (2.32–2.44) | 0.14× (0.13–0.14) | 0.15× (0.14–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 403 | 2.49 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 722 | 2.66 | 1.06× (1.04–1.07) | 89% | 1.03× (1.00–1.07) | 1.05× (1.02–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 843 | 4.51 | 1.80× (1.77–1.84) | 52% | 1.46× (1.38–1.55) | 1.94× (1.89–1.99) |

**Best:** mibz2 at 4 threads (843 MB/s); lbzip2 at 4 threads (144 MB/s); pbz2 at 4 threads (220 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.92, lbzip2 1t 0.05, lbzip2 2t 0.19, lbzip2 4t 0.31, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.30. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 9%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 2%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.78 | 0.03 | 0.09 | 0.249 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2446 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m11s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.58 | 6.7% |
| MTF + RLE2 | 1.25 | 14.5% |
| T-vector build | 1.25 | 14.4% |
| walk (the one each build uses) | 5.23 | 60.6% |
| of which: segment assembly | 0.26 | 3.1% |
| RLE1 | 0.21 | 2.5% |
| CRC | 0.11 | 1.3% |
| **total** | 8.63 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.494 | 1.279 | (in its total) | 2.59× (2.58–2.59) |  |
| walk | 1.958 | 3.216 | (in its total) | 1.65× (1.64–1.65) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.098 | 0.095 | (in its total) | 0.98× (0.95–1.01) |  |
| inverse BWT, total | 2.551 | 4.589 | 2.615 | 1.80× (1.80–1.81) | 1.03× (1.02–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h16m ± 9m29s |
| 4 threads | 36m20s ± 5m09s |
| 4 threads, the sample's overlap gap as a fixed cost | 28m11s ± 3m59s |
| the scanner alone (its serial part) | 8m44s ± 0.00s |
| the workers alone, over 4 | 28m11s ± 3m59s |

At 4 threads the workers bound it. Per byte: the scanner 5.1 ns a byte of bz2, the workers 3.70 ns a byte of output at 4 threads (CPU, summed over them), 2.21 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 13 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,330,866 | 15,643,704 | \`384f5e00bda88381…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores, reported clock 2446.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

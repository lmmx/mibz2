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

The latest record: [`5c3facc`](<https://github.com/lmmx/mibz2/commit/5c3faccd8fbb65c7b8d77ee76dced7598b0daae1>) (2026-12-16).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49878511198>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.329 s | 637 | 5.4 | 4.20× (4.08–4.32) | 9.57× (9.27–9.87) | 9.83× (9.47–10.20) | 11.23× (10.87–11.61) | 9.98× (9.73–10.24) | 10.35× (10.09–10.63) | 9.99× (9.71–10.29) | 3.12× (3.02–3.22) | 3.49× (3.40–3.58) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.250 s | 840 | 7.7 | 3.21× (3.04–3.38) | 6.53× (6.19–6.90) | 7.52× (7.15–7.90) | 7.87× (7.51–8.24) | 7.01× (6.70–7.34) | 13.57× (12.95–14.22) | 13.10× (12.41–13.82) | 4.09× (3.86–4.32) | 4.58× (4.36–4.80) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.143 s | 1,470 | 8.1 | 4.76× (4.67–4.85) | 7.01× (6.85–7.17) | 8.75× (8.46–9.05) | 8.59× (8.38–8.81) | 8.49× (8.27–8.71) | 24.35× (23.94–24.76) | 23.50× (23.11–23.90) | 7.33× (7.17–7.50) | 8.21× (8.07–8.35) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,143 | 3.3 | 0.67× (0.66–0.68) | 3.96× (3.77–4.16) | 5.18× (5.09–5.27) | 4.20× (4.10–4.29) | 7.37× (7.18–7.57) | 3.11× (3.04–3.17) | 3.10× (3.04–3.16) | 1.16× (1.13–1.20) | 2.34× (2.29–2.38) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.020 s | 985 | 4.0 | 0.54× (0.53–0.55) | 3.03× (2.97–3.10) | 5.75× (5.54–5.97) | 3.60× (3.50–3.70) | 6.13× (5.94–6.32) | 2.68× (2.61–2.75) | 2.67× (2.61–2.73) | 1.00× (0.97–1.04) | 2.02× (1.97–2.06) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 955 | 4.0 | 0.53× (0.52–0.55) | 2.92× (2.84–3.00) | 5.52× (5.34–5.71) | 3.54× (3.47–3.60) | 6.02× (5.86–6.18) | 2.62× (2.57–2.66) | 2.61× (2.54–2.67) | 0.98× (0.95–1.01) | 1.97× (1.93–2.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.026 s | 741 | 4.9 | 3.08× (3.01–3.16) | 3.49× (3.44–3.54) | 4.32× (4.10–4.55) | 4.68× (4.59–4.77) | 5.28× (5.20–5.36) | 3.16× (3.10–3.22) | 2.57× (2.52–2.63) | 2.36× (2.33–2.39) | 3.43× (3.36–3.51) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.020 s | 998 | 6.6 | 2.28× (2.10–2.47) | 3.08× (2.68–3.54) | 4.36× (3.98–4.78) | 3.62× (3.33–3.93) | 5.34× (4.89–5.84) | 4.18× (3.87–4.51) | 3.40× (3.16–3.67) | 3.12× (2.89–3.38) | 4.54× (4.13–4.99) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.021 s | 918 | 13.0 | 2.07× (1.98–2.16) | 2.07× (1.96–2.18) | 3.20× (3.01–3.41) | 2.43× (2.24–2.64) | 4.63× (4.42–4.86) | 4.01× (3.78–4.24) | 3.26× (3.11–3.42) | 3.00× (2.86–3.14) | 4.36× (4.18–4.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.111 s | 72 | 48.4 | 1.55× (1.53–1.57) | 2.96× (2.90–3.02) | 2.75× (2.67–2.83) | 2.80× (2.75–2.86) | 3.24× (3.16–3.32) | 3.35× (3.29–3.41) | 3.59× (3.55–3.64) | 1.42× (1.40–1.43) | 1.58× (1.56–1.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.066 s | 121 | 53.2 | 1.54× (1.48–1.59) | 2.89× (2.79–2.99) | 2.81× (2.69–2.94) | 3.61× (3.52–3.71) | 3.41× (3.33–3.48) | 5.65× (5.49–5.83) | 6.07× (5.89–6.25) | 2.39× (2.31–2.48) | 2.68× (2.60–2.75) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.054 s | 149 | 71.3 | 1.60× (1.54–1.65) | 2.49× (2.42–2.57) | 2.55× (2.46–2.64) | 3.21× (3.04–3.39) | 3.47× (3.37–3.57) | 6.97× (6.80–7.15) | 7.49× (7.27–7.71) | 2.95× (2.85–3.05) | 3.30× (3.22–3.38) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.124 s | 78 | 44.8 | 1.68× (1.67–1.70) | 3.34× (3.29–3.40) | 2.91× (2.86–2.97) | 3.05× (3.02–3.08) | 3.51× (3.47–3.55) | 4.09× (4.02–4.16) | 4.55× (4.49–4.61) | 1.72× (1.66–1.77) | 1.98× (1.94–2.02) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.073 s | 131 | 50.4 | 1.56× (1.51–1.60) | 3.04× (2.94–3.15) | 2.85× (2.75–2.95) | 3.97× (3.77–4.18) | 3.54× (3.40–3.68) | 6.77× (6.52–7.03) | 7.52× (7.25–7.81) | 2.84× (2.76–2.92) | 3.28× (3.16–3.40) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.061 s | 157 | 68.2 | 1.65× (1.59–1.72) | 2.60× (2.50–2.70) | 2.59× (2.48–2.71) | 3.55× (3.42–3.68) | 3.37× (3.24–3.51) | 8.08× (7.72–8.45) | 8.98× (8.64–9.33) | 3.39× (3.23–3.55) | 3.91× (3.75–4.07) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 905 | 4.4 | 0.77× (0.75–0.79) | 3.76× (3.68–3.85) | 5.06× (4.74–5.40) | 3.82× (3.74–3.89) | 8.57× (8.38–8.77) | 2.82× (2.76–2.88) | 2.87× (2.81–2.93) | 1.19× (1.15–1.23) | 1.89× (1.85–1.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 709 | 5.8 | 0.53× (0.51–0.54) | 2.62× (2.35–2.92) | 4.99× (4.81–5.19) | 3.05× (2.98–3.13) | 6.68× (6.53–6.82) | 2.20× (2.15–2.25) | 2.23× (2.17–2.30) | 0.93× (0.90–0.95) | 1.48× (1.46–1.50) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.014 s | 694 | 5.8 | 0.53× (0.51–0.54) | 2.72× (2.49–2.97) | 4.81× (4.59–5.04) | 2.96× (2.87–3.05) | 6.48× (6.34–6.62) | 2.15× (2.11–2.18) | 2.18× (2.14–2.23) | 0.91× (0.88–0.94) | 1.44× (1.42–1.47) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.055 s | 289 | 12.2 | 2.38× (2.30–2.46) | 4.76× (4.70–4.82) | 5.33× (5.24–5.43) | 5.63× (5.56–5.70) | 5.93× (5.83–6.03) | 5.57× (5.50–5.63) | 5.73× (5.68–5.78) | 1.91× (1.87–1.95) | 2.22× (2.19–2.26) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.041 s | 385 | 17.1 | 1.73× (1.67–1.79) | 3.47× (3.32–3.63) | 4.40× (4.04–4.79) | 4.82× (4.56–5.10) | 4.94× (4.73–5.15) | 7.33× (7.01–7.67) | 7.55× (7.25–7.85) | 2.52× (2.39–2.65) | 2.93× (2.81–3.04) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.037 s | 430 | 27.4 | 1.74× (1.68–1.80) | 2.70× (2.57–2.84) | 3.59× (3.40–3.79) | 3.88× (3.72–4.04) | 4.32× (4.15–4.49) | 8.22× (7.94–8.51) | 8.46× (8.22–8.70) | 2.82× (2.71–2.94) | 3.28× (3.20–3.36) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.18× (4.06–4.30) | 9.51× (9.22–9.80) | 9.77× (9.41–10.13) | 11.17× (10.81–11.55) | 9.93× (9.68–10.18) | 10.30× (10.04–10.57) | 9.94× (9.66–10.23) | 3.11× (3.01–3.21) | 3.46× (3.37–3.55) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.08× (2.99–3.16) | 6.85× (6.70–7.00) | 7.24× (7.02–7.47) | 8.34× (8.11–8.58) | 7.07× (6.89–7.25) | 7.27× (7.06–7.49) | 7.02× (6.80–7.25) | 2.19× (2.12–2.27) | 2.44× (2.37–2.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.86× (4.71–5.02) | 7.92× (7.65–8.19) | 8.79× (8.45–9.14) | 9.68× (9.39–9.99) | 8.42× (8.15–8.70) | 7.08× (6.90–7.27) | 6.84× (6.69–6.99) | 2.14× (2.09–2.18) | 2.38× (2.32–2.44) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.71) | 3.35× (3.29–3.41) | 4.56× (4.47–4.65) | 3.88× (3.80–3.97) | 6.74× (6.57–6.93) | 2.90× (2.84–2.96) | 2.89× (2.84–2.94) | 1.15× (1.11–1.18) | 1.87× (1.83–1.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.59) | 2.69× (2.64–2.74) | 4.91× (4.77–5.05) | 3.27× (3.19–3.35) | 5.47× (5.32–5.63) | 2.43× (2.37–2.50) | 2.43× (2.38–2.48) | 0.96× (0.93–1.00) | 1.57× (1.54–1.60) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.96× (2.91–3.02) | 4.91× (4.87–4.95) | 3.28× (3.22–3.33) | 5.46× (5.32–5.61) | 2.43× (2.39–2.47) | 2.42× (2.37–2.48) | 0.96× (0.94–0.99) | 1.57× (1.53–1.60) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.94× (2.87–3.01) | 3.21× (3.17–3.25) | 3.93× (3.73–4.14) | 4.43× (4.35–4.52) | 4.99× (4.92–5.07) | 3.01× (2.96–3.07) | 2.47× (2.42–2.52) | 2.27× (2.24–2.30) | 3.01× (2.97–3.04) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.30–2.46) | 2.60× (2.52–2.69) | 3.48× (3.40–3.56) | 3.48× (3.39–3.57) | 3.85× (3.73–3.97) | 2.24× (2.17–2.31) | 1.83× (1.78–1.89) | 1.69× (1.64–1.73) | 2.23× (2.15–2.31) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.04–2.23) | 1.81× (1.76–1.87) | 2.38× (2.32–2.43) | 2.21× (2.18–2.25) | 2.30× (2.24–2.35) | 1.15× (1.11–1.19) | 0.94× (0.91–0.97) | 0.86× (0.85–0.88) | 1.14× (1.11–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.54× (1.52–1.56) | 2.88× (2.83–2.94) | 2.68× (2.61–2.76) | 2.77× (2.72–2.83) | 3.20× (3.12–3.28) | 3.30× (3.25–3.36) | 3.55× (3.50–3.59) | 1.41× (1.39–1.43) | 1.52× (1.50–1.53) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.49× (1.47–1.51) | 2.78× (2.73–2.84) | 2.49× (2.44–2.55) | 3.35× (3.32–3.37) | 2.95× (2.90–3.00) | 3.00× (2.94–3.06) | 3.22× (3.16–3.28) | 1.28× (1.25–1.31) | 1.38× (1.36–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.70× (1.66–1.74) | 2.62× (2.57–2.66) | 2.25× (2.18–2.31) | 3.04× (2.97–3.12) | 2.92× (2.89–2.95) | 2.26× (2.21–2.32) | 2.43× (2.38–2.48) | 0.97× (0.94–0.99) | 1.04× (1.02–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.67× (1.66–1.69) | 3.28× (3.23–3.33) | 2.84× (2.79–2.90) | 3.01× (2.98–3.04) | 3.47× (3.44–3.51) | 4.04× (3.98–4.11) | 4.49× (4.44–4.55) | 1.71× (1.65–1.76) | 1.92× (1.89–1.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.51–1.59) | 3.03× (2.96–3.10) | 2.60× (2.53–2.67) | 3.65× (3.53–3.77) | 3.14× (3.05–3.24) | 3.55× (3.44–3.65) | 3.94× (3.83–4.05) | 1.50× (1.47–1.53) | 1.68× (1.64–1.73) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.72–1.91) | 2.89× (2.82–2.96) | 2.29× (2.23–2.36) | 3.24× (3.13–3.35) | 3.04× (2.95–3.14) | 2.62× (2.53–2.71) | 2.91× (2.83–2.99) | 1.10× (1.08–1.13) | 1.24× (1.21–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.79–0.82) | 2.93× (2.88–2.98) | 4.07× (4.01–4.14) | 3.39× (3.33–3.46) | 7.45× (7.30–7.60) | 2.55× (2.50–2.60) | 2.59× (2.55–2.64) | 1.16× (1.13–1.20) | 1.64× (1.61–1.66) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.21× (2.14–2.28) | 3.97× (3.86–4.07) | 2.73× (2.67–2.79) | 5.70× (5.58–5.82) | 1.94× (1.90–1.99) | 1.98× (1.92–2.03) | 0.89× (0.86–0.91) | 1.25× (1.20–1.30) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.39× (2.32–2.45) | 3.88× (3.79–3.97) | 2.71× (2.64–2.78) | 5.69× (5.57–5.80) | 1.95× (1.92–1.98) | 1.98× (1.95–2.02) | 0.89× (0.87–0.91) | 1.25× (1.22–1.29) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.33× (2.25–2.41) | 4.54× (4.47–4.61) | 5.07× (4.99–5.16) | 5.47× (5.41–5.54) | 5.76× (5.67–5.86) | 5.41× (5.35–5.48) | 5.57× (5.53–5.61) | 1.88× (1.84–1.92) | 2.10× (2.08–2.11) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.75× (1.71–1.80) | 3.42× (3.33–3.51) | 3.96× (3.72–4.23) | 4.55× (4.46–4.63) | 4.24× (4.17–4.32) | 3.87× (3.79–3.95) | 3.98× (3.91–4.06) | 1.34× (1.30–1.39) | 1.50× (1.47–1.53) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.80× (1.76–1.85) | 2.67× (2.58–2.75) | 3.00× (2.92–3.07) | 3.36× (3.24–3.48) | 3.22× (3.12–3.32) | 2.41× (2.34–2.47) | 2.48× (2.41–2.54) | 0.84× (0.81–0.86) | 0.93× (0.91–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.55) | 0.56× (0.53–0.58) | 1.70× (1.69–1.70) | 1.37× (1.36–1.38) | 19.16× (19.06–19.26) | 0.47× (0.47–0.47) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.35–0.36) | 0.44× (0.38–0.51) | 0.72× (0.70–0.75) | 0.62× (0.60–0.63) | 5.78× (5.61–5.95) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.83–0.85) | 1.38× (1.10–1.73) | 1.47× (1.45–1.50) | 1.32× (1.29–1.35) | 8.76× (8.65–8.88) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.81–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.78–4.81) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.57× (0.57–0.57) | 2.20× (2.19–2.20) | 0.87× (0.86–0.87) | 10.36× (10.35–10.38) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.72) | 0.66× (0.61–0.73) | 1.65× (1.60–1.70) | 0.84× (0.81–0.86) | 5.99× (5.82–6.17) | 0.49× (0.48–0.51) | 0.51× (0.50–0.53) | 0.55× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.72) | 0.75× (0.69–0.81) | 1.23× (1.18–1.27) | 0.76× (0.74–0.79) | 3.62× (3.51–3.74) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.19) | 0.75× (0.75–0.76) | 5.28× (5.27–5.30) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.42× (0.39–0.46) | 0.99× (0.97–1.01) | 0.81× (0.80–0.82) | 3.44× (3.38–3.50) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.70× (0.68–0.73) | 0.50× (0.48–0.51) | 0.94× (0.92–0.97) | 0.87× (0.84–0.91) | 2.75× (2.67–2.82) | 0.17× (0.16–0.17) | 0.18× (0.17–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.84–0.86) | 5.32× (5.31–5.33) | 0.33× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.52× (0.51–0.54) | 0.39× (0.37–0.42) | 0.91× (0.90–0.93) | 0.79× (0.77–0.82) | 3.15× (3.08–3.22) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.63–0.67) | 0.50× (0.47–0.54) | 0.85× (0.84–0.87) | 0.86× (0.82–0.89) | 2.48× (2.45–2.51) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.46× (0.45–0.46) | 0.25× (0.24–0.27) | 1.27× (1.27–1.27) | 0.91× (0.91–0.92) | 6.37× (6.36–6.38) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.09× (1.09–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.90× (0.90–0.91) | 6.13× (6.11–6.14) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.88–0.89) | 6.08× (6.06–6.10) | 0.40× (0.40–0.40) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.52) | 0.42× (0.42–0.43) | 1.54× (1.53–1.55) | 0.75× (0.74–0.75) | 7.13× (7.10–7.17) | 0.44× (0.43–0.44) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.48–0.52) | 0.47× (0.43–0.52) | 1.11× (1.07–1.16) | 0.75× (0.71–0.79) | 3.71× (3.57–3.85) | 0.23× (0.22–0.24) | 0.24× (0.23–0.25) | 0.36× (0.35–0.38) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.52) | 0.45× (0.42–0.49) | 0.92× (0.89–0.95) | 0.77× (0.75–0.78) | 2.37× (2.30–2.44) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 637 | 1.58 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 840 | 2.24 | 1.42× (1.38–1.45) | 66% | 1.02× (1.00–1.04) | 1.04× (1.03–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,470 | 2.35 | 1.45× (1.39–1.52) | 59% | 1.21× (1.19–1.24) | 1.69× (1.66–1.73) |

**Best:** mibz2 at 4 threads (1,470 MB/s); lbzip2 at 4 threads (213 MB/s); pbz2 at 4 threads (312 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.23, lbzip2 1t 0.06, lbzip2 2t 0.22, lbzip2 4t 0.39, pbz2 1t 0.00, pbz2 2t 0.35, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.35 | 0.02 | 0.07 | 0.143 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3420 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.7% |
| MTF + RLE2 | 1.52 | 18.1% |
| T-vector build | 1.53 | 18.3% |
| walk (the one each build uses) | 4.23 | 50.5% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.37 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.418 | 1.134 | (in its total) | 2.71× (2.69–2.74) |  |
| walk | 1.131 | 2.196 | (in its total) | 1.94× (1.92–1.95) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.045 | (in its total) | 1.01× (0.96–1.08) |  |
| inverse BWT, total | 1.596 | 3.381 | 1.998 | 2.11× (2.10–2.13) | 1.26× (1.24–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 48m16s ± 5m50s |
| 4 threads | 20m32s ± 2m54s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m48s ± 1m51s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 12m48s ± 1m51s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.68 ns a byte of output at 4 threads (CPU, summed over them), 1.34 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3419.9 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

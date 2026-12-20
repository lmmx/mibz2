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

The latest record: [`36ead93`](<https://github.com/lmmx/mibz2/commit/36ead93edb57efd9b9425edf29b91fd92e1cc93f>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50666705652>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.368 s | 570 | 5.7 | 4.12× (4.08–4.15) | 9.48× (9.39–9.56) | 9.73× (9.62–9.84) | 10.52× (10.42–10.62) | 9.52× (9.43–9.62) | 10.35× (10.25–10.45) | 9.53× (9.44–9.61) | 3.07× (3.03–3.10) | 3.56× (3.52–3.60) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.265 s | 793 | 7.8 | 3.27× (3.11–3.44) | 7.08× (6.70–7.48) | 7.95× (7.59–8.32) | 7.80× (7.54–8.07) | 7.14× (6.86–7.43) | 14.26× (13.79–14.75) | 13.12× (12.67–13.59) | 4.22× (4.08–4.37) | 4.90× (4.72–5.09) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.152 s | 1,383 | 8.2 | 4.75× (4.66–4.85) | 7.32× (7.19–7.46) | 8.98× (8.85–9.10) | 8.17× (8.11–8.23) | 8.26× (8.14–8.37) | 25.24× (24.99–25.49) | 23.23× (22.99–23.47) | 7.48× (7.41–7.54) | 8.68× (8.58–8.78) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,090 | 3.3 | 0.68× (0.67–0.68) | 4.38× (4.22–4.53) | 4.96× (4.90–5.03) | 4.04× (3.98–4.09) | 7.01× (6.91–7.11) | 3.35× (3.31–3.39) | 3.00× (2.96–3.04) | 1.16× (1.15–1.18) | 1.69× (1.67–1.71) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 930 | 3.9 | 0.54× (0.53–0.55) | 2.85× (2.80–2.90) | 5.99× (5.83–6.14) | 3.42× (3.37–3.47) | 5.89× (5.80–5.99) | 2.82× (2.77–2.87) | 2.52× (2.48–2.57) | 0.98× (0.95–1.00) | 1.42× (1.40–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 893 | 4.0 | 0.52× (0.51–0.54) | 2.74× (2.67–2.81) | 5.51× (5.35–5.67) | 3.26× (3.17–3.35) | 5.64× (5.48–5.81) | 2.70× (2.63–2.76) | 2.41× (2.35–2.47) | 0.93× (0.91–0.96) | 1.36× (1.33–1.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 635 | 5.4 | 2.90× (2.87–2.93) | 3.32× (3.29–3.35) | 4.26× (4.22–4.29) | 4.19× (4.15–4.23) | 4.60× (4.56–4.64) | 2.80× (2.77–2.83) | 2.33× (2.31–2.35) | 2.22× (2.21–2.24) | 3.31× (3.28–3.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 824 | 7.0 | 2.08× (1.83–2.37) | 2.68× (2.31–3.11) | 3.90× (3.45–4.41) | 3.32× (3.13–3.52) | 4.56× (4.02–5.17) | 3.63× (3.20–4.11) | 3.02× (2.66–3.42) | 2.88× (2.54–3.26) | 4.28× (3.78–4.85) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 838 | 13.6 | 1.98× (1.92–2.05) | 2.20× (2.07–2.34) | 3.25× (3.14–3.36) | 2.41× (2.30–2.52) | 4.25× (4.14–4.36) | 3.67× (3.57–3.77) | 3.05× (2.98–3.13) | 2.91× (2.83–2.99) | 4.33× (4.22–4.44) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.120 s | 67 | 49.1 | 1.47× (1.46–1.48) | 2.97× (2.95–3.00) | 2.68× (2.66–2.70) | 2.70× (2.68–2.72) | 3.15× (3.12–3.18) | 3.45× (3.42–3.48) | 3.43× (3.40–3.45) | 1.34× (1.33–1.36) | 1.53× (1.52–1.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 111 | 53.9 | 1.44× (1.41–1.46) | 2.90× (2.85–2.95) | 2.72× (2.67–2.77) | 3.48× (3.40–3.55) | 3.37× (3.31–3.43) | 5.82× (5.72–5.93) | 5.79× (5.70–5.88) | 2.27× (2.23–2.32) | 2.58× (2.53–2.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.058 s | 138 | 73.8 | 1.55× (1.51–1.58) | 2.50× (2.46–2.55) | 2.53× (2.47–2.58) | 3.13× (2.95–3.33) | 3.37× (3.34–3.40) | 7.11× (7.02–7.21) | 7.07× (6.98–7.16) | 2.77× (2.73–2.82) | 3.16× (3.10–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.134 s | 72 | 45.5 | 1.56× (1.54–1.57) | 3.33× (3.27–3.39) | 2.80× (2.77–2.84) | 2.85× (2.82–2.89) | 3.36× (3.32–3.39) | 3.94× (3.90–3.99) | 4.20× (4.15–4.25) | 1.52× (1.50–1.53) | 1.83× (1.80–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 121 | 51.0 | 1.48× (1.44–1.51) | 3.07× (3.01–3.14) | 2.79× (2.71–2.87) | 3.82× (3.75–3.89) | 3.45× (3.40–3.50) | 6.68× (6.59–6.78) | 7.12× (7.02–7.23) | 2.57× (2.54–2.61) | 3.11× (3.04–3.17) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 144 | 72.6 | 1.59× (1.54–1.63) | 2.54× (2.47–2.62) | 2.53× (2.45–2.61) | 3.41× (3.33–3.49) | 3.20× (3.12–3.27) | 7.85× (7.69–8.02) | 8.37× (8.17–8.57) | 3.02× (2.95–3.09) | 3.65× (3.56–3.74) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 881 | 4.3 | 0.80× (0.79–0.81) | 3.70× (3.52–3.89) | 5.28× (5.22–5.34) | 3.75× (3.71–3.79) | 8.22× (8.13–8.32) | 3.03× (3.00–3.07) | 2.78× (2.75–2.81) | 1.19× (1.17–1.20) | 1.82× (1.80–1.85) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 678 | 5.7 | 0.54× (0.53–0.56) | 2.80× (2.76–2.85) | 4.80× (4.73–4.87) | 2.93× (2.89–2.97) | 6.36× (6.26–6.47) | 2.34× (2.30–2.38) | 2.15× (2.11–2.18) | 0.92× (0.91–0.93) | 1.41× (1.39–1.43) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 658 | 5.7 | 0.54× (0.53–0.54) | 2.72× (2.70–2.74) | 4.65× (4.62–4.68) | 2.83× (2.81–2.85) | 6.09× (6.02–6.16) | 2.27× (2.24–2.29) | 2.08× (2.06–2.10) | 0.89× (0.88–0.90) | 1.36× (1.35–1.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.060 s | 264 | 12.6 | 2.50× (2.46–2.54) | 4.94× (4.88–5.00) | 5.54× (5.33–5.76) | 5.45× (5.39–5.51) | 5.67× (5.61–5.74) | 6.19× (6.12–6.26) | 5.59× (5.51–5.66) | 1.92× (1.89–1.95) | 2.38× (2.35–2.42) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.048 s | 330 | 17.7 | 1.75× (1.58–1.93) | 3.36× (3.12–3.62) | 4.19× (3.71–4.73) | 4.36× (3.78–5.04) | 4.33× (3.98–4.70) | 7.53× (6.89–8.23) | 6.80× (6.23–7.42) | 2.34× (2.14–2.55) | 2.90× (2.65–3.17) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 392 | 28.1 | 1.73× (1.63–1.84) | 2.67× (2.53–2.82) | 3.63× (3.52–3.73) | 3.71× (3.56–3.86) | 4.02× (3.90–4.15) | 9.07× (8.77–9.39) | 8.19× (7.93–8.46) | 2.82× (2.74–2.90) | 3.49× (3.37–3.63) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.10× (4.07–4.14) | 9.42× (9.34–9.51) | 9.67× (9.56–9.77) | 10.47× (10.37–10.57) | 9.47× (9.38–9.57) | 10.30× (10.20–10.40) | 9.48× (9.39–9.57) | 3.05× (3.02–3.09) | 3.53× (3.49–3.57) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.04–3.16) | 7.12× (6.89–7.35) | 7.36× (7.19–7.53) | 8.02× (7.83–8.20) | 7.03× (6.87–7.19) | 7.44× (7.33–7.56) | 6.85× (6.74–6.96) | 2.21× (2.17–2.24) | 2.55× (2.51–2.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.74× (4.65–4.84) | 8.09× (7.94–8.24) | 8.59× (8.49–8.69) | 9.02× (8.90–9.14) | 8.04× (7.96–8.12) | 7.17× (7.08–7.25) | 6.60× (6.51–6.68) | 2.13× (2.10–2.15) | 2.46× (2.43–2.49) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.65× (3.61–3.69) | 4.53× (4.48–4.59) | 3.73× (3.69–3.78) | 6.41× (6.32–6.50) | 3.12× (3.08–3.15) | 2.80× (2.76–2.84) | 1.14× (1.13–1.16) | 1.23× (1.17–1.29) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.59) | 2.88× (2.83–2.92) | 5.09× (5.03–5.15) | 3.11× (3.07–3.15) | 5.27× (5.20–5.34) | 2.56× (2.52–2.60) | 2.30× (2.26–2.34) | 0.94× (0.92–0.96) | 1.01× (0.97–1.05) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.56) | 3.06× (3.00–3.13) | 4.96× (4.83–5.09) | 3.02× (2.96–3.09) | 5.12× (5.01–5.24) | 2.50× (2.45–2.55) | 2.24× (2.20–2.29) | 0.92× (0.90–0.94) | 0.98× (0.93–1.04) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.78× (2.76–2.81) | 3.06× (3.04–3.09) | 3.86× (3.81–3.91) | 3.99× (3.96–4.03) | 4.38× (4.34–4.42) | 2.69× (2.67–2.72) | 2.25× (2.23–2.27) | 2.15× (2.13–2.16) | 2.98× (2.94–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.31× (2.28–2.35) | 2.61× (2.53–2.69) | 3.18× (3.12–3.23) | 3.24× (3.18–3.30) | 3.50× (3.42–3.58) | 2.07× (2.02–2.11) | 1.73× (1.69–1.76) | 1.65× (1.62–1.68) | 2.29× (2.24–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.08× (2.04–2.13) | 1.79× (1.73–1.86) | 2.28× (2.23–2.34) | 2.18× (2.12–2.23) | 2.17× (2.11–2.24) | 1.06× (1.04–1.09) | 0.89× (0.87–0.91) | 0.85× (0.83–0.87) | 1.17× (1.15–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.46× (1.45–1.47) | 2.89× (2.86–2.92) | 2.60× (2.58–2.61) | 2.67× (2.65–2.69) | 3.12× (3.09–3.15) | 3.40× (3.38–3.43) | 3.38× (3.36–3.41) | 1.34× (1.32–1.36) | 1.50× (1.48–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.42) | 2.76× (2.74–2.78) | 2.44× (2.42–2.46) | 3.23× (3.20–3.25) | 2.89× (2.87–2.91) | 3.09× (3.06–3.12) | 3.07× (3.05–3.10) | 1.22× (1.20–1.23) | 1.36× (1.35–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.65× (1.62–1.69) | 2.59× (2.57–2.62) | 2.11× (2.08–2.14) | 2.87× (2.83–2.91) | 2.75× (2.72–2.79) | 2.28× (2.26–2.30) | 2.26× (2.25–2.28) | 0.90× (0.89–0.90) | 1.00× (1.00–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.53–1.56) | 3.26× (3.21–3.32) | 2.73× (2.69–2.77) | 2.82× (2.79–2.86) | 3.32× (3.28–3.36) | 3.90× (3.86–3.94) | 4.15× (4.10–4.20) | 1.51× (1.50–1.53) | 1.79× (1.77–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.45–1.49) | 3.04× (2.99–3.09) | 2.54× (2.50–2.58) | 3.49× (3.43–3.55) | 3.03× (2.99–3.08) | 3.50× (3.45–3.56) | 3.73× (3.68–3.78) | 1.36× (1.34–1.38) | 1.61× (1.58–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.71× (1.66–1.75) | 2.76× (2.73–2.80) | 2.10× (2.08–2.13) | 3.06× (3.02–3.10) | 2.76× (2.73–2.78) | 2.45× (2.43–2.48) | 2.61× (2.58–2.65) | 0.95× (0.94–0.96) | 1.13× (1.12–1.14) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.81–0.84) | 3.16× (3.12–3.19) | 4.17× (4.11–4.22) | 3.33× (3.30–3.37) | 7.12× (7.04–7.21) | 2.72× (2.69–2.76) | 2.51× (2.47–2.54) | 1.16× (1.15–1.17) | 1.15× (1.11–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.58–0.60) | 2.37× (2.33–2.41) | 4.10× (4.04–4.16) | 2.62× (2.58–2.65) | 5.44× (5.35–5.52) | 2.06× (2.03–2.10) | 1.90× (1.87–1.93) | 0.88× (0.87–0.89) | 0.87× (0.84–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.57–0.57) | 2.57× (2.54–2.61) | 4.03× (3.98–4.09) | 2.61× (2.59–2.63) | 5.34× (5.28–5.41) | 2.05× (2.03–2.07) | 1.89× (1.87–1.91) | 0.87× (0.87–0.88) | 0.87× (0.84–0.89) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.45× (2.41–2.49) | 4.76× (4.70–4.82) | 5.33× (5.13–5.53) | 5.30× (5.25–5.36) | 5.52× (5.46–5.58) | 6.02× (5.95–6.08) | 5.44× (5.37–5.51) | 1.89× (1.87–1.92) | 2.28× (2.26–2.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.86× (1.83–1.88) | 3.54× (3.49–3.58) | 3.92× (3.85–3.99) | 4.29× (4.22–4.36) | 4.01× (3.94–4.08) | 4.29× (4.23–4.36) | 3.88× (3.82–3.94) | 1.35× (1.33–1.37) | 1.63× (1.61–1.65) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.81× (1.75–1.86) | 2.82× (2.76–2.87) | 3.08× (3.02–3.15) | 3.29× (3.22–3.37) | 3.11× (3.06–3.17) | 2.72× (2.67–2.78) | 2.46× (2.40–2.51) | 0.85× (0.84–0.87) | 1.03× (1.01–1.05) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.50× (0.46–0.55) | 1.69× (1.68–1.70) | 1.37× (1.36–1.38) | 19.11× (18.97–19.25) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.36× (0.35–0.38) | 0.56× (0.47–0.66) | 0.74× (0.71–0.78) | 0.63× (0.60–0.66) | 5.90× (5.62–6.19) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.84–0.87) | 1.51× (1.27–1.79) | 1.51× (1.48–1.54) | 1.34× (1.30–1.38) | 8.80× (8.65–8.94) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.91–0.92) | 0.91× (0.91–0.92) | 4.81× (4.80–4.83) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.78× (4.77–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.30) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.77–4.80) | 0.30× (0.29–0.30) | 0.30× (0.30–0.30) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.57) | 2.19× (2.17–2.20) | 0.87× (0.86–0.88) | 10.33× (10.25–10.41) | 0.86× (0.85–0.87) | 0.88× (0.88–0.89) | 0.96× (0.94–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.73) | 0.71× (0.65–0.78) | 1.66× (1.62–1.70) | 0.85× (0.83–0.88) | 6.02× (5.88–6.17) | 0.50× (0.49–0.51) | 0.51× (0.50–0.53) | 0.56× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.72) | 0.78× (0.72–0.84) | 1.24× (1.20–1.28) | 0.76× (0.73–0.80) | 3.64× (3.53–3.75) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.27× (5.26–5.28) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.42× (0.39–0.46) | 0.99× (0.98–1.01) | 0.80× (0.77–0.82) | 3.45× (3.41–3.49) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.73× (0.72–0.75) | 0.51× (0.51–0.52) | 0.98× (0.97–0.99) | 0.92× (0.91–0.94) | 2.84× (2.82–2.87) | 0.18× (0.17–0.18) | 0.18× (0.18–0.18) | 0.28× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.30× (5.29–5.31) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.52–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.52–0.54) | 0.40× (0.36–0.43) | 0.92× (0.90–0.94) | 0.76× (0.73–0.79) | 3.17× (3.11–3.23) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.67) | 0.53× (0.49–0.57) | 0.86× (0.84–0.89) | 0.89× (0.85–0.92) | 2.49× (2.44–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.24× (0.24–0.24) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.31× (6.29–6.33) | 0.43× (0.42–0.43) | 0.44× (0.44–0.44) | 1.08× (1.07–1.08) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.90× (0.90–0.90) | 6.10× (6.09–6.11) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.89–0.90) | 6.08× (6.05–6.12) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.74× (0.73–0.74) | 7.02× (7.00–7.05) | 0.45× (0.44–0.45) | 0.46× (0.46–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.51× (0.50–0.53) | 0.46× (0.41–0.50) | 1.14× (1.10–1.17) | 0.77× (0.75–0.79) | 3.78× (3.70–3.87) | 0.24× (0.23–0.25) | 0.25× (0.24–0.25) | 0.37× (0.36–0.38) | 0.18× (0.18–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.50–0.53) | 0.50× (0.46–0.54) | 0.94× (0.92–0.95) | 0.78× (0.74–0.81) | 2.40× (2.35–2.46) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 570 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 793 | 2.44 | 1.38× (1.36–1.41) | 69% | 1.05× (1.02–1.07) | 1.05× (1.03–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,383 | 2.54 | 1.44× (1.41–1.46) | 61% | 1.23× (1.21–1.25) | 1.66× (1.64–1.69) |

**Best:** mibz2 at 4 threads (1,383 MB/s); lbzip2 at 4 threads (189 MB/s); pbz2 at 4 threads (292 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 1.21, lbzip2 1t 0.09, lbzip2 2t 0.35, lbzip2 4t 0.54, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 15%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.38 | 0.03 | 0.08 | 0.152 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3219 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.70 | 8.3% |
| MTF + RLE2 | 1.50 | 17.8% |
| T-vector build | 1.53 | 18.1% |
| walk (the one each build uses) | 4.32 | 51.2% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.26 | 3.0% |
| **total** | 8.44 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.486 | 1.305 | (in its total) | 2.69× (2.67–2.71) |  |
| walk | 1.272 | 2.673 | (in its total) | 2.11× (2.09–2.13) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.057 | (in its total) | 1.18× (1.17–1.19) |  |
| inverse BWT, total | 1.805 | 4.034 | 3.309 | 2.24× (2.23–2.26) | 1.83× (1.83–1.84) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m49s ± 6m31s |
| 4 threads | 22m04s ± 3m06s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m49s ± 1m57s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 13m49s ± 1m57s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 1.81 ns a byte of output at 4 threads (CPU, summed over them), 1.52 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3218.8 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

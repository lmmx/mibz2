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

The latest record: [`4e16f51`](<https://github.com/lmmx/mibz2/commit/4e16f51447db5de00dfe1b5d7a854b1b9794f120>) (2026-12-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52648821840>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.190 s | 1,106 | 4.0 | 4.45× (4.30–4.60) | 11.18× (10.82–11.55) | 11.89× (11.62–12.17) | 13.64× (13.22–14.07) | 11.93× (11.54–12.32) | 12.28× (11.96–12.61) | 11.56× (11.19–11.95) | 3.49× (3.38–3.60) | 4.05× (3.94–4.17) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.104 s | 2,020 | 4.0 | 4.83× (4.68–5.00) | 10.96× (10.56–11.37) | 13.02× (12.58–13.47) | 13.40× (13.00–13.81) | 12.04× (11.48–12.62) | 22.42× (21.89–22.96) | 21.11× (20.59–21.64) | 6.37× (6.23–6.52) | 7.39× (7.26–7.53) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.083 s | 2,542 | 5.4 | 5.31× (5.06–5.58) | 8.24× (8.05–8.43) | 10.93× (10.46–11.41) | 9.96× (9.71–10.22) | 9.93× (9.67–10.19) | 28.23× (27.57–28.91) | 26.58× (25.97–27.21) | 8.02× (7.84–8.20) | 9.31× (9.07–9.56) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,562 | 3.1 | 0.64× (0.63–0.66) | 4.00× (3.92–4.09) | 5.15× (4.96–5.35) | 4.37× (3.94–4.84) | 7.46× (7.31–7.61) | 3.11× (3.05–3.18) | 3.11× (3.07–3.16) | 1.14× (1.11–1.16) | 2.41× (2.35–2.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,370 | 3.7 | 0.51× (0.49–0.53) | 2.98× (2.75–3.23) | 5.75× (5.56–5.95) | 3.66× (3.55–3.78) | 6.30× (6.10–6.51) | 2.70× (2.60–2.80) | 2.70× (2.62–2.78) | 0.98× (0.95–1.02) | 2.09× (2.02–2.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,282 | 3.8 | 0.49× (0.38–0.62) | 2.73× (2.14–3.50) | 5.13× (4.32–6.10) | 3.21× (2.69–3.83) | 5.82× (4.81–7.05) | 2.41× (2.03–2.86) | 2.41× (2.02–2.87) | 0.88× (0.74–1.05) | 1.86× (1.57–2.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.016 s | 1,214 | 3.9 | 3.27× (3.20–3.34) | 4.13× (3.86–4.41) | 4.93× (4.69–5.17) | 5.33× (5.23–5.43) | 6.21× (5.99–6.43) | 3.53× (3.41–3.65) | 2.97× (2.87–3.08) | 2.49× (2.43–2.55) | 3.80× (3.70–3.91) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.013 s | 1,452 | 5.8 | 1.97× (1.70–2.28) | 2.78× (2.39–3.24) | 3.89× (3.34–4.53) | 3.45× (2.99–3.98) | 5.29× (4.54–6.16) | 3.83× (3.33–4.41) | 3.23× (2.79–3.74) | 2.70× (2.33–3.13) | 4.13× (3.55–4.81) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.016 s | 1,233 | 10.9 | 1.79× (1.66–1.92) | 2.04× (1.87–2.22) | 2.98× (2.73–3.26) | 2.26× (2.02–2.53) | 4.51× (4.11–4.96) | 3.61× (3.30–3.95) | 3.04× (2.79–3.31) | 2.54× (2.36–2.74) | 3.89× (3.58–4.23) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.076 s | 105 | 42.0 | 1.46× (1.44–1.47) | 3.30× (3.24–3.35) | 2.99× (2.95–3.02) | 2.88× (2.85–2.92) | 3.34× (3.19–3.51) | 3.72× (3.64–3.80) | 3.71× (3.61–3.83) | 1.40× (1.38–1.42) | 1.63× (1.59–1.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.047 s | 169 | 47.2 | 1.40× (1.29–1.51) | 3.00× (2.79–3.23) | 2.77× (2.59–2.96) | 3.60× (3.31–3.92) | 3.26× (3.06–3.48) | 5.83× (5.43–6.26) | 5.83× (5.40–6.30) | 2.20× (2.06–2.35) | 2.56× (2.37–2.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.038 s | 211 | 62.7 | 1.44× (1.42–1.46) | 2.76× (2.69–2.82) | 2.71× (2.58–2.85) | 3.25× (3.11–3.39) | 3.49× (3.42–3.57) | 7.39× (7.13–7.67) | 7.39× (7.06–7.74) | 2.79× (2.71–2.87) | 3.24× (3.12–3.36) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.081 s | 119 | 37.1 | 1.57× (1.53–1.60) | 3.88× (3.81–3.95) | 3.19× (3.11–3.27) | 3.25× (3.17–3.33) | 3.67× (3.61–3.74) | 4.68× (4.60–4.77) | 5.00× (4.86–5.14) | 1.72× (1.63–1.82) | 1.91× (1.85–1.97) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.049 s | 197 | 41.8 | 1.46× (1.37–1.55) | 3.83× (3.38–4.33) | 3.09× (2.96–3.21) | 4.15× (3.95–4.36) | 3.63× (3.48–3.79) | 7.60× (7.21–8.01) | 8.12× (7.65–8.61) | 2.80× (2.59–3.02) | 3.10× (2.93–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.044 s | 220 | 60.4 | 1.55× (1.46–1.65) | 2.86× (2.71–3.02) | 2.75× (2.65–2.85) | 3.67× (3.52–3.83) | 3.41× (3.27–3.56) | 8.84× (8.50–9.20) | 9.45× (8.97–9.95) | 3.25× (3.04–3.48) | 3.61× (3.42–3.81) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,235 | 4.2 | 0.74× (0.72–0.76) | 3.82× (3.71–3.93) | 5.29× (5.12–5.47) | 3.88× (3.55–4.25) | 8.61× (8.39–8.84) | 2.79× (2.70–2.88) | 2.80× (2.73–2.87) | 1.18× (1.16–1.20) | 2.56× (2.48–2.63) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 990 | 5.5 | 0.53× (0.48–0.59) | 3.06× (2.96–3.16) | 5.27× (5.10–5.45) | 3.00× (2.91–3.09) | 7.03× (6.50–7.61) | 2.23× (2.13–2.32) | 2.23× (2.16–2.31) | 0.94× (0.92–0.96) | 2.04× (1.98–2.11) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 922 | 5.6 | 0.48× (0.47–0.49) | 2.86× (2.80–2.92) | 4.90× (4.79–5.02) | 2.84× (2.78–2.90) | 6.32× (6.20–6.45) | 2.07× (2.03–2.12) | 2.08× (2.04–2.13) | 0.88× (0.86–0.89) | 1.90× (1.86–1.94) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.037 s | 434 | 10.4 | 2.22× (2.16–2.28) | 5.04× (4.90–5.18) | 5.51× (5.35–5.67) | 5.75× (5.57–5.93) | 6.00× (5.88–6.13) | 5.91× (5.77–6.05) | 5.59× (5.42–5.77) | 1.94× (1.89–1.98) | 2.29× (2.21–2.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.029 s | 554 | 14.2 | 1.82× (1.66–2.00) | 3.75× (3.54–3.98) | 4.66× (4.49–4.85) | 4.92× (4.65–5.21) | 5.06× (4.86–5.27) | 7.69× (7.39–8.00) | 7.28× (6.94–7.64) | 2.52× (2.43–2.62) | 2.98× (2.86–3.11) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.026 s | 615 | 23.8 | 1.64× (1.54–1.74) | 2.83× (2.63–3.04) | 3.74× (3.54–3.96) | 3.82× (3.63–4.01) | 4.35× (4.14–4.58) | 8.25× (7.90–8.63) | 7.81× (7.40–8.24) | 2.71× (2.58–2.84) | 3.20× (3.01–3.40) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.42× (4.27–4.56) | 11.07× (10.72–11.44) | 11.78× (11.51–12.06) | 13.53× (13.12–13.96) | 11.83× (11.45–12.22) | 12.18× (11.86–12.51) | 11.47× (11.10–11.85) | 3.47× (3.36–3.58) | 4.00× (3.88–4.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.60× (4.47–4.74) | 11.41× (11.15–11.68) | 12.00× (11.74–12.26) | 14.10× (13.77–14.44) | 12.11× (11.61–12.62) | 12.03× (11.85–12.22) | 11.33× (11.13–11.54) | 3.43× (3.38–3.47) | 3.95× (3.90–4.00) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.71× (5.46–5.98) | 10.17× (9.92–10.43) | 11.50× (11.00–12.02) | 12.40× (12.07–12.74) | 10.73× (10.51–10.96) | 9.01× (8.75–9.27) | 8.48× (8.25–8.72) | 2.56× (2.49–2.64) | 2.96× (2.85–3.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.67–0.70) | 3.44× (3.38–3.51) | 4.32× (4.26–4.38) | 3.99× (3.61–4.41) | 6.74× (6.61–6.87) | 2.87× (2.81–2.93) | 2.88× (2.84–2.92) | 1.12× (1.09–1.15) | 2.07× (2.03–2.11) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.53–0.58) | 2.73× (2.60–2.87) | 4.81× (4.70–4.91) | 3.26× (3.17–3.36) | 5.52× (5.34–5.71) | 2.41× (2.33–2.49) | 2.41× (2.35–2.48) | 0.94× (0.91–0.97) | 1.73× (1.69–1.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.40–0.66) | 2.83× (2.16–3.71) | 4.33× (3.62–5.18) | 2.92× (2.43–3.50) | 5.19× (4.26–6.32) | 2.20× (1.83–2.63) | 2.20× (1.83–2.64) | 0.86× (0.71–1.03) | 1.58× (1.31–1.90) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.07× (3.01–3.14) | 3.68× (3.51–3.85) | 4.29× (4.17–4.42) | 4.96× (4.84–5.08) | 5.76× (5.54–5.99) | 3.31× (3.19–3.44) | 2.80× (2.70–2.91) | 2.36× (2.30–2.42) | 3.17× (3.09–3.25) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.09× (1.79–2.43) | 2.49× (2.12–2.92) | 2.94× (2.55–3.39) | 3.27× (2.82–3.79) | 3.77× (3.23–4.41) | 2.08× (1.80–2.39) | 1.76× (1.51–2.05) | 1.48× (1.27–1.72) | 1.99× (1.71–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.00× (1.87–2.14) | 1.77× (1.63–1.92) | 2.21× (2.03–2.40) | 2.13× (1.94–2.34) | 2.39× (2.19–2.60) | 1.15× (1.05–1.26) | 0.97× (0.89–1.06) | 0.82× (0.77–0.87) | 1.10× (1.02–1.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.45× (1.44–1.46) | 3.18× (3.14–3.22) | 2.88× (2.83–2.93) | 2.85× (2.81–2.88) | 3.30× (3.14–3.46) | 3.66× (3.58–3.74) | 3.66× (3.55–3.76) | 1.39× (1.37–1.41) | 1.54× (1.52–1.57) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.37× (1.28–1.46) | 2.92× (2.70–3.16) | 2.52× (2.33–2.72) | 3.32× (3.08–3.58) | 2.84× (2.65–3.04) | 3.17× (2.93–3.44) | 3.17× (2.90–3.47) | 1.21× (1.12–1.30) | 1.34× (1.24–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.53× (1.50–1.57) | 2.81× (2.73–2.88) | 2.33× (2.24–2.43) | 3.08× (2.97–3.19) | 2.89× (2.82–2.96) | 2.44× (2.33–2.56) | 2.44× (2.29–2.60) | 0.93× (0.89–0.97) | 1.03× (0.99–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.52–1.59) | 3.77× (3.71–3.84) | 3.10× (3.04–3.17) | 3.20× (3.13–3.28) | 3.62× (3.56–3.69) | 4.61× (4.53–4.69) | 4.92× (4.78–5.07) | 1.71× (1.62–1.81) | 1.83× (1.79–1.88) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.44–1.55) | 3.53× (3.47–3.58) | 2.83× (2.77–2.88) | 3.94× (3.85–4.03) | 3.27× (3.22–3.32) | 4.10× (4.02–4.18) | 4.38× (4.24–4.52) | 1.52× (1.43–1.62) | 1.63× (1.58–1.67) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.67× (1.56–1.77) | 3.14× (3.04–3.24) | 2.42× (2.33–2.52) | 3.35× (3.23–3.47) | 3.04× (2.92–3.16) | 2.89× (2.79–3.00) | 3.09× (2.92–3.26) | 1.07× (0.99–1.16) | 1.15× (1.09–1.21) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.77–0.80) | 2.94× (2.87–3.01) | 3.93× (3.83–4.03) | 3.43× (3.13–3.77) | 7.41× (7.17–7.67) | 2.52× (2.43–2.61) | 2.52× (2.45–2.59) | 1.16× (1.13–1.18) | 1.75× (1.69–1.80) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.52–0.67) | 2.21× (2.15–2.28) | 3.82× (3.74–3.90) | 2.60× (2.53–2.68) | 5.80× (5.37–6.25) | 1.92× (1.84–1.99) | 1.92× (1.86–1.98) | 0.88× (0.86–0.90) | 1.33× (1.28–1.38) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.53) | 2.26× (2.21–2.32) | 3.66× (3.59–3.73) | 2.57× (2.50–2.63) | 5.45× (5.33–5.57) | 1.87× (1.83–1.91) | 1.87× (1.83–1.92) | 0.86× (0.84–0.88) | 1.30× (1.26–1.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.17× (2.11–2.23) | 4.75× (4.64–4.88) | 5.19× (5.05–5.35) | 5.55× (5.38–5.72) | 5.80× (5.68–5.91) | 5.70× (5.57–5.83) | 5.40× (5.23–5.57) | 1.90× (1.86–1.94) | 2.12× (2.08–2.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.80× (1.66–1.94) | 3.66× (3.51–3.82) | 4.01× (3.91–4.10) | 4.62× (4.52–4.72) | 4.30× (4.19–4.42) | 4.09× (3.97–4.21) | 3.87× (3.72–4.03) | 1.36× (1.31–1.41) | 1.52× (1.47–1.58) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.67× (1.58–1.75) | 2.85× (2.70–3.00) | 3.13× (3.00–3.27) | 3.41× (3.32–3.51) | 3.23× (3.15–3.32) | 2.49× (2.43–2.55) | 2.36× (2.28–2.44) | 0.83× (0.81–0.85) | 0.93× (0.91–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.53× (0.51–0.55) | 1.59× (1.58–1.59) | 1.30× (1.28–1.32) | 17.95× (17.90–18.01) | 0.45× (0.44–0.45) | 0.47× (0.46–0.48) | 0.70× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 28 MB | 0.70× (0.69–0.71) | 1.05× (0.90–1.22) | 1.41× (1.39–1.43) | 1.20× (1.18–1.22) | 11.26× (11.13–11.39) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.87) | 1.26× (1.06–1.49) | 1.50× (1.48–1.52) | 1.32× (1.30–1.34) | 8.73× (8.62–8.84) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.80) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.24× (0.23–0.25) | 0.17× (0.17–0.17) | 1.92× (1.91–1.93) | 0.91× (0.91–0.92) | 4.77× (4.75–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.18) | 1.91× (1.91–1.92) | 0.91× (0.91–0.92) | 4.74× (4.73–4.75) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.55–0.59) | 2.15× (2.14–2.16) | 0.86× (0.85–0.86) | 10.14× (10.10–10.19) | 0.85× (0.84–0.85) | 0.87× (0.86–0.88) | 0.96× (0.95–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.67× (0.66–0.69) | 0.65× (0.60–0.70) | 1.56× (1.51–1.62) | 0.80× (0.77–0.82) | 5.66× (5.47–5.87) | 0.47× (0.45–0.49) | 0.49× (0.47–0.50) | 0.53× (0.51–0.55) | 0.26× (0.25–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.66× (0.63–0.70) | 0.69× (0.63–0.75) | 1.19× (1.13–1.25) | 0.74× (0.70–0.77) | 3.47× (3.29–3.65) | 0.28× (0.26–0.29) | 0.29× (0.27–0.30) | 0.31× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.76–0.76) | 5.27× (5.26–5.29) | 0.35× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.56–0.59) | 0.43× (0.39–0.47) | 1.03× (1.01–1.05) | 0.84× (0.83–0.86) | 3.59× (3.52–3.66) | 0.23× (0.23–0.24) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.70× (0.68–0.71) | 0.48× (0.48–0.49) | 0.92× (0.91–0.94) | 0.87× (0.85–0.90) | 2.69× (2.66–2.72) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.85–0.86) | 5.31× (5.30–5.32) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.53–0.55) | 0.41× (0.38–0.44) | 0.95× (0.93–0.97) | 0.81× (0.78–0.85) | 3.27× (3.19–3.35) | 0.21× (0.21–0.22) | 0.22× (0.21–0.23) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.65× (0.63–0.68) | 0.49× (0.46–0.52) | 0.84× (0.82–0.86) | 0.86× (0.82–0.90) | 2.44× (2.38–2.50) | 0.15× (0.15–0.16) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.27× (0.26–0.28) | 1.26× (1.25–1.26) | 0.91× (0.91–0.92) | 6.31× (6.28–6.33) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.30× (0.29–0.31) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.89× (0.88–0.89) | 6.04× (6.02–6.06) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.81–1.82) | 0.88× (0.88–0.89) | 6.02× (6.00–6.05) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.41× (0.41–0.42) | 1.50× (1.50–1.50) | 0.73× (0.73–0.74) | 6.96× (6.95–6.97) | 0.44× (0.44–0.44) | 0.46× (0.46–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.50× (0.47–0.52) | 0.46× (0.41–0.51) | 1.10× (1.03–1.17) | 0.74× (0.70–0.79) | 3.63× (3.45–3.82) | 0.23× (0.22–0.24) | 0.24× (0.23–0.25) | 0.36× (0.34–0.37) | 0.17× (0.16–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.50× (0.47–0.54) | 0.93× (0.91–0.95) | 0.77× (0.75–0.79) | 2.38× (2.33–2.43) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 1,106 | 0.91 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 2,020 | 0.93 | 1.01× (0.98–1.04) | 91% | 1.04× (1.03–1.06) | 1.05× (1.02–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 2,542 | 1.24 | 1.35× (1.30–1.40) | 57% | 1.24× (1.20–1.29) | 1.75× (1.63–1.88) |

**Best:** mibz2 at 4 threads (2,542 MB/s); lbzip2 at 4 threads (310 MB/s); pbz2 at 4 threads (491 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.98, mibz2 4t 1.17, lbzip2 1t 0.07, lbzip2 2t 0.31, lbzip2 4t 0.40, pbz2 1t 0.00, pbz2 2t 0.45, pbz2 4t 0.55. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 19%, mibz2 4t 23%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.15 | 0.01 | 0.06 | 0.083 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4328 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 36.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.67 | 9.9% |
| MTF + RLE2 | 1.48 | 21.7% |
| T-vector build | 1.32 | 19.3% |
| walk (the one each build uses) | 2.98 | 43.6% |
| of which: segment assembly | 0.13 | 1.9% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.26 | 3.7% |
| **total** | 6.83 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.300 | 0.716 | (in its total) | 2.34× (2.26–2.42) |  |
| walk | 0.635 | 1.606 | (in its total) | 2.48× (2.37–2.60) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.029 | 0.030 | (in its total) | 1.03× (0.94–1.12) |  |
| inverse BWT, total | 0.964 | 2.354 | 1.334 | 2.39× (2.29–2.50) | 1.36× (1.31–1.41) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 27m38s ± 3m24s |
| 4 threads | 12m01s ± 1m43s |
| 4 threads, the sample's overlap gap as a fixed cost | 5m47s ± 54.1s |
| the scanner alone (its serial part) | 4m22s ± 0.00s |
| the workers alone, over 4 | 5m47s ± 54.1s |

At 4 threads the workers bound it. Per byte: the scanner 2.5 ns a byte of bz2, the workers 0.76 ns a byte of output at 4 threads (CPU, summed over them), 0.76 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4327.6 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

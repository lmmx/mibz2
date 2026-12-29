# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`8035032`](<https://github.com/lmmx/mibz2/commit/80350326291c860a5082c145cd789277a037312d>) (2026-12-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52533437901>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.246 s | 853 | 4.4 | 4.97× (4.93–5.01) | 11.39× (11.30–11.48) | 11.81× (11.70–11.92) | 13.42× (13.31–13.52) | 11.81× (11.72–11.90) | 12.36× (12.28–12.45) | 11.69× (11.61–11.78) | 3.69× (3.66–3.71) | 4.12× (4.09–4.15) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.134 s | 1,564 | 4.4 | 5.36× (5.23–5.50) | 11.02× (10.68–11.37) | 12.60× (12.35–12.86) | 13.14× (12.81–13.47) | 11.54× (11.28–11.80) | 22.61× (22.05–23.18) | 21.39× (20.85–21.93) | 6.74× (6.57–6.91) | 7.53× (7.35–7.72) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.104 s | 2,012 | 6.1 | 5.54× (5.44–5.65) | 8.37× (8.15–8.59) | 10.11× (9.91–10.31) | 9.96× (9.82–10.10) | 9.81× (9.66–9.96) | 29.20× (28.81–29.59) | 27.62× (27.24–28.00) | 8.70× (8.59–8.82) | 9.73× (9.59–9.87) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,356 | 3.0 | 0.69× (0.68–0.70) | 4.16× (4.10–4.22) | 5.55× (5.47–5.62) | 4.33× (4.26–4.40) | 7.43× (7.33–7.53) | 3.23× (3.18–3.28) | 3.22× (3.18–3.27) | 1.15× (1.13–1.18) | 2.33× (2.10–2.59) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,163 | 3.6 | 0.56× (0.55–0.57) | 2.99× (2.93–3.05) | 5.99× (5.88–6.11) | 3.75× (3.67–3.83) | 6.26× (6.15–6.38) | 2.78× (2.72–2.84) | 2.78× (2.72–2.83) | 0.99× (0.97–1.02) | 2.01× (1.81–2.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,130 | 3.7 | 0.54× (0.53–0.55) | 2.87× (2.79–2.95) | 5.73× (5.56–5.89) | 3.59× (3.49–3.69) | 6.06× (5.88–6.25) | 2.66× (2.58–2.73) | 2.65× (2.58–2.73) | 0.95× (0.92–0.98) | 1.92× (1.72–2.14) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 848 | 4.7 | 3.09× (3.05–3.12) | 3.52× (3.48–3.55) | 4.40× (4.36–4.45) | 4.69× (4.65–4.74) | 5.16× (5.10–5.22) | 3.19× (3.14–3.24) | 2.60× (2.57–2.62) | 2.38× (2.36–2.40) | 3.50× (3.47–3.54) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,240 | 6.0 | 2.56× (2.29–2.87) | 3.17× (2.90–3.46) | 4.71× (4.23–5.24) | 3.85× (3.56–4.17) | 5.52× (5.10–5.96) | 4.49× (4.16–4.86) | 3.66× (3.39–3.95) | 3.36× (3.10–3.63) | 4.94× (4.57–5.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,032 | 11.9 | 2.01× (1.90–2.12) | 2.00× (1.78–2.25) | 3.24× (3.02–3.46) | 2.37× (2.23–2.51) | 4.36× (4.11–4.64) | 3.91× (3.70–4.14) | 3.19× (3.03–3.35) | 2.92× (2.77–3.08) | 4.30× (4.08–4.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 45.8 | 1.55× (1.54–1.56) | 3.02× (3.01–3.04) | 2.73× (2.66–2.81) | 2.86× (2.84–2.88) | 3.15× (3.14–3.17) | 3.38× (3.36–3.40) | 3.49× (3.47–3.51) | 1.40× (1.40–1.41) | 1.58× (1.54–1.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.059 s | 136 | 50.0 | 1.46× (1.42–1.51) | 2.80× (2.69–2.91) | 2.74× (2.66–2.82) | 3.62× (3.44–3.81) | 3.31× (3.20–3.42) | 5.58× (5.41–5.76) | 5.75× (5.58–5.93) | 2.32× (2.24–2.39) | 2.60× (2.51–2.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 167 | 66.2 | 1.55× (1.52–1.59) | 2.52× (2.43–2.60) | 2.51× (2.39–2.65) | 3.08× (3.00–3.16) | 3.40× (3.30–3.49) | 6.93× (6.77–7.10) | 7.14× (6.94–7.35) | 2.88× (2.81–2.95) | 3.23× (3.16–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.107 s | 89 | 41.9 | 1.64× (1.54–1.74) | 3.32× (3.12–3.53) | 2.86× (2.69–3.04) | 3.03× (2.85–3.22) | 3.36× (3.16–3.58) | 3.98× (3.76–4.22) | 4.28× (4.03–4.55) | 1.62× (1.52–1.72) | 1.93× (1.81–2.05) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 152 | 45.7 | 1.58× (1.56–1.61) | 3.27× (3.12–3.42) | 2.97× (2.86–3.08) | 4.15× (4.03–4.26) | 3.58× (3.51–3.66) | 6.99× (6.87–7.11) | 7.52× (7.38–7.65) | 2.84× (2.79–2.89) | 3.38× (3.33–3.45) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 62.6 | 1.66× (1.59–1.72) | 2.57× (2.47–2.68) | 2.59× (2.50–2.69) | 3.53× (3.38–3.68) | 3.26× (3.14–3.38) | 8.06× (7.79–8.35) | 8.66× (8.36–8.98) | 3.27× (3.16–3.39) | 3.90× (3.77–4.04) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,081 | 4.1 | 0.79× (0.79–0.80) | 4.41× (4.37–4.46) | 5.55× (5.49–5.61) | 3.95× (3.91–3.98) | 8.59× (8.43–8.76) | 2.91× (2.88–2.94) | 2.96× (2.93–2.99) | 1.19× (1.19–1.20) | 2.22× (2.19–2.24) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 873 | 5.2 | 0.56× (0.55–0.57) | 2.69× (2.66–2.72) | 5.40× (5.35–5.46) | 3.20× (3.18–3.23) | 6.98× (6.85–7.12) | 2.35× (2.33–2.38) | 2.39× (2.37–2.42) | 0.97× (0.95–0.98) | 1.79× (1.78–1.81) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 820 | 5.3 | 0.52× (0.50–0.55) | 2.48× (2.38–2.59) | 4.97× (4.76–5.19) | 2.97× (2.84–3.10) | 6.35× (6.11–6.60) | 2.16× (2.07–2.26) | 2.20× (2.10–2.30) | 0.89× (0.85–0.93) | 1.65× (1.58–1.72) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.048 s | 332 | 11.5 | 2.34× (2.32–2.37) | 4.69× (4.63–4.76) | 5.34× (5.25–5.43) | 5.63× (5.57–5.68) | 5.76× (5.70–5.82) | 5.56× (5.51–5.61) | 5.47× (5.42–5.52) | 1.92× (1.90–1.93) | 2.31× (2.27–2.35) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 431 | 15.6 | 1.68× (1.59–1.78) | 3.46× (3.31–3.61) | 4.22× (4.00–4.44) | 4.75× (4.45–5.07) | 4.74× (4.50–4.98) | 7.21× (6.87–7.56) | 7.10× (6.77–7.45) | 2.49× (2.37–2.61) | 3.00× (2.86–3.14) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 500 | 25.0 | 1.72× (1.66–1.79) | 2.66× (2.53–2.80) | 3.56× (3.47–3.66) | 4.00× (3.80–4.20) | 4.22× (4.11–4.33) | 8.30× (8.09–8.51) | 8.17× (7.97–8.38) | 2.86× (2.80–2.93) | 3.45× (3.32–3.58) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.94× (4.91–4.98) | 11.31× (11.22–11.40) | 11.71× (11.61–11.82) | 13.33× (13.23–13.44) | 11.74× (11.65–11.82) | 12.28× (12.20–12.37) | 11.62× (11.53–11.71) | 3.67× (3.64–3.70) | 4.07× (4.04–4.10) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.03× (4.97–5.10) | 11.39× (11.30–11.47) | 11.88× (11.79–11.97) | 13.82× (13.68–13.97) | 11.64× (11.58–11.71) | 12.12× (12.02–12.23) | 11.47× (11.38–11.56) | 3.62× (3.59–3.65) | 4.02× (3.99–4.05) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.78× (5.70–5.88) | 9.67× (9.58–9.76) | 10.34× (10.24–10.44) | 11.74× (11.65–11.83) | 10.12× (10.02–10.23) | 8.83× (8.76–8.90) | 8.35× (8.27–8.43) | 2.64× (2.61–2.66) | 2.92× (2.90–2.95) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.47× (3.42–3.52) | 4.64× (4.56–4.71) | 3.98× (3.92–4.05) | 6.75× (6.66–6.85) | 3.00× (2.95–3.04) | 2.99× (2.95–3.03) | 1.14× (1.12–1.16) | 1.95× (1.92–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.61) | 2.80× (2.76–2.84) | 5.02× (4.92–5.12) | 3.38× (3.32–3.44) | 5.56× (5.47–5.66) | 2.51× (2.47–2.56) | 2.51× (2.47–2.55) | 0.95× (0.93–0.98) | 1.64× (1.61–1.67) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.58) | 2.98× (2.90–3.06) | 4.86× (4.71–5.02) | 3.31× (3.21–3.40) | 5.48× (5.32–5.65) | 2.46× (2.39–2.53) | 2.45× (2.38–2.52) | 0.93× (0.91–0.96) | 1.60× (1.55–1.65) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.92–2.97) | 3.22× (3.18–3.25) | 3.80× (3.76–3.83) | 4.44× (4.40–4.48) | 4.87× (4.82–4.93) | 3.04× (3.00–3.08) | 2.49× (2.46–2.51) | 2.29× (2.27–2.31) | 3.00× (2.96–3.04) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.51× (2.38–2.66) | 2.73× (2.62–2.84) | 3.59× (3.50–3.69) | 3.61× (3.53–3.69) | 3.90× (3.80–3.99) | 2.35× (2.28–2.41) | 1.92× (1.88–1.97) | 1.77× (1.72–1.81) | 2.32× (2.26–2.38) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.15–2.22) | 1.86× (1.80–1.93) | 2.43× (2.37–2.49) | 2.24× (2.19–2.28) | 2.32× (2.27–2.37) | 1.20× (1.18–1.23) | 0.98× (0.97–1.00) | 0.91× (0.89–0.92) | 1.19× (1.16–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.54× (1.54–1.55) | 2.90× (2.89–2.92) | 2.67× (2.60–2.74) | 2.83× (2.81–2.85) | 3.11× (3.10–3.13) | 3.34× (3.32–3.36) | 3.44× (3.42–3.46) | 1.40× (1.39–1.40) | 1.54× (1.53–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.47–1.49) | 2.82× (2.79–2.84) | 2.50× (2.48–2.51) | 3.42× (3.40–3.44) | 2.93× (2.91–2.95) | 3.07× (3.04–3.09) | 3.16× (3.14–3.18) | 1.28× (1.27–1.29) | 1.41× (1.41–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.63–1.76) | 2.64× (2.59–2.68) | 2.22× (2.19–2.26) | 3.06× (3.01–3.10) | 2.88× (2.84–2.91) | 2.32× (2.29–2.35) | 2.39× (2.36–2.42) | 0.97× (0.96–0.98) | 1.07× (1.06–1.08) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.63× (1.53–1.73) | 3.23× (3.03–3.44) | 2.79× (2.63–2.97) | 3.00× (2.82–3.19) | 3.33× (3.13–3.53) | 3.94× (3.71–4.17) | 4.23× (3.98–4.49) | 1.61× (1.51–1.71) | 1.86× (1.75–1.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.59× (1.58–1.60) | 3.16× (3.13–3.19) | 2.72× (2.68–2.75) | 3.81× (3.76–3.85) | 3.18× (3.14–3.21) | 3.69× (3.66–3.73) | 3.96× (3.92–4.01) | 1.51× (1.49–1.52) | 1.74× (1.73–1.76) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.87× (1.80–1.94) | 2.95× (2.89–3.01) | 2.35× (2.30–2.40) | 3.34× (3.28–3.39) | 3.05× (3.00–3.09) | 2.70× (2.66–2.74) | 2.90× (2.87–2.93) | 1.10× (1.09–1.12) | 1.28× (1.26–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.03× (2.99–3.06) | 4.17× (4.13–4.21) | 3.49× (3.46–3.52) | 7.42× (7.28–7.56) | 2.61× (2.59–2.64) | 2.66× (2.63–2.68) | 1.17× (1.16–1.17) | 1.69× (1.66–1.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.60× (0.60–0.61) | 2.34× (2.31–2.37) | 4.08× (4.02–4.14) | 2.82× (2.79–2.84) | 5.88× (5.77–5.98) | 2.05× (2.03–2.07) | 2.08× (2.06–2.11) | 0.92× (0.90–0.93) | 1.33× (1.31–1.34) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.54–0.58) | 2.40× (2.31–2.48) | 3.91× (3.75–4.07) | 2.72× (2.61–2.83) | 5.58× (5.39–5.77) | 1.97× (1.89–2.04) | 2.00× (1.93–2.08) | 0.88× (0.84–0.91) | 1.27× (1.22–1.32) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.30× (2.28–2.32) | 4.54× (4.50–4.58) | 5.09× (5.00–5.19) | 5.47× (5.42–5.52) | 5.60× (5.55–5.65) | 5.41× (5.36–5.45) | 5.32× (5.28–5.37) | 1.89× (1.87–1.90) | 2.09× (2.08–2.11) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.78× (1.75–1.81) | 3.50× (3.45–3.55) | 3.89× (3.82–3.97) | 4.61× (4.53–4.70) | 4.23× (4.16–4.31) | 3.98× (3.92–4.05) | 3.92× (3.86–3.99) | 1.39× (1.37–1.42) | 1.54× (1.52–1.57) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.84× (1.78–1.90) | 2.69× (2.62–2.77) | 3.03× (2.96–3.11) | 3.43× (3.34–3.52) | 3.24× (3.16–3.32) | 2.50× (2.44–2.57) | 2.46× (2.40–2.53) | 0.87× (0.85–0.90) | 0.97× (0.95–0.99) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.53× (0.51–0.56) | 1.59× (1.59–1.60) | 1.30× (1.29–1.30) | 18.05× (18.01–18.09) | 0.45× (0.45–0.45) | 0.47× (0.47–0.48) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.70× (0.69–0.71) | 1.01× (0.84–1.22) | 1.43× (1.40–1.45) | 1.21× (1.19–1.23) | 11.43× (11.29–11.58) | 0.28× (0.28–0.29) | 0.30× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.88) | 1.45× (1.21–1.74) | 1.50× (1.47–1.53) | 1.34× (1.30–1.37) | 8.90× (8.77–9.03) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.80× (4.79–4.82) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.91× (0.91–0.92) | 4.76× (4.75–4.78) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.56× (0.56–0.57) | 2.16× (2.14–2.17) | 0.85× (0.85–0.86) | 10.21× (10.14–10.29) | 0.85× (0.84–0.86) | 0.89× (0.88–0.90) | 0.96× (0.94–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.68× (0.66–0.71) | 0.65× (0.58–0.72) | 1.62× (1.57–1.67) | 0.82× (0.79–0.85) | 5.87× (5.68–6.07) | 0.49× (0.47–0.51) | 0.51× (0.49–0.53) | 0.55× (0.53–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.64× (0.60–0.69) | 0.69× (0.61–0.78) | 1.15× (1.08–1.22) | 0.71× (0.67–0.76) | 3.39× (3.20–3.60) | 0.27× (0.26–0.29) | 0.28× (0.27–0.30) | 0.31× (0.29–0.32) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.30× (5.28–5.31) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.57× (0.56–0.58) | 0.45× (0.42–0.49) | 1.03× (1.02–1.05) | 0.84× (0.83–0.85) | 3.58× (3.54–3.63) | 0.23× (0.23–0.23) | 0.24× (0.24–0.24) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.70× (0.69–0.71) | 0.49× (0.49–0.50) | 0.93× (0.93–0.94) | 0.88× (0.86–0.90) | 2.72× (2.70–2.75) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.85–0.86) | 5.32× (5.31–5.33) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.54–0.55) | 0.40× (0.37–0.44) | 0.95× (0.94–0.97) | 0.82× (0.79–0.85) | 3.29× (3.23–3.35) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 49 MB | 0.66× (0.65–0.67) | 0.52× (0.49–0.55) | 0.87× (0.85–0.88) | 0.89× (0.86–0.92) | 2.51× (2.47–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.27× (0.25–0.28) | 1.25× (1.25–1.26) | 0.90× (0.90–0.91) | 6.28× (6.25–6.31) | 0.43× (0.42–0.43) | 0.44× (0.44–0.44) | 1.07× (1.06–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.24× (0.23–0.24) | 1.83× (1.82–1.84) | 0.89× (0.89–0.89) | 6.08× (6.06–6.11) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.02–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.88× (0.88–0.89) | 6.06× (6.04–6.09) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.03× (1.02–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.41× (0.41–0.42) | 1.51× (1.50–1.51) | 0.73× (0.72–0.74) | 6.98× (6.95–7.02) | 0.44× (0.44–0.44) | 0.46× (0.46–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.50–0.54) | 0.45× (0.40–0.51) | 1.16× (1.12–1.20) | 0.82× (0.78–0.85) | 3.87× (3.73–4.01) | 0.24× (0.24–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.52) | 0.45× (0.40–0.50) | 0.91× (0.89–0.93) | 0.75× (0.72–0.78) | 2.35× (2.30–2.40) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 853 | 1.18 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,564 | 1.19 | 1.01× (1.00–1.02) | 91% | 1.02× (1.01–1.03) | 1.03× (1.02–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 2,012 | 1.65 | 1.39× (1.37–1.41) | 59% | 1.19× (1.18–1.20) | 1.63× (1.60–1.66) |

**Best:** mibz2 at 4 threads (2,012 MB/s); lbzip2 at 4 threads (243 MB/s); pbz2 at 4 threads (365 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.00, mibz2 4t 1.18, lbzip2 1t 0.06, lbzip2 2t 0.29, lbzip2 4t 0.44, pbz2 1t 0.00, pbz2 2t 0.42, pbz2 4t 0.50. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 22%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.22 | 0.01 | 0.07 | 0.104 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 49.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.7% |
| MTF + RLE2 | 1.48 | 18.2% |
| T-vector build | 1.49 | 18.3% |
| walk (the one each build uses) | 4.09 | 50.2% |
| of which: segment assembly | 0.14 | 1.8% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.15 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.390 | 1.064 | (in its total) | 2.73× (2.71–2.74) |  |
| walk | 1.051 | 2.092 | (in its total) | 1.99× (1.98–2.00) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.036 | 0.042 | (in its total) | 1.13× (1.12–1.15) |  |
| inverse BWT, total | 1.478 | 3.199 | 1.888 | 2.16× (2.15–2.17) | 1.28× (1.27–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 35m48s ± 4m12s |
| 4 threads | 15m10s ± 2m08s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m02s ± 1m10s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m02s ± 1m10s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.05 ns a byte of output at 4 threads (CPU, summed over them), 0.98 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

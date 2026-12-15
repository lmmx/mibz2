# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3430/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d5957d1`](<https://github.com/lmmx/mibz2/commit/d5957d1aafcf41a98861955ac8c6ba12875508ef>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49516695533>)

Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.355 s | 591 | 5.9 | 4.54× (4.53–4.55) | 9.97× (9.93–10.01) | 11.48× (11.43–11.53) | 11.79× (11.73–11.85) | 10.84× (10.78–10.89) | 12.04× (12.00–12.08) | 10.91× (10.86–10.96) | 3.40× (3.38–3.42) | 3.40× (3.39–3.42) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.268 s | 783 | 8.6 | 3.39× (3.23–3.56) | 6.84× (6.57–7.12) | 8.80× (8.32–9.31) | 8.25× (7.90–8.62) | 7.50× (7.19–7.82) | 15.65× (15.02–16.29) | 14.18× (13.59–14.79) | 4.42× (4.24–4.61) | 4.42× (4.24–4.62) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.234 s | 898 | 14.9 | 3.69× (3.61–3.77) | 5.18× (5.06–5.30) | 6.93× (6.71–7.16) | 6.12× (5.96–6.28) | 6.17× (6.03–6.30) | 18.19× (17.90–18.49) | 16.48× (16.21–16.76) | 5.14× (5.06–5.23) | 5.14× (5.05–5.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,133 | 3.4 | 0.76× (0.74–0.77) | 3.48× (3.42–3.54) | 6.27× (6.16–6.38) | 4.04× (3.97–4.12) | 7.44× (7.32–7.57) | 3.12× (3.08–3.17) | 3.06× (3.01–3.11) | 1.30× (1.27–1.34) | 1.18× (1.16–1.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 939 | 4.1 | 0.61× (0.60–0.63) | 2.89× (2.83–2.96) | 6.65× (6.50–6.79) | 3.40× (3.33–3.47) | 6.13× (6.00–6.27) | 2.59× (2.53–2.65) | 2.54× (2.49–2.59) | 1.08× (1.04–1.13) | 0.98× (0.96–1.00) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 939 | 4.1 | 0.61× (0.60–0.63) | 2.87× (2.81–2.93) | 6.58× (6.45–6.72) | 3.36× (3.28–3.44) | 6.15× (6.01–6.29) | 2.57× (2.52–2.62) | 2.52× (2.47–2.56) | 1.07× (1.03–1.11) | 0.97× (0.95–0.99) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.034 s | 574 | 6.4 | 3.25× (3.21–3.29) | 3.59× (3.54–3.64) | 4.72× (4.66–4.79) | 4.46× (4.40–4.52) | 5.17× (5.12–5.22) | 4.09× (4.05–4.14) | 3.21× (3.16–3.25) | 2.30× (2.26–2.35) | 2.39× (2.36–2.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 834 | 7.8 | 2.53× (2.40–2.66) | 3.03× (2.87–3.19) | 4.52× (4.23–4.83) | 3.67× (3.50–3.85) | 5.41× (5.14–5.70) | 5.89× (5.59–6.19) | 4.61× (4.38–4.85) | 3.31× (3.14–3.50) | 3.43× (3.26–3.61) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 845 | 14.1 | 2.52× (2.45–2.59) | 2.22× (2.10–2.35) | 3.66× (3.50–3.82) | 2.59× (2.51–2.68) | 4.88× (4.74–5.01) | 5.98× (5.83–6.14) | 4.69× (4.58–4.80) | 3.37× (3.29–3.44) | 3.49× (3.40–3.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.125 s | 64 | 55.3 | 1.58× (1.56–1.60) | 3.00× (2.98–3.03) | 2.77× (2.74–2.80) | 2.81× (2.79–2.84) | 3.25× (3.23–3.27) | 3.69× (3.66–3.72) | 3.64× (3.61–3.66) | 1.45× (1.42–1.49) | 1.48× (1.45–1.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 111 | 58.9 | 1.57× (1.54–1.60) | 3.04× (2.89–3.19) | 2.85× (2.79–2.91) | 3.63× (3.58–3.68) | 3.55× (3.48–3.61) | 6.37× (6.28–6.46) | 6.28× (6.19–6.37) | 2.51× (2.45–2.56) | 2.56× (2.49–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.061 s | 132 | 84.7 | 1.85× (1.80–1.89) | 2.70× (2.62–2.78) | 2.71× (2.59–2.82) | 3.35× (3.23–3.48) | 3.60× (3.55–3.66) | 7.58× (7.43–7.73) | 7.47× (7.33–7.61) | 2.98× (2.88–3.09) | 3.04× (2.97–3.11) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.145 s | 66 | 53.4 | 1.59× (1.57–1.61) | 3.29× (3.26–3.33) | 2.88× (2.85–2.92) | 2.96× (2.94–2.98) | 3.40× (3.35–3.45) | 4.35× (4.31–4.39) | 4.43× (4.40–4.47) | 1.60× (1.57–1.62) | 1.69× (1.66–1.72) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.081 s | 119 | 56.5 | 1.53× (1.39–1.69) | 3.28× (3.12–3.44) | 2.85× (2.62–3.10) | 4.03× (3.67–4.43) | 3.51× (3.22–3.83) | 7.50× (6.86–8.20) | 7.65× (7.00–8.36) | 2.75× (2.51–3.02) | 2.91× (2.65–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.071 s | 135 | 85.0 | 1.94× (1.89–1.99) | 2.78× (2.67–2.90) | 2.66× (2.57–2.75) | 3.62× (3.50–3.74) | 3.40× (3.31–3.49) | 8.81× (8.60–9.03) | 8.98× (8.76–9.22) | 3.23× (3.14–3.33) | 3.42× (3.31–3.53) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 870 | 4.6 | 0.83× (0.81–0.84) | 3.56× (3.49–3.64) | 6.08× (5.94–6.23) | 3.66× (3.58–3.75) | 8.58× (8.39–8.77) | 2.79× (2.73–2.86) | 2.79× (2.74–2.84) | 1.26× (1.23–1.30) | 1.80× (1.76–1.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 680 | 6.0 | 0.64× (0.62–0.66) | 2.80× (2.76–2.85) | 5.47× (5.37–5.58) | 2.94× (2.89–2.99) | 6.75× (6.62–6.88) | 2.19× (2.15–2.23) | 2.19× (2.15–2.23) | 0.99× (0.96–1.02) | 1.41× (1.39–1.43) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 664 | 6.0 | 0.62× (0.60–0.64) | 2.73× (2.66–2.80) | 5.32× (5.18–5.46) | 2.83× (2.77–2.90) | 6.70× (6.33–7.08) | 2.13× (2.08–2.18) | 2.13× (2.08–2.17) | 0.96× (0.93–1.00) | 1.37× (1.34–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.065 s | 245 | 14.7 | 2.32× (2.30–2.34) | 4.45× (4.38–4.52) | 5.23× (5.16–5.30) | 5.31× (5.24–5.38) | 5.53× (5.45–5.60) | 5.73× (5.69–5.77) | 5.29× (5.23–5.35) | 1.82× (1.78–1.85) | 1.88× (1.86–1.89) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 355 | 18.8 | 1.74× (1.56–1.94) | 3.55× (3.23–3.90) | 4.25× (3.85–4.68) | 4.46× (3.98–5.00) | 4.67× (4.21–5.18) | 7.70× (6.96–8.53) | 7.11× (6.44–7.85) | 2.44× (2.20–2.71) | 2.52× (2.28–2.80) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 397 | 30.4 | 2.05× (1.98–2.13) | 2.88× (2.68–3.11) | 3.83× (3.67–4.00) | 4.08× (3.89–4.27) | 4.54× (4.38–4.71) | 9.20× (8.87–9.54) | 8.50× (8.19–8.82) | 2.92× (2.79–3.05) | 3.02× (2.91–3.13) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.52× (4.51–4.54) | 9.91× (9.87–9.95) | 11.41× (11.37–11.46) | 11.74× (11.68–11.79) | 10.79× (10.73–10.84) | 11.98× (11.94–12.02) | 10.86× (10.81–10.91) | 3.39× (3.37–3.41) | 3.37× (3.35–3.39) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.24× (3.18–3.31) | 6.99× (6.91–7.08) | 8.33× (8.22–8.43) | 8.49× (8.39–8.59) | 7.45× (7.39–7.52) | 8.21× (8.11–8.32) | 7.44× (7.36–7.53) | 2.32× (2.30–2.35) | 2.31× (2.28–2.34) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.46× (3.40–3.52) | 5.29× (5.21–5.38) | 6.39× (6.24–6.54) | 6.27× (6.15–6.40) | 5.68× (5.60–5.77) | 4.76× (4.71–4.81) | 4.31× (4.27–4.36) | 1.35× (1.33–1.36) | 1.34× (1.32–1.36) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.78× (0.76–0.80) | 3.15× (3.09–3.21) | 5.61× (5.51–5.72) | 3.75× (3.69–3.83) | 6.84× (6.73–6.96) | 2.93× (2.88–2.97) | 2.87× (2.82–2.92) | 1.27× (1.24–1.31) | 1.10× (1.08–1.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.64× (0.63–0.66) | 2.59× (2.54–2.64) | 5.89× (5.78–6.01) | 3.14× (3.08–3.20) | 5.57× (5.47–5.68) | 2.40× (2.35–2.45) | 2.35× (2.30–2.40) | 1.04× (1.00–1.09) | 0.90× (0.88–0.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.63× (0.61–0.64) | 2.94× (2.89–3.00) | 5.89× (5.79–5.99) | 3.14× (3.07–3.21) | 5.65× (5.53–5.76) | 2.41× (2.36–2.45) | 2.36× (2.32–2.40) | 1.05× (1.02–1.08) | 0.91× (0.89–0.92) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.14× (3.10–3.18) | 3.23× (3.18–3.27) | 4.46× (4.41–4.51) | 4.28× (4.22–4.34) | 4.96× (4.91–5.01) | 3.93× (3.89–3.98) | 3.09× (3.05–3.13) | 2.24× (2.20–2.28) | 2.22× (2.19–2.25) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.74× (2.69–2.79) | 2.84× (2.77–2.91) | 3.96× (3.89–4.03) | 3.61× (3.54–3.67) | 4.18× (4.12–4.25) | 3.22× (3.17–3.27) | 2.53× (2.48–2.57) | 1.83× (1.79–1.86) | 1.82× (1.79–1.85) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.70× (2.52–2.90) | 2.07× (1.98–2.16) | 2.98× (2.89–3.08) | 2.45× (2.38–2.52) | 2.77× (2.65–2.88) | 1.79× (1.73–1.86) | 1.41× (1.35–1.46) | 1.02× (0.98–1.06) | 1.01× (0.97–1.05) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.57× (1.55–1.59) | 2.92× (2.90–2.95) | 2.71× (2.68–2.74) | 2.79× (2.76–2.81) | 3.22× (3.20–3.24) | 3.65× (3.62–3.68) | 3.60× (3.58–3.62) | 1.45× (1.41–1.48) | 1.43× (1.40–1.46) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.56× (1.54–1.57) | 2.90× (2.87–2.93) | 2.61× (2.59–2.63) | 3.43× (3.40–3.45) | 3.10× (3.07–3.12) | 3.43× (3.41–3.45) | 3.38× (3.36–3.40) | 1.36× (1.33–1.39) | 1.34× (1.31–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.98× (1.93–2.03) | 2.76× (2.70–2.82) | 2.39× (2.31–2.48) | 3.12× (3.04–3.21) | 2.94× (2.85–3.04) | 2.41× (2.37–2.46) | 2.38× (2.33–2.42) | 0.96× (0.93–0.99) | 0.94× (0.92–0.97) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.56–1.60) | 3.22× (3.19–3.25) | 2.83× (2.81–2.86) | 2.94× (2.91–2.96) | 3.37× (3.32–3.41) | 4.30× (4.26–4.35) | 4.39× (4.36–4.42) | 1.59× (1.57–1.61) | 1.65× (1.62–1.67) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.57× (1.54–1.60) | 3.17× (3.13–3.22) | 2.73× (2.69–2.77) | 3.81× (3.75–3.88) | 3.21× (3.16–3.26) | 4.05× (3.97–4.13) | 4.13× (4.07–4.19) | 1.49× (1.47–1.52) | 1.55× (1.51–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 2.07× (2.03–2.11) | 2.91× (2.84–2.98) | 2.27× (2.21–2.33) | 3.26× (3.16–3.36) | 2.91× (2.84–2.99) | 2.70× (2.64–2.76) | 2.75× (2.69–2.82) | 1.00× (0.97–1.02) | 1.03× (1.01–1.06) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.86× (0.84–0.87) | 2.79× (2.74–2.84) | 4.71× (4.63–4.80) | 3.31× (3.25–3.38) | 7.57× (7.42–7.72) | 2.56× (2.51–2.60) | 2.56× (2.52–2.60) | 1.24× (1.21–1.27) | 1.02× (1.00–1.04) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.68× (0.66–0.70) | 2.20× (2.15–2.24) | 4.59× (4.48–4.70) | 2.68× (2.64–2.73) | 5.92× (5.81–6.03) | 1.99× (1.95–2.03) | 1.98× (1.95–2.02) | 0.96× (0.94–0.98) | 0.79× (0.77–0.81) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.64× (0.62–0.66) | 2.44× (2.38–2.50) | 4.49× (4.39–4.59) | 2.64× (2.59–2.70) | 5.97× (5.66–6.29) | 1.97× (1.93–2.00) | 1.96× (1.93–2.00) | 0.95× (0.92–0.98) | 0.78× (0.77–0.80) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.26–2.30) | 4.29× (4.24–4.33) | 5.02× (4.98–5.06) | 5.19× (5.12–5.26) | 5.40× (5.33–5.47) | 5.60× (5.56–5.64) | 5.17× (5.11–5.23) | 1.79× (1.76–1.83) | 1.75× (1.73–1.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.88× (1.84–1.91) | 3.50× (3.46–3.54) | 4.13× (4.06–4.21) | 4.51× (4.45–4.57) | 4.26× (4.21–4.32) | 4.35× (4.29–4.40) | 4.02× (3.95–4.08) | 1.39× (1.36–1.42) | 1.36× (1.34–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.13× (2.02–2.24) | 2.87× (2.79–2.95) | 3.33× (3.26–3.40) | 3.51× (3.44–3.59) | 3.47× (3.38–3.56) | 2.70× (2.64–2.76) | 2.50× (2.44–2.55) | 0.87× (0.84–0.89) | 0.84× (0.83–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.45× (0.45–0.45) | 1.69× (1.68–1.69) | 1.36× (1.35–1.36) | 19.07× (19.03–19.10) | 0.47× (0.46–0.48) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.37× (0.35–0.38) | 0.48× (0.39–0.60) | 0.74× (0.71–0.76) | 0.63× (0.61–0.65) | 5.94× (5.75–6.14) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.38× (0.36–0.40) | 0.53× (0.44–0.65) | 0.66× (0.62–0.70) | 0.59× (0.56–0.63) | 3.89× (3.68–4.12) | 0.09× (0.09–0.10) | 0.10× (0.09–0.11) | 0.15× (0.14–0.16) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.92× (0.91–0.92) | 0.91× (0.90–0.92) | 4.83× (4.81–4.85) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.92) | 4.80× (4.78–4.81) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.92) | 4.79× (4.78–4.81) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.54–0.58) | 2.20× (2.18–2.22) | 0.86× (0.85–0.87) | 10.37× (10.28–10.45) | 0.86× (0.85–0.87) | 0.89× (0.88–0.90) | 0.97× (0.96–0.98) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.67× (0.59–0.76) | 1.65× (1.60–1.71) | 0.85× (0.82–0.87) | 6.04× (5.84–6.25) | 0.50× (0.48–0.51) | 0.52× (0.50–0.53) | 0.56× (0.54–0.58) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.66–0.71) | 0.75× (0.71–0.79) | 1.21× (1.17–1.26) | 0.75× (0.73–0.78) | 3.61× (3.49–3.74) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.75× (0.74–0.75) | 5.28× (5.25–5.31) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.54–0.57) | 0.42× (0.39–0.46) | 0.99× (0.97–1.01) | 0.79× (0.76–0.82) | 3.43× (3.37–3.50) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.73× (0.71–0.74) | 0.51× (0.51–0.52) | 0.97× (0.96–0.98) | 0.92× (0.89–0.94) | 2.83× (2.79–2.87) | 0.18× (0.17–0.18) | 0.18× (0.18–0.18) | 0.27× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.84–0.85) | 5.31× (5.30–5.31) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 40 MB | 0.51× (0.50–0.52) | 0.40× (0.38–0.42) | 0.90× (0.89–0.92) | 0.77× (0.75–0.80) | 3.08× (3.03–3.13) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.15× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 48 MB | 0.68× (0.65–0.71) | 0.55× (0.51–0.59) | 0.89× (0.86–0.91) | 0.90× (0.85–0.96) | 2.56× (2.47–2.65) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.26) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.27× (1.27–1.27) | 0.91× (0.91–0.92) | 6.35× (6.34–6.37) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.09× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.89× (0.89–0.90) | 6.10× (6.08–6.12) | 0.41× (0.40–0.41) | 0.42× (0.41–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.90× (0.89–0.90) | 6.13× (6.09–6.16) | 0.41× (0.41–0.41) | 0.42× (0.41–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.53) | 0.74× (0.73–0.74) | 7.08× (7.07–7.09) | 0.44× (0.43–0.44) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.34–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.51–0.53) | 0.46× (0.43–0.49) | 1.16× (1.12–1.21) | 0.78× (0.75–0.80) | 3.82× (3.72–3.93) | 0.24× (0.23–0.24) | 0.25× (0.24–0.26) | 0.37× (0.36–0.38) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.52–0.54) | 0.53× (0.49–0.57) | 0.95× (0.92–0.98) | 0.80× (0.78–0.82) | 2.45× (2.39–2.52) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 591 | 1.70 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 783 | 2.47 | 1.46× (1.44–1.48) | 65% | 1.03× (1.02–1.04) | 1.05× (1.02–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 898 | 4.27 | 2.52× (2.49–2.55) | 38% | 1.34× (1.32–1.37) | 1.93× (1.89–1.96) |

**Best:** mibz2 at 4 threads (898 MB/s); lbzip2 at 4 threads (174 MB/s); pbz2 at 4 threads (242 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 0.90, lbzip2 1t 0.04, lbzip2 2t 0.25, lbzip2 4t 0.29, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.35. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 9%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 2%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.73 | 0.02 | 0.08 | 0.234 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3492 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m06s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.80 | 6.8% |
| MTF + RLE2 | 1.71 | 14.6% |
| T-vector build | 1.75 | 15.0% |
| walk (the one each build uses) | 7.05 | 60.2% |
| of which: segment assembly | 0.34 | 2.9% |
| RLE1 | 0.25 | 2.1% |
| CRC | 0.16 | 1.3% |
| **total** | 11.71 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.498 | 1.268 | (in its total) | 2.55× (2.54–2.55) |  |
| walk | 1.887 | 3.059 | (in its total) | 1.62× (1.61–1.63) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.091 | 0.086 | (in its total) | 0.95× (0.94–0.96) |  |
| inverse BWT, total | 2.476 | 4.415 | 2.562 | 1.78× (1.78–1.79) | 1.04× (1.03–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 51m33s ± 6m06s |
| 4 threads | 34m08s ± 4m49s |
| 4 threads, the sample's overlap gap as a fixed cost | 26m35s ± 3m48s |
| the scanner alone (its serial part) | 8m00s ± 32.9s |
| the workers alone, over 4 | 26m35s ± 3m48s |

At 4 threads the workers bound it. Per byte: the scanner 4.6 ns a byte of bz2, the workers 3.49 ns a byte of output at 4 threads (CPU, summed over them), 1.43 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 13 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores, reported clock 3491.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

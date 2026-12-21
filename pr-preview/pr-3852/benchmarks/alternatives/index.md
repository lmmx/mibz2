# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3852/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`f7e5998`](<https://github.com/lmmx/mibz2/commit/f7e5998140d7c2273c8aefed02f4612bd907fe26>) (2026-12-21).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50732835773>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.343 s | 612 | 4.9 | 4.55× (4.54–4.57) | 10.21× (10.13–10.29) | 10.83× (10.75–10.92) | 12.20× (12.10–12.31) | 10.94× (10.84–11.03) | 11.72× (11.60–11.84) | 11.25× (11.14–11.36) | 3.53× (3.50–3.56) | 3.29× (3.27–3.31) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.273 s | 767 | 7.2 | 3.26× (3.14–3.39) | 6.99× (6.69–7.30) | 8.27× (8.00–8.55) | 8.53× (8.19–8.89) | 7.53× (7.25–7.81) | 15.06× (14.54–15.61) | 14.46× (13.94–15.00) | 4.54× (4.36–4.71) | 4.23× (4.07–4.39) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.143 s | 1,470 | 7.1 | 5.29× (5.22–5.36) | 9.30× (9.10–9.50) | 10.50× (10.28–10.74) | 10.56× (10.48–10.64) | 10.30× (10.22–10.38) | 28.08× (27.81–28.36) | 26.96× (26.69–27.23) | 8.45× (8.37–8.54) | 7.88× (7.80–7.96) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,099 | 3.0 | 0.67× (0.67–0.68) | 3.94× (3.91–3.97) | 5.00× (4.97–5.04) | 4.34× (4.30–4.38) | 7.16× (7.12–7.21) | 3.23× (3.21–3.26) | 3.22× (3.20–3.25) | 1.29× (1.28–1.31) | 1.14× (1.13–1.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 937 | 3.6 | 0.54× (0.53–0.54) | 2.87× (2.83–2.91) | 5.68× (5.61–5.76) | 3.70× (3.65–3.75) | 6.07× (5.99–6.15) | 2.74× (2.70–2.79) | 2.73× (2.70–2.77) | 1.10× (1.07–1.13) | 0.97× (0.95–0.98) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 911 | 3.6 | 0.55× (0.51–0.59) | 2.80× (2.76–2.85) | 5.53× (5.44–5.62) | 3.60× (3.55–3.65) | 5.93× (5.83–6.03) | 2.67× (2.63–2.71) | 2.66× (2.62–2.70) | 1.07× (1.04–1.10) | 0.94× (0.93–0.96) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.034 s | 573 | 5.5 | 3.13× (3.10–3.16) | 3.87× (3.84–3.91) | 4.43× (4.39–4.48) | 4.94× (4.89–4.98) | 5.38× (5.33–5.42) | 4.07× (4.01–4.13) | 3.31× (3.29–3.34) | 2.31× (2.28–2.34) | 2.38× (2.36–2.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 873 | 6.9 | 2.55× (2.22–2.94) | 3.16× (2.88–3.46) | 4.50× (4.29–4.72) | 4.12× (3.68–4.61) | 5.61× (4.94–6.37) | 5.95× (5.29–6.70) | 4.85× (4.32–5.43) | 3.38× (3.00–3.80) | 3.48× (3.10–3.91) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 858 | 12.7 | 2.18× (2.08–2.29) | 2.28× (2.17–2.39) | 3.15× (3.04–3.27) | 2.61× (2.50–2.74) | 4.55× (4.36–4.76) | 5.99× (5.72–6.28) | 4.88× (4.68–5.09) | 3.40× (3.24–3.57) | 3.51× (3.36–3.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.124 s | 64 | 47.4 | 1.57× (1.56–1.57) | 3.13× (3.10–3.15) | 2.70× (2.68–2.73) | 2.84× (2.83–2.86) | 3.23× (3.22–3.24) | 3.64× (3.62–3.65) | 3.77× (3.75–3.79) | 1.51× (1.50–1.51) | 1.55× (1.54–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 111 | 51.0 | 1.54× (1.48–1.60) | 3.08× (2.99–3.18) | 2.86× (2.76–2.96) | 3.78× (3.65–3.91) | 3.50× (3.39–3.61) | 6.21× (6.01–6.41) | 6.42× (6.25–6.61) | 2.57× (2.49–2.65) | 2.64× (2.56–2.73) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 68.3 | 1.70× (1.66–1.74) | 2.98× (2.93–3.02) | 2.83× (2.74–2.92) | 3.52× (3.47–3.57) | 3.57× (3.53–3.62) | 7.64× (7.57–7.72) | 7.91× (7.81–8.02) | 3.17× (3.14–3.20) | 3.25× (3.21–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.142 s | 68 | 45.0 | 1.58× (1.57–1.59) | 3.49× (3.47–3.52) | 2.85× (2.83–2.87) | 3.01× (2.99–3.03) | 3.42× (3.40–3.45) | 4.28× (4.26–4.30) | 4.58× (4.55–4.60) | 1.74× (1.72–1.76) | 1.78× (1.76–1.80) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.080 s | 120 | 48.5 | 1.58× (1.48–1.69) | 3.44× (3.25–3.64) | 3.00× (2.91–3.08) | 4.28× (4.13–4.44) | 3.64× (3.55–3.73) | 7.50× (7.32–7.69) | 8.02× (7.82–8.22) | 3.05× (2.99–3.11) | 3.11× (3.04–3.18) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 68.3 | 1.73× (1.67–1.79) | 3.24× (3.14–3.33) | 2.87× (2.72–3.02) | 3.98× (3.72–4.27) | 3.50× (3.40–3.62) | 9.02× (8.72–9.33) | 9.64× (9.32–9.97) | 3.67× (3.54–3.80) | 3.74× (3.59–3.90) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 870 | 4.0 | 0.74× (0.73–0.76) | 3.52× (3.48–3.57) | 5.19× (5.12–5.26) | 3.86× (3.80–3.92) | 8.04× (7.91–8.17) | 2.86× (2.81–2.92) | 2.87× (2.83–2.92) | 1.23× (1.21–1.25) | 1.77× (1.75–1.80) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 690 | 5.1 | 0.53× (0.52–0.54) | 2.83× (2.78–2.87) | 4.87× (4.79–4.96) | 3.11× (3.06–3.16) | 6.40× (6.29–6.51) | 2.29× (2.27–2.32) | 2.30× (2.26–2.34) | 0.99× (0.97–1.01) | 1.42× (1.40–1.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 667 | 5.2 | 0.53× (0.49–0.56) | 2.73× (2.68–2.78) | 4.69× (4.60–4.78) | 3.00× (2.95–3.06) | 6.20× (6.08–6.32) | 2.21× (2.17–2.24) | 2.22× (2.18–2.25) | 0.95× (0.93–0.97) | 1.37× (1.34–1.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.063 s | 252 | 12.3 | 2.31× (2.27–2.35) | 4.66× (4.64–4.69) | 5.33× (5.28–5.37) | 5.51× (5.49–5.54) | 5.57× (5.55–5.59) | 5.78× (5.74–5.82) | 5.72× (5.69–5.74) | 1.89× (1.88–1.89) | 1.93× (1.92–1.94) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.043 s | 365 | 15.8 | 1.98× (1.75–2.24) | 3.80× (3.73–3.88) | 4.80× (4.60–5.01) | 4.99× (4.84–5.14) | 5.00× (4.87–5.13) | 8.29× (8.12–8.47) | 8.20× (8.02–8.39) | 2.71× (2.64–2.77) | 2.77× (2.70–2.83) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.039 s | 405 | 25.5 | 1.87× (1.81–1.93) | 3.00× (2.85–3.15) | 3.97× (3.83–4.10) | 4.26× (4.12–4.40) | 4.56× (4.25–4.88) | 9.19× (8.87–9.52) | 9.09× (8.78–9.41) | 3.00× (2.90–3.10) | 3.06× (2.96–3.17) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.54× (4.52–4.55) | 10.15× (10.07–10.23) | 10.77× (10.69–10.86) | 12.14× (12.04–12.25) | 10.89× (10.79–10.98) | 11.67× (11.55–11.78) | 11.20× (11.09–11.31) | 3.52× (3.49–3.54) | 3.26× (3.24–3.28) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.22× (3.18–3.26) | 7.26× (7.15–7.38) | 7.95× (7.88–8.02) | 8.99× (8.83–9.16) | 7.58× (7.49–7.68) | 8.00× (7.89–8.11) | 7.68× (7.60–7.76) | 2.41× (2.38–2.44) | 2.23× (2.21–2.26) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.49× (5.39–5.59) | 10.48× (10.37–10.59) | 10.80× (10.60–11.00) | 11.93× (11.77–12.08) | 10.55× (10.43–10.68) | 8.10× (7.98–8.22) | 7.77× (7.69–7.86) | 2.44× (2.41–2.47) | 2.26× (2.24–2.28) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.70–0.70) | 3.28× (3.25–3.30) | 4.44× (4.41–4.47) | 4.06× (4.03–4.09) | 6.64× (6.61–6.67) | 3.04× (3.02–3.07) | 3.03× (3.01–3.06) | 1.27× (1.25–1.29) | 1.03× (1.02–1.04) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.58) | 2.76× (2.72–2.80) | 4.96× (4.89–5.02) | 3.43× (3.39–3.47) | 5.55× (5.49–5.62) | 2.55× (2.51–2.58) | 2.54× (2.50–2.57) | 1.06× (1.03–1.09) | 0.86× (0.85–0.87) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.53–0.61) | 3.10× (3.05–3.15) | 4.89× (4.82–4.95) | 3.38× (3.34–3.43) | 5.48× (5.39–5.58) | 2.51× (2.47–2.55) | 2.50× (2.46–2.54) | 1.05× (1.02–1.07) | 0.85× (0.83–0.86) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.03× (3.00–3.06) | 3.50× (3.48–3.53) | 4.08× (4.05–4.11) | 4.75× (4.71–4.80) | 5.17× (5.13–5.22) | 3.93× (3.87–3.98) | 3.21× (3.18–3.24) | 2.25× (2.22–2.28) | 2.17× (2.13–2.21) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.60× (2.57–2.64) | 3.00× (2.96–3.05) | 3.53× (3.48–3.57) | 3.91× (3.86–3.96) | 4.32× (4.18–4.46) | 3.15× (3.10–3.19) | 2.57× (2.54–2.60) | 1.80× (1.78–1.82) | 1.74× (1.70–1.78) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.29× (2.26–2.32) | 2.01× (1.98–2.04) | 2.41× (2.38–2.45) | 2.41× (2.37–2.46) | 2.52× (2.48–2.56) | 1.71× (1.68–1.73) | 1.39× (1.38–1.41) | 0.98× (0.96–0.99) | 0.94× (0.92–0.97) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.56× (1.55–1.56) | 3.06× (3.05–3.07) | 2.65× (2.63–2.67) | 2.82× (2.80–2.83) | 3.20× (3.19–3.21) | 3.60× (3.59–3.62) | 3.73× (3.71–3.75) | 1.50× (1.49–1.51) | 1.48× (1.47–1.49) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.51× (1.48–1.55) | 3.01× (2.94–3.08) | 2.59× (2.53–2.65) | 3.52× (3.44–3.60) | 3.06× (2.99–3.13) | 3.32× (3.24–3.40) | 3.43× (3.37–3.50) | 1.38× (1.35–1.41) | 1.36× (1.34–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.81× (1.73–1.89) | 3.12× (3.05–3.19) | 2.52× (2.44–2.60) | 3.43× (3.36–3.49) | 3.06× (3.00–3.13) | 2.46× (2.41–2.51) | 2.55× (2.49–2.60) | 1.03× (1.01–1.05) | 1.01× (0.99–1.04) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.57–1.58) | 3.42× (3.40–3.43) | 2.80× (2.78–2.82) | 2.99× (2.97–3.01) | 3.40× (3.38–3.42) | 4.24× (4.22–4.26) | 4.54× (4.51–4.56) | 1.73× (1.71–1.75) | 1.71× (1.70–1.73) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.54–1.56) | 3.38× (3.35–3.40) | 2.76× (2.75–2.78) | 3.91× (3.87–3.95) | 3.27× (3.25–3.28) | 3.95× (3.93–3.97) | 4.22× (4.20–4.25) | 1.61× (1.59–1.64) | 1.60× (1.58–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.88× (1.84–1.92) | 3.47× (3.37–3.56) | 2.53× (2.49–2.58) | 3.66× (3.52–3.81) | 3.11× (3.04–3.18) | 2.81× (2.74–2.88) | 3.00× (2.93–3.08) | 1.15× (1.12–1.17) | 1.13× (1.11–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.76–0.79) | 2.78× (2.76–2.81) | 4.02× (3.96–4.08) | 3.49× (3.45–3.53) | 7.16× (7.06–7.25) | 2.63× (2.59–2.67) | 2.64× (2.61–2.67) | 1.21× (1.19–1.22) | 0.96× (0.95–0.97) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.58) | 2.21× (2.18–2.23) | 4.07× (4.01–4.12) | 2.84× (2.80–2.88) | 5.62× (5.54–5.70) | 2.07× (2.05–2.09) | 2.08× (2.05–2.11) | 0.95× (0.94–0.96) | 0.76× (0.74–0.77) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.53–0.59) | 2.49× (2.45–2.54) | 3.91× (3.85–3.97) | 2.80× (2.75–2.85) | 5.57× (5.46–5.67) | 2.04× (2.00–2.07) | 2.05× (2.02–2.08) | 0.93× (0.92–0.95) | 0.74× (0.73–0.76) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.24–2.31) | 4.53× (4.50–4.55) | 5.13× (5.10–5.15) | 5.40× (5.38–5.42) | 5.45× (5.43–5.47) | 5.66× (5.61–5.70) | 5.59× (5.57–5.62) | 1.86× (1.86–1.87) | 1.76× (1.75–1.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.86× (1.85–1.87) | 3.72× (3.69–3.74) | 4.34× (4.32–4.37) | 4.80× (4.75–4.86) | 4.35× (4.33–4.37) | 4.38× (4.34–4.42) | 4.33× (4.31–4.35) | 1.44× (1.44–1.45) | 1.36× (1.35–1.37) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.02× (1.94–2.11) | 3.16× (3.06–3.26) | 3.51× (3.44–3.59) | 3.83× (3.69–3.97) | 3.61× (3.50–3.74) | 2.76× (2.68–2.83) | 2.73× (2.65–2.80) | 0.91× (0.88–0.93) | 0.86× (0.83–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.45× (0.45–0.45) | 1.69× (1.69–1.70) | 1.37× (1.36–1.37) | 19.14× (19.07–19.22) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 51 MB | 0.37× (0.36–0.38) | 0.45× (0.39–0.51) | 0.75× (0.72–0.77) | 0.64× (0.63–0.66) | 6.00× (5.83–6.18) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.23× (1.06–1.41) | 1.47× (1.44–1.50) | 1.32× (1.30–1.35) | 8.71× (8.55–8.86) | 0.21× (0.21–0.22) | 0.22× (0.22–0.22) | 0.33× (0.32–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.18× (0.18–0.19) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.93–0.93) | 4.80× (4.79–4.82) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.77–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.70) | 0.57× (0.56–0.57) | 2.19× (2.18–2.20) | 0.87× (0.86–0.88) | 10.34× (10.28–10.40) | 0.87× (0.86–0.87) | 0.88× (0.87–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.67× (0.64–0.71) | 1.69× (1.67–1.71) | 0.87× (0.86–0.88) | 6.17× (6.10–6.24) | 0.51× (0.51–0.52) | 0.52× (0.52–0.53) | 0.57× (0.56–0.58) | 0.28× (0.28–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.65–0.70) | 0.76× (0.69–0.84) | 1.21× (1.17–1.25) | 0.75× (0.72–0.79) | 3.62× (3.49–3.76) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.41–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.19) | 0.76× (0.75–0.76) | 5.27× (5.26–5.28) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 36 MB | 0.55× (0.54–0.57) | 0.43× (0.40–0.47) | 0.98× (0.97–0.99) | 0.76× (0.73–0.78) | 3.41× (3.37–3.45) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.67–0.73) | 0.50× (0.48–0.52) | 0.94× (0.92–0.97) | 0.89× (0.86–0.93) | 2.76× (2.67–2.85) | 0.17× (0.16–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.85× (0.85–0.86) | 5.31× (5.29–5.33) | 0.34× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.39× (0.36–0.42) | 0.91× (0.89–0.93) | 0.78× (0.75–0.81) | 3.14× (3.09–3.20) | 0.20× (0.20–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.63–0.65) | 0.51× (0.48–0.54) | 0.85× (0.84–0.86) | 0.88× (0.85–0.91) | 2.47× (2.44–2.50) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.24× (0.23–0.24) | 1.26× (1.26–1.26) | 0.91× (0.91–0.91) | 6.31× (6.29–6.33) | 0.42× (0.42–0.42) | 0.44× (0.43–0.44) | 1.08× (1.08–1.08) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.30) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.89–0.90) | 6.08× (6.05–6.11) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.89–0.90) | 6.09× (6.07–6.12) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.03× (7.00–7.06) | 0.44× (0.43–0.45) | 0.46× (0.45–0.46) | 0.68× (0.67–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 31 MB | 0.54× (0.53–0.55) | 0.48× (0.45–0.51) | 1.20× (1.17–1.23) | 0.82× (0.81–0.84) | 4.00× (3.93–4.07) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.39× (0.38–0.40) | 0.19× (0.19–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.53× (0.51–0.54) | 0.49× (0.44–0.55) | 0.94× (0.91–0.96) | 0.78× (0.75–0.82) | 2.43× (2.36–2.50) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 612 | 1.64 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 767 | 2.38 | 1.46× (1.44–1.48) | 64% | 1.04× (1.03–1.05) | 1.04× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,470 | 2.37 | 1.44× (1.42–1.46) | 60% | 1.49× (1.47–1.50) | 1.74× (1.72–1.77) |

**Best:** mibz2 at 4 threads (1,470 MB/s); lbzip2 at 4 threads (159 MB/s); pbz2 at 4 threads (276 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.19, lbzip2 1t 0.04, lbzip2 2t 0.17, lbzip2 4t 0.32, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.39. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 14%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.36 | 0.02 | 0.07 | 0.143 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3009 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m03s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 7.8% |
| MTF + RLE2 | 1.59 | 17.0% |
| T-vector build | 1.56 | 16.6% |
| walk (the one each build uses) | 5.18 | 55.2% |
| of which: segment assembly | 0.28 | 2.9% |
| RLE1 | 0.17 | 1.9% |
| CRC | 0.13 | 1.4% |
| **total** | 9.39 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.505 | 1.325 | (in its total) | 2.62× (2.62–2.63) |  |
| walk | 1.634 | 3.057 | (in its total) | 1.87× (1.86–1.87) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.091 | 0.079 | (in its total) | 0.88× (0.87–0.88) |  |
| inverse BWT, total | 2.231 | 4.461 | 2.382 | 2.00× (1.99–2.00) | 1.07× (1.07–1.07) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 49m56s ± 5m54s |
| 4 threads | 20m51s ± 2m56s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m55s ± 1m50s |
| the scanner alone (its serial part) | 7m51s ± 32.2s |
| the workers alone, over 4 | 12m55s ± 1m50s |

At 4 threads the workers bound it. Per byte: the scanner 4.6 ns a byte of bz2, the workers 1.69 ns a byte of output at 4 threads (CPU, summed over them), 1.38 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3009.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

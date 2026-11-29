# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1638/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`5e3a945`](<https://github.com/lmmx/mibz2/commit/5e3a94504606a488246ba56f2e3ba08eda2c114b>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46287716935>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.367 s | 571 | 6.6 | 3.70× (3.63–3.77) | 8.41× (8.26–8.57) | 8.98× (8.82–9.15) | 9.93× (9.73–10.13) | 8.94× (8.78–9.12) | 9.41× (9.24–9.58) | 9.13× (8.96–9.30) | 2.88× (2.82–2.94) | 2.57× (2.52–2.62) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.219 s | 959 | 7.7 | 3.42× (3.34–3.50) | 7.38× (7.22–7.55) | 8.94× (8.69–9.19) | 8.81× (8.59–9.03) | 7.95× (7.78–8.14) | 15.82× (15.41–16.24) | 15.35× (15.00–15.71) | 4.84× (4.73–4.97) | 4.32× (4.22–4.42) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.181 s | 1,159 | 12.4 | 3.52× (3.48–3.56) | 6.44× (6.37–6.50) | 7.56× (7.49–7.62) | 7.53× (7.47–7.59) | 7.34× (7.27–7.42) | 19.32× (19.11–19.53) | 18.75× (18.56–18.94) | 5.92× (5.86–5.98) | 5.28× (5.21–5.35) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,342 | 3.1 | 0.69× (0.67–0.71) | 3.42× (3.35–3.50) | 4.89× (4.78–5.00) | 4.07× (3.99–4.16) | 7.03× (6.91–7.15) | 3.11× (3.05–3.17) | 3.15× (3.10–3.21) | 1.23× (1.21–1.26) | 1.39× (1.35–1.42) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,111 | 3.8 | 0.51× (0.50–0.53) | 2.83× (2.76–2.90) | 5.67× (5.43–5.92) | 3.40× (3.31–3.49) | 5.81× (5.69–5.92) | 2.57× (2.51–2.64) | 2.61× (2.54–2.68) | 1.02× (0.98–1.07) | 1.15× (1.12–1.17) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,140 | 3.7 | 0.53× (0.52–0.54) | 2.93× (2.88–2.98) | 5.78× (5.67–5.90) | 3.52× (3.46–3.58) | 5.95× (5.87–6.04) | 2.65× (2.60–2.70) | 2.68× (2.64–2.73) | 1.05× (1.02–1.08) | 1.18× (1.16–1.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 682 | 5.9 | 2.95× (2.89–3.02) | 3.58× (3.50–3.66) | 4.34× (4.24–4.44) | 4.65× (4.53–4.76) | 5.13× (5.02–5.24) | 3.44× (3.37–3.52) | 3.18× (3.12–3.25) | 2.17× (2.13–2.21) | 2.21× (2.11–2.32) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,051 | 7.1 | 2.48× (2.30–2.67) | 3.26× (2.99–3.55) | 4.51× (4.22–4.81) | 3.99× (3.64–4.36) | 5.35× (4.94–5.79) | 5.12× (4.75–5.51) | 4.73× (4.40–5.09) | 3.22× (3.00–3.46) | 3.29× (2.97–3.65) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,074 | 12.6 | 2.15× (2.06–2.25) | 2.29× (2.19–2.40) | 3.39× (3.21–3.58) | 2.68× (2.61–2.74) | 4.63× (4.42–4.85) | 5.33× (5.13–5.55) | 4.93× (4.73–5.15) | 3.36× (3.23–3.49) | 3.43× (3.19–3.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.103 s | 77 | 49.4 | 1.52× (1.51–1.52) | 3.34× (3.33–3.35) | 3.06× (3.04–3.09) | 3.10× (3.09–3.11) | 3.43× (3.41–3.44) | 3.80× (3.78–3.81) | 3.86× (3.84–3.88) | 1.38× (1.38–1.39) | 1.37× (1.37–1.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 132 | 53.4 | 1.48× (1.44–1.53) | 3.23× (3.14–3.31) | 3.21× (3.14–3.29) | 3.91× (3.81–4.01) | 3.62× (3.54–3.70) | 6.49× (6.34–6.64) | 6.60× (6.45–6.75) | 2.36× (2.30–2.42) | 2.35× (2.29–2.40) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 72.4 | 1.59× (1.55–1.63) | 3.16× (3.08–3.23) | 2.98× (2.90–3.05) | 3.70× (3.63–3.77) | 3.72× (3.66–3.79) | 7.99× (7.83–8.15) | 8.12× (7.96–8.27) | 2.90× (2.85–2.96) | 2.89× (2.83–2.95) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.117 s | 82 | 46.3 | 1.55× (1.54–1.56) | 3.67× (3.65–3.69) | 3.13× (3.10–3.15) | 3.24× (3.21–3.26) | 3.62× (3.60–3.63) | 4.43× (4.41–4.46) | 4.69× (4.67–4.71) | 1.59× (1.59–1.60) | 1.65× (1.65–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.067 s | 144 | 50.1 | 1.48× (1.46–1.50) | 3.52× (3.47–3.58) | 3.23× (3.18–3.27) | 4.34× (4.29–4.39) | 3.75× (3.72–3.79) | 7.75× (7.66–7.85) | 8.20× (8.10–8.30) | 2.79× (2.75–2.82) | 2.90× (2.86–2.94) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 175 | 68.8 | 1.65× (1.62–1.67) | 3.42× (3.33–3.52) | 3.09× (2.99–3.19) | 4.15× (4.03–4.26) | 3.66× (3.57–3.75) | 9.39× (9.19–9.60) | 9.94× (9.71–10.16) | 3.37× (3.30–3.45) | 3.51× (3.43–3.58) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,075 | 4.1 | 0.81× (0.79–0.83) | 3.33× (3.27–3.40) | 4.59× (4.50–4.68) | 3.72× (3.66–3.77) | 8.14× (7.99–8.29) | 2.87× (2.83–2.90) | 2.90× (2.86–2.93) | 1.20× (1.18–1.23) | 1.14× (1.11–1.16) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 851 | 5.3 | 0.51× (0.50–0.53) | 2.60× (2.51–2.70) | 5.20× (4.95–5.46) | 2.96× (2.85–3.06) | 6.38× (6.16–6.61) | 2.23× (2.17–2.31) | 2.26× (2.19–2.33) | 0.94× (0.91–0.97) | 0.89× (0.85–0.92) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 833 | 5.2 | 0.52× (0.51–0.53) | 2.60× (2.53–2.67) | 5.00× (4.69–5.34) | 2.97× (2.87–3.06) | 6.36× (6.24–6.49) | 2.23× (2.19–2.27) | 2.25× (2.21–2.29) | 0.93× (0.92–0.95) | 0.88× (0.86–0.91) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 0.055 s | 286 | 13.5 | 2.18× (2.17–2.19) | 4.63× (4.61–4.65) | 5.21× (5.19–5.22) | 5.28× (5.26–5.30) | 5.32× (5.31–5.34) | 5.52× (5.50–5.55) | 5.37× (5.36–5.39) | 1.74× (1.74–1.75) | 1.67× (1.66–1.67) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 0.035 s | 445 | 16.4 | 1.75× (1.62–1.88) | 3.65× (3.28–4.07) | 4.73× (4.25–5.26) | 4.87× (4.39–5.41) | 4.77× (4.30–5.28) | 8.12× (7.32–9.00) | 7.90× (7.13–8.75) | 2.57× (2.32–2.84) | 2.45× (2.21–2.71) | yes |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 0.031 s | 500 | 25.4 | 1.79× (1.73–1.86) | 3.24× (3.13–3.37) | 4.10× (3.95–4.25) | 4.60× (4.47–4.73) | 4.67× (4.55–4.80) | 9.61× (9.32–9.91) | 9.35× (9.08–9.63) | 3.04× (2.95–3.13) | 2.90× (2.81–2.99) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.68× (3.61–3.75) | 8.36× (8.21–8.52) | 8.93× (8.77–9.10) | 9.89× (9.69–10.09) | 8.91× (8.74–9.08) | 9.37× (9.20–9.54) | 9.09× (8.92–9.26) | 2.87× (2.82–2.93) | 2.55× (2.50–2.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.28× (3.26–3.29) | 7.54× (7.45–7.63) | 8.28× (8.24–8.33) | 9.01× (8.96–9.06) | 7.78× (7.73–7.82) | 8.13× (8.06–8.19) | 7.89× (7.85–7.93) | 2.49× (2.48–2.51) | 2.21× (2.19–2.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.26× (3.23–3.30) | 6.62× (6.54–6.70) | 7.10× (7.04–7.16) | 7.75× (7.67–7.83) | 6.89× (6.81–6.97) | 5.06× (5.00–5.11) | 4.91× (4.86–4.96) | 1.55× (1.53–1.57) | 1.38× (1.36–1.39) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.70–0.74) | 3.13× (3.07–3.19) | 4.23× (4.14–4.33) | 3.79× (3.71–3.87) | 6.46× (6.35–6.58) | 2.91× (2.85–2.98) | 2.95× (2.89–3.01) | 1.22× (1.19–1.24) | 0.89× (0.88–0.90) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.54–0.56) | 2.59× (2.53–2.65) | 4.94× (4.80–5.09) | 3.12× (3.04–3.19) | 5.24× (5.15–5.34) | 2.36× (2.31–2.42) | 2.39× (2.34–2.45) | 0.99× (0.95–1.03) | 0.72× (0.70–0.74) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.98× (2.93–3.03) | 5.10× (5.04–5.17) | 3.27× (3.22–3.32) | 5.45× (5.38–5.52) | 2.48× (2.43–2.52) | 2.51× (2.47–2.55) | 1.03× (1.00–1.06) | 0.75× (0.74–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.85× (2.77–2.92) | 3.33× (3.25–3.40) | 3.90× (3.80–3.99) | 4.45× (4.33–4.57) | 4.91× (4.79–5.02) | 3.31× (3.23–3.40) | 3.07× (3.00–3.14) | 2.11× (2.06–2.15) | 2.06× (2.01–2.10) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.52× (2.48–2.56) | 2.91× (2.84–2.97) | 3.50× (3.42–3.59) | 3.72× (3.66–3.78) | 4.10× (4.03–4.17) | 2.69× (2.65–2.73) | 2.49× (2.45–2.53) | 1.71× (1.68–1.74) | 1.67× (1.63–1.70) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.23× (2.12–2.35) | 2.02× (1.94–2.11) | 2.46× (2.37–2.55) | 2.42× (2.33–2.52) | 2.56× (2.47–2.66) | 1.53× (1.47–1.58) | 1.41× (1.36–1.47) | 0.97× (0.93–1.01) | 0.95× (0.91–0.99) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.51) | 3.25× (3.23–3.26) | 2.97× (2.94–2.99) | 3.07× (3.06–3.08) | 3.39× (3.37–3.40) | 3.75× (3.74–3.77) | 3.81× (3.79–3.83) | 1.37× (1.37–1.38) | 1.35× (1.34–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.45–1.47) | 3.16× (3.15–3.17) | 2.88× (2.87–2.90) | 3.67× (3.65–3.69) | 3.20× (3.18–3.23) | 3.48× (3.45–3.50) | 3.53× (3.51–3.55) | 1.27× (1.27–1.28) | 1.25× (1.24–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.70× (1.65–1.76) | 3.22× (3.13–3.31) | 2.76× (2.68–2.83) | 3.61× (3.53–3.68) | 3.21× (3.17–3.25) | 2.55× (2.52–2.58) | 2.59× (2.56–2.63) | 0.93× (0.92–0.95) | 0.92× (0.90–0.93) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.53–1.55) | 3.60× (3.58–3.61) | 3.06× (3.04–3.08) | 3.20× (3.18–3.23) | 3.58× (3.56–3.60) | 4.38× (4.36–4.40) | 4.63× (4.61–4.65) | 1.58× (1.58–1.59) | 1.58× (1.58–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.47–1.49) | 3.46× (3.43–3.50) | 2.97× (2.95–2.98) | 4.01× (3.98–4.04) | 3.37× (3.36–3.38) | 4.04× (4.02–4.06) | 4.27× (4.25–4.29) | 1.46× (1.45–1.47) | 1.46× (1.45–1.47) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.74–1.86) | 3.62× (3.52–3.71) | 2.77× (2.69–2.84) | 3.85× (3.72–3.97) | 3.30× (3.22–3.38) | 2.94× (2.87–3.00) | 3.10× (3.03–3.18) | 1.06× (1.04–1.09) | 1.06× (1.04–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.81–0.86) | 2.83× (2.77–2.90) | 3.92× (3.86–3.98) | 3.31× (3.27–3.35) | 7.07× (6.97–7.18) | 2.59× (2.57–2.61) | 2.61× (2.59–2.63) | 1.17× (1.14–1.20) | 0.87× (0.85–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.55–0.59) | 2.14× (2.06–2.22) | 4.12× (3.98–4.25) | 2.64× (2.55–2.73) | 5.46× (5.27–5.67) | 1.98× (1.92–2.04) | 1.99× (1.94–2.05) | 0.90× (0.87–0.92) | 0.67× (0.64–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.57) | 2.51× (2.41–2.60) | 4.13× (4.02–4.24) | 2.73× (2.65–2.82) | 5.62× (5.52–5.73) | 2.04× (2.01–2.07) | 2.05× (2.02–2.09) | 0.92× (0.90–0.94) | 0.69× (0.67–0.70) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 2.15× (2.13–2.16) | 4.40× (4.37–4.43) | 5.02× (5.00–5.05) | 5.16× (5.13–5.18) | 5.20× (5.18–5.22) | 5.39× (5.37–5.42) | 5.25× (5.23–5.27) | 1.72× (1.72–1.73) | 1.61× (1.60–1.61) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 1.85× (1.84–1.87) | 3.76× (3.72–3.79) | 4.55× (4.51–4.59) | 4.78× (4.73–4.82) | 4.40× (4.37–4.43) | 4.45× (4.42–4.48) | 4.33× (4.30–4.37) | 1.42× (1.41–1.44) | 1.33× (1.32–1.34) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 1.94× (1.88–2.00) | 3.30× (3.21–3.40) | 3.73× (3.64–3.83) | 4.05× (3.98–4.13) | 3.74× (3.66–3.83) | 2.85× (2.79–2.92) | 2.77× (2.71–2.84) | 0.91× (0.89–0.93) | 0.85× (0.83–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.28× (0.27–0.29) | 0.97× (0.97–0.98) | 0.79× (0.78–0.79) | 11.02× (11.00–11.04) | 0.26× (0.26–0.26) | 0.28× (0.28–0.29) | 0.43× (0.42–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.60× (0.51–0.70) | 0.73× (0.71–0.76) | 0.62× (0.60–0.64) | 5.86× (5.69–6.04) | 0.14× (0.14–0.14) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 81 MB | 0.37× (0.35–0.40) | 0.54× (0.46–0.65) | 0.66× (0.62–0.70) | 0.59× (0.56–0.62) | 3.88× (3.69–4.09) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.16) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.19–0.20) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.21–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.92× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.96) | 0.92× (0.92–0.93) | 4.83× (4.81–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.69) | 0.57× (0.56–0.59) | 2.24× (2.22–2.25) | 0.88× (0.87–0.88) | 10.56× (10.50–10.61) | 0.86× (0.85–0.87) | 0.90× (0.89–0.91) | 0.98× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.72× (0.62–0.83) | 1.70× (1.66–1.73) | 0.84× (0.83–0.86) | 6.13× (6.01–6.25) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.66–0.71) | 0.77× (0.74–0.81) | 1.22× (1.17–1.26) | 0.75× (0.73–0.78) | 3.64× (3.52–3.76) | 0.28× (0.28–0.29) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.14) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.50× (0.48–0.51) | 0.40× (0.37–0.43) | 0.89× (0.87–0.92) | 0.68× (0.66–0.70) | 3.08× (2.99–3.18) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.62–0.66) | 0.47× (0.45–0.48) | 0.89× (0.87–0.91) | 0.83× (0.80–0.85) | 2.57× (2.51–2.64) | 0.15× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.26) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.17× (5.16–5.19) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.45–0.47) | 0.35× (0.32–0.38) | 0.82× (0.80–0.84) | 0.69× (0.66–0.72) | 2.80× (2.73–2.88) | 0.17× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.61) | 0.47× (0.44–0.50) | 0.79× (0.78–0.81) | 0.80× (0.77–0.83) | 2.29× (2.24–2.34) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.26) | 1.28× (1.28–1.29) | 0.92× (0.91–0.92) | 6.41× (6.39–6.43) | 0.42× (0.42–0.43) | 0.45× (0.44–0.46) | 1.10× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.27–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.14–6.17) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.89× (0.88–0.89) | 6.13× (6.11–6.15) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 1 | 18 MB | 0.49× (0.49–0.50) | 0.42× (0.41–0.42) | 1.51× (1.50–1.52) | 0.72× (0.71–0.72) | 6.98× (6.95–7.01) | 0.42× (0.42–0.42) | 0.46× (0.46–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 2 | 34 MB | 0.49× (0.47–0.50) | 0.39× (0.36–0.42) | 1.10× (1.06–1.13) | 0.73× (0.71–0.75) | 3.63× (3.53–3.73) | 0.22× (0.21–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.17× (0.17–0.18) |
| `text` (2.34 MB → 15.7 MB, 6.7×) | 4 | 53 MB | 0.53× (0.52–0.54) | 0.49× (0.45–0.54) | 0.95× (0.93–0.97) | 0.78× (0.75–0.81) | 2.45× (2.41–2.50) | 0.14× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 571 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 959 | 2.04 | 1.15× (1.13–1.18) | 84% | 1.04× (1.03–1.05) | 1.02× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,159 | 3.29 | 1.85× (1.82–1.89) | 51% | 1.47× (1.45–1.48) | 1.64× (1.63–1.65) |

**Best:** mibz2 at 4 threads (1,159 MB/s); lbzip2 at 4 threads (180 MB/s); pbz2 at 4 threads (331 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 0.95, lbzip2 1t 0.04, lbzip2 2t 0.27, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.55 | 0.02 | 0.08 | 0.181 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3759 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.3% |
| MTF + RLE2 | 1.72 | 16.7% |
| T-vector build | 1.52 | 14.7% |
| walk (the one each build uses) | 5.92 | 57.4% |
| of which: segment assembly | 0.30 | 3.0% |
| RLE1 | 0.25 | 2.5% |
| CRC | 0.14 | 1.3% |
| **total** | 10.30 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.370 | 0.936 | (in its total) | 2.53× (2.52–2.53) |  |
| walk | 1.465 | 2.809 | (in its total) | 1.92× (1.91–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.074 | (in its total) | 0.93× (0.92–0.93) |  |
| inverse BWT, total | 1.915 | 3.818 | 1.987 | 1.99× (1.99–2.00) | 1.04× (1.04–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m54s ± 6m42s |
| 4 threads | 26m14s ± 3m41s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m47s ± 2m49s |
| the scanner alone (its serial part) | 6m42s ± 32.2s |
| the workers alone, over 4 | 19m47s ± 2m49s |

At 4 threads the workers bound it. Per byte: the scanner 3.9 ns a byte of bz2, the workers 2.59 ns a byte of output at 4 threads (CPU, summed over them), 1.55 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,342,920 | 15,684,538 | \`6b51b87d50bfb705…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3759.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

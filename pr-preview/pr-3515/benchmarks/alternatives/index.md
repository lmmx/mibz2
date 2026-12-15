# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3515/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`9322994`](<https://github.com/lmmx/mibz2/commit/932299414300129270dc412b9320aa1b31fc213a>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49576156128>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.234 s | 898 | 5.1 | 3.78× (3.74–3.83) | 9.65× (9.49–9.82) | 10.11× (9.86–10.36) | 11.52× (11.26–11.79) | 10.30× (10.14–10.46) | 10.46× (10.32–10.60) | 9.97× (9.83–10.12) | 2.98× (2.94–3.01) | 3.41× (3.33–3.49) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.169 s | 1,241 | 7.1 | 3.00× (2.72–3.32) | 6.58× (6.00–7.21) | 8.13× (7.41–8.91) | 8.05× (7.40–8.75) | 7.21× (6.53–7.97) | 13.60× (12.33–14.99) | 12.97× (11.74–14.32) | 3.87× (3.51–4.27) | 4.43× (4.05–4.85) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.102 s | 2,053 | 7.3 | 4.52× (4.26–4.80) | 6.97× (6.66–7.29) | 9.43× (8.74–10.16) | 8.63× (8.21–9.07) | 8.70× (8.16–9.27) | 23.78× (23.14–24.44) | 22.68× (22.10–23.28) | 6.77× (6.59–6.95) | 7.75× (7.48–8.03) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,498 | 3.4 | 0.63× (0.62–0.64) | 3.93× (3.77–4.10) | 5.03× (4.79–5.28) | 4.15× (4.07–4.24) | 7.43× (7.32–7.55) | 3.12× (3.05–3.18) | 3.15× (3.00–3.32) | 1.14× (1.11–1.16) | 2.32× (2.26–2.39) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,254 | 4.2 | 0.49× (0.48–0.51) | 3.07× (2.81–3.36) | 5.66× (5.33–6.00) | 3.47× (3.39–3.54) | 6.04× (5.86–6.22) | 2.59× (2.55–2.64) | 2.63× (2.52–2.74) | 0.95× (0.92–0.97) | 1.93× (1.89–1.97) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,258 | 4.1 | 0.49× (0.48–0.50) | 3.10× (2.94–3.26) | 5.56× (5.39–5.75) | 3.45× (3.39–3.51) | 6.13× (5.98–6.28) | 2.60× (2.55–2.64) | 2.63× (2.50–2.76) | 0.95× (0.93–0.96) | 1.93× (1.89–1.98) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,167 | 4.3 | 3.19× (3.12–3.27) | 4.04× (3.88–4.21) | 4.84× (4.65–5.04) | 5.11× (4.96–5.27) | 6.30× (6.09–6.51) | 3.39× (3.29–3.50) | 2.88× (2.80–2.96) | 2.44× (2.36–2.53) | 3.62× (3.39–3.87) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.014 s | 1,375 | 6.5 | 2.15× (1.93–2.40) | 2.87× (2.58–3.20) | 4.16× (3.79–4.57) | 3.67× (3.34–4.02) | 5.59× (5.01–6.24) | 3.95× (3.56–4.40) | 3.36× (3.03–3.72) | 2.85× (2.57–3.15) | 4.23× (3.72–4.80) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.017 s | 1,146 | 13.2 | 1.67× (1.46–1.91) | 1.79× (1.55–2.07) | 2.63× (2.25–3.08) | 2.05× (1.76–2.39) | 4.23× (3.61–4.97) | 3.26× (2.86–3.73) | 2.77× (2.39–3.21) | 2.35× (2.05–2.69) | 3.49× (2.97–4.09) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.080 s | 100 | 45.8 | 1.49× (1.43–1.55) | 3.25× (3.19–3.31) | 2.97× (2.88–3.06) | 2.91× (2.82–3.01) | 3.28× (3.23–3.33) | 3.67× (3.55–3.80) | 3.73× (3.66–3.81) | 1.46× (1.42–1.50) | 1.59× (1.56–1.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.049 s | 165 | 52.3 | 1.43× (1.38–1.48) | 3.16× (3.06–3.27) | 2.93× (2.85–3.00) | 3.67× (3.56–3.78) | 3.44× (3.38–3.50) | 6.08× (5.92–6.24) | 6.18× (6.06–6.30) | 2.42× (2.36–2.48) | 2.64× (2.55–2.73) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.039 s | 204 | 69.0 | 1.47× (1.42–1.52) | 2.88× (2.67–3.09) | 2.84× (2.45–3.29) | 3.39× (3.24–3.54) | 3.63× (3.47–3.81) | 7.57× (7.36–7.78) | 7.70× (7.54–7.86) | 3.01× (2.93–3.10) | 3.29× (3.17–3.41) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.083 s | 116 | 39.6 | 1.57× (1.55–1.59) | 3.92× (3.84–4.00) | 3.29× (3.18–3.40) | 3.22× (3.17–3.27) | 3.72× (3.66–3.78) | 4.68× (4.56–4.80) | 5.11× (4.97–5.24) | 1.74× (1.73–1.76) | 1.98× (1.92–2.03) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.053 s | 181 | 47.5 | 1.49× (1.40–1.59) | 3.42× (3.27–3.57) | 2.93× (2.73–3.16) | 3.92× (3.70–4.16) | 3.54× (3.34–3.74) | 7.22× (6.82–7.65) | 7.88× (7.36–8.44) | 2.69× (2.52–2.87) | 3.05× (2.83–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.043 s | 226 | 63.5 | 1.62× (1.55–1.69) | 3.06× (2.87–3.27) | 3.03× (2.78–3.30) | 3.83× (3.74–3.93) | 3.81× (3.59–4.06) | 9.26× (8.99–9.55) | 10.11× (9.72–10.52) | 3.45× (3.37–3.54) | 3.91× (3.74–4.09) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,190 | 4.5 | 0.73× (0.71–0.74) | 3.70× (3.64–3.75) | 5.08× (5.00–5.15) | 3.78× (3.71–3.85) | 8.70× (8.56–8.85) | 2.79× (2.74–2.83) | 2.82× (2.77–2.87) | 1.18× (1.16–1.20) | 2.47× (2.43–2.51) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 935 | 6.0 | 0.49× (0.48–0.50) | 2.97× (2.72–3.24) | 5.21× (4.89–5.56) | 2.93× (2.86–3.01) | 6.66× (6.44–6.89) | 2.17× (2.11–2.24) | 2.20× (2.14–2.25) | 0.92× (0.89–0.95) | 1.92× (1.87–1.98) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 913 | 5.9 | 0.49× (0.47–0.50) | 2.83× (2.77–2.89) | 4.83× (4.73–4.94) | 2.90× (2.84–2.95) | 6.50× (6.38–6.62) | 2.13× (2.08–2.17) | 2.15× (2.09–2.20) | 0.90× (0.88–0.92) | 1.88× (1.85–1.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.037 s | 429 | 11.0 | 2.28× (2.24–2.33) | 5.15× (5.06–5.24) | 5.74× (5.57–5.92) | 6.00× (5.77–6.24) | 6.18× (6.04–6.33) | 6.00× (5.86–6.13) | 5.76× (5.62–5.90) | 1.98× (1.94–2.03) | 2.41× (2.29–2.54) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.030 s | 528 | 16.4 | 1.61× (1.51–1.72) | 3.61× (3.36–3.88) | 4.42× (4.21–4.65) | 4.78× (4.43–5.16) | 4.92× (4.67–5.18) | 7.32× (6.84–7.84) | 7.03× (6.56–7.54) | 2.42× (2.29–2.56) | 2.95× (2.84–3.05) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.027 s | 585 | 26.6 | 1.58× (1.49–1.67) | 2.89× (2.72–3.07) | 3.80× (3.58–4.04) | 3.94× (3.68–4.22) | 4.43× (4.21–4.65) | 8.00× (7.59–8.44) | 7.69× (7.26–8.14) | 2.65× (2.53–2.76) | 3.22× (3.08–3.37) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.76× (3.72–3.81) | 9.56× (9.40–9.73) | 10.02× (9.78–10.27) | 11.45× (11.18–11.71) | 10.23× (10.07–10.39) | 10.39× (10.25–10.53) | 9.91× (9.77–10.05) | 2.96× (2.93–3.00) | 3.37× (3.29–3.45) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.73× (2.58–2.89) | 6.74× (6.35–7.15) | 7.36× (6.96–7.78) | 8.31× (7.80–8.86) | 7.10× (6.66–7.56) | 7.14× (6.69–7.62) | 6.81× (6.37–7.28) | 2.04× (1.91–2.17) | 2.31× (2.18–2.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.67× (4.42–4.94) | 8.22× (7.96–8.49) | 9.47× (8.85–10.13) | 10.15× (9.72–10.60) | 8.85× (8.46–9.25) | 7.21× (7.08–7.35) | 6.88× (6.77–7.00) | 2.06× (2.02–2.10) | 2.34× (2.29–2.39) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.28× (3.21–3.36) | 4.30× (4.12–4.49) | 3.78× (3.71–3.85) | 6.68× (6.59–6.77) | 2.86× (2.81–2.92) | 2.90× (2.75–3.07) | 1.12× (1.10–1.14) | 2.01× (1.96–2.05) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.53× (0.52–0.55) | 2.72× (2.49–2.96) | 4.74× (4.55–4.94) | 3.11× (3.04–3.19) | 5.32× (5.16–5.49) | 2.33× (2.29–2.38) | 2.36× (2.26–2.47) | 0.91× (0.89–0.93) | 1.63× (1.59–1.68) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.82× (2.78–2.86) | 4.71× (4.62–4.80) | 3.16× (3.10–3.22) | 5.49× (5.34–5.64) | 2.39× (2.34–2.43) | 2.42× (2.29–2.55) | 0.93× (0.91–0.95) | 1.67× (1.63–1.71) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.00× (2.93–3.07) | 3.49× (3.40–3.59) | 4.22× (4.12–4.33) | 4.75× (4.61–4.89) | 5.83× (5.64–6.02) | 3.18× (3.09–3.27) | 2.72× (2.64–2.79) | 2.32× (2.24–2.39) | 3.15× (2.91–3.39) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.23× (2.15–2.32) | 2.64× (2.51–2.76) | 3.16× (3.05–3.27) | 3.44× (3.31–3.57) | 4.04× (3.87–4.21) | 2.14× (2.06–2.22) | 1.83× (1.76–1.91) | 1.56× (1.50–1.62) | 2.12× (1.96–2.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.80× (1.54–2.11) | 1.58× (1.33–1.88) | 1.93× (1.61–2.31) | 1.96× (1.64–2.33) | 2.18× (1.81–2.61) | 1.00× (0.85–1.17) | 0.85× (0.71–1.02) | 0.73× (0.62–0.85) | 0.99× (0.80–1.21) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.48× (1.43–1.54) | 3.14× (3.09–3.20) | 2.87× (2.78–2.96) | 2.88× (2.78–2.97) | 3.23× (3.18–3.28) | 3.62× (3.49–3.75) | 3.68× (3.60–3.75) | 1.45× (1.41–1.49) | 1.53× (1.50–1.55) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.37× (1.34–1.39) | 2.97× (2.91–3.04) | 2.61× (2.57–2.66) | 3.40× (3.31–3.49) | 2.97× (2.92–3.02) | 3.27× (3.17–3.36) | 3.32× (3.24–3.40) | 1.31× (1.28–1.34) | 1.38× (1.33–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.56× (1.52–1.59) | 2.99× (2.80–3.19) | 2.46× (2.15–2.81) | 3.14× (3.03–3.25) | 2.95× (2.78–3.13) | 2.45× (2.36–2.55) | 2.49× (2.43–2.56) | 0.98× (0.96–1.01) | 1.04× (1.00–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.54–1.58) | 3.81× (3.74–3.87) | 3.16× (3.06–3.27) | 3.18× (3.13–3.23) | 3.67× (3.60–3.73) | 4.60× (4.49–4.72) | 5.02× (4.89–5.16) | 1.73× (1.71–1.74) | 1.88× (1.83–1.93) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.39–1.55) | 3.41× (3.30–3.52) | 2.75× (2.66–2.84) | 3.76× (3.61–3.91) | 3.20× (3.10–3.32) | 3.90× (3.75–4.05) | 4.26× (4.08–4.44) | 1.46× (1.41–1.52) | 1.59× (1.50–1.68) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.71× (1.64–1.78) | 3.27× (3.12–3.42) | 2.50× (2.34–2.66) | 3.42× (3.34–3.50) | 3.23× (3.02–3.45) | 2.89× (2.81–2.98) | 3.16× (3.09–3.23) | 1.09× (1.06–1.12) | 1.18× (1.13–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.76–0.79) | 2.94× (2.88–3.00) | 3.94× (3.81–4.08) | 3.31× (3.24–3.38) | 7.42× (7.28–7.56) | 2.49× (2.44–2.55) | 2.52× (2.47–2.57) | 1.15× (1.13–1.17) | 1.70× (1.67–1.74) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.28× (2.01–2.59) | 3.87× (3.67–4.09) | 2.56× (2.50–2.62) | 5.54× (5.37–5.71) | 1.88× (1.83–1.93) | 1.90× (1.86–1.94) | 0.87× (0.84–0.90) | 1.29× (1.25–1.33) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.31× (2.26–2.35) | 3.79× (3.71–3.88) | 2.63× (2.58–2.68) | 5.60× (5.50–5.71) | 1.91× (1.87–1.96) | 1.94× (1.89–1.98) | 0.89× (0.87–0.90) | 1.31× (1.28–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.23× (2.19–2.27) | 4.89× (4.79–5.00) | 5.40× (5.22–5.59) | 5.78× (5.56–6.01) | 5.96× (5.82–6.10) | 5.78× (5.65–5.91) | 5.55× (5.41–5.69) | 1.94× (1.90–1.98) | 2.19× (2.10–2.28) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.60× (1.51–1.70) | 3.40× (3.21–3.60) | 3.85× (3.65–4.06) | 4.44× (4.17–4.73) | 4.13× (3.93–4.35) | 3.83× (3.57–4.11) | 3.68× (3.43–3.95) | 1.29× (1.21–1.36) | 1.45× (1.42–1.49) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.71× (1.64–1.80) | 2.89× (2.69–3.11) | 3.21× (3.00–3.43) | 3.50× (3.23–3.78) | 3.37× (3.09–3.68) | 2.42× (2.34–2.50) | 2.33× (2.25–2.41) | 0.81× (0.79–0.84) | 0.92× (0.87–0.96) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.58× (0.56–0.60) | 1.70× (1.68–1.71) | 1.38× (1.36–1.40) | 19.15× (19.02–19.29) | 0.47× (0.47–0.47) | 0.50× (0.49–0.50) | 0.75× (0.74–0.76) | 0.37× (0.37–0.38) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.35× (0.34–0.36) | 0.48× (0.40–0.58) | 0.71× (0.69–0.73) | 0.60× (0.58–0.62) | 5.66× (5.48–5.84) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.85× (0.83–0.86) | 1.26× (1.02–1.56) | 1.52× (1.49–1.56) | 1.34× (1.32–1.35) | 8.74× (8.60–8.88) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.92) | 0.91× (0.91–0.91) | 4.82× (4.81–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.93) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.77–4.79) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.57–0.59) | 2.20× (2.18–2.22) | 0.87× (0.86–0.88) | 10.38× (10.29–10.47) | 0.86× (0.85–0.87) | 0.89× (0.88–0.90) | 0.96× (0.95–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.68× (0.66–0.71) | 0.65× (0.61–0.69) | 1.59× (1.55–1.64) | 0.82× (0.80–0.84) | 5.79× (5.64–5.95) | 0.47× (0.46–0.49) | 0.49× (0.48–0.51) | 0.54× (0.52–0.55) | 0.26× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.65× (0.62–0.68) | 0.72× (0.68–0.76) | 1.17× (1.12–1.21) | 0.73× (0.69–0.77) | 3.44× (3.32–3.57) | 0.27× (0.26–0.28) | 0.28× (0.27–0.29) | 0.31× (0.29–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.75× (0.75–0.76) | 5.28× (5.27–5.29) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.44× (0.41–0.48) | 1.00× (0.98–1.01) | 0.79× (0.76–0.82) | 3.45× (3.42–3.48) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.70–0.74) | 0.51× (0.50–0.52) | 0.96× (0.93–0.99) | 0.92× (0.89–0.95) | 2.83× (2.77–2.89) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.28× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.85× (0.85–0.86) | 5.32× (5.31–5.33) | 0.34× (0.33–0.34) | 0.35× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.51× (0.50–0.53) | 0.40× (0.38–0.43) | 0.91× (0.89–0.92) | 0.79× (0.78–0.80) | 3.11× (3.06–3.17) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.68) | 0.51× (0.48–0.54) | 0.87× (0.86–0.89) | 0.89× (0.86–0.91) | 2.52× (2.48–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.25× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.38× (6.36–6.39) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.84× (1.84–1.84) | 0.90× (0.90–0.90) | 6.11× (6.10–6.13) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.88–0.90) | 6.09× (6.06–6.12) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.43) | 1.53× (1.53–1.54) | 0.75× (0.74–0.75) | 7.11× (7.07–7.15) | 0.43× (0.43–0.44) | 0.47× (0.46–0.47) | 0.70× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.51× (0.49–0.54) | 0.44× (0.41–0.48) | 1.17× (1.12–1.21) | 0.77× (0.73–0.80) | 3.81× (3.66–3.98) | 0.23× (0.22–0.24) | 0.25× (0.24–0.26) | 0.37× (0.36–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.53) | 0.46× (0.41–0.53) | 0.93× (0.89–0.96) | 0.76× (0.73–0.79) | 2.34× (2.26–2.42) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 898 | 1.12 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,241 | 1.58 | 1.45× (1.36–1.55) | 65% | 1.02× (1.01–1.04) | 1.06× (1.03–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 2,053 | 1.62 | 1.44× (1.40–1.48) | 57% | 1.24× (1.20–1.28) | 1.79× (1.69–1.90) |

**Best:** mibz2 at 4 threads (2,053 MB/s); lbzip2 at 4 threads (288 MB/s); pbz2 at 4 threads (434 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.24, lbzip2 1t 0.08, lbzip2 2t 0.28, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.47, pbz2 4t 0.50. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 20%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.23 | 0.01 | 0.07 | 0.102 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4510 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 38.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.70 | 9.7% |
| MTF + RLE2 | 1.51 | 20.8% |
| T-vector build | 1.42 | 19.6% |
| walk (the one each build uses) | 3.25 | 44.8% |
| of which: segment assembly | 0.15 | 2.0% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.27 | 3.7% |
| **total** | 7.25 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.300 | 0.715 | (in its total) | 2.35× (2.27–2.43) |  |
| walk | 0.652 | 1.609 | (in its total) | 2.46× (2.37–2.55) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.028 | 0.030 | (in its total) | 1.06× (0.98–1.14) |  |
| inverse BWT, total | 0.980 | 2.353 | 1.322 | 2.39× (2.30–2.47) | 1.37× (1.31–1.43) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 33m54s ± 4m07s |
| 4 threads | 14m55s ± 2m08s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m24s ± 1m15s |
| the scanner alone (its serial part) | 4m39s ± 26.3s |
| the workers alone, over 4 | 8m24s ± 1m15s |

At 4 threads the workers bound it. Per byte: the scanner 2.7 ns a byte of bz2, the workers 1.10 ns a byte of output at 4 threads (CPU, summed over them), 0.96 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4510.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

The latest record: [`1167b7d`](<https://github.com/lmmx/mibz2/commit/1167b7d6c46f031a12facd7c44b9ec3266155620>) (2026-12-25).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51804375267>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.249 s | 843 | 3.2 | 5.42× (5.20–5.64) | 12.41× (11.91–12.92) | 13.17× (12.64–13.72) | 14.57× (13.98–15.19) | 13.21× (12.68–13.77) | 13.81× (13.27–14.37) | 13.33× (12.79–13.90) | 4.29× (4.11–4.47) | 3.76× (3.61–3.91) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.131 s | 1,606 | 3.2 | 5.68× (5.61–5.74) | 12.49× (12.32–12.67) | 15.09× (14.96–15.22) | 14.95× (14.78–15.12) | 13.47× (13.33–13.61) | 27.09× (26.88–27.30) | 26.16× (25.93–26.39) | 8.41× (8.33–8.49) | 7.37× (7.30–7.44) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.103 s | 2,031 | 4.4 | 6.13× (6.04–6.23) | 11.41× (11.15–11.68) | 13.33× (13.11–13.55) | 13.22× (13.01–13.42) | 12.90× (12.72–13.08) | 34.36× (33.89–34.84) | 33.18× (32.68–33.69) | 10.67× (10.51–10.83) | 9.35× (9.21–9.49) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,394 | 2.1 | 0.70× (0.68–0.72) | 3.51× (3.41–3.61) | 5.00× (4.85–5.16) | 4.26× (4.16–4.36) | 7.14× (6.99–7.30) | 3.15× (3.07–3.23) | 3.20× (3.12–3.28) | 1.28× (1.26–1.31) | 1.42× (1.38–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,190 | 2.6 | 0.54× (0.52–0.56) | 3.02× (2.92–3.13) | 6.11× (5.90–6.32) | 3.69× (3.57–3.81) | 6.09× (5.89–6.29) | 2.71× (2.62–2.80) | 2.75× (2.66–2.85) | 1.10× (1.05–1.16) | 1.22× (1.18–1.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,212 | 2.5 | 0.55× (0.53–0.56) | 3.07× (3.01–3.14) | 5.95× (5.70–6.21) | 3.76× (3.67–3.85) | 6.20× (6.10–6.30) | 2.75× (2.69–2.81) | 2.79× (2.73–2.85) | 1.12× (1.09–1.15) | 1.24× (1.21–1.27) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 675 | 4.2 | 2.77× (2.70–2.83) | 3.52× (3.45–3.60) | 4.24× (4.19–4.28) | 4.60× (4.51–4.70) | 5.02× (4.91–5.12) | 3.37× (3.31–3.44) | 3.11× (3.05–3.17) | 2.22× (2.18–2.26) | 2.25× (2.12–2.39) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,048 | 5.2 | 2.44× (2.29–2.59) | 3.35× (3.11–3.62) | 4.63× (4.47–4.80) | 4.05× (3.89–4.23) | 5.43× (5.33–5.53) | 5.17× (5.06–5.30) | 4.78× (4.68–4.87) | 3.40× (3.30–3.51) | 3.45× (3.30–3.62) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,104 | 8.8 | 2.02× (1.85–2.20) | 2.28× (2.10–2.48) | 3.38× (3.13–3.66) | 2.67× (2.47–2.90) | 4.49× (4.15–4.85) | 5.28× (4.88–5.70) | 4.87× (4.50–5.27) | 3.47× (3.23–3.73) | 3.52× (3.15–3.94) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 34.2 | 1.58× (1.57–1.59) | 3.55× (3.52–3.57) | 3.22× (3.18–3.25) | 3.30× (3.28–3.31) | 3.60× (3.59–3.61) | 3.99× (3.98–4.01) | 4.08× (4.07–4.10) | 1.44× (1.44–1.45) | 1.43× (1.41–1.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 143 | 36.0 | 1.58× (1.54–1.63) | 3.45× (3.36–3.54) | 3.45× (3.38–3.53) | 4.18× (4.08–4.28) | 3.83× (3.75–3.91) | 7.06× (6.91–7.22) | 7.23× (7.08–7.38) | 2.55× (2.50–2.61) | 2.54× (2.48–2.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 167 | 50.0 | 1.62× (1.57–1.67) | 3.23× (3.10–3.36) | 3.03× (2.95–3.12) | 3.88× (3.70–4.08) | 3.73× (3.61–3.85) | 8.31× (8.07–8.54) | 8.50× (8.26–8.74) | 3.00× (2.92–3.09) | 2.98× (2.88–3.09) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 83 | 32.9 | 1.53× (1.45–1.61) | 3.70× (3.51–3.91) | 3.17× (2.99–3.37) | 3.27× (3.10–3.46) | 3.61× (3.42–3.81) | 4.43× (4.19–4.68) | 4.70× (4.45–4.96) | 1.58× (1.49–1.67) | 1.63× (1.55–1.72) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 151 | 34.4 | 1.54× (1.51–1.56) | 3.67× (3.60–3.74) | 3.37× (3.33–3.41) | 4.52× (4.46–4.58) | 3.84× (3.78–3.90) | 8.21× (8.10–8.32) | 8.70× (8.59–8.80) | 2.93× (2.90–2.96) | 3.03× (2.99–3.06) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 181 | 48.8 | 1.70× (1.63–1.76) | 3.49× (3.36–3.62) | 3.14× (3.05–3.23) | 4.20× (4.09–4.30) | 3.74× (3.64–3.84) | 9.77× (9.57–9.97) | 10.35× (10.12–10.59) | 3.48× (3.41–3.56) | 3.60× (3.52–3.68) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,117 | 2.9 | 0.86× (0.83–0.88) | 3.45× (3.38–3.52) | 4.96× (4.66–5.28) | 3.95× (3.89–4.01) | 8.33× (8.17–8.49) | 2.95× (2.90–3.00) | 2.99× (2.94–3.03) | 1.27× (1.25–1.29) | 1.18× (1.16–1.21) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 877 | 3.7 | 0.53× (0.52–0.55) | 2.72× (2.64–2.80) | 5.54× (5.38–5.71) | 3.15× (3.07–3.24) | 6.63× (6.45–6.81) | 2.33× (2.27–2.39) | 2.36× (2.30–2.42) | 1.00× (0.97–1.03) | 0.93× (0.91–0.96) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 862 | 3.7 | 0.52× (0.51–0.53) | 2.65× (2.60–2.71) | 5.20× (4.98–5.43) | 3.08× (3.02–3.13) | 6.40× (6.23–6.56) | 2.27× (2.22–2.31) | 2.29× (2.25–2.33) | 0.97× (0.95–1.00) | 0.91× (0.89–0.93) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.053 s | 300 | 9.2 | 2.32× (2.30–2.35) | 4.95× (4.88–5.02) | 5.58× (5.52–5.64) | 5.63× (5.58–5.68) | 5.72× (5.66–5.77) | 5.86× (5.80–5.91) | 5.70× (5.63–5.76) | 1.87× (1.85–1.88) | 1.80× (1.73–1.87) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 447 | 11.7 | 1.73× (1.53–1.96) | 3.74× (3.29–4.24) | 4.73× (4.16–5.37) | 4.80× (4.24–5.42) | 4.78× (4.23–5.41) | 8.08× (7.15–9.13) | 7.86× (6.94–8.90) | 2.58× (2.28–2.91) | 2.49× (2.19–2.83) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 502 | 17.8 | 1.83× (1.74–1.91) | 3.29× (3.19–3.40) | 4.25× (4.14–4.35) | 4.49× (4.30–4.70) | 4.59× (4.41–4.79) | 9.67× (9.30–10.06) | 9.41× (9.04–9.79) | 3.08× (2.96–3.21) | 2.98× (2.82–3.14) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.38× (5.17–5.61) | 12.30× (11.81–12.81) | 13.07× (12.54–13.62) | 14.47× (13.89–15.09) | 13.13× (12.59–13.68) | 13.72× (13.19–14.27) | 13.25× (12.71–13.80) | 4.26× (4.09–4.44) | 3.72× (3.57–3.87) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.57× (5.55–5.58) | 13.01× (12.85–13.17) | 14.23× (14.17–14.29) | 15.54× (15.51–15.58) | 13.45× (13.41–13.50) | 14.20× (14.15–14.26) | 13.72× (13.67–13.76) | 4.42× (4.40–4.43) | 3.85× (3.84–3.86) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.48× (6.38–6.57) | 13.26× (13.14–13.39) | 14.23× (14.06–14.41) | 15.57× (15.43–15.72) | 13.87× (13.74–14.01) | 10.32× (10.21–10.43) | 9.96× (9.87–10.06) | 3.21× (3.18–3.24) | 2.80× (2.77–2.83) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.71–0.75) | 3.18× (3.10–3.26) | 4.27× (4.17–4.38) | 3.93× (3.84–4.03) | 6.53× (6.39–6.68) | 2.94× (2.86–3.01) | 2.98× (2.91–3.05) | 1.26× (1.23–1.28) | 0.91× (0.89–0.94) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.56–0.60) | 2.73× (2.65–2.81) | 5.26× (5.13–5.38) | 3.35× (3.27–3.44) | 5.47× (5.32–5.62) | 2.48× (2.40–2.55) | 2.51× (2.44–2.59) | 1.06× (1.01–1.11) | 0.77× (0.75–0.79) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.16× (3.05–3.29) | 5.26× (5.15–5.37) | 3.46× (3.39–3.54) | 5.62× (5.53–5.71) | 2.55× (2.49–2.60) | 2.58× (2.53–2.64) | 1.09× (1.06–1.12) | 0.79× (0.77–0.81) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.68× (2.61–2.74) | 3.25× (3.19–3.32) | 3.81× (3.74–3.89) | 4.42× (4.33–4.51) | 4.81× (4.71–4.91) | 3.25× (3.18–3.31) | 3.01× (2.94–3.07) | 2.16× (2.12–2.20) | 2.05× (2.00–2.10) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.30–2.47) | 2.85× (2.76–2.93) | 3.45× (3.33–3.57) | 3.71× (3.58–3.84) | 4.05× (3.92–4.20) | 2.65× (2.57–2.74) | 2.46× (2.38–2.54) | 1.76× (1.71–1.82) | 1.67× (1.61–1.74) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.17× (2.11–2.24) | 2.00× (1.95–2.06) | 2.50× (2.45–2.56) | 2.44× (2.37–2.51) | 2.56× (2.50–2.62) | 1.55× (1.51–1.59) | 1.43× (1.40–1.47) | 1.03× (1.00–1.06) | 0.98× (0.95–1.00) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.57× (1.56–1.58) | 3.44× (3.43–3.45) | 3.14× (3.12–3.17) | 3.26× (3.25–3.27) | 3.55× (3.54–3.57) | 3.94× (3.92–3.96) | 4.03× (4.01–4.05) | 1.44× (1.43–1.44) | 1.40× (1.40–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.54× (1.53–1.56) | 3.37× (3.35–3.39) | 3.07× (3.06–3.09) | 3.92× (3.89–3.94) | 3.40× (3.38–3.42) | 3.75× (3.73–3.77) | 3.83× (3.81–3.85) | 1.37× (1.36–1.37) | 1.34× (1.33–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.76× (1.71–1.80) | 3.30× (3.16–3.45) | 2.87× (2.79–2.94) | 3.66× (3.51–3.80) | 3.29× (3.21–3.38) | 2.68× (2.61–2.74) | 2.74× (2.68–2.80) | 0.98× (0.95–1.00) | 0.95× (0.93–0.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.52× (1.44–1.60) | 3.62× (3.43–3.82) | 3.09× (2.93–3.27) | 3.24× (3.07–3.42) | 3.57× (3.39–3.77) | 4.38× (4.15–4.63) | 4.64× (4.40–4.90) | 1.57× (1.49–1.66) | 1.57× (1.48–1.65) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.52–1.53) | 3.63× (3.61–3.65) | 3.11× (3.09–3.12) | 4.18× (4.16–4.19) | 3.50× (3.47–3.52) | 4.27× (4.24–4.30) | 4.53× (4.50–4.55) | 1.53× (1.52–1.54) | 1.53× (1.52–1.53) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.77–1.89) | 3.66× (3.55–3.77) | 2.78× (2.71–2.85) | 3.88× (3.79–3.98) | 3.39× (3.31–3.46) | 3.04× (2.97–3.12) | 3.22× (3.15–3.30) | 1.09× (1.07–1.12) | 1.09× (1.06–1.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.88× (0.85–0.90) | 2.91× (2.85–2.98) | 4.04× (3.94–4.15) | 3.47× (3.41–3.54) | 7.14× (7.00–7.30) | 2.64× (2.59–2.68) | 2.66× (2.61–2.71) | 1.23× (1.20–1.25) | 0.90× (0.88–0.92) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.57–0.61) | 2.23× (2.16–2.29) | 4.27× (4.15–4.40) | 2.79× (2.71–2.87) | 5.64× (5.49–5.79) | 2.06× (2.00–2.11) | 2.07× (2.02–2.12) | 0.95× (0.93–0.98) | 0.70× (0.68–0.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.58) | 2.62× (2.51–2.74) | 4.26× (4.19–4.34) | 2.83× (2.77–2.88) | 5.65× (5.52–5.79) | 2.08× (2.04–2.12) | 2.10× (2.06–2.13) | 0.97× (0.95–0.98) | 0.71× (0.69–0.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.26–2.31) | 4.71× (4.67–4.75) | 5.35× (5.29–5.41) | 5.49× (5.43–5.54) | 5.57× (5.51–5.63) | 5.71× (5.65–5.77) | 5.55× (5.49–5.62) | 1.84× (1.83–1.86) | 1.70× (1.69–1.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.86× (1.84–1.88) | 3.82× (3.74–3.90) | 4.56× (4.51–4.60) | 4.83× (4.79–4.87) | 4.45× (4.41–4.49) | 4.51× (4.47–4.55) | 4.39× (4.34–4.43) | 1.46× (1.44–1.47) | 1.35× (1.33–1.36) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.01× (1.92–2.11) | 3.42× (3.29–3.56) | 3.87× (3.73–4.01) | 4.21× (4.07–4.35) | 3.87× (3.73–4.01) | 2.99× (2.89–3.09) | 2.91× (2.81–3.01) | 0.96× (0.93–1.00) | 0.89× (0.86–0.92) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.55) | 0.49× (0.47–0.51) | 1.69× (1.68–1.69) | 1.36× (1.36–1.37) | 19.04× (19.00–19.08) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 26 MB | 0.73× (0.72–0.75) | 1.21× (1.04–1.41) | 1.53× (1.50–1.57) | 1.29× (1.27–1.31) | 12.03× (11.83–12.23) | 0.30× (0.29–0.30) | 0.31× (0.31–0.32) | 0.47× (0.46–0.48) | 0.23× (0.23–0.24) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 34 MB | 0.91× (0.89–0.93) | 1.31× (1.11–1.55) | 1.59× (1.55–1.63) | 1.43× (1.38–1.48) | 9.41× (9.26–9.57) | 0.23× (0.22–0.23) | 0.24× (0.24–0.25) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.93× (0.92–0.93) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.92–0.92) | 4.77× (4.76–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.55× (0.53–0.57) | 2.17× (2.16–2.19) | 0.86× (0.86–0.87) | 10.27× (10.20–10.33) | 0.86× (0.85–0.86) | 0.89× (0.88–0.89) | 0.96× (0.96–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.72) | 0.70× (0.66–0.74) | 1.66× (1.61–1.70) | 0.84× (0.82–0.87) | 6.00× (5.83–6.17) | 0.50× (0.48–0.51) | 0.51× (0.50–0.53) | 0.56× (0.54–0.58) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.70) | 0.68× (0.61–0.76) | 1.19× (1.15–1.24) | 0.74× (0.70–0.79) | 3.54× (3.39–3.70) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.76–0.76) | 5.29× (5.28–5.30) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.51) | 1.06× (1.05–1.08) | 0.85× (0.83–0.87) | 3.66× (3.62–3.70) | 0.23× (0.23–0.24) | 0.25× (0.24–0.25) | 0.37× (0.36–0.38) | 0.19× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.67× (0.66–0.69) | 0.48× (0.48–0.49) | 0.92× (0.91–0.93) | 0.85× (0.83–0.88) | 2.69× (2.66–2.71) | 0.17× (0.16–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.87) | 5.33× (5.31–5.35) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.53–0.56) | 0.42× (0.39–0.45) | 0.97× (0.94–1.00) | 0.81× (0.78–0.85) | 3.27× (3.19–3.36) | 0.21× (0.20–0.22) | 0.22× (0.22–0.23) | 0.33× (0.32–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 52 MB | 0.64× (0.63–0.65) | 0.48× (0.46–0.50) | 0.84× (0.83–0.86) | 0.87× (0.85–0.89) | 2.43× (2.40–2.46) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.25× (0.23–0.26) | 1.27× (1.26–1.27) | 0.92× (0.91–0.92) | 6.35× (6.32–6.37) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.09) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.90× (0.90–0.90) | 6.07× (6.05–6.10) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.89× (0.88–0.90) | 6.04× (6.01–6.06) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.41× (0.41–0.42) | 1.51× (1.50–1.52) | 0.73× (0.73–0.74) | 7.00× (6.97–7.03) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.69× (0.68–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.54) | 0.44× (0.38–0.51) | 1.18× (1.13–1.23) | 0.80× (0.77–0.84) | 3.85× (3.68–4.03) | 0.24× (0.23–0.26) | 0.26× (0.24–0.27) | 0.38× (0.36–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.50–0.54) | 0.48× (0.45–0.52) | 0.94× (0.91–0.98) | 0.80× (0.77–0.83) | 2.43× (2.35–2.52) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 843 | 1.20 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 1,606 | 1.19 | 0.97× (0.93–1.01) | 98% | 1.02× (1.01–1.03) | 1.00× (1.00–1.00) |
| 4: all 4 CPUs, sharing SMT siblings | 2,031 | 1.64 | 1.33× (1.27–1.39) | 62% | 1.43× (1.42–1.45) | 1.60× (1.58–1.62) |

**Best:** mibz2 at 4 threads (2,031 MB/s); lbzip2 at 4 threads (180 MB/s); pbz2 at 4 threads (332 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.04, mibz2 4t 1.18, lbzip2 1t 0.04, lbzip2 2t 0.28, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.27, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 20%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.22 | 0.02 | 0.06 | 0.103 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.1% |
| MTF + RLE2 | 1.12 | 15.3% |
| T-vector build | 1.07 | 14.6% |
| walk (the one each build uses) | 4.40 | 59.9% |
| of which: segment assembly | 0.22 | 3.0% |
| RLE1 | 0.13 | 1.8% |
| CRC | 0.10 | 1.3% |
| **total** | 7.35 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.372 | 0.940 | (in its total) | 2.52× (2.52–2.53) |  |
| walk | 1.546 | 2.970 | (in its total) | 1.92× (1.92–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.082 | 0.074 | (in its total) | 0.90× (0.89–0.91) |  |
| inverse BWT, total | 2.000 | 3.984 | 2.029 | 1.99× (1.99–1.99) | 1.01× (1.01–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 37m24s ± 4m42s |
| 4 threads | 15m00s ± 2m07s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m05s ± 1m10s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m04s ± 1m10s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.06 ns a byte of output at 4 threads (CPU, summed over them), 1.03 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

The latest record: [`561bcdd`](<https://github.com/lmmx/mibz2/commit/561bcddf319890fee68233320693b4cee6bdb560>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50673444387>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.257 s | 816 | 1.0 | 5.08× (5.02–5.14) | 11.98× (11.90–12.07) | 12.33× (12.22–12.44) | 13.66× (13.55–13.77) | 12.98× (12.88–13.07) | 13.02× (12.90–13.13) | 12.71× (12.58–12.84) | 3.82× (3.77–3.86) | 3.55× (3.52–3.58) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.208 s | 1,010 | 1.5 | 3.50× (3.42–3.59) | 7.79× (7.57–8.03) | 9.30× (9.03–9.58) | 9.04× (8.84–9.25) | 8.56× (8.43–8.69) | 15.97× (15.72–16.23) | 15.60× (15.33–15.86) | 4.68× (4.60–4.76) | 4.35× (4.30–4.41) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.111 s | 1,894 | 1.4 | 5.49× (5.32–5.67) | 10.59× (10.39–10.79) | 12.15× (11.91–12.39) | 11.84× (11.51–12.17) | 12.08× (11.72–12.44) | 30.02× (29.11–30.96) | 29.31× (28.51–30.14) | 8.80× (8.51–9.10) | 8.18× (7.94–8.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,312 | 0.7 | 0.70× (0.66–0.75) | 3.35× (3.29–3.40) | 4.77× (4.69–4.84) | 3.92× (3.83–4.00) | 6.98× (6.80–7.16) | 2.87× (2.80–2.95) | 2.88× (2.83–2.94) | 1.31× (1.27–1.35) | 1.36× (1.34–1.38) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,105 | 0.8 | 0.50× (0.49–0.51) | 2.84× (2.78–2.90) | 5.72× (5.59–5.85) | 3.34× (3.27–3.41) | 5.83× (5.70–5.96) | 2.42× (2.35–2.50) | 2.43× (2.37–2.50) | 1.11× (1.07–1.15) | 1.15× (1.12–1.17) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,067 | 0.8 | 0.49× (0.48–0.50) | 2.76× (2.72–2.80) | 5.55× (5.47–5.64) | 3.28× (3.14–3.43) | 5.65× (5.53–5.77) | 2.35× (2.30–2.41) | 2.36× (2.32–2.40) | 1.07× (1.05–1.10) | 1.11× (1.09–1.13) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 681 | 1.2 | 2.88× (2.80–2.96) | 3.41× (3.26–3.58) | 3.92× (3.80–4.05) | 4.35× (4.23–4.48) | 4.98× (4.84–5.12) | 3.19× (3.08–3.30) | 2.96× (2.82–3.10) | 2.13× (2.06–2.20) | 2.15× (2.04–2.26) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 940 | 1.6 | 2.15× (1.84–2.51) | 2.71× (2.21–3.34) | 3.55× (3.11–4.06) | 3.30× (2.82–3.86) | 4.60× (4.03–5.24) | 4.07× (3.55–4.66) | 3.77× (3.25–4.37) | 2.71× (2.37–3.10) | 2.74× (2.37–3.16) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 963 | 2.9 | 1.85× (1.75–1.96) | 2.02× (1.90–2.14) | 3.09× (2.92–3.28) | 2.38× (2.31–2.45) | 4.27× (4.09–4.46) | 4.47× (4.30–4.66) | 4.15× (3.94–4.37) | 2.98× (2.86–3.12) | 3.01× (2.83–3.21) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.096 s | 83 | 9.8 | 1.55× (1.54–1.56) | 3.50× (3.47–3.53) | 3.21× (3.18–3.25) | 3.29× (3.27–3.32) | 3.70× (3.67–3.72) | 3.97× (3.94–4.01) | 4.14× (4.07–4.21) | 1.42× (1.40–1.43) | 1.44× (1.40–1.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 142 | 10.7 | 1.57× (1.47–1.68) | 3.45× (3.34–3.57) | 3.29× (3.17–3.41) | 4.10× (4.01–4.18) | 3.88× (3.79–3.98) | 6.65× (6.47–6.85) | 6.93× (6.69–7.18) | 2.37× (2.30–2.44) | 2.42× (2.32–2.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 174 | 14.4 | 1.63× (1.58–1.68) | 3.22× (3.14–3.30) | 3.21× (3.11–3.32) | 3.90× (3.80–4.01) | 3.99× (3.92–4.06) | 8.27× (8.11–8.44) | 8.62× (8.39–8.86) | 2.95× (2.89–3.01) | 3.00× (2.92–3.09) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 88 | 9.3 | 1.55× (1.54–1.57) | 3.86× (3.78–3.94) | 3.33× (3.29–3.37) | 3.38× (3.34–3.42) | 3.85× (3.82–3.89) | 4.54× (4.50–4.59) | 4.90× (4.83–4.96) | 1.60× (1.58–1.62) | 1.66× (1.64–1.67) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.062 s | 155 | 10.0 | 1.51× (1.49–1.54) | 3.99× (3.53–4.52) | 3.45× (3.39–3.50) | 4.78× (4.47–5.13) | 4.08× (4.02–4.14) | 8.04× (7.92–8.17) | 8.67× (8.56–8.77) | 2.83× (2.79–2.87) | 2.93× (2.90–2.97) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 184 | 14.3 | 1.64× (1.57–1.72) | 3.38× (3.21–3.56) | 3.17× (3.04–3.30) | 4.24× (3.91–4.61) | 3.90× (3.74–4.06) | 9.46× (9.09–9.84) | 10.19× (9.77–10.63) | 3.33× (3.19–3.47) | 3.45× (3.32–3.59) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,047 | 0.9 | 0.80× (0.79–0.82) | 3.22× (3.13–3.31) | 4.41× (4.31–4.52) | 3.52× (3.42–3.63) | 8.10× (7.91–8.30) | 2.64× (2.55–2.72) | 2.67× (2.60–2.73) | 1.29× (1.26–1.32) | 1.10× (1.07–1.12) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 813 | 1.2 | 0.49× (0.48–0.50) | 2.52× (2.47–2.56) | 5.10× (5.02–5.19) | 2.81× (2.77–2.85) | 6.30× (6.20–6.40) | 2.05× (2.01–2.10) | 2.08× (2.04–2.11) | 1.00× (0.99–1.02) | 0.86× (0.84–0.87) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 790 | 1.2 | 0.49× (0.47–0.50) | 2.46× (2.43–2.49) | 4.96× (4.88–5.05) | 2.77× (2.70–2.83) | 6.17× (6.04–6.30) | 2.00× (1.98–2.02) | 2.02× (2.00–2.05) | 0.98× (0.95–1.01) | 0.83× (0.82–0.85) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 312 | 2.6 | 2.25× (2.22–2.28) | 4.75× (4.68–4.81) | 5.36× (5.28–5.44) | 5.43× (5.36–5.50) | 5.81× (5.73–5.89) | 5.69× (5.59–5.79) | 5.52× (5.44–5.59) | 1.83× (1.78–1.88) | 1.78× (1.76–1.81) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 440 | 3.5 | 1.93× (1.68–2.22) | 3.84× (3.61–4.07) | 4.88× (4.64–5.13) | 4.88× (4.63–5.14) | 5.12× (4.95–5.31) | 8.02× (7.70–8.35) | 7.77× (7.53–8.03) | 2.58× (2.46–2.70) | 2.51× (2.43–2.59) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 488 | 5.6 | 1.71× (1.63–1.80) | 3.07× (2.95–3.20) | 3.99× (3.84–4.14) | 4.16× (3.99–4.34) | 4.61× (4.40–4.84) | 8.87× (8.63–9.12) | 8.60× (8.27–8.95) | 2.85× (2.72–2.99) | 2.78× (2.67–2.89) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.05× (5.00–5.11) | 11.89× (11.81–11.98) | 12.23× (12.12–12.34) | 13.57× (13.46–13.69) | 12.90× (12.80–12.99) | 12.93× (12.82–13.05) | 12.63× (12.50–12.76) | 3.80× (3.75–3.84) | 3.51× (3.48–3.54) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.38× (3.32–3.44) | 7.97× (7.81–8.13) | 8.54× (8.43–8.66) | 9.34× (9.21–9.47) | 8.48× (8.33–8.64) | 8.34× (8.23–8.45) | 8.15× (8.03–8.26) | 2.45× (2.40–2.50) | 2.26× (2.22–2.31) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.78× (5.52–6.05) | 12.41× (11.92–12.91) | 12.83× (12.19–13.50) | 13.98× (13.29–14.71) | 12.96× (12.34–13.61) | 9.04× (8.62–9.48) | 8.82× (8.39–9.28) | 2.65× (2.52–2.79) | 2.45× (2.33–2.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.69–0.73) | 2.91× (2.87–2.95) | 4.03× (3.95–4.11) | 3.65× (3.58–3.72) | 6.42× (6.27–6.57) | 2.70× (2.64–2.77) | 2.71× (2.66–2.75) | 1.29× (1.25–1.33) | 0.90× (0.88–0.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.55) | 2.47× (2.42–2.52) | 4.76× (4.66–4.87) | 3.11× (3.06–3.16) | 5.33× (5.23–5.42) | 2.26× (2.21–2.32) | 2.27× (2.22–2.32) | 1.08× (1.05–1.12) | 0.76× (0.74–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.52–0.53) | 2.83× (2.78–2.89) | 4.64× (4.57–4.71) | 3.09× (2.96–3.22) | 5.21× (5.10–5.33) | 2.22× (2.18–2.27) | 2.23× (2.19–2.26) | 1.06× (1.04–1.09) | 0.74× (0.73–0.76) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.77× (2.69–2.85) | 3.07× (2.99–3.16) | 3.64× (3.55–3.74) | 4.16× (4.04–4.28) | 4.75× (4.62–4.88) | 3.06× (2.96–3.17) | 2.84× (2.71–2.98) | 2.06× (1.99–2.13) | 2.00× (1.92–2.08) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.30× (2.23–2.37) | 2.54× (2.46–2.61) | 3.01× (2.93–3.08) | 3.29× (3.15–3.44) | 3.73× (3.64–3.81) | 2.31× (2.25–2.37) | 2.14× (2.06–2.23) | 1.55× (1.51–1.59) | 1.51× (1.47–1.54) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.91× (1.82–2.00) | 1.71× (1.65–1.77) | 2.22× (2.14–2.29) | 2.12× (2.05–2.19) | 2.28× (2.22–2.35) | 1.29× (1.26–1.32) | 1.20× (1.16–1.23) | 0.87× (0.84–0.89) | 0.84× (0.81–0.87) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.54× (1.53–1.55) | 3.41× (3.38–3.43) | 3.15× (3.13–3.18) | 3.25× (3.23–3.28) | 3.65× (3.63–3.68) | 3.92× (3.89–3.96) | 4.09× (4.02–4.15) | 1.41× (1.40–1.42) | 1.38× (1.37–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.43–1.51) | 3.31× (3.17–3.45) | 2.96× (2.87–3.04) | 3.73× (3.61–3.85) | 3.37× (3.28–3.47) | 3.52× (3.41–3.64) | 3.67× (3.53–3.81) | 1.26× (1.22–1.31) | 1.24× (1.20–1.28) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.75× (1.71–1.80) | 3.32× (3.25–3.39) | 2.97× (2.85–3.08) | 3.70× (3.59–3.82) | 3.38× (3.31–3.46) | 2.64× (2.58–2.69) | 2.75× (2.68–2.81) | 0.95× (0.93–0.97) | 0.93× (0.91–0.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.53–1.56) | 3.77× (3.70–3.85) | 3.24× (3.20–3.28) | 3.34× (3.31–3.38) | 3.81× (3.78–3.85) | 4.49× (4.45–4.54) | 4.84× (4.78–4.90) | 1.59× (1.57–1.61) | 1.60× (1.58–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.50–1.52) | 3.64× (3.59–3.69) | 3.17× (3.15–3.19) | 4.12× (4.04–4.20) | 3.63× (3.60–3.66) | 4.19× (4.15–4.22) | 4.51× (4.48–4.54) | 1.48× (1.47–1.50) | 1.49× (1.48–1.50) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.71–1.84) | 3.58× (3.45–3.72) | 2.78× (2.68–2.88) | 3.78× (3.66–3.91) | 3.39× (3.28–3.51) | 2.91× (2.81–3.02) | 3.14× (3.02–3.26) | 1.03× (0.99–1.07) | 1.04× (1.00–1.08) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.85) | 2.62× (2.54–2.70) | 3.73× (3.64–3.82) | 3.15× (3.05–3.25) | 7.06× (6.89–7.23) | 2.40× (2.33–2.46) | 2.43× (2.37–2.48) | 1.25× (1.22–1.28) | 0.86× (0.85–0.87) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.55) | 1.99× (1.96–2.02) | 3.91× (3.84–3.99) | 2.55× (2.52–2.57) | 5.47× (5.41–5.53) | 1.85× (1.82–1.88) | 1.88× (1.85–1.90) | 0.97× (0.95–0.98) | 0.67× (0.65–0.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.54) | 2.33× (2.27–2.39) | 3.85× (3.80–3.91) | 2.55× (2.51–2.60) | 5.46× (5.36–5.55) | 1.84× (1.82–1.86) | 1.86× (1.84–1.89) | 0.96× (0.94–0.98) | 0.66× (0.64–0.68) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.21× (2.18–2.24) | 4.58× (4.53–4.64) | 5.15× (5.07–5.23) | 5.30× (5.23–5.37) | 5.67× (5.60–5.74) | 5.55× (5.44–5.66) | 5.38× (5.31–5.46) | 1.81× (1.76–1.86) | 1.67× (1.65–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.81× (1.79–1.84) | 3.71× (3.62–3.81) | 4.38× (4.30–4.46) | 4.60× (4.51–4.70) | 4.48× (4.39–4.57) | 4.26× (4.16–4.36) | 4.13× (4.04–4.22) | 1.38× (1.34–1.44) | 1.28× (1.25–1.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.81× (1.74–1.88) | 3.13× (3.06–3.20) | 3.45× (3.36–3.54) | 3.72× (3.61–3.82) | 3.61× (3.52–3.71) | 2.62× (2.53–2.71) | 2.54× (2.47–2.61) | 0.85× (0.83–0.87) | 0.79× (0.77–0.81) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.50× (0.49–0.52) | 1.69× (1.68–1.69) | 1.36× (1.36–1.37) | 19.04× (18.98–19.11) | 0.47× (0.46–0.47) | 0.49× (0.49–0.50) | 0.74× (0.73–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.37× (0.36–0.38) | 0.46× (0.37–0.56) | 0.75× (0.72–0.78) | 0.64× (0.62–0.67) | 5.96× (5.77–6.15) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.87) | 1.08× (0.98–1.20) | 1.48× (1.46–1.51) | 1.33× (1.30–1.36) | 8.78× (8.67–8.88) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.23) | 0.18× (0.17–0.19) | 1.94× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.78–4.81) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.92–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.29) | 0.30× (0.30–0.30) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.56× (0.56–0.57) | 2.17× (2.16–2.18) | 0.87× (0.86–0.87) | 10.27× (10.21–10.32) | 0.85× (0.85–0.86) | 0.88× (0.87–0.89) | 0.95× (0.94–0.95) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.70–0.72) | 0.68× (0.59–0.78) | 1.66× (1.64–1.69) | 0.85× (0.83–0.86) | 6.04× (5.93–6.14) | 0.50× (0.49–0.51) | 0.51× (0.50–0.53) | 0.55× (0.55–0.56) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.68× (0.66–0.71) | 0.67× (0.59–0.75) | 1.21× (1.16–1.25) | 0.77× (0.74–0.80) | 3.62× (3.48–3.76) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.33× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.30× (5.28–5.33) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 36 MB | 0.56× (0.55–0.57) | 0.41× (0.38–0.45) | 0.99× (0.97–1.01) | 0.76× (0.74–0.78) | 3.43× (3.37–3.49) | 0.22× (0.21–0.23) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.67–0.73) | 0.50× (0.49–0.51) | 0.95× (0.92–0.97) | 0.90× (0.87–0.93) | 2.77× (2.69–2.84) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.31× (5.30–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.52–0.53) | 0.37× (0.34–0.40) | 0.92× (0.91–0.93) | 0.76× (0.73–0.79) | 3.16× (3.13–3.18) | 0.20× (0.20–0.20) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.64–0.67) | 0.53× (0.50–0.56) | 0.86× (0.84–0.89) | 0.87× (0.85–0.89) | 2.50× (2.44–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.24× (0.23–0.25) | 1.26× (1.26–1.26) | 0.91× (0.91–0.91) | 6.32× (6.31–6.33) | 0.43× (0.43–0.43) | 0.44× (0.44–0.44) | 1.07× (1.07–1.08) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.90–0.90) | 6.10× (6.09–6.12) | 0.41× (0.41–0.42) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.89–0.90) | 6.09× (6.06–6.13) | 0.41× (0.41–0.42) | 0.42× (0.42–0.43) | 1.03× (1.02–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.74–0.75) | 7.03× (7.01–7.05) | 0.44× (0.44–0.45) | 0.46× (0.46–0.46) | 0.68× (0.67–0.68) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.54× (0.52–0.56) | 0.45× (0.41–0.49) | 1.18× (1.13–1.23) | 0.80× (0.77–0.83) | 3.94× (3.80–4.08) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.38× (0.37–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.53) | 0.46× (0.43–0.49) | 0.92× (0.89–0.94) | 0.76× (0.73–0.79) | 2.36× (2.29–2.42) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 816 | 1.23 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,010 | 1.89 | 1.55× (1.53–1.58) | 61% | 1.04× (1.03–1.05) | 1.04× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,894 | 1.75 | 1.43× (1.37–1.50) | 58% | 1.49× (1.47–1.51) | 1.64× (1.60–1.68) |

**Best:** mibz2 at 4 threads (1,894 MB/s); lbzip2 at 4 threads (180 MB/s); pbz2 at 4 threads (345 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.21, lbzip2 1t 0.04, lbzip2 2t 0.19, lbzip2 4t 0.28, pbz2 1t 0.00, pbz2 2t 0.37, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 16%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.26 | 0.02 | 0.06 | 0.111 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (800 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.14 | 7.1% |
| MTF + RLE2 | 0.31 | 15.2% |
| T-vector build | 0.30 | 15.0% |
| walk (the one each build uses) | 1.21 | 59.5% |
| of which: segment assembly | 0.06 | 3.1% |
| RLE1 | 0.04 | 1.9% |
| CRC | 0.03 | 1.3% |
| **total** | 2.03 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.351 | 0.878 | (in its total) | 2.50× (2.49–2.51) |  |
| walk | 1.426 | 2.712 | (in its total) | 1.91× (1.90–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.073 | (in its total) | 0.93× (0.92–0.93) |  |
| inverse BWT, total | 1.855 | 3.662 | 1.893 | 1.98× (1.97–1.98) | 1.02× (1.02–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 37m11s ± 4m24s |
| 4 threads | 16m08s ± 2m19s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m08s ± 1m25s |
| the scanner alone (its serial part) | 5m49s ± 29.4s |
| the workers alone, over 4 | 9m08s ± 1m25s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.20 ns a byte of output at 4 threads (CPU, summed over them), 1.03 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 800.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

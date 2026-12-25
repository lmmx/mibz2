# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4025/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`30c8f2b`](<https://github.com/lmmx/mibz2/commit/30c8f2b8a8bf9f6d87191809b40dbdc6948d87a9>) (2026-12-25).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51774077568>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.251 s | 837 | 4.7 | 5.54× (5.52–5.55) | 12.66× (12.63–12.70) | 13.53× (13.49–13.58) | 14.86× (14.81–14.91) | 13.53× (13.47–13.59) | 14.12× (14.06–14.17) | 13.80× (13.75–13.86) | 4.39× (4.38–4.40) | 3.86× (3.85–3.88) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.136 s | 1,543 | 4.7 | 5.74× (5.64–5.84) | 12.35× (12.14–12.56) | 14.75× (14.45–15.06) | 14.58× (14.37–14.79) | 13.22× (13.03–13.42) | 25.97× (25.54–26.41) | 25.39× (24.99–25.81) | 8.07× (7.95–8.20) | 7.11× (7.01–7.21) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.106 s | 1,981 | 6.5 | 6.20× (6.09–6.31) | 11.33× (11.16–11.51) | 13.57× (13.36–13.79) | 13.29× (13.08–13.50) | 12.93× (12.73–13.14) | 33.59× (33.05–34.15) | 32.85× (32.32–33.39) | 10.44× (10.26–10.63) | 9.20× (9.05–9.34) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,360 | 3.2 | 0.70× (0.68–0.71) | 3.47× (3.41–3.53) | 4.94× (4.85–5.03) | 4.17× (4.09–4.24) | 7.14× (7.01–7.26) | 3.14× (3.09–3.20) | 3.19× (3.13–3.25) | 1.28× (1.27–1.30) | 1.40× (1.38–1.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,176 | 3.8 | 0.53× (0.52–0.54) | 2.97× (2.90–3.04) | 5.97× (5.83–6.12) | 3.57× (3.50–3.64) | 6.05× (5.97–6.14) | 2.68× (2.63–2.74) | 2.72× (2.66–2.79) | 1.10× (1.07–1.12) | 1.20× (1.17–1.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,146 | 3.8 | 0.53× (0.52–0.54) | 2.94× (2.86–3.03) | 5.92× (5.75–6.10) | 3.53× (3.44–3.63) | 5.98× (5.84–6.12) | 2.66× (2.58–2.74) | 2.69× (2.62–2.77) | 1.09× (1.05–1.13) | 1.18× (1.15–1.22) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 662 | 6.2 | 2.78× (2.74–2.82) | 3.45× (3.40–3.49) | 4.17× (4.12–4.23) | 4.48× (4.42–4.54) | 4.95× (4.88–5.01) | 3.33× (3.28–3.37) | 3.07× (3.03–3.12) | 2.17× (2.13–2.21) | 2.17× (2.04–2.29) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,008 | 7.6 | 2.38× (2.29–2.47) | 3.13× (3.01–3.26) | 4.29× (4.16–4.43) | 3.84× (3.67–4.01) | 5.24× (5.08–5.41) | 5.01× (4.82–5.21) | 4.64× (4.47–4.81) | 3.27× (3.17–3.39) | 3.26× (3.01–3.54) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,018 | 13.7 | 1.99× (1.90–2.08) | 2.21× (2.13–2.30) | 3.30× (3.14–3.46) | 2.54× (2.42–2.67) | 4.43× (4.26–4.62) | 5.10× (4.89–5.32) | 4.72× (4.52–4.93) | 3.33× (3.17–3.50) | 3.32× (3.14–3.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 48.9 | 1.61× (1.61–1.62) | 3.57× (3.55–3.60) | 3.29× (3.28–3.30) | 3.33× (3.32–3.35) | 3.66× (3.64–3.67) | 4.04× (4.01–4.06) | 4.15× (4.13–4.16) | 1.46× (1.45–1.46) | 1.45× (1.42–1.49) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 141 | 52.2 | 1.60× (1.56–1.64) | 3.55× (3.47–3.63) | 3.48× (3.38–3.58) | 4.28× (4.19–4.38) | 3.92× (3.82–4.02) | 6.97× (6.79–7.16) | 7.16× (6.99–7.34) | 2.52× (2.46–2.59) | 2.51× (2.44–2.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 175 | 70.7 | 1.75× (1.68–1.81) | 3.33× (3.23–3.44) | 3.32× (3.21–3.43) | 4.06× (3.95–4.16) | 4.03× (3.90–4.15) | 8.58× (8.33–8.84) | 8.81× (8.56–9.08) | 3.10× (3.01–3.19) | 3.09× (2.98–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 83 | 47.4 | 1.58× (1.57–1.59) | 3.79× (3.77–3.80) | 3.26× (3.23–3.30) | 3.33× (3.32–3.35) | 3.80× (3.75–3.85) | 4.55× (4.54–4.57) | 4.87× (4.85–4.89) | 1.62× (1.61–1.62) | 1.67× (1.66–1.68) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 152 | 50.0 | 1.58× (1.57–1.59) | 3.75× (3.68–3.82) | 3.51× (3.44–3.58) | 4.65× (4.61–4.69) | 4.04× (4.01–4.07) | 8.31× (8.26–8.37) | 8.90× (8.85–8.95) | 2.96× (2.94–2.98) | 3.05× (3.03–3.07) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 177 | 70.7 | 1.69× (1.64–1.74) | 3.50× (3.42–3.59) | 3.26× (3.21–3.31) | 4.32× (4.22–4.42) | 3.85× (3.80–3.90) | 9.66× (9.54–9.80) | 10.34× (10.20–10.48) | 3.44× (3.39–3.48) | 3.54× (3.50–3.59) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,081 | 4.2 | 0.82× (0.81–0.83) | 3.33× (3.27–3.39) | 4.68× (4.43–4.94) | 3.78× (3.71–3.85) | 8.15× (8.01–8.29) | 2.89× (2.85–2.94) | 2.95× (2.90–3.00) | 1.25× (1.23–1.27) | 1.13× (1.11–1.15) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 866 | 5.4 | 0.52× (0.51–0.53) | 2.65× (2.60–2.69) | 5.37× (5.28–5.47) | 3.03× (2.99–3.07) | 6.47× (6.37–6.57) | 2.30× (2.26–2.34) | 2.34× (2.30–2.38) | 0.99× (0.98–1.01) | 0.90× (0.89–0.92) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 844 | 5.4 | 0.52× (0.51–0.53) | 2.61× (2.57–2.65) | 5.28× (5.20–5.37) | 2.99× (2.94–3.04) | 6.36× (6.29–6.44) | 2.26× (2.23–2.30) | 2.30× (2.27–2.34) | 0.98× (0.96–0.99) | 0.89× (0.87–0.90) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.053 s | 301 | 13.3 | 2.34× (2.33–2.35) | 4.99× (4.93–5.05) | 5.60× (5.58–5.62) | 5.65× (5.63–5.68) | 5.72× (5.70–5.74) | 5.90× (5.87–5.93) | 5.85× (5.83–5.87) | 1.89× (1.88–1.90) | 1.91× (1.86–1.95) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 442 | 16.8 | 1.80× (1.66–1.96) | 3.89× (3.53–4.28) | 4.92× (4.53–5.34) | 5.09× (4.58–5.65) | 4.94× (4.56–5.37) | 8.26× (7.64–8.93) | 8.19× (7.56–8.87) | 2.64× (2.44–2.86) | 2.67× (2.46–2.89) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 500 | 26.4 | 1.90× (1.83–1.98) | 3.36× (3.13–3.61) | 4.30× (4.16–4.44) | 4.60× (4.48–4.72) | 4.75× (4.63–4.87) | 9.77× (9.52–10.02) | 9.69× (9.43–9.95) | 3.12× (3.05–3.20) | 3.15× (3.05–3.26) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.50× (5.49–5.52) | 12.56× (12.53–12.59) | 13.42× (13.38–13.47) | 14.76× (14.71–14.81) | 13.43× (13.37–13.49) | 14.02× (13.96–14.07) | 13.71× (13.66–13.76) | 4.36× (4.35–4.38) | 3.82× (3.82–3.83) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.60× (5.58–5.62) | 12.92× (12.83–13.01) | 14.25× (14.17–14.34) | 15.44× (15.41–15.48) | 13.39× (13.35–13.43) | 13.82× (13.74–13.90) | 13.52× (13.45–13.59) | 4.30× (4.28–4.33) | 3.77× (3.75–3.79) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.63× (6.51–6.76) | 13.48× (13.27–13.69) | 14.49× (14.27–14.72) | 15.76× (15.53–15.99) | 14.03× (13.86–14.21) | 10.15× (10.02–10.27) | 9.92× (9.79–10.06) | 3.16× (3.12–3.20) | 2.77× (2.73–2.81) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.74) | 3.13× (3.07–3.19) | 4.25× (4.18–4.33) | 3.81× (3.74–3.88) | 6.45× (6.34–6.57) | 2.90× (2.85–2.95) | 2.94× (2.89–3.00) | 1.25× (1.23–1.26) | 0.90× (0.88–0.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.59) | 2.68× (2.62–2.74) | 5.19× (5.10–5.28) | 3.24× (3.17–3.31) | 5.41× (5.33–5.49) | 2.44× (2.39–2.49) | 2.47× (2.41–2.53) | 1.05× (1.03–1.07) | 0.75× (0.74–0.77) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 3.03× (2.91–3.16) | 5.21× (5.08–5.34) | 3.27× (3.19–3.35) | 5.44× (5.33–5.55) | 2.47× (2.40–2.54) | 2.50× (2.43–2.57) | 1.06× (1.03–1.09) | 0.76× (0.74–0.78) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.68× (2.65–2.71) | 3.20× (3.16–3.23) | 3.75× (3.71–3.79) | 4.28× (4.23–4.34) | 4.72× (4.67–4.78) | 3.19× (3.15–3.23) | 2.96× (2.92–3.00) | 2.10× (2.07–2.15) | 1.99× (1.95–2.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.36–2.43) | 2.77× (2.72–2.82) | 3.40× (3.34–3.45) | 3.60× (3.54–3.66) | 3.96× (3.89–4.03) | 2.60× (2.55–2.65) | 2.41× (2.37–2.45) | 1.72× (1.68–1.75) | 1.62× (1.58–1.66) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.05× (1.98–2.13) | 1.88× (1.80–1.96) | 2.34× (2.25–2.42) | 2.26× (2.18–2.34) | 2.40× (2.32–2.49) | 1.44× (1.38–1.49) | 1.33× (1.28–1.38) | 0.95× (0.91–0.99) | 0.89× (0.86–0.93) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.60× (1.59–1.61) | 3.46× (3.45–3.48) | 3.20× (3.18–3.22) | 3.29× (3.28–3.30) | 3.61× (3.59–3.62) | 3.98× (3.96–4.00) | 4.09× (4.07–4.10) | 1.45× (1.44–1.46) | 1.42× (1.42–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.57× (1.56–1.58) | 3.43× (3.41–3.45) | 3.14× (3.13–3.15) | 4.00× (3.97–4.02) | 3.48× (3.46–3.50) | 3.74× (3.72–3.76) | 3.84× (3.82–3.87) | 1.36× (1.36–1.37) | 1.34× (1.33–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.87× (1.81–1.93) | 3.54× (3.46–3.63) | 3.05× (2.97–3.13) | 3.89× (3.81–3.98) | 3.50× (3.41–3.59) | 2.75× (2.68–2.81) | 2.82× (2.75–2.89) | 1.00× (0.98–1.03) | 0.98× (0.96–1.00) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.56–1.58) | 3.70× (3.69–3.71) | 3.19× (3.16–3.22) | 3.30× (3.28–3.31) | 3.76× (3.71–3.81) | 4.50× (4.48–4.51) | 4.81× (4.80–4.83) | 1.61× (1.60–1.61) | 1.61× (1.60–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.56× (1.55–1.57) | 3.67× (3.65–3.69) | 3.16× (3.14–3.19) | 4.24× (4.21–4.27) | 3.58× (3.56–3.60) | 4.26× (4.24–4.29) | 4.56× (4.54–4.59) | 1.53× (1.52–1.53) | 1.52× (1.52–1.53) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.80–1.91) | 3.74× (3.65–3.83) | 2.88× (2.80–2.95) | 3.97× (3.83–4.11) | 3.43× (3.33–3.54) | 3.02× (2.95–3.09) | 3.23× (3.16–3.30) | 1.08× (1.06–1.10) | 1.08× (1.06–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.84–0.86) | 2.87× (2.82–2.91) | 3.95× (3.88–4.02) | 3.35× (3.30–3.40) | 7.04× (6.95–7.14) | 2.60× (2.55–2.64) | 2.65× (2.61–2.70) | 1.21× (1.20–1.23) | 0.88× (0.86–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.19× (2.16–2.22) | 4.26× (4.19–4.33) | 2.69× (2.65–2.74) | 5.53× (5.43–5.62) | 2.02× (1.99–2.06) | 2.07× (2.03–2.11) | 0.95× (0.93–0.96) | 0.68× (0.67–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.56) | 2.48× (2.41–2.56) | 4.23× (4.15–4.31) | 2.73× (2.70–2.76) | 5.58× (5.53–5.63) | 2.05× (2.02–2.08) | 2.09× (2.06–2.12) | 0.96× (0.94–0.97) | 0.69× (0.68–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.30× (2.29–2.30) | 4.73× (4.70–4.76) | 5.41× (5.38–5.44) | 5.51× (5.47–5.54) | 5.57× (5.55–5.60) | 5.74× (5.71–5.78) | 5.70× (5.67–5.72) | 1.86× (1.85–1.87) | 1.72× (1.71–1.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.91× (1.90–1.93) | 3.89× (3.85–3.94) | 4.68× (4.64–4.72) | 4.95× (4.90–5.01) | 4.51× (4.47–4.55) | 4.54× (4.50–4.58) | 4.50× (4.46–4.54) | 1.47× (1.45–1.49) | 1.36× (1.34–1.37) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.00× (1.92–2.08) | 3.39× (3.29–3.50) | 3.82× (3.72–3.92) | 4.13× (4.04–4.21) | 3.83× (3.75–3.91) | 2.89× (2.83–2.95) | 2.86× (2.80–2.93) | 0.94× (0.91–0.96) | 0.86× (0.84–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.49× (0.47–0.50) | 1.68× (1.67–1.68) | 1.36× (1.35–1.36) | 18.94× (18.84–19.03) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.73–0.75) | 0.37× (0.36–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 29 MB | 0.65× (0.64–0.66) | 1.07× (0.95–1.20) | 1.33× (1.31–1.35) | 1.14× (1.12–1.15) | 10.60× (10.49–10.70) | 0.26× (0.26–0.27) | 0.28× (0.27–0.28) | 0.41× (0.41–0.42) | 0.21× (0.20–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.83× (0.83–0.84) | 1.11× (0.97–1.26) | 1.47× (1.44–1.50) | 1.33× (1.31–1.35) | 8.65× (8.59–8.72) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.90–0.91) | 4.80× (4.79–4.80) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.76–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.77–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.54× (0.52–0.57) | 2.18× (2.17–2.19) | 0.86× (0.86–0.87) | 10.30× (10.26–10.34) | 0.86× (0.86–0.87) | 0.88× (0.87–0.89) | 0.97× (0.97–0.98) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.68–0.73) | 0.63× (0.59–0.68) | 1.65× (1.60–1.71) | 0.85× (0.82–0.88) | 6.03× (5.84–6.22) | 0.50× (0.49–0.52) | 0.51× (0.49–0.53) | 0.57× (0.55–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.67–0.71) | 0.72× (0.68–0.77) | 1.23× (1.19–1.28) | 0.78× (0.75–0.81) | 3.66× (3.53–3.79) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.29× (5.28–5.30) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.43× (0.40–0.47) | 1.00× (0.99–1.02) | 0.79× (0.76–0.82) | 3.45× (3.40–3.50) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.68–0.74) | 0.51× (0.49–0.52) | 0.96× (0.93–0.99) | 0.89× (0.86–0.92) | 2.79× (2.71–2.87) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.86) | 5.33× (5.32–5.33) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.53× (0.52–0.54) | 0.40× (0.37–0.44) | 0.94× (0.93–0.96) | 0.80× (0.78–0.83) | 3.24× (3.19–3.28) | 0.21× (0.20–0.21) | 0.22× (0.21–0.22) | 0.33× (0.32–0.33) | 0.16× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.63× (0.62–0.65) | 0.51× (0.49–0.53) | 0.86× (0.84–0.87) | 0.88× (0.85–0.91) | 2.47× (2.42–2.52) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.26) | 1.27× (1.27–1.27) | 0.92× (0.91–0.92) | 6.35× (6.34–6.37) | 0.43× (0.43–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.90× (0.90–0.90) | 6.07× (6.05–6.08) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.89× (0.89–0.90) | 6.06× (6.05–6.07) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.51× (1.50–1.52) | 0.74× (0.73–0.74) | 7.01× (6.98–7.04) | 0.44× (0.44–0.45) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 31 MB | 0.54× (0.53–0.56) | 0.44× (0.40–0.48) | 1.22× (1.18–1.27) | 0.84× (0.81–0.87) | 4.02× (3.92–4.13) | 0.25× (0.25–0.26) | 0.27× (0.26–0.27) | 0.40× (0.39–0.41) | 0.19× (0.19–0.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.52) | 0.45× (0.42–0.49) | 0.92× (0.89–0.94) | 0.76× (0.73–0.79) | 2.36× (2.31–2.42) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 837 | 1.20 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 1,543 | 1.22 | 1.01× (1.01–1.02) | 92% | 1.04× (1.04–1.05) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,981 | 1.67 | 1.38× (1.36–1.40) | 59% | 1.48× (1.47–1.49) | 1.66× (1.65–1.68) |

**Best:** mibz2 at 4 threads (1,981 MB/s); lbzip2 at 4 threads (176 MB/s); pbz2 at 4 threads (322 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.03, mibz2 4t 1.25, lbzip2 1t 0.04, lbzip2 2t 0.29, lbzip2 4t 0.27, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 18%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.23 | 0.02 | 0.06 | 0.106 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3884 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.0% |
| MTF + RLE2 | 1.62 | 15.2% |
| T-vector build | 1.57 | 14.8% |
| walk (the one each build uses) | 6.35 | 59.8% |
| of which: segment assembly | 0.33 | 3.1% |
| RLE1 | 0.20 | 1.8% |
| CRC | 0.14 | 1.3% |
| **total** | 10.62 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.381 | 0.941 | (in its total) | 2.48× (2.47–2.48) |  |
| walk | 1.542 | 2.929 | (in its total) | 1.90× (1.89–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.084 | 0.076 | (in its total) | 0.90× (0.90–0.91) |  |
| inverse BWT, total | 2.006 | 3.946 | 2.050 | 1.97× (1.96–1.97) | 1.02× (1.02–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 36m29s ± 4m18s |
| 4 threads | 15m20s ± 2m10s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m18s ± 1m12s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m18s ± 1m12s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.09 ns a byte of output at 4 threads (CPU, summed over them), 1.00 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3883.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

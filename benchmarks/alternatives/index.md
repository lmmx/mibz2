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

The latest record: [`9b915eb`](<https://github.com/lmmx/mibz2/commit/9b915eb78cf86a14599a627fb11d4d0ac29aae2e>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49677718338>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.287 s | 731 | 3.7 | 4.74× (4.73–4.75) | 10.90× (10.86–10.94) | 11.63× (11.60–11.66) | 12.87× (12.82–12.92) | 11.68× (11.64–11.73) | 12.21× (12.17–12.26) | 11.86× (11.82–11.90) | 3.74× (3.73–3.75) | 3.31× (3.30–3.32) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.221 s | 950 | 5.6 | 3.45× (3.36–3.55) | 7.45× (7.19–7.72) | 8.91× (8.60–9.22) | 8.92× (8.60–9.25) | 8.04× (7.79–8.30) | 15.66× (15.17–16.17) | 15.21× (14.73–15.70) | 4.80× (4.65–4.95) | 4.25× (4.11–4.39) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.135 s | 1,558 | 6.3 | 4.84× (4.77–4.91) | 8.87× (8.69–9.06) | 10.45× (10.24–10.66) | 10.35× (10.18–10.51) | 10.11× (9.95–10.26) | 26.02× (25.63–26.41) | 25.26× (24.91–25.62) | 7.97× (7.87–8.07) | 7.06× (6.96–7.16) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,347 | 2.2 | 0.70× (0.69–0.72) | 3.44× (3.34–3.55) | 4.90× (4.75–5.05) | 4.22× (4.10–4.34) | 7.12× (6.92–7.33) | 3.12× (3.04–3.21) | 3.16× (3.07–3.25) | 1.26× (1.22–1.29) | 1.39× (1.35–1.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,130 | 2.7 | 0.52× (0.51–0.53) | 2.89× (2.83–2.96) | 5.83× (5.70–5.96) | 3.57× (3.50–3.65) | 5.91× (5.81–6.01) | 2.62× (2.57–2.68) | 2.66× (2.60–2.71) | 1.06× (1.02–1.09) | 1.17× (1.14–1.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,133 | 2.6 | 0.52× (0.51–0.54) | 2.91× (2.85–2.97) | 5.85× (5.72–5.97) | 3.60× (3.52–3.67) | 5.94× (5.81–6.08) | 2.63× (2.57–2.69) | 2.66× (2.60–2.73) | 1.06× (1.03–1.08) | 1.17× (1.15–1.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 681 | 4.2 | 2.82× (2.79–2.85) | 3.54× (3.52–3.55) | 4.28× (4.26–4.30) | 4.67× (4.65–4.68) | 5.09× (5.06–5.13) | 3.42× (3.40–3.44) | 3.14× (3.13–3.15) | 2.15× (2.13–2.18) | 2.19× (2.09–2.29) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,034 | 5.3 | 2.47× (2.40–2.54) | 3.22× (3.17–3.28) | 4.41× (4.28–4.54) | 4.06× (3.99–4.14) | 5.44× (5.35–5.53) | 5.16× (5.07–5.26) | 4.74× (4.65–4.83) | 3.25× (3.18–3.33) | 3.30× (3.12–3.50) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,032 | 9.3 | 2.08× (1.99–2.17) | 2.24× (2.13–2.35) | 3.25× (3.01–3.51) | 2.61× (2.49–2.73) | 4.55× (4.37–4.75) | 5.22× (5.01–5.43) | 4.79× (4.60–4.99) | 3.29× (3.15–3.43) | 3.34× (3.16–3.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 81 | 33.7 | 1.60× (1.59–1.60) | 3.51× (3.50–3.53) | 3.22× (3.20–3.25) | 3.27× (3.26–3.29) | 3.64× (3.62–3.65) | 3.99× (3.98–4.00) | 4.15× (4.12–4.17) | 1.46× (1.45–1.47) | 1.46× (1.43–1.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 142 | 36.2 | 1.60× (1.57–1.63) | 3.50× (3.39–3.62) | 3.43× (3.35–3.51) | 4.22× (4.13–4.31) | 3.91× (3.85–3.98) | 6.88× (6.76–7.01) | 7.16× (7.01–7.31) | 2.52× (2.48–2.56) | 2.51× (2.45–2.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 176 | 49.5 | 1.73× (1.68–1.79) | 3.36× (3.27–3.45) | 3.37× (3.27–3.48) | 4.08× (3.97–4.18) | 4.02× (3.92–4.11) | 8.52× (8.31–8.73) | 8.86× (8.63–9.09) | 3.12× (3.04–3.20) | 3.11× (3.02–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.114 s | 84 | 32.5 | 1.58× (1.57–1.59) | 3.74× (3.72–3.76) | 3.22× (3.20–3.24) | 3.31× (3.29–3.33) | 3.73× (3.71–3.74) | 4.52× (4.50–4.54) | 4.85× (4.82–4.87) | 1.62× (1.61–1.63) | 1.69× (1.68–1.70) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 149 | 34.8 | 1.46× (1.33–1.61) | 3.50× (3.20–3.82) | 3.22× (2.93–3.53) | 4.31× (3.92–4.73) | 3.71× (3.39–4.05) | 7.55× (6.91–8.24) | 8.10× (7.42–8.84) | 2.71× (2.48–2.95) | 2.82× (2.58–3.08) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 182 | 49.2 | 1.71× (1.65–1.77) | 3.61× (3.51–3.71) | 3.31× (3.23–3.38) | 4.34× (4.20–4.49) | 3.90× (3.80–4.00) | 9.69× (9.47–9.91) | 10.40× (10.16–10.63) | 3.48× (3.40–3.56) | 3.62× (3.54–3.71) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,087 | 3.0 | 0.81× (0.79–0.83) | 3.31× (3.21–3.42) | 4.66× (4.47–4.87) | 3.82× (3.72–3.93) | 8.10× (7.85–8.35) | 2.87× (2.79–2.95) | 2.91× (2.83–2.99) | 1.22× (1.18–1.26) | 1.13× (1.10–1.17) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 837 | 3.9 | 0.50× (0.49–0.52) | 2.57× (2.51–2.63) | 5.21× (5.09–5.33) | 2.99× (2.92–3.05) | 6.35× (6.27–6.44) | 2.22× (2.18–2.26) | 2.25× (2.20–2.31) | 0.94× (0.91–0.98) | 0.88× (0.86–0.90) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 844 | 3.8 | 0.52× (0.51–0.53) | 2.62× (2.56–2.67) | 5.29× (5.18–5.40) | 3.08× (3.02–3.14) | 6.40× (6.29–6.52) | 2.25× (2.21–2.30) | 2.29× (2.25–2.33) | 0.96× (0.93–0.99) | 0.89× (0.87–0.91) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 306 | 9.1 | 2.34× (2.33–2.35) | 4.89× (4.87–4.91) | 5.64× (5.52–5.77) | 5.69× (5.66–5.72) | 5.76× (5.73–5.78) | 5.94× (5.91–5.97) | 5.81× (5.79–5.84) | 1.89× (1.88–1.89) | 1.76× (1.75–1.77) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 442 | 11.8 | 1.89× (1.84–1.94) | 3.96× (3.86–4.07) | 5.15× (5.01–5.31) | 5.19× (5.07–5.31) | 5.15× (5.04–5.25) | 8.52× (8.35–8.69) | 8.34× (8.18–8.51) | 2.71× (2.65–2.77) | 2.53× (2.48–2.58) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 502 | 18.8 | 1.86× (1.78–1.94) | 3.27× (3.14–3.40) | 4.25× (4.10–4.40) | 4.62× (4.47–4.78) | 4.69× (4.52–4.87) | 9.58× (9.21–9.97) | 9.38× (9.04–9.73) | 3.04× (2.93–3.16) | 2.84× (2.74–2.95) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.72× (4.71–4.73) | 10.82× (10.79–10.86) | 11.55× (11.52–11.58) | 12.80× (12.75–12.85) | 11.62× (11.57–11.66) | 12.14× (12.09–12.19) | 11.79× (11.74–11.84) | 3.72× (3.71–3.74) | 3.28× (3.27–3.29) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.31× (3.28–3.33) | 7.64× (7.56–7.72) | 8.37× (8.32–8.42) | 9.13× (9.06–9.20) | 7.91× (7.86–7.96) | 8.09× (8.04–8.14) | 7.86× (7.80–7.91) | 2.48× (2.46–2.50) | 2.18× (2.17–2.20) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.74× (4.62–4.85) | 9.64× (9.47–9.80) | 10.32× (10.14–10.49) | 11.26× (11.07–11.45) | 10.04× (9.87–10.22) | 7.21× (7.08–7.33) | 7.00× (6.88–7.12) | 2.21× (2.17–2.25) | 1.95× (1.91–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.72–0.76) | 3.12× (3.03–3.21) | 4.24× (4.13–4.36) | 3.88× (3.77–3.99) | 6.46× (6.28–6.65) | 2.89× (2.81–2.98) | 2.93× (2.85–3.01) | 1.23× (1.19–1.26) | 0.89× (0.86–0.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.63× (2.58–2.70) | 5.08× (4.98–5.19) | 3.25× (3.18–3.33) | 5.30× (5.21–5.39) | 2.40× (2.34–2.45) | 2.43× (2.38–2.48) | 1.02× (0.99–1.05) | 0.74× (0.72–0.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.56) | 3.07× (2.97–3.17) | 5.13× (5.02–5.25) | 3.32× (3.26–3.39) | 5.41× (5.30–5.52) | 2.45× (2.40–2.50) | 2.48× (2.43–2.53) | 1.04× (1.02–1.06) | 0.75× (0.74–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.72× (2.69–2.75) | 3.29× (3.27–3.31) | 3.86× (3.83–3.89) | 4.46× (4.43–4.48) | 4.87× (4.83–4.90) | 3.29× (3.26–3.31) | 3.02× (3.00–3.03) | 2.09× (2.06–2.12) | 2.03× (2.01–2.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.35–2.43) | 2.84× (2.76–2.91) | 3.39× (3.32–3.45) | 3.64× (3.58–3.69) | 3.98× (3.92–4.04) | 2.60× (2.56–2.64) | 2.38× (2.34–2.42) | 1.65× (1.62–1.69) | 1.61× (1.57–1.64) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.15× (2.10–2.21) | 1.91× (1.84–1.98) | 2.39× (2.32–2.47) | 2.35× (2.28–2.41) | 2.47× (2.40–2.54) | 1.48× (1.44–1.51) | 1.35× (1.32–1.39) | 0.94× (0.91–0.96) | 0.91× (0.89–0.93) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.59× (1.58–1.59) | 3.42× (3.40–3.44) | 3.14× (3.12–3.16) | 3.23× (3.22–3.25) | 3.59× (3.58–3.61) | 3.94× (3.92–3.95) | 4.09× (4.07–4.12) | 1.45× (1.45–1.46) | 1.43× (1.42–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.57× (1.56–1.57) | 3.42× (3.39–3.44) | 3.12× (3.11–3.13) | 3.96× (3.95–3.97) | 3.48× (3.47–3.50) | 3.67× (3.66–3.68) | 3.82× (3.79–3.84) | 1.35× (1.35–1.36) | 1.33× (1.33–1.33) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.80× (1.73–1.88) | 3.49× (3.43–3.56) | 3.00× (2.96–3.04) | 3.82× (3.74–3.90) | 3.43× (3.38–3.49) | 2.67× (2.63–2.72) | 2.78× (2.73–2.83) | 0.99× (0.97–1.00) | 0.97× (0.95–0.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.56–1.58) | 3.67× (3.64–3.69) | 3.14× (3.13–3.16) | 3.28× (3.25–3.30) | 3.69× (3.67–3.70) | 4.46× (4.45–4.48) | 4.79× (4.77–4.81) | 1.61× (1.61–1.62) | 1.62× (1.61–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.45–1.57) | 3.57× (3.44–3.70) | 3.06× (2.94–3.18) | 4.11× (3.96–4.26) | 3.50× (3.37–3.64) | 4.08× (3.93–4.24) | 4.38× (4.22–4.54) | 1.47× (1.42–1.53) | 1.48× (1.43–1.53) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.80–1.90) | 3.71× (3.62–3.80) | 2.86× (2.80–2.91) | 3.93× (3.85–4.02) | 3.45× (3.39–3.52) | 2.96× (2.90–3.02) | 3.17× (3.11–3.24) | 1.07× (1.05–1.09) | 1.07× (1.05–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.82–0.86) | 2.82× (2.72–2.92) | 3.94× (3.85–4.03) | 3.38× (3.29–3.47) | 6.98× (6.77–7.20) | 2.58× (2.51–2.65) | 2.61× (2.54–2.68) | 1.19× (1.15–1.23) | 0.87× (0.85–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.12× (2.07–2.17) | 4.08× (3.99–4.16) | 2.66× (2.60–2.71) | 5.42× (5.37–5.48) | 1.97× (1.93–2.00) | 1.99× (1.95–2.04) | 0.91× (0.88–0.93) | 0.66× (0.65–0.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.53× (2.42–2.65) | 4.22× (4.14–4.30) | 2.80× (2.75–2.86) | 5.62× (5.52–5.72) | 2.05× (2.01–2.09) | 2.08× (2.05–2.11) | 0.95× (0.92–0.97) | 0.69× (0.68–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.30× (2.29–2.31) | 4.71× (4.68–4.74) | 5.42× (5.32–5.51) | 5.54× (5.51–5.57) | 5.60× (5.58–5.63) | 5.78× (5.75–5.81) | 5.66× (5.63–5.68) | 1.86× (1.85–1.87) | 1.72× (1.71–1.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.89× (1.88–1.90) | 3.86× (3.81–3.90) | 4.61× (4.56–4.66) | 4.88× (4.83–4.92) | 4.48× (4.46–4.50) | 4.47× (4.44–4.50) | 4.37× (4.34–4.40) | 1.44× (1.43–1.45) | 1.33× (1.32–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.98× (1.91–2.04) | 3.33× (3.23–3.43) | 3.76× (3.63–3.90) | 4.14× (3.98–4.32) | 3.79× (3.65–3.93) | 2.85× (2.75–2.94) | 2.79× (2.69–2.88) | 0.92× (0.88–0.95) | 0.85× (0.82–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.50× (0.48–0.52) | 1.69× (1.69–1.70) | 1.37× (1.36–1.38) | 19.14× (19.04–19.24) | 0.47× (0.46–0.47) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.38) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.37× (0.35–0.38) | 0.60× (0.53–0.68) | 0.75× (0.72–0.77) | 0.64× (0.62–0.66) | 5.98× (5.78–6.18) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.23–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.86) | 1.29× (1.14–1.47) | 1.48× (1.45–1.52) | 1.33× (1.29–1.37) | 8.73× (8.60–8.86) | 0.21× (0.20–0.21) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.19) | 0.92× (0.91–0.92) | 0.92× (0.91–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.91–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.70) | 0.56× (0.54–0.58) | 2.20× (2.19–2.21) | 0.87× (0.87–0.88) | 10.37× (10.33–10.41) | 0.85× (0.84–0.86) | 0.89× (0.89–0.90) | 0.97× (0.95–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.72) | 0.69× (0.64–0.75) | 1.70× (1.67–1.72) | 0.85× (0.84–0.86) | 6.14× (6.07–6.22) | 0.50× (0.50–0.51) | 0.52× (0.52–0.53) | 0.57× (0.56–0.58) | 0.28× (0.28–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.70) | 0.68× (0.62–0.75) | 1.22× (1.19–1.26) | 0.76× (0.74–0.78) | 3.64× (3.56–3.73) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.33) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.75–0.76) | 5.29× (5.27–5.31) | 0.34× (0.33–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.58) | 0.45× (0.43–0.48) | 1.00× (0.99–1.02) | 0.80× (0.79–0.82) | 3.47× (3.41–3.53) | 0.22× (0.21–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.68–0.73) | 0.51× (0.49–0.52) | 0.95× (0.93–0.98) | 0.88× (0.85–0.90) | 2.77× (2.69–2.85) | 0.17× (0.16–0.17) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.85–0.86) | 5.31× (5.30–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.50–0.54) | 0.39× (0.37–0.42) | 0.91× (0.89–0.94) | 0.78× (0.75–0.80) | 3.14× (3.06–3.22) | 0.20× (0.19–0.20) | 0.21× (0.20–0.22) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.63–0.67) | 0.53× (0.50–0.56) | 0.87× (0.85–0.89) | 0.90× (0.87–0.93) | 2.51× (2.46–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.26) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.36× (6.34–6.38) | 0.42× (0.42–0.42) | 0.44× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.89–0.90) | 6.10× (6.07–6.13) | 0.40× (0.40–0.40) | 0.42× (0.41–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.88× (0.88–0.89) | 6.06× (6.04–6.08) | 0.40× (0.40–0.40) | 0.42× (0.41–0.42) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.43) | 1.53× (1.53–1.54) | 0.75× (0.74–0.75) | 7.10× (7.08–7.13) | 0.43× (0.43–0.44) | 0.47× (0.46–0.47) | 0.69× (0.68–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.50–0.55) | 0.45× (0.42–0.50) | 1.19× (1.15–1.24) | 0.80× (0.76–0.83) | 3.96× (3.83–4.10) | 0.24× (0.23–0.25) | 0.26× (0.25–0.27) | 0.39× (0.37–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.53× (0.51–0.54) | 0.45× (0.42–0.48) | 0.95× (0.92–0.98) | 0.80× (0.78–0.82) | 2.45× (2.38–2.51) | 0.14× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 731 | 1.38 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 950 | 2.06 | 1.50× (1.49–1.51) | 64% | 1.06× (1.05–1.07) | 1.05× (1.05–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,558 | 2.33 | 1.68× (1.66–1.71) | 53% | 1.50× (1.49–1.51) | 1.69× (1.67–1.71) |

**Best:** mibz2 at 4 threads (1,558 MB/s); lbzip2 at 4 threads (176 MB/s); pbz2 at 4 threads (322 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.74, mibz2 4t 1.19, lbzip2 1t 0.04, lbzip2 2t 0.29, lbzip2 4t 0.29, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.36 | 0.01 | 0.06 | 0.135 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.3% |
| MTF + RLE2 | 1.12 | 15.6% |
| T-vector build | 1.07 | 14.9% |
| walk (the one each build uses) | 4.23 | 58.9% |
| of which: segment assembly | 0.22 | 3.0% |
| RLE1 | 0.13 | 1.8% |
| CRC | 0.10 | 1.4% |
| **total** | 7.17 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.376 | 0.942 | (in its total) | 2.51× (2.50–2.51) |  |
| walk | 1.475 | 2.813 | (in its total) | 1.91× (1.90–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.081 | 0.073 | (in its total) | 0.90× (0.90–0.91) |  |
| inverse BWT, total | 1.932 | 3.828 | 2.008 | 1.98× (1.98–1.99) | 1.04× (1.04–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 41m44s ± 5m02s |
| 4 threads | 19m36s ± 2m46s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m17s ± 1m53s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 13m17s ± 1m53s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.74 ns a byte of output at 4 threads (CPU, summed over them), 1.18 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 9 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

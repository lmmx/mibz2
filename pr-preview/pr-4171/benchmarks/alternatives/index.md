# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4171/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`6658cec`](<https://github.com/lmmx/mibz2/commit/6658cec45bd8c70c416c30cd4b1ec2e499937782>) (2026-12-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52606589587>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.238 s | 882 | 4.5 | 5.78× (5.73–5.83) | 13.27× (13.14–13.41) | 14.08× (13.95–14.21) | 15.62× (15.46–15.78) | 14.15× (14.02–14.28) | 14.76× (14.62–14.91) | 14.36× (14.23–14.49) | 4.58× (4.53–4.63) | 4.03× (3.99–4.06) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.126 s | 1,669 | 4.5 | 6.00× (5.87–6.13) | 12.95× (12.77–13.13) | 15.73× (15.46–16.00) | 15.53× (15.31–15.76) | 14.07× (13.86–14.29) | 27.98× (27.58–28.38) | 27.22× (26.83–27.61) | 8.67× (8.55–8.80) | 7.63× (7.50–7.76) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.099 s | 2,126 | 6.0 | 6.50× (6.38–6.61) | 11.90× (11.76–12.03) | 14.07× (13.78–14.37) | 13.87× (13.64–14.09) | 13.51× (13.29–13.73) | 35.80× (35.16–36.47) | 34.83× (34.23–35.44) | 11.10× (10.90–11.30) | 9.76× (9.61–9.92) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,527 | 2.8 | 0.78× (0.71–0.87) | 4.16× (3.69–4.69) | 5.96× (5.27–6.72) | 4.93× (4.42–5.51) | 8.19× (7.38–9.08) | 3.70× (3.28–4.16) | 3.75× (3.34–4.20) | 1.29× (1.20–1.39) | 1.68× (1.49–1.89) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.015 s | 1,303 | 3.3 | 0.60× (0.56–0.63) | 3.44× (3.21–3.68) | 6.56× (6.20–6.94) | 4.11× (3.86–4.36) | 6.68× (6.26–7.13) | 3.05× (2.86–3.26) | 3.10× (2.91–3.30) | 1.07× (1.02–1.12) | 1.39× (1.30–1.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,270 | 3.4 | 0.60× (0.57–0.63) | 3.36× (3.18–3.56) | 6.29× (5.97–6.62) | 4.05× (3.85–4.25) | 6.58× (6.24–6.94) | 2.99× (2.83–3.15) | 3.03× (2.87–3.19) | 1.04× (1.00–1.09) | 1.36× (1.28–1.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.026 s | 755 | 5.4 | 2.99× (2.93–3.06) | 3.84× (3.73–3.95) | 4.37× (4.34–4.41) | 4.99× (4.86–5.12) | 5.35× (5.22–5.49) | 3.62× (3.53–3.72) | 3.32× (3.23–3.42) | 2.31× (2.26–2.37) | 2.30× (2.24–2.37) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,192 | 6.3 | 2.73× (2.57–2.89) | 3.68× (3.50–3.87) | 5.02× (4.66–5.41) | 4.50× (4.27–4.74) | 5.87× (5.66–6.09) | 5.77× (5.50–6.05) | 5.29× (5.04–5.56) | 3.69× (3.54–3.85) | 3.67× (3.49–3.86) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.016 s | 1,225 | 10.8 | 2.35× (2.21–2.49) | 2.56× (2.30–2.84) | 3.59× (3.30–3.91) | 3.02× (2.80–3.27) | 4.96× (4.72–5.22) | 5.97× (5.60–6.36) | 5.48× (5.14–5.83) | 3.81× (3.60–4.05) | 3.80× (3.56–4.05) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 48.3 | 1.60× (1.58–1.61) | 3.53× (3.51–3.56) | 3.24× (3.21–3.26) | 3.32× (3.30–3.34) | 3.61× (3.60–3.63) | 4.06× (4.03–4.09) | 4.22× (4.19–4.25) | 1.45× (1.45–1.46) | 1.45× (1.44–1.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 143 | 50.9 | 1.57× (1.54–1.60) | 3.45× (3.38–3.53) | 3.39× (3.31–3.47) | 4.18× (4.10–4.26) | 3.80× (3.71–3.89) | 7.06× (6.93–7.19) | 7.33× (7.19–7.47) | 2.53× (2.48–2.58) | 2.52× (2.48–2.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.045 s | 178 | 68.4 | 1.71× (1.67–1.76) | 3.37× (3.29–3.45) | 3.27× (3.20–3.35) | 4.05× (3.95–4.14) | 3.92× (3.83–4.02) | 8.86× (8.67–9.06) | 9.21× (9.00–9.41) | 3.17× (3.10–3.25) | 3.17× (3.10–3.24) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.113 s | 85 | 46.6 | 1.59× (1.57–1.60) | 3.78× (3.75–3.81) | 3.24× (3.21–3.28) | 3.37× (3.34–3.40) | 3.71× (3.69–3.73) | 4.59× (4.56–4.62) | 4.92× (4.89–4.96) | 1.62× (1.62–1.63) | 1.70× (1.69–1.71) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 152 | 48.5 | 1.56× (1.52–1.60) | 3.70× (3.65–3.76) | 3.41× (3.33–3.49) | 4.65× (4.33–4.99) | 3.86× (3.80–3.92) | 8.28× (8.12–8.44) | 8.88× (8.72–9.04) | 2.93× (2.87–2.99) | 3.06× (3.01–3.12) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 186 | 67.8 | 1.70× (1.64–1.77) | 3.55× (3.40–3.71) | 3.25× (3.14–3.36) | 4.33× (4.17–4.50) | 3.80× (3.67–3.93) | 10.04× (9.71–10.37) | 10.77× (10.41–11.13) | 3.55× (3.44–3.67) | 3.71× (3.59–3.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.007 s | 1,418 | 3.2 | 0.88× (0.81–0.95) | 4.17× (3.81–4.57) | 5.83× (5.30–6.42) | 4.64× (4.26–5.06) | 9.66× (8.93–10.45) | 3.48× (3.19–3.80) | 3.53× (3.24–3.84) | 1.33× (1.27–1.39) | 1.42× (1.29–1.56) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.010 s | 1,010 | 4.5 | 0.59× (0.56–0.62) | 3.10× (2.92–3.29) | 5.64× (5.42–5.87) | 3.49× (3.31–3.68) | 7.23× (6.85–7.64) | 2.59× (2.45–2.73) | 2.62× (2.49–2.76) | 0.99× (0.95–1.02) | 1.05× (0.99–1.12) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 930 | 4.8 | 0.56× (0.54–0.58) | 2.91× (2.77–3.06) | 5.28× (5.08–5.49) | 3.32× (3.18–3.46) | 6.78× (6.48–7.09) | 2.43× (2.31–2.54) | 2.46× (2.35–2.57) | 0.92× (0.89–0.96) | 0.99× (0.94–1.04) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 318 | 12.6 | 2.41× (2.38–2.43) | 5.04× (4.97–5.10) | 5.80× (5.74–5.87) | 5.85× (5.78–5.92) | 5.91× (5.84–5.97) | 6.11× (6.04–6.18) | 5.98× (5.92–6.05) | 1.93× (1.91–1.94) | 1.81× (1.79–1.84) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.034 s | 471 | 15.6 | 1.87× (1.69–2.08) | 3.98× (3.60–4.39) | 4.98× (4.50–5.53) | 5.18× (4.69–5.71) | 5.10× (4.61–5.64) | 8.74× (7.90–9.67) | 8.56× (7.74–9.47) | 2.76× (2.49–3.05) | 2.59× (2.34–2.87) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.029 s | 538 | 25.3 | 1.97× (1.91–2.03) | 3.55× (3.44–3.66) | 4.66× (4.42–4.91) | 4.89× (4.71–5.09) | 4.94× (4.81–5.07) | 10.58× (10.26–10.92) | 10.37× (10.06–10.68) | 3.34× (3.24–3.44) | 3.14× (3.04–3.24) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.75× (5.70–5.80) | 13.17× (13.04–13.31) | 13.98× (13.85–14.11) | 15.53× (15.36–15.69) | 14.07× (13.93–14.20) | 14.68× (14.53–14.82) | 14.28× (14.15–14.41) | 4.55× (4.50–4.60) | 3.98× (3.95–4.02) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.83× (5.76–5.89) | 13.41× (13.29–13.53) | 14.78× (14.70–14.86) | 16.16× (16.04–16.27) | 14.01× (13.91–14.11) | 14.61× (14.53–14.70) | 14.22× (14.11–14.32) | 4.53× (4.51–4.56) | 3.96× (3.93–4.00) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.97× (6.92–7.03) | 14.12× (14.06–14.19) | 15.06× (14.96–15.17) | 16.52× (16.44–16.60) | 14.78× (14.71–14.85) | 10.86× (10.81–10.91) | 10.57× (10.52–10.61) | 3.37× (3.35–3.39) | 2.95× (2.93–2.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.81× (0.74–0.89) | 3.73× (3.33–4.18) | 4.95× (4.43–5.52) | 4.56× (4.09–5.09) | 7.50× (6.77–8.32) | 3.45× (3.07–3.87) | 3.48× (3.11–3.90) | 1.27× (1.18–1.36) | 1.03× (0.92–1.14) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.63× (0.60–0.66) | 3.07× (2.88–3.29) | 5.76× (5.47–6.08) | 3.73× (3.51–3.97) | 6.02× (5.63–6.42) | 2.79× (2.62–2.98) | 2.82× (2.65–3.01) | 1.03× (0.98–1.07) | 0.83× (0.78–0.88) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.61× (0.58–0.65) | 3.42× (3.24–3.62) | 5.68× (5.43–5.95) | 3.74× (3.55–3.94) | 6.02× (5.69–6.37) | 2.78× (2.63–2.94) | 2.81× (2.66–2.97) | 1.02× (0.98–1.07) | 0.83× (0.79–0.87) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.83–2.97) | 3.53× (3.43–3.64) | 4.12× (4.00–4.24) | 4.81× (4.66–4.95) | 5.15× (5.01–5.30) | 3.50× (3.40–3.60) | 3.22× (3.12–3.32) | 2.25× (2.20–2.31) | 2.17× (2.11–2.23) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.70× (2.58–2.83) | 3.21× (3.07–3.35) | 3.86× (3.65–4.07) | 4.19× (3.99–4.39) | 4.46× (4.28–4.64) | 2.97× (2.83–3.12) | 2.73× (2.60–2.87) | 1.91× (1.83–2.00) | 1.84× (1.75–1.93) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.49× (2.30–2.68) | 2.24× (2.13–2.35) | 2.79× (2.66–2.92) | 2.77× (2.63–2.93) | 2.84× (2.71–2.98) | 1.74× (1.65–1.84) | 1.60× (1.52–1.69) | 1.12× (1.07–1.18) | 1.08× (1.02–1.14) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.59× (1.57–1.60) | 3.46× (3.44–3.49) | 3.14× (3.12–3.16) | 3.28× (3.26–3.31) | 3.57× (3.56–3.59) | 4.02× (3.98–4.05) | 4.17× (4.14–4.21) | 1.45× (1.44–1.45) | 1.42× (1.41–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.56× (1.54–1.58) | 3.41× (3.38–3.44) | 3.10× (3.06–3.13) | 3.94× (3.89–3.98) | 3.42× (3.38–3.46) | 3.80× (3.76–3.85) | 3.95× (3.90–4.00) | 1.37× (1.36–1.38) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.84× (1.80–1.89) | 3.44× (3.37–3.52) | 3.00× (2.94–3.06) | 3.87× (3.79–3.95) | 3.43× (3.38–3.49) | 2.81× (2.77–2.86) | 2.92× (2.88–2.97) | 1.01× (1.00–1.03) | 0.99× (0.98–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.58× (1.57–1.59) | 3.72× (3.70–3.75) | 3.17× (3.13–3.20) | 3.34× (3.31–3.37) | 3.68× (3.65–3.70) | 4.55× (4.52–4.59) | 4.88× (4.84–4.92) | 1.62× (1.61–1.63) | 1.62× (1.61–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.56× (1.55–1.57) | 3.69× (3.66–3.73) | 3.15× (3.12–3.18) | 4.24× (4.20–4.28) | 3.55× (3.52–3.58) | 4.36× (4.31–4.41) | 4.68× (4.63–4.73) | 1.55× (1.54–1.57) | 1.55× (1.54–1.57) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.87× (1.82–1.93) | 3.72× (3.59–3.86) | 2.84× (2.74–2.95) | 3.98× (3.83–4.13) | 3.45× (3.36–3.54) | 3.12× (3.04–3.21) | 3.35× (3.26–3.45) | 1.11× (1.08–1.14) | 1.11× (1.08–1.14) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.90× (0.83–0.97) | 3.46× (3.19–3.76) | 4.62× (4.27–5.01) | 4.10× (3.78–4.45) | 8.39× (7.77–9.05) | 3.13× (2.89–3.40) | 3.16× (2.92–3.43) | 1.28× (1.23–1.34) | 1.02× (0.95–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.64× (0.61–0.67) | 2.54× (2.41–2.68) | 4.74× (4.54–4.94) | 3.15× (3.00–3.31) | 6.32× (5.98–6.67) | 2.33× (2.21–2.45) | 2.35× (2.24–2.47) | 0.95× (0.92–0.99) | 0.76× (0.73–0.79) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.56–0.61) | 2.72× (2.56–2.89) | 4.40× (4.21–4.59) | 3.02× (2.89–3.17) | 5.98× (5.72–6.26) | 2.20× (2.10–2.31) | 2.23× (2.13–2.33) | 0.90× (0.86–0.94) | 0.72× (0.69–0.74) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.37× (2.34–2.40) | 4.90× (4.84–4.96) | 5.56× (5.50–5.62) | 5.73× (5.65–5.81) | 5.79× (5.72–5.86) | 5.98× (5.91–6.06) | 5.86× (5.79–5.93) | 1.90× (1.89–1.92) | 1.76× (1.75–1.78) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.96× (1.92–2.01) | 4.03× (3.94–4.12) | 4.79× (4.69–4.90) | 5.10× (4.98–5.23) | 4.68× (4.59–4.77) | 4.79× (4.68–4.90) | 4.69× (4.58–4.80) | 1.52× (1.49–1.56) | 1.41× (1.38–1.44) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.00× (1.91–2.09) | 3.43× (3.35–3.51) | 3.82× (3.73–3.92) | 4.19× (4.08–4.32) | 3.86× (3.77–3.97) | 2.99× (2.91–3.07) | 2.93× (2.86–3.01) | 0.95× (0.93–0.98) | 0.88× (0.86–0.90) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.50× (0.50–0.51) | 0.46× (0.44–0.49) | 1.59× (1.58–1.60) | 1.28× (1.27–1.29) | 17.94× (17.85–18.03) | 0.45× (0.44–0.45) | 0.47× (0.47–0.47) | 0.70× (0.69–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.71) | 1.16× (1.03–1.31) | 1.45× (1.42–1.48) | 1.22× (1.20–1.24) | 11.47× (11.38–11.57) | 0.29× (0.28–0.29) | 0.30× (0.30–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.86–0.88) | 1.18× (0.98–1.42) | 1.51× (1.48–1.55) | 1.37× (1.34–1.39) | 8.95× (8.82–9.08) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.19–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.81× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.77) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.68) | 0.55× (0.54–0.57) | 2.17× (2.15–2.18) | 0.87× (0.86–0.87) | 10.22× (10.17–10.27) | 0.86× (0.85–0.86) | 0.87× (0.86–0.89) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.67–0.71) | 0.69× (0.61–0.78) | 1.65× (1.60–1.69) | 0.83× (0.81–0.85) | 5.95× (5.79–6.12) | 0.50× (0.48–0.51) | 0.51× (0.49–0.52) | 0.56× (0.54–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.70) | 0.73× (0.66–0.80) | 1.19× (1.12–1.26) | 0.74× (0.69–0.78) | 3.55× (3.37–3.72) | 0.29× (0.27–0.30) | 0.29× (0.28–0.30) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.29× (5.27–5.31) | 0.34× (0.34–0.35) | 0.36× (0.35–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.59× (0.57–0.61) | 0.49× (0.48–0.49) | 1.05× (1.03–1.07) | 0.80× (0.76–0.84) | 3.62× (3.58–3.67) | 0.23× (0.23–0.23) | 0.24× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.67–0.71) | 0.49× (0.48–0.50) | 0.93× (0.92–0.94) | 0.88× (0.85–0.90) | 2.71× (2.68–2.75) | 0.17× (0.16–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.85–0.86) | 5.33× (5.31–5.35) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.55× (0.54–0.56) | 0.39× (0.36–0.43) | 0.96× (0.94–0.99) | 0.78× (0.76–0.81) | 3.30× (3.22–3.38) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.62–0.65) | 0.50× (0.46–0.54) | 0.85× (0.83–0.87) | 0.89× (0.86–0.91) | 2.45× (2.39–2.51) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.23–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.25× (0.23–0.26) | 1.26× (1.25–1.26) | 0.91× (0.91–0.92) | 6.30× (6.27–6.32) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.08× (1.07–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.89× (0.88–0.89) | 6.07× (6.04–6.10) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.88× (0.88–0.89) | 6.04× (6.01–6.08) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.03× (1.02–1.05) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.41× (0.41–0.42) | 1.51× (1.50–1.51) | 0.73× (0.73–0.74) | 6.98× (6.96–7.00) | 0.44× (0.44–0.44) | 0.46× (0.46–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 31 MB | 0.54× (0.52–0.56) | 0.47× (0.43–0.51) | 1.22× (1.18–1.27) | 0.81× (0.78–0.85) | 3.99× (3.86–4.14) | 0.25× (0.24–0.26) | 0.27× (0.25–0.28) | 0.39× (0.38–0.40) | 0.19× (0.18–0.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.51–0.55) | 0.45× (0.42–0.48) | 0.95× (0.92–0.99) | 0.77× (0.73–0.80) | 2.42× (2.35–2.50) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 882 | 1.14 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 1,669 | 1.15 | 1.00× (0.99–1.02) | 95% | 1.02× (1.02–1.03) | 1.02× (1.01–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 2,126 | 1.55 | 1.35× (1.33–1.37) | 61% | 1.45× (1.44–1.46) | 1.64× (1.62–1.65) |

**Best:** mibz2 at 4 threads (2,126 MB/s); lbzip2 at 4 threads (180 MB/s); pbz2 at 4 threads (330 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.06, mibz2 4t 1.17, lbzip2 1t 0.04, lbzip2 2t 0.20, lbzip2 4t 0.24, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.21 | 0.02 | 0.06 | 0.099 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3900 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.1% |
| MTF + RLE2 | 1.61 | 15.4% |
| T-vector build | 1.54 | 14.7% |
| walk (the one each build uses) | 6.26 | 59.7% |
| of which: segment assembly | 0.31 | 3.0% |
| RLE1 | 0.19 | 1.8% |
| CRC | 0.14 | 1.3% |
| **total** | 10.49 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.370 | 0.941 | (in its total) | 2.54× (2.54–2.55) |  |
| walk | 1.512 | 2.900 | (in its total) | 1.92× (1.92–1.93) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.072 | (in its total) | 0.91× (0.90–0.91) |  |
| inverse BWT, total | 1.962 | 3.912 | 2.045 | 2.00× (1.99–2.00) | 1.04× (1.04–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 34m39s ± 4m03s |
| 4 threads | 14m17s ± 2m01s |
| 4 threads, the sample's overlap gap as a fixed cost | 7m34s ± 1m06s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 7m34s ± 1m06s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 0.99 ns a byte of output at 4 threads (CPU, summed over them), 0.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3900.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3467/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`b377001`](<https://github.com/lmmx/mibz2/commit/b3770017298f3418def43242cd04c4d6223c5206>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49554803952>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.265 s | 791 | 4.6 | 4.80× (4.63–4.98) | 11.33× (10.96–11.72) | 11.52× (11.15–11.91) | 12.90× (12.53–13.29) | 12.21× (11.81–12.63) | 12.47× (11.92–13.04) | 12.18× (11.70–12.67) | 3.60× (3.46–3.74) | 3.42× (3.32–3.52) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.208 s | 1,007 | 6.8 | 3.59× (3.42–3.78) | 7.66× (7.18–8.18) | 8.82× (8.25–9.44) | 8.81× (8.15–9.53) | 8.17× (7.65–8.72) | 15.66× (14.68–16.70) | 15.29× (14.23–16.43) | 4.52× (4.25–4.80) | 4.29× (4.00–4.61) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.167 s | 1,257 | 10.8 | 3.54× (3.41–3.67) | 6.75× (6.49–7.03) | 7.78× (7.44–8.13) | 7.70× (7.42–7.98) | 7.88× (7.57–8.20) | 19.86× (18.99–20.77) | 19.39× (18.68–20.13) | 5.73× (5.47–5.99) | 5.44× (5.16–5.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,320 | 3.0 | 0.68× (0.66–0.70) | 3.38× (3.24–3.53) | 4.79× (4.64–4.95) | 3.81× (3.69–3.94) | 6.81× (6.60–7.03) | 2.83× (2.74–2.93) | 2.86× (2.76–2.97) | 1.31× (1.25–1.37) | 1.34× (1.31–1.38) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,102 | 3.7 | 0.51× (0.49–0.54) | 2.90× (2.77–3.03) | 5.83× (5.65–6.03) | 3.28× (3.16–3.40) | 5.74× (5.56–5.93) | 2.42× (2.30–2.54) | 2.45× (2.32–2.58) | 1.12× (1.06–1.18) | 1.15× (1.12–1.18) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,117 | 3.6 | 0.52× (0.49–0.54) | 2.90× (2.85–2.95) | 5.66× (5.46–5.86) | 3.31× (3.21–3.42) | 5.88× (5.59–6.17) | 2.41× (2.30–2.53) | 2.44× (2.33–2.55) | 1.11× (1.07–1.17) | 1.15× (1.11–1.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 683 | 5.6 | 2.93× (2.82–3.04) | 3.48× (3.33–3.64) | 4.03× (3.83–4.24) | 4.45× (4.22–4.70) | 5.07× (4.87–5.28) | 3.27× (3.12–3.43) | 3.04× (2.90–3.18) | 2.14× (2.07–2.21) | 2.24× (2.11–2.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 931 | 7.3 | 2.24× (2.14–2.35) | 2.88× (2.60–3.18) | 4.10× (3.75–4.49) | 3.47× (3.27–3.68) | 4.98× (4.68–5.29) | 4.46× (4.11–4.84) | 4.14× (3.83–4.48) | 2.92× (2.75–3.09) | 3.06× (2.82–3.31) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 968 | 13.3 | 1.91× (1.83–1.99) | 2.11× (1.97–2.25) | 3.13× (2.94–3.33) | 2.51× (2.36–2.68) | 4.30× (4.18–4.43) | 4.58× (4.34–4.83) | 4.25× (4.08–4.43) | 3.00× (2.89–3.10) | 3.14× (2.97–3.31) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.096 s | 83 | 44.3 | 1.53× (1.46–1.60) | 3.39× (3.28–3.50) | 3.14× (3.03–3.26) | 3.25× (3.16–3.34) | 3.60× (3.47–3.73) | 3.89× (3.70–4.10) | 4.01× (3.84–4.18) | 1.42× (1.36–1.48) | 1.46× (1.38–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 144 | 47.9 | 1.55× (1.49–1.61) | 3.49× (3.34–3.64) | 3.37× (3.25–3.48) | 4.21× (4.04–4.39) | 3.94× (3.84–4.04) | 6.90× (6.51–7.33) | 7.10× (6.83–7.38) | 2.52× (2.37–2.68) | 2.59× (2.42–2.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.045 s | 177 | 64.5 | 1.66× (1.61–1.70) | 3.27× (3.11–3.44) | 3.22× (3.09–3.35) | 3.89× (3.70–4.10) | 3.97× (3.83–4.12) | 8.45× (7.97–8.95) | 8.69× (8.39–9.01) | 3.08× (2.94–3.24) | 3.17× (3.03–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 88 | 42.0 | 1.54× (1.43–1.66) | 3.66× (3.42–3.93) | 3.18× (2.97–3.42) | 3.26× (3.03–3.51) | 3.65× (3.39–3.93) | 4.44× (4.16–4.75) | 4.78× (4.39–5.20) | 1.58× (1.43–1.75) | 1.63× (1.49–1.78) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 152 | 45.5 | 1.49× (1.41–1.57) | 3.49× (3.32–3.67) | 3.32× (3.19–3.46) | 4.47× (4.23–4.72) | 3.83× (3.67–4.01) | 7.87× (7.43–8.34) | 8.46× (8.02–8.92) | 2.80× (2.66–2.96) | 2.89× (2.73–3.05) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 183 | 64.3 | 1.62× (1.58–1.66) | 3.34× (3.19–3.50) | 3.15× (3.04–3.27) | 4.19× (4.00–4.38) | 3.85× (3.71–4.00) | 9.61× (9.13–10.12) | 10.33× (9.89–10.79) | 3.43× (3.24–3.62) | 3.53× (3.36–3.70) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,042 | 4.0 | 0.80× (0.77–0.84) | 3.32× (3.13–3.52) | 4.63× (4.37–4.90) | 3.52× (3.40–3.65) | 8.10× (7.84–8.38) | 2.64× (2.57–2.72) | 2.68× (2.60–2.76) | 1.27× (1.22–1.31) | 1.11× (1.08–1.14) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 794 | 5.4 | 0.49× (0.47–0.52) | 2.46× (2.36–2.56) | 5.03× (4.80–5.28) | 2.74× (2.59–2.90) | 6.11× (5.87–6.36) | 2.01× (1.92–2.10) | 2.03× (1.96–2.11) | 0.96× (0.92–1.01) | 0.84× (0.81–0.88) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 816 | 5.2 | 0.50× (0.48–0.52) | 2.62× (2.45–2.80) | 5.21× (4.99–5.45) | 2.75× (2.64–2.86) | 6.19× (5.94–6.46) | 2.07× (2.01–2.12) | 2.10× (2.05–2.15) | 0.99× (0.95–1.03) | 0.87× (0.83–0.90) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 313 | 11.9 | 2.26× (2.20–2.31) | 4.79× (4.66–4.91) | 5.37× (5.16–5.58) | 5.45× (5.17–5.73) | 5.73× (5.50–5.97) | 5.60× (5.34–5.86) | 5.53× (5.35–5.72) | 1.81× (1.73–1.89) | 1.82× (1.77–1.88) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 443 | 15.8 | 1.76× (1.69–1.83) | 3.76× (3.55–3.99) | 4.77× (4.54–5.01) | 5.01× (4.57–5.49) | 5.05× (4.94–5.16) | 7.75× (7.28–8.25) | 7.66× (7.27–8.07) | 2.51× (2.38–2.65) | 2.53× (2.42–2.64) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 508 | 25.0 | 1.71× (1.63–1.81) | 3.08× (2.91–3.26) | 4.09× (3.86–4.33) | 4.29× (4.03–4.57) | 4.65× (4.39–4.92) | 8.87× (8.26–9.52) | 8.76× (8.20–9.35) | 2.87× (2.73–3.02) | 2.89× (2.73–3.06) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.78× (4.61–4.96) | 11.27× (10.91–11.65) | 11.46× (11.08–11.85) | 12.85× (12.48–13.23) | 12.16× (11.77–12.57) | 12.42× (11.88–12.98) | 12.12× (11.65–12.61) | 3.58× (3.44–3.73) | 3.39× (3.29–3.49) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.39× (3.26–3.52) | 7.89× (7.57–8.23) | 8.30× (7.86–8.77) | 9.24× (8.75–9.76) | 8.21× (7.86–8.57) | 8.29× (7.80–8.81) | 8.09× (7.65–8.56) | 2.39× (2.30–2.49) | 2.26× (2.14–2.39) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.33× (3.22–3.43) | 7.10× (6.88–7.33) | 7.36× (7.14–7.59) | 8.10× (7.86–8.34) | 7.53× (7.29–7.78) | 5.33× (5.11–5.55) | 5.20× (5.04–5.36) | 1.54× (1.48–1.60) | 1.45× (1.39–1.53) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.69–0.73) | 2.88× (2.78–2.99) | 3.96× (3.82–4.11) | 3.54× (3.42–3.67) | 6.27× (6.07–6.47) | 2.66× (2.57–2.75) | 2.69× (2.59–2.80) | 1.28× (1.22–1.34) | 0.91× (0.86–0.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.53–0.58) | 2.52× (2.40–2.64) | 4.81× (4.61–5.02) | 3.03× (2.92–3.15) | 5.24× (5.07–5.42) | 2.25× (2.14–2.36) | 2.28× (2.16–2.40) | 1.08× (1.03–1.14) | 0.77× (0.73–0.82) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.52–0.56) | 2.90× (2.86–2.95) | 4.73× (4.67–4.80) | 3.08× (2.99–3.18) | 5.36× (5.10–5.62) | 2.25× (2.15–2.36) | 2.28× (2.18–2.38) | 1.08× (1.03–1.13) | 0.77× (0.73–0.81) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.82× (2.71–2.93) | 3.15× (3.02–3.29) | 3.71× (3.54–3.89) | 4.26× (4.04–4.49) | 4.84× (4.65–5.04) | 3.14× (3.00–3.29) | 2.92× (2.79–3.06) | 2.07× (2.01–2.14) | 2.06× (1.98–2.13) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.33× (2.25–2.40) | 2.58× (2.46–2.70) | 3.15× (2.99–3.32) | 3.31× (3.21–3.43) | 3.80× (3.68–3.92) | 2.37× (2.24–2.50) | 2.20× (2.07–2.34) | 1.56× (1.51–1.61) | 1.55× (1.49–1.61) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.97× (1.86–2.10) | 1.75× (1.67–1.83) | 2.19× (2.09–2.29) | 2.13× (2.03–2.24) | 2.32× (2.21–2.42) | 1.31× (1.23–1.39) | 1.21× (1.17–1.26) | 0.86× (0.83–0.90) | 0.86× (0.81–0.90) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.45–1.59) | 3.32× (3.22–3.42) | 3.06× (2.94–3.18) | 3.21× (3.12–3.30) | 3.56× (3.43–3.69) | 3.85× (3.66–4.05) | 3.96× (3.80–4.13) | 1.42× (1.36–1.48) | 1.41× (1.34–1.48) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.50× (1.45–1.55) | 3.30× (3.23–3.37) | 3.00× (2.91–3.08) | 3.83× (3.69–3.98) | 3.41× (3.34–3.49) | 3.65× (3.47–3.83) | 3.76× (3.61–3.91) | 1.34× (1.26–1.43) | 1.34× (1.26–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.69–1.80) | 3.36× (3.23–3.50) | 2.81× (2.67–2.97) | 3.68× (3.50–3.86) | 3.34× (3.23–3.46) | 2.68× (2.53–2.83) | 2.75× (2.65–2.86) | 0.98× (0.94–1.03) | 0.98× (0.94–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.43–1.66) | 3.58× (3.34–3.83) | 3.11× (2.89–3.34) | 3.23× (3.00–3.47) | 3.61× (3.36–3.89) | 4.39× (4.12–4.69) | 4.72× (4.34–5.14) | 1.57× (1.43–1.74) | 1.56× (1.42–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.43–1.55) | 3.51× (3.38–3.65) | 3.07× (2.94–3.21) | 4.09× (3.96–4.23) | 3.46× (3.34–3.59) | 4.15× (3.97–4.35) | 4.46× (4.30–4.64) | 1.49× (1.44–1.54) | 1.48× (1.40–1.55) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.74× (1.67–1.81) | 3.58× (3.45–3.72) | 2.77× (2.68–2.86) | 3.82× (3.68–3.97) | 3.35× (3.24–3.46) | 2.98× (2.85–3.11) | 3.20× (3.08–3.33) | 1.07× (1.02–1.11) | 1.06× (1.00–1.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.79–0.87) | 2.68× (2.58–2.78) | 3.81× (3.65–3.98) | 3.17× (3.03–3.32) | 7.12× (6.83–7.42) | 2.41× (2.34–2.50) | 2.45× (2.35–2.54) | 1.23× (1.19–1.28) | 0.86× (0.84–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.52–0.58) | 2.04× (1.99–2.10) | 3.86× (3.72–4.01) | 2.50× (2.37–2.65) | 5.34× (5.14–5.55) | 1.82× (1.75–1.89) | 1.84× (1.78–1.91) | 0.93× (0.89–0.96) | 0.65× (0.62–0.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.52–0.55) | 2.37× (2.24–2.52) | 3.91× (3.76–4.08) | 2.51× (2.42–2.61) | 5.42× (5.21–5.65) | 1.88× (1.83–1.93) | 1.90× (1.85–1.95) | 0.96× (0.92–0.99) | 0.67× (0.65–0.68) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.22× (2.17–2.27) | 4.57× (4.46–4.69) | 5.14× (4.95–5.34) | 5.31× (5.05–5.59) | 5.58× (5.35–5.82) | 5.46× (5.21–5.72) | 5.39× (5.22–5.57) | 1.79× (1.71–1.87) | 1.71× (1.65–1.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.78× (1.75–1.81) | 3.66× (3.61–3.71) | 4.38× (4.23–4.53) | 4.59× (4.45–4.73) | 4.41× (4.29–4.53) | 4.11× (3.95–4.28) | 4.06× (3.95–4.18) | 1.35× (1.31–1.39) | 1.29× (1.26–1.32) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.83× (1.77–1.89) | 3.13× (3.01–3.26) | 3.56× (3.44–3.68) | 3.76× (3.62–3.91) | 3.65× (3.55–3.75) | 2.62× (2.49–2.75) | 2.58× (2.49–2.68) | 0.86× (0.83–0.89) | 0.82× (0.78–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.48× (0.46–0.50) | 1.69× (1.68–1.70) | 1.37× (1.36–1.38) | 19.14× (19.00–19.28) | 0.46× (0.46–0.47) | 0.50× (0.49–0.51) | 0.74× (0.74–0.75) | 0.37× (0.37–0.38) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.36× (0.35–0.37) | 0.45× (0.38–0.53) | 0.72× (0.71–0.74) | 0.62× (0.60–0.64) | 5.78× (5.64–5.92) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.35–0.40) | 0.54× (0.47–0.62) | 0.65× (0.61–0.69) | 0.59× (0.55–0.63) | 3.85× (3.63–4.09) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.16) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.79× (4.78–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.79–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.57× (0.57–0.57) | 2.21× (2.19–2.22) | 0.87× (0.86–0.89) | 10.41× (10.35–10.48) | 0.86× (0.85–0.86) | 0.89× (0.89–0.90) | 0.98× (0.97–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.72) | 0.64× (0.57–0.72) | 1.66× (1.62–1.69) | 0.84× (0.83–0.86) | 6.03× (5.91–6.15) | 0.49× (0.48–0.50) | 0.51× (0.50–0.52) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.66–0.73) | 0.73× (0.67–0.79) | 1.22× (1.18–1.27) | 0.78× (0.75–0.81) | 3.64× (3.52–3.77) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.29× (5.27–5.32) | 0.34× (0.33–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.58) | 0.41× (0.38–0.44) | 1.00× (0.98–1.01) | 0.79× (0.76–0.81) | 3.46× (3.42–3.51) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.69× (0.66–0.72) | 0.50× (0.49–0.52) | 0.94× (0.92–0.97) | 0.89× (0.87–0.92) | 2.76× (2.68–2.84) | 0.17× (0.16–0.17) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.32× (5.31–5.33) | 0.33× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.52–0.54) | 0.39× (0.36–0.42) | 0.92× (0.90–0.94) | 0.78× (0.76–0.81) | 3.16× (3.11–3.22) | 0.20× (0.19–0.20) | 0.21× (0.20–0.22) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.67) | 0.53× (0.50–0.56) | 0.87× (0.85–0.89) | 0.89× (0.86–0.93) | 2.51× (2.46–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.25× (0.24–0.27) | 1.28× (1.27–1.28) | 0.92× (0.91–0.93) | 6.40× (6.36–6.44) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.84–1.84) | 0.90× (0.89–0.90) | 6.11× (6.10–6.12) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.04) | 0.14× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.89–0.90) | 6.11× (6.09–6.13) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.14× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.54) | 0.74× (0.73–0.75) | 7.10× (7.09–7.12) | 0.43× (0.42–0.43) | 0.47× (0.46–0.47) | 0.69× (0.68–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.53) | 0.43× (0.40–0.47) | 1.15× (1.12–1.18) | 0.78× (0.75–0.81) | 3.81× (3.71–3.91) | 0.23× (0.22–0.23) | 0.25× (0.24–0.26) | 0.37× (0.36–0.38) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.50–0.54) | 0.45× (0.42–0.48) | 0.94× (0.91–0.97) | 0.78× (0.75–0.80) | 2.42× (2.34–2.51) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 791 | 1.27 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,007 | 1.87 | 1.50× (1.41–1.60) | 63% | 1.05× (1.03–1.07) | 1.06× (1.01–1.12) |
| 4: all 4 CPUs, sharing SMT siblings | 1,257 | 2.97 | 2.33× (2.22–2.44) | 40% | 1.47× (1.46–1.48) | 1.62× (1.57–1.67) |

**Best:** mibz2 at 4 threads (1,257 MB/s); lbzip2 at 4 threads (183 MB/s); pbz2 at 4 threads (351 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.00, lbzip2 1t 0.04, lbzip2 2t 0.18, lbzip2 4t 0.28, pbz2 1t 0.00, pbz2 2t 0.43, pbz2 4t 0.46. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 15%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.49 | 0.02 | 0.09 | 0.167 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3623 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.0s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.65 | 7.2% |
| MTF + RLE2 | 1.38 | 15.4% |
| T-vector build | 1.34 | 14.9% |
| walk (the one each build uses) | 5.32 | 59.3% |
| of which: segment assembly | 0.28 | 3.1% |
| RLE1 | 0.18 | 2.0% |
| CRC | 0.12 | 1.3% |
| **total** | 8.98 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.354 | 0.866 | (in its total) | 2.47× (2.41–2.53) |  |
| walk | 1.430 | 2.631 | (in its total) | 1.85× (1.82–1.87) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.072 | (in its total) | 0.91× (0.90–0.92) |  |
| inverse BWT, total | 1.863 | 3.568 | 1.876 | 1.93× (1.90–1.96) | 1.02× (1.00–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 39m19s ± 4m51s |
| 4 threads | 24m42s ± 3m34s |
| 4 threads, the sample's overlap gap as a fixed cost | 17m43s ± 2m31s |
| the scanner alone (its serial part) | 6m07s ± 26.3s |
| the workers alone, over 4 | 17m43s ± 2m31s |

At 4 threads the workers bound it. Per byte: the scanner 3.5 ns a byte of bz2, the workers 2.32 ns a byte of output at 4 threads (CPU, summed over them), 1.09 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 3623.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

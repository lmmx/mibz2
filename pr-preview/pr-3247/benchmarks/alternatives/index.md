# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3247/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`ff9c8c0`](<https://github.com/lmmx/mibz2/commit/ff9c8c00ce14e051d1d50e5ef8fc53bb0f00ca65>) (2026-12-13).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49144226375>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.367 s | 572 | 6.9 | 3.83× (3.81–3.86) | 8.78× (8.70–8.86) | 9.32× (9.27–9.38) | 10.25× (10.21–10.29) | 9.35× (9.30–9.39) | 9.74× (9.68–9.80) | 9.48× (9.42–9.54) | 3.03× (3.02–3.05) | 2.66× (2.64–2.69) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.218 s | 960 | 8.0 | 3.47× (3.44–3.50) | 7.54× (7.46–7.62) | 9.10× (8.95–9.25) | 8.99× (8.91–9.07) | 8.18× (8.10–8.25) | 16.36× (16.17–16.54) | 15.92× (15.79–16.05) | 5.09× (5.04–5.14) | 4.47× (4.43–4.51) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.179 s | 1,169 | 12.7 | 3.58× (3.52–3.64) | 6.60× (6.53–6.68) | 7.77× (7.60–7.95) | 7.70× (7.61–7.78) | 7.51× (7.42–7.59) | 19.91× (19.70–20.13) | 19.38× (19.13–19.63) | 6.20× (6.13–6.27) | 5.45× (5.38–5.51) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,404 | 3.1 | 0.70× (0.68–0.73) | 3.51× (3.43–3.60) | 5.01× (4.89–5.13) | 4.16× (4.07–4.24) | 7.14× (7.01–7.28) | 3.17× (3.10–3.24) | 3.19× (3.12–3.26) | 1.27× (1.24–1.30) | 1.42× (1.39–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,194 | 3.8 | 0.54× (0.53–0.56) | 3.05× (2.99–3.12) | 6.17× (6.03–6.30) | 3.63× (3.56–3.69) | 6.11× (5.99–6.23) | 2.75× (2.70–2.81) | 2.77× (2.71–2.83) | 1.10× (1.07–1.13) | 1.23× (1.21–1.26) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,187 | 3.7 | 0.54× (0.53–0.56) | 3.04× (2.95–3.12) | 5.93× (5.67–6.21) | 3.61× (3.50–3.72) | 6.11× (5.97–6.24) | 2.73× (2.66–2.80) | 2.75× (2.67–2.82) | 1.09× (1.06–1.12) | 1.22× (1.19–1.26) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 663 | 6.3 | 2.82× (2.76–2.87) | 3.46× (3.39–3.52) | 4.12× (4.06–4.18) | 4.48× (4.41–4.55) | 4.93× (4.85–5.01) | 3.30× (3.25–3.36) | 3.04× (2.99–3.09) | 2.19× (2.15–2.24) | 2.34× (2.22–2.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,037 | 7.6 | 2.35× (2.15–2.57) | 3.15× (2.91–3.40) | 4.37× (3.99–4.79) | 3.84× (3.53–4.19) | 5.24× (4.87–5.63) | 4.99× (4.61–5.40) | 4.59× (4.24–4.97) | 3.31× (3.06–3.58) | 3.54× (3.20–3.91) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,048 | 13.4 | 2.10× (2.02–2.19) | 2.29× (2.20–2.37) | 3.12× (2.93–3.33) | 2.68× (2.56–2.81) | 4.53× (4.39–4.69) | 5.25× (5.08–5.42) | 4.83× (4.66–4.99) | 3.48× (3.38–3.58) | 3.72× (3.53–3.92) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.104 s | 77 | 51.9 | 1.53× (1.53–1.53) | 3.43× (3.41–3.46) | 3.16× (3.13–3.19) | 3.20× (3.19–3.21) | 3.54× (3.53–3.55) | 3.88× (3.87–3.89) | 4.01× (4.00–4.02) | 1.39× (1.38–1.39) | 1.37× (1.36–1.37) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 134 | 55.8 | 1.46× (1.34–1.58) | 3.18× (2.90–3.50) | 3.16× (2.88–3.46) | 3.85× (3.51–4.22) | 3.57× (3.26–3.92) | 6.49× (5.94–7.11) | 6.72× (6.15–7.35) | 2.33× (2.13–2.54) | 2.29× (2.10–2.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 75.9 | 1.60× (1.55–1.65) | 3.16× (3.11–3.22) | 3.09× (3.00–3.19) | 3.75× (3.68–3.83) | 3.73× (3.67–3.78) | 8.22× (8.09–8.36) | 8.51× (8.38–8.65) | 2.94× (2.90–2.99) | 2.90× (2.85–2.95) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.117 s | 82 | 48.6 | 1.55× (1.54–1.56) | 3.73× (3.71–3.75) | 3.22× (3.20–3.25) | 3.36× (3.34–3.38) | 3.74× (3.72–3.76) | 4.50× (4.48–4.53) | 4.83× (4.80–4.85) | 1.59× (1.58–1.60) | 1.65× (1.64–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.067 s | 144 | 52.6 | 1.46× (1.43–1.49) | 3.49× (3.40–3.57) | 3.25× (3.15–3.35) | 4.32× (4.21–4.43) | 3.72× (3.64–3.81) | 7.83× (7.65–8.01) | 8.39× (8.20–8.57) | 2.76× (2.71–2.82) | 2.86× (2.80–2.93) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 72.4 | 1.66× (1.59–1.73) | 3.42× (3.28–3.55) | 3.15× (3.07–3.24) | 4.19× (4.04–4.35) | 3.73× (3.61–3.85) | 9.61× (9.33–9.90) | 10.30× (10.00–10.61) | 3.39× (3.30–3.49) | 3.51× (3.41–3.62) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,111 | 4.2 | 0.82× (0.78–0.86) | 3.52× (3.29–3.76) | 4.92× (4.62–5.25) | 3.85× (3.79–3.92) | 8.30× (8.15–8.44) | 2.93× (2.88–2.98) | 2.97× (2.92–3.02) | 1.23× (1.20–1.26) | 1.17× (1.15–1.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 862 | 5.5 | 0.51× (0.50–0.53) | 2.65× (2.57–2.72) | 5.38× (5.23–5.54) | 2.99× (2.91–3.07) | 6.41× (6.22–6.62) | 2.26× (2.20–2.32) | 2.29× (2.24–2.35) | 0.95× (0.93–0.97) | 0.90× (0.88–0.93) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 862 | 5.3 | 0.52× (0.51–0.54) | 2.68× (2.62–2.74) | 5.34× (5.07–5.63) | 3.04× (2.97–3.11) | 6.47× (6.30–6.64) | 2.29× (2.23–2.35) | 2.32× (2.27–2.37) | 0.96× (0.93–1.00) | 0.91× (0.89–0.93) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.053 s | 297 | 13.7 | 2.32× (2.31–2.33) | 4.92× (4.91–4.94) | 5.51× (5.49–5.52) | 5.58× (5.55–5.60) | 5.67× (5.63–5.70) | 5.84× (5.81–5.86) | 5.70× (5.67–5.73) | 1.86× (1.85–1.87) | 1.88× (1.83–1.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 432 | 17.6 | 1.85× (1.66–2.06) | 3.83× (3.52–4.16) | 4.83× (4.50–5.19) | 4.86× (4.58–5.16) | 4.85× (4.53–5.19) | 8.25× (7.70–8.85) | 8.06× (7.50–8.66) | 2.63× (2.45–2.83) | 2.65× (2.46–2.86) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 513 | 27.4 | 1.89× (1.83–1.95) | 3.34× (3.25–3.43) | 4.37× (4.25–4.50) | 4.74× (4.52–4.98) | 4.76× (4.64–4.89) | 10.08× (9.84–10.33) | 9.84× (9.58–10.10) | 3.21× (3.14–3.29) | 3.24× (3.15–3.33) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.82× (3.80–3.84) | 8.73× (8.65–8.81) | 9.27× (9.22–9.33) | 10.20× (10.17–10.24) | 9.31× (9.26–9.36) | 9.70× (9.64–9.75) | 9.44× (9.38–9.50) | 3.02× (3.01–3.04) | 2.64× (2.62–2.66) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.30× (3.29–3.32) | 7.66× (7.56–7.76) | 8.40× (8.37–8.43) | 9.14× (9.11–9.18) | 7.97× (7.94–8.00) | 8.36× (8.31–8.42) | 8.14× (8.09–8.19) | 2.61× (2.59–2.62) | 2.28× (2.26–2.29) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.38× (3.31–3.46) | 6.90× (6.75–7.06) | 7.37× (7.22–7.52) | 8.06× (7.90–8.21) | 7.20× (7.06–7.35) | 5.31× (5.21–5.42) | 5.17× (5.07–5.28) | 1.66× (1.62–1.69) | 1.45× (1.41–1.48) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.71–0.76) | 3.17× (3.09–3.26) | 4.29× (4.18–4.40) | 3.85× (3.76–3.94) | 6.54× (6.37–6.71) | 2.96× (2.88–3.04) | 2.97× (2.90–3.05) | 1.24× (1.21–1.28) | 0.90× (0.87–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.59) | 2.75× (2.69–2.81) | 5.28× (5.18–5.37) | 3.30× (3.23–3.37) | 5.49× (5.37–5.61) | 2.51× (2.46–2.57) | 2.53× (2.47–2.58) | 1.06× (1.03–1.08) | 0.77× (0.75–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 3.17× (3.07–3.28) | 5.25× (5.07–5.42) | 3.34× (3.23–3.45) | 5.56× (5.42–5.70) | 2.54× (2.47–2.61) | 2.55× (2.48–2.63) | 1.07× (1.04–1.10) | 0.77× (0.75–0.79) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.72× (2.66–2.78) | 3.21× (3.14–3.27) | 3.74× (3.67–3.81) | 4.30× (4.22–4.37) | 4.73× (4.64–4.81) | 3.18× (3.12–3.24) | 2.93× (2.88–2.99) | 2.13× (2.08–2.18) | 2.03× (1.98–2.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.41× (2.37–2.46) | 2.81× (2.74–2.88) | 3.42× (3.35–3.50) | 3.67× (3.58–3.75) | 4.04× (3.97–4.10) | 2.64× (2.58–2.70) | 2.43× (2.37–2.49) | 1.76× (1.73–1.80) | 1.68× (1.63–1.73) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.16× (2.07–2.25) | 1.94× (1.87–2.00) | 2.42× (2.35–2.48) | 2.36× (2.30–2.43) | 2.49× (2.43–2.56) | 1.49× (1.45–1.54) | 1.38× (1.34–1.42) | 1.00× (0.98–1.03) | 0.95× (0.92–0.98) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.52–1.53) | 3.35× (3.33–3.37) | 3.05× (3.02–3.08) | 3.17× (3.16–3.18) | 3.50× (3.49–3.51) | 3.83× (3.82–3.84) | 3.96× (3.95–3.97) | 1.38× (1.38–1.39) | 1.35× (1.35–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.46–1.48) | 3.22× (3.18–3.25) | 2.93× (2.91–2.96) | 3.71× (3.68–3.75) | 3.28× (3.24–3.31) | 3.56× (3.53–3.60) | 3.69× (3.66–3.72) | 1.29× (1.28–1.30) | 1.26× (1.25–1.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.60–1.77) | 3.33× (3.28–3.38) | 2.83× (2.78–2.88) | 3.69× (3.62–3.75) | 3.29× (3.24–3.35) | 2.65× (2.60–2.69) | 2.74× (2.70–2.78) | 0.95× (0.94–0.97) | 0.94× (0.92–0.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.54–1.55) | 3.68× (3.66–3.69) | 3.14× (3.12–3.17) | 3.33× (3.31–3.35) | 3.70× (3.68–3.72) | 4.45× (4.43–4.48) | 4.77× (4.74–4.80) | 1.58× (1.57–1.59) | 1.58× (1.57–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.47–1.49) | 3.50× (3.47–3.53) | 3.01× (2.99–3.03) | 4.05× (4.02–4.08) | 3.43× (3.41–3.46) | 4.12× (4.09–4.16) | 4.41× (4.38–4.44) | 1.46× (1.46–1.47) | 1.46× (1.45–1.47) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.75× (1.66–1.85) | 3.66× (3.60–3.73) | 2.79× (2.74–2.85) | 3.87× (3.78–3.96) | 3.38× (3.34–3.43) | 2.99× (2.95–3.03) | 3.20× (3.15–3.25) | 1.06× (1.05–1.08) | 1.06× (1.04–1.08) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.82–0.89) | 2.92× (2.86–2.98) | 4.08× (4.01–4.16) | 3.42× (3.36–3.48) | 7.18× (7.03–7.34) | 2.64× (2.59–2.69) | 2.67× (2.63–2.72) | 1.20× (1.16–1.23) | 0.89× (0.87–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.19× (2.14–2.23) | 4.22× (4.14–4.31) | 2.68× (2.62–2.74) | 5.53× (5.38–5.69) | 2.02× (1.97–2.07) | 2.05× (2.00–2.09) | 0.91× (0.90–0.93) | 0.68× (0.66–0.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.58) | 2.56× (2.48–2.65) | 4.29× (4.18–4.39) | 2.77× (2.71–2.83) | 5.67× (5.53–5.82) | 2.07× (2.02–2.13) | 2.10× (2.06–2.15) | 0.94× (0.91–0.98) | 0.70× (0.68–0.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.27–2.28) | 4.70× (4.68–4.72) | 5.32× (5.31–5.34) | 5.43× (5.41–5.45) | 5.53× (5.49–5.56) | 5.69× (5.67–5.72) | 5.56× (5.53–5.58) | 1.84× (1.83–1.84) | 1.70× (1.69–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.83× (1.82–1.84) | 3.78× (3.71–3.84) | 4.48× (4.44–4.52) | 4.70× (4.67–4.73) | 4.36× (4.33–4.39) | 4.44× (4.40–4.47) | 4.33× (4.30–4.36) | 1.43× (1.42–1.44) | 1.32× (1.31–1.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.93× (1.85–2.00) | 3.30× (3.24–3.35) | 3.70× (3.65–3.76) | 4.00× (3.91–4.10) | 3.72× (3.66–3.79) | 2.87× (2.82–2.92) | 2.80× (2.75–2.85) | 0.92× (0.91–0.94) | 0.85× (0.84–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.29× (0.28–0.30) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.42× (11.40–11.44) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.33–0.36) | 0.54× (0.45–0.65) | 0.71× (0.69–0.74) | 0.60× (0.57–0.62) | 5.66× (5.45–5.88) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 88 MB | 0.35× (0.34–0.37) | 0.53× (0.44–0.63) | 0.63× (0.60–0.66) | 0.55× (0.53–0.57) | 3.67× (3.49–3.86) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.84–4.85) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.94) | 0.92× (0.92–0.93) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.57× (0.56–0.59) | 2.23× (2.22–2.24) | 0.88× (0.88–0.89) | 10.53× (10.48–10.58) | 0.86× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.62× (0.55–0.70) | 1.69× (1.65–1.73) | 0.85× (0.83–0.87) | 6.14× (5.99–6.29) | 0.50× (0.49–0.52) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.66–0.70) | 0.70× (0.65–0.75) | 1.21× (1.17–1.25) | 0.75× (0.73–0.78) | 3.60× (3.48–3.71) | 0.28× (0.27–0.29) | 0.29× (0.29–0.30) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.74) | 5.14× (5.13–5.15) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.51× (0.49–0.53) | 0.41× (0.39–0.44) | 0.91× (0.88–0.93) | 0.71× (0.68–0.74) | 3.12× (3.04–3.21) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.62–0.66) | 0.46× (0.45–0.48) | 0.88× (0.86–0.90) | 0.83× (0.81–0.85) | 2.55× (2.49–2.62) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.84) | 5.19× (5.16–5.21) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 44 MB | 0.45× (0.43–0.46) | 0.36× (0.33–0.39) | 0.81× (0.78–0.84) | 0.69× (0.66–0.72) | 2.76× (2.66–2.87) | 0.17× (0.17–0.18) | 0.18× (0.17–0.19) | 0.28× (0.27–0.29) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.60) | 0.49× (0.46–0.51) | 0.80× (0.79–0.81) | 0.79× (0.76–0.83) | 2.28× (2.25–2.31) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.26× (0.24–0.27) | 1.28× (1.28–1.29) | 0.93× (0.92–0.93) | 6.42× (6.39–6.46) | 0.42× (0.42–0.43) | 0.45× (0.44–0.46) | 1.10× (1.09–1.11) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.14–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.29) | 0.23× (0.23–0.23) | 1.85× (1.84–1.85) | 0.89× (0.89–0.90) | 6.12× (6.10–6.14) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.52× (1.52–1.53) | 0.74× (0.73–0.74) | 7.04× (7.01–7.08) | 0.43× (0.43–0.43) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.50× (0.49–0.51) | 0.44× (0.39–0.50) | 1.12× (1.09–1.15) | 0.76× (0.73–0.78) | 3.71× (3.61–3.80) | 0.23× (0.22–0.23) | 0.24× (0.24–0.25) | 0.36× (0.35–0.37) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.50× (0.48–0.52) | 0.46× (0.40–0.52) | 0.90× (0.88–0.93) | 0.75× (0.72–0.79) | 2.34× (2.26–2.41) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 572 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 960 | 2.04 | 1.16× (1.15–1.17) | 84% | 1.02× (1.01–1.03) | 1.00× (1.00–1.01) |
| 4: all 4 CPUs, sharing SMT siblings | 1,169 | 3.23 | 1.83× (1.79–1.86) | 51% | 1.44× (1.43–1.46) | 1.62× (1.60–1.64) |

**Best:** mibz2 at 4 threads (1,169 MB/s); lbzip2 at 4 threads (177 MB/s); pbz2 at 4 threads (326 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.99, lbzip2 1t 0.04, lbzip2 2t 0.24, lbzip2 4t 0.32, pbz2 1t 0.00, pbz2 2t 0.27, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.53 | 0.02 | 0.08 | 0.179 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3938 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 57.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.76 | 7.0% |
| MTF + RLE2 | 1.71 | 15.7% |
| T-vector build | 1.58 | 14.5% |
| walk (the one each build uses) | 6.54 | 59.8% |
| of which: segment assembly | 0.32 | 2.9% |
| RLE1 | 0.20 | 1.8% |
| CRC | 0.14 | 1.3% |
| **total** | 10.94 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.375 | 0.945 | (in its total) | 2.52× (2.52–2.52) |  |
| walk | 1.569 | 3.022 | (in its total) | 1.92× (1.92–1.93) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.081 | 0.074 | (in its total) | 0.91× (0.90–0.92) |  |
| inverse BWT, total | 2.025 | 4.042 | 2.050 | 1.99× (1.99–2.00) | 1.01× (1.01–1.01) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m27s ± 6m32s |
| 4 threads | 26m09s ± 3m40s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m17s ± 2m47s |
| the scanner alone (its serial part) | 6m50s ± 30.2s |
| the workers alone, over 4 | 19m17s ± 2m47s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.53 ns a byte of output at 4 threads (CPU, summed over them), 1.53 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3937.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

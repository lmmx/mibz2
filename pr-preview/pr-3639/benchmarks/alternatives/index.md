# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3639/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`0b30771`](<https://github.com/lmmx/mibz2/commit/0b3077162c3cc23229f7db222c20e3d295086362>) (2026-12-17).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50132022298>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.228 s | 922 | 4.7 | 3.89× (3.80–3.98) | 9.77× (9.62–9.91) | 10.35× (10.21–10.48) | 11.69× (11.51–11.88) | 10.39× (10.27–10.52) | 10.74× (10.61–10.89) | 10.10× (9.97–10.23) | 3.03× (2.99–3.07) | 3.47× (3.44–3.51) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.176 s | 1,192 | 6.7 | 3.06× (2.91–3.22) | 6.62× (6.24–7.01) | 8.02× (7.52–8.55) | 8.04× (7.64–8.45) | 7.15× (6.74–7.59) | 13.66× (12.86–14.51) | 12.84× (12.08–13.64) | 3.86× (3.65–4.07) | 4.42× (4.15–4.70) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.098 s | 2,143 | 6.5 | 4.93× (4.71–5.16) | 7.68× (7.30–8.09) | 10.27× (9.83–10.73) | 9.41× (8.65–10.24) | 9.44× (8.72–10.21) | 24.77× (23.73–25.85) | 23.28× (22.29–24.31) | 6.99× (6.70–7.30) | 8.01× (7.67–8.36) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,527 | 3.2 | 0.63× (0.62–0.65) | 3.87× (3.80–3.95) | 5.10× (4.80–5.42) | 4.25× (4.00–4.51) | 7.37× (7.22–7.53) | 3.10× (3.04–3.17) | 3.12× (3.07–3.17) | 1.21× (1.10–1.32) | 2.40× (2.22–2.58) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,270 | 3.9 | 0.52× (0.46–0.59) | 2.71× (2.51–2.93) | 5.58× (5.20–5.99) | 3.47× (3.34–3.61) | 6.10× (5.82–6.38) | 2.59× (2.50–2.69) | 2.60× (2.51–2.70) | 1.01× (0.90–1.12) | 2.00× (1.86–2.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,254 | 3.9 | 0.49× (0.48–0.50) | 3.16× (3.01–3.33) | 5.68× (5.43–5.93) | 3.47× (3.39–3.54) | 6.08× (5.97–6.20) | 2.58× (2.53–2.63) | 2.59× (2.54–2.64) | 1.00× (0.90–1.11) | 1.99× (1.84–2.15) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,133 | 4.2 | 3.29× (3.06–3.54) | 4.09× (3.92–4.27) | 4.85× (4.71–5.01) | 5.12× (5.01–5.23) | 6.09× (5.93–6.26) | 3.45× (3.37–3.54) | 2.89× (2.82–2.96) | 2.38× (2.31–2.46) | 3.55× (3.47–3.63) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.013 s | 1,446 | 5.9 | 2.25× (2.11–2.40) | 3.17× (2.95–3.41) | 4.37× (4.07–4.68) | 3.83× (3.64–4.04) | 5.92× (5.68–6.18) | 4.38× (4.15–4.61) | 3.66× (3.48–3.86) | 3.02× (2.86–3.19) | 4.50× (4.29–4.73) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.016 s | 1,221 | 11.7 | 1.90× (1.77–2.05) | 2.03× (1.90–2.17) | 3.25× (3.07–3.44) | 2.22× (2.08–2.38) | 4.71× (4.40–5.04) | 3.81× (3.57–4.07) | 3.19× (2.97–3.41) | 2.62× (2.44–2.82) | 3.92× (3.64–4.21) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.076 s | 105 | 41.6 | 1.54× (1.51–1.57) | 3.37× (3.31–3.43) | 3.05× (2.99–3.11) | 3.02× (2.97–3.07) | 3.36× (3.31–3.42) | 3.77× (3.72–3.83) | 3.83× (3.74–3.92) | 1.47× (1.43–1.51) | 1.65× (1.61–1.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.046 s | 172 | 46.4 | 1.50× (1.44–1.56) | 3.21× (3.08–3.34) | 3.00× (2.81–3.20) | 3.69× (3.53–3.86) | 3.52× (3.37–3.69) | 6.14× (5.88–6.41) | 6.23× (5.97–6.51) | 2.39× (2.31–2.48) | 2.68× (2.58–2.78) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.037 s | 214 | 63.2 | 1.52× (1.49–1.56) | 2.91× (2.82–3.01) | 2.86× (2.74–2.97) | 3.32× (3.24–3.41) | 3.69× (3.59–3.80) | 7.64× (7.46–7.82) | 7.75× (7.54–7.96) | 2.98× (2.91–3.04) | 3.33× (3.24–3.43) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.082 s | 118 | 37.1 | 1.67× (1.62–1.71) | 4.00× (3.94–4.06) | 3.34× (3.27–3.41) | 3.33× (3.24–3.43) | 3.81× (3.69–3.93) | 4.76× (4.67–4.86) | 5.08× (5.02–5.14) | 1.78× (1.72–1.84) | 2.01× (1.94–2.07) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.052 s | 185 | 43.6 | 1.41× (1.25–1.60) | 3.68× (3.37–4.02) | 2.94× (2.60–3.32) | 3.90× (3.47–4.39) | 3.42× (3.04–3.84) | 7.13× (6.38–7.96) | 7.61× (6.82–8.48) | 2.66× (2.36–2.99) | 3.00× (2.67–3.38) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.042 s | 232 | 60.0 | 1.63× (1.58–1.69) | 3.03× (2.95–3.11) | 2.97× (2.87–3.08) | 3.92× (3.80–4.05) | 3.69× (3.58–3.81) | 9.37× (9.13–9.62) | 10.00× (9.71–10.30) | 3.50× (3.40–3.59) | 3.95× (3.84–4.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,212 | 4.3 | 0.73× (0.72–0.75) | 3.83× (3.60–4.08) | 5.09× (5.01–5.18) | 3.81× (3.72–3.89) | 8.60× (8.47–8.74) | 2.79× (2.73–2.84) | 2.81× (2.76–2.85) | 1.17× (1.16–1.19) | 2.49× (2.45–2.52) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 948 | 5.6 | 0.46× (0.40–0.53) | 2.74× (2.38–3.15) | 4.77× (4.30–5.29) | 2.82× (2.43–3.27) | 6.17× (5.41–7.04) | 2.04× (1.77–2.36) | 2.06× (1.78–2.38) | 0.86× (0.75–0.98) | 1.83× (1.59–2.10) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 926 | 5.5 | 0.49× (0.47–0.51) | 2.83× (2.73–2.93) | 4.84× (4.67–5.02) | 2.85× (2.75–2.95) | 6.44× (6.27–6.61) | 2.11× (2.04–2.18) | 2.12× (2.05–2.20) | 0.89× (0.86–0.92) | 1.88× (1.82–1.95) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.038 s | 418 | 10.7 | 2.21× (2.13–2.29) | 5.09× (4.87–5.32) | 5.52× (5.31–5.73) | 5.85× (5.52–6.19) | 5.95× (5.76–6.14) | 5.82× (5.63–6.01) | 5.59× (5.38–5.81) | 1.88× (1.83–1.94) | 2.29× (2.20–2.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.030 s | 524 | 15.7 | 1.66× (1.57–1.77) | 3.60× (3.28–3.96) | 4.24× (3.82–4.70) | 4.60× (4.11–5.15) | 4.68× (4.27–5.14) | 7.12× (6.48–7.82) | 6.84× (6.18–7.57) | 2.30× (2.09–2.53) | 2.80× (2.51–3.11) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.028 s | 576 | 25.9 | 1.59× (1.50–1.68) | 2.89× (2.63–3.18) | 4.21× (3.71–4.78) | 4.06× (3.77–4.37) | 4.35× (4.24–4.46) | 7.98× (7.55–8.44) | 7.67× (7.24–8.14) | 2.58× (2.46–2.71) | 3.14× (2.98–3.30) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.87× (3.78–3.96) | 9.68× (9.54–9.82) | 10.25× (10.12–10.39) | 11.61× (11.43–11.80) | 10.32× (10.19–10.45) | 10.67× (10.53–10.81) | 10.03× (9.90–10.15) | 3.02× (2.98–3.06) | 3.44× (3.40–3.47) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.84× (2.70–2.98) | 6.80× (6.48–7.14) | 7.38× (6.96–7.82) | 8.37× (7.97–8.79) | 7.06× (6.72–7.43) | 7.19× (6.76–7.65) | 6.76× (6.36–7.19) | 2.04× (1.92–2.15) | 2.32× (2.19–2.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.01× (4.77–5.27) | 9.06× (8.54–9.63) | 10.42× (9.85–11.03) | 11.15× (10.22–12.17) | 9.84× (9.00–10.75) | 7.53× (7.24–7.84) | 7.08× (6.77–7.40) | 2.13× (2.04–2.22) | 2.43× (2.32–2.54) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.33× (3.26–3.41) | 4.33× (4.24–4.42) | 3.86× (3.64–4.09) | 6.62× (6.49–6.75) | 2.85× (2.80–2.90) | 2.87× (2.82–2.91) | 1.18× (1.07–1.30) | 2.02× (1.93–2.11) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.51–0.66) | 2.60× (2.52–2.68) | 4.65× (4.47–4.83) | 3.12× (3.03–3.21) | 5.37× (5.18–5.56) | 2.33× (2.26–2.40) | 2.34× (2.27–2.41) | 0.97× (0.87–1.08) | 1.65× (1.58–1.72) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.86× (2.80–2.92) | 4.73× (4.63–4.82) | 3.17× (3.10–3.24) | 5.43× (5.34–5.53) | 2.36× (2.32–2.41) | 2.38× (2.33–2.42) | 0.98× (0.88–1.10) | 1.67× (1.59–1.76) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.09× (2.88–3.31) | 3.45× (3.36–3.54) | 4.25× (4.12–4.38) | 4.76× (4.64–4.88) | 5.64× (5.49–5.79) | 3.24× (3.17–3.31) | 2.72× (2.65–2.79) | 2.26× (2.19–2.33) | 3.04× (2.99–3.09) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.26× (2.19–2.34) | 2.70× (2.59–2.81) | 3.20× (3.13–3.28) | 3.50× (3.40–3.62) | 4.05× (3.94–4.16) | 2.26× (2.18–2.35) | 1.90× (1.84–1.97) | 1.58× (1.53–1.63) | 2.12× (2.06–2.19) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.99× (1.85–2.14) | 1.72× (1.60–1.85) | 2.11× (1.98–2.25) | 2.05× (1.90–2.22) | 2.30× (2.17–2.45) | 1.12× (1.04–1.21) | 0.94× (0.88–1.01) | 0.78× (0.72–0.85) | 1.05× (0.98–1.13) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.50–1.55) | 3.26× (3.21–3.31) | 2.92× (2.85–2.98) | 2.97× (2.92–3.02) | 3.31× (3.26–3.36) | 3.71× (3.65–3.76) | 3.76× (3.67–3.85) | 1.46× (1.42–1.49) | 1.57× (1.55–1.60) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.44–1.46) | 3.13× (3.08–3.17) | 2.73× (2.66–2.79) | 3.51× (3.44–3.57) | 3.08× (3.01–3.16) | 3.34× (3.27–3.40) | 3.38× (3.30–3.47) | 1.31× (1.29–1.34) | 1.42× (1.40–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.60× (1.56–1.65) | 2.96× (2.84–3.07) | 2.46× (2.39–2.54) | 3.18× (3.10–3.26) | 3.00× (2.88–3.11) | 2.46× (2.41–2.52) | 2.50× (2.43–2.57) | 0.97× (0.94–1.00) | 1.05× (1.02–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.61–1.70) | 3.90× (3.84–3.96) | 3.23× (3.17–3.29) | 3.28× (3.19–3.38) | 3.75× (3.64–3.87) | 4.68× (4.60–4.77) | 5.00× (4.94–5.06) | 1.76× (1.70–1.82) | 1.93× (1.86–2.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.43× (1.27–1.61) | 3.46× (3.03–3.95) | 2.67× (2.37–3.00) | 3.63× (3.24–4.08) | 3.03× (2.69–3.42) | 3.79× (3.37–4.26) | 4.04× (3.62–4.52) | 1.42× (1.26–1.61) | 1.56× (1.39–1.76) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.70× (1.64–1.76) | 3.17× (3.10–3.25) | 2.42× (2.36–2.48) | 3.44× (3.32–3.57) | 3.11× (3.04–3.18) | 2.91× (2.82–2.99) | 3.10× (3.02–3.18) | 1.09× (1.05–1.13) | 1.20× (1.16–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.77–0.79) | 3.03× (2.91–3.15) | 3.94× (3.85–4.02) | 3.33× (3.25–3.41) | 7.31× (7.19–7.43) | 2.49× (2.42–2.57) | 2.50× (2.46–2.54) | 1.15× (1.13–1.16) | 1.71× (1.68–1.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.52× (0.46–0.59) | 2.04× (1.80–2.30) | 3.64× (3.26–4.06) | 2.48× (2.15–2.86) | 5.14× (4.53–5.84) | 1.79× (1.55–2.06) | 1.79× (1.56–2.06) | 0.82× (0.72–0.93) | 1.23× (1.07–1.41) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.51–0.55) | 2.30× (2.23–2.37) | 3.75× (3.60–3.91) | 2.57× (2.48–2.66) | 5.51× (5.37–5.65) | 1.90× (1.83–1.97) | 1.90× (1.83–1.97) | 0.87× (0.84–0.90) | 1.30× (1.25–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.16× (2.08–2.24) | 4.77× (4.58–4.97) | 5.21× (5.00–5.43) | 5.65× (5.32–5.99) | 5.73× (5.55–5.92) | 5.61× (5.43–5.79) | 5.39× (5.19–5.60) | 1.84× (1.79–1.90) | 2.07× (2.01–2.13) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.66× (1.61–1.71) | 3.56× (3.43–3.69) | 3.91× (3.75–4.07) | 4.44× (4.28–4.60) | 4.11× (3.99–4.23) | 3.90× (3.73–4.08) | 3.75× (3.61–3.90) | 1.28× (1.24–1.33) | 1.44× (1.39–1.49) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.65× (1.57–1.74) | 2.88× (2.64–3.13) | 3.53× (3.15–3.96) | 3.62× (3.35–3.91) | 3.33× (3.16–3.51) | 2.39× (2.29–2.50) | 2.30× (2.20–2.40) | 0.79× (0.76–0.82) | 0.88× (0.85–0.92) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.54) | 0.58× (0.56–0.60) | 1.69× (1.68–1.69) | 1.36× (1.34–1.38) | 19.07× (19.04–19.11) | 0.47× (0.47–0.47) | 0.49× (0.49–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.33–0.35) | 0.49× (0.44–0.55) | 0.71× (0.69–0.73) | 0.60× (0.59–0.61) | 5.63× (5.48–5.78) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.48× (1.21–1.82) | 1.51× (1.47–1.54) | 1.34× (1.31–1.36) | 8.66× (8.59–8.73) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.32–0.33) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.92) | 0.91× (0.91–0.91) | 4.81× (4.79–4.83) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.24) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.91× (0.91–0.92) | 4.77× (4.75–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.57) | 2.17× (2.16–2.18) | 0.86× (0.84–0.87) | 10.24× (10.18–10.30) | 0.86× (0.85–0.87) | 0.88× (0.86–0.89) | 0.95× (0.94–0.96) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.68× (0.66–0.70) | 0.66× (0.61–0.70) | 1.60× (1.56–1.63) | 0.81× (0.79–0.83) | 5.78× (5.68–5.88) | 0.48× (0.47–0.49) | 0.49× (0.48–0.50) | 0.53× (0.52–0.55) | 0.26× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.65–0.73) | 0.79× (0.72–0.87) | 1.23× (1.17–1.30) | 0.75× (0.71–0.80) | 3.58× (3.40–3.78) | 0.29× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.28× (5.25–5.30) | 0.34× (0.34–0.35) | 0.35× (0.34–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.45× (0.43–0.47) | 0.99× (0.98–1.01) | 0.79× (0.78–0.81) | 3.43× (3.38–3.47) | 0.22× (0.22–0.22) | 0.22× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.73× (0.72–0.74) | 0.51× (0.50–0.52) | 0.97× (0.96–0.97) | 0.91× (0.88–0.93) | 2.81× (2.79–2.84) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.27–0.27) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.32× (5.31–5.33) | 0.34× (0.33–0.34) | 0.35× (0.34–0.35) | 0.53× (0.53–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.51× (0.50–0.52) | 0.40× (0.38–0.43) | 0.91× (0.89–0.93) | 0.77× (0.74–0.79) | 3.12× (3.06–3.17) | 0.20× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.68) | 0.50× (0.47–0.52) | 0.86× (0.85–0.87) | 0.87× (0.83–0.92) | 2.48× (2.45–2.51) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.26× (0.24–0.28) | 1.27× (1.26–1.27) | 0.91× (0.91–0.92) | 6.34× (6.31–6.37) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.89–0.90) | 6.11× (6.08–6.14) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.83× (1.83–1.83) | 0.88× (0.88–0.88) | 6.08× (6.07–6.10) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.02× (7.00–7.05) | 0.44× (0.44–0.45) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.51× (0.49–0.53) | 0.45× (0.41–0.50) | 1.14× (1.09–1.19) | 0.79× (0.76–0.83) | 3.77× (3.64–3.91) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.37× (0.35–0.38) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.53) | 0.47× (0.43–0.51) | 0.93× (0.90–0.96) | 0.76× (0.72–0.79) | 2.36× (2.30–2.43) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 922 | 1.09 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,192 | 1.57 | 1.48× (1.40–1.57) | 64% | 1.04× (1.02–1.07) | 1.09× (1.04–1.14) |
| 4: all 4 CPUs, sharing SMT siblings | 2,143 | 1.53 | 1.42× (1.36–1.47) | 58% | 1.33× (1.26–1.39) | 1.84× (1.74–1.93) |

**Best:** mibz2 at 4 threads (2,143 MB/s); lbzip2 at 4 threads (284 MB/s); pbz2 at 4 threads (439 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.82, mibz2 4t 1.21, lbzip2 1t 0.08, lbzip2 2t 0.28, lbzip2 4t 0.46, pbz2 1t 0.00, pbz2 2t 0.43, pbz2 4t 0.54. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.21 | 0.01 | 0.06 | 0.098 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4281 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 40.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.68 | 9.6% |
| MTF + RLE2 | 1.50 | 21.2% |
| T-vector build | 1.35 | 19.1% |
| walk (the one each build uses) | 3.17 | 44.9% |
| of which: segment assembly | 0.14 | 2.0% |
| RLE1 | 0.09 | 1.3% |
| CRC | 0.26 | 3.7% |
| **total** | 7.05 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.302 | 0.724 | (in its total) | 2.40× (2.38–2.42) |  |
| walk | 0.647 | 1.610 | (in its total) | 2.48× (2.44–2.52) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.030 | 0.032 | (in its total) | 1.06× (1.00–1.12) |  |
| inverse BWT, total | 0.976 | 2.365 | 1.333 | 2.41× (2.37–2.45) | 1.37× (1.33–1.41) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 33m03s ± 4m01s |
| 4 threads | 14m22s ± 2m06s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m02s ± 1m15s |
| the scanner alone (its serial part) | 4m31s ± 19.7s |
| the workers alone, over 4 | 8m02s ± 1m15s |

At 4 threads the workers bound it. Per byte: the scanner 2.6 ns a byte of bz2, the workers 1.05 ns a byte of output at 4 threads (CPU, summed over them), 0.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4280.6 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

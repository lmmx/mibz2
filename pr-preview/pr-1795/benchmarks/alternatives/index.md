# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1795/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d025eff`](<https://github.com/lmmx/mibz2/commit/d025effb6ea7f07034d99a8152d927a91426ffae>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46413676120>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.470 s | 446 | 7.3 | 3.27× (3.25–3.30) | 7.47× (7.40–7.55) | 7.71× (7.61–7.81) | 8.36× (8.28–8.44) | 7.69× (7.63–7.74) | 8.21× (8.14–8.28) | 7.50× (7.45–7.56) | 2.40× (2.38–2.41) | 2.76× (2.74–2.79) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.272 s | 771 | 8.1 | 3.26× (3.06–3.46) | 6.84× (6.64–7.04) | 7.77× (7.46–8.08) | 7.64× (7.38–7.91) | 7.02× (6.80–7.25) | 14.12× (13.66–14.60) | 12.90× (12.50–13.32) | 4.12× (3.98–4.27) | 4.75× (4.59–4.92) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.225 s | 932 | 12.8 | 3.27× (3.20–3.35) | 4.98× (4.89–5.08) | 6.38× (6.21–6.55) | 5.59× (5.50–5.69) | 5.69× (5.57–5.82) | 17.32× (17.05–17.61) | 15.83× (15.60–16.07) | 5.06× (4.98–5.13) | 5.83× (5.73–5.93) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,047 | 3.4 | 0.66× (0.65–0.67) | 4.18× (4.05–4.31) | 5.09× (4.94–5.25) | 3.90× (3.84–3.96) | 6.94× (6.80–7.08) | 3.22× (3.16–3.28) | 2.88× (2.83–2.93) | 1.12× (1.10–1.14) | 1.62× (1.58–1.65) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 901 | 4.1 | 0.55× (0.54–0.56) | 2.77× (2.71–2.84) | 5.91× (5.77–6.05) | 3.36× (3.28–3.43) | 5.83× (5.71–5.95) | 2.76× (2.70–2.83) | 2.47× (2.42–2.52) | 0.96× (0.94–0.99) | 1.39× (1.35–1.42) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 875 | 4.1 | 0.53× (0.51–0.55) | 2.67× (2.57–2.77) | 5.67× (5.47–5.89) | 3.21× (3.11–3.31) | 5.61× (5.42–5.79) | 2.65× (2.56–2.74) | 2.37× (2.29–2.45) | 0.92× (0.89–0.95) | 1.33× (1.28–1.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 629 | 5.5 | 2.92× (2.89–2.96) | 3.27× (3.23–3.31) | 4.21× (4.13–4.28) | 4.15× (4.10–4.21) | 4.71× (4.63–4.79) | 2.78× (2.75–2.80) | 2.33× (2.30–2.36) | 2.19× (2.17–2.22) | 3.25× (3.21–3.29) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 895 | 7.1 | 2.36× (2.29–2.42) | 3.00× (2.87–3.13) | 4.40× (4.14–4.69) | 3.55× (3.40–3.70) | 5.19× (5.03–5.35) | 4.02× (3.87–4.18) | 3.37× (3.24–3.51) | 3.18× (3.06–3.30) | 4.71× (4.53–4.89) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.025 s | 782 | 14.3 | 1.90× (1.79–2.02) | 2.05× (1.87–2.25) | 3.07× (2.91–3.23) | 2.22× (2.08–2.37) | 4.20× (3.97–4.43) | 3.46× (3.25–3.69) | 2.91× (2.72–3.10) | 2.74× (2.56–2.93) | 4.06× (3.80–4.33) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.121 s | 66 | 49.9 | 1.52× (1.49–1.55) | 2.98× (2.91–3.04) | 2.68× (2.62–2.73) | 2.73× (2.66–2.80) | 3.21× (3.13–3.29) | 3.47× (3.40–3.53) | 3.42× (3.36–3.47) | 1.35× (1.32–1.39) | 1.53× (1.51–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 111 | 55.3 | 1.53× (1.45–1.62) | 2.83× (2.77–2.89) | 2.66× (2.59–2.74) | 3.46× (3.33–3.60) | 3.33× (3.24–3.41) | 5.76× (5.60–5.92) | 5.67× (5.52–5.83) | 2.25× (2.19–2.31) | 2.54× (2.49–2.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.061 s | 130 | 75.3 | 1.58× (1.53–1.63) | 2.45× (2.37–2.52) | 2.52× (2.38–2.66) | 2.93× (2.87–3.00) | 3.29× (3.22–3.35) | 6.92× (6.74–7.10) | 6.82× (6.65–6.99) | 2.70× (2.62–2.78) | 3.06× (2.97–3.15) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.133 s | 72 | 45.5 | 1.67× (1.60–1.74) | 3.34× (3.28–3.40) | 2.79× (2.74–2.84) | 2.87× (2.83–2.92) | 3.39× (3.33–3.45) | 3.98× (3.92–4.04) | 4.22× (4.14–4.29) | 1.55× (1.54–1.56) | 1.86× (1.84–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.080 s | 120 | 51.8 | 1.51× (1.46–1.56) | 3.04× (2.92–3.17) | 2.72× (2.61–2.83) | 3.70× (3.56–3.84) | 3.36× (3.25–3.47) | 6.52× (6.31–6.75) | 6.92× (6.68–7.16) | 2.54× (2.46–2.62) | 3.04× (2.94–3.15) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.069 s | 140 | 73.3 | 1.62× (1.56–1.68) | 2.53× (2.45–2.60) | 2.49× (2.42–2.56) | 3.30× (3.19–3.41) | 3.20× (3.10–3.30) | 7.70× (7.46–7.95) | 8.17× (7.94–8.41) | 3.00× (2.90–3.10) | 3.59× (3.47–3.71) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 837 | 4.5 | 0.78× (0.77–0.79) | 3.84× (3.56–4.15) | 5.01× (4.94–5.07) | 3.60× (3.58–3.63) | 8.22× (8.12–8.32) | 2.93× (2.88–2.97) | 2.68× (2.65–2.71) | 1.18× (1.16–1.19) | 1.73× (1.71–1.76) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.016 s | 635 | 6.1 | 0.53× (0.52–0.55) | 2.60× (2.51–2.69) | 4.88× (4.71–5.05) | 2.78× (2.71–2.86) | 6.13× (5.94–6.32) | 2.21× (2.13–2.28) | 2.02× (1.96–2.09) | 0.89× (0.87–0.91) | 1.31× (1.26–1.35) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.016 s | 639 | 5.9 | 0.55× (0.53–0.56) | 2.64× (2.54–2.74) | 4.86× (4.71–5.02) | 2.78× (2.69–2.87) | 6.21× (6.03–6.39) | 2.23× (2.14–2.31) | 2.04× (1.96–2.12) | 0.89× (0.86–0.93) | 1.32× (1.27–1.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.063 s | 254 | 13.2 | 2.48× (2.44–2.51) | 4.81× (4.72–4.90) | 5.27× (5.18–5.36) | 5.28× (5.17–5.40) | 5.58× (5.49–5.68) | 5.96× (5.84–6.09) | 5.38× (5.27–5.50) | 1.84× (1.81–1.88) | 2.29× (2.25–2.34) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.050 s | 317 | 18.7 | 1.67× (1.50–1.86) | 3.27× (2.96–3.61) | 3.98× (3.66–4.34) | 4.05× (3.67–4.46) | 4.18× (3.84–4.55) | 7.11× (6.52–7.76) | 6.42× (5.88–7.01) | 2.20× (2.01–2.40) | 2.74× (2.51–2.98) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.043 s | 368 | 30.2 | 1.68× (1.63–1.73) | 2.67× (2.54–2.80) | 3.57× (3.45–3.70) | 3.52× (3.41–3.64) | 3.91× (3.81–4.02) | 8.56× (8.27–8.86) | 7.73× (7.48–7.99) | 2.64× (2.56–2.73) | 3.29× (3.19–3.40) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.26× (3.24–3.29) | 7.43× (7.36–7.50) | 7.67× (7.57–7.77) | 8.32× (8.24–8.40) | 7.65× (7.60–7.70) | 8.18× (8.11–8.24) | 7.47× (7.42–7.53) | 2.39× (2.38–2.41) | 2.74× (2.72–2.77) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.13× (3.07–3.19) | 6.96× (6.85–7.06) | 7.32× (7.25–7.40) | 7.93× (7.83–8.04) | 6.96× (6.87–7.04) | 7.43× (7.32–7.55) | 6.79× (6.72–6.87) | 2.17× (2.14–2.21) | 2.49× (2.46–2.53) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.16× (3.09–3.23) | 5.30× (5.17–5.44) | 5.81× (5.66–5.96) | 5.92× (5.77–6.08) | 5.32× (5.17–5.47) | 4.73× (4.62–4.84) | 4.32× (4.21–4.44) | 1.38× (1.34–1.42) | 1.59× (1.54–1.64) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.68–0.71) | 3.49× (3.42–3.57) | 4.40× (4.33–4.46) | 3.61× (3.56–3.67) | 6.35× (6.21–6.48) | 3.00× (2.95–3.06) | 2.69× (2.65–2.74) | 1.11× (1.09–1.13) | 1.11× (1.08–1.14) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.57–0.60) | 2.82× (2.76–2.89) | 5.03× (4.93–5.13) | 3.06× (2.99–3.13) | 5.22× (5.11–5.33) | 2.51× (2.45–2.57) | 2.25× (2.20–2.30) | 0.93× (0.90–0.95) | 0.93× (0.90–0.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.57) | 3.05× (2.95–3.16) | 4.94× (4.84–5.04) | 2.98× (2.89–3.08) | 5.09× (4.93–5.26) | 2.45× (2.38–2.54) | 2.20× (2.13–2.27) | 0.91× (0.88–0.94) | 0.91× (0.87–0.95) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.80× (2.77–2.83) | 3.01× (2.97–3.04) | 3.84× (3.78–3.90) | 3.95× (3.90–4.01) | 4.47× (4.40–4.55) | 2.66× (2.64–2.69) | 2.24× (2.21–2.27) | 2.12× (2.09–2.15) | 2.90× (2.86–2.94) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.32–2.40) | 2.65× (2.60–2.71) | 3.27× (3.18–3.36) | 3.25× (3.17–3.34) | 3.59× (3.52–3.66) | 2.07× (2.01–2.13) | 1.74× (1.69–1.79) | 1.65× (1.60–1.69) | 2.25× (2.19–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.00× (1.89–2.12) | 1.72× (1.61–1.84) | 2.18× (2.05–2.32) | 2.01× (1.89–2.14) | 2.15× (2.02–2.29) | 1.01× (0.94–1.08) | 0.85× (0.79–0.91) | 0.80× (0.74–0.86) | 1.09× (1.02–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.48–1.54) | 2.90× (2.85–2.96) | 2.60× (2.54–2.66) | 2.70× (2.63–2.77) | 3.17× (3.10–3.25) | 3.42× (3.36–3.49) | 3.37× (3.32–3.43) | 1.35× (1.31–1.38) | 1.50× (1.48–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.42–1.47) | 2.73× (2.68–2.78) | 2.41× (2.36–2.46) | 3.23× (3.15–3.31) | 2.87× (2.82–2.91) | 3.07× (3.01–3.13) | 3.02× (2.96–3.09) | 1.21× (1.19–1.22) | 1.35× (1.33–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.72× (1.69–1.76) | 2.52× (2.45–2.59) | 2.11× (2.06–2.16) | 2.88× (2.83–2.93) | 2.75× (2.70–2.80) | 2.26× (2.21–2.31) | 2.23× (2.18–2.28) | 0.89× (0.87–0.91) | 0.99× (0.97–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.66× (1.59–1.73) | 3.27× (3.22–3.33) | 2.72× (2.68–2.76) | 2.84× (2.80–2.89) | 3.35× (3.30–3.41) | 3.93× (3.87–3.99) | 4.17× (4.09–4.24) | 1.54× (1.53–1.55) | 1.81× (1.79–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.55) | 3.02× (2.99–3.06) | 2.52× (2.50–2.54) | 3.51× (3.46–3.56) | 3.00× (2.97–3.04) | 3.47× (3.42–3.52) | 3.68× (3.64–3.72) | 1.36× (1.34–1.38) | 1.60× (1.57–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.78× (1.73–1.83) | 2.77× (2.72–2.83) | 2.11× (2.05–2.16) | 3.03× (2.94–3.13) | 2.82× (2.76–2.88) | 2.46× (2.41–2.51) | 2.60× (2.54–2.67) | 0.96× (0.94–0.98) | 1.13× (1.10–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.82) | 3.08× (3.04–3.11) | 4.03× (3.98–4.09) | 3.21× (3.18–3.23) | 7.13× (7.05–7.21) | 2.63× (2.59–2.67) | 2.43× (2.40–2.45) | 1.15× (1.14–1.17) | 1.10× (1.07–1.14) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.60) | 2.25× (2.19–2.31) | 3.95× (3.86–4.04) | 2.51× (2.46–2.58) | 5.28× (5.13–5.43) | 1.96× (1.90–2.02) | 1.81× (1.76–1.86) | 0.86× (0.84–0.88) | 0.82× (0.79–0.85) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.56–0.59) | 2.52× (2.45–2.59) | 3.96× (3.87–4.06) | 2.56× (2.49–2.63) | 5.41× (5.27–5.56) | 2.00× (1.94–2.07) | 1.85× (1.79–1.92) | 0.88× (0.84–0.91) | 0.84× (0.80–0.87) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.43× (2.39–2.46) | 4.62× (4.55–4.70) | 5.04× (4.94–5.14) | 5.14× (5.03–5.26) | 5.43× (5.35–5.52) | 5.80× (5.68–5.92) | 5.24× (5.13–5.35) | 1.81× (1.78–1.85) | 2.19× (2.16–2.23) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.81× (1.76–1.86) | 3.40× (3.30–3.50) | 3.76× (3.67–3.86) | 4.11× (4.00–4.23) | 3.88× (3.78–3.97) | 4.06× (3.93–4.19) | 3.67× (3.55–3.79) | 1.27× (1.23–1.31) | 1.53× (1.49–1.58) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.80× (1.75–1.86) | 2.67× (2.60–2.75) | 2.93× (2.86–2.99) | 3.06× (2.99–3.12) | 2.95× (2.87–3.03) | 2.53× (2.46–2.60) | 2.29× (2.22–2.35) | 0.79× (0.77–0.81) | 0.96× (0.93–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.30× (0.28–0.31) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.43× (11.40–11.46) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.55× (0.45–0.69) | 0.72× (0.70–0.74) | 0.61× (0.59–0.62) | 5.74× (5.59–5.91) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.36× (0.34–0.38) | 0.75× (0.69–0.81) | 0.65× (0.62–0.68) | 0.57× (0.53–0.61) | 3.75× (3.59–3.92) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.93) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.84× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.96× (1.95–1.96) | 0.93× (0.92–0.93) | 4.84× (4.83–4.86) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.88× (0.88–0.88) | 10.52× (10.47–10.58) | 0.87× (0.86–0.87) | 0.89× (0.88–0.90) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.79× (0.71–0.87) | 1.69× (1.64–1.74) | 0.85× (0.82–0.87) | 6.13× (5.96–6.30) | 0.50× (0.49–0.52) | 0.52× (0.50–0.53) | 0.57× (0.55–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.65–0.72) | 0.76× (0.71–0.83) | 1.24× (1.19–1.28) | 0.76× (0.72–0.80) | 3.64× (3.49–3.79) | 0.29× (0.28–0.30) | 0.30× (0.28–0.31) | 0.33× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.72–0.73) | 5.13× (5.12–5.15) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.50× (0.48–0.51) | 0.38× (0.35–0.42) | 0.89× (0.86–0.92) | 0.70× (0.67–0.74) | 3.08× (2.98–3.18) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.67× (0.65–0.68) | 0.46× (0.46–0.47) | 0.88× (0.86–0.89) | 0.84× (0.83–0.86) | 2.58× (2.54–2.62) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.25–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.18× (1.17–1.18) | 0.83× (0.83–0.84) | 5.19× (5.17–5.20) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.48× (0.47–0.50) | 0.36× (0.33–0.40) | 0.86× (0.84–0.88) | 0.71× (0.68–0.74) | 2.96× (2.89–3.03) | 0.19× (0.18–0.19) | 0.20× (0.19–0.20) | 0.30× (0.29–0.30) | 0.15× (0.15–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.62) | 0.49× (0.47–0.51) | 0.80× (0.79–0.82) | 0.83× (0.81–0.86) | 2.32× (2.27–2.37) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.25) | 1.29× (1.28–1.29) | 0.92× (0.92–0.92) | 6.41× (6.39–6.43) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.10× (1.10–1.11) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.89–0.90) | 6.17× (6.15–6.19) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.14–6.16) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.73–0.74) | 7.03× (7.02–7.05) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.68× (0.67–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.48–0.50) | 0.45× (0.41–0.49) | 1.11× (1.08–1.14) | 0.75× (0.73–0.77) | 3.69× (3.59–3.79) | 0.23× (0.22–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.18× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.47–0.50) | 0.49× (0.44–0.54) | 0.89× (0.86–0.91) | 0.72× (0.69–0.75) | 2.26× (2.20–2.33) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 446 | 2.25 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 771 | 2.49 | 1.10× (1.08–1.12) | 86% | 1.03× (1.02–1.04) | 1.05× (1.04–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 932 | 3.95 | 1.73× (1.68–1.78) | 53% | 1.23× (1.22–1.24) | 1.67× (1.65–1.69) |

**Best:** mibz2 at 4 threads (932 MB/s); lbzip2 at 4 threads (189 MB/s); pbz2 at 4 threads (286 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.99, lbzip2 1t 0.09, lbzip2 2t 0.40, lbzip2 4t 0.60, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 10%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.67 | 0.02 | 0.08 | 0.225 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3237 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m02s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.4% |
| MTF + RLE2 | 1.58 | 18.7% |
| T-vector build | 1.54 | 18.2% |
| walk (the one each build uses) | 4.25 | 50.3% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.13 | 1.5% |
| CRC | 0.26 | 3.0% |
| **total** | 8.47 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.485 | 1.342 | (in its total) | 2.77× (2.76–2.77) |  |
| walk | 1.265 | 2.672 | (in its total) | 2.11× (2.10–2.12) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.057 | (in its total) | 1.18× (1.16–1.21) |  |
| inverse BWT, total | 1.798 | 4.071 | 3.295 | 2.26× (2.25–2.27) | 1.83× (1.82–1.85) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h08m ± 8m23s |
| 4 threads | 32m34s ± 4m35s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m54s ± 3m29s |
| the scanner alone (its serial part) | 9m01s ± 26.3s |
| the workers alone, over 4 | 23m54s ± 3m29s |

At 4 threads the workers bound it. Per byte: the scanner 5.2 ns a byte of bz2, the workers 3.13 ns a byte of output at 4 threads (CPU, summed over them), 1.96 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3236.8 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

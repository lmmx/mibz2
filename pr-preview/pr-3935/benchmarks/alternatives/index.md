# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3935/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`decf98c`](<https://github.com/lmmx/mibz2/commit/decf98cffda466a401dbb7cdfcd8059c46e96ded>) (2026-12-22).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51112987968>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.340 s | 616 | 5.3 | 4.41× (4.39–4.43) | 10.15× (10.11–10.19) | 10.44× (10.39–10.50) | 11.35× (11.29–11.40) | 10.28× (10.23–10.34) | 11.12× (11.07–11.17) | 10.20× (10.17–10.24) | 3.29× (3.27–3.31) | 3.80× (3.78–3.82) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.269 s | 780 | 7.8 | 3.19× (2.94–3.47) | 6.90× (6.57–7.25) | 7.59× (7.22–7.99) | 7.66× (7.26–8.08) | 6.94× (6.59–7.32) | 13.83× (13.17–14.53) | 12.69× (12.09–13.32) | 4.09× (3.89–4.30) | 4.73× (4.50–4.96) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.144 s | 1,457 | 7.6 | 4.84× (4.80–4.88) | 7.47× (7.35–7.59) | 9.35× (9.14–9.56) | 8.44× (8.34–8.54) | 8.58× (8.49–8.67) | 26.21× (25.91–26.51) | 24.04× (23.76–24.33) | 7.75× (7.65–7.85) | 8.95× (8.87–9.04) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,114 | 3.2 | 0.68× (0.67–0.70) | 4.14× (3.92–4.37) | 5.02× (4.95–5.10) | 4.05× (4.00–4.11) | 7.01× (6.91–7.12) | 3.39× (3.33–3.44) | 3.03× (2.99–3.08) | 1.15× (1.12–1.18) | 1.71× (1.69–1.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 946 | 3.9 | 0.56× (0.55–0.57) | 2.91× (2.87–2.96) | 5.80× (5.64–5.96) | 3.47× (3.42–3.52) | 5.96× (5.88–6.04) | 2.88× (2.84–2.92) | 2.58× (2.55–2.62) | 0.98× (0.96–1.01) | 1.46× (1.44–1.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 893 | 4.0 | 0.53× (0.50–0.55) | 2.72× (2.61–2.84) | 5.52× (5.31–5.73) | 3.23× (3.11–3.36) | 5.58× (5.37–5.79) | 2.68× (2.57–2.80) | 2.40× (2.30–2.50) | 0.91× (0.87–0.96) | 1.36× (1.30–1.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 650 | 5.3 | 2.93× (2.91–2.96) | 3.39× (3.37–3.41) | 4.41× (4.32–4.51) | 4.33× (4.20–4.46) | 4.66× (4.61–4.71) | 2.86× (2.83–2.89) | 2.37× (2.35–2.39) | 2.30× (2.28–2.32) | 3.37× (3.34–3.39) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 938 | 6.9 | 2.27× (2.03–2.54) | 2.92× (2.60–3.27) | 4.13× (3.74–4.56) | 3.45× (3.09–3.84) | 4.90× (4.45–5.38) | 3.90× (3.54–4.30) | 3.23× (2.92–3.57) | 3.14× (2.84–3.48) | 4.59× (4.16–5.07) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 817 | 13.5 | 1.89× (1.81–1.97) | 2.12× (1.97–2.27) | 3.00× (2.88–3.13) | 2.24× (2.14–2.35) | 4.07× (3.91–4.23) | 3.56× (3.42–3.70) | 2.94× (2.82–3.06) | 2.86× (2.75–2.98) | 4.18× (4.02–4.35) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.118 s | 68 | 48.5 | 1.50× (1.46–1.55) | 3.01× (2.97–3.04) | 2.68× (2.62–2.74) | 2.78× (2.75–2.82) | 3.16× (3.13–3.18) | 3.47× (3.44–3.49) | 3.43× (3.41–3.46) | 1.35× (1.34–1.36) | 1.55× (1.54–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.073 s | 110 | 54.4 | 1.37× (1.26–1.48) | 2.78× (2.57–3.00) | 2.57× (2.39–2.76) | 3.38× (3.09–3.70) | 3.18× (2.95–3.42) | 5.49× (5.09–5.93) | 5.44× (5.04–5.87) | 2.13× (1.98–2.30) | 2.45× (2.27–2.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 73.6 | 1.50× (1.47–1.52) | 2.48× (2.45–2.52) | 2.37× (2.28–2.47) | 2.95× (2.91–2.99) | 3.30× (3.27–3.33) | 6.95× (6.88–7.01) | 6.88× (6.81–6.95) | 2.70× (2.67–2.73) | 3.10× (3.07–3.13) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.131 s | 73 | 45.0 | 1.57× (1.56–1.58) | 3.34× (3.31–3.37) | 2.78× (2.76–2.81) | 2.91× (2.90–2.92) | 3.36× (3.34–3.39) | 3.97× (3.94–4.01) | 4.16× (4.13–4.19) | 1.54× (1.52–1.56) | 1.85× (1.84–1.86) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.078 s | 123 | 50.3 | 1.48× (1.45–1.52) | 3.22× (2.89–3.57) | 2.78× (2.70–2.86) | 3.87× (3.77–3.98) | 3.43× (3.35–3.52) | 6.68× (6.48–6.88) | 6.99× (6.82–7.16) | 2.59× (2.52–2.65) | 3.11× (3.03–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 146 | 72.4 | 1.60× (1.56–1.64) | 2.66× (2.53–2.79) | 2.56× (2.52–2.60) | 3.46× (3.41–3.50) | 3.25× (3.19–3.33) | 7.92× (7.77–8.08) | 8.30× (8.14–8.46) | 3.07× (3.01–3.13) | 3.69× (3.62–3.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 889 | 4.3 | 0.80× (0.79–0.81) | 3.66× (3.63–3.70) | 5.35× (5.30–5.40) | 3.76× (3.74–3.79) | 8.19× (8.09–8.29) | 3.07× (3.05–3.10) | 2.81× (2.79–2.84) | 1.19× (1.17–1.20) | 1.84× (1.83–1.86) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 690 | 5.6 | 0.56× (0.55–0.57) | 2.83× (2.80–2.87) | 4.86× (4.80–4.92) | 2.95× (2.91–3.00) | 6.38× (6.30–6.46) | 2.37× (2.34–2.41) | 2.17× (2.14–2.20) | 0.92× (0.90–0.93) | 1.42× (1.41–1.44) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 647 | 5.8 | 0.54× (0.53–0.54) | 2.68× (2.65–2.71) | 4.59× (4.53–4.64) | 2.79× (2.75–2.83) | 6.04× (5.96–6.11) | 2.24× (2.21–2.27) | 2.05× (2.02–2.08) | 0.87× (0.85–0.88) | 1.34× (1.33–1.36) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 272 | 12.3 | 2.52× (2.47–2.58) | 5.03× (4.93–5.12) | 5.50× (5.39–5.60) | 5.56× (5.45–5.66) | 5.72× (5.61–5.84) | 6.25× (6.13–6.38) | 5.63× (5.53–5.73) | 1.91× (1.87–1.94) | 2.42× (2.37–2.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 356 | 17.4 | 1.79× (1.63–1.97) | 3.79× (3.38–4.24) | 4.33× (3.93–4.78) | 4.62× (4.18–5.11) | 4.57× (4.19–4.99) | 7.96× (7.27–8.70) | 7.16× (6.55–7.82) | 2.43× (2.23–2.65) | 3.07× (2.81–3.35) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 384 | 28.3 | 1.69× (1.65–1.73) | 2.58× (2.50–2.67) | 3.56× (3.38–3.74) | 3.64× (3.55–3.72) | 3.94× (3.87–4.01) | 8.89× (8.78–9.00) | 8.00× (7.88–8.12) | 2.71× (2.67–2.75) | 3.43× (3.38–3.48) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.39× (4.37–4.41) | 10.08× (10.04–10.12) | 10.37× (10.32–10.42) | 11.28× (11.23–11.34) | 10.23× (10.18–10.28) | 11.06× (11.01–11.11) | 10.15× (10.11–10.18) | 3.27× (3.26–3.29) | 3.76× (3.75–3.78) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.15× (3.02–3.29) | 7.08× (7.06–7.11) | 7.36× (7.32–7.40) | 8.13× (8.02–8.24) | 7.06× (6.94–7.19) | 7.46× (7.43–7.49) | 6.85× (6.81–6.88) | 2.21× (2.19–2.22) | 2.54× (2.52–2.56) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.03× (4.97–5.10) | 8.55× (8.44–8.66) | 9.20× (9.06–9.34) | 9.64× (9.53–9.76) | 8.64× (8.52–8.76) | 7.69× (7.60–7.79) | 7.06× (6.98–7.14) | 2.28× (2.25–2.30) | 2.62× (2.58–2.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.70–0.73) | 3.67× (3.61–3.73) | 4.55× (4.48–4.63) | 3.75× (3.70–3.80) | 6.41× (6.32–6.50) | 3.15× (3.10–3.19) | 2.83× (2.79–2.87) | 1.14× (1.11–1.17) | 1.19× (1.16–1.23) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.92× (2.89–2.96) | 5.12× (5.06–5.18) | 3.15× (3.11–3.19) | 5.32× (5.25–5.39) | 2.61× (2.58–2.64) | 2.35× (2.32–2.38) | 0.94× (0.92–0.97) | 0.99× (0.96–1.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.54–0.57) | 3.06× (2.97–3.14) | 4.92× (4.81–5.04) | 3.02× (2.96–3.09) | 5.10× (5.00–5.21) | 2.50× (2.44–2.56) | 2.25× (2.19–2.30) | 0.90× (0.87–0.94) | 0.95× (0.91–0.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.81× (2.79–2.83) | 3.09× (3.07–3.11) | 3.94× (3.84–4.03) | 4.12× (4.00–4.24) | 4.42× (4.38–4.46) | 2.74× (2.71–2.77) | 2.28× (2.26–2.30) | 2.22× (2.20–2.24) | 3.00× (2.98–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.32–2.40) | 2.70× (2.66–2.74) | 3.21× (3.17–3.26) | 3.32× (3.28–3.36) | 3.57× (3.52–3.62) | 2.11× (2.08–2.14) | 1.75× (1.73–1.77) | 1.71× (1.68–1.73) | 2.31× (2.28–2.34) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.11× (2.02–2.20) | 1.82× (1.74–1.90) | 2.31× (2.21–2.41) | 2.15× (2.05–2.26) | 2.22× (2.13–2.32) | 1.08× (1.03–1.13) | 0.90× (0.86–0.93) | 0.87× (0.84–0.91) | 1.18× (1.14–1.23) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.45–1.54) | 2.92× (2.91–2.94) | 2.63× (2.57–2.68) | 2.75× (2.72–2.78) | 3.12× (3.10–3.14) | 3.42× (3.40–3.45) | 3.39× (3.37–3.41) | 1.34× (1.33–1.35) | 1.51× (1.50–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.40× (1.37–1.43) | 2.78× (2.72–2.83) | 2.42× (2.38–2.46) | 3.29× (3.24–3.34) | 2.86× (2.81–2.91) | 3.06× (3.00–3.11) | 3.03× (2.98–3.08) | 1.20× (1.18–1.22) | 1.35× (1.32–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.58× (1.51–1.66) | 2.57× (2.53–2.60) | 2.09× (2.06–2.12) | 2.87× (2.83–2.90) | 2.72× (2.69–2.76) | 2.26× (2.24–2.29) | 2.24× (2.22–2.27) | 0.89× (0.88–0.90) | 1.00× (0.99–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.55–1.57) | 3.27× (3.24–3.30) | 2.74× (2.71–2.76) | 2.88× (2.87–2.89) | 3.33× (3.30–3.35) | 3.93× (3.90–3.96) | 4.11× (4.08–4.14) | 1.53× (1.52–1.55) | 1.80× (1.79–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.47–1.49) | 3.07× (3.05–3.09) | 2.57× (2.54–2.59) | 3.62× (3.59–3.66) | 3.05× (3.02–3.08) | 3.52× (3.48–3.56) | 3.69× (3.65–3.72) | 1.37× (1.36–1.39) | 1.62× (1.60–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.72× (1.69–1.75) | 2.75× (2.70–2.80) | 2.12× (2.09–2.15) | 3.03× (2.94–3.11) | 2.79× (2.75–2.82) | 2.45× (2.41–2.50) | 2.57× (2.53–2.61) | 0.96× (0.94–0.98) | 1.13× (1.11–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.83–0.84) | 3.21× (3.17–3.26) | 4.18× (4.14–4.21) | 3.36× (3.33–3.39) | 7.13× (7.04–7.23) | 2.77× (2.74–2.80) | 2.55× (2.53–2.57) | 1.16× (1.15–1.18) | 1.19× (1.15–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.62) | 2.40× (2.37–2.43) | 4.10× (4.05–4.14) | 2.65× (2.62–2.68) | 5.48× (5.41–5.54) | 2.10× (2.08–2.12) | 1.93× (1.91–1.95) | 0.88× (0.87–0.90) | 0.90× (0.87–0.93) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.51× (2.47–2.54) | 3.93× (3.88–3.97) | 2.57× (2.53–2.61) | 5.31× (5.23–5.39) | 2.03× (2.00–2.07) | 1.87× (1.84–1.90) | 0.85× (0.84–0.87) | 0.87× (0.84–0.90) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.47× (2.42–2.52) | 4.80× (4.71–4.89) | 5.22× (5.12–5.32) | 5.40× (5.30–5.50) | 5.56× (5.46–5.67) | 6.08× (5.96–6.20) | 5.47× (5.38–5.56) | 1.88× (1.84–1.91) | 2.31× (2.27–2.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.84–1.91) | 3.60× (3.53–3.67) | 3.95× (3.87–4.04) | 4.41× (4.32–4.50) | 4.07× (3.99–4.14) | 4.35× (4.26–4.43) | 3.91× (3.84–3.98) | 1.34× (1.32–1.37) | 1.65× (1.62–1.68) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.81× (1.74–1.88) | 2.72× (2.66–2.79) | 3.01× (2.93–3.09) | 3.23× (3.15–3.32) | 3.05× (2.95–3.15) | 2.68× (2.60–2.75) | 2.41× (2.35–2.47) | 0.83× (0.80–0.85) | 1.01× (0.99–1.04) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.50× (0.48–0.53) | 1.68× (1.68–1.68) | 1.36× (1.36–1.36) | 19.00× (18.95–19.04) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.36) | 0.56× (0.49–0.65) | 0.74× (0.73–0.76) | 0.62× (0.61–0.64) | 5.85× (5.74–5.97) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.23–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.47× (1.27–1.71) | 1.50× (1.47–1.52) | 1.29× (1.27–1.32) | 8.67× (8.60–8.75) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.90–0.91) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.91–0.92) | 4.79× (4.78–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.56× (0.56–0.57) | 2.17× (2.15–2.19) | 0.86× (0.85–0.87) | 10.26× (10.17–10.36) | 0.85× (0.84–0.86) | 0.89× (0.88–0.90) | 0.96× (0.94–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.77× (0.70–0.83) | 1.67× (1.63–1.71) | 0.85× (0.83–0.87) | 6.06× (5.93–6.20) | 0.50× (0.49–0.51) | 0.52× (0.51–0.54) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.65–0.69) | 0.78× (0.74–0.83) | 1.20× (1.16–1.23) | 0.75× (0.73–0.78) | 3.55× (3.43–3.67) | 0.28× (0.28–0.29) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.76–0.76) | 5.30× (5.28–5.32) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.54–0.57) | 0.46× (0.45–0.47) | 0.99× (0.97–1.01) | 0.80× (0.79–0.81) | 3.43× (3.37–3.49) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.73× (0.71–0.74) | 0.51× (0.50–0.52) | 0.97× (0.96–0.99) | 0.92× (0.90–0.94) | 2.83× (2.80–2.87) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.85× (0.85–0.86) | 5.34× (5.33–5.35) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.53× (0.52–0.53) | 0.39× (0.35–0.42) | 0.92× (0.90–0.93) | 0.78× (0.76–0.81) | 3.15× (3.11–3.19) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 49 MB | 0.66× (0.65–0.67) | 0.52× (0.48–0.56) | 0.87× (0.86–0.89) | 0.88× (0.85–0.91) | 2.53× (2.48–2.57) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.24× (0.24–0.24) | 1.27× (1.26–1.28) | 0.91× (0.90–0.92) | 6.35× (6.32–6.39) | 0.43× (0.43–0.43) | 0.45× (0.45–0.45) | 1.09× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.88–0.89) | 6.11× (6.08–6.14) | 0.41× (0.41–0.41) | 0.43× (0.43–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.88× (0.88–0.89) | 6.06× (6.04–6.08) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.74) | 7.01× (6.99–7.03) | 0.44× (0.44–0.44) | 0.46× (0.46–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.50–0.54) | 0.45× (0.41–0.50) | 1.17× (1.12–1.23) | 0.80× (0.77–0.84) | 3.86× (3.72–4.01) | 0.24× (0.23–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.40) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.50–0.53) | 0.48× (0.44–0.54) | 0.93× (0.90–0.97) | 0.77× (0.73–0.81) | 2.40× (2.32–2.48) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 616 | 1.63 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 780 | 2.42 | 1.48× (1.48–1.49) | 62% | 1.04× (1.04–1.05) | 1.06× (1.02–1.11) |
| 4: all 4 CPUs, sharing SMT siblings | 1,457 | 2.33 | 1.44× (1.42–1.46) | 59% | 1.22× (1.21–1.23) | 1.65× (1.64–1.66) |

**Best:** mibz2 at 4 threads (1,457 MB/s); lbzip2 at 4 threads (194 MB/s); pbz2 at 4 threads (299 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 1.23, lbzip2 1t 0.09, lbzip2 2t 0.40, lbzip2 4t 0.56, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 15%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.34 | 0.03 | 0.07 | 0.144 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3242 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 59.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.58 | 19.1% |
| T-vector build | 1.50 | 18.2% |
| walk (the one each build uses) | 4.08 | 49.4% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.26 | 3.1% |
| **total** | 8.26 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.482 | 1.299 | (in its total) | 2.70× (2.69–2.71) |  |
| walk | 1.210 | 2.623 | (in its total) | 2.18× (2.17–2.20) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.044 | 0.054 | (in its total) | 1.23× (1.21–1.25) |  |
| inverse BWT, total | 1.736 | 3.976 | 3.276 | 2.30× (2.29–2.32) | 1.89× (1.87–1.90) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 49m28s ± 5m55s |
| 4 threads | 21m00s ± 2m57s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m22s ± 1m46s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 12m22s ± 1m46s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 1.62 ns a byte of output at 4 threads (CPU, summed over them), 1.38 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3241.5 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

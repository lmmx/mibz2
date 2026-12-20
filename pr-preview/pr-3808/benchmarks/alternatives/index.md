# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3808/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`90c711f`](<https://github.com/lmmx/mibz2/commit/90c711f875f14a39f96aa0f709f6cbe6b8cb3410>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50657613135>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.369 s | 568 | 5.7 | 4.16× (4.15–4.17) | 9.38× (9.33–9.43) | 9.73× (9.65–9.82) | 10.53× (10.46–10.60) | 9.47× (9.42–9.53) | 10.30× (10.24–10.35) | 9.52× (9.47–9.58) | 3.08× (3.05–3.10) | 3.59× (3.56–3.62) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.265 s | 792 | 7.8 | 3.28× (3.08–3.48) | 6.99× (6.70–7.29) | 7.83× (7.59–8.08) | 7.77× (7.49–8.06) | 7.01× (6.77–7.26) | 14.09× (13.68–14.53) | 13.04× (12.63–13.46) | 4.21× (4.07–4.36) | 4.91× (4.78–5.04) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.153 s | 1,375 | 8.2 | 4.72× (4.66–4.78) | 7.22× (7.11–7.33) | 8.86× (8.71–9.00) | 8.14× (8.00–8.29) | 8.28× (8.15–8.41) | 24.83× (24.63–25.04) | 22.97× (22.77–23.17) | 7.42× (7.34–7.50) | 8.65× (8.52–8.79) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,099 | 3.2 | 0.67× (0.67–0.68) | 4.20× (3.99–4.42) | 5.18× (5.00–5.36) | 4.02× (3.99–4.05) | 7.06× (6.99–7.13) | 3.34× (3.32–3.37) | 2.99× (2.97–3.01) | 1.16× (1.15–1.18) | 1.69× (1.68–1.70) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 924 | 4.0 | 0.54× (0.54–0.55) | 2.87× (2.82–2.92) | 5.92× (5.75–6.10) | 3.47× (3.37–3.58) | 5.96× (5.91–6.02) | 2.83× (2.78–2.88) | 2.53× (2.49–2.58) | 0.98× (0.96–1.00) | 1.43× (1.41–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 893 | 4.0 | 0.53× (0.52–0.54) | 2.76× (2.72–2.81) | 5.65× (5.53–5.77) | 3.29× (3.24–3.34) | 5.75× (5.65–5.86) | 2.72× (2.67–2.76) | 2.43× (2.39–2.47) | 0.94× (0.93–0.96) | 1.37× (1.35–1.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 644 | 5.3 | 2.91× (2.89–2.93) | 3.34× (3.30–3.38) | 4.28× (4.23–4.33) | 4.22× (4.17–4.26) | 4.68× (4.63–4.72) | 2.81× (2.78–2.85) | 2.33× (2.31–2.35) | 2.25× (2.22–2.27) | 3.32× (3.29–3.36) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 881 | 6.8 | 2.23× (2.05–2.42) | 2.81× (2.54–3.11) | 4.03× (3.70–4.40) | 3.42× (3.13–3.74) | 4.87× (4.45–5.32) | 3.80× (3.48–4.14) | 3.14× (2.89–3.42) | 3.03× (2.78–3.30) | 4.48× (4.11–4.88) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 829 | 13.9 | 1.97× (1.87–2.07) | 2.22× (2.16–2.28) | 3.12× (2.95–3.29) | 2.40× (2.32–2.49) | 4.21× (4.10–4.33) | 3.61× (3.52–3.71) | 2.99× (2.91–3.07) | 2.88× (2.80–2.97) | 4.26× (4.15–4.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.120 s | 67 | 48.7 | 1.51× (1.50–1.52) | 2.96× (2.94–2.99) | 2.69× (2.65–2.72) | 2.70× (2.68–2.73) | 3.15× (3.12–3.18) | 3.42× (3.39–3.45) | 3.41× (3.38–3.44) | 1.36× (1.34–1.38) | 1.55× (1.52–1.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.069 s | 115 | 53.3 | 1.51× (1.47–1.55) | 3.12× (2.75–3.53) | 2.79× (2.66–2.92) | 3.50× (3.42–3.58) | 3.45× (3.35–3.55) | 5.85× (5.71–6.00) | 5.84× (5.69–5.99) | 2.32× (2.26–2.39) | 2.65× (2.56–2.74) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.059 s | 136 | 72.5 | 1.58× (1.55–1.61) | 2.58× (2.49–2.68) | 2.40× (2.33–2.47) | 3.06× (2.91–3.22) | 3.38× (3.33–3.44) | 6.98× (6.86–7.11) | 6.96× (6.85–7.08) | 2.77× (2.72–2.83) | 3.16× (3.06–3.25) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.133 s | 72 | 45.1 | 1.63× (1.61–1.64) | 3.30× (3.26–3.34) | 2.82× (2.75–2.89) | 2.85× (2.82–2.87) | 3.38× (3.35–3.40) | 3.92× (3.88–3.95) | 4.19× (4.15–4.23) | 1.53× (1.52–1.54) | 1.85× (1.84–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 122 | 50.6 | 1.64× (1.42–1.89) | 3.18× (3.06–3.30) | 2.78× (2.72–2.83) | 3.81× (3.71–3.92) | 3.47× (3.39–3.54) | 6.60× (6.45–6.75) | 7.06× (6.90–7.22) | 2.58× (2.52–2.64) | 3.12× (3.04–3.21) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 142 | 71.1 | 1.64× (1.60–1.69) | 2.55× (2.48–2.62) | 2.50× (2.42–2.58) | 3.35× (3.25–3.45) | 3.21× (3.12–3.30) | 7.65× (7.46–7.84) | 8.18× (7.98–8.39) | 2.99× (2.91–3.07) | 3.62× (3.52–3.73) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 870 | 4.3 | 0.79× (0.78–0.80) | 3.56× (3.52–3.61) | 5.21× (5.15–5.27) | 3.70× (3.64–3.75) | 8.25× (8.13–8.36) | 2.99× (2.95–3.04) | 2.74× (2.71–2.77) | 1.18× (1.16–1.20) | 1.80× (1.78–1.82) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 673 | 5.7 | 0.54× (0.53–0.55) | 2.77× (2.72–2.82) | 4.81× (4.66–4.96) | 2.89× (2.82–2.96) | 6.34× (6.20–6.49) | 2.32× (2.28–2.36) | 2.12× (2.08–2.16) | 0.91× (0.90–0.93) | 1.39× (1.37–1.42) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 654 | 5.8 | 0.53× (0.53–0.54) | 2.69× (2.65–2.73) | 4.73× (4.52–4.95) | 2.80× (2.76–2.84) | 6.16× (6.05–6.26) | 2.25× (2.21–2.28) | 2.06× (2.02–2.09) | 0.89× (0.87–0.90) | 1.35× (1.33–1.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.059 s | 268 | 12.4 | 2.53× (2.47–2.59) | 4.96× (4.83–5.09) | 5.45× (5.30–5.61) | 5.42× (5.29–5.56) | 5.67× (5.51–5.84) | 6.11× (5.97–6.25) | 5.56× (5.43–5.68) | 1.92× (1.86–1.99) | 2.37× (2.32–2.43) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.050 s | 320 | 17.2 | 1.65× (1.47–1.85) | 3.19× (2.90–3.50) | 3.89× (3.49–4.34) | 3.98× (3.55–4.45) | 4.13× (3.70–4.61) | 7.06× (6.33–7.87) | 6.42× (5.76–7.16) | 2.23× (2.00–2.48) | 2.74× (2.46–3.06) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 392 | 27.1 | 1.75× (1.69–1.80) | 2.81× (2.65–2.97) | 3.61× (3.51–3.72) | 3.76× (3.69–3.83) | 4.10× (4.01–4.19) | 9.00× (8.80–9.21) | 8.19× (8.01–8.37) | 2.84× (2.75–2.93) | 3.50× (3.42–3.58) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.14× (4.13–4.15) | 9.32× (9.27–9.37) | 9.67× (9.59–9.76) | 10.48× (10.41–10.55) | 9.43× (9.37–9.48) | 10.24× (10.19–10.30) | 9.48× (9.43–9.53) | 3.07× (3.04–3.09) | 3.56× (3.53–3.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.04–3.16) | 6.95× (6.77–7.13) | 7.25× (7.09–7.41) | 7.93× (7.76–8.10) | 6.84× (6.71–6.97) | 7.31× (7.18–7.44) | 6.76× (6.64–6.88) | 2.19× (2.14–2.24) | 2.54× (2.49–2.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.75× (4.65–4.85) | 8.00× (7.85–8.14) | 8.54× (8.40–8.69) | 8.97× (8.83–9.11) | 8.07× (7.89–8.26) | 7.06× (7.02–7.11) | 6.54× (6.48–6.59) | 2.11× (2.09–2.14) | 2.45× (2.43–2.48) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.70–0.71) | 3.64× (3.60–3.67) | 4.59× (4.50–4.69) | 3.72× (3.69–3.75) | 6.46× (6.39–6.53) | 3.11× (3.08–3.13) | 2.79× (2.77–2.82) | 1.15× (1.13–1.16) | 1.20× (1.15–1.25) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.59) | 2.89× (2.84–2.94) | 5.10× (5.02–5.17) | 3.16× (3.07–3.25) | 5.33× (5.28–5.39) | 2.57× (2.53–2.61) | 2.31× (2.27–2.35) | 0.95× (0.93–0.97) | 0.99× (0.95–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.55–0.56) | 3.12× (3.08–3.16) | 4.96× (4.91–5.02) | 3.04× (3.00–3.08) | 5.21× (5.12–5.29) | 2.51× (2.47–2.54) | 2.25× (2.22–2.29) | 0.92× (0.91–0.94) | 0.97× (0.93–1.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.79× (2.77–2.81) | 3.06× (3.03–3.09) | 3.86× (3.82–3.89) | 4.02× (3.98–4.06) | 4.45× (4.42–4.49) | 2.70× (2.67–2.74) | 2.25× (2.23–2.27) | 2.17× (2.15–2.20) | 2.99× (2.96–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.33× (2.26–2.40) | 2.63× (2.56–2.70) | 3.21× (3.13–3.29) | 3.28× (3.20–3.36) | 3.55× (3.47–3.64) | 2.08× (2.02–2.14) | 1.73× (1.68–1.77) | 1.67× (1.62–1.72) | 2.30× (2.25–2.35) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.02× (1.94–2.11) | 1.79× (1.73–1.85) | 2.25× (2.19–2.31) | 2.11× (2.02–2.21) | 2.15× (2.10–2.20) | 1.04× (1.01–1.07) | 0.87× (0.84–0.89) | 0.84× (0.81–0.86) | 1.15× (1.12–1.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.49–1.51) | 2.87× (2.85–2.90) | 2.63× (2.59–2.66) | 2.67× (2.65–2.69) | 3.11× (3.08–3.14) | 3.38× (3.35–3.40) | 3.37× (3.34–3.39) | 1.35× (1.33–1.37) | 1.50× (1.49–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.44–1.47) | 2.78× (2.76–2.79) | 2.46× (2.42–2.50) | 3.24× (3.21–3.27) | 2.91× (2.89–2.94) | 3.08× (3.05–3.11) | 3.07× (3.04–3.10) | 1.23× (1.21–1.25) | 1.37× (1.36–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.71× (1.67–1.74) | 2.63× (2.56–2.70) | 2.09× (2.05–2.13) | 2.84× (2.76–2.92) | 2.77× (2.72–2.81) | 2.26× (2.22–2.30) | 2.25× (2.21–2.29) | 0.90× (0.88–0.93) | 1.01× (0.99–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.62× (1.61–1.64) | 3.24× (3.21–3.27) | 2.76× (2.69–2.82) | 2.82× (2.79–2.85) | 3.34× (3.31–3.37) | 3.87× (3.84–3.91) | 4.14× (4.10–4.18) | 1.52× (1.51–1.53) | 1.80× (1.79–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.52–1.55) | 3.06× (3.02–3.10) | 2.53× (2.51–2.56) | 3.53× (3.49–3.58) | 3.05× (3.01–3.08) | 3.46× (3.44–3.49) | 3.70× (3.66–3.75) | 1.36× (1.34–1.38) | 1.61× (1.59–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.79× (1.74–1.84) | 2.81× (2.76–2.87) | 2.16× (2.11–2.20) | 3.08× (3.03–3.13) | 2.82× (2.78–2.87) | 2.45× (2.41–2.49) | 2.62× (2.59–2.66) | 0.96× (0.95–0.98) | 1.14× (1.13–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.83) | 3.12× (3.08–3.16) | 4.15× (4.10–4.19) | 3.29× (3.25–3.34) | 7.17× (7.08–7.27) | 2.69× (2.66–2.72) | 2.48× (2.46–2.51) | 1.16× (1.14–1.18) | 1.15× (1.10–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.58–0.60) | 2.35× (2.31–2.40) | 4.07× (4.01–4.14) | 2.60× (2.54–2.65) | 5.44× (5.32–5.56) | 2.05× (2.01–2.08) | 1.89× (1.85–1.92) | 0.88× (0.86–0.89) | 0.88× (0.84–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.53× (2.50–2.56) | 3.99× (3.90–4.10) | 2.57× (2.53–2.61) | 5.39× (5.30–5.48) | 2.02× (1.99–2.05) | 1.86× (1.84–1.89) | 0.87× (0.85–0.89) | 0.87× (0.83–0.90) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.48× (2.42–2.54) | 4.73× (4.61–4.85) | 5.24× (5.09–5.39) | 5.27× (5.15–5.40) | 5.52× (5.36–5.67) | 5.93× (5.80–6.07) | 5.40× (5.29–5.52) | 1.89× (1.83–1.96) | 2.28× (2.22–2.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.91× (1.88–1.95) | 3.59× (3.50–3.68) | 3.93× (3.86–4.01) | 4.34× (4.25–4.44) | 4.05× (3.96–4.14) | 4.27× (4.17–4.37) | 3.89× (3.80–3.98) | 1.36× (1.31–1.41) | 1.64× (1.60–1.68) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.90× (1.82–1.98) | 2.82× (2.75–2.89) | 3.09× (3.00–3.18) | 3.33× (3.20–3.46) | 3.17× (3.11–3.23) | 2.72× (2.66–2.78) | 2.47× (2.41–2.54) | 0.87× (0.83–0.91) | 1.04× (1.02–1.07) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.51× (0.48–0.53) | 1.68× (1.68–1.69) | 1.36× (1.36–1.37) | 19.03× (18.96–19.11) | 0.47× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.50× (0.42–0.58) | 0.73× (0.71–0.76) | 0.62× (0.60–0.64) | 5.83× (5.65–6.02) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.84–0.87) | 1.68× (1.45–1.95) | 1.51× (1.48–1.54) | 1.34× (1.31–1.37) | 8.80× (8.69–8.92) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.20) | 0.92× (0.91–0.92) | 0.92× (0.91–0.92) | 4.81× (4.80–4.82) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.79× (4.77–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.93) | 4.79× (4.77–4.81) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.70) | 0.57× (0.56–0.57) | 2.19× (2.17–2.21) | 0.87× (0.86–0.88) | 10.34× (10.26–10.43) | 0.86× (0.85–0.87) | 0.89× (0.88–0.90) | 0.97× (0.96–0.98) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.73) | 0.73× (0.67–0.80) | 1.68× (1.64–1.72) | 0.86× (0.84–0.89) | 6.09× (5.96–6.23) | 0.51× (0.49–0.52) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.70× (0.68–0.72) | 0.79× (0.74–0.84) | 1.25× (1.21–1.29) | 0.77× (0.75–0.79) | 3.66× (3.57–3.75) | 0.29× (0.29–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.76–0.76) | 5.27× (5.26–5.28) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.57× (0.55–0.58) | 0.44× (0.40–0.47) | 1.00× (0.99–1.01) | 0.81× (0.79–0.82) | 3.46× (3.41–3.50) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.35× (0.35–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.71–0.74) | 0.53× (0.51–0.55) | 0.97× (0.95–0.99) | 0.89× (0.85–0.93) | 2.82× (2.77–2.88) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.27–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.85–0.86) | 5.31× (5.29–5.33) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.54× (0.53–0.55) | 0.40× (0.37–0.44) | 0.93× (0.91–0.95) | 0.78× (0.75–0.81) | 3.20× (3.14–3.26) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.31–0.33) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.68) | 0.53× (0.49–0.56) | 0.88× (0.85–0.90) | 0.87× (0.84–0.90) | 2.53× (2.46–2.60) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.31× (6.29–6.33) | 0.43× (0.42–0.43) | 0.44× (0.44–0.44) | 1.08× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.89× (0.89–0.90) | 6.09× (6.07–6.10) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.04) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.89–0.89) | 6.07× (6.05–6.10) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.52–1.52) | 0.74× (0.74–0.74) | 7.03× (7.02–7.04) | 0.44× (0.44–0.45) | 0.46× (0.46–0.46) | 0.69× (0.69–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.52–0.54) | 0.51× (0.45–0.58) | 1.16× (1.13–1.19) | 0.81× (0.78–0.83) | 3.89× (3.79–3.99) | 0.24× (0.24–0.25) | 0.25× (0.25–0.26) | 0.38× (0.37–0.39) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.52–0.54) | 0.47× (0.43–0.50) | 0.95× (0.93–0.98) | 0.79× (0.76–0.82) | 2.45× (2.39–2.51) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 568 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 792 | 2.45 | 1.40× (1.38–1.43) | 68% | 1.05× (1.02–1.07) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,375 | 2.55 | 1.45× (1.44–1.46) | 60% | 1.24× (1.23–1.26) | 1.66× (1.64–1.69) |

**Best:** mibz2 at 4 threads (1,375 MB/s); lbzip2 at 4 threads (192 MB/s); pbz2 at 4 threads (292 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.72, mibz2 4t 1.21, lbzip2 1t 0.09, lbzip2 2t 0.37, lbzip2 4t 0.58, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 14%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.38 | 0.03 | 0.07 | 0.153 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3201 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.69 | 8.4% |
| MTF + RLE2 | 1.49 | 18.0% |
| T-vector build | 1.52 | 18.4% |
| walk (the one each build uses) | 4.20 | 50.7% |
| of which: segment assembly | 0.15 | 1.9% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.25 | 3.1% |
| **total** | 8.28 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.486 | 1.305 | (in its total) | 2.69× (2.68–2.69) |  |
| walk | 1.235 | 2.667 | (in its total) | 2.16× (2.15–2.17) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.047 | 0.057 | (in its total) | 1.20× (1.18–1.21) |  |
| inverse BWT, total | 1.768 | 4.028 | 3.316 | 2.28× (2.27–2.29) | 1.87× (1.86–1.88) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m32s ± 6m28s |
| 4 threads | 22m12s ± 3m07s |
| 4 threads, the sample's overlap gap as a fixed cost | 14m00s ± 1m59s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 14m00s ± 1m59s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 1.84 ns a byte of output at 4 threads (CPU, summed over them), 1.51 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 8 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3201.1 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

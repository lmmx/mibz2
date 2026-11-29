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

The latest record: [`3904fb8`](<https://github.com/lmmx/mibz2/commit/3904fb8c2b69c3280012733176270b33d3f65e93>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46275004980>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.380 s | 552 | 6.7 | 3.39× (3.31–3.46) | 7.81× (7.53–8.10) | 8.02× (7.89–8.16) | 9.08× (8.92–9.23) | 7.94× (7.83–8.05) | 8.25× (8.16–8.34) | 7.88× (7.75–8.01) | 2.57× (2.48–2.66) | 2.73× (2.69–2.77) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.220 s | 952 | 7.5 | 3.50× (3.38–3.63) | 7.17× (6.87–7.49) | 8.32× (7.89–8.78) | 8.57× (8.22–8.94) | 7.47× (7.19–7.77) | 14.07× (13.61–14.53) | 13.43× (13.00–13.88) | 4.38× (4.16–4.61) | 4.65× (4.50–4.81) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.185 s | 1,135 | 11.9 | 3.55× (3.45–3.66) | 5.44× (5.23–5.65) | 7.01× (6.68–7.36) | 6.35× (6.14–6.57) | 6.24× (5.99–6.51) | 16.83× (16.46–17.21) | 16.07× (15.68–16.48) | 5.24× (5.11–5.37) | 5.57× (5.39–5.75) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,201 | 3.4 | 0.61× (0.60–0.63) | 3.65× (3.57–3.73) | 4.86× (4.75–4.97) | 3.84× (3.76–3.92) | 6.64× (6.47–6.82) | 2.84× (2.77–2.90) | 2.83× (2.77–2.90) | 1.08× (1.03–1.12) | 2.30× (2.12–2.49) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 971 | 4.3 | 0.47× (0.46–0.48) | 2.51× (2.45–2.57) | 5.05× (4.91–5.18) | 3.17× (3.10–3.24) | 5.45× (5.30–5.60) | 2.33× (2.27–2.38) | 2.32× (2.27–2.38) | 0.88× (0.84–0.93) | 1.88× (1.73–2.05) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 971 | 4.2 | 0.47× (0.46–0.48) | 2.50× (2.45–2.55) | 5.01× (4.88–5.15) | 3.15× (3.08–3.21) | 5.45× (5.31–5.59) | 2.31× (2.26–2.35) | 2.30× (2.26–2.35) | 0.88× (0.84–0.92) | 1.87× (1.72–2.03) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.025 s | 798 | 5.0 | 2.96× (2.91–3.00) | 3.33× (3.29–3.37) | 4.15× (4.10–4.20) | 4.47× (4.42–4.53) | 4.98× (4.94–5.02) | 3.01× (2.96–3.06) | 2.46× (2.43–2.49) | 2.35× (2.30–2.41) | 3.31× (3.27–3.35) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,133 | 6.6 | 2.32× (2.17–2.49) | 2.92× (2.74–3.10) | 4.62× (4.32–4.95) | 3.62× (3.40–3.86) | 5.29× (4.96–5.65) | 4.19× (3.92–4.47) | 3.42× (3.21–3.65) | 3.27× (3.06–3.50) | 4.61× (4.32–4.91) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,005 | 12.9 | 2.03× (1.96–2.11) | 2.05× (1.88–2.24) | 3.32× (3.23–3.42) | 2.34× (2.21–2.48) | 4.41× (4.24–4.58) | 3.81× (3.69–3.93) | 3.12× (3.02–3.21) | 2.98× (2.87–3.09) | 4.19× (4.07–4.32) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.104 s | 77 | 48.9 | 1.52× (1.51–1.53) | 2.88× (2.85–2.92) | 2.65× (2.60–2.70) | 2.71× (2.68–2.73) | 3.07× (3.03–3.11) | 3.24× (3.21–3.27) | 3.25× (3.22–3.29) | 1.40× (1.36–1.43) | 1.54× (1.52–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.064 s | 124 | 54.9 | 1.37× (1.27–1.48) | 2.87× (2.65–3.11) | 2.64× (2.35–2.98) | 3.38× (3.00–3.80) | 3.18× (2.88–3.50) | 5.10× (4.73–5.51) | 5.13× (4.75–5.54) | 2.20× (2.03–2.39) | 2.42× (2.25–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.051 s | 156 | 69.3 | 1.50× (1.45–1.55) | 2.62× (2.42–2.84) | 2.72× (2.45–3.01) | 3.12× (2.96–3.30) | 3.40× (3.26–3.54) | 6.64× (6.41–6.87) | 6.67× (6.46–6.89) | 2.86× (2.77–2.95) | 3.15× (3.01–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.113 s | 85 | 44.3 | 1.65× (1.64–1.66) | 3.28× (3.25–3.31) | 2.88× (2.84–2.91) | 2.99× (2.96–3.02) | 3.41× (3.34–3.48) | 3.99× (3.94–4.04) | 4.16× (4.13–4.19) | 1.73× (1.70–1.75) | 1.98× (1.96–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.069 s | 139 | 49.8 | 1.50× (1.47–1.53) | 3.03× (2.94–3.12) | 2.89× (2.76–3.03) | 3.98× (3.71–4.27) | 3.46× (3.31–3.62) | 6.56× (6.45–6.68) | 6.85× (6.73–6.97) | 2.84× (2.81–2.87) | 3.26× (3.20–3.33) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 173 | 66.9 | 1.64× (1.58–1.71) | 2.73× (2.66–2.81) | 2.91× (2.71–3.11) | 3.62× (3.51–3.72) | 3.89× (3.10–4.88) | 8.10× (7.94–8.26) | 8.45× (8.31–8.59) | 3.51× (3.42–3.59) | 4.03× (3.95–4.10) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 957 | 4.5 | 0.72× (0.71–0.73) | 3.94× (3.89–3.99) | 4.93× (4.85–5.00) | 3.57× (3.54–3.61) | 7.90× (7.77–8.03) | 2.63× (2.60–2.66) | 2.66× (2.63–2.69) | 1.12× (1.10–1.13) | 1.98× (1.95–2.01) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 735 | 6.0 | 0.48× (0.47–0.48) | 2.28× (2.25–2.32) | 4.70× (4.50–4.90) | 2.76× (2.73–2.80) | 5.98× (5.86–6.10) | 2.02× (1.99–2.06) | 2.05× (2.02–2.08) | 0.86× (0.84–0.88) | 1.52× (1.50–1.54) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.014 s | 717 | 6.0 | 0.47× (0.46–0.48) | 2.24× (2.20–2.29) | 4.47× (4.38–4.56) | 2.71× (2.66–2.76) | 5.99× (5.73–6.26) | 1.98× (1.94–2.02) | 2.00× (1.96–2.04) | 0.84× (0.82–0.86) | 1.49× (1.46–1.52) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 0.053 s | 292 | 13.0 | 2.19× (2.13–2.26) | 4.50× (4.37–4.63) | 4.93× (4.81–5.05) | 5.19× (5.07–5.30) | 5.32× (5.23–5.41) | 5.08× (4.95–5.22) | 4.91× (4.85–4.97) | 1.81× (1.76–1.86) | 2.03× (1.98–2.07) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 0.037 s | 419 | 17.2 | 1.79× (1.46–2.19) | 3.67× (3.38–3.98) | 4.46× (4.30–4.63) | 4.85× (4.52–5.20) | 4.67× (4.48–4.88) | 7.05× (6.75–7.37) | 6.81× (6.54–7.10) | 2.51× (2.41–2.62) | 2.82× (2.67–2.97) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 0.035 s | 453 | 27.5 | 1.62× (1.50–1.76) | 2.77× (2.58–2.99) | 3.68× (3.44–3.93) | 4.07× (3.71–4.46) | 4.25× (3.98–4.54) | 7.73× (7.25–8.24) | 7.46× (7.07–7.89) | 2.75× (2.60–2.92) | 3.08× (2.90–3.28) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.37× (3.30–3.45) | 7.76× (7.48–8.05) | 7.98× (7.84–8.12) | 9.04× (8.89–9.20) | 7.90× (7.79–8.02) | 8.21× (8.13–8.30) | 7.84× (7.72–7.97) | 2.56× (2.47–2.66) | 2.71× (2.66–2.75) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.32× (3.21–3.42) | 7.34× (7.15–7.54) | 7.90× (7.56–8.24) | 8.96× (8.69–9.24) | 7.47× (7.32–7.62) | 7.45× (7.34–7.55) | 7.11× (6.97–7.25) | 2.32× (2.24–2.40) | 2.45× (2.41–2.50) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.40× (3.28–3.52) | 5.82× (5.51–6.16) | 6.66× (6.17–7.19) | 6.83× (6.55–7.13) | 5.97× (5.63–6.33) | 4.64× (4.52–4.76) | 4.43× (4.31–4.56) | 1.45× (1.38–1.52) | 1.53× (1.49–1.57) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.65× (0.64–0.66) | 3.12× (3.06–3.18) | 4.23× (4.16–4.29) | 3.57× (3.51–3.64) | 6.11× (5.96–6.27) | 2.66× (2.61–2.72) | 2.66× (2.61–2.72) | 1.07× (1.03–1.10) | 1.76× (1.72–1.79) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.51× (0.50–0.52) | 2.40× (2.34–2.45) | 4.42× (4.32–4.52) | 2.90× (2.84–2.97) | 4.91× (4.78–5.05) | 2.13× (2.09–2.18) | 2.13× (2.09–2.18) | 0.86× (0.82–0.90) | 1.41× (1.38–1.44) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.50× (0.49–0.51) | 2.68× (2.62–2.74) | 4.49× (4.38–4.60) | 2.93× (2.88–2.99) | 4.98× (4.86–5.10) | 2.16× (2.12–2.20) | 2.16× (2.11–2.20) | 0.86× (0.83–0.90) | 1.42× (1.39–1.45) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.83× (2.78–2.87) | 3.09× (3.05–3.12) | 3.71× (3.67–3.75) | 4.24× (4.19–4.29) | 4.72× (4.68–4.76) | 2.88× (2.84–2.92) | 2.36× (2.34–2.39) | 2.26× (2.21–2.32) | 2.89× (2.87–2.91) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.31–2.39) | 2.57× (2.48–2.67) | 3.46× (3.36–3.56) | 3.38× (3.30–3.46) | 3.70× (3.61–3.79) | 2.18× (2.12–2.23) | 1.79× (1.74–1.83) | 1.71× (1.67–1.75) | 2.19× (2.13–2.24) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.07–2.20) | 1.75× (1.69–1.81) | 2.31× (2.26–2.35) | 2.09× (2.03–2.16) | 2.19× (2.15–2.23) | 1.10× (1.08–1.12) | 0.90× (0.89–0.92) | 0.87× (0.85–0.88) | 1.11× (1.08–1.13) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.52) | 2.80× (2.77–2.84) | 2.56× (2.52–2.60) | 2.68× (2.66–2.70) | 3.03× (2.99–3.08) | 3.20× (3.17–3.23) | 3.22× (3.19–3.25) | 1.39× (1.36–1.43) | 1.48× (1.47–1.49) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.40–1.42) | 2.79× (2.61–2.99) | 2.51× (2.26–2.78) | 3.28× (3.05–3.52) | 2.88× (2.71–3.05) | 2.86× (2.84–2.89) | 2.88× (2.84–2.91) | 1.24× (1.21–1.28) | 1.32× (1.31–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.72× (1.67–1.77) | 2.98× (2.64–3.36) | 2.54× (2.19–2.95) | 3.17× (3.05–3.30) | 3.14× (3.01–3.29) | 2.28× (2.24–2.32) | 2.29× (2.25–2.34) | 0.99× (0.96–1.02) | 1.05× (1.03–1.08) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.64× (1.63–1.65) | 3.22× (3.20–3.25) | 2.80× (2.77–2.83) | 2.96× (2.93–2.99) | 3.37× (3.30–3.44) | 3.94× (3.90–3.99) | 4.11× (4.08–4.14) | 1.71× (1.69–1.74) | 1.93× (1.91–1.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.51–1.54) | 3.02× (2.99–3.05) | 2.69× (2.59–2.80) | 3.75× (3.48–4.04) | 3.14× (2.98–3.31) | 3.50× (3.46–3.54) | 3.65× (3.63–3.67) | 1.52× (1.50–1.54) | 1.72× (1.71–1.72) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.74–1.86) | 2.97× (2.86–3.08) | 2.55× (2.39–2.74) | 3.35× (3.17–3.54) | 3.57× (2.78–4.58) | 2.58× (2.51–2.65) | 2.69× (2.63–2.75) | 1.12× (1.09–1.16) | 1.26× (1.23–1.30) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.76× (0.75–0.77) | 2.82× (2.79–2.84) | 3.91× (3.89–3.94) | 3.21× (3.17–3.24) | 6.92× (6.81–7.02) | 2.40× (2.38–2.42) | 2.43× (2.40–2.45) | 1.10× (1.09–1.11) | 1.54× (1.52–1.56) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.53× (0.53–0.54) | 2.05× (2.03–2.07) | 3.82× (3.74–3.91) | 2.49× (2.46–2.52) | 5.14× (5.05–5.23) | 1.80× (1.78–1.83) | 1.82× (1.80–1.85) | 0.83× (0.81–0.84) | 1.15× (1.13–1.18) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.51× (0.50–0.52) | 2.26× (2.22–2.31) | 3.78× (3.70–3.86) | 2.50× (2.46–2.55) | 5.29× (5.06–5.53) | 1.81× (1.78–1.85) | 1.83× (1.80–1.87) | 0.83× (0.81–0.85) | 1.16× (1.14–1.18) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 2.15× (2.09–2.22) | 4.28× (4.17–4.40) | 4.71× (4.59–4.83) | 5.06× (4.95–5.17) | 5.19× (5.10–5.28) | 4.96× (4.83–5.08) | 4.79× (4.73–4.85) | 1.79× (1.74–1.83) | 1.91× (1.89–1.94) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 1.75× (1.66–1.84) | 3.46× (3.35–3.57) | 3.97× (3.82–4.13) | 4.47× (4.37–4.58) | 4.08× (4.02–4.15) | 3.74× (3.65–3.82) | 3.61× (3.56–3.66) | 1.35× (1.31–1.39) | 1.44× (1.42–1.47) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 1.73× (1.64–1.83) | 2.87× (2.72–3.03) | 3.44× (3.19–3.71) | 3.63× (3.35–3.93) | 3.39× (3.20–3.59) | 2.34× (2.21–2.48) | 2.26× (2.14–2.38) | 0.84× (0.80–0.89) | 0.90× (0.86–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.33× (0.31–0.34) | 0.97× (0.97–0.98) | 0.79× (0.78–0.79) | 11.01× (10.99–11.03) | 0.26× (0.26–0.26) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.35) | 0.44× (0.37–0.52) | 0.71× (0.69–0.73) | 0.60× (0.58–0.61) | 5.64× (5.48–5.81) | 0.13× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 80 MB | 0.38× (0.36–0.40) | 0.57× (0.52–0.62) | 0.68× (0.64–0.72) | 0.59× (0.55–0.63) | 3.90× (3.70–4.12) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.16) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.85× (4.83–4.86) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.68) | 0.58× (0.58–0.59) | 2.23× (2.22–2.25) | 0.88× (0.87–0.88) | 10.55× (10.49–10.61) | 0.86× (0.85–0.86) | 0.91× (0.89–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.70–0.73) | 0.71× (0.64–0.78) | 1.68× (1.63–1.73) | 0.84× (0.82–0.87) | 6.09× (5.90–6.29) | 0.49× (0.48–0.51) | 0.52× (0.50–0.54) | 0.56× (0.54–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.72) | 0.73× (0.67–0.79) | 1.24× (1.21–1.26) | 0.77× (0.75–0.80) | 3.65× (3.56–3.75) | 0.29× (0.28–0.29) | 0.30× (0.29–0.31) | 0.32× (0.32–0.33) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.32) | 0.35× (0.35–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.38× (0.35–0.41) | 0.89× (0.86–0.91) | 0.71× (0.68–0.74) | 3.06× (2.98–3.14) | 0.19× (0.18–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.62–0.66) | 0.46× (0.44–0.47) | 0.87× (0.85–0.89) | 0.82× (0.80–0.84) | 2.51× (2.45–2.57) | 0.15× (0.15–0.15) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.16–5.19) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.47× (0.45–0.49) | 0.38× (0.36–0.40) | 0.85× (0.81–0.89) | 0.73× (0.70–0.76) | 2.90× (2.78–3.02) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.58–0.61) | 0.47× (0.44–0.50) | 0.79× (0.78–0.81) | 0.80× (0.78–0.82) | 2.28× (2.25–2.30) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.27× (0.26–0.29) | 1.28× (1.27–1.28) | 0.91× (0.91–0.92) | 6.41× (6.38–6.43) | 0.42× (0.41–0.42) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.85–1.86) | 0.89× (0.89–0.90) | 6.16× (6.15–6.17) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.88–0.89) | 6.16× (6.14–6.17) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.72× (0.72–0.73) | 7.02× (6.99–7.06) | 0.42× (0.42–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 35 MB | 0.49× (0.48–0.50) | 0.44× (0.41–0.48) | 1.10× (1.07–1.13) | 0.74× (0.71–0.76) | 3.63× (3.56–3.70) | 0.22× (0.22–0.22) | 0.24× (0.23–0.24) | 0.36× (0.35–0.36) | 0.17× (0.17–0.17) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 55 MB | 0.50× (0.49–0.52) | 0.45× (0.41–0.49) | 0.91× (0.89–0.94) | 0.74× (0.70–0.77) | 2.37× (2.31–2.43) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 552 | 1.82 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 952 | 2.03 | 1.10× (1.09–1.12) | 85% | 1.04× (1.01–1.08) | 1.08× (1.05–1.12) |
| 4: all 4 CPUs, sharing SMT siblings | 1,135 | 3.22 | 1.77× (1.73–1.81) | 51% | 1.33× (1.27–1.39) | 1.78× (1.75–1.81) |

**Best:** mibz2 at 4 threads (1,135 MB/s); lbzip2 at 4 threads (201 MB/s); pbz2 at 4 threads (324 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 0.99, lbzip2 1t 0.07, lbzip2 2t 0.24, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.35, pbz2 4t 0.48. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 11%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.53 | 0.02 | 0.08 | 0.185 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.4% |
| MTF + RLE2 | 1.58 | 18.1% |
| T-vector build | 1.54 | 17.7% |
| walk (the one each build uses) | 4.40 | 50.5% |
| of which: segment assembly | 0.20 | 2.3% |
| RLE1 | 0.19 | 2.2% |
| CRC | 0.26 | 3.0% |
| **total** | 8.71 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.393 | 1.066 | (in its total) | 2.71× (2.70–2.72) |  |
| walk | 1.101 | 2.085 | (in its total) | 1.90× (1.89–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.048 | 0.050 | (in its total) | 1.03× (1.01–1.06) |  |
| inverse BWT, total | 1.543 | 3.201 | 1.907 | 2.08× (2.07–2.09) | 1.24× (1.23–1.25) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 55m19s ± 6m45s |
| 4 threads | 27m08s ± 3m54s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m12s ± 2m44s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 19m12s ± 2m44s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.52 ns a byte of output at 4 threads (CPU, summed over them), 1.57 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,330,866 | 15,643,704 | \`384f5e00bda88381…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3695.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

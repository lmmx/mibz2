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

The latest record: [`f5327e2`](<https://github.com/lmmx/mibz2/commit/f5327e29fb4b70f4c20a51bf503980a6465b1b97>) (2026-12-03).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/47003827275>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.300 s | 698 | 5.7 | 2.99× (2.89–3.10) | 7.50× (7.33–7.68) | 7.82× (7.62–8.03) | 8.91× (8.63–9.20) | 7.90× (7.65–8.15) | 8.20× (7.96–8.44) | 7.73× (7.51–7.96) | 2.35× (2.28–2.41) | 2.72× (2.63–2.82) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.174 s | 1,206 | 6.3 | 3.02× (2.85–3.21) | 6.63× (6.25–7.03) | 8.04× (7.62–8.49) | 8.10× (7.56–8.69) | 7.21× (6.76–7.69) | 13.86× (12.99–14.80) | 13.08× (12.18–14.05) | 3.97× (3.72–4.24) | 4.60× (4.30–4.93) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.148 s | 1,414 | 10.2 | 3.10× (2.92–3.29) | 4.77× (4.47–5.08) | 6.22× (5.79–6.68) | 5.78× (5.42–6.17) | 5.82× (5.44–6.22) | 16.55× (15.55–17.62) | 15.62× (14.69–16.61) | 4.74× (4.48–5.02) | 5.49× (5.17–5.84) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,482 | 3.0 | 0.65× (0.63–0.66) | 4.01× (3.63–4.44) | 5.36× (5.25–5.47) | 4.22× (4.10–4.35) | 7.44× (7.27–7.60) | 3.18× (3.09–3.26) | 3.18× (3.10–3.26) | 1.13× (1.10–1.15) | 2.35× (2.18–2.52) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,274 | 3.6 | 0.51× (0.50–0.52) | 3.17× (3.04–3.31) | 6.18× (5.53–6.91) | 3.61× (3.54–3.69) | 6.33× (5.97–6.71) | 2.71× (2.65–2.76) | 2.71× (2.66–2.75) | 0.96× (0.95–0.97) | 2.00× (1.87–2.14) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,220 | 3.7 | 0.47× (0.42–0.52) | 2.91× (2.63–3.22) | 5.33× (4.84–5.89) | 3.29× (2.96–3.64) | 5.80× (5.23–6.43) | 2.47× (2.23–2.74) | 2.47× (2.23–2.74) | 0.88× (0.80–0.97) | 1.83× (1.61–2.08) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.018 s | 1,123 | 3.9 | 3.26× (3.21–3.31) | 4.11× (4.04–4.18) | 4.86× (4.63–5.11) | 5.21× (5.14–5.28) | 6.27× (5.92–6.63) | 3.47× (3.40–3.53) | 3.06× (3.02–3.10) | 2.45× (2.41–2.48) | 3.52× (3.46–3.57) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.013 s | 1,485 | 5.4 | 2.18× (1.87–2.54) | 2.86× (2.42–3.39) | 4.21× (3.60–4.91) | 3.73× (3.17–4.37) | 5.76× (4.84–6.87) | 4.08× (3.51–4.75) | 3.60× (3.09–4.20) | 2.88× (2.46–3.38) | 4.14× (3.57–4.80) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.016 s | 1,206 | 10.9 | 1.80× (1.66–1.95) | 1.98× (1.83–2.14) | 3.25× (2.95–3.56) | 2.31× (2.10–2.55) | 4.58× (4.26–4.92) | 3.69× (3.44–3.96) | 3.26× (3.05–3.48) | 2.60× (2.43–2.79) | 3.74× (3.48–4.02) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.083 s | 97 | 42.0 | 1.43× (1.41–1.45) | 3.24× (3.20–3.28) | 2.97× (2.90–3.05) | 2.99× (2.87–3.13) | 3.23× (3.17–3.29) | 3.59× (3.56–3.62) | 3.57× (3.53–3.61) | 1.48× (1.46–1.50) | 1.60× (1.57–1.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.052 s | 154 | 48.6 | 1.38× (1.32–1.44) | 2.94× (2.87–3.01) | 2.75× (2.71–2.79) | 3.41× (3.36–3.46) | 3.28× (3.24–3.32) | 5.71× (5.63–5.80) | 5.69× (5.60–5.77) | 2.36× (2.32–2.40) | 2.54× (2.49–2.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.040 s | 198 | 63.1 | 1.40× (1.36–1.44) | 2.69× (2.58–2.81) | 2.65× (2.54–2.76) | 3.14× (3.00–3.28) | 3.47× (3.38–3.56) | 7.28× (7.11–7.45) | 7.24× (7.05–7.44) | 3.00× (2.93–3.08) | 3.24× (3.16–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.087 s | 110 | 36.7 | 1.60× (1.48–1.73) | 3.88× (3.82–3.95) | 3.16× (3.10–3.22) | 3.22× (3.14–3.31) | 3.66× (3.59–3.73) | 4.58× (4.51–4.65) | 4.89× (4.80–4.98) | 1.76× (1.73–1.78) | 1.95× (1.85–2.05) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.054 s | 178 | 42.5 | 1.44× (1.38–1.49) | 3.47× (3.37–3.57) | 2.98× (2.79–3.18) | 3.98× (3.91–4.06) | 3.54× (3.46–3.63) | 7.38× (7.21–7.55) | 7.88× (7.70–8.06) | 2.83× (2.77–2.89) | 3.14× (2.98–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.044 s | 216 | 58.7 | 1.51× (1.47–1.55) | 2.88× (2.79–2.97) | 2.81× (2.74–2.89) | 3.66× (3.55–3.76) | 3.50× (3.42–3.59) | 8.90× (8.64–9.17) | 9.51× (9.25–9.77) | 3.42× (3.32–3.52) | 3.78× (3.62–3.95) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,184 | 4.0 | 0.74× (0.73–0.75) | 3.63× (3.56–3.71) | 5.17× (4.69–5.69) | 3.87× (3.74–4.00) | 8.57× (8.46–8.70) | 2.83× (2.78–2.88) | 2.85× (2.79–2.91) | 1.19× (1.16–1.21) | 2.53× (2.33–2.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 930 | 5.2 | 0.50× (0.48–0.52) | 2.81× (2.70–2.92) | 5.02× (4.53–5.57) | 2.98× (2.86–3.10) | 6.57× (6.25–6.92) | 2.19× (2.10–2.27) | 2.20× (2.13–2.29) | 0.92× (0.88–0.96) | 1.96× (1.78–2.15) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 885 | 5.3 | 0.47× (0.44–0.51) | 2.68× (2.50–2.87) | 4.56× (4.25–4.88) | 2.82× (2.63–3.03) | 6.28× (5.83–6.76) | 2.08× (1.93–2.23) | 2.09× (1.95–2.25) | 0.87× (0.81–0.94) | 1.86× (1.64–2.11) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.039 s | 407 | 10.2 | 2.24× (2.20–2.29) | 5.23× (5.05–5.42) | 5.68× (5.56–5.81) | 5.95× (5.71–6.20) | 6.19× (5.98–6.42) | 6.00× (5.90–6.10) | 5.70× (5.59–5.80) | 1.97× (1.92–2.04) | 2.35× (2.32–2.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.031 s | 517 | 14.5 | 1.65× (1.52–1.80) | 3.62× (3.46–3.79) | 4.50× (4.25–4.76) | 4.78× (4.43–5.16) | 4.88× (4.67–5.11) | 7.58× (7.20–7.99) | 7.20× (6.85–7.57) | 2.50× (2.38–2.62) | 2.97× (2.84–3.11) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.028 s | 569 | 23.7 | 1.53× (1.45–1.62) | 2.62× (2.48–2.77) | 3.55× (3.37–3.74) | 3.76× (3.60–3.92) | 4.18× (4.00–4.38) | 8.19× (7.84–8.56) | 7.78× (7.45–8.13) | 2.70× (2.55–2.85) | 3.21× (3.09–3.33) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 2.98× (2.88–3.08) | 7.44× (7.27–7.62) | 7.76× (7.57–7.96) | 8.86× (8.58–9.15) | 7.86× (7.61–8.11) | 8.15× (7.92–8.39) | 7.69× (7.47–7.92) | 2.34× (2.27–2.41) | 2.69× (2.61–2.78) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.81× (2.68–2.95) | 6.89× (6.60–7.21) | 7.39× (7.10–7.69) | 8.47× (8.14–8.80) | 7.18× (6.88–7.48) | 7.36× (7.04–7.70) | 6.94× (6.59–7.31) | 2.11× (2.02–2.20) | 2.43× (2.33–2.54) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 2.89× (2.73–3.06) | 5.15× (4.86–5.46) | 5.67× (5.32–6.04) | 6.26× (5.90–6.64) | 5.50× (5.16–5.85) | 4.61× (4.34–4.89) | 4.35× (4.11–4.60) | 1.32× (1.25–1.40) | 1.52× (1.43–1.62) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.67–0.71) | 3.56× (3.27–3.89) | 4.45× (4.33–4.58) | 3.87× (3.75–3.99) | 6.74× (6.59–6.89) | 2.94× (2.86–3.02) | 2.94× (2.86–3.02) | 1.12× (1.09–1.14) | 2.09× (2.01–2.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.54–0.56) | 2.72× (2.67–2.78) | 4.99× (4.47–5.58) | 3.22× (3.16–3.28) | 5.56× (5.26–5.88) | 2.43× (2.37–2.48) | 2.43× (2.38–2.48) | 0.92× (0.91–0.93) | 1.72× (1.67–1.77) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.49× (0.44–0.55) | 2.72× (2.45–3.03) | 4.47× (4.02–4.97) | 3.01× (2.71–3.34) | 5.20× (4.69–5.77) | 2.28× (2.05–2.52) | 2.28× (2.05–2.53) | 0.86× (0.79–0.95) | 1.61× (1.45–1.80) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.06× (3.01–3.10) | 3.58× (3.53–3.64) | 4.35× (4.12–4.60) | 4.83× (4.77–4.90) | 5.80× (5.48–6.14) | 3.24× (3.18–3.31) | 2.87× (2.84–2.90) | 2.31× (2.28–2.35) | 3.18× (3.13–3.24) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.32–2.40) | 2.85× (2.76–2.94) | 3.30× (3.20–3.40) | 3.71× (3.58–3.85) | 4.32× (4.01–4.64) | 2.31× (2.24–2.38) | 2.04× (2.00–2.09) | 1.64× (1.61–1.68) | 2.26× (2.19–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.04× (1.95–2.13) | 1.86× (1.76–1.97) | 2.26× (2.08–2.44) | 2.26× (2.16–2.36) | 2.43× (2.33–2.54) | 1.17× (1.11–1.23) | 1.03× (0.98–1.09) | 0.83× (0.79–0.87) | 1.15× (1.09–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.42× (1.40–1.44) | 3.14× (3.12–3.17) | 2.87× (2.81–2.93) | 2.95× (2.83–3.08) | 3.19× (3.12–3.26) | 3.54× (3.51–3.57) | 3.52× (3.48–3.56) | 1.47× (1.45–1.49) | 1.52× (1.50–1.54) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.33× (1.29–1.36) | 2.84× (2.77–2.90) | 2.44× (2.40–2.48) | 3.22× (3.17–3.27) | 2.83× (2.78–2.87) | 3.07× (3.02–3.13) | 3.06× (3.01–3.11) | 1.28× (1.25–1.30) | 1.32× (1.29–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.48× (1.45–1.52) | 2.72× (2.68–2.76) | 2.23× (2.19–2.26) | 3.02× (2.90–3.13) | 2.81× (2.76–2.85) | 2.36× (2.31–2.40) | 2.35× (2.29–2.40) | 0.98× (0.96–1.00) | 1.01× (0.99–1.03) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.47–1.72) | 3.79× (3.72–3.86) | 3.08× (3.02–3.14) | 3.18× (3.10–3.27) | 3.61× (3.54–3.68) | 4.51× (4.44–4.57) | 4.81× (4.73–4.90) | 1.74× (1.72–1.77) | 1.88× (1.80–1.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.41× (1.38–1.43) | 3.44× (3.33–3.54) | 2.77× (2.59–2.97) | 3.74× (3.69–3.80) | 3.13× (3.09–3.18) | 3.91× (3.85–3.98) | 4.18× (4.09–4.27) | 1.51× (1.49–1.53) | 1.63× (1.56–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.61× (1.56–1.67) | 3.13× (3.08–3.19) | 2.36× (2.31–2.41) | 3.34× (3.27–3.41) | 3.03× (2.99–3.08) | 2.85× (2.80–2.91) | 3.05× (2.99–3.10) | 1.10× (1.08–1.12) | 1.19× (1.15–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.78–0.80) | 2.96× (2.90–3.03) | 4.14× (3.72–4.60) | 3.38× (3.27–3.49) | 7.29× (7.20–7.38) | 2.52× (2.48–2.57) | 2.53× (2.49–2.58) | 1.15× (1.13–1.18) | 1.86× (1.66–2.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.53–0.59) | 2.19× (2.11–2.27) | 3.94× (3.51–4.43) | 2.61× (2.53–2.69) | 5.50× (5.26–5.74) | 1.91× (1.85–1.97) | 1.92× (1.87–1.97) | 0.87× (0.84–0.90) | 1.41× (1.24–1.60) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.51× (0.47–0.55) | 2.27× (2.10–2.46) | 3.63× (3.35–3.95) | 2.55× (2.36–2.75) | 5.40× (4.99–5.85) | 1.87× (1.73–2.02) | 1.88× (1.74–2.03) | 0.85× (0.79–0.92) | 1.38× (1.18–1.62) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.19× (2.15–2.24) | 4.91× (4.75–5.07) | 5.38× (5.25–5.50) | 5.75× (5.51–6.00) | 5.99× (5.77–6.22) | 5.79× (5.70–5.89) | 5.50× (5.40–5.61) | 1.94× (1.88–1.99) | 2.13× (2.09–2.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.64× (1.61–1.67) | 3.52× (3.43–3.61) | 3.93× (3.86–4.00) | 4.57× (4.39–4.77) | 4.17× (4.09–4.24) | 4.04× (3.93–4.16) | 3.84× (3.74–3.95) | 1.35× (1.31–1.40) | 1.49× (1.45–1.52) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.63× (1.59–1.67) | 2.69× (2.63–2.74) | 2.97× (2.92–3.02) | 3.35× (3.27–3.43) | 3.15× (3.08–3.21) | 2.48× (2.41–2.55) | 2.35× (2.29–2.42) | 0.83× (0.80–0.85) | 0.91× (0.89–0.93) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.31–0.32) | 0.35× (0.34–0.36) | 1.01× (1.01–1.01) | 0.81× (0.80–0.83) | 11.41× (11.39–11.43) | 0.28× (0.28–0.28) | 0.29× (0.29–0.29) | 0.44× (0.43–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.49× (0.40–0.59) | 0.71× (0.68–0.73) | 0.59× (0.57–0.61) | 5.63× (5.47–5.79) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.36× (0.35–0.38) | 0.54× (0.45–0.66) | 0.65× (0.62–0.67) | 0.56× (0.54–0.59) | 3.74× (3.58–3.90) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.18× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.29–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.23) | 0.87× (0.86–0.88) | 10.51× (10.48–10.54) | 0.87× (0.86–0.87) | 0.89× (0.88–0.90) | 0.98× (0.98–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.66× (0.64–0.68) | 0.64× (0.59–0.70) | 1.58× (1.54–1.62) | 0.80× (0.78–0.82) | 5.71× (5.55–5.86) | 0.47× (0.46–0.48) | 0.48× (0.47–0.49) | 0.53× (0.51–0.55) | 0.26× (0.25–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 40 MB | 0.66× (0.62–0.71) | 0.70× (0.65–0.75) | 1.18× (1.12–1.24) | 0.74× (0.69–0.78) | 3.44× (3.27–3.61) | 0.27× (0.26–0.29) | 0.28× (0.27–0.29) | 0.31× (0.29–0.32) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.32–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.12–5.15) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.51–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.50) | 0.39× (0.37–0.41) | 0.88× (0.85–0.91) | 0.70× (0.67–0.73) | 3.04× (2.96–3.13) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.30× (0.30–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.65× (0.64–0.66) | 0.46× (0.45–0.47) | 0.88× (0.87–0.90) | 0.83× (0.82–0.85) | 2.58× (2.53–2.62) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.83× (0.82–0.83) | 5.17× (5.16–5.18) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.51× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.50) | 0.37× (0.34–0.40) | 0.83× (0.80–0.86) | 0.73× (0.70–0.75) | 2.87× (2.77–2.98) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.28× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 56 MB | 0.59× (0.57–0.61) | 0.46× (0.43–0.49) | 0.78× (0.77–0.79) | 0.80× (0.77–0.83) | 2.26× (2.23–2.29) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.27) | 1.28× (1.28–1.28) | 0.92× (0.91–0.93) | 6.41× (6.39–6.42) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.90–0.90) | 6.17× (6.15–6.19) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.85) | 0.90× (0.89–0.90) | 6.14× (6.13–6.15) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.74) | 7.03× (7.00–7.06) | 0.42× (0.42–0.43) | 0.45× (0.44–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.49) | 0.48× (0.43–0.53) | 1.09× (1.07–1.12) | 0.75× (0.73–0.77) | 3.57× (3.49–3.66) | 0.22× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.50) | 0.44× (0.41–0.48) | 0.89× (0.86–0.91) | 0.75× (0.73–0.77) | 2.28× (2.22–2.34) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 698 | 1.44 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,206 | 1.59 | 1.11× (1.05–1.17) | 85% | 1.03× (1.01–1.05) | 1.05× (1.01–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,414 | 2.56 | 1.77× (1.67–1.87) | 50% | 1.22× (1.20–1.25) | 1.72× (1.65–1.78) |

**Best:** mibz2 at 4 threads (1,414 MB/s); lbzip2 at 4 threads (294 MB/s); pbz2 at 4 threads (451 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.82, mibz2 4t 1.06, lbzip2 1t 0.08, lbzip2 2t 0.29, lbzip2 4t 0.43, pbz2 1t 0.00, pbz2 2t 0.46, pbz2 4t 0.57. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 13%, lbzip2 2t 4%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 5%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.41 | 0.01 | 0.07 | 0.148 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3977 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 39.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.65 | 9.9% |
| MTF + RLE2 | 1.43 | 21.7% |
| T-vector build | 1.29 | 19.5% |
| walk (the one each build uses) | 2.86 | 43.4% |
| of which: segment assembly | 0.12 | 1.8% |
| RLE1 | 0.08 | 1.2% |
| CRC | 0.25 | 3.8% |
| **total** | 6.58 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.327 | 0.774 | (in its total) | 2.36× (2.29–2.42) |  |
| walk | 0.709 | 1.724 | (in its total) | 2.44× (2.36–2.52) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.033 | 0.035 | (in its total) | 1.02× (0.95–1.10) |  |
| inverse BWT, total | 1.068 | 2.532 | 1.441 | 2.37× (2.30–2.45) | 1.34× (1.31–1.37) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 44m19s ± 5m31s |
| 4 threads | 21m59s ± 3m21s |
| 4 threads, the sample's overlap gap as a fixed cost | 15m14s ± 2m22s |
| the scanner alone (its serial part) | 5m58s ± 19.7s |
| the workers alone, over 4 | 15m14s ± 2m22s |

At 4 threads the workers bound it. Per byte: the scanner 3.5 ns a byte of bz2, the workers 2.00 ns a byte of output at 4 threads (CPU, summed over them), 1.26 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 3976.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

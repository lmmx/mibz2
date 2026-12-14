# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3385/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`0e5fb4d`](<https://github.com/lmmx/mibz2/commit/0e5fb4d948780a96394e804b0ffba792c6ca1cad>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49400154866>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.295 s | 710 | 6.3 | 3.05× (2.94–3.17) | 7.59× (7.23–7.98) | 7.80× (7.50–8.12) | 8.92× (8.58–9.28) | 7.96× (7.62–8.32) | 8.18× (7.87–8.51) | 7.78× (7.51–8.06) | 2.34× (2.25–2.43) | 2.68× (2.57–2.80) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.172 s | 1,219 | 7.0 | 3.19× (3.04–3.35) | 6.78× (6.61–6.95) | 8.42× (8.06–8.80) | 8.36× (8.08–8.65) | 7.38× (7.16–7.60) | 14.19× (13.67–14.72) | 13.50× (13.04–13.96) | 4.05× (3.91–4.21) | 4.65× (4.50–4.81) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.149 s | 1,405 | 11.1 | 3.21× (3.04–3.38) | 4.68× (4.36–5.02) | 6.42× (5.87–7.01) | 5.72× (5.35–6.13) | 5.84× (5.55–6.16) | 16.26× (15.34–17.24) | 15.47× (14.63–16.36) | 4.65× (4.40–4.91) | 5.33× (5.03–5.65) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,527 | 3.3 | 0.64× (0.62–0.65) | 3.93× (3.74–4.12) | 5.32× (5.12–5.54) | 4.33× (3.99–4.70) | 7.38× (7.15–7.61) | 3.13× (3.04–3.23) | 3.13× (3.03–3.24) | 1.14× (1.10–1.17) | 2.32× (2.24–2.40) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,266 | 4.0 | 0.52× (0.49–0.55) | 3.14× (2.95–3.33) | 5.84× (5.46–6.24) | 3.58× (3.51–3.66) | 6.16× (6.03–6.29) | 2.66× (2.62–2.71) | 2.66× (2.60–2.72) | 0.96× (0.94–0.99) | 1.97× (1.93–2.01) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,231 | 4.0 | 0.49× (0.48–0.50) | 3.12× (2.93–3.31) | 5.67× (5.44–5.91) | 3.46× (3.37–3.54) | 6.10× (5.91–6.29) | 2.58× (2.52–2.64) | 2.58× (2.52–2.64) | 0.93× (0.90–0.97) | 1.91× (1.86–1.95) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,136 | 4.3 | 3.25× (3.15–3.34) | 4.19× (3.92–4.49) | 4.88× (4.63–5.15) | 5.26× (4.94–5.61) | 6.21× (5.96–6.47) | 3.51× (3.43–3.59) | 2.90× (2.84–2.96) | 2.42× (2.37–2.48) | 3.54× (3.41–3.68) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.013 s | 1,457 | 6.1 | 2.42× (2.24–2.62) | 3.18× (2.94–3.44) | 4.83× (4.54–5.14) | 4.06× (3.70–4.45) | 6.04× (5.81–6.28) | 4.54× (4.30–4.80) | 3.76× (3.57–3.95) | 3.14× (2.98–3.30) | 4.59× (4.36–4.83) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.016 s | 1,199 | 12.1 | 1.85× (1.70–2.01) | 1.92× (1.78–2.08) | 3.02× (2.78–3.27) | 2.15× (1.99–2.32) | 4.70× (4.13–5.36) | 3.71× (3.40–4.06) | 3.07× (2.84–3.33) | 2.57× (2.36–2.78) | 3.75× (3.39–4.15) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.080 s | 100 | 44.9 | 1.43× (1.32–1.55) | 3.20× (2.99–3.43) | 2.91× (2.69–3.15) | 2.85× (2.64–3.07) | 3.20× (2.97–3.44) | 3.68× (3.44–3.93) | 3.63× (3.40–3.88) | 1.50× (1.38–1.64) | 1.58× (1.48–1.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.050 s | 161 | 51.0 | 1.41× (1.32–1.51) | 3.05× (2.91–3.20) | 2.83× (2.64–3.04) | 3.55× (3.36–3.75) | 3.46× (3.23–3.72) | 5.99× (5.65–6.36) | 5.92× (5.66–6.20) | 2.45× (2.31–2.59) | 2.58× (2.47–2.70) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.040 s | 201 | 67.0 | 1.47× (1.43–1.51) | 2.77× (2.69–2.84) | 2.76× (2.63–2.89) | 3.22× (3.10–3.35) | 3.57× (3.44–3.71) | 7.59× (7.30–7.88) | 7.50× (7.26–7.75) | 3.10× (2.95–3.26) | 3.27× (3.16–3.38) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.084 s | 114 | 39.6 | 1.60× (1.58–1.62) | 4.05× (3.91–4.19) | 3.29× (3.24–3.34) | 3.40× (3.10–3.72) | 3.77× (3.62–3.93) | 4.70× (4.63–4.76) | 5.03× (4.93–5.14) | 1.78× (1.74–1.82) | 1.93× (1.91–1.96) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.053 s | 181 | 46.5 | 1.48× (1.39–1.58) | 3.63× (3.33–3.96) | 3.06× (2.92–3.21) | 4.13× (3.91–4.36) | 3.63× (3.51–3.76) | 7.44× (7.23–7.66) | 7.98× (7.72–8.24) | 2.82× (2.75–2.88) | 3.06× (2.96–3.17) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.044 s | 220 | 60.7 | 1.58× (1.51–1.65) | 2.88× (2.81–2.95) | 2.77× (2.68–2.86) | 3.70× (3.54–3.86) | 3.44× (3.34–3.54) | 8.98× (8.74–9.23) | 9.63× (9.39–9.87) | 3.40× (3.30–3.51) | 3.70× (3.60–3.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,212 | 4.4 | 0.74× (0.73–0.76) | 3.73× (3.65–3.80) | 5.13× (5.03–5.23) | 3.78× (3.68–3.89) | 8.60× (8.45–8.75) | 2.80× (2.74–2.87) | 2.83× (2.76–2.90) | 1.17× (1.15–1.19) | 2.49× (2.44–2.55) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 943 | 5.8 | 0.49× (0.47–0.51) | 2.89× (2.80–2.99) | 4.96× (4.80–5.12) | 2.92× (2.84–3.01) | 6.58× (6.40–6.77) | 2.17× (2.10–2.25) | 2.19× (2.12–2.26) | 0.91× (0.88–0.94) | 1.93× (1.87–1.99) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 926 | 5.7 | 0.49× (0.48–0.50) | 2.85× (2.80–2.90) | 4.87× (4.78–4.96) | 3.10× (2.88–3.32) | 6.81× (6.21–7.47) | 2.14× (2.09–2.19) | 2.15× (2.10–2.20) | 0.89× (0.87–0.91) | 1.90× (1.87–1.93) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.038 s | 413 | 11.2 | 2.15× (1.94–2.39) | 4.81× (4.30–5.38) | 5.26× (4.72–5.86) | 5.56× (4.98–6.20) | 5.73× (5.11–6.42) | 5.63× (5.06–6.27) | 5.45× (4.89–6.07) | 1.88× (1.70–2.08) | 2.17× (1.96–2.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.033 s | 479 | 16.7 | 1.48× (1.29–1.68) | 3.32× (2.90–3.81) | 3.96× (3.50–4.49) | 4.23× (3.67–4.87) | 4.30× (3.80–4.87) | 6.52× (5.83–7.29) | 6.30× (5.55–7.16) | 2.17× (1.93–2.45) | 2.51× (2.22–2.85) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.028 s | 559 | 26.8 | 1.50× (1.46–1.54) | 2.66× (2.49–2.85) | 4.16× (3.38–5.12) | 3.97× (3.53–4.45) | 4.19× (4.03–4.37) | 7.91× (7.68–8.14) | 7.65× (7.32–7.99) | 2.64× (2.54–2.74) | 3.05× (2.92–3.18) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.04× (2.92–3.16) | 7.54× (7.18–7.92) | 7.75× (7.45–8.06) | 8.87× (8.53–9.23) | 7.92× (7.58–8.28) | 8.14× (7.83–8.46) | 7.74× (7.48–8.02) | 2.33× (2.24–2.42) | 2.66× (2.55–2.77) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.91× (2.79–3.03) | 6.90× (6.78–7.03) | 7.46× (7.25–7.69) | 8.51× (8.33–8.69) | 7.17× (7.02–7.32) | 7.37× (7.19–7.56) | 7.01× (6.86–7.17) | 2.11× (2.06–2.16) | 2.41× (2.36–2.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.02× (2.86–3.20) | 5.12× (4.73–5.53) | 6.00× (5.42–6.64) | 6.28× (5.80–6.79) | 5.59× (5.25–5.94) | 4.58× (4.31–4.88) | 4.36× (4.11–4.63) | 1.31× (1.24–1.39) | 1.50× (1.41–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.67–0.70) | 3.40× (3.29–3.50) | 4.36× (4.24–4.49) | 3.96× (3.66–4.29) | 6.67× (6.45–6.89) | 2.90× (2.81–2.99) | 2.90× (2.80–3.00) | 1.12× (1.09–1.15) | 2.05× (1.99–2.11) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.53–0.59) | 2.68× (2.61–2.75) | 4.87× (4.60–5.17) | 3.21× (3.13–3.29) | 5.41× (5.30–5.52) | 2.39× (2.35–2.42) | 2.38× (2.34–2.43) | 0.92× (0.90–0.95) | 1.68× (1.65–1.72) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.83× (2.76–2.89) | 4.70× (4.59–4.81) | 3.16× (3.08–3.24) | 5.45× (5.28–5.63) | 2.37× (2.31–2.42) | 2.37× (2.31–2.42) | 0.92× (0.89–0.95) | 1.67× (1.63–1.71) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.06× (2.96–3.17) | 3.58× (3.36–3.81) | 4.29× (4.05–4.53) | 4.89× (4.59–5.21) | 5.76× (5.53–6.00) | 3.30× (3.21–3.39) | 2.73× (2.69–2.78) | 2.30× (2.25–2.35) | 3.09× (3.02–3.16) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.40× (2.18–2.65) | 2.70× (2.60–2.81) | 3.36× (3.16–3.56) | 3.69× (3.38–4.04) | 4.10× (3.98–4.22) | 2.33× (2.21–2.44) | 1.93× (1.85–2.01) | 1.62× (1.56–1.69) | 2.18× (2.09–2.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.97× (1.84–2.11) | 1.76× (1.65–1.89) | 2.10× (1.96–2.25) | 2.06× (1.91–2.22) | 2.41× (2.13–2.72) | 1.15× (1.06–1.24) | 0.95× (0.88–1.02) | 0.80× (0.74–0.86) | 1.07× (0.99–1.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.42× (1.32–1.54) | 3.11× (2.90–3.32) | 2.80× (2.60–3.00) | 2.81× (2.61–3.03) | 3.15× (2.94–3.39) | 3.62× (3.39–3.87) | 3.59× (3.36–3.83) | 1.49× (1.37–1.62) | 1.51× (1.40–1.63) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.32–1.51) | 2.96× (2.90–3.02) | 2.59× (2.47–2.72) | 3.36× (3.27–3.44) | 3.05× (2.84–3.28) | 3.28× (3.17–3.39) | 3.24× (3.16–3.33) | 1.35× (1.30–1.40) | 1.37× (1.34–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.56× (1.49–1.63) | 2.87× (2.78–2.96) | 2.36× (2.30–2.43) | 3.14× (3.05–3.22) | 2.95× (2.84–3.07) | 2.50× (2.42–2.58) | 2.47× (2.41–2.54) | 1.03× (0.99–1.07) | 1.04× (1.01–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.57–1.61) | 3.95× (3.82–4.08) | 3.17× (3.13–3.21) | 3.35× (3.06–3.67) | 3.72× (3.56–3.88) | 4.62× (4.56–4.69) | 4.95× (4.85–5.06) | 1.76× (1.73–1.80) | 1.87× (1.85–1.89) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.45–1.50) | 3.60× (3.35–3.87) | 2.77× (2.67–2.88) | 3.84× (3.68–4.01) | 3.20× (3.11–3.29) | 3.95× (3.86–4.04) | 4.22× (4.10–4.35) | 1.50× (1.47–1.54) | 1.60× (1.56–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.76× (1.66–1.86) | 3.21× (3.12–3.31) | 2.42× (2.34–2.50) | 3.47× (3.37–3.58) | 3.10× (3.04–3.16) | 2.98× (2.92–3.04) | 3.19× (3.11–3.27) | 1.14× (1.11–1.16) | 1.20× (1.18–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.77–0.79) | 2.98× (2.92–3.03) | 3.91× (3.82–4.00) | 3.31× (3.23–3.39) | 7.31× (7.21–7.41) | 2.50× (2.45–2.55) | 2.52× (2.47–2.56) | 1.14× (1.12–1.16) | 1.73× (1.70–1.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.53–0.57) | 2.16× (2.09–2.23) | 3.73× (3.65–3.82) | 2.55× (2.48–2.62) | 5.46× (5.32–5.61) | 1.88× (1.82–1.94) | 1.89× (1.83–1.96) | 0.86× (0.83–0.88) | 1.30× (1.26–1.34) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.34× (2.29–2.38) | 3.79× (3.68–3.90) | 2.79× (2.59–3.01) | 5.85× (5.34–6.41) | 1.92× (1.87–1.96) | 1.93× (1.89–1.98) | 0.87× (0.85–0.89) | 1.33× (1.29–1.36) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.10× (1.91–2.32) | 4.54× (4.07–5.06) | 4.95× (4.48–5.47) | 5.37× (4.83–5.96) | 5.53× (4.95–6.18) | 5.44× (4.90–6.03) | 5.26× (4.74–5.84) | 1.84× (1.67–2.03) | 2.01× (1.82–2.21) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.55× (1.41–1.70) | 3.31× (2.95–3.71) | 3.62× (3.28–4.01) | 4.13× (3.72–4.58) | 3.87× (3.48–4.32) | 3.69× (3.29–4.13) | 3.57× (3.16–4.03) | 1.25× (1.11–1.40) | 1.36× (1.22–1.53) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.63× (1.57–1.69) | 2.73× (2.60–2.88) | 3.53× (2.76–4.51) | 3.55× (3.03–4.16) | 3.17× (2.99–3.35) | 2.39× (2.30–2.49) | 2.31× (2.21–2.43) | 0.81× (0.77–0.85) | 0.88× (0.85–0.92) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.35× (0.34–0.36) | 1.01× (1.01–1.01) | 0.82× (0.81–0.84) | 11.41× (11.39–11.43) | 0.28× (0.28–0.28) | 0.30× (0.30–0.30) | 0.44× (0.44–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.34) | 0.51× (0.42–0.60) | 0.69× (0.67–0.70) | 0.58× (0.57–0.60) | 5.49× (5.38–5.61) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.11× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 81 MB | 0.37× (0.35–0.38) | 0.50× (0.42–0.60) | 0.65× (0.62–0.69) | 0.58× (0.55–0.61) | 3.79× (3.62–3.96) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.92) | 4.80× (4.79–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.92) | 4.80× (4.79–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.89× (0.88–0.90) | 10.53× (10.50–10.57) | 0.87× (0.87–0.88) | 0.90× (0.90–0.91) | 0.98× (0.97–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.68× (0.67–0.70) | 0.65× (0.59–0.71) | 1.61× (1.57–1.66) | 0.81× (0.80–0.83) | 5.86× (5.70–6.02) | 0.48× (0.47–0.50) | 0.50× (0.49–0.51) | 0.54× (0.53–0.56) | 0.27× (0.26–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.64–0.71) | 0.75× (0.70–0.81) | 1.22× (1.18–1.26) | 0.75× (0.71–0.79) | 3.57× (3.42–3.72) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.15–1.16) | 0.73× (0.73–0.74) | 5.13× (5.12–5.14) | 0.33× (0.33–0.33) | 0.35× (0.35–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.50) | 0.40× (0.38–0.42) | 0.87× (0.85–0.89) | 0.70× (0.68–0.72) | 3.02× (2.93–3.10) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.30× (0.29–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.65× (0.64–0.67) | 0.46× (0.45–0.47) | 0.88× (0.87–0.90) | 0.83× (0.81–0.86) | 2.56× (2.52–2.61) | 0.16× (0.15–0.16) | 0.17× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.83× (0.83–0.83) | 5.16× (5.16–5.17) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.44–0.48) | 0.35× (0.32–0.39) | 0.81× (0.78–0.85) | 0.71× (0.68–0.73) | 2.80× (2.70–2.91) | 0.18× (0.17–0.18) | 0.19× (0.18–0.20) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.50) | 0.80× (0.79–0.80) | 0.80× (0.78–0.82) | 2.29× (2.27–2.32) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.46) | 0.27× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.92–0.92) | 6.40× (6.38–6.41) | 0.43× (0.42–0.43) | 0.45× (0.45–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.14–6.17) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.89× (0.88–0.89) | 6.13× (6.11–6.14) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.73× (0.72–0.74) | 7.02× (7.01–7.03) | 0.43× (0.43–0.43) | 0.46× (0.46–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.47–0.50) | 0.44× (0.42–0.46) | 1.09× (1.05–1.13) | 0.75× (0.71–0.79) | 3.62× (3.50–3.74) | 0.22× (0.22–0.23) | 0.24× (0.23–0.25) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 58 MB | 0.48× (0.48–0.49) | 0.47× (0.42–0.53) | 0.88× (0.86–0.90) | 0.72× (0.69–0.75) | 2.25× (2.21–2.30) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 710 | 1.42 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,219 | 1.59 | 1.10× (1.07–1.14) | 87% | 1.01× (0.97–1.05) | 1.06× (0.99–1.13) |
| 4: all 4 CPUs, sharing SMT siblings | 1,405 | 2.52 | 1.78× (1.66–1.90) | 50% | 1.21× (1.14–1.28) | 1.77× (1.57–1.99) |

**Best:** mibz2 at 4 threads (1,405 MB/s); lbzip2 at 4 threads (296 MB/s); pbz2 at 4 threads (425 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.81, mibz2 4t 1.01, lbzip2 1t 0.07, lbzip2 2t 0.32, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.45, pbz2 4t 0.54. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 14%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.41 | 0.01 | 0.07 | 0.149 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4416 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 38.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.70 | 9.9% |
| MTF + RLE2 | 1.50 | 21.1% |
| T-vector build | 1.39 | 19.6% |
| walk (the one each build uses) | 3.12 | 43.8% |
| of which: segment assembly | 0.13 | 1.8% |
| RLE1 | 0.09 | 1.2% |
| CRC | 0.27 | 3.7% |
| **total** | 7.12 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.307 | 0.716 | (in its total) | 2.34× (2.30–2.38) |  |
| walk | 0.650 | 1.593 | (in its total) | 2.45× (2.38–2.52) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.030 | 0.031 | (in its total) | 1.02× (0.96–1.09) |  |
| inverse BWT, total | 0.986 | 2.339 | 1.318 | 2.37× (2.31–2.43) | 1.33× (1.30–1.36) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 43m41s ± 5m32s |
| 4 threads | 22m02s ± 3m22s |
| 4 threads, the sample's overlap gap as a fixed cost | 15m06s ± 2m25s |
| the scanner alone (its serial part) | 5m40s ± 35.4s |
| the workers alone, over 4 | 15m06s ± 2m25s |

At 4 threads the workers bound it. Per byte: the scanner 3.3 ns a byte of bz2, the workers 1.98 ns a byte of output at 4 threads (CPU, summed over them), 1.25 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4416.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

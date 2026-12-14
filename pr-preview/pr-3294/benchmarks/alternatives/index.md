# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3294/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`e3ad9b5`](<https://github.com/lmmx/mibz2/commit/e3ad9b521aebc29ea934e345b46d80811fd543ce>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49261889492>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.374 s | 560 | 6.6 | 3.29× (3.27–3.31) | 7.51× (7.45–7.57) | 7.76× (7.71–7.82) | 8.87× (8.82–8.92) | 7.79× (7.72–7.86) | 8.15× (8.09–8.21) | 7.67× (7.60–7.74) | 2.42× (2.41–2.43) | 2.70× (2.67–2.73) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.220 s | 952 | 7.3 | 3.10× (2.84–3.38) | 6.40× (5.87–6.99) | 7.52× (6.91–8.18) | 7.72× (7.09–8.40) | 6.79× (6.27–7.36) | 13.15× (12.06–14.33) | 12.37× (11.33–13.51) | 3.91× (3.58–4.26) | 4.35× (4.00–4.74) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.182 s | 1,154 | 11.8 | 3.43× (3.38–3.48) | 5.07× (4.98–5.17) | 6.41× (6.25–6.57) | 6.18× (6.00–6.36) | 6.04× (5.92–6.16) | 16.85× (16.54–17.16) | 15.85× (15.53–16.17) | 5.00× (4.91–5.10) | 5.58× (5.48–5.68) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,316 | 3.1 | 0.68× (0.67–0.69) | 4.02× (3.96–4.08) | 5.36× (5.28–5.44) | 4.22× (4.15–4.29) | 7.22× (7.10–7.33) | 3.12× (3.07–3.17) | 3.12× (3.07–3.17) | 1.16× (1.13–1.20) | 2.19× (1.97–2.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,099 | 3.9 | 0.53× (0.52–0.54) | 2.81× (2.74–2.89) | 5.63× (5.49–5.78) | 3.53× (3.44–3.63) | 5.96× (5.78–6.15) | 2.61× (2.54–2.68) | 2.61× (2.54–2.68) | 0.97× (0.94–1.00) | 1.84× (1.69–1.99) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,090 | 3.8 | 0.52× (0.51–0.53) | 2.76× (2.69–2.83) | 5.52× (5.37–5.66) | 3.46× (3.37–3.56) | 5.92× (5.78–6.05) | 2.55× (2.49–2.62) | 2.55× (2.49–2.62) | 0.95× (0.92–0.98) | 1.80× (1.60–2.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 834 | 4.8 | 3.06× (3.04–3.08) | 3.48× (3.47–3.49) | 4.35× (4.34–4.36) | 4.65× (4.63–4.66) | 5.11× (5.08–5.15) | 3.14× (3.12–3.16) | 2.57× (2.56–2.57) | 2.37× (2.35–2.39) | 3.46× (3.45–3.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,101 | 6.5 | 2.40× (2.10–2.75) | 2.98× (2.67–3.32) | 4.43× (3.91–5.02) | 3.70× (3.28–4.18) | 5.19× (4.92–5.47) | 4.14× (3.93–4.35) | 3.38× (3.20–3.56) | 3.12× (2.96–3.28) | 4.55× (4.32–4.80) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.020 s | 992 | 12.5 | 1.98× (1.89–2.08) | 2.02× (1.85–2.20) | 3.30× (3.15–3.45) | 2.18× (2.10–2.27) | 4.26× (4.08–4.44) | 3.75× (3.59–3.93) | 3.07× (2.93–3.21) | 2.83× (2.71–2.96) | 4.13× (3.96–4.32) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.102 s | 78 | 48.1 | 1.47× (1.42–1.53) | 2.83× (2.73–2.93) | 2.56× (2.48–2.64) | 2.66× (2.56–2.76) | 3.03× (2.93–3.13) | 3.18× (3.07–3.30) | 3.19× (3.07–3.31) | 1.32× (1.28–1.37) | 1.51× (1.44–1.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.062 s | 128 | 53.8 | 1.42× (1.34–1.50) | 2.75× (2.65–2.85) | 2.60× (2.50–2.70) | 3.34× (3.21–3.47) | 3.19× (3.06–3.32) | 5.26× (5.07–5.46) | 5.27× (5.06–5.47) | 2.19× (2.11–2.27) | 2.50× (2.38–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 164 | 69.0 | 1.51× (1.44–1.58) | 2.49× (2.38–2.60) | 2.58× (2.46–2.70) | 3.05× (2.93–3.17) | 3.33× (3.20–3.47) | 6.62× (6.35–6.90) | 6.63× (6.37–6.90) | 2.75× (2.64–2.87) | 3.15× (3.04–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 87 | 43.2 | 1.64× (1.62–1.66) | 3.30× (3.28–3.33) | 2.85× (2.84–2.87) | 2.99× (2.96–3.02) | 3.41× (3.30–3.53) | 3.98× (3.96–4.01) | 4.19× (4.15–4.22) | 1.63× (1.61–1.64) | 1.93× (1.91–1.96) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 145 | 49.3 | 1.52× (1.48–1.55) | 3.25× (2.97–3.57) | 2.80× (2.76–2.85) | 3.85× (3.77–3.92) | 3.41× (3.34–3.48) | 6.58× (6.46–6.70) | 6.92× (6.80–7.04) | 2.69× (2.66–2.72) | 3.19× (3.14–3.24) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 174 | 67.0 | 1.65× (1.62–1.68) | 2.71× (2.57–2.86) | 2.67× (2.56–2.79) | 3.63× (3.45–3.82) | 3.38× (3.32–3.44) | 7.99× (7.89–8.10) | 8.41× (8.30–8.51) | 3.26× (3.22–3.31) | 3.88× (3.82–3.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,047 | 4.2 | 0.78× (0.78–0.79) | 4.30× (4.26–4.34) | 5.39× (5.33–5.44) | 3.87× (3.84–3.91) | 8.41× (8.24–8.60) | 2.88× (2.76–3.02) | 2.87× (2.84–2.91) | 1.20× (1.18–1.22) | 2.16× (2.14–2.18) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 797 | 5.6 | 0.51× (0.51–0.52) | 2.46× (2.42–2.50) | 4.94× (4.86–5.03) | 2.96× (2.91–3.01) | 6.33× (6.19–6.47) | 2.19× (2.09–2.30) | 2.18× (2.14–2.23) | 0.91× (0.89–0.94) | 1.64× (1.61–1.67) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 803 | 5.4 | 0.53× (0.52–0.53) | 2.49× (2.45–2.53) | 4.99× (4.91–5.07) | 3.01× (2.97–3.05) | 6.57× (6.10–7.08) | 2.21× (2.12–2.31) | 2.20× (2.17–2.24) | 0.92× (0.90–0.94) | 1.66× (1.63–1.68) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 320 | 12.0 | 2.27× (2.24–2.29) | 4.52× (4.46–4.58) | 5.10× (5.06–5.14) | 5.43× (5.39–5.47) | 5.60× (5.51–5.69) | 5.36× (5.31–5.41) | 5.20× (5.16–5.24) | 1.85× (1.84–1.87) | 2.24× (2.22–2.26) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.039 s | 403 | 17.3 | 1.67× (1.58–1.78) | 3.28× (3.13–3.44) | 4.08× (3.83–4.34) | 4.59× (4.17–5.05) | 4.42× (4.25–4.60) | 6.69× (6.42–6.96) | 6.49× (6.24–6.75) | 2.31× (2.23–2.40) | 2.80× (2.69–2.91) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.035 s | 460 | 26.9 | 1.67× (1.59–1.76) | 2.60× (2.50–2.70) | 3.57× (3.43–3.72) | 3.74× (3.65–3.83) | 4.05× (3.91–4.20) | 7.64× (7.41–7.89) | 7.42× (7.20–7.65) | 2.64× (2.57–2.72) | 3.20× (3.10–3.29) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.28× (3.26–3.30) | 7.47× (7.41–7.53) | 7.72× (7.66–7.77) | 8.83× (8.78–8.89) | 7.76× (7.69–7.82) | 8.11× (8.05–8.17) | 7.63× (7.56–7.71) | 2.41× (2.40–2.43) | 2.67× (2.65–2.70) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.12× (3.10–3.14) | 7.01× (6.93–7.09) | 7.42× (7.32–7.52) | 8.54× (8.46–8.62) | 7.15× (7.09–7.21) | 7.35× (7.29–7.41) | 6.92× (6.85–6.98) | 2.19× (2.17–2.20) | 2.42× (2.40–2.44) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.27× (3.25–3.30) | 5.38× (5.29–5.47) | 6.06× (5.94–6.18) | 6.50× (6.39–6.61) | 5.69× (5.61–5.77) | 4.60× (4.54–4.66) | 4.33× (4.27–4.38) | 1.37× (1.35–1.39) | 1.51× (1.49–1.54) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.40× (3.36–3.43) | 4.54× (4.48–4.59) | 3.89× (3.84–3.95) | 6.59× (6.50–6.67) | 2.91× (2.87–2.94) | 2.91× (2.87–2.94) | 1.14× (1.12–1.17) | 1.90× (1.87–1.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.55–0.58) | 2.65× (2.59–2.71) | 4.84× (4.73–4.95) | 3.21× (3.13–3.28) | 5.32× (5.17–5.47) | 2.37× (2.32–2.43) | 2.37× (2.32–2.43) | 0.93× (0.91–0.96) | 1.55× (1.52–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.56) | 2.93× (2.85–3.00) | 4.79× (4.69–4.89) | 3.20× (3.13–3.28) | 5.36× (5.25–5.47) | 2.36× (2.31–2.42) | 2.37× (2.31–2.42) | 0.93× (0.91–0.95) | 1.54× (1.51–1.58) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.92× (2.90–2.94) | 3.19× (3.17–3.21) | 3.81× (3.79–3.83) | 4.40× (4.38–4.42) | 4.83× (4.80–4.87) | 2.99× (2.98–3.01) | 2.46× (2.45–2.47) | 2.28× (2.26–2.29) | 2.98× (2.95–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.33× (2.28–2.38) | 2.59× (2.49–2.68) | 3.41× (3.33–3.48) | 3.39× (3.32–3.46) | 3.69× (3.60–3.79) | 2.19× (2.14–2.24) | 1.80× (1.76–1.84) | 1.66× (1.63–1.70) | 2.18× (2.13–2.23) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.16× (2.04–2.28) | 1.85× (1.76–1.94) | 2.36× (2.24–2.50) | 2.15× (2.03–2.27) | 2.23× (2.11–2.36) | 1.14× (1.08–1.20) | 0.94× (0.89–0.99) | 0.87× (0.82–0.91) | 1.13× (1.07–1.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.46× (1.41–1.52) | 2.73× (2.64–2.83) | 2.50× (2.42–2.59) | 2.63× (2.54–2.73) | 2.99× (2.90–3.09) | 3.15× (3.03–3.27) | 3.15× (3.03–3.27) | 1.32× (1.27–1.36) | 1.45× (1.40–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.38× (1.34–1.43) | 2.61× (2.53–2.69) | 2.32× (2.25–2.40) | 3.13× (3.02–3.24) | 2.74× (2.66–2.83) | 2.82× (2.73–2.90) | 2.82× (2.74–2.91) | 1.18× (1.15–1.21) | 1.30× (1.26–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.67× (1.63–1.71) | 2.65× (2.55–2.76) | 2.28× (2.18–2.39) | 3.02× (2.96–3.08) | 2.92× (2.86–2.98) | 2.21× (2.17–2.25) | 2.21× (2.17–2.26) | 0.93× (0.91–0.95) | 1.02× (1.00–1.04) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.63× (1.61–1.65) | 3.21× (3.19–3.24) | 2.79× (2.78–2.81) | 2.96× (2.93–2.99) | 3.38× (3.27–3.49) | 3.93× (3.91–3.96) | 4.14× (4.10–4.17) | 1.62× (1.60–1.63) | 1.88× (1.86–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.49–1.52) | 2.98× (2.96–3.00) | 2.55× (2.53–2.58) | 3.55× (3.51–3.60) | 3.00× (2.96–3.03) | 3.44× (3.41–3.48) | 3.62× (3.59–3.65) | 1.41× (1.40–1.43) | 1.64× (1.62–1.67) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.80–1.83) | 2.90× (2.81–3.00) | 2.31× (2.25–2.37) | 3.32× (3.18–3.46) | 3.00× (2.95–3.05) | 2.54× (2.50–2.57) | 2.67× (2.64–2.69) | 1.04× (1.03–1.05) | 1.21× (1.19–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.81–0.82) | 2.95× (2.92–2.99) | 4.11× (4.07–4.14) | 3.43× (3.40–3.45) | 7.27× (7.12–7.42) | 2.59× (2.48–2.71) | 2.58× (2.56–2.61) | 1.17× (1.15–1.18) | 1.64× (1.63–1.65) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.55–0.58) | 2.16× (2.13–2.19) | 3.92× (3.86–3.98) | 2.64× (2.60–2.69) | 5.41× (5.29–5.53) | 1.94× (1.85–2.03) | 1.93× (1.90–1.97) | 0.87× (0.85–0.89) | 1.22× (1.21–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.45× (2.41–2.50) | 3.99× (3.87–4.11) | 2.74× (2.70–2.78) | 5.73× (5.35–6.14) | 2.00× (1.92–2.08) | 1.99× (1.96–2.02) | 0.90× (0.88–0.91) | 1.26× (1.24–1.29) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.22× (2.20–2.24) | 4.39× (4.34–4.43) | 4.88× (4.85–4.92) | 5.28× (5.24–5.32) | 5.44× (5.36–5.53) | 5.21× (5.16–5.26) | 5.06× (5.02–5.10) | 1.83× (1.81–1.84) | 2.02× (2.01–2.04) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.65× (1.62–1.68) | 3.20× (3.16–3.25) | 3.61× (3.54–3.67) | 4.23× (4.18–4.29) | 3.85× (3.79–3.90) | 3.59× (3.54–3.65) | 3.49× (3.44–3.54) | 1.26× (1.24–1.28) | 1.40× (1.37–1.42) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.77× (1.71–1.83) | 2.70× (2.63–2.77) | 3.16× (3.08–3.25) | 3.35× (3.26–3.45) | 3.18× (3.12–3.24) | 2.31× (2.25–2.36) | 2.24× (2.19–2.29) | 0.81× (0.79–0.82) | 0.90× (0.88–0.92) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.31–0.32) | 0.34× (0.33–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.83) | 11.40× (11.38–11.41) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.34× (0.33–0.35) | 0.43× (0.38–0.50) | 0.70× (0.67–0.72) | 0.59× (0.57–0.61) | 5.56× (5.36–5.76) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.11× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.35–0.38) | 0.48× (0.43–0.53) | 0.65× (0.63–0.68) | 0.58× (0.55–0.60) | 3.80× (3.67–3.94) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.21× (0.20–0.21) | 0.92× (0.92–0.93) | 0.92× (0.91–0.92) | 4.85× (4.83–4.88) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.02–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.94) | 0.92× (0.92–0.92) | 4.81× (4.81–4.82) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.87× (0.87–0.88) | 10.53× (10.50–10.57) | 0.86× (0.85–0.87) | 0.90× (0.89–0.91) | 0.97× (0.96–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.66–0.71) | 0.69× (0.63–0.76) | 1.63× (1.58–1.68) | 0.82× (0.79–0.84) | 5.91× (5.72–6.11) | 0.48× (0.47–0.50) | 0.50× (0.48–0.52) | 0.54× (0.52–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.64–0.71) | 0.74× (0.69–0.80) | 1.20× (1.15–1.26) | 0.74× (0.70–0.79) | 3.55× (3.36–3.74) | 0.28× (0.26–0.29) | 0.29× (0.28–0.31) | 0.31× (0.30–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.13× (5.12–5.15) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.51) | 0.38× (0.35–0.41) | 0.89× (0.86–0.93) | 0.71× (0.69–0.73) | 3.08× (2.96–3.19) | 0.19× (0.19–0.20) | 0.20× (0.19–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.64–0.66) | 0.46× (0.45–0.46) | 0.87× (0.86–0.87) | 0.81× (0.80–0.83) | 2.52× (2.50–2.54) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.25× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.19× (5.17–5.21) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.45–0.48) | 0.35× (0.33–0.38) | 0.82× (0.80–0.84) | 0.70× (0.67–0.72) | 2.81× (2.75–2.88) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.60–0.61) | 0.49× (0.46–0.51) | 0.79× (0.79–0.80) | 0.81× (0.79–0.84) | 2.29× (2.27–2.30) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.26× (0.25–0.28) | 1.28× (1.27–1.28) | 0.91× (0.91–0.92) | 6.39× (6.38–6.40) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.16) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.89× (0.89–0.90) | 6.14× (6.11–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.49× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.73× (0.73–0.74) | 7.05× (7.02–7.08) | 0.43× (0.43–0.43) | 0.45× (0.44–0.46) | 0.68× (0.67–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 36 MB | 0.48× (0.46–0.49) | 0.44× (0.41–0.46) | 1.07× (1.04–1.09) | 0.74× (0.72–0.76) | 3.56× (3.47–3.65) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.47–0.50) | 0.44× (0.40–0.48) | 0.88× (0.85–0.92) | 0.73× (0.71–0.75) | 2.27× (2.21–2.34) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 560 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 952 | 1.98 | 1.10× (1.09–1.11) | 81% | 1.04× (1.02–1.05) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,154 | 3.20 | 1.76× (1.74–1.79) | 52% | 1.27× (1.25–1.30) | 1.76× (1.73–1.79) |

**Best:** mibz2 at 4 threads (1,154 MB/s); lbzip2 at 4 threads (227 MB/s); pbz2 at 4 threads (338 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 0.99, lbzip2 1t 0.07, lbzip2 2t 0.20, lbzip2 4t 0.35, pbz2 1t 0.00, pbz2 2t 0.39, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 12%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.52 | 0.02 | 0.08 | 0.182 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 51.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.46 | 17.8% |
| T-vector build | 1.50 | 18.2% |
| walk (the one each build uses) | 4.19 | 50.9% |
| of which: segment assembly | 0.15 | 1.9% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.23 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.397 | 1.060 | (in its total) | 2.66× (2.64–2.69) |  |
| walk | 1.028 | 2.039 | (in its total) | 1.98× (1.95–2.00) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.040 | 0.040 | (in its total) | 1.03× (0.99–1.07) |  |
| inverse BWT, total | 1.464 | 3.142 | 1.874 | 2.14× (2.11–2.16) | 1.28× (1.26–1.29) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m34s ± 6m41s |
| 4 threads | 26m24s ± 3m44s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m55s ± 2m41s |
| the scanner alone (its serial part) | 6m59s ± 26.3s |
| the workers alone, over 4 | 18m55s ± 2m41s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.48 ns a byte of output at 4 threads (CPU, summed over them), 1.56 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.6 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

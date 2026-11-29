# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1519/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`be846bf`](<https://github.com/lmmx/mibz2/commit/be846bf7b0786c9a1a1f27de933e74aebe06891c>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46208150444>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.376 s | 557 | 4.7 | 3.23× (3.21–3.24) | 7.40× (7.37–7.43) | 7.69× (7.63–7.75) | 8.71× (8.68–8.75) | 7.63× (7.61–7.66) | 8.00× (7.99–8.01) | 7.55× (7.52–7.58) | 2.40× (2.39–2.41) | 2.68× (2.66–2.69) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.216 s | 970 | 5.1 | 3.36× (3.25–3.48) | 6.72× (6.54–6.91) | 7.81× (7.59–8.04) | 8.22× (7.93–8.52) | 7.17× (7.00–7.34) | 13.93× (13.59–14.29) | 13.15× (12.83–13.48) | 4.18× (4.08–4.28) | 4.66× (4.55–4.79) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.175 s | 1,201 | 8.0 | 3.31× (3.20–3.44) | 4.93× (4.82–5.03) | 6.05× (5.92–6.18) | 5.96× (5.88–6.05) | 5.92× (5.77–6.08) | 17.16× (16.93–17.38) | 16.19× (15.98–16.41) | 5.15× (5.08–5.21) | 5.74× (5.67–5.81) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,238 | 2.3 | 0.64× (0.63–0.65) | 3.79× (3.75–3.84) | 5.06× (5.00–5.13) | 3.95× (3.91–4.00) | 6.76× (6.69–6.83) | 2.94× (2.91–2.98) | 2.94× (2.90–2.97) | 1.07× (1.05–1.09) | 2.07× (1.89–2.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,055 | 2.8 | 0.50× (0.49–0.51) | 2.68× (2.63–2.73) | 5.38× (5.28–5.48) | 3.35× (3.29–3.42) | 5.64× (5.52–5.76) | 2.49× (2.45–2.53) | 2.49× (2.44–2.53) | 0.90× (0.89–0.92) | 1.75× (1.59–1.93) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,039 | 2.8 | 0.51× (0.49–0.52) | 2.66× (2.61–2.71) | 5.32× (5.22–5.42) | 3.32× (3.26–3.38) | 5.66× (5.53–5.79) | 2.46× (2.42–2.51) | 2.46× (2.41–2.51) | 0.89× (0.87–0.92) | 1.73× (1.58–1.89) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 838 | 3.3 | 3.06× (3.03–3.08) | 3.47× (3.45–3.50) | 4.39× (4.23–4.55) | 4.64× (4.60–4.67) | 5.06× (5.00–5.12) | 3.14× (3.11–3.17) | 2.57× (2.55–2.59) | 2.36× (2.34–2.37) | 3.46× (3.43–3.49) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,143 | 4.4 | 2.30× (2.17–2.43) | 3.16× (2.77–3.62) | 4.37× (4.04–4.71) | 3.64× (3.41–3.89) | 5.32× (5.02–5.63) | 4.26× (4.02–4.52) | 3.49× (3.27–3.72) | 3.20× (3.01–3.40) | 4.70× (4.42–4.99) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,080 | 8.4 | 2.04× (1.92–2.17) | 1.96× (1.77–2.16) | 3.11× (2.92–3.31) | 2.38× (2.18–2.60) | 4.45× (4.19–4.74) | 3.98× (3.75–4.22) | 3.26× (3.07–3.45) | 2.99× (2.82–3.16) | 4.39× (4.13–4.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 33.4 | 1.48× (1.42–1.54) | 2.84× (2.72–2.97) | 2.58× (2.48–2.69) | 2.70× (2.60–2.80) | 3.02× (2.90–3.13) | 3.21× (3.09–3.33) | 3.21× (3.09–3.33) | 1.33× (1.28–1.39) | 1.50× (1.43–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 132 | 36.9 | 1.44× (1.41–1.46) | 2.78× (2.66–2.91) | 2.66× (2.58–2.74) | 3.47× (3.39–3.56) | 3.22× (3.15–3.29) | 5.42× (5.31–5.53) | 5.41× (5.29–5.54) | 2.25× (2.21–2.29) | 2.53× (2.46–2.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.050 s | 161 | 47.8 | 1.55× (1.49–1.61) | 2.35× (2.29–2.42) | 2.38× (2.29–2.47) | 3.00× (2.91–3.09) | 3.29× (3.22–3.35) | 6.64× (6.54–6.75) | 6.64× (6.54–6.74) | 2.76× (2.72–2.79) | 3.10× (3.02–3.17) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.111 s | 86 | 30.5 | 1.61× (1.58–1.65) | 3.28× (3.19–3.38) | 2.85× (2.77–2.92) | 3.00× (2.92–3.09) | 3.39× (3.24–3.55) | 3.94× (3.86–4.01) | 4.14× (4.06–4.22) | 1.62× (1.57–1.68) | 1.91× (1.87–1.95) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.067 s | 144 | 33.9 | 1.53× (1.38–1.70) | 3.07× (2.85–3.31) | 2.72× (2.58–2.88) | 3.76× (3.60–3.93) | 3.29× (3.13–3.44) | 6.43× (6.13–6.74) | 6.76× (6.45–7.08) | 2.65× (2.51–2.81) | 3.12× (2.97–3.28) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 175 | 46.0 | 1.64× (1.58–1.71) | 2.54× (2.46–2.63) | 2.54× (2.44–2.65) | 3.48× (3.34–3.62) | 3.24× (3.14–3.35) | 7.92× (7.72–8.13) | 8.33× (8.10–8.57) | 3.27× (3.17–3.38) | 3.85× (3.74–3.95) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,010 | 3.0 | 0.74× (0.73–0.75) | 4.10× (4.05–4.15) | 5.16× (5.10–5.23) | 3.65× (3.61–3.69) | 7.88× (7.76–7.99) | 2.70× (2.67–2.73) | 2.90× (2.61–3.22) | 1.11× (1.10–1.13) | 2.06× (2.04–2.08) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 784 | 4.0 | 0.50× (0.50–0.51) | 2.43× (2.41–2.46) | 4.89× (4.84–4.95) | 2.90× (2.86–2.94) | 6.24× (6.15–6.33) | 2.13× (2.10–2.15) | 2.28× (2.05–2.54) | 0.88× (0.86–0.89) | 1.62× (1.60–1.64) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 766 | 4.0 | 0.50× (0.49–0.50) | 2.35× (2.31–2.40) | 4.72× (4.62–4.82) | 2.81× (2.75–2.87) | 6.01× (5.90–6.11) | 2.05× (2.01–2.09) | 2.20× (1.98–2.45) | 0.84× (0.82–0.86) | 1.56× (1.53–1.60) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 0.051 s | 299 | 9.0 | 2.06× (1.97–2.16) | 4.27× (4.05–4.50) | 4.63× (4.40–4.87) | 5.02× (4.76–5.30) | 5.10× (4.86–5.35) | 4.91× (4.67–5.16) | 4.77× (4.54–5.02) | 1.69× (1.60–1.78) | 1.93× (1.83–2.03) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 0.036 s | 423 | 11.8 | 1.58× (1.52–1.63) | 3.38× (3.23–3.54) | 4.07× (3.85–4.30) | 4.63× (4.44–4.83) | 4.60× (4.31–4.91) | 7.01× (6.73–7.30) | 6.81× (6.55–7.08) | 2.41× (2.33–2.50) | 2.75× (2.65–2.86) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 0.033 s | 473 | 18.6 | 1.65× (1.58–1.72) | 2.69× (2.48–2.92) | 3.30× (3.19–3.42) | 3.84× (3.71–3.96) | 4.14× (4.01–4.27) | 7.97× (7.74–8.22) | 7.75× (7.55–7.96) | 2.74× (2.67–2.82) | 3.13× (3.05–3.22) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.22× (3.20–3.23) | 7.36× (7.32–7.39) | 7.64× (7.58–7.70) | 8.68× (8.65–8.71) | 7.60× (7.58–7.63) | 7.97× (7.95–7.98) | 7.52× (7.49–7.55) | 2.39× (2.38–2.40) | 2.66× (2.65–2.67) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.09× (3.05–3.12) | 6.97× (6.88–7.05) | 7.27× (7.19–7.35) | 8.50× (8.41–8.58) | 7.14× (7.06–7.21) | 7.36× (7.32–7.40) | 6.95× (6.89–7.01) | 2.21× (2.20–2.23) | 2.46× (2.44–2.47) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.14× (3.08–3.19) | 5.24× (5.16–5.31) | 5.61× (5.48–5.74) | 6.33× (6.22–6.44) | 5.50× (5.39–5.61) | 4.67× (4.58–4.76) | 4.41× (4.33–4.49) | 1.40× (1.37–1.43) | 1.56× (1.53–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.21× (3.17–3.25) | 4.30× (4.23–4.38) | 3.67× (3.63–3.71) | 6.21× (6.14–6.27) | 2.76× (2.72–2.79) | 2.75× (2.72–2.79) | 1.06× (1.04–1.08) | 1.80× (1.78–1.82) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.53× (0.51–0.56) | 2.51× (2.40–2.63) | 4.50× (4.30–4.71) | 3.02× (2.89–3.16) | 5.01× (4.79–5.24) | 2.25× (2.15–2.35) | 2.25× (2.15–2.35) | 0.87× (0.83–0.91) | 1.47× (1.41–1.53) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.53× (0.52–0.54) | 2.80× (2.75–2.85) | 4.59× (4.51–4.68) | 3.10× (3.05–3.15) | 5.17× (5.06–5.29) | 2.30× (2.26–2.35) | 2.30× (2.26–2.34) | 0.89× (0.87–0.91) | 1.50× (1.48–1.53) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.92× (2.90–2.94) | 3.18× (3.16–3.20) | 3.88× (3.70–4.07) | 4.39× (4.36–4.42) | 4.79× (4.75–4.84) | 3.00× (2.98–3.02) | 2.47× (2.45–2.48) | 2.27× (2.26–2.28) | 2.97× (2.95–2.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.32–2.46) | 2.61× (2.54–2.68) | 3.48× (3.39–3.56) | 3.51× (3.41–3.60) | 3.82× (3.71–3.93) | 2.27× (2.21–2.34) | 1.87× (1.81–1.92) | 1.72× (1.68–1.76) | 2.25× (2.19–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.17× (2.10–2.25) | 1.84× (1.75–1.92) | 2.40× (2.33–2.47) | 2.22× (2.10–2.34) | 2.31× (2.21–2.40) | 1.19× (1.15–1.23) | 0.98× (0.94–1.01) | 0.90× (0.87–0.93) | 1.18× (1.14–1.22) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.42–1.54) | 2.75× (2.65–2.86) | 2.51× (2.42–2.61) | 2.67× (2.57–2.77) | 2.98× (2.87–3.10) | 3.17× (3.06–3.29) | 3.17× (3.05–3.29) | 1.33× (1.28–1.38) | 1.46× (1.41–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.40–1.43) | 2.66× (2.63–2.70) | 2.36× (2.34–2.39) | 3.22× (3.19–3.24) | 2.78× (2.74–2.82) | 2.90× (2.86–2.94) | 2.90× (2.85–2.94) | 1.21× (1.20–1.23) | 1.34× (1.32–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.62× (1.53–1.71) | 2.56× (2.50–2.62) | 2.17× (2.11–2.22) | 2.92× (2.84–3.00) | 2.82× (2.76–2.88) | 2.24× (2.19–2.29) | 2.23× (2.18–2.28) | 0.94× (0.92–0.96) | 1.03× (1.01–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.58–1.63) | 3.20× (3.11–3.29) | 2.77× (2.70–2.85) | 2.97× (2.89–3.06) | 3.35× (3.20–3.51) | 3.89× (3.82–3.97) | 4.09× (4.01–4.17) | 1.61× (1.56–1.67) | 1.85× (1.81–1.88) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.50–1.53) | 3.08× (2.91–3.25) | 2.58× (2.55–2.60) | 3.61× (3.57–3.65) | 3.02× (2.99–3.04) | 3.51× (3.48–3.54) | 3.69× (3.66–3.71) | 1.46× (1.42–1.49) | 1.67× (1.65–1.68) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.69–1.86) | 2.82× (2.76–2.89) | 2.23× (2.19–2.27) | 3.18× (3.12–3.24) | 2.95× (2.90–2.99) | 2.59× (2.56–2.63) | 2.73× (2.69–2.76) | 1.08× (1.05–1.10) | 1.23× (1.22–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.77–0.78) | 2.84× (2.81–2.87) | 3.91× (3.89–3.94) | 3.27× (3.24–3.30) | 6.89× (6.79–6.98) | 2.46× (2.43–2.48) | 2.65× (2.36–2.98) | 1.10× (1.09–1.11) | 1.58× (1.57–1.60) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.55–0.56) | 2.14× (2.12–2.17) | 3.76× (3.73–3.79) | 2.60× (2.56–2.63) | 5.35× (5.27–5.43) | 1.89× (1.87–1.91) | 2.04× (1.80–2.30) | 0.84× (0.83–0.86) | 1.22× (1.20–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.30× (2.26–2.33) | 3.71× (3.62–3.79) | 2.59× (2.54–2.64) | 5.26× (5.17–5.36) | 1.87× (1.84–1.91) | 2.02× (1.79–2.28) | 0.84× (0.82–0.85) | 1.21× (1.18–1.23) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 2.03× (1.94–2.12) | 4.04× (3.84–4.25) | 4.45× (4.24–4.67) | 4.90× (4.64–5.16) | 4.97× (4.75–5.21) | 4.78× (4.56–5.02) | 4.65× (4.43–4.89) | 1.67× (1.58–1.75) | 1.86× (1.76–1.95) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 1.66× (1.62–1.70) | 3.26× (3.17–3.35) | 3.63× (3.55–3.71) | 4.32× (4.19–4.44) | 4.00× (3.83–4.18) | 3.70× (3.60–3.81) | 3.60× (3.51–3.69) | 1.29× (1.26–1.32) | 1.44× (1.39–1.48) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 1.71× (1.64–1.79) | 2.69× (2.43–2.97) | 2.90× (2.79–3.01) | 3.23× (3.15–3.31) | 3.07× (2.98–3.17) | 2.35× (2.29–2.41) | 2.29× (2.24–2.34) | 0.82× (0.80–0.84) | 0.91× (0.89–0.93) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.33× (0.32–0.33) | 0.97× (0.97–0.97) | 0.78× (0.78–0.79) | 11.00× (10.98–11.01) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.37) | 0.50× (0.41–0.60) | 0.73× (0.70–0.75) | 0.61× (0.59–0.64) | 5.82× (5.64–6.01) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.36× (0.35–0.38) | 0.48× (0.42–0.56) | 0.64× (0.62–0.66) | 0.57× (0.54–0.59) | 3.75× (3.60–3.91) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.18× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.94× (1.94–1.95) | 0.92× (0.92–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.59× (0.58–0.59) | 2.25× (2.24–2.26) | 0.88× (0.87–0.89) | 10.59× (10.54–10.65) | 0.86× (0.86–0.87) | 0.90× (0.89–0.92) | 0.99× (0.98–0.99) | 0.49× (0.49–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.67× (0.64–0.70) | 0.66× (0.59–0.73) | 1.59× (1.52–1.66) | 0.80× (0.76–0.83) | 5.76× (5.51–6.02) | 0.47× (0.45–0.49) | 0.49× (0.47–0.51) | 0.53× (0.51–0.56) | 0.26× (0.25–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.63–0.71) | 0.72× (0.67–0.77) | 1.19× (1.13–1.26) | 0.74× (0.70–0.79) | 3.52× (3.33–3.72) | 0.28× (0.26–0.29) | 0.29× (0.27–0.30) | 0.31× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.73–0.74) | 5.15× (5.13–5.18) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.53× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.48–0.51) | 0.40× (0.38–0.43) | 0.90× (0.88–0.93) | 0.72× (0.68–0.76) | 3.13× (3.04–3.23) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.65× (0.62–0.67) | 0.46× (0.45–0.46) | 0.86× (0.85–0.88) | 0.81× (0.79–0.83) | 2.52× (2.48–2.56) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.25× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.18× (1.17–1.18) | 0.83× (0.83–0.84) | 5.20× (5.19–5.22) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.53× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.48× (0.47–0.50) | 0.38× (0.36–0.40) | 0.86× (0.84–0.88) | 0.74× (0.73–0.76) | 2.95× (2.88–3.02) | 0.18× (0.18–0.19) | 0.20× (0.19–0.20) | 0.30× (0.29–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.50× (0.47–0.53) | 0.80× (0.80–0.81) | 0.82× (0.79–0.85) | 2.31× (2.29–2.33) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.28× (0.27–0.29) | 1.28× (1.28–1.29) | 0.92× (0.91–0.93) | 6.43× (6.41–6.45) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.10–1.11) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.30) | 0.23× (0.23–0.24) | 1.86× (1.86–1.86) | 0.90× (0.89–0.90) | 6.17× (6.15–6.18) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.89) | 6.15× (6.13–6.17) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.43) | 1.53× (1.53–1.54) | 0.74× (0.73–0.74) | 7.08× (7.06–7.10) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.70× (0.69–0.70) | 0.34× (0.34–0.34) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 36 MB | 0.47× (0.45–0.49) | 0.41× (0.39–0.44) | 1.04× (1.00–1.08) | 0.72× (0.68–0.76) | 3.47× (3.34–3.61) | 0.21× (0.20–0.22) | 0.22× (0.21–0.23) | 0.34× (0.33–0.35) | 0.17× (0.16–0.17) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 56 MB | 0.50× (0.48–0.51) | 0.46× (0.44–0.48) | 0.90× (0.87–0.92) | 0.74× (0.71–0.78) | 2.31× (2.25–2.37) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 557 | 1.80 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 970 | 1.95 | 1.08× (1.08–1.09) | 87% | 1.02× (1.01–1.04) | 1.04× (1.03–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,201 | 3.07 | 1.71× (1.67–1.74) | 54% | 1.21× (1.18–1.25) | 1.66× (1.63–1.70) |

**Best:** mibz2 at 4 threads (1,201 MB/s); lbzip2 at 4 threads (244 MB/s); pbz2 at 4 threads (366 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.03, lbzip2 1t 0.07, lbzip2 2t 0.23, lbzip2 4t 0.33, pbz2 1t 0.00, pbz2 2t 0.43, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.50 | 0.02 | 0.07 | 0.175 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.0s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.56 | 9.6% |
| MTF + RLE2 | 1.04 | 17.9% |
| T-vector build | 1.04 | 17.8% |
| walk (the one each build uses) | 2.88 | 49.3% |
| of which: segment assembly | 0.10 | 1.7% |
| RLE1 | 0.13 | 2.3% |
| CRC | 0.18 | 3.1% |
| **total** | 5.83 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.059 | (in its total) | 2.68× (2.63–2.73) |  |
| walk | 1.061 | 2.054 | (in its total) | 1.92× (1.89–1.95) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.038 | 0.041 | (in its total) | 1.07× (1.04–1.10) |  |
| inverse BWT, total | 1.490 | 3.153 | 1.882 | 2.10× (2.06–2.14) | 1.25× (1.23–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m53s ± 6m37s |
| 4 threads | 25m36s ± 3m36s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m18s ± 2m37s |
| the scanner alone (its serial part) | 7m43s ± 30.2s |
| the workers alone, over 4 | 18m18s ± 2m37s |

At 4 threads the workers bound it. Per byte: the scanner 4.5 ns a byte of bz2, the workers 2.40 ns a byte of output at 4 threads (CPU, summed over them), 1.55 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,304,669 | 15,428,054 | \`2dd75e5a9751b501…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

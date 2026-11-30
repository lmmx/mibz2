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

The latest record: [`779ad15`](<https://github.com/lmmx/mibz2/commit/779ad153b4e97cf4a73b07448d92ac36b9adbf2a>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46365709831>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.370 s | 567 | 6.5 | 3.29× (3.28–3.31) | 7.57× (7.53–7.61) | 7.82× (7.78–7.85) | 8.89× (8.86–8.92) | 7.83× (7.79–7.86) | 8.20× (8.18–8.23) | 7.72× (7.69–7.76) | 2.45× (2.43–2.48) | 2.73× (2.71–2.75) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.211 s | 994 | 7.2 | 3.27× (3.08–3.48) | 6.68× (6.28–7.11) | 7.79× (7.37–8.24) | 8.11× (7.62–8.64) | 7.07× (6.64–7.52) | 13.92× (13.06–14.82) | 13.10× (12.33–13.93) | 4.16× (3.93–4.40) | 4.63× (4.33–4.94) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.175 s | 1,200 | 11.2 | 3.34× (3.28–3.40) | 4.94× (4.82–5.05) | 6.03× (5.91–6.16) | 5.97× (5.88–6.06) | 5.92× (5.77–6.07) | 17.38× (17.12–17.65) | 16.37× (16.10–16.63) | 5.19× (5.09–5.30) | 5.78× (5.68–5.88) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,356 | 3.0 | 0.69× (0.68–0.71) | 4.14× (4.10–4.19) | 5.53× (5.47–5.59) | 4.31× (4.26–4.37) | 7.45× (7.40–7.50) | 3.26× (3.18–3.35) | 3.22× (3.18–3.26) | 1.16× (1.14–1.18) | 2.26× (2.04–2.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,143 | 3.7 | 0.54× (0.53–0.56) | 2.89× (2.83–2.96) | 5.80× (5.67–5.93) | 3.62× (3.55–3.69) | 6.07× (5.96–6.19) | 2.73× (2.62–2.84) | 2.69× (2.63–2.75) | 0.97× (0.94–1.01) | 1.89× (1.71–2.08) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,124 | 3.7 | 0.55× (0.54–0.55) | 2.90× (2.86–2.94) | 5.80× (5.71–5.89) | 3.61× (3.56–3.67) | 6.16× (6.02–6.31) | 2.72× (2.61–2.84) | 2.69× (2.65–2.73) | 0.97× (0.94–1.01) | 1.89× (1.72–2.07) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 848 | 4.7 | 3.11× (3.09–3.12) | 3.53× (3.51–3.55) | 4.50× (4.36–4.65) | 4.70× (4.67–4.73) | 5.19× (5.15–5.23) | 3.18× (3.16–3.20) | 2.60× (2.59–2.62) | 2.39× (2.38–2.41) | 3.52× (3.50–3.54) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,210 | 6.2 | 2.34× (2.14–2.56) | 3.01× (2.72–3.33) | 4.40× (4.01–4.84) | 3.72× (3.41–4.05) | 5.25× (4.83–5.71) | 4.23× (3.89–4.59) | 3.46× (3.19–3.76) | 3.18× (2.92–3.46) | 4.68× (4.31–5.08) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,114 | 12.2 | 2.17× (2.06–2.28) | 2.02× (1.84–2.22) | 3.37× (3.15–3.60) | 2.56× (2.44–2.70) | 4.68× (4.53–4.84) | 4.17× (4.07–4.28) | 3.42× (3.33–3.50) | 3.14× (3.05–3.22) | 4.62× (4.50–4.74) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 46.6 | 1.52× (1.52–1.53) | 2.94× (2.91–2.98) | 2.67× (2.64–2.70) | 2.77× (2.77–2.78) | 3.11× (3.10–3.12) | 3.32× (3.30–3.34) | 3.33× (3.32–3.34) | 1.38× (1.38–1.39) | 1.54× (1.52–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 132 | 52.0 | 1.46× (1.42–1.49) | 2.78× (2.67–2.89) | 2.63× (2.60–2.67) | 3.48× (3.40–3.56) | 3.27× (3.21–3.33) | 5.46× (5.36–5.56) | 5.47× (5.38–5.56) | 2.27× (2.24–2.31) | 2.54× (2.47–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 168 | 68.4 | 1.55× (1.50–1.61) | 2.41× (2.33–2.50) | 2.45× (2.36–2.54) | 3.11× (2.93–3.31) | 3.37× (3.27–3.46) | 6.83× (6.66–7.01) | 6.85× (6.66–7.04) | 2.85× (2.77–2.92) | 3.17× (3.07–3.28) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 89 | 42.2 | 1.63× (1.53–1.73) | 3.30× (3.11–3.50) | 2.88× (2.70–3.07) | 2.97× (2.80–3.14) | 3.39× (3.16–3.63) | 3.95× (3.73–4.19) | 4.17× (3.94–4.41) | 1.61× (1.52–1.70) | 1.95× (1.81–2.10) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 147 | 47.8 | 1.50× (1.46–1.55) | 3.11× (3.02–3.20) | 2.79× (2.72–2.87) | 3.94× (3.77–4.11) | 3.40× (3.31–3.50) | 6.64× (6.47–6.83) | 7.00× (6.82–7.19) | 2.70× (2.64–2.77) | 3.27× (3.11–3.45) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 64.2 | 1.64× (1.62–1.67) | 2.58× (2.49–2.66) | 2.58× (2.53–2.63) | 3.54× (3.44–3.64) | 3.29× (3.21–3.37) | 8.07× (7.87–8.28) | 8.51× (8.31–8.72) | 3.29× (3.20–3.37) | 3.98× (3.77–4.20) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,075 | 4.0 | 0.80× (0.78–0.81) | 4.42× (4.38–4.47) | 5.57× (5.51–5.62) | 3.94× (3.90–3.98) | 8.56× (8.44–8.67) | 2.91× (2.88–2.94) | 2.95× (2.92–2.98) | 1.21× (1.19–1.23) | 2.23× (2.20–2.26) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 826 | 5.4 | 0.53× (0.52–0.54) | 2.56× (2.54–2.59) | 5.15× (5.10–5.20) | 3.05× (3.02–3.08) | 6.55× (6.46–6.63) | 2.24× (2.22–2.26) | 2.27× (2.25–2.29) | 0.93× (0.91–0.94) | 1.71× (1.69–1.73) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 820 | 5.3 | 0.53× (0.52–0.54) | 2.53× (2.48–2.58) | 5.07× (4.97–5.17) | 3.03× (2.97–3.10) | 6.45× (6.32–6.57) | 2.20× (2.16–2.25) | 2.23× (2.19–2.28) | 0.91× (0.89–0.94) | 1.68× (1.65–1.72) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 325 | 11.7 | 2.33× (2.26–2.40) | 4.59× (4.57–4.60) | 5.20× (5.19–5.22) | 5.52× (5.49–5.55) | 5.64× (5.61–5.67) | 5.46× (5.43–5.48) | 5.32× (5.30–5.34) | 1.87× (1.86–1.88) | 2.31× (2.26–2.36) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 434 | 16.3 | 1.76× (1.65–1.88) | 3.42× (3.30–3.54) | 4.22× (4.07–4.39) | 4.71× (4.53–4.90) | 4.73× (4.64–4.83) | 7.19× (7.04–7.33) | 7.00× (6.87–7.14) | 2.46× (2.41–2.52) | 3.04× (2.97–3.11) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 462 | 25.6 | 1.61× (1.53–1.68) | 2.49× (2.40–2.59) | 3.33× (3.16–3.51) | 3.69× (3.57–3.81) | 4.08× (3.91–4.27) | 7.90× (7.65–8.17) | 7.70× (7.45–7.96) | 2.71× (2.62–2.81) | 3.34× (3.24–3.45) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.28× (3.27–3.30) | 7.53× (7.49–7.57) | 7.78× (7.75–7.81) | 8.86× (8.82–8.89) | 7.79× (7.76–7.83) | 8.17× (8.14–8.19) | 7.69× (7.66–7.72) | 2.44× (2.42–2.47) | 2.71× (2.69–2.72) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.08–3.12) | 7.03× (6.97–7.08) | 7.37× (7.32–7.42) | 8.59× (8.49–8.68) | 7.15× (7.11–7.20) | 7.48× (7.43–7.53) | 7.04× (7.00–7.09) | 2.24× (2.21–2.26) | 2.48× (2.46–2.50) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.14× (3.09–3.20) | 5.27× (5.19–5.35) | 5.67× (5.58–5.76) | 6.42× (6.31–6.52) | 5.53× (5.46–5.61) | 4.80× (4.73–4.87) | 4.52× (4.46–4.59) | 1.44× (1.41–1.46) | 1.59× (1.57–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.71–0.74) | 3.49× (3.45–3.53) | 4.64× (4.58–4.70) | 3.97× (3.93–4.02) | 6.78× (6.74–6.83) | 3.04× (2.94–3.15) | 2.99× (2.96–3.03) | 1.15× (1.13–1.17) | 1.96× (1.93–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.56–0.59) | 2.72× (2.66–2.78) | 4.91× (4.82–4.99) | 3.28× (3.21–3.34) | 5.42× (5.32–5.52) | 2.49× (2.37–2.60) | 2.44× (2.39–2.50) | 0.94× (0.91–0.97) | 1.60× (1.56–1.63) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.05× (3.01–3.09) | 4.93× (4.87–5.00) | 3.33× (3.29–3.38) | 5.58× (5.45–5.71) | 2.53× (2.41–2.66) | 2.49× (2.45–2.52) | 0.96× (0.92–0.99) | 1.63× (1.60–1.65) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.96× (2.95–2.98) | 3.23× (3.21–3.25) | 3.94× (3.76–4.13) | 4.45× (4.43–4.47) | 4.91× (4.87–4.94) | 3.03× (3.02–3.05) | 2.50× (2.48–2.51) | 2.30× (2.28–2.31) | 3.00× (2.98–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.45× (2.42–2.47) | 2.70× (2.66–2.75) | 3.58× (3.52–3.63) | 3.58× (3.54–3.62) | 3.88× (3.82–3.94) | 2.31× (2.29–2.34) | 1.90× (1.88–1.92) | 1.75× (1.73–1.77) | 2.29× (2.26–2.31) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.17× (2.09–2.24) | 1.81× (1.75–1.86) | 2.37× (2.32–2.42) | 2.16× (2.11–2.21) | 2.27× (2.22–2.33) | 1.17× (1.14–1.19) | 0.96× (0.94–0.98) | 0.88× (0.86–0.90) | 1.15× (1.13–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.51–1.52) | 2.85× (2.84–2.85) | 2.60× (2.57–2.63) | 2.74× (2.74–2.75) | 3.08× (3.06–3.09) | 3.28× (3.26–3.30) | 3.29× (3.28–3.29) | 1.38× (1.37–1.38) | 1.52× (1.51–1.53) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.40–1.44) | 2.72× (2.66–2.79) | 2.39× (2.36–2.42) | 3.24× (3.19–3.29) | 2.83× (2.78–2.89) | 2.92× (2.87–2.98) | 2.93× (2.89–2.97) | 1.23× (1.21–1.25) | 1.35× (1.33–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.64–1.68) | 2.54× (2.52–2.57) | 2.17× (2.14–2.19) | 2.94× (2.89–2.98) | 2.80× (2.77–2.82) | 2.23× (2.21–2.26) | 2.24× (2.21–2.26) | 0.94× (0.93–0.95) | 1.03× (1.02–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.62× (1.53–1.71) | 3.19× (3.01–3.38) | 2.82× (2.65–2.99) | 2.94× (2.78–3.11) | 3.35× (3.13–3.59) | 3.91× (3.69–4.14) | 4.12× (3.89–4.35) | 1.60× (1.51–1.69) | 1.88× (1.74–2.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.55) | 3.07× (3.05–3.09) | 2.64× (2.63–2.66) | 3.65× (3.62–3.69) | 3.06× (3.04–3.08) | 3.55× (3.53–3.57) | 3.74× (3.72–3.76) | 1.45× (1.44–1.46) | 1.70× (1.63–1.78) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.76–1.84) | 2.86× (2.81–2.92) | 2.29× (2.25–2.33) | 3.31× (3.24–3.38) | 2.97× (2.90–3.03) | 2.63× (2.60–2.66) | 2.77× (2.74–2.81) | 1.08× (1.06–1.09) | 1.26× (1.22–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.04× (3.02–3.06) | 4.17× (4.15–4.20) | 3.49× (3.47–3.51) | 7.40× (7.30–7.50) | 2.62× (2.61–2.63) | 2.65× (2.64–2.67) | 1.18× (1.17–1.18) | 1.70× (1.65–1.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.24× (2.21–2.26) | 3.93× (3.89–3.96) | 2.70× (2.67–2.73) | 5.56× (5.50–5.62) | 1.97× (1.95–1.99) | 2.00× (1.97–2.02) | 0.88× (0.87–0.90) | 1.28× (1.25–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.56–0.58) | 2.47× (2.41–2.52) | 4.00× (3.94–4.06) | 2.78× (2.72–2.83) | 5.66× (5.56–5.76) | 2.00× (1.97–2.04) | 2.03× (1.99–2.07) | 0.90× (0.88–0.92) | 1.30× (1.25–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.21–2.35) | 4.44× (4.43–4.46) | 4.93× (4.91–4.95) | 5.37× (5.34–5.39) | 5.48× (5.46–5.51) | 5.30× (5.28–5.33) | 5.17× (5.15–5.19) | 1.84× (1.83–1.85) | 2.09× (2.01–2.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.70× (1.68–1.72) | 3.35× (3.31–3.40) | 3.73× (3.67–3.80) | 4.40× (4.33–4.47) | 4.04× (3.99–4.10) | 3.80× (3.74–3.85) | 3.70× (3.66–3.75) | 1.32× (1.30–1.34) | 1.50× (1.44–1.57) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.76× (1.71–1.80) | 2.67× (2.62–2.71) | 2.94× (2.92–2.97) | 3.34× (3.32–3.36) | 3.17× (3.10–3.25) | 2.43× (2.41–2.45) | 2.36× (2.35–2.38) | 0.84× (0.84–0.85) | 0.96× (0.92–1.00) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.36) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.45× (11.43–11.47) | 0.27× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.33–0.36) | 0.46× (0.40–0.53) | 0.71× (0.68–0.74) | 0.59× (0.57–0.62) | 5.66× (5.44–5.89) | 0.13× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 83 MB | 0.37× (0.35–0.39) | 0.62× (0.51–0.77) | 0.65× (0.62–0.68) | 0.58× (0.55–0.61) | 3.84× (3.67–4.02) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.94× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.69–0.69) | 0.58× (0.58–0.59) | 2.24× (2.23–2.25) | 0.88× (0.86–0.89) | 10.58× (10.55–10.61) | 0.86× (0.86–0.86) | 0.91× (0.91–0.91) | 0.98× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.70–0.73) | 0.71× (0.67–0.75) | 1.68× (1.66–1.70) | 0.83× (0.82–0.85) | 6.09× (6.03–6.16) | 0.49× (0.49–0.50) | 0.52× (0.52–0.53) | 0.56× (0.56–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.67–0.73) | 0.75× (0.71–0.79) | 1.27× (1.23–1.30) | 0.77× (0.75–0.79) | 3.71× (3.61–3.82) | 0.29× (0.28–0.30) | 0.31× (0.30–0.32) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.49–0.51) | 0.42× (0.41–0.43) | 0.90× (0.88–0.92) | 0.72× (0.71–0.74) | 3.11× (3.04–3.18) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.63–0.66) | 0.45× (0.44–0.46) | 0.87× (0.85–0.89) | 0.81× (0.79–0.84) | 2.52× (2.47–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.19× (5.17–5.20) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.49) | 0.38× (0.36–0.40) | 0.83× (0.80–0.86) | 0.70× (0.66–0.73) | 2.87× (2.77–2.98) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.63) | 0.49× (0.46–0.52) | 0.81× (0.79–0.82) | 0.83× (0.80–0.85) | 2.33× (2.28–2.37) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.26–0.29) | 1.28× (1.28–1.28) | 0.92× (0.92–0.92) | 6.42× (6.40–6.43) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.10–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.86–1.86) | 0.89× (0.89–0.90) | 6.16× (6.15–6.17) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.88–0.90) | 6.15× (6.14–6.16) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.73–0.74) | 7.06× (7.05–7.07) | 0.42× (0.42–0.43) | 0.46× (0.46–0.47) | 0.69× (0.69–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.49) | 0.44× (0.41–0.47) | 1.10× (1.06–1.14) | 0.72× (0.69–0.75) | 3.57× (3.47–3.67) | 0.21× (0.21–0.22) | 0.24× (0.23–0.24) | 0.35× (0.34–0.36) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.50× (0.48–0.51) | 0.46× (0.42–0.50) | 0.92× (0.89–0.94) | 0.77× (0.75–0.79) | 2.37× (2.30–2.43) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 567 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 994 | 1.94 | 1.09× (1.09–1.10) | 85% | 1.02× (1.01–1.02) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,200 | 3.02 | 1.70× (1.67–1.73) | 53% | 1.19× (1.18–1.20) | 1.63× (1.60–1.66) |

**Best:** mibz2 at 4 threads (1,200 MB/s); lbzip2 at 4 threads (244 MB/s); pbz2 at 4 threads (362 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.03, lbzip2 1t 0.07, lbzip2 2t 0.25, lbzip2 4t 0.41, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.55. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.49 | 0.02 | 0.07 | 0.175 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3693 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.7% |
| MTF + RLE2 | 1.57 | 19.1% |
| T-vector build | 1.48 | 18.0% |
| walk (the one each build uses) | 4.11 | 49.9% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.25 | 3.1% |
| **total** | 8.23 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.389 | 1.066 | (in its total) | 2.73× (2.72–2.75) |  |
| walk | 1.059 | 2.085 | (in its total) | 1.97× (1.96–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.038 | 0.042 | (in its total) | 1.11× (1.10–1.13) |  |
| inverse BWT, total | 1.486 | 3.193 | 1.882 | 2.15× (2.14–2.16) | 1.27× (1.27–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m47s ± 6m35s |
| 4 threads | 25m23s ± 3m35s |
| 4 threads, the sample's overlap gap as a fixed cost | 17m49s ± 2m33s |
| the scanner alone (its serial part) | 6m50s ± 30.2s |
| the workers alone, over 4 | 17m49s ± 2m33s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.34 ns a byte of output at 4 threads (CPU, summed over them), 1.54 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,379,281 | 15,881,082 | \`326c8825e26a79d2…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3693.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

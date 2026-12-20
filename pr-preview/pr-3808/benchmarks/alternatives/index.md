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

The latest record: [`bdba085`](<https://github.com/lmmx/mibz2/commit/bdba08505a8a7dd59db3aa4f441b0467455218ee>) (2026-12-20).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50642828618>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.275 s | 761 | 4.9 | 4.46× (4.43–4.49) | 10.24× (10.20–10.28) | 10.61× (10.56–10.67) | 12.11× (12.06–12.15) | 10.56× (10.53–10.59) | 11.11× (11.04–11.18) | 10.48× (10.43–10.54) | 3.31× (3.28–3.34) | 3.70× (3.68–3.73) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.208 s | 1,009 | 7.2 | 3.41× (3.27–3.55) | 6.97× (6.68–7.27) | 8.10× (7.81–8.39) | 8.44× (8.09–8.79) | 7.38× (7.11–7.67) | 14.40× (13.81–15.01) | 13.59× (13.06–14.15) | 4.29× (4.12–4.47) | 4.80× (4.60–5.01) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.117 s | 1,787 | 7.0 | 5.28× (5.12–5.44) | 7.64× (7.49–7.80) | 9.61× (9.41–9.82) | 9.27× (9.15–9.39) | 9.04× (8.92–9.16) | 26.21× (25.80–26.62) | 24.73× (24.37–25.11) | 7.81× (7.69–7.93) | 8.74× (8.63–8.84) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,351 | 3.0 | 0.65× (0.55–0.77) | 3.86× (3.25–4.57) | 5.14× (4.34–6.10) | 4.02× (3.40–4.76) | 6.95× (5.85–8.24) | 3.00× (2.53–3.55) | 3.00× (2.53–3.55) | 1.09× (0.92–1.28) | 2.17× (1.85–2.53) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,166 | 3.6 | 0.56× (0.55–0.57) | 2.96× (2.90–3.02) | 5.99× (5.80–6.18) | 3.75× (3.64–3.86) | 6.27× (6.15–6.39) | 2.75× (2.70–2.80) | 2.75× (2.70–2.81) | 1.00× (0.98–1.01) | 1.99× (1.79–2.21) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,093 | 3.8 | 0.53× (0.52–0.54) | 2.82× (2.77–2.86) | 5.62× (5.53–5.71) | 3.53× (3.47–3.59) | 5.95× (5.84–6.07) | 2.61× (2.56–2.65) | 2.61× (2.56–2.65) | 0.95× (0.92–0.97) | 1.88× (1.69–2.10) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 841 | 4.7 | 3.06× (3.02–3.11) | 3.53× (3.42–3.65) | 4.54× (4.36–4.72) | 4.65× (4.59–4.71) | 5.10× (5.05–5.16) | 3.16× (3.11–3.22) | 2.58× (2.54–2.61) | 2.38× (2.35–2.42) | 3.48× (3.43–3.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,174 | 6.2 | 2.33× (2.14–2.54) | 3.02× (2.74–3.33) | 4.54× (4.19–4.92) | 3.77× (3.46–4.11) | 5.26× (4.81–5.75) | 4.27× (3.91–4.66) | 3.48× (3.20–3.78) | 3.21× (2.95–3.50) | 4.69× (4.31–5.10) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,008 | 12.5 | 1.99× (1.84–2.14) | 1.97× (1.78–2.18) | 3.27× (3.05–3.51) | 2.27× (2.15–2.39) | 4.29× (4.03–4.56) | 3.81× (3.62–4.02) | 3.11× (2.93–3.30) | 2.87× (2.70–3.05) | 4.19× (3.95–4.44) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 46.1 | 1.52× (1.42–1.62) | 2.90× (2.72–3.10) | 2.66× (2.47–2.86) | 2.73× (2.56–2.92) | 3.05× (2.85–3.26) | 3.26× (3.06–3.49) | 3.35× (3.13–3.59) | 1.37× (1.28–1.46) | 1.56× (1.47–1.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 137 | 50.8 | 1.47× (1.38–1.58) | 2.80× (2.65–2.96) | 2.69× (2.51–2.89) | 3.51× (3.27–3.76) | 3.25× (3.05–3.46) | 5.46× (5.13–5.81) | 5.60× (5.26–5.97) | 2.28× (2.14–2.43) | 2.61× (2.42–2.81) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 168 | 66.8 | 1.56× (1.54–1.59) | 2.55× (2.46–2.63) | 2.50× (2.43–2.58) | 3.10× (3.03–3.17) | 3.41× (3.38–3.45) | 6.93× (6.84–7.02) | 7.12× (7.02–7.21) | 2.90× (2.86–2.94) | 3.31× (3.22–3.41) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 89 | 42.1 | 1.69× (1.68–1.70) | 3.37× (3.34–3.40) | 2.94× (2.90–2.97) | 3.07× (3.06–3.09) | 3.44× (3.41–3.46) | 4.09× (4.07–4.11) | 4.39× (4.37–4.42) | 1.70× (1.67–1.72) | 2.00× (1.97–2.04) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.064 s | 150 | 46.8 | 1.53× (1.43–1.62) | 3.06× (2.88–3.24) | 2.77× (2.62–2.94) | 3.93× (3.72–4.15) | 3.42× (3.24–3.62) | 6.63× (6.26–7.02) | 7.12× (6.72–7.54) | 2.75× (2.58–2.92) | 3.25× (3.07–3.43) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 176 | 63.2 | 1.63× (1.58–1.68) | 2.63× (2.53–2.74) | 2.65× (2.53–2.76) | 3.52× (3.42–3.62) | 3.34× (3.24–3.45) | 8.14× (7.88–8.41) | 8.74× (8.47–9.02) | 3.37× (3.27–3.47) | 3.98× (3.87–4.11) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,064 | 4.1 | 0.79× (0.78–0.81) | 4.35× (4.26–4.43) | 5.46× (5.36–5.56) | 3.92× (3.84–3.99) | 8.63× (8.18–9.09) | 2.87× (2.82–2.92) | 2.92× (2.86–2.97) | 1.18× (1.16–1.21) | 2.19× (2.15–2.23) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 823 | 5.5 | 0.53× (0.52–0.54) | 2.54× (2.49–2.59) | 5.09× (5.00–5.17) | 3.05× (3.00–3.11) | 6.52× (6.41–6.63) | 2.22× (2.18–2.26) | 2.25× (2.21–2.30) | 0.92× (0.89–0.94) | 1.69× (1.66–1.72) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 778 | 5.6 | 0.51× (0.50–0.51) | 2.42× (2.39–2.44) | 4.84× (4.78–4.89) | 2.90× (2.87–2.94) | 6.25× (6.19–6.31) | 2.11× (2.09–2.13) | 2.14× (2.12–2.16) | 0.87× (0.85–0.89) | 1.61× (1.59–1.62) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.048 s | 329 | 11.6 | 2.35× (2.31–2.38) | 4.76× (4.66–4.85) | 5.26× (5.24–5.28) | 5.62× (5.54–5.71) | 5.73× (5.69–5.76) | 5.52× (5.50–5.55) | 5.42× (5.40–5.45) | 1.92× (1.90–1.94) | 2.31× (2.30–2.33) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 452 | 15.8 | 1.75× (1.68–1.83) | 3.69× (3.54–3.84) | 4.47× (4.27–4.67) | 4.79× (4.61–4.99) | 4.94× (4.71–5.18) | 7.44× (7.16–7.73) | 7.31× (7.03–7.59) | 2.58× (2.48–2.69) | 3.12× (3.00–3.24) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 490 | 26.0 | 1.69× (1.61–1.78) | 2.61× (2.50–2.73) | 3.60× (3.46–3.75) | 3.83× (3.68–3.99) | 4.24× (4.08–4.39) | 8.08× (7.81–8.35) | 7.93× (7.66–8.21) | 2.80× (2.71–2.91) | 3.38× (3.27–3.50) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.44× (4.41–4.46) | 10.17× (10.12–10.21) | 10.54× (10.48–10.59) | 12.04× (11.99–12.08) | 10.49× (10.46–10.52) | 11.04× (10.97–11.11) | 10.42× (10.37–10.48) | 3.29× (3.27–3.32) | 3.66× (3.64–3.68) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.16× (3.09–3.22) | 7.06× (6.90–7.22) | 7.45× (7.31–7.59) | 8.62× (8.48–8.77) | 7.23× (7.10–7.36) | 7.49× (7.32–7.66) | 7.07× (6.92–7.22) | 2.23× (2.18–2.29) | 2.48× (2.43–2.54) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.21× (5.13–5.30) | 8.64× (8.45–8.84) | 9.47× (9.23–9.73) | 10.54× (10.35–10.73) | 9.06× (8.86–9.26) | 7.65× (7.55–7.74) | 7.22× (7.14–7.30) | 2.28× (2.25–2.32) | 2.54× (2.50–2.57) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.57–0.80) | 3.26× (2.72–3.90) | 4.30× (3.63–5.11) | 3.69× (3.10–4.39) | 6.31× (5.28–7.53) | 2.77× (2.33–3.30) | 2.77× (2.33–3.30) | 1.07× (0.90–1.27) | 1.82× (1.53–2.16) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.61) | 2.78× (2.73–2.83) | 5.05× (4.87–5.23) | 3.39× (3.30–3.48) | 5.57× (5.47–5.67) | 2.49× (2.44–2.53) | 2.49× (2.44–2.53) | 0.96× (0.94–0.97) | 1.63× (1.60–1.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.56) | 2.95× (2.90–3.01) | 4.78× (4.71–4.86) | 3.25× (3.21–3.30) | 5.38× (5.29–5.48) | 2.41× (2.37–2.44) | 2.41× (2.38–2.44) | 0.93× (0.91–0.95) | 1.58× (1.55–1.60) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.93× (2.88–2.97) | 3.23× (3.16–3.30) | 4.06× (3.82–4.30) | 4.41× (4.35–4.47) | 4.83× (4.78–4.88) | 3.02× (2.96–3.07) | 2.47× (2.44–2.51) | 2.29× (2.26–2.32) | 3.00× (2.95–3.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.41× (2.34–2.48) | 2.66× (2.56–2.75) | 3.52× (3.41–3.63) | 3.50× (3.38–3.63) | 3.79× (3.65–3.92) | 2.27× (2.19–2.36) | 1.86× (1.80–1.93) | 1.72× (1.67–1.79) | 2.26× (2.19–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.15× (2.05–2.25) | 1.78× (1.73–1.82) | 2.36× (2.27–2.46) | 2.14× (2.06–2.23) | 2.21× (2.12–2.30) | 1.14× (1.09–1.19) | 0.94× (0.90–0.98) | 0.87× (0.83–0.90) | 1.14× (1.09–1.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.41–1.61) | 2.81× (2.63–2.99) | 2.59× (2.42–2.78) | 2.70× (2.54–2.88) | 3.01× (2.82–3.22) | 3.23× (3.02–3.44) | 3.31× (3.10–3.54) | 1.36× (1.28–1.45) | 1.50× (1.40–1.59) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.43× (1.37–1.50) | 2.70× (2.57–2.83) | 2.38× (2.27–2.50) | 3.24× (3.09–3.40) | 2.79× (2.67–2.93) | 2.91× (2.78–3.05) | 2.99× (2.86–3.13) | 1.23× (1.17–1.29) | 1.35× (1.28–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.66–1.73) | 2.65× (2.59–2.71) | 2.23× (2.18–2.28) | 3.04× (3.01–3.08) | 2.88× (2.82–2.94) | 2.29× (2.25–2.33) | 2.35× (2.31–2.39) | 0.97× (0.95–0.98) | 1.06× (1.04–1.08) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.68× (1.67–1.69) | 3.30× (3.28–3.32) | 2.88× (2.86–2.90) | 3.04× (3.03–3.06) | 3.40× (3.38–3.43) | 4.04× (4.02–4.06) | 4.34× (4.32–4.36) | 1.69× (1.66–1.71) | 1.94× (1.92–1.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.48–1.60) | 3.05× (2.93–3.17) | 2.61× (2.50–2.72) | 3.72× (3.59–3.86) | 3.08× (2.93–3.23) | 3.55× (3.40–3.70) | 3.81× (3.65–3.97) | 1.48× (1.41–1.55) | 1.70× (1.63–1.78) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.78–1.92) | 2.93× (2.85–3.01) | 2.33× (2.25–2.41) | 3.32× (3.20–3.44) | 3.02× (2.93–3.10) | 2.67× (2.59–2.74) | 2.86× (2.79–2.94) | 1.11× (1.09–1.14) | 1.28× (1.25–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.83) | 3.00× (2.95–3.05) | 4.18× (4.11–4.25) | 3.46× (3.41–3.52) | 7.47× (7.05–7.90) | 2.58× (2.55–2.62) | 2.62× (2.58–2.66) | 1.16× (1.14–1.18) | 1.67× (1.64–1.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.57–0.58) | 2.22× (2.18–2.25) | 3.95× (3.87–4.04) | 2.70× (2.66–2.74) | 5.53× (5.44–5.62) | 1.95× (1.92–1.98) | 1.97× (1.94–2.00) | 0.87× (0.85–0.89) | 1.26× (1.24–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.53–0.55) | 2.35× (2.31–2.38) | 3.80× (3.74–3.87) | 2.65× (2.61–2.69) | 5.46× (5.40–5.52) | 1.91× (1.89–1.93) | 1.94× (1.92–1.96) | 0.86× (0.84–0.87) | 1.24× (1.22–1.25) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.30× (2.27–2.34) | 4.53× (4.49–4.58) | 5.04× (5.01–5.07) | 5.47× (5.38–5.55) | 5.56× (5.53–5.60) | 5.37× (5.34–5.39) | 5.27× (5.25–5.30) | 1.89× (1.87–1.91) | 2.09× (2.07–2.10) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.79× (1.77–1.81) | 3.52× (3.47–3.57) | 3.89× (3.85–3.93) | 4.58× (4.53–4.62) | 4.22× (4.15–4.29) | 3.94× (3.90–3.98) | 3.87× (3.83–3.91) | 1.38× (1.37–1.40) | 1.53× (1.51–1.55) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.79× (1.74–1.85) | 2.71× (2.64–2.78) | 3.03× (2.97–3.09) | 3.40× (3.37–3.42) | 3.25× (3.18–3.32) | 2.42× (2.38–2.45) | 2.38× (2.34–2.41) | 0.85× (0.84–0.86) | 0.94× (0.93–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.54) | 0.57× (0.55–0.59) | 1.69× (1.68–1.70) | 1.38× (1.36–1.39) | 19.08× (18.98–19.18) | 0.47× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.37) | 0.46× (0.40–0.54) | 0.72× (0.70–0.74) | 0.61× (0.59–0.63) | 5.75× (5.59–5.90) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.87) | 1.40× (1.17–1.68) | 1.49× (1.47–1.51) | 1.33× (1.30–1.35) | 8.76× (8.66–8.86) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.80–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.24) | 0.18× (0.17–0.18) | 1.93× (1.93–1.93) | 0.93× (0.92–0.93) | 4.79× (4.78–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.93) | 4.79× (4.77–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.69–0.70) | 0.57× (0.57–0.58) | 2.19× (2.17–2.20) | 0.87× (0.86–0.88) | 10.33× (10.26–10.40) | 0.87× (0.86–0.87) | 0.89× (0.88–0.89) | 0.97× (0.96–0.98) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.72) | 0.72× (0.66–0.78) | 1.65× (1.62–1.67) | 0.85× (0.83–0.86) | 5.98× (5.88–6.08) | 0.50× (0.49–0.51) | 0.51× (0.50–0.52) | 0.56× (0.55–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.62–0.72) | 0.71× (0.63–0.80) | 1.19× (1.12–1.25) | 0.74× (0.70–0.79) | 3.50× (3.30–3.70) | 0.28× (0.27–0.30) | 0.29× (0.27–0.31) | 0.31× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.75–0.76) | 5.27× (5.26–5.29) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.58) | 0.46× (0.46–0.47) | 1.00× (0.98–1.02) | 0.81× (0.80–0.82) | 3.45× (3.40–3.50) | 0.22× (0.22–0.23) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.71× (0.70–0.72) | 0.50× (0.49–0.51) | 0.95× (0.92–0.97) | 0.89× (0.87–0.92) | 2.76× (2.70–2.82) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.85× (0.85–0.86) | 5.31× (5.30–5.32) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.52–0.53) | 0.41× (0.38–0.43) | 0.92× (0.90–0.93) | 0.78× (0.75–0.80) | 3.16× (3.11–3.21) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.65–0.67) | 0.51× (0.48–0.55) | 0.86× (0.86–0.87) | 0.87× (0.85–0.90) | 2.49× (2.47–2.51) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.27× (0.26–0.28) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.34× (6.30–6.37) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.30× (0.29–0.31) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.89–0.90) | 6.10× (6.08–6.12) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.04) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.24) | 1.83× (1.82–1.83) | 0.89× (0.89–0.89) | 6.07× (6.04–6.09) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.74× (0.73–0.74) | 7.05× (7.02–7.09) | 0.44× (0.43–0.44) | 0.46× (0.46–0.46) | 0.69× (0.68–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.51–0.54) | 0.48× (0.43–0.53) | 1.16× (1.12–1.20) | 0.80× (0.77–0.84) | 3.84× (3.71–3.98) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.38× (0.36–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.50–0.52) | 0.45× (0.42–0.49) | 0.91× (0.89–0.94) | 0.77× (0.74–0.79) | 2.36× (2.31–2.41) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 761 | 1.32 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,009 | 1.94 | 1.47× (1.45–1.50) | 65% | 1.02× (1.01–1.03) | 1.05× (1.03–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,787 | 1.90 | 1.44× (1.43–1.46) | 59% | 1.23× (1.20–1.25) | 1.70× (1.66–1.73) |

**Best:** mibz2 at 4 threads (1,787 MB/s); lbzip2 at 4 threads (235 MB/s); pbz2 at 4 threads (341 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.19, lbzip2 1t 0.07, lbzip2 2t 0.25, lbzip2 4t 0.44, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.52. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.28 | 0.01 | 0.07 | 0.117 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.8% |
| MTF + RLE2 | 1.46 | 17.7% |
| T-vector build | 1.50 | 18.2% |
| walk (the one each build uses) | 4.21 | 51.0% |
| of which: segment assembly | 0.16 | 2.0% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.26 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.065 | (in its total) | 2.72× (2.70–2.75) |  |
| walk | 1.067 | 2.058 | (in its total) | 1.93× (1.91–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.039 | 0.044 | (in its total) | 1.15× (1.11–1.19) |  |
| inverse BWT, total | 1.498 | 3.168 | 1.880 | 2.12× (2.10–2.14) | 1.26× (1.25–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 40m03s ± 4m48s |
| 4 threads | 16m59s ± 2m23s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m00s ± 1m25s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 10m00s ± 1m25s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.31 ns a byte of output at 4 threads (CPU, summed over them), 1.12 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3693.9 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

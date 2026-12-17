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

The latest record: [`9c7e527`](<https://github.com/lmmx/mibz2/commit/9c7e5273ab38614e1f26c0443babcf57443da0e3>) (2026-12-17).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50150721853>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.279 s | 751 | 5.0 | 4.44× (4.41–4.48) | 10.10× (10.03–10.18) | 10.44× (10.38–10.49) | 12.01× (11.87–12.16) | 10.48× (10.39–10.57) | 10.97× (10.87–11.06) | 10.40× (10.31–10.48) | 3.28× (3.24–3.32) | 3.62× (3.60–3.64) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.219 s | 958 | 7.3 | 3.28× (3.02–3.57) | 6.69× (6.20–7.22) | 7.94× (7.38–8.53) | 8.14× (7.64–8.67) | 7.07× (6.57–7.61) | 13.70× (12.76–14.72) | 12.99× (12.09–13.96) | 4.10× (3.81–4.42) | 4.52× (4.21–4.86) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.117 s | 1,788 | 7.1 | 5.36× (5.20–5.52) | 7.95× (7.49–8.44) | 9.96× (9.75–10.17) | 9.35× (9.16–9.55) | 9.21× (9.02–9.41) | 26.02× (25.68–26.37) | 24.67× (24.26–25.09) | 7.79× (7.67–7.91) | 8.59× (8.46–8.72) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,320 | 3.1 | 0.68× (0.67–0.69) | 4.03× (3.97–4.10) | 5.38× (5.30–5.46) | 4.24× (4.18–4.30) | 7.33× (7.21–7.45) | 3.14× (3.09–3.19) | 3.14× (3.09–3.19) | 1.15× (1.12–1.17) | 2.20× (2.01–2.41) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,127 | 3.8 | 0.54× (0.53–0.55) | 2.89× (2.85–2.94) | 5.80× (5.71–5.88) | 3.64× (3.60–3.69) | 6.16× (6.05–6.27) | 2.69× (2.65–2.73) | 2.69× (2.65–2.73) | 0.98× (0.96–1.01) | 1.89× (1.70–2.10) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,120 | 3.7 | 0.54× (0.53–0.55) | 2.88× (2.83–2.92) | 5.84× (5.57–6.12) | 3.59× (3.54–3.65) | 6.14× (6.03–6.25) | 2.66× (2.62–2.71) | 2.67× (2.63–2.71) | 0.97× (0.96–0.99) | 1.87× (1.69–2.07) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 834 | 4.8 | 3.09× (2.97–3.22) | 3.47× (3.44–3.50) | 4.34× (4.30–4.38) | 4.64× (4.59–4.68) | 5.11× (5.06–5.16) | 3.12× (3.10–3.15) | 2.57× (2.54–2.60) | 2.38× (2.35–2.40) | 3.50× (3.39–3.61) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,136 | 6.4 | 2.22× (1.90–2.60) | 2.85× (2.55–3.18) | 4.33× (3.75–4.98) | 3.54× (3.07–4.09) | 5.04× (4.33–5.87) | 4.00× (3.44–4.64) | 3.29× (2.83–3.82) | 3.05× (2.63–3.52) | 4.48× (3.86–5.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,037 | 12.7 | 2.06× (1.96–2.16) | 1.97× (1.81–2.14) | 3.29× (3.14–3.45) | 2.42× (2.24–2.61) | 4.41× (4.21–4.62) | 3.88× (3.75–4.02) | 3.20× (3.09–3.30) | 2.96× (2.85–3.07) | 4.35× (4.25–4.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 46.5 | 1.56× (1.55–1.57) | 2.98× (2.97–3.00) | 2.70× (2.67–2.73) | 2.82× (2.80–2.84) | 3.15× (3.13–3.17) | 3.37× (3.35–3.39) | 3.47× (3.44–3.49) | 1.42× (1.41–1.43) | 1.63× (1.61–1.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 138 | 51.4 | 1.49× (1.44–1.55) | 2.87× (2.72–3.02) | 2.77× (2.64–2.91) | 3.55× (3.37–3.74) | 3.35× (3.18–3.52) | 5.63× (5.36–5.92) | 5.79× (5.51–6.08) | 2.37× (2.26–2.49) | 2.73× (2.60–2.86) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 67.9 | 1.56× (1.51–1.61) | 2.58× (2.50–2.66) | 2.58× (2.47–2.71) | 3.13× (3.02–3.24) | 3.46× (3.35–3.57) | 6.93× (6.76–7.10) | 7.12× (6.92–7.33) | 2.92× (2.84–2.99) | 3.35× (3.24–3.47) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.6 | 1.69× (1.66–1.72) | 3.35× (3.33–3.38) | 2.92× (2.87–2.98) | 3.05× (3.02–3.08) | 3.45× (3.36–3.55) | 4.04× (4.01–4.08) | 4.34× (4.31–4.38) | 1.70× (1.67–1.74) | 1.99× (1.95–2.04) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 47.7 | 1.55× (1.50–1.60) | 3.14× (3.07–3.21) | 2.86× (2.82–2.91) | 3.93× (3.83–4.03) | 3.47× (3.37–3.57) | 6.75× (6.59–6.91) | 7.24× (7.08–7.42) | 2.84× (2.78–2.91) | 3.33× (3.22–3.43) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 180 | 64.2 | 1.67× (1.65–1.70) | 2.72× (2.65–2.78) | 2.74× (2.69–2.79) | 3.63× (3.53–3.73) | 3.46× (3.41–3.52) | 8.32× (8.21–8.42) | 8.93× (8.83–9.03) | 3.50× (3.45–3.56) | 4.10× (4.00–4.20) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,042 | 4.2 | 0.77× (0.77–0.78) | 4.27× (4.22–4.32) | 5.35× (5.28–5.41) | 3.85× (3.81–3.88) | 8.36× (8.20–8.53) | 2.83× (2.79–2.87) | 2.89× (2.85–2.92) | 1.19× (1.17–1.22) | 2.16× (2.11–2.21) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 813 | 5.5 | 0.52× (0.51–0.53) | 2.52× (2.48–2.56) | 5.05× (4.97–5.13) | 3.02× (2.97–3.06) | 6.48× (6.30–6.67) | 2.21× (2.18–2.24) | 2.25× (2.22–2.29) | 0.93× (0.91–0.95) | 1.69× (1.66–1.72) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 800 | 5.4 | 0.52× (0.51–0.53) | 2.48× (2.44–2.53) | 4.97× (4.87–5.07) | 3.01× (2.96–3.06) | 6.38× (6.25–6.52) | 2.18× (2.13–2.22) | 2.22× (2.18–2.26) | 0.92× (0.90–0.94) | 1.66× (1.62–1.71) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 324 | 11.8 | 2.33× (2.30–2.35) | 4.72× (4.64–4.80) | 5.23× (5.13–5.33) | 5.57× (5.52–5.63) | 5.66× (5.60–5.72) | 5.51× (5.40–5.63) | 5.39× (5.33–5.45) | 1.94× (1.88–2.00) | 2.28× (2.18–2.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 433 | 16.2 | 1.68× (1.49–1.90) | 3.64× (3.23–4.09) | 4.09× (3.68–4.55) | 4.58× (4.12–5.10) | 4.59× (4.14–5.10) | 7.03× (6.35–7.78) | 6.87× (6.24–7.56) | 2.47× (2.22–2.75) | 2.90× (2.57–3.28) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 482 | 26.0 | 1.66× (1.59–1.74) | 2.67× (2.51–2.85) | 3.65× (3.43–3.87) | 3.88× (3.78–3.99) | 4.19× (3.98–4.40) | 8.05× (7.70–8.42) | 7.87× (7.55–8.19) | 2.83× (2.68–2.99) | 3.33× (3.17–3.49) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.42× (4.38–4.46) | 10.03× (9.95–10.11) | 10.36× (10.31–10.42) | 11.95× (11.80–12.09) | 10.42× (10.33–10.51) | 10.90× (10.81–11.00) | 10.34× (10.26–10.42) | 3.27× (3.23–3.31) | 3.59× (3.57–3.61) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.18× (3.10–3.26) | 7.05× (6.91–7.19) | 7.50× (7.35–7.64) | 8.56× (8.40–8.71) | 7.15× (7.02–7.30) | 7.36× (7.22–7.49) | 6.97× (6.83–7.12) | 2.21× (2.16–2.25) | 2.42× (2.38–2.47) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.42× (5.33–5.51) | 8.94× (8.57–9.33) | 9.89× (9.64–10.14) | 10.64× (10.42–10.87) | 9.24× (9.07–9.42) | 7.60× (7.50–7.71) | 7.21× (7.12–7.29) | 2.28× (2.24–2.32) | 2.50× (2.47–2.53) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.41× (3.37–3.46) | 4.57× (4.52–4.62) | 3.90× (3.85–3.95) | 6.68× (6.57–6.78) | 2.92× (2.87–2.96) | 2.92× (2.88–2.96) | 1.13× (1.11–1.15) | 1.90× (1.87–1.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.58) | 2.72× (2.68–2.75) | 4.93× (4.85–5.01) | 3.30× (3.26–3.34) | 5.49× (5.40–5.58) | 2.44× (2.41–2.47) | 2.44× (2.41–2.47) | 0.95× (0.93–0.97) | 1.59× (1.56–1.62) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.56–0.57) | 3.03× (2.99–3.07) | 5.09× (4.82–5.38) | 3.31× (3.26–3.36) | 5.54× (5.45–5.63) | 2.46× (2.42–2.49) | 2.46× (2.43–2.50) | 0.95× (0.94–0.97) | 1.60× (1.58–1.63) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.84–3.07) | 3.19× (3.17–3.21) | 3.83× (3.79–3.86) | 4.39× (4.36–4.42) | 4.83× (4.78–4.88) | 2.98× (2.96–3.00) | 2.46× (2.44–2.48) | 2.29× (2.27–2.31) | 3.02× (2.90–3.15) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.30–2.40) | 2.59× (2.52–2.68) | 3.48× (3.38–3.58) | 3.44× (3.36–3.53) | 3.75× (3.65–3.85) | 2.21× (2.16–2.26) | 1.82× (1.78–1.87) | 1.69× (1.66–1.73) | 2.24× (2.13–2.35) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.12× (2.03–2.22) | 1.77× (1.69–1.87) | 2.33× (2.23–2.43) | 2.12× (2.02–2.23) | 2.21× (2.11–2.31) | 1.13× (1.08–1.18) | 0.93× (0.89–0.97) | 0.86× (0.83–0.90) | 1.14× (1.06–1.23) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.55× (1.54–1.56) | 2.87× (2.86–2.89) | 2.65× (2.62–2.68) | 2.79× (2.77–2.81) | 3.11× (3.09–3.14) | 3.33× (3.31–3.35) | 3.42× (3.40–3.45) | 1.41× (1.40–1.42) | 1.55× (1.52–1.57) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.41–1.49) | 2.73× (2.65–2.81) | 2.43× (2.36–2.51) | 3.29× (3.19–3.39) | 2.84× (2.76–2.93) | 2.97× (2.88–3.07) | 3.06× (2.96–3.15) | 1.26× (1.23–1.30) | 1.38× (1.34–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.71× (1.67–1.75) | 2.68× (2.60–2.77) | 2.26× (2.21–2.31) | 3.07× (2.98–3.17) | 2.96× (2.85–3.07) | 2.29× (2.24–2.34) | 2.36× (2.30–2.41) | 0.97× (0.95–0.99) | 1.06× (1.03–1.10) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.68× (1.65–1.71) | 3.26× (3.23–3.29) | 2.88× (2.83–2.93) | 3.02× (2.99–3.05) | 3.41× (3.32–3.51) | 3.99× (3.96–4.03) | 4.29× (4.25–4.32) | 1.69× (1.66–1.73) | 1.94× (1.91–1.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.57× (1.55–1.59) | 3.10× (3.05–3.14) | 2.66× (2.62–2.71) | 3.69× (3.65–3.74) | 3.10× (3.06–3.14) | 3.59× (3.56–3.62) | 3.86× (3.81–3.90) | 1.52× (1.50–1.55) | 1.74× (1.72–1.77) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.81–1.88) | 2.96× (2.91–3.01) | 2.36× (2.32–2.40) | 3.33× (3.24–3.42) | 3.09× (3.05–3.13) | 2.66× (2.62–2.69) | 2.85× (2.82–2.89) | 1.13× (1.10–1.16) | 1.29× (1.27–1.31) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.81) | 2.96× (2.91–3.00) | 4.14× (4.08–4.19) | 3.40× (3.37–3.43) | 7.22× (7.09–7.35) | 2.54× (2.52–2.57) | 2.59× (2.56–2.62) | 1.16× (1.15–1.18) | 1.62× (1.60–1.65) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.21× (2.18–2.25) | 3.98× (3.94–4.02) | 2.68× (2.64–2.71) | 5.51× (5.38–5.65) | 1.95× (1.92–1.97) | 1.98× (1.96–2.01) | 0.89× (0.88–0.91) | 1.24× (1.23–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.45× (2.41–2.49) | 3.98× (3.90–4.05) | 2.75× (2.71–2.79) | 5.59× (5.48–5.69) | 1.97× (1.94–2.01) | 2.01× (1.97–2.05) | 0.90× (0.88–0.92) | 1.26× (1.24–1.29) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.26–2.31) | 4.50× (4.43–4.56) | 5.02× (4.92–5.12) | 5.42× (5.36–5.47) | 5.50× (5.44–5.56) | 5.36× (5.24–5.47) | 5.24× (5.18–5.29) | 1.91× (1.85–1.97) | 2.09× (2.05–2.14) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.76× (1.73–1.79) | 3.46× (3.36–3.57) | 3.85× (3.79–3.91) | 4.51× (4.44–4.59) | 4.12× (4.04–4.21) | 3.89× (3.82–3.97) | 3.81× (3.72–3.89) | 1.39× (1.36–1.41) | 1.52× (1.47–1.57) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.72–1.83) | 2.74× (2.69–2.79) | 3.10× (3.06–3.15) | 3.40× (3.32–3.49) | 3.25× (3.19–3.32) | 2.43× (2.38–2.47) | 2.37× (2.32–2.42) | 0.86× (0.84–0.89) | 0.95× (0.92–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.57× (0.54–0.60) | 1.69× (1.69–1.70) | 1.37× (1.36–1.38) | 19.13× (19.08–19.18) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.53× (0.44–0.62) | 0.72× (0.69–0.74) | 0.62× (0.60–0.64) | 5.75× (5.55–5.96) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.33× (1.11–1.59) | 1.49× (1.47–1.52) | 1.31× (1.29–1.33) | 8.68× (8.57–8.80) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.32–0.33) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.80× (4.79–4.82) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.91× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.56–0.56) | 2.17× (2.15–2.18) | 0.86× (0.85–0.86) | 10.24× (10.18–10.30) | 0.86× (0.85–0.86) | 0.88× (0.87–0.89) | 0.94× (0.93–0.95) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.72) | 0.65× (0.60–0.71) | 1.64× (1.61–1.67) | 0.83× (0.81–0.85) | 5.94× (5.86–6.02) | 0.50× (0.49–0.50) | 0.51× (0.50–0.51) | 0.55× (0.54–0.55) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.65–0.72) | 0.72× (0.68–0.76) | 1.22× (1.16–1.27) | 0.75× (0.72–0.78) | 3.56× (3.41–3.73) | 0.29× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.29× (5.27–5.32) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.54× (0.54–0.55) | 0.46× (0.45–0.47) | 0.99× (0.98–1.00) | 0.79× (0.76–0.82) | 3.42× (3.38–3.46) | 0.22× (0.22–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.66–0.71) | 0.49× (0.47–0.50) | 0.93× (0.90–0.96) | 0.87× (0.83–0.90) | 2.71× (2.62–2.79) | 0.17× (0.16–0.17) | 0.17× (0.17–0.18) | 0.26× (0.25–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.85× (0.85–0.86) | 5.32× (5.30–5.34) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.40× (0.37–0.43) | 0.92× (0.91–0.93) | 0.78× (0.75–0.81) | 3.17× (3.12–3.21) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.65–0.66) | 0.48× (0.45–0.52) | 0.86× (0.85–0.86) | 0.87× (0.84–0.91) | 2.48× (2.46–2.49) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.27× (0.26–0.28) | 1.26× (1.25–1.26) | 0.91× (0.90–0.92) | 6.31× (6.28–6.34) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.08× (1.07–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.88–0.89) | 6.09× (6.07–6.12) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.88× (0.87–0.88) | 6.06× (6.04–6.08) | 0.41× (0.40–0.41) | 0.42× (0.41–0.43) | 1.03× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.04× (7.01–7.06) | 0.44× (0.44–0.45) | 0.46× (0.46–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.49–0.54) | 0.46× (0.42–0.50) | 1.16× (1.10–1.21) | 0.80× (0.77–0.83) | 3.84× (3.67–4.02) | 0.24× (0.23–0.25) | 0.25× (0.24–0.27) | 0.37× (0.36–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.52) | 0.49× (0.45–0.52) | 0.93× (0.90–0.96) | 0.75× (0.72–0.78) | 2.37× (2.31–2.44) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 751 | 1.34 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 958 | 1.97 | 1.48× (1.46–1.51) | 62% | 1.04× (1.03–1.05) | 1.07× (1.05–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,788 | 1.92 | 1.43× (1.42–1.45) | 59% | 1.28× (1.23–1.33) | 1.76× (1.73–1.79) |

**Best:** mibz2 at 4 threads (1,788 MB/s); lbzip2 at 4 threads (232 MB/s); pbz2 at 4 threads (337 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.18, lbzip2 1t 0.07, lbzip2 2t 0.28, lbzip2 4t 0.38, pbz2 1t 0.00, pbz2 2t 0.37, pbz2 4t 0.45. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.28 | 0.01 | 0.07 | 0.117 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.6% |
| MTF + RLE2 | 1.58 | 18.8% |
| T-vector build | 1.49 | 17.8% |
| walk (the one each build uses) | 4.22 | 50.4% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.37 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.392 | 1.065 | (in its total) | 2.73× (2.71–2.74) |  |
| walk | 1.063 | 2.072 | (in its total) | 1.96× (1.93–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.039 | 0.043 | (in its total) | 1.10× (1.08–1.12) |  |
| inverse BWT, total | 1.493 | 3.183 | 1.887 | 2.14× (2.11–2.16) | 1.26× (1.26–1.27) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 40m38s ± 4m50s |
| 4 threads | 17m07s ± 2m25s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m07s ± 1m26s |
| the scanner alone (its serial part) | 6m07s ± 26.3s |
| the workers alone, over 4 | 10m07s ± 1m26s |

At 4 threads the workers bound it. Per byte: the scanner 3.5 ns a byte of bz2, the workers 1.33 ns a byte of output at 4 threads (CPU, summed over them), 1.13 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

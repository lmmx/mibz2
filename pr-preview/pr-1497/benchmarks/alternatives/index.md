# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1497/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`5242d77`](<https://github.com/lmmx/mibz2/commit/5242d7748e56a9c21952297ee160fe90b4ea5769>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46204967886>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.377 s | 557 | 6.7 | 3.22× (3.21–3.23) | 7.38× (7.36–7.40) | 7.63× (7.59–7.67) | 8.71× (8.67–8.75) | 7.66× (7.62–7.70) | 8.01× (7.97–8.05) | 7.54× (7.51–7.58) | 2.39× (2.38–2.40) | 2.68× (2.66–2.70) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.209 s | 1,003 | 7.2 | 3.22× (3.04–3.42) | 6.72× (6.12–7.37) | 7.61× (6.96–8.31) | 8.04× (7.47–8.64) | 7.04× (6.49–7.63) | 13.77× (12.69–14.94) | 12.96× (11.94–14.07) | 4.10× (3.78–4.45) | 4.60× (4.24–5.00) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.174 s | 1,207 | 11.2 | 3.25× (3.18–3.33) | 4.87× (4.75–4.99) | 6.06× (5.92–6.21) | 5.90× (5.80–5.99) | 5.85× (5.73–5.98) | 17.34× (17.10–17.59) | 16.32× (16.04–16.61) | 5.17× (5.08–5.25) | 5.80× (5.68–5.92) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,266 | 3.2 | 0.64× (0.63–0.65) | 3.84× (3.78–3.89) | 5.13× (5.06–5.21) | 3.98× (3.92–4.04) | 6.79× (6.68–6.90) | 2.98× (2.93–3.02) | 2.98× (2.93–3.02) | 1.05× (1.03–1.07) | 2.35× (2.14–2.58) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,067 | 3.9 | 0.51× (0.50–0.52) | 2.73× (2.69–2.77) | 5.46× (5.39–5.54) | 3.39× (3.34–3.45) | 5.66× (5.57–5.75) | 2.53× (2.50–2.57) | 2.53× (2.49–2.57) | 0.89× (0.88–0.91) | 2.00× (1.82–2.19) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,053 | 3.9 | 0.51× (0.51–0.52) | 2.71× (2.69–2.74) | 5.42× (5.37–5.48) | 3.37× (3.33–3.41) | 5.73× (5.66–5.80) | 2.51× (2.48–2.53) | 2.51× (2.48–2.53) | 0.89× (0.87–0.90) | 1.98× (1.79–2.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 838 | 4.7 | 3.08× (3.04–3.12) | 3.49× (3.47–3.51) | 4.32× (4.14–4.50) | 4.64× (4.61–4.67) | 5.05× (5.01–5.09) | 3.14× (3.12–3.17) | 2.57× (2.56–2.58) | 2.35× (2.33–2.36) | 3.47× (3.45–3.49) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,240 | 6.0 | 2.42× (2.21–2.65) | 3.17× (2.87–3.51) | 4.64× (4.21–5.12) | 3.88× (3.55–4.24) | 5.52× (5.06–6.02) | 4.46× (4.10–4.86) | 3.65× (3.36–3.97) | 3.33× (3.06–3.63) | 4.93× (4.53–5.36) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,117 | 11.8 | 2.10× (2.00–2.20) | 2.08× (1.86–2.33) | 3.44× (3.15–3.75) | 2.60× (2.47–2.74) | 4.57× (4.40–4.75) | 4.15× (4.00–4.31) | 3.40× (3.27–3.53) | 3.10× (2.99–3.22) | 4.59× (4.41–4.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.5 | 1.50× (1.49–1.51) | 2.93× (2.91–2.96) | 2.63× (2.60–2.67) | 2.74× (2.74–2.75) | 3.05× (3.04–3.07) | 3.26× (3.25–3.27) | 3.30× (3.24–3.35) | 1.36× (1.35–1.36) | 1.52× (1.49–1.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 52.7 | 1.45× (1.35–1.56) | 2.75× (2.67–2.83) | 2.60× (2.54–2.67) | 3.42× (3.36–3.48) | 3.19× (3.13–3.25) | 5.37× (5.29–5.46) | 5.43× (5.29–5.57) | 2.23× (2.20–2.27) | 2.49× (2.44–2.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 68.0 | 1.52× (1.49–1.55) | 2.39× (2.33–2.46) | 2.48× (2.35–2.61) | 3.02× (2.96–3.08) | 3.33× (3.27–3.39) | 6.79× (6.68–6.91) | 6.87× (6.71–7.02) | 2.82× (2.78–2.87) | 3.15× (3.08–3.23) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.8 | 1.64× (1.63–1.65) | 3.31× (3.27–3.34) | 2.88× (2.86–2.90) | 3.04× (3.02–3.06) | 3.42× (3.30–3.54) | 4.01× (3.99–4.03) | 4.20× (4.17–4.23) | 1.61× (1.60–1.63) | 1.94× (1.92–1.95) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.067 s | 142 | 48.1 | 1.58× (1.41–1.76) | 2.96× (2.85–3.07) | 2.71× (2.63–2.80) | 3.84× (3.72–3.96) | 3.30× (3.20–3.41) | 6.48× (6.27–6.69) | 6.79× (6.58–7.00) | 2.61× (2.53–2.69) | 3.13× (3.03–3.23) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 176 | 65.3 | 1.61× (1.56–1.65) | 2.59× (2.51–2.68) | 2.55× (2.47–2.64) | 3.47× (3.38–3.57) | 3.25× (3.16–3.35) | 8.00× (7.79–8.21) | 8.38× (8.17–8.59) | 3.22× (3.15–3.30) | 3.86× (3.77–3.95) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,005 | 4.3 | 0.75× (0.73–0.77) | 4.11× (4.08–4.14) | 5.18× (5.15–5.21) | 3.66× (3.63–3.68) | 7.89× (7.77–8.02) | 2.70× (2.69–2.72) | 2.74× (2.73–2.76) | 1.10× (1.10–1.11) | 2.07× (2.05–2.08) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 787 | 5.6 | 0.51× (0.50–0.51) | 2.44× (2.40–2.47) | 4.89× (4.82–4.97) | 2.90× (2.85–2.94) | 6.20× (6.09–6.32) | 2.13× (2.09–2.16) | 2.16× (2.13–2.19) | 0.87× (0.86–0.88) | 1.63× (1.60–1.65) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 787 | 5.5 | 0.51× (0.50–0.51) | 2.42× (2.39–2.45) | 4.86× (4.81–4.92) | 2.88× (2.85–2.91) | 6.16× (6.01–6.32) | 2.11× (2.08–2.14) | 2.14× (2.11–2.17) | 0.86× (0.85–0.88) | 1.61× (1.59–1.63) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 0.051 s | 302 | 12.6 | 2.12× (2.11–2.13) | 4.37× (4.35–4.40) | 4.77× (4.74–4.79) | 5.13× (5.10–5.16) | 5.23× (5.20–5.25) | 5.04× (4.99–5.10) | 4.90× (4.87–4.93) | 1.73× (1.72–1.74) | 1.98× (1.97–2.00) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 0.036 s | 432 | 16.5 | 1.60× (1.48–1.74) | 3.45× (3.21–3.72) | 3.95× (3.70–4.22) | 4.74× (4.33–5.18) | 4.50× (4.21–4.81) | 7.00× (6.59–7.43) | 6.80× (6.35–7.27) | 2.40× (2.25–2.57) | 2.75× (2.58–2.94) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 0.031 s | 491 | 25.4 | 1.67× (1.61–1.72) | 2.68× (2.56–2.81) | 3.36× (3.22–3.51) | 3.91× (3.79–4.03) | 4.19× (4.07–4.30) | 8.16× (7.96–8.37) | 7.93× (7.71–8.15) | 2.80× (2.73–2.88) | 3.21× (3.12–3.30) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.21× (3.20–3.22) | 7.33× (7.31–7.35) | 7.58× (7.55–7.62) | 8.67× (8.63–8.72) | 7.63× (7.59–7.67) | 7.98× (7.94–8.02) | 7.51× (7.48–7.54) | 2.38× (2.37–2.39) | 2.65× (2.64–2.67) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.07× (3.04–3.11) | 7.01× (6.93–7.09) | 7.27× (7.19–7.35) | 8.50× (8.43–8.58) | 7.16× (7.10–7.23) | 7.43× (7.35–7.50) | 6.99× (6.91–7.07) | 2.22× (2.19–2.24) | 2.47× (2.44–2.50) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.08× (2.97–3.18) | 5.23× (5.09–5.38) | 5.63× (5.48–5.78) | 6.40× (6.23–6.57) | 5.53× (5.38–5.68) | 4.82× (4.67–4.96) | 4.53× (4.42–4.66) | 1.44× (1.40–1.48) | 1.60× (1.56–1.65) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.24× (3.19–3.29) | 4.32× (4.24–4.41) | 3.70× (3.65–3.74) | 6.24× (6.15–6.34) | 2.79× (2.76–2.83) | 2.79× (2.75–2.83) | 1.05× (1.03–1.07) | 1.84× (1.81–1.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.54–0.56) | 2.58× (2.55–2.61) | 4.61× (4.56–4.67) | 3.11× (3.06–3.15) | 5.10× (5.02–5.17) | 2.32× (2.29–2.35) | 2.32× (2.29–2.35) | 0.87× (0.86–0.88) | 1.53× (1.51–1.54) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.54) | 2.86× (2.83–2.89) | 4.67× (4.61–4.74) | 3.14× (3.11–3.17) | 5.23× (5.17–5.29) | 2.34× (2.32–2.36) | 2.34× (2.32–2.36) | 0.88× (0.87–0.89) | 1.54× (1.53–1.56) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.94× (2.91–2.97) | 3.19× (3.18–3.20) | 3.83× (3.70–3.96) | 4.40× (4.38–4.42) | 4.78× (4.74–4.82) | 3.00× (2.98–3.02) | 2.47× (2.46–2.48) | 2.26× (2.25–2.27) | 2.97× (2.96–2.99) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.47× (2.42–2.52) | 2.73× (2.64–2.81) | 3.63× (3.55–3.71) | 3.63× (3.57–3.70) | 3.93× (3.85–4.02) | 2.36× (2.32–2.40) | 1.94× (1.90–1.97) | 1.77× (1.74–1.80) | 2.34× (2.29–2.38) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.10–2.28) | 1.86× (1.78–1.94) | 2.46× (2.37–2.55) | 2.23× (2.18–2.29) | 2.33× (2.25–2.41) | 1.21× (1.16–1.26) | 0.99× (0.96–1.03) | 0.91× (0.88–0.94) | 1.20× (1.15–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.49–1.50) | 2.82× (2.78–2.86) | 2.57× (2.52–2.61) | 2.71× (2.71–2.72) | 3.02× (3.01–3.03) | 3.22× (3.21–3.23) | 3.26× (3.21–3.31) | 1.35× (1.34–1.36) | 1.49× (1.48–1.49) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.40× (1.38–1.42) | 2.66× (2.64–2.69) | 2.37× (2.34–2.40) | 3.22× (3.19–3.26) | 2.78× (2.75–2.82) | 2.90× (2.87–2.94) | 2.93× (2.88–2.99) | 1.22× (1.20–1.23) | 1.34× (1.32–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.66× (1.62–1.70) | 2.55× (2.50–2.60) | 2.19× (2.14–2.24) | 2.96× (2.91–3.01) | 2.82× (2.78–2.86) | 2.26× (2.22–2.30) | 2.28× (2.22–2.35) | 0.95× (0.93–0.96) | 1.04× (1.03–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.63× (1.62–1.64) | 3.21× (3.19–3.23) | 2.80× (2.78–2.81) | 3.00× (2.99–3.02) | 3.38× (3.27–3.50) | 3.96× (3.94–3.98) | 4.15× (4.12–4.18) | 1.60× (1.59–1.62) | 1.86× (1.85–1.88) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.50–1.53) | 3.01× (2.98–3.05) | 2.58× (2.55–2.61) | 3.64× (3.56–3.72) | 3.04× (3.01–3.07) | 3.53× (3.49–3.57) | 3.70× (3.66–3.74) | 1.43× (1.42–1.44) | 1.66× (1.64–1.68) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.76× (1.69–1.84) | 2.80× (2.77–2.84) | 2.25× (2.22–2.27) | 3.21× (3.14–3.27) | 2.95× (2.90–2.99) | 2.61× (2.57–2.65) | 2.74× (2.70–2.77) | 1.06× (1.04–1.07) | 1.23× (1.21–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.77–0.78) | 2.86× (2.85–2.88) | 3.93× (3.90–3.96) | 3.29× (3.27–3.30) | 6.93× (6.83–7.02) | 2.47× (2.46–2.47) | 2.50× (2.49–2.51) | 1.09× (1.08–1.10) | 1.60× (1.58–1.61) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.16× (2.13–2.19) | 3.73× (3.69–3.78) | 2.60× (2.57–2.64) | 5.34× (5.26–5.43) | 1.89× (1.87–1.92) | 1.92× (1.90–1.94) | 0.84× (0.83–0.85) | 1.23× (1.20–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.54–0.55) | 2.37× (2.34–2.40) | 3.77× (3.73–3.82) | 2.65× (2.62–2.68) | 5.45× (5.33–5.57) | 1.93× (1.90–1.95) | 1.96× (1.93–1.98) | 0.85× (0.84–0.87) | 1.25× (1.23–1.27) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 2.09× (2.08–2.10) | 4.11× (4.08–4.15) | 4.56× (4.53–4.60) | 5.00× (4.97–5.03) | 5.09× (5.07–5.12) | 4.92× (4.86–4.97) | 4.77× (4.74–4.80) | 1.71× (1.70–1.72) | 1.91× (1.89–1.92) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 1.69× (1.64–1.74) | 3.32× (3.24–3.40) | 3.67× (3.58–3.77) | 4.36× (4.26–4.47) | 4.02× (3.91–4.13) | 3.77× (3.67–3.87) | 3.66× (3.57–3.75) | 1.31× (1.28–1.35) | 1.46× (1.43–1.50) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 1.76× (1.71–1.80) | 2.59× (2.53–2.65) | 2.96× (2.90–3.02) | 3.35× (3.29–3.41) | 3.17× (3.12–3.22) | 2.46× (2.41–2.50) | 2.38× (2.34–2.43) | 0.85× (0.84–0.87) | 0.95× (0.93–0.97) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.31–0.31) | 0.33× (0.31–0.34) | 0.97× (0.97–0.97) | 0.79× (0.78–0.80) | 11.00× (10.98–11.02) | 0.26× (0.26–0.26) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.54× (0.49–0.59) | 0.71× (0.69–0.73) | 0.60× (0.58–0.62) | 5.69× (5.51–5.87) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.37× (0.35–0.38) | 0.48× (0.40–0.57) | 0.66× (0.63–0.69) | 0.57× (0.55–0.60) | 3.80× (3.66–3.94) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.84–4.87) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.18× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.28–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.59) | 2.25× (2.24–2.26) | 0.88× (0.88–0.89) | 10.60× (10.56–10.64) | 0.87× (0.86–0.87) | 0.91× (0.90–0.92) | 0.99× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.72) | 0.68× (0.63–0.74) | 1.66× (1.63–1.70) | 0.84× (0.82–0.85) | 6.04× (5.92–6.16) | 0.49× (0.48–0.50) | 0.52× (0.50–0.53) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.68× (0.64–0.72) | 0.74× (0.67–0.82) | 1.23× (1.17–1.30) | 0.75× (0.71–0.80) | 3.61× (3.43–3.81) | 0.28× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.50) | 0.40× (0.38–0.42) | 0.88× (0.86–0.90) | 0.71× (0.69–0.73) | 3.06× (2.99–3.13) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.63–0.65) | 0.45× (0.44–0.46) | 0.86× (0.85–0.88) | 0.82× (0.80–0.83) | 2.52× (2.47–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.32) | 1.18× (1.18–1.18) | 0.83× (0.83–0.84) | 5.21× (5.20–5.22) | 0.32× (0.32–0.32) | 0.35× (0.35–0.35) | 0.53× (0.52–0.53) | 0.26× (0.26–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.49× (0.46–0.51) | 0.38× (0.34–0.41) | 0.85× (0.82–0.88) | 0.72× (0.69–0.75) | 2.92× (2.82–3.04) | 0.18× (0.17–0.19) | 0.20× (0.19–0.20) | 0.29× (0.28–0.31) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.61) | 0.48× (0.46–0.51) | 0.80× (0.79–0.80) | 0.80× (0.77–0.83) | 2.30× (2.28–2.32) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.26–0.29) | 1.28× (1.28–1.29) | 0.92× (0.91–0.93) | 6.42× (6.40–6.45) | 0.42× (0.42–0.42) | 0.45× (0.45–0.45) | 1.10× (1.10–1.11) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.14–6.17) | 0.40× (0.40–0.40) | 0.43× (0.43–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.52–1.54) | 0.74× (0.74–0.75) | 7.07× (7.05–7.10) | 0.43× (0.42–0.43) | 0.46× (0.46–0.47) | 0.70× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 37 MB | 0.46× (0.44–0.47) | 0.41× (0.38–0.44) | 1.02× (0.99–1.05) | 0.69× (0.67–0.71) | 3.40× (3.31–3.49) | 0.21× (0.20–0.21) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.16× (0.16–0.17) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.53) | 0.41× (0.39–0.43) | 0.93× (0.91–0.95) | 0.76× (0.73–0.79) | 2.40× (2.36–2.44) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 557 | 1.80 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,003 | 1.93 | 1.07× (1.06–1.09) | 86% | 1.03× (1.02–1.04) | 1.03× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,207 | 3.02 | 1.66× (1.61–1.70) | 54% | 1.18× (1.17–1.19) | 1.59× (1.56–1.61) |

**Best:** mibz2 at 4 threads (1,207 MB/s); lbzip2 at 4 threads (249 MB/s); pbz2 at 4 threads (370 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.04, lbzip2 1t 0.06, lbzip2 2t 0.29, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.42, pbz2 4t 0.53. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 14%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.48 | 0.01 | 0.08 | 0.174 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.80 | 9.6% |
| MTF + RLE2 | 1.48 | 17.8% |
| T-vector build | 1.48 | 17.9% |
| walk (the one each build uses) | 4.09 | 49.3% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.19 | 2.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.29 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.061 | (in its total) | 2.71× (2.71–2.72) |  |
| walk | 1.038 | 2.064 | (in its total) | 1.99× (1.98–2.00) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.038 | 0.040 | (in its total) | 1.06× (1.05–1.08) |  |
| inverse BWT, total | 1.467 | 3.165 | 1.892 | 2.16× (2.15–2.17) | 1.29× (1.29–1.29) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m52s ± 6m39s |
| 4 threads | 25m22s ± 3m35s |
| 4 threads, the sample's overlap gap as a fixed cost | 17m25s ± 2m33s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 17m25s ± 2m33s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 2.28 ns a byte of output at 4 threads (CPU, summed over them), 1.55 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 9 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,304,669 | 15,428,054 | \`2dd75e5a9751b501…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3695.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

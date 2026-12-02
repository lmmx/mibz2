# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2183/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`5732517`](<https://github.com/lmmx/mibz2/commit/5732517ad0209ef1f5803319ce15df8ad347cd6c>) (2026-12-02).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46793818122>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.373 s | 562 | 6.6 | 3.31× (3.29–3.33) | 7.56× (7.52–7.61) | 7.93× (7.83–8.04) | 9.01× (8.95–9.08) | 7.94× (7.86–8.03) | 8.20× (8.15–8.25) | 7.68× (7.61–7.74) | 2.46× (2.43–2.49) | 2.73× (2.70–2.75) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.212 s | 991 | 7.2 | 3.48× (3.28–3.69) | 6.87× (6.49–7.28) | 7.95× (7.53–8.39) | 8.25× (7.86–8.65) | 7.34× (6.99–7.70) | 14.05× (13.43–14.70) | 13.15× (12.59–13.74) | 4.21× (4.02–4.42) | 4.68× (4.48–4.88) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.176 s | 1,189 | 11.6 | 3.43× (3.37–3.49) | 5.00× (4.88–5.13) | 6.30× (6.13–6.47) | 6.06× (5.93–6.20) | 6.05× (5.80–6.31) | 17.11× (16.84–17.39) | 16.01× (15.75–16.29) | 5.13× (5.00–5.27) | 5.69× (5.61–5.78) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,282 | 3.2 | 0.66× (0.65–0.68) | 3.95× (3.89–4.01) | 5.25× (5.17–5.34) | 4.16× (4.10–4.21) | 7.28× (7.18–7.39) | 3.06× (3.02–3.11) | 3.07× (3.03–3.12) | 1.18× (1.11–1.26) | 2.28× (2.05–2.53) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,102 | 3.8 | 0.54× (0.51–0.57) | 2.83× (2.74–2.92) | 5.70× (5.47–5.94) | 3.55× (3.44–3.67) | 6.07× (5.89–6.26) | 2.62× (2.54–2.71) | 2.63× (2.55–2.72) | 1.01× (0.93–1.10) | 1.95× (1.77–2.15) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,070 | 3.9 | 0.52× (0.51–0.53) | 2.75× (2.68–2.82) | 5.68× (5.33–6.05) | 3.48× (3.41–3.55) | 6.01× (5.85–6.18) | 2.55× (2.49–2.61) | 2.55× (2.49–2.62) | 0.98× (0.93–1.03) | 1.89× (1.69–2.12) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 832 | 4.8 | 3.06× (3.02–3.09) | 3.46× (3.42–3.50) | 4.35× (4.23–4.48) | 4.66× (4.58–4.73) | 5.17× (5.11–5.23) | 3.12× (3.08–3.16) | 2.56× (2.53–2.59) | 2.37× (2.34–2.40) | 3.45× (3.41–3.48) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,150 | 6.4 | 2.17× (1.86–2.53) | 2.68× (2.20–3.26) | 4.24× (3.64–4.94) | 3.53× (2.71–4.60) | 4.85× (3.94–5.96) | 3.83× (3.15–4.67) | 3.15× (2.58–3.84) | 2.92× (2.39–3.55) | 4.24× (3.48–5.16) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,062 | 12.7 | 2.06× (1.94–2.18) | 2.06× (1.91–2.22) | 3.18× (2.96–3.42) | 2.38× (2.27–2.49) | 4.46× (4.22–4.72) | 3.86× (3.66–4.06) | 3.17× (3.01–3.33) | 2.93× (2.79–3.08) | 4.26× (4.06–4.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.8 | 1.52× (1.50–1.54) | 2.92× (2.88–2.95) | 2.62× (2.58–2.65) | 2.73× (2.70–2.76) | 3.10× (3.06–3.14) | 3.28× (3.23–3.33) | 3.28× (3.24–3.33) | 1.37× (1.36–1.39) | 1.57× (1.54–1.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.063 s | 128 | 53.7 | 1.41× (1.38–1.43) | 2.71× (2.63–2.78) | 2.62× (2.54–2.69) | 3.50× (3.34–3.66) | 3.17× (3.11–3.22) | 5.31× (5.22–5.40) | 5.31× (5.23–5.39) | 2.22× (2.18–2.26) | 2.54× (2.47–2.62) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 68.9 | 1.52× (1.47–1.56) | 2.49× (2.40–2.58) | 2.45× (2.34–2.57) | 3.02× (2.93–3.11) | 3.33× (3.23–3.43) | 6.72× (6.52–6.92) | 6.71× (6.52–6.91) | 2.81× (2.73–2.89) | 3.22× (3.11–3.33) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 87 | 43.3 | 1.66× (1.65–1.67) | 3.32× (3.28–3.36) | 2.88× (2.84–2.91) | 3.00× (2.98–3.03) | 3.43× (3.39–3.47) | 4.00× (3.98–4.03) | 4.23× (4.18–4.27) | 1.68× (1.64–1.72) | 1.96× (1.93–1.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.067 s | 144 | 48.7 | 1.50× (1.44–1.57) | 3.10× (2.97–3.23) | 2.76× (2.67–2.86) | 4.14× (3.89–4.41) | 3.37× (3.28–3.46) | 6.52× (6.35–6.69) | 6.88× (6.69–7.08) | 2.73× (2.60–2.87) | 3.19× (3.09–3.30) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 174 | 66.8 | 1.63× (1.58–1.69) | 2.61× (2.48–2.74) | 2.55× (2.50–2.59) | 3.50× (3.40–3.60) | 3.36× (3.29–3.43) | 7.95× (7.77–8.14) | 8.40× (8.19–8.62) | 3.34× (3.22–3.46) | 3.90× (3.80–4.00) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,036 | 4.2 | 0.77× (0.75–0.78) | 4.20× (4.11–4.29) | 5.26× (5.15–5.38) | 3.81× (3.72–3.90) | 8.30× (8.10–8.50) | 2.79× (2.72–2.85) | 2.81× (2.75–2.87) | 1.17× (1.15–1.19) | 2.11× (2.06–2.15) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 784 | 5.7 | 0.50× (0.50–0.51) | 2.42× (2.37–2.47) | 4.84× (4.73–4.94) | 2.92× (2.86–2.97) | 6.37× (6.21–6.52) | 2.12× (2.08–2.17) | 2.15× (2.10–2.19) | 0.89× (0.87–0.92) | 1.61× (1.57–1.64) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 790 | 5.5 | 0.52× (0.51–0.53) | 2.45× (2.40–2.50) | 4.89× (4.79–5.00) | 2.96× (2.90–3.02) | 6.51× (6.33–6.68) | 2.14× (2.11–2.18) | 2.17× (2.12–2.21) | 0.90× (0.88–0.93) | 1.62× (1.59–1.66) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 320 | 12.0 | 2.27× (2.24–2.30) | 4.57× (4.49–4.64) | 5.17× (5.06–5.28) | 5.51× (5.32–5.70) | 5.72× (5.56–5.88) | 5.36× (5.30–5.42) | 5.23× (5.17–5.30) | 1.89× (1.83–1.94) | 2.25× (2.22–2.27) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 422 | 17.1 | 1.68× (1.62–1.75) | 3.47× (3.33–3.61) | 4.32× (4.16–4.48) | 4.98× (4.50–5.51) | 4.78× (4.61–4.95) | 7.05× (6.85–7.27) | 6.89× (6.67–7.10) | 2.48× (2.38–2.58) | 2.96× (2.87–3.05) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.035 s | 461 | 26.9 | 1.67× (1.59–1.75) | 2.63× (2.44–2.84) | 3.43× (3.31–3.55) | 3.67× (3.55–3.79) | 4.07× (3.90–4.24) | 7.69× (7.43–7.95) | 7.50× (7.25–7.77) | 2.70× (2.61–2.80) | 3.22× (3.11–3.33) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.30× (3.27–3.32) | 7.52× (7.47–7.57) | 7.88× (7.78–7.99) | 8.98× (8.91–9.04) | 7.91× (7.82–7.99) | 8.16× (8.12–8.21) | 7.64× (7.58–7.70) | 2.45× (2.42–2.49) | 2.71× (2.69–2.73) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.16× (3.10–3.22) | 6.99× (6.94–7.05) | 7.36× (7.26–7.46) | 8.57× (8.49–8.65) | 7.30× (7.17–7.43) | 7.43× (7.36–7.50) | 6.96× (6.91–7.00) | 2.23× (2.19–2.27) | 2.46× (2.45–2.48) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.21× (3.10–3.31) | 5.24× (5.12–5.35) | 5.68× (5.51–5.84) | 6.29× (6.17–6.42) | 5.58× (5.34–5.83) | 4.59× (4.51–4.67) | 4.30× (4.21–4.39) | 1.38× (1.34–1.42) | 1.52× (1.49–1.55) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.71) | 3.36× (3.31–3.41) | 4.49× (4.44–4.54) | 3.84× (3.80–3.88) | 6.65× (6.57–6.74) | 2.86× (2.82–2.90) | 2.87× (2.83–2.91) | 1.17× (1.09–1.26) | 1.88× (1.85–1.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.55–0.61) | 2.66× (2.59–2.74) | 4.91× (4.72–5.10) | 3.23× (3.14–3.32) | 5.42× (5.27–5.57) | 2.38× (2.31–2.45) | 2.39× (2.32–2.46) | 0.98× (0.90–1.06) | 1.56× (1.52–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.53–0.56) | 2.91× (2.83–2.99) | 4.93× (4.59–5.29) | 3.22× (3.16–3.28) | 5.45× (5.31–5.60) | 2.36× (2.31–2.42) | 2.37× (2.32–2.42) | 0.97× (0.91–1.03) | 1.55× (1.51–1.59) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.91× (2.88–2.95) | 3.18× (3.14–3.21) | 3.88× (3.75–4.02) | 4.41× (4.33–4.49) | 4.89× (4.84–4.93) | 2.98× (2.94–3.01) | 2.45× (2.43–2.48) | 2.28× (2.25–2.30) | 2.98× (2.96–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.27–2.44) | 2.56× (2.44–2.68) | 3.46× (3.33–3.59) | 3.42× (3.28–3.56) | 3.74× (3.56–3.92) | 2.20× (2.11–2.30) | 1.81× (1.74–1.89) | 1.68× (1.62–1.76) | 2.21× (2.12–2.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.11× (2.01–2.22) | 1.79× (1.71–1.86) | 2.34× (2.25–2.43) | 2.16× (2.06–2.27) | 2.25× (2.15–2.34) | 1.13× (1.09–1.18) | 0.93× (0.90–0.97) | 0.87× (0.83–0.90) | 1.13× (1.10–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.49–1.53) | 2.81× (2.78–2.84) | 2.56× (2.53–2.59) | 2.70× (2.67–2.73) | 3.07× (3.03–3.11) | 3.24× (3.20–3.29) | 3.24× (3.20–3.29) | 1.37× (1.35–1.38) | 1.51× (1.49–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.43) | 2.64× (2.61–2.67) | 2.36× (2.33–2.38) | 3.21× (3.16–3.27) | 2.80× (2.76–2.84) | 2.89× (2.87–2.91) | 2.89× (2.86–2.91) | 1.22× (1.20–1.23) | 1.34× (1.33–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.65–1.72) | 2.64× (2.55–2.73) | 2.23× (2.18–2.28) | 3.00× (2.94–3.07) | 2.90× (2.83–2.97) | 2.26× (2.22–2.29) | 2.26× (2.23–2.29) | 0.95× (0.94–0.96) | 1.05× (1.04–1.06) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.64–1.66) | 3.24× (3.20–3.28) | 2.81× (2.78–2.83) | 2.97× (2.94–2.99) | 3.39× (3.36–3.43) | 3.95× (3.93–3.98) | 4.17× (4.13–4.22) | 1.67× (1.63–1.71) | 1.89× (1.87–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.54× (1.51–1.57) | 3.03× (2.99–3.06) | 2.59× (2.57–2.61) | 3.69× (3.62–3.75) | 3.09× (3.05–3.13) | 3.52× (3.49–3.55) | 3.72× (3.68–3.75) | 1.49× (1.45–1.52) | 1.68× (1.66–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.71–1.83) | 2.81× (2.75–2.88) | 2.25× (2.20–2.30) | 3.21× (3.15–3.26) | 3.02× (2.92–3.11) | 2.56× (2.52–2.60) | 2.71× (2.66–2.75) | 1.08× (1.05–1.11) | 1.23× (1.21–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.79–0.82) | 2.92× (2.86–2.97) | 4.05× (3.99–4.12) | 3.39× (3.32–3.46) | 7.21× (7.06–7.36) | 2.52× (2.47–2.57) | 2.55× (2.50–2.59) | 1.15× (1.12–1.17) | 1.62× (1.59–1.65) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.14× (2.10–2.18) | 3.85× (3.78–3.92) | 2.60× (2.56–2.65) | 5.43× (5.30–5.56) | 1.88× (1.84–1.92) | 1.90× (1.86–1.94) | 0.85× (0.83–0.88) | 1.21× (1.18–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.41× (2.37–2.45) | 3.98× (3.90–4.05) | 2.71× (2.66–2.76) | 5.70× (5.55–5.86) | 1.95× (1.91–1.99) | 1.97× (1.93–2.01) | 0.89× (0.86–0.91) | 1.25× (1.22–1.28) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.23× (2.20–2.25) | 4.38× (4.33–4.44) | 4.94× (4.86–5.03) | 5.35× (5.18–5.54) | 5.56× (5.41–5.72) | 5.22× (5.16–5.27) | 5.09× (5.03–5.15) | 1.86× (1.81–1.91) | 2.04× (2.02–2.07) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.70× (1.66–1.73) | 3.28× (3.24–3.33) | 3.71× (3.64–3.77) | 4.38× (4.29–4.47) | 4.08× (4.01–4.16) | 3.69× (3.63–3.75) | 3.60× (3.54–3.66) | 1.31× (1.28–1.35) | 1.45× (1.42–1.47) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.72–1.83) | 2.74× (2.58–2.90) | 3.03× (2.92–3.15) | 3.36× (3.24–3.49) | 3.20× (3.10–3.29) | 2.35× (2.30–2.41) | 2.30× (2.24–2.36) | 0.84× (0.80–0.88) | 0.92× (0.90–0.94) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.36) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.41× (11.39–11.43) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.35) | 0.50× (0.42–0.59) | 0.71× (0.69–0.73) | 0.60× (0.58–0.61) | 5.67× (5.53–5.81) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 86 MB | 0.36× (0.34–0.37) | 0.53× (0.44–0.65) | 0.63× (0.61–0.66) | 0.55× (0.53–0.58) | 3.68× (3.52–3.85) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.68) | 0.58× (0.58–0.58) | 2.23× (2.22–2.23) | 0.88× (0.87–0.89) | 10.52× (10.49–10.54) | 0.86× (0.86–0.87) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.67–0.73) | 0.63× (0.57–0.71) | 1.67× (1.61–1.74) | 0.84× (0.81–0.88) | 6.07× (5.83–6.31) | 0.50× (0.48–0.52) | 0.52× (0.49–0.54) | 0.56× (0.54–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.65–0.73) | 0.71× (0.64–0.78) | 1.21× (1.16–1.27) | 0.75× (0.71–0.80) | 3.57× (3.38–3.77) | 0.28× (0.27–0.30) | 0.29× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.48× (0.47–0.50) | 0.37× (0.33–0.40) | 0.88× (0.86–0.90) | 0.71× (0.68–0.73) | 3.05× (2.97–3.13) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.65× (0.63–0.66) | 0.46× (0.45–0.47) | 0.87× (0.85–0.89) | 0.83× (0.81–0.85) | 2.53× (2.48–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.18× (5.17–5.19) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.50) | 0.35× (0.32–0.39) | 0.84× (0.81–0.87) | 0.72× (0.70–0.74) | 2.88× (2.78–2.98) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.59) | 0.47× (0.44–0.50) | 0.78× (0.77–0.79) | 0.80× (0.77–0.82) | 2.26× (2.23–2.29) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.29× (0.28–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.41× (6.39–6.43) | 0.42× (0.42–0.43) | 0.45× (0.45–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.24× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.90–0.90) | 6.15× (6.14–6.17) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.14–6.17) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.73× (0.72–0.74) | 7.03× (7.02–7.04) | 0.43× (0.42–0.43) | 0.45× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.49) | 0.41× (0.38–0.45) | 1.08× (1.04–1.11) | 0.73× (0.71–0.75) | 3.56× (3.48–3.65) | 0.22× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.47–0.51) | 0.44× (0.40–0.48) | 0.88× (0.85–0.91) | 0.73× (0.70–0.76) | 2.27× (2.20–2.33) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 562 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 991 | 1.95 | 1.10× (1.09–1.11) | 86% | 1.02× (1.00–1.04) | 1.05× (1.03–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,189 | 3.12 | 1.78× (1.74–1.81) | 52% | 1.24× (1.19–1.28) | 1.73× (1.67–1.79) |

**Best:** mibz2 at 4 threads (1,189 MB/s); lbzip2 at 4 threads (239 MB/s); pbz2 at 4 threads (341 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.00, lbzip2 1t 0.07, lbzip2 2t 0.25, lbzip2 4t 0.35, pbz2 1t 0.00, pbz2 2t 0.43, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.52 | 0.01 | 0.07 | 0.176 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3717 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 52.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 8.6% |
| MTF + RLE2 | 1.59 | 18.7% |
| T-vector build | 1.52 | 17.9% |
| walk (the one each build uses) | 4.26 | 50.3% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.47 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.392 | 1.064 | (in its total) | 2.69× (2.66–2.72) |  |
| walk | 1.092 | 2.053 | (in its total) | 1.85× (1.82–1.89) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.048 | (in its total) | 1.01× (0.96–1.07) |  |
| inverse BWT, total | 1.528 | 3.164 | 1.900 | 2.04× (2.01–2.08) | 1.23× (1.21–1.25) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m01s ± 6m34s |
| 4 threads | 25m54s ± 3m40s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m01s ± 2m43s |
| the scanner alone (its serial part) | 7m16s ± 0.00s |
| the workers alone, over 4 | 19m01s ± 2m43s |

At 4 threads the workers bound it. Per byte: the scanner 4.2 ns a byte of bz2, the workers 2.49 ns a byte of output at 4 threads (CPU, summed over them), 1.53 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3716.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

The latest record: [`1fa1785`](<https://github.com/lmmx/mibz2/commit/1fa17851f38d53c41e0a2b89415af7a80e8ee427>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49428304856>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.367 s | 572 | 4.8 | 3.78× (3.75–3.82) | 8.56× (8.48–8.65) | 9.15× (9.06–9.23) | 10.11× (10.02–10.20) | 9.17× (9.07–9.27) | 9.54× (9.43–9.65) | 9.25× (9.16–9.35) | 2.97× (2.95–3.00) | 2.63× (2.61–2.65) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.228 s | 920 | 5.6 | 3.43× (3.36–3.50) | 7.32× (7.16–7.48) | 8.74× (8.55–8.93) | 8.71× (8.53–8.90) | 7.93× (7.75–8.11) | 15.49× (15.16–15.82) | 15.03× (14.71–15.35) | 4.83× (4.72–4.94) | 4.27× (4.17–4.37) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.184 s | 1,140 | 9.0 | 3.53× (3.46–3.61) | 6.53× (6.45–6.61) | 7.75× (7.67–7.82) | 7.60× (7.52–7.68) | 7.42× (7.33–7.51) | 19.22× (18.97–19.48) | 18.66× (18.41–18.90) | 5.99× (5.93–6.06) | 5.30× (5.24–5.37) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,338 | 2.2 | 0.70× (0.69–0.72) | 3.41× (3.33–3.48) | 4.85× (4.74–4.95) | 4.09× (4.00–4.17) | 7.07× (6.87–7.29) | 3.08× (3.01–3.16) | 3.13× (3.05–3.20) | 1.26× (1.23–1.29) | 1.38× (1.35–1.41) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,166 | 2.6 | 0.54× (0.53–0.56) | 2.95× (2.87–3.04) | 5.95× (5.78–6.13) | 3.55× (3.46–3.64) | 6.03× (5.90–6.16) | 2.67× (2.60–2.75) | 2.71× (2.64–2.78) | 1.09× (1.06–1.12) | 1.20× (1.16–1.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,124 | 2.7 | 0.53× (0.52–0.54) | 2.90× (2.85–2.96) | 5.85× (5.73–5.97) | 3.51× (3.46–3.57) | 5.97× (5.85–6.09) | 2.62× (2.57–2.67) | 2.66× (2.62–2.70) | 1.07× (1.05–1.10) | 1.17× (1.15–1.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 671 | 4.2 | 3.08× (3.04–3.11) | 3.50× (3.46–3.53) | 4.24× (4.19–4.28) | 4.55× (4.50–4.60) | 5.03× (4.97–5.10) | 3.36× (3.32–3.39) | 3.11× (3.08–3.14) | 2.22× (2.19–2.25) | 2.30× (2.18–2.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,018 | 5.3 | 2.50× (2.27–2.74) | 3.13× (2.86–3.43) | 4.38× (3.95–4.86) | 3.94× (3.48–4.46) | 5.20× (4.79–5.65) | 4.93× (4.55–5.33) | 4.57× (4.22–4.94) | 3.25× (3.01–3.52) | 3.37× (3.08–3.70) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,013 | 9.5 | 2.00× (1.92–2.08) | 2.18× (2.11–2.25) | 3.23× (3.08–3.38) | 2.55× (2.45–2.65) | 4.40× (4.24–4.56) | 5.09× (4.92–5.25) | 4.72× (4.57–4.87) | 3.36× (3.24–3.48) | 3.48× (3.26–3.72) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.105 s | 76 | 36.0 | 1.50× (1.50–1.51) | 3.31× (3.28–3.34) | 3.05× (3.02–3.07) | 3.11× (3.10–3.13) | 3.46× (3.44–3.48) | 3.78× (3.76–3.80) | 3.86× (3.83–3.88) | 1.37× (1.37–1.38) | 1.36× (1.35–1.38) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 133 | 38.7 | 1.47× (1.41–1.54) | 3.27× (3.12–3.44) | 3.16× (3.02–3.31) | 3.92× (3.74–4.10) | 3.63× (3.46–3.80) | 6.42× (6.13–6.72) | 6.55× (6.28–6.84) | 2.33× (2.23–2.43) | 2.31× (2.20–2.43) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 162 | 52.4 | 1.63× (1.58–1.67) | 3.11× (3.02–3.21) | 3.10× (2.99–3.22) | 3.76× (3.66–3.86) | 3.76× (3.67–3.86) | 8.04× (7.83–8.25) | 8.20× (7.98–8.43) | 2.91× (2.84–2.99) | 2.90× (2.81–2.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.117 s | 82 | 33.4 | 1.55× (1.54–1.55) | 3.72× (3.70–3.74) | 3.14× (3.12–3.17) | 3.28× (3.27–3.30) | 3.70× (3.68–3.71) | 4.46× (4.45–4.47) | 4.71× (4.70–4.73) | 1.59× (1.58–1.59) | 1.65× (1.64–1.65) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 36.3 | 1.48× (1.44–1.51) | 3.53× (3.44–3.61) | 3.27× (3.19–3.36) | 4.36× (4.25–4.46) | 3.81× (3.75–3.87) | 7.75× (7.63–7.88) | 8.20× (8.07–8.32) | 2.76× (2.72–2.80) | 2.86× (2.81–2.91) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 173 | 50.4 | 1.63× (1.61–1.66) | 3.44× (3.35–3.53) | 3.20× (3.10–3.29) | 4.15× (4.07–4.23) | 3.73× (3.68–3.77) | 9.44× (9.30–9.57) | 9.98× (9.83–10.12) | 3.36× (3.31–3.40) | 3.48× (3.43–3.53) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,099 | 2.9 | 0.82× (0.80–0.85) | 3.34× (3.23–3.46) | 4.80× (4.62–4.98) | 3.77× (3.66–3.89) | 8.17× (7.92–8.42) | 2.89× (2.81–2.99) | 2.93× (2.84–3.02) | 1.24× (1.21–1.27) | 1.14× (1.10–1.18) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 826 | 3.9 | 0.51× (0.50–0.52) | 2.54× (2.49–2.60) | 5.17× (5.04–5.30) | 2.89× (2.82–2.96) | 6.22× (6.13–6.32) | 2.20× (2.16–2.24) | 2.23× (2.19–2.27) | 0.94× (0.92–0.96) | 0.87× (0.85–0.89) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 833 | 3.8 | 0.52× (0.51–0.53) | 2.59× (2.54–2.65) | 5.26× (5.14–5.37) | 2.96× (2.89–3.04) | 6.31× (6.18–6.44) | 2.24× (2.20–2.28) | 2.26× (2.23–2.30) | 0.96× (0.93–0.98) | 0.88× (0.86–0.90) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.053 s | 297 | 9.4 | 2.31× (2.30–2.32) | 4.84× (4.78–4.89) | 5.52× (5.49–5.56) | 5.58× (5.54–5.62) | 5.65× (5.62–5.68) | 5.80× (5.77–5.83) | 5.65× (5.62–5.68) | 1.86× (1.85–1.87) | 1.79× (1.72–1.85) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.038 s | 413 | 12.2 | 1.71× (1.54–1.89) | 3.60× (3.26–3.98) | 4.62× (4.20–5.08) | 4.63× (4.20–5.11) | 4.63× (4.20–5.09) | 7.72× (7.02–8.49) | 7.52× (6.83–8.27) | 2.47× (2.25–2.72) | 2.38× (2.12–2.67) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 494 | 18.9 | 1.85× (1.81–1.90) | 3.24× (3.15–3.33) | 4.25× (4.12–4.37) | 4.54× (4.40–4.67) | 4.66× (4.54–4.78) | 9.64× (9.48–9.81) | 9.39× (9.22–9.57) | 3.09× (3.03–3.15) | 2.97× (2.85–3.09) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.77× (3.73–3.81) | 8.51× (8.43–8.60) | 9.09× (9.01–9.17) | 10.07× (9.98–10.16) | 9.13× (9.03–9.23) | 9.50× (9.39–9.61) | 9.21× (9.12–9.31) | 2.96× (2.94–2.99) | 2.61× (2.58–2.63) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.29× (3.26–3.33) | 7.53× (7.43–7.63) | 8.27× (8.17–8.36) | 9.00× (8.90–9.10) | 7.82× (7.73–7.92) | 8.03× (7.93–8.13) | 7.79× (7.69–7.89) | 2.51× (2.48–2.54) | 2.20× (2.18–2.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.31× (3.26–3.36) | 6.76× (6.64–6.88) | 7.23× (7.13–7.34) | 7.88× (7.75–8.01) | 7.00× (6.87–7.13) | 5.07× (4.98–5.16) | 4.92× (4.83–5.01) | 1.58× (1.55–1.61) | 1.39× (1.36–1.42) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.71–0.75) | 3.08× (3.02–3.15) | 4.19× (4.10–4.29) | 3.75× (3.67–3.84) | 6.43× (6.24–6.62) | 2.86× (2.79–2.94) | 2.90× (2.82–2.97) | 1.23× (1.20–1.27) | 0.88× (0.87–0.90) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.60) | 2.68× (2.62–2.73) | 5.16× (5.08–5.25) | 3.22× (3.16–3.28) | 5.41× (5.34–5.48) | 2.44× (2.39–2.49) | 2.47× (2.43–2.52) | 1.05× (1.03–1.07) | 0.75× (0.74–0.77) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 3.03× (2.94–3.12) | 5.13× (5.06–5.21) | 3.25× (3.20–3.30) | 5.45× (5.34–5.55) | 2.45× (2.40–2.49) | 2.48× (2.44–2.52) | 1.06× (1.03–1.08) | 0.75× (0.74–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.96× (2.92–3.00) | 3.24× (3.22–3.27) | 3.81× (3.78–3.84) | 4.35× (4.31–4.39) | 4.81× (4.76–4.87) | 3.23× (3.20–3.26) | 3.00× (2.97–3.02) | 2.15× (2.12–2.18) | 2.05× (2.02–2.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.53× (2.47–2.58) | 2.83× (2.74–2.92) | 3.43× (3.35–3.51) | 3.60× (3.54–3.67) | 3.99× (3.90–4.08) | 2.60× (2.55–2.65) | 2.41× (2.38–2.45) | 1.73× (1.70–1.77) | 1.65× (1.62–1.68) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.10× (2.04–2.15) | 1.88× (1.84–1.93) | 2.35× (2.29–2.42) | 2.29× (2.24–2.35) | 2.40× (2.34–2.46) | 1.44× (1.41–1.48) | 1.34× (1.31–1.37) | 0.96× (0.94–0.99) | 0.92× (0.89–0.94) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.49–1.50) | 3.25× (3.23–3.27) | 2.97× (2.96–2.98) | 3.08× (3.07–3.10) | 3.42× (3.40–3.44) | 3.74× (3.72–3.76) | 3.81× (3.79–3.84) | 1.37× (1.36–1.37) | 1.34× (1.33–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.45–1.47) | 3.19× (3.16–3.21) | 2.91× (2.89–2.93) | 3.68× (3.65–3.70) | 3.25× (3.23–3.27) | 3.47× (3.45–3.50) | 3.54× (3.52–3.57) | 1.27× (1.26–1.28) | 1.24× (1.24–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.69–1.78) | 3.26× (3.17–3.34) | 2.80× (2.74–2.87) | 3.60× (3.52–3.68) | 3.24× (3.16–3.32) | 2.55× (2.49–2.61) | 2.60× (2.54–2.66) | 0.93× (0.91–0.95) | 0.91× (0.89–0.94) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.53–1.54) | 3.62× (3.61–3.63) | 3.08× (3.07–3.10) | 3.25× (3.24–3.26) | 3.66× (3.64–3.67) | 4.41× (4.40–4.42) | 4.66× (4.64–4.67) | 1.58× (1.57–1.58) | 1.58× (1.57–1.58) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.47–1.49) | 3.50× (3.47–3.53) | 3.00× (2.98–3.02) | 4.03× (3.99–4.06) | 3.44× (3.42–3.46) | 4.06× (4.03–4.08) | 4.29× (4.27–4.31) | 1.45× (1.44–1.46) | 1.45× (1.44–1.46) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.74–1.81) | 3.56× (3.48–3.64) | 2.82× (2.77–2.87) | 3.81× (3.74–3.87) | 3.33× (3.26–3.39) | 2.91× (2.86–2.97) | 3.08× (3.02–3.14) | 1.04× (1.02–1.06) | 1.04× (1.02–1.06) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.82–0.89) | 2.88× (2.81–2.95) | 3.97× (3.86–4.07) | 3.34× (3.25–3.44) | 7.06× (6.86–7.26) | 2.60× (2.53–2.68) | 2.62× (2.55–2.70) | 1.20× (1.17–1.23) | 0.87× (0.85–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.55–0.58) | 2.11× (2.07–2.16) | 4.07× (3.98–4.16) | 2.60× (2.54–2.66) | 5.37× (5.29–5.45) | 1.97× (1.94–2.01) | 1.99× (1.95–2.02) | 0.91× (0.89–0.93) | 0.66× (0.65–0.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.42× (2.36–2.49) | 4.20× (4.13–4.27) | 2.72× (2.66–2.78) | 5.56× (5.45–5.68) | 2.05× (2.01–2.09) | 2.06× (2.03–2.10) | 0.94× (0.92–0.97) | 0.69× (0.68–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.26–2.28) | 4.63× (4.61–4.66) | 5.30× (5.26–5.33) | 5.44× (5.39–5.48) | 5.50× (5.47–5.54) | 5.65× (5.62–5.68) | 5.50× (5.47–5.53) | 1.83× (1.82–1.84) | 1.69× (1.68–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.83× (1.82–1.84) | 3.70× (3.66–3.73) | 4.43× (4.40–4.46) | 4.67× (4.64–4.69) | 4.30× (4.28–4.33) | 4.32× (4.29–4.36) | 4.21× (4.18–4.24) | 1.40× (1.39–1.41) | 1.29× (1.28–1.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.91× (1.86–1.97) | 3.33× (3.27–3.39) | 3.71× (3.64–3.77) | 3.99× (3.89–4.10) | 3.71× (3.65–3.78) | 2.82× (2.76–2.87) | 2.74× (2.70–2.79) | 0.91× (0.90–0.93) | 0.84× (0.83–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.33) | 0.28× (0.27–0.30) | 1.01× (1.01–1.01) | 0.81× (0.80–0.81) | 11.38× (11.37–11.39) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.36× (0.35–0.37) | 0.56× (0.49–0.64) | 0.73× (0.71–0.76) | 0.63× (0.61–0.65) | 5.89× (5.69–6.09) | 0.15× (0.14–0.15) | 0.15× (0.14–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.35–0.38) | 0.51× (0.43–0.61) | 0.64× (0.61–0.67) | 0.58× (0.55–0.60) | 3.78× (3.63–3.93) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.18× (0.18–0.19) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.83–4.84) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.80–4.81) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.92–0.93) | 4.79× (4.79–4.80) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.69–0.70) | 0.57× (0.57–0.58) | 2.22× (2.21–2.22) | 0.86× (0.85–0.87) | 10.46× (10.44–10.49) | 0.87× (0.87–0.88) | 0.90× (0.90–0.90) | 0.97× (0.97–0.98) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.74× (0.68–0.82) | 1.68× (1.63–1.74) | 0.86× (0.83–0.89) | 6.11× (5.91–6.32) | 0.51× (0.49–0.53) | 0.52× (0.51–0.54) | 0.57× (0.55–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.65–0.69) | 0.72× (0.66–0.78) | 1.19× (1.15–1.23) | 0.75× (0.72–0.77) | 3.56× (3.46–3.68) | 0.29× (0.28–0.30) | 0.29× (0.29–0.30) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.15× (1.15–1.16) | 0.73× (0.72–0.73) | 5.11× (5.10–5.12) | 0.33× (0.33–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.49–0.52) | 0.39× (0.36–0.43) | 0.90× (0.87–0.93) | 0.71× (0.67–0.75) | 3.11× (3.01–3.21) | 0.20× (0.19–0.21) | 0.21× (0.20–0.21) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.63–0.65) | 0.46× (0.45–0.47) | 0.87× (0.85–0.88) | 0.81× (0.79–0.83) | 2.53× (2.49–2.57) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.82× (0.82–0.83) | 5.16× (5.15–5.17) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.46× (0.44–0.48) | 0.35× (0.32–0.38) | 0.82× (0.78–0.85) | 0.69× (0.65–0.73) | 2.80× (2.68–2.92) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 56 MB | 0.58× (0.57–0.60) | 0.46× (0.43–0.48) | 0.78× (0.77–0.79) | 0.80× (0.77–0.83) | 2.26× (2.22–2.30) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.46× (0.45–0.46) | 0.25× (0.24–0.27) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.38× (6.37–6.39) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.90× (0.90–0.91) | 6.11× (6.09–6.14) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.89–0.90) | 6.08× (6.06–6.11) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.41× (0.41–0.42) | 1.52× (1.51–1.52) | 0.73× (0.73–0.74) | 7.02× (6.99–7.05) | 0.44× (0.43–0.44) | 0.46× (0.46–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.48–0.49) | 0.39× (0.36–0.43) | 1.07× (1.06–1.09) | 0.73× (0.72–0.74) | 3.57× (3.54–3.61) | 0.22× (0.22–0.22) | 0.24× (0.23–0.24) | 0.35× (0.35–0.35) | 0.17× (0.17–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.50× (0.49–0.52) | 0.46× (0.42–0.50) | 0.90× (0.88–0.93) | 0.74× (0.71–0.77) | 2.32× (2.28–2.36) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 572 | 1.76 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 920 | 2.08 | 1.18× (1.17–1.19) | 81% | 1.05× (1.03–1.06) | 1.03× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,140 | 3.33 | 1.87× (1.84–1.91) | 50% | 1.49× (1.48–1.50) | 1.65× (1.64–1.66) |

**Best:** mibz2 at 4 threads (1,140 MB/s); lbzip2 at 4 threads (176 MB/s); pbz2 at 4 threads (326 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 0.97, lbzip2 1t 0.04, lbzip2 2t 0.23, lbzip2 4t 0.27, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.54 | 0.02 | 0.08 | 0.184 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.0% |
| MTF + RLE2 | 1.11 | 15.2% |
| T-vector build | 1.08 | 14.8% |
| walk (the one each build uses) | 4.38 | 59.8% |
| of which: segment assembly | 0.22 | 3.0% |
| RLE1 | 0.13 | 1.8% |
| CRC | 0.10 | 1.3% |
| **total** | 7.32 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.378 | 0.938 | (in its total) | 2.48× (2.47–2.49) |  |
| walk | 1.528 | 2.911 | (in its total) | 1.90× (1.89–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.082 | 0.075 | (in its total) | 0.92× (0.92–0.93) |  |
| inverse BWT, total | 1.988 | 3.923 | 2.026 | 1.97× (1.96–1.98) | 1.02× (1.01–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m33s ± 6m34s |
| 4 threads | 26m34s ± 3m44s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m41s ± 2m48s |
| the scanner alone (its serial part) | 6m50s ± 30.2s |
| the workers alone, over 4 | 19m41s ± 2m48s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.58 ns a byte of output at 4 threads (CPU, summed over them), 1.53 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

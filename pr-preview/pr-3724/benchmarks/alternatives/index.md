# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3724/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`9ae0279`](<https://github.com/lmmx/mibz2/commit/9ae0279b72828267fe73b0e046a3d1eacff40168>) (2026-12-19).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50488148358>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.368 s | 569 | 4.3 | 4.09× (4.07–4.12) | 9.30× (9.27–9.33) | 9.54× (9.51–9.58) | 10.43× (10.38–10.47) | 9.35× (9.31–9.38) | 10.22× (10.18–10.27) | 9.42× (9.38–9.46) | 3.00× (2.99–3.01) | 3.51× (3.49–3.52) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.262 s | 802 | 5.9 | 3.18× (3.05–3.32) | 6.78× (6.37–7.21) | 7.66× (7.28–8.06) | 7.58× (7.16–8.03) | 6.89× (6.50–7.31) | 13.94× (13.16–14.77) | 12.85× (12.12–13.61) | 4.09× (3.86–4.33) | 4.78× (4.52–5.05) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.152 s | 1,383 | 6.2 | 4.62× (4.57–4.68) | 7.00× (6.86–7.14) | 8.75× (8.54–8.96) | 7.96× (7.80–8.13) | 8.03× (7.89–8.16) | 24.83× (24.41–25.26) | 22.88× (22.50–23.27) | 7.29× (7.16–7.42) | 8.51× (8.36–8.67) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,130 | 2.4 | 0.69× (0.68–0.70) | 4.20× (4.00–4.41) | 5.10× (5.04–5.16) | 4.08× (4.05–4.12) | 7.11× (7.03–7.20) | 3.42× (3.39–3.46) | 3.06× (3.03–3.09) | 1.15× (1.13–1.17) | 1.57× (1.39–1.77) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 935 | 3.0 | 0.55× (0.55–0.56) | 2.89× (2.85–2.94) | 5.86× (5.67–6.04) | 3.44× (3.39–3.50) | 5.87× (5.77–5.96) | 2.85× (2.81–2.90) | 2.55× (2.51–2.59) | 0.96× (0.94–0.98) | 1.31× (1.16–1.47) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 937 | 2.9 | 0.56× (0.55–0.56) | 2.91× (2.88–2.93) | 5.77× (5.63–5.91) | 3.53× (3.37–3.69) | 5.97× (5.90–6.06) | 2.86× (2.83–2.88) | 2.55× (2.53–2.57) | 0.96× (0.95–0.97) | 1.31× (1.17–1.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 660 | 3.9 | 3.10× (3.04–3.17) | 3.41× (3.34–3.48) | 4.38× (4.19–4.57) | 4.30× (4.22–4.39) | 4.65× (4.56–4.74) | 2.86× (2.80–2.92) | 2.37× (2.32–2.42) | 2.25× (2.21–2.30) | 3.40× (3.32–3.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 945 | 5.1 | 2.42× (2.29–2.57) | 3.03× (2.78–3.30) | 4.41× (4.16–4.66) | 3.82× (3.30–4.43) | 5.12× (4.90–5.35) | 4.08× (3.91–4.26) | 3.38× (3.23–3.53) | 3.21× (3.07–3.36) | 4.84× (4.64–5.05) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 856 | 10.0 | 2.02× (1.97–2.08) | 2.20× (2.07–2.33) | 3.27× (3.12–3.43) | 2.43× (2.26–2.60) | 4.35× (4.24–4.46) | 3.76× (3.67–3.85) | 3.11× (3.04–3.19) | 2.96× (2.88–3.04) | 4.46× (4.36–4.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.116 s | 69 | 36.1 | 1.53× (1.52–1.53) | 3.04× (3.00–3.07) | 2.71× (2.66–2.75) | 2.79× (2.78–2.80) | 3.21× (3.20–3.22) | 3.53× (3.51–3.54) | 3.50× (3.49–3.52) | 1.37× (1.36–1.37) | 1.58× (1.56–1.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.068 s | 117 | 39.7 | 1.49× (1.45–1.53) | 2.96× (2.90–3.03) | 2.78× (2.69–2.88) | 3.83× (3.54–4.14) | 3.43× (3.35–3.52) | 5.95× (5.80–6.10) | 5.91× (5.77–6.05) | 2.30× (2.25–2.36) | 2.66× (2.60–2.72) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.057 s | 140 | 55.0 | 1.58× (1.52–1.64) | 2.51× (2.45–2.57) | 2.49× (2.39–2.59) | 3.19× (2.98–3.41) | 3.38× (3.32–3.44) | 7.15× (7.02–7.28) | 7.10× (6.98–7.22) | 2.77× (2.72–2.82) | 3.19× (3.14–3.25) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.131 s | 73 | 33.9 | 1.63× (1.61–1.65) | 3.33× (3.30–3.36) | 2.77× (2.74–2.80) | 2.91× (2.88–2.94) | 3.39× (3.36–3.43) | 3.98× (3.93–4.02) | 4.22× (4.17–4.28) | 1.52× (1.50–1.53) | 1.85× (1.83–1.86) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.077 s | 125 | 37.8 | 1.53× (1.48–1.58) | 3.10× (3.03–3.17) | 2.78× (2.69–2.87) | 3.84× (3.75–3.92) | 3.47× (3.39–3.56) | 6.71× (6.54–6.88) | 7.12× (6.99–7.26) | 2.56× (2.50–2.62) | 3.11× (3.04–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.066 s | 145 | 54.7 | 1.63× (1.60–1.67) | 2.61× (2.50–2.74) | 2.50× (2.42–2.58) | 3.39× (3.31–3.47) | 3.17× (3.09–3.24) | 7.80× (7.64–7.96) | 8.28× (8.08–8.48) | 2.98× (2.92–3.03) | 3.62× (3.55–3.69) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 893 | 3.2 | 0.81× (0.80–0.82) | 3.70× (3.67–3.74) | 5.43× (5.39–5.47) | 3.79× (3.75–3.83) | 8.31× (8.24–8.38) | 3.09× (3.07–3.12) | 2.83× (2.80–2.85) | 1.19× (1.18–1.20) | 1.86× (1.85–1.88) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 697 | 4.2 | 0.56× (0.55–0.57) | 2.86× (2.81–2.91) | 4.92× (4.83–5.01) | 2.97× (2.90–3.04) | 6.39× (6.25–6.54) | 2.39× (2.34–2.43) | 2.18× (2.14–2.22) | 0.92× (0.90–0.93) | 1.44× (1.41–1.46) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 676 | 4.2 | 0.54× (0.53–0.56) | 2.77× (2.71–2.84) | 4.75× (4.64–4.86) | 2.87× (2.80–2.93) | 6.16× (6.00–6.31) | 2.31× (2.25–2.36) | 2.11× (2.06–2.16) | 0.89× (0.86–0.91) | 1.39× (1.36–1.42) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.058 s | 273 | 9.2 | 2.54× (2.49–2.59) | 5.04× (4.94–5.14) | 5.50× (5.36–5.63) | 5.53× (5.42–5.64) | 5.69× (5.57–5.81) | 6.22× (6.10–6.34) | 5.66× (5.56–5.77) | 1.91× (1.87–1.95) | 2.42× (2.37–2.47) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 356 | 13.0 | 1.91× (1.82–2.00) | 3.74× (3.60–3.89) | 4.45× (4.33–4.57) | 4.68× (4.46–4.90) | 4.74× (4.60–4.88) | 8.18× (7.96–8.40) | 7.45× (7.24–7.66) | 2.51× (2.44–2.58) | 3.19× (3.10–3.28) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 396 | 21.6 | 1.77× (1.71–1.83) | 2.61× (2.55–2.67) | 3.59× (3.48–3.71) | 3.72× (3.64–3.81) | 4.04× (3.95–4.13) | 9.08× (8.87–9.29) | 8.26× (8.09–8.44) | 2.79× (2.73–2.85) | 3.54× (3.46–3.61) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.08× (4.05–4.10) | 9.24× (9.21–9.27) | 9.48× (9.44–9.52) | 10.38× (10.33–10.42) | 9.30× (9.26–9.33) | 10.17× (10.13–10.22) | 9.37× (9.33–9.42) | 2.99× (2.98–3.00) | 3.47× (3.46–3.49) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.12× (3.08–3.15) | 6.95× (6.85–7.06) | 7.32× (7.18–7.45) | 8.03× (7.94–8.11) | 6.93× (6.85–7.02) | 7.44× (7.37–7.52) | 6.86× (6.79–6.93) | 2.19× (2.16–2.21) | 2.54× (2.51–2.58) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.67× (4.60–4.73) | 7.88× (7.76–8.00) | 8.48× (8.35–8.62) | 8.94× (8.79–9.08) | 7.94× (7.81–8.07) | 7.18× (7.07–7.30) | 6.62× (6.52–6.73) | 2.11× (2.08–2.14) | 2.45× (2.41–2.50) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.73× (3.68–3.78) | 4.60× (4.56–4.65) | 3.80× (3.76–3.83) | 6.54× (6.48–6.61) | 3.20× (3.17–3.23) | 2.87× (2.84–2.90) | 1.14× (1.12–1.16) | 1.20× (1.18–1.22) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.59) | 2.91× (2.87–2.95) | 5.12× (5.05–5.19) | 3.14× (3.10–3.18) | 5.26× (5.19–5.34) | 2.60× (2.56–2.63) | 2.33× (2.29–2.36) | 0.93× (0.91–0.94) | 0.97× (0.96–0.99) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.58× (0.57–0.58) | 3.26× (3.21–3.30) | 5.16× (5.12–5.20) | 3.26× (3.12–3.40) | 5.40× (5.34–5.47) | 2.63× (2.62–2.65) | 2.36× (2.34–2.37) | 0.94× (0.93–0.95) | 0.98× (0.97–1.00) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.98× (2.92–3.04) | 3.11× (3.05–3.18) | 3.95× (3.80–4.10) | 4.11× (4.04–4.19) | 4.44× (4.36–4.52) | 2.76× (2.71–2.81) | 2.29× (2.25–2.33) | 2.18× (2.14–2.22) | 3.01× (2.95–3.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.35–2.42) | 2.68× (2.62–2.73) | 3.23× (3.18–3.28) | 3.35× (3.29–3.40) | 3.57× (3.50–3.65) | 2.11× (2.08–2.15) | 1.76× (1.73–1.79) | 1.67× (1.65–1.70) | 2.31× (2.25–2.37) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.15× (2.08–2.23) | 1.84× (1.78–1.91) | 2.36× (2.30–2.43) | 2.16× (2.07–2.26) | 2.25× (2.17–2.34) | 1.09× (1.05–1.13) | 0.91× (0.88–0.94) | 0.86× (0.84–0.89) | 1.19× (1.14–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.51–1.52) | 2.95× (2.93–2.97) | 2.65× (2.61–2.68) | 2.77× (2.75–2.78) | 3.18× (3.17–3.19) | 3.49× (3.47–3.50) | 3.46× (3.45–3.48) | 1.36× (1.36–1.37) | 1.53× (1.51–1.54) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.45–1.48) | 2.85× (2.82–2.87) | 2.51× (2.49–2.52) | 3.38× (3.31–3.46) | 2.96× (2.95–2.98) | 3.18× (3.16–3.21) | 3.16× (3.14–3.18) | 1.24× (1.23–1.25) | 1.39× (1.38–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.65–1.73) | 2.55× (2.52–2.58) | 2.10× (2.06–2.13) | 2.88× (2.82–2.94) | 2.74× (2.70–2.77) | 2.29× (2.27–2.32) | 2.28× (2.25–2.30) | 0.89× (0.88–0.90) | 1.00× (0.99–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.62× (1.60–1.64) | 3.25× (3.22–3.29) | 2.72× (2.70–2.75) | 2.88× (2.85–2.91) | 3.36× (3.32–3.40) | 3.94× (3.89–3.98) | 4.18× (4.12–4.23) | 1.51× (1.49–1.53) | 1.79× (1.77–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.52–1.54) | 3.09× (3.05–3.12) | 2.57× (2.56–2.59) | 3.62× (3.58–3.65) | 3.08× (3.07–3.10) | 3.55× (3.52–3.57) | 3.76× (3.72–3.80) | 1.36× (1.35–1.37) | 1.61× (1.60–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.79× (1.73–1.85) | 2.76× (2.67–2.84) | 2.12× (2.07–2.18) | 3.06× (2.97–3.16) | 2.77× (2.71–2.83) | 2.46× (2.40–2.52) | 2.61× (2.55–2.67) | 0.94× (0.92–0.97) | 1.12× (1.09–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.84–0.86) | 3.26× (3.23–3.29) | 4.22× (4.20–4.24) | 3.41× (3.37–3.44) | 7.29× (7.23–7.35) | 2.81× (2.79–2.83) | 2.57× (2.55–2.60) | 1.17× (1.15–1.19) | 1.18× (1.13–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.61× (0.60–0.62) | 2.42× (2.39–2.46) | 4.11× (4.06–4.17) | 2.66× (2.61–2.72) | 5.50× (5.41–5.60) | 2.11× (2.09–2.14) | 1.94× (1.90–1.97) | 0.88× (0.87–0.89) | 0.89× (0.85–0.93) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.57× (2.50–2.65) | 4.00× (3.89–4.11) | 2.62× (2.56–2.70) | 5.37× (5.22–5.53) | 2.07× (2.01–2.13) | 1.90× (1.84–1.96) | 0.86× (0.84–0.89) | 0.87× (0.82–0.92) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.49× (2.45–2.54) | 4.79× (4.70–4.89) | 5.23× (5.12–5.35) | 5.39× (5.29–5.49) | 5.55× (5.44–5.66) | 6.06× (5.94–6.18) | 5.52× (5.42–5.62) | 1.88× (1.85–1.92) | 2.28× (2.24–2.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.90× (1.87–1.94) | 3.63× (3.56–3.71) | 3.96× (3.89–4.03) | 4.44× (4.36–4.52) | 4.11× (4.05–4.18) | 4.36× (4.29–4.43) | 3.97× (3.91–4.03) | 1.35× (1.33–1.38) | 1.64× (1.61–1.68) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.82× (1.76–1.89) | 2.71× (2.66–2.76) | 2.94× (2.88–3.01) | 3.17× (3.12–3.23) | 3.02× (2.97–3.07) | 2.64× (2.59–2.68) | 2.40× (2.35–2.45) | 0.82× (0.80–0.83) | 0.99× (0.97–1.01) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.51× (0.50–0.53) | 1.69× (1.68–1.70) | 1.36× (1.36–1.37) | 19.09× (18.98–19.20) | 0.48× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.33–0.36) | 0.47× (0.39–0.56) | 0.70× (0.67–0.73) | 0.59× (0.56–0.61) | 5.56× (5.31–5.83) | 0.14× (0.13–0.15) | 0.14× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.83–0.85) | 1.74× (1.54–1.98) | 1.51× (1.49–1.53) | 1.32× (1.30–1.34) | 8.73× (8.66–8.80) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.20–0.20) | 0.92× (0.91–0.92) | 0.91× (0.91–0.92) | 4.81× (4.80–4.82) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.79–4.80) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.91–0.92) | 4.78× (4.78–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.57× (0.56–0.58) | 2.19× (2.18–2.21) | 0.87× (0.87–0.88) | 10.35× (10.26–10.44) | 0.87× (0.86–0.88) | 0.89× (0.88–0.90) | 0.95× (0.94–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.72) | 0.76× (0.71–0.81) | 1.67× (1.64–1.71) | 0.84× (0.82–0.86) | 6.06× (5.93–6.19) | 0.51× (0.50–0.52) | 0.52× (0.51–0.53) | 0.55× (0.54–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.68× (0.65–0.70) | 0.76× (0.71–0.80) | 1.23× (1.19–1.27) | 0.74× (0.73–0.76) | 3.59× (3.49–3.69) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.41× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.19–1.20) | 0.75× (0.75–0.76) | 5.28× (5.27–5.29) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.54–0.57) | 0.45× (0.43–0.48) | 0.99× (0.98–1.01) | 0.80× (0.78–0.82) | 3.44× (3.40–3.49) | 0.22× (0.22–0.23) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.73× (0.71–0.75) | 0.51× (0.51–0.51) | 0.97× (0.97–0.98) | 0.91× (0.88–0.93) | 2.84× (2.82–2.87) | 0.18× (0.17–0.18) | 0.18× (0.18–0.19) | 0.28× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.85× (0.85–0.86) | 5.30× (5.29–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.40× (0.38–0.44) | 0.92× (0.91–0.94) | 0.76× (0.74–0.79) | 3.16× (3.10–3.21) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.65–0.68) | 0.54× (0.50–0.57) | 0.87× (0.85–0.89) | 0.85× (0.82–0.89) | 2.52× (2.47–2.57) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.24× (0.24–0.24) | 1.27× (1.26–1.27) | 0.91× (0.91–0.92) | 6.31× (6.27–6.36) | 0.43× (0.42–0.43) | 0.44× (0.44–0.44) | 1.08× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.89× (0.88–0.89) | 6.10× (6.09–6.11) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.88× (0.88–0.89) | 6.06× (6.04–6.08) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.73–0.74) | 7.04× (7.02–7.06) | 0.44× (0.44–0.45) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.50–0.54) | 0.47× (0.42–0.52) | 1.15× (1.11–1.20) | 0.78× (0.75–0.81) | 3.85× (3.71–4.00) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.38× (0.36–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.50–0.53) | 0.52× (0.49–0.55) | 0.94× (0.91–0.96) | 0.77× (0.73–0.80) | 2.41× (2.36–2.47) | 0.15× (0.14–0.15) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 569 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 802 | 2.41 | 1.37× (1.35–1.38) | 68% | 1.03× (1.02–1.03) | 1.04× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,383 | 2.52 | 1.42× (1.39–1.44) | 61% | 1.21× (1.20–1.21) | 1.62× (1.59–1.65) |

**Best:** mibz2 at 4 threads (1,383 MB/s); lbzip2 at 4 threads (197 MB/s); pbz2 at 4 threads (298 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 1.21, lbzip2 1t 0.09, lbzip2 2t 0.34, lbzip2 4t 0.57, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 15%, lbzip2 2t 5%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.38 | 0.02 | 0.08 | 0.152 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2445 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 59.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.54 | 8.6% |
| MTF + RLE2 | 1.19 | 19.0% |
| T-vector build | 1.15 | 18.2% |
| walk (the one each build uses) | 3.11 | 49.5% |
| of which: segment assembly | 0.11 | 1.8% |
| RLE1 | 0.09 | 1.5% |
| CRC | 0.19 | 3.1% |
| **total** | 6.28 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.482 | 1.301 | (in its total) | 2.70× (2.69–2.72) |  |
| walk | 1.185 | 2.614 | (in its total) | 2.21× (2.19–2.24) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.045 | 0.054 | (in its total) | 1.23× (1.21–1.26) |  |
| inverse BWT, total | 1.713 | 3.970 | 3.238 | 2.33× (2.31–2.35) | 1.89× (1.88–1.90) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m43s ± 6m29s |
| 4 threads | 22m07s ± 3m07s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m36s ± 1m58s |
| the scanner alone (its serial part) | 7m25s ± 19.7s |
| the workers alone, over 4 | 13m36s ± 1m58s |

At 4 threads the workers bound it. Per byte: the scanner 4.3 ns a byte of bz2, the workers 1.78 ns a byte of output at 4 threads (CPU, summed over them), 1.52 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 2445.4 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

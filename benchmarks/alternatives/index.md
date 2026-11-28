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

The latest record: [`ab02c18`](<https://github.com/lmmx/mibz2/commit/ab02c18228e5a6cfc425eacfb7aa9a08702ab300>) (2026-11-28).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46195053346>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.475 s | 442 | 7.0 | 3.33× (3.30–3.36) | 7.41× (7.35–7.46) | 7.89× (7.84–7.94) | 8.90× (8.85–8.95) | 7.92× (7.87–7.97) | 8.48× (8.43–8.53) | 8.12× (8.06–8.19) | 2.56× (2.54–2.58) | 2.37× (2.35–2.38) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.279 s | 751 | 7.7 | 3.22× (3.07–3.36) | 6.81× (6.45–7.19) | 8.14× (7.75–8.54) | 8.27× (7.94–8.62) | 7.32× (7.01–7.63) | 14.35× (13.74–14.99) | 13.75× (13.21–14.31) | 4.33× (4.14–4.53) | 4.00× (3.83–4.19) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.220 s | 956 | 12.1 | 3.64× (3.56–3.72) | 6.35× (6.21–6.48) | 7.24× (7.10–7.38) | 7.29× (7.15–7.44) | 7.08× (6.91–7.26) | 18.34× (18.13–18.57) | 17.58× (17.40–17.76) | 5.54× (5.47–5.61) | 5.12× (5.06–5.18) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,055 | 3.2 | 0.66× (0.60–0.73) | 3.77× (3.72–3.81) | 4.88× (4.74–5.03) | 4.17× (4.13–4.21) | 6.92× (6.83–7.01) | 3.11× (3.08–3.15) | 3.11× (3.07–3.15) | 1.28× (1.24–1.32) | 1.09× (1.08–1.11) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.023 s | 885 | 3.9 | 0.51× (0.50–0.52) | 2.73× (2.68–2.78) | 5.52× (5.37–5.68) | 3.54× (3.48–3.61) | 5.78× (5.69–5.87) | 2.62× (2.57–2.67) | 2.62× (2.57–2.66) | 1.08× (1.04–1.12) | 0.92× (0.90–0.94) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 885 | 3.8 | 0.51× (0.50–0.52) | 2.70× (2.67–2.74) | 5.41× (5.29–5.54) | 3.51× (3.45–3.57) | 5.75× (5.63–5.86) | 2.59× (2.54–2.64) | 2.59× (2.54–2.63) | 1.06× (1.02–1.11) | 0.91× (0.90–0.92) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.035 s | 560 | 5.8 | 3.07× (3.03–3.10) | 3.71× (3.63–3.79) | 4.28× (4.20–4.36) | 4.82× (4.76–4.88) | 5.20× (5.13–5.28) | 3.94× (3.88–4.01) | 3.17× (3.13–3.22) | 2.27× (2.24–2.31) | 2.30× (2.26–2.34) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.022 s | 879 | 7.1 | 2.50× (2.22–2.82) | 3.21× (2.63–3.90) | 4.38× (3.83–5.01) | 4.03× (3.57–4.54) | 5.48× (4.83–6.21) | 5.85× (5.20–6.58) | 4.71× (4.19–5.28) | 3.37× (3.01–3.78) | 3.42× (3.04–3.84) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 860 | 13.3 | 2.26× (2.15–2.38) | 2.23× (2.07–2.41) | 3.23× (3.02–3.45) | 2.69× (2.51–2.88) | 4.66× (4.44–4.89) | 6.01× (5.72–6.32) | 4.84× (4.62–5.07) | 3.47× (3.29–3.65) | 3.51× (3.36–3.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.135 s | 59 | 53.1 | 1.47× (1.46–1.49) | 2.90× (2.87–2.94) | 2.58× (2.50–2.66) | 2.64× (2.55–2.73) | 3.01× (2.93–3.08) | 3.37× (3.33–3.42) | 3.47× (3.41–3.54) | 1.46× (1.42–1.50) | 1.45× (1.41–1.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.079 s | 102 | 57.7 | 1.49× (1.42–1.56) | 2.93× (2.83–3.04) | 2.89× (2.64–3.15) | 3.51× (3.41–3.62) | 3.20× (3.12–3.30) | 5.78× (5.63–5.92) | 5.95× (5.82–6.08) | 2.49× (2.45–2.54) | 2.48× (2.42–2.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.064 s | 124 | 76.4 | 1.61× (1.56–1.67) | 2.79× (2.70–2.89) | 2.71× (2.61–2.80) | 3.32× (3.21–3.44) | 3.34× (3.26–3.43) | 7.16× (7.00–7.34) | 7.38× (7.20–7.57) | 3.09× (3.00–3.18) | 3.07× (2.98–3.16) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.149 s | 64 | 48.8 | 1.55× (1.53–1.56) | 3.35× (3.32–3.38) | 2.81× (2.73–2.89) | 2.87× (2.85–2.89) | 3.26× (3.24–3.28) | 4.16× (4.11–4.21) | 4.41× (4.38–4.43) | 1.72× (1.70–1.74) | 1.72× (1.69–1.75) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.086 s | 112 | 53.3 | 1.48× (1.42–1.53) | 3.18× (3.05–3.31) | 2.86× (2.78–2.95) | 4.05× (3.82–4.29) | 3.38× (3.28–3.49) | 7.14× (6.88–7.41) | 7.56× (7.32–7.81) | 2.95× (2.87–3.04) | 2.95× (2.88–3.02) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.070 s | 136 | 72.6 | 1.69× (1.65–1.74) | 3.13× (3.00–3.26) | 2.89× (2.81–2.97) | 3.86× (3.79–3.93) | 3.44× (3.36–3.51) | 8.80× (8.60–9.00) | 9.31× (9.16–9.47) | 3.64× (3.57–3.70) | 3.63× (3.57–3.69) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 833 | 4.2 | 0.72× (0.70–0.74) | 3.43× (3.38–3.48) | 5.06× (4.98–5.14) | 3.76× (3.69–3.82) | 7.80× (7.68–7.92) | 2.80× (2.75–2.85) | 2.80× (2.77–2.84) | 1.22× (1.20–1.24) | 1.73× (1.70–1.76) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 671 | 5.3 | 0.51× (0.50–0.52) | 2.76× (2.73–2.79) | 4.75× (4.70–4.80) | 3.04× (3.00–3.09) | 6.33× (6.25–6.41) | 2.24× (2.21–2.27) | 2.25× (2.23–2.27) | 0.98× (0.96–0.99) | 1.39× (1.37–1.40) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 664 | 5.3 | 0.51× (0.50–0.52) | 2.72× (2.67–2.76) | 4.72× (4.58–4.87) | 2.99× (2.93–3.05) | 6.17× (6.08–6.27) | 2.20× (2.16–2.25) | 2.21× (2.17–2.24) | 0.96× (0.94–0.98) | 1.36× (1.34–1.38) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 0.067 s | 229 | 13.9 | 2.10× (2.08–2.13) | 4.23× (4.18–4.28) | 4.87× (4.79–4.95) | 5.03× (4.96–5.10) | 5.12× (5.03–5.22) | 5.25× (5.18–5.33) | 5.11× (5.04–5.18) | 1.72× (1.69–1.74) | 1.65× (1.63–1.67) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 0.047 s | 327 | 17.6 | 1.74× (1.61–1.88) | 3.30× (2.96–3.67) | 4.28× (3.87–4.73) | 4.67× (4.17–5.25) | 4.39× (3.97–4.86) | 7.26× (6.58–8.02) | 7.07× (6.40–7.81) | 2.37× (2.15–2.62) | 2.28× (2.07–2.52) | yes |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 0.039 s | 395 | 26.9 | 1.88× (1.82–1.93) | 3.16× (3.00–3.33) | 3.94× (3.82–4.07) | 4.55× (4.27–4.85) | 4.51× (4.43–4.58) | 9.03× (8.82–9.25) | 8.79× (8.59–9.00) | 2.95× (2.89–3.02) | 2.84× (2.78–2.90) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.32× (3.29–3.35) | 7.37× (7.32–7.43) | 7.85× (7.80–7.90) | 8.87× (8.82–8.93) | 7.89× (7.84–7.94) | 8.45× (8.40–8.50) | 8.10× (8.04–8.16) | 2.55× (2.54–2.57) | 2.35× (2.33–2.36) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.19× (3.13–3.24) | 7.13× (6.98–7.29) | 7.89× (7.76–8.03) | 8.80× (8.66–8.94) | 7.46× (7.36–7.56) | 7.71× (7.59–7.83) | 7.39× (7.29–7.49) | 2.33× (2.29–2.37) | 2.14× (2.10–2.18) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.50× (3.46–3.54) | 6.67× (6.58–6.76) | 6.91× (6.82–7.01) | 7.64× (7.56–7.73) | 6.72× (6.58–6.87) | 4.91× (4.84–4.99) | 4.71× (4.65–4.77) | 1.49× (1.46–1.51) | 1.37× (1.34–1.39) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.63–0.76) | 3.14× (3.09–3.19) | 4.34× (4.27–4.42) | 3.90× (3.85–3.94) | 6.42× (6.33–6.51) | 2.93× (2.90–2.97) | 2.93× (2.89–2.97) | 1.25× (1.22–1.28) | 1.00× (0.98–1.02) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.56) | 2.63× (2.59–2.67) | 4.80× (4.71–4.89) | 3.29× (3.23–3.35) | 5.29× (5.22–5.37) | 2.43× (2.39–2.48) | 2.43× (2.39–2.47) | 1.04× (1.00–1.08) | 0.83× (0.81–0.84) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.53× (0.52–0.55) | 3.02× (2.98–3.07) | 4.84× (4.74–4.93) | 3.31× (3.25–3.36) | 5.33× (5.23–5.43) | 2.44× (2.40–2.48) | 2.44× (2.40–2.48) | 1.04× (1.00–1.09) | 0.83× (0.82–0.85) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.97× (2.94–3.00) | 3.39× (3.36–3.42) | 3.95× (3.91–3.99) | 4.64× (4.58–4.70) | 5.00× (4.93–5.08) | 3.80× (3.74–3.87) | 3.07× (3.03–3.11) | 2.21× (2.18–2.25) | 2.10× (2.07–2.13) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.63× (2.59–2.68) | 2.97× (2.93–3.02) | 3.54× (3.49–3.59) | 3.91× (3.86–3.96) | 4.29× (4.20–4.38) | 3.13× (3.09–3.18) | 2.53× (2.50–2.56) | 1.82× (1.80–1.84) | 1.73× (1.71–1.75) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.35× (2.29–2.42) | 1.96× (1.88–2.04) | 2.43× (2.33–2.54) | 2.39× (2.31–2.47) | 2.52× (2.46–2.59) | 1.69× (1.65–1.74) | 1.37× (1.33–1.41) | 0.98× (0.95–1.02) | 0.93× (0.91–0.96) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.45–1.49) | 2.84× (2.80–2.88) | 2.52× (2.44–2.60) | 2.62× (2.53–2.71) | 2.98× (2.91–3.06) | 3.34× (3.30–3.39) | 3.44× (3.38–3.51) | 1.45× (1.41–1.49) | 1.41× (1.38–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.40–1.45) | 2.82× (2.74–2.90) | 2.52× (2.35–2.71) | 3.25× (3.18–3.33) | 2.82× (2.75–2.90) | 3.07× (3.00–3.14) | 3.16× (3.10–3.23) | 1.33× (1.31–1.35) | 1.29× (1.27–1.31) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.71× (1.61–1.81) | 2.97× (2.92–3.03) | 2.44× (2.37–2.50) | 3.23× (3.17–3.30) | 2.91× (2.86–2.97) | 2.31× (2.28–2.35) | 2.38× (2.35–2.41) | 1.00× (0.99–1.02) | 0.97× (0.96–0.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.53–1.55) | 3.30× (3.27–3.33) | 2.76× (2.68–2.83) | 2.85× (2.83–2.87) | 3.24× (3.22–3.26) | 4.13× (4.08–4.18) | 4.37× (4.34–4.40) | 1.71× (1.69–1.73) | 1.67× (1.65–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.47–1.50) | 3.21× (3.17–3.25) | 2.66× (2.62–2.69) | 3.71× (3.66–3.76) | 3.09× (3.06–3.12) | 3.76× (3.72–3.80) | 3.98× (3.94–4.02) | 1.56× (1.53–1.59) | 1.52× (1.49–1.56) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.81–1.89) | 3.39× (3.31–3.48) | 2.54× (2.49–2.60) | 3.61× (3.52–3.71) | 3.10× (3.04–3.16) | 2.76× (2.68–2.85) | 2.93× (2.86–3.00) | 1.15× (1.13–1.17) | 1.12× (1.10–1.14) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.76× (0.74–0.78) | 2.74× (2.68–2.80) | 3.94× (3.89–3.98) | 3.41× (3.35–3.48) | 6.95× (6.83–7.07) | 2.57× (2.53–2.61) | 2.58× (2.55–2.61) | 1.19× (1.17–1.21) | 0.94× (0.93–0.96) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.16× (2.13–2.18) | 4.00× (3.96–4.05) | 2.78× (2.75–2.82) | 5.57× (5.49–5.65) | 2.03× (2.00–2.06) | 2.04× (2.02–2.06) | 0.94× (0.93–0.95) | 0.75× (0.73–0.76) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.53–0.55) | 2.47× (2.42–2.52) | 3.99× (3.89–4.09) | 2.79× (2.75–2.84) | 5.54× (5.47–5.61) | 2.03× (2.00–2.07) | 2.04× (2.02–2.07) | 0.94× (0.92–0.96) | 0.75× (0.73–0.76) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 2.07× (2.05–2.10) | 4.11× (4.06–4.16) | 4.71× (4.65–4.77) | 4.92× (4.86–4.99) | 5.02× (4.92–5.11) | 5.14× (5.07–5.22) | 5.01× (4.94–5.08) | 1.70× (1.67–1.72) | 1.59× (1.57–1.61) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 1.78× (1.73–1.82) | 3.47× (3.42–3.52) | 4.14× (4.05–4.23) | 4.61× (4.51–4.72) | 4.13× (4.05–4.22) | 4.07× (3.98–4.15) | 3.96× (3.89–4.03) | 1.34× (1.31–1.38) | 1.26× (1.23–1.28) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 1.97× (1.89–2.06) | 3.18× (3.08–3.28) | 3.62× (3.51–3.72) | 3.86× (3.74–3.97) | 3.54× (3.44–3.63) | 2.67× (2.62–2.73) | 2.60× (2.55–2.66) | 0.88× (0.86–0.90) | 0.83× (0.81–0.85) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.26× (0.26–0.26) | 0.97× (0.97–0.98) | 0.78× (0.78–0.79) | 11.00× (10.98–11.03) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.42–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.34–0.38) | 0.46× (0.39–0.54) | 0.74× (0.70–0.77) | 0.62× (0.59–0.65) | 5.91× (5.67–6.17) | 0.14× (0.14–0.15) | 0.15× (0.14–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 83 MB | 0.37× (0.36–0.39) | 0.50× (0.45–0.56) | 0.66× (0.63–0.70) | 0.58× (0.55–0.62) | 3.89× (3.72–4.05) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.83–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.93–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.55× (0.53–0.58) | 2.24× (2.23–2.24) | 0.87× (0.87–0.88) | 10.55× (10.52–10.58) | 0.86× (0.86–0.87) | 0.90× (0.90–0.91) | 0.98× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.73× (0.71–0.74) | 0.68× (0.67–0.69) | 1.72× (1.69–1.75) | 0.87× (0.86–0.89) | 6.29× (6.20–6.39) | 0.51× (0.50–0.52) | 0.54× (0.53–0.54) | 0.58× (0.58–0.59) | 0.29× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.67–0.73) | 0.71× (0.66–0.76) | 1.26× (1.22–1.30) | 0.78× (0.76–0.81) | 3.75× (3.65–3.86) | 0.29× (0.29–0.30) | 0.31× (0.30–0.32) | 0.34× (0.33–0.35) | 0.17× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.13× (5.12–5.14) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.53× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.51) | 0.39× (0.37–0.42) | 0.88× (0.86–0.91) | 0.70× (0.67–0.72) | 3.04× (2.95–3.14) | 0.19× (0.18–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.63–0.66) | 0.46× (0.46–0.47) | 0.88× (0.87–0.89) | 0.82× (0.79–0.85) | 2.56× (2.53–2.60) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.25–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.32) | 1.18× (1.17–1.18) | 0.83× (0.83–0.84) | 5.21× (5.19–5.23) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.53× (0.52–0.53) | 0.26× (0.26–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.44–0.48) | 0.34× (0.31–0.37) | 0.82× (0.79–0.85) | 0.68× (0.64–0.71) | 2.81× (2.71–2.92) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.62) | 0.48× (0.45–0.51) | 0.80× (0.79–0.82) | 0.82× (0.79–0.85) | 2.32× (2.28–2.36) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.26) | 1.28× (1.28–1.29) | 0.92× (0.92–0.92) | 6.42× (6.40–6.44) | 0.42× (0.41–0.42) | 0.44× (0.43–0.45) | 1.10× (1.09–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.89–0.90) | 6.19× (6.16–6.21) | 0.40× (0.40–0.40) | 0.42× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.19) | 0.40× (0.39–0.40) | 0.42× (0.41–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.73× (0.72–0.74) | 7.06× (7.04–7.08) | 0.42× (0.42–0.43) | 0.46× (0.46–0.46) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 2 | 36 MB | 0.47× (0.46–0.49) | 0.39× (0.37–0.42) | 1.06× (1.02–1.10) | 0.74× (0.70–0.78) | 3.54× (3.40–3.68) | 0.21× (0.20–0.22) | 0.23× (0.22–0.24) | 0.35× (0.33–0.36) | 0.17× (0.16–0.17) |
| `text` (2.3 MB → 15.4 MB, 6.7×) | 4 | 53 MB | 0.52× (0.51–0.54) | 0.49× (0.46–0.53) | 0.94× (0.91–0.97) | 0.78× (0.75–0.81) | 2.43× (2.37–2.49) | 0.14× (0.14–0.14) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 442 | 2.27 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 751 | 2.48 | 1.10× (1.08–1.11) | 85% | 1.06× (1.05–1.07) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 956 | 3.89 | 1.72× (1.69–1.75) | 54% | 1.55× (1.52–1.59) | 1.81× (1.79–1.83) |

**Best:** mibz2 at 4 threads (956 MB/s); lbzip2 at 4 threads (152 MB/s); pbz2 at 4 threads (265 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 0.97, lbzip2 1t 0.05, lbzip2 2t 0.17, lbzip2 4t 0.28, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.35. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.07 | 0.64 | 0.02 | 0.09 | 0.220 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3100 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m06s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.79 | 7.9% |
| MTF + RLE2 | 1.64 | 16.4% |
| T-vector build | 1.59 | 15.9% |
| walk (the one each build uses) | 5.53 | 55.5% |
| of which: segment assembly | 0.29 | 2.9% |
| RLE1 | 0.27 | 2.7% |
| CRC | 0.14 | 1.4% |
| **total** | 9.97 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.499 | 1.302 | (in its total) | 2.61× (2.59–2.63) |  |
| walk | 1.652 | 3.063 | (in its total) | 1.86× (1.84–1.87) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.093 | 0.091 | (in its total) | 0.99× (0.97–1.00) |  |
| inverse BWT, total | 2.243 | 4.458 | 2.335 | 1.99× (1.97–2.01) | 1.04× (1.04–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h09m ± 8m23s |
| 4 threads | 31m59s ± 4m30s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m36s ± 3m21s |
| the scanner alone (its serial part) | 9m27s ± 32.9s |
| the workers alone, over 4 | 23m36s ± 3m21s |

At 4 threads the workers bound it. Per byte: the scanner 5.5 ns a byte of bz2, the workers 3.10 ns a byte of output at 4 threads (CPU, summed over them), 1.96 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,302,100 | 15,416,512 | \`d500c04d1ade6c34…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3100.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

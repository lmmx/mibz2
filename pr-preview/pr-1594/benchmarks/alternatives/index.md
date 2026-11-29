# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1594/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`40353d8`](<https://github.com/lmmx/mibz2/commit/40353d87c984a5b7610286c42cfbf48b99f0fa75>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46311703150>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.477 s | 439 | 6.9 | 3.30× (3.22–3.38) | 7.34× (7.17–7.52) | 7.81× (7.62–8.01) | 8.81× (8.61–9.03) | 7.85× (7.67–8.04) | 8.43× (8.24–8.62) | 8.02× (7.84–8.21) | 2.53× (2.47–2.59) | 2.36× (2.30–2.42) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.271 s | 774 | 7.4 | 3.26× (3.11–3.42) | 6.82× (6.50–7.15) | 8.20× (7.80–8.62) | 8.36× (7.99–8.74) | 7.34× (7.01–7.69) | 14.78× (14.11–15.48) | 14.07× (13.40–14.77) | 4.44× (4.24–4.65) | 4.14× (3.95–4.33) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.218 s | 960 | 11.9 | 3.67× (3.52–3.83) | 6.19× (6.12–6.27) | 7.16× (7.02–7.29) | 7.16× (7.10–7.22) | 6.90× (6.81–6.99) | 18.63× (18.45–18.80) | 17.73× (17.56–17.90) | 5.60× (5.55–5.65) | 5.21× (5.17–5.26) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,058 | 3.1 | 0.65× (0.64–0.66) | 3.77× (3.70–3.84) | 4.78× (4.69–4.87) | 4.21× (4.15–4.28) | 6.92× (6.80–7.04) | 3.14× (3.10–3.19) | 3.14× (3.09–3.19) | 1.27× (1.25–1.29) | 1.09× (1.07–1.12) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 913 | 3.7 | 0.53× (0.52–0.53) | 2.81× (2.76–2.85) | 5.60× (5.43–5.76) | 3.65× (3.59–3.71) | 5.98× (5.86–6.10) | 2.72× (2.68–2.77) | 2.72× (2.68–2.76) | 1.10× (1.08–1.12) | 0.95× (0.93–0.96) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 903 | 3.6 | 0.52× (0.50–0.53) | 2.75× (2.69–2.82) | 5.42× (5.30–5.54) | 3.56× (3.48–3.64) | 5.86× (5.72–6.00) | 2.66× (2.60–2.71) | 2.65× (2.59–2.71) | 1.07× (1.05–1.10) | 0.92× (0.90–0.94) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.036 s | 551 | 5.7 | 3.00× (2.95–3.05) | 3.68× (3.63–3.73) | 4.21× (4.15–4.28) | 4.77× (4.70–4.84) | 5.19× (5.08–5.30) | 3.91× (3.85–3.97) | 3.16× (3.11–3.20) | 2.22× (2.18–2.27) | 2.26× (2.23–2.30) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 834 | 7.1 | 2.51× (2.39–2.63) | 3.18× (2.97–3.41) | 4.36× (4.10–4.63) | 4.14× (3.96–4.34) | 5.49× (5.25–5.73) | 5.99× (5.72–6.27) | 4.83× (4.62–5.05) | 3.40× (3.24–3.57) | 3.47× (3.32–3.62) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 856 | 13.1 | 2.30× (2.23–2.37) | 2.22× (2.08–2.36) | 3.32× (3.16–3.49) | 2.66× (2.57–2.76) | 4.60× (4.45–4.77) | 6.11× (5.91–6.33) | 4.93× (4.79–5.08) | 3.47× (3.34–3.61) | 3.54× (3.43–3.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.134 s | 60 | 51.2 | 1.52× (1.51–1.52) | 2.95× (2.92–2.98) | 2.58× (2.56–2.60) | 2.68× (2.66–2.70) | 3.04× (3.02–3.06) | 3.43× (3.41–3.45) | 3.55× (3.53–3.57) | 1.48× (1.46–1.50) | 1.47× (1.45–1.49) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.076 s | 106 | 55.2 | 1.55× (1.48–1.63) | 3.03× (2.94–3.12) | 2.77× (2.68–2.87) | 3.67× (3.52–3.83) | 3.35× (3.30–3.39) | 6.02× (5.93–6.12) | 6.23× (6.13–6.33) | 2.60× (2.53–2.66) | 2.58× (2.51–2.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.064 s | 126 | 74.1 | 1.62× (1.59–1.65) | 2.77× (2.71–2.82) | 2.64× (2.57–2.72) | 3.33× (3.21–3.46) | 3.34× (3.27–3.42) | 7.18× (7.03–7.34) | 7.43× (7.29–7.57) | 3.10× (3.02–3.18) | 3.08× (2.98–3.18) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.150 s | 64 | 47.6 | 1.49× (1.38–1.60) | 3.24× (3.01–3.50) | 2.67× (2.48–2.87) | 2.77× (2.58–2.97) | 3.12× (2.90–3.35) | 3.95× (3.68–4.25) | 4.24× (3.96–4.54) | 1.64× (1.54–1.76) | 1.67× (1.56–1.79) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.086 s | 112 | 51.9 | 1.54× (1.43–1.66) | 3.18× (3.09–3.27) | 2.79× (2.71–2.87) | 3.99× (3.84–4.15) | 3.39× (3.30–3.47) | 7.15× (6.97–7.34) | 7.67× (7.48–7.86) | 2.97× (2.90–3.04) | 3.02× (2.94–3.10) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.071 s | 135 | 72.2 | 1.69× (1.63–1.74) | 3.11× (2.99–3.25) | 2.78× (2.69–2.87) | 3.82× (3.67–3.97) | 3.34× (3.27–3.42) | 8.68× (8.45–8.91) | 9.31× (9.07–9.55) | 3.61× (3.53–3.68) | 3.66× (3.55–3.77) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 837 | 4.1 | 0.72× (0.72–0.73) | 3.42× (3.38–3.47) | 5.03× (4.95–5.10) | 3.81× (3.77–3.85) | 7.86× (7.77–7.96) | 2.82× (2.78–2.85) | 2.84× (2.80–2.88) | 1.22× (1.20–1.25) | 1.73× (1.71–1.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 671 | 5.2 | 0.52× (0.51–0.53) | 2.77× (2.73–2.81) | 4.81× (4.64–4.98) | 3.07× (3.01–3.12) | 6.37× (6.29–6.45) | 2.27× (2.23–2.31) | 2.28× (2.24–2.32) | 0.98× (0.95–1.02) | 1.39× (1.37–1.41) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 658 | 5.2 | 0.51× (0.51–0.52) | 2.71× (2.67–2.75) | 4.65× (4.58–4.71) | 3.01× (2.96–3.06) | 6.18× (6.10–6.27) | 2.22× (2.19–2.24) | 2.23× (2.20–2.26) | 0.96× (0.94–0.99) | 1.36× (1.34–1.38) | yes |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 1 | 0.069 s | 228 | 13.6 | 2.11× (2.09–2.13) | 4.25× (4.23–4.27) | 4.85× (4.81–4.90) | 5.05× (5.01–5.09) | 5.07× (5.03–5.11) | 5.26× (5.23–5.29) | 5.15× (5.12–5.19) | 1.73× (1.72–1.75) | 1.73× (1.68–1.77) | yes |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 2 | 0.046 s | 341 | 16.9 | 1.70× (1.54–1.88) | 3.36× (3.09–3.65) | 4.42× (4.03–4.86) | 4.69× (4.35–5.07) | 4.50× (4.16–4.86) | 7.49× (6.93–8.10) | 7.34× (6.78–7.93) | 2.47× (2.28–2.67) | 2.46× (2.29–2.64) | yes |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 4 | 0.039 s | 399 | 26.4 | 1.92× (1.88–1.96) | 3.04× (2.93–3.16) | 4.01× (3.91–4.11) | 4.46× (4.21–4.72) | 4.51× (4.44–4.58) | 9.26× (9.13–9.39) | 9.07× (8.92–9.21) | 3.05× (3.01–3.09) | 3.04× (2.95–3.14) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.29× (3.21–3.37) | 7.31× (7.14–7.48) | 7.78× (7.59–7.98) | 8.79× (8.58–9.00) | 7.82× (7.64–8.01) | 8.40× (8.22–8.59) | 8.00× (7.82–8.18) | 2.53× (2.47–2.59) | 2.34× (2.29–2.40) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.18× (3.16–3.20) | 7.15× (7.05–7.25) | 7.89× (7.78–8.00) | 8.86× (8.74–8.98) | 7.44× (7.37–7.51) | 7.89× (7.82–7.96) | 7.51× (7.44–7.58) | 2.37× (2.35–2.39) | 2.20× (2.18–2.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.41× (3.35–3.47) | 6.40× (6.33–6.47) | 6.70× (6.64–6.76) | 7.40× (7.33–7.47) | 6.47× (6.42–6.53) | 4.92× (4.88–4.96) | 4.68× (4.64–4.73) | 1.48× (1.47–1.49) | 1.37× (1.36–1.39) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.18× (3.12–3.24) | 4.40× (4.32–4.47) | 3.94× (3.88–4.00) | 6.42× (6.31–6.53) | 2.96× (2.92–3.00) | 2.96× (2.92–3.01) | 1.24× (1.23–1.26) | 1.01× (0.99–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.72× (2.67–2.77) | 4.92× (4.83–5.02) | 3.38× (3.32–3.44) | 5.46× (5.37–5.55) | 2.52× (2.48–2.57) | 2.52× (2.48–2.56) | 1.06× (1.04–1.08) | 0.86× (0.84–0.87) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.56) | 3.05× (2.99–3.11) | 4.86× (4.75–4.97) | 3.35× (3.28–3.42) | 5.42× (5.30–5.54) | 2.50× (2.44–2.55) | 2.50× (2.45–2.55) | 1.05× (1.03–1.07) | 0.85× (0.83–0.87) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.86–2.95) | 3.36× (3.31–3.41) | 3.91× (3.86–3.97) | 4.60× (4.53–4.66) | 5.00× (4.89–5.11) | 3.78× (3.72–3.84) | 3.06× (3.01–3.10) | 2.17× (2.12–2.21) | 2.07× (2.05–2.10) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.55× (2.51–2.60) | 3.00× (2.90–3.10) | 3.47× (3.41–3.52) | 3.83× (3.77–3.89) | 4.15× (4.08–4.23) | 3.09× (3.02–3.16) | 2.50× (2.45–2.54) | 1.77× (1.72–1.82) | 1.69× (1.66–1.73) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.20× (2.11–2.30) | 1.92× (1.87–1.97) | 2.38× (2.33–2.44) | 2.36× (2.29–2.42) | 2.44× (2.37–2.51) | 1.67× (1.63–1.71) | 1.35× (1.32–1.38) | 0.96× (0.93–0.98) | 0.92× (0.89–0.94) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.52) | 2.88× (2.86–2.90) | 2.52× (2.50–2.54) | 2.66× (2.63–2.68) | 3.01× (2.99–3.03) | 3.40× (3.38–3.42) | 3.52× (3.50–3.54) | 1.47× (1.46–1.49) | 1.43× (1.42–1.45) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.45× (1.44–1.47) | 2.84× (2.82–2.87) | 2.45× (2.43–2.47) | 3.30× (3.27–3.33) | 2.87× (2.85–2.88) | 3.13× (3.11–3.16) | 3.24× (3.21–3.27) | 1.36× (1.34–1.38) | 1.32× (1.31–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.77× (1.72–1.82) | 2.97× (2.92–3.02) | 2.43× (2.37–2.49) | 3.25× (3.18–3.31) | 2.92× (2.85–2.98) | 2.34× (2.30–2.39) | 2.43× (2.38–2.47) | 1.02× (0.99–1.04) | 0.99× (0.97–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.49× (1.38–1.60) | 3.18× (2.96–3.41) | 2.62× (2.44–2.81) | 2.75× (2.57–2.95) | 3.10× (2.88–3.32) | 3.92× (3.65–4.21) | 4.20× (3.93–4.50) | 1.64× (1.53–1.75) | 1.63× (1.52–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.48–1.52) | 3.22× (3.19–3.24) | 2.63× (2.61–2.65) | 3.71× (3.67–3.76) | 3.08× (3.05–3.10) | 3.79× (3.76–3.81) | 4.06× (4.02–4.10) | 1.58× (1.56–1.60) | 1.58× (1.56–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.76–1.87) | 3.29× (3.20–3.38) | 2.48× (2.45–2.52) | 3.47× (3.36–3.57) | 2.97× (2.93–3.02) | 2.71× (2.67–2.75) | 2.90× (2.86–2.94) | 1.13× (1.11–1.15) | 1.13× (1.10–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.76× (0.75–0.77) | 2.76× (2.72–2.80) | 3.98× (3.95–4.02) | 3.45× (3.43–3.47) | 6.99× (6.93–7.05) | 2.58× (2.55–2.61) | 2.60× (2.58–2.63) | 1.19× (1.17–1.22) | 0.94× (0.93–0.95) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.18× (2.14–2.22) | 4.03× (3.94–4.11) | 2.80× (2.75–2.85) | 5.60× (5.53–5.67) | 2.04× (2.01–2.08) | 2.06× (2.03–2.10) | 0.95× (0.92–0.98) | 0.75× (0.74–0.76) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.54–0.55) | 2.48× (2.42–2.55) | 3.99× (3.91–4.07) | 2.81× (2.76–2.86) | 5.56× (5.48–5.64) | 2.04× (2.01–2.07) | 2.06× (2.04–2.09) | 0.95× (0.92–0.97) | 0.75× (0.74–0.76) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 1 | 2.09× (2.07–2.10) | 4.11× (4.09–4.13) | 4.72× (4.68–4.76) | 4.96× (4.92–5.00) | 4.98× (4.94–5.02) | 5.16× (5.13–5.20) | 5.05× (5.02–5.09) | 1.72× (1.70–1.73) | 1.61× (1.60–1.62) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 2 | 1.83× (1.74–1.93) | 3.49× (3.44–3.55) | 4.17× (4.10–4.23) | 4.61× (4.53–4.69) | 4.14× (4.09–4.19) | 4.16× (4.11–4.21) | 4.07× (4.02–4.13) | 1.38× (1.37–1.40) | 1.30× (1.28–1.31) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 4 | 1.95× (1.90–2.01) | 3.07× (3.00–3.13) | 3.54× (3.48–3.60) | 3.74× (3.68–3.80) | 3.46× (3.40–3.51) | 2.66× (2.62–2.69) | 2.60× (2.56–2.64) | 0.88× (0.87–0.89) | 0.83× (0.82–0.84) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.31–0.31) | 0.26× (0.26–0.26) | 0.98× (0.97–0.98) | 0.79× (0.78–0.79) | 11.03× (11.00–11.06) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.34–0.35) | 0.46× (0.40–0.53) | 0.70× (0.68–0.73) | 0.59× (0.57–0.62) | 5.63× (5.47–5.80) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 83 MB | 0.37× (0.35–0.39) | 0.51× (0.43–0.62) | 0.65× (0.62–0.68) | 0.58× (0.56–0.61) | 3.84× (3.69–4.00) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.86× (4.86–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.28–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.56× (0.54–0.59) | 2.25× (2.24–2.25) | 0.87× (0.87–0.88) | 10.59× (10.56–10.63) | 0.87× (0.86–0.87) | 0.91× (0.91–0.92) | 0.98× (0.98–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.69× (0.67–0.71) | 1.71× (1.69–1.73) | 0.86× (0.85–0.87) | 6.22× (6.14–6.31) | 0.51× (0.50–0.51) | 0.53× (0.52–0.54) | 0.58× (0.57–0.59) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.69–0.72) | 0.72× (0.66–0.77) | 1.26× (1.25–1.27) | 0.78× (0.77–0.80) | 3.76× (3.71–3.80) | 0.30× (0.29–0.30) | 0.31× (0.31–0.32) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.15–1.16) | 0.73× (0.72–0.73) | 5.13× (5.11–5.14) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.48× (0.47–0.50) | 0.39× (0.36–0.42) | 0.88× (0.85–0.90) | 0.67× (0.64–0.70) | 3.04× (2.95–3.12) | 0.19× (0.18–0.19) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 48 MB | 0.65× (0.64–0.67) | 0.46× (0.45–0.47) | 0.88× (0.86–0.90) | 0.83× (0.81–0.84) | 2.57× (2.52–2.62) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.13× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.83× (0.82–0.83) | 5.17× (5.16–5.18) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.45–0.48) | 0.36× (0.34–0.39) | 0.82× (0.80–0.85) | 0.67× (0.64–0.70) | 2.81× (2.74–2.88) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.28–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.49) | 0.80× (0.79–0.82) | 0.82× (0.79–0.86) | 2.32× (2.27–2.37) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.24) | 1.28× (1.28–1.29) | 0.92× (0.92–0.92) | 6.43× (6.42–6.45) | 0.42× (0.42–0.43) | 0.45× (0.45–0.45) | 1.10× (1.10–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.85–1.87) | 0.89× (0.89–0.90) | 6.16× (6.14–6.19) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.18) | 0.40× (0.40–0.41) | 0.43× (0.43–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.73× (0.73–0.74) | 7.08× (7.06–7.11) | 0.42× (0.42–0.43) | 0.46× (0.46–0.47) | 0.69× (0.69–0.69) | 0.34× (0.33–0.34) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 2 | 35 MB | 0.48× (0.48–0.49) | 0.42× (0.38–0.45) | 1.08× (1.06–1.10) | 0.75× (0.72–0.77) | 3.60× (3.55–3.66) | 0.22× (0.21–0.22) | 0.24× (0.23–0.24) | 0.35× (0.35–0.36) | 0.17× (0.17–0.17) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 4 | 58 MB | 0.48× (0.47–0.49) | 0.41× (0.39–0.44) | 0.88× (0.85–0.90) | 0.71× (0.67–0.75) | 2.25× (2.20–2.30) | 0.13× (0.13–0.13) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 439 | 2.29 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 774 | 2.45 | 1.06× (1.04–1.09) | 88% | 1.04× (1.03–1.05) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 960 | 3.95 | 1.71× (1.66–1.75) | 55% | 1.50× (1.48–1.51) | 1.77× (1.75–1.80) |

**Best:** mibz2 at 4 threads (960 MB/s); lbzip2 at 4 threads (155 MB/s); pbz2 at 4 threads (265 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 0.99, lbzip2 1t 0.05, lbzip2 2t 0.19, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 8%, mibz2 4t 10%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.66 | 0.02 | 0.08 | 0.218 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3018 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m06s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.6% |
| MTF + RLE2 | 1.71 | 17.4% |
| T-vector build | 1.58 | 16.1% |
| walk (the one each build uses) | 5.38 | 54.7% |
| of which: segment assembly | 0.29 | 2.9% |
| RLE1 | 0.27 | 2.8% |
| CRC | 0.13 | 1.4% |
| **total** | 9.82 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.507 | 1.328 | (in its total) | 2.62× (2.60–2.63) |  |
| walk | 1.637 | 3.075 | (in its total) | 1.88× (1.87–1.88) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.093 | 0.086 | (in its total) | 0.94× (0.92–0.96) |  |
| inverse BWT, total | 2.237 | 4.490 | 2.400 | 2.01× (2.00–2.01) | 1.07× (1.07–1.08) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h10m ± 8m46s |
| 4 threads | 31m48s ± 4m28s |
| 4 threads, the sample's overlap gap as a fixed cost | 24m07s ± 3m24s |
| the scanner alone (its serial part) | 9m10s ± 30.2s |
| the workers alone, over 4 | 24m07s ± 3m24s |

At 4 threads the workers bound it. Per byte: the scanner 5.3 ns a byte of bz2, the workers 3.16 ns a byte of output at 4 threads (CPU, summed over them), 2.00 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,353,975 | 15,734,662 | \`389e8f8dbb9d452c…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3018.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3923/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`bd5281b`](<https://github.com/lmmx/mibz2/commit/bd5281b77239a096fd9278e31a9de106c4253cd4>) (2026-12-24).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51500871424>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.258 s | 814 | 4.5 | 4.81× (4.76–4.86) | 11.02× (10.89–11.15) | 11.43× (11.32–11.53) | 13.06× (12.90–13.22) | 11.47× (11.34–11.60) | 11.89× (11.79–11.99) | 11.46× (11.38–11.54) | 3.59× (3.54–3.65) | 4.00× (3.96–4.05) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.211 s | 992 | 7.2 | 3.46× (3.38–3.55) | 7.15× (6.91–7.39) | 8.38× (8.22–8.55) | 8.56× (8.39–8.73) | 7.58× (7.43–7.74) | 14.46× (14.15–14.77) | 13.94× (13.68–14.21) | 4.37× (4.31–4.44) | 4.87× (4.76–4.99) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.112 s | 1,866 | 6.6 | 5.69× (5.45–5.95) | 8.31× (7.98–8.66) | 10.61× (10.20–11.02) | 9.84× (9.65–10.03) | 9.79× (9.57–10.02) | 27.01× (26.53–27.50) | 26.04× (25.46–26.63) | 8.17× (7.99–8.35) | 9.10× (8.86–9.34) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,333 | 3.1 | 0.67× (0.64–0.70) | 3.98× (3.82–4.15) | 5.30× (5.09–5.52) | 4.19× (4.02–4.36) | 7.26× (6.93–7.60) | 3.10× (2.97–3.23) | 3.09× (2.96–3.22) | 1.14× (1.10–1.19) | 2.17× (1.93–2.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,120 | 3.7 | 0.54× (0.53–0.55) | 2.89× (2.85–2.93) | 5.77× (5.69–5.86) | 3.61× (3.56–3.67) | 6.12× (6.03–6.22) | 2.68× (2.64–2.73) | 2.68× (2.64–2.72) | 0.99× (0.97–1.01) | 1.89× (1.72–2.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,072 | 3.8 | 0.54× (0.51–0.57) | 2.78× (2.71–2.85) | 5.52× (5.40–5.65) | 3.47× (3.38–3.56) | 6.11× (5.67–6.58) | 2.57× (2.50–2.64) | 2.56× (2.50–2.63) | 0.95× (0.92–0.98) | 1.81× (1.63–1.99) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 827 | 4.8 | 3.04× (3.01–3.07) | 3.44× (3.42–3.47) | 4.34× (4.26–4.43) | 4.61× (4.58–4.64) | 5.10× (5.05–5.15) | 3.13× (3.09–3.16) | 2.55× (2.53–2.56) | 2.36× (2.34–2.38) | 3.40× (3.33–3.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,101 | 6.4 | 2.24× (2.07–2.41) | 2.80× (2.58–3.04) | 4.33× (4.00–4.70) | 3.53× (3.26–3.83) | 5.04× (4.62–5.50) | 4.04× (3.73–4.38) | 3.29× (3.03–3.57) | 3.05× (2.81–3.30) | 4.39× (4.05–4.77) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,005 | 12.8 | 1.97× (1.86–2.08) | 1.91× (1.73–2.10) | 3.21× (3.05–3.38) | 2.20× (2.08–2.32) | 4.22× (4.02–4.43) | 3.70× (3.51–3.89) | 3.01× (2.87–3.16) | 2.79× (2.65–2.93) | 4.02× (3.82–4.23) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 46.4 | 1.59× (1.55–1.62) | 2.99× (2.97–3.00) | 2.74× (2.69–2.79) | 2.80× (2.77–2.83) | 3.18× (3.13–3.22) | 3.36× (3.33–3.39) | 3.55× (3.53–3.57) | 1.42× (1.41–1.43) | 1.61× (1.58–1.64) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 138 | 51.0 | 1.53× (1.51–1.56) | 2.94× (2.86–3.02) | 2.80× (2.73–2.88) | 3.64× (3.55–3.74) | 3.43× (3.36–3.51) | 5.72× (5.60–5.85) | 6.04× (5.93–6.16) | 2.42× (2.37–2.47) | 2.74× (2.67–2.81) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 165 | 67.8 | 1.53× (1.49–1.58) | 2.53× (2.45–2.61) | 2.55× (2.43–2.68) | 3.09× (3.03–3.16) | 3.37× (3.26–3.49) | 6.77× (6.60–6.95) | 7.16× (6.96–7.36) | 2.86× (2.78–2.95) | 3.24× (3.12–3.37) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.4 | 1.69× (1.68–1.70) | 3.36× (3.33–3.40) | 3.00× (2.86–3.14) | 3.04× (3.00–3.07) | 3.49× (3.38–3.61) | 4.07× (4.02–4.12) | 4.55× (4.47–4.64) | 1.72× (1.69–1.75) | 2.02× (1.99–2.04) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 141 | 48.7 | 1.47× (1.37–1.57) | 2.96× (2.76–3.18) | 2.66× (2.48–2.85) | 3.70× (3.42–4.00) | 3.27× (3.04–3.51) | 6.33× (5.91–6.78) | 7.07× (6.58–7.60) | 2.68× (2.51–2.86) | 3.13× (2.93–3.35) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 173 | 63.8 | 1.63× (1.58–1.68) | 2.74× (2.64–2.84) | 2.66× (2.57–2.75) | 3.47× (3.34–3.59) | 3.47× (3.27–3.68) | 8.08× (7.85–8.32) | 9.04× (8.72–9.36) | 3.42× (3.29–3.56) | 4.00× (3.89–4.12) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,053 | 4.1 | 0.78× (0.77–0.80) | 4.31× (4.27–4.36) | 5.40× (5.34–5.46) | 3.88× (3.84–3.92) | 8.53× (8.41–8.66) | 2.85× (2.82–2.88) | 2.92× (2.88–2.95) | 1.20× (1.18–1.21) | 2.17× (2.14–2.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 806 | 5.5 | 0.53× (0.51–0.55) | 2.50× (2.46–2.55) | 5.01× (4.91–5.11) | 3.00× (2.94–3.06) | 6.47× (6.34–6.61) | 2.19× (2.15–2.24) | 2.24× (2.20–2.29) | 0.92× (0.90–0.94) | 1.67× (1.64–1.70) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 790 | 5.5 | 0.52× (0.51–0.52) | 2.44× (2.41–2.48) | 5.03× (4.75–5.32) | 2.95× (2.91–3.00) | 6.26× (6.15–6.37) | 2.13× (2.10–2.17) | 2.18× (2.15–2.22) | 0.90× (0.88–0.91) | 1.62× (1.60–1.65) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.049 s | 324 | 11.8 | 2.33× (2.27–2.40) | 4.70× (4.57–4.84) | 5.22× (5.08–5.37) | 5.53× (5.40–5.67) | 5.65× (5.53–5.76) | 5.44× (5.33–5.56) | 5.56× (5.44–5.68) | 1.92× (1.86–1.97) | 2.25× (2.19–2.31) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 436 | 16.3 | 1.77× (1.68–1.88) | 3.84× (3.22–4.57) | 4.38× (4.10–4.67) | 4.79× (4.56–5.03) | 4.81× (4.65–4.99) | 7.29× (7.01–7.57) | 7.45× (7.17–7.73) | 2.57× (2.47–2.67) | 3.01× (2.91–3.11) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.033 s | 482 | 26.6 | 1.77× (1.70–1.83) | 2.84× (2.69–3.00) | 3.85× (3.54–4.19) | 3.96× (3.88–4.04) | 4.34× (4.22–4.45) | 8.13× (7.96–8.30) | 8.30× (8.14–8.47) | 2.86× (2.83–2.90) | 3.36× (3.27–3.45) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.78× (4.74–4.83) | 10.93× (10.81–11.05) | 11.33× (11.23–11.43) | 12.98× (12.82–13.14) | 11.39× (11.27–11.52) | 11.81× (11.71–11.91) | 11.39× (11.30–11.47) | 3.58× (3.52–3.63) | 3.96× (3.92–4.01) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.25× (3.19–3.31) | 7.20× (7.12–7.28) | 7.67× (7.55–7.79) | 8.66× (8.60–8.72) | 7.35× (7.27–7.44) | 7.45× (7.39–7.50) | 7.18× (7.14–7.22) | 2.26× (2.23–2.28) | 2.50× (2.48–2.52) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.88× (5.71–6.05) | 9.68× (9.43–9.93) | 10.74× (10.39–11.11) | 11.52× (11.20–11.85) | 10.12× (9.85–10.40) | 8.13× (8.02–8.24) | 7.84× (7.76–7.92) | 2.46× (2.42–2.51) | 2.73× (2.70–2.76) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.68–0.73) | 3.34× (3.21–3.48) | 4.52× (4.34–4.70) | 3.86× (3.72–4.01) | 6.62× (6.34–6.91) | 2.88× (2.77–3.00) | 2.88× (2.77–2.99) | 1.13× (1.09–1.17) | 1.88× (1.80–1.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.58) | 2.74× (2.68–2.79) | 4.91× (4.85–4.97) | 3.27× (3.23–3.32) | 5.45× (5.38–5.53) | 2.43× (2.40–2.47) | 2.43× (2.40–2.46) | 0.95× (0.93–0.97) | 1.59× (1.57–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.53–0.58) | 2.91× (2.85–2.97) | 4.82× (4.73–4.92) | 3.21× (3.13–3.28) | 5.53× (5.13–5.97) | 2.38× (2.32–2.44) | 2.37× (2.32–2.43) | 0.93× (0.91–0.96) | 1.55× (1.52–1.59) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.90× (2.88–2.93) | 3.17× (3.15–3.18) | 3.87× (3.75–4.00) | 4.37× (4.34–4.39) | 4.82× (4.78–4.86) | 2.98× (2.95–3.01) | 2.44× (2.43–2.46) | 2.27× (2.25–2.28) | 2.96× (2.93–2.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.37× (2.30–2.43) | 2.57× (2.49–2.65) | 3.45× (3.36–3.54) | 3.43× (3.34–3.53) | 3.73× (3.61–3.84) | 2.22× (2.15–2.29) | 1.82× (1.77–1.87) | 1.69× (1.64–1.73) | 2.20× (2.15–2.25) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.11× (2.00–2.22) | 1.76× (1.68–1.84) | 2.33× (2.23–2.43) | 2.13× (2.03–2.23) | 2.20× (2.10–2.31) | 1.13× (1.08–1.18) | 0.92× (0.88–0.96) | 0.86× (0.82–0.90) | 1.12× (1.07–1.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.58× (1.54–1.62) | 2.90× (2.88–2.92) | 2.66× (2.62–2.69) | 2.77× (2.74–2.80) | 3.14× (3.09–3.18) | 3.32× (3.29–3.35) | 3.50× (3.49–3.52) | 1.41× (1.40–1.43) | 1.54× (1.53–1.56) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.48–1.49) | 2.80× (2.77–2.82) | 2.48× (2.46–2.49) | 3.35× (3.32–3.38) | 2.93× (2.89–2.96) | 3.02× (2.99–3.04) | 3.19× (3.17–3.20) | 1.29× (1.27–1.30) | 1.40× (1.40–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.62–1.74) | 2.69× (2.63–2.76) | 2.28× (2.23–2.32) | 3.09× (3.01–3.16) | 2.93× (2.86–3.00) | 2.28× (2.23–2.32) | 2.40× (2.36–2.45) | 0.97× (0.95–0.99) | 1.06× (1.04–1.08) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.68× (1.67–1.69) | 3.28× (3.25–3.30) | 2.92× (2.80–3.05) | 3.01× (2.97–3.04) | 3.45× (3.34–3.57) | 4.02× (3.98–4.07) | 4.50× (4.41–4.58) | 1.71× (1.68–1.74) | 1.95× (1.93–1.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.40–1.60) | 2.93× (2.75–3.12) | 2.50× (2.34–2.66) | 3.48× (3.28–3.68) | 2.95× (2.76–3.16) | 3.40× (3.19–3.63) | 3.80× (3.54–4.08) | 1.45× (1.36–1.55) | 1.65× (1.55–1.77) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.86× (1.80–1.92) | 3.02× (2.86–3.19) | 2.41× (2.34–2.48) | 3.31× (3.22–3.39) | 3.19× (3.10–3.28) | 2.68× (2.61–2.75) | 3.00× (2.91–3.09) | 1.14× (1.11–1.17) | 1.30× (1.26–1.34) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.81–0.83) | 3.01× (2.99–3.03) | 4.15× (4.12–4.17) | 3.44× (3.40–3.47) | 7.38× (7.28–7.47) | 2.57× (2.54–2.59) | 2.62× (2.59–2.65) | 1.18× (1.15–1.20) | 1.66× (1.64–1.68) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.19× (2.16–2.22) | 3.92× (3.86–3.99) | 2.66× (2.62–2.71) | 5.50× (5.41–5.59) | 1.93× (1.90–1.96) | 1.97× (1.94–2.00) | 0.88× (0.87–0.90) | 1.25× (1.23–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.54× (0.54–0.55) | 2.40× (2.35–2.45) | 3.99× (3.80–4.19) | 2.68× (2.64–2.73) | 5.46× (5.35–5.56) | 1.93× (1.90–1.96) | 1.97× (1.93–2.01) | 0.88× (0.86–0.91) | 1.25× (1.22–1.27) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.22–2.36) | 4.45× (4.35–4.56) | 5.00× (4.87–5.13) | 5.38× (5.25–5.51) | 5.49× (5.38–5.60) | 5.29× (5.18–5.40) | 5.40× (5.29–5.52) | 1.89× (1.83–1.94) | 2.07× (2.03–2.11) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.77× (1.75–1.79) | 3.57× (3.37–3.78) | 3.94× (3.79–4.10) | 4.52× (4.43–4.61) | 4.14× (4.08–4.19) | 3.85× (3.79–3.92) | 3.94× (3.86–4.01) | 1.38× (1.35–1.40) | 1.51× (1.48–1.54) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.73–1.84) | 2.78× (2.70–2.87) | 3.20× (2.98–3.43) | 3.42× (3.35–3.49) | 3.25× (3.17–3.33) | 2.36× (2.33–2.39) | 2.41× (2.38–2.44) | 0.84× (0.83–0.85) | 0.92× (0.91–0.93) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.57× (0.55–0.59) | 1.68× (1.68–1.68) | 1.36× (1.35–1.38) | 18.97× (18.94–19.00) | 0.47× (0.47–0.47) | 0.50× (0.49–0.50) | 0.74× (0.73–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.37) | 0.43× (0.38–0.49) | 0.72× (0.70–0.75) | 0.61× (0.60–0.63) | 5.79× (5.59–5.99) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.82–0.85) | 1.18× (1.04–1.33) | 1.49× (1.47–1.52) | 1.32× (1.29–1.35) | 8.71× (8.59–8.83) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.80) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.18× (0.17–0.18) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.91× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.68) | 0.56× (0.56–0.57) | 2.16× (2.15–2.17) | 0.86× (0.85–0.87) | 10.22× (10.17–10.27) | 0.85× (0.84–0.85) | 0.88× (0.87–0.89) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.73) | 0.64× (0.60–0.69) | 1.64× (1.62–1.66) | 0.83× (0.82–0.84) | 5.95× (5.87–6.03) | 0.49× (0.49–0.50) | 0.51× (0.51–0.52) | 0.56× (0.55–0.56) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.66× (0.62–0.71) | 0.71× (0.65–0.78) | 1.19× (1.12–1.26) | 0.73× (0.69–0.77) | 3.47× (3.28–3.68) | 0.28× (0.26–0.29) | 0.29× (0.27–0.31) | 0.31× (0.30–0.33) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.75–0.76) | 5.30× (5.29–5.31) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.55× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 36 MB | 0.55× (0.54–0.56) | 0.46× (0.45–0.47) | 0.98× (0.96–1.00) | 0.80× (0.79–0.82) | 3.41× (3.35–3.48) | 0.22× (0.21–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.70× (0.68–0.73) | 0.50× (0.48–0.51) | 0.95× (0.92–0.97) | 0.89× (0.87–0.91) | 2.76× (2.68–2.83) | 0.17× (0.17–0.17) | 0.18× (0.18–0.19) | 0.27× (0.26–0.28) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 22 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.35× (5.34–5.37) | 0.34× (0.34–0.34) | 0.36× (0.36–0.37) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.51× (0.50–0.52) | 0.39× (0.36–0.43) | 0.91× (0.89–0.93) | 0.76× (0.74–0.79) | 3.13× (3.08–3.18) | 0.20× (0.19–0.20) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.64–0.66) | 0.52× (0.48–0.55) | 0.86× (0.85–0.87) | 0.87× (0.85–0.90) | 2.49× (2.47–2.52) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.28× (0.27–0.29) | 1.27× (1.26–1.27) | 0.91× (0.91–0.92) | 6.35× (6.33–6.37) | 0.43× (0.43–0.43) | 0.45× (0.45–0.45) | 1.09× (1.09–1.10) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.88–0.89) | 6.08× (6.05–6.11) | 0.41× (0.41–0.41) | 0.43× (0.43–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.88× (0.87–0.88) | 6.04× (6.01–6.08) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.51) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.75) | 7.03× (6.99–7.07) | 0.44× (0.44–0.45) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.53) | 0.47× (0.43–0.51) | 1.14× (1.10–1.17) | 0.78× (0.75–0.82) | 3.81× (3.70–3.92) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.38× (0.36–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.46× (0.42–0.51) | 0.93× (0.90–0.96) | 0.75× (0.73–0.77) | 2.35× (2.29–2.40) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 814 | 1.24 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 992 | 1.97 | 1.59× (1.57–1.60) | 61% | 1.04× (1.03–1.06) | 1.08× (1.06–1.10) |
| 4: all 4 CPUs, sharing SMT siblings | 1,866 | 1.79 | 1.45× (1.44–1.46) | 57% | 1.29× (1.25–1.32) | 1.78× (1.75–1.82) |

**Best:** mibz2 at 4 threads (1,866 MB/s); lbzip2 at 4 threads (224 MB/s); pbz2 at 4 threads (330 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.19, lbzip2 1t 0.07, lbzip2 2t 0.23, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.35, pbz2 4t 0.51. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.26 | 0.01 | 0.07 | 0.112 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3678 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 52.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.5% |
| MTF + RLE2 | 1.57 | 18.6% |
| T-vector build | 1.51 | 17.9% |
| walk (the one each build uses) | 4.29 | 50.7% |
| of which: segment assembly | 0.19 | 2.2% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.0% |
| **total** | 8.45 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.392 | 1.065 | (in its total) | 2.71× (2.70–2.72) |  |
| walk | 1.081 | 2.059 | (in its total) | 1.91× (1.89–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.056 | 0.045 | (in its total) | 0.82× (0.79–0.86) |  |
| inverse BWT, total | 1.528 | 3.170 | 1.880 | 2.07× (2.06–2.09) | 1.23× (1.23–1.24) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 37m28s ± 4m26s |
| 4 threads | 16m30s ± 2m20s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m21s ± 1m20s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 9m21s ± 1m20s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.23 ns a byte of output at 4 threads (CPU, summed over them), 1.04 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3678.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

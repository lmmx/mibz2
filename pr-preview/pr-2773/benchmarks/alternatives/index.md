# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2773/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`b6de3fa`](<https://github.com/lmmx/mibz2/commit/b6de3fa60c41370a72a20f9eb4d707c69c576631>) (2026-12-07).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/47889340457>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.376 s | 558 | 6.7 | 3.39× (3.34–3.44) | 7.90× (7.70–8.10) | 8.15× (7.93–8.38) | 9.32× (9.02–9.64) | 7.94× (7.81–8.08) | 8.43× (8.23–8.63) | 8.11× (7.96–8.27) | 2.54× (2.46–2.63) | 2.83× (2.76–2.90) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.222 s | 944 | 7.4 | 3.50× (3.39–3.61) | 6.81× (6.57–7.06) | 8.01× (7.65–8.39) | 8.37× (7.94–8.81) | 7.36× (6.98–7.75) | 14.09× (13.45–14.76) | 13.57× (12.94–14.22) | 4.25× (4.00–4.52) | 4.73× (4.52–4.95) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.184 s | 1,141 | 12.0 | 3.56× (3.40–3.71) | 5.16× (4.84–5.49) | 6.45× (6.23–6.68) | 6.24× (5.98–6.51) | 6.08× (5.79–6.39) | 17.18× (16.62–17.75) | 16.54× (16.00–17.09) | 5.18× (5.07–5.30) | 5.77× (5.63–5.91) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,262 | 3.2 | 0.67× (0.62–0.72) | 3.84× (3.75–3.93) | 5.10× (4.99–5.22) | 4.08× (3.99–4.18) | 7.15× (7.00–7.30) | 2.98× (2.92–3.05) | 2.98× (2.92–3.05) | 1.16× (1.12–1.21) | 2.41× (2.22–2.61) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,081 | 3.9 | 0.52× (0.51–0.53) | 2.84× (2.70–2.98) | 5.61× (5.50–5.73) | 3.54× (3.46–3.63) | 5.98× (5.87–6.08) | 2.59× (2.54–2.63) | 2.59× (2.54–2.63) | 1.01× (0.98–1.04) | 2.09× (1.92–2.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,064 | 3.9 | 0.52× (0.51–0.53) | 2.72× (2.66–2.79) | 5.42× (5.30–5.55) | 3.44× (3.37–3.51) | 5.96× (5.80–6.12) | 2.52× (2.47–2.58) | 2.52× (2.47–2.58) | 0.98× (0.94–1.02) | 2.04× (1.88–2.21) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 817 | 4.8 | 3.05× (2.98–3.12) | 3.36× (3.27–3.46) | 4.20× (4.08–4.32) | 4.52× (4.39–4.65) | 5.12× (4.94–5.31) | 3.05× (2.96–3.14) | 2.49× (2.42–2.56) | 2.39× (2.34–2.44) | 3.35× (3.25–3.45) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,074 | 6.6 | 2.12× (1.79–2.50) | 2.63× (2.31–2.99) | 4.12× (3.56–4.76) | 3.26× (2.75–3.86) | 4.98× (4.61–5.39) | 3.71× (3.14–4.39) | 3.04× (2.57–3.58) | 2.91× (2.50–3.39) | 4.08× (3.45–4.82) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,048 | 13.0 | 2.11× (1.96–2.27) | 2.11× (1.91–2.32) | 3.30× (3.12–3.49) | 2.32× (2.16–2.48) | 4.40× (4.19–4.61) | 3.84× (3.65–4.05) | 3.14× (2.99–3.31) | 3.01× (2.84–3.20) | 4.22× (4.02–4.44) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.105 s | 76 | 49.2 | 1.49× (1.46–1.53) | 2.84× (2.77–2.91) | 2.60× (2.53–2.67) | 2.66× (2.61–2.71) | 3.01× (2.91–3.11) | 3.17× (3.12–3.23) | 3.28× (3.20–3.35) | 1.39× (1.32–1.46) | 1.60× (1.53–1.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.062 s | 129 | 55.0 | 1.48× (1.37–1.60) | 2.88× (2.77–2.99) | 2.81× (2.63–2.99) | 3.36× (3.27–3.47) | 3.26× (3.09–3.43) | 5.28× (5.10–5.47) | 5.45× (5.27–5.64) | 2.31× (2.20–2.42) | 2.66× (2.51–2.82) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.051 s | 158 | 72.2 | 1.51× (1.49–1.54) | 2.68× (2.38–3.02) | 2.87× (2.59–3.19) | 3.24× (3.01–3.49) | 3.60× (3.35–3.87) | 6.66× (6.57–6.75) | 6.87× (6.76–6.99) | 2.91× (2.79–3.03) | 3.35× (3.22–3.48) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.113 s | 85 | 44.2 | 1.67× (1.64–1.70) | 3.31× (3.22–3.40) | 2.86× (2.79–2.94) | 2.99× (2.88–3.11) | 3.37× (3.27–3.47) | 3.97× (3.91–4.03) | 4.24× (4.18–4.29) | 1.74× (1.72–1.76) | 1.99× (1.96–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.069 s | 138 | 50.4 | 1.45× (1.33–1.58) | 2.94× (2.70–3.21) | 2.75× (2.51–3.01) | 3.67× (3.36–4.00) | 3.30× (3.05–3.58) | 6.21× (5.73–6.74) | 6.64× (6.11–7.20) | 2.73× (2.50–2.98) | 3.11× (2.86–3.39) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 172 | 67.7 | 1.64× (1.60–1.68) | 2.81× (2.66–2.97) | 3.00× (2.71–3.33) | 3.65× (3.50–3.82) | 3.52× (3.38–3.68) | 8.05× (7.87–8.24) | 8.60× (8.41–8.80) | 3.54× (3.46–3.61) | 4.03× (3.95–4.11) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,020 | 4.3 | 0.77× (0.75–0.79) | 4.16× (4.06–4.27) | 5.21× (5.08–5.34) | 3.78× (3.68–3.89) | 8.29× (8.01–8.58) | 2.78× (2.71–2.85) | 2.82× (2.74–2.89) | 1.18× (1.16–1.21) | 2.10× (2.05–2.15) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 787 | 5.6 | 0.51× (0.50–0.53) | 2.43× (2.38–2.47) | 4.99× (4.66–5.34) | 2.93× (2.88–2.98) | 6.38× (6.23–6.53) | 2.15× (2.10–2.19) | 2.17× (2.13–2.21) | 0.91× (0.89–0.93) | 1.62× (1.59–1.65) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 772 | 5.6 | 0.53× (0.47–0.60) | 2.37× (2.25–2.50) | 4.72× (4.48–4.98) | 2.86× (2.72–3.01) | 6.22× (5.89–6.57) | 2.09× (1.98–2.21) | 2.12× (2.01–2.23) | 0.89× (0.84–0.95) | 1.57× (1.49–1.66) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 311 | 12.3 | 2.27× (2.21–2.33) | 4.53× (4.45–4.61) | 5.04× (4.91–5.18) | 5.38× (5.20–5.57) | 5.48× (5.37–5.59) | 5.35× (5.25–5.45) | 5.36× (5.15–5.59) | 1.94× (1.86–2.03) | 2.21× (2.15–2.27) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.039 s | 403 | 17.3 | 1.61× (1.51–1.72) | 3.26× (3.03–3.50) | 4.22× (3.86–4.60) | 4.54× (4.19–4.91) | 4.45× (4.20–4.71) | 6.80× (6.36–7.27) | 6.81× (6.24–7.44) | 2.47× (2.33–2.61) | 2.80× (2.61–3.02) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.035 s | 456 | 27.5 | 1.71× (1.64–1.78) | 2.75× (2.66–2.85) | 4.03× (3.71–4.38) | 3.82× (3.72–3.93) | 4.20× (4.10–4.30) | 7.95× (7.67–8.24) | 7.97× (7.47–8.50) | 2.88× (2.79–2.98) | 3.28× (3.14–3.42) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.38× (3.33–3.43) | 7.85× (7.66–8.05) | 8.10× (7.88–8.33) | 9.28× (8.98–9.59) | 7.91× (7.78–8.05) | 8.39× (8.19–8.59) | 8.08× (7.92–8.23) | 2.54× (2.45–2.62) | 2.81× (2.74–2.88) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.31× (3.20–3.43) | 7.02× (6.75–7.31) | 7.52× (7.38–7.67) | 8.75× (8.47–9.03) | 7.30× (7.04–7.57) | 7.43× (7.22–7.64) | 7.15× (6.90–7.41) | 2.24× (2.15–2.35) | 2.49× (2.38–2.60) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.31× (3.18–3.45) | 5.38× (5.03–5.76) | 5.89× (5.65–6.14) | 6.49× (6.19–6.81) | 5.59× (5.29–5.90) | 4.61× (4.44–4.77) | 4.43× (4.28–4.59) | 1.39× (1.36–1.42) | 1.54× (1.51–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.66–0.76) | 3.26× (3.18–3.34) | 4.43× (4.32–4.55) | 3.77× (3.68–3.86) | 6.52× (6.39–6.66) | 2.78× (2.72–2.84) | 2.78× (2.72–2.84) | 1.14× (1.10–1.19) | 1.82× (1.78–1.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.66× (2.56–2.77) | 4.87× (4.76–4.99) | 3.23× (3.14–3.32) | 5.33× (5.25–5.41) | 2.35× (2.31–2.39) | 2.35× (2.31–2.39) | 0.97× (0.94–0.99) | 1.54× (1.51–1.57) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.56) | 2.89× (2.82–2.97) | 4.81× (4.70–4.93) | 3.19× (3.13–3.25) | 5.41× (5.27–5.54) | 2.34× (2.30–2.39) | 2.34× (2.30–2.39) | 0.96× (0.93–1.00) | 1.54× (1.50–1.57) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.91× (2.84–2.97) | 3.10× (3.02–3.19) | 3.76× (3.68–3.84) | 4.27× (4.16–4.39) | 4.84× (4.67–5.02) | 2.91× (2.82–2.99) | 2.39× (2.33–2.45) | 2.29× (2.25–2.34) | 2.95× (2.88–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.35× (2.26–2.45) | 2.53× (2.45–2.61) | 3.37× (3.24–3.52) | 3.31× (3.18–3.45) | 3.70× (3.65–3.75) | 2.13× (2.04–2.22) | 1.75× (1.68–1.82) | 1.68× (1.63–1.73) | 2.16× (2.06–2.26) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.04–2.22) | 1.73× (1.65–1.82) | 2.31× (2.24–2.38) | 2.09× (2.02–2.16) | 2.16× (2.10–2.23) | 1.10× (1.07–1.14) | 0.91× (0.88–0.94) | 0.87× (0.84–0.90) | 1.12× (1.09–1.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.45–1.52) | 2.77× (2.71–2.83) | 2.51× (2.45–2.58) | 2.63× (2.58–2.68) | 2.97× (2.87–3.07) | 3.14× (3.08–3.19) | 3.24× (3.17–3.31) | 1.38× (1.31–1.45) | 1.53× (1.46–1.60) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.42) | 2.81× (2.70–2.93) | 2.49× (2.34–2.64) | 3.16× (3.12–3.20) | 2.85× (2.72–2.97) | 2.82× (2.78–2.86) | 2.91× (2.89–2.93) | 1.24× (1.19–1.29) | 1.38× (1.31–1.45) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.62× (1.56–1.68) | 2.88× (2.49–3.33) | 2.61× (2.31–2.94) | 3.21× (2.94–3.49) | 3.19× (2.87–3.55) | 2.18× (2.13–2.23) | 2.25× (2.21–2.29) | 0.96× (0.92–1.00) | 1.07× (1.02–1.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.66× (1.63–1.69) | 3.24× (3.15–3.33) | 2.79× (2.72–2.87) | 2.96× (2.84–3.08) | 3.33× (3.22–3.44) | 3.91× (3.84–3.98) | 4.18× (4.11–4.24) | 1.73× (1.70–1.75) | 1.93× (1.90–1.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.41–1.57) | 2.97× (2.80–3.16) | 2.56× (2.40–2.73) | 3.46× (3.26–3.67) | 3.03× (2.85–3.22) | 3.34× (3.17–3.52) | 3.57× (3.39–3.76) | 1.47× (1.39–1.56) | 1.65× (1.56–1.73) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.83× (1.80–1.86) | 3.13× (2.91–3.36) | 2.76× (2.40–3.17) | 3.45× (3.26–3.64) | 3.19× (2.99–3.41) | 2.57× (2.54–2.61) | 2.75× (2.71–2.79) | 1.14× (1.12–1.16) | 1.27× (1.25–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.78–0.81) | 2.92× (2.84–3.00) | 4.07× (3.97–4.18) | 3.36× (3.27–3.44) | 7.16× (6.94–7.40) | 2.50× (2.45–2.56) | 2.54× (2.47–2.60) | 1.16× (1.13–1.18) | 1.60× (1.57–1.64) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.56× (0.55–0.57) | 2.17× (2.14–2.20) | 4.05× (3.82–4.29) | 2.62× (2.58–2.66) | 5.44× (5.33–5.56) | 1.90× (1.86–1.94) | 1.92× (1.89–1.96) | 0.88× (0.86–0.90) | 1.22× (1.20–1.24) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.51–0.66) | 2.37× (2.31–2.43) | 3.96× (3.85–4.08) | 2.66× (2.60–2.72) | 5.53× (5.38–5.68) | 1.93× (1.87–1.98) | 1.95× (1.90–2.00) | 0.89× (0.86–0.92) | 1.23× (1.20–1.26) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.22× (2.16–2.29) | 4.30× (4.24–4.37) | 4.82× (4.70–4.93) | 5.23× (5.06–5.41) | 5.33× (5.22–5.43) | 5.21× (5.11–5.31) | 5.22× (5.01–5.43) | 1.91× (1.83–2.00) | 2.06× (2.01–2.11) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.70× (1.66–1.74) | 3.31× (3.22–3.41) | 3.79× (3.71–3.87) | 4.36× (4.22–4.50) | 3.96× (3.82–4.09) | 3.71× (3.58–3.85) | 3.72× (3.50–3.95) | 1.36× (1.31–1.41) | 1.46× (1.41–1.52) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.71× (1.66–1.75) | 2.78× (2.70–2.86) | 3.47× (3.08–3.91) | 3.37× (3.27–3.46) | 3.21× (3.16–3.27) | 2.33× (2.27–2.40) | 2.33× (2.20–2.47) | 0.85× (0.82–0.89) | 0.92× (0.89–0.96) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.35× (0.34–0.36) | 1.01× (1.01–1.01) | 0.82× (0.81–0.83) | 11.44× (11.42–11.46) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 58 MB | 0.33× (0.32–0.34) | 0.45× (0.38–0.53) | 0.68× (0.66–0.70) | 0.58× (0.56–0.60) | 5.44× (5.26–5.62) | 0.13× (0.13–0.14) | 0.14× (0.13–0.14) | 0.21× (0.20–0.22) | 0.10× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 89 MB | 0.34× (0.32–0.37) | 0.46× (0.38–0.55) | 0.62× (0.58–0.65) | 0.54× (0.50–0.58) | 3.56× (3.36–3.77) | 0.08× (0.08–0.09) | 0.09× (0.08–0.10) | 0.14× (0.13–0.14) | 0.07× (0.06–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.84× (4.84–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.93–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.58) | 2.24× (2.23–2.25) | 0.88× (0.88–0.89) | 10.56× (10.51–10.60) | 0.86× (0.86–0.87) | 0.91× (0.90–0.91) | 0.98× (0.97–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.73) | 0.69× (0.64–0.75) | 1.68× (1.64–1.72) | 0.84× (0.83–0.86) | 6.08× (5.94–6.23) | 0.50× (0.48–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.67–0.75) | 0.77× (0.72–0.82) | 1.26× (1.21–1.31) | 0.78× (0.74–0.82) | 3.69× (3.53–3.85) | 0.29× (0.28–0.30) | 0.30× (0.29–0.32) | 0.33× (0.31–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.13–5.16) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.47–0.51) | 0.41× (0.39–0.42) | 0.88× (0.86–0.90) | 0.71× (0.69–0.73) | 3.03× (2.96–3.11) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.63× (0.62–0.65) | 0.45× (0.44–0.45) | 0.86× (0.85–0.87) | 0.81× (0.78–0.84) | 2.51× (2.48–2.54) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.32) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.17–5.20) | 0.33× (0.32–0.33) | 0.34× (0.34–0.34) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.48) | 0.37× (0.35–0.40) | 0.83× (0.80–0.86) | 0.71× (0.68–0.73) | 2.84× (2.74–2.95) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.61) | 0.48× (0.45–0.50) | 0.80× (0.79–0.81) | 0.81× (0.79–0.84) | 2.29× (2.26–2.31) | 0.14× (0.14–0.14) | 0.14× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.46) | 0.28× (0.27–0.29) | 1.28× (1.27–1.28) | 0.92× (0.92–0.93) | 6.41× (6.39–6.43) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.14–6.18) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.16× (6.13–6.19) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.04× (7.01–7.07) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.46–0.50) | 0.41× (0.38–0.45) | 1.09× (1.04–1.14) | 0.72× (0.70–0.75) | 3.57× (3.41–3.73) | 0.22× (0.21–0.23) | 0.23× (0.22–0.24) | 0.35× (0.33–0.36) | 0.17× (0.16–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.50× (0.48–0.51) | 0.45× (0.41–0.49) | 0.91× (0.88–0.94) | 0.75× (0.73–0.78) | 2.34× (2.29–2.39) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 558 | 1.80 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 944 | 2.00 | 1.13× (1.09–1.17) | 84% | 1.01× (0.98–1.04) | 1.11× (1.07–1.15) |
| 4: all 4 CPUs, sharing SMT siblings | 1,141 | 3.24 | 1.82× (1.75–1.89) | 51% | 1.25× (1.18–1.32) | 1.79× (1.75–1.82) |

**Best:** mibz2 at 4 threads (1,141 MB/s); lbzip2 at 4 threads (225 MB/s); pbz2 at 4 threads (321 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.00, lbzip2 1t 0.07, lbzip2 2t 0.28, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.36, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 10%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.55 | 0.02 | 0.07 | 0.184 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.5% |
| MTF + RLE2 | 1.58 | 18.6% |
| T-vector build | 1.52 | 17.8% |
| walk (the one each build uses) | 4.31 | 50.7% |
| of which: segment assembly | 0.18 | 2.1% |
| RLE1 | 0.11 | 1.3% |
| CRC | 0.26 | 3.0% |
| **total** | 8.51 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.392 | 1.060 | (in its total) | 2.70× (2.68–2.71) |  |
| walk | 1.078 | 2.042 | (in its total) | 1.90× (1.88–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.051 | 0.042 | (in its total) | 0.82× (0.76–0.89) |  |
| inverse BWT, total | 1.523 | 3.143 | 1.878 | 2.07× (2.05–2.09) | 1.24× (1.23–1.25) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m49s ± 6m42s |
| 4 threads | 26m55s ± 3m52s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m58s ± 2m55s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 19m58s ± 2m55s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.62 ns a byte of output at 4 threads (CPU, summed over them), 1.56 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-2274/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`752b62b`](<https://github.com/lmmx/mibz2/commit/752b62bdc8afa31d010135d6f6ea06097ecfdc42>) (2026-12-02).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46882568369>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.290 s | 722 | 3.6 | 3.05× (3.01–3.09) | 7.75× (7.60–7.90) | 8.04× (7.94–8.15) | 9.18× (9.05–9.31) | 8.14× (7.98–8.31) | 8.33× (8.18–8.48) | 7.95× (7.82–8.07) | 2.41× (2.37–2.45) | 2.75× (2.71–2.79) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.185 s | 1,134 | 4.3 | 3.10× (2.96–3.26) | 6.53× (6.10–6.99) | 7.98× (7.48–8.52) | 7.91× (7.53–8.31) | 7.00× (6.62–7.41) | 12.98× (12.31–13.68) | 12.38× (11.69–13.11) | 3.75× (3.57–3.95) | 4.28× (4.07–4.51) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.155 s | 1,350 | 6.8 | 3.17× (2.90–3.45) | 5.16× (4.71–5.66) | 6.85× (6.16–7.62) | 5.95× (5.49–6.44) | 5.99× (5.66–6.34) | 15.77× (15.07–16.50) | 15.03× (14.33–15.77) | 4.56× (4.32–4.81) | 5.20× (4.94–5.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.013 s | 1,538 | 1.9 | 0.65× (0.63–0.67) | 4.04× (3.72–4.39) | 5.32× (5.10–5.55) | 4.17× (4.11–4.23) | 7.43× (7.28–7.59) | 3.12× (3.06–3.18) | 3.12× (3.07–3.18) | 1.13× (1.12–1.14) | 2.42× (2.26–2.58) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,246 | 2.4 | 0.46× (0.40–0.53) | 2.68× (2.30–3.12) | 5.27× (4.51–6.16) | 3.21× (2.75–3.74) | 5.61× (4.78–6.58) | 2.38× (2.03–2.80) | 2.39× (2.03–2.80) | 0.87× (0.74–1.01) | 1.84× (1.55–2.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.016 s | 1,220 | 2.4 | 0.48× (0.47–0.49) | 3.01× (2.74–3.31) | 5.54× (5.28–5.81) | 3.45× (3.30–3.60) | 5.95× (5.83–6.08) | 2.50× (2.41–2.60) | 2.51× (2.43–2.58) | 0.91× (0.88–0.94) | 1.94× (1.81–2.08) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.017 s | 1,143 | 2.5 | 3.16× (3.05–3.29) | 4.14× (4.01–4.27) | 4.74× (4.50–5.00) | 5.05× (4.82–5.30) | 5.93× (5.65–6.21) | 3.33× (3.14–3.53) | 2.94× (2.79–3.09) | 2.36× (2.28–2.45) | 3.54× (3.32–3.78) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.015 s | 1,285 | 3.9 | 1.99× (1.53–2.59) | 2.82× (2.06–3.87) | 3.83× (3.04–4.82) | 3.26× (2.54–4.19) | 4.89× (3.82–6.26) | 3.48× (2.72–4.44) | 3.06× (2.40–3.91) | 2.47× (1.95–3.12) | 3.70× (2.97–4.60) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.017 s | 1,130 | 8.2 | 1.79× (1.62–1.97) | 1.92× (1.64–2.24) | 3.07× (2.73–3.46) | 2.21× (1.98–2.46) | 4.12× (3.71–4.58) | 3.30× (2.93–3.73) | 2.91× (2.60–3.26) | 2.34× (2.10–2.61) | 3.51× (3.12–3.96) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.083 s | 96 | 27.5 | 1.44× (1.42–1.46) | 3.20× (3.11–3.30) | 2.84× (2.79–2.89) | 2.77× (2.72–2.82) | 3.13× (3.03–3.23) | 3.48× (3.43–3.53) | 3.56× (3.51–3.62) | 1.47× (1.45–1.49) | 1.54× (1.50–1.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.052 s | 152 | 32.4 | 1.29× (1.19–1.40) | 2.83× (2.57–3.12) | 2.69× (2.48–2.92) | 3.30× (3.02–3.62) | 3.16× (2.91–3.44) | 5.36× (4.95–5.80) | 5.49× (5.02–6.00) | 2.26× (2.09–2.45) | 2.37× (2.20–2.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.041 s | 197 | 41.6 | 1.51× (1.34–1.69) | 2.69× (2.53–2.86) | 2.66× (2.58–2.74) | 3.28× (2.98–3.60) | 3.58× (3.35–3.83) | 7.04× (6.88–7.20) | 7.21× (7.01–7.42) | 2.97× (2.90–3.04) | 3.12× (3.04–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.086 s | 112 | 23.6 | 1.58× (1.55–1.61) | 3.85× (3.73–3.96) | 3.16× (3.10–3.23) | 3.14× (3.11–3.17) | 3.60× (3.51–3.70) | 4.66× (4.49–4.83) | 4.89× (4.84–4.93) | 1.76× (1.75–1.78) | 1.89× (1.86–1.92) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.055 s | 176 | 28.6 | 1.46× (1.41–1.51) | 3.60× (3.21–4.04) | 2.98× (2.84–3.13) | 4.14× (3.83–4.47) | 3.54× (3.41–3.69) | 7.38× (7.11–7.67) | 7.75× (7.49–8.01) | 2.80× (2.71–2.89) | 2.99× (2.90–3.10) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.044 s | 216 | 38.7 | 1.55× (1.52–1.59) | 2.98× (2.89–3.07) | 2.84× (2.75–2.94) | 3.76× (3.59–3.95) | 3.76× (3.40–4.17) | 9.08× (8.78–9.38) | 9.53× (9.21–9.85) | 3.44× (3.33–3.55) | 3.68× (3.57–3.80) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.008 s | 1,235 | 2.6 | 0.78× (0.70–0.88) | 3.88× (3.66–4.12) | 5.20× (5.13–5.28) | 3.79× (3.74–3.84) | 8.61× (8.52–8.69) | 2.80× (2.77–2.84) | 2.90× (2.71–3.10) | 1.20× (1.17–1.22) | 2.52× (2.49–2.55) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 922 | 3.5 | 0.48× (0.46–0.49) | 2.84× (2.78–2.91) | 4.87× (4.76–4.99) | 2.89× (2.81–2.97) | 6.47× (6.26–6.70) | 2.11× (2.06–2.16) | 2.18× (2.03–2.35) | 0.90× (0.88–0.92) | 1.90× (1.85–1.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 922 | 3.4 | 0.48× (0.47–0.50) | 3.02× (2.68–3.40) | 4.99× (4.77–5.21) | 2.88× (2.83–2.93) | 6.45× (6.30–6.61) | 2.12× (2.07–2.17) | 2.19× (2.05–2.35) | 0.90× (0.89–0.92) | 1.91× (1.86–1.95) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.038 s | 420 | 6.5 | 2.21× (2.18–2.23) | 5.01× (4.93–5.10) | 5.55× (5.45–5.65) | 5.79× (5.59–6.01) | 5.99× (5.90–6.09) | 5.82× (5.73–5.92) | 5.66× (5.52–5.80) | 1.93× (1.90–1.97) | 2.27× (2.17–2.37) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.032 s | 500 | 9.6 | 1.49× (1.34–1.64) | 3.52× (3.19–3.89) | 4.23× (3.57–5.02) | 4.21× (3.85–4.60) | 4.40× (3.98–4.86) | 6.57× (6.01–7.18) | 6.38× (5.83–6.99) | 2.18× (1.99–2.39) | 2.56× (2.32–2.82) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.028 s | 577 | 15.5 | 1.68× (1.63–1.74) | 2.87× (2.53–3.25) | 3.97× (3.52–4.49) | 4.05× (3.72–4.42) | 4.46× (4.16–4.79) | 7.91× (7.51–8.32) | 7.68× (7.32–8.06) | 2.63× (2.50–2.76) | 3.08× (2.90–3.27) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.03× (2.99–3.07) | 7.70× (7.55–7.84) | 7.98× (7.88–8.09) | 9.13× (9.01–9.26) | 8.10× (7.94–8.26) | 8.29× (8.14–8.44) | 7.90× (7.78–8.03) | 2.40× (2.36–2.44) | 2.72× (2.68–2.77) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 2.81× (2.71–2.90) | 6.78× (6.34–7.24) | 7.31× (6.91–7.75) | 8.22× (7.86–8.59) | 6.94× (6.56–7.34) | 6.86× (6.45–7.29) | 6.54× (6.12–6.99) | 1.99× (1.87–2.11) | 2.25× (2.12–2.40) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.03× (2.84–3.23) | 5.69× (5.24–6.18) | 6.48× (5.86–7.15) | 6.60× (6.07–7.17) | 5.81× (5.48–6.16) | 4.49× (4.23–4.76) | 4.28× (4.02–4.55) | 1.30× (1.22–1.39) | 1.47× (1.38–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.67–0.71) | 3.52× (3.24–3.83) | 4.36× (4.31–4.42) | 3.81× (3.76–3.86) | 6.70× (6.57–6.84) | 2.88× (2.83–2.94) | 2.88× (2.83–2.94) | 1.12× (1.11–1.14) | 2.03× (1.99–2.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.49× (0.42–0.57) | 2.37× (2.02–2.79) | 4.23× (3.57–5.01) | 2.82× (2.39–3.33) | 4.84× (4.08–5.74) | 2.10× (1.77–2.49) | 2.10× (1.77–2.50) | 0.82× (0.69–0.97) | 1.48× (1.24–1.76) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.52) | 2.89× (2.70–3.10) | 4.69× (4.50–4.89) | 3.16× (3.01–3.32) | 5.32× (5.21–5.44) | 2.30× (2.21–2.39) | 2.30× (2.23–2.37) | 0.90× (0.87–0.92) | 1.62× (1.57–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.97× (2.86–3.08) | 3.49× (3.40–3.58) | 4.13× (3.99–4.27) | 4.68× (4.48–4.90) | 5.48× (5.24–5.73) | 3.11× (2.95–3.29) | 2.76× (2.63–2.90) | 2.24× (2.16–2.32) | 3.05× (2.89–3.21) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.14× (1.71–2.68) | 2.60× (1.94–3.50) | 2.94× (2.36–3.66) | 3.14× (2.53–3.90) | 3.66× (2.93–4.57) | 1.95× (1.56–2.44) | 1.73× (1.39–2.15) | 1.40× (1.13–1.73) | 1.91× (1.57–2.31) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 1.87× (1.70–2.06) | 1.66× (1.51–1.82) | 1.95× (1.83–2.09) | 1.93× (1.78–2.09) | 2.07× (1.91–2.24) | 0.98× (0.89–1.09) | 0.87× (0.79–0.95) | 0.70× (0.65–0.77) | 0.96× (0.88–1.04) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.43× (1.42–1.45) | 3.08× (2.98–3.18) | 2.74× (2.68–2.79) | 2.74× (2.69–2.79) | 3.09× (2.99–3.19) | 3.43× (3.38–3.48) | 3.51× (3.46–3.57) | 1.46× (1.44–1.48) | 1.47× (1.45–1.50) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.32× (1.31–1.33) | 2.84× (2.78–2.91) | 2.51× (2.44–2.58) | 3.23× (3.13–3.34) | 2.84× (2.76–2.93) | 2.99× (2.89–3.08) | 3.06× (2.97–3.15) | 1.27× (1.24–1.30) | 1.28× (1.24–1.33) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.60× (1.43–1.80) | 2.78× (2.63–2.93) | 2.23× (2.15–2.32) | 3.13× (2.87–3.42) | 3.01× (2.76–3.28) | 2.27× (2.21–2.32) | 2.32× (2.28–2.37) | 0.96× (0.94–0.99) | 0.98× (0.95–1.00) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.54–1.60) | 3.74× (3.61–3.86) | 3.06× (3.01–3.11) | 3.10× (3.07–3.13) | 3.55× (3.45–3.65) | 4.58× (4.41–4.75) | 4.81× (4.76–4.85) | 1.75× (1.73–1.76) | 1.83× (1.81–1.85) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.43× (1.40–1.45) | 3.34× (3.25–3.44) | 2.68× (2.60–2.75) | 3.69× (3.55–3.83) | 3.12× (3.00–3.24) | 3.86× (3.71–4.02) | 4.05× (3.92–4.19) | 1.47× (1.43–1.52) | 1.54× (1.49–1.60) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.65× (1.61–1.70) | 3.12× (3.00–3.24) | 2.33× (2.20–2.46) | 3.24× (3.06–3.45) | 3.17× (2.77–3.62) | 2.78× (2.70–2.87) | 2.92× (2.82–3.03) | 1.06× (1.03–1.10) | 1.11× (1.07–1.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.73–0.96) | 3.02× (2.89–3.15) | 3.92× (3.85–3.99) | 3.32× (3.28–3.36) | 7.32× (7.24–7.39) | 2.50× (2.47–2.53) | 2.58× (2.42–2.75) | 1.16× (1.14–1.18) | 1.71× (1.68–1.74) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.55) | 2.15× (2.10–2.20) | 3.77× (3.67–3.86) | 2.54× (2.48–2.61) | 5.42× (5.26–5.59) | 1.85× (1.80–1.89) | 1.91× (1.78–2.04) | 0.86× (0.84–0.87) | 1.26× (1.24–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.51–0.54) | 2.53× (2.16–2.97) | 3.83× (3.66–4.02) | 2.61× (2.57–2.66) | 5.57× (5.42–5.71) | 1.91× (1.87–1.96) | 1.97× (1.85–2.11) | 0.89× (0.88–0.90) | 1.31× (1.28–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.15× (2.13–2.17) | 4.73× (4.63–4.82) | 5.24× (5.17–5.31) | 5.59× (5.39–5.79) | 5.78× (5.69–5.87) | 5.61× (5.53–5.70) | 5.46× (5.33–5.60) | 1.89× (1.86–1.93) | 2.09× (2.05–2.13) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.63× (1.57–1.69) | 3.54× (3.39–3.70) | 3.85× (3.68–4.03) | 4.30× (4.15–4.47) | 4.02× (3.85–4.19) | 3.74× (3.60–3.90) | 3.64× (3.49–3.79) | 1.26× (1.22–1.30) | 1.39× (1.35–1.44) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.67× (1.58–1.75) | 2.95× (2.62–3.34) | 3.41× (3.05–3.81) | 3.60× (3.32–3.90) | 3.37× (3.12–3.63) | 2.34× (2.25–2.44) | 2.28× (2.17–2.40) | 0.79× (0.76–0.82) | 0.87× (0.84–0.90) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.36) | 1.01× (1.01–1.02) | 0.83× (0.82–0.84) | 11.43× (11.40–11.46) | 0.28× (0.28–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 57 MB | 0.33× (0.33–0.34) | 0.51× (0.42–0.61) | 0.69× (0.67–0.71) | 0.58× (0.56–0.60) | 5.48× (5.36–5.60) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.11× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 87 MB | 0.35× (0.34–0.37) | 0.52× (0.41–0.67) | 0.63× (0.61–0.66) | 0.56× (0.53–0.58) | 3.66× (3.51–3.82) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.85× (4.84–4.85) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.81–4.84) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.82–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.70) | 0.59× (0.57–0.61) | 2.24× (2.22–2.26) | 0.88× (0.86–0.89) | 10.57× (10.48–10.65) | 0.87× (0.86–0.88) | 0.91× (0.90–0.92) | 0.97× (0.96–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.68–0.71) | 0.67× (0.61–0.74) | 1.65× (1.63–1.68) | 0.84× (0.82–0.86) | 5.99× (5.89–6.10) | 0.49× (0.48–0.50) | 0.51× (0.50–0.52) | 0.55× (0.54–0.56) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.67–0.73) | 0.75× (0.70–0.79) | 1.24× (1.17–1.30) | 0.77× (0.74–0.81) | 3.61× (3.44–3.79) | 0.29× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.32–0.32) | 1.16× (1.16–1.17) | 0.73× (0.73–0.74) | 5.14× (5.12–5.17) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.48× (0.47–0.50) | 0.38× (0.35–0.42) | 0.88× (0.85–0.90) | 0.69× (0.65–0.73) | 3.03× (2.94–3.12) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.30× (0.29–0.31) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.66) | 0.46× (0.45–0.46) | 0.87× (0.86–0.89) | 0.83× (0.81–0.85) | 2.54× (2.49–2.59) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.82–0.83) | 5.18× (5.16–5.20) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.47× (0.45–0.49) | 0.36× (0.33–0.38) | 0.82× (0.80–0.86) | 0.70× (0.67–0.73) | 2.83× (2.74–2.93) | 0.18× (0.17–0.18) | 0.19× (0.18–0.20) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.62) | 0.47× (0.44–0.52) | 0.79× (0.77–0.80) | 0.80× (0.76–0.83) | 2.27× (2.24–2.31) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.25–0.28) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.40× (6.38–6.41) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.90–0.90) | 6.16× (6.14–6.17) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.90× (0.89–0.90) | 6.15× (6.12–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.52× (1.52–1.52) | 0.73× (0.73–0.74) | 7.03× (7.02–7.04) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.48–0.50) | 0.45× (0.43–0.48) | 1.10× (1.07–1.14) | 0.75× (0.72–0.78) | 3.64× (3.55–3.73) | 0.22× (0.22–0.23) | 0.24× (0.23–0.24) | 0.35× (0.34–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.52) | 0.46× (0.42–0.52) | 0.89× (0.87–0.91) | 0.73× (0.69–0.77) | 2.30× (2.25–2.35) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 722 | 1.39 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,134 | 1.66 | 1.21× (1.14–1.28) | 78% | 1.06× (1.01–1.12) | 1.12× (1.07–1.17) |
| 4: all 4 CPUs, sharing SMT siblings | 1,350 | 2.62 | 1.85× (1.74–1.96) | 47% | 1.37× (1.25–1.50) | 1.84× (1.68–2.03) |

**Best:** mibz2 at 4 threads (1,350 MB/s); lbzip2 at 4 threads (271 MB/s); pbz2 at 4 threads (435 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.03, lbzip2 1t 0.08, lbzip2 2t 0.30, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.45, pbz2 4t 0.56. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 14%, lbzip2 2t 3%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.42 | 0.01 | 0.08 | 0.155 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 40.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.43 | 9.9% |
| MTF + RLE2 | 0.95 | 21.9% |
| T-vector build | 0.84 | 19.4% |
| walk (the one each build uses) | 1.91 | 44.0% |
| of which: segment assembly | 0.08 | 1.9% |
| RLE1 | 0.05 | 1.2% |
| CRC | 0.16 | 3.8% |
| **total** | 4.33 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.316 | 0.759 | (in its total) | 2.41× (2.38–2.44) |  |
| walk | 0.677 | 1.685 | (in its total) | 2.50× (2.47–2.54) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.033 | 0.035 | (in its total) | 1.09× (1.02–1.17) |  |
| inverse BWT, total | 1.025 | 2.481 | 1.386 | 2.43× (2.39–2.46) | 1.37× (1.33–1.41) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 41m57s ± 5m07s |
| 4 threads | 22m13s ± 3m19s |
| 4 threads, the sample's overlap gap as a fixed cost | 14m59s ± 2m25s |
| the scanner alone (its serial part) | 5m49s ± 29.4s |
| the workers alone, over 4 | 14m59s ± 2m25s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.97 ns a byte of output at 4 threads (CPU, summed over them), 1.18 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

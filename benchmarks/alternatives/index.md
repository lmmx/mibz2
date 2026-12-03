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

The latest record: [`6ea72c3`](<https://github.com/lmmx/mibz2/commit/6ea72c3249d018faef73e730a42266e4f3398309>) (2026-12-02).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46994362402>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.366 s | 573 | 6.5 | 3.32× (3.31–3.34) | 7.62× (7.59–7.66) | 7.87× (7.84–7.90) | 8.97× (8.94–9.01) | 7.91× (7.89–7.93) | 8.27× (8.24–8.31) | 7.81× (7.79–7.83) | 2.47× (2.46–2.48) | 2.76× (2.74–2.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.206 s | 1,020 | 7.0 | 3.35× (3.23–3.48) | 6.82× (6.54–7.10) | 7.88× (7.48–8.29) | 8.31× (7.91–8.72) | 7.25× (6.93–7.57) | 14.23× (13.63–14.86) | 13.44× (12.84–14.06) | 4.25× (4.07–4.44) | 4.75× (4.53–4.98) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.172 s | 1,219 | 11.1 | 3.27× (3.21–3.32) | 4.95× (4.85–5.05) | 6.00× (5.88–6.12) | 5.99× (5.86–6.11) | 5.92× (5.83–6.02) | 17.62× (17.38–17.87) | 16.64× (16.44–16.83) | 5.26× (5.20–5.33) | 5.88× (5.79–5.98) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,365 | 3.0 | 0.69× (0.67–0.72) | 4.15× (4.01–4.28) | 5.54× (5.37–5.72) | 4.32× (4.18–4.46) | 7.42× (7.23–7.62) | 3.23× (3.12–3.34) | 3.22× (3.12–3.33) | 1.15× (1.12–1.19) | 2.27× (2.09–2.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,143 | 3.7 | 0.55× (0.53–0.57) | 2.88× (2.78–2.99) | 5.77× (5.56–5.99) | 3.60× (3.47–3.73) | 6.08× (5.86–6.31) | 2.68× (2.58–2.79) | 2.68× (2.58–2.78) | 0.96× (0.92–0.99) | 1.88× (1.71–2.07) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,120 | 3.7 | 0.55× (0.54–0.56) | 2.89× (2.83–2.94) | 5.88× (5.67–6.09) | 3.60× (3.53–3.67) | 6.16× (6.02–6.30) | 2.68× (2.63–2.73) | 2.67× (2.62–2.73) | 0.96× (0.94–0.98) | 1.88× (1.70–2.08) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 848 | 4.7 | 3.09× (3.05–3.13) | 3.51× (3.47–3.56) | 4.26× (4.08–4.45) | 4.68× (4.63–4.74) | 5.12× (5.07–5.17) | 3.17× (3.13–3.22) | 2.59× (2.56–2.63) | 2.44× (2.29–2.59) | 3.50× (3.46–3.54) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,237 | 6.0 | 2.49× (2.34–2.65) | 3.11× (2.96–3.27) | 4.52× (4.20–4.86) | 4.09× (3.51–4.77) | 5.53× (5.22–5.85) | 4.46× (4.23–4.71) | 3.65× (3.47–3.84) | 3.43× (3.22–3.65) | 4.93× (4.68–5.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,117 | 12.1 | 2.06× (1.92–2.21) | 1.87× (1.68–2.09) | 3.14× (2.84–3.47) | 2.41× (2.21–2.62) | 4.49× (4.18–4.82) | 4.06× (3.78–4.36) | 3.32× (3.09–3.56) | 3.12× (2.82–3.45) | 4.48× (4.18–4.81) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 46.5 | 1.53× (1.51–1.55) | 2.94× (2.90–2.97) | 2.67× (2.66–2.67) | 2.78× (2.77–2.78) | 3.12× (3.11–3.13) | 3.33× (3.31–3.34) | 3.34× (3.32–3.35) | 1.38× (1.37–1.38) | 1.55× (1.52–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.059 s | 134 | 51.8 | 1.45× (1.43–1.48) | 2.84× (2.78–2.90) | 2.66× (2.59–2.73) | 3.54× (3.44–3.64) | 3.29× (3.22–3.35) | 5.52× (5.43–5.61) | 5.54× (5.46–5.61) | 2.29× (2.25–2.32) | 2.56× (2.52–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 167 | 66.0 | 1.53× (1.50–1.56) | 2.40× (2.34–2.47) | 2.41× (2.33–2.48) | 3.04× (2.96–3.11) | 3.35× (3.27–3.42) | 6.82× (6.69–6.96) | 6.84× (6.71–6.99) | 2.83× (2.77–2.88) | 3.17× (3.08–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.108 s | 89 | 42.1 | 1.66× (1.64–1.69) | 3.35× (3.30–3.41) | 2.92× (2.87–2.96) | 3.04× (3.01–3.08) | 3.44× (3.40–3.48) | 4.05× (3.99–4.10) | 4.27× (4.21–4.33) | 1.64× (1.62–1.66) | 1.97× (1.94–1.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 146 | 47.8 | 1.51× (1.48–1.54) | 3.10× (3.01–3.20) | 2.83× (2.78–2.88) | 3.98× (3.84–4.12) | 3.43× (3.37–3.48) | 6.69× (6.57–6.81) | 7.07× (6.94–7.20) | 2.71× (2.66–2.75) | 3.25× (3.19–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 176 | 65.0 | 1.62× (1.59–1.66) | 2.57× (2.50–2.64) | 2.55× (2.46–2.63) | 3.52× (3.41–3.63) | 3.27× (3.19–3.36) | 8.00× (7.81–8.18) | 8.44× (8.26–8.64) | 3.24× (3.16–3.31) | 3.89× (3.80–3.97) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,081 | 4.0 | 0.80× (0.79–0.81) | 4.43× (4.40–4.46) | 5.58× (5.54–5.61) | 3.95× (3.92–3.98) | 8.65× (8.51–8.78) | 2.97× (2.86–3.07) | 2.96× (2.94–2.99) | 1.21× (1.19–1.23) | 2.23× (2.22–2.24) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 823 | 5.4 | 0.53× (0.52–0.54) | 2.55× (2.51–2.59) | 5.12× (5.04–5.20) | 3.05× (2.98–3.12) | 6.42× (6.27–6.56) | 2.26× (2.15–2.37) | 2.26× (2.23–2.29) | 0.93× (0.90–0.95) | 1.70× (1.67–1.73) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 816 | 5.3 | 0.53× (0.52–0.54) | 2.54× (2.50–2.58) | 5.08× (5.01–5.16) | 3.04× (2.99–3.08) | 6.35× (6.22–6.49) | 2.24× (2.15–2.35) | 2.24× (2.21–2.28) | 0.92× (0.90–0.94) | 1.69× (1.66–1.71) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.048 s | 330 | 11.6 | 2.30× (2.24–2.37) | 4.59× (4.46–4.72) | 5.20× (5.05–5.35) | 5.51× (5.35–5.68) | 5.65× (5.48–5.82) | 5.49× (5.31–5.68) | 5.33× (5.17–5.51) | 1.88× (1.83–1.94) | 2.27× (2.19–2.34) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 448 | 16.0 | 1.68× (1.62–1.75) | 3.67× (3.29–4.10) | 4.21× (4.03–4.39) | 4.67× (4.52–4.84) | 4.75× (4.55–4.96) | 7.33× (7.01–7.66) | 7.11× (6.87–7.37) | 2.51× (2.41–2.62) | 3.02× (2.86–3.20) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 498 | 25.2 | 1.68× (1.61–1.74) | 2.66× (2.55–2.78) | 3.56× (3.44–3.68) | 3.91× (3.74–4.09) | 4.19× (4.06–4.33) | 8.35× (8.14–8.57) | 8.11× (7.85–8.38) | 2.86× (2.78–2.95) | 3.45× (3.33–3.56) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.31× (3.30–3.33) | 7.59× (7.55–7.62) | 7.82× (7.80–7.85) | 8.94× (8.90–8.97) | 7.88× (7.85–7.90) | 8.24× (8.20–8.27) | 7.78× (7.75–7.80) | 2.46× (2.45–2.47) | 2.74× (2.72–2.76) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.14× (3.12–3.15) | 7.09× (7.04–7.14) | 7.41× (7.34–7.48) | 8.67× (8.61–8.72) | 7.28× (7.24–7.32) | 7.59× (7.55–7.63) | 7.17× (7.13–7.21) | 2.27× (2.26–2.28) | 2.52× (2.51–2.54) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.15× (3.08–3.23) | 5.29× (5.20–5.38) | 5.63× (5.54–5.73) | 6.41× (6.31–6.51) | 5.57× (5.47–5.68) | 4.85× (4.77–4.93) | 4.58× (4.50–4.66) | 1.45× (1.43–1.48) | 1.61× (1.59–1.64) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.70–0.75) | 3.46× (3.34–3.58) | 4.59× (4.43–4.76) | 3.96× (3.82–4.11) | 6.74× (6.54–6.95) | 2.99× (2.88–3.11) | 2.98× (2.88–3.10) | 1.13× (1.10–1.18) | 1.94× (1.88–2.01) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.60) | 2.71× (2.63–2.80) | 4.84× (4.69–5.00) | 3.26× (3.16–3.37) | 5.43× (5.26–5.61) | 2.44× (2.36–2.52) | 2.43× (2.35–2.51) | 0.92× (0.90–0.95) | 1.58× (1.53–1.63) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.02× (2.94–3.10) | 5.05× (4.78–5.35) | 3.33× (3.27–3.39) | 5.58× (5.47–5.70) | 2.49× (2.45–2.53) | 2.48× (2.43–2.52) | 0.94× (0.92–0.96) | 1.61× (1.58–1.64) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.92–2.98) | 3.21× (3.18–3.25) | 3.78× (3.73–3.83) | 4.43× (4.39–4.48) | 4.84× (4.80–4.88) | 3.02× (2.99–3.06) | 2.48× (2.46–2.51) | 2.34× (2.20–2.48) | 2.98× (2.95–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.48× (2.45–2.51) | 2.76× (2.68–2.84) | 3.58× (3.53–3.64) | 3.65× (3.60–3.70) | 3.95× (3.90–3.99) | 2.36× (2.33–2.39) | 1.94× (1.92–1.96) | 1.83× (1.72–1.93) | 2.33× (2.31–2.35) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.17× (2.07–2.29) | 1.79× (1.72–1.88) | 2.41× (2.31–2.52) | 2.22× (2.13–2.32) | 2.28× (2.18–2.39) | 1.18× (1.14–1.23) | 0.97× (0.93–1.02) | 0.92× (0.85–0.98) | 1.17× (1.11–1.22) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.50–1.54) | 2.85× (2.84–2.85) | 2.59× (2.59–2.60) | 2.75× (2.74–2.75) | 3.08× (3.07–3.10) | 3.29× (3.27–3.30) | 3.30× (3.28–3.31) | 1.37× (1.37–1.38) | 1.52× (1.51–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.41–1.43) | 2.71× (2.69–2.72) | 2.40× (2.38–2.41) | 3.25× (3.23–3.28) | 2.83× (2.81–2.85) | 2.95× (2.93–2.97) | 2.96× (2.94–2.98) | 1.23× (1.22–1.24) | 1.36× (1.35–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.64–1.71) | 2.59× (2.53–2.65) | 2.21× (2.17–2.25) | 3.01× (2.95–3.07) | 2.85× (2.79–2.90) | 2.29× (2.25–2.33) | 2.30× (2.26–2.34) | 0.96× (0.94–0.97) | 1.06× (1.04–1.08) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.62–1.68) | 3.26× (3.21–3.31) | 2.83× (2.78–2.88) | 3.01× (2.97–3.05) | 3.40× (3.36–3.45) | 3.99× (3.93–4.05) | 4.22× (4.15–4.28) | 1.63× (1.60–1.65) | 1.89× (1.86–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.51–1.53) | 3.04× (3.02–3.06) | 2.59× (2.58–2.61) | 3.67× (3.62–3.73) | 3.06× (3.04–3.08) | 3.55× (3.52–3.57) | 3.74× (3.72–3.77) | 1.44× (1.44–1.45) | 1.68× (1.67–1.68) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.78× (1.71–1.85) | 2.81× (2.76–2.88) | 2.26× (2.22–2.31) | 3.24× (3.18–3.30) | 2.97× (2.91–3.03) | 2.61× (2.56–2.67) | 2.76× (2.70–2.82) | 1.06× (1.04–1.08) | 1.23× (1.21–1.26) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.02× (2.99–3.04) | 4.16× (4.13–4.20) | 3.48× (3.46–3.51) | 7.45× (7.34–7.56) | 2.66× (2.56–2.76) | 2.65× (2.63–2.67) | 1.18× (1.17–1.19) | 1.69× (1.68–1.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.23× (2.20–2.26) | 3.90× (3.85–3.96) | 2.72× (2.67–2.77) | 5.48× (5.39–5.59) | 2.00× (1.91–2.10) | 2.00× (1.97–2.02) | 0.89× (0.87–0.91) | 1.27× (1.25–1.29) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.57) | 2.47× (2.43–2.51) | 3.98× (3.91–4.05) | 2.79× (2.75–2.83) | 5.59× (5.48–5.70) | 2.05× (1.96–2.14) | 2.04× (2.02–2.07) | 0.91× (0.89–0.93) | 1.30× (1.28–1.32) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.20–2.32) | 4.44× (4.32–4.56) | 4.91× (4.78–5.05) | 5.36× (5.21–5.52) | 5.49× (5.34–5.66) | 5.34× (5.17–5.52) | 5.19× (5.03–5.35) | 1.85× (1.80–1.91) | 2.05× (2.00–2.11) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.73× (1.71–1.75) | 3.45× (3.35–3.55) | 3.76× (3.72–3.80) | 4.50× (4.46–4.54) | 4.10× (4.04–4.17) | 3.90× (3.84–3.97) | 3.79× (3.73–3.85) | 1.35× (1.34–1.37) | 1.50× (1.48–1.52) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.76× (1.69–1.83) | 2.69× (2.64–2.74) | 2.97× (2.92–3.01) | 3.38× (3.31–3.45) | 3.21× (3.16–3.27) | 2.50× (2.46–2.54) | 2.43× (2.39–2.47) | 0.87× (0.85–0.88) | 0.96× (0.95–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.42× (11.39–11.44) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.34× (0.33–0.36) | 0.41× (0.36–0.47) | 0.70× (0.67–0.73) | 0.60× (0.58–0.63) | 5.65× (5.41–5.89) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.36× (0.34–0.37) | 0.54× (0.44–0.66) | 0.64× (0.61–0.67) | 0.56× (0.54–0.58) | 3.71× (3.56–3.87) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.92–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.32) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.80–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.59) | 2.24× (2.22–2.25) | 0.88× (0.87–0.90) | 10.56× (10.50–10.62) | 0.87× (0.86–0.87) | 0.91× (0.90–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.69–0.73) | 0.68× (0.63–0.74) | 1.66× (1.63–1.69) | 0.84× (0.82–0.85) | 6.02× (5.91–6.14) | 0.49× (0.48–0.50) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.65–0.72) | 0.70× (0.63–0.78) | 1.22× (1.16–1.28) | 0.75× (0.71–0.78) | 3.60× (3.43–3.77) | 0.28× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.32–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.14–5.15) | 0.33× (0.33–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.41× (0.39–0.43) | 0.89× (0.86–0.92) | 0.72× (0.70–0.75) | 3.10× (2.99–3.21) | 0.20× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.63–0.65) | 0.45× (0.44–0.46) | 0.86× (0.84–0.87) | 0.80× (0.77–0.83) | 2.50× (2.46–2.55) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.17× (5.16–5.18) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 44 MB | 0.45× (0.44–0.47) | 0.35× (0.32–0.38) | 0.81× (0.78–0.84) | 0.68× (0.64–0.72) | 2.78× (2.68–2.89) | 0.17× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.13–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.62) | 0.48× (0.46–0.51) | 0.80× (0.79–0.81) | 0.80× (0.76–0.83) | 2.32× (2.30–2.35) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.27× (0.26–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.40× (6.38–6.42) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.10× (1.09–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.85× (1.85–1.86) | 0.90× (0.90–0.90) | 6.16× (6.14–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.44) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.14–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.44) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.74× (0.73–0.74) | 7.05× (7.02–7.08) | 0.43× (0.42–0.43) | 0.45× (0.44–0.47) | 0.68× (0.67–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 36 MB | 0.47× (0.46–0.48) | 0.44× (0.41–0.46) | 1.05× (1.03–1.07) | 0.74× (0.72–0.76) | 3.51× (3.44–3.59) | 0.21× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.35) | 0.17× (0.16–0.17) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.48× (0.47–0.50) | 0.46× (0.42–0.49) | 0.89× (0.86–0.91) | 0.72× (0.68–0.76) | 2.28× (2.22–2.34) | 0.13× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 573 | 1.75 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,020 | 1.91 | 1.08× (1.08–1.09) | 86% | 1.01× (1.01–1.02) | 1.03× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,219 | 2.99 | 1.70× (1.67–1.73) | 53% | 1.18× (1.18–1.19) | 1.62× (1.60–1.64) |

**Best:** mibz2 at 4 threads (1,219 MB/s); lbzip2 at 4 threads (246 MB/s); pbz2 at 4 threads (371 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.04, lbzip2 1t 0.06, lbzip2 2t 0.24, lbzip2 4t 0.42, pbz2 1t 0.00, pbz2 2t 0.43, pbz2 4t 0.48. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 12%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.49 | 0.01 | 0.08 | 0.172 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3695 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 49.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.8% |
| MTF + RLE2 | 1.57 | 19.3% |
| T-vector build | 1.49 | 18.2% |
| walk (the one each build uses) | 4.02 | 49.3% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.25 | 3.1% |
| **total** | 8.14 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.390 | 1.060 | (in its total) | 2.71× (2.68–2.74) |  |
| walk | 1.040 | 2.067 | (in its total) | 1.98× (1.96–2.00) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.036 | 0.041 | (in its total) | 1.12× (1.11–1.14) |  |
| inverse BWT, total | 1.466 | 3.167 | 1.877 | 2.15× (2.13–2.17) | 1.28× (1.26–1.29) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m19s ± 6m28s |
| 4 threads | 25m02s ± 3m31s |
| 4 threads, the sample's overlap gap as a fixed cost | 17m43s ± 2m31s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 17m43s ± 2m31s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.32 ns a byte of output at 4 threads (CPU, summed over them), 1.51 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3695.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

The latest record: [`87b6571`](<https://github.com/lmmx/mibz2/commit/87b6571bb0230d797c21281a4ff56457f82630e3>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46267570813>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.373 s | 562 | 6.6 | 3.26× (3.24–3.29) | 7.46× (7.40–7.51) | 7.71× (7.67–7.76) | 8.79× (8.74–8.83) | 7.72× (7.66–7.78) | 8.10× (8.04–8.15) | 7.63× (7.58–7.68) | 2.42× (2.40–2.43) | 2.70× (2.68–2.72) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.209 s | 1,004 | 7.1 | 3.44× (3.34–3.54) | 7.03× (6.76–7.31) | 7.99× (7.81–8.18) | 8.27× (8.12–8.43) | 7.35× (7.17–7.54) | 14.32× (14.06–14.59) | 13.49× (13.24–13.74) | 4.27× (4.19–4.35) | 4.77× (4.68–4.86) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.176 s | 1,194 | 11.2 | 3.26× (3.21–3.30) | 4.92× (4.83–5.01) | 6.03× (5.92–6.14) | 5.96× (5.84–6.08) | 5.82× (5.77–5.88) | 17.28× (17.11–17.47) | 16.29× (16.11–16.46) | 5.16× (5.10–5.21) | 5.76× (5.69–5.83) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,235 | 3.3 | 0.63× (0.62–0.64) | 3.75× (3.70–3.81) | 5.01× (4.94–5.08) | 3.92× (3.86–3.98) | 6.76× (6.65–6.88) | 2.91× (2.87–2.96) | 2.92× (2.87–2.96) | 1.06× (1.03–1.09) | 2.11× (1.89–2.35) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,044 | 4.0 | 0.50× (0.49–0.52) | 2.66× (2.62–2.71) | 5.34× (5.25–5.43) | 3.34× (3.27–3.41) | 5.65× (5.54–5.76) | 2.47× (2.43–2.51) | 2.47× (2.43–2.52) | 0.90× (0.89–0.91) | 1.79× (1.61–1.99) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,023 | 4.0 | 0.50× (0.49–0.51) | 2.63× (2.60–2.67) | 5.26× (5.20–5.33) | 3.29× (3.24–3.33) | 5.63× (5.55–5.71) | 2.44× (2.40–2.47) | 2.44× (2.41–2.47) | 0.89× (0.87–0.91) | 1.76× (1.58–1.97) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 830 | 4.8 | 3.03× (3.00–3.07) | 3.43× (3.40–3.47) | 4.34× (4.23–4.45) | 4.59× (4.54–4.64) | 5.05× (4.99–5.12) | 3.10× (3.06–3.14) | 2.54× (2.51–2.56) | 2.32× (2.29–2.35) | 3.42× (3.38–3.46) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,184 | 6.1 | 2.40× (2.14–2.69) | 2.99× (2.74–3.27) | 4.35× (3.97–4.77) | 3.85× (3.51–4.22) | 5.45× (4.99–5.95) | 4.30× (3.94–4.69) | 3.51× (3.22–3.84) | 3.22× (2.95–3.52) | 4.74× (4.35–5.17) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,043 | 12.1 | 1.97× (1.88–2.07) | 2.16× (1.97–2.36) | 3.27× (3.00–3.56) | 2.33× (2.18–2.49) | 4.46× (4.28–4.65) | 3.91× (3.72–4.10) | 3.20× (3.04–3.36) | 2.93× (2.79–3.08) | 4.31× (4.10–4.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.4 | 1.50× (1.49–1.51) | 2.93× (2.90–2.96) | 2.63× (2.59–2.68) | 2.75× (2.74–2.76) | 3.08× (3.06–3.11) | 3.26× (3.25–3.28) | 3.27× (3.25–3.28) | 1.36× (1.35–1.37) | 1.54× (1.51–1.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 130 | 52.9 | 1.41× (1.34–1.48) | 2.76× (2.64–2.89) | 2.59× (2.48–2.70) | 3.41× (3.27–3.55) | 3.16× (3.03–3.30) | 5.30× (5.07–5.53) | 5.30× (5.07–5.54) | 2.21× (2.11–2.31) | 2.50× (2.41–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 67.5 | 1.52× (1.49–1.54) | 2.46× (2.38–2.55) | 2.44× (2.34–2.55) | 3.04× (2.90–3.19) | 3.32× (3.27–3.36) | 6.72× (6.63–6.81) | 6.72× (6.62–6.83) | 2.80× (2.76–2.84) | 3.18× (3.08–3.28) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.5 | 1.67× (1.65–1.70) | 3.36× (3.34–3.39) | 2.91× (2.88–2.94) | 3.05× (3.03–3.07) | 3.41× (3.39–3.44) | 4.04× (4.02–4.06) | 4.24× (4.22–4.26) | 1.64× (1.63–1.66) | 1.96× (1.94–1.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 146 | 48.5 | 1.49× (1.44–1.54) | 3.06× (2.88–3.25) | 2.78× (2.69–2.87) | 3.91× (3.77–4.06) | 3.40× (3.29–3.52) | 6.61× (6.39–6.84) | 6.95× (6.72–7.18) | 2.69× (2.60–2.79) | 3.22× (3.10–3.34) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 172 | 64.2 | 1.61× (1.57–1.64) | 2.54× (2.43–2.65) | 2.45× (2.38–2.52) | 3.39× (3.34–3.43) | 3.24× (3.17–3.32) | 7.84× (7.69–8.00) | 8.24× (8.08–8.40) | 3.19× (3.13–3.25) | 3.81× (3.73–3.90) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,000 | 4.3 | 0.74× (0.73–0.75) | 4.09× (4.03–4.15) | 5.14× (5.06–5.21) | 3.67× (3.62–3.72) | 8.01× (7.87–8.15) | 2.69× (2.66–2.73) | 2.74× (2.72–2.77) | 1.12× (1.10–1.15) | 2.05× (2.02–2.08) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 766 | 5.7 | 0.49× (0.48–0.50) | 2.35× (2.31–2.40) | 4.80× (4.60–5.00) | 2.82× (2.78–2.86) | 6.18× (6.06–6.30) | 2.06× (2.02–2.10) | 2.10× (2.05–2.14) | 0.86× (0.84–0.88) | 1.57× (1.54–1.60) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 752 | 5.7 | 0.49× (0.49–0.50) | 2.34× (2.30–2.37) | 4.68× (4.60–4.76) | 2.81× (2.77–2.85) | 6.06× (5.89–6.24) | 2.04× (2.01–2.07) | 2.08× (2.05–2.11) | 0.85× (0.84–0.87) | 1.55× (1.53–1.58) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 0.051 s | 307 | 12.4 | 2.12× (2.04–2.20) | 4.31× (4.15–4.47) | 4.75× (4.60–4.90) | 5.12× (4.93–5.30) | 5.25× (5.06–5.46) | 5.03× (4.84–5.22) | 4.90× (4.73–5.08) | 1.77× (1.69–1.87) | 1.97× (1.90–2.05) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 0.035 s | 445 | 16.0 | 1.66× (1.58–1.76) | 3.65× (3.27–4.08) | 4.28× (4.04–4.54) | 4.76× (4.49–5.04) | 4.71× (4.47–4.97) | 7.27× (6.90–7.66) | 7.09× (6.73–7.46) | 2.56× (2.40–2.74) | 2.85× (2.70–3.02) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 0.034 s | 459 | 25.8 | 1.62× (1.53–1.73) | 2.50× (2.37–2.64) | 3.15× (3.06–3.25) | 3.66× (3.56–3.76) | 3.91× (3.81–4.02) | 7.62× (7.46–7.78) | 7.43× (7.28–7.58) | 2.69× (2.61–2.77) | 2.99× (2.95–3.03) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.25× (3.23–3.28) | 7.41× (7.36–7.47) | 7.67× (7.62–7.72) | 8.75× (8.70–8.80) | 7.69× (7.63–7.75) | 8.06× (8.01–8.12) | 7.60× (7.54–7.65) | 2.41× (2.39–2.43) | 2.68× (2.66–2.70) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.08–3.11) | 7.02× (6.98–7.06) | 7.35× (7.31–7.39) | 8.53× (8.50–8.55) | 7.18× (7.11–7.24) | 7.47× (7.45–7.49) | 7.04× (7.02–7.05) | 2.23× (2.22–2.24) | 2.48× (2.47–2.49) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.11× (3.07–3.15) | 5.21× (5.11–5.31) | 5.58× (5.51–5.65) | 6.28× (6.20–6.37) | 5.46× (5.37–5.54) | 4.73× (4.67–4.80) | 4.46× (4.40–4.53) | 1.41× (1.39–1.44) | 1.57× (1.55–1.59) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.66× (0.65–0.67) | 3.17× (3.13–3.21) | 4.26× (4.21–4.31) | 3.65× (3.60–3.69) | 6.22× (6.12–6.31) | 2.73× (2.69–2.76) | 2.74× (2.70–2.77) | 1.05× (1.03–1.08) | 1.79× (1.77–1.81) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.56) | 2.54× (2.49–2.59) | 4.56× (4.48–4.64) | 3.06× (3.00–3.12) | 5.10× (5.00–5.21) | 2.27× (2.23–2.31) | 2.28× (2.24–2.32) | 0.88× (0.86–0.89) | 1.49× (1.46–1.51) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.52–0.53) | 2.79× (2.75–2.83) | 4.54× (4.49–4.60) | 3.06× (3.02–3.10) | 5.13× (5.05–5.21) | 2.27× (2.24–2.30) | 2.27× (2.25–2.30) | 0.88× (0.86–0.89) | 1.48× (1.46–1.51) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.89× (2.86–2.92) | 3.15× (3.12–3.19) | 3.79× (3.66–3.93) | 4.35× (4.30–4.40) | 4.79× (4.73–4.84) | 2.96× (2.93–3.00) | 2.44× (2.41–2.46) | 2.24× (2.21–2.27) | 2.93× (2.89–2.96) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.44× (2.40–2.48) | 2.71× (2.65–2.78) | 3.55× (3.50–3.60) | 3.62× (3.54–3.69) | 3.92× (3.86–3.98) | 2.30× (2.28–2.33) | 1.90× (1.87–1.92) | 1.74× (1.71–1.77) | 2.28× (2.24–2.32) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.18× (2.09–2.27) | 1.88× (1.81–1.95) | 2.42× (2.32–2.52) | 2.24× (2.13–2.35) | 2.34× (2.26–2.43) | 1.19× (1.15–1.23) | 0.98× (0.94–1.01) | 0.90× (0.86–0.93) | 1.17× (1.13–1.22) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.49–1.50) | 2.81× (2.79–2.84) | 2.57× (2.54–2.60) | 2.72× (2.71–2.73) | 3.05× (3.02–3.08) | 3.23× (3.21–3.24) | 3.23× (3.21–3.24) | 1.35× (1.34–1.36) | 1.49× (1.49–1.50) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.42) | 2.67× (2.65–2.70) | 2.37× (2.35–2.39) | 3.22× (3.19–3.25) | 2.79× (2.77–2.81) | 2.90× (2.88–2.93) | 2.90× (2.87–2.94) | 1.22× (1.20–1.23) | 1.34× (1.32–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.65–1.71) | 2.56× (2.50–2.62) | 2.20× (2.12–2.27) | 2.94× (2.87–3.01) | 2.85× (2.77–2.93) | 2.26× (2.21–2.31) | 2.26× (2.21–2.31) | 0.95× (0.93–0.97) | 1.05× (1.02–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.66× (1.63–1.69) | 3.26× (3.25–3.26) | 2.84× (2.80–2.87) | 3.02× (3.00–3.03) | 3.37× (3.35–3.40) | 3.99× (3.97–4.01) | 4.19× (4.17–4.21) | 1.63× (1.62–1.65) | 1.90× (1.88–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.50–1.52) | 3.02× (2.99–3.05) | 2.58× (2.56–2.61) | 3.62× (3.58–3.67) | 3.03× (3.01–3.06) | 3.51× (3.48–3.53) | 3.68× (3.65–3.72) | 1.44× (1.42–1.45) | 1.67× (1.66–1.68) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.84× (1.79–1.88) | 2.85× (2.80–2.91) | 2.26× (2.22–2.31) | 3.24× (3.20–3.28) | 2.99× (2.93–3.05) | 2.62× (2.58–2.66) | 2.75× (2.71–2.80) | 1.07× (1.05–1.09) | 1.25× (1.22–1.27) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.76–0.79) | 2.86× (2.82–2.91) | 3.94× (3.90–3.97) | 3.28× (3.24–3.32) | 7.00× (6.89–7.10) | 2.45× (2.42–2.48) | 2.49× (2.47–2.52) | 1.11× (1.09–1.13) | 1.58× (1.55–1.61) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.55) | 2.10× (2.06–2.13) | 3.72× (3.58–3.87) | 2.54× (2.51–2.57) | 5.33× (5.23–5.43) | 1.84× (1.81–1.87) | 1.87× (1.84–1.91) | 0.83× (0.82–0.85) | 1.19× (1.17–1.21) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.32× (2.28–2.36) | 3.75× (3.65–3.85) | 2.59× (2.56–2.63) | 5.37× (5.22–5.52) | 1.87× (1.84–1.90) | 1.90× (1.88–1.93) | 0.85× (0.83–0.86) | 1.21× (1.19–1.23) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 2.08× (2.01–2.15) | 4.11× (3.97–4.26) | 4.57× (4.41–4.73) | 4.98× (4.81–5.16) | 5.12× (4.93–5.31) | 4.90× (4.72–5.07) | 4.77× (4.61–4.94) | 1.75× (1.66–1.84) | 1.90× (1.83–1.97) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 1.73× (1.72–1.75) | 3.42× (3.38–3.46) | 3.82× (3.75–3.90) | 4.52× (4.47–4.58) | 4.12× (4.08–4.16) | 3.87× (3.84–3.90) | 3.78× (3.75–3.80) | 1.38× (1.33–1.44) | 1.50× (1.49–1.51) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 1.74× (1.68–1.80) | 2.66× (2.58–2.73) | 2.95× (2.90–3.02) | 3.36× (3.28–3.45) | 3.15× (3.09–3.21) | 2.42× (2.37–2.47) | 2.36× (2.31–2.41) | 0.86× (0.82–0.91) | 0.94× (0.92–0.96) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.32× (0.31–0.34) | 0.98× (0.97–0.98) | 0.79× (0.78–0.79) | 11.03× (11.01–11.04) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.49× (0.40–0.59) | 0.72× (0.68–0.75) | 0.60× (0.58–0.63) | 5.73× (5.50–5.97) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 89 MB | 0.35× (0.34–0.37) | 0.49× (0.41–0.58) | 0.62× (0.60–0.65) | 0.55× (0.53–0.58) | 3.65× (3.51–3.80) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.14) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.85–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.04) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.18× (0.17–0.18) | 1.95× (1.95–1.96) | 0.92× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.58) | 2.24× (2.22–2.25) | 0.88× (0.87–0.89) | 10.56× (10.50–10.61) | 0.86× (0.85–0.87) | 0.91× (0.90–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.71× (0.64–0.80) | 1.68× (1.63–1.73) | 0.84× (0.82–0.87) | 6.09× (5.91–6.27) | 0.50× (0.48–0.51) | 0.52× (0.51–0.54) | 0.56× (0.55–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.66× (0.63–0.69) | 0.73× (0.67–0.81) | 1.20× (1.15–1.26) | 0.73× (0.70–0.77) | 3.53× (3.35–3.71) | 0.28× (0.26–0.29) | 0.29× (0.28–0.31) | 0.32× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.14) | 0.32× (0.32–0.33) | 0.35× (0.35–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.51) | 0.41× (0.40–0.43) | 0.88× (0.85–0.91) | 0.71× (0.68–0.74) | 3.05× (2.94–3.16) | 0.19× (0.18–0.19) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.62–0.66) | 0.45× (0.44–0.46) | 0.87× (0.85–0.88) | 0.82× (0.80–0.84) | 2.52× (2.48–2.56) | 0.15× (0.15–0.15) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.17–5.20) | 0.32× (0.32–0.32) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.46× (0.44–0.48) | 0.37× (0.35–0.40) | 0.83× (0.80–0.86) | 0.70× (0.67–0.73) | 2.84× (2.75–2.95) | 0.18× (0.17–0.18) | 0.19× (0.18–0.20) | 0.28× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.61) | 0.47× (0.44–0.50) | 0.80× (0.79–0.81) | 0.82× (0.79–0.84) | 2.31× (2.29–2.33) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.28× (0.26–0.29) | 1.28× (1.28–1.28) | 0.92× (0.92–0.92) | 6.41× (6.39–6.44) | 0.42× (0.41–0.42) | 0.45× (0.45–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.86–1.87) | 0.89× (0.89–0.90) | 6.18× (6.17–6.20) | 0.40× (0.40–0.40) | 0.43× (0.43–0.43) | 1.06× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.88–0.89) | 6.15× (6.13–6.17) | 0.40× (0.40–0.40) | 0.43× (0.43–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.72× (0.72–0.72) | 7.03× (7.00–7.06) | 0.42× (0.42–0.43) | 0.46× (0.46–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 34 MB | 0.50× (0.50–0.51) | 0.46× (0.42–0.49) | 1.13× (1.11–1.15) | 0.75× (0.73–0.78) | 3.74× (3.68–3.80) | 0.23× (0.22–0.23) | 0.25× (0.24–0.25) | 0.37× (0.36–0.37) | 0.18× (0.17–0.18) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 53 MB | 0.53× (0.52–0.55) | 0.49× (0.47–0.52) | 0.96× (0.94–0.97) | 0.79× (0.76–0.82) | 2.46× (2.43–2.50) | 0.14× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 562 | 1.79 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,004 | 1.93 | 1.08× (1.07–1.09) | 88% | 1.02× (1.02–1.03) | 1.03× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,194 | 3.03 | 1.70× (1.68–1.73) | 53% | 1.20× (1.19–1.21) | 1.63× (1.60–1.65) |

**Best:** mibz2 at 4 threads (1,194 MB/s); lbzip2 at 4 threads (244 MB/s); pbz2 at 4 threads (366 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.04, lbzip2 1t 0.06, lbzip2 2t 0.31, lbzip2 4t 0.39, pbz2 1t 0.00, pbz2 2t 0.45, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.50 | 0.01 | 0.07 | 0.176 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3693 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.6% |
| MTF + RLE2 | 1.57 | 18.8% |
| T-vector build | 1.50 | 17.9% |
| walk (the one each build uses) | 4.12 | 49.4% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.19 | 2.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.35 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.063 | (in its total) | 2.72× (2.71–2.72) |  |
| walk | 1.041 | 2.060 | (in its total) | 1.98× (1.97–1.99) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.036 | 0.041 | (in its total) | 1.13× (1.12–1.14) |  |
| inverse BWT, total | 1.469 | 3.163 | 1.898 | 2.15× (2.15–2.16) | 1.29× (1.29–1.29) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m23s ± 6m38s |
| 4 threads | 25m29s ± 3m35s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m18s ± 2m34s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 18m18s ± 2m34s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.40 ns a byte of output at 4 threads (CPU, summed over them), 1.55 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,330,495 | 15,633,720 | \`64581191cf9936bb…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3692.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

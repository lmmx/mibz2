# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1703/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`e2f1c05`](<https://github.com/lmmx/mibz2/commit/e2f1c054d9f6d240260518b2225d68ba4e7461bd>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46336065514>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.377 s | 556 | 4.7 | 3.23× (3.21–3.25) | 7.43× (7.37–7.50) | 7.74× (7.68–7.81) | 8.79× (8.69–8.90) | 7.72× (7.65–7.79) | 8.06× (8.01–8.12) | 7.72× (7.66–7.78) | 2.40× (2.38–2.41) | 2.67× (2.66–2.68) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.225 s | 931 | 5.1 | 3.16× (2.89–3.47) | 6.41× (5.81–7.06) | 7.39× (6.79–8.04) | 7.81× (7.14–8.54) | 6.71× (6.17–7.30) | 13.11× (12.05–14.26) | 12.55× (11.55–13.63) | 3.90× (3.57–4.25) | 4.34× (3.97–4.74) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.176 s | 1,188 | 8.0 | 3.38× (3.27–3.48) | 4.95× (4.85–5.05) | 6.14× (6.02–6.26) | 6.12× (5.91–6.33) | 5.87× (5.77–5.97) | 17.13× (16.93–17.34) | 16.40× (16.18–16.62) | 5.09× (5.02–5.16) | 5.67× (5.59–5.74) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,227 | 2.3 | 0.64× (0.63–0.64) | 3.76× (3.72–3.79) | 5.01× (4.95–5.06) | 3.94× (3.90–3.97) | 6.79× (6.70–6.88) | 2.92× (2.89–2.95) | 2.92× (2.89–2.94) | 1.08× (1.06–1.09) | 1.99× (1.82–2.17) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,028 | 2.9 | 0.50× (0.49–0.52) | 2.66× (2.62–2.69) | 5.32× (5.24–5.40) | 3.36× (3.30–3.42) | 5.73× (5.67–5.79) | 2.47× (2.43–2.50) | 2.47× (2.43–2.50) | 0.91× (0.89–0.93) | 1.68× (1.55–1.83) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.020 s | 1,002 | 2.9 | 0.49× (0.48–0.50) | 2.58× (2.53–2.62) | 5.14× (5.06–5.23) | 3.23× (3.18–3.29) | 5.60× (5.51–5.68) | 2.39× (2.34–2.43) | 2.39× (2.34–2.43) | 0.88× (0.86–0.91) | 1.63× (1.49–1.78) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 830 | 3.4 | 3.02× (2.98–3.05) | 3.43× (3.39–3.46) | 4.29× (4.24–4.34) | 4.57× (4.53–4.62) | 5.09× (5.03–5.15) | 3.09× (3.06–3.12) | 2.53× (2.51–2.56) | 2.35× (2.31–2.39) | 3.42× (3.38–3.45) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,202 | 4.3 | 2.46× (2.36–2.55) | 3.21× (3.05–3.37) | 4.81× (4.57–5.07) | 3.88× (3.76–4.00) | 5.69× (5.52–5.85) | 4.51× (4.38–4.64) | 3.70× (3.60–3.80) | 3.43× (3.34–3.52) | 4.99× (4.85–5.13) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,062 | 8.6 | 2.04× (1.98–2.11) | 2.15× (1.99–2.32) | 3.34× (3.19–3.51) | 2.44× (2.31–2.58) | 4.51× (4.32–4.70) | 3.95× (3.82–4.08) | 3.24× (3.13–3.35) | 3.00× (2.91–3.10) | 4.37× (4.23–4.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 33.2 | 1.52× (1.51–1.53) | 2.91× (2.88–2.93) | 2.69× (2.62–2.75) | 2.75× (2.73–2.77) | 3.08× (3.05–3.11) | 3.28× (3.26–3.30) | 3.42× (3.40–3.44) | 1.37× (1.36–1.38) | 1.54× (1.51–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 37.3 | 1.45× (1.42–1.47) | 2.85× (2.62–3.09) | 2.67× (2.62–2.72) | 3.50× (3.42–3.58) | 3.23× (3.17–3.29) | 5.43× (5.34–5.52) | 5.66× (5.56–5.76) | 2.26× (2.22–2.31) | 2.54× (2.46–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 163 | 47.9 | 1.46× (1.36–1.58) | 2.35× (2.20–2.51) | 2.38× (2.22–2.55) | 2.91× (2.71–3.13) | 3.17× (2.95–3.41) | 6.48× (6.05–6.94) | 6.76× (6.31–7.24) | 2.70× (2.52–2.90) | 3.04× (2.81–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.110 s | 88 | 30.1 | 1.66× (1.65–1.67) | 3.36× (3.33–3.38) | 2.94× (2.88–2.99) | 3.03× (3.01–3.04) | 3.48× (3.35–3.61) | 4.04× (4.02–4.06) | 4.42× (4.40–4.44) | 1.66× (1.64–1.68) | 1.94× (1.93–1.95) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 34.1 | 1.48× (1.42–1.55) | 3.18× (2.86–3.53) | 2.78× (2.59–2.98) | 3.78× (3.63–3.93) | 3.32× (3.18–3.46) | 6.46× (6.23–6.71) | 7.08× (6.80–7.37) | 2.65× (2.54–2.77) | 3.11× (2.99–3.23) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 177 | 46.6 | 1.66× (1.61–1.72) | 2.67× (2.58–2.75) | 2.60× (2.51–2.69) | 3.54× (3.47–3.62) | 3.32× (3.24–3.40) | 8.14× (7.97–8.32) | 8.91× (8.74–9.08) | 3.34× (3.26–3.43) | 3.92× (3.84–4.00) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 985 | 3.1 | 0.73× (0.72–0.74) | 4.03× (3.98–4.09) | 5.07× (5.00–5.14) | 3.63× (3.58–3.68) | 7.90× (7.80–8.00) | 2.66× (2.63–2.69) | 2.71× (2.68–2.75) | 1.12× (1.10–1.13) | 2.03× (2.00–2.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 755 | 4.1 | 0.49× (0.48–0.50) | 2.35× (2.31–2.38) | 4.72× (4.64–4.79) | 2.83× (2.79–2.87) | 6.11× (6.00–6.22) | 2.05× (2.02–2.09) | 2.10× (2.06–2.13) | 0.86× (0.84–0.88) | 1.57× (1.54–1.59) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 744 | 4.0 | 0.49× (0.47–0.50) | 2.31× (2.25–2.36) | 4.62× (4.52–4.74) | 2.77× (2.72–2.83) | 6.01× (5.87–6.15) | 2.02× (1.97–2.06) | 2.06× (2.01–2.11) | 0.85× (0.82–0.87) | 1.54× (1.50–1.57) | yes |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 1 | 0.053 s | 301 | 8.9 | 2.12× (2.09–2.15) | 4.25× (4.19–4.31) | 4.83× (4.80–4.87) | 5.08× (5.00–5.15) | 5.24× (5.18–5.29) | 5.01× (4.95–5.07) | 5.11× (5.04–5.19) | 1.74× (1.71–1.77) | 2.08× (2.01–2.14) | yes |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 2 | 0.037 s | 427 | 11.5 | 1.68× (1.61–1.76) | 3.62× (3.34–3.92) | 4.15× (3.97–4.33) | 4.62× (4.43–4.81) | 4.67× (4.49–4.85) | 7.08× (6.80–7.36) | 7.22× (6.96–7.49) | 2.46× (2.37–2.55) | 2.93× (2.78–3.09) | yes |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 4 | 0.033 s | 484 | 18.2 | 1.74× (1.58–1.92) | 2.62× (2.54–2.71) | 3.58× (3.44–3.74) | 3.89× (3.67–4.12) | 4.21× (4.07–4.35) | 8.05× (7.83–8.27) | 8.21× (7.98–8.44) | 2.79× (2.72–2.87) | 3.33× (3.21–3.46) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.22× (3.20–3.24) | 7.39× (7.33–7.46) | 7.70× (7.63–7.76) | 8.76× (8.65–8.87) | 7.68× (7.61–7.75) | 8.03× (7.97–8.08) | 7.68× (7.62–7.75) | 2.39× (2.38–2.40) | 2.65× (2.64–2.66) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.12× (3.08–3.17) | 6.98× (6.89–7.08) | 7.31× (7.26–7.36) | 8.51× (8.45–8.58) | 7.10× (7.03–7.16) | 7.36× (7.32–7.41) | 7.05× (7.00–7.09) | 2.19× (2.17–2.21) | 2.43× (2.41–2.45) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.22× (3.14–3.30) | 5.31× (5.16–5.47) | 5.74× (5.61–5.87) | 6.45× (6.32–6.59) | 5.57× (5.39–5.75) | 4.73× (4.64–4.83) | 4.53× (4.45–4.62) | 1.41× (1.38–1.44) | 1.56× (1.53–1.60) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.17× (3.15–3.20) | 4.30× (4.24–4.35) | 3.65× (3.61–3.69) | 6.23× (6.15–6.32) | 2.74× (2.71–2.77) | 2.73× (2.71–2.76) | 1.08× (1.05–1.10) | 1.78× (1.76–1.80) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.52–0.55) | 2.52× (2.48–2.56) | 4.60× (4.52–4.68) | 3.06× (3.02–3.11) | 5.16× (5.10–5.21) | 2.26× (2.22–2.30) | 2.26× (2.22–2.29) | 0.89× (0.86–0.92) | 1.47× (1.45–1.50) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.52) | 2.75× (2.68–2.81) | 4.57× (4.45–4.69) | 3.01× (2.96–3.06) | 5.11× (5.02–5.19) | 2.23× (2.19–2.27) | 2.22× (2.19–2.26) | 0.88× (0.84–0.91) | 1.45× (1.42–1.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.88× (2.85–2.91) | 3.15× (3.12–3.18) | 3.76× (3.74–3.79) | 4.34× (4.30–4.37) | 4.82× (4.76–4.88) | 2.95× (2.93–2.98) | 2.43× (2.41–2.46) | 2.26× (2.23–2.30) | 2.96× (2.94–2.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.40× (2.34–2.47) | 2.65× (2.60–2.71) | 3.58× (3.48–3.67) | 3.55× (3.46–3.64) | 3.88× (3.78–3.98) | 2.29× (2.23–2.35) | 1.88× (1.84–1.93) | 1.75× (1.71–1.80) | 2.29× (2.23–2.34) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.15–2.22) | 1.83× (1.79–1.86) | 2.37× (2.33–2.42) | 2.17× (2.12–2.22) | 2.26× (2.22–2.31) | 1.15× (1.13–1.17) | 0.95× (0.93–0.97) | 0.88× (0.86–0.90) | 1.15× (1.14–1.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.52) | 2.81× (2.80–2.83) | 2.61× (2.56–2.66) | 2.72× (2.70–2.74) | 3.04× (3.01–3.08) | 3.24× (3.22–3.26) | 3.38× (3.36–3.40) | 1.36× (1.35–1.37) | 1.50× (1.49–1.50) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.40–1.43) | 2.68× (2.66–2.71) | 2.37× (2.35–2.39) | 3.24× (3.21–3.27) | 2.79× (2.76–2.82) | 2.90× (2.88–2.93) | 3.03× (3.00–3.05) | 1.22× (1.21–1.23) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.60× (1.48–1.74) | 2.49× (2.31–2.68) | 2.11× (1.95–2.28) | 2.85× (2.63–3.09) | 2.70× (2.49–2.92) | 2.17× (2.01–2.35) | 2.26× (2.09–2.45) | 0.91× (0.84–0.99) | 1.00× (0.92–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.65× (1.64–1.66) | 3.26× (3.24–3.28) | 2.86× (2.82–2.91) | 3.00× (2.98–3.01) | 3.44× (3.32–3.57) | 3.99× (3.97–4.01) | 4.37× (4.34–4.39) | 1.65× (1.63–1.67) | 1.89× (1.88–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.50–1.54) | 3.01× (2.97–3.05) | 2.62× (2.50–2.75) | 3.62× (3.59–3.65) | 3.03× (2.99–3.06) | 3.51× (3.47–3.55) | 3.84× (3.81–3.88) | 1.45× (1.43–1.47) | 1.66× (1.65–1.68) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.76–1.84) | 2.82× (2.78–2.87) | 2.26× (2.22–2.30) | 3.23× (3.16–3.30) | 2.94× (2.89–2.98) | 2.59× (2.55–2.64) | 2.84× (2.79–2.88) | 1.07× (1.05–1.09) | 1.23× (1.21–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.76–0.78) | 2.82× (2.78–2.86) | 3.92× (3.86–3.98) | 3.26× (3.22–3.30) | 6.92× (6.84–7.00) | 2.42× (2.40–2.45) | 2.47× (2.45–2.50) | 1.10× (1.09–1.11) | 1.56× (1.54–1.59) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.54× (0.53–0.55) | 2.08× (2.05–2.10) | 3.75× (3.68–3.82) | 2.54× (2.51–2.57) | 5.26× (5.16–5.35) | 1.83× (1.81–1.85) | 1.87× (1.84–1.89) | 0.83× (0.81–0.85) | 1.18× (1.16–1.20) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.53) | 2.30× (2.25–2.35) | 3.75× (3.67–3.82) | 2.55× (2.50–2.60) | 5.31× (5.19–5.43) | 1.85× (1.80–1.89) | 1.88× (1.84–1.92) | 0.84× (0.82–0.86) | 1.19× (1.17–1.22) |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 1 | 2.08× (2.05–2.11) | 4.12× (4.07–4.17) | 4.63× (4.58–4.68) | 4.95× (4.88–5.02) | 5.10× (5.05–5.16) | 4.89× (4.83–4.95) | 4.98× (4.91–5.05) | 1.72× (1.69–1.74) | 1.90× (1.88–1.93) |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 2 | 1.71× (1.70–1.72) | 3.35× (3.30–3.40) | 3.73× (3.70–3.76) | 4.39× (4.34–4.44) | 4.05× (4.00–4.11) | 3.77× (3.72–3.83) | 3.85× (3.80–3.90) | 1.33× (1.30–1.35) | 1.47× (1.45–1.49) |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 4 | 1.87× (1.71–2.05) | 2.65× (2.58–2.72) | 3.02× (2.95–3.10) | 3.34× (3.27–3.41) | 3.19× (3.13–3.24) | 2.40× (2.36–2.44) | 2.45× (2.41–2.49) | 0.84× (0.83–0.86) | 0.94× (0.92–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.33× (0.32–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.44× (11.43–11.46) | 0.27× (0.27–0.28) | 0.30× (0.30–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.36× (0.35–0.37) | 0.51× (0.42–0.61) | 0.73× (0.71–0.76) | 0.62× (0.60–0.64) | 5.89× (5.69–6.10) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.34–0.37) | 0.53× (0.42–0.67) | 0.63× (0.60–0.66) | 0.57× (0.54–0.60) | 3.70× (3.56–3.84) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.87) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.96) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.68) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.87× (0.86–0.88) | 10.52× (10.46–10.58) | 0.86× (0.86–0.87) | 0.90× (0.90–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.67–0.71) | 0.66× (0.61–0.70) | 1.65× (1.59–1.70) | 0.82× (0.79–0.85) | 5.97× (5.78–6.17) | 0.49× (0.47–0.50) | 0.51× (0.49–0.53) | 0.55× (0.54–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.65–0.71) | 0.77× (0.71–0.83) | 1.23× (1.18–1.28) | 0.75× (0.72–0.77) | 3.61× (3.46–3.76) | 0.28× (0.27–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.74) | 5.15× (5.14–5.16) | 0.32× (0.32–0.33) | 0.35× (0.35–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.47–0.51) | 0.40× (0.36–0.43) | 0.89× (0.85–0.92) | 0.70× (0.67–0.75) | 3.07× (2.95–3.19) | 0.19× (0.18–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.63–0.66) | 0.45× (0.45–0.46) | 0.86× (0.85–0.88) | 0.82× (0.80–0.84) | 2.52× (2.47–2.57) | 0.15× (0.15–0.15) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.17–5.20) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.44–0.47) | 0.33× (0.29–0.37) | 0.82× (0.79–0.84) | 0.67× (0.64–0.70) | 2.80× (2.71–2.90) | 0.17× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.50) | 0.79× (0.78–0.81) | 0.78× (0.76–0.80) | 2.29× (2.25–2.32) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.27× (0.25–0.28) | 1.28× (1.28–1.28) | 0.92× (0.92–0.92) | 6.42× (6.40–6.43) | 0.42× (0.41–0.42) | 0.44× (0.44–0.45) | 1.10× (1.10–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.86–1.86) | 0.89× (0.89–0.90) | 6.18× (6.16–6.19) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.85) | 0.89× (0.89–0.89) | 6.14× (6.12–6.16) | 0.40× (0.40–0.40) | 0.42× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.72–0.74) | 7.06× (7.04–7.08) | 0.43× (0.42–0.43) | 0.46× (0.45–0.46) | 0.69× (0.69–0.69) | 0.33× (0.33–0.34) |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 2 | 36 MB | 0.47× (0.46–0.48) | 0.42× (0.38–0.46) | 1.06× (1.03–1.09) | 0.72× (0.69–0.75) | 3.54× (3.44–3.64) | 0.21× (0.21–0.22) | 0.23× (0.22–0.24) | 0.35× (0.34–0.36) | 0.17× (0.16–0.17) |
| `text` (2.37 MB → 15.8 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.52) | 0.46× (0.43–0.49) | 0.95× (0.92–0.97) | 0.78× (0.77–0.79) | 2.40× (2.36–2.44) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 556 | 1.81 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 931 | 1.97 | 1.09× (1.08–1.10) | 81% | 1.03× (1.02–1.04) | 1.06× (1.04–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,188 | 3.09 | 1.70× (1.66–1.73) | 53% | 1.22× (1.20–1.24) | 1.70× (1.66–1.73) |

**Best:** mibz2 at 4 threads (1,188 MB/s); lbzip2 at 4 threads (238 MB/s); pbz2 at 4 threads (351 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.82, mibz2 4t 1.03, lbzip2 1t 0.07, lbzip2 2t 0.25, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.48. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.51 | 0.01 | 0.07 | 0.176 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 51.1s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.51 | 8.5% |
| MTF + RLE2 | 1.11 | 18.7% |
| T-vector build | 1.05 | 17.7% |
| walk (the one each build uses) | 2.94 | 49.7% |
| of which: segment assembly | 0.12 | 2.0% |
| RLE1 | 0.14 | 2.3% |
| CRC | 0.18 | 3.0% |
| **total** | 5.92 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.389 | 1.063 | (in its total) | 2.73× (2.72–2.74) |  |
| walk | 1.049 | 2.055 | (in its total) | 1.96× (1.95–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.042 | 0.042 | (in its total) | 1.01× (0.97–1.05) |  |
| inverse BWT, total | 1.480 | 3.161 | 1.886 | 2.13× (2.13–2.14) | 1.29× (1.26–1.31) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m53s ± 6m41s |
| 4 threads | 25m50s ± 3m38s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m22s ± 2m37s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 18m22s ± 2m37s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.41 ns a byte of output at 4 threads (CPU, summed over them), 1.56 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,371,855 | 15,815,620 | \`006cb5b2182a863c…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

The latest record: [`e7b0165`](<https://github.com/lmmx/mibz2/commit/e7b0165b2f0841b52708905cc1e77928d3ec296c>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46308583606>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.372 s | 564 | 4.6 | 3.19× (3.06–3.33) | 7.32× (7.02–7.63) | 7.61× (7.29–7.94) | 8.65× (8.28–9.04) | 7.57× (7.24–7.91) | 7.92× (7.59–8.27) | 7.52× (7.20–7.85) | 2.37× (2.27–2.48) | 2.66× (2.55–2.78) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.221 s | 948 | 5.0 | 3.20× (3.00–3.41) | 6.54× (6.21–6.88) | 7.66× (7.30–8.03) | 7.88× (7.48–8.32) | 6.91× (6.58–7.26) | 13.49× (12.85–14.16) | 12.79× (12.18–13.44) | 4.03× (3.85–4.23) | 4.53× (4.32–4.75) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.174 s | 1,206 | 8.0 | 3.36× (3.30–3.42) | 5.11× (4.76–5.47) | 6.21× (5.99–6.43) | 6.05× (5.85–6.26) | 5.90× (5.81–5.99) | 17.26× (16.92–17.61) | 16.37× (16.03–16.72) | 5.16× (5.05–5.28) | 5.80× (5.67–5.93) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,250 | 2.3 | 0.64× (0.63–0.64) | 3.82× (3.78–3.86) | 5.10× (5.05–5.16) | 3.98× (3.94–4.02) | 6.80× (6.71–6.88) | 2.97× (2.94–3.00) | 2.96× (2.94–2.99) | 1.11× (1.04–1.19) | 1.92× (1.90–1.93) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,061 | 2.8 | 0.51× (0.49–0.52) | 2.74× (2.61–2.88) | 5.38× (5.25–5.52) | 3.37× (3.29–3.46) | 5.80× (5.60–6.00) | 2.50× (2.44–2.56) | 2.49× (2.43–2.55) | 0.94× (0.87–1.01) | 1.61× (1.57–1.65) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.020 s | 1,010 | 2.9 | 0.49× (0.48–0.50) | 2.60× (2.56–2.65) | 5.20× (5.11–5.29) | 3.25× (3.19–3.30) | 5.55× (5.45–5.65) | 2.41× (2.37–2.45) | 2.40× (2.36–2.44) | 0.90× (0.84–0.97) | 1.55× (1.53–1.58) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 827 | 3.4 | 3.02× (3.00–3.04) | 3.48× (3.38–3.58) | 4.29× (4.16–4.43) | 4.58× (4.57–4.60) | 5.04× (5.00–5.09) | 3.10× (3.08–3.13) | 2.53× (2.52–2.54) | 2.34× (2.30–2.37) | 3.42× (3.40–3.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,199 | 4.4 | 2.30× (2.09–2.53) | 2.98× (2.71–3.27) | 4.56× (4.05–5.12) | 3.75× (3.43–4.11) | 5.37× (4.91–5.88) | 4.28× (3.89–4.70) | 3.49× (3.18–3.83) | 3.22× (2.92–3.55) | 4.72× (4.29–5.18) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,048 | 8.4 | 2.05× (1.94–2.16) | 2.01× (1.87–2.17) | 3.31× (3.10–3.54) | 2.37× (2.30–2.44) | 4.53× (4.37–4.70) | 3.98× (3.81–4.16) | 3.25× (3.12–3.39) | 3.00× (2.85–3.15) | 4.39× (4.21–4.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 33.3 | 1.50× (1.49–1.52) | 2.87× (2.83–2.91) | 2.62× (2.58–2.67) | 2.73× (2.70–2.76) | 3.03× (3.01–3.06) | 3.25× (3.22–3.29) | 3.34× (3.31–3.38) | 1.36× (1.33–1.39) | 1.52× (1.48–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.063 s | 128 | 37.0 | 1.40× (1.29–1.51) | 2.68× (2.50–2.88) | 2.56× (2.37–2.76) | 3.29× (3.08–3.51) | 3.07× (2.89–3.27) | 5.18× (4.85–5.53) | 5.32× (4.99–5.68) | 2.17× (2.03–2.32) | 2.42× (2.26–2.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.051 s | 158 | 46.7 | 1.49× (1.44–1.55) | 2.40× (2.28–2.53) | 2.36× (2.28–2.44) | 3.04× (2.89–3.19) | 3.21× (3.12–3.30) | 6.58× (6.34–6.82) | 6.76× (6.52–7.01) | 2.75× (2.63–2.87) | 3.07× (2.94–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 29.9 | 1.61× (1.52–1.71) | 3.23× (3.04–3.43) | 2.82× (2.66–2.99) | 2.95× (2.79–3.13) | 3.29× (3.11–3.47) | 3.92× (3.71–4.15) | 4.21× (3.99–4.45) | 1.61× (1.52–1.71) | 1.93× (1.81–2.06) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.067 s | 143 | 33.8 | 1.48× (1.41–1.55) | 3.01× (2.89–3.14) | 2.77× (2.66–2.88) | 3.81× (3.67–3.95) | 3.33× (3.22–3.45) | 6.51× (6.29–6.75) | 7.00× (6.75–7.26) | 2.68× (2.55–2.81) | 3.21× (3.05–3.37) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 45.8 | 1.63× (1.60–1.66) | 2.60× (2.54–2.65) | 2.57× (2.49–2.66) | 3.57× (3.47–3.66) | 3.33× (3.28–3.39) | 8.10× (7.98–8.22) | 8.71× (8.57–8.85) | 3.33× (3.24–3.43) | 3.99× (3.87–4.11) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,000 | 3.0 | 0.75× (0.72–0.78) | 4.09× (4.03–4.15) | 5.14× (5.06–5.22) | 3.66× (3.61–3.72) | 8.00× (7.82–8.18) | 2.70× (2.66–2.74) | 2.74× (2.69–2.78) | 1.12× (1.10–1.14) | 2.06× (2.03–2.09) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 775 | 4.0 | 0.50× (0.49–0.51) | 2.40× (2.35–2.44) | 4.81× (4.72–4.91) | 2.94× (2.81–3.06) | 6.10× (6.02–6.17) | 2.10× (2.06–2.14) | 2.13× (2.08–2.17) | 0.87× (0.85–0.89) | 1.60× (1.57–1.63) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 758 | 4.0 | 0.49× (0.49–0.50) | 2.35× (2.33–2.37) | 4.70× (4.65–4.75) | 2.82× (2.79–2.84) | 6.09× (5.96–6.22) | 2.05× (2.02–2.07) | 2.08× (2.06–2.10) | 0.85× (0.84–0.86) | 1.56× (1.54–1.58) | yes |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 1 | 0.051 s | 308 | 8.7 | 2.16× (2.15–2.17) | 4.38× (4.36–4.41) | 4.83× (4.78–4.88) | 5.21× (5.18–5.24) | 5.33× (5.30–5.36) | 5.11× (5.06–5.16) | 5.05× (5.01–5.10) | 1.80× (1.74–1.87) | 2.06× (1.99–2.12) | yes |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 2 | 0.036 s | 434 | 11.4 | 1.67× (1.57–1.77) | 3.46× (3.35–3.57) | 4.12× (3.93–4.32) | 4.74× (4.46–5.03) | 4.59× (4.37–4.83) | 7.06× (6.74–7.40) | 6.98× (6.65–7.32) | 2.49× (2.33–2.66) | 2.84× (2.65–3.05) | yes |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 4 | 0.033 s | 480 | 17.8 | 1.70× (1.62–1.78) | 2.62× (2.51–2.74) | 3.37× (3.26–3.49) | 3.81× (3.72–3.89) | 4.12× (4.05–4.19) | 8.01× (7.86–8.16) | 7.92× (7.75–8.09) | 2.83× (2.73–2.93) | 3.22× (3.11–3.34) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.18× (3.05–3.31) | 7.27× (6.98–7.58) | 7.56× (7.25–7.89) | 8.61× (8.25–9.00) | 7.53× (7.21–7.87) | 7.89× (7.56–8.24) | 7.48× (7.17–7.81) | 2.36× (2.26–2.47) | 2.64× (2.53–2.75) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.02–3.19) | 6.99× (6.86–7.13) | 7.35× (7.22–7.48) | 8.47× (8.33–8.62) | 7.12× (7.00–7.26) | 7.38× (7.27–7.49) | 7.00× (6.89–7.11) | 2.21× (2.18–2.25) | 2.47× (2.43–2.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.20× (3.08–3.33) | 5.46× (5.12–5.82) | 5.82× (5.57–6.08) | 6.44× (6.24–6.65) | 5.56× (5.34–5.78) | 4.74× (4.63–4.84) | 4.49× (4.40–4.59) | 1.42× (1.39–1.45) | 1.58× (1.55–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.24× (3.19–3.29) | 4.31× (4.26–4.35) | 3.69× (3.65–3.73) | 6.23× (6.17–6.29) | 2.78× (2.75–2.80) | 2.77× (2.75–2.80) | 1.10× (1.03–1.18) | 1.80× (1.78–1.81) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.56) | 2.58× (2.50–2.66) | 4.60× (4.51–4.70) | 3.08× (3.02–3.15) | 5.22× (5.04–5.40) | 2.29× (2.24–2.34) | 2.28× (2.23–2.33) | 0.91× (0.85–0.97) | 1.48× (1.45–1.51) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.76× (2.71–2.81) | 4.53× (4.46–4.59) | 3.03× (2.99–3.07) | 5.07× (4.99–5.15) | 2.25× (2.22–2.28) | 2.24× (2.21–2.28) | 0.89× (0.84–0.95) | 1.45× (1.43–1.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.88× (2.87–2.90) | 3.18× (3.10–3.26) | 3.80× (3.67–3.93) | 4.34× (4.33–4.36) | 4.78× (4.74–4.82) | 2.96× (2.94–2.99) | 2.43× (2.42–2.44) | 2.25× (2.21–2.29) | 2.93× (2.91–2.96) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.35–2.43) | 2.63× (2.56–2.70) | 3.54× (3.47–3.61) | 3.52× (3.45–3.58) | 3.84× (3.78–3.91) | 2.27× (2.23–2.32) | 1.87× (1.83–1.90) | 1.73× (1.68–1.77) | 2.25× (2.20–2.30) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.16× (2.07–2.26) | 1.83× (1.77–1.88) | 2.44× (2.37–2.52) | 2.21× (2.13–2.28) | 2.30× (2.25–2.36) | 1.18× (1.16–1.21) | 0.97× (0.95–0.99) | 0.90× (0.88–0.92) | 1.17× (1.14–1.20) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.48–1.51) | 2.79× (2.77–2.81) | 2.56× (2.51–2.61) | 2.70× (2.68–2.73) | 3.00× (2.98–3.02) | 3.22× (3.18–3.25) | 3.31× (3.27–3.34) | 1.35× (1.32–1.39) | 1.49× (1.48–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.38–1.43) | 2.67× (2.63–2.72) | 2.39× (2.33–2.44) | 3.22× (3.18–3.25) | 2.77× (2.74–2.80) | 2.89× (2.85–2.93) | 2.97× (2.94–3.00) | 1.22× (1.19–1.25) | 1.34× (1.32–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.68× (1.62–1.74) | 2.62× (2.53–2.71) | 2.24× (2.17–2.32) | 3.04× (2.96–3.11) | 2.86× (2.78–2.94) | 2.29× (2.24–2.34) | 2.35× (2.30–2.41) | 0.96× (0.94–0.99) | 1.06× (1.03–1.10) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.60× (1.52–1.70) | 3.16× (2.98–3.34) | 2.75× (2.59–2.91) | 2.92× (2.76–3.09) | 3.25× (3.08–3.43) | 3.88× (3.67–4.10) | 4.16× (3.94–4.40) | 1.60× (1.51–1.70) | 1.87× (1.76–1.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.45–1.56) | 3.02× (2.89–3.16) | 2.57× (2.48–2.67) | 3.56× (3.43–3.71) | 2.98× (2.88–3.08) | 3.47× (3.35–3.59) | 3.73× (3.60–3.86) | 1.43× (1.37–1.50) | 1.67× (1.60–1.75) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.78–1.84) | 2.82× (2.78–2.85) | 2.23× (2.19–2.26) | 3.23× (3.18–3.29) | 2.92× (2.88–2.97) | 2.59× (2.56–2.62) | 2.78× (2.75–2.81) | 1.07× (1.05–1.09) | 1.25× (1.22–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.77–0.81) | 2.85× (2.80–2.90) | 3.94× (3.88–4.00) | 3.27× (3.23–3.31) | 6.98× (6.83–7.13) | 2.45× (2.42–2.48) | 2.48× (2.45–2.52) | 1.11× (1.09–1.13) | 1.57× (1.55–1.60) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.57) | 2.12× (2.09–2.16) | 3.74× (3.68–3.80) | 2.63× (2.53–2.75) | 5.24× (5.19–5.29) | 1.87× (1.83–1.90) | 1.89× (1.85–1.93) | 0.84× (0.83–0.86) | 1.20× (1.18–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.32× (2.29–2.35) | 3.75× (3.69–3.81) | 2.60× (2.58–2.62) | 5.38× (5.28–5.49) | 1.88× (1.85–1.90) | 1.90× (1.88–1.92) | 0.85× (0.84–0.86) | 1.20× (1.19–1.22) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 1 | 2.13× (2.12–2.14) | 4.19× (4.18–4.21) | 4.65× (4.62–4.69) | 5.08× (5.05–5.10) | 5.19× (5.17–5.22) | 4.98× (4.94–5.02) | 4.92× (4.88–4.96) | 1.78× (1.72–1.85) | 1.95× (1.94–1.97) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 2 | 1.73× (1.70–1.75) | 3.37× (3.33–3.41) | 3.76× (3.69–3.83) | 4.47× (4.41–4.53) | 4.05× (4.00–4.11) | 3.81× (3.76–3.86) | 3.76× (3.71–3.82) | 1.36× (1.31–1.42) | 1.49× (1.47–1.51) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 4 | 1.77× (1.71–1.84) | 2.66× (2.58–2.75) | 2.97× (2.88–3.07) | 3.38× (3.30–3.47) | 3.19× (3.13–3.25) | 2.44× (2.39–2.48) | 2.40× (2.36–2.45) | 0.87× (0.83–0.92) | 0.95× (0.94–0.97) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.31–0.31) | 0.33× (0.32–0.34) | 0.98× (0.97–0.98) | 0.79× (0.79–0.79) | 11.03× (11.00–11.06) | 0.26× (0.26–0.27) | 0.29× (0.28–0.29) | 0.43× (0.43–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 56 MB | 0.35× (0.34–0.36) | 0.47× (0.41–0.55) | 0.71× (0.69–0.74) | 0.60× (0.58–0.63) | 5.70× (5.50–5.90) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.35–0.39) | 0.55× (0.46–0.66) | 0.64× (0.61–0.68) | 0.58× (0.54–0.62) | 3.82× (3.60–4.05) | 0.09× (0.08–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.20–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.86× (4.85–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.59× (0.58–0.59) | 2.24× (2.23–2.25) | 0.88× (0.87–0.89) | 10.60× (10.56–10.63) | 0.86× (0.86–0.87) | 0.91× (0.91–0.92) | 0.98× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.67–0.71) | 0.66× (0.60–0.73) | 1.64× (1.58–1.71) | 0.82× (0.79–0.86) | 5.96× (5.74–6.19) | 0.48× (0.47–0.50) | 0.51× (0.49–0.53) | 0.55× (0.53–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.71) | 0.70× (0.65–0.75) | 1.21× (1.16–1.26) | 0.75× (0.72–0.78) | 3.54× (3.40–3.69) | 0.28× (0.26–0.29) | 0.29× (0.28–0.31) | 0.32× (0.30–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.15–1.16) | 0.73× (0.72–0.74) | 5.14× (5.12–5.15) | 0.33× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.50× (0.48–0.52) | 0.41× (0.38–0.45) | 0.90× (0.88–0.93) | 0.73× (0.71–0.75) | 3.13× (3.04–3.23) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.64× (0.62–0.66) | 0.45× (0.44–0.47) | 0.87× (0.85–0.89) | 0.81× (0.79–0.84) | 2.52× (2.47–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.16–5.19) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.49) | 0.38× (0.37–0.41) | 0.83× (0.79–0.88) | 0.69× (0.64–0.75) | 2.87× (2.72–3.01) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.27–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.58–0.61) | 0.47× (0.44–0.51) | 0.79× (0.78–0.80) | 0.81× (0.77–0.84) | 2.29× (2.25–2.32) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.29× (0.28–0.30) | 1.28× (1.28–1.29) | 0.92× (0.91–0.92) | 6.43× (6.42–6.45) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.10–1.11) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.87× (1.86–1.87) | 0.90× (0.89–0.90) | 6.18× (6.17–6.20) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.06× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.86× (1.85–1.86) | 0.89× (0.89–0.90) | 6.16× (6.14–6.18) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.73× (0.72–0.73) | 7.07× (7.05–7.09) | 0.42× (0.42–0.43) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 2 | 34 MB | 0.49× (0.47–0.50) | 0.44× (0.38–0.50) | 1.10× (1.07–1.13) | 0.74× (0.71–0.77) | 3.66× (3.55–3.77) | 0.22× (0.21–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.17× (0.17–0.18) |
| `text` (2.35 MB → 15.7 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.52) | 0.45× (0.42–0.47) | 0.91× (0.89–0.93) | 0.75× (0.73–0.77) | 2.34× (2.29–2.38) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 564 | 1.78 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 948 | 1.94 | 1.07× (1.02–1.12) | 85% | 1.03× (1.01–1.04) | 1.04× (1.02–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 1,206 | 3.06 | 1.67× (1.57–1.76) | 54% | 1.25× (1.18–1.33) | 1.68× (1.63–1.72) |

**Best:** mibz2 at 4 threads (1,206 MB/s); lbzip2 at 4 threads (240 MB/s); pbz2 at 4 threads (360 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.80, mibz2 4t 1.01, lbzip2 1t 0.07, lbzip2 2t 0.23, lbzip2 4t 0.36, pbz2 1t 0.00, pbz2 2t 0.40, pbz2 4t 0.46. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 12%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.49 | 0.01 | 0.07 | 0.174 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2596 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.50 | 8.6% |
| MTF + RLE2 | 1.11 | 19.0% |
| T-vector build | 1.05 | 18.0% |
| walk (the one each build uses) | 2.85 | 49.0% |
| of which: segment assembly | 0.10 | 1.8% |
| RLE1 | 0.14 | 2.3% |
| CRC | 0.18 | 3.1% |
| **total** | 5.83 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.391 | 1.063 | (in its total) | 2.72× (2.71–2.73) |  |
| walk | 1.044 | 2.046 | (in its total) | 1.96× (1.96–1.97) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.035 | 0.040 | (in its total) | 1.14× (1.13–1.15) |  |
| inverse BWT, total | 1.471 | 3.149 | 1.884 | 2.14× (2.14–2.15) | 1.28× (1.28–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 55m29s ± 7m14s |
| 4 threads | 25m27s ± 3m37s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m03s ± 2m35s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 18m02s ± 2m35s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.37 ns a byte of output at 4 threads (CPU, summed over them), 1.58 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 10 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,351,533 | 15,729,264 | \`d32dae37f8fc7f8c…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 2596.1 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

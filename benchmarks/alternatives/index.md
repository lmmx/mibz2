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

The latest record: [`ea342a2`](<https://github.com/lmmx/mibz2/commit/ea342a2f953caedb4ba87530eedaf891ddfd75ea>) (2026-11-29).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46259261231>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.372 s | 563 | 6.6 | 3.26× (3.24–3.27) | 7.47× (7.43–7.50) | 7.73× (7.69–7.76) | 8.81× (8.76–8.85) | 7.73× (7.70–7.77) | 8.10× (8.05–8.14) | 7.63× (7.60–7.66) | 2.42× (2.41–2.43) | 2.71× (2.69–2.73) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.209 s | 1,002 | 7.1 | 3.26× (3.05–3.47) | 6.62× (6.16–7.12) | 7.58× (7.07–8.12) | 7.94× (7.42–8.48) | 6.96× (6.51–7.44) | 13.65× (12.77–14.59) | 12.86× (12.03–13.75) | 4.07× (3.81–4.36) | 4.57× (4.28–4.89) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.171 s | 1,227 | 11.2 | 3.28× (3.18–3.39) | 4.90× (4.75–5.04) | 5.97× (5.79–6.15) | 5.94× (5.73–6.16) | 5.91× (5.69–6.14) | 17.30× (16.70–17.92) | 16.30× (15.74–16.88) | 5.16× (4.98–5.35) | 5.79× (5.58–6.02) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.016 s | 1,238 | 3.3 | 0.63× (0.63–0.64) | 3.81× (3.76–3.86) | 5.08× (5.02–5.15) | 3.97× (3.93–4.01) | 6.78× (6.70–6.85) | 2.96× (2.92–3.00) | 2.96× (2.92–3.01) | 1.08× (1.05–1.10) | 2.02× (1.83–2.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,061 | 3.9 | 0.50× (0.49–0.51) | 2.70× (2.64–2.76) | 5.41× (5.30–5.52) | 3.38× (3.31–3.45) | 5.73× (5.58–5.87) | 2.51× (2.47–2.56) | 2.51× (2.46–2.57) | 0.91× (0.89–0.94) | 1.71× (1.57–1.86) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,028 | 4.0 | 0.50× (0.49–0.51) | 2.62× (2.55–2.69) | 5.23× (5.10–5.37) | 3.27× (3.19–3.36) | 5.63× (5.49–5.77) | 2.43× (2.36–2.50) | 2.43× (2.37–2.49) | 0.88× (0.85–0.91) | 1.66× (1.49–1.83) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 830 | 4.8 | 3.04× (3.01–3.06) | 3.44× (3.41–3.48) | 4.31× (4.26–4.36) | 4.59× (4.54–4.64) | 5.02× (4.96–5.09) | 3.11× (3.08–3.14) | 2.55× (2.52–2.57) | 2.33× (2.31–2.36) | 3.43× (3.39–3.46) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 936 | 6.3 | 1.96× (1.63–2.36) | 2.55× (2.12–3.07) | 3.76× (3.21–4.39) | 3.16× (2.57–3.88) | 4.34× (3.62–5.21) | 3.53× (2.94–4.24) | 2.89× (2.40–3.48) | 2.65× (2.21–3.18) | 3.89× (3.24–4.68) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,104 | 11.9 | 2.08× (1.98–2.20) | 2.23× (2.05–2.42) | 3.35× (3.10–3.62) | 2.41× (2.28–2.55) | 4.61× (4.42–4.80) | 4.09× (3.92–4.26) | 3.34× (3.21–3.48) | 3.06× (2.94–3.19) | 4.50× (4.32–4.69) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.3 | 1.48× (1.42–1.54) | 2.88× (2.77–3.00) | 2.61× (2.51–2.73) | 2.71× (2.60–2.82) | 3.03× (2.91–3.16) | 3.23× (3.10–3.35) | 3.22× (3.09–3.35) | 1.34× (1.28–1.39) | 1.48× (1.43–1.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 52.8 | 1.43× (1.38–1.47) | 2.84× (2.66–3.04) | 2.64× (2.56–2.72) | 3.47× (3.33–3.62) | 3.19× (3.11–3.28) | 5.39× (5.25–5.54) | 5.38× (5.23–5.54) | 2.24× (2.17–2.30) | 2.48× (2.41–2.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 165 | 68.7 | 1.53× (1.50–1.56) | 2.44× (2.38–2.51) | 2.43× (2.39–2.47) | 3.02× (2.94–3.10) | 3.31× (3.25–3.37) | 6.81× (6.69–6.93) | 6.80× (6.68–6.92) | 2.82× (2.77–2.88) | 3.13× (3.08–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.5 | 1.72× (1.58–1.88) | 3.38× (3.36–3.39) | 2.91× (2.88–2.93) | 3.06× (3.04–3.08) | 3.51× (3.37–3.66) | 4.04× (4.02–4.05) | 4.25× (4.23–4.26) | 1.64× (1.63–1.65) | 1.96× (1.95–1.97) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 146 | 48.0 | 1.53× (1.45–1.62) | 3.06× (2.98–3.15) | 2.81× (2.72–2.90) | 3.89× (3.77–4.02) | 3.43× (3.33–3.52) | 6.64× (6.45–6.83) | 6.98× (6.78–7.19) | 2.70× (2.62–2.78) | 3.22× (3.13–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 177 | 64.9 | 1.63× (1.57–1.69) | 2.58× (2.51–2.66) | 2.59× (2.49–2.70) | 3.53× (3.43–3.63) | 3.31× (3.22–3.40) | 8.03× (7.80–8.27) | 8.45× (8.20–8.70) | 3.27× (3.17–3.36) | 3.90× (3.79–4.02) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 990 | 4.3 | 0.74× (0.73–0.75) | 4.07× (4.04–4.10) | 5.11× (5.07–5.15) | 3.64× (3.62–3.66) | 7.92× (7.82–8.03) | 2.69× (2.67–2.70) | 2.72× (2.70–2.75) | 1.11× (1.10–1.12) | 2.04× (2.03–2.06) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 769 | 5.7 | 0.50× (0.49–0.51) | 2.38× (2.34–2.42) | 4.78× (4.70–4.86) | 2.84× (2.79–2.88) | 6.02× (5.90–6.14) | 2.08× (2.05–2.12) | 2.11× (2.08–2.15) | 0.86× (0.85–0.87) | 1.59× (1.56–1.61) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 755 | 5.7 | 0.49× (0.48–0.50) | 2.34× (2.29–2.38) | 4.69× (4.60–4.78) | 2.80× (2.74–2.85) | 5.89× (5.74–6.06) | 2.04× (2.01–2.08) | 2.07× (2.03–2.11) | 0.84× (0.83–0.86) | 1.55× (1.53–1.58) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 0.051 s | 308 | 12.4 | 2.17× (2.16–2.18) | 4.41× (4.40–4.43) | 4.82× (4.78–4.87) | 5.24× (5.21–5.26) | 5.34× (5.31–5.36) | 5.14× (5.12–5.16) | 5.02× (4.99–5.05) | 1.77× (1.77–1.78) | 2.04× (1.98–2.10) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 0.035 s | 443 | 16.2 | 1.66× (1.56–1.77) | 3.68× (3.10–4.37) | 4.17× (3.92–4.44) | 4.71× (4.46–4.98) | 4.64× (4.39–4.91) | 7.17× (6.79–7.56) | 7.00× (6.63–7.40) | 2.47× (2.34–2.61) | 2.84× (2.71–2.99) | yes |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 0.032 s | 487 | 25.7 | 1.64× (1.59–1.70) | 2.57× (2.51–2.64) | 3.33× (3.21–3.45) | 3.82× (3.73–3.91) | 4.10× (3.99–4.21) | 8.05× (7.85–8.25) | 7.86× (7.68–8.06) | 2.78× (2.71–2.85) | 3.19× (3.07–3.32) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.24× (3.23–3.26) | 7.42× (7.39–7.45) | 7.68× (7.65–7.72) | 8.77× (8.72–8.82) | 7.70× (7.67–7.74) | 8.06× (8.02–8.11) | 7.60× (7.57–7.63) | 2.41× (2.40–2.42) | 2.69× (2.67–2.71) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.08–3.13) | 7.02× (6.96–7.09) | 7.33× (7.30–7.35) | 8.54× (8.51–8.58) | 7.18× (7.15–7.20) | 7.47× (7.44–7.50) | 7.04× (7.01–7.06) | 2.23× (2.22–2.24) | 2.49× (2.48–2.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.12× (3.07–3.17) | 5.23× (5.12–5.33) | 5.59× (5.49–5.69) | 6.32× (6.22–6.43) | 5.52× (5.42–5.62) | 4.74× (4.65–4.83) | 4.47× (4.39–4.54) | 1.42× (1.39–1.44) | 1.58× (1.55–1.61) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.68) | 3.23× (3.19–3.26) | 4.30× (4.23–4.38) | 3.68× (3.65–3.72) | 6.22× (6.15–6.29) | 2.77× (2.73–2.81) | 2.77× (2.73–2.81) | 1.07× (1.05–1.09) | 1.80× (1.77–1.83) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.54× (0.53–0.55) | 2.57× (2.52–2.62) | 4.59× (4.51–4.67) | 3.09× (3.04–3.15) | 5.15× (5.04–5.27) | 2.30× (2.27–2.33) | 2.30× (2.26–2.35) | 0.89× (0.86–0.91) | 1.49× (1.47–1.52) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.77× (2.70–2.85) | 4.56× (4.46–4.65) | 3.06× (2.99–3.13) | 5.16× (5.03–5.28) | 2.28× (2.21–2.34) | 2.28× (2.22–2.33) | 0.88× (0.85–0.90) | 1.48× (1.44–1.52) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.91× (2.89–2.92) | 3.16× (3.15–3.18) | 3.74× (3.72–3.76) | 4.36× (4.33–4.39) | 4.76× (4.72–4.81) | 2.98× (2.96–2.99) | 2.44× (2.43–2.46) | 2.25× (2.24–2.26) | 2.94× (2.92–2.96) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.38× (2.33–2.43) | 2.67× (2.59–2.74) | 3.52× (3.45–3.60) | 3.50× (3.43–3.59) | 3.78× (3.69–3.87) | 2.27× (2.22–2.33) | 1.87× (1.82–1.91) | 1.72× (1.68–1.75) | 2.24× (2.19–2.30) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.17× (2.08–2.27) | 1.91× (1.83–2.00) | 2.45× (2.37–2.54) | 2.27× (2.18–2.37) | 2.35× (2.27–2.44) | 1.21× (1.17–1.25) | 0.99× (0.96–1.03) | 0.91× (0.88–0.94) | 1.19× (1.15–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.41–1.53) | 2.77× (2.66–2.87) | 2.56× (2.45–2.67) | 2.68× (2.58–2.79) | 3.00× (2.88–3.12) | 3.19× (3.07–3.31) | 3.18× (3.06–3.31) | 1.33× (1.28–1.39) | 1.47× (1.41–1.53) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.39–1.42) | 2.67× (2.65–2.69) | 2.37× (2.35–2.38) | 3.21× (3.19–3.24) | 2.78× (2.76–2.80) | 2.91× (2.89–2.93) | 2.91× (2.88–2.93) | 1.22× (1.21–1.22) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.67× (1.64–1.69) | 2.55× (2.51–2.60) | 2.15× (2.12–2.18) | 2.92× (2.89–2.96) | 2.78× (2.72–2.84) | 2.24× (2.21–2.26) | 2.24× (2.20–2.27) | 0.94× (0.92–0.95) | 1.03× (1.02–1.05) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.71× (1.57–1.86) | 3.27× (3.26–3.28) | 2.83× (2.81–2.85) | 3.03× (3.01–3.04) | 3.47× (3.33–3.62) | 3.99× (3.98–4.00) | 4.20× (4.18–4.21) | 1.63× (1.62–1.64) | 1.89× (1.88–1.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.51–1.53) | 3.04× (3.01–3.07) | 2.59× (2.57–2.62) | 3.65× (3.61–3.69) | 3.07× (3.03–3.11) | 3.53× (3.50–3.57) | 3.71× (3.68–3.75) | 1.45× (1.43–1.46) | 1.68× (1.66–1.69) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.82× (1.79–1.86) | 2.85× (2.81–2.88) | 2.24× (2.20–2.28) | 3.25× (3.18–3.32) | 2.97× (2.93–3.00) | 2.61× (2.57–2.64) | 2.74× (2.71–2.77) | 1.07× (1.05–1.08) | 1.24× (1.22–1.25) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.77–0.78) | 2.84× (2.81–2.87) | 3.90× (3.86–3.94) | 3.26× (3.23–3.29) | 6.93× (6.83–7.03) | 2.45× (2.43–2.46) | 2.48× (2.45–2.50) | 1.09× (1.08–1.11) | 1.58× (1.56–1.59) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.56) | 2.11× (2.09–2.14) | 3.74× (3.69–3.80) | 2.56× (2.53–2.59) | 5.21× (5.13–5.29) | 1.87× (1.84–1.89) | 1.89× (1.87–1.91) | 0.83× (0.82–0.85) | 1.20× (1.19–1.21) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.30× (2.25–2.35) | 3.69× (3.61–3.77) | 2.58× (2.53–2.63) | 5.22× (5.08–5.36) | 1.87× (1.84–1.91) | 1.90× (1.86–1.93) | 0.84× (0.83–0.85) | 1.21× (1.18–1.23) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 2.13× (2.12–2.14) | 4.23× (4.21–4.24) | 4.67× (4.66–4.69) | 5.10× (5.08–5.12) | 5.20× (5.17–5.22) | 5.00× (4.99–5.02) | 4.89× (4.87–4.92) | 1.75× (1.74–1.76) | 1.95× (1.94–1.96) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 1.72× (1.69–1.76) | 3.37× (3.29–3.45) | 3.74× (3.68–3.81) | 4.45× (4.37–4.54) | 4.07× (3.99–4.15) | 3.82× (3.76–3.89) | 3.74× (3.67–3.80) | 1.34× (1.31–1.36) | 1.49× (1.47–1.51) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 1.81× (1.74–1.88) | 2.67× (2.59–2.74) | 2.97× (2.89–3.06) | 3.36× (3.24–3.48) | 3.17× (3.09–3.26) | 2.45× (2.38–2.51) | 2.39× (2.33–2.46) | 0.85× (0.83–0.88) | 0.95× (0.93–0.98) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 28 MB | 0.31× (0.30–0.31) | 0.33× (0.31–0.34) | 0.97× (0.97–0.98) | 0.79× (0.78–0.79) | 11.02× (11.01–11.04) | 0.26× (0.26–0.27) | 0.28× (0.28–0.29) | 0.43× (0.42–0.43) | 0.21× (0.21–0.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.35) | 0.43× (0.38–0.48) | 0.71× (0.69–0.73) | 0.60× (0.59–0.62) | 5.70× (5.58–5.82) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.34–0.39) | 0.55× (0.47–0.64) | 0.64× (0.61–0.68) | 0.57× (0.54–0.60) | 3.78× (3.58–4.00) | 0.09× (0.08–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.85× (4.83–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.95–1.95) | 0.92× (0.92–0.92) | 4.82× (4.82–4.83) | 0.29× (0.28–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.83) | 0.29× (0.28–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.58× (0.58–0.59) | 2.24× (2.23–2.25) | 0.88× (0.87–0.89) | 10.58× (10.52–10.64) | 0.86× (0.86–0.87) | 0.90× (0.90–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.68× (0.65–0.71) | 0.67× (0.64–0.71) | 1.61× (1.55–1.68) | 0.80× (0.77–0.84) | 5.84× (5.59–6.10) | 0.48× (0.45–0.50) | 0.50× (0.47–0.52) | 0.54× (0.51–0.56) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.63–0.75) | 0.75× (0.69–0.82) | 1.22× (1.15–1.29) | 0.76× (0.72–0.80) | 3.59× (3.39–3.81) | 0.28× (0.27–0.30) | 0.30× (0.28–0.31) | 0.32× (0.30–0.34) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.73) | 5.14× (5.13–5.14) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.50) | 0.39× (0.36–0.42) | 0.89× (0.87–0.91) | 0.72× (0.70–0.73) | 3.08× (3.01–3.16) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.63–0.66) | 0.46× (0.45–0.47) | 0.87× (0.86–0.89) | 0.82× (0.81–0.84) | 2.55× (2.51–2.58) | 0.15× (0.15–0.15) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.18× (5.16–5.19) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.46–0.49) | 0.38× (0.36–0.40) | 0.84× (0.81–0.87) | 0.71× (0.68–0.75) | 2.89× (2.79–3.00) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.61) | 0.48× (0.45–0.51) | 0.79× (0.77–0.80) | 0.77× (0.75–0.81) | 2.27× (2.23–2.30) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.28× (0.27–0.29) | 1.28× (1.27–1.28) | 0.91× (0.91–0.92) | 6.40× (6.39–6.42) | 0.42× (0.42–0.42) | 0.44× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.24× (0.23–0.24) | 1.86× (1.86–1.86) | 0.89× (0.89–0.90) | 6.17× (6.16–6.18) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.27× (0.27–0.28) | 0.23× (0.23–0.24) | 1.86× (1.85–1.86) | 0.89× (0.89–0.89) | 6.16× (6.14–6.17) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 1 | 18 MB | 0.51× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.72–0.73) | 7.05× (7.02–7.08) | 0.42× (0.42–0.43) | 0.46× (0.45–0.46) | 0.69× (0.69–0.69) | 0.33× (0.33–0.34) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 2 | 37 MB | 0.46× (0.45–0.47) | 0.40× (0.37–0.44) | 1.03× (1.01–1.06) | 0.70× (0.68–0.72) | 3.43× (3.35–3.51) | 0.21× (0.20–0.21) | 0.22× (0.22–0.23) | 0.34× (0.33–0.35) | 0.16× (0.16–0.17) |
| `text` (2.33 MB → 15.6 MB, 6.7×) | 4 | 59 MB | 0.48× (0.47–0.49) | 0.43× (0.40–0.45) | 0.87× (0.85–0.88) | 0.71× (0.69–0.73) | 2.23× (2.19–2.27) | 0.13× (0.13–0.13) | 0.14× (0.14–0.14) | 0.21× (0.21–0.22) | 0.10× (0.10–0.10) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 563 | 1.78 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,002 | 1.93 | 1.08× (1.07–1.09) | 84% | 1.02× (1.01–1.03) | 1.03× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,227 | 3.04 | 1.70× (1.67–1.73) | 53% | 1.20× (1.19–1.21) | 1.64× (1.62–1.66) |

**Best:** mibz2 at 4 threads (1,227 MB/s); lbzip2 at 4 threads (246 MB/s); pbz2 at 4 threads (364 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.04, lbzip2 1t 0.07, lbzip2 2t 0.24, lbzip2 4t 0.39, pbz2 1t 0.00, pbz2 2t 0.42, pbz2 4t 0.49. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 12%, lbzip2 2t 2%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.50 | 0.01 | 0.07 | 0.171 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3694 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 50.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.6% |
| MTF + RLE2 | 1.58 | 19.0% |
| T-vector build | 1.49 | 18.0% |
| walk (the one each build uses) | 4.08 | 49.1% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.19 | 2.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.32 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.390 | 1.066 | (in its total) | 2.73× (2.71–2.75) |  |
| walk | 1.049 | 2.062 | (in its total) | 1.97× (1.96–1.98) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.038 | 0.041 | (in its total) | 1.09× (1.07–1.11) |  |
| inverse BWT, total | 1.478 | 3.171 | 1.886 | 2.15× (2.14–2.16) | 1.28× (1.27–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 54m16s ± 6m39s |
| 4 threads | 25m26s ± 3m41s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m13s ± 2m35s |
| the scanner alone (its serial part) | 6m50s ± 30.2s |
| the workers alone, over 4 | 18m13s ± 2m35s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.39 ns a byte of output at 4 threads (CPU, summed over them), 1.55 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,329,152 | 15,626,248 | \`576b4083e7e8c3a4…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3694.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

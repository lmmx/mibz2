# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3237/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`96fcdf6`](<https://github.com/lmmx/mibz2/commit/96fcdf695133ea1727478b6c4a9e182375b529bb>) (2026-12-13).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49129326272>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.358 s | 586 | 6.7 | 3.75× (3.73–3.77) | 8.65× (8.58–8.72) | 9.16× (9.11–9.21) | 10.13× (10.06–10.20) | 9.22× (9.15–9.28) | 9.62× (9.54–9.70) | 9.34× (9.27–9.42) | 2.96× (2.94–2.98) | 2.63× (2.62–2.64) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.213 s | 985 | 7.8 | 3.43× (3.34–3.53) | 7.46× (7.32–7.60) | 8.95× (8.78–9.13) | 8.94× (8.80–9.09) | 8.12× (7.99–8.25) | 16.06× (15.78–16.35) | 15.60× (15.32–15.88) | 4.94× (4.85–5.02) | 4.39× (4.32–4.47) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.176 s | 1,194 | 12.5 | 3.55× (3.50–3.60) | 6.54× (6.43–6.66) | 7.70× (7.64–7.76) | 7.59× (7.52–7.67) | 7.43× (7.36–7.49) | 19.58× (19.38–19.79) | 19.02× (18.81–19.22) | 6.02× (5.97–6.07) | 5.36× (5.31–5.40) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,418 | 3.1 | 0.73× (0.71–0.74) | 3.62× (3.58–3.67) | 5.17× (5.10–5.23) | 4.27× (4.21–4.33) | 7.24× (7.12–7.36) | 3.23× (3.20–3.27) | 3.28× (3.23–3.33) | 1.29× (1.25–1.32) | 1.47× (1.45–1.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,220 | 3.6 | 0.55× (0.54–0.55) | 3.10× (3.07–3.13) | 6.27× (6.21–6.32) | 3.68× (3.64–3.72) | 6.19× (6.15–6.24) | 2.77× (2.74–2.80) | 2.81× (2.78–2.83) | 1.10× (1.08–1.12) | 1.25× (1.24–1.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,190 | 3.6 | 0.54× (0.53–0.55) | 3.05× (3.01–3.09) | 5.97× (5.77–6.19) | 3.63× (3.59–3.68) | 6.09× (6.03–6.15) | 2.72× (2.69–2.75) | 2.76× (2.71–2.80) | 1.08× (1.05–1.11) | 1.23× (1.22–1.25) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 693 | 6.0 | 2.83× (2.78–2.88) | 3.62× (3.55–3.69) | 4.35× (4.23–4.48) | 4.64× (4.55–4.74) | 5.11× (5.01–5.22) | 3.43× (3.37–3.51) | 3.15× (3.08–3.21) | 2.18× (2.12–2.25) | 2.24× (2.11–2.38) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,032 | 7.4 | 2.34× (2.25–2.44) | 3.34× (3.09–3.61) | 4.46× (4.04–4.94) | 3.93× (3.73–4.14) | 5.23× (5.02–5.44) | 5.02× (4.83–5.23) | 4.60× (4.42–4.79) | 3.19× (3.06–3.33) | 3.27× (3.07–3.48) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,054 | 13.1 | 2.07× (1.97–2.17) | 2.24× (2.15–2.33) | 3.13× (2.90–3.38) | 2.70× (2.50–2.91) | 4.43× (4.27–4.59) | 5.15× (4.96–5.35) | 4.72× (4.53–4.91) | 3.27× (3.15–3.40) | 3.35× (3.14–3.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.102 s | 78 | 50.8 | 1.51× (1.51–1.52) | 3.34× (3.29–3.38) | 3.04× (3.00–3.08) | 3.11× (3.09–3.12) | 3.44× (3.42–3.46) | 3.79× (3.77–3.81) | 3.93× (3.91–3.95) | 1.37× (1.37–1.38) | 1.38× (1.38–1.39) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.059 s | 136 | 54.4 | 1.50× (1.47–1.53) | 3.68× (3.09–4.39) | 3.32× (3.08–3.58) | 3.96× (3.92–4.01) | 3.69× (3.63–3.75) | 6.57× (6.45–6.68) | 6.81× (6.69–6.93) | 2.38× (2.34–2.42) | 2.40× (2.36–2.44) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 168 | 73.0 | 1.59× (1.51–1.67) | 3.16× (3.04–3.28) | 2.98× (2.86–3.10) | 3.68× (3.53–3.83) | 3.71× (3.56–3.86) | 7.96× (7.65–8.28) | 8.25× (7.93–8.58) | 2.89× (2.77–3.00) | 2.91× (2.79–3.02) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 83 | 47.5 | 1.54× (1.54–1.54) | 3.69× (3.67–3.72) | 3.10× (3.08–3.12) | 3.27× (3.25–3.28) | 3.66× (3.64–3.67) | 4.43× (4.41–4.45) | 4.75× (4.73–4.78) | 1.59× (1.58–1.59) | 1.67× (1.66–1.68) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 145 | 51.4 | 1.48× (1.45–1.51) | 3.53× (3.47–3.59) | 3.18× (3.11–3.26) | 4.33× (4.25–4.41) | 3.76× (3.68–3.84) | 7.75× (7.59–7.91) | 8.31× (8.14–8.48) | 2.78× (2.72–2.83) | 2.92× (2.86–2.99) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 178 | 72.0 | 1.64× (1.57–1.71) | 3.38× (3.24–3.53) | 3.06× (2.95–3.18) | 4.17× (3.99–4.35) | 3.66× (3.55–3.77) | 9.36× (9.06–9.68) | 10.04× (9.72–10.37) | 3.35× (3.24–3.47) | 3.53× (3.42–3.65) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,136 | 4.1 | 0.82× (0.79–0.85) | 3.50× (3.47–3.54) | 4.86× (4.81–4.91) | 3.88× (3.80–3.95) | 8.36× (8.27–8.45) | 2.96× (2.92–2.99) | 3.01× (2.97–3.06) | 1.24× (1.19–1.29) | 1.20× (1.18–1.22) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 889 | 5.2 | 0.53× (0.52–0.54) | 2.74× (2.68–2.81) | 5.49× (5.36–5.62) | 3.07× (3.02–3.12) | 6.58× (6.43–6.73) | 2.31× (2.26–2.36) | 2.35× (2.32–2.39) | 0.97× (0.94–1.00) | 0.94× (0.91–0.96) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 877 | 5.2 | 0.52× (0.51–0.53) | 2.70× (2.64–2.76) | 5.30× (5.07–5.53) | 3.04× (2.97–3.11) | 6.48× (6.31–6.67) | 2.27× (2.22–2.32) | 2.31× (2.27–2.35) | 0.95× (0.92–0.98) | 0.92× (0.90–0.94) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 306 | 13.2 | 2.31× (2.29–2.32) | 4.88× (4.84–4.92) | 5.50× (5.43–5.57) | 5.60× (5.56–5.64) | 5.69× (5.64–5.74) | 5.86× (5.82–5.91) | 5.73× (5.69–5.78) | 1.86× (1.84–1.87) | 1.76× (1.75–1.77) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 443 | 17.1 | 1.77× (1.63–1.92) | 3.86× (3.51–4.26) | 4.87× (4.46–5.32) | 4.95× (4.55–5.37) | 4.93× (4.58–5.32) | 8.29× (7.66–8.96) | 8.10× (7.51–8.74) | 2.62× (2.43–2.83) | 2.49× (2.30–2.69) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 514 | 26.6 | 1.85× (1.78–1.92) | 3.33× (3.28–3.39) | 4.41× (4.29–4.53) | 4.62× (4.47–4.77) | 4.72× (4.62–4.83) | 9.91× (9.65–10.18) | 9.69× (9.44–9.95) | 3.14× (3.06–3.21) | 2.98× (2.90–3.05) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.74× (3.71–3.76) | 8.60× (8.53–8.67) | 9.11× (9.06–9.16) | 10.08× (10.01–10.15) | 9.17× (9.11–9.24) | 9.58× (9.50–9.66) | 9.30× (9.22–9.38) | 2.95× (2.93–2.97) | 2.60× (2.59–2.62) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.26× (3.24–3.27) | 7.55× (7.46–7.65) | 8.30× (8.26–8.34) | 9.08× (9.04–9.11) | 7.89× (7.86–7.92) | 8.19× (8.14–8.25) | 7.96× (7.90–8.01) | 2.52× (2.51–2.53) | 2.23× (2.22–2.24) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.24× (3.20–3.29) | 6.65× (6.58–6.72) | 7.12× (7.09–7.15) | 7.80× (7.76–7.84) | 6.97× (6.94–7.01) | 5.12× (5.08–5.16) | 4.97× (4.93–5.01) | 1.57× (1.57–1.58) | 1.39× (1.38–1.40) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.76× (0.74–0.77) | 3.26× (3.22–3.30) | 4.37× (4.33–4.41) | 3.93× (3.88–3.98) | 6.59× (6.48–6.69) | 3.00× (2.96–3.03) | 3.04× (2.99–3.08) | 1.26× (1.23–1.29) | 0.93× (0.91–0.94) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.58–0.59) | 2.78× (2.76–2.80) | 5.30× (5.25–5.36) | 3.33× (3.31–3.35) | 5.54× (5.50–5.57) | 2.51× (2.49–2.54) | 2.55× (2.53–2.57) | 1.05× (1.03–1.08) | 0.78× (0.77–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.11× (3.07–3.15) | 5.26× (5.17–5.36) | 3.37× (3.32–3.41) | 5.55× (5.50–5.61) | 2.53× (2.50–2.56) | 2.57× (2.52–2.61) | 1.06× (1.04–1.09) | 0.78× (0.77–0.79) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.72× (2.67–2.78) | 3.31× (3.24–3.39) | 3.90× (3.81–3.99) | 4.44× (4.34–4.54) | 4.88× (4.77–5.00) | 3.30× (3.22–3.38) | 3.03× (2.96–3.10) | 2.12× (2.05–2.19) | 2.09× (2.02–2.16) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.31–2.42) | 2.86× (2.76–2.97) | 3.41× (3.31–3.51) | 3.62× (3.53–3.71) | 3.96× (3.88–4.05) | 2.61× (2.54–2.67) | 2.39× (2.33–2.46) | 1.67× (1.62–1.73) | 1.65× (1.61–1.70) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.02–2.24) | 1.97× (1.90–2.04) | 2.43× (2.34–2.52) | 2.36× (2.28–2.45) | 2.50× (2.40–2.60) | 1.50× (1.45–1.56) | 1.38× (1.33–1.43) | 0.96× (0.92–1.01) | 0.95× (0.92–0.99) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.50–1.51) | 3.23× (3.22–3.25) | 2.94× (2.93–2.96) | 3.07× (3.06–3.09) | 3.40× (3.38–3.41) | 3.74× (3.72–3.76) | 3.88× (3.86–3.90) | 1.37× (1.36–1.37) | 1.35× (1.34–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.45–1.46) | 3.19× (3.16–3.22) | 2.90× (2.88–2.92) | 3.67× (3.65–3.69) | 3.24× (3.23–3.25) | 3.49× (3.46–3.51) | 3.61× (3.59–3.63) | 1.27× (1.27–1.28) | 1.26× (1.25–1.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.73× (1.66–1.79) | 3.26× (3.17–3.36) | 2.77× (2.71–2.83) | 3.63× (3.56–3.71) | 3.26× (3.20–3.32) | 2.59× (2.54–2.63) | 2.68× (2.64–2.73) | 0.95× (0.93–0.96) | 0.93× (0.92–0.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.53× (1.53–1.54) | 3.59× (3.57–3.61) | 3.05× (3.03–3.06) | 3.24× (3.22–3.25) | 3.62× (3.61–3.64) | 4.38× (4.36–4.41) | 4.70× (4.68–4.73) | 1.58× (1.57–1.59) | 1.59× (1.58–1.59) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.46–1.49) | 3.46× (3.43–3.49) | 2.95× (2.93–2.98) | 4.01× (3.97–4.04) | 3.40× (3.37–3.43) | 4.05× (4.01–4.09) | 4.34× (4.30–4.38) | 1.46× (1.45–1.47) | 1.46× (1.45–1.48) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.78× (1.72–1.83) | 3.54× (3.47–3.62) | 2.70× (2.63–2.76) | 3.81× (3.67–3.96) | 3.27× (3.21–3.34) | 2.89× (2.83–2.96) | 3.10× (3.03–3.17) | 1.04× (1.02–1.07) | 1.05× (1.02–1.07) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.82–0.88) | 2.94× (2.90–2.97) | 4.10× (4.03–4.17) | 3.45× (3.40–3.49) | 7.26× (7.15–7.37) | 2.67× (2.64–2.70) | 2.71× (2.68–2.74) | 1.20× (1.17–1.24) | 0.91× (0.90–0.92) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.58–0.59) | 2.25× (2.20–2.30) | 4.32× (4.26–4.38) | 2.74× (2.69–2.79) | 5.68× (5.54–5.82) | 2.06× (2.02–2.11) | 2.09× (2.06–2.13) | 0.93× (0.91–0.95) | 0.70× (0.69–0.72) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.56× (2.47–2.65) | 4.26× (4.20–4.32) | 2.79× (2.72–2.86) | 5.74× (5.57–5.92) | 2.09× (2.04–2.14) | 2.12× (2.07–2.16) | 0.94× (0.92–0.96) | 0.71× (0.69–0.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.27× (2.26–2.28) | 4.66× (4.63–4.70) | 5.31× (5.27–5.35) | 5.46× (5.43–5.50) | 5.55× (5.50–5.60) | 5.72× (5.67–5.77) | 5.59× (5.55–5.64) | 1.83× (1.82–1.85) | 1.71× (1.69–1.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.84× (1.81–1.87) | 3.77× (3.68–3.86) | 4.49× (4.41–4.56) | 4.74× (4.66–4.83) | 4.39× (4.32–4.47) | 4.44× (4.36–4.53) | 4.35× (4.27–4.43) | 1.42× (1.40–1.45) | 1.33× (1.30–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.86× (1.79–1.93) | 3.27× (3.22–3.33) | 3.64× (3.57–3.72) | 3.95× (3.83–4.07) | 3.66× (3.58–3.73) | 2.82× (2.75–2.88) | 2.76× (2.69–2.82) | 0.90× (0.88–0.92) | 0.84× (0.82–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.30× (0.28–0.31) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.43× (11.41–11.45) | 0.28× (0.27–0.28) | 0.29× (0.29–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.35× (0.34–0.38) | 0.49× (0.42–0.56) | 0.73× (0.68–0.77) | 0.62× (0.58–0.66) | 5.83× (5.49–6.20) | 0.14× (0.13–0.15) | 0.15× (0.14–0.16) | 0.23× (0.21–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 89 MB | 0.36× (0.34–0.38) | 0.53× (0.45–0.63) | 0.63× (0.59–0.67) | 0.56× (0.52–0.60) | 3.71× (3.48–3.95) | 0.09× (0.08–0.09) | 0.09× (0.09–0.10) | 0.14× (0.13–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.92× (0.92–0.93) | 0.92× (0.92–0.92) | 4.85× (4.84–4.87) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.94× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.70) | 0.55× (0.52–0.57) | 2.24× (2.23–2.26) | 0.88× (0.88–0.89) | 10.57× (10.49–10.64) | 0.87× (0.86–0.88) | 0.90× (0.90–0.91) | 0.98× (0.97–1.00) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.72× (0.62–0.84) | 1.71× (1.69–1.74) | 0.86× (0.85–0.87) | 6.21× (6.13–6.28) | 0.51× (0.50–0.52) | 0.53× (0.52–0.54) | 0.58× (0.56–0.59) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.67× (0.64–0.70) | 0.71× (0.64–0.78) | 1.21× (1.16–1.26) | 0.74× (0.72–0.77) | 3.59× (3.45–3.73) | 0.28× (0.27–0.29) | 0.29× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.73–0.74) | 5.13× (5.12–5.15) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 38 MB | 0.51× (0.50–0.52) | 0.39× (0.36–0.43) | 0.91× (0.88–0.94) | 0.70× (0.67–0.72) | 3.13× (3.04–3.21) | 0.20× (0.19–0.20) | 0.21× (0.20–0.22) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.63× (0.61–0.65) | 0.46× (0.44–0.47) | 0.86× (0.84–0.88) | 0.81× (0.79–0.83) | 2.51× (2.45–2.56) | 0.15× (0.15–0.16) | 0.16× (0.15–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.83–0.83) | 5.18× (5.17–5.20) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.51× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 44 MB | 0.46× (0.44–0.47) | 0.36× (0.33–0.38) | 0.81× (0.78–0.85) | 0.66× (0.63–0.70) | 2.79× (2.69–2.90) | 0.17× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.61) | 0.48× (0.46–0.51) | 0.79× (0.78–0.80) | 0.81× (0.79–0.84) | 2.28× (2.24–2.32) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.25× (0.23–0.27) | 1.28× (1.28–1.28) | 0.93× (0.92–0.94) | 6.40× (6.39–6.41) | 0.42× (0.42–0.42) | 0.44× (0.43–0.45) | 1.10× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.14× (6.12–6.16) | 0.40× (0.40–0.41) | 0.42× (0.41–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.42× (0.41–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.52× (1.52–1.53) | 0.74× (0.73–0.74) | 7.03× (7.01–7.06) | 0.43× (0.43–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.50) | 0.40× (0.36–0.45) | 1.10× (1.05–1.15) | 0.74× (0.71–0.76) | 3.62× (3.51–3.74) | 0.22× (0.21–0.23) | 0.24× (0.23–0.25) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.50× (0.48–0.53) | 0.50× (0.47–0.52) | 0.90× (0.87–0.94) | 0.75× (0.72–0.79) | 2.33× (2.25–2.42) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 586 | 1.72 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 985 | 2.01 | 1.17× (1.16–1.18) | 83% | 1.03× (1.02–1.04) | 1.02× (1.02–1.02) |
| 4: all 4 CPUs, sharing SMT siblings | 1,194 | 3.21 | 1.87× (1.86–1.88) | 51% | 1.45× (1.44–1.46) | 1.63× (1.61–1.64) |

**Best:** mibz2 at 4 threads (1,194 MB/s); lbzip2 at 4 threads (183 MB/s); pbz2 at 4 threads (336 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.74, mibz2 4t 0.94, lbzip2 1t 0.04, lbzip2 2t 0.21, lbzip2 4t 0.32, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.45. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.53 | 0.02 | 0.08 | 0.176 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3900 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.2s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.2% |
| MTF + RLE2 | 1.68 | 16.2% |
| T-vector build | 1.55 | 15.0% |
| walk (the one each build uses) | 6.05 | 58.4% |
| of which: segment assembly | 0.31 | 3.0% |
| RLE1 | 0.19 | 1.8% |
| CRC | 0.14 | 1.3% |
| **total** | 10.36 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.371 | 0.926 | (in its total) | 2.50× (2.49–2.50) |  |
| walk | 1.456 | 2.778 | (in its total) | 1.91× (1.90–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.073 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.906 | 3.778 | 1.976 | 1.98× (1.98–1.98) | 1.04× (1.03–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 52m07s ± 6m24s |
| 4 threads | 25m36s ± 3m36s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m06s ± 2m42s |
| the scanner alone (its serial part) | 6m33s ± 32.9s |
| the workers alone, over 4 | 19m06s ± 2m42s |

At 4 threads the workers bound it. Per byte: the scanner 3.8 ns a byte of bz2, the workers 2.50 ns a byte of output at 4 threads (CPU, summed over them), 1.49 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3899.6 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

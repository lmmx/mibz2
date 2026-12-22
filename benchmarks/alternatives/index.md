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

The latest record: [`b100254`](<https://github.com/lmmx/mibz2/commit/b100254e9106882bf97cbf8bf9a04c80b5f77da8>) (2026-12-22).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50964577878>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.313 s | 670 | 1.2 | 5.09× (4.92–5.26) | 11.36× (11.05–11.69) | 12.19× (11.81–12.58) | 13.73× (13.30–14.17) | 12.23× (11.87–12.59) | 13.15× (12.74–13.57) | 12.61× (12.20–13.03) | 3.84× (3.73–3.95) | 3.57× (3.47–3.67) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.266 s | 788 | 1.9 | 3.55× (3.49–3.62) | 7.38× (7.11–7.66) | 9.00× (8.76–9.25) | 8.98× (8.70–9.26) | 7.87× (7.67–8.09) | 15.72× (15.23–16.22) | 15.08× (14.60–15.57) | 4.59× (4.46–4.73) | 4.26× (4.14–4.40) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.136 s | 1,546 | 1.7 | 6.10× (5.99–6.21) | 10.88× (10.44–11.33) | 12.36× (11.96–12.77) | 12.38× (11.94–12.84) | 11.92× (11.53–12.32) | 30.54× (29.81–31.28) | 29.29× (28.54–30.07) | 8.92× (8.70–9.15) | 8.29× (8.06–8.52) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,044 | 0.8 | 0.63× (0.62–0.64) | 3.71× (3.63–3.79) | 4.70× (4.60–4.79) | 4.11× (4.02–4.19) | 6.83× (6.70–6.97) | 3.08× (3.02–3.14) | 3.07× (3.01–3.13) | 1.33× (1.30–1.36) | 1.12× (1.02–1.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.023 s | 885 | 1.0 | 0.51× (0.50–0.53) | 2.71× (2.63–2.80) | 5.42× (5.22–5.64) | 3.51× (3.40–3.61) | 5.76× (5.60–5.91) | 2.62× (2.54–2.69) | 2.60× (2.53–2.68) | 1.13× (1.09–1.17) | 0.95× (0.87–1.04) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 875 | 1.0 | 0.48× (0.40–0.56) | 2.54× (2.13–3.03) | 4.97× (4.19–5.89) | 3.25× (2.74–3.86) | 5.33× (4.53–6.28) | 2.40× (2.03–2.85) | 2.39× (2.02–2.83) | 1.04× (0.88–1.22) | 0.87× (0.71–1.07) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.035 s | 557 | 1.5 | 3.05× (3.02–3.09) | 3.75× (3.70–3.80) | 4.29× (4.23–4.34) | 4.86× (4.81–4.92) | 5.23× (5.17–5.28) | 4.05× (3.93–4.18) | 3.22× (3.18–3.25) | 2.37× (2.31–2.43) | 2.30× (2.28–2.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 805 | 1.9 | 2.35× (2.11–2.63) | 2.90× (2.58–3.25) | 4.10× (3.66–4.59) | 3.84× (3.44–4.28) | 5.12× (4.61–5.70) | 5.60× (5.03–6.24) | 4.45× (4.00–4.95) | 3.28× (2.91–3.69) | 3.19× (2.86–3.54) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 803 | 3.6 | 2.21× (2.13–2.30) | 2.12× (2.04–2.21) | 3.17× (2.96–3.40) | 2.68× (2.51–2.86) | 4.43× (4.22–4.65) | 5.82× (5.61–6.04) | 4.62× (4.52–4.73) | 3.40× (3.30–3.51) | 3.31× (3.23–3.39) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.131 s | 61 | 13.3 | 1.48× (1.37–1.59) | 2.94× (2.70–3.19) | 2.63× (2.42–2.87) | 2.69× (2.48–2.91) | 2.93× (2.70–3.17) | 3.39× (3.15–3.66) | 3.48× (3.22–3.76) | 1.51× (1.40–1.63) | 1.54× (1.43–1.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.075 s | 107 | 14.2 | 1.58× (1.53–1.62) | 3.15× (3.02–3.28) | 2.93× (2.86–3.00) | 3.80× (3.68–3.93) | 3.44× (3.36–3.52) | 6.24× (6.15–6.33) | 6.39× (6.34–6.45) | 2.78× (2.74–2.83) | 2.83× (2.78–2.87) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.062 s | 129 | 19.1 | 1.67× (1.57–1.77) | 2.92× (2.75–3.10) | 2.90× (2.71–3.11) | 3.49× (3.26–3.74) | 3.47× (3.30–3.66) | 7.39× (6.96–7.85) | 7.58× (7.12–8.06) | 3.30× (3.10–3.50) | 3.35× (3.15–3.57) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.148 s | 65 | 12.5 | 1.56× (1.52–1.61) | 3.39× (3.30–3.49) | 2.83× (2.75–2.92) | 2.90× (2.83–2.97) | 3.22× (3.13–3.31) | 4.19× (4.06–4.31) | 4.47× (4.34–4.61) | 1.76× (1.71–1.82) | 1.81× (1.75–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.083 s | 115 | 13.4 | 1.54× (1.48–1.60) | 3.35× (3.21–3.48) | 3.02× (2.84–3.21) | 4.09× (3.94–4.25) | 3.49× (3.35–3.63) | 7.45× (7.14–7.78) | 7.96× (7.67–8.26) | 3.14× (3.01–3.26) | 3.22× (3.08–3.36) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.069 s | 139 | 18.5 | 1.75× (1.71–1.79) | 3.29× (3.18–3.41) | 3.03× (2.92–3.14) | 3.99× (3.83–4.16) | 3.61× (3.46–3.76) | 9.14× (8.92–9.36) | 9.76× (9.54–9.99) | 3.85× (3.76–3.93) | 3.95× (3.85–4.05) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 833 | 1.1 | 0.73× (0.72–0.74) | 3.45× (3.40–3.50) | 5.06× (4.99–5.13) | 3.80× (3.74–3.85) | 7.98× (7.72–8.24) | 2.86× (2.82–2.89) | 2.86× (2.82–2.89) | 1.25× (1.23–1.27) | 1.74× (1.71–1.76) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 660 | 1.4 | 0.51× (0.50–0.51) | 2.71× (2.67–2.76) | 4.97× (4.56–5.43) | 3.01× (2.97–3.05) | 6.37× (6.16–6.58) | 2.24× (2.21–2.28) | 2.24× (2.21–2.28) | 0.98× (0.96–1.00) | 1.36× (1.34–1.38) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.016 s | 637 | 1.4 | 0.47× (0.41–0.53) | 2.47× (2.17–2.82) | 4.30× (3.76–4.92) | 2.73× (2.40–3.11) | 5.64× (4.94–6.45) | 2.04× (1.80–2.32) | 2.04× (1.79–2.32) | 0.90× (0.79–1.02) | 1.24× (1.09–1.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.065 s | 245 | 3.3 | 2.35× (2.30–2.39) | 4.66× (4.57–4.74) | 5.43× (5.34–5.52) | 5.58× (5.50–5.66) | 5.52× (5.44–5.61) | 5.74× (5.65–5.83) | 5.71× (5.63–5.78) | 1.95× (1.86–2.03) | 1.87× (1.86–1.89) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 350 | 4.3 | 1.92× (1.81–2.03) | 3.79× (3.58–4.01) | 4.93× (4.74–5.13) | 5.14× (4.96–5.33) | 4.98× (4.82–5.14) | 8.19× (7.95–8.45) | 8.14× (7.91–8.38) | 2.78× (2.63–2.93) | 2.67× (2.60–2.75) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 395 | 7.0 | 1.89× (1.86–1.93) | 3.29× (3.17–3.42) | 4.37× (4.19–4.56) | 4.69× (4.42–4.98) | 4.77× (4.60–4.96) | 9.30× (9.14–9.47) | 9.25× (9.09–9.40) | 3.15× (3.00–3.31) | 3.04× (2.98–3.09) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.06× (4.90–5.23) | 11.28× (10.97–11.60) | 12.11× (11.74–12.49) | 13.66× (13.23–14.10) | 12.16× (11.82–12.52) | 13.08× (12.67–13.49) | 12.54× (12.14–12.96) | 3.83× (3.72–3.93) | 3.53× (3.43–3.64) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.37× (3.33–3.40) | 7.47× (7.38–7.57) | 8.33× (8.23–8.43) | 9.20× (9.06–9.33) | 7.73× (7.64–7.81) | 8.12× (8.03–8.22) | 7.79× (7.71–7.87) | 2.38× (2.35–2.40) | 2.19× (2.17–2.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.60× (6.42–6.78) | 12.80× (12.43–13.19) | 13.28× (12.80–13.77) | 14.60× (14.15–15.06) | 12.77× (12.34–13.22) | 9.20× (8.84–9.57) | 8.82× (8.51–9.14) | 2.69× (2.61–2.78) | 2.49× (2.41–2.56) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.66× (0.65–0.67) | 3.11× (3.05–3.17) | 4.30× (4.23–4.37) | 3.85× (3.78–3.92) | 6.35× (6.24–6.47) | 2.91× (2.86–2.96) | 2.90× (2.85–2.95) | 1.30× (1.27–1.34) | 1.00× (0.97–1.04) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.55× (0.53–0.56) | 2.61× (2.54–2.69) | 4.83× (4.70–4.97) | 3.25× (3.16–3.34) | 5.27× (5.14–5.40) | 2.43× (2.37–2.50) | 2.42× (2.35–2.48) | 1.09× (1.05–1.13) | 0.84× (0.81–0.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.50× (0.42–0.59) | 2.85× (2.41–3.36) | 4.48× (3.81–5.28) | 3.07× (2.60–3.62) | 4.95× (4.24–5.79) | 2.27× (1.93–2.67) | 2.26× (1.92–2.66) | 1.02× (0.87–1.19) | 0.78× (0.66–0.93) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.96× (2.93–2.99) | 3.39× (3.36–3.42) | 4.03× (3.99–4.07) | 4.68× (4.63–4.72) | 5.03× (4.98–5.08) | 3.91× (3.79–4.02) | 3.11× (3.08–3.15) | 2.30× (2.25–2.36) | 2.11× (2.09–2.13) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.43× (2.25–2.63) | 2.79× (2.56–3.05) | 3.30× (3.06–3.57) | 3.61× (3.34–3.92) | 3.94× (3.64–4.26) | 2.95× (2.71–3.21) | 2.35× (2.17–2.54) | 1.74× (1.59–1.90) | 1.59× (1.47–1.72) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.27× (2.24–2.31) | 1.90× (1.82–1.99) | 2.36× (2.22–2.50) | 2.26× (2.20–2.32) | 2.38× (2.31–2.45) | 1.63× (1.58–1.69) | 1.30× (1.27–1.33) | 0.96× (0.94–0.98) | 0.88× (0.86–0.90) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.36–1.58) | 2.88× (2.65–3.14) | 2.57× (2.37–2.80) | 2.66× (2.45–2.89) | 2.90× (2.67–3.15) | 3.36× (3.11–3.63) | 3.44× (3.18–3.73) | 1.50× (1.39–1.62) | 1.49× (1.37–1.61) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.51× (1.50–1.52) | 3.00× (2.93–3.07) | 2.63× (2.57–2.70) | 3.48× (3.41–3.56) | 2.97× (2.89–3.05) | 3.29× (3.23–3.34) | 3.37× (3.33–3.41) | 1.47× (1.44–1.50) | 1.46× (1.43–1.48) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.81× (1.71–1.92) | 3.15× (2.98–3.32) | 2.64× (2.49–2.80) | 3.41× (3.20–3.64) | 3.03× (2.93–3.14) | 2.39× (2.26–2.53) | 2.45× (2.31–2.59) | 1.07× (1.01–1.13) | 1.06× (1.00–1.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.51–1.60) | 3.34× (3.25–3.42) | 2.78× (2.70–2.87) | 2.88× (2.81–2.95) | 3.19× (3.11–3.28) | 4.15× (4.03–4.27) | 4.43× (4.30–4.57) | 1.75× (1.70–1.81) | 1.76× (1.71–1.82) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.45–1.57) | 3.30× (3.19–3.41) | 2.76× (2.61–2.91) | 3.75× (3.62–3.88) | 3.09× (2.98–3.21) | 3.85× (3.70–4.02) | 4.12× (3.98–4.26) | 1.63× (1.57–1.69) | 1.64× (1.58–1.70) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.86× (1.81–1.91) | 3.52× (3.45–3.59) | 2.72× (2.66–2.78) | 3.67× (3.58–3.75) | 3.18× (3.12–3.23) | 2.83× (2.78–2.88) | 3.03× (2.98–3.07) | 1.20× (1.18–1.21) | 1.20× (1.18–1.22) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.76× (0.75–0.78) | 2.78× (2.75–2.81) | 3.99× (3.94–4.03) | 3.45× (3.41–3.49) | 7.12× (6.89–7.35) | 2.63× (2.60–2.66) | 2.63× (2.60–2.65) | 1.23× (1.21–1.24) | 0.96× (0.95–0.96) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.55–0.56) | 2.16× (2.12–2.20) | 4.18× (3.87–4.50) | 2.75× (2.71–2.79) | 5.61× (5.40–5.82) | 2.02× (1.99–2.06) | 2.02× (1.99–2.06) | 0.94× (0.92–0.96) | 0.74× (0.73–0.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.50× (0.44–0.57) | 2.30× (2.02–2.62) | 3.73× (3.26–4.27) | 2.56× (2.24–2.91) | 5.08× (4.45–5.81) | 1.89× (1.66–2.14) | 1.89× (1.66–2.15) | 0.88× (0.77–1.00) | 0.69× (0.60–0.78) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.31× (2.27–2.36) | 4.50× (4.44–4.57) | 5.24× (5.15–5.33) | 5.46× (5.39–5.54) | 5.41× (5.32–5.50) | 5.62× (5.53–5.71) | 5.58× (5.52–5.65) | 1.92× (1.84–2.01) | 1.73× (1.72–1.75) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.92× (1.82–2.02) | 3.71× (3.63–3.80) | 4.45× (4.33–4.57) | 4.88× (4.79–4.98) | 4.31× (4.25–4.38) | 4.32× (4.24–4.39) | 4.29× (4.24–4.34) | 1.48× (1.41–1.55) | 1.33× (1.31–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.00× (1.94–2.07) | 3.37× (3.28–3.47) | 3.91× (3.81–4.00) | 4.10× (4.00–4.20) | 3.75× (3.62–3.89) | 2.71× (2.66–2.76) | 2.69× (2.64–2.75) | 0.93× (0.88–0.97) | 0.84× (0.82–0.85) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.55) | 0.45× (0.44–0.45) | 1.68× (1.67–1.69) | 1.36× (1.36–1.37) | 19.04× (18.93–19.14) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.37) | 0.41× (0.37–0.46) | 0.74× (0.72–0.76) | 0.62× (0.60–0.64) | 5.85× (5.69–6.01) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.84–0.85) | 1.19× (1.07–1.33) | 1.49× (1.46–1.51) | 1.32× (1.29–1.35) | 8.77× (8.69–8.84) | 0.21× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.18× (0.17–0.19) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.75–4.79) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.53× (0.50–0.55) | 2.16× (2.15–2.18) | 0.86× (0.86–0.87) | 10.23× (10.16–10.30) | 0.85× (0.85–0.86) | 0.89× (0.88–0.90) | 0.95× (0.95–0.96) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.69–0.72) | 0.70× (0.63–0.76) | 1.66× (1.62–1.71) | 0.84× (0.81–0.87) | 6.03× (5.87–6.20) | 0.50× (0.49–0.52) | 0.52× (0.51–0.54) | 0.56× (0.55–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.68–0.72) | 0.74× (0.70–0.78) | 1.23× (1.20–1.26) | 0.76× (0.73–0.79) | 3.68× (3.58–3.78) | 0.30× (0.29–0.30) | 0.31× (0.30–0.32) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.76× (0.76–0.76) | 5.30× (5.29–5.32) | 0.34× (0.33–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.54× (0.54–0.55) | 0.43× (0.39–0.47) | 0.98× (0.97–0.99) | 0.79× (0.76–0.81) | 3.41× (3.38–3.44) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 45 MB | 0.70× (0.69–0.72) | 0.49× (0.48–0.50) | 0.95× (0.92–0.97) | 0.89× (0.87–0.92) | 2.76× (2.69–2.82) | 0.17× (0.16–0.17) | 0.18× (0.18–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 22 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.86–0.86) | 5.35× (5.34–5.37) | 0.34× (0.34–0.35) | 0.36× (0.35–0.37) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.39× (0.36–0.43) | 0.92× (0.91–0.93) | 0.75× (0.73–0.77) | 3.15× (3.11–3.18) | 0.20× (0.20–0.20) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.64× (0.63–0.65) | 0.50× (0.47–0.52) | 0.86× (0.85–0.87) | 0.89× (0.87–0.92) | 2.49× (2.46–2.52) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.24× (0.23–0.24) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.33× (6.31–6.35) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.09) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.89–0.90) | 6.09× (6.07–6.11) | 0.41× (0.41–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.88× (0.88–0.89) | 6.05× (6.03–6.07) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.51× (1.51–1.51) | 0.74× (0.73–0.74) | 7.00× (6.99–7.02) | 0.44× (0.43–0.45) | 0.47× (0.46–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.52–0.54) | 0.44× (0.40–0.48) | 1.17× (1.13–1.20) | 0.79× (0.76–0.81) | 3.90× (3.79–4.01) | 0.24× (0.24–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.51–0.54) | 0.48× (0.43–0.52) | 0.93× (0.91–0.95) | 0.75× (0.72–0.77) | 2.42× (2.37–2.48) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 670 | 1.50 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 788 | 2.44 | 1.61× (1.57–1.65) | 60% | 1.07× (1.05–1.08) | 1.07× (1.05–1.09) |
| 4: all 4 CPUs, sharing SMT siblings | 1,546 | 2.18 | 1.42× (1.37–1.48) | 58% | 1.61× (1.58–1.65) | 1.85× (1.82–1.89) |

**Best:** mibz2 at 4 threads (1,546 MB/s); lbzip2 at 4 threads (142 MB/s); pbz2 at 4 threads (251 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 1.22, lbzip2 1t 0.05, lbzip2 2t 0.18, lbzip2 4t 0.33, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.37. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 17%, lbzip2 2t 2%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.31 | 0.02 | 0.08 | 0.136 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (800 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m06s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.19 | 7.4% |
| MTF + RLE2 | 0.45 | 17.2% |
| T-vector build | 0.42 | 16.0% |
| walk (the one each build uses) | 1.45 | 56.0% |
| of which: segment assembly | 0.08 | 3.0% |
| RLE1 | 0.05 | 2.0% |
| CRC | 0.04 | 1.4% |
| **total** | 2.60 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.501 | 1.313 | (in its total) | 2.62× (2.59–2.64) |  |
| walk | 1.652 | 2.973 | (in its total) | 1.80× (1.78–1.82) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.095 | 0.097 | (in its total) | 1.03× (1.00–1.06) |  |
| inverse BWT, total | 2.247 | 4.384 | 2.490 | 1.95× (1.93–1.97) | 1.10× (1.09–1.11) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m04s ± 5m31s |
| 4 threads | 19m50s ± 2m50s |
| 4 threads, the sample's overlap gap as a fixed cost | 11m04s ± 1m40s |
| the scanner alone (its serial part) | 7m43s ± 30.2s |
| the workers alone, over 4 | 11m03s ± 1m40s |

At 4 threads the workers bound it. Per byte: the scanner 4.5 ns a byte of bz2, the workers 1.45 ns a byte of output at 4 threads (CPU, summed over them), 1.26 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 800.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

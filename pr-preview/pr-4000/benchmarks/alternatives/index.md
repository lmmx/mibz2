# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4000/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`8cc3954`](<https://github.com/lmmx/mibz2/commit/8cc3954e253cae5d514de5836eddbbcaa769ce29>) (2026-12-24).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51537457717>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.320 s | 656 | 4.8 | 5.00× (4.96–5.05) | 11.19× (11.06–11.32) | 11.81× (11.71–11.91) | 13.41× (13.24–13.58) | 11.89× (11.77–12.01) | 12.80× (12.69–12.91) | 12.31× (12.17–12.44) | 3.86× (3.82–3.90) | 3.59× (3.56–3.62) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.269 s | 779 | 7.7 | 3.29× (3.17–3.41) | 6.92× (6.63–7.23) | 8.26× (7.98–8.55) | 8.48× (8.16–8.80) | 7.51× (7.24–7.80) | 14.89× (14.35–15.46) | 14.32× (13.80–14.87) | 4.49× (4.31–4.67) | 4.18× (4.00–4.36) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.136 s | 1,543 | 6.8 | 5.77× (5.60–5.93) | 9.94× (9.71–10.18) | 11.22× (10.97–11.48) | 11.46× (11.23–11.68) | 11.16× (10.94–11.38) | 30.04× (29.52–30.56) | 28.88× (28.39–29.38) | 9.05× (8.87–9.23) | 8.43× (8.24–8.61) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,070 | 3.2 | 0.65× (0.64–0.67) | 3.78× (3.71–3.86) | 4.80× (4.71–4.89) | 4.25× (4.18–4.32) | 7.03× (6.92–7.13) | 3.15× (3.10–3.21) | 3.14× (3.08–3.20) | 1.24× (1.21–1.26) | 1.10× (1.07–1.12) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 922 | 3.8 | 0.53× (0.51–0.55) | 2.79× (2.69–2.89) | 5.51× (5.31–5.71) | 3.67× (3.54–3.80) | 5.97× (5.74–6.21) | 2.70× (2.59–2.81) | 2.69× (2.57–2.81) | 1.06× (1.02–1.10) | 0.94× (0.91–0.97) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 897 | 3.8 | 0.53× (0.52–0.54) | 2.80× (2.69–2.91) | 5.44× (5.36–5.52) | 3.61× (3.54–3.67) | 5.96× (5.87–6.05) | 2.66× (2.62–2.71) | 2.65× (2.61–2.70) | 1.05× (1.03–1.07) | 0.93× (0.91–0.94) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.035 s | 566 | 5.8 | 3.13× (3.09–3.17) | 3.82× (3.79–3.86) | 4.34× (4.26–4.43) | 4.96× (4.90–5.02) | 5.39× (5.33–5.45) | 4.02× (3.94–4.09) | 3.28× (3.23–3.34) | 2.34× (2.30–2.38) | 2.35× (2.33–2.37) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.024 s | 825 | 7.4 | 2.44× (2.35–2.54) | 3.10× (2.89–3.33) | 4.34× (4.15–4.54) | 4.00× (3.83–4.17) | 5.42× (5.18–5.67) | 5.77× (5.50–6.06) | 4.71× (4.51–4.93) | 3.36× (3.20–3.53) | 3.38× (3.23–3.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 875 | 13.4 | 2.27× (2.23–2.31) | 2.35× (2.31–2.40) | 3.35× (3.20–3.50) | 2.81× (2.73–2.89) | 4.74× (4.65–4.82) | 6.16× (6.01–6.32) | 5.03× (4.92–5.15) | 3.59× (3.53–3.66) | 3.61× (3.54–3.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.129 s | 62 | 51.2 | 1.54× (1.54–1.55) | 3.08× (3.04–3.11) | 2.70× (2.67–2.74) | 2.86× (2.83–2.88) | 3.15× (3.13–3.17) | 3.56× (3.54–3.59) | 3.68× (3.67–3.70) | 1.47× (1.46–1.48) | 1.48× (1.46–1.50) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.075 s | 106 | 54.9 | 1.52× (1.48–1.56) | 3.05× (2.96–3.14) | 2.90× (2.80–3.00) | 3.78× (3.65–3.91) | 3.42× (3.31–3.52) | 6.08× (5.92–6.25) | 6.29× (6.10–6.49) | 2.51× (2.43–2.59) | 2.52× (2.44–2.60) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.062 s | 129 | 73.2 | 1.71× (1.62–1.79) | 2.89× (2.79–2.99) | 2.86× (2.76–2.96) | 3.51× (3.41–3.61) | 3.47× (3.39–3.55) | 7.47× (7.27–7.68) | 7.73× (7.53–7.93) | 3.08× (3.00–3.17) | 3.10× (3.00–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.146 s | 66 | 48.1 | 1.56× (1.52–1.60) | 3.43× (3.33–3.53) | 2.82× (2.75–2.89) | 3.02× (2.94–3.11) | 3.35× (3.24–3.45) | 4.23× (4.12–4.34) | 4.51× (4.40–4.62) | 1.68× (1.64–1.73) | 1.70× (1.66–1.74) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.083 s | 116 | 51.5 | 1.51× (1.42–1.61) | 3.43× (3.11–3.78) | 2.92× (2.72–3.13) | 4.17× (3.92–4.44) | 3.52× (3.31–3.75) | 7.37× (6.93–7.83) | 7.86× (7.39–8.35) | 2.94× (2.76–3.13) | 2.96× (2.78–3.16) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.068 s | 141 | 72.2 | 1.75× (1.69–1.81) | 3.23× (3.07–3.41) | 2.89× (2.78–2.99) | 4.02× (3.86–4.17) | 3.59× (3.50–3.69) | 9.19× (8.92–9.47) | 9.80× (9.51–10.11) | 3.67× (3.54–3.80) | 3.70× (3.57–3.83) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 851 | 4.2 | 0.75× (0.74–0.77) | 3.50× (3.45–3.55) | 5.13× (5.06–5.21) | 3.90× (3.84–3.95) | 8.11× (7.97–8.27) | 2.88× (2.82–2.93) | 2.90× (2.86–2.95) | 1.23× (1.21–1.25) | 1.76× (1.74–1.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 676 | 5.4 | 0.52× (0.51–0.53) | 2.79× (2.75–2.84) | 4.79× (4.70–4.87) | 3.12× (3.06–3.18) | 6.44× (6.33–6.56) | 2.29× (2.25–2.32) | 2.31× (2.26–2.36) | 0.98× (0.95–1.00) | 1.40× (1.38–1.42) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 656 | 5.4 | 0.51× (0.51–0.52) | 2.73× (2.68–2.77) | 4.67× (4.60–4.74) | 3.04× (3.00–3.07) | 6.29× (6.19–6.40) | 2.23× (2.19–2.27) | 2.25× (2.21–2.29) | 0.95× (0.94–0.97) | 1.37× (1.34–1.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.064 s | 249 | 12.8 | 2.32× (2.30–2.34) | 4.74× (4.70–4.78) | 5.36× (5.27–5.44) | 5.61× (5.55–5.67) | 5.61× (5.56–5.67) | 5.84× (5.79–5.88) | 5.82× (5.76–5.87) | 1.91× (1.88–1.93) | 1.91× (1.90–1.93) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 349 | 16.8 | 1.74× (1.56–1.94) | 3.56× (3.21–3.94) | 4.55× (4.11–5.03) | 4.69× (4.29–5.14) | 4.66× (4.26–5.10) | 7.70× (7.02–8.46) | 7.68× (6.99–8.43) | 2.52× (2.29–2.77) | 2.53× (2.30–2.77) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.039 s | 402 | 26.9 | 1.91× (1.87–1.96) | 3.10× (3.00–3.19) | 3.94× (3.87–4.02) | 4.38× (4.28–4.48) | 4.65× (4.47–4.83) | 9.44× (9.27–9.61) | 9.41× (9.24–9.57) | 3.09× (3.03–3.14) | 3.10× (3.04–3.15) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.98× (4.93–5.03) | 11.12× (10.99–11.25) | 11.73× (11.63–11.84) | 13.34× (13.18–13.51) | 11.83× (11.71–11.96) | 12.73× (12.62–12.85) | 12.24× (12.11–12.38) | 3.84× (3.80–3.88) | 3.56× (3.53–3.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.21× (3.18–3.25) | 7.20× (7.09–7.32) | 7.93× (7.82–8.04) | 8.87× (8.75–8.99) | 7.54× (7.44–7.64) | 7.87× (7.78–7.97) | 7.57× (7.49–7.65) | 2.37× (2.34–2.40) | 2.20× (2.17–2.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.02× (5.95–6.10) | 11.50× (11.35–11.65) | 11.82× (11.70–11.95) | 13.23× (13.10–13.36) | 11.68× (11.52–11.83) | 8.86× (8.77–8.95) | 8.52× (8.43–8.61) | 2.67× (2.64–2.71) | 2.48× (2.44–2.51) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.68× (0.67–0.70) | 3.21× (3.15–3.27) | 4.39× (4.32–4.46) | 3.98× (3.93–4.04) | 6.53× (6.45–6.61) | 2.97× (2.93–3.02) | 2.96× (2.91–3.01) | 1.22× (1.20–1.24) | 1.01× (0.99–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.54–0.58) | 2.73× (2.63–2.83) | 4.87× (4.70–5.06) | 3.38× (3.28–3.49) | 5.45× (5.26–5.65) | 2.50× (2.41–2.59) | 2.49× (2.39–2.59) | 1.02× (0.99–1.06) | 0.85× (0.82–0.88) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.56) | 3.10× (3.04–3.15) | 4.90× (4.83–4.97) | 3.39× (3.32–3.46) | 5.52× (5.42–5.61) | 2.51× (2.46–2.55) | 2.50× (2.45–2.55) | 1.03× (1.01–1.05) | 0.85× (0.83–0.87) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.03× (2.99–3.07) | 3.50× (3.46–3.54) | 4.04× (3.99–4.08) | 4.78× (4.73–4.83) | 5.19× (5.13–5.25) | 3.88× (3.81–3.95) | 3.18× (3.12–3.23) | 2.28× (2.24–2.32) | 2.17× (2.14–2.20) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.52× (2.48–2.56) | 2.90× (2.83–2.97) | 3.40× (3.31–3.49) | 3.77× (3.67–3.88) | 4.12× (4.04–4.21) | 3.00× (2.93–3.07) | 2.46× (2.41–2.51) | 1.76× (1.72–1.80) | 1.68× (1.65–1.71) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.30× (2.26–2.34) | 1.99× (1.96–2.02) | 2.50× (2.44–2.55) | 2.45× (2.42–2.48) | 2.50× (2.46–2.54) | 1.68× (1.64–1.72) | 1.38× (1.35–1.41) | 0.99× (0.97–1.00) | 0.94× (0.92–0.96) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.53–1.54) | 3.02× (2.98–3.05) | 2.64× (2.62–2.66) | 2.83× (2.81–2.85) | 3.12× (3.10–3.14) | 3.53× (3.50–3.55) | 3.65× (3.63–3.67) | 1.46× (1.45–1.47) | 1.43× (1.42–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.44–1.51) | 2.96× (2.88–3.04) | 2.60× (2.54–2.66) | 3.45× (3.37–3.54) | 2.97× (2.91–3.04) | 3.22× (3.15–3.30) | 3.33× (3.25–3.42) | 1.34× (1.30–1.37) | 1.31× (1.27–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.84× (1.77–1.91) | 3.13× (3.06–3.20) | 2.59× (2.49–2.69) | 3.49× (3.41–3.56) | 3.05× (2.98–3.11) | 2.45× (2.39–2.51) | 2.53× (2.48–2.59) | 1.02× (1.00–1.04) | 0.99× (0.97–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.51–1.59) | 3.36× (3.28–3.45) | 2.76× (2.70–2.83) | 3.00× (2.92–3.08) | 3.32× (3.22–3.42) | 4.19× (4.08–4.29) | 4.46× (4.36–4.57) | 1.68× (1.64–1.72) | 1.66× (1.62–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.42–1.61) | 3.30× (3.12–3.49) | 2.71× (2.55–2.87) | 3.84× (3.62–4.07) | 3.16× (2.99–3.35) | 3.85× (3.63–4.08) | 4.11× (3.88–4.35) | 1.54× (1.45–1.64) | 1.53× (1.44–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.88× (1.83–1.92) | 3.39× (3.29–3.50) | 2.51× (2.45–2.58) | 3.61× (3.50–3.72) | 3.12× (3.06–3.18) | 2.80× (2.75–2.86) | 2.99× (2.93–3.05) | 1.12× (1.10–1.15) | 1.11× (1.09–1.14) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.79× (0.77–0.80) | 2.82× (2.78–2.87) | 4.07× (3.99–4.14) | 3.54× (3.50–3.58) | 7.23× (7.10–7.36) | 2.65× (2.61–2.69) | 2.67× (2.64–2.70) | 1.20× (1.18–1.23) | 0.97× (0.96–0.99) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.23× (2.18–2.28) | 4.04× (3.98–4.10) | 2.84× (2.78–2.91) | 5.67× (5.56–5.78) | 2.07× (2.04–2.11) | 2.09× (2.04–2.14) | 0.94× (0.92–0.97) | 0.76× (0.75–0.78) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.49× (2.45–2.54) | 3.99× (3.93–4.05) | 2.83× (2.80–2.86) | 5.65× (5.56–5.75) | 2.06× (2.03–2.10) | 2.08× (2.05–2.11) | 0.94× (0.92–0.96) | 0.76× (0.75–0.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.27–2.31) | 4.55× (4.51–4.58) | 5.14× (5.09–5.20) | 5.49× (5.42–5.55) | 5.49× (5.44–5.54) | 5.70× (5.66–5.75) | 5.68× (5.63–5.74) | 1.88× (1.86–1.91) | 1.78× (1.77–1.80) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.86× (1.84–1.89) | 3.68× (3.60–3.76) | 4.34× (4.27–4.40) | 4.78× (4.72–4.83) | 4.34× (4.28–4.40) | 4.36× (4.29–4.42) | 4.34× (4.28–4.41) | 1.44× (1.41–1.46) | 1.36× (1.34–1.38) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.96× (1.92–2.00) | 3.11× (3.02–3.20) | 3.45× (3.39–3.51) | 3.77× (3.70–3.83) | 3.55× (3.46–3.64) | 2.71× (2.67–2.76) | 2.71× (2.66–2.76) | 0.90× (0.88–0.91) | 0.85× (0.83–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.44× (0.44–0.45) | 1.68× (1.67–1.68) | 1.35× (1.35–1.36) | 18.97× (18.94–19.01) | 0.47× (0.46–0.48) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.36–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.34–0.37) | 0.48× (0.41–0.55) | 0.73× (0.70–0.76) | 0.62× (0.60–0.65) | 5.83× (5.60–6.06) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.12× (0.94–1.33) | 1.48× (1.46–1.50) | 1.28× (1.26–1.31) | 8.70× (8.62–8.78) | 0.21× (0.21–0.21) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.16× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.94) | 0.92× (0.91–0.92) | 4.78× (4.76–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.52× (0.50–0.55) | 2.17× (2.16–2.18) | 0.86× (0.85–0.87) | 10.26× (10.21–10.32) | 0.86× (0.85–0.86) | 0.89× (0.89–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.70× (0.65–0.76) | 1.68× (1.65–1.71) | 0.85× (0.84–0.87) | 6.13× (6.05–6.21) | 0.51× (0.50–0.52) | 0.53× (0.53–0.54) | 0.57× (0.56–0.58) | 0.28× (0.28–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.70–0.71) | 0.75× (0.70–0.80) | 1.23× (1.22–1.25) | 0.77× (0.75–0.78) | 3.73× (3.70–3.76) | 0.30× (0.30–0.30) | 0.31× (0.31–0.32) | 0.34× (0.33–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.75× (0.74–0.76) | 5.30× (5.29–5.31) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.56) | 0.43× (0.40–0.47) | 0.99× (0.97–1.00) | 0.79× (0.76–0.81) | 3.42× (3.38–3.47) | 0.22× (0.21–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.67–0.73) | 0.50× (0.48–0.52) | 0.95× (0.92–0.98) | 0.89× (0.86–0.94) | 2.78× (2.69–2.87) | 0.17× (0.16–0.18) | 0.18× (0.18–0.19) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.33) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.35× (5.33–5.37) | 0.34× (0.34–0.35) | 0.36× (0.35–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 39 MB | 0.51× (0.50–0.52) | 0.38× (0.35–0.42) | 0.91× (0.89–0.92) | 0.74× (0.72–0.77) | 3.12× (3.07–3.17) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.32× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.63–0.66) | 0.50× (0.47–0.53) | 0.87× (0.86–0.89) | 0.89× (0.86–0.93) | 2.52× (2.47–2.56) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.24× (0.23–0.24) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.34× (6.32–6.35) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.88–0.89) | 6.10× (6.07–6.13) | 0.41× (0.41–0.41) | 0.43× (0.42–0.44) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.82× (1.82–1.82) | 0.88× (0.88–0.89) | 6.04× (6.03–6.06) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.51× (1.50–1.52) | 0.74× (0.73–0.74) | 7.02× (6.98–7.06) | 0.44× (0.44–0.45) | 0.47× (0.46–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.51–0.54) | 0.45× (0.40–0.50) | 1.17× (1.15–1.19) | 0.81× (0.79–0.83) | 3.87× (3.78–3.97) | 0.25× (0.24–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.53× (0.51–0.55) | 0.48× (0.44–0.52) | 0.94× (0.91–0.97) | 0.77× (0.74–0.80) | 2.42× (2.36–2.48) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 656 | 1.53 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 779 | 2.47 | 1.62× (1.59–1.65) | 58% | 1.05× (1.04–1.06) | 1.04× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,543 | 2.18 | 1.44× (1.42–1.45) | 59% | 1.49× (1.47–1.50) | 1.74× (1.72–1.76) |

**Best:** mibz2 at 4 threads (1,543 MB/s); lbzip2 at 4 threads (156 MB/s); pbz2 at 4 threads (268 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.21, lbzip2 1t 0.04, lbzip2 2t 0.19, lbzip2 4t 0.28, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.32 | 0.02 | 0.06 | 0.136 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3121 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m04s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.77 | 7.7% |
| MTF + RLE2 | 1.78 | 18.0% |
| T-vector build | 1.65 | 16.6% |
| walk (the one each build uses) | 5.38 | 54.3% |
| of which: segment assembly | 0.28 | 2.9% |
| RLE1 | 0.18 | 1.9% |
| CRC | 0.14 | 1.4% |
| **total** | 9.91 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.519 | 1.342 | (in its total) | 2.59× (2.57–2.60) |  |
| walk | 1.619 | 3.094 | (in its total) | 1.91× (1.90–1.93) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.092 | 0.083 | (in its total) | 0.91× (0.90–0.92) |  |
| inverse BWT, total | 2.231 | 4.519 | 2.508 | 2.03× (2.02–2.04) | 1.12× (1.12–1.13) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 46m16s ± 5m20s |
| 4 threads | 19m43s ± 2m47s |
| 4 threads, the sample's overlap gap as a fixed cost | 11m32s ± 1m38s |
| the scanner alone (its serial part) | 8m18s ± 30.2s |
| the workers alone, over 4 | 11m32s ± 1m38s |

At 4 threads the workers bound it. Per byte: the scanner 4.8 ns a byte of bz2, the workers 1.51 ns a byte of output at 4 threads (CPU, summed over them), 1.25 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3121.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

The latest record: [`550efef`](<https://github.com/lmmx/mibz2/commit/550efef2162ad10f245b9744fcfe4b13687478d1>) (2026-12-14).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49329567670>)

Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.477 s | 440 | 8.0 | 3.23× (3.21–3.24) | 7.02× (6.93–7.10) | 8.05× (8.00–8.09) | 8.31× (8.25–8.36) | 7.57× (7.54–7.61) | 8.53× (8.49–8.56) | 7.68× (7.65–7.70) | 2.37× (2.36–2.38) | 2.44× (2.43–2.46) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.258 s | 814 | 8.5 | 3.37× (3.25–3.51) | 6.82× (6.64–7.00) | 8.83× (8.64–9.02) | 8.24× (8.04–8.45) | 7.51× (7.35–7.68) | 15.63× (15.30–15.96) | 14.07× (13.77–14.38) | 4.34× (4.24–4.44) | 4.48× (4.39–4.57) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.228 s | 918 | 14.6 | 3.54× (3.47–3.60) | 4.98× (4.85–5.12) | 6.58× (6.41–6.75) | 5.88× (5.79–5.99) | 5.93× (5.82–6.05) | 17.76× (17.59–17.93) | 15.99× (15.83–16.16) | 4.93× (4.88–4.99) | 5.09× (5.05–5.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,176 | 3.3 | 0.75× (0.73–0.77) | 3.61× (3.54–3.69) | 6.53× (6.39–6.67) | 4.19× (4.11–4.28) | 7.48× (7.34–7.62) | 3.22× (3.16–3.29) | 3.15× (3.09–3.22) | 1.28× (1.26–1.30) | 1.23× (1.20–1.26) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 971 | 4.0 | 0.61× (0.59–0.63) | 2.96× (2.88–3.04) | 6.81× (6.63–7.00) | 3.45× (3.35–3.55) | 6.22× (6.04–6.40) | 2.63× (2.56–2.71) | 2.58× (2.50–2.65) | 1.05× (1.02–1.08) | 1.00× (0.99–1.02) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 964 | 4.0 | 0.60× (0.56–0.64) | 2.87× (2.67–3.09) | 6.60× (6.15–7.10) | 3.36× (3.11–3.63) | 6.00× (5.56–6.48) | 2.55× (2.37–2.74) | 2.50× (2.32–2.69) | 1.01× (0.94–1.09) | 0.97× (0.90–1.05) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.033 s | 598 | 6.2 | 3.33× (3.30–3.36) | 3.74× (3.70–3.78) | 4.94× (4.89–4.99) | 4.64× (4.60–4.68) | 5.29× (5.24–5.34) | 4.26× (4.22–4.30) | 3.31× (3.28–3.34) | 2.30× (2.28–2.32) | 2.49× (2.46–2.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 947 | 7.5 | 2.79× (2.68–2.91) | 3.39× (3.24–3.56) | 5.26× (5.05–5.48) | 4.07× (3.90–4.24) | 5.98× (5.72–6.26) | 6.59× (6.29–6.90) | 5.11× (4.88–5.36) | 3.56× (3.39–3.73) | 3.85× (3.68–4.03) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 887 | 14.6 | 2.61× (2.55–2.68) | 2.36× (2.26–2.47) | 3.83× (3.72–3.95) | 2.78× (2.69–2.87) | 5.04× (4.95–5.13) | 6.35× (6.25–6.45) | 4.93× (4.85–5.01) | 3.43× (3.38–3.48) | 3.71× (3.65–3.77) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.127 s | 63 | 56.9 | 1.53× (1.52–1.55) | 2.79× (2.77–2.82) | 2.56× (2.53–2.58) | 2.62× (2.58–2.65) | 3.04× (3.02–3.05) | 3.47× (3.45–3.49) | 3.42× (3.39–3.44) | 1.36× (1.34–1.38) | 1.40× (1.37–1.42) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.075 s | 106 | 62.0 | 1.51× (1.48–1.53) | 2.82× (2.74–2.90) | 2.64× (2.58–2.71) | 3.50× (3.30–3.72) | 3.29× (3.23–3.36) | 5.88× (5.78–5.98) | 5.80× (5.71–5.90) | 2.31× (2.26–2.36) | 2.37× (2.31–2.44) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.063 s | 128 | 86.2 | 1.71× (1.67–1.77) | 2.47× (2.40–2.54) | 2.45× (2.38–2.53) | 3.05× (2.95–3.15) | 3.30× (3.21–3.40) | 6.99× (6.79–7.19) | 6.89× (6.70–7.10) | 2.74× (2.65–2.84) | 2.82× (2.72–2.92) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.144 s | 66 | 53.7 | 1.60× (1.59–1.60) | 3.13× (3.11–3.15) | 2.72× (2.70–2.75) | 2.80× (2.78–2.82) | 3.23× (3.21–3.26) | 4.18× (4.14–4.23) | 4.26× (4.23–4.29) | 1.55× (1.54–1.56) | 1.62× (1.60–1.64) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.085 s | 113 | 59.2 | 1.51× (1.48–1.55) | 3.02× (2.90–3.14) | 2.72× (2.62–2.81) | 3.80× (3.71–3.90) | 3.35× (3.27–3.43) | 7.10× (6.91–7.30) | 7.23× (7.07–7.41) | 2.63× (2.59–2.68) | 2.75× (2.68–2.82) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.071 s | 134 | 89.0 | 1.91× (1.87–1.96) | 2.74× (2.63–2.85) | 2.54× (2.48–2.59) | 3.54× (3.41–3.67) | 3.27× (3.19–3.35) | 8.41× (8.18–8.65) | 8.57× (8.36–8.78) | 3.12× (3.03–3.20) | 3.26× (3.17–3.35) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 926 | 4.4 | 0.86× (0.83–0.89) | 3.77× (3.71–3.82) | 5.62× (5.47–5.77) | 3.80× (3.75–3.85) | 8.74× (8.64–8.84) | 2.91× (2.87–2.95) | 2.91× (2.86–2.95) | 1.28× (1.26–1.30) | 1.90× (1.87–1.93) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 699 | 5.9 | 0.65× (0.63–0.67) | 2.90× (2.82–2.97) | 5.68× (5.54–5.82) | 3.00× (2.93–3.07) | 6.73× (6.56–6.91) | 2.23× (2.19–2.28) | 2.23× (2.18–2.28) | 0.98× (0.95–1.01) | 1.46× (1.42–1.50) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 690 | 5.9 | 0.63× (0.61–0.64) | 2.85× (2.79–2.90) | 5.57× (5.46–5.69) | 2.92× (2.86–2.99) | 6.63× (6.52–6.74) | 2.19× (2.16–2.23) | 2.19× (2.14–2.24) | 0.96× (0.93–1.00) | 1.43× (1.40–1.46) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.064 s | 249 | 14.5 | 2.29× (2.28–2.30) | 4.31× (4.29–4.32) | 5.07× (5.06–5.09) | 5.11× (5.10–5.13) | 5.36× (5.34–5.38) | 5.62× (5.60–5.64) | 5.15× (5.13–5.17) | 1.75× (1.74–1.76) | 1.86× (1.81–1.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.045 s | 354 | 19.0 | 1.82× (1.75–1.90) | 3.48× (3.38–3.59) | 4.45× (4.31–4.58) | 4.71× (4.59–4.85) | 4.83× (4.73–4.93) | 7.93× (7.79–8.07) | 7.27× (7.14–7.40) | 2.47× (2.42–2.51) | 2.63× (2.54–2.72) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 393 | 30.6 | 1.94× (1.87–2.01) | 2.65× (2.57–2.73) | 3.61× (3.52–3.69) | 3.94× (3.76–4.12) | 4.24× (4.13–4.36) | 8.76× (8.55–8.97) | 8.03× (7.84–8.23) | 2.72× (2.66–2.79) | 2.90× (2.80–3.01) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.22× (3.20–3.23) | 6.99× (6.90–7.07) | 8.01× (7.97–8.06) | 8.28× (8.23–8.33) | 7.55× (7.51–7.59) | 8.50× (8.46–8.54) | 7.65× (7.62–7.68) | 2.36× (2.35–2.37) | 2.43× (2.42–2.45) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.18× (3.17–3.20) | 6.83× (6.76–6.90) | 8.13× (8.04–8.21) | 8.38× (8.32–8.44) | 7.32× (7.25–7.39) | 8.03× (8.00–8.07) | 7.23× (7.21–7.26) | 2.23× (2.22–2.25) | 2.30× (2.29–2.31) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.31× (3.25–3.38) | 5.11× (5.04–5.18) | 6.10× (6.00–6.20) | 6.05× (5.98–6.12) | 5.50× (5.41–5.58) | 4.68× (4.64–4.71) | 4.21× (4.18–4.25) | 1.30× (1.29–1.31) | 1.34× (1.33–1.35) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.77× (0.75–0.79) | 3.25× (3.17–3.33) | 5.75× (5.64–5.86) | 3.88× (3.80–3.97) | 6.86× (6.73–7.00) | 3.01× (2.95–3.07) | 2.95× (2.89–3.00) | 1.25× (1.24–1.27) | 1.13× (1.09–1.16) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.64× (0.62–0.67) | 2.63× (2.56–2.71) | 5.93× (5.83–6.04) | 3.18× (3.10–3.26) | 5.63× (5.50–5.77) | 2.43× (2.38–2.49) | 2.38× (2.32–2.44) | 1.01× (0.99–1.04) | 0.91× (0.89–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.62× (0.58–0.66) | 2.94× (2.75–3.14) | 5.86× (5.47–6.27) | 3.15× (2.93–3.38) | 5.53× (5.15–5.93) | 2.40× (2.24–2.56) | 2.35× (2.19–2.51) | 1.00× (0.94–1.07) | 0.90× (0.84–0.96) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.21× (3.18–3.23) | 3.35× (3.32–3.38) | 4.60× (4.56–4.65) | 4.45× (4.41–4.48) | 5.07× (5.02–5.11) | 4.09× (4.05–4.13) | 3.19× (3.16–3.22) | 2.23× (2.21–2.25) | 2.28× (2.26–2.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.82× (2.79–2.85) | 2.95× (2.90–3.00) | 4.12× (4.05–4.18) | 3.76× (3.71–3.80) | 4.33× (4.29–4.37) | 3.37× (3.32–3.41) | 2.62× (2.59–2.66) | 1.84× (1.81–1.87) | 1.87× (1.84–1.91) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.59× (2.46–2.73) | 1.99× (1.94–2.04) | 2.85× (2.79–2.92) | 2.37× (2.33–2.42) | 2.62× (2.57–2.68) | 1.73× (1.70–1.76) | 1.35× (1.33–1.38) | 0.95× (0.93–0.96) | 0.97× (0.94–0.99) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.52× (1.51–1.54) | 2.74× (2.72–2.76) | 2.49× (2.48–2.51) | 2.59× (2.56–2.63) | 3.01× (2.99–3.02) | 3.43× (3.41–3.45) | 3.38× (3.36–3.41) | 1.36× (1.34–1.37) | 1.35× (1.35–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.46–1.49) | 2.68× (2.67–2.70) | 2.40× (2.38–2.41) | 3.22× (3.12–3.32) | 2.86× (2.84–2.88) | 3.15× (3.13–3.16) | 3.10× (3.08–3.13) | 1.24× (1.23–1.26) | 1.24× (1.23–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.86× (1.83–1.90) | 2.58× (2.52–2.64) | 2.17× (2.11–2.24) | 2.94× (2.88–3.01) | 2.75× (2.69–2.81) | 2.25× (2.20–2.29) | 2.22× (2.17–2.26) | 0.89× (0.86–0.91) | 0.88× (0.87–0.90) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.58–1.60) | 3.06× (3.05–3.07) | 2.66× (2.64–2.69) | 2.78× (2.76–2.80) | 3.21× (3.18–3.23) | 4.14× (4.10–4.19) | 4.22× (4.19–4.25) | 1.54× (1.53–1.56) | 1.58× (1.57–1.58) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.54) | 3.00× (2.90–3.10) | 2.54× (2.51–2.56) | 3.57× (3.51–3.63) | 3.02× (2.99–3.04) | 3.77× (3.72–3.82) | 3.84× (3.81–3.87) | 1.40× (1.39–1.42) | 1.44× (1.42–1.45) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.94× (1.84–2.04) | 2.71× (2.64–2.79) | 2.11× (2.07–2.15) | 3.11× (3.04–3.19) | 2.75× (2.70–2.80) | 2.53× (2.48–2.58) | 2.58× (2.53–2.62) | 0.94× (0.92–0.96) | 0.96× (0.95–0.98) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.87× (0.84–0.91) | 2.87× (2.82–2.91) | 4.82× (4.76–4.88) | 3.40× (3.35–3.45) | 7.65× (7.56–7.75) | 2.64× (2.61–2.68) | 2.64× (2.60–2.68) | 1.24× (1.22–1.26) | 1.06× (1.04–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.68× (0.66–0.70) | 2.22× (2.16–2.28) | 4.60× (4.51–4.69) | 2.72× (2.65–2.78) | 5.87× (5.72–6.01) | 2.01× (1.97–2.05) | 2.01× (1.97–2.05) | 0.94× (0.92–0.97) | 0.81× (0.78–0.84) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.64× (0.63–0.66) | 2.48× (2.44–2.51) | 4.58× (4.53–4.62) | 2.71× (2.67–2.75) | 5.90× (5.83–5.96) | 2.01× (1.99–2.04) | 2.01× (1.98–2.04) | 0.94× (0.92–0.97) | 0.81× (0.79–0.83) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.26× (2.24–2.27) | 4.16× (4.14–4.17) | 4.88× (4.85–4.90) | 5.00× (4.98–5.02) | 5.24× (5.22–5.26) | 5.49× (5.47–5.51) | 5.04× (5.02–5.06) | 1.73× (1.72–1.74) | 1.73× (1.73–1.74) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.83× (1.81–1.85) | 3.38× (3.34–3.42) | 4.06× (4.00–4.12) | 4.41× (4.36–4.47) | 4.12× (4.09–4.16) | 4.19× (4.16–4.23) | 3.84× (3.81–3.88) | 1.32× (1.30–1.33) | 1.32× (1.31–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.10× (2.06–2.14) | 2.75× (2.68–2.81) | 3.21× (3.15–3.27) | 3.43× (3.36–3.50) | 3.30× (3.25–3.35) | 2.62× (2.58–2.66) | 2.40× (2.37–2.44) | 0.82× (0.81–0.84) | 0.83× (0.82–0.84) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.27× (0.27–0.27) | 1.01× (1.01–1.01) | 0.82× (0.81–0.82) | 11.42× (11.39–11.45) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.44× (0.44–0.44) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.48× (0.41–0.56) | 0.73× (0.72–0.75) | 0.62× (0.60–0.63) | 5.87× (5.72–6.02) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.36–0.39) | 0.59× (0.51–0.69) | 0.65× (0.62–0.69) | 0.58× (0.56–0.61) | 3.85× (3.69–4.02) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.85) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.95) | 0.92× (0.92–0.92) | 4.81× (4.80–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.68–0.69) | 0.56× (0.53–0.58) | 2.23× (2.23–2.24) | 0.88× (0.87–0.89) | 10.53× (10.50–10.56) | 0.87× (0.86–0.87) | 0.90× (0.90–0.91) | 0.98× (0.97–0.98) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.73) | 0.67× (0.62–0.71) | 1.70× (1.66–1.73) | 0.85× (0.83–0.87) | 6.18× (6.05–6.31) | 0.51× (0.50–0.52) | 0.53× (0.52–0.54) | 0.57× (0.56–0.58) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.71× (0.70–0.72) | 0.76× (0.70–0.82) | 1.25× (1.23–1.27) | 0.77× (0.76–0.79) | 3.75× (3.69–3.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.15× (1.15–1.16) | 0.73× (0.73–0.73) | 5.12× (5.11–5.13) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.48× (0.47–0.50) | 0.40× (0.37–0.42) | 0.87× (0.85–0.89) | 0.69× (0.67–0.72) | 3.01× (2.95–3.07) | 0.19× (0.18–0.19) | 0.20× (0.19–0.21) | 0.30× (0.30–0.31) | 0.15× (0.15–0.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.64× (0.63–0.66) | 0.46× (0.45–0.47) | 0.87× (0.85–0.89) | 0.82× (0.80–0.83) | 2.54× (2.48–2.60) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.16–1.17) | 0.83× (0.83–0.83) | 5.16× (5.15–5.17) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.51× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 44 MB | 0.46× (0.44–0.47) | 0.36× (0.34–0.39) | 0.81× (0.78–0.84) | 0.70× (0.67–0.73) | 2.77× (2.67–2.89) | 0.17× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.13–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.60× (0.59–0.61) | 0.50× (0.46–0.53) | 0.79× (0.77–0.81) | 0.80× (0.76–0.84) | 2.29× (2.23–2.34) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.25) | 1.28× (1.28–1.28) | 0.92× (0.92–0.92) | 6.40× (6.38–6.41) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.84–1.86) | 0.89× (0.88–0.90) | 6.14× (6.11–6.18) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.52× (1.52–1.52) | 0.74× (0.73–0.74) | 7.03× (7.02–7.05) | 0.43× (0.43–0.43) | 0.45× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.47–0.50) | 0.43× (0.40–0.47) | 1.09× (1.06–1.12) | 0.74× (0.71–0.77) | 3.62× (3.52–3.71) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.50× (0.49–0.51) | 0.45× (0.41–0.50) | 0.89× (0.87–0.92) | 0.75× (0.73–0.77) | 2.31× (2.25–2.36) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 440 | 2.28 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 814 | 2.42 | 1.06× (1.05–1.06) | 92% | 1.03× (1.02–1.05) | 1.05× (1.04–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 918 | 4.14 | 1.82× (1.80–1.83) | 52% | 1.33× (1.32–1.34) | 1.87× (1.84–1.91) |

**Best:** mibz2 at 4 threads (918 MB/s); lbzip2 at 4 threads (185 MB/s); pbz2 at 4 threads (260 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.74, mibz2 4t 0.95, lbzip2 1t 0.04, lbzip2 2t 0.22, lbzip2 4t 0.33, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.38. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 10%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.70 | 0.02 | 0.08 | 0.228 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3524 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m01s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.80 | 7.2% |
| MTF + RLE2 | 1.72 | 15.4% |
| T-vector build | 1.75 | 15.7% |
| walk (the one each build uses) | 6.50 | 58.4% |
| of which: segment assembly | 0.29 | 2.6% |
| RLE1 | 0.22 | 2.0% |
| CRC | 0.15 | 1.4% |
| **total** | 11.14 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.488 | 1.260 | (in its total) | 2.59× (2.57–2.61) |  |
| walk | 1.744 | 2.767 | (in its total) | 1.60× (1.57–1.64) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.082 | 0.080 | (in its total) | 0.99× (0.97–1.01) |  |
| inverse BWT, total | 2.314 | 4.108 | 2.483 | 1.79× (1.76–1.82) | 1.07× (1.07–1.08) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h09m ± 8m31s |
| 4 threads | 33m21s ± 4m41s |
| 4 threads, the sample's overlap gap as a fixed cost | 25m39s ± 3m37s |
| the scanner alone (its serial part) | 8m44s ± 0.00s |
| the workers alone, over 4 | 25m39s ± 3m37s |

At 4 threads the workers bound it. Per byte: the scanner 5.1 ns a byte of bz2, the workers 3.36 ns a byte of output at 4 threads (CPU, summed over them), 1.99 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 cores, reported clock 3524.4 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

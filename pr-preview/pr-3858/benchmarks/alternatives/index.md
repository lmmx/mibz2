# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3858/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`2a64177`](<https://github.com/lmmx/mibz2/commit/2a6417735125dc7c4d7319d7f97dd21192dc3432>) (2026-12-21).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50794393026>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.369 s | 568 | 5.7 | 4.23× (4.17–4.28) | 9.50× (9.43–9.58) | 9.98× (9.88–10.08) | 10.65× (10.56–10.74) | 9.57× (9.52–9.61) | 10.43× (10.39–10.48) | 9.78× (9.71–9.86) | 3.11× (3.09–3.12) | 3.60× (3.57–3.63) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.272 s | 770 | 8.0 | 3.20× (2.99–3.42) | 6.74× (6.24–7.27) | 7.71× (7.20–8.26) | 7.56× (7.05–8.10) | 6.80× (6.37–7.27) | 13.76× (12.90–14.68) | 12.90× (12.06–13.80) | 4.10× (3.83–4.38) | 4.75× (4.43–5.09) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.153 s | 1,366 | 8.3 | 4.81× (4.68–4.95) | 7.33× (7.22–7.45) | 9.06× (8.80–9.33) | 8.16× (8.00–8.32) | 8.22× (8.02–8.42) | 24.93× (24.43–25.44) | 23.38× (22.96–23.80) | 7.43× (7.28–7.57) | 8.60× (8.42–8.79) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,099 | 3.3 | 0.67× (0.65–0.69) | 4.34× (4.18–4.50) | 5.12× (4.87–5.39) | 4.00× (3.90–4.11) | 6.98× (6.79–7.17) | 3.33× (3.24–3.42) | 2.97× (2.89–3.06) | 1.17× (1.12–1.22) | 1.68× (1.64–1.73) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 926 | 4.0 | 0.55× (0.53–0.56) | 2.83× (2.77–2.90) | 5.95× (5.81–6.10) | 3.39× (3.32–3.46) | 5.79× (5.68–5.91) | 2.81× (2.75–2.87) | 2.51× (2.45–2.57) | 0.99× (0.95–1.03) | 1.42× (1.39–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 885 | 4.1 | 0.53× (0.52–0.54) | 2.73× (2.70–2.76) | 5.76× (5.64–5.88) | 3.25× (3.22–3.28) | 5.57× (5.50–5.65) | 2.69× (2.67–2.72) | 2.41× (2.38–2.44) | 0.95× (0.92–0.98) | 1.36× (1.35–1.37) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.031 s | 631 | 5.5 | 3.08× (3.01–3.15) | 3.29× (3.27–3.32) | 4.21× (4.18–4.25) | 4.20× (4.15–4.24) | 4.55× (4.52–4.59) | 2.80× (2.76–2.84) | 2.31× (2.29–2.33) | 2.23× (2.19–2.27) | 3.34× (3.20–3.47) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 910 | 7.2 | 2.36× (2.27–2.44) | 2.90× (2.79–3.01) | 4.23× (4.16–4.30) | 3.50× (3.40–3.60) | 5.05× (4.92–5.19) | 4.01× (3.94–4.08) | 3.31× (3.25–3.37) | 3.20× (3.14–3.27) | 4.78× (4.58–4.99) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 802 | 14.0 | 1.90× (1.83–1.97) | 2.03× (1.87–2.20) | 3.10× (2.96–3.25) | 2.27× (2.12–2.43) | 4.10× (3.95–4.26) | 3.53× (3.40–3.66) | 2.91× (2.81–3.02) | 2.82× (2.73–2.91) | 4.21× (4.01–4.43) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.120 s | 66 | 49.8 | 1.50× (1.49–1.51) | 2.97× (2.95–3.00) | 2.68× (2.66–2.71) | 2.76× (2.74–2.78) | 3.15× (3.13–3.17) | 3.45× (3.42–3.47) | 3.54× (3.51–3.57) | 1.35× (1.33–1.36) | 1.58× (1.55–1.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 111 | 55.0 | 1.47× (1.44–1.49) | 2.89× (2.80–2.97) | 2.72× (2.66–2.79) | 3.49× (3.39–3.59) | 3.34× (3.27–3.41) | 5.78× (5.66–5.90) | 5.93× (5.84–6.01) | 2.26× (2.21–2.30) | 2.65× (2.59–2.71) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.058 s | 138 | 73.4 | 1.57× (1.53–1.61) | 2.53× (2.46–2.60) | 2.51× (2.44–2.58) | 3.05× (2.97–3.13) | 3.37× (3.28–3.46) | 7.12× (6.97–7.28) | 7.31× (7.13–7.49) | 2.78× (2.71–2.85) | 3.26× (3.16–3.37) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.134 s | 71 | 46.1 | 1.60× (1.57–1.63) | 3.33× (3.29–3.37) | 2.79× (2.76–2.82) | 2.88× (2.85–2.90) | 3.39× (3.29–3.50) | 3.96× (3.91–4.02) | 4.35× (4.32–4.38) | 1.56× (1.54–1.58) | 1.85× (1.83–1.87) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.082 s | 118 | 52.0 | 1.48× (1.40–1.56) | 3.02× (2.90–3.15) | 2.70× (2.60–2.82) | 3.80× (3.56–4.05) | 3.37× (3.23–3.52) | 6.52× (6.25–6.79) | 7.15× (6.87–7.45) | 2.56× (2.44–2.68) | 3.05× (2.90–3.19) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 143 | 72.3 | 1.63× (1.60–1.66) | 2.70× (2.64–2.76) | 2.62× (2.54–2.70) | 3.45× (3.40–3.50) | 3.26× (3.19–3.33) | 7.98× (7.84–8.12) | 8.76× (8.61–8.91) | 3.14× (3.07–3.21) | 3.73× (3.65–3.81) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 877 | 4.4 | 0.79× (0.78–0.80) | 3.59× (3.52–3.66) | 5.22× (5.12–5.33) | 3.76× (3.67–3.85) | 8.16× (8.02–8.31) | 3.03× (2.98–3.08) | 2.78× (2.73–2.83) | 1.19× (1.17–1.21) | 1.81× (1.77–1.84) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 680 | 5.7 | 0.55× (0.54–0.56) | 2.80× (2.75–2.86) | 4.98× (4.75–5.23) | 2.94× (2.89–2.99) | 6.33× (6.21–6.44) | 2.36× (2.31–2.40) | 2.16× (2.12–2.21) | 0.93× (0.90–0.95) | 1.41× (1.38–1.43) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.016 s | 631 | 6.0 | 0.52× (0.51–0.53) | 2.62× (2.58–2.66) | 4.58× (4.38–4.80) | 2.75× (2.72–2.79) | 5.87× (5.76–5.99) | 2.20× (2.16–2.24) | 2.02× (1.99–2.05) | 0.86× (0.84–0.88) | 1.31× (1.29–1.33) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.061 s | 260 | 12.9 | 2.54× (2.50–2.58) | 4.94× (4.86–5.03) | 5.33× (5.26–5.40) | 5.40× (5.34–5.46) | 5.56× (5.48–5.63) | 6.09× (6.02–6.16) | 5.76× (5.68–5.84) | 1.91× (1.87–1.94) | 2.37× (2.33–2.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.047 s | 337 | 18.1 | 1.76× (1.64–1.90) | 3.62× (3.27–4.02) | 4.11× (3.78–4.47) | 4.36× (4.01–4.74) | 4.36× (4.02–4.73) | 7.56× (6.97–8.20) | 7.16× (6.61–7.75) | 2.37× (2.18–2.57) | 2.94× (2.70–3.20) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.042 s | 383 | 29.3 | 1.77× (1.71–1.84) | 2.68× (2.58–2.78) | 3.67× (3.56–3.78) | 3.69× (3.58–3.81) | 4.03× (3.89–4.18) | 8.87× (8.63–9.11) | 8.39× (8.16–8.63) | 2.78× (2.70–2.86) | 3.45× (3.35–3.55) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.21× (4.15–4.26) | 9.44× (9.37–9.52) | 9.91× (9.81–10.02) | 10.59× (10.51–10.68) | 9.52× (9.47–9.56) | 10.38× (10.34–10.42) | 9.73× (9.66–9.81) | 3.10× (3.08–3.11) | 3.57× (3.54–3.60) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.19× (3.16–3.23) | 7.09× (7.04–7.14) | 7.51× (7.42–7.61) | 8.13× (8.03–8.22) | 6.99× (6.91–7.06) | 7.50× (7.44–7.56) | 7.03× (6.95–7.11) | 2.24× (2.21–2.26) | 2.58× (2.55–2.61) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.95× (4.83–5.08) | 8.29× (8.05–8.54) | 8.98× (8.79–9.17) | 9.24× (9.03–9.46) | 8.23× (8.05–8.40) | 7.28× (7.11–7.44) | 6.82× (6.66–6.99) | 2.17× (2.12–2.22) | 2.50× (2.45–2.56) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.69–0.72) | 3.64× (3.56–3.72) | 4.55× (4.45–4.65) | 3.72× (3.64–3.80) | 6.41× (6.27–6.56) | 3.11× (3.04–3.18) | 2.79× (2.73–2.86) | 1.16× (1.12–1.20) | 1.19× (1.15–1.24) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.60) | 2.87× (2.81–2.93) | 5.06× (4.97–5.14) | 3.09× (3.03–3.14) | 5.18× (5.09–5.27) | 2.55× (2.50–2.60) | 2.29× (2.24–2.33) | 0.95× (0.92–0.98) | 0.98× (0.95–1.00) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.55–0.56) | 3.07× (3.02–3.11) | 4.95× (4.89–5.01) | 3.01× (2.98–3.04) | 5.05× (4.97–5.13) | 2.49× (2.46–2.51) | 2.23× (2.21–2.26) | 0.93× (0.90–0.96) | 0.95× (0.93–0.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.88–3.02) | 3.03× (3.01–3.06) | 3.84× (3.81–3.87) | 4.00× (3.96–4.04) | 4.33× (4.30–4.37) | 2.68× (2.65–2.72) | 2.23× (2.21–2.25) | 2.16× (2.12–2.20) | 2.98× (2.87–3.10) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.33× (2.30–2.36) | 2.59× (2.53–2.64) | 3.18× (3.12–3.24) | 3.23× (3.19–3.27) | 3.48× (3.44–3.52) | 2.05× (2.03–2.08) | 1.70× (1.68–1.73) | 1.65× (1.62–1.68) | 2.28× (2.21–2.36) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.06× (1.95–2.18) | 1.79× (1.69–1.89) | 2.25× (2.12–2.38) | 2.08× (1.97–2.20) | 2.15× (2.04–2.26) | 1.05× (0.99–1.10) | 0.87× (0.82–0.91) | 0.84× (0.79–0.89) | 1.16× (1.10–1.22) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.48–1.51) | 2.90× (2.88–2.92) | 2.61× (2.57–2.64) | 2.73× (2.71–2.75) | 3.11× (3.10–3.13) | 3.41× (3.38–3.43) | 3.50× (3.46–3.53) | 1.34× (1.33–1.35) | 1.51× (1.50–1.53) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.42–1.45) | 2.76× (2.72–2.80) | 2.46× (2.43–2.49) | 3.26× (3.22–3.30) | 2.89× (2.85–2.92) | 3.09× (3.04–3.13) | 3.17× (3.13–3.21) | 1.21× (1.20–1.23) | 1.37× (1.36–1.38) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.69× (1.65–1.74) | 2.66× (2.61–2.70) | 2.14× (2.10–2.18) | 2.94× (2.91–2.98) | 2.79× (2.75–2.82) | 2.31× (2.28–2.34) | 2.37× (2.33–2.41) | 0.91× (0.89–0.92) | 1.02× (1.01–1.04) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.59× (1.56–1.62) | 3.25× (3.22–3.28) | 2.72× (2.69–2.75) | 2.85× (2.82–2.87) | 3.36× (3.25–3.47) | 3.92× (3.86–3.97) | 4.30× (4.26–4.33) | 1.55× (1.53–1.57) | 1.80× (1.78–1.81) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.48× (1.41–1.55) | 3.02× (2.89–3.15) | 2.49× (2.39–2.59) | 3.54× (3.38–3.71) | 3.00× (2.88–3.11) | 3.45× (3.30–3.60) | 3.78× (3.63–3.94) | 1.36× (1.30–1.43) | 1.58× (1.52–1.65) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.71× (1.64–1.79) | 2.86× (2.82–2.91) | 2.19× (2.15–2.23) | 3.12× (3.07–3.16) | 2.84× (2.79–2.89) | 2.51× (2.49–2.52) | 2.75× (2.72–2.78) | 0.99× (0.97–1.01) | 1.15× (1.14–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.82–0.84) | 3.16× (3.11–3.22) | 4.17× (4.10–4.24) | 3.34× (3.26–3.41) | 7.08× (6.96–7.21) | 2.72× (2.68–2.76) | 2.52× (2.47–2.56) | 1.16× (1.14–1.18) | 1.18× (1.13–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.58–0.61) | 2.38× (2.33–2.42) | 4.10× (4.02–4.18) | 2.63× (2.59–2.67) | 5.40× (5.29–5.51) | 2.07× (2.03–2.11) | 1.92× (1.88–1.95) | 0.88× (0.86–0.91) | 0.90× (0.86–0.94) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.55–0.56) | 2.50× (2.45–2.55) | 3.92× (3.83–4.01) | 2.55× (2.51–2.58) | 5.17× (5.07–5.28) | 1.99× (1.95–2.03) | 1.84× (1.81–1.87) | 0.85× (0.83–0.87) | 0.86× (0.82–0.90) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.49× (2.45–2.53) | 4.74× (4.67–4.80) | 5.14× (5.07–5.21) | 5.26× (5.20–5.32) | 5.41× (5.34–5.47) | 5.92× (5.85–6.00) | 5.61× (5.53–5.69) | 1.88× (1.85–1.91) | 2.26× (2.23–2.29) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.90× (1.85–1.95) | 3.57× (3.49–3.66) | 3.94× (3.85–4.03) | 4.31× (4.22–4.41) | 3.98× (3.91–4.06) | 4.23× (4.15–4.32) | 4.01× (3.93–4.09) | 1.34× (1.31–1.37) | 1.61× (1.57–1.65) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.83× (1.75–1.90) | 2.80× (2.73–2.87) | 3.08× (2.99–3.18) | 3.20× (3.13–3.27) | 3.12× (3.00–3.24) | 2.63× (2.57–2.68) | 2.49× (2.44–2.54) | 0.83× (0.81–0.85) | 1.00× (0.98–1.02) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.50× (0.47–0.53) | 1.69× (1.68–1.69) | 1.36× (1.36–1.37) | 19.06× (18.98–19.14) | 0.47× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.37× (0.35–0.38) | 0.50× (0.44–0.57) | 0.75× (0.72–0.78) | 0.63× (0.61–0.65) | 5.93× (5.74–6.12) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.86) | 1.62× (1.44–1.83) | 1.50× (1.47–1.52) | 1.33× (1.31–1.36) | 8.73× (8.60–8.85) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.92) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.93× (0.93–0.93) | 4.80× (4.78–4.81) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.94) | 0.92× (0.92–0.93) | 4.79× (4.77–4.80) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.57× (0.56–0.57) | 2.18× (2.17–2.19) | 0.87× (0.86–0.87) | 10.28× (10.25–10.31) | 0.86× (0.85–0.87) | 0.88× (0.87–0.89) | 0.95× (0.94–0.96) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.73) | 0.77× (0.72–0.84) | 1.69× (1.66–1.71) | 0.86× (0.84–0.89) | 6.11× (6.02–6.20) | 0.51× (0.50–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.68× (0.64–0.71) | 0.76× (0.70–0.82) | 1.22× (1.17–1.27) | 0.77× (0.73–0.81) | 3.60× (3.44–3.76) | 0.29× (0.28–0.30) | 0.30× (0.28–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.75–0.76) | 5.28× (5.27–5.29) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.57× (0.55–0.58) | 0.42× (0.38–0.46) | 1.00× (0.98–1.02) | 0.79× (0.77–0.82) | 3.46× (3.39–3.53) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.73× (0.71–0.74) | 0.51× (0.51–0.52) | 0.97× (0.97–0.98) | 0.92× (0.91–0.93) | 2.84× (2.82–2.87) | 0.18× (0.17–0.18) | 0.18× (0.18–0.18) | 0.27× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.32× (5.31–5.34) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.54) | 0.40× (0.38–0.43) | 0.91× (0.90–0.93) | 0.77× (0.74–0.81) | 3.14× (3.09–3.20) | 0.20× (0.20–0.21) | 0.21× (0.20–0.21) | 0.31× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.66× (0.64–0.67) | 0.53× (0.50–0.56) | 0.87× (0.86–0.89) | 0.89× (0.87–0.92) | 2.52× (2.48–2.56) | 0.16× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.24× (0.24–0.24) | 1.27× (1.26–1.27) | 0.91× (0.91–0.92) | 6.32× (6.29–6.35) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.84× (1.84–1.85) | 0.90× (0.90–0.91) | 6.11× (6.10–6.12) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.90× (0.89–0.90) | 6.07× (6.04–6.09) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.14× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.43) | 1.52× (1.52–1.53) | 0.74× (0.73–0.74) | 7.04× (7.01–7.06) | 0.44× (0.44–0.45) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.51–0.53) | 0.50× (0.46–0.53) | 1.18× (1.14–1.22) | 0.79× (0.77–0.81) | 3.85× (3.77–3.93) | 0.24× (0.24–0.25) | 0.25× (0.24–0.26) | 0.37× (0.36–0.38) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.52× (0.50–0.53) | 0.51× (0.47–0.55) | 0.93× (0.91–0.95) | 0.77× (0.75–0.79) | 2.38× (2.32–2.44) | 0.14× (0.14–0.15) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 568 | 1.77 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 770 | 2.45 | 1.38× (1.37–1.40) | 66% | 1.04× (1.03–1.05) | 1.05× (1.03–1.07) |
| 4: all 4 CPUs, sharing SMT siblings | 1,366 | 2.55 | 1.43× (1.40–1.46) | 60% | 1.25× (1.24–1.27) | 1.68× (1.66–1.70) |

**Best:** mibz2 at 4 threads (1,366 MB/s); lbzip2 at 4 threads (186 MB/s); pbz2 at 4 threads (282 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 1.25, lbzip2 1t 0.09, lbzip2 2t 0.34, lbzip2 4t 0.56, pbz2 1t 0.00, pbz2 2t 0.31, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 15%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.38 | 0.02 | 0.08 | 0.153 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3246 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m02s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.2% |
| MTF + RLE2 | 1.52 | 17.6% |
| T-vector build | 1.53 | 17.8% |
| walk (the one each build uses) | 4.48 | 52.0% |
| of which: segment assembly | 0.16 | 1.9% |
| RLE1 | 0.13 | 1.5% |
| CRC | 0.26 | 3.0% |
| **total** | 8.62 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.484 | 1.301 | (in its total) | 2.69× (2.68–2.69) |  |
| walk | 1.252 | 2.687 | (in its total) | 2.15× (2.13–2.16) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.051 | 0.056 | (in its total) | 1.10× (1.07–1.13) |  |
| inverse BWT, total | 1.787 | 4.044 | 3.336 | 2.26× (2.25–2.27) | 1.87× (1.85–1.88) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m42s ± 6m28s |
| 4 threads | 22m29s ± 3m11s |
| 4 threads, the sample's overlap gap as a fixed cost | 13m45s ± 1m58s |
| the scanner alone (its serial part) | 7m34s ± 26.3s |
| the workers alone, over 4 | 13m45s ± 1m58s |

At 4 threads the workers bound it. Per byte: the scanner 4.4 ns a byte of bz2, the workers 1.80 ns a byte of output at 4 threads (CPU, summed over them), 1.51 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3246.3 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

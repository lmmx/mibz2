# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4151/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d7c4a07`](<https://github.com/lmmx/mibz2/commit/d7c4a0733fdb5ce0b351142e24c10587190ae6ee>) (2026-12-27).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52039303667>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.299 s | 701 | 4.4 | 5.26× (5.21–5.32) | 11.79× (11.66–11.92) | 12.59× (12.39–12.78) | 14.13× (13.95–14.31) | 12.63× (12.48–12.78) | 13.52× (13.34–13.71) | 12.86× (12.69–13.03) | 4.09× (4.05–4.13) | 3.81× (3.77–3.86) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.162 s | 1,293 | 4.4 | 5.57× (5.23–5.94) | 11.75× (11.29–12.23) | 13.82× (13.35–14.31) | 14.03× (13.61–14.46) | 12.40× (12.09–12.72) | 24.86× (24.19–25.55) | 23.64× (23.05–24.24) | 7.52× (7.33–7.71) | 7.01× (6.84–7.18) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.125 s | 1,681 | 6.1 | 6.12× (6.02–6.22) | 10.60× (10.39–10.82) | 11.87× (11.66–12.10) | 12.13× (11.86–12.41) | 11.90× (11.62–12.20) | 32.36× (31.74–33.00) | 30.78× (30.20–31.36) | 9.79× (9.62–9.96) | 9.13× (8.94–9.31) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,090 | 3.0 | 0.64× (0.63–0.66) | 3.87× (3.82–3.92) | 4.93× (4.86–4.99) | 4.26× (4.20–4.32) | 6.95× (6.81–7.10) | 3.16× (3.11–3.22) | 3.14× (3.08–3.19) | 1.24× (1.21–1.27) | 1.12× (1.10–1.14) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.021 s | 962 | 3.5 | 0.55× (0.54–0.56) | 3.02× (2.91–3.12) | 5.84× (5.68–5.99) | 3.80× (3.70–3.91) | 6.20× (6.04–6.36) | 2.82× (2.74–2.91) | 2.80× (2.74–2.86) | 1.11× (1.07–1.14) | 1.00× (0.98–1.03) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.021 s | 943 | 3.5 | 0.54× (0.53–0.55) | 2.95× (2.83–3.07) | 5.69× (5.56–5.83) | 3.72× (3.63–3.81) | 6.05× (5.92–6.18) | 2.75× (2.70–2.81) | 2.73× (2.69–2.77) | 1.08× (1.06–1.09) | 0.98× (0.96–0.99) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.034 s | 584 | 5.5 | 3.17× (3.14–3.21) | 3.78× (3.69–3.88) | 4.44× (4.37–4.52) | 5.00× (4.93–5.06) | 5.46× (5.40–5.52) | 4.07× (4.02–4.13) | 3.34× (3.31–3.37) | 2.34× (2.31–2.37) | 2.42× (2.40–2.45) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 916 | 6.7 | 2.61× (2.42–2.82) | 3.30× (3.02–3.62) | 4.55× (4.16–4.98) | 4.29× (4.02–4.57) | 5.72× (5.41–6.05) | 6.15× (5.77–6.56) | 5.04× (4.75–5.35) | 3.53× (3.30–3.78) | 3.66× (3.44–3.89) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 895 | 12.3 | 2.30× (2.22–2.38) | 2.41× (2.32–2.50) | 3.33× (3.22–3.44) | 2.89× (2.77–3.02) | 4.83× (4.68–5.00) | 6.25× (6.03–6.48) | 5.12× (4.95–5.30) | 3.59× (3.47–3.71) | 3.72× (3.60–3.84) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.124 s | 64 | 47.9 | 1.57× (1.55–1.58) | 3.15× (3.11–3.18) | 2.78× (2.75–2.81) | 2.93× (2.90–2.96) | 3.22× (3.19–3.24) | 3.65× (3.61–3.68) | 3.73× (3.70–3.76) | 1.51× (1.49–1.52) | 1.52× (1.49–1.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.071 s | 113 | 51.0 | 1.58× (1.55–1.60) | 3.17× (3.11–3.23) | 3.01× (2.97–3.06) | 3.99× (3.87–4.11) | 3.56× (3.50–3.62) | 6.41× (6.33–6.50) | 6.55× (6.46–6.64) | 2.65× (2.61–2.70) | 2.68× (2.63–2.72) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.060 s | 134 | 70.5 | 1.67× (1.62–1.73) | 2.92× (2.83–3.02) | 2.77× (2.69–2.85) | 3.56× (3.42–3.69) | 3.50× (3.39–3.63) | 7.56× (7.37–7.75) | 7.72× (7.50–7.94) | 3.13× (3.03–3.23) | 3.15× (3.06–3.25) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.143 s | 67 | 45.9 | 1.57× (1.54–1.60) | 3.49× (3.43–3.55) | 2.88× (2.82–2.94) | 3.05× (2.99–3.11) | 3.42× (3.34–3.50) | 4.29× (4.18–4.41) | 4.52× (4.40–4.65) | 1.71× (1.67–1.74) | 1.73× (1.69–1.77) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.078 s | 122 | 48.2 | 1.56× (1.53–1.60) | 3.49× (3.41–3.58) | 3.07× (2.99–3.14) | 4.38× (4.25–4.50) | 3.71× (3.66–3.76) | 7.81× (7.62–7.99) | 8.22× (8.02–8.43) | 3.10× (3.05–3.16) | 3.15× (3.09–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 144 | 67.5 | 1.72× (1.67–1.78) | 3.26× (3.14–3.39) | 2.90× (2.82–2.99) | 4.01× (3.87–4.16) | 3.52× (3.42–3.63) | 9.24× (8.99–9.50) | 9.73× (9.48–10.00) | 3.67× (3.56–3.79) | 3.73× (3.59–3.87) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.011 s | 877 | 4.0 | 0.75× (0.74–0.76) | 3.59× (3.55–3.63) | 5.10× (4.84–5.38) | 3.89× (3.82–3.96) | 8.27× (7.89–8.66) | 2.90× (2.86–2.94) | 2.91× (2.85–2.96) | 1.23× (1.21–1.26) | 1.81× (1.79–1.83) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.014 s | 712 | 5.0 | 0.55× (0.53–0.56) | 3.02× (2.84–3.20) | 5.09× (5.00–5.17) | 3.23× (3.16–3.30) | 6.72× (6.66–6.78) | 2.38× (2.34–2.42) | 2.38× (2.34–2.43) | 1.01× (0.99–1.03) | 1.48× (1.46–1.51) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.014 s | 694 | 5.0 | 0.53× (0.52–0.55) | 2.83× (2.78–2.88) | 4.88× (4.79–4.97) | 3.12× (3.03–3.21) | 6.39× (6.27–6.52) | 2.28× (2.23–2.33) | 2.28× (2.22–2.34) | 0.97× (0.95–0.99) | 1.42× (1.40–1.44) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.062 s | 256 | 12.2 | 2.32× (2.29–2.35) | 4.77× (4.71–4.83) | 5.38× (5.31–5.45) | 5.61× (5.55–5.67) | 5.69× (5.60–5.79) | 5.82× (5.75–5.89) | 5.75× (5.67–5.83) | 1.92× (1.89–1.94) | 1.91× (1.84–1.98) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.044 s | 362 | 16.1 | 1.89× (1.72–2.08) | 3.74× (3.57–3.92) | 4.77× (4.61–4.94) | 5.14× (4.85–5.44) | 4.94× (4.74–5.15) | 8.13× (7.80–8.47) | 8.03× (7.74–8.33) | 2.68× (2.57–2.79) | 2.66× (2.53–2.81) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.037 s | 423 | 24.9 | 1.94× (1.86–2.03) | 3.17× (3.02–3.32) | 4.10× (3.96–4.24) | 4.57× (4.30–4.85) | 4.62× (4.48–4.77) | 9.59× (9.25–9.95) | 9.47× (9.13–9.82) | 3.16× (3.04–3.28) | 3.14× (3.02–3.27) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.24× (5.18–5.30) | 11.71× (11.58–11.84) | 12.50× (12.31–12.69) | 14.05× (13.88–14.24) | 12.56× (12.41–12.71) | 13.45× (13.27–13.63) | 12.79× (12.62–12.96) | 4.07× (4.03–4.12) | 3.78× (3.73–3.82) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 5.33× (5.27–5.38) | 12.11× (11.83–12.39) | 13.16× (13.02–13.31) | 14.73× (14.56–14.91) | 12.50× (12.37–12.63) | 13.20× (13.04–13.37) | 12.55× (12.42–12.69) | 4.00× (3.95–4.04) | 3.71× (3.67–3.75) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.49× (6.38–6.60) | 12.32× (12.15–12.50) | 12.59× (12.40–12.78) | 14.08× (13.87–14.29) | 12.53× (12.34–12.72) | 9.62× (9.50–9.74) | 9.15× (9.02–9.29) | 2.91× (2.87–2.96) | 2.70× (2.66–2.74) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.66–0.69) | 3.21× (3.16–3.25) | 4.38× (4.32–4.45) | 4.00× (3.94–4.05) | 6.47× (6.35–6.60) | 2.99× (2.94–3.04) | 2.96× (2.92–3.01) | 1.22× (1.20–1.25) | 1.01× (0.99–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.60) | 2.85× (2.79–2.91) | 5.04× (4.94–5.14) | 3.51× (3.41–3.60) | 5.66× (5.53–5.80) | 2.61× (2.54–2.69) | 2.59× (2.54–2.64) | 1.07× (1.04–1.10) | 0.88× (0.86–0.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 3.19× (3.15–3.24) | 5.06× (4.96–5.17) | 3.50× (3.42–3.58) | 5.60× (5.49–5.71) | 2.59× (2.54–2.64) | 2.57× (2.53–2.61) | 1.06× (1.04–1.07) | 0.87× (0.86–0.89) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.07× (3.03–3.11) | 3.53× (3.49–3.56) | 4.09× (4.06–4.12) | 4.80× (4.75–4.86) | 5.24× (5.20–5.29) | 3.93× (3.87–3.98) | 3.22× (3.20–3.25) | 2.27× (2.25–2.30) | 2.20× (2.17–2.24) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.67× (2.60–2.74) | 3.06× (3.01–3.11) | 3.60× (3.54–3.66) | 4.04× (3.94–4.15) | 4.37× (4.30–4.43) | 3.21× (3.13–3.28) | 2.63× (2.58–2.68) | 1.86× (1.81–1.91) | 1.80× (1.76–1.84) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.38× (2.30–2.45) | 2.07× (2.01–2.14) | 2.50× (2.44–2.56) | 2.51× (2.43–2.59) | 2.62× (2.52–2.73) | 1.76× (1.70–1.82) | 1.45× (1.41–1.48) | 1.02× (0.98–1.06) | 0.99× (0.95–1.02) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.56× (1.54–1.58) | 3.09× (3.06–3.12) | 2.71× (2.69–2.73) | 2.90× (2.87–2.93) | 3.19× (3.16–3.21) | 3.61× (3.58–3.65) | 3.69× (3.66–3.72) | 1.50× (1.49–1.52) | 1.46× (1.45–1.48) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.53× (1.51–1.56) | 3.08× (3.03–3.13) | 2.71× (2.67–2.75) | 3.64× (3.58–3.70) | 3.09× (3.05–3.13) | 3.40× (3.34–3.45) | 3.47× (3.42–3.52) | 1.41× (1.39–1.43) | 1.38× (1.36–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.82× (1.77–1.88) | 3.11× (3.02–3.20) | 2.55× (2.48–2.62) | 3.39× (3.26–3.54) | 3.01× (2.93–3.10) | 2.45× (2.40–2.51) | 2.50× (2.44–2.57) | 1.02× (0.99–1.05) | 0.99× (0.97–1.02) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.53–1.60) | 3.43× (3.37–3.50) | 2.83× (2.77–2.89) | 3.03× (2.97–3.09) | 3.39× (3.31–3.47) | 4.25× (4.14–4.37) | 4.48× (4.36–4.60) | 1.70× (1.66–1.73) | 1.69× (1.66–1.72) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.55× (1.54–1.57) | 3.46× (3.42–3.50) | 2.83× (2.80–2.86) | 3.98× (3.92–4.04) | 3.30× (3.26–3.33) | 4.06× (3.99–4.13) | 4.28× (4.20–4.36) | 1.62× (1.60–1.64) | 1.61× (1.60–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.91× (1.85–1.96) | 3.54× (3.46–3.61) | 2.59× (2.53–2.65) | 3.73× (3.65–3.82) | 3.16× (3.09–3.24) | 2.90× (2.82–3.00) | 3.06× (2.96–3.16) | 1.16× (1.14–1.18) | 1.16× (1.12–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.78× (0.77–0.80) | 2.86× (2.81–2.90) | 4.09× (4.04–4.14) | 3.54× (3.49–3.60) | 7.40× (7.05–7.76) | 2.67× (2.64–2.70) | 2.68× (2.63–2.73) | 1.21× (1.19–1.24) | 0.96× (0.95–0.97) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.57–0.61) | 2.40× (2.21–2.61) | 4.14× (4.07–4.22) | 2.94× (2.87–3.01) | 5.89× (5.84–5.95) | 2.14× (2.10–2.18) | 2.15× (2.10–2.19) | 0.97× (0.95–0.99) | 0.77× (0.76–0.78) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.55–0.58) | 2.58× (2.51–2.64) | 4.02× (3.93–4.10) | 2.90× (2.81–2.99) | 5.74× (5.62–5.86) | 2.10× (2.06–2.14) | 2.11× (2.05–2.16) | 0.95× (0.93–0.98) | 0.75× (0.73–0.78) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.26–2.32) | 4.59× (4.53–4.65) | 5.19× (5.13–5.25) | 5.49× (5.44–5.55) | 5.58× (5.49–5.67) | 5.70× (5.64–5.76) | 5.63× (5.55–5.71) | 1.89× (1.87–1.92) | 1.79× (1.76–1.83) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.85× (1.82–1.88) | 3.69× (3.62–3.76) | 4.31× (4.26–4.37) | 4.81× (4.72–4.90) | 4.34× (4.27–4.40) | 4.33× (4.24–4.41) | 4.27× (4.21–4.34) | 1.44× (1.41–1.47) | 1.36× (1.34–1.39) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.03× (1.98–2.08) | 3.25× (3.19–3.31) | 3.59× (3.52–3.66) | 3.91× (3.81–4.01) | 3.63× (3.56–3.70) | 2.81× (2.76–2.86) | 2.77× (2.72–2.82) | 0.93× (0.91–0.95) | 0.88× (0.87–0.90) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.42× (0.42–0.42) | 1.60× (1.59–1.60) | 1.29× (1.29–1.29) | 18.04× (17.98–18.09) | 0.45× (0.45–0.45) | 0.47× (0.46–0.48) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 27 MB | 0.71× (0.70–0.71) | 0.98× (0.82–1.16) | 1.44× (1.43–1.46) | 1.23× (1.21–1.25) | 11.52× (11.50–11.54) | 0.29× (0.28–0.29) | 0.30× (0.30–0.31) | 0.45× (0.45–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.87× (0.86–0.88) | 1.32× (1.15–1.52) | 1.52× (1.49–1.55) | 1.34× (1.31–1.38) | 8.94× (8.81–9.07) | 0.22× (0.22–0.22) | 0.23× (0.22–0.24) | 0.34× (0.34–0.35) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.92) | 0.92× (0.92–0.93) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.00–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.76–4.79) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.00–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.54× (0.52–0.56) | 2.15× (2.14–2.16) | 0.85× (0.85–0.86) | 10.16× (10.13–10.19) | 0.84× (0.84–0.85) | 0.88× (0.88–0.89) | 0.95× (0.95–0.96) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.72) | 0.65× (0.61–0.69) | 1.67× (1.65–1.70) | 0.86× (0.85–0.87) | 6.12× (6.07–6.18) | 0.51× (0.50–0.51) | 0.53× (0.52–0.53) | 0.57× (0.57–0.58) | 0.28× (0.28–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.69–0.70) | 0.75× (0.72–0.79) | 1.23× (1.21–1.25) | 0.77× (0.75–0.79) | 3.68× (3.63–3.73) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 0.33× (0.33–0.34) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.76× (0.75–0.76) | 5.30× (5.28–5.31) | 0.35× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.53–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 33 MB | 0.59× (0.58–0.60) | 0.45× (0.41–0.49) | 1.05× (1.04–1.06) | 0.82× (0.78–0.86) | 3.65× (3.61–3.70) | 0.24× (0.23–0.24) | 0.25× (0.25–0.25) | 0.37× (0.36–0.37) | 0.19× (0.18–0.19) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.67× (0.66–0.68) | 0.49× (0.48–0.49) | 0.92× (0.91–0.93) | 0.86× (0.84–0.88) | 2.70× (2.67–2.73) | 0.17× (0.17–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.86–0.86) | 5.33× (5.31–5.35) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 36 MB | 0.54× (0.54–0.55) | 0.42× (0.39–0.46) | 0.96× (0.94–0.98) | 0.82× (0.79–0.85) | 3.31× (3.24–3.39) | 0.21× (0.21–0.22) | 0.22× (0.21–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.63–0.66) | 0.51× (0.48–0.54) | 0.86× (0.84–0.88) | 0.87× (0.85–0.89) | 2.49× (2.44–2.54) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.24× (0.23–0.25) | 1.25× (1.25–1.26) | 0.91× (0.90–0.91) | 6.28× (6.26–6.30) | 0.42× (0.42–0.42) | 0.44× (0.44–0.45) | 1.08× (1.07–1.08) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.90× (0.89–0.90) | 6.07× (6.05–6.09) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.82–1.83) | 0.90× (0.89–0.90) | 6.06× (6.05–6.08) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.41× (0.41–0.42) | 1.50× (1.49–1.51) | 0.72× (0.71–0.73) | 6.97× (6.94–7.01) | 0.44× (0.44–0.44) | 0.46× (0.45–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.50–0.54) | 0.46× (0.42–0.51) | 1.16× (1.12–1.21) | 0.82× (0.78–0.86) | 3.86× (3.72–4.00) | 0.24× (0.24–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.51–0.55) | 0.53× (0.50–0.57) | 0.95× (0.92–0.98) | 0.81× (0.77–0.84) | 2.47× (2.40–2.54) | 0.15× (0.15–0.16) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 701 | 1.44 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,293 | 1.46 | 1.02× (1.00–1.04) | 92% | 1.05× (1.04–1.07) | 1.04× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,681 | 1.99 | 1.40× (1.37–1.42) | 60% | 1.47× (1.46–1.48) | 1.73× (1.71–1.75) |

**Best:** mibz2 at 4 threads (1,681 MB/s); lbzip2 at 4 threads (160 MB/s); pbz2 at 4 threads (275 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 1.02, mibz2 4t 1.22, lbzip2 1t 0.04, lbzip2 2t 0.27, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.38. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 17%, mibz2 4t 16%, lbzip2 2t 2%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.28 | 0.02 | 0.07 | 0.125 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3044 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m03s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.74 | 7.8% |
| MTF + RLE2 | 1.64 | 17.2% |
| T-vector build | 1.60 | 16.8% |
| walk (the one each build uses) | 5.23 | 54.9% |
| of which: segment assembly | 0.28 | 2.9% |
| RLE1 | 0.18 | 1.9% |
| CRC | 0.14 | 1.4% |
| **total** | 9.53 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.507 | 1.323 | (in its total) | 2.61× (2.60–2.62) |  |
| walk | 1.606 | 3.112 | (in its total) | 1.94× (1.93–1.94) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.089 | 0.082 | (in its total) | 0.92× (0.92–0.93) |  |
| inverse BWT, total | 2.202 | 4.519 | 2.393 | 2.05× (2.04–2.06) | 1.09× (1.08–1.09) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 43m17s ± 5m01s |
| 4 threads | 18m05s ± 2m34s |
| 4 threads, the sample's overlap gap as a fixed cost | 10m13s ± 1m27s |
| the scanner alone (its serial part) | 7m43s ± 30.2s |
| the workers alone, over 4 | 10m13s ± 1m27s |

At 4 threads the workers bound it. Per byte: the scanner 4.5 ns a byte of bz2, the workers 1.34 ns a byte of output at 4 threads (CPU, summed over them), 1.17 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3043.6 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

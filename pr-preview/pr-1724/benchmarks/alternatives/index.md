# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-1724/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d2d86de`](<https://github.com/lmmx/mibz2/commit/d2d86deef2b352ad6edb64915747732d5e16ede9>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46360212117>)

AMD EPYC 7763 64-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.466 s | 450 | 7.2 | 3.27× (3.25–3.29) | 7.43× (7.40–7.47) | 7.66× (7.61–7.71) | 8.31× (8.28–8.34) | 7.53× (7.50–7.57) | 8.15× (8.12–8.18) | 7.50× (7.46–7.53) | 2.43× (2.41–2.45) | 2.84× (2.82–2.86) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.267 s | 786 | 8.0 | 3.12× (2.98–3.27) | 6.77× (6.44–7.11) | 7.80× (7.42–8.21) | 7.72× (7.35–8.11) | 6.91× (6.58–7.26) | 13.80× (13.09–14.55) | 12.70× (12.04–13.39) | 4.11× (3.90–4.34) | 4.81× (4.58–5.04) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.217 s | 966 | 12.6 | 3.34× (3.28–3.41) | 5.10× (4.99–5.22) | 6.23× (6.08–6.39) | 5.69× (5.58–5.80) | 5.82× (5.72–5.92) | 17.39× (17.18–17.61) | 16.01× (15.79–16.23) | 5.19× (5.10–5.27) | 6.06× (5.95–6.17) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.018 s | 1,084 | 3.3 | 0.67× (0.66–0.68) | 4.18× (3.99–4.38) | 5.19× (5.01–5.38) | 3.97× (3.90–4.05) | 7.02× (6.89–7.15) | 3.28× (3.22–3.35) | 2.94× (2.88–3.00) | 1.14× (1.10–1.17) | 1.66× (1.63–1.70) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 926 | 4.0 | 0.54× (0.53–0.56) | 2.82× (2.74–2.89) | 6.01× (5.84–6.18) | 3.39× (3.30–3.47) | 5.87× (5.74–6.01) | 2.78× (2.71–2.86) | 2.49× (2.42–2.56) | 0.96× (0.93–0.99) | 1.41× (1.37–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.022 s | 911 | 4.0 | 0.54× (0.54–0.55) | 2.81× (2.77–2.85) | 5.97× (5.88–6.06) | 3.36× (3.31–3.41) | 5.90× (5.79–6.01) | 2.76× (2.72–2.80) | 2.47× (2.44–2.51) | 0.95× (0.93–0.98) | 1.40× (1.38–1.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 643 | 5.4 | 2.89× (2.85–2.92) | 3.34× (3.30–3.39) | 4.32× (4.21–4.43) | 4.22× (4.17–4.27) | 4.69× (4.63–4.76) | 2.83× (2.79–2.88) | 2.35× (2.32–2.37) | 2.24× (2.21–2.26) | 3.33× (3.29–3.37) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 938 | 7.0 | 2.44× (2.35–2.54) | 3.14× (2.84–3.46) | 4.39× (4.31–4.48) | 3.63× (3.55–3.72) | 5.34× (5.25–5.44) | 4.15× (4.07–4.24) | 3.44× (3.37–3.50) | 3.28× (3.21–3.34) | 4.88× (4.79–4.98) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.024 s | 827 | 13.3 | 2.04× (1.94–2.15) | 2.18× (2.05–2.32) | 3.15× (3.03–3.27) | 2.35× (2.22–2.49) | 4.36× (4.15–4.57) | 3.66× (3.49–3.85) | 3.03× (2.89–3.19) | 2.89× (2.75–3.04) | 4.31× (4.10–4.52) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.119 s | 67 | 49.0 | 1.51× (1.49–1.52) | 2.99× (2.97–3.01) | 2.68× (2.62–2.74) | 2.70× (2.68–2.73) | 3.17× (3.13–3.20) | 3.45× (3.43–3.48) | 3.41× (3.38–3.44) | 1.36× (1.35–1.38) | 1.55× (1.53–1.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.072 s | 111 | 55.2 | 1.47× (1.44–1.49) | 2.87× (2.80–2.93) | 2.70× (2.64–2.76) | 3.48× (3.41–3.56) | 3.38× (3.29–3.47) | 5.76× (5.64–5.88) | 5.68× (5.56–5.80) | 2.27× (2.24–2.31) | 2.58× (2.53–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.060 s | 134 | 74.3 | 1.54× (1.50–1.59) | 2.48× (2.43–2.54) | 2.39× (2.34–2.45) | 2.97× (2.90–3.05) | 3.36× (3.29–3.42) | 6.89× (6.77–7.02) | 6.80× (6.68–6.92) | 2.72× (2.66–2.78) | 3.09× (3.02–3.16) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.132 s | 73 | 45.2 | 1.62× (1.61–1.64) | 3.31× (3.29–3.34) | 2.80× (2.76–2.85) | 2.88× (2.86–2.91) | 3.42× (3.33–3.52) | 3.96× (3.93–3.99) | 4.18× (4.14–4.22) | 1.55× (1.53–1.57) | 1.87× (1.85–1.89) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.079 s | 122 | 51.0 | 1.50× (1.47–1.54) | 3.09× (2.98–3.20) | 2.71× (2.64–2.79) | 3.85× (3.71–4.00) | 3.42× (3.32–3.53) | 6.54× (6.40–6.69) | 6.91× (6.76–7.06) | 2.56× (2.50–2.62) | 3.09× (3.02–3.16) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.067 s | 144 | 72.2 | 1.64× (1.61–1.68) | 2.65× (2.59–2.71) | 2.53× (2.45–2.62) | 3.39× (3.30–3.49) | 3.28× (3.20–3.35) | 7.80× (7.61–8.00) | 8.24× (8.01–8.48) | 3.06× (2.96–3.16) | 3.69× (3.58–3.80) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 862 | 4.4 | 0.78× (0.77–0.79) | 3.61× (3.45–3.78) | 5.15× (5.08–5.22) | 3.66× (3.62–3.71) | 8.18× (8.08–8.28) | 2.96× (2.93–3.00) | 2.72× (2.68–2.75) | 1.18× (1.16–1.19) | 1.78× (1.76–1.80) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 669 | 5.8 | 0.55× (0.53–0.57) | 2.76× (2.73–2.80) | 5.10× (4.78–5.45) | 2.89× (2.86–2.93) | 6.58× (6.40–6.77) | 2.31× (2.28–2.34) | 2.12× (2.09–2.15) | 0.92× (0.90–0.94) | 1.39× (1.37–1.40) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 652 | 5.8 | 0.54× (0.53–0.55) | 2.69× (2.64–2.75) | 4.91× (4.69–5.13) | 2.82× (2.76–2.88) | 6.29× (6.17–6.42) | 2.25× (2.20–2.29) | 2.06× (2.02–2.10) | 0.89× (0.87–0.92) | 1.35× (1.32–1.38) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.060 s | 263 | 12.8 | 2.46× (2.36–2.56) | 4.83× (4.66–5.01) | 5.28× (5.10–5.47) | 5.28× (5.09–5.48) | 5.52× (5.32–5.71) | 5.98× (5.77–6.20) | 5.41× (5.22–5.60) | 1.86× (1.79–1.93) | 2.32× (2.24–2.41) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.046 s | 341 | 18.1 | 1.73× (1.58–1.90) | 3.44× (3.12–3.78) | 4.14× (3.77–4.55) | 4.31× (3.96–4.68) | 4.41× (4.06–4.79) | 7.49× (6.90–8.14) | 6.77× (6.24–7.35) | 2.33× (2.15–2.53) | 2.91× (2.68–3.16) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.041 s | 389 | 28.4 | 1.70× (1.59–1.82) | 2.60× (2.45–2.77) | 3.53× (3.31–3.76) | 3.63× (3.45–3.82) | 4.03× (3.85–4.23) | 8.80× (8.45–9.16) | 7.95× (7.64–8.27) | 2.73× (2.62–2.85) | 3.41× (3.28–3.55) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.26× (3.24–3.28) | 7.39× (7.36–7.42) | 7.62× (7.57–7.67) | 8.28× (8.25–8.31) | 7.50× (7.47–7.54) | 8.12× (8.09–8.15) | 7.47× (7.43–7.50) | 2.42× (2.40–2.44) | 2.82× (2.80–2.84) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.09× (3.08–3.11) | 6.99× (6.94–7.05) | 7.36× (7.31–7.40) | 8.10× (8.00–8.19) | 6.95× (6.90–6.99) | 7.36× (7.31–7.40) | 6.77× (6.74–6.80) | 2.20× (2.18–2.21) | 2.56× (2.54–2.57) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.15× (3.11–3.19) | 5.27× (5.21–5.33) | 5.63× (5.57–5.69) | 5.94× (5.87–6.02) | 5.35× (5.30–5.40) | 4.67× (4.64–4.71) | 4.30× (4.26–4.34) | 1.39× (1.38–1.41) | 1.62× (1.61–1.64) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.69–0.71) | 3.58× (3.52–3.65) | 4.49× (4.40–4.58) | 3.68× (3.61–3.75) | 6.42× (6.30–6.54) | 3.06× (3.00–3.12) | 2.75× (2.70–2.80) | 1.12× (1.09–1.15) | 1.15× (1.12–1.18) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.57–0.59) | 2.86× (2.79–2.92) | 5.08× (4.98–5.19) | 3.10× (3.03–3.17) | 5.28× (5.18–5.38) | 2.54× (2.48–2.60) | 2.28× (2.23–2.34) | 0.93× (0.90–0.96) | 0.95× (0.93–0.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.17× (3.13–3.21) | 5.11× (5.05–5.16) | 3.12× (3.08–3.16) | 5.35× (5.27–5.45) | 2.56× (2.53–2.59) | 2.30× (2.27–2.33) | 0.94× (0.92–0.96) | 0.96× (0.94–0.98) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.77× (2.74–2.80) | 3.07× (3.03–3.10) | 3.90× (3.78–4.02) | 4.03× (3.98–4.07) | 4.47× (4.42–4.52) | 2.72× (2.68–2.76) | 2.27× (2.24–2.29) | 2.16× (2.14–2.18) | 2.98× (2.95–3.01) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.34–2.39) | 2.69× (2.64–2.74) | 3.24× (3.20–3.28) | 3.31× (3.28–3.35) | 3.64× (3.60–3.68) | 2.11× (2.08–2.13) | 1.76× (1.74–1.78) | 1.68× (1.66–1.70) | 2.31× (2.29–2.34) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.17× (2.05–2.30) | 1.84× (1.76–1.93) | 2.35× (2.25–2.45) | 2.25× (2.17–2.34) | 2.29× (2.20–2.39) | 1.09× (1.06–1.13) | 0.91× (0.88–0.95) | 0.87× (0.84–0.90) | 1.20× (1.15–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.50× (1.48–1.51) | 2.89× (2.87–2.91) | 2.61× (2.57–2.65) | 2.67× (2.65–2.70) | 3.13× (3.10–3.17) | 3.41× (3.38–3.44) | 3.37× (3.34–3.39) | 1.36× (1.34–1.37) | 1.51× (1.50–1.52) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.42× (1.41–1.43) | 2.75× (2.71–2.79) | 2.42× (2.38–2.45) | 3.23× (3.18–3.27) | 2.86× (2.82–2.90) | 3.04× (3.00–3.08) | 3.00× (2.96–3.04) | 1.21× (1.20–1.22) | 1.35× (1.33–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.67× (1.65–1.70) | 2.55× (2.51–2.59) | 2.06× (2.01–2.12) | 2.86× (2.82–2.91) | 2.75× (2.70–2.81) | 2.24× (2.21–2.27) | 2.21× (2.18–2.24) | 0.89× (0.88–0.91) | 0.99× (0.98–1.01) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.61× (1.60–1.63) | 3.26× (3.23–3.28) | 2.74× (2.70–2.78) | 2.85× (2.83–2.88) | 3.39× (3.29–3.48) | 3.91× (3.89–3.94) | 4.13× (4.10–4.17) | 1.54× (1.52–1.56) | 1.82× (1.80–1.84) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.51–1.53) | 3.07× (3.03–3.11) | 2.55× (2.53–2.58) | 3.59× (3.53–3.65) | 3.06× (3.03–3.09) | 3.48× (3.45–3.52) | 3.68× (3.63–3.72) | 1.37× (1.35–1.39) | 1.62× (1.60–1.64) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.76× (1.68–1.84) | 2.80× (2.76–2.85) | 2.14× (2.10–2.19) | 3.10× (3.03–3.17) | 2.85× (2.78–2.92) | 2.46× (2.42–2.50) | 2.60× (2.56–2.64) | 0.97× (0.95–0.99) | 1.14× (1.12–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.81× (0.80–0.82) | 3.12× (3.08–3.16) | 4.11× (4.04–4.18) | 3.27× (3.23–3.32) | 7.13× (7.04–7.22) | 2.68× (2.65–2.71) | 2.47× (2.43–2.51) | 1.15× (1.14–1.17) | 1.12× (1.08–1.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.57–0.61) | 2.44× (2.30–2.58) | 4.20× (4.00–4.40) | 2.60× (2.56–2.63) | 5.64× (5.49–5.80) | 2.04× (2.02–2.07) | 1.88× (1.85–1.91) | 0.88× (0.87–0.89) | 0.85× (0.83–0.88) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.58) | 2.53× (2.49–2.57) | 4.06× (3.99–4.14) | 2.60× (2.55–2.65) | 5.52× (5.42–5.62) | 2.03× (2.00–2.07) | 1.87× (1.84–1.91) | 0.88× (0.86–0.90) | 0.85× (0.82–0.88) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.41× (2.32–2.51) | 4.63× (4.47–4.80) | 5.05× (4.88–5.23) | 5.15× (4.97–5.33) | 5.37× (5.19–5.56) | 5.83× (5.62–6.04) | 5.27× (5.09–5.45) | 1.83× (1.77–1.90) | 2.22× (2.14–2.30) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.83× (1.79–1.87) | 3.52× (3.42–3.61) | 3.85× (3.76–3.94) | 4.28× (4.16–4.40) | 3.97× (3.88–4.05) | 4.16× (4.07–4.25) | 3.76× (3.67–3.86) | 1.31× (1.28–1.34) | 1.59× (1.55–1.62) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.69–1.87) | 2.71× (2.63–2.80) | 3.02× (2.91–3.13) | 3.19× (3.09–3.28) | 3.08× (3.01–3.15) | 2.62× (2.57–2.67) | 2.37× (2.33–2.41) | 0.82× (0.81–0.84) | 1.00× (0.98–1.02) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.32× (0.30–0.33) | 1.01× (1.01–1.02) | 0.81× (0.81–0.82) | 11.44× (11.42–11.47) | 0.27× (0.27–0.28) | 0.30× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.34–0.36) | 0.52× (0.45–0.61) | 0.72× (0.70–0.74) | 0.60× (0.58–0.62) | 5.69× (5.55–5.83) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.35–0.38) | 0.69× (0.59–0.81) | 0.64× (0.62–0.67) | 0.58× (0.55–0.61) | 3.78× (3.62–3.95) | 0.09× (0.09–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.20× (0.19–0.21) | 0.92× (0.92–0.93) | 0.92× (0.91–0.92) | 4.85× (4.85–4.86) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.96) | 0.92× (0.92–0.93) | 4.83× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.18× (0.17–0.18) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.58× (0.58–0.58) | 2.24× (2.24–2.25) | 0.88× (0.88–0.89) | 10.58× (10.54–10.61) | 0.86× (0.86–0.87) | 0.91× (0.91–0.92) | 0.98× (0.98–0.99) | 0.49× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.77× (0.70–0.84) | 1.73× (1.71–1.75) | 0.86× (0.85–0.88) | 6.24× (6.18–6.31) | 0.51× (0.50–0.51) | 0.54× (0.53–0.54) | 0.58× (0.57–0.59) | 0.29× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.65–0.71) | 0.78× (0.73–0.83) | 1.22× (1.17–1.27) | 0.75× (0.72–0.79) | 3.58× (3.44–3.74) | 0.28× (0.27–0.29) | 0.30× (0.29–0.31) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.17× (1.16–1.17) | 0.73× (0.73–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.50) | 0.39× (0.36–0.42) | 0.89× (0.86–0.91) | 0.70× (0.67–0.73) | 3.06× (2.97–3.15) | 0.19× (0.18–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.64–0.66) | 0.46× (0.45–0.46) | 0.88× (0.87–0.89) | 0.83× (0.82–0.84) | 2.55× (2.52–2.58) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.18) | 0.83× (0.82–0.83) | 5.17× (5.16–5.19) | 0.32× (0.32–0.32) | 0.35× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.48× (0.46–0.49) | 0.38× (0.36–0.40) | 0.85× (0.82–0.88) | 0.73× (0.70–0.76) | 2.92× (2.83–3.01) | 0.18× (0.17–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.48× (0.46–0.51) | 0.80× (0.79–0.81) | 0.80× (0.78–0.83) | 2.30× (2.27–2.33) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.24–0.25) | 1.29× (1.28–1.29) | 0.92× (0.92–0.92) | 6.42× (6.41–6.43) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.24) | 1.87× (1.86–1.87) | 0.90× (0.89–0.90) | 6.17× (6.16–6.19) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.89–0.90) | 6.17× (6.14–6.20) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.74× (0.73–0.74) | 7.06× (7.04–7.07) | 0.42× (0.42–0.43) | 0.46× (0.45–0.46) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 36 MB | 0.47× (0.45–0.49) | 0.45× (0.42–0.48) | 1.06× (1.02–1.11) | 0.72× (0.68–0.76) | 3.54× (3.39–3.70) | 0.21× (0.20–0.22) | 0.23× (0.22–0.24) | 0.35× (0.33–0.36) | 0.17× (0.16–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.50× (0.49–0.52) | 0.47× (0.43–0.51) | 0.91× (0.89–0.93) | 0.74× (0.70–0.77) | 2.33× (2.27–2.39) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 450 | 2.23 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 786 | 2.45 | 1.10× (1.10–1.11) | 85% | 1.04× (1.04–1.05) | 1.05× (1.04–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 966 | 3.89 | 1.74× (1.73–1.75) | 53% | 1.24× (1.22–1.26) | 1.68× (1.66–1.70) |

**Best:** mibz2 at 4 threads (966 MB/s); lbzip2 at 4 threads (188 MB/s); pbz2 at 4 threads (289 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.73, mibz2 4t 0.97, lbzip2 1t 0.09, lbzip2 2t 0.33, lbzip2 4t 0.55, pbz2 1t 0.00, pbz2 2t 0.32, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 10%, lbzip2 2t 4%, lbzip2 4t 5%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.65 | 0.02 | 0.09 | 0.217 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3244 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m00s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.5% |
| MTF + RLE2 | 1.58 | 18.9% |
| T-vector build | 1.54 | 18.4% |
| walk (the one each build uses) | 4.17 | 49.7% |
| of which: segment assembly | 0.15 | 1.8% |
| RLE1 | 0.12 | 1.5% |
| CRC | 0.26 | 3.1% |
| **total** | 8.38 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.482 | 1.339 | (in its total) | 2.78× (2.77–2.79) |  |
| walk | 1.210 | 2.652 | (in its total) | 2.20× (2.18–2.22) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.047 | 0.056 | (in its total) | 1.21× (1.19–1.24) |  |
| inverse BWT, total | 1.739 | 4.048 | 3.296 | 2.34× (2.32–2.35) | 1.90× (1.89–1.91) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h07m ± 8m16s |
| 4 threads | 31m44s ± 4m28s |
| 4 threads, the sample's overlap gap as a fixed cost | 23m34s ± 3m20s |
| the scanner alone (its serial part) | 8m44s ± 0.00s |
| the workers alone, over 4 | 23m34s ± 3m20s |

At 4 threads the workers bound it. Per byte: the scanner 5.1 ns a byte of bz2, the workers 3.09 ns a byte of output at 4 threads (CPU, summed over them), 1.93 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 7763 64-Core Processor, 4 cores, reported clock 3243.5 MHz (cycles a byte use it), flags avx2, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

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

The latest record: [`c5eff07`](<https://github.com/lmmx/mibz2/commit/c5eff07ab78c4aed7162714d9050f9421a71b76f>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46327313393>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.385 s | 545 | 6.8 | 3.23× (3.16–3.30) | 7.29× (7.15–7.43) | 7.56× (7.42–7.71) | 8.62× (8.50–8.75) | 7.66× (7.52–7.79) | 7.95× (7.76–8.14) | 7.59× (7.44–7.74) | 2.39× (2.36–2.41) | 2.66× (2.64–2.69) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.212 s | 988 | 7.3 | 3.32× (3.13–3.52) | 6.73× (6.40–7.08) | 7.88× (7.49–8.29) | 8.24× (7.83–8.68) | 7.22× (6.83–7.63) | 14.01× (13.28–14.79) | 13.37× (12.66–14.12) | 4.21× (3.98–4.45) | 4.70× (4.43–4.98) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.182 s | 1,152 | 11.8 | 3.35× (3.23–3.46) | 5.00× (4.77–5.25) | 6.06× (5.79–6.35) | 5.99× (5.77–6.23) | 5.82× (5.59–6.06) | 16.78× (16.19–17.40) | 16.02× (15.46–16.59) | 5.04× (4.87–5.21) | 5.63× (5.45–5.81) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.017 s | 1,187 | 3.4 | 0.64× (0.59–0.68) | 3.65× (3.58–3.72) | 4.86× (4.77–4.96) | 3.84× (3.77–3.92) | 6.77× (6.61–6.92) | 2.85× (2.79–2.90) | 2.85× (2.79–2.91) | 1.06× (1.03–1.09) | 2.11× (1.90–2.34) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.020 s | 1,002 | 4.2 | 0.48× (0.47–0.49) | 2.55× (2.48–2.62) | 5.10× (4.95–5.25) | 3.23× (3.14–3.31) | 5.58× (5.43–5.74) | 2.38× (2.31–2.45) | 2.38× (2.32–2.44) | 0.88× (0.85–0.92) | 1.76× (1.58–1.96) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.020 s | 983 | 4.2 | 0.48× (0.47–0.49) | 2.53× (2.46–2.60) | 5.08× (4.91–5.25) | 3.21× (3.13–3.29) | 5.60× (5.44–5.76) | 2.35× (2.29–2.41) | 2.35× (2.29–2.42) | 0.87× (0.84–0.91) | 1.74× (1.55–1.96) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.024 s | 817 | 4.9 | 3.01× (2.99–3.04) | 3.43× (3.33–3.55) | 4.24× (4.20–4.28) | 4.60× (4.51–4.69) | 5.13× (5.07–5.19) | 3.08× (3.04–3.13) | 2.53× (2.50–2.56) | 2.32× (2.29–2.35) | 3.42× (3.32–3.52) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.017 s | 1,170 | 6.4 | 2.50× (2.32–2.69) | 3.06× (2.93–3.20) | 4.91× (4.59–5.26) | 3.89× (3.75–4.05) | 5.64× (5.47–5.81) | 4.41× (4.24–4.60) | 3.62× (3.48–3.77) | 3.32× (3.18–3.48) | 4.89× (4.63–5.17) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,026 | 12.5 | 2.00× (1.91–2.09) | 2.08× (1.88–2.31) | 3.29× (3.14–3.44) | 2.28× (2.19–2.37) | 4.51× (4.35–4.69) | 3.86× (3.70–4.03) | 3.17× (3.05–3.30) | 2.91× (2.81–3.02) | 4.28× (4.07–4.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 47.5 | 1.52× (1.50–1.53) | 2.88× (2.84–2.92) | 2.62× (2.59–2.65) | 2.74× (2.71–2.77) | 3.10× (3.04–3.16) | 3.27× (3.23–3.31) | 3.42× (3.35–3.48) | 1.38× (1.34–1.41) | 1.53× (1.50–1.56) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 131 | 53.1 | 1.48× (1.42–1.55) | 2.81× (2.72–2.90) | 2.68× (2.59–2.77) | 3.48× (3.36–3.61) | 3.30× (3.22–3.39) | 5.48× (5.33–5.63) | 5.72× (5.54–5.91) | 2.30× (2.25–2.36) | 2.57× (2.48–2.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 164 | 68.1 | 1.53× (1.49–1.57) | 2.49× (2.42–2.56) | 2.44× (2.37–2.51) | 3.03× (2.98–3.09) | 3.40× (3.34–3.47) | 6.76× (6.65–6.86) | 7.06× (6.95–7.17) | 2.84× (2.78–2.91) | 3.17× (3.08–3.26) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.109 s | 88 | 42.7 | 1.67× (1.65–1.68) | 3.34× (3.29–3.39) | 2.90× (2.87–2.93) | 3.04× (2.98–3.10) | 3.44× (3.39–3.49) | 4.05× (3.99–4.12) | 4.42× (4.38–4.46) | 1.69× (1.66–1.72) | 1.98× (1.94–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.068 s | 142 | 48.8 | 1.44× (1.36–1.52) | 3.03× (2.83–3.24) | 2.69× (2.50–2.89) | 3.70× (3.44–3.99) | 3.24× (3.02–3.49) | 6.35× (6.01–6.70) | 6.92× (6.51–7.36) | 2.65× (2.49–2.81) | 3.10× (2.92–3.29) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 174 | 66.0 | 1.64× (1.58–1.71) | 2.67× (2.55–2.80) | 2.56× (2.48–2.64) | 3.56× (3.40–3.74) | 3.35× (3.25–3.45) | 8.06× (7.86–8.27) | 8.79× (8.57–9.03) | 3.36× (3.24–3.48) | 3.94× (3.85–4.03) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 966 | 4.5 | 0.72× (0.70–0.74) | 3.92× (3.82–4.01) | 4.90× (4.78–5.03) | 3.56× (3.46–3.65) | 7.87× (7.62–8.14) | 2.62× (2.52–2.73) | 2.65× (2.58–2.72) | 1.10× (1.06–1.13) | 1.97× (1.92–2.02) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 741 | 6.0 | 0.48× (0.47–0.49) | 2.28× (2.24–2.32) | 4.56× (4.47–4.64) | 2.77× (2.71–2.83) | 5.94× (5.83–6.06) | 2.02× (1.96–2.09) | 2.04× (2.01–2.08) | 0.85× (0.83–0.86) | 1.52× (1.49–1.54) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.014 s | 725 | 5.9 | 0.48× (0.47–0.49) | 2.24× (2.20–2.29) | 4.55× (4.40–4.71) | 2.75× (2.70–2.80) | 6.04× (5.87–6.22) | 1.99× (1.92–2.06) | 2.01× (1.98–2.04) | 0.83× (0.81–0.85) | 1.49× (1.46–1.52) | yes |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 1 | 0.053 s | 298 | 12.8 | 2.12× (2.02–2.23) | 4.25× (4.08–4.43) | 4.76× (4.57–4.96) | 5.04× (4.83–5.25) | 5.27× (5.05–5.51) | 4.94× (4.75–5.14) | 5.04× (4.84–5.25) | 1.72× (1.64–1.79) | 2.04× (1.96–2.13) | yes |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 2 | 0.036 s | 436 | 16.4 | 1.68× (1.60–1.76) | 3.45× (3.26–3.64) | 4.11× (3.91–4.33) | 4.77× (4.49–5.07) | 4.71× (4.51–4.93) | 7.04× (6.72–7.38) | 7.19× (6.84–7.55) | 2.45× (2.33–2.57) | 2.91× (2.74–3.09) | yes |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 4 | 0.033 s | 478 | 26.2 | 1.68× (1.62–1.76) | 2.67× (2.48–2.89) | 3.47× (3.35–3.60) | 3.89× (3.77–4.03) | 4.25× (4.10–4.40) | 7.97× (7.74–8.21) | 8.14× (7.91–8.37) | 2.77× (2.70–2.84) | 3.30× (3.18–3.42) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.22× (3.15–3.29) | 7.25× (7.11–7.39) | 7.52× (7.38–7.67) | 8.59× (8.46–8.71) | 7.62× (7.49–7.76) | 7.92× (7.73–8.11) | 7.55× (7.41–7.70) | 2.38× (2.35–2.41) | 2.64× (2.62–2.66) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.10× (3.06–3.13) | 6.99× (6.87–7.10) | 7.37× (7.21–7.53) | 8.57× (8.33–8.82) | 7.20× (7.10–7.29) | 7.42× (7.35–7.49) | 7.08× (6.99–7.16) | 2.23× (2.19–2.27) | 2.47× (2.42–2.52) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.17× (3.06–3.28) | 5.34× (5.11–5.58) | 5.69× (5.39–6.00) | 6.42× (6.22–6.63) | 5.50× (5.32–5.68) | 4.62× (4.49–4.75) | 4.41× (4.28–4.53) | 1.39× (1.35–1.43) | 1.54× (1.50–1.58) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.67× (0.63–0.72) | 3.12× (3.05–3.20) | 4.19× (4.11–4.27) | 3.57× (3.51–3.63) | 6.21× (6.08–6.35) | 2.67× (2.62–2.72) | 2.67× (2.61–2.73) | 1.05× (1.03–1.08) | 1.75× (1.72–1.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.52× (0.51–0.53) | 2.44× (2.37–2.52) | 4.47× (4.36–4.59) | 2.96× (2.88–3.04) | 5.04× (4.91–5.17) | 2.18× (2.13–2.25) | 2.19× (2.13–2.24) | 0.86× (0.83–0.89) | 1.43× (1.39–1.47) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.50–0.52) | 2.69× (2.63–2.76) | 4.54× (4.41–4.68) | 2.99× (2.93–3.06) | 5.12× (4.97–5.27) | 2.20× (2.15–2.25) | 2.20× (2.14–2.26) | 0.87× (0.84–0.90) | 1.44× (1.40–1.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.87× (2.84–2.89) | 3.15× (3.07–3.24) | 3.74× (3.68–3.80) | 4.34× (4.26–4.43) | 4.84× (4.78–4.89) | 2.93× (2.89–2.97) | 2.42× (2.39–2.45) | 2.23× (2.20–2.26) | 2.95× (2.87–3.03) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.33–2.46) | 2.66× (2.56–2.76) | 3.58× (3.44–3.74) | 3.51× (3.42–3.60) | 3.86× (3.76–3.98) | 2.25× (2.17–2.33) | 1.86× (1.79–1.93) | 1.71× (1.65–1.77) | 2.27× (2.17–2.37) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.13× (2.05–2.22) | 1.82× (1.73–1.92) | 2.36× (2.27–2.46) | 2.16× (2.05–2.27) | 2.26× (2.18–2.35) | 1.14× (1.09–1.18) | 0.94× (0.90–0.97) | 0.86× (0.83–0.89) | 1.14× (1.10–1.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.49–1.52) | 2.80× (2.77–2.83) | 2.57× (2.54–2.60) | 2.71× (2.68–2.74) | 3.06× (3.00–3.12) | 3.23× (3.19–3.27) | 3.37× (3.31–3.44) | 1.37× (1.34–1.40) | 1.49× (1.47–1.51) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.40–1.43) | 2.68× (2.64–2.71) | 2.36× (2.32–2.40) | 3.22× (3.17–3.26) | 2.81× (2.76–2.85) | 2.90× (2.87–2.93) | 3.03× (2.98–3.07) | 1.23× (1.22–1.24) | 1.34× (1.32–1.36) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.67× (1.62–1.72) | 2.62× (2.55–2.70) | 2.22× (2.15–2.28) | 2.99× (2.93–3.05) | 2.93× (2.83–3.03) | 2.26× (2.20–2.31) | 2.36× (2.31–2.41) | 0.96× (0.93–0.98) | 1.04× (1.02–1.07) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.66× (1.64–1.67) | 3.26× (3.22–3.31) | 2.84× (2.82–2.86) | 3.01× (2.95–3.07) | 3.40× (3.35–3.45) | 4.00× (3.94–4.06) | 4.36× (4.33–4.40) | 1.68× (1.65–1.71) | 1.93× (1.90–1.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.51× (1.48–1.54) | 2.96× (2.91–3.02) | 2.53× (2.49–2.58) | 3.58× (3.49–3.67) | 3.00× (2.94–3.06) | 3.49× (3.44–3.54) | 3.81× (3.77–3.85) | 1.46× (1.43–1.50) | 1.68× (1.65–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.73–1.87) | 2.89× (2.78–3.00) | 2.29× (2.22–2.37) | 3.37× (3.21–3.54) | 3.00× (2.91–3.09) | 2.61× (2.54–2.69) | 2.85× (2.78–2.92) | 1.10× (1.05–1.14) | 1.26× (1.22–1.30) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.76× (0.74–0.77) | 2.74× (2.68–2.79) | 3.86× (3.77–3.96) | 3.19× (3.11–3.26) | 6.88× (6.67–7.10) | 2.39× (2.30–2.48) | 2.41× (2.36–2.46) | 1.08× (1.05–1.12) | 1.54× (1.51–1.57) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.53× (0.53–0.54) | 2.04× (2.02–2.07) | 3.69× (3.63–3.76) | 2.51× (2.46–2.56) | 5.15× (5.07–5.23) | 1.82× (1.76–1.87) | 1.83× (1.81–1.86) | 0.82× (0.81–0.84) | 1.17× (1.15–1.19) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.51–0.53) | 2.22× (2.18–2.26) | 3.66× (3.58–3.75) | 2.54× (2.50–2.59) | 5.35× (5.19–5.51) | 1.83× (1.77–1.88) | 1.84× (1.82–1.86) | 0.83× (0.81–0.84) | 1.18× (1.16–1.20) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 1 | 2.08× (1.99–2.19) | 4.06× (3.90–4.23) | 4.54× (4.35–4.74) | 4.91× (4.71–5.11) | 5.14× (4.92–5.36) | 4.81× (4.63–5.00) | 4.91× (4.72–5.11) | 1.69× (1.62–1.77) | 1.89× (1.81–1.97) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 2 | 1.72× (1.70–1.74) | 3.38× (3.35–3.42) | 3.71× (3.65–3.77) | 4.45× (4.39–4.51) | 4.11× (4.05–4.16) | 3.75× (3.68–3.83) | 3.83× (3.76–3.91) | 1.32× (1.29–1.35) | 1.47× (1.45–1.50) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 4 | 1.81× (1.78–1.84) | 2.66× (2.60–2.72) | 3.00× (2.93–3.07) | 3.39× (3.29–3.49) | 3.23× (3.15–3.32) | 2.36× (2.30–2.43) | 2.41× (2.36–2.46) | 0.83× (0.82–0.85) | 0.93× (0.91–0.95) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.34× (0.33–0.35) | 1.01× (1.01–1.01) | 0.82× (0.81–0.83) | 11.45× (11.43–11.46) | 0.28× (0.27–0.28) | 0.30× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 55 MB | 0.35× (0.33–0.36) | 0.44× (0.37–0.52) | 0.71× (0.68–0.75) | 0.59× (0.56–0.62) | 5.71× (5.46–5.97) | 0.14× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.36× (0.34–0.38) | 0.65× (0.55–0.77) | 0.64× (0.61–0.68) | 0.56× (0.54–0.59) | 3.74× (3.55–3.95) | 0.09× (0.08–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.20× (0.19–0.21) | 0.92× (0.92–0.92) | 0.91× (0.91–0.92) | 4.85× (4.83–4.87) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.95–1.95) | 0.92× (0.92–0.93) | 4.83× (4.82–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.69) | 0.58× (0.58–0.58) | 2.23× (2.22–2.24) | 0.88× (0.87–0.89) | 10.53× (10.48–10.59) | 0.86× (0.85–0.87) | 0.90× (0.89–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.71× (0.68–0.74) | 0.70× (0.64–0.76) | 1.67× (1.61–1.73) | 0.83× (0.80–0.87) | 6.06× (5.86–6.27) | 0.49× (0.48–0.51) | 0.52× (0.50–0.53) | 0.56× (0.54–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.64–0.72) | 0.75× (0.71–0.80) | 1.23× (1.17–1.28) | 0.75× (0.72–0.78) | 3.57× (3.44–3.71) | 0.28× (0.27–0.29) | 0.29× (0.28–0.30) | 0.32× (0.31–0.33) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.15–1.17) | 0.73× (0.72–0.73) | 5.14× (5.12–5.17) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.50× (0.48–0.52) | 0.40× (0.38–0.43) | 0.89× (0.86–0.91) | 0.71× (0.69–0.73) | 3.06× (2.97–3.16) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.65× (0.62–0.68) | 0.46× (0.45–0.47) | 0.87× (0.85–0.89) | 0.82× (0.80–0.85) | 2.53× (2.46–2.59) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.18× (5.17–5.20) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 44 MB | 0.46× (0.45–0.48) | 0.35× (0.32–0.38) | 0.82× (0.79–0.85) | 0.70× (0.66–0.73) | 2.82× (2.71–2.93) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.61× (0.60–0.62) | 0.47× (0.44–0.50) | 0.80× (0.79–0.81) | 0.83× (0.80–0.86) | 2.31× (2.27–2.34) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.27× (0.26–0.29) | 1.28× (1.27–1.28) | 0.92× (0.91–0.92) | 6.40× (6.38–6.42) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.24) | 1.86× (1.86–1.87) | 0.90× (0.89–0.90) | 6.17× (6.15–6.19) | 0.41× (0.40–0.41) | 0.43× (0.43–0.43) | 1.06× (1.05–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.13–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.53× (1.52–1.53) | 0.74× (0.73–0.74) | 7.07× (7.05–7.09) | 0.42× (0.42–0.43) | 0.47× (0.46–0.47) | 0.69× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 2 | 36 MB | 0.47× (0.46–0.48) | 0.45× (0.43–0.47) | 1.06× (1.04–1.08) | 0.72× (0.70–0.75) | 3.53× (3.46–3.60) | 0.21× (0.21–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.16–0.17) |
| `text` (2.36 MB → 15.8 MB, 6.7×) | 4 | 56 MB | 0.49× (0.48–0.51) | 0.44× (0.42–0.47) | 0.90× (0.88–0.93) | 0.75× (0.73–0.78) | 2.32× (2.27–2.38) | 0.13× (0.13–0.14) | 0.15× (0.14–0.15) | 0.22× (0.21–0.22) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 545 | 1.84 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 988 | 1.97 | 1.07× (1.04–1.09) | 88% | 1.03× (1.02–1.04) | 1.03× (1.01–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 1,152 | 3.19 | 1.71× (1.66–1.77) | 53% | 1.26× (1.21–1.32) | 1.69× (1.61–1.76) |

**Best:** mibz2 at 4 threads (1,152 MB/s); lbzip2 at 4 threads (235 MB/s); pbz2 at 4 threads (348 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 1.00, lbzip2 1t 0.07, lbzip2 2t 0.23, lbzip2 4t 0.45, pbz2 1t 0.00, pbz2 2t 0.41, pbz2 4t 0.47. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.52 | 0.02 | 0.08 | 0.182 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3693 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 51.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.72 | 8.5% |
| MTF + RLE2 | 1.58 | 18.7% |
| T-vector build | 1.50 | 17.8% |
| walk (the one each build uses) | 4.21 | 49.8% |
| of which: segment assembly | 0.15 | 1.7% |
| RLE1 | 0.19 | 2.3% |
| CRC | 0.26 | 3.0% |
| **total** | 8.44 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.389 | 1.059 | (in its total) | 2.72× (2.71–2.74) |  |
| walk | 1.064 | 2.048 | (in its total) | 1.92× (1.90–1.95) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.040 | 0.043 | (in its total) | 1.09× (1.02–1.16) |  |
| inverse BWT, total | 1.492 | 3.152 | 1.885 | 2.11× (2.08–2.13) | 1.26× (1.24–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 56m04s ± 6m55s |
| 4 threads | 26m34s ± 3m50s |
| 4 threads, the sample's overlap gap as a fixed cost | 18m46s ± 2m45s |
| the scanner alone (its serial part) | 7m08s ± 19.7s |
| the workers alone, over 4 | 18m46s ± 2m45s |

At 4 threads the workers bound it. Per byte: the scanner 4.1 ns a byte of bz2, the workers 2.46 ns a byte of output at 4 threads (CPU, summed over them), 1.60 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,363,547 | 15,765,326 | \`b075f48687177fb5…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3693.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

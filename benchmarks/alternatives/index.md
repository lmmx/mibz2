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

The latest record: [`3ddec05`](<https://github.com/lmmx/mibz2/commit/3ddec0575ce43f34ae1683f20c1da8a6f3077345>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46343858648>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.360 s | 582 | 4.7 | 3.72× (3.70–3.73) | 8.53× (8.48–8.57) | 9.13× (9.10–9.17) | 10.10× (10.05–10.16) | 9.12× (9.08–9.16) | 9.56× (9.52–9.59) | 9.37× (9.33–9.41) | 2.94× (2.93–2.95) | 2.60× (2.59–2.61) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.227 s | 926 | 5.7 | 3.25× (3.08–3.43) | 7.00× (6.65–7.38) | 8.60× (8.16–9.06) | 8.53× (8.08–8.99) | 7.66× (7.27–8.07) | 15.03× (14.31–15.79) | 14.73× (14.05–15.45) | 4.62× (4.38–4.87) | 4.09× (3.90–4.29) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.185 s | 1,135 | 9.0 | 3.43× (3.39–3.46) | 6.35× (6.28–6.42) | 7.57× (7.45–7.69) | 7.40× (7.31–7.50) | 7.17× (7.12–7.22) | 18.73× (18.57–18.88) | 18.36× (18.19–18.52) | 5.76× (5.71–5.80) | 5.09× (5.06–5.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,351 | 2.2 | 0.70× (0.68–0.72) | 3.46× (3.37–3.54) | 4.92× (4.80–5.05) | 4.22× (4.11–4.34) | 7.06× (6.87–7.26) | 3.13× (3.05–3.22) | 3.17× (3.10–3.25) | 1.27× (1.24–1.30) | 1.39× (1.36–1.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,114 | 2.7 | 0.52× (0.51–0.53) | 2.88× (2.82–2.94) | 5.82× (5.70–5.94) | 3.56× (3.49–3.64) | 5.89× (5.77–6.02) | 2.61× (2.56–2.67) | 2.65× (2.59–2.71) | 1.06× (1.03–1.09) | 1.16× (1.14–1.19) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,117 | 2.7 | 0.52× (0.51–0.53) | 2.86× (2.81–2.91) | 5.58× (5.32–5.85) | 3.52× (3.46–3.58) | 5.83× (5.73–5.92) | 2.59× (2.54–2.63) | 2.62× (2.57–2.66) | 1.05× (1.02–1.07) | 1.15× (1.13–1.17) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 688 | 4.2 | 2.82× (2.77–2.87) | 3.58× (3.56–3.59) | 4.33× (4.32–4.35) | 4.67× (4.65–4.69) | 5.11× (5.09–5.13) | 3.43× (3.42–3.45) | 3.17× (3.15–3.18) | 2.17× (2.13–2.22) | 2.21× (2.11–2.32) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,021 | 5.3 | 2.43× (2.26–2.61) | 3.32× (2.98–3.71) | 4.48× (4.24–4.74) | 3.95× (3.76–4.14) | 5.31× (5.10–5.53) | 5.09× (4.88–5.30) | 4.69× (4.49–4.90) | 3.22× (3.08–3.37) | 3.28× (3.07–3.50) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,040 | 9.5 | 2.03× (1.96–2.10) | 2.22× (2.13–2.33) | 3.43× (3.30–3.57) | 2.67× (2.50–2.85) | 4.50× (4.34–4.66) | 5.16× (4.96–5.37) | 4.77× (4.58–4.96) | 3.27× (3.15–3.40) | 3.33× (3.13–3.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.104 s | 77 | 35.8 | 1.49× (1.49–1.50) | 3.27× (3.23–3.30) | 3.04× (3.01–3.07) | 3.05× (3.03–3.06) | 3.35× (3.33–3.36) | 3.74× (3.73–3.76) | 3.92× (3.91–3.94) | 1.38× (1.38–1.39) | 1.36× (1.36–1.37) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.060 s | 133 | 38.7 | 1.47× (1.41–1.53) | 3.28× (3.16–3.41) | 3.20× (3.08–3.32) | 3.87× (3.72–4.02) | 3.55× (3.43–3.68) | 6.39× (6.17–6.61) | 6.70× (6.47–6.93) | 2.36× (2.28–2.45) | 2.33× (2.25–2.41) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 51.9 | 1.64× (1.58–1.71) | 3.19× (3.12–3.26) | 3.10× (3.01–3.20) | 3.82× (3.71–3.93) | 3.77× (3.68–3.87) | 8.04× (7.86–8.23) | 8.43× (8.24–8.63) | 2.97× (2.91–3.04) | 2.93× (2.87–3.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.117 s | 82 | 33.3 | 1.53× (1.53–1.54) | 3.67× (3.64–3.69) | 3.18× (3.14–3.22) | 3.20× (3.19–3.21) | 3.54× (3.53–3.56) | 4.42× (4.40–4.44) | 4.77× (4.76–4.79) | 1.60× (1.60–1.61) | 1.65× (1.65–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 146 | 36.2 | 1.47× (1.44–1.51) | 3.62× (3.46–3.78) | 3.24× (3.15–3.32) | 4.33× (4.24–4.42) | 3.69× (3.62–3.77) | 7.72× (7.58–7.87) | 8.34× (8.16–8.52) | 2.80× (2.74–2.86) | 2.89× (2.83–2.95) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.056 s | 173 | 51.1 | 1.64× (1.61–1.66) | 3.44× (3.34–3.55) | 3.14× (3.02–3.27) | 4.11× (4.01–4.21) | 3.60× (3.54–3.67) | 9.26× (9.05–9.46) | 9.99× (9.79–10.20) | 3.35× (3.28–3.43) | 3.46× (3.39–3.53) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,070 | 3.0 | 0.80× (0.77–0.83) | 3.29× (3.18–3.40) | 4.53× (4.38–4.69) | 3.78× (3.66–3.90) | 8.02× (7.78–8.25) | 2.85× (2.76–2.94) | 2.92× (2.83–3.01) | 1.21× (1.17–1.25) | 1.12× (1.09–1.16) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 813 | 4.0 | 0.50× (0.49–0.51) | 2.53× (2.48–2.58) | 5.13× (5.02–5.23) | 2.93× (2.87–3.00) | 6.26× (6.09–6.42) | 2.19× (2.15–2.23) | 2.24× (2.19–2.29) | 0.93× (0.90–0.96) | 0.86× (0.84–0.88) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 820 | 3.8 | 0.50× (0.49–0.51) | 2.53× (2.50–2.56) | 5.13× (5.08–5.19) | 2.96× (2.93–2.99) | 6.28× (6.10–6.47) | 2.19× (2.16–2.21) | 2.24× (2.21–2.27) | 0.93× (0.91–0.95) | 0.86× (0.85–0.87) | yes |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 307 | 9.1 | 2.32× (2.31–2.33) | 4.94× (4.90–4.98) | 5.66× (5.59–5.73) | 5.68× (5.62–5.75) | 5.71× (5.68–5.74) | 5.91× (5.87–5.95) | 5.90× (5.87–5.93) | 1.87× (1.86–1.89) | 1.77× (1.76–1.78) | yes |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 435 | 11.9 | 1.77× (1.70–1.83) | 3.83× (3.69–3.96) | 4.90× (4.74–5.07) | 4.98× (4.80–5.16) | 4.93× (4.76–5.10) | 8.20× (7.92–8.49) | 8.18× (7.90–8.47) | 2.60× (2.51–2.69) | 2.45× (2.37–2.54) | yes |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 470 | 18.9 | 1.74× (1.70–1.78) | 3.08× (3.02–3.14) | 4.06× (3.95–4.18) | 4.25× (4.18–4.33) | 4.41× (4.33–4.50) | 9.07× (8.88–9.27) | 9.06× (8.87–9.25) | 2.88× (2.82–2.94) | 2.72× (2.66–2.77) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.70× (3.69–3.71) | 8.47× (8.43–8.52) | 9.09× (9.05–9.12) | 10.06× (10.01–10.11) | 9.08× (9.04–9.12) | 9.51× (9.48–9.55) | 9.33× (9.28–9.37) | 2.93× (2.92–2.94) | 2.58× (2.57–2.59) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.16× (3.12–3.20) | 7.23× (7.14–7.33) | 8.05× (7.99–8.12) | 8.78× (8.70–8.85) | 7.57× (7.49–7.64) | 7.81× (7.73–7.90) | 7.66× (7.57–7.75) | 2.40× (2.38–2.43) | 2.12× (2.09–2.15) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.22× (3.19–3.25) | 6.53× (6.44–6.61) | 7.03× (6.96–7.11) | 7.66× (7.56–7.76) | 6.75× (6.68–6.82) | 4.93× (4.87–4.99) | 4.84× (4.77–4.90) | 1.52× (1.50–1.53) | 1.34× (1.32–1.35) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.71–0.75) | 3.13× (3.06–3.20) | 4.25× (4.15–4.34) | 3.88× (3.79–3.98) | 6.42× (6.26–6.59) | 2.90× (2.83–2.98) | 2.94× (2.87–3.01) | 1.24× (1.21–1.26) | 0.89× (0.88–0.90) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.62× (2.57–2.67) | 5.11× (5.01–5.21) | 3.24× (3.18–3.30) | 5.30× (5.20–5.40) | 2.39× (2.34–2.43) | 2.41× (2.37–2.46) | 1.02× (0.99–1.04) | 0.73× (0.71–0.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.54× (0.53–0.55) | 2.97× (2.91–3.03) | 5.04× (4.90–5.19) | 3.26× (3.22–3.31) | 5.31× (5.23–5.40) | 2.41× (2.37–2.44) | 2.43× (2.40–2.47) | 1.03× (1.00–1.05) | 0.74× (0.72–0.75) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.72× (2.68–2.76) | 3.29× (3.28–3.30) | 3.89× (3.87–3.91) | 4.46× (4.44–4.48) | 4.88× (4.86–4.90) | 3.29× (3.27–3.32) | 3.05× (3.03–3.07) | 2.11× (2.07–2.15) | 2.06× (2.03–2.09) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.34× (2.30–2.39) | 2.82× (2.74–2.90) | 3.44× (3.37–3.50) | 3.64× (3.58–3.70) | 3.97× (3.91–4.03) | 2.61× (2.56–2.65) | 2.41× (2.37–2.45) | 1.67× (1.63–1.71) | 1.63× (1.59–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.09× (2.04–2.13) | 1.89× (1.85–1.93) | 2.36× (2.32–2.40) | 2.30× (2.25–2.35) | 2.39× (2.34–2.44) | 1.43× (1.40–1.47) | 1.33× (1.30–1.36) | 0.92× (0.90–0.94) | 0.90× (0.88–0.92) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.48–1.49) | 3.19× (3.17–3.20) | 2.95× (2.93–2.98) | 3.01× (2.99–3.03) | 3.31× (3.29–3.32) | 3.70× (3.68–3.71) | 3.88× (3.86–3.90) | 1.38× (1.37–1.39) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.44× (1.43–1.45) | 3.15× (3.13–3.18) | 2.88× (2.86–2.90) | 3.61× (3.59–3.63) | 3.14× (3.12–3.17) | 3.42× (3.40–3.44) | 3.59× (3.56–3.61) | 1.28× (1.27–1.28) | 1.24× (1.23–1.25) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.67–1.80) | 3.27× (3.22–3.34) | 2.82× (2.74–2.90) | 3.61× (3.53–3.70) | 3.22× (3.15–3.29) | 2.54× (2.49–2.59) | 2.66× (2.61–2.72) | 0.95× (0.93–0.97) | 0.92× (0.90–0.94) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.53× (1.52–1.53) | 3.57× (3.55–3.59) | 3.10× (3.05–3.14) | 3.16× (3.15–3.18) | 3.50× (3.49–3.52) | 4.37× (4.35–4.38) | 4.71× (4.70–4.73) | 1.59× (1.58–1.60) | 1.58× (1.57–1.58) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.47–1.48) | 3.48× (3.46–3.50) | 2.97× (2.96–2.98) | 3.97× (3.94–4.00) | 3.32× (3.31–3.33) | 4.03× (4.01–4.04) | 4.34× (4.32–4.37) | 1.47× (1.46–1.48) | 1.46× (1.45–1.46) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.74–1.80) | 3.54× (3.45–3.64) | 2.74× (2.67–2.81) | 3.76× (3.69–3.83) | 3.20× (3.15–3.25) | 2.85× (2.80–2.90) | 3.07× (3.02–3.13) | 1.04× (1.02–1.06) | 1.03× (1.01–1.04) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.80–0.85) | 2.79× (2.69–2.90) | 3.89× (3.77–4.01) | 3.35× (3.24–3.46) | 6.93× (6.72–7.14) | 2.57× (2.49–2.66) | 2.62× (2.54–2.71) | 1.17× (1.13–1.22) | 0.86× (0.82–0.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.55× (0.54–0.57) | 2.08× (2.04–2.13) | 4.09× (4.01–4.17) | 2.62× (2.56–2.67) | 5.37× (5.22–5.52) | 1.95× (1.91–1.99) | 1.99× (1.94–2.03) | 0.89× (0.86–0.91) | 0.65× (0.63–0.67) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.55) | 2.39× (2.30–2.48) | 4.16× (4.09–4.23) | 2.71× (2.68–2.75) | 5.55× (5.38–5.73) | 2.01× (1.99–2.02) | 2.05× (2.01–2.08) | 0.91× (0.89–0.93) | 0.67× (0.65–0.68) |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.26–2.29) | 4.69× (4.66–4.72) | 5.40× (5.35–5.45) | 5.53× (5.47–5.59) | 5.56× (5.52–5.59) | 5.75× (5.70–5.80) | 5.74× (5.70–5.78) | 1.85× (1.83–1.86) | 1.71× (1.70–1.72) |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 2 | 1.83× (1.82–1.85) | 3.74× (3.69–3.80) | 4.50× (4.48–4.52) | 4.77× (4.73–4.81) | 4.36× (4.32–4.40) | 4.37× (4.34–4.41) | 4.37× (4.33–4.40) | 1.40× (1.40–1.41) | 1.30× (1.29–1.31) |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 4 | 1.93× (1.88–1.97) | 3.25× (3.19–3.31) | 3.68× (3.60–3.76) | 3.93× (3.85–4.02) | 3.65× (3.59–3.72) | 2.77× (2.72–2.82) | 2.77× (2.72–2.82) | 0.89× (0.87–0.91) | 0.83× (0.81–0.84) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.30× (0.29–0.31) | 1.01× (1.01–1.02) | 0.81× (0.81–0.82) | 11.45× (11.43–11.47) | 0.27× (0.27–0.28) | 0.30× (0.30–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.48× (0.41–0.57) | 0.73× (0.71–0.75) | 0.61× (0.59–0.63) | 5.79× (5.63–5.96) | 0.14× (0.13–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 84 MB | 0.36× (0.34–0.37) | 0.52× (0.44–0.61) | 0.64× (0.61–0.67) | 0.56× (0.54–0.59) | 3.74× (3.59–3.90) | 0.09× (0.08–0.09) | 0.10× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.20) | 0.92× (0.92–0.93) | 0.92× (0.91–0.92) | 4.85× (4.84–4.87) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.95–1.96) | 0.92× (0.92–0.93) | 4.84× (4.82–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.95× (1.94–1.95) | 0.92× (0.92–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.68) | 0.57× (0.55–0.59) | 2.23× (2.22–2.24) | 0.87× (0.87–0.88) | 10.51× (10.47–10.55) | 0.86× (0.85–0.86) | 0.90× (0.90–0.90) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.73) | 0.71× (0.65–0.78) | 1.71× (1.67–1.74) | 0.85× (0.83–0.86) | 6.16× (6.04–6.28) | 0.50× (0.49–0.51) | 0.53× (0.52–0.54) | 0.57× (0.56–0.58) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.66–0.70) | 0.78× (0.73–0.85) | 1.23× (1.19–1.28) | 0.76× (0.73–0.78) | 3.66× (3.54–3.78) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.32× (0.31–0.32) | 1.16× (1.16–1.16) | 0.73× (0.72–0.73) | 5.14× (5.13–5.15) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.49× (0.48–0.51) | 0.42× (0.40–0.43) | 0.90× (0.87–0.92) | 0.68× (0.66–0.70) | 3.08× (3.00–3.17) | 0.19× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.63× (0.62–0.64) | 0.46× (0.45–0.47) | 0.87× (0.86–0.88) | 0.82× (0.80–0.83) | 2.52× (2.48–2.56) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.18× (1.17–1.18) | 0.83× (0.82–0.83) | 5.19× (5.17–5.21) | 0.32× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.46× (0.44–0.48) | 0.37× (0.35–0.39) | 0.82× (0.79–0.85) | 0.66× (0.63–0.70) | 2.81× (2.70–2.91) | 0.17× (0.17–0.18) | 0.19× (0.18–0.20) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.59× (0.58–0.60) | 0.47× (0.45–0.49) | 0.79× (0.79–0.80) | 0.81× (0.79–0.84) | 2.29× (2.26–2.31) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.22) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.25× (0.24–0.27) | 1.28× (1.28–1.29) | 0.92× (0.92–0.92) | 6.41× (6.39–6.44) | 0.42× (0.42–0.42) | 0.45× (0.44–0.45) | 1.10× (1.10–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.86–1.86) | 0.89× (0.89–0.89) | 6.16× (6.15–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.89× (0.89–0.90) | 6.15× (6.14–6.16) | 0.40× (0.40–0.40) | 0.43× (0.42–0.43) | 1.05× (1.05–1.05) | 0.15× (0.15–0.15) |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.73× (0.73–0.74) | 7.04× (7.01–7.07) | 0.43× (0.42–0.43) | 0.46× (0.46–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.33) |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.48–0.50) | 0.44× (0.39–0.48) | 1.12× (1.09–1.16) | 0.74× (0.72–0.76) | 3.68× (3.62–3.75) | 0.22× (0.22–0.23) | 0.24× (0.24–0.25) | 0.36× (0.35–0.36) | 0.17× (0.17–0.18) |
| `text` (2.37 MB → 15.9 MB, 6.7×) | 4 | 54 MB | 0.53× (0.51–0.54) | 0.46× (0.42–0.49) | 0.95× (0.92–0.97) | 0.78× (0.76–0.80) | 2.45× (2.39–2.51) | 0.14× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 582 | 1.73 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 926 | 2.11 | 1.22× (1.21–1.23) | 79% | 1.04× (1.03–1.05) | 1.04× (1.02–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 1,135 | 3.33 | 1.93× (1.91–1.95) | 49% | 1.49× (1.47–1.50) | 1.68× (1.66–1.70) |

**Best:** mibz2 at 4 threads (1,135 MB/s); lbzip2 at 4 threads (179 MB/s); pbz2 at 4 threads (333 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 0.95, lbzip2 1t 0.04, lbzip2 2t 0.18, lbzip2 4t 0.30, pbz2 1t 0.00, pbz2 2t 0.27, pbz2 4t 0.41. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 12%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.05 | 0.55 | 0.02 | 0.08 | 0.185 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.3% |
| MTF + RLE2 | 1.11 | 15.7% |
| T-vector build | 1.06 | 15.0% |
| walk (the one each build uses) | 4.16 | 58.8% |
| of which: segment assembly | 0.21 | 3.0% |
| RLE1 | 0.13 | 1.8% |
| CRC | 0.10 | 1.4% |
| **total** | 7.08 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.372 | 0.934 | (in its total) | 2.51× (2.50–2.51) |  |
| walk | 1.448 | 2.754 | (in its total) | 1.90× (1.90–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.073 | (in its total) | 0.92× (0.92–0.92) |  |
| inverse BWT, total | 1.899 | 3.761 | 1.972 | 1.98× (1.98–1.98) | 1.04× (1.04–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 52m30s ± 6m23s |
| 4 threads | 26m48s ± 3m46s |
| 4 threads, the sample's overlap gap as a fixed cost | 20m03s ± 2m49s |
| the scanner alone (its serial part) | 6m59s ± 26.3s |
| the workers alone, over 4 | 20m03s ± 2m49s |

At 4 threads the workers bound it. Per byte: the scanner 4.0 ns a byte of bz2, the workers 2.63 ns a byte of output at 4 threads (CPU, summed over them), 1.49 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,374,687 | 15,855,424 | \`7e3f460aeeba5c09…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

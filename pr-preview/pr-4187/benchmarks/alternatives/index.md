# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-4187/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`20d847b`](<https://github.com/lmmx/mibz2/commit/20d847b320f61326a1f4f8dd116b3c1132675e5b>) (2026-12-31).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/52894384646>)

AMD EPYC 9V45 96-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.179 s | 1,173 | 3.7 | 4.54× (4.50–4.58) | 11.41× (11.32–11.50) | 11.76× (11.61–11.91) | 13.56× (13.40–13.72) | 12.11× (11.97–12.26) | 12.48× (12.34–12.63) | 11.83× (11.68–11.98) | 3.60× (3.55–3.65) | 4.15× (4.08–4.21) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.101 s | 2,084 | 3.8 | 4.87× (4.70–5.05) | 10.89× (10.45–11.35) | 12.81× (12.57–13.06) | 13.01× (12.65–13.38) | 11.59× (11.31–11.87) | 22.07× (21.53–22.63) | 20.91× (20.47–21.36) | 6.36× (6.24–6.49) | 7.33× (7.15–7.52) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.076 s | 2,750 | 5.2 | 5.05× (4.97–5.14) | 8.28× (8.10–8.46) | 10.60× (10.32–10.89) | 10.14× (9.85–10.43) | 10.25× (10.09–10.41) | 29.29× (28.83–29.76) | 27.74× (27.33–28.16) | 8.44× (8.31–8.57) | 9.73× (9.50–9.95) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.012 s | 1,709 | 2.8 | 0.67× (0.66–0.67) | 4.33× (4.29–4.36) | 5.36× (5.31–5.41) | 4.34× (4.29–4.39) | 7.69× (7.61–7.78) | 3.30× (3.27–3.33) | 3.31× (3.25–3.36) | 1.16× (1.14–1.18) | 2.60× (2.58–2.62) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.014 s | 1,424 | 3.5 | 0.52× (0.51–0.53) | 2.98× (2.84–3.14) | 5.98× (5.81–6.15) | 3.67× (3.57–3.78) | 6.36× (6.20–6.52) | 2.77× (2.69–2.85) | 2.78× (2.70–2.86) | 0.98× (0.95–1.01) | 2.18× (2.13–2.25) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,342 | 3.6 | 0.49× (0.48–0.50) | 2.81× (2.67–2.96) | 5.61× (5.52–5.71) | 3.46× (3.38–3.54) | 6.08× (5.98–6.18) | 2.60× (2.53–2.68) | 2.61× (2.52–2.71) | 0.92× (0.89–0.94) | 2.05× (2.02–2.09) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.015 s | 1,281 | 3.6 | 3.33× (3.30–3.36) | 4.10× (3.94–4.26) | 4.89× (4.74–5.04) | 5.43× (5.36–5.51) | 6.56× (6.37–6.75) | 3.63× (3.53–3.73) | 3.04× (3.00–3.08) | 2.51× (2.49–2.54) | 3.96× (3.92–4.01) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.012 s | 1,627 | 5.2 | 2.19× (1.91–2.51) | 3.17× (2.77–3.63) | 4.15× (3.63–4.75) | 3.81× (3.30–4.40) | 5.90× (5.23–6.66) | 4.31× (3.76–4.94) | 3.61× (3.14–4.16) | 2.99× (2.61–3.42) | 4.71× (4.11–5.40) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.015 s | 1,338 | 9.9 | 1.79× (1.70–1.89) | 2.14× (2.00–2.29) | 3.03× (2.84–3.23) | 2.25× (2.06–2.46) | 4.67× (4.38–4.99) | 3.80× (3.56–4.06) | 3.19× (3.01–3.37) | 2.63× (2.48–2.80) | 4.15× (3.90–4.43) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.073 s | 109 | 40.5 | 1.44× (1.44–1.45) | 3.32× (3.31–3.33) | 2.98× (2.92–3.04) | 2.92× (2.91–2.93) | 3.30× (3.25–3.35) | 3.70× (3.68–3.73) | 3.69× (3.67–3.71) | 1.40× (1.39–1.40) | 1.65× (1.64–1.66) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.045 s | 179 | 45.0 | 1.38× (1.25–1.53) | 3.08× (2.85–3.32) | 2.81× (2.62–3.02) | 3.53× (3.38–3.68) | 3.39× (3.16–3.63) | 5.97× (5.55–6.42) | 5.95× (5.55–6.37) | 2.25× (2.11–2.41) | 2.66× (2.46–2.87) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.036 s | 220 | 58.8 | 1.42× (1.37–1.47) | 2.70× (2.57–2.84) | 2.65× (2.51–2.79) | 3.11× (3.00–3.22) | 3.45× (3.32–3.58) | 7.44× (7.17–7.73) | 7.42× (7.14–7.71) | 2.81× (2.70–2.92) | 3.32× (3.20–3.44) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.077 s | 124 | 35.4 | 1.56× (1.56–1.57) | 3.95× (3.94–3.97) | 3.29× (3.13–3.47) | 3.27× (3.24–3.29) | 3.72× (3.70–3.73) | 4.69× (4.64–4.73) | 4.98× (4.95–5.01) | 1.68× (1.67–1.69) | 1.98× (1.94–2.01) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.047 s | 206 | 39.4 | 1.44× (1.42–1.46) | 3.58× (3.47–3.69) | 3.09× (3.01–3.17) | 4.18× (4.06–4.31) | 3.73× (3.64–3.82) | 7.72× (7.51–7.94) | 8.20× (7.98–8.43) | 2.76× (2.69–2.83) | 3.25× (3.16–3.35) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.039 s | 248 | 54.9 | 1.54× (1.49–1.58) | 3.02× (2.88–3.17) | 2.85× (2.74–2.96) | 3.84× (3.74–3.94) | 3.60× (3.52–3.69) | 9.34× (9.12–9.57) | 9.93× (9.71–10.16) | 3.34× (3.27–3.42) | 3.94× (3.83–4.05) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.007 s | 1,370 | 3.7 | 0.76× (0.74–0.77) | 4.15× (4.09–4.21) | 5.80× (5.71–5.89) | 3.89× (3.83–3.95) | 8.84× (8.64–9.05) | 2.91× (2.87–2.95) | 2.92× (2.87–2.97) | 1.19× (1.17–1.21) | 2.77× (2.73–2.81) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.009 s | 1,064 | 4.9 | 0.52× (0.51–0.53) | 3.28× (3.22–3.34) | 4.92× (4.58–5.28) | 3.10× (3.04–3.16) | 6.91× (6.79–7.03) | 2.30× (2.26–2.34) | 2.31× (2.27–2.35) | 0.94× (0.92–0.96) | 2.19× (2.15–2.23) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.010 s | 980 | 5.2 | 0.48× (0.47–0.49) | 3.02× (2.96–3.07) | 4.41× (4.13–4.71) | 2.87× (2.81–2.92) | 6.49× (6.40–6.58) | 2.11× (2.07–2.14) | 2.11× (2.08–2.15) | 0.86× (0.84–0.88) | 2.01× (1.97–2.04) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.033 s | 475 | 9.4 | 2.36× (2.34–2.38) | 5.47× (5.44–5.49) | 5.84× (5.78–5.91) | 6.12× (6.06–6.18) | 6.41× (6.32–6.50) | 6.27× (6.23–6.31) | 5.94× (5.91–5.96) | 2.04× (2.01–2.06) | 2.42× (2.41–2.43) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.025 s | 621 | 13.4 | 1.69× (1.65–1.74) | 3.98× (3.82–4.16) | 4.63× (4.44–4.83) | 5.04× (4.91–5.17) | 5.30× (5.15–5.45) | 8.12× (7.90–8.33) | 7.69× (7.48–7.90) | 2.64× (2.56–2.72) | 3.14× (3.05–3.23) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.023 s | 696 | 21.3 | 1.59× (1.53–1.64) | 2.76× (2.60–2.94) | 3.75× (3.61–3.88) | 4.04× (3.91–4.18) | 4.58× (4.45–4.71) | 9.00× (8.73–9.28) | 8.52× (8.29–8.77) | 2.92× (2.83–3.02) | 3.48× (3.39–3.58) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.51× (4.47–4.55) | 11.31× (11.22–11.40) | 11.66× (11.52–11.80) | 13.48× (13.32–13.64) | 12.04× (11.90–12.18) | 12.41× (12.26–12.55) | 11.75× (11.60–11.90) | 3.58× (3.53–3.63) | 4.10× (4.04–4.17) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 4.54× (4.49–4.59) | 11.32× (11.21–11.44) | 11.91× (11.74–12.07) | 13.81× (13.58–14.05) | 11.81× (11.62–12.01) | 12.00× (11.81–12.20) | 11.37× (11.28–11.46) | 3.46× (3.44–3.48) | 3.97× (3.92–4.01) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.11× (5.00–5.23) | 9.88× (9.81–9.96) | 10.60× (10.46–10.74) | 12.08× (11.84–12.32) | 10.69× (10.61–10.77) | 8.99× (8.94–9.05) | 8.52× (8.43–8.60) | 2.59× (2.56–2.63) | 2.97× (2.91–3.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.71× (0.70–0.72) | 3.60× (3.55–3.65) | 4.51× (4.48–4.55) | 4.04× (3.99–4.09) | 7.09× (7.00–7.17) | 3.11× (3.08–3.14) | 3.10× (3.05–3.15) | 1.15× (1.12–1.18) | 2.19× (2.16–2.22) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.55–0.57) | 2.79× (2.71–2.86) | 4.87× (4.78–4.96) | 3.31× (3.21–3.40) | 5.62× (5.48–5.77) | 2.50× (2.43–2.57) | 2.49× (2.42–2.56) | 0.92× (0.89–0.96) | 1.76× (1.72–1.80) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.51–0.53) | 2.90× (2.80–3.00) | 4.69× (4.55–4.84) | 3.17× (3.10–3.25) | 5.46× (5.37–5.55) | 2.40× (2.33–2.47) | 2.39× (2.31–2.48) | 0.89× (0.86–0.91) | 1.69× (1.65–1.73) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.16× (3.12–3.19) | 3.72× (3.67–3.78) | 4.37× (4.32–4.42) | 5.12× (5.04–5.20) | 6.16× (5.99–6.34) | 3.45× (3.36–3.55) | 2.89× (2.85–2.94) | 2.40× (2.38–2.43) | 3.23× (3.21–3.25) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.40× (2.34–2.46) | 2.82× (2.75–2.90) | 3.34× (3.26–3.43) | 3.79× (3.71–3.87) | 4.43× (4.32–4.55) | 2.43× (2.34–2.52) | 2.04× (1.98–2.09) | 1.69× (1.65–1.73) | 2.27× (2.22–2.33) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.10× (2.03–2.18) | 1.94× (1.86–2.03) | 2.31× (2.23–2.40) | 2.29× (2.21–2.37) | 2.64× (2.55–2.75) | 1.27× (1.22–1.33) | 1.07× (1.04–1.10) | 0.89× (0.86–0.92) | 1.19× (1.15–1.23) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.43× (1.43–1.44) | 3.19× (3.17–3.22) | 2.89× (2.85–2.94) | 2.88× (2.87–2.90) | 3.26× (3.21–3.31) | 3.66× (3.63–3.69) | 3.65× (3.63–3.67) | 1.39× (1.38–1.40) | 1.54× (1.53–1.56) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.36× (1.34–1.37) | 2.97× (2.94–3.01) | 2.59× (2.56–2.63) | 3.36× (3.33–3.40) | 2.99× (2.97–3.01) | 3.28× (3.23–3.33) | 3.27× (3.23–3.31) | 1.25× (1.23–1.26) | 1.39× (1.37–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.56× (1.52–1.59) | 2.87× (2.81–2.95) | 2.36× (2.32–2.40) | 3.12× (3.08–3.16) | 2.93× (2.90–2.97) | 2.53× (2.50–2.57) | 2.52× (2.48–2.56) | 0.96× (0.95–0.98) | 1.07× (1.05–1.09) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.55–1.56) | 3.84× (3.82–3.86) | 3.20× (3.05–3.37) | 3.23× (3.20–3.26) | 3.68× (3.66–3.69) | 4.63× (4.59–4.68) | 4.92× (4.89–4.95) | 1.67× (1.66–1.68) | 1.89× (1.86–1.91) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.46× (1.45–1.47) | 3.57× (3.55–3.60) | 2.85× (2.84–2.87) | 3.95× (3.90–3.99) | 3.36× (3.34–3.38) | 4.16× (4.13–4.19) | 4.42× (4.37–4.46) | 1.50× (1.49–1.51) | 1.69× (1.67–1.71) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.67× (1.63–1.71) | 3.20× (3.13–3.28) | 2.41× (2.37–2.46) | 3.44× (3.40–3.47) | 3.10× (3.08–3.13) | 2.98× (2.94–3.02) | 3.16× (3.12–3.21) | 1.07× (1.06–1.08) | 1.21× (1.19–1.23) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.80× (0.78–0.82) | 3.11× (3.04–3.19) | 4.05× (3.97–4.15) | 3.49× (3.41–3.57) | 7.76× (7.56–7.97) | 2.68× (2.63–2.73) | 2.66× (2.60–2.72) | 1.16× (1.14–1.19) | 1.85× (1.82–1.89) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.57) | 2.30× (2.27–2.33) | 3.92× (3.86–3.97) | 2.73× (2.71–2.76) | 5.82× (5.76–5.87) | 2.02× (2.00–2.04) | 2.01× (1.99–2.02) | 0.88× (0.86–0.89) | 1.40× (1.38–1.42) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.52× (0.50–0.53) | 2.31× (2.27–2.35) | 3.64× (3.57–3.70) | 2.61× (2.57–2.66) | 5.64× (5.58–5.71) | 1.92× (1.89–1.95) | 1.90× (1.88–1.93) | 0.83× (0.82–0.85) | 1.33× (1.30–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.31× (2.29–2.33) | 5.09× (5.05–5.13) | 5.52× (5.46–5.59) | 5.95× (5.88–6.01) | 6.23× (6.14–6.32) | 6.10× (6.04–6.15) | 5.77× (5.73–5.80) | 2.00× (1.98–2.02) | 2.24× (2.22–2.25) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.72× (1.69–1.75) | 3.76× (3.71–3.81) | 4.12× (4.06–4.18) | 4.78× (4.73–4.83) | 4.48× (4.42–4.54) | 4.29× (4.24–4.34) | 4.06× (4.00–4.11) | 1.41× (1.38–1.43) | 1.57× (1.55–1.59) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.69× (1.67–1.72) | 2.90× (2.85–2.94) | 3.16× (3.10–3.23) | 3.57× (3.50–3.64) | 3.42× (3.36–3.48) | 2.70× (2.66–2.75) | 2.56× (2.52–2.60) | 0.89× (0.87–0.90) | 0.99× (0.98–1.01) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 17 MB | 0.51× (0.51–0.51) | 0.54× (0.52–0.56) | 1.59× (1.59–1.59) | 1.30× (1.27–1.33) | 17.96× (17.93–17.99) | 0.45× (0.45–0.45) | 0.47× (0.47–0.47) | 0.71× (0.70–0.71) | 0.35× (0.35–0.35) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 28 MB | 0.69× (0.69–0.70) | 1.01× (0.85–1.20) | 1.39× (1.37–1.41) | 1.20× (1.17–1.23) | 11.22× (11.09–11.36) | 0.28× (0.28–0.28) | 0.29× (0.29–0.29) | 0.44× (0.43–0.45) | 0.22× (0.21–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.86× (0.85–0.87) | 1.40× (1.17–1.68) | 1.51× (1.49–1.53) | 1.36× (1.33–1.39) | 8.83× (8.73–8.93) | 0.22× (0.21–0.22) | 0.23× (0.22–0.23) | 0.34× (0.34–0.34) | 0.17× (0.17–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.20–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.79× (4.79–4.80) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.24) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.92× (0.92–0.93) | 4.77× (4.76–4.77) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.91–1.92) | 0.92× (0.92–0.93) | 4.76× (4.75–4.77) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.55–0.58) | 2.15× (2.13–2.17) | 0.86× (0.85–0.87) | 10.18× (10.10–10.26) | 0.85× (0.84–0.86) | 0.88× (0.87–0.88) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 23 MB | 0.68× (0.65–0.70) | 0.62× (0.58–0.67) | 1.54× (1.48–1.61) | 0.80× (0.77–0.83) | 5.63× (5.39–5.88) | 0.47× (0.45–0.49) | 0.48× (0.46–0.51) | 0.53× (0.50–0.55) | 0.26× (0.24–0.27) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 41 MB | 0.64× (0.61–0.68) | 0.67× (0.61–0.74) | 1.13× (1.07–1.20) | 0.71× (0.67–0.75) | 3.32× (3.16–3.49) | 0.27× (0.25–0.28) | 0.27× (0.26–0.29) | 0.30× (0.28–0.32) | 0.15× (0.14–0.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.43× (0.43–0.43) | 0.32× (0.32–0.32) | 1.19× (1.19–1.19) | 0.76× (0.76–0.76) | 5.29× (5.28–5.30) | 0.35× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.58× (0.57–0.59) | 0.44× (0.41–0.47) | 1.03× (1.02–1.04) | 0.83× (0.80–0.86) | 3.58× (3.54–3.62) | 0.23× (0.23–0.23) | 0.24× (0.24–0.24) | 0.36× (0.36–0.37) | 0.18× (0.18–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 47 MB | 0.70× (0.69–0.71) | 0.48× (0.47–0.49) | 0.92× (0.91–0.93) | 0.88× (0.87–0.89) | 2.68× (2.65–2.71) | 0.17× (0.17–0.17) | 0.17× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.43× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.86× (0.86–0.86) | 5.32× (5.30–5.34) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 37 MB | 0.54× (0.53–0.55) | 0.44× (0.43–0.45) | 0.95× (0.93–0.97) | 0.83× (0.81–0.85) | 3.29× (3.23–3.34) | 0.21× (0.21–0.22) | 0.22× (0.21–0.22) | 0.33× (0.32–0.34) | 0.17× (0.16–0.17) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.63–0.65) | 0.49× (0.45–0.52) | 0.85× (0.83–0.87) | 0.85× (0.81–0.89) | 2.45× (2.41–2.49) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.26× (0.25–0.28) | 1.26× (1.25–1.26) | 0.91× (0.90–0.92) | 6.30× (6.28–6.31) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.08× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 21 MB | 0.30× (0.29–0.30) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.90× (0.89–0.90) | 6.05× (6.04–6.07) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.81× (1.80–1.82) | 0.89× (0.88–0.90) | 6.02× (6.00–6.05) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.50× (1.50–1.51) | 0.74× (0.73–0.74) | 6.98× (6.96–7.01) | 0.44× (0.44–0.45) | 0.46× (0.46–0.46) | 0.69× (0.69–0.69) | 0.33× (0.33–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.49–0.54) | 0.49× (0.44–0.53) | 1.15× (1.10–1.21) | 0.80× (0.75–0.85) | 3.81× (3.63–3.99) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.38× (0.36–0.39) | 0.18× (0.17–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.53× (0.51–0.54) | 0.49× (0.44–0.55) | 0.95× (0.91–0.99) | 0.80× (0.77–0.83) | 2.42× (2.34–2.52) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 1,173 | 0.86 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 2,084 | 0.88 | 1.03× (1.02–1.05) | 88% | 1.03× (1.03–1.04) | 1.04× (1.03–1.05) |
| 4: all 4 CPUs, sharing SMT siblings | 2,750 | 1.19 | 1.38× (1.36–1.40) | 59% | 1.21× (1.19–1.22) | 1.56× (1.53–1.59) |

**Best:** mibz2 at 4 threads (2,750 MB/s); lbzip2 at 4 threads (331 MB/s); pbz2 at 4 threads (545 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.98, mibz2 4t 1.11, lbzip2 1t 0.07, lbzip2 2t 0.28, lbzip2 4t 0.41, pbz2 1t 0.00, pbz2 2t 0.48, pbz2 4t 0.60. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 19%, mibz2 4t 23%, lbzip2 2t 4%, lbzip2 4t 4%, pbz2 2t 5%, pbz2 4t 4%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.03 | 0.15 | 0.01 | 0.06 | 0.076 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4338 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 34.3s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.64 | 10.2% |
| MTF + RLE2 | 1.42 | 22.6% |
| T-vector build | 1.25 | 19.9% |
| walk (the one each build uses) | 2.65 | 42.2% |
| of which: segment assembly | 0.11 | 1.7% |
| RLE1 | 0.07 | 1.2% |
| CRC | 0.24 | 3.9% |
| **total** | 6.30 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.286 | 0.688 | (in its total) | 2.39× (2.37–2.42) |  |
| walk | 0.592 | 1.522 | (in its total) | 2.57× (2.54–2.59) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.025 | 0.029 | (in its total) | 1.15× (1.14–1.16) |  |
| inverse BWT, total | 0.902 | 2.238 | 1.261 | 2.47× (2.45–2.50) | 1.40× (1.38–1.42) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 26m09s ± 3m05s |
| 4 threads | 11m09s ± 1m35s |
| 4 threads, the sample's overlap gap as a fixed cost | 5m30s ± 49.3s |
| the scanner alone (its serial part) | 4m13s ± 19.7s |
| the workers alone, over 4 | 5m30s ± 49.3s |

At 4 threads the workers bound it. Per byte: the scanner 2.4 ns a byte of bz2, the workers 0.72 ns a byte of output at 4 threads (CPU, summed over them), 0.72 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 5 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V45 96-Core Processor, 4 cores, reported clock 4337.5 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

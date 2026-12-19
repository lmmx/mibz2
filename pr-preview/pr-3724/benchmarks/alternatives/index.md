# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3724/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`4a891e6`](<https://github.com/lmmx/mibz2/commit/4a891e64a7257d6251d9fd329e0b646c76e725c8>) (2026-12-19).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50422176711>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.274 s | 765 | 3.5 | 4.84× (4.70–4.98) | 11.13× (10.81–11.47) | 11.88× (11.50–12.27) | 13.10× (12.71–13.49) | 11.87× (11.52–12.22) | 12.43× (12.06–12.82) | 12.08× (11.75–12.42) | 3.82× (3.71–3.94) | 3.39× (3.29–3.49) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.214 s | 982 | 5.4 | 3.36× (3.24–3.48) | 7.41× (7.15–7.69) | 8.83× (8.51–9.15) | 8.88× (8.49–9.29) | 7.97× (7.69–8.27) | 15.78× (15.20–16.38) | 15.33× (14.76–15.93) | 4.85× (4.67–5.04) | 4.30× (4.15–4.47) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.112 s | 1,876 | 5.0 | 5.53× (5.44–5.63) | 10.21× (10.04–10.39) | 12.06× (11.88–12.25) | 11.95× (11.77–12.13) | 11.66× (11.49–11.83) | 30.73× (30.23–31.24) | 29.85× (29.45–30.26) | 9.45× (9.32–9.59) | 8.38× (8.26–8.51) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,408 | 2.2 | 0.70× (0.69–0.72) | 3.59× (3.53–3.66) | 5.12× (5.02–5.21) | 4.27× (4.21–4.33) | 7.33× (7.21–7.45) | 3.22× (3.17–3.27) | 3.27× (3.21–3.33) | 1.29× (1.27–1.31) | 1.45× (1.42–1.48) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,166 | 2.6 | 0.53× (0.52–0.54) | 3.00× (2.92–3.07) | 5.99× (5.87–6.11) | 3.58× (3.49–3.66) | 6.06× (5.92–6.20) | 2.69× (2.63–2.75) | 2.73× (2.66–2.80) | 1.08× (1.06–1.10) | 1.21× (1.18–1.24) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,194 | 2.5 | 0.54× (0.53–0.55) | 3.05× (2.99–3.12) | 5.85× (5.64–6.07) | 3.65× (3.58–3.73) | 6.16× (6.06–6.26) | 2.74× (2.68–2.79) | 2.77× (2.72–2.83) | 1.09× (1.07–1.12) | 1.23× (1.21–1.26) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 701 | 4.1 | 2.81× (2.77–2.85) | 3.62× (3.58–3.65) | 4.38× (4.34–4.42) | 4.66× (4.62–4.70) | 5.15× (5.09–5.20) | 3.45× (3.42–3.48) | 3.17× (3.15–3.20) | 2.18× (2.16–2.20) | 2.31× (2.19–2.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,065 | 5.1 | 2.43× (2.33–2.54) | 3.30× (3.19–3.43) | 4.59× (4.38–4.82) | 4.02× (3.90–4.14) | 5.49× (5.31–5.67) | 5.23× (5.05–5.42) | 4.81× (4.64–4.99) | 3.30× (3.19–3.42) | 3.51× (3.25–3.78) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,092 | 8.9 | 2.05× (1.97–2.14) | 2.32× (2.22–2.42) | 3.43× (3.22–3.64) | 2.65× (2.57–2.74) | 4.61× (4.45–4.79) | 5.34× (5.14–5.54) | 4.91× (4.74–5.09) | 3.37× (3.24–3.50) | 3.58× (3.37–3.79) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 34.1 | 1.56× (1.55–1.57) | 3.46× (3.43–3.48) | 3.18× (3.14–3.21) | 3.19× (3.18–3.20) | 3.56× (3.54–3.57) | 3.92× (3.90–3.94) | 4.06× (4.05–4.07) | 1.42× (1.42–1.43) | 1.43× (1.42–1.43) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 141 | 36.4 | 1.59× (1.44–1.75) | 3.37× (3.27–3.48) | 3.31× (3.19–3.43) | 4.07× (3.97–4.17) | 3.81× (3.71–3.91) | 6.78× (6.59–6.98) | 7.03× (6.85–7.21) | 2.46× (2.40–2.53) | 2.47× (2.40–2.54) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 174 | 49.3 | 1.66× (1.60–1.71) | 3.24× (3.13–3.36) | 3.12× (3.02–3.22) | 3.87× (3.76–3.98) | 3.89× (3.77–4.01) | 8.37× (8.08–8.66) | 8.67× (8.37–8.97) | 3.04× (2.93–3.14) | 3.04× (2.94–3.15) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.114 s | 84 | 32.6 | 1.55× (1.54–1.56) | 3.72× (3.71–3.74) | 3.12× (3.09–3.15) | 3.26× (3.25–3.27) | 3.67× (3.66–3.69) | 4.48× (4.46–4.50) | 4.78× (4.76–4.80) | 1.60× (1.59–1.61) | 1.68× (1.67–1.69) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 34.8 | 1.51× (1.38–1.65) | 3.54× (3.42–3.67) | 3.20× (3.09–3.31) | 4.31× (4.14–4.48) | 3.76× (3.61–3.91) | 7.75× (7.43–8.07) | 8.27× (7.95–8.61) | 2.77× (2.66–2.88) | 2.91× (2.80–3.03) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 180 | 48.5 | 1.66× (1.61–1.71) | 3.44× (3.33–3.55) | 3.18× (3.05–3.31) | 4.23× (4.08–4.38) | 3.78× (3.67–3.90) | 9.67× (9.40–9.96) | 10.33× (10.02–10.64) | 3.46× (3.36–3.56) | 3.63× (3.53–3.74) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,117 | 2.9 | 0.82× (0.79–0.85) | 3.45× (3.35–3.55) | 4.76× (4.62–4.91) | 3.84× (3.75–3.93) | 8.29× (8.06–8.53) | 2.92× (2.85–3.00) | 2.99× (2.91–3.06) | 1.23× (1.20–1.27) | 1.18× (1.14–1.21) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 877 | 3.7 | 0.53× (0.51–0.55) | 2.73× (2.61–2.86) | 5.56× (5.31–5.82) | 3.11× (2.98–3.24) | 6.68× (6.46–6.92) | 2.32× (2.22–2.41) | 2.36× (2.28–2.46) | 0.98× (0.94–1.02) | 0.93× (0.89–0.97) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 855 | 3.7 | 0.52× (0.51–0.54) | 2.67× (2.59–2.75) | 5.23× (4.96–5.51) | 3.03× (2.96–3.11) | 6.53× (6.38–6.69) | 2.25× (2.20–2.31) | 2.30× (2.25–2.35) | 0.95× (0.93–0.98) | 0.91× (0.88–0.93) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 308 | 9.1 | 2.32× (2.32–2.33) | 4.93× (4.91–4.94) | 5.55× (5.50–5.60) | 5.67× (5.63–5.71) | 5.75× (5.74–5.76) | 5.91× (5.89–5.94) | 5.79× (5.76–5.81) | 1.87× (1.87–1.88) | 1.77× (1.77–1.78) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 455 | 11.6 | 1.84× (1.76–1.92) | 3.99× (3.79–4.19) | 4.99× (4.75–5.25) | 5.10× (4.87–5.34) | 5.12× (4.92–5.32) | 8.54× (8.19–8.91) | 8.36× (8.02–8.72) | 2.71× (2.60–2.82) | 2.56× (2.46–2.67) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 515 | 18.5 | 1.87× (1.82–1.91) | 3.36× (3.24–3.48) | 4.32× (4.20–4.45) | 4.63× (4.49–4.78) | 4.74× (4.62–4.86) | 9.84× (9.60–10.08) | 9.64× (9.40–9.88) | 3.12× (3.05–3.20) | 2.95× (2.88–3.02) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.81× (4.67–4.96) | 11.05× (10.73–11.39) | 11.79× (11.42–12.17) | 13.02× (12.64–13.42) | 11.80× (11.46–12.15) | 12.36× (11.98–12.74) | 12.01× (11.68–12.35) | 3.81× (3.69–3.92) | 3.36× (3.25–3.46) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.26× (3.23–3.29) | 7.62× (7.52–7.72) | 8.31× (8.24–8.39) | 9.10× (9.01–9.18) | 7.87× (7.80–7.95) | 8.19× (8.10–8.27) | 7.95× (7.89–8.02) | 2.52× (2.49–2.55) | 2.22× (2.20–2.25) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.69× (5.63–5.76) | 11.69× (11.54–11.85) | 12.49× (12.35–12.63) | 13.64× (13.48–13.80) | 12.16× (12.03–12.30) | 8.96× (8.88–9.03) | 8.70× (8.60–8.81) | 2.76× (2.73–2.79) | 2.43× (2.41–2.46) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.72–0.75) | 3.25× (3.19–3.31) | 4.38× (4.30–4.45) | 3.94× (3.89–3.99) | 6.69× (6.58–6.79) | 3.00× (2.94–3.05) | 3.04× (2.99–3.10) | 1.26× (1.24–1.28) | 0.93× (0.90–0.95) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.58) | 2.70× (2.64–2.77) | 5.18× (5.07–5.28) | 3.25× (3.17–3.33) | 5.43× (5.30–5.57) | 2.45× (2.40–2.51) | 2.49× (2.43–2.56) | 1.03× (1.01–1.06) | 0.76× (0.74–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.56–0.58) | 3.12× (3.01–3.23) | 5.26× (5.15–5.37) | 3.38× (3.32–3.45) | 5.62× (5.54–5.71) | 2.55× (2.50–2.59) | 2.59× (2.54–2.63) | 1.07× (1.05–1.09) | 0.79× (0.77–0.80) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.71× (2.67–2.75) | 3.33× (3.30–3.37) | 3.91× (3.87–3.96) | 4.46× (4.41–4.50) | 4.92× (4.86–4.97) | 3.31× (3.28–3.34) | 3.05× (3.02–3.08) | 2.11× (2.09–2.14) | 2.08× (2.06–2.11) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.37× (2.33–2.42) | 2.86× (2.79–2.93) | 3.48× (3.41–3.54) | 3.69× (3.60–3.78) | 4.07× (3.99–4.15) | 2.66× (2.60–2.72) | 2.45× (2.40–2.51) | 1.70× (1.66–1.74) | 1.67× (1.63–1.72) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.15× (2.09–2.21) | 1.97× (1.90–2.05) | 2.45× (2.37–2.54) | 2.41× (2.34–2.49) | 2.52× (2.44–2.61) | 1.51× (1.47–1.56) | 1.40× (1.35–1.44) | 0.97× (0.93–1.00) | 0.95× (0.92–0.98) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.55× (1.54–1.56) | 3.35× (3.33–3.36) | 3.06× (3.04–3.08) | 3.16× (3.15–3.17) | 3.51× (3.50–3.53) | 3.87× (3.85–3.89) | 4.01× (3.99–4.03) | 1.42× (1.41–1.42) | 1.39× (1.39–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.44–1.51) | 3.24× (3.16–3.33) | 2.95× (2.87–3.03) | 3.76× (3.66–3.86) | 3.30× (3.22–3.38) | 3.56× (3.47–3.66) | 3.69× (3.60–3.78) | 1.30× (1.27–1.34) | 1.28× (1.25–1.32) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.77× (1.73–1.81) | 3.32× (3.24–3.40) | 2.83× (2.78–2.89) | 3.72× (3.64–3.81) | 3.33× (3.26–3.39) | 2.65× (2.60–2.71) | 2.75× (2.70–2.80) | 0.97× (0.95–0.99) | 0.96× (0.94–0.97) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.54× (1.53–1.55) | 3.62× (3.60–3.64) | 3.07× (3.04–3.10) | 3.23× (3.21–3.24) | 3.64× (3.62–3.66) | 4.43× (4.41–4.45) | 4.73× (4.70–4.75) | 1.59× (1.58–1.60) | 1.60× (1.59–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.47× (1.42–1.53) | 3.48× (3.34–3.62) | 2.97× (2.86–3.09) | 4.01× (3.86–4.17) | 3.41× (3.28–3.54) | 4.06× (3.90–4.23) | 4.34× (4.17–4.51) | 1.46× (1.40–1.52) | 1.47× (1.41–1.53) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.81× (1.76–1.85) | 3.64× (3.56–3.71) | 2.74× (2.70–2.77) | 3.89× (3.80–3.99) | 3.37× (3.30–3.44) | 2.98× (2.92–3.03) | 3.18× (3.12–3.24) | 1.07× (1.05–1.09) | 1.08× (1.06–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.82–0.88) | 2.89× (2.81–2.98) | 4.02× (3.90–4.14) | 3.39× (3.30–3.49) | 7.17× (6.95–7.40) | 2.62× (2.55–2.71) | 2.68× (2.60–2.76) | 1.20× (1.16–1.24) | 0.89× (0.87–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.57–0.61) | 2.26× (2.17–2.35) | 4.38× (4.19–4.58) | 2.79× (2.68–2.91) | 5.78× (5.59–5.98) | 2.07× (1.99–2.15) | 2.11× (2.03–2.19) | 0.94× (0.90–0.99) | 0.70× (0.67–0.73) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.57× (2.42–2.73) | 4.25× (4.12–4.39) | 2.79× (2.72–2.88) | 5.79× (5.63–5.96) | 2.07× (2.00–2.13) | 2.11× (2.05–2.17) | 0.94× (0.92–0.97) | 0.70× (0.68–0.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.27–2.29) | 4.71× (4.69–4.73) | 5.37× (5.34–5.39) | 5.52× (5.49–5.56) | 5.60× (5.59–5.62) | 5.76× (5.74–5.78) | 5.64× (5.61–5.66) | 1.85× (1.84–1.85) | 1.72× (1.71–1.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.85–1.89) | 3.85× (3.79–3.92) | 4.58× (4.53–4.64) | 4.85× (4.78–4.92) | 4.48× (4.43–4.52) | 4.50× (4.45–4.56) | 4.41× (4.36–4.46) | 1.44× (1.43–1.46) | 1.35× (1.33–1.37) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.96× (1.93–1.98) | 3.27× (3.22–3.32) | 3.68× (3.63–3.73) | 4.02× (3.95–4.09) | 3.70× (3.65–3.75) | 2.83× (2.79–2.87) | 2.77× (2.74–2.81) | 0.91× (0.90–0.92) | 0.85× (0.84–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.48× (0.46–0.50) | 1.69× (1.68–1.70) | 1.37× (1.36–1.37) | 19.12× (19.03–19.21) | 0.47× (0.47–0.48) | 0.49× (0.49–0.50) | 0.74× (0.73–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 51 MB | 0.37× (0.36–0.38) | 0.56× (0.46–0.69) | 0.76× (0.73–0.79) | 0.65× (0.62–0.67) | 6.05× (5.86–6.25) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.23× (0.23–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.86) | 1.19× (0.97–1.46) | 1.47× (1.43–1.51) | 1.31× (1.28–1.35) | 8.74× (8.60–8.88) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.81× (4.80–4.82) | 0.30× (0.30–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.75–4.79) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.56× (0.54–0.58) | 2.19× (2.18–2.21) | 0.87× (0.86–0.88) | 10.35× (10.30–10.41) | 0.87× (0.86–0.87) | 0.89× (0.88–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.72) | 0.65× (0.59–0.72) | 1.67× (1.63–1.70) | 0.84× (0.83–0.86) | 6.04× (5.93–6.16) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.66–0.70) | 0.70× (0.63–0.78) | 1.21× (1.18–1.25) | 0.77× (0.74–0.79) | 3.63× (3.52–3.75) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.32× (0.31–0.34) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.28× (5.26–5.30) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.54–0.57) | 0.45× (0.43–0.48) | 1.00× (0.99–1.01) | 0.77× (0.74–0.80) | 3.45× (3.42–3.49) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.70–0.73) | 0.51× (0.50–0.52) | 0.97× (0.96–0.98) | 0.91× (0.90–0.93) | 2.82× (2.79–2.86) | 0.17× (0.17–0.18) | 0.18× (0.18–0.18) | 0.27× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.31× (5.29–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.53) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.51–0.54) | 0.43× (0.42–0.44) | 0.93× (0.91–0.95) | 0.77× (0.75–0.79) | 3.18× (3.12–3.25) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.31–0.33) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 50 MB | 0.65× (0.63–0.67) | 0.52× (0.48–0.56) | 0.87× (0.85–0.89) | 0.88× (0.85–0.91) | 2.50× (2.45–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.16) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.24× (0.23–0.24) | 1.26× (1.25–1.27) | 0.91× (0.91–0.91) | 6.31× (6.27–6.34) | 0.43× (0.42–0.43) | 0.44× (0.44–0.44) | 1.08× (1.07–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.24× (0.23–0.25) | 1.83× (1.83–1.83) | 0.89× (0.88–0.89) | 6.07× (6.06–6.08) | 0.41× (0.41–0.41) | 0.42× (0.42–0.42) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.28) | 0.23× (0.22–0.23) | 1.82× (1.82–1.83) | 0.88× (0.88–0.89) | 6.04× (6.03–6.06) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.41–0.42) | 1.52× (1.51–1.53) | 0.74× (0.73–0.75) | 7.05× (7.02–7.09) | 0.44× (0.44–0.45) | 0.46× (0.45–0.47) | 0.68× (0.68–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.51–0.55) | 0.45× (0.41–0.50) | 1.19× (1.15–1.25) | 0.80× (0.77–0.84) | 3.92× (3.79–4.06) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.38× (0.37–0.39) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 52 MB | 0.53× (0.52–0.55) | 0.50× (0.44–0.56) | 0.95× (0.92–0.98) | 0.79× (0.76–0.81) | 2.45× (2.38–2.52) | 0.15× (0.15–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 765 | 1.31 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 982 | 2.01 | 1.51× (1.48–1.54) | 63% | 1.04× (1.03–1.05) | 1.02× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,876 | 1.85 | 1.38× (1.33–1.43) | 62% | 1.46× (1.45–1.47) | 1.63× (1.61–1.65) |

**Best:** mibz2 at 4 threads (1,876 MB/s); lbzip2 at 4 threads (183 MB/s); pbz2 at 4 threads (338 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.21, lbzip2 1t 0.04, lbzip2 2t 0.27, lbzip2 4t 0.27, pbz2 1t 0.00, pbz2 2t 0.27, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 16%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.27 | 0.02 | 0.06 | 0.112 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.2% |
| MTF + RLE2 | 1.16 | 16.2% |
| T-vector build | 1.09 | 15.1% |
| walk (the one each build uses) | 4.19 | 58.4% |
| of which: segment assembly | 0.22 | 3.0% |
| RLE1 | 0.13 | 1.8% |
| CRC | 0.10 | 1.3% |
| **total** | 7.19 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.368 | 0.924 | (in its total) | 2.51× (2.51–2.52) |  |
| walk | 1.453 | 2.777 | (in its total) | 1.91× (1.91–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.072 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.900 | 3.773 | 2.004 | 1.99× (1.98–1.99) | 1.06× (1.05–1.06) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 40m27s ± 5m01s |
| 4 threads | 16m21s ± 2m18s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m36s ± 1m23s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 9m36s ± 1m23s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.26 ns a byte of output at 4 threads (CPU, summed over them), 1.14 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

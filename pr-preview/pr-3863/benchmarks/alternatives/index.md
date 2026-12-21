# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3863/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`7b73828`](<https://github.com/lmmx/mibz2/commit/7b738283761724d55e96ae30a35976dfd5a2fde9>) (2026-12-21).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50803552392>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.271 s | 774 | 4.4 | 5.03× (5.02–5.05) | 11.46× (11.42–11.50) | 12.18× (12.14–12.22) | 13.47× (13.43–13.52) | 12.28× (12.22–12.33) | 12.92× (12.63–13.21) | 12.51× (12.43–12.58) | 3.93× (3.91–3.95) | 3.50× (3.47–3.54) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.222 s | 947 | 7.0 | 3.37× (3.25–3.50) | 7.24× (7.06–7.44) | 8.79× (8.54–9.03) | 8.72× (8.48–8.97) | 7.89× (7.67–8.13) | 15.67× (15.02–16.35) | 15.18× (14.71–15.65) | 4.77× (4.63–4.91) | 4.25× (4.10–4.41) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.112 s | 1,876 | 6.3 | 5.61× (5.54–5.69) | 10.30× (10.10–10.50) | 12.08× (11.89–12.27) | 11.94× (11.76–12.11) | 11.73× (11.54–11.93) | 30.99× (30.08–31.93) | 30.00× (29.54–30.47) | 9.43× (9.31–9.55) | 8.41× (8.24–8.57) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,360 | 2.8 | 0.71× (0.70–0.72) | 3.53× (3.36–3.70) | 4.93× (4.83–5.03) | 4.12× (4.01–4.22) | 7.09× (6.88–7.31) | 3.12× (3.05–3.19) | 3.16× (3.09–3.23) | 1.24× (1.20–1.28) | 1.41× (1.37–1.46) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,149 | 3.3 | 0.54× (0.53–0.55) | 2.96× (2.90–3.02) | 5.97× (5.85–6.10) | 3.56× (3.50–3.62) | 5.99× (5.89–6.10) | 2.67× (2.62–2.72) | 2.69× (2.64–2.74) | 1.06× (1.03–1.08) | 1.21× (1.17–1.24) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,149 | 3.3 | 0.54× (0.53–0.55) | 2.93× (2.87–2.99) | 5.84× (5.70–5.98) | 3.51× (3.44–3.59) | 5.95× (5.85–6.06) | 2.63× (2.58–2.69) | 2.66× (2.62–2.71) | 1.04× (1.02–1.07) | 1.19× (1.16–1.23) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 690 | 5.2 | 3.10× (3.07–3.13) | 3.58× (3.53–3.62) | 4.33× (4.28–4.39) | 4.64× (4.58–4.70) | 5.10× (5.03–5.17) | 3.43× (3.38–3.48) | 3.18× (3.13–3.23) | 2.18× (2.15–2.20) | 2.28× (2.14–2.43) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 929 | 6.5 | 2.31× (2.13–2.50) | 2.95× (2.71–3.20) | 4.13× (3.81–4.48) | 3.67× (3.36–4.01) | 4.92× (4.54–5.33) | 4.69× (4.31–5.09) | 4.34× (4.00–4.70) | 2.97× (2.75–3.21) | 3.12× (2.85–3.41) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,074 | 11.7 | 2.10× (2.02–2.18) | 2.30× (2.24–2.37) | 3.36× (3.18–3.54) | 2.67× (2.54–2.80) | 4.59× (4.45–4.73) | 5.32× (5.21–5.43) | 4.92× (4.83–5.02) | 3.37× (3.30–3.45) | 3.54× (3.33–3.76) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 42.3 | 1.61× (1.60–1.61) | 3.53× (3.52–3.55) | 3.21× (3.18–3.23) | 3.28× (3.27–3.29) | 3.64× (3.62–3.66) | 3.99× (3.96–4.01) | 4.14× (4.12–4.15) | 1.46× (1.46–1.47) | 1.45× (1.45–1.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 144 | 45.1 | 1.62× (1.60–1.64) | 3.52× (3.45–3.59) | 3.49× (3.42–3.56) | 4.27× (4.21–4.33) | 3.98× (3.93–4.03) | 7.03× (6.95–7.11) | 7.29× (7.21–7.38) | 2.58× (2.55–2.61) | 2.56× (2.53–2.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.047 s | 171 | 62.1 | 1.66× (1.60–1.72) | 3.37× (3.26–3.48) | 3.14× (3.05–3.24) | 3.93× (3.86–4.01) | 3.91× (3.84–3.98) | 8.34× (8.17–8.50) | 8.65× (8.48–8.82) | 3.06× (3.01–3.12) | 3.04× (2.98–3.10) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.114 s | 84 | 41.0 | 1.58× (1.57–1.58) | 3.74× (3.73–3.76) | 3.17× (3.13–3.21) | 3.29× (3.27–3.31) | 3.72× (3.68–3.76) | 4.50× (4.48–4.52) | 4.87× (4.84–4.90) | 1.62× (1.61–1.63) | 1.69× (1.68–1.70) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 43.3 | 1.52× (1.47–1.57) | 3.67× (3.51–3.83) | 3.33× (3.21–3.44) | 4.49× (4.31–4.68) | 3.88× (3.76–4.02) | 7.94× (7.67–8.23) | 8.60× (8.30–8.90) | 2.86× (2.77–2.96) | 2.98× (2.88–3.09) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 180 | 61.3 | 1.69× (1.64–1.75) | 3.50× (3.42–3.60) | 3.19× (3.10–3.28) | 4.23× (4.15–4.30) | 3.80× (3.74–3.86) | 9.64× (9.47–9.81) | 10.43× (10.26–10.62) | 3.48× (3.41–3.54) | 3.62× (3.55–3.69) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,111 | 3.6 | 0.84× (0.82–0.86) | 3.42× (3.35–3.49) | 4.72× (4.62–4.81) | 3.84× (3.78–3.90) | 8.34× (8.19–8.49) | 2.95× (2.89–3.01) | 3.00× (2.96–3.04) | 1.26× (1.24–1.28) | 1.17× (1.14–1.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 858 | 4.8 | 0.53× (0.52–0.54) | 2.66× (2.61–2.71) | 5.40× (5.30–5.51) | 3.02× (2.96–3.08) | 6.48× (6.35–6.62) | 2.29× (2.25–2.33) | 2.33× (2.28–2.37) | 0.98× (0.96–0.99) | 0.90× (0.89–0.92) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 826 | 4.8 | 0.51× (0.51–0.52) | 2.55× (2.52–2.58) | 5.17× (5.10–5.23) | 2.91× (2.87–2.94) | 6.18× (6.11–6.25) | 2.19× (2.16–2.22) | 2.23× (2.20–2.26) | 0.93× (0.92–0.95) | 0.87× (0.86–0.88) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 305 | 11.5 | 2.33× (2.32–2.34) | 4.88× (4.86–4.90) | 5.56× (5.48–5.63) | 5.63× (5.61–5.65) | 5.72× (5.70–5.74) | 5.89× (5.87–5.92) | 5.85× (5.83–5.87) | 1.86× (1.86–1.87) | 1.76× (1.75–1.76) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 443 | 14.8 | 1.80× (1.62–2.01) | 3.78× (3.41–4.19) | 4.81× (4.43–5.22) | 4.80× (4.37–5.28) | 4.86× (4.41–5.36) | 8.09× (7.34–8.91) | 8.03× (7.27–8.86) | 2.56× (2.31–2.82) | 2.41× (2.19–2.66) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 506 | 23.4 | 1.83× (1.76–1.91) | 3.23× (3.12–3.35) | 4.25× (4.08–4.43) | 4.49× (4.31–4.68) | 4.63× (4.46–4.81) | 9.61× (9.28–9.94) | 9.54× (9.22–9.87) | 3.04× (2.93–3.14) | 2.86× (2.76–2.97) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.01× (4.99–5.02) | 11.37× (11.33–11.41) | 12.09× (12.06–12.13) | 13.39× (13.35–13.44) | 12.20× (12.15–12.26) | 12.84× (12.55–13.13) | 12.43× (12.36–12.50) | 3.91× (3.89–3.93) | 3.47× (3.43–3.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.25× (3.20–3.30) | 7.44× (7.32–7.55) | 8.21× (8.08–8.35) | 8.97× (8.84–9.10) | 7.78× (7.66–7.90) | 8.12× (7.88–8.37) | 7.86× (7.73–7.99) | 2.47× (2.44–2.51) | 2.19× (2.15–2.24) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.85× (5.75–5.94) | 11.81× (11.67–11.96) | 12.65× (12.47–12.84) | 13.82× (13.58–14.05) | 12.32× (12.10–12.54) | 9.13× (8.88–9.38) | 8.84× (8.69–8.98) | 2.78× (2.73–2.83) | 2.47× (2.42–2.52) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.72–0.75) | 3.16× (3.09–3.23) | 4.21× (4.11–4.32) | 3.78× (3.68–3.89) | 6.45× (6.25–6.66) | 2.90× (2.83–2.96) | 2.93× (2.87–2.99) | 1.21× (1.16–1.25) | 0.89× (0.86–0.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.57–0.58) | 2.67× (2.64–2.71) | 5.13× (5.08–5.19) | 3.23× (3.19–3.28) | 5.37× (5.30–5.44) | 2.43× (2.39–2.46) | 2.45× (2.42–2.49) | 1.01× (0.99–1.03) | 0.74× (0.73–0.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 2.97× (2.92–3.02) | 5.13× (5.03–5.24) | 3.25× (3.19–3.32) | 5.43× (5.34–5.51) | 2.45× (2.41–2.49) | 2.48× (2.44–2.52) | 1.02× (1.00–1.05) | 0.75× (0.73–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.98× (2.95–3.02) | 3.30× (3.26–3.35) | 3.90× (3.85–3.95) | 4.43× (4.37–4.49) | 4.87× (4.80–4.94) | 3.29× (3.24–3.35) | 3.05× (3.01–3.10) | 2.11× (2.08–2.14) | 2.06× (2.00–2.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.55× (2.52–2.59) | 2.87× (2.83–2.91) | 3.45× (3.41–3.48) | 3.65× (3.61–3.69) | 4.02× (3.97–4.07) | 2.63× (2.60–2.66) | 2.44× (2.41–2.47) | 1.68× (1.65–1.71) | 1.65× (1.61–1.68) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.11× (2.04–2.19) | 1.94× (1.89–2.00) | 2.40× (2.35–2.45) | 2.35× (2.28–2.42) | 2.47× (2.40–2.54) | 1.49× (1.45–1.52) | 1.38× (1.34–1.41) | 0.95× (0.93–0.97) | 0.93× (0.90–0.96) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.59× (1.59–1.60) | 3.41× (3.40–3.43) | 3.11× (3.09–3.13) | 3.24× (3.22–3.25) | 3.59× (3.57–3.61) | 3.93× (3.91–3.95) | 4.08× (4.06–4.10) | 1.46× (1.45–1.46) | 1.43× (1.42–1.43) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.56× (1.55–1.57) | 3.38× (3.36–3.41) | 3.09× (3.06–3.11) | 3.92× (3.90–3.95) | 3.45× (3.43–3.46) | 3.69× (3.68–3.71) | 3.83× (3.81–3.86) | 1.37× (1.36–1.38) | 1.34× (1.33–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.79× (1.73–1.85) | 3.33× (3.20–3.48) | 2.86× (2.78–2.93) | 3.77× (3.71–3.83) | 3.38× (3.33–3.44) | 2.67× (2.63–2.72) | 2.77× (2.72–2.83) | 0.99× (0.97–1.01) | 0.97× (0.95–0.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.56–1.57) | 3.65× (3.63–3.67) | 3.10× (3.07–3.14) | 3.25× (3.24–3.27) | 3.68× (3.65–3.72) | 4.45× (4.43–4.47) | 4.81× (4.79–4.84) | 1.61× (1.61–1.62) | 1.62× (1.61–1.63) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.48–1.57) | 3.57× (3.48–3.67) | 3.05× (2.97–3.13) | 4.14× (4.02–4.27) | 3.51× (3.42–3.60) | 4.16× (4.05–4.27) | 4.50× (4.38–4.62) | 1.51× (1.47–1.55) | 1.51× (1.47–1.55) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.84× (1.80–1.88) | 3.66× (3.58–3.74) | 2.78× (2.70–2.86) | 3.90× (3.83–3.98) | 3.38× (3.32–3.44) | 2.98× (2.92–3.03) | 3.22× (3.17–3.27) | 1.08× (1.06–1.10) | 1.08× (1.06–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.86× (0.85–0.88) | 2.90× (2.85–2.95) | 4.00× (3.94–4.06) | 3.40× (3.34–3.45) | 7.20× (7.07–7.33) | 2.65× (2.60–2.70) | 2.69× (2.66–2.72) | 1.22× (1.21–1.23) | 0.89× (0.87–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.59× (0.57–0.60) | 2.18× (2.14–2.22) | 4.21× (4.14–4.28) | 2.68× (2.63–2.73) | 5.54× (5.42–5.66) | 2.02× (1.97–2.06) | 2.05× (2.01–2.09) | 0.93× (0.91–0.95) | 0.68× (0.66–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.43× (2.35–2.52) | 4.13× (4.06–4.21) | 2.67× (2.64–2.70) | 5.46× (5.39–5.52) | 2.00× (1.98–2.02) | 2.04× (2.01–2.06) | 0.92× (0.91–0.94) | 0.67× (0.66–0.68) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.28–2.30) | 4.67× (4.65–4.70) | 5.34× (5.31–5.36) | 5.48× (5.45–5.50) | 5.57× (5.55–5.59) | 5.73× (5.71–5.76) | 5.69× (5.68–5.71) | 1.84× (1.83–1.84) | 1.71× (1.70–1.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.85× (1.82–1.89) | 3.77× (3.70–3.85) | 4.52× (4.44–4.61) | 4.78× (4.69–4.87) | 4.42× (4.34–4.50) | 4.44× (4.35–4.52) | 4.41× (4.33–4.48) | 1.42× (1.40–1.45) | 1.32× (1.30–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.94× (1.87–2.02) | 3.25× (3.12–3.39) | 3.65× (3.51–3.80) | 3.97× (3.82–4.13) | 3.67× (3.54–3.81) | 2.81× (2.71–2.92) | 2.79× (2.68–2.90) | 0.90× (0.87–0.94) | 0.84× (0.81–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.48× (0.46–0.50) | 1.68× (1.67–1.69) | 1.36× (1.35–1.37) | 18.99× (18.92–19.06) | 0.47× (0.47–0.47) | 0.49× (0.48–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.34–0.38) | 0.52× (0.43–0.63) | 0.73× (0.70–0.77) | 0.63× (0.60–0.66) | 5.82× (5.56–6.09) | 0.14× (0.14–0.15) | 0.15× (0.14–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.84–0.86) | 1.29× (1.05–1.60) | 1.48× (1.46–1.50) | 1.33× (1.30–1.36) | 8.78× (8.64–8.92) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.92) | 0.91× (0.91–0.92) | 4.81× (4.80–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.78–4.82) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.93) | 4.78× (4.77–4.79) | 0.29× (0.29–0.29) | 0.30× (0.30–0.31) | 1.01× (1.00–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.54× (0.51–0.56) | 2.18× (2.17–2.18) | 0.87× (0.86–0.88) | 10.27× (10.23–10.30) | 0.86× (0.85–0.86) | 0.88× (0.87–0.88) | 0.95× (0.95–0.96) | 0.47× (0.47–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.68–0.72) | 0.69× (0.64–0.74) | 1.65× (1.60–1.71) | 0.85× (0.82–0.87) | 6.01× (5.83–6.20) | 0.50× (0.48–0.52) | 0.51× (0.49–0.53) | 0.56× (0.54–0.58) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.66–0.72) | 0.72× (0.66–0.78) | 1.24× (1.22–1.27) | 0.77× (0.75–0.80) | 3.67× (3.58–3.76) | 0.29× (0.29–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.19× (1.18–1.20) | 0.76× (0.75–0.76) | 5.28× (5.25–5.31) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.57× (0.55–0.58) | 0.45× (0.42–0.48) | 1.02× (1.00–1.03) | 0.79× (0.76–0.82) | 3.50× (3.46–3.53) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.35–0.35) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.70–0.73) | 0.51× (0.50–0.52) | 0.97× (0.96–0.98) | 0.92× (0.91–0.93) | 2.82× (2.78–2.86) | 0.17× (0.17–0.18) | 0.18× (0.18–0.18) | 0.27× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.33× (5.31–5.34) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.51–0.54) | 0.41× (0.38–0.44) | 0.93× (0.91–0.95) | 0.77× (0.74–0.80) | 3.20× (3.14–3.26) | 0.20× (0.20–0.21) | 0.21× (0.21–0.21) | 0.32× (0.31–0.33) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.63–0.65) | 0.49× (0.46–0.53) | 0.86× (0.84–0.87) | 0.89× (0.86–0.92) | 2.48× (2.43–2.52) | 0.15× (0.15–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.44–0.45) | 0.24× (0.23–0.25) | 1.26× (1.25–1.26) | 0.91× (0.90–0.91) | 6.30× (6.28–6.32) | 0.42× (0.41–0.42) | 0.44× (0.44–0.44) | 1.07× (1.07–1.08) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.90–0.91) | 6.10× (6.09–6.12) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.89× (0.89–0.90) | 6.07× (6.05–6.10) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.02–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.74× (0.74–0.74) | 7.01× (6.99–7.02) | 0.44× (0.44–0.45) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.52–0.55) | 0.46× (0.42–0.50) | 1.19× (1.15–1.23) | 0.81× (0.78–0.83) | 3.94× (3.83–4.06) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.38× (0.37–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.49–0.52) | 0.47× (0.42–0.52) | 0.90× (0.88–0.93) | 0.75× (0.73–0.78) | 2.34× (2.27–2.40) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 774 | 1.30 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 947 | 2.04 | 1.58× (1.56–1.60) | 61% | 1.03× (1.02–1.05) | 1.03× (1.02–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,876 | 1.84 | 1.41× (1.38–1.43) | 60% | 1.46× (1.45–1.47) | 1.64× (1.62–1.67) |

**Best:** mibz2 at 4 threads (1,876 MB/s); lbzip2 at 4 threads (180 MB/s); pbz2 at 4 threads (330 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.20, lbzip2 1t 0.04, lbzip2 2t 0.21, lbzip2 4t 0.37, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 18%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.25 | 0.02 | 0.07 | 0.112 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3399 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 54.8s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.65 | 7.3% |
| MTF + RLE2 | 1.41 | 15.7% |
| T-vector build | 1.34 | 14.9% |
| walk (the one each build uses) | 5.29 | 58.9% |
| of which: segment assembly | 0.27 | 3.0% |
| RLE1 | 0.17 | 1.9% |
| CRC | 0.12 | 1.3% |
| **total** | 8.98 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.373 | 0.935 | (in its total) | 2.51× (2.51–2.52) |  |
| walk | 1.466 | 2.811 | (in its total) | 1.92× (1.91–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.073 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 1.918 | 3.819 | 1.989 | 1.99× (1.99–2.00) | 1.04× (1.03–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 39m25s ± 4m43s |
| 4 threads | 16m26s ± 2m19s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m14s ± 1m20s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 9m14s ± 1m20s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.21 ns a byte of output at 4 threads (CPU, summed over them), 1.10 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3398.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

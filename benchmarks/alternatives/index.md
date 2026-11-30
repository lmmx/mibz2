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

The latest record: [`5803b3d`](<https://github.com/lmmx/mibz2/commit/5803b3d63e0bcf2008ac07982c6739d5c7708c7d>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46477941140>)

INTEL(R) XEON(R) PLATINUM 8573C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.471 s | 445 | 6.8 | 3.43× (3.41–3.45) | 7.69× (7.63–7.75) | 8.21× (8.14–8.28) | 9.18× (9.12–9.25) | 8.17× (8.09–8.25) | 8.77× (8.71–8.84) | 8.38× (8.33–8.44) | 2.63× (2.61–2.65) | 2.45× (2.44–2.47) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.271 s | 774 | 7.6 | 3.31× (3.14–3.48) | 6.95× (6.61–7.31) | 8.28× (7.84–8.75) | 8.43× (8.01–8.86) | 7.38× (7.05–7.73) | 14.72× (13.98–15.50) | 14.07× (13.30–14.88) | 4.41× (4.19–4.65) | 4.12× (3.92–4.32) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.223 s | 939 | 11.8 | 3.64× (3.59–3.69) | 6.36× (6.13–6.59) | 7.23× (7.08–7.37) | 7.24× (7.16–7.32) | 7.04× (6.87–7.21) | 18.52× (18.20–18.85) | 17.70× (17.34–18.07) | 5.55× (5.45–5.66) | 5.18× (5.09–5.27) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.019 s | 1,072 | 3.0 | 0.66× (0.65–0.67) | 3.83× (3.78–3.88) | 4.90× (4.78–5.02) | 4.29× (4.25–4.34) | 7.09× (7.01–7.18) | 3.21× (3.18–3.25) | 3.20× (3.17–3.23) | 1.31× (1.29–1.33) | 1.11× (1.10–1.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.022 s | 905 | 3.7 | 0.53× (0.52–0.54) | 2.80× (2.75–2.85) | 5.70× (5.55–5.85) | 3.66× (3.61–3.71) | 5.99× (5.91–6.07) | 2.73× (2.69–2.77) | 2.72× (2.68–2.75) | 1.11× (1.09–1.13) | 0.94× (0.93–0.96) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.023 s | 873 | 3.7 | 0.48× (0.40–0.57) | 2.58× (2.24–2.98) | 5.02× (4.21–5.98) | 3.28× (2.76–3.91) | 5.43× (4.61–6.40) | 2.44× (2.05–2.90) | 2.43× (2.04–2.89) | 0.99× (0.83–1.18) | 0.84× (0.71–1.00) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.035 s | 558 | 5.7 | 3.11× (3.09–3.14) | 3.75× (3.71–3.78) | 4.29× (4.24–4.33) | 4.90× (4.86–4.95) | 5.29× (5.24–5.34) | 4.01× (3.97–4.05) | 3.27× (3.24–3.30) | 2.37× (2.29–2.45) | 2.31× (2.28–2.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.025 s | 787 | 7.2 | 2.37× (2.19–2.56) | 2.95× (2.69–3.23) | 4.17× (3.79–4.59) | 3.87× (3.57–4.19) | 5.21× (4.81–5.64) | 5.65× (5.22–6.11) | 4.61× (4.27–4.99) | 3.34× (3.09–3.62) | 3.25× (3.01–3.51) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.023 s | 845 | 13.3 | 2.32× (2.29–2.34) | 2.29× (2.26–2.32) | 3.39× (3.24–3.54) | 2.74× (2.67–2.81) | 4.69× (4.60–4.78) | 6.10× (5.99–6.21) | 4.98× (4.89–5.08) | 3.61× (3.50–3.73) | 3.51× (3.45–3.57) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.138 s | 58 | 52.2 | 1.49× (1.48–1.50) | 2.94× (2.91–2.98) | 2.61× (2.58–2.63) | 2.70× (2.68–2.72) | 2.99× (2.97–3.01) | 3.41× (3.39–3.43) | 3.47× (3.45–3.48) | 1.51× (1.47–1.54) | 1.48× (1.45–1.51) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.081 s | 99 | 56.4 | 1.43× (1.35–1.51) | 2.91× (2.69–3.15) | 2.67× (2.49–2.86) | 3.47× (3.30–3.65) | 3.15× (2.97–3.34) | 5.73× (5.39–6.09) | 5.82× (5.49–6.18) | 2.53× (2.38–2.70) | 2.49× (2.36–2.63) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.065 s | 124 | 74.6 | 1.64× (1.60–1.69) | 2.81× (2.76–2.87) | 2.78× (2.68–2.88) | 3.35× (3.26–3.44) | 3.39× (3.29–3.48) | 7.27× (7.05–7.50) | 7.39× (7.19–7.60) | 3.21× (3.06–3.37) | 3.16× (3.02–3.31) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.153 s | 63 | 48.4 | 1.48× (1.38–1.59) | 3.24× (3.02–3.47) | 2.71× (2.50–2.93) | 2.77× (2.58–2.97) | 3.11× (2.91–3.33) | 4.00× (3.74–4.29) | 4.15× (3.88–4.45) | 1.70× (1.58–1.82) | 1.69× (1.58–1.81) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.086 s | 111 | 52.1 | 1.52× (1.49–1.56) | 3.26× (3.20–3.32) | 2.94× (2.87–3.02) | 4.17× (4.04–4.31) | 3.46× (3.39–3.52) | 7.39× (7.24–7.54) | 7.67× (7.56–7.78) | 3.13× (3.03–3.23) | 3.12× (3.04–3.20) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.071 s | 135 | 72.8 | 1.72× (1.67–1.77) | 3.26× (3.11–3.42) | 2.90× (2.81–2.99) | 3.91× (3.74–4.08) | 3.47× (3.35–3.60) | 8.96× (8.75–9.18) | 9.30× (9.10–9.50) | 3.80× (3.66–3.93) | 3.78× (3.68–3.89) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.012 s | 851 | 4.0 | 0.74× (0.73–0.75) | 3.47× (3.39–3.55) | 5.08× (4.96–5.21) | 3.87× (3.80–3.94) | 8.05× (7.92–8.17) | 2.88× (2.82–2.94) | 2.90× (2.85–2.95) | 1.24× (1.22–1.26) | 1.75× (1.71–1.79) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.015 s | 669 | 5.2 | 0.52× (0.51–0.53) | 2.75× (2.69–2.81) | 4.78× (4.64–4.93) | 3.12× (3.01–3.24) | 6.36× (6.23–6.50) | 2.28× (2.23–2.32) | 2.29× (2.25–2.34) | 0.98× (0.96–1.00) | 1.38× (1.35–1.42) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.015 s | 654 | 5.2 | 0.52× (0.51–0.53) | 2.73× (2.68–2.78) | 4.73× (4.61–4.86) | 3.06× (3.02–3.10) | 6.26× (6.17–6.35) | 2.25× (2.22–2.28) | 2.27× (2.23–2.30) | 0.97× (0.95–0.99) | 1.37× (1.34–1.39) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.067 s | 237 | 12.9 | 2.26× (2.24–2.29) | 4.54× (4.49–4.60) | 5.25× (5.18–5.32) | 5.39× (5.34–5.44) | 5.40× (5.32–5.48) | 5.57× (5.50–5.64) | 5.45× (5.41–5.49) | 1.84× (1.82–1.85) | 1.82× (1.79–1.85) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.047 s | 340 | 17.0 | 1.77× (1.53–2.05) | 3.61× (3.35–3.88) | 4.31× (3.87–4.80) | 4.73× (4.19–5.34) | 4.54× (4.08–5.05) | 7.46× (6.71–8.30) | 7.31× (6.58–8.11) | 2.46× (2.23–2.72) | 2.43× (2.19–2.71) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.040 s | 395 | 26.0 | 1.86× (1.79–1.93) | 3.10× (3.01–3.20) | 4.44× (3.99–4.93) | 4.39× (4.24–4.55) | 4.49× (4.36–4.62) | 9.19× (8.96–9.43) | 9.00× (8.78–9.23) | 3.04× (2.95–3.12) | 3.00× (2.92–3.08) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.42× (3.41–3.44) | 7.66× (7.60–7.72) | 8.17× (8.10–8.23) | 9.15× (9.09–9.22) | 8.14× (8.06–8.22) | 8.74× (8.68–8.81) | 8.36× (8.30–8.41) | 2.62× (2.61–2.64) | 2.44× (2.42–2.45) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.21× (3.17–3.24) | 7.22× (7.14–7.29) | 7.95× (7.88–8.02) | 8.86× (8.72–9.00) | 7.47× (7.35–7.59) | 7.84× (7.78–7.91) | 7.50× (7.44–7.55) | 2.35× (2.34–2.37) | 2.19× (2.17–2.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.49× (3.41–3.58) | 6.66× (6.46–6.87) | 6.87× (6.75–6.99) | 7.59× (7.44–7.73) | 6.69× (6.59–6.80) | 4.96× (4.86–5.05) | 4.74× (4.65–4.83) | 1.49× (1.46–1.52) | 1.38× (1.35–1.41) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.69× (0.67–0.70) | 3.24× (3.19–3.30) | 4.46× (4.40–4.52) | 4.01× (3.96–4.06) | 6.57× (6.49–6.65) | 3.02× (2.99–3.06) | 3.01× (2.98–3.04) | 1.28× (1.26–1.30) | 1.02× (1.00–1.03) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.56× (0.56–0.57) | 2.71× (2.68–2.75) | 5.01× (4.89–5.12) | 3.38× (3.33–3.43) | 5.46× (5.38–5.54) | 2.52× (2.49–2.55) | 2.51× (2.48–2.55) | 1.07× (1.05–1.09) | 0.85× (0.84–0.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.51× (0.43–0.60) | 2.84× (2.40–3.36) | 4.54× (3.82–5.38) | 3.10× (2.62–3.68) | 5.06× (4.31–5.93) | 2.31× (1.95–2.73) | 2.30× (1.94–2.72) | 0.98× (0.82–1.16) | 0.78× (0.66–0.92) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.01× (2.99–3.04) | 3.44× (3.42–3.47) | 4.02× (3.99–4.05) | 4.72× (4.68–4.76) | 5.09× (5.05–5.13) | 3.87× (3.83–3.90) | 3.17× (3.14–3.19) | 2.31× (2.23–2.39) | 2.15× (2.13–2.17) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.56× (2.52–2.61) | 2.93× (2.89–2.98) | 3.50× (3.42–3.57) | 3.84× (3.76–3.92) | 4.15× (4.08–4.23) | 3.07× (3.02–3.13) | 2.52× (2.47–2.57) | 1.84× (1.78–1.89) | 1.71× (1.68–1.74) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.31× (2.29–2.33) | 1.93× (1.90–1.97) | 2.39× (2.36–2.42) | 2.37× (2.33–2.41) | 2.44× (2.40–2.49) | 1.64× (1.62–1.67) | 1.35× (1.32–1.37) | 0.98× (0.96–1.01) | 0.92× (0.90–0.93) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.49× (1.48–1.50) | 2.89× (2.87–2.91) | 2.55× (2.52–2.58) | 2.68× (2.66–2.70) | 2.97× (2.95–2.99) | 3.38× (3.36–3.40) | 3.43× (3.41–3.45) | 1.50× (1.47–1.54) | 1.44× (1.42–1.47) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.41× (1.35–1.47) | 2.80× (2.67–2.93) | 2.43× (2.32–2.54) | 3.26× (3.11–3.41) | 2.78× (2.66–2.91) | 3.08× (2.94–3.22) | 3.13× (2.99–3.27) | 1.37× (1.30–1.44) | 1.31× (1.26–1.37) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.79× (1.75–1.83) | 3.01× (2.95–3.08) | 2.53× (2.46–2.59) | 3.32× (3.26–3.38) | 2.94× (2.88–3.01) | 2.36× (2.30–2.42) | 2.40× (2.34–2.45) | 1.05× (1.00–1.09) | 1.01× (0.97–1.04) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.47× (1.37–1.58) | 3.18× (2.97–3.41) | 2.66× (2.45–2.88) | 2.75× (2.57–2.94) | 3.09× (2.89–3.31) | 3.97× (3.71–4.24) | 4.12× (3.85–4.40) | 1.69× (1.57–1.81) | 1.64× (1.53–1.77) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.48–1.51) | 3.23× (3.20–3.27) | 2.68× (2.66–2.70) | 3.79× (3.67–3.90) | 3.08× (3.04–3.12) | 3.84× (3.78–3.89) | 3.98× (3.94–4.02) | 1.63× (1.59–1.67) | 1.59× (1.56–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.86× (1.81–1.91) | 3.39× (3.28–3.50) | 2.58× (2.48–2.68) | 3.54× (3.40–3.68) | 3.06× (2.96–3.17) | 2.76× (2.69–2.84) | 2.87× (2.80–2.93) | 1.17× (1.13–1.22) | 1.14× (1.12–1.17) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.77× (0.76–0.78) | 2.80× (2.76–2.84) | 4.07× (4.00–4.13) | 3.49× (3.44–3.55) | 7.14× (7.02–7.26) | 2.64× (2.58–2.69) | 2.65× (2.61–2.70) | 1.21× (1.19–1.23) | 0.96× (0.94–0.98) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.19× (2.15–2.23) | 4.08× (3.99–4.16) | 2.84× (2.74–2.93) | 5.58× (5.47–5.69) | 2.05× (2.02–2.09) | 2.07× (2.03–2.10) | 0.94× (0.92–0.96) | 0.75× (0.73–0.77) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.56) | 2.54× (2.42–2.65) | 4.06× (3.99–4.13) | 2.84× (2.79–2.88) | 5.59× (5.51–5.67) | 2.07× (2.03–2.10) | 2.08× (2.04–2.11) | 0.95× (0.92–0.97) | 0.76× (0.74–0.77) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.23× (2.21–2.25) | 4.39× (4.36–4.43) | 5.06× (4.99–5.12) | 5.28× (5.23–5.33) | 5.29× (5.22–5.36) | 5.45× (5.39–5.52) | 5.34× (5.30–5.38) | 1.82× (1.80–1.83) | 1.70× (1.68–1.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.81× (1.79–1.83) | 3.63× (3.52–3.74) | 4.21× (4.15–4.28) | 4.73× (4.65–4.80) | 4.20× (4.14–4.25) | 4.19× (4.13–4.25) | 4.10× (4.05–4.16) | 1.40× (1.38–1.42) | 1.30× (1.29–1.32) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.93× (1.85–2.02) | 3.22× (3.14–3.30) | 3.75× (3.50–4.02) | 3.88× (3.79–3.98) | 3.52× (3.47–3.58) | 2.70× (2.65–2.75) | 2.64× (2.59–2.69) | 0.90× (0.88–0.92) | 0.84× (0.82–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.27× (0.27–0.27) | 1.01× (1.01–1.02) | 0.81× (0.81–0.82) | 11.43× (11.40–11.47) | 0.28× (0.27–0.28) | 0.29× (0.28–0.30) | 0.44× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.37) | 0.47× (0.41–0.53) | 0.72× (0.69–0.75) | 0.61× (0.59–0.64) | 5.79× (5.56–6.03) | 0.14× (0.13–0.15) | 0.15× (0.14–0.15) | 0.22× (0.21–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.36× (0.34–0.38) | 0.50× (0.44–0.57) | 0.64× (0.61–0.67) | 0.57× (0.54–0.60) | 3.76× (3.59–3.94) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.18× (0.17–0.19) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.84× (4.84–4.85) | 0.29× (0.29–0.29) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.93× (0.92–0.93) | 4.83× (4.81–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.83× (4.81–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.68× (0.67–0.69) | 0.56× (0.55–0.58) | 2.24× (2.22–2.25) | 0.88× (0.87–0.89) | 10.56× (10.49–10.63) | 0.87× (0.86–0.87) | 0.90× (0.89–0.92) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.72× (0.71–0.73) | 0.67× (0.62–0.73) | 1.71× (1.68–1.74) | 0.86× (0.85–0.88) | 6.22× (6.13–6.31) | 0.51× (0.50–0.52) | 0.53× (0.52–0.54) | 0.57× (0.56–0.58) | 0.28× (0.28–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.72× (0.71–0.73) | 0.77× (0.73–0.81) | 1.27× (1.26–1.28) | 0.79× (0.77–0.80) | 3.80× (3.78–3.83) | 0.30× (0.30–0.30) | 0.31× (0.31–0.32) | 0.34× (0.34–0.34) | 0.17× (0.17–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.31× (0.31–0.32) | 1.16× (1.15–1.16) | 0.73× (0.73–0.74) | 5.13× (5.11–5.16) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 41 MB | 0.47× (0.46–0.48) | 0.37× (0.34–0.41) | 0.86× (0.83–0.88) | 0.68× (0.65–0.71) | 2.97× (2.89–3.04) | 0.19× (0.18–0.19) | 0.20× (0.19–0.20) | 0.30× (0.29–0.31) | 0.15× (0.15–0.15) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.65× (0.63–0.66) | 0.46× (0.46–0.47) | 0.88× (0.87–0.90) | 0.83× (0.81–0.85) | 2.58× (2.53–2.62) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.41× (0.41–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.83–0.83) | 5.18× (5.17–5.19) | 0.32× (0.32–0.33) | 0.34× (0.34–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 43 MB | 0.46× (0.44–0.47) | 0.33× (0.30–0.36) | 0.81× (0.79–0.84) | 0.69× (0.66–0.73) | 2.81× (2.72–2.89) | 0.18× (0.17–0.18) | 0.19× (0.18–0.19) | 0.28× (0.27–0.29) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.59–0.61) | 0.47× (0.44–0.51) | 0.80× (0.78–0.82) | 0.83× (0.80–0.86) | 2.32× (2.26–2.37) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.44–0.45) | 0.24× (0.24–0.25) | 1.28× (1.27–1.28) | 0.92× (0.92–0.92) | 6.41× (6.39–6.43) | 0.43× (0.42–0.43) | 0.44× (0.43–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.24× (0.23–0.24) | 1.86× (1.85–1.87) | 0.90× (0.89–0.90) | 6.17× (6.15–6.19) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.05× (1.04–1.06) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.27–0.28) | 0.23× (0.23–0.23) | 1.84× (1.84–1.85) | 0.89× (0.88–0.90) | 6.13× (6.11–6.15) | 0.41× (0.40–0.41) | 0.42× (0.41–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.52–1.53) | 0.73× (0.72–0.74) | 7.06× (7.03–7.10) | 0.43× (0.43–0.43) | 0.46× (0.46–0.47) | 0.69× (0.68–0.69) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.48× (0.47–0.50) | 0.42× (0.38–0.46) | 1.09× (1.05–1.14) | 0.72× (0.70–0.75) | 3.62× (3.51–3.75) | 0.22× (0.21–0.23) | 0.24× (0.23–0.25) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.53) | 0.50× (0.45–0.56) | 0.93× (0.90–0.96) | 0.76× (0.74–0.79) | 2.37× (2.33–2.42) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 445 | 2.25 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 774 | 2.52 | 1.11× (1.11–1.12) | 84% | 1.05× (1.04–1.06) | 1.05× (1.03–1.06) |
| 4: all 4 CPUs, sharing SMT siblings | 939 | 3.95 | 1.76× (1.73–1.79) | 53% | 1.53× (1.49–1.58) | 1.80× (1.77–1.83) |

**Best:** mibz2 at 4 threads (939 MB/s); lbzip2 at 4 threads (150 MB/s); pbz2 at 4 threads (261 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.75, mibz2 4t 0.98, lbzip2 1t 0.05, lbzip2 2t 0.24, lbzip2 4t 0.33, pbz2 1t 0.00, pbz2 2t 0.33, pbz2 4t 0.37. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 10%, mibz2 4t 10%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.06 | 0.66 | 0.02 | 0.08 | 0.223 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3000 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 1m07s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 7.4% |
| MTF + RLE2 | 1.68 | 17.1% |
| T-vector build | 1.57 | 16.0% |
| walk (the one each build uses) | 5.50 | 55.9% |
| of which: segment assembly | 0.29 | 3.0% |
| RLE1 | 0.19 | 1.9% |
| CRC | 0.13 | 1.3% |
| **total** | 9.83 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.509 | 1.324 | (in its total) | 2.60× (2.60–2.61) |  |
| walk | 1.700 | 3.084 | (in its total) | 1.82× (1.81–1.84) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.096 | 0.095 | (in its total) | 0.99× (0.95–1.03) |  |
| inverse BWT, total | 2.305 | 4.505 | 2.383 | 1.96× (1.95–1.97) | 1.04× (1.03–1.04) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 1h08m ± 8m20s |
| 4 threads | 32m27s ± 4m35s |
| 4 threads, the sample's overlap gap as a fixed cost | 24m16s ± 3m28s |
| the scanner alone (its serial part) | 9m10s ± 30.2s |
| the workers alone, over 4 | 24m16s ± 3m28s |

At 4 threads the workers bound it. Per byte: the scanner 5.3 ns a byte of bz2, the workers 3.18 ns a byte of output at 4 threads (CPU, summed over them), 1.94 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: INTEL(R) XEON(R) PLATINUM 8573C, 4 cores, reported clock 3000.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

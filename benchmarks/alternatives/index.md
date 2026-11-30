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

The latest record: [`30981c5`](<https://github.com/lmmx/mibz2/commit/30981c5aff1e37a246f7321489d078e7dcb01c69>) (2026-11-30).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/46467207477>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.366 s | 574 | 4.7 | 3.82× (3.81–3.84) | 8.69× (8.64–8.74) | 9.22× (9.18–9.27) | 10.19× (10.14–10.24) | 9.20× (9.16–9.23) | 9.62× (9.60–9.64) | 9.37× (9.34–9.40) | 2.99× (2.98–3.00) | 2.65× (2.63–2.67) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.222 s | 946 | 5.5 | 3.45× (3.28–3.63) | 7.31× (6.94–7.70) | 8.78× (8.32–9.26) | 8.76× (8.27–9.28) | 7.89× (7.50–8.31) | 15.57× (14.79–16.39) | 15.16× (14.38–15.97) | 4.83× (4.59–5.09) | 4.29× (4.08–4.52) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.179 s | 1,172 | 8.8 | 3.62× (3.56–3.67) | 6.59× (6.48–6.70) | 7.81× (7.62–8.00) | 7.66× (7.56–7.77) | 7.48× (7.37–7.58) | 19.46× (19.17–19.76) | 18.95× (18.64–19.26) | 6.04× (5.95–6.13) | 5.37× (5.26–5.47) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,394 | 2.2 | 0.73× (0.71–0.74) | 3.51× (3.43–3.59) | 5.01× (4.89–5.12) | 4.15× (4.07–4.23) | 7.12× (6.99–7.26) | 3.15× (3.08–3.23) | 3.20× (3.14–3.26) | 1.25× (1.23–1.26) | 1.42× (1.39–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,140 | 2.7 | 0.53× (0.52–0.54) | 2.92× (2.87–2.97) | 5.84× (5.68–6.00) | 3.48× (3.42–3.55) | 5.92× (5.81–6.03) | 2.62× (2.57–2.67) | 2.66× (2.61–2.72) | 1.04× (1.01–1.07) | 1.18× (1.16–1.20) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,143 | 2.6 | 0.53× (0.53–0.54) | 2.93× (2.88–2.98) | 5.90× (5.81–6.00) | 3.50× (3.45–3.55) | 5.94× (5.85–6.03) | 2.63× (2.58–2.67) | 2.66× (2.62–2.71) | 1.04× (1.02–1.06) | 1.18× (1.17–1.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 674 | 4.2 | 3.07× (3.02–3.11) | 3.50× (3.46–3.55) | 4.25× (4.19–4.31) | 4.55× (4.50–4.60) | 5.02× (4.96–5.08) | 3.35× (3.31–3.40) | 3.13× (3.08–3.17) | 2.19× (2.16–2.22) | 2.24× (2.11–2.36) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,032 | 5.2 | 2.62× (2.44–2.80) | 3.26× (3.08–3.45) | 4.46× (4.31–4.61) | 4.01× (3.76–4.27) | 5.36× (5.13–5.61) | 5.10× (4.87–5.34) | 4.75× (4.54–4.97) | 3.33× (3.20–3.47) | 3.40× (3.22–3.58) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,068 | 9.0 | 2.18× (2.10–2.27) | 2.31× (2.22–2.39) | 3.37× (3.16–3.60) | 2.73× (2.60–2.86) | 4.68× (4.49–4.87) | 5.36× (5.17–5.55) | 4.99× (4.80–5.19) | 3.50× (3.37–3.64) | 3.57× (3.32–3.83) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.104 s | 77 | 35.8 | 1.51× (1.51–1.52) | 3.34× (3.30–3.37) | 3.06× (3.03–3.09) | 3.14× (3.12–3.15) | 3.44× (3.43–3.46) | 3.80× (3.79–3.81) | 3.88× (3.86–3.90) | 1.37× (1.37–1.37) | 1.36× (1.35–1.37) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.061 s | 132 | 38.6 | 1.46× (1.38–1.55) | 3.28× (3.07–3.50) | 3.13× (2.97–3.31) | 3.88× (3.65–4.11) | 3.60× (3.43–3.77) | 6.39× (6.06–6.75) | 6.53× (6.19–6.89) | 2.31× (2.18–2.44) | 2.29× (2.17–2.42) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.049 s | 164 | 51.4 | 1.62× (1.57–1.66) | 3.13× (3.06–3.19) | 3.06× (2.97–3.15) | 3.75× (3.67–3.84) | 3.75× (3.65–3.86) | 8.03× (7.85–8.22) | 8.20× (8.01–8.39) | 2.90× (2.83–2.97) | 2.88× (2.81–2.94) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.117 s | 82 | 33.2 | 1.56× (1.55–1.56) | 3.73× (3.70–3.75) | 3.15× (3.13–3.16) | 3.32× (3.31–3.33) | 3.66× (3.65–3.68) | 4.48× (4.47–4.49) | 4.73× (4.71–4.74) | 1.58× (1.58–1.59) | 1.65× (1.65–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.066 s | 146 | 35.9 | 1.49× (1.41–1.57) | 3.54× (3.39–3.70) | 3.27× (3.10–3.46) | 4.42× (4.16–4.70) | 3.76× (3.58–3.96) | 7.78× (7.40–8.19) | 8.21× (7.81–8.63) | 2.75× (2.62–2.89) | 2.87× (2.73–3.02) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 174 | 50.2 | 1.63× (1.60–1.66) | 3.38× (3.25–3.51) | 3.10× (3.02–3.17) | 4.11× (3.99–4.23) | 3.69× (3.61–3.78) | 9.43× (9.22–9.64) | 9.95× (9.74–10.16) | 3.33× (3.26–3.40) | 3.48× (3.40–3.56) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,087 | 2.9 | 0.81× (0.79–0.84) | 3.37× (3.32–3.41) | 4.65× (4.58–4.71) | 3.77× (3.72–3.83) | 8.18× (8.05–8.30) | 2.88× (2.84–2.93) | 2.94× (2.89–2.98) | 1.24× (1.19–1.29) | 1.15× (1.13–1.17) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 862 | 3.8 | 0.53× (0.52–0.54) | 2.65× (2.58–2.71) | 5.39× (5.25–5.54) | 2.99× (2.93–3.06) | 6.43× (6.30–6.57) | 2.26× (2.23–2.30) | 2.30× (2.27–2.34) | 0.97× (0.95–0.99) | 0.90× (0.88–0.92) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 844 | 3.7 | 0.52× (0.51–0.53) | 2.60× (2.53–2.67) | 5.09× (4.82–5.38) | 2.95× (2.89–3.02) | 6.35× (6.23–6.47) | 2.22× (2.17–2.26) | 2.26× (2.21–2.31) | 0.95× (0.92–0.99) | 0.88× (0.86–0.91) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.053 s | 298 | 9.4 | 2.32× (2.31–2.33) | 4.83× (4.78–4.89) | 5.53× (5.50–5.56) | 5.55× (5.53–5.58) | 5.63× (5.61–5.65) | 5.80× (5.78–5.82) | 5.66× (5.64–5.67) | 1.85× (1.85–1.86) | 1.83× (1.75–1.90) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 423 | 12.2 | 1.83× (1.73–1.94) | 3.83× (3.68–3.98) | 4.86× (4.66–5.08) | 4.89× (4.74–5.05) | 4.91× (4.74–5.08) | 8.20× (7.95–8.46) | 8.00× (7.75–8.26) | 2.62× (2.54–2.70) | 2.58× (2.44–2.74) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 506 | 18.4 | 1.90× (1.84–1.97) | 3.30× (3.16–3.44) | 4.30× (4.14–4.45) | 4.60× (4.41–4.79) | 4.73× (4.54–4.93) | 9.78× (9.44–10.13) | 9.54× (9.21–9.89) | 3.13× (3.01–3.24) | 3.08× (2.94–3.23) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 3.81× (3.80–3.82) | 8.63× (8.58–8.69) | 9.17× (9.13–9.22) | 10.15× (10.10–10.19) | 9.16× (9.12–9.19) | 9.58× (9.56–9.60) | 9.33× (9.29–9.36) | 2.98× (2.97–2.99) | 2.63× (2.61–2.65) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.34× (3.32–3.37) | 7.61× (7.52–7.70) | 8.38× (8.33–8.44) | 9.09× (9.02–9.16) | 7.88× (7.82–7.95) | 8.16× (8.11–8.22) | 7.95× (7.88–8.02) | 2.54× (2.52–2.56) | 2.24× (2.22–2.26) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.47× (3.39–3.55) | 6.94× (6.78–7.11) | 7.41× (7.23–7.59) | 8.09× (7.91–8.29) | 7.22× (7.05–7.39) | 5.23× (5.11–5.35) | 5.09× (4.98–5.21) | 1.63× (1.59–1.67) | 1.44× (1.40–1.47) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.76× (0.74–0.77) | 3.19× (3.11–3.26) | 4.29× (4.21–4.37) | 3.85× (3.77–3.93) | 6.53× (6.39–6.67) | 2.94× (2.87–3.02) | 2.99× (2.93–3.06) | 1.23× (1.21–1.25) | 0.90× (0.88–0.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.58) | 2.65× (2.61–2.69) | 5.07× (4.99–5.16) | 3.18× (3.13–3.22) | 5.33× (5.25–5.41) | 2.40× (2.36–2.44) | 2.44× (2.40–2.49) | 1.00× (0.97–1.03) | 0.73× (0.72–0.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.57) | 2.99× (2.92–3.06) | 5.18× (5.08–5.29) | 3.26× (3.21–3.30) | 5.44× (5.36–5.52) | 2.45× (2.41–2.50) | 2.49× (2.45–2.54) | 1.02× (1.00–1.04) | 0.75× (0.74–0.76) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.91–2.99) | 3.26× (3.20–3.31) | 3.81× (3.76–3.86) | 4.36× (4.31–4.41) | 4.80× (4.75–4.85) | 3.23× (3.19–3.27) | 3.01× (2.97–3.06) | 2.13× (2.10–2.16) | 2.03× (2.00–2.07) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.58× (2.51–2.64) | 2.85× (2.78–2.92) | 3.42× (3.35–3.50) | 3.65× (3.56–3.73) | 4.02× (3.93–4.11) | 2.62× (2.56–2.68) | 2.45× (2.39–2.50) | 1.73× (1.69–1.77) | 1.65× (1.62–1.68) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.28× (2.21–2.35) | 1.97× (1.91–2.05) | 2.44× (2.38–2.51) | 2.39× (2.31–2.47) | 2.54× (2.46–2.62) | 1.51× (1.46–1.55) | 1.40× (1.36–1.45) | 0.99× (0.96–1.02) | 0.95× (0.92–0.98) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.50–1.51) | 3.26× (3.24–3.28) | 2.98× (2.96–2.99) | 3.10× (3.08–3.12) | 3.40× (3.39–3.42) | 3.75× (3.74–3.77) | 3.83× (3.81–3.85) | 1.36× (1.36–1.37) | 1.34× (1.34–1.35) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.46× (1.45–1.47) | 3.19× (3.15–3.22) | 2.91× (2.89–2.93) | 3.68× (3.65–3.70) | 3.24× (3.20–3.28) | 3.48× (3.45–3.51) | 3.55× (3.52–3.58) | 1.26× (1.25–1.28) | 1.25× (1.24–1.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.77× (1.72–1.81) | 3.31× (3.23–3.41) | 2.86× (2.80–2.91) | 3.70× (3.61–3.79) | 3.31× (3.23–3.39) | 2.61× (2.55–2.67) | 2.66× (2.60–2.72) | 0.95× (0.93–0.97) | 0.93× (0.91–0.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.54–1.55) | 3.63× (3.62–3.65) | 3.09× (3.07–3.10) | 3.29× (3.27–3.30) | 3.62× (3.61–3.64) | 4.43× (4.41–4.45) | 4.67× (4.66–4.69) | 1.57× (1.57–1.58) | 1.58× (1.58–1.58) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.50× (1.48–1.51) | 3.52× (3.50–3.55) | 3.03× (3.01–3.05) | 4.06× (4.02–4.09) | 3.42× (3.39–3.45) | 4.10× (4.06–4.13) | 4.32× (4.28–4.36) | 1.46× (1.45–1.47) | 1.46× (1.45–1.48) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.77× (1.74–1.80) | 3.60× (3.51–3.69) | 2.74× (2.68–2.80) | 3.78× (3.69–3.86) | 3.31× (3.25–3.38) | 2.92× (2.86–2.98) | 3.08× (3.02–3.14) | 1.04× (1.02–1.06) | 1.04× (1.02–1.07) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.82–0.87) | 2.85× (2.81–2.89) | 3.99× (3.92–4.06) | 3.36× (3.31–3.42) | 7.11× (6.98–7.25) | 2.61× (2.56–2.66) | 2.65× (2.60–2.70) | 1.20× (1.17–1.24) | 0.88× (0.87–0.90) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.18× (2.11–2.25) | 4.20× (4.11–4.29) | 2.67× (2.61–2.74) | 5.52× (5.37–5.68) | 2.01× (1.97–2.06) | 2.05× (2.00–2.09) | 0.93× (0.91–0.95) | 0.68× (0.67–0.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.45× (2.35–2.56) | 4.11× (4.05–4.18) | 2.70× (2.65–2.76) | 5.59× (5.48–5.70) | 2.02× (1.98–2.06) | 2.05× (2.01–2.09) | 0.93× (0.90–0.96) | 0.69× (0.67–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.27–2.29) | 4.65× (4.63–4.66) | 5.31× (5.29–5.33) | 5.42× (5.40–5.44) | 5.50× (5.47–5.52) | 5.66× (5.63–5.68) | 5.52× (5.50–5.54) | 1.83× (1.82–1.83) | 1.69× (1.69–1.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.84× (1.82–1.85) | 3.76× (3.69–3.82) | 4.46× (4.42–4.50) | 4.69× (4.63–4.74) | 4.32× (4.28–4.35) | 4.35× (4.31–4.39) | 4.24× (4.21–4.28) | 1.40× (1.40–1.41) | 1.30× (1.29–1.31) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.02× (1.96–2.08) | 3.38× (3.33–3.43) | 3.78× (3.74–3.83) | 4.08× (3.99–4.18) | 3.81× (3.75–3.87) | 2.88× (2.84–2.93) | 2.81× (2.77–2.86) | 0.93× (0.92–0.94) | 0.86× (0.85–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 27 MB | 0.32× (0.32–0.32) | 0.29× (0.27–0.30) | 1.01× (1.01–1.01) | 0.81× (0.81–0.82) | 11.41× (11.39–11.43) | 0.28× (0.28–0.28) | 0.29× (0.29–0.30) | 0.45× (0.44–0.45) | 0.22× (0.22–0.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.54× (0.47–0.63) | 0.72× (0.70–0.74) | 0.62× (0.60–0.64) | 5.77× (5.57–5.97) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 82 MB | 0.37× (0.36–0.39) | 0.53× (0.46–0.61) | 0.66× (0.63–0.69) | 0.58× (0.55–0.61) | 3.87× (3.73–4.01) | 0.09× (0.09–0.10) | 0.10× (0.09–0.10) | 0.15× (0.14–0.15) | 0.07× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.92× (0.92–0.92) | 0.92× (0.91–0.92) | 4.85× (4.84–4.86) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.03× (1.03–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.95× (1.95–1.96) | 0.93× (0.92–0.93) | 4.84× (4.83–4.85) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.18) | 1.95× (1.94–1.95) | 0.92× (0.92–0.93) | 4.82× (4.80–4.84) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.55× (0.52–0.58) | 2.23× (2.22–2.25) | 0.87× (0.86–0.89) | 10.53× (10.45–10.61) | 0.86× (0.86–0.87) | 0.90× (0.88–0.91) | 0.98× (0.97–0.99) | 0.48× (0.48–0.49) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.73) | 0.73× (0.67–0.78) | 1.69× (1.65–1.73) | 0.85× (0.83–0.87) | 6.15× (6.03–6.29) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.68× (0.65–0.70) | 0.75× (0.69–0.82) | 1.21× (1.18–1.25) | 0.75× (0.72–0.78) | 3.65× (3.55–3.75) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.40× (0.40–0.40) | 0.32× (0.31–0.32) | 1.16× (1.16–1.17) | 0.73× (0.72–0.74) | 5.13× (5.11–5.15) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.53) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 40 MB | 0.49× (0.47–0.51) | 0.40× (0.37–0.43) | 0.89× (0.86–0.93) | 0.70× (0.68–0.73) | 3.08× (2.96–3.20) | 0.19× (0.19–0.20) | 0.20× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 49 MB | 0.63× (0.61–0.65) | 0.45× (0.44–0.46) | 0.86× (0.84–0.88) | 0.80× (0.78–0.82) | 2.50× (2.43–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.40× (0.40–0.41) | 0.31× (0.31–0.31) | 1.17× (1.17–1.17) | 0.83× (0.82–0.83) | 5.17× (5.15–5.18) | 0.33× (0.32–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 41 MB | 0.47× (0.46–0.49) | 0.37× (0.35–0.40) | 0.85× (0.82–0.88) | 0.71× (0.67–0.75) | 2.89× (2.79–2.99) | 0.18× (0.18–0.19) | 0.19× (0.19–0.20) | 0.29× (0.28–0.30) | 0.15× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 54 MB | 0.60× (0.58–0.61) | 0.48× (0.45–0.52) | 0.80× (0.79–0.82) | 0.79× (0.76–0.82) | 2.31× (2.27–2.36) | 0.14× (0.14–0.14) | 0.15× (0.15–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 19 MB | 0.45× (0.45–0.45) | 0.24× (0.23–0.24) | 1.28× (1.28–1.28) | 0.92× (0.91–0.92) | 6.39× (6.38–6.40) | 0.42× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.85× (1.85–1.86) | 0.90× (0.89–0.90) | 6.15× (6.14–6.17) | 0.40× (0.40–0.41) | 0.43× (0.42–0.43) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.86× (1.85–1.87) | 0.90× (0.89–0.90) | 6.16× (6.13–6.20) | 0.41× (0.40–0.41) | 0.43× (0.42–0.44) | 1.05× (1.04–1.05) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.41–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.03× (7.02–7.03) | 0.43× (0.43–0.43) | 0.46× (0.45–0.47) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 34 MB | 0.49× (0.47–0.50) | 0.43× (0.39–0.47) | 1.10× (1.07–1.14) | 0.75× (0.72–0.77) | 3.65× (3.55–3.75) | 0.22× (0.22–0.23) | 0.24× (0.23–0.25) | 0.36× (0.35–0.37) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.50–0.53) | 0.48× (0.45–0.52) | 0.93× (0.90–0.95) | 0.77× (0.75–0.79) | 2.38× (2.32–2.43) | 0.14× (0.14–0.14) | 0.15× (0.15–0.16) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 574 | 1.75 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 946 | 2.05 | 1.17× (1.17–1.18) | 81% | 1.03× (1.02–1.04) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,172 | 3.27 | 1.83× (1.79–1.87) | 51% | 1.47× (1.46–1.48) | 1.67× (1.66–1.68) |

**Best:** mibz2 at 4 threads (1,172 MB/s); lbzip2 at 4 threads (176 MB/s); pbz2 at 4 threads (320 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.78, mibz2 4t 0.96, lbzip2 1t 0.04, lbzip2 2t 0.22, lbzip2 4t 0.28, pbz2 1t 0.00, pbz2 2t 0.30, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.54 | 0.02 | 0.09 | 0.179 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (2700 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.9s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.52 | 7.0% |
| MTF + RLE2 | 1.17 | 15.9% |
| T-vector build | 1.09 | 14.8% |
| walk (the one each build uses) | 4.38 | 59.2% |
| of which: segment assembly | 0.22 | 3.0% |
| RLE1 | 0.14 | 1.8% |
| CRC | 0.10 | 1.3% |
| **total** | 7.40 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.382 | 0.939 | (in its total) | 2.46× (2.46–2.47) |  |
| walk | 1.529 | 2.903 | (in its total) | 1.90× (1.90–1.90) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.082 | 0.075 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 1.992 | 3.918 | 2.025 | 1.97× (1.97–1.97) | 1.02× (1.01–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 53m12s ± 6m32s |
| 4 threads | 26m19s ± 3m43s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m17s ± 2m47s |
| the scanner alone (its serial part) | 6m33s ± 32.9s |
| the workers alone, over 4 | 19m17s ± 2m47s |

At 4 threads the workers bound it. Per byte: the scanner 3.8 ns a byte of bz2, the workers 2.53 ns a byte of output at 4 threads (CPU, summed over them), 1.53 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 12 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 2700.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261122.9.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3405/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`2a34e81`](<https://github.com/lmmx/mibz2/commit/2a34e81643d2ff2b4bc2e042ab7a68a6290efd24>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49440370504>)

Intel(R) Xeon(R) 6973P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.267 s | 786 | 5.4 | 4.86× (4.73–4.99) | 11.64× (11.40–11.89) | 11.83× (11.47–12.20) | 12.98× (12.76–13.20) | 12.46× (12.33–12.60) | 12.53× (12.19–12.87) | 12.30× (11.99–12.62) | 3.61× (3.57–3.65) | 3.36× (3.28–3.44) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.206 s | 1,019 | 8.0 | 3.58× (3.37–3.81) | 8.01× (7.72–8.31) | 9.52× (9.11–9.96) | 9.26× (8.98–9.55) | 8.78× (8.52–9.05) | 16.05× (15.34–16.79) | 15.76× (15.04–16.51) | 4.62× (4.46–4.79) | 4.30× (4.13–4.48) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.176 s | 1,190 | 12.4 | 3.51× (3.42–3.60) | 6.72× (6.47–6.99) | 7.63× (7.24–8.03) | 7.43× (7.06–7.81) | 7.60× (7.24–7.98) | 18.59× (17.61–19.61) | 18.25× (17.38–19.17) | 5.35× (5.08–5.63) | 4.99× (4.79–5.19) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,303 | 3.5 | 0.66× (0.64–0.69) | 3.50× (3.35–3.66) | 4.85× (4.70–5.01) | 3.78× (3.65–3.92) | 6.99× (6.80–7.18) | 2.91× (2.81–3.02) | 2.98× (2.87–3.10) | 1.29× (1.26–1.33) | 1.34× (1.29–1.39) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.019 s | 1,075 | 4.4 | 0.47× (0.45–0.50) | 2.72× (2.62–2.81) | 5.57× (5.30–5.86) | 3.24× (3.07–3.42) | 5.64× (5.37–5.93) | 2.37× (2.26–2.48) | 2.43× (2.31–2.55) | 1.05× (1.02–1.09) | 1.09× (1.05–1.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.019 s | 1,072 | 4.3 | 0.49× (0.47–0.51) | 2.81× (2.70–2.92) | 5.54× (5.32–5.77) | 3.21× (3.07–3.35) | 5.83× (5.64–6.03) | 2.40× (2.26–2.55) | 2.46× (2.32–2.60) | 1.06× (1.02–1.11) | 1.11× (1.09–1.12) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 696 | 6.4 | 2.77× (2.67–2.88) | 3.49× (3.25–3.76) | 4.17× (4.04–4.29) | 4.56× (4.41–4.72) | 5.23× (5.06–5.40) | 3.29× (3.15–3.44) | 3.06× (2.91–3.22) | 2.14× (2.06–2.22) | 2.24× (2.13–2.36) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.021 s | 927 | 8.7 | 2.12× (2.00–2.26) | 2.87× (2.62–3.15) | 3.74× (3.35–4.17) | 3.49× (3.31–3.69) | 4.93× (4.68–5.19) | 4.33× (4.14–4.53) | 4.03× (3.81–4.25) | 2.81× (2.67–2.95) | 2.95× (2.70–3.22) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.022 s | 907 | 15.4 | 1.81× (1.67–1.95) | 1.90× (1.74–2.07) | 3.06× (2.81–3.32) | 2.26× (2.07–2.47) | 4.09× (3.76–4.45) | 4.35× (3.95–4.78) | 4.04× (3.66–4.46) | 2.82× (2.58–3.08) | 2.96× (2.76–3.17) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.098 s | 82 | 52.2 | 1.52× (1.47–1.57) | 3.38× (3.30–3.46) | 3.11× (3.00–3.22) | 3.23× (3.12–3.34) | 3.54× (3.43–3.66) | 3.86× (3.71–4.01) | 4.00× (3.89–4.12) | 1.42× (1.35–1.49) | 1.40× (1.35–1.44) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 139 | 57.5 | 1.51× (1.41–1.61) | 3.36× (3.19–3.54) | 3.44× (3.31–3.58) | 4.11× (3.87–4.36) | 3.77× (3.57–3.98) | 6.48× (6.11–6.87) | 6.72× (6.38–7.09) | 2.38× (2.26–2.51) | 2.34× (2.21–2.49) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.048 s | 166 | 78.1 | 1.58× (1.53–1.63) | 3.21× (3.12–3.30) | 3.10× (3.02–3.18) | 3.77× (3.67–3.86) | 3.83× (3.72–3.94) | 7.92× (7.67–8.19) | 8.22× (8.01–8.44) | 2.91× (2.79–3.04) | 2.87× (2.76–2.98) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.113 s | 85 | 50.0 | 1.44× (1.36–1.53) | 3.58× (3.37–3.80) | 3.10× (2.90–3.32) | 3.21× (3.00–3.42) | 3.57× (3.37–3.77) | 4.24× (4.00–4.49) | 4.56× (4.31–4.83) | 1.48× (1.40–1.58) | 1.59× (1.50–1.68) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 147 | 54.8 | 1.45× (1.37–1.53) | 3.49× (3.35–3.63) | 3.28× (3.17–3.39) | 4.29× (4.07–4.53) | 3.83× (3.64–4.02) | 7.44× (7.03–7.87) | 8.00× (7.55–8.49) | 2.60× (2.45–2.77) | 2.79× (2.59–3.00) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 175 | 77.2 | 1.56× (1.53–1.60) | 3.29× (3.20–3.38) | 3.15× (3.00–3.29) | 4.07× (3.90–4.25) | 3.68× (3.56–3.80) | 8.81× (8.39–9.25) | 9.48× (9.01–9.98) | 3.08× (2.91–3.26) | 3.30× (3.10–3.52) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.010 s | 1,026 | 4.8 | 0.80× (0.77–0.82) | 3.75× (3.44–4.08) | 4.59× (4.31–4.90) | 3.47× (3.31–3.65) | 8.01× (7.71–8.32) | 2.57× (2.49–2.66) | 2.65× (2.55–2.76) | 1.27× (1.23–1.31) | 1.08× (1.05–1.11) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.013 s | 781 | 6.4 | 0.48× (0.47–0.49) | 2.43× (2.36–2.50) | 5.16× (4.94–5.38) | 2.83× (2.59–3.08) | 6.31× (6.12–6.50) | 1.97× (1.91–2.04) | 2.04× (1.98–2.10) | 0.97× (0.94–1.01) | 0.83× (0.80–0.85) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 806 | 6.1 | 0.49× (0.47–0.50) | 2.57× (2.46–2.68) | 5.03× (4.90–5.16) | 2.79× (2.69–2.89) | 6.32× (6.20–6.45) | 2.02× (1.94–2.10) | 2.08× (1.99–2.19) | 1.00× (0.96–1.03) | 0.85× (0.83–0.87) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 308 | 14.1 | 2.26× (2.18–2.34) | 4.79× (4.65–4.95) | 5.40× (5.21–5.60) | 5.57× (5.27–5.89) | 5.87× (5.71–6.03) | 5.62× (5.40–5.84) | 5.45× (5.40–5.51) | 1.81× (1.77–1.84) | 1.83× (1.76–1.89) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.037 s | 424 | 18.9 | 1.79× (1.69–1.90) | 3.74× (3.59–3.91) | 4.78× (4.47–5.10) | 4.75× (4.51–5.00) | 5.04× (4.80–5.29) | 7.66× (7.39–7.93) | 7.44× (7.08–7.81) | 2.46× (2.30–2.64) | 2.49× (2.37–2.62) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.034 s | 470 | 30.5 | 1.75× (1.72–1.78) | 3.15× (3.07–3.24) | 4.15× (4.01–4.29) | 4.12× (3.95–4.31) | 4.55× (4.37–4.74) | 8.50× (8.01–9.02) | 8.25× (7.86–8.65) | 2.73× (2.57–2.91) | 2.76× (2.62–2.92) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.83× (4.71–4.96) | 11.56× (11.31–11.81) | 11.75× (11.39–12.12) | 12.90× (12.68–13.13) | 12.39× (12.25–12.53) | 12.45× (12.11–12.79) | 12.23× (11.91–12.55) | 3.59× (3.55–3.63) | 3.33× (3.25–3.42) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.41× (3.35–3.47) | 8.25× (8.11–8.39) | 8.82× (8.67–8.96) | 9.60× (9.34–9.87) | 8.78× (8.65–8.92) | 8.44× (8.24–8.65) | 8.29× (8.11–8.47) | 2.43× (2.40–2.47) | 2.26× (2.21–2.31) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.55× (3.39–3.73) | 7.53× (7.16–7.91) | 7.78× (7.36–8.21) | 8.41× (8.00–8.84) | 7.84× (7.47–8.23) | 5.37× (5.13–5.61) | 5.27× (4.91–5.65) | 1.55× (1.48–1.62) | 1.44× (1.35–1.52) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.70× (0.67–0.73) | 2.98× (2.88–3.08) | 4.03× (3.90–4.17) | 3.53× (3.40–3.66) | 6.43× (6.25–6.61) | 2.73× (2.64–2.83) | 2.80× (2.70–2.90) | 1.27× (1.24–1.30) | 0.92× (0.89–0.94) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.51× (0.49–0.53) | 2.35× (2.27–2.45) | 4.60× (4.36–4.86) | 2.99× (2.85–3.14) | 5.12× (4.90–5.35) | 2.19× (2.11–2.28) | 2.24× (2.15–2.34) | 1.02× (0.99–1.05) | 0.73× (0.70–0.77) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.52× (0.50–0.54) | 2.89× (2.74–3.05) | 4.60× (4.48–4.72) | 3.00× (2.87–3.14) | 5.35× (5.17–5.54) | 2.25× (2.12–2.39) | 2.31× (2.18–2.44) | 1.05× (1.00–1.09) | 0.75× (0.71–0.80) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.68× (2.57–2.78) | 3.28× (3.11–3.47) | 3.86× (3.75–3.97) | 4.37× (4.22–4.52) | 5.00× (4.84–5.16) | 3.17× (3.03–3.31) | 2.95× (2.81–3.10) | 2.07× (2.00–2.15) | 2.05× (1.95–2.15) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.20× (2.14–2.27) | 2.57× (2.48–2.66) | 3.11× (2.95–3.27) | 3.38× (3.21–3.56) | 3.81× (3.69–3.93) | 2.34× (2.26–2.43) | 2.18× (2.08–2.28) | 1.53× (1.47–1.60) | 1.51× (1.44–1.59) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.00× (1.90–2.09) | 1.76× (1.71–1.81) | 2.25× (2.12–2.38) | 2.17× (2.08–2.27) | 2.28× (2.18–2.39) | 1.30× (1.22–1.39) | 1.21× (1.13–1.30) | 0.85× (0.81–0.90) | 0.84× (0.80–0.89) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.51× (1.46–1.56) | 3.30× (3.21–3.39) | 3.04× (2.94–3.15) | 3.20× (3.09–3.30) | 3.50× (3.39–3.62) | 3.81× (3.67–3.96) | 3.95× (3.85–4.07) | 1.41× (1.35–1.48) | 1.36× (1.32–1.39) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.47× (1.41–1.54) | 3.28× (3.23–3.34) | 3.10× (2.98–3.22) | 3.78× (3.64–3.93) | 3.37× (3.32–3.41) | 3.49× (3.40–3.57) | 3.62× (3.55–3.69) | 1.29× (1.23–1.36) | 1.24× (1.20–1.29) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.71× (1.63–1.79) | 3.36× (3.21–3.51) | 2.81× (2.75–2.87) | 3.69× (3.63–3.76) | 3.35× (3.31–3.40) | 2.58× (2.51–2.66) | 2.68× (2.61–2.74) | 0.96× (0.90–1.01) | 0.92× (0.88–0.96) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.44× (1.35–1.52) | 3.49× (3.29–3.71) | 3.05× (2.85–3.25) | 3.18× (2.98–3.39) | 3.53× (3.34–3.74) | 4.19× (3.96–4.44) | 4.51× (4.26–4.77) | 1.48× (1.39–1.57) | 1.52× (1.43–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.44× (1.40–1.48) | 3.47× (3.36–3.57) | 3.03× (2.96–3.10) | 3.96× (3.81–4.11) | 3.49× (3.33–3.66) | 3.90× (3.73–4.09) | 4.20× (4.01–4.40) | 1.38× (1.31–1.45) | 1.41× (1.32–1.51) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.75× (1.71–1.78) | 3.54× (3.44–3.64) | 2.82× (2.68–2.98) | 3.78× (3.58–3.98) | 3.34× (3.17–3.52) | 2.80× (2.65–2.96) | 3.01× (2.84–3.19) | 0.99× (0.93–1.05) | 1.01× (0.93–1.10) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.82× (0.80–0.84) | 2.73× (2.63–2.85) | 3.74× (3.58–3.91) | 3.08× (2.93–3.24) | 6.94× (6.65–7.24) | 2.33× (2.25–2.42) | 2.40× (2.29–2.50) | 1.22× (1.18–1.27) | 0.87× (0.84–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.53× (0.51–0.54) | 1.98× (1.91–2.05) | 3.98× (3.77–4.20) | 2.57× (2.34–2.82) | 5.49× (5.31–5.68) | 1.80× (1.74–1.86) | 1.85× (1.79–1.90) | 0.94× (0.91–0.98) | 0.67× (0.64–0.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.53× (0.52–0.54) | 2.45× (2.37–2.54) | 3.92× (3.80–4.05) | 2.57× (2.48–2.67) | 5.58× (5.44–5.71) | 1.86× (1.79–1.94) | 1.92× (1.82–2.02) | 0.98× (0.94–1.01) | 0.70× (0.66–0.74) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.22× (2.14–2.30) | 4.61× (4.46–4.77) | 5.16× (4.96–5.36) | 5.43× (5.14–5.73) | 5.71× (5.57–5.86) | 5.47× (5.27–5.68) | 5.31× (5.27–5.36) | 1.78× (1.75–1.82) | 1.69× (1.63–1.76) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.84× (1.75–1.93) | 3.71× (3.60–3.82) | 4.35× (4.09–4.63) | 4.56× (4.34–4.79) | 4.47× (4.32–4.63) | 4.09× (4.01–4.18) | 3.97× (3.82–4.13) | 1.33× (1.25–1.42) | 1.27× (1.19–1.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.84× (1.78–1.89) | 3.14× (3.05–3.23) | 3.45× (3.38–3.52) | 3.64× (3.50–3.79) | 3.57× (3.44–3.71) | 2.49× (2.36–2.63) | 2.42× (2.32–2.53) | 0.81× (0.77–0.86) | 0.77× (0.73–0.81) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.49× (0.47–0.52) | 1.67× (1.67–1.68) | 1.35× (1.34–1.35) | 18.91× (18.86–18.96) | 0.47× (0.47–0.47) | 0.49× (0.48–0.49) | 0.74× (0.73–0.74) | 0.37× (0.36–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.35× (0.34–0.36) | 0.45× (0.37–0.55) | 0.73× (0.70–0.76) | 0.61× (0.59–0.62) | 5.76× (5.60–5.94) | 0.14× (0.14–0.15) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 85 MB | 0.36× (0.35–0.37) | 0.48× (0.41–0.56) | 0.63× (0.61–0.65) | 0.57× (0.55–0.58) | 3.74× (3.65–3.84) | 0.09× (0.09–0.09) | 0.09× (0.09–0.10) | 0.14× (0.14–0.15) | 0.07× (0.07–0.07) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.92) | 0.91× (0.90–0.92) | 4.82× (4.80–4.83) | 0.30× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.94–1.94) | 0.93× (0.93–0.93) | 4.82× (4.81–4.82) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.79–4.82) | 0.29× (0.29–0.30) | 0.30× (0.29–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 12 MB | 0.69× (0.68–0.69) | 0.55× (0.53–0.57) | 2.20× (2.19–2.22) | 0.86× (0.84–0.87) | 10.40× (10.33–10.47) | 0.87× (0.86–0.87) | 0.89× (0.88–0.90) | 0.97× (0.96–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.71× (0.63–0.80) | 1.68× (1.64–1.71) | 0.85× (0.83–0.88) | 6.11× (5.97–6.25) | 0.51× (0.49–0.52) | 0.52× (0.50–0.54) | 0.57× (0.55–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 39 MB | 0.66× (0.63–0.70) | 0.69× (0.64–0.75) | 1.18× (1.12–1.23) | 0.74× (0.71–0.78) | 3.51× (3.36–3.67) | 0.28× (0.27–0.29) | 0.29× (0.28–0.30) | 0.31× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.15× (1.15–1.15) | 0.72× (0.72–0.73) | 5.10× (5.09–5.11) | 0.33× (0.33–0.33) | 0.35× (0.34–0.35) | 0.52× (0.52–0.52) | 0.26× (0.26–0.26) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 39 MB | 0.50× (0.48–0.52) | 0.37× (0.34–0.40) | 0.89× (0.86–0.92) | 0.70× (0.67–0.74) | 3.08× (2.98–3.17) | 0.20× (0.19–0.20) | 0.21× (0.20–0.21) | 0.31× (0.30–0.32) | 0.16× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 50 MB | 0.63× (0.61–0.66) | 0.45× (0.44–0.47) | 0.86× (0.84–0.88) | 0.82× (0.80–0.84) | 2.51× (2.45–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 24 MB | 0.41× (0.40–0.41) | 0.31× (0.31–0.31) | 1.16× (1.16–1.16) | 0.82× (0.81–0.82) | 5.13× (5.12–5.13) | 0.33× (0.32–0.33) | 0.34× (0.33–0.35) | 0.52× (0.51–0.52) | 0.26× (0.26–0.26) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 42 MB | 0.47× (0.45–0.48) | 0.35× (0.32–0.38) | 0.84× (0.81–0.86) | 0.70× (0.68–0.73) | 2.86× (2.77–2.94) | 0.18× (0.17–0.19) | 0.19× (0.18–0.20) | 0.29× (0.28–0.30) | 0.14× (0.14–0.15) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 55 MB | 0.59× (0.58–0.60) | 0.47× (0.44–0.50) | 0.79× (0.78–0.80) | 0.82× (0.80–0.85) | 2.29× (2.26–2.31) | 0.14× (0.14–0.14) | 0.15× (0.14–0.15) | 0.22× (0.22–0.23) | 0.11× (0.11–0.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.25× (0.24–0.26) | 1.26× (1.26–1.27) | 0.91× (0.90–0.91) | 6.34× (6.31–6.37) | 0.43× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.90× (0.90–0.91) | 6.12× (6.09–6.14) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.28× (0.28–0.28) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.89–0.90) | 6.09× (6.06–6.12) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.49× (0.49–0.50) | 0.41× (0.41–0.41) | 1.49× (1.48–1.50) | 0.71× (0.71–0.72) | 6.91× (6.88–6.94) | 0.43× (0.43–0.43) | 0.45× (0.44–0.46) | 0.68× (0.67–0.68) | 0.33× (0.32–0.33) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 35 MB | 0.49× (0.47–0.50) | 0.43× (0.39–0.46) | 1.09× (1.06–1.12) | 0.74× (0.72–0.76) | 3.59× (3.51–3.66) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.34–0.36) | 0.17× (0.17–0.18) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 57 MB | 0.49× (0.48–0.50) | 0.45× (0.40–0.51) | 0.88× (0.86–0.91) | 0.73× (0.70–0.75) | 2.27× (2.21–2.33) | 0.14× (0.13–0.14) | 0.14× (0.14–0.15) | 0.21× (0.21–0.22) | 0.10× (0.10–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 786 | 1.28 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 1,019 | 1.90 | 1.47× (1.46–1.49) | 64% | 1.05× (1.03–1.08) | 1.04× (1.00–1.08) |
| 4: all 4 CPUs, sharing SMT siblings | 1,190 | 2.96 | 2.32× (2.21–2.44) | 37% | 1.51× (1.47–1.55) | 1.71× (1.61–1.81) |

**Best:** mibz2 at 4 threads (1,190 MB/s); lbzip2 at 4 threads (173 MB/s); pbz2 at 4 threads (334 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.05, lbzip2 1t 0.04, lbzip2 2t 0.18, lbzip2 4t 0.29, pbz2 1t 0.00, pbz2 2t 0.37, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 13%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.48 | 0.02 | 0.08 | 0.176 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (4200 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.4s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.1% |
| MTF + RLE2 | 1.60 | 15.2% |
| T-vector build | 1.55 | 14.7% |
| walk (the one each build uses) | 6.29 | 59.6% |
| of which: segment assembly | 0.33 | 3.1% |
| RLE1 | 0.20 | 1.9% |
| CRC | 0.14 | 1.3% |
| **total** | 10.54 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.346 | 0.870 | (in its total) | 2.50× (2.46–2.53) |  |
| walk | 1.424 | 2.635 | (in its total) | 1.85× (1.84–1.86) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.072 | (in its total) | 0.90× (0.90–0.91) |  |
| inverse BWT, total | 1.849 | 3.577 | 1.891 | 1.93× (1.91–1.94) | 1.02× (1.01–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 39m05s ± 4m35s |
| 4 threads | 26m24s ± 3m56s |
| 4 threads, the sample's overlap gap as a fixed cost | 17m45s ± 2m41s |
| the scanner alone (its serial part) | 6m33s ± 32.9s |
| the workers alone, over 4 | 17m45s ± 2m41s |

At 4 threads the workers bound it. Per byte: the scanner 3.8 ns a byte of bz2, the workers 2.33 ns a byte of output at 4 threads (CPU, summed over them), 1.07 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 11 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6973P-C, 4 cores, reported clock 4200.2 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1020-azure; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

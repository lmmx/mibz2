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

The latest record: [`bb1324b`](<https://github.com/lmmx/mibz2/commit/bb1324b835bcc56784e72cc2f8fddbfa5716db24>) (2026-12-15).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49512557497>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.284 s | 738 | 5.3 | 4.91× (4.90–4.92) | 11.16× (11.11–11.21) | 11.83× (11.79–11.86) | 13.03× (13.00–13.07) | 11.88× (11.83–11.92) | 12.39× (12.34–12.44) | 12.14× (12.10–12.18) | 3.84× (3.82–3.85) | 3.37× (3.36–3.39) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.222 s | 945 | 8.1 | 3.34× (3.13–3.58) | 7.18× (6.69–7.71) | 8.65× (8.07–9.28) | 8.54× (7.99–9.14) | 7.77× (7.26–8.32) | 15.45× (14.47–16.49) | 15.14× (14.15–16.19) | 4.79× (4.48–5.11) | 4.20× (3.93–4.49) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.179 s | 1,170 | 12.7 | 3.58× (3.55–3.62) | 6.55× (6.50–6.61) | 7.67× (7.58–7.76) | 7.60× (7.53–7.67) | 7.41× (7.37–7.46) | 19.65× (19.47–19.83) | 19.25× (19.10–19.40) | 6.09× (6.04–6.13) | 5.35× (5.31–5.38) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.012 s | 1,717 | 2.5 | 0.79× (0.72–0.86) | 4.25× (3.78–4.78) | 6.09× (5.41–6.86) | 4.88× (4.40–5.41) | 8.31× (7.47–9.24) | 3.78× (3.38–4.24) | 3.81× (3.40–4.27) | 1.39× (1.26–1.53) | 1.72× (1.53–1.93) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.016 s | 1,258 | 3.5 | 0.59× (0.55–0.62) | 3.29× (3.05–3.54) | 6.39× (6.10–6.70) | 3.83× (3.59–4.07) | 6.41× (6.05–6.80) | 2.92× (2.72–3.14) | 2.95× (2.74–3.17) | 1.07× (1.02–1.13) | 1.33× (1.24–1.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.015 s | 1,286 | 3.4 | 0.59× (0.56–0.63) | 3.32× (3.13–3.52) | 6.18× (5.84–6.55) | 3.89× (3.71–4.09) | 6.53× (6.22–6.85) | 2.94× (2.78–3.11) | 2.97× (2.81–3.14) | 1.08× (1.03–1.13) | 1.34× (1.26–1.42) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.026 s | 748 | 5.5 | 3.18× (3.09–3.27) | 3.75× (3.60–3.89) | 4.33× (4.28–4.39) | 4.81× (4.64–4.98) | 5.22× (5.06–5.39) | 3.55× (3.43–3.67) | 3.27× (3.16–3.38) | 2.30× (2.23–2.36) | 2.25× (2.16–2.33) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,086 | 6.9 | 2.57× (2.36–2.80) | 3.33× (3.01–3.68) | 4.52× (4.09–4.99) | 3.90× (3.56–4.27) | 5.26× (4.84–5.72) | 5.15× (4.72–5.62) | 4.75× (4.34–5.18) | 3.34× (3.06–3.64) | 3.26× (2.98–3.57) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.017 s | 1,130 | 12.2 | 2.32× (2.22–2.42) | 2.41× (2.21–2.64) | 3.48× (3.29–3.67) | 2.94× (2.78–3.10) | 4.79× (4.57–5.02) | 5.70× (5.43–5.98) | 5.25× (5.01–5.50) | 3.69× (3.53–3.86) | 3.61× (3.43–3.80) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 48.8 | 1.56× (1.50–1.63) | 3.44× (3.29–3.60) | 3.15× (3.01–3.29) | 3.25× (3.11–3.40) | 3.57× (3.42–3.73) | 3.95× (3.78–4.13) | 4.14× (3.97–4.33) | 1.41× (1.35–1.47) | 1.42× (1.35–1.48) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 142 | 51.5 | 1.52× (1.41–1.64) | 3.33× (3.08–3.60) | 3.28× (3.05–3.51) | 4.03× (3.75–4.33) | 3.70× (3.44–3.98) | 6.78× (6.30–7.29) | 7.10× (6.60–7.64) | 2.42× (2.25–2.61) | 2.43× (2.26–2.61) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 175 | 71.6 | 1.69× (1.64–1.74) | 3.33× (3.25–3.41) | 3.22× (3.11–3.34) | 3.96× (3.85–4.08) | 3.88× (3.76–3.99) | 8.68× (8.50–8.87) | 9.10× (8.91–9.29) | 3.10× (3.04–3.17) | 3.11× (3.04–3.18) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.114 s | 84 | 46.8 | 1.58× (1.57–1.59) | 3.77× (3.74–3.81) | 3.21× (3.18–3.24) | 3.36× (3.33–3.38) | 3.74× (3.69–3.78) | 4.57× (4.54–4.60) | 4.93× (4.90–4.97) | 1.61× (1.60–1.62) | 1.69× (1.68–1.70) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.064 s | 151 | 49.6 | 1.52× (1.44–1.61) | 3.59× (3.48–3.69) | 3.25× (3.14–3.37) | 4.40× (4.28–4.53) | 3.77× (3.63–3.91) | 8.02× (7.77–8.29) | 8.66× (8.39–8.94) | 2.83× (2.75–2.92) | 2.97× (2.88–3.06) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 183 | 70.4 | 1.69× (1.64–1.73) | 3.46× (3.38–3.55) | 3.19× (3.10–3.27) | 4.26× (4.12–4.39) | 3.73× (3.65–3.81) | 9.88× (9.65–10.12) | 10.67× (10.42–10.92) | 3.49× (3.40–3.57) | 3.65× (3.57–3.74) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.007 s | 1,429 | 3.2 | 0.89× (0.86–0.93) | 4.09× (3.68–4.54) | 5.70× (5.10–6.37) | 4.43× (4.05–4.85) | 9.52× (8.73–10.38) | 3.42× (3.10–3.77) | 3.48× (3.16–3.83) | 1.35× (1.27–1.43) | 1.40× (1.26–1.54) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 952 | 4.8 | 0.57× (0.55–0.59) | 2.93× (2.78–3.08) | 5.40× (5.20–5.61) | 3.22× (3.09–3.36) | 6.82× (6.58–7.06) | 2.44× (2.34–2.55) | 2.48× (2.38–2.60) | 0.96× (0.92–1.00) | 1.00× (0.95–1.04) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 922 | 4.9 | 0.55× (0.53–0.57) | 2.80× (2.69–2.92) | 5.17× (4.97–5.37) | 3.11× (3.01–3.22) | 6.53× (6.30–6.78) | 2.34× (2.25–2.43) | 2.38× (2.29–2.47) | 0.92× (0.88–0.96) | 0.95× (0.92–0.99) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.050 s | 316 | 12.6 | 2.40× (2.36–2.43) | 4.99× (4.91–5.08) | 5.72× (5.65–5.79) | 5.78× (5.70–5.87) | 5.84× (5.78–5.91) | 6.04× (5.95–6.14) | 6.05× (5.95–6.15) | 1.92× (1.89–1.94) | 1.79× (1.76–1.82) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.034 s | 470 | 16.3 | 1.96× (1.86–2.06) | 4.19× (4.12–4.27) | 5.34× (4.99–5.72) | 5.33× (5.20–5.47) | 5.28× (5.16–5.40) | 9.02× (8.81–9.24) | 9.03× (8.80–9.27) | 2.86× (2.80–2.93) | 2.67× (2.60–2.74) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.029 s | 541 | 25.0 | 2.01× (1.94–2.08) | 3.53× (3.42–3.64) | 4.45× (4.33–4.58) | 4.86× (4.71–5.02) | 4.99× (4.77–5.23) | 10.52× (10.16–10.90) | 10.53× (10.17–10.91) | 3.34× (3.23–3.45) | 3.12× (3.01–3.23) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.89× (4.88–4.90) | 11.09× (11.04–11.14) | 11.76× (11.72–11.80) | 12.98× (12.94–13.01) | 11.82× (11.78–11.87) | 12.33× (12.28–12.38) | 12.09× (12.05–12.13) | 3.82× (3.81–3.84) | 3.35× (3.33–3.36) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.26× (3.24–3.28) | 7.49× (7.43–7.55) | 8.20× (8.15–8.26) | 8.94× (8.89–8.99) | 7.79× (7.75–7.83) | 8.12× (8.07–8.17) | 7.96× (7.92–7.99) | 2.52× (2.50–2.53) | 2.20× (2.19–2.22) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 3.36× (3.32–3.40) | 6.79× (6.73–6.85) | 7.18× (7.13–7.24) | 7.86× (7.80–7.92) | 7.04× (6.99–7.09) | 5.18× (5.14–5.22) | 5.07× (5.04–5.11) | 1.61× (1.59–1.62) | 1.41× (1.40–1.42) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.81× (0.75–0.88) | 3.79× (3.40–4.22) | 5.01× (4.52–5.55) | 4.49× (4.06–4.97) | 7.58× (6.81–8.43) | 3.50× (3.13–3.92) | 3.54× (3.16–3.96) | 1.35× (1.23–1.49) | 1.06× (0.96–1.16) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.62× (0.59–0.65) | 2.96× (2.76–3.18) | 5.57× (5.25–5.92) | 3.50× (3.29–3.73) | 5.81× (5.47–6.16) | 2.68× (2.50–2.88) | 2.71× (2.52–2.91) | 1.04× (0.98–1.09) | 0.81× (0.76–0.86) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.62× (0.59–0.65) | 3.39× (3.20–3.59) | 5.61× (5.35–5.89) | 3.61× (3.44–3.79) | 5.97× (5.69–6.27) | 2.74× (2.59–2.89) | 2.77× (2.62–2.93) | 1.06× (1.01–1.11) | 0.83× (0.79–0.87) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 3.07× (2.98–3.17) | 3.45× (3.33–3.58) | 4.01× (3.87–4.15) | 4.63× (4.46–4.81) | 5.02× (4.86–5.20) | 3.43× (3.31–3.55) | 3.16× (3.05–3.28) | 2.23× (2.17–2.30) | 2.13× (2.06–2.20) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.72× (2.60–2.84) | 3.04× (2.92–3.17) | 3.64× (3.49–3.80) | 3.93× (3.75–4.11) | 4.25× (4.10–4.41) | 2.83× (2.70–2.96) | 2.61× (2.49–2.73) | 1.84× (1.77–1.92) | 1.76× (1.69–1.83) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.36× (2.22–2.52) | 2.06× (1.94–2.18) | 2.58× (2.45–2.73) | 2.55× (2.38–2.73) | 2.61× (2.48–2.76) | 1.60× (1.51–1.69) | 1.47× (1.39–1.56) | 1.04× (0.99–1.09) | 0.99× (0.94–1.04) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.55× (1.49–1.62) | 3.37× (3.23–3.52) | 3.07× (2.94–3.20) | 3.22× (3.08–3.36) | 3.53× (3.38–3.69) | 3.91× (3.74–4.09) | 4.10× (3.92–4.28) | 1.41× (1.35–1.47) | 1.38× (1.33–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.55× (1.54–1.56) | 3.37× (3.33–3.40) | 3.07× (3.04–3.09) | 3.92× (3.89–3.95) | 3.42× (3.39–3.46) | 3.76× (3.72–3.80) | 3.93× (3.89–3.97) | 1.35× (1.34–1.36) | 1.33× (1.32–1.34) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.73× (1.66–1.81) | 3.39× (3.34–3.45) | 2.87× (2.81–2.94) | 3.78× (3.70–3.86) | 3.32× (3.26–3.38) | 2.72× (2.68–2.76) | 2.85× (2.80–2.89) | 0.98× (0.96–0.99) | 0.96× (0.95–0.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.57× (1.56–1.58) | 3.71× (3.68–3.73) | 3.14× (3.13–3.16) | 3.33× (3.30–3.36) | 3.70× (3.66–3.75) | 4.53× (4.49–4.56) | 4.89× (4.85–4.93) | 1.60× (1.59–1.62) | 1.61× (1.60–1.62) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.52× (1.48–1.56) | 3.58× (3.49–3.67) | 3.06× (2.99–3.14) | 4.15× (4.04–4.25) | 3.48× (3.40–3.57) | 4.24× (4.13–4.35) | 4.57× (4.46–4.69) | 1.50× (1.47–1.54) | 1.51× (1.47–1.55) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.75–1.85) | 3.56× (3.45–3.66) | 2.71× (2.62–2.80) | 3.83× (3.72–3.95) | 3.27× (3.20–3.36) | 2.98× (2.90–3.05) | 3.21× (3.13–3.29) | 1.05× (1.03–1.08) | 1.06× (1.03–1.08) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.91× (0.87–0.94) | 3.37× (3.07–3.71) | 4.55× (4.23–4.88) | 3.91× (3.57–4.28) | 8.22× (7.52–9.00) | 3.05× (2.76–3.36) | 3.11× (2.82–3.43) | 1.29× (1.22–1.37) | 1.02× (0.94–1.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.62× (0.60–0.63) | 2.40× (2.29–2.50) | 4.43× (4.30–4.57) | 2.89× (2.78–3.01) | 5.91× (5.71–6.12) | 2.17× (2.09–2.27) | 2.22× (2.12–2.32) | 0.92× (0.90–0.95) | 0.73× (0.71–0.75) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.58× (0.57–0.60) | 2.73× (2.67–2.80) | 4.36× (4.21–4.51) | 2.87× (2.78–2.97) | 5.81× (5.60–6.04) | 2.13× (2.06–2.21) | 2.18× (2.10–2.26) | 0.91× (0.87–0.95) | 0.72× (0.70–0.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.36× (2.32–2.40) | 4.85× (4.76–4.93) | 5.50× (5.40–5.60) | 5.66× (5.56–5.76) | 5.72× (5.65–5.80) | 5.92× (5.81–6.03) | 5.92× (5.81–6.04) | 1.89× (1.87–1.92) | 1.75× (1.72–1.78) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.91× (1.89–1.94) | 3.92× (3.87–3.98) | 4.67× (4.60–4.75) | 4.96× (4.87–5.05) | 4.55× (4.46–4.64) | 4.65× (4.55–4.75) | 4.65× (4.54–4.76) | 1.49× (1.46–1.52) | 1.38× (1.35–1.40) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 2.04× (1.93–2.15) | 3.47× (3.37–3.57) | 3.86× (3.75–3.96) | 4.22× (4.12–4.31) | 3.91× (3.81–4.02) | 3.02× (2.93–3.12) | 3.03× (2.94–3.12) | 0.97× (0.94–0.99) | 0.89× (0.87–0.92) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.53× (0.53–0.54) | 0.49× (0.47–0.50) | 1.69× (1.68–1.69) | 1.35× (1.34–1.36) | 19.02× (18.99–19.05) | 0.47× (0.46–0.47) | 0.49× (0.48–0.50) | 0.74× (0.73–0.74) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.37× (0.35–0.38) | 0.58× (0.52–0.65) | 0.75× (0.72–0.78) | 0.63× (0.61–0.65) | 5.95× (5.74–6.16) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 79 MB | 0.39× (0.37–0.40) | 0.61× (0.52–0.73) | 0.68× (0.66–0.70) | 0.61× (0.59–0.62) | 3.97× (3.85–4.09) | 0.10× (0.09–0.10) | 0.10× (0.10–0.10) | 0.15× (0.15–0.16) | 0.08× (0.07–0.08) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.18× (0.18–0.19) | 0.91× (0.91–0.92) | 0.91× (0.90–0.92) | 4.81× (4.79–4.83) | 0.30× (0.30–0.30) | 0.31× (0.31–0.31) | 1.03× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.23–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.78–4.81) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.94) | 0.92× (0.92–0.93) | 4.79× (4.77–4.80) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.67–0.69) | 0.56× (0.54–0.58) | 2.20× (2.18–2.21) | 0.85× (0.83–0.87) | 10.35× (10.26–10.44) | 0.87× (0.86–0.87) | 0.88× (0.87–0.90) | 0.97× (0.95–0.98) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.69× (0.67–0.71) | 0.66× (0.57–0.76) | 1.65× (1.61–1.70) | 0.83× (0.81–0.85) | 5.97× (5.82–6.13) | 0.50× (0.48–0.51) | 0.51× (0.49–0.52) | 0.55× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.69× (0.67–0.71) | 0.76× (0.69–0.82) | 1.22× (1.18–1.25) | 0.76× (0.74–0.78) | 3.63× (3.53–3.74) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.31–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.20) | 0.75× (0.74–0.75) | 5.28× (5.25–5.31) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.57× (0.56–0.59) | 0.45× (0.42–0.48) | 1.00× (0.99–1.02) | 0.81× (0.80–0.83) | 3.46× (3.40–3.52) | 0.22× (0.22–0.23) | 0.23× (0.22–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.69–0.74) | 0.50× (0.49–0.52) | 0.95× (0.93–0.98) | 0.90× (0.88–0.93) | 2.77× (2.71–2.84) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.84–0.85) | 5.31× (5.30–5.32) | 0.34× (0.33–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.54) | 0.39× (0.36–0.42) | 0.92× (0.91–0.94) | 0.78× (0.76–0.81) | 3.15× (3.11–3.19) | 0.20× (0.20–0.20) | 0.21× (0.21–0.21) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 49 MB | 0.67× (0.64–0.69) | 0.51× (0.47–0.55) | 0.88× (0.86–0.91) | 0.91× (0.87–0.96) | 2.55× (2.47–2.62) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.25× (0.24–0.25) | 0.12× (0.12–0.13) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.24× (0.23–0.26) | 1.28× (1.27–1.28) | 0.92× (0.91–0.93) | 6.39× (6.34–6.43) | 0.43× (0.42–0.44) | 0.44× (0.44–0.45) | 1.10× (1.09–1.11) | 0.16× (0.16–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.29–0.30) | 0.23× (0.23–0.23) | 1.84× (1.83–1.85) | 0.89× (0.89–0.90) | 6.11× (6.08–6.14) | 0.41× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.22–0.23) | 1.82× (1.82–1.83) | 0.89× (0.89–0.89) | 6.06× (6.04–6.08) | 0.41× (0.40–0.41) | 0.42× (0.42–0.42) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.52) | 0.42× (0.42–0.43) | 1.54× (1.52–1.55) | 0.74× (0.73–0.75) | 7.12× (7.06–7.18) | 0.44× (0.43–0.44) | 0.47× (0.46–0.47) | 0.70× (0.69–0.71) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.51–0.54) | 0.45× (0.41–0.50) | 1.20× (1.14–1.25) | 0.79× (0.76–0.81) | 3.86× (3.75–3.98) | 0.24× (0.23–0.25) | 0.25× (0.25–0.26) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.54× (0.52–0.56) | 0.50× (0.46–0.54) | 0.96× (0.92–1.00) | 0.78× (0.74–0.82) | 2.49× (2.39–2.59) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.24× (0.23–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 738 | 1.36 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 945 | 2.07 | 1.52× (1.51–1.53) | 62% | 1.03× (1.01–1.04) | 1.01× (1.01–1.01) |
| 4: all 4 CPUs, sharing SMT siblings | 1,170 | 3.25 | 2.38× (2.36–2.40) | 40% | 1.46× (1.45–1.47) | 1.64× (1.62–1.65) |

**Best:** mibz2 at 4 threads (1,170 MB/s); lbzip2 at 4 threads (179 MB/s); pbz2 at 4 threads (327 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 0.96, lbzip2 1t 0.04, lbzip2 2t 0.20, lbzip2 4t 0.32, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 11%, mibz2 4t 11%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.55 | 0.02 | 0.07 | 0.179 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3900 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.0s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.74 | 7.1% |
| MTF + RLE2 | 1.60 | 15.2% |
| T-vector build | 1.53 | 14.6% |
| walk (the one each build uses) | 6.27 | 59.9% |
| of which: segment assembly | 0.31 | 3.0% |
| RLE1 | 0.19 | 1.8% |
| CRC | 0.14 | 1.3% |
| **total** | 10.48 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.372 | 0.937 | (in its total) | 2.52× (2.52–2.52) |  |
| walk | 1.521 | 2.922 | (in its total) | 1.92× (1.92–1.92) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.073 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.973 | 3.933 | 2.018 | 1.99× (1.99–2.00) | 1.02× (1.02–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 41m19s ± 4m55s |
| 4 threads | 26m03s ± 3m39s |
| 4 threads, the sample's overlap gap as a fixed cost | 19m47s ± 2m48s |
| the scanner alone (its serial part) | 6m15s ± 30.2s |
| the workers alone, over 4 | 19m47s ± 2m48s |

At 4 threads the workers bound it. Per byte: the scanner 3.6 ns a byte of bz2, the workers 2.59 ns a byte of output at 4 threads (CPU, summed over them), 1.15 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 13 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3900.0 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

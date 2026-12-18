# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3685/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`26e1ba2`](<https://github.com/lmmx/mibz2/commit/26e1ba219a82c79abcab3ed7cc1bb60e61975958>) (2026-12-17).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50174431434>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.275 s | 761 | 4.4 | 4.89× (4.87–4.91) | 11.26× (11.21–11.31) | 11.95× (11.90–12.00) | 13.26× (13.19–13.33) | 12.03× (11.98–12.07) | 12.56× (12.51–12.61) | 12.21× (12.13–12.28) | 3.86× (3.84–3.87) | 3.44× (3.42–3.46) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.216 s | 971 | 6.7 | 3.46× (3.38–3.54) | 7.55× (7.48–7.63) | 9.02× (8.94–9.10) | 9.02× (8.93–9.12) | 8.16× (8.10–8.23) | 16.06× (15.95–16.16) | 15.60× (15.50–15.70) | 4.93× (4.89–4.97) | 4.39× (4.35–4.43) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.112 s | 1,870 | 6.2 | 5.56× (5.43–5.68) | 10.16× (9.90–10.42) | 12.07× (11.85–12.29) | 11.85× (11.61–12.10) | 11.62× (11.37–11.88) | 30.49× (29.83–31.17) | 29.63× (28.95–30.32) | 9.36× (9.16–9.56) | 8.34× (8.15–8.54) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,370 | 2.7 | 0.69× (0.67–0.71) | 3.50× (3.43–3.56) | 4.98× (4.89–5.08) | 4.18× (4.05–4.32) | 7.19× (7.07–7.30) | 3.14× (3.09–3.20) | 3.18× (3.12–3.24) | 1.25× (1.22–1.28) | 1.41× (1.39–1.44) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,153 | 3.2 | 0.53× (0.52–0.54) | 2.98× (2.92–3.05) | 6.03× (5.89–6.16) | 3.58× (3.50–3.65) | 6.04× (5.88–6.20) | 2.68× (2.63–2.74) | 2.71× (2.65–2.77) | 1.07× (1.05–1.08) | 1.21× (1.18–1.23) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,146 | 3.2 | 0.52× (0.52–0.53) | 2.93× (2.88–2.98) | 5.92× (5.81–6.02) | 3.50× (3.43–3.56) | 5.98× (5.87–6.10) | 2.63× (2.59–2.67) | 2.66× (2.62–2.70) | 1.04× (1.02–1.07) | 1.18× (1.16–1.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 693 | 5.1 | 2.78× (2.74–2.83) | 3.60× (3.56–3.65) | 4.36× (4.31–4.42) | 4.67× (4.60–4.73) | 5.15× (5.09–5.21) | 3.46× (3.41–3.50) | 3.15× (3.11–3.19) | 2.19× (2.14–2.23) | 2.23× (2.14–2.32) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,026 | 6.3 | 2.30× (2.10–2.52) | 3.33× (2.88–3.86) | 4.42× (3.92–4.97) | 3.79× (3.50–4.11) | 5.20× (4.79–5.65) | 4.97× (4.59–5.38) | 4.53× (4.17–4.92) | 3.15× (2.91–3.40) | 3.20× (2.88–3.57) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,110 | 11.1 | 2.10× (2.03–2.17) | 2.31× (2.20–2.43) | 3.26× (3.01–3.52) | 2.75× (2.68–2.83) | 4.72× (4.54–4.90) | 5.49× (5.32–5.67) | 5.01× (4.84–5.17) | 3.48× (3.36–3.60) | 3.54× (3.32–3.78) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.100 s | 80 | 42.2 | 1.55× (1.55–1.56) | 3.45× (3.44–3.47) | 3.16× (3.11–3.22) | 3.20× (3.19–3.21) | 3.55× (3.53–3.57) | 3.91× (3.89–3.93) | 4.04× (4.03–4.06) | 1.42× (1.41–1.43) | 1.42× (1.41–1.42) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 137 | 44.8 | 1.60× (1.43–1.79) | 3.43× (3.19–3.70) | 3.39× (3.16–3.63) | 4.28× (3.93–4.67) | 3.79× (3.71–3.88) | 6.73× (6.59–6.87) | 6.96× (6.82–7.11) | 2.45× (2.39–2.51) | 2.44× (2.39–2.49) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.047 s | 171 | 61.2 | 1.67× (1.61–1.73) | 3.31× (3.20–3.42) | 3.08× (3.00–3.17) | 3.82× (3.68–3.96) | 3.88× (3.76–4.00) | 8.27× (8.03–8.51) | 8.55× (8.30–8.81) | 3.01× (2.93–3.09) | 3.00× (2.91–3.09) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 83 | 40.5 | 1.54× (1.53–1.55) | 3.69× (3.67–3.71) | 3.11× (3.08–3.13) | 3.25× (3.23–3.27) | 3.67× (3.65–3.69) | 4.46× (4.43–4.48) | 4.76× (4.74–4.78) | 1.59× (1.59–1.60) | 1.67× (1.66–1.68) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 149 | 43.1 | 1.51× (1.47–1.55) | 3.70× (3.54–3.87) | 3.31× (3.24–3.38) | 4.42× (4.32–4.52) | 3.87× (3.79–3.96) | 7.93× (7.76–8.11) | 8.48× (8.29–8.67) | 2.84× (2.78–2.90) | 2.97× (2.90–3.03) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 177 | 59.3 | 1.66× (1.61–1.72) | 3.43× (3.35–3.51) | 3.12× (3.06–3.19) | 4.16× (4.06–4.28) | 3.76× (3.68–3.85) | 9.56× (9.34–9.79) | 10.22× (9.99–10.47) | 3.42× (3.34–3.51) | 3.58× (3.49–3.66) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,093 | 3.6 | 0.82× (0.80–0.83) | 3.36× (3.31–3.41) | 4.63× (4.56–4.70) | 3.76× (3.71–3.82) | 8.21× (8.08–8.35) | 2.88× (2.84–2.92) | 2.93× (2.88–2.97) | 1.23× (1.20–1.25) | 1.15× (1.12–1.18) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 855 | 4.7 | 0.52× (0.51–0.53) | 2.65× (2.60–2.71) | 5.40× (5.29–5.51) | 3.01× (2.95–3.08) | 6.51× (6.37–6.65) | 2.27× (2.23–2.32) | 2.31× (2.26–2.36) | 0.97× (0.95–0.99) | 0.91× (0.88–0.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 848 | 4.6 | 0.52× (0.51–0.53) | 2.63× (2.59–2.66) | 5.14× (4.84–5.45) | 3.00× (2.94–3.06) | 6.43× (6.29–6.57) | 2.24× (2.21–2.28) | 2.28× (2.24–2.32) | 0.96× (0.93–0.98) | 0.90× (0.88–0.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 307 | 11.2 | 2.33× (2.32–2.34) | 4.91× (4.90–4.93) | 5.56× (5.50–5.61) | 5.66× (5.64–5.68) | 5.76× (5.74–5.78) | 5.93× (5.90–5.96) | 5.81× (5.79–5.82) | 1.88× (1.87–1.88) | 1.77× (1.76–1.77) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 440 | 14.3 | 1.84× (1.63–2.08) | 3.90× (3.70–4.12) | 4.82× (4.46–5.22) | 4.85× (4.47–5.25) | 4.89× (4.50–5.32) | 8.16× (7.52–8.85) | 7.98× (7.35–8.67) | 2.58× (2.37–2.80) | 2.43× (2.24–2.64) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.030 s | 525 | 22.5 | 1.92× (1.88–1.95) | 3.44× (3.38–3.51) | 4.46× (4.30–4.63) | 4.66× (4.60–4.73) | 4.87× (4.78–4.96) | 10.10× (9.92–10.28) | 9.88× (9.72–10.04) | 3.19× (3.14–3.25) | 3.01× (2.96–3.06) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.87× (4.85–4.88) | 11.18× (11.13–11.23) | 11.87× (11.82–11.91) | 13.19× (13.11–13.26) | 11.96× (11.91–12.01) | 12.49× (12.44–12.54) | 12.14× (12.06–12.21) | 3.84× (3.82–3.85) | 3.40× (3.38–3.42) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.27× (3.24–3.29) | 7.62× (7.53–7.70) | 8.33× (8.26–8.41) | 9.09× (9.03–9.15) | 7.90× (7.84–7.96) | 8.16× (8.10–8.22) | 7.93× (7.87–7.99) | 2.51× (2.49–2.53) | 2.22× (2.20–2.24) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.77× (5.71–5.83) | 11.75× (11.63–11.87) | 12.55× (12.37–12.72) | 13.71× (13.52–13.89) | 12.25× (12.09–12.40) | 8.97× (8.85–9.08) | 8.71× (8.61–8.82) | 2.76× (2.72–2.79) | 2.44× (2.41–2.47) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.71–0.73) | 3.16× (3.11–3.21) | 4.24× (4.17–4.32) | 3.84× (3.73–3.96) | 6.54× (6.44–6.63) | 2.92× (2.87–2.97) | 2.95× (2.90–3.00) | 1.22× (1.19–1.25) | 0.90× (0.88–0.91) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.58) | 2.70× (2.64–2.76) | 5.18× (5.05–5.31) | 3.26× (3.19–3.33) | 5.44× (5.29–5.58) | 2.46× (2.41–2.51) | 2.48× (2.43–2.54) | 1.03× (1.02–1.04) | 0.75× (0.74–0.77) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.55–0.56) | 3.04× (2.95–3.13) | 5.21× (5.10–5.33) | 3.25× (3.20–3.30) | 5.47× (5.37–5.57) | 2.46× (2.42–2.50) | 2.49× (2.45–2.52) | 1.03× (1.01–1.05) | 0.75× (0.74–0.77) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.68× (2.63–2.73) | 3.32× (3.27–3.36) | 3.88× (3.83–3.93) | 4.45× (4.39–4.51) | 4.91× (4.84–4.97) | 3.31× (3.27–3.36) | 3.02× (2.99–3.06) | 2.12× (2.07–2.16) | 2.05× (2.02–2.08) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.39× (2.34–2.44) | 2.91× (2.82–3.00) | 3.45× (3.38–3.52) | 3.70× (3.62–3.78) | 4.08× (3.99–4.18) | 2.68× (2.62–2.74) | 2.45× (2.39–2.51) | 1.71× (1.66–1.76) | 1.66× (1.61–1.71) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.16× (2.10–2.23) | 1.95× (1.91–2.00) | 2.44× (2.36–2.51) | 2.40× (2.33–2.47) | 2.52× (2.45–2.58) | 1.52× (1.48–1.56) | 1.39× (1.35–1.43) | 0.97× (0.94–1.01) | 0.94× (0.91–0.97) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.54× (1.54–1.55) | 3.35× (3.33–3.36) | 3.08× (3.01–3.14) | 3.17× (3.16–3.18) | 3.51× (3.49–3.53) | 3.86× (3.84–3.88) | 3.99× (3.97–4.01) | 1.41× (1.40–1.43) | 1.39× (1.38–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.51× (1.51–1.52) | 3.31× (3.29–3.33) | 3.02× (3.00–3.05) | 3.85× (3.83–3.88) | 3.38× (3.36–3.40) | 3.63× (3.62–3.65) | 3.76× (3.74–3.77) | 1.33× (1.32–1.34) | 1.31× (1.30–1.31) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.74× (1.66–1.82) | 3.34× (3.19–3.49) | 2.85× (2.77–2.93) | 3.69× (3.58–3.80) | 3.33× (3.23–3.44) | 2.64× (2.56–2.72) | 2.73× (2.65–2.82) | 0.97× (0.94–1.00) | 0.95× (0.92–0.98) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.53× (1.52–1.54) | 3.60× (3.59–3.62) | 3.05× (3.04–3.05) | 3.22× (3.20–3.24) | 3.63× (3.61–3.65) | 4.40× (4.38–4.42) | 4.71× (4.69–4.73) | 1.59× (1.58–1.59) | 1.59× (1.59–1.60) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.45–1.53) | 3.54× (3.45–3.64) | 3.01× (2.94–3.09) | 4.08× (3.97–4.18) | 3.46× (3.37–3.55) | 4.11× (4.00–4.21) | 4.39× (4.28–4.51) | 1.48× (1.44–1.52) | 1.48× (1.45–1.52) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.76–1.85) | 3.63× (3.55–3.72) | 2.77× (2.70–2.85) | 3.84× (3.78–3.90) | 3.36× (3.30–3.43) | 2.96× (2.91–3.02) | 3.17× (3.11–3.23) | 1.07× (1.05–1.09) | 1.07× (1.05–1.09) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.83–0.86) | 2.84× (2.81–2.88) | 3.93× (3.88–3.98) | 3.34× (3.30–3.39) | 7.10× (6.98–7.23) | 2.60× (2.57–2.63) | 2.63× (2.59–2.67) | 1.19× (1.17–1.21) | 0.87× (0.86–0.88) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.59) | 2.18× (2.13–2.23) | 4.19× (4.10–4.28) | 2.68× (2.62–2.74) | 5.57× (5.44–5.70) | 2.02× (1.98–2.06) | 2.04× (2.00–2.09) | 0.93× (0.90–0.95) | 0.68× (0.66–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.57) | 2.57× (2.49–2.64) | 4.16× (4.07–4.26) | 2.73× (2.67–2.80) | 5.64× (5.51–5.78) | 2.05× (2.01–2.08) | 2.07× (2.03–2.11) | 0.94× (0.92–0.96) | 0.69× (0.67–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.28–2.29) | 4.71× (4.69–4.73) | 5.36× (5.35–5.38) | 5.52× (5.50–5.54) | 5.61× (5.60–5.63) | 5.78× (5.75–5.81) | 5.66× (5.64–5.67) | 1.85× (1.84–1.86) | 1.72× (1.71–1.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.85–1.88) | 3.86× (3.81–3.92) | 4.57× (4.52–4.63) | 4.85× (4.79–4.90) | 4.47× (4.42–4.52) | 4.50× (4.45–4.54) | 4.40× (4.35–4.45) | 1.44× (1.43–1.45) | 1.34× (1.33–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.94× (1.91–1.97) | 3.30× (3.20–3.40) | 3.69× (3.63–3.75) | 4.00× (3.92–4.08) | 3.73× (3.67–3.80) | 2.85× (2.80–2.90) | 2.79× (2.74–2.84) | 0.91× (0.90–0.93) | 0.85× (0.83–0.87) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.54–0.54) | 0.48× (0.45–0.51) | 1.69× (1.69–1.70) | 1.37× (1.36–1.37) | 19.12× (19.06–19.18) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.73–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 52 MB | 0.37× (0.35–0.38) | 0.58× (0.49–0.69) | 0.75× (0.72–0.77) | 0.63× (0.60–0.66) | 5.95× (5.74–6.18) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.86) | 1.26× (1.08–1.48) | 1.49× (1.46–1.52) | 1.31× (1.28–1.33) | 8.69× (8.60–8.79) | 0.21× (0.21–0.22) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.19) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.81× (4.80–4.81) | 0.30× (0.30–0.30) | 0.30× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.78× (4.77–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.30× (0.30–0.31) | 1.01× (1.01–1.01) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.56× (0.54–0.57) | 2.18× (2.16–2.19) | 0.86× (0.85–0.87) | 10.28× (10.22–10.35) | 0.86× (0.85–0.86) | 0.88× (0.87–0.89) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.69–0.73) | 0.71× (0.65–0.78) | 1.67× (1.64–1.70) | 0.84× (0.82–0.86) | 6.06× (5.94–6.18) | 0.50× (0.49–0.51) | 0.52× (0.51–0.53) | 0.56× (0.55–0.57) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.71) | 0.74× (0.68–0.80) | 1.22× (1.19–1.26) | 0.77× (0.75–0.79) | 3.67× (3.57–3.77) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.19× (1.19–1.20) | 0.75× (0.75–0.76) | 5.28× (5.26–5.30) | 0.34× (0.34–0.34) | 0.36× (0.35–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 34 MB | 0.56× (0.55–0.57) | 0.45× (0.42–0.47) | 1.00× (0.99–1.02) | 0.77× (0.74–0.81) | 3.46× (3.41–3.52) | 0.22× (0.22–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.70× (0.68–0.72) | 0.50× (0.49–0.52) | 0.95× (0.93–0.98) | 0.88× (0.85–0.92) | 2.76× (2.69–2.84) | 0.17× (0.16–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.20) | 0.85× (0.85–0.86) | 5.31× (5.29–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.42× (0.42–0.43) | 0.92× (0.90–0.93) | 0.78× (0.76–0.80) | 3.13× (3.08–3.19) | 0.20× (0.20–0.20) | 0.21× (0.21–0.21) | 0.31× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.62–0.68) | 0.52× (0.50–0.55) | 0.87× (0.84–0.89) | 0.89× (0.86–0.92) | 2.50× (2.43–2.57) | 0.16× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.23–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.44× (0.44–0.45) | 0.25× (0.23–0.26) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.31× (6.28–6.34) | 0.43× (0.42–0.43) | 0.44× (0.43–0.44) | 1.08× (1.07–1.08) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.89× (0.88–0.89) | 6.08× (6.06–6.10) | 0.41× (0.41–0.41) | 0.42× (0.41–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.88× (0.87–0.88) | 6.03× (6.01–6.05) | 0.41× (0.40–0.41) | 0.42× (0.41–0.42) | 1.03× (1.02–1.03) | 0.15× (0.14–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.50) | 0.42× (0.42–0.42) | 1.52× (1.51–1.52) | 0.74× (0.73–0.74) | 7.04× (7.02–7.06) | 0.45× (0.44–0.45) | 0.46× (0.45–0.46) | 0.68× (0.68–0.69) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.54× (0.52–0.56) | 0.50× (0.44–0.57) | 1.23× (1.17–1.29) | 0.81× (0.77–0.85) | 3.99× (3.83–4.16) | 0.25× (0.24–0.26) | 0.26× (0.25–0.27) | 0.39× (0.37–0.41) | 0.19× (0.18–0.20) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.52× (0.50–0.54) | 0.48× (0.43–0.55) | 0.93× (0.90–0.97) | 0.78× (0.75–0.81) | 2.42× (2.33–2.50) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 761 | 1.32 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 971 | 2.02 | 1.53× (1.52–1.54) | 64% | 1.04× (1.03–1.05) | 1.03× (1.03–1.03) |
| 4: all 4 CPUs, sharing SMT siblings | 1,870 | 1.86 | 1.39× (1.38–1.41) | 61% | 1.46× (1.46–1.47) | 1.65× (1.63–1.67) |

**Best:** mibz2 at 4 threads (1,870 MB/s); lbzip2 at 4 threads (182 MB/s); pbz2 at 4 threads (333 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.20, lbzip2 1t 0.04, lbzip2 2t 0.25, lbzip2 4t 0.26, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.40. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 14%, mibz2 4t 17%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.26 | 0.02 | 0.06 | 0.112 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3323 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 55.1s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.64 | 7.2% |
| MTF + RLE2 | 1.44 | 16.2% |
| T-vector build | 1.34 | 15.1% |
| walk (the one each build uses) | 5.18 | 58.3% |
| of which: segment assembly | 0.27 | 3.0% |
| RLE1 | 0.16 | 1.8% |
| CRC | 0.12 | 1.3% |
| **total** | 8.89 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.370 | 0.931 | (in its total) | 2.52× (2.51–2.52) |  |
| walk | 1.475 | 2.792 | (in its total) | 1.89× (1.89–1.90) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.073 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.924 | 3.797 | 1.988 | 1.97× (1.97–1.98) | 1.03× (1.03–1.03) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 40m07s ± 4m48s |
| 4 threads | 16m32s ± 2m21s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m32s ± 1m22s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 9m32s ± 1m22s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.25 ns a byte of output at 4 threads (CPU, summed over them), 1.12 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 7 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3322.7 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

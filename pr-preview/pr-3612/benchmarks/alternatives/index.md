# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3612/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`75a2715`](<https://github.com/lmmx/mibz2/commit/75a271587f69650d0edb22b3506b7e887f7a42dd>) (2026-12-17).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50068189759>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.275 s | 764 | 5.1 | 5.06× (5.05–5.07) | 11.61× (11.57–11.65) | 12.32× (12.29–12.36) | 13.70× (13.64–13.76) | 12.44× (12.41–12.48) | 12.93× (12.87–12.99) | 12.70× (12.66–12.74) | 4.01× (4.01–4.02) | 3.54× (3.54–3.55) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.217 s | 965 | 7.9 | 3.51× (3.43–3.58) | 7.56× (7.41–7.71) | 9.10× (8.94–9.26) | 9.03× (8.88–9.17) | 8.17× (8.02–8.31) | 16.29× (15.99–16.59) | 16.00× (15.74–16.27) | 5.06× (4.98–5.14) | 4.46× (4.40–4.53) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.113 s | 1,859 | 7.2 | 5.66× (5.62–5.70) | 10.49× (10.35–10.63) | 12.32× (12.13–12.51) | 12.16× (12.01–12.30) | 11.92× (11.74–12.10) | 31.42× (31.08–31.76) | 30.87× (30.55–31.20) | 9.75× (9.63–9.88) | 8.61× (8.51–8.71) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,365 | 3.2 | 0.71× (0.69–0.73) | 3.51× (3.42–3.60) | 4.99× (4.86–5.12) | 4.24× (4.16–4.33) | 7.13× (6.97–7.29) | 3.15× (3.08–3.22) | 3.19× (3.11–3.26) | 1.26× (1.23–1.28) | 1.42× (1.38–1.45) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,173 | 3.8 | 0.54× (0.52–0.56) | 3.02× (2.92–3.13) | 6.11× (5.89–6.33) | 3.69× (3.57–3.81) | 6.13× (5.93–6.34) | 2.71× (2.63–2.80) | 2.74× (2.66–2.84) | 1.08× (1.05–1.11) | 1.22× (1.18–1.26) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,166 | 3.7 | 0.53× (0.52–0.54) | 2.97× (2.90–3.04) | 5.86× (5.64–6.09) | 3.63× (3.54–3.71) | 5.98× (5.86–6.11) | 2.66× (2.59–2.72) | 2.69× (2.63–2.75) | 1.06× (1.03–1.09) | 1.20× (1.17–1.23) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.029 s | 672 | 6.1 | 2.79× (2.73–2.84) | 3.51× (3.47–3.56) | 4.26× (4.20–4.31) | 4.60× (4.54–4.66) | 5.00× (4.96–5.05) | 3.36× (3.32–3.40) | 3.11× (3.07–3.15) | 2.21× (2.17–2.25) | 2.20× (2.10–2.31) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.018 s | 1,068 | 7.4 | 2.46× (2.39–2.54) | 3.30× (3.21–3.39) | 4.59× (4.37–4.82) | 4.09× (3.92–4.27) | 5.54× (5.36–5.72) | 5.24× (5.10–5.39) | 4.85× (4.72–4.99) | 3.45× (3.33–3.57) | 3.44× (3.26–3.63) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.018 s | 1,092 | 13.2 | 2.08× (2.01–2.16) | 2.32× (2.23–2.42) | 3.26× (3.10–3.43) | 2.67× (2.58–2.75) | 4.64× (4.50–4.79) | 5.37× (5.19–5.55) | 4.97× (4.80–5.15) | 3.53× (3.40–3.67) | 3.52× (3.38–3.67) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 80 | 49.3 | 1.59× (1.58–1.59) | 3.52× (3.49–3.55) | 3.20× (3.16–3.24) | 3.30× (3.29–3.32) | 3.61× (3.60–3.62) | 4.01× (3.99–4.02) | 4.21× (4.19–4.23) | 1.45× (1.44–1.45) | 1.43× (1.42–1.43) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.057 s | 140 | 53.0 | 1.56× (1.52–1.59) | 3.49× (3.37–3.61) | 3.41× (3.32–3.50) | 4.17× (4.08–4.25) | 3.82× (3.75–3.90) | 6.95× (6.81–7.10) | 7.31× (7.16–7.46) | 2.51× (2.46–2.57) | 2.48× (2.42–2.53) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.047 s | 171 | 72.7 | 1.66× (1.59–1.74) | 3.36× (3.23–3.50) | 3.18× (3.05–3.33) | 3.93× (3.79–4.07) | 3.89× (3.77–4.01) | 8.51× (8.26–8.78) | 8.95× (8.68–9.23) | 3.08× (2.99–3.17) | 3.03× (2.94–3.12) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.115 s | 83 | 47.4 | 1.57× (1.56–1.59) | 3.78× (3.75–3.81) | 3.24× (3.20–3.28) | 3.35× (3.31–3.38) | 3.70× (3.67–3.73) | 4.53× (4.49–4.57) | 4.91× (4.87–4.96) | 1.61× (1.60–1.62) | 1.67× (1.66–1.68) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 50.4 | 1.48× (1.34–1.63) | 3.53× (3.27–3.81) | 3.29× (2.98–3.65) | 4.36× (3.96–4.79) | 3.71× (3.38–4.08) | 7.83× (7.13–8.61) | 8.50× (7.74–9.34) | 2.78× (2.53–3.06) | 2.89× (2.63–3.17) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.053 s | 181 | 70.5 | 1.69× (1.64–1.75) | 3.60× (3.44–3.76) | 3.21× (3.14–3.28) | 4.27× (4.18–4.36) | 3.81× (3.72–3.90) | 9.83× (9.62–10.05) | 10.67× (10.44–10.91) | 3.50× (3.42–3.57) | 3.63× (3.55–3.71) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,099 | 4.2 | 0.82× (0.78–0.87) | 3.42× (3.25–3.60) | 4.72× (4.48–4.97) | 3.90× (3.74–4.07) | 8.28× (7.92–8.65) | 2.92× (2.79–3.05) | 2.95× (2.82–3.08) | 1.20× (1.18–1.23) | 1.16× (1.11–1.22) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 866 | 5.4 | 0.53× (0.49–0.57) | 2.68× (2.56–2.80) | 5.45× (5.19–5.71) | 3.08× (2.97–3.20) | 6.45× (6.21–6.69) | 2.28× (2.20–2.37) | 2.31× (2.22–2.40) | 0.94× (0.91–0.97) | 0.91× (0.87–0.95) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 855 | 5.4 | 0.52× (0.51–0.53) | 2.65× (2.58–2.72) | 5.29× (5.17–5.41) | 3.08× (3.00–3.15) | 6.46× (6.32–6.62) | 2.26× (2.21–2.31) | 2.28× (2.23–2.34) | 0.93× (0.90–0.96) | 0.90× (0.88–0.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.052 s | 302 | 13.3 | 2.34× (2.32–2.35) | 5.02× (4.99–5.05) | 5.60× (5.55–5.65) | 5.68× (5.63–5.72) | 5.76× (5.72–5.79) | 5.91× (5.86–5.96) | 5.90× (5.86–5.94) | 1.89× (1.88–1.90) | 1.87× (1.80–1.94) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 445 | 17.0 | 1.85× (1.77–1.93) | 3.98× (3.86–4.09) | 5.09× (4.96–5.22) | 5.16× (5.00–5.33) | 5.15× (5.05–5.25) | 8.62× (8.41–8.83) | 8.60× (8.40–8.81) | 2.76× (2.69–2.82) | 2.73× (2.59–2.88) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.031 s | 517 | 26.9 | 1.93× (1.88–1.98) | 3.39× (3.28–3.49) | 4.42× (4.32–4.52) | 4.81× (4.60–5.03) | 4.90× (4.78–5.01) | 10.13× (9.91–10.35) | 10.11× (9.92–10.31) | 3.24× (3.18–3.30) | 3.21× (3.07–3.35) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.04× (5.03–5.05) | 11.53× (11.49–11.57) | 12.23× (12.20–12.27) | 13.62× (13.56–13.68) | 12.37× (12.34–12.40) | 12.85× (12.79–12.91) | 12.63× (12.58–12.67) | 3.99× (3.99–4.00) | 3.50× (3.49–3.51) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.32× (3.30–3.34) | 7.69× (7.62–7.77) | 8.44× (8.40–8.48) | 9.23× (9.18–9.27) | 7.99× (7.95–8.03) | 8.36× (8.30–8.42) | 8.21× (8.17–8.26) | 2.60× (2.59–2.61) | 2.28× (2.27–2.29) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.85× (5.78–5.93) | 12.02× (11.90–12.14) | 12.85× (12.73–12.97) | 14.02× (13.90–14.15) | 12.51× (12.40–12.63) | 9.23× (9.15–9.31) | 9.07× (8.99–9.15) | 2.87× (2.84–2.89) | 2.51× (2.49–2.54) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.72–0.77) | 3.20× (3.11–3.28) | 4.29× (4.18–4.39) | 3.94× (3.85–4.03) | 6.54× (6.37–6.71) | 2.94× (2.87–3.02) | 2.97× (2.90–3.05) | 1.23× (1.21–1.26) | 0.91× (0.88–0.93) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.58× (0.56–0.59) | 2.74× (2.65–2.82) | 5.29× (5.14–5.44) | 3.37× (3.27–3.47) | 5.52× (5.36–5.69) | 2.48× (2.41–2.56) | 2.51× (2.43–2.59) | 1.04× (1.02–1.06) | 0.76× (0.74–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.55× (0.54–0.57) | 3.08× (2.96–3.21) | 5.17× (5.05–5.29) | 3.35× (3.28–3.43) | 5.45× (5.34–5.56) | 2.47× (2.42–2.53) | 2.50× (2.44–2.55) | 1.04× (1.01–1.07) | 0.76× (0.75–0.78) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.69× (2.64–2.74) | 3.25× (3.21–3.29) | 3.79× (3.74–3.84) | 4.41× (4.34–4.47) | 4.79× (4.74–4.84) | 3.23× (3.19–3.27) | 3.00× (2.95–3.04) | 2.14× (2.10–2.19) | 2.02× (1.98–2.05) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.42× (2.39–2.46) | 2.82× (2.77–2.87) | 3.46× (3.41–3.51) | 3.72× (3.67–3.78) | 4.08× (4.01–4.15) | 2.65× (2.61–2.70) | 2.46× (2.42–2.50) | 1.76× (1.73–1.79) | 1.66× (1.62–1.69) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.09× (2.01–2.18) | 1.95× (1.88–2.03) | 2.37× (2.29–2.44) | 2.36× (2.29–2.44) | 2.47× (2.40–2.53) | 1.48× (1.44–1.53) | 1.37× (1.33–1.42) | 0.98× (0.95–1.02) | 0.92× (0.90–0.95) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.58× (1.57–1.59) | 3.44× (3.42–3.45) | 3.13× (3.11–3.15) | 3.26× (3.25–3.28) | 3.57× (3.56–3.58) | 3.96× (3.94–3.98) | 4.16× (4.14–4.18) | 1.44× (1.44–1.45) | 1.41× (1.40–1.41) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.51× (1.47–1.55) | 3.31× (3.22–3.39) | 3.02× (2.95–3.09) | 3.82× (3.73–3.92) | 3.34× (3.26–3.41) | 3.65× (3.57–3.74) | 3.83× (3.75–3.92) | 1.33× (1.30–1.36) | 1.30× (1.27–1.33) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.77× (1.71–1.82) | 3.31× (3.17–3.45) | 2.88× (2.82–2.94) | 3.73× (3.67–3.79) | 3.32× (3.26–3.39) | 2.68× (2.64–2.72) | 2.81× (2.77–2.86) | 0.98× (0.96–0.99) | 0.95× (0.94–0.97) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.55–1.58) | 3.69× (3.66–3.72) | 3.16× (3.12–3.19) | 3.31× (3.28–3.35) | 3.66× (3.63–3.69) | 4.48× (4.43–4.52) | 4.86× (4.81–4.91) | 1.60× (1.59–1.61) | 1.60× (1.59–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.51–1.55) | 3.60× (3.56–3.64) | 3.10× (3.05–3.14) | 4.17× (4.10–4.24) | 3.49× (3.44–3.53) | 4.23× (4.17–4.30) | 4.59× (4.53–4.65) | 1.51× (1.49–1.53) | 1.51× (1.49–1.53) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.85× (1.79–1.91) | 3.66× (3.49–3.84) | 2.87× (2.79–2.95) | 3.92× (3.85–3.99) | 3.44× (3.35–3.53) | 3.06× (2.98–3.14) | 3.32× (3.24–3.41) | 1.10× (1.07–1.12) | 1.09× (1.07–1.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.85× (0.81–0.90) | 2.91× (2.77–3.05) | 4.06× (3.86–4.26) | 3.47× (3.32–3.62) | 7.19× (6.87–7.53) | 2.64× (2.52–2.76) | 2.65× (2.54–2.77) | 1.18× (1.16–1.20) | 0.89× (0.86–0.93) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.55–0.62) | 2.22× (2.14–2.31) | 4.24× (4.10–4.39) | 2.75× (2.66–2.83) | 5.54× (5.36–5.73) | 2.03× (1.96–2.10) | 2.04× (1.98–2.11) | 0.91× (0.88–0.93) | 0.69× (0.67–0.70) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.56× (2.48–2.64) | 4.27× (4.19–4.35) | 2.81× (2.75–2.89) | 5.70× (5.55–5.86) | 2.06× (2.02–2.11) | 2.08× (2.03–2.13) | 0.92× (0.90–0.95) | 0.70× (0.69–0.71) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.29× (2.28–2.31) | 4.74× (4.70–4.78) | 5.38× (5.34–5.43) | 5.53× (5.47–5.58) | 5.60× (5.56–5.65) | 5.75× (5.70–5.81) | 5.75× (5.70–5.80) | 1.86× (1.85–1.87) | 1.72× (1.71–1.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.85–1.89) | 3.84× (3.79–3.89) | 4.58× (4.55–4.62) | 4.85× (4.80–4.89) | 4.48× (4.45–4.52) | 4.52× (4.49–4.56) | 4.51× (4.48–4.55) | 1.46× (1.45–1.47) | 1.35× (1.34–1.36) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.95× (1.86–2.06) | 3.34× (3.26–3.41) | 3.70× (3.59–3.82) | 3.99× (3.87–4.11) | 3.77× (3.66–3.87) | 2.87× (2.81–2.94) | 2.87× (2.80–2.94) | 0.93× (0.91–0.95) | 0.86× (0.84–0.88) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.55) | 0.50× (0.48–0.51) | 1.70× (1.69–1.71) | 1.37× (1.36–1.38) | 19.15× (19.05–19.26) | 0.48× (0.47–0.48) | 0.49× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.34–0.37) | 0.54× (0.47–0.62) | 0.73× (0.70–0.76) | 0.61× (0.59–0.64) | 5.81× (5.58–6.05) | 0.14× (0.14–0.15) | 0.15× (0.14–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.85× (0.83–0.87) | 1.25× (1.08–1.44) | 1.49× (1.46–1.52) | 1.33× (1.30–1.35) | 8.79× (8.64–8.93) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.34× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.31× (0.31–0.31) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.81× (4.80–4.81) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.92) | 4.79× (4.77–4.81) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.94× (1.93–1.94) | 0.92× (0.91–0.92) | 4.80× (4.78–4.82) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.67× (0.67–0.68) | 0.54× (0.52–0.57) | 2.18× (2.17–2.20) | 0.86× (0.85–0.87) | 10.31× (10.23–10.39) | 0.86× (0.85–0.87) | 0.89× (0.87–0.90) | 0.96× (0.95–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.69–0.72) | 0.61× (0.56–0.67) | 1.66× (1.62–1.71) | 0.83× (0.82–0.85) | 6.02× (5.88–6.16) | 0.50× (0.49–0.51) | 0.51× (0.50–0.53) | 0.56× (0.54–0.57) | 0.27× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 36 MB | 0.70× (0.68–0.72) | 0.78× (0.71–0.86) | 1.24× (1.21–1.27) | 0.77× (0.75–0.80) | 3.70× (3.59–3.82) | 0.30× (0.29–0.31) | 0.31× (0.30–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.17) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.33) | 1.19× (1.19–1.19) | 0.75× (0.75–0.76) | 5.28× (5.27–5.29) | 0.34× (0.34–0.35) | 0.35× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.46× (0.44–0.47) | 1.00× (0.99–1.01) | 0.78× (0.76–0.81) | 3.45× (3.42–3.49) | 0.22× (0.22–0.22) | 0.23× (0.23–0.23) | 0.35× (0.35–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.69–0.74) | 0.50× (0.49–0.52) | 0.95× (0.93–0.98) | 0.89× (0.86–0.92) | 2.77× (2.70–2.85) | 0.17× (0.17–0.18) | 0.18× (0.17–0.18) | 0.27× (0.26–0.28) | 0.14× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.41–0.42) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.85–0.86) | 5.31× (5.30–5.32) | 0.34× (0.34–0.34) | 0.35× (0.35–0.36) | 0.53× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.54) | 0.40× (0.37–0.43) | 0.92× (0.90–0.94) | 0.78× (0.74–0.82) | 3.16× (3.09–3.23) | 0.20× (0.20–0.21) | 0.21× (0.20–0.22) | 0.32× (0.31–0.32) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.63–0.65) | 0.49× (0.46–0.51) | 0.86× (0.84–0.87) | 0.88× (0.85–0.90) | 2.47× (2.43–2.52) | 0.15× (0.15–0.16) | 0.16× (0.15–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.26× (0.24–0.28) | 1.27× (1.27–1.28) | 0.92× (0.91–0.92) | 6.37× (6.34–6.41) | 0.43× (0.43–0.43) | 0.45× (0.44–0.45) | 1.09× (1.09–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.28× (0.27–0.30) | 0.23× (0.22–0.24) | 1.80× (1.73–1.88) | 0.87× (0.84–0.91) | 5.98× (5.74–6.23) | 0.40× (0.38–0.42) | 0.42× (0.40–0.44) | 1.02× (0.98–1.07) | 0.15× (0.14–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.88× (0.88–0.89) | 6.08× (6.05–6.10) | 0.41× (0.41–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.53× (1.53–1.53) | 0.74× (0.73–0.75) | 7.08× (7.07–7.10) | 0.44× (0.44–0.44) | 0.46× (0.46–0.47) | 0.69× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.53× (0.52–0.55) | 0.47× (0.42–0.52) | 1.19× (1.15–1.24) | 0.80× (0.77–0.83) | 3.92× (3.80–4.04) | 0.24× (0.24–0.25) | 0.26× (0.25–0.27) | 0.38× (0.37–0.39) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 53 MB | 0.53× (0.52–0.55) | 0.49× (0.45–0.53) | 0.95× (0.92–0.99) | 0.78× (0.74–0.82) | 2.45× (2.37–2.53) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 764 | 1.32 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 965 | 2.02 | 1.54× (1.53–1.54) | 63% | 1.03× (1.02–1.04) | 1.01× (1.01–1.02) |
| 4: all 4 CPUs, sharing SMT siblings | 1,859 | 1.84 | 1.39× (1.38–1.40) | 61% | 1.45× (1.44–1.46) | 1.62× (1.60–1.64) |

**Best:** mibz2 at 4 threads (1,859 MB/s); lbzip2 at 4 threads (178 MB/s); pbz2 at 4 threads (328 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.77, mibz2 4t 1.20, lbzip2 1t 0.04, lbzip2 2t 0.24, lbzip2 4t 0.28, pbz2 1t 0.00, pbz2 2t 0.28, pbz2 4t 0.44. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 17%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.26 | 0.02 | 0.07 | 0.113 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3901 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.5s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.75 | 7.1% |
| MTF + RLE2 | 1.62 | 15.3% |
| T-vector build | 1.55 | 14.6% |
| walk (the one each build uses) | 6.36 | 59.9% |
| of which: segment assembly | 0.32 | 3.0% |
| RLE1 | 0.19 | 1.8% |
| CRC | 0.14 | 1.3% |
| **total** | 10.61 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.372 | 0.940 | (in its total) | 2.53× (2.53–2.53) |  |
| walk | 1.536 | 2.957 | (in its total) | 1.93× (1.93–1.93) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.080 | 0.074 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 1.988 | 3.972 | 2.031 | 2.00× (2.00–2.00) | 1.02× (1.02–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 39m57s ± 4m47s |
| 4 threads | 16m26s ± 2m19s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m27s ± 1m22s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 9m27s ± 1m22s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.24 ns a byte of output at 4 threads (CPU, summed over them), 1.12 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3900.8 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

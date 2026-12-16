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

The latest record: [`682f189`](<https://github.com/lmmx/mibz2/commit/682f189a82e3dad5a4899b9e09965ac04320da85>) (2026-12-16).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/49776729967>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.9.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.284 s | 737 | 4.5 | 4.65× (4.63–4.66) | 10.78× (10.72–10.85) | 11.49× (11.43–11.54) | 12.69× (12.65–12.73) | 11.42× (11.38–11.46) | 12.04× (11.99–12.09) | 11.77× (11.73–11.81) | 3.67× (3.65–3.69) | 3.26× (3.25–3.28) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.213 s | 983 | 6.7 | 3.30× (3.08–3.52) | 7.29× (6.79–7.81) | 8.83× (8.24–9.46) | 8.70× (8.14–9.29) | 7.84× (7.34–8.37) | 15.48× (14.50–16.53) | 15.13× (14.18–16.15) | 4.71× (4.41–5.04) | 4.20× (3.93–4.48) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.131 s | 1,604 | 7.5 | 4.72× (4.65–4.78) | 8.74× (8.60–8.88) | 10.26× (10.04–10.48) | 10.09× (9.95–10.24) | 9.86× (9.71–10.02) | 25.94× (25.57–26.33) | 25.36× (25.01–25.71) | 7.90× (7.79–8.01) | 7.03× (6.93–7.13) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.014 s | 1,408 | 2.6 | 0.70× (0.67–0.74) | 3.60× (3.36–3.85) | 5.03× (4.79–5.28) | 4.22× (4.03–4.43) | 7.20× (6.87–7.54) | 3.18× (3.03–3.34) | 3.22× (3.07–3.38) | 1.26× (1.21–1.32) | 1.43× (1.36–1.50) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,183 | 3.2 | 0.54× (0.52–0.55) | 3.00× (2.94–3.07) | 6.06× (5.92–6.20) | 3.60× (3.52–3.69) | 6.09× (5.92–6.26) | 2.70× (2.65–2.76) | 2.74× (2.68–2.80) | 1.07× (1.05–1.10) | 1.22× (1.19–1.24) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.017 s | 1,153 | 3.2 | 0.53× (0.52–0.55) | 2.98× (2.91–3.04) | 5.99× (5.86–6.13) | 3.57× (3.49–3.64) | 6.02× (5.86–6.18) | 2.67× (2.61–2.73) | 2.71× (2.64–2.78) | 1.06× (1.04–1.09) | 1.20× (1.17–1.23) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.028 s | 708 | 5.0 | 2.84× (2.81–2.86) | 3.68× (3.65–3.71) | 4.46× (4.42–4.50) | 4.75× (4.71–4.79) | 5.24× (5.18–5.29) | 3.53× (3.50–3.56) | 3.26× (3.23–3.30) | 2.19× (2.16–2.22) | 2.31× (2.20–2.44) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,043 | 6.3 | 2.24× (1.95–2.57) | 3.13× (2.66–3.68) | 4.22× (3.63–4.91) | 3.73× (3.28–4.25) | 5.04× (4.36–5.82) | 4.84× (4.20–5.58) | 4.47× (3.88–5.16) | 3.00× (2.60–3.45) | 3.17× (2.82–3.56) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,026 | 10.8 | 1.94× (1.85–2.03) | 2.19× (2.10–2.28) | 3.20× (3.01–3.40) | 2.50× (2.40–2.60) | 4.39× (4.20–4.58) | 5.09× (4.89–5.29) | 4.70× (4.52–4.89) | 3.15× (3.02–3.28) | 3.33× (3.09–3.59) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.099 s | 81 | 41.7 | 1.54× (1.47–1.61) | 3.34× (3.19–3.49) | 3.06× (2.92–3.20) | 3.14× (3.01–3.28) | 3.46× (3.31–3.61) | 3.82× (3.66–4.00) | 3.96× (3.80–4.14) | 1.42× (1.36–1.48) | 1.41× (1.35–1.47) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.056 s | 142 | 44.6 | 1.57× (1.54–1.59) | 3.48× (3.38–3.59) | 3.34× (3.26–3.43) | 4.14× (4.08–4.19) | 3.83× (3.77–3.88) | 6.80× (6.70–6.91) | 7.05× (6.94–7.16) | 2.52× (2.48–2.56) | 2.51× (2.47–2.55) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 172 | 60.2 | 1.71× (1.66–1.77) | 3.32× (3.22–3.43) | 3.15× (3.02–3.28) | 3.91× (3.81–4.01) | 3.89× (3.77–4.02) | 8.28× (8.03–8.55) | 8.58× (8.33–8.85) | 3.07× (2.98–3.16) | 3.05× (2.96–3.15) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.114 s | 84 | 40.0 | 1.56× (1.55–1.56) | 3.66× (3.64–3.69) | 3.16× (3.13–3.20) | 3.26× (3.25–3.28) | 3.61× (3.59–3.63) | 4.44× (4.41–4.46) | 4.85× (4.73–4.98) | 1.61× (1.60–1.62) | 1.68× (1.68–1.69) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 149 | 42.8 | 1.49× (1.44–1.54) | 3.54× (3.43–3.66) | 3.24× (3.14–3.34) | 4.38× (4.25–4.51) | 3.77× (3.65–3.88) | 7.76× (7.51–8.02) | 8.49× (8.21–8.79) | 2.82× (2.73–2.91) | 2.95× (2.86–3.05) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.054 s | 176 | 60.9 | 1.66× (1.60–1.71) | 3.44× (3.25–3.64) | 3.14× (3.05–3.23) | 4.12× (4.00–4.24) | 3.68× (3.57–3.79) | 9.35× (9.10–9.61) | 10.23× (9.85–10.62) | 3.39× (3.30–3.49) | 3.55× (3.46–3.64) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,111 | 3.5 | 0.82× (0.79–0.84) | 3.41× (3.33–3.49) | 4.81× (4.52–5.11) | 3.82× (3.74–3.91) | 8.22× (8.01–8.43) | 2.92× (2.85–2.99) | 2.97× (2.91–3.03) | 1.22× (1.19–1.26) | 1.16× (1.13–1.19) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.011 s | 873 | 4.6 | 0.52× (0.52–0.53) | 2.70× (2.65–2.75) | 5.48× (5.38–5.59) | 3.04× (2.99–3.09) | 6.54× (6.44–6.64) | 2.31× (2.28–2.35) | 2.35× (2.31–2.39) | 0.97× (0.94–1.00) | 0.92× (0.90–0.94) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.011 s | 866 | 4.5 | 0.52× (0.52–0.53) | 2.69× (2.63–2.74) | 5.44× (5.33–5.55) | 3.07× (3.00–3.13) | 6.50× (6.40–6.61) | 2.30× (2.25–2.34) | 2.33× (2.29–2.38) | 0.96× (0.93–0.99) | 0.91× (0.89–0.93) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.051 s | 311 | 11.0 | 2.33× (2.32–2.34) | 4.97× (4.95–4.99) | 5.59× (5.56–5.61) | 5.70× (5.66–5.74) | 5.75× (5.72–5.78) | 5.95× (5.92–5.99) | 5.91× (5.88–5.94) | 1.88× (1.87–1.89) | 1.79× (1.78–1.80) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 451 | 14.2 | 1.86× (1.82–1.89) | 4.31× (3.79–4.90) | 5.14× (5.03–5.26) | 5.14× (5.07–5.22) | 5.16× (5.10–5.22) | 8.63× (8.54–8.72) | 8.57× (8.48–8.65) | 2.72× (2.69–2.76) | 2.59× (2.57–2.62) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.030 s | 520 | 22.6 | 1.86× (1.82–1.90) | 3.36× (3.31–3.42) | 4.42× (4.34–4.50) | 4.62× (4.52–4.73) | 4.78× (4.68–4.88) | 9.93× (9.76–10.09) | 9.86× (9.70–10.02) | 3.13× (3.09–3.19) | 2.99× (2.94–3.03) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.62× (4.61–4.64) | 10.70× (10.64–10.77) | 11.41× (11.36–11.46) | 12.62× (12.58–12.66) | 11.36× (11.32–11.40) | 11.97× (11.92–12.02) | 11.70× (11.66–11.75) | 3.65× (3.63–3.67) | 3.24× (3.23–3.25) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.24× (3.21–3.28) | 7.55× (7.40–7.71) | 8.30× (8.22–8.39) | 9.06× (8.94–9.17) | 7.80× (7.71–7.89) | 8.10× (8.00–8.19) | 7.91× (7.82–8.01) | 2.47× (2.44–2.50) | 2.19× (2.17–2.21) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 4.64× (4.56–4.71) | 9.42× (9.30–9.54) | 10.11× (10.03–10.18) | 11.03× (10.94–11.13) | 9.83× (9.74–9.91) | 7.21× (7.14–7.28) | 7.05× (6.98–7.12) | 2.20× (2.17–2.22) | 1.95× (1.93–1.97) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.73× (0.70–0.77) | 3.22× (3.06–3.38) | 4.32× (4.13–4.52) | 3.88× (3.70–4.07) | 6.55× (6.26–6.85) | 2.95× (2.81–3.09) | 2.99× (2.85–3.14) | 1.24× (1.19–1.29) | 0.91× (0.87–0.96) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.59) | 2.73× (2.66–2.79) | 5.19× (5.05–5.33) | 3.27× (3.19–3.35) | 5.45× (5.30–5.61) | 2.46× (2.40–2.52) | 2.49× (2.44–2.55) | 1.03× (1.01–1.06) | 0.76× (0.74–0.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.57× (0.55–0.58) | 3.09× (2.98–3.20) | 5.25× (5.14–5.37) | 3.32× (3.25–3.38) | 5.51× (5.37–5.65) | 2.50× (2.44–2.55) | 2.53× (2.47–2.59) | 1.05× (1.03–1.07) | 0.77× (0.75–0.80) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.72× (2.69–2.75) | 3.38× (3.35–3.42) | 3.99× (3.94–4.04) | 4.53× (4.49–4.57) | 4.99× (4.93–5.04) | 3.38× (3.34–3.41) | 3.13× (3.09–3.16) | 2.11× (2.08–2.15) | 2.09× (2.06–2.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.36× (2.32–2.39) | 2.86× (2.79–2.93) | 3.47× (3.39–3.55) | 3.66× (3.60–3.73) | 4.02× (3.94–4.10) | 2.65× (2.60–2.70) | 2.45× (2.40–2.50) | 1.65× (1.62–1.69) | 1.64× (1.61–1.67) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.19× (2.09–2.29) | 2.06× (1.98–2.14) | 2.52× (2.43–2.61) | 2.47× (2.38–2.57) | 2.60× (2.51–2.69) | 1.56× (1.50–1.61) | 1.44× (1.39–1.49) | 0.97× (0.94–1.01) | 0.96× (0.92–1.01) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.53× (1.46–1.60) | 3.27× (3.13–3.42) | 2.99× (2.86–3.13) | 3.10× (2.97–3.24) | 3.42× (3.27–3.56) | 3.78× (3.62–3.95) | 3.91× (3.75–4.08) | 1.41× (1.35–1.47) | 1.38× (1.32–1.44) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.52× (1.51–1.53) | 3.31× (3.29–3.33) | 3.00× (2.99–3.02) | 3.82× (3.80–3.84) | 3.34× (3.32–3.35) | 3.59× (3.57–3.61) | 3.72× (3.70–3.74) | 1.34× (1.33–1.35) | 1.31× (1.30–1.32) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.84× (1.80–1.88) | 3.41× (3.33–3.48) | 2.87× (2.81–2.93) | 3.75× (3.66–3.85) | 3.35× (3.27–3.44) | 2.64× (2.58–2.71) | 2.74× (2.68–2.80) | 0.99× (0.97–1.01) | 0.96× (0.94–0.99) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.55× (1.54–1.55) | 3.60× (3.58–3.62) | 3.09× (3.08–3.11) | 3.23× (3.22–3.25) | 3.58× (3.56–3.60) | 4.39× (4.37–4.41) | 4.80× (4.68–4.93) | 1.60× (1.60–1.61) | 1.60× (1.60–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.49× (1.45–1.53) | 3.48× (3.37–3.59) | 2.98× (2.90–3.06) | 4.04× (3.94–4.14) | 3.38× (3.28–3.47) | 4.03× (3.92–4.15) | 4.41× (4.31–4.52) | 1.47× (1.43–1.52) | 1.47× (1.43–1.52) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.76× (1.67–1.85) | 3.51× (3.40–3.63) | 2.68× (2.59–2.78) | 3.80× (3.67–3.93) | 3.26× (3.18–3.34) | 2.88× (2.80–2.95) | 3.15× (3.04–3.26) | 1.05× (1.02–1.08) | 1.05× (1.02–1.08) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.84× (0.81–0.86) | 2.89× (2.82–2.95) | 4.04× (3.93–4.16) | 3.39× (3.33–3.46) | 7.10× (6.92–7.28) | 2.62× (2.57–2.68) | 2.67× (2.62–2.71) | 1.20× (1.17–1.23) | 0.89× (0.87–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.60) | 2.21× (2.18–2.25) | 4.25× (4.17–4.33) | 2.71× (2.66–2.76) | 5.60× (5.52–5.68) | 2.05× (2.01–2.08) | 2.08× (2.04–2.12) | 0.93× (0.91–0.96) | 0.70× (0.68–0.71) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.57× (0.56–0.57) | 2.55× (2.48–2.63) | 4.29× (4.23–4.35) | 2.80× (2.75–2.85) | 5.73× (5.65–5.81) | 2.09× (2.06–2.13) | 2.12× (2.09–2.16) | 0.95× (0.93–0.98) | 0.71× (0.70–0.72) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.28× (2.28–2.29) | 4.72× (4.70–4.74) | 5.38× (5.36–5.41) | 5.55× (5.52–5.58) | 5.60× (5.58–5.62) | 5.79× (5.77–5.82) | 5.76× (5.73–5.78) | 1.85× (1.85–1.86) | 1.73× (1.72–1.74) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.87× (1.84–1.89) | 3.86× (3.80–3.92) | 4.60× (4.55–4.65) | 4.83× (4.78–4.88) | 4.46× (4.40–4.51) | 4.49× (4.44–4.54) | 4.46× (4.41–4.51) | 1.44× (1.42–1.45) | 1.34× (1.32–1.36) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.92× (1.90–1.95) | 3.29× (3.21–3.37) | 3.67× (3.61–3.74) | 3.98× (3.90–4.07) | 3.69× (3.63–3.75) | 2.82× (2.77–2.87) | 2.80× (2.76–2.85) | 0.90× (0.89–0.92) | 0.84× (0.83–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.55) | 0.49× (0.48–0.51) | 1.70× (1.68–1.71) | 1.37× (1.36–1.38) | 19.15× (19.03–19.28) | 0.47× (0.46–0.47) | 0.50× (0.49–0.50) | 0.75× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.37× (0.36–0.38) | 0.53× (0.45–0.63) | 0.75× (0.73–0.78) | 0.63× (0.61–0.65) | 5.94× (5.78–6.09) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.12× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.86) | 1.31× (1.15–1.49) | 1.48× (1.46–1.51) | 1.31× (1.28–1.34) | 8.73× (8.66–8.81) | 0.21× (0.21–0.21) | 0.22× (0.22–0.22) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.32–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.92) | 0.91× (0.91–0.92) | 4.82× (4.81–4.83) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.93× (0.92–0.93) | 4.80× (4.79–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.93–1.94) | 0.92× (0.92–0.93) | 4.80× (4.78–4.81) | 0.29× (0.29–0.29) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.53× (0.51–0.55) | 2.20× (2.19–2.21) | 0.86× (0.86–0.87) | 10.38× (10.32–10.44) | 0.86× (0.85–0.86) | 0.89× (0.89–0.90) | 0.96× (0.95–0.97) | 0.48× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.70× (0.67–0.73) | 0.66× (0.57–0.78) | 1.65× (1.60–1.71) | 0.85× (0.82–0.88) | 6.04× (5.84–6.25) | 0.50× (0.48–0.51) | 0.52× (0.50–0.53) | 0.56× (0.54–0.58) | 0.28× (0.27–0.29) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.65× (0.62–0.69) | 0.72× (0.67–0.77) | 1.18× (1.13–1.23) | 0.74× (0.71–0.77) | 3.51× (3.37–3.66) | 0.28× (0.27–0.29) | 0.29× (0.28–0.30) | 0.31× (0.30–0.33) | 0.15× (0.15–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.43) | 0.33× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.76–0.76) | 5.31× (5.29–5.33) | 0.34× (0.34–0.34) | 0.36× (0.36–0.36) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.55× (0.54–0.57) | 0.45× (0.43–0.48) | 1.00× (0.98–1.02) | 0.77× (0.75–0.80) | 3.44× (3.39–3.50) | 0.22× (0.21–0.22) | 0.23× (0.23–0.24) | 0.35× (0.34–0.35) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.72× (0.71–0.74) | 0.52× (0.51–0.53) | 0.98× (0.96–1.00) | 0.93× (0.91–0.95) | 2.85× (2.80–2.90) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.28× (0.27–0.28) | 0.14× (0.14–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.85× (0.85–0.86) | 5.33× (5.31–5.35) | 0.34× (0.33–0.34) | 0.36× (0.36–0.36) | 0.54× (0.53–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.39× (0.36–0.43) | 0.92× (0.90–0.94) | 0.77× (0.74–0.80) | 3.16× (3.09–3.22) | 0.20× (0.20–0.20) | 0.21× (0.21–0.22) | 0.32× (0.31–0.32) | 0.16× (0.15–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.64× (0.63–0.67) | 0.51× (0.47–0.54) | 0.87× (0.84–0.90) | 0.90× (0.85–0.95) | 2.50× (2.43–2.57) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.46× (0.45–0.46) | 0.25× (0.24–0.27) | 1.27× (1.27–1.27) | 0.91× (0.91–0.92) | 6.36× (6.35–6.38) | 0.42× (0.42–0.43) | 0.44× (0.44–0.45) | 1.09× (1.09–1.10) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.83–1.84) | 0.90× (0.89–0.90) | 6.09× (6.08–6.11) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.04–1.04) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.83) | 0.89× (0.88–0.89) | 6.08× (6.05–6.10) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.04× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.51× (0.51–0.51) | 0.42× (0.42–0.42) | 1.54× (1.53–1.54) | 0.74× (0.74–0.75) | 7.12× (7.09–7.14) | 0.44× (0.43–0.44) | 0.47× (0.46–0.47) | 0.70× (0.69–0.70) | 0.34× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.53× (0.50–0.55) | 0.45× (0.41–0.48) | 1.17× (1.11–1.23) | 0.79× (0.75–0.83) | 3.91× (3.72–4.10) | 0.24× (0.23–0.25) | 0.26× (0.24–0.27) | 0.38× (0.36–0.40) | 0.19× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 56 MB | 0.51× (0.51–0.52) | 0.48× (0.44–0.52) | 0.93× (0.90–0.95) | 0.77× (0.75–0.80) | 2.38× (2.32–2.44) | 0.14× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 737 | 1.36 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 983 | 2.01 | 1.48× (1.46–1.49) | 64% | 1.04× (1.03–1.06) | 1.04× (1.03–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,604 | 2.27 | 1.66× (1.65–1.67) | 54% | 1.46× (1.45–1.48) | 1.67× (1.64–1.69) |

**Best:** mibz2 at 4 threads (1,604 MB/s); lbzip2 at 4 threads (183 MB/s); pbz2 at 4 threads (337 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.76, mibz2 4t 1.16, lbzip2 1t 0.04, lbzip2 2t 0.22, lbzip2 4t 0.34, pbz2 1t 0.00, pbz2 2t 0.27, pbz2 4t 0.43. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 14%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.35 | 0.02 | 0.07 | 0.131 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3315 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 53.6s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.64 | 7.4% |
| MTF + RLE2 | 1.38 | 16.0% |
| T-vector build | 1.29 | 15.1% |
| walk (the one each build uses) | 5.01 | 58.3% |
| of which: segment assembly | 0.26 | 3.1% |
| RLE1 | 0.16 | 1.8% |
| CRC | 0.12 | 1.4% |
| **total** | 8.60 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.367 | 0.931 | (in its total) | 2.53× (2.53–2.54) |  |
| walk | 1.424 | 2.674 | (in its total) | 1.88× (1.87–1.88) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.079 | 0.072 | (in its total) | 0.91× (0.91–0.92) |  |
| inverse BWT, total | 1.870 | 3.676 | 1.952 | 1.97× (1.96–1.97) | 1.04× (1.04–1.05) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 41m20s ± 4m59s |
| 4 threads | 19m11s ± 2m42s |
| 4 threads, the sample's overlap gap as a fixed cost | 12m48s ± 1m49s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 12m48s ± 1m49s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.68 ns a byte of output at 4 threads (CPU, summed over them), 1.16 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 9 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3314.9 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1018-aws; image ubuntu26 20261129.15.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.9.0 (bench/report.py), 10 rounds, threads 1, 2, 4

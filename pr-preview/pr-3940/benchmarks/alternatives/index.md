# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3940/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`d652c00`](<https://github.com/lmmx/mibz2/commit/d652c00752d669ac548e3b5a5b9dbfed803ae370>) (2026-12-24).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/51634595176>)

Intel(R) Xeon(R) 6975P-C, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.252 s | 833 | 4.6 | 5.58× (5.57–5.60) | 12.66× (12.61–12.71) | 13.49× (13.42–13.56) | 14.94× (14.89–14.99) | 13.56× (13.50–13.62) | 14.13× (14.07–14.19) | 13.83× (13.78–13.89) | 4.39× (4.38–4.40) | 3.87× (3.86–3.89) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.221 s | 947 | 7.9 | 3.47× (3.31–3.64) | 7.41× (7.04–7.79) | 8.91× (8.49–9.35) | 8.84× (8.42–9.28) | 8.01× (7.63–8.41) | 15.66× (14.91–16.44) | 15.33× (14.59–16.11) | 4.86× (4.64–5.10) | 4.29× (4.09–4.51) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.107 s | 1,957 | 6.4 | 6.19× (6.10–6.28) | 11.33× (11.10–11.56) | 13.46× (13.09–13.83) | 13.20× (12.97–13.43) | 12.90× (12.70–13.11) | 33.23× (32.76–33.71) | 32.54× (32.07–33.02) | 10.32× (10.18–10.46) | 9.11× (9.00–9.22) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,356 | 3.1 | 0.71× (0.69–0.73) | 3.50× (3.31–3.70) | 4.88× (4.73–5.05) | 4.24× (4.12–4.37) | 7.12× (6.90–7.34) | 3.13× (3.02–3.24) | 3.20× (3.09–3.31) | 1.28× (1.25–1.31) | 1.39× (1.34–1.43) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.018 s | 1,133 | 3.8 | 0.53× (0.53–0.54) | 2.90× (2.87–2.94) | 5.85× (5.79–5.92) | 3.61× (3.57–3.65) | 5.98× (5.92–6.04) | 2.65× (2.62–2.67) | 2.70× (2.64–2.77) | 1.08× (1.05–1.11) | 1.17× (1.16–1.19) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,136 | 3.7 | 0.53× (0.52–0.55) | 2.91× (2.83–2.98) | 5.78× (5.66–5.91) | 3.59× (3.51–3.68) | 5.96× (5.82–6.09) | 2.64× (2.58–2.71) | 2.70× (2.59–2.81) | 1.08× (1.05–1.11) | 1.17× (1.14–1.20) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.030 s | 662 | 6.1 | 3.03× (2.99–3.07) | 3.46× (3.43–3.50) | 4.19× (4.15–4.24) | 4.57× (4.53–4.62) | 5.02× (4.96–5.07) | 3.35× (3.32–3.39) | 3.11× (3.07–3.14) | 2.19× (2.16–2.22) | 2.28× (2.14–2.43) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.019 s | 1,010 | 7.6 | 2.25× (1.95–2.60) | 3.01× (2.55–3.55) | 4.09× (3.49–4.78) | 3.62× (3.13–4.18) | 4.91× (4.27–5.65) | 4.62× (4.02–5.31) | 4.29× (3.72–4.94) | 3.02× (2.61–3.50) | 3.15× (2.78–3.56) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,013 | 13.4 | 2.15× (2.03–2.27) | 2.19× (2.10–2.28) | 3.21× (3.04–3.39) | 2.61× (2.43–2.81) | 4.36× (4.18–4.54) | 5.06× (4.85–5.28) | 4.69× (4.49–4.90) | 3.31× (3.15–3.48) | 3.45× (3.23–3.68) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.101 s | 79 | 49.0 | 1.57× (1.57–1.58) | 3.49× (3.46–3.52) | 3.21× (3.17–3.26) | 3.24× (3.24–3.25) | 3.56× (3.54–3.57) | 3.93× (3.92–3.94) | 4.06× (4.05–4.07) | 1.44× (1.44–1.44) | 1.46× (1.43–1.50) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 138 | 52.1 | 1.53× (1.43–1.63) | 3.36× (3.16–3.57) | 3.29× (3.06–3.54) | 4.01× (3.76–4.27) | 3.70× (3.48–3.93) | 6.58× (6.19–7.00) | 6.80× (6.39–7.23) | 2.41× (2.27–2.56) | 2.45× (2.33–2.58) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.046 s | 173 | 69.4 | 1.72× (1.67–1.77) | 3.41× (3.30–3.53) | 3.28× (3.20–3.37) | 4.01× (3.90–4.13) | 3.99× (3.89–4.10) | 8.47× (8.24–8.70) | 8.75× (8.53–8.97) | 3.10× (3.02–3.18) | 3.15× (3.06–3.25) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.116 s | 82 | 46.8 | 1.57× (1.56–1.58) | 3.76× (3.73–3.79) | 3.22× (3.20–3.24) | 3.33× (3.30–3.36) | 3.68× (3.64–3.73) | 4.49× (4.47–4.52) | 4.85× (4.82–4.87) | 1.62× (1.61–1.63) | 1.66× (1.65–1.66) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.065 s | 148 | 49.8 | 1.55× (1.51–1.59) | 3.66× (3.52–3.80) | 3.44× (3.31–3.57) | 4.51× (4.35–4.67) | 3.89× (3.76–4.01) | 8.01× (7.75–8.28) | 8.64× (8.37–8.92) | 2.89× (2.80–2.98) | 2.95× (2.86–3.05) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.055 s | 176 | 69.0 | 1.70× (1.66–1.74) | 3.44× (3.36–3.51) | 3.28× (3.20–3.36) | 4.29× (4.22–4.36) | 3.76× (3.72–3.80) | 9.55× (9.44–9.68) | 10.31× (10.18–10.44) | 3.45× (3.40–3.49) | 3.52× (3.47–3.57) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,087 | 4.1 | 0.84× (0.81–0.86) | 3.34× (3.29–3.40) | 4.69× (4.45–4.95) | 3.87× (3.80–3.94) | 8.27× (8.14–8.40) | 2.91× (2.86–2.97) | 2.97× (2.91–3.02) | 1.26× (1.23–1.28) | 1.14× (1.12–1.16) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 830 | 5.5 | 0.51× (0.51–0.52) | 2.55× (2.50–2.61) | 5.17× (5.05–5.30) | 2.99× (2.93–3.06) | 6.41× (6.27–6.56) | 2.22× (2.18–2.27) | 2.26× (2.21–2.31) | 0.96× (0.93–0.98) | 0.87× (0.85–0.89) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.012 s | 820 | 5.4 | 0.52× (0.51–0.53) | 2.55× (2.52–2.58) | 5.06× (4.90–5.23) | 2.98× (2.94–3.01) | 6.30× (6.23–6.36) | 2.21× (2.19–2.24) | 2.25× (2.22–2.28) | 0.95× (0.94–0.97) | 0.87× (0.86–0.88) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.053 s | 300 | 13.1 | 2.35× (2.34–2.36) | 4.98× (4.94–5.02) | 5.59× (5.57–5.60) | 5.67× (5.65–5.69) | 5.77× (5.73–5.81) | 5.89× (5.87–5.91) | 5.88× (5.87–5.90) | 1.90× (1.89–1.91) | 1.90× (1.86–1.95) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.036 s | 437 | 16.9 | 1.85× (1.73–1.97) | 3.99× (3.57–4.45) | 4.93× (4.59–5.29) | 5.00× (4.64–5.38) | 5.02× (4.69–5.37) | 8.29× (7.75–8.86) | 8.27× (7.73–8.85) | 2.67× (2.49–2.86) | 2.67× (2.45–2.92) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 489 | 27.0 | 1.85× (1.80–1.89) | 3.18× (3.13–3.24) | 4.29× (4.12–4.46) | 4.66× (4.51–4.81) | 4.67× (4.59–4.77) | 9.58× (9.43–9.74) | 9.57× (9.42–9.71) | 3.09× (3.05–3.12) | 3.09× (3.02–3.16) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 5.55× (5.54–5.57) | 12.56× (12.52–12.61) | 13.38× (13.31–13.46) | 14.84× (14.79–14.89) | 13.47× (13.41–13.53) | 14.03× (13.97–14.10) | 13.74× (13.68–13.80) | 4.36× (4.35–4.37) | 3.83× (3.82–3.84) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.33× (3.31–3.36) | 7.60× (7.54–7.66) | 8.38× (8.32–8.43) | 9.09× (9.03–9.15) | 7.90× (7.84–7.96) | 8.11× (8.04–8.18) | 7.94× (7.88–8.00) | 2.52× (2.50–2.54) | 2.21× (2.19–2.23) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 6.66× (6.57–6.75) | 13.48× (13.32–13.66) | 14.44× (14.27–14.61) | 15.70× (15.56–15.85) | 14.01× (13.87–14.16) | 10.07× (9.98–10.16) | 9.86× (9.78–9.94) | 3.13× (3.10–3.17) | 2.75× (2.72–2.78) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.74× (0.72–0.76) | 3.12× (3.03–3.21) | 4.22× (4.12–4.33) | 3.90× (3.80–4.00) | 6.47× (6.30–6.65) | 2.90× (2.82–2.99) | 2.94× (2.87–3.02) | 1.26× (1.23–1.29) | 0.89× (0.87–0.92) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.57× (0.56–0.58) | 2.65× (2.63–2.67) | 5.13× (5.07–5.19) | 3.28× (3.24–3.31) | 5.37× (5.31–5.43) | 2.42× (2.40–2.44) | 2.45× (2.42–2.48) | 1.04× (1.02–1.07) | 0.74× (0.73–0.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.55–0.58) | 3.05× (2.97–3.13) | 5.11× (5.03–5.19) | 3.31× (3.24–3.39) | 5.43× (5.30–5.55) | 2.45× (2.40–2.51) | 2.49× (2.42–2.56) | 1.06× (1.03–1.09) | 0.76× (0.74–0.78) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.91× (2.88–2.95) | 3.23× (3.20–3.26) | 3.79× (3.76–3.82) | 4.37× (4.33–4.41) | 4.80× (4.75–4.85) | 3.22× (3.19–3.25) | 2.99× (2.96–3.02) | 2.12× (2.10–2.15) | 2.02× (1.99–2.06) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.48× (2.43–2.52) | 2.76× (2.68–2.84) | 3.38× (3.30–3.46) | 3.59× (3.53–3.65) | 3.94× (3.87–4.01) | 2.56× (2.51–2.60) | 2.38× (2.34–2.41) | 1.69× (1.65–1.72) | 1.61× (1.57–1.64) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.10× (1.97–2.23) | 1.89× (1.84–1.95) | 2.34× (2.29–2.40) | 2.29× (2.24–2.34) | 2.42× (2.36–2.47) | 1.45× (1.41–1.49) | 1.35× (1.31–1.38) | 0.96× (0.93–0.99) | 0.91× (0.89–0.93) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.56× (1.56–1.57) | 3.38× (3.37–3.39) | 3.12× (3.09–3.16) | 3.21× (3.20–3.21) | 3.51× (3.50–3.52) | 3.88× (3.87–3.89) | 4.01× (3.99–4.02) | 1.43× (1.43–1.43) | 1.39× (1.39–1.40) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.52× (1.48–1.56) | 3.33× (3.25–3.42) | 3.04× (2.96–3.12) | 3.83× (3.73–3.94) | 3.34× (3.26–3.43) | 3.59× (3.50–3.68) | 3.70× (3.60–3.80) | 1.32× (1.29–1.36) | 1.29× (1.25–1.32) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.85× (1.81–1.90) | 3.47× (3.37–3.58) | 3.05× (2.98–3.12) | 3.88× (3.80–3.96) | 3.46× (3.38–3.54) | 2.71× (2.65–2.78) | 2.80× (2.74–2.87) | 1.00× (0.98–1.02) | 0.97× (0.95–1.00) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.56× (1.55–1.57) | 3.67× (3.65–3.70) | 3.13× (3.12–3.15) | 3.29× (3.26–3.32) | 3.64× (3.60–3.68) | 4.44× (4.42–4.46) | 4.79× (4.77–4.80) | 1.61× (1.60–1.62) | 1.60× (1.59–1.61) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.50–1.56) | 3.62× (3.54–3.69) | 3.12× (3.04–3.19) | 4.14× (4.04–4.24) | 3.48× (3.41–3.56) | 4.15× (4.05–4.24) | 4.47× (4.38–4.57) | 1.51× (1.47–1.54) | 1.49× (1.46–1.53) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.88× (1.83–1.92) | 3.77× (3.67–3.88) | 2.93× (2.87–3.00) | 4.03× (3.92–4.14) | 3.44× (3.36–3.53) | 3.02× (2.96–3.09) | 3.26× (3.19–3.33) | 1.10× (1.08–1.12) | 1.09× (1.07–1.11) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.87× (0.85–0.89) | 2.89× (2.85–2.94) | 3.97× (3.92–4.02) | 3.43× (3.37–3.49) | 7.14× (7.04–7.25) | 2.63× (2.58–2.67) | 2.66× (2.61–2.71) | 1.22× (1.20–1.24) | 0.89× (0.87–0.91) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.57× (0.56–0.58) | 2.13× (2.09–2.18) | 4.10× (4.01–4.18) | 2.66× (2.61–2.72) | 5.48× (5.35–5.62) | 1.97× (1.93–2.01) | 2.00× (1.95–2.04) | 0.92× (0.89–0.94) | 0.67× (0.65–0.69) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.56× (0.55–0.57) | 2.42× (2.34–2.51) | 4.14× (4.06–4.22) | 2.72× (2.68–2.75) | 5.54× (5.48–5.61) | 2.02× (2.00–2.05) | 2.05× (2.02–2.08) | 0.94× (0.93–0.96) | 0.69× (0.68–0.70) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.30× (2.30–2.31) | 4.72× (4.70–4.74) | 5.37× (5.34–5.41) | 5.51× (5.49–5.54) | 5.61× (5.58–5.65) | 5.73× (5.71–5.75) | 5.72× (5.70–5.74) | 1.87× (1.86–1.87) | 1.72× (1.71–1.73) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.89× (1.87–1.91) | 3.85× (3.76–3.94) | 4.59× (4.54–4.64) | 4.82× (4.76–4.88) | 4.47× (4.42–4.51) | 4.44× (4.40–4.48) | 4.44× (4.39–4.49) | 1.45× (1.43–1.46) | 1.33× (1.31–1.35) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.91× (1.85–1.96) | 3.30× (3.21–3.40) | 3.69× (3.60–3.79) | 3.97× (3.87–4.07) | 3.70× (3.60–3.80) | 2.78× (2.70–2.86) | 2.78× (2.70–2.85) | 0.91× (0.88–0.93) | 0.83× (0.81–0.86) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.49× (0.46–0.51) | 1.68× (1.67–1.68) | 1.35× (1.35–1.36) | 18.96× (18.92–19.00) | 0.47× (0.46–0.48) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 54 MB | 0.36× (0.35–0.38) | 0.60× (0.55–0.66) | 0.74× (0.71–0.77) | 0.63× (0.61–0.65) | 5.91× (5.71–6.12) | 0.15× (0.14–0.15) | 0.16× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 36 MB | 0.84× (0.83–0.85) | 1.18× (1.01–1.38) | 1.49× (1.47–1.52) | 1.31× (1.28–1.34) | 8.71× (8.62–8.80) | 0.21× (0.21–0.22) | 0.23× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.19× (0.18–0.20) | 0.91× (0.91–0.91) | 0.91× (0.91–0.91) | 4.80× (4.79–4.81) | 0.30× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.02–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.22× (0.22–0.22) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.92–0.92) | 4.77× (4.76–4.78) | 0.29× (0.29–0.30) | 0.31× (0.31–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.69× (0.68–0.69) | 0.54× (0.52–0.57) | 2.17× (2.16–2.18) | 0.86× (0.85–0.87) | 10.24× (10.18–10.30) | 0.85× (0.84–0.86) | 0.89× (0.88–0.90) | 0.96× (0.95–0.97) | 0.47× (0.46–0.47) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 21 MB | 0.71× (0.70–0.72) | 0.64× (0.58–0.71) | 1.68× (1.65–1.72) | 0.85× (0.84–0.87) | 6.10× (6.01–6.20) | 0.51× (0.50–0.51) | 0.53× (0.52–0.53) | 0.57× (0.56–0.58) | 0.28× (0.27–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 37 MB | 0.69× (0.67–0.71) | 0.74× (0.67–0.81) | 1.23× (1.19–1.28) | 0.77× (0.75–0.79) | 3.66× (3.55–3.77) | 0.29× (0.28–0.30) | 0.30× (0.29–0.31) | 0.33× (0.32–0.34) | 0.16× (0.16–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.32× (0.32–0.33) | 1.20× (1.19–1.20) | 0.75× (0.75–0.76) | 5.30× (5.29–5.31) | 0.34× (0.34–0.35) | 0.36× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.57× (0.55–0.58) | 0.47× (0.46–0.47) | 1.01× (1.00–1.02) | 0.77× (0.75–0.80) | 3.48× (3.44–3.53) | 0.22× (0.22–0.23) | 0.23× (0.23–0.24) | 0.35× (0.35–0.36) | 0.18× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 44 MB | 0.71× (0.68–0.73) | 0.50× (0.49–0.52) | 0.96× (0.93–0.98) | 0.90× (0.87–0.93) | 2.78× (2.70–2.86) | 0.17× (0.17–0.18) | 0.18× (0.18–0.19) | 0.27× (0.26–0.28) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.21× (1.20–1.21) | 0.86× (0.85–0.86) | 5.34× (5.33–5.35) | 0.34× (0.34–0.35) | 0.36× (0.36–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.53× (0.52–0.54) | 0.39× (0.36–0.43) | 0.93× (0.92–0.94) | 0.78× (0.75–0.80) | 3.19× (3.16–3.23) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.32–0.33) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.63–0.66) | 0.51× (0.48–0.54) | 0.86× (0.84–0.89) | 0.87× (0.83–0.91) | 2.48× (2.41–2.55) | 0.15× (0.15–0.16) | 0.16× (0.16–0.17) | 0.24× (0.24–0.25) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.45) | 0.25× (0.24–0.26) | 1.27× (1.26–1.27) | 0.92× (0.91–0.92) | 6.34× (6.32–6.37) | 0.43× (0.42–0.43) | 0.45× (0.45–0.45) | 1.09× (1.08–1.10) | 0.16× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.83× (1.82–1.84) | 0.89× (0.89–0.90) | 6.08× (6.06–6.11) | 0.41× (0.41–0.41) | 0.43× (0.43–0.43) | 1.04× (1.03–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.81–1.83) | 0.89× (0.88–0.89) | 6.04× (6.01–6.06) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.49–0.50) | 0.42× (0.41–0.42) | 1.51× (1.51–1.52) | 0.74× (0.73–0.74) | 7.01× (6.99–7.03) | 0.44× (0.44–0.44) | 0.47× (0.46–0.47) | 0.69× (0.68–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 33 MB | 0.52× (0.50–0.53) | 0.43× (0.38–0.49) | 1.15× (1.11–1.18) | 0.77× (0.75–0.80) | 3.82× (3.70–3.93) | 0.24× (0.23–0.25) | 0.25× (0.25–0.26) | 0.38× (0.36–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.53) | 0.47× (0.45–0.50) | 0.92× (0.89–0.96) | 0.76× (0.72–0.80) | 2.38× (2.28–2.48) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 833 | 1.21 | 1 | – | 1 | 1 |
| 2: CPUs 0,1, one a core | 947 | 2.08 | 1.73× (1.72–1.74) | 55% | 1.05× (1.04–1.05) | 1.04× (1.04–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,957 | 1.69 | 1.39× (1.38–1.41) | 59% | 1.50× (1.48–1.51) | 1.67× (1.65–1.69) |

**Best:** mibz2 at 4 threads (1,957 MB/s); lbzip2 at 4 threads (174 MB/s); pbz2 at 4 threads (318 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,2 | 1,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,1 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.74, mibz2 4t 1.19, lbzip2 1t 0.04, lbzip2 2t 0.24, lbzip2 4t 0.24, pbz2 1t 0.00, pbz2 2t 0.29, pbz2 4t 0.42. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 13%, mibz2 4t 19%, lbzip2 2t 3%, lbzip2 4t 2%, pbz2 2t 3%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.23 | 0.02 | 0.07 | 0.107 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3799 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 56.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.73 | 7.0% |
| MTF + RLE2 | 1.66 | 15.8% |
| T-vector build | 1.54 | 14.7% |
| walk (the one each build uses) | 6.22 | 59.3% |
| of which: segment assembly | 0.32 | 3.0% |
| RLE1 | 0.20 | 1.9% |
| CRC | 0.14 | 1.3% |
| **total** | 10.49 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.383 | 0.949 | (in its total) | 2.48× (2.47–2.48) |  |
| walk | 1.550 | 2.953 | (in its total) | 1.91× (1.90–1.91) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.082 | 0.076 | (in its total) | 0.92× (0.91–0.92) |  |
| inverse BWT, total | 2.016 | 3.979 | 2.046 | 1.97× (1.97–1.98) | 1.02× (1.01–1.02) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 36m35s ± 4m19s |
| 4 threads | 15m33s ± 2m11s |
| 4 threads, the sample's overlap gap as a fixed cost | 8m13s ± 1m12s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 8m13s ± 1m12s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.08 ns a byte of output at 4 threads (CPU, summed over them), 1.01 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: Intel(R) Xeon(R) 6975P-C, 4 cores, reported clock 3798.9 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1021-aws; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

# Alternatives

Loading the chart…

mibz2 beside other bzip2 decoders on master's latest recorded commit, decoded in the same rounds on one runner ([methodology](<https://lmmx.github.io/mibz2/pr-preview/pr-3873/benchmarks/index.md>)). A ratio above 1× is the alternative taking longer (or more memory) than mibz2: there, mibz2 is faster. These are decoder-level results; end-to-end pipeline results are in [wikidata-pq's tracker](<https://lmmx.github.io/wikidata-pq/guide/bench-history/>).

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

The latest record: [`be447b4`](<https://github.com/lmmx/mibz2/commit/be447b48ada6735476cbccbee3231735f9b127e2>) (2026-12-21).

**mibz2 against pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs, libbzip2, libbz2-rs, bz2ngrs and bz2ng**: 10 rounds on one runner · [run](<https://github.com/lmmx/mibz2/actions/runs/50928328838>)

AMD EPYC 9V74 80-Core Processor, 4 cores · rustc 1.99.1 (58cf8f9c3 2026-10-13) · bench 3.10.0

Each round decodes every corpus once with each decoder at each thread count (`ab run`), their order rotated round to round. **Against mibz2** is the decoder's wall (or CPU, or peak RSS) over mibz2's: the geometric mean of the rounds' paired ratios and its 95% interval; above 1, mibz2 is faster (or leaner). 1-thread runs are pinned to one CPU.

Block-parallel: pbz2, lbzip2, indexed\_bzip2, fbz, lbzip2-rs. Single-threaded (¹): libbzip2, libbz2-rs, bz2ngrs, bz2ng, run at 1 thread only; at 4 threads their figures are their 1-thread runs, against mibz2's at 4 threads.

## Wall time against mibz2

| corpus | threads | mibz2 wall (median) | mibz2 MB/s | mibz2 c/B | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ | same bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 0.257 s | 816 | 4.6 | 4.74× (4.72–4.75) | 10.86× (10.83–10.90) | 11.26× (11.19–11.32) | 12.80× (12.76–12.84) | 11.26× (11.16–11.35) | 11.77× (11.74–11.80) | 11.35× (11.32–11.38) | 3.51× (3.50–3.52) | 3.94× (3.92–3.96) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 0.218 s | 963 | 7.1 | 3.21× (3.03–3.39) | 6.45× (6.03–6.89) | 7.48× (6.98–8.01) | 7.87× (7.36–8.41) | 6.94× (6.48–7.44) | 13.57× (12.66–14.55) | 13.09× (12.21–14.03) | 4.04× (3.77–4.33) | 4.54× (4.24–4.87) | yes |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 0.111 s | 1,894 | 6.5 | 5.14× (5.09–5.20) | 7.79× (7.66–7.92) | 9.61× (9.40–9.83) | 9.42× (9.31–9.54) | 9.31× (9.16–9.46) | 27.51× (27.10–27.93) | 26.53× (26.13–26.94) | 8.20× (8.07–8.32) | 9.21× (9.06–9.36) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.015 s | 1,356 | 3.1 | 0.69× (0.68–0.70) | 4.15× (4.10–4.19) | 5.53× (5.47–5.59) | 4.32× (4.26–4.37) | 7.48× (7.38–7.58) | 3.22× (3.18–3.26) | 3.22× (3.18–3.26) | 1.17× (1.15–1.19) | 2.54× (2.30–2.79) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.017 s | 1,149 | 3.7 | 0.55× (0.55–0.56) | 3.01× (2.87–3.16) | 5.92× (5.82–6.02) | 3.69× (3.64–3.74) | 6.25× (6.14–6.38) | 2.75× (2.70–2.79) | 2.75× (2.70–2.79) | 1.00× (0.98–1.01) | 2.16× (1.96–2.39) | yes |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.018 s | 1,099 | 3.8 | 0.53× (0.52–0.54) | 2.83× (2.77–2.89) | 5.65× (5.53–5.76) | 3.53× (3.46–3.60) | 6.01× (5.88–6.15) | 2.62× (2.57–2.67) | 2.62× (2.56–2.68) | 0.95× (0.93–0.98) | 2.06× (1.87–2.28) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 0.023 s | 845 | 4.7 | 3.10× (3.08–3.12) | 3.52× (3.50–3.54) | 4.35× (4.25–4.45) | 4.70× (4.68–4.71) | 5.15× (5.09–5.21) | 3.17× (3.15–3.19) | 2.60× (2.58–2.62) | 2.38× (2.36–2.40) | 3.51× (3.49–3.53) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 0.016 s | 1,192 | 6.1 | 2.30× (2.07–2.56) | 3.01× (2.69–3.37) | 4.56× (3.89–5.34) | 3.69× (3.30–4.12) | 5.31× (4.75–5.93) | 4.24× (3.81–4.71) | 3.47× (3.13–3.86) | 3.18× (2.87–3.53) | 4.69× (4.22–5.21) | yes |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 0.019 s | 1,016 | 11.9 | 1.96× (1.88–2.04) | 1.89× (1.71–2.10) | 3.24× (3.06–3.43) | 2.40× (2.22–2.59) | 4.36× (4.12–4.63) | 3.83× (3.65–4.03) | 3.14× (2.98–3.30) | 2.88× (2.74–3.02) | 4.24× (4.03–4.46) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 0.097 s | 82 | 45.8 | 1.48× (1.35–1.61) | 2.81× (2.57–3.06) | 2.57× (2.35–2.80) | 2.68× (2.45–2.92) | 3.00× (2.74–3.28) | 3.21× (2.94–3.50) | 3.39× (3.10–3.70) | 1.33× (1.21–1.45) | 1.50× (1.36–1.65) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 0.058 s | 139 | 50.2 | 1.50× (1.46–1.55) | 2.98× (2.81–3.16) | 2.78× (2.66–2.90) | 3.62× (3.53–3.72) | 3.39× (3.29–3.48) | 5.70× (5.54–5.86) | 6.02× (5.85–6.20) | 2.36× (2.29–2.43) | 2.66× (2.56–2.77) | yes |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 0.047 s | 170 | 65.6 | 1.54× (1.49–1.60) | 2.48× (2.40–2.58) | 2.46× (2.37–2.56) | 3.16× (2.99–3.35) | 3.39× (3.26–3.52) | 6.89× (6.67–7.12) | 7.28× (7.04–7.53) | 2.85× (2.76–2.95) | 3.22× (3.12–3.32) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 0.107 s | 90 | 41.9 | 1.68× (1.67–1.69) | 3.42× (3.39–3.45) | 2.94× (2.92–2.96) | 3.07× (3.05–3.09) | 3.45× (3.43–3.48) | 4.09× (4.07–4.12) | 4.55× (4.51–4.58) | 1.65× (1.64–1.66) | 2.00× (1.97–2.02) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 0.063 s | 152 | 46.1 | 1.51× (1.43–1.60) | 3.23× (2.97–3.52) | 2.84× (2.66–3.03) | 4.08× (3.80–4.38) | 3.46× (3.26–3.68) | 6.71× (6.32–7.12) | 7.45× (7.01–7.92) | 2.70× (2.54–2.87) | 3.27× (3.10–3.46) | yes |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 0.052 s | 183 | 64.3 | 1.68× (1.63–1.73) | 2.62× (2.54–2.71) | 2.63× (2.57–2.69) | 3.59× (3.49–3.70) | 3.38× (3.30–3.46) | 8.25× (8.07–8.43) | 9.16× (8.95–9.37) | 3.32× (3.25–3.40) | 4.03× (3.92–4.13) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.009 s | 1,087 | 4.0 | 0.80× (0.79–0.80) | 4.46× (4.42–4.50) | 5.60× (5.54–5.65) | 3.97× (3.93–4.00) | 8.63× (8.48–8.77) | 2.94× (2.91–2.97) | 3.00× (2.98–3.02) | 1.20× (1.18–1.22) | 2.25× (2.23–2.27) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.012 s | 830 | 5.4 | 0.54× (0.52–0.55) | 2.55× (2.50–2.61) | 5.12× (5.02–5.22) | 3.04× (2.98–3.11) | 6.54× (6.38–6.70) | 2.24× (2.19–2.28) | 2.28× (2.23–2.33) | 0.92× (0.89–0.94) | 1.71× (1.67–1.75) | yes |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.013 s | 800 | 5.4 | 0.52× (0.51–0.53) | 2.46× (2.43–2.50) | 4.94× (4.86–5.02) | 2.95× (2.90–3.00) | 6.28× (6.15–6.41) | 2.15× (2.12–2.19) | 2.20× (2.16–2.23) | 0.88× (0.86–0.90) | 1.65× (1.62–1.67) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 0.048 s | 334 | 11.5 | 2.36× (2.34–2.37) | 4.70× (4.68–4.72) | 5.33× (5.30–5.35) | 5.64× (5.62–5.67) | 5.78× (5.75–5.81) | 5.59× (5.56–5.62) | 5.74× (5.71–5.76) | 1.92× (1.91–1.92) | 2.34× (2.33–2.36) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 0.035 s | 458 | 15.6 | 1.66× (1.53–1.79) | 3.70× (3.12–4.39) | 4.25× (3.88–4.65) | 4.81× (4.46–5.19) | 4.68× (4.29–5.09) | 7.17× (6.60–7.79) | 7.36× (6.79–7.99) | 2.46× (2.27–2.67) | 3.01× (2.77–3.26) | yes |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 0.032 s | 500 | 25.0 | 1.68× (1.63–1.74) | 2.61× (2.55–2.67) | 3.62× (3.57–3.67) | 3.86× (3.76–3.96) | 4.23× (4.12–4.34) | 8.28× (8.11–8.46) | 8.50× (8.32–8.68) | 2.84× (2.78–2.90) | 3.47× (3.40–3.54) | yes |

## CPU time against mibz2

| corpus | threads | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 4.71× (4.69–4.73) | 10.78× (10.74–10.81) | 11.16× (11.10–11.23) | 12.72× (12.68–12.76) | 11.18× (11.09–11.27) | 11.69× (11.66–11.73) | 11.28× (11.25–11.31) | 3.49× (3.48–3.50) | 3.90× (3.88–3.92) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 3.13× (3.11–3.14) | 7.07× (7.02–7.13) | 7.39× (7.35–7.42) | 8.61× (8.56–8.66) | 7.25× (7.22–7.28) | 7.53× (7.49–7.58) | 7.27× (7.23–7.31) | 2.25× (2.24–2.26) | 2.51× (2.49–2.53) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 5.35× (5.31–5.38) | 9.01× (8.91–9.12) | 9.63× (9.51–9.76) | 10.93× (10.81–11.06) | 9.41× (9.31–9.51) | 8.19× (8.12–8.26) | 7.90× (7.83–7.96) | 2.44× (2.42–2.46) | 2.73× (2.71–2.75) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 0.72× (0.72–0.73) | 3.46× (3.43–3.50) | 4.59× (4.56–4.63) | 3.97× (3.93–4.01) | 6.80× (6.71–6.89) | 2.99× (2.96–3.02) | 2.99× (2.96–3.01) | 1.15× (1.14–1.17) | 1.97× (1.95–1.98) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 0.59× (0.58–0.60) | 2.78× (2.72–2.84) | 4.97× (4.91–5.04) | 3.33× (3.29–3.37) | 5.55× (5.45–5.64) | 2.48× (2.44–2.52) | 2.48× (2.44–2.51) | 0.96× (0.94–0.97) | 1.63× (1.60–1.66) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 0.56× (0.54–0.57) | 2.94× (2.87–3.01) | 4.85× (4.73–4.98) | 3.25× (3.19–3.32) | 5.44× (5.32–5.56) | 2.42× (2.37–2.47) | 2.42× (2.37–2.47) | 0.93× (0.91–0.96) | 1.59× (1.56–1.63) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 2.95× (2.93–2.97) | 3.21× (3.19–3.24) | 3.79× (3.76–3.82) | 4.43× (4.41–4.46) | 4.86× (4.79–4.92) | 3.02× (2.99–3.04) | 2.49× (2.46–2.51) | 2.28× (2.26–2.30) | 3.00× (2.98–3.02) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 2.45× (2.41–2.50) | 2.72× (2.65–2.80) | 3.60× (3.53–3.66) | 3.60× (3.53–3.67) | 3.93× (3.85–4.01) | 2.33× (2.29–2.37) | 1.92× (1.89–1.95) | 1.77× (1.74–1.80) | 2.32× (2.28–2.36) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 2.20× (2.15–2.25) | 1.86× (1.78–1.95) | 2.45× (2.36–2.54) | 2.28× (2.19–2.38) | 2.36× (2.29–2.44) | 1.21× (1.17–1.25) | 0.99× (0.96–1.03) | 0.91× (0.88–0.94) | 1.20× (1.16–1.24) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 1.47× (1.35–1.60) | 2.74× (2.52–2.99) | 2.51× (2.30–2.74) | 2.65× (2.43–2.89) | 2.97× (2.72–3.24) | 3.17× (2.91–3.46) | 3.35× (3.07–3.65) | 1.32× (1.21–1.44) | 1.46× (1.34–1.60) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 1.48× (1.47–1.49) | 2.80× (2.78–2.83) | 2.49× (2.47–2.50) | 3.39× (3.37–3.41) | 2.92× (2.91–2.94) | 3.06× (3.04–3.07) | 3.23× (3.21–3.25) | 1.27× (1.27–1.28) | 1.41× (1.40–1.42) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 1.72× (1.67–1.77) | 2.66× (2.60–2.72) | 2.25× (2.19–2.30) | 3.02× (2.93–3.12) | 2.90× (2.85–2.96) | 2.34× (2.29–2.38) | 2.47× (2.42–2.51) | 0.97× (0.96–0.99) | 1.08× (1.06–1.10) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 1.67× (1.66–1.68) | 3.30× (3.28–3.33) | 2.86× (2.84–2.88) | 3.04× (3.02–3.06) | 3.41× (3.39–3.44) | 4.04× (4.02–4.07) | 4.49× (4.45–4.52) | 1.64× (1.63–1.65) | 1.92× (1.90–1.95) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 1.53× (1.45–1.61) | 3.06× (2.90–3.22) | 2.62× (2.48–2.76) | 3.65× (3.46–3.86) | 3.08× (2.91–3.25) | 3.56× (3.37–3.76) | 3.95× (3.74–4.17) | 1.44× (1.37–1.52) | 1.69× (1.62–1.77) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 1.80× (1.72–1.87) | 2.87× (2.83–2.92) | 2.28× (2.24–2.31) | 3.26× (3.22–3.30) | 2.98× (2.93–3.02) | 2.63× (2.60–2.67) | 2.92× (2.88–2.96) | 1.07× (1.05–1.08) | 1.25× (1.23–1.28) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 0.83× (0.83–0.84) | 3.04× (3.01–3.07) | 4.19× (4.15–4.23) | 3.50× (3.47–3.53) | 7.43× (7.30–7.55) | 2.64× (2.61–2.66) | 2.69× (2.67–2.71) | 1.17× (1.15–1.19) | 1.71× (1.69–1.73) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 0.58× (0.57–0.59) | 2.23× (2.20–2.27) | 3.93× (3.87–3.99) | 2.70× (2.66–2.75) | 5.57× (5.45–5.69) | 1.97× (1.94–2.01) | 2.01× (1.98–2.05) | 0.88× (0.86–0.89) | 1.28× (1.25–1.30) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 0.55× (0.54–0.57) | 2.40× (2.36–2.44) | 3.85× (3.78–3.91) | 2.70× (2.65–2.75) | 5.50× (5.39–5.62) | 1.96× (1.93–1.99) | 1.99× (1.96–2.03) | 0.87× (0.85–0.89) | 1.27× (1.24–1.29) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 2.31× (2.30–2.32) | 4.55× (4.53–4.57) | 5.06× (5.04–5.08) | 5.48× (5.46–5.50) | 5.62× (5.59–5.64) | 5.43× (5.41–5.45) | 5.57× (5.56–5.59) | 1.88× (1.88–1.89) | 2.12× (2.10–2.14) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 1.76× (1.70–1.81) | 3.47× (3.33–3.62) | 3.85× (3.70–4.00) | 4.55× (4.40–4.71) | 4.16× (4.01–4.31) | 3.94× (3.80–4.08) | 4.04× (3.90–4.19) | 1.37× (1.32–1.42) | 1.54× (1.48–1.59) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 1.78× (1.74–1.83) | 2.71× (2.65–2.77) | 3.03× (2.96–3.10) | 3.45× (3.40–3.51) | 3.25× (3.19–3.30) | 2.51× (2.46–2.56) | 2.57× (2.52–2.63) | 0.87× (0.85–0.89) | 0.98× (0.96–1.00) |

## Peak RSS against mibz2

| corpus | threads | mibz2 peak RSS | pbz2 | lbzip2 | indexed\_bzip2 | fbz | lbzip2-rs | libbzip2 ¹ | libbz2-rs ¹ | bz2ngrs ¹ | bz2ng ¹ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 1 | 16 MB | 0.54× (0.53–0.54) | 0.58× (0.56–0.60) | 1.68× (1.68–1.68) | 1.36× (1.36–1.37) | 18.99× (18.95–19.03) | 0.47× (0.47–0.48) | 0.50× (0.49–0.50) | 0.74× (0.74–0.75) | 0.37× (0.37–0.37) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 2 | 53 MB | 0.36× (0.35–0.37) | 0.45× (0.37–0.54) | 0.74× (0.71–0.77) | 0.63× (0.60–0.66) | 5.88× (5.65–6.12) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.24) | 0.11× (0.11–0.12) |
| `wikidata` (11.9 MB → 210 MB, 17.7×) | 4 | 37 MB | 0.84× (0.83–0.85) | 1.25× (1.05–1.48) | 1.48× (1.45–1.51) | 1.31× (1.28–1.34) | 8.66× (8.55–8.77) | 0.21× (0.21–0.22) | 0.22× (0.22–0.23) | 0.33× (0.33–0.34) | 0.17× (0.16–0.17) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 1 | 30 MB | 0.32× (0.31–0.32) | 0.20× (0.19–0.21) | 0.91× (0.91–0.91) | 0.91× (0.91–0.92) | 4.80× (4.79–4.82) | 0.30× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.02–1.03) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 2 | 30 MB | 0.23× (0.22–0.23) | 0.17× (0.17–0.17) | 1.93× (1.92–1.93) | 0.92× (0.92–0.92) | 4.78× (4.77–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.02× (1.01–1.02) | 0.12× (0.12–0.12) |
| `onebyte` (51 B → 20 MB, 392156.9×) | 4 | 30 MB | 0.22× (0.22–0.23) | 0.17× (0.17–0.17) | 1.92× (1.92–1.93) | 0.92× (0.91–0.92) | 4.77× (4.76–4.79) | 0.29× (0.29–0.30) | 0.31× (0.30–0.31) | 1.01× (1.01–1.02) | 0.12× (0.12–0.12) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 1 | 13 MB | 0.68× (0.68–0.69) | 0.57× (0.56–0.57) | 2.17× (2.16–2.19) | 0.86× (0.85–0.87) | 10.28× (10.20–10.35) | 0.86× (0.85–0.86) | 0.89× (0.88–0.90) | 0.96× (0.96–0.97) | 0.47× (0.47–0.48) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 2 | 22 MB | 0.70× (0.67–0.73) | 0.67× (0.62–0.72) | 1.62× (1.56–1.69) | 0.82× (0.79–0.85) | 5.89× (5.66–6.13) | 0.49× (0.47–0.51) | 0.51× (0.49–0.53) | 0.55× (0.53–0.57) | 0.27× (0.26–0.28) |
| `pattern` (1.12 kB → 19.6 MB, 17562.7×) | 4 | 38 MB | 0.67× (0.64–0.70) | 0.69× (0.63–0.76) | 1.17× (1.10–1.24) | 0.72× (0.68–0.77) | 3.44× (3.23–3.67) | 0.28× (0.26–0.29) | 0.29× (0.27–0.31) | 0.31× (0.29–0.33) | 0.15× (0.14–0.16) |
| `random` (7.1 MB → 8 MB, 1.1×) | 1 | 22 MB | 0.42× (0.42–0.42) | 0.33× (0.32–0.33) | 1.20× (1.19–1.20) | 0.76× (0.76–0.76) | 5.31× (5.30–5.33) | 0.35× (0.34–0.35) | 0.37× (0.36–0.37) | 0.54× (0.54–0.55) | 0.27× (0.27–0.27) |
| `random` (7.1 MB → 8 MB, 1.1×) | 2 | 35 MB | 0.56× (0.55–0.57) | 0.45× (0.41–0.48) | 1.00× (0.98–1.01) | 0.80× (0.79–0.82) | 3.46× (3.41–3.51) | 0.22× (0.22–0.23) | 0.24× (0.23–0.24) | 0.35× (0.35–0.36) | 0.17× (0.17–0.18) |
| `random` (7.1 MB → 8 MB, 1.1×) | 4 | 46 MB | 0.69× (0.67–0.71) | 0.49× (0.47–0.50) | 0.93× (0.90–0.95) | 0.86× (0.84–0.89) | 2.71× (2.63–2.79) | 0.17× (0.16–0.17) | 0.18× (0.17–0.18) | 0.26× (0.26–0.27) | 0.13× (0.13–0.14) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 1 | 23 MB | 0.42× (0.42–0.43) | 0.32× (0.32–0.32) | 1.20× (1.20–1.21) | 0.86× (0.85–0.86) | 5.34× (5.33–5.35) | 0.34× (0.34–0.35) | 0.36× (0.35–0.36) | 0.54× (0.54–0.54) | 0.27× (0.27–0.27) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 2 | 38 MB | 0.52× (0.51–0.53) | 0.39× (0.36–0.43) | 0.92× (0.91–0.94) | 0.78× (0.75–0.81) | 3.18× (3.11–3.25) | 0.20× (0.20–0.21) | 0.21× (0.21–0.22) | 0.32× (0.32–0.33) | 0.16× (0.16–0.16) |
| `records` (9.59 MB → 9.6 MB, 1.0×) | 4 | 51 MB | 0.65× (0.64–0.66) | 0.50× (0.46–0.53) | 0.86× (0.84–0.87) | 0.87× (0.85–0.90) | 2.47× (2.44–2.49) | 0.15× (0.15–0.15) | 0.16× (0.16–0.16) | 0.24× (0.24–0.24) | 0.12× (0.12–0.12) |
| `runs` (38 kB → 10 MB, 263.2×) | 1 | 20 MB | 0.45× (0.45–0.46) | 0.26× (0.24–0.27) | 1.26× (1.26–1.27) | 0.91× (0.91–0.92) | 6.34× (6.32–6.36) | 0.43× (0.42–0.43) | 0.45× (0.44–0.45) | 1.09× (1.08–1.09) | 0.15× (0.15–0.16) |
| `runs` (38 kB → 10 MB, 263.2×) | 2 | 20 MB | 0.29× (0.28–0.29) | 0.23× (0.23–0.23) | 1.84× (1.83–1.84) | 0.90× (0.89–0.90) | 6.10× (6.08–6.13) | 0.41× (0.40–0.41) | 0.43× (0.42–0.43) | 1.04× (1.04–1.05) | 0.15× (0.15–0.15) |
| `runs` (38 kB → 10 MB, 263.2×) | 4 | 21 MB | 0.28× (0.28–0.29) | 0.23× (0.23–0.23) | 1.82× (1.81–1.82) | 0.88× (0.88–0.89) | 6.04× (6.01–6.07) | 0.40× (0.40–0.41) | 0.42× (0.42–0.43) | 1.03× (1.03–1.04) | 0.15× (0.15–0.15) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 1 | 18 MB | 0.50× (0.50–0.51) | 0.42× (0.42–0.42) | 1.52× (1.51–1.53) | 0.74× (0.74–0.75) | 7.04× (7.00–7.09) | 0.45× (0.44–0.45) | 0.46× (0.45–0.47) | 0.69× (0.69–0.70) | 0.33× (0.33–0.34) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 2 | 32 MB | 0.52× (0.50–0.54) | 0.44× (0.41–0.48) | 1.15× (1.11–1.19) | 0.80× (0.77–0.84) | 3.86× (3.72–4.00) | 0.24× (0.23–0.25) | 0.25× (0.24–0.26) | 0.38× (0.37–0.39) | 0.18× (0.18–0.19) |
| `text` (2.38 MB → 15.9 MB, 6.7×) | 4 | 55 MB | 0.51× (0.49–0.53) | 0.47× (0.43–0.52) | 0.93× (0.89–0.96) | 0.77× (0.75–0.79) | 2.37× (2.31–2.44) | 0.15× (0.14–0.15) | 0.15× (0.15–0.16) | 0.23× (0.22–0.23) | 0.11× (0.11–0.11) |

**Same bytes:** every run of every arm gave the same output hash on that corpus, with no error.

## Resources: CPU per byte and scaling, the `wikidata` corpus

**CPU per byte** is the process's CPU (every thread, user + sys) over the output. **Amplification** is that at N threads over the same build's at 1, paired by round: 1× is no extra CPU for the same bytes, and above it the work costs more as threads are added (stalls, sharing, synchronisation; CPU counts a thread stalled on memory as running). **Efficiency** is the speedup over N. **Run-queue** is the threads' mean count runnable but not running.

| threads: placement | mibz2 MB/s | mibz2 CPU ns/B | mibz2 amplification | mibz2 efficiency | lbzip2 amplification | pbz2 amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1: pinned to CPU 1 | 816 | 1.23 | 1 | – | 1 | 1 |
| 2: CPUs 0,2, one a core | 963 | 1.91 | 1.55× (1.54–1.56) | 58% | 1.02× (1.01–1.03) | 1.03× (1.02–1.04) |
| 4: all 4 CPUs, sharing SMT siblings | 1,894 | 1.77 | 1.43× (1.41–1.44) | 58% | 1.19× (1.18–1.21) | 1.62× (1.61–1.63) |

**Best:** mibz2 at 4 threads (1,894 MB/s); lbzip2 at 4 threads (245 MB/s); pbz2 at 4 threads (372 MB/s).

Conditions: 4 CPUs on 2 physical cores (0,1 | 2,3); no CPU quota; the run-queue counter checked and counting; 2-thread runs on CPUs 0,2 (one CPU a core); 4-thread runs share cores' SMT siblings.

**How to read it, and what it cannot show**

\- \*\*The four comparisons the assessment reads,\*\* declared in bench/report.py (\`assessment\`): best against best (wall), CPU per byte at the most threads, amplification at each thread count, and peak RSS at the most threads. Each moves only where its 95% interval excludes no change. With no real change, about one run in five flags one by chance: a flag that matters reproduces on a re-run. - \*\*A trade-off is not a failure.\*\* Faster for more CPU or memory, or the reverse, is for the reviewer to weigh against the deployment; the report names it, and nothing here fails CI but the outputs and the accounting. - \*\*What it can't show:\*\* which shared resource a rise in amplification comes from (cache, memory bandwidth, SMT, the scanner's handoffs): no hardware counters are read. CI's runners have 2 physical cores, so it cannot show a knee past 2 (the workstation's is at 4-5 workers, \#39). The cores' L3 is shared with other tenants and its size unknown. - \*\*Run-queue wait\*\* (threads' mean count runnable, not running; schedstat): mibz2 1t 0.00, mibz2 2t 0.79, mibz2 4t 1.17, lbzip2 1t 0.06, lbzip2 2t 0.20, lbzip2 4t 0.39, pbz2 1t 0.00, pbz2 2t 0.42, pbz2 4t 0.45. A pinned 2-thread run has four threads (two workers, the scanner, the reader) on two CPUs, so some wait is its shape, not interference. - \*\*The per-thread split's unattributed CPU\*\* (the process's total that no sampled thread holds, sampled every 10 ms): mibz2 2t 12%, mibz2 4t 17%, lbzip2 2t 3%, lbzip2 4t 3%, pbz2 2t 4%, pbz2 4t 3%.

## Where mibz2's CPU goes: the Wikidata blocks at 4 threads (median CPU seconds)

| build | scanner (serial) | workers (summed) | the reading thread and the rest | unattributed | wall |
| --- | ---: | ---: | ---: | ---: | ---: |
| mibz2 | 0.04 | 0.25 | 0.01 | 0.06 | 0.111 |

Unattributed: the process's CPU that no sampled thread holds (threads ending between samples). Before bench 3.0.0 the sampler ran every 50 ms and left 0.1-0.35 s a run here; a base built before 3.0.0 still does, so its split and the model below undercount its workers against head's.

## Where a decode's time goes, stage by stage: the Wikidata blocks on one thread (median c/B)

Each of 5 rounds runs the build's `examples/phases.rs` once (bench/stages.py), pinned to one CPU: the file decoded in decode order, block by block, each stage timed as it runs with the library's own functions (each stage's fastest of 2 passes), summed over the blocks, in cycles a byte of output at the reported clock (3706 MHz). Diagnostic only: the decoder's own figures are the tables above. 5 runs, 49.7s of the run.

| stage | mibz2 c/B (median) | share |
| --- | ---: | ---: |
| scanner (headers, Huffman) | 0.71 | 8.7% |
| MTF + RLE2 | 1.58 | 19.2% |
| T-vector build | 1.50 | 18.2% |
| walk (the one each build uses) | 4.08 | 49.6% |
| of which: segment assembly | 0.14 | 1.7% |
| RLE1 | 0.10 | 1.3% |
| CRC | 0.26 | 3.1% |
| **total** | 8.23 |  |

The walk row is the stage, the same in every build; its implementation is each build's own, as its `phases` names it: mibz2, “walk, room (used)”.

## The inverse BWT alone: mibz2's kernel against bz2ngrs's and libsais's, phase by phase (median ns/B)

The kernels on the same Wikidata blocks' last columns, on one pinned CPU, 10 passes of the file in decode order, the kernels' order rotating (`kernels`, bench/alternatives: bz2ngrs's src/bwt.rs as it is, its steps timed apart; libsais 2.12.1's `libsais_unbwt_cyclic_ctx`, built single-threaded from its pinned source, timed as one call a block, its build and walk inside it). Every block's bytes are checked the same from every kernel, and its CRC, before the timed passes. mibz2's build and libsais take the byte counts from MTF; bz2ngrs's counts them itself, so its build row holds that count. A ratio above 1× is the other kernel taking longer than mibz2's. libsais is an inverse BWT, not a bzip2 decoder: it isn't in the decoders' figures above. Diagnostic only: the decoders' own figures are the tables above.

| phase | mibz2 | bz2ngrs | libsais | bz2ngrs / mibz2 | libsais / mibz2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T-vector build | 0.390 | 1.063 | (in its total) | 2.73× (2.72–2.73) |  |
| walk | 1.051 | 2.051 | (in its total) | 1.95× (1.95–1.96) |  |
| segment assembly (mibz2) / gather (bz2ngrs) | 0.038 | 0.041 | (in its total) | 1.06× (1.04–1.07) |  |
| inverse BWT, total | 1.479 | 3.154 | 1.892 | 2.13× (2.13–2.14) | 1.28× (1.28–1.28) |

## Modelled, not measured: a whole dump

The decode of `wikidata-20261019-all.json.bz2` (103 GB of bz2; 1.83 TB of JSON at the sample's 17.69×), scaled from the Wikidata blocks' runs above, round by round (mean ± its 95% interval, the sample ratio's own uncertainty added in):

|  | mibz2 |
| --- | ---: |
| 1 thread | 37m22s ± 4m25s |
| 4 threads | 15m59s ± 2m15s |
| 4 threads, the sample's overlap gap as a fixed cost | 9m10s ± 1m18s |
| the scanner alone (its serial part) | 5m49s ± 0.00s |
| the workers alone, over 4 | 9m10s ± 1m18s |

At 4 threads the workers bound it. Per byte: the scanner 3.4 ns a byte of bz2, the workers 1.20 ns a byte of output at 4 threads (CPU, summed over them), 1.03 ns at 1 thread (wall, less the scanner's part); the scanner would bind from about 6 worker threads (mibz2).

**What the model assumes**

\- \*\*Linear in bytes:\*\* the scanner's time in the dump's bz2 bytes, the workers' in its output bytes. - \*\*The sample stands for the dump:\*\* 12 windows of 1 MiB at (2i + 1)/24 of the dump, 431 of its own blocks; their mix of entities and their ratio, 17.69× (the windows' 95% interval ±14.0%), stand for the whole dump's. Another sample of the same dump (wikidata-pq's bench/full, 24 windows of 25 MB) measured 18.68×; wikidata-pq's CI slice, lines recompressed, is 13.69×. - \*\*The wall at N threads\*\* is the larger of the scanner's time and the workers' time over N (the scanner is one thread; the workers run blocks in parallel), times the sample's own wall over that bound: its overlap and fill taken to grow with the work, which errs long. Read as a fixed cost instead, the same gap gives the third row. - \*\*The machine is this runner,\*\* reading the dump from page cache: no download, no disk, no other work. The output is hashed by the reading thread and discarded. - The uncertainty is the rounds' spread, with the sample ratio's added in quadrature to the part that scales with the output; not the runner's: another CPU model gives other figures.

**The corpora, the machine and the toolchain**

| corpus | bz2 bytes | output bytes | SHA-256 | source | |---|--:|--:|---|---| | \`wikidata\` | 11,854,933 | 209,700,196 | \`82f65ace0731962d…\` | wikidata-20261019-all.json.bz2: 12 windows' whole blocks (bench/wikidata.json) | | \`onebyte\` | 51 | 20,000,000 | \`22924f5b3187645f…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`pattern\` | 1,116 | 19,600,000 | \`0f07e2a274b91896…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`random\` | 7,097,921 | 8,000,000 | \`10d444e6204289af…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`records\` | 9,587,840 | 9,600,000 | \`ff8b5f6ed3dd4445…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`runs\` | 37,995 | 10,000,235 | \`af3be4d130faf312…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | | \`text\` | 2,378,190 | 15,875,364 | \`dfdb0c7c4c1fc17e…\` | ab gen (tests/common/mod.rs corpora), libbzip2 -9 | - CPU: AMD EPYC 9V74 80-Core Processor, 4 cores, reported clock 3706.3 MHz (cycles a byte use it), flags avx2, avx512f, bmi1, bmi2, pclmulqdq, sse4\_1, ssse3; kernel 7.0.0-1024-azure; image ubuntu26 20261214.36.1 - rustc 1.99.1 (58cf8f9c3 2026-10-13); pbz2 0.2.0; lbzip2 version 2.5; indexed\_bzip2 1.7.0; fbz 0.1.13; lbzip2-rs 0.5.13 (the lbzip2 crate); libbzip2 1.0.8 (the bzip2 crate's bundled source); libbz2-rs 0.2.5 (libbz2-rs-sys, through the bzip2 crate); bz2ngrs 0.1.0 at 6a92590 (git); bz2ng bz2-ng 0.1.0 (C, its \`bzip2 -dc\`); libbzip2 (the corpora's encoder) 1.0.8 (the bzip2 crate's bundled source); libsais (the kernels' only) 2.12.1 at c284ba8 (C: -O3 -march=native, single-threaded; bench/libsais.sh) - bench 3.10.0 (bench/report.py), 10 rounds, threads 1, 2, 4

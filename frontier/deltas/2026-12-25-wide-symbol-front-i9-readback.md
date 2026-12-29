claim: wide-symbol-front-i9
by: claude-code
outcome: partial
evidence: origin/evidence 24622f64cc961e08715d3ecac32329f37f566c88 (bench-wide-symbol-front-i9/20261225T031144Z-c46e440335e1-batch-0003.tar.gz, sha256 5ef97701c7255eaaeadfc162e9240ede5c7e618be50315a20038a9de5059c0b7) at c46e440335e12ba0a11648f34f1b8e16a1ea7e19, exit 0

# Blocks that use all 256 byte values: executables and libraries 11% to 29% faster on the i9, PASS

`bench-wide-symbol-front-i9`, PR #3992, 25 December 2026, 03:11 to 03:56 UTC, i9-10900K, 16 paired rounds, one `decode_parallel` call a process, unpinned. The candidate is `0d75dda10085`, #3992 on master at `fbc95900`; the base is that master. By the rule frozen in `research/composition-probes/wide-symbol-front-i9/README.md` at the pin the verdict is **PASS** on the first run, so there is no repeat. The bundle's digest matches its receipt, `cooperative.py --verify-bundle` accepts the complete grid, and the pin's `score.py` gives the figures below.

Candidate over base, geometric mean of the paired ratios of the call's time, with 95% interval:

| input | 4 threads | 10 threads | 20 threads |
|---|---|---|---|
| executable (`cargo`) | 0.777 [0.769, 0.784] | 0.829 [0.817, 0.842] | 0.816 [0.798, 0.834] |
| library (`librustc_driver`) | 0.715 [0.707, 0.723] | 0.872 [0.856, 0.889] | 0.892 [0.875, 0.911] |
| Wikidata x4 | 0.993 [0.981, 1.005] | 1.001 [0.992, 1.009] | 0.996 [0.984, 1.009] |
| Wikidata x1 | 0.996 [0.990, 1.002] | 0.999 [0.993, 1.006] | 0.997 [0.990, 1.004] |
| `text` | 0.980 [0.963, 0.997] | 0.988 [0.971, 1.006] | 0.981 [0.966, 0.996] |
| Rust source | 0.968 [0.951, 0.985] | 1.014 [0.991, 1.038] | 1.019 [0.993, 1.045] |
| `runs` | 0.970 [0.928, 1.015] | 0.993 [0.943, 1.045] | 0.960 [0.918, 1.004] |
| `random` | 1.000 [0.990, 1.009] | 0.995 [0.974, 1.017] | 0.982 [0.966, 0.999] |
| `records` | 0.996 [0.983, 1.009] | 1.001 [0.957, 1.047] | 1.007 [0.979, 1.035] |

Both binaries gain at every thread count and no cell loses beyond noise. Whole-process wall time, which adds reading the file and hashing the output, gives both binaries 0.749 to 0.907 and no loss. The largest growth in peak memory is 4% (`librustc_driver` at 4 threads, 107 to 111 MiB).

**Predictions.** Binaries were expected at 0.65 to 0.85. Four of the six cells are inside that; the library at 10 and 20 threads gains less, 0.872 and 0.892. Everything else was expected at 1.00. `text` at 4 and 20 threads, Rust source at 4 and `random` at 20 read 2% to 3% faster, which nothing in the design predicted. With 21 such cells chance alone gives about one interval clear of 1, on either side, so these are recorded and not claimed.

**What stays open.** Rust source and `records` at 10 and 20 threads and `runs` at 10 are not resolved: their intervals include 1 but reach 1.035 to 1.047, so this run does not show them level. No upper end exceeds the 5% that PERFORMANCE-POLICY section 2 rule 3 accepts.

**Consequence.** The owner's condition for promoting #3992 is met (`docs/journal/decisions.md`, 24 December 2026). It merges as the default under the ordinary gates at a new head: master merged in, with the 0.5.37 retunes, its pinless queue row removed, and these figures in place of "i9 not measured" in its ledger row and changelog. The registered pin stays the evidence for the four source files, which must not change.

**For the queue tools.** The first signal pass refused the row because a macOS job at the pin had been cancelled without ever getting a runner. A job waiting for a runner does not hold a run, so requesting it again let the next pass signal.

incidents: none

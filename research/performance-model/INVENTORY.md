# Inventory: counts and prices already in the repository

This inventory was written on 17 December 2026, before any new instrumentation. Machines are
kept apart throughout:
- **i9** is the i9-10900K: 10 cores and 20 threads, 256 KiB of L2 a core, 20 MiB of shared L3.
- **VM** is any cloud or CI machine, Xeon or EPYC.

An entry marked **used** is used by `model.py` v1. Each entry gives a date. A date after a
release means that release could not have used the entry in a strict replay (§7).

## A. The release series: i9, the comparison target

- **Location.** `bench/release-scaling/<date>-…-<ver>/`, with `meta.json`, `env.json` and
  `runs.jsonl`.
- **Coverage.** 45 releases, each timed against its predecessor in one paired run of 10 rounds on
  Wikidata (pin `82f65ace…`), with rustc 1.99.1.
- **Bundles.** Each run's bundle is on `origin/evidence:release-scaling/run-<ts>.tar.gz`.
- **No counters.** The release rows hold no perf counters.
- **Pinning.** 1–10 threads run pinned one a core (CPUs `0..T-1`); 12–20 threads run unpinned.
- **Reused here.**
  - `thread_cpu` is the per-thread CPU at 10 ms resolution. It covers about three quarters of
    process CPU; the rest is unsampled.
  - `observed_threads` gives the plan as thread names.
  - `rss_kb` gives peak memory.
  - **Used**: `inputs/baseline.tsv`, extracted by `inputs.py`.
- **Plans observed by thread name.** This counts workers at 4 / 8 / 10 / 20 threads; **used** as
  a check on R6:

  | Release | Workers at 4 / 8 / 10 / 20T |
  |---|---|
  | 0.5.0 | 4 / 8 / teams / teams. The teams at 10 and 20T are three `mibz2-N` threads plus six `coop-p` threads, about 74 MB RSS. |
  | 0.5.1 | 4 / 8 / 10 / 10 |
  | 0.5.4 to 0.5.13 | 3 / 6 / 7 / 7 |
  | 0.5.14 to 0.5.33 | 3 / 6 / 7 / 8 (8 at 20T is unpinned `UNPINNED_FROM_TEN`) |

  At 0.5.26 / 0.5.25, 4T keeps the same three workers. Its RSS falls from 67 to 34 MB because
  the kernel changes.
- **0.5.10 at one thread.** Best walls are 0.367 against 0.369 s, but medians are 0.374 against
  0.398 s. That pattern points to the i9's clock modes
  (`docs/notebook/2026-11-28-i9-clock-modes-verdict.md`), not the decoder.
- **Attribution ledger.** `docs/journal/release-attribution.md` maps each step to its merge and
  mechanism.
- **Whole-output series.** `bench/release-decode-parallel/` and `bench/release-in-memory/` hold
  0.5.26 to 0.5.33, not used in §6.

## B. Counts per block (Wikidata: 431 blocks; 233 full blocks carry 99.996% of the bytes)

- **Block census.**
  - **Source:** `docs/journal/2026-11-24-wikidata-block-census.md` and `census.tsv`.
  - **Contents:** m, strips, words, bands, cycles and locality for 233 blocks.
  - **Medians:** m 102,142, m/n 0.114, strips/m 0.034.
  - **Prices beside it:** i9 at 1 worker (emit-cost-sq, `a01d1f9c`): emit 4.83 ns a row and
    construct 5.90 ns a row (medians). Going from 1 to 10 workers multiplies both by 1.12.
  - **Tool:** the `census` feature, which exists from v0.5.21.
- **Fused interval cut** (`research/synthesis/fused-interval-cut/data/counts.jsonl`):
  - **Machine:** VM, base `da4bacd2`.
  - **Totals:** open_kept 26,567,581 and open_strips 755,021. **This repository's count matches
    both exactly** (`counts/`).
- **Worker footprint census** (2026-11-26 delta, `examples/worker_l3_footprint_census.rs`).
  - It mirrors about 0.5.16's code.
  - Per worker: W_active 0.845 MiB, W_resident 0.897 MiB, W_peak 1.352 MiB, scratch high-water
    1.492 MiB.
  - **Used**: as F for Open at 0.5.25.
- **Route census at 10T** (`research/composition-probes/shipped-parallel-phase-table/README.md`).
  - OpenCells takes 198 blocks outright, 30 dense without prescan and 5 dense with prescan.
  - The 198 runts go to Segmented.
  - Forced LazyCells admits 228 blocks.
  - Forced eager Cells admits 196, with 2 budget aborts and 35 full blocks falling to Segmented.
  - **This repository's counts agree:** Cells 196 + 37, LazyCells 228 + 5.
- **RLE1.** Run extensions are 2.7e-5 of the bytes (2026-12-04 delta). The RLE1+CRC census is in
  the 2026-11-26 single-pass-rle1-crc delta (VM).
- **Dependent loads.** The walk makes one dependent load per retained row; the 2026-11-28
  four-lanes blog measured 3.15 lanes busy on average.

## C. Prices, i9

- **T97 phase table** (`research/composition-probes/shipped-parallel-phase-table/`).
  - **Run:** 2026-12-09, base `01f75505` (about 0.5.24), Wikidata ×4, unpinned 10T, 8 workers.
  - **Wall and scanner:** wall 170.34 ms; scanner 0.1847 ns/B.
  - **Workers, ns/B:**

    | Phase | ns/B |
    |---|---|
    | MTF/RLE2 | 0.1724 |
    | slot prep | 0.1932 |
    | induction | 0.2996 |
    | wire | 0.0571 |
    | walk | 0.6063 |
    | RLE1+CRC | 0.1061 |
    | total | 1.4397 |

  - **Forced eager Cells:** induction 1.0875 ns/B, walk 0.3917 ns/B, wall 389.8 ms.
  - **Forced LazyCells:** induction 1.4933 ns/B, wall 267.2 ms.
  - **Placement:** unpinned rounds fall into two clusters, 162–164 ms and 177–190 ms, because the
    scanner sometimes shares an SMT core.
- **Two-station model** (`docs/journal/2026-11-24-algorithm-level.md` §57).
  - **Run:** about 0.5.14, Wikidata ×4.
  - **Fit:** `wall(k) = c + max(b, a/k)` with `a` = 1.279 s, `b` = 0.178 s and `c` = 0.032 s.
    k* is 7.49 predicted against 7.67 measured.
  - **SMT:** the scanner slows 23% at k ≥ 16.
  - **Used**: as the form of R1.
- **Cache-contention fit** (2026-11-17 blog, lazy Cells, about 0.5.4).
  - **Fit:** `c(W) = 0.42 + 0.0068·W²`, with F ≈ 2.1 MB.
  - **From 10 to 7 workers:** L3 hit latency falls from 91 to 65 cycles, and LLC misses per byte
    fall 48%.
  - **Failed prediction:** its frozen prediction for bzip2 -3 failed.
  - **Used**: the 65-cycle latency.
- **DRAM traffic** (knee run 20261117T230729Z, build `399d33d6`, about 0.5.3).
  - **Bytes per output byte:** 7.5, 11.0, 12.4 and 13.9 at 4, 7, 8 and 10 workers.
  - **Bandwidth:** 24.8 GB/s at 7 workers, against a ceiling of 33.1 GB/s.
  - **Used**: the ceiling.
- **Machine calibration.**
  - **`i9-bandwidth-budget`** (`e86a167b`):
    - **Reads:** 32.95 GB/s at 10T; 21.07 GB/s at 1T.
    - **Random lines:** 7.1, 13.8 and 22.8 GB/s with 1, 4 and 32 chains.
    - **Latency:** 81 ns a line for one chain.
  - **`bench/moonshot/calibration.json`:** latencies L1 5, L2 14 and L3 42 cycles; MSHR 12; DRAM
    latency 437.7 + 38.28·U/(1−U) cycles.
- **κ** (2026-12-08 delta).
  - **Pool:** 0.107 [0.098, 0.110], about 1/9.
  - **Stream decoder:** 0.011.
  - **Walk saving an Open block:** 151.2 µs in the stream decoder, 75.7 µs in the pool.
- **Four-lane walk** (2026-11-28 blog, base 0.5.17, measured before 0.5.23).
  - **1 worker, Wikidata ×4:** 1.353 s → 1.113 s; walk plus induction −222.7 ms.
  - **8 workers:** per-worker busy time 196.5 → 169.6 ms. The scanner went from 171.8 to
    179.4 ms, so the bottleneck flipped.
  - **Used as a cross-check** of R5, not as an input.
- **Scanner tax.** About 4.9 M scanner cycles for each extra MiB of 8-worker scratch (2026-11-28
  blog).
- **Same-change measurements.** These measure the change itself, before release:
  - 0.5.23 pre-release gate: 0.880 / 0.895 at 8 / 10T.
  - 0.5.26 recalibration: 0.6707 at pinned 4T on Wikidata ×4.
  - 0.5.28 adoption: 0.8825 at 1T, against master `0cdde424`.

  They are outcomes of the same change, so **not used** as prices.

## D. Prices, VM only

None of these is mixed into an i9 estimate, except 0.5.22, which is labelled.

- **qbase-wall-budget** (4-vCPU Xeon, `514ac11d`, a 0.5.33 candidate), ns/B:

  | Stage | ns/B |
  |---|---|
  | Huffman | 0.24 |
  | front | 0.18 |
  | first pass | 0.20 |
  | induction | 0.34 |
  | wiring | 0.10 |
  | chase | 0.16 |
  | CRC | 0.05 |
  | spelling | 0.35 |

  Its notes put the i9 at about 0.88 of the VM.
- **RLE1+CRC** (2026-11-26 delta, 2-vCPU Haswell). A9 takes 143.49 ms on Wikidata ×4, of which
  CRC is 61.76 ms. **Used, labelled VM**, for 0.5.22.
- **RLE1 stage cut.** −45.1% on CI EPYC 9V74 (run 46337139805). **Used, labelled EPYC**, for
  0.5.22.
- **Other records.**
  - Callgrind anatomy: `docs/notebook/2026-12-02-explore-open-work-anatomy/` (18.75 Ir/B).
  - Lane MLP dissections: 2026-11-28 notebooks.

## E. `frontier/dead-ends.tsv`

- **Size:** 174 rows in four columns: claim, verdict, what it showed, evidence.
- **Verdicts:** mostly STOP (154).
- **No machine column.**
  - 64 rows mention the i9 and 58 mention a VM, vCPU, Xeon, EPYC or CI.
  - 42 rows mention the i9 alone, 23 a VM alone, and 88 neither.

The sort that §7 would need is described in the journal entry. §7 was not reached.

## F. Instrumentation at each tag

- **From v0.5.0:** `examples/ab.rs`; `occupancy.rs` with the `trace` feature; `phases.rs`;
  `lever_counts.rs`; the `phase-counters` feature.
- **From v0.5.21:** `census`, `route_census`, `worker_l3_footprint_census` and `spelling_census`.
- **None at v0.5.0, 0.5.1, 0.5.9 or 0.5.10.** No census tool exists there, so this repository's
  `instrument/` hooks were written to count all eleven tags the same way.

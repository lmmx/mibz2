# Calibration against bench-stage-counters-i9 (v0.5.33, 1 thread, default build)

Read back from `origin/research/stage-counters-i9-readback` (`summary-smt.tsv`, the 1t default rows,
medians). The core projector ran on `examples/decode1` built at v0.5.33 (3271d52f) with a Callgrind
branch profile of one Wikidata decode on the VM; `stages-v0533-1t.txt` maps each i9 stage to the
functions holding its loops. `calibrate.py` puts both sides per output byte. Cycles are
frequency-free. `i9-1t-default.txt` is the output, with the per-loop details below the table.

| stage | i9 cyc/B | core cyc/B | ratio | insn coverage | ratio / coverage | i9 IPC | core IPC | i9 backend-bound |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| huffman_scan | 0.801 | 0.539 | 0.67 | 0.80 | 0.84 | 2.00 | 2.37 | 32% |
| mtf_rle2 | 0.693 | 0.651 | 0.94 | 0.97 | 0.97 | 2.92 | 3.03 | 5% |
| pass1 | 0.759 | 0.791 | 1.04 | 0.74 | 1.41 | 2.66 | 1.89 | 15% |
| induction | 1.072 | 0.952 | 0.89 | 0.97 | 0.92 | 2.67 | 2.92 | 12% |
| wiring | 0.263 | 0.083 | 0.31 | 0.35 | 0.89 | 1.65 | 1.84 | 13% |
| chase_or_walk | 0.905 | 0.343 | 0.38 | 0.75 | 0.51 | 1.21 | 2.40 | 55% |
| spelling | 0.954 | 0.629 | 0.66 | 0.75 | 0.88 | 2.19 | 2.49 | 10% |
| rle1 | 1.209 | 0.130 | 0.11 | 0.30 | 0.37 | 1.26 | 3.49 | 41% |
| crc | 0.259 | 0.188 | 0.72 | 0.98 | 0.73 | 1.90 | 2.58 | 52% |

"Coverage" is the core projector's predicted instructions over the i9's retired instructions for the stage:
how much of the stage's work its reported loops hold. "ratio / coverage" assumes the uncovered
instructions run at the covered ones' rate.

Reading:

- **Core-bound stages agree to 3-16%.** MTF (5% backend-bound on the i9) is at 0.97, induction at
  0.92, wiring at 0.89 and spelling at 0.88, coverage-adjusted, and the predicted IPC is within 4-14%
  of the i9's.
- **The shortfall follows the i9's backend-bound share.** The chase (55% backend-bound) is at 0.51,
  crc (52%) at 0.73 and rle1 (41%) at 0.37. Those cycles belong to the memory side, which the core
  projector assumes away (L1 hits). The combine mode exists for these stages: on Open's walk
  (`../combine/`), it moves the VM estimate from 254 µs (memory only) or 283 µs (core only) to 382 µs,
  against 381 (p25) and 405 µs (median) measured.
- **pass1 is overpredicted** (1.41 coverage-adjusted, IPC 1.89 against 2.66). The model calls
  `process_chunk_slot8_avx2`'s loop register-dependency-bound. The i9 overlaps more of that
  chain than the recurrence model allows (no memory-renaming or move-elimination credit).
- **rle1 is mostly invisible.** Its time is in libc's `memset`/`memcpy`, which are in a shared library,
  not in the binary given. Shared-library code is out of reach of a symbol list on the
  binary alone.
- **Callgrind's simulated predictor is close to the i9's on most stages** (`mispredicts.py`,
  `i9-1t-mispredicts.txt`, mispredicts per KB of output in the stages' functions against the i9's
  `br_misses`). It is within 10% on MTF, pass1, induction, wiring and the chase. It sees 35% fewer
  on Huffman, which is part of that stage's shortfall, and 39% more on spelling. Those are the
  covered functions only, so stages with low coverage undercount.

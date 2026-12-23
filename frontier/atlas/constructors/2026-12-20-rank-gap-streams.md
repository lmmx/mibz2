# Online constructor for the initial Open interval exchange

20 December 2026 · `decoder-composition--rank-gap-streams` ·
`retained-gap-arena` · [contract of the intermediate](../products/2026-12-20-rank-gap-streams.md)

**Scope.** A cheaper construction of the existing labelled Open lists.
No additional contractions, conjugation, auxiliary index or changes to
the traversal. This is a local primitive receipt. The atlas F1a/F1b/F4a
word-reuse targets have different output contracts.

**Source.** [Protocol](../../../research/composition-probes/rank-gap-streams/README.md)
frozen at `be12cdd2ef09753a872a3705d1c935ef6baf446b`. Control
`6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` (#3780) with
`par-fused,worker-kernel-stack,split-flatq`. The
[training microprices and prediction](../../../research/composition-probes/rank-gap-streams/results/prediction.json)
were fixed at `74429bf1eb92e97a1a5ff31cd7a19c4762b1e69a`. Joint
worker code and raw pairs at `74c4f25318c5e9add8edc05585dc1c5fd63b626c`.
The ordered builder of #3501 still paid for absolute strips and an
index permutation. This builder changes the MTF handoff too.

**Matched cell.** Wikidata ×1 from bench-data `a0692452`, SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
First 117 of 233 Open blocks for calibration, last 116 for prediction.
Rust 1.90.0 locally, Xeon Platinum 8573C, CPU 2. Compare release default
and the same with `-C llvm-args=-x86-branches-within-32B-boundaries`.
The i9 needs its own comparison with the pinned repository compiler.

**Online price.** No offline work or discovery pass. The MTF producer
checks the primary and admission. It leaves each strip's within-byte
thin count in place. During domain construction it scatters a retained
rank and a checked node ID per strip. Image gaps come from adjacent
samples. Two ranges form the top order. The bottom list starts with the
domain terminals and its builder sets both neighbours at each step.
The [census](../../../research/composition-probes/rank-gap-streams/results/counts.tsv)
counts 755,021 scatter operations and 1,047,953 gap nodes after seven
primary corrections.

| Release build | Control bundle ms | Rank bundle ms | Control worker ms | Rank worker ms | Paired ratio |
|---|---:|---:|---:|---:|---:|
| default | 14.61 [11.06, 21.36] | 7.19 [5.12, 9.36] | 380.54 | 362.08 | 0.9293 |
| jcc32 | 16.41 [14.60, 21.92] | 7.74 [5.13, 11.92] | 381.66 | 362.94 | 0.9405 |

Bundle columns are medians of 11 totals [min, max] for 117 training
blocks, including finalisation, validation, index creation, tape setup
and the arena. The planner used the sum of component medians.
Worker columns are separate medians for all 431 blocks across 15
alternating pairs. Their measured times include the consumer through
the final CRC. No separately timed prebuilt consumer or inferred
subtraction across unmatched cells. Both builds won 11 pairs.
[Timing spread and residual](../../../docs/journal/2026-12-20-astra-codesign.md)
and [raw pairs](../../../research/composition-probes/rank-gap-streams/results/).

**Space.** Zero persistent bytes outside the decoder. For `r` raw strips,
`s` final strips and `k` live nodes excluding the sentinel, live variable
constructor payload is `12r + 28s + 16(k+1)` versus `20s + 16(k+1)` bytes.
Peaks are 407,256 versus 306,316 at block 268. Deferred consumer storage,
thin queues and reserved edge capacity stay common. The final strip vector
loses up to 63,168 live bytes. These are logical payloads, not VmHWM.

**Disposition.** Passed the local screen. Both lists match up to
renaming for every selected block, with 431 exact outputs and zero
retries. Held-out worker ratios 0.9500 and 0.9519. Pursue the full-file
prototype and physical transfer. No default or catalogue price changes.

### Pinned compiler replication

The first table above is historical Rust 1.90.0. The physical test
uses the [Rust 1.99.1 replication](../../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/).
Same hardware, pin, kernel, input and estimator. Forecast frozen at
`55b48ede5fa32f5be0ef3c8730ac4007559ab5cb`.

| Release build | Control bundle ms | Rank bundle ms | Control worker ms | Rank worker ms | Paired ratio |
|---|---:|---:|---:|---:|---:|
| default | 14.82 [11.93, 17.80] | 6.38 [4.95, 8.18] | 392.31 | 389.74 | 0.9818 |
| jcc32 | 14.94 [11.72, 19.54] | 7.42 [5.59, 10.38] | 398.25 | 373.32 | 0.9382 |

All 233 order pairs and 431 worker outputs match again. Default won
9/15 across all workers and 11/15 held out, jcc32 won 14/15 and 15/15.
The 116 held-out ratios were 0.9498 and 0.9220. Default all-worker
elapsed sums instead give 1.0249. See the notebook for the median
rounds and the limits of extrapolation.

### Two-letter scatter subproblem, insufficient whole-span gain

Same base, input, CPU and compiler as the pinned replication. Contract
and counts at `ce0dc4e5c`, [scatter and prices](../../../research/composition-probes/rank-gap-streams/intervals/)
at `16ddacb2e`. The comparison receives exact destination tickets and
successors for free. Discovery, remapping and ordinary wiring repair
are unpriced. Zero persistent bytes. Maximum live scatter payload is
1,006,464 bytes at block 41. Both widths validated on the 233 blocks.
Eleven pairs per build and form, medians over all groups, range and
transfer in the linked notebook and raw files. B1 exact vs padded local
ns/group was 12.11 vs 4.28 default, 11.55 vs 4.78 aligned. B2 was
12.16 vs 4.82, 11.74 vs 5.04. The 9.15% and 9.74% reductions of m
leave less than 1 ms even under the most favourable full estimate.
STOP both cuts. No full consumer measured or price-linked entry proposed.

### Physical constructor transfer, Rust 1.99.1

[Matched readback](../../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/i9.json)
on Wikidata ×4, 10-thread par_fused at #3780. Only the online
constructor and its producer changed. Whole-decoder median paired
wall ratios were 0.962879 and 0.955623 default and JCC32, CPU ratios
0.963592 and 0.963756. Default 98.614 → 94.494 ms, peak RSS
120,584 → 121,224 KiB. Independent B5 review and complete evidence
at [#3786](https://github.com/lmmx/mibz2/pull/3786) and the
[notebook](../../../docs/journal/2026-12-20-astra-codesign.md).
KEEP for integration study only. No amortisation or stored index.

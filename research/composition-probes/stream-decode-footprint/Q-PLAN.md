# Q, keep the permutation and retire the queues at the wire

31 December 2026, pre-implementation decision. Applies only to the
settling rank route in the released reader. Compare a disposable export
of 139e39d3 to that export with Q, no feature change. No pool arm.

## Obligation and alternative

The front issues 454,916,864 B into the low-rank queues over 232 blocks.
Only 52,736,784 B are live. At line-aligned bases those stores touch
54,489,472 B. This is 8.63 times the payload issued but only 1.033 times
the payload touched. The 10,686,656 one-rank runs are real, as are 8,962
split vector writes. Simply branching on one adds a data-dependent test
to 14.21 M events. A last-outcome-independent majority predictor would
miss 3.52 M times. Even removing a full store issue slot per singleton
at 4.90 GHz would save just 2.18 core-ms. A narrower store usually saves
no issue slot at all. Do not port that branch to either front.

After the last band has consumed its ranks, two continuations are possible.
The ordinary walk can use the full wired permutation and its immutable
dictionary. The settling walk restores its 96 planted anchors but then
spends part of that permutation to evacuate the code suffix. **That store
creates the need to keep the queues.** Instead retain the restored links
until spelling commits. The redundant rebuild obligation disappears and
the occupied chunks can hold the chase pages. All 232 rank blocks fit the
same conservative bound of 512 × (floor(m/256) + 98) inside their used
queue area. This is a measured convenience. Refuse the substitution before
any write if it fails. Other routes keep their original contract.

Keep the same heads, followers, widths, code order, 256-code pages, 32-code
quanta, lane dispatch and settlement routine. Spell one page at a time
using the existing checked slice entry. Check raw length, settlement limit,
counter carry and CRC. On decline use the intact plain walk even when
spelling already changed the output. Never re-read overwritten ranks.
Keep a positive retry test distinguishing an intact table from a rebuilt
one. No new unsafe and no change to any unsafe body. No added allocation
for pages. Bound expansion by the same 2n and 16-byte guard. Never read
slack as a live code. No changes to C4, decode_parallel, scanner, dispatch,
delivery or pool lifetime.

## Resource forecast

- Same 26,368,392 relevant visits, 105,473,568 B of links and 52,736,784 B
  each way through the page tape. Remove exactly 8,047,264 relocated
  codes and their subsequent dependence on the copied suffix. Save
  16,094,528 B read and as much written. Leave 95,749 copied codes on
  the one non-rank Open block. Save no ordinary rebuild on this input.
- Pay for 114,547 explicit page admissions and corresponding settlement
  boundaries, including the late part now read as pages. The stock crossing
  already coalesces that part. Pay for queue holes touched and for the
  output tail which loses its earlier page touches. Those holes, the
  high-water footprint and the repeated loads matter more than reserved
  capacity. The median selected objects already total 1,922,247 B,
  excluding scanner, consumer and stacks. Ten times the mean is 18.98 MiB,
  ten largest sum to 25.41 MiB. L2 is 256 KiB and L3 is 20 MiB.
- High-side sensitivity only. The late 30.52% of rank visits at the
  nine-worker spelling price of 41.71 core-ms represents 12.73 core-ms,
  or 1.27 ms at ten-way ideal service. Even a zero-price late path alone
  could barely clear the register. It cannot be free. Another way to
  stress the optimistic case is the 10.04 core-ms difference in
  chase plus spelling between seven and nine worker diagnostics. **Do
  not add these estimates.** Neither attributes the difference to copies.
  A 32 B/cycle local copy floor costs just 0.103 core-ms. Streaming all
  32.19 MB from/to DRAM at an assumed aggregate 35 GB/s would occupy
  0.92 ms of that interface. There is no evidence it all reaches DRAM.
- Point forecast for the i9 mechanism, not a measurement. Allow one
  core-ms of removed copy and control work and charge 0.5 core-ms for
  paging and checks. A positive two-stage 0.5 core-ms at ten-way service
  would be 0.042 ms with the cost map's 0.8359 factor. Leave same-stage
  effects unattenuated. The serial scanner can hide all of this. Predict
  no 8 GB/s result from Q. The question worth a single test is whether
  the interaction of traffic and the live range is much larger.
- VM point ratios Q/release, both D and J, before seeing any candidate
  timing. Wikidata ×1 CPU 1.00, wall 1.00, target band 0.97–1.04.
  Text CPU 1.00, wall 1.00. Retained page allocation delta 0. Forecast
  little change to useful chase loads, fewer dirty link lines during
  spelling, and some additional queue lines. Judge the paid whole stack
  even if one projection improves.

## Decision and reproducibility

1. Frozen inputs in results/inputs.tsv. Main Wikidata ×1 and text. Use
   ×4, distinct h06 and five further breadth cases as corroboration.
   Hold the released Cargo profile, pinned Rust, default features and D/J
   flags in REGISTER.md. Record the executable hashes, code sizes and
   hot-loop comparisons. Use clean source inventories and no LTO cache
   shared across arms. Validate before any timing. Require raw bytes
   against independent decompression and exact prefix and structured
   errors against stock on damage and source faults. Include release
   library tests and an explicit slow-continuation witness.
2. Local VM only. Fresh ab child mibz2 processes, unrestricted 10 as the
   API argument, and 4 on the two main inputs as a quota-sized check.
   For each layout use 32 matched rounds at 10 on ×1 and text, 16 rounds
   at 4 there, and 8 rounds at 10 elsewhere. One discarded warmup for
   every cell. Seed 4219, randomize each adjacent pair of AB/BA rounds
   as a unit and interleave cells. Keep all measured rows. Check output
   count, hash and termination every time. Report wall, last-byte, CPU
   and RSS. Use the geometric mean ratio, bootstrap whole balanced pairs
   of rounds 20,000 times for the 95% interval. Report medians too.
   No optional extension to chase significance.
3. REGISTER.md applies. For a positive paid decision require either API
   wall or whole-process CPU ratio ≤0.95 with its upper endpoint below 1
   on both D and J at 10, the same direction at 4 and no credible breadth
   regression or footprint expansion. Require corroborating decoded-work
   evidence before seeking physical review. Disagreement or severe VM
   noise is inconclusive and cannot promote. Mechanism projections alone
   cannot promote. A second proposal requires distinct priced work or a
   demonstrated recoverable cost. No knob search and no workstation slot.

## Future port if it survives

In 7cd5ba61 the front lends the output itself. Do not treat occupied queue
bytes as disjoint there. Use the initialized area strictly above n + 16
after wiring, split the borrow at that boundary for each page and clamp
settlement while unread pages exist. All 232 measured maximum reservations
fit even there (largest 513,024 B vs 524,288 B). Preserve keep-length
and re-enter on compact symbols on refusal. This has different physical
addresses. It needs its own exactness, replay and matched comparison on
the actual repaired pin. No result transfers by addition.

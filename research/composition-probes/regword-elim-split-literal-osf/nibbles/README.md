# A dictionary address that also ends a literal run

## 2026-12-16 · Recovery and registration, before new observations

This continues decoder-composition--regword-elim-split-literal-osf in #3482.
The published recovery pin is 2daca626b2a01f608f149b0702f7b6049d94fd76.
The earlier [measurements](../README.md) used an older tree and ×1 output.
The original library test was unfinished. Complete it and recheck the
safety and coverage of the transfer before deciding what to carry forward.
Preserve those measurements and their original scopes.

Use the actual 0.5.31 source at 36f630fede3cc69cb7c5995becd1f69a59a372b8
for all new VM comparisons. This is a research overlay only. The ideal-parts
model is stale. No workstation spending or production change here.

### Why another representation?

The existing census supplies a specific ceiling. Across 233 large blocks it
counts 21,672,913 literal commands out of 26,567,581 steps, in 2,475,557
runs. If each command is already one byte of output or the address of one
substitution, those 21.67M literal lookups could become about 2.48M copies
before cuts. Long words can still dominate bytes. #3200's OT_P12 cut tape
by a quarter but decoded 12-bit IDs back into *all* the original lookups
and lost 6% CPU. #3204 and PackedQuantumV4 copy literal runs, but construct
a mask and compact exceptions into a second variable-length sequence.
This new arm removes that compaction, variable framing, mask storage and
the dense ID decode together. The target includes acquiring the commands,
their evacuation and their final consumption. The existing stage assays
place traversal plus spelling around 28% of the worker clock. This is room
for an experiment, not a prediction from the old machine.

For every 16 codes below 4096, store the sixteen low bytes intact and
concatenate the high nibbles into one 64-bit integer in increasing order.
The low plane is output interrupted by substitutions. Each nonzero nibble
both **locates** and **addresses** a substitution. If h is nonzero, let
i = floor(ctz(h)/4). All positions before i, after the preceding
substitution, are complete literal bytes. At i the dictionary index is
256 times nibble i plus low byte i. Clear just nibble i, repeat, then
copy the literal suffix. Every cell consumes 24 bytes independently of
its contents. A last partial cell must clear all padded controls. The
same cells survive evacuation unchanged. Do not create extra live
per-block storage beyond stock plus bounded local scratch.

### Frozen gates and bounds

* First check an executable oracle over the exact shipped tours of the
  first two pinned Wikidata windows. Reconstruct every code and every
  byte of every admitted tour from the planes, charge physical page
  rounding and count the copies after 16-position cuts. Require coverage
  of at least 90% of Open steps, zero discrepancies, at least 20% fewer
  tape bytes and at most 45% as many logical copy commands as stock
  steps. A miss stops this encoding. Passing funds an actual constructor.
* Compare shipped OSF, #3482 PackedQuantumV4 and the new safe-Rust path
  with the same production planner. Include #3567's B3 spelling where
  compatible. The original PackedQuantum controls are research-only
  and subject to audit. If unsafe or unavailable, substitute a safe
  executable control and disclose the boundary. Check actual direct
  placement by count, tour admissions and fallbacks separately. Run the
  ordinary unforced API as well as matching the direct-placement branch
  by replacing only its hardware admission on this VM. No fake i9 claim.
  The primary forced execution asks for ten threads, as in #3528.
* Require byte identity against libbzip2 on valid inputs and exact
  result/error agreement with stock on truncation, bit and CRC damage,
  short cycles, empty and mixed streams, RLE1, dense and arbitrary data.
  Stop and repair any correctness failure before timing. No new unsafe.
  Keep phase-one refusal restartable and all post-evacuation results
  clamped and repeated like stock. Test boundaries and the library.
* Development on the first two windows only, resident compressed
  input, 1 worker direct kernel diagnosis plus full output, up to
  10 balanced rounds per variant. Up to two further *different*
  mechanisms for an observed acquisition or consumption bottleneck.
  Do not tune against the final corpus. Examine stage times separately
  from untimed route witnesses and uninstrumented elapsed comparisons.
  Rank viable candidates by combined paid traversal and spelling cost.
* Freeze final arms before one complete held-out screen, including the
  full canonical Wikidata ×4 API cell (partly overlapping development,
  838,800,784 output bytes) and the disjoint remaining windows. Each
  process starts fresh. Charge acquisition, allocation, fallback, CRC,
  ordering, all bytes and assembly to API return. Report the distinct
  consumed wall, CPU, faults, output capacity and peak RSS costs.
  Separate full optimization builds on 1.99.1, paired randomized or
  reversed rounds, at least eight and at most twelve per scored cell.
  Use paired geometric mean ratios with two-sided descriptive 95%
  Student intervals on log differences. No trimming. Keep failed rows.
  Treat VM results as exploratory only. A qualification candidate needs
  correct output, at least 5% lower primary API time versus stock with
  upper endpoint below parity, point improvement versus the strongest
  comparator, no more than 3% peak RSS increase and no detected material
  guard loss. An unresolved result can justify a distinct follow-up
  only with clear physical evidence. Retain results either way.
* Finite cap from recovery, through 15:44 UTC including validation, up
  to 900 child decode invocations and 1,200 timed child CPU seconds.
  Reserve departure before the lease and earlier than the finite
  15:55:41 custody deadline. No queue action. Keep the original frozen
  results unchanged. Tool, build and untimed check failures are recorded
  separately. If a binding gate remains, preserve the exact continuation.

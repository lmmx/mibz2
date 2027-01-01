# What reaches the wall after C4?

1 January 2027. Opened at 10:28:03 UTC. Check at 11:28:03 and finish by
11:58:03 absent a concrete route to a substantial gain. One VM, no
physical request, change to streaming, new unsafe, release edit or queue.
The decoder-composition investigation owns this directory only. Freeze
this plan before collecting new decode timings. Existing release
calibration and the earlier packet counts inform the question.

## Contract and prior

* Export the common published Rust and Python 0.5.42 commit
  `139e39d32f452fc86df4fcc0b93f2b9b2301da32`. Default release under
  Rust 1.99.1, locked dependencies. D uses empty RUSTFLAGS. J uses
  `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.
  Save disassembly checks and binary identities. Keep traces separate.
* Target the 838,800,784-byte fresh return of decode_parallel, Wikidata ×4.
  8.10 GB/s gives 103.56 ms, 10 GB/s gives 83.88 ms. The independent
  0.5.42 i9 calibration gives 103.973 ms and 1,002.01 core ms. Use its
  **whole** mode for prices. Report 10-way work/10 and apply 0.8359
  to gross positive composed savings, with unit conversion as sensitivity.
  At 10 workers the latter model needs 240.4 gross core ms for the
  calibrated gap. Do not carry over the old streaming decoder's floor.
* On this four-CPU-quota VM real dispatch would miss C4. Use the shipped
  decode_direct_within with unlimited reserve and limit for the C4
  comparison (attempt_within, same geometry at successful reservation).
  Cross-check public decode_parallel under the repository's synthetic
  shared-machine selector. W4 is primary, W10 oversubscribed is diagnostic.
  Each process reads compressed data, times one call with a fresh Vec
  through validation, joins and shrink, then checks output. No saved
  dictionary, plan, repeated-block shortcut or reused destination.
* Inputs use the pins of the stopped ordinary Read study, commit
  `1812689a95111c8b0d23be76f0966479d05539f1` (#4232). Retain the
  disjoint h06 guard, ×1 and text, records, random, runs, pattern and
  onebyte. Check compressed and decoded SHA-256 against that record.
  Treat the four copies as repeats in one job. No independent-sample
  claim for repeated blocks. No tuning on the guards.

## Diagnostic design

1. Separate joint Huffman/MTF and rank front, induction, wiring, dictionary
   run edits, chase, spelling, CRC, non-rank routes and scheduling. Record
   thread and wall clocks by block in a trace-only export. Report the
   distribution, length frontier, direct and deferred share, blocking
   and end imbalance. Account for candidate search, startup and tail.
   Price output pages separately from user work using the archived
   kernel/user split and a matched control that first touches the exact
   destination prefix, including its full charge as well as the artificial
   subtraction. That subtraction is an oracle. Count page faults and RSS.
2. Test conversion in a single diagnostic binary. Add exactly one
   additional traversal of the same real links into the same tape
   before the required traversal, which restores the links. Retain
   the second traversal's result. Measure the reversal, from two paid
   visits back to one, against the difference in worker service and
   schedule. This is a finite perturbation, not a faster decoder. Compare
   the calibrated saved work with the same removal on a per-block
   event replay that permits independent finishes but orders lengths.
   Include a 2 × 2 design crossing the extra traversal with first touch.
   Use exact hashes and reject any valid-input fallback. Require at least
   8 complete interleaved rounds for a comparison. Target 12 per layout
   on ×4 W4 and 8 on W10. Report geometric paired ratios, differences,
   95% paired bootstrap intervals (seed 542), CPU, faults and RSS.
   A gain in both layouts with the upper ratio below 1 and at least
   half of the extra measured core work divided by W reaching the wall
   indicates exposure. Otherwise report uncertainty or masking.
3. Reprice the earlier bounded two-sweep packet gift by block, allowing
   no saving on destination provisioning, run edits or CRC. Hold LONG
   work fixed at the earlier visit price scaled by clock. Show optimistic
   sensitivities, construction allowance and cycles per source. Check
   whether the schedule passes such savings, independently of cost to
   obtain them. Do not rebuild the constructor. Estimate the reductions
   other levers would have to deliver and compare with prior paid tests.
   Report what is measured, conditional, or unidentified.

## Decision

Limit diagnostics to 24 rounds per main cell, at most 12 per additional
cell and two traces per guard and layout outside a paired series. Include
8 or more stock W4 calls per layout on all guards, W10 main and ×1,
and exact comparisons at 1, 2, 4 and 10. Include mutated, truncated,
bad CRC, concatenated, false marker and growth/refusal cases. Record
kind, block and bit or exact success. Keep earlier STOPs.

A paid experiment must first have a general mechanism with a quantified
net route to at least 5% wall and a plausible contribution to the 19%
gap, including storage, selection, construction, fallback, all writes
and synchronization. Freeze its specific prediction before code. At
most one such mechanism with one distinct correction to a diagnosed
cost. No added unsafe, data recognition or precomputation across calls.
For handoff require fresh W4 ×4 geometric wall ratio ≤0.95 and upper
95% bound <1 in **each** layout over 20 balanced pairs, no W10 or h06
point reversal, no >3% guard loss over 12 pairs, no >5% median RSS
growth, exact bytes/errors, proven finite scratch and review. No physical
qualification on VM results. If no mechanism earns implementation or
the paid test fails, leave an explicit scoped STOP with raw evidence.

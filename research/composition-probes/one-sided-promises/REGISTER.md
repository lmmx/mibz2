# First touch of an Open endpoint

Investigation `decoder-composition--one-sided-promises`, crossing
constructor golf. 24 December 2026. Pin
`3930efbd0a4510b46a3a2f3afe5f8cee68fbe504`. Up to 160 minutes from
acquisition at 10:54:49 UTC for experiments. Later integration and
verification allowed. No new unsafe, production edits, release
changes, workstation work or CI timing.

## What changes

The decoder needs the bytes in marked order, verified after RLE1,
including lengths, resources, both CRCs and the same failures. For
the same strip selection and order, it suffices to supply the exact
ordered weighted bands, words, terminal addresses and edit metadata.
Each surviving band need not have a bidirectional history in two
orders. This study changes the **active** representation.

[Cells](../../../src/cells.rs) recycles the losing endpoint as a
promised slot. It writes two slots at each cut. The [event sweep](../../../docs/journal/2026-11-18-cells-endpoint-sweep.md)
uses coordinates to handle arrivals with a separate structure for
their order. [Terminal ranks B](../../permutation-product-probes/schur-strip-complement/COORDINATES.md)
keep ordinary doubly linked active lists, and [paired gaps](../paired-gap-endpoint/)
maintain an order matching and repair it at ties. Their verdicts stand.
The active elimination schedule and word studies keep their own claims.
Do not change the schedule, selected rows, join semantics or threshold.

Instead keep **one** arriving record. It contains both predecessor
addresses, the opposite slot, the opposite end, width and flat word.
The larger remaining end determines which occurrence is touched first.
Write the product there only. Every time a record would be needed at
the smaller end, the other side must already have displaced it or it
is the same closure. Retain the winner's promise *in registers*.
The winning remainder gets the losing front's now free slot.
Use both predecessor addresses from the arriving records to find
the next events without any queue ordered by coordinates.

Active positions are above 2m, A terminals live in (m,2m] and B
terminals in (0,m]. This artificial ordering forces every final
output to A, with the actual destination supplied by subtracting its
width from the B terminal end. B terminals need neither slots nor a
pass to assign ranks. Give A terminals a direct forward link by
splitting at the other end of the slot pair, so sealing needs just the
original pass. A simpler backward terminal chain needs an explicit
restoration pass. Charge that difference. Test diagonals, equal
widths, immediate reuse, surviving literals and disconnected cycles.

## Frozen gate

* Derive an additive cost identity and prove the single-owner local
  law. Compare the new recurrence and exact final program to an
  independent small reference, the production constructor and the
  previous exact strip/word counts. Include all real enabled WD
  blocks and non-Open controls. Use the canonical x1 SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
  Train and held remain first 117 and last 116 enabled blocks.
  There is no table fitted to either.
* The common [0.5.35 model](../cell-return-trace/cost.py) assigns
  39.276 / 130.664 / 43.063 core-ms per x4 to construction,
  elimination and seal on 10T direct. Saving 3% requires 50.630.
  Even at zero cost the reach is only 213.004 against 723.390 for
  10 GB/s. The paper gate is **≤0.762307×** including the whole
  construction through seal. Report ±20% attribution sensitivity,
  a whole-block bootstrap conditional on the VM, and never apply
  savings outside this route. No credit for unchanged wire, emitted
  visits, output pages, edits, CRC, front, memory or fallbacks.
* Test safe Rust in a disposable export against actual Narrow
  BM8 including the sorted header read, rank metadata, exact flat
  words, order restoration when used, dictionary, bucket boundaries
  and edit metadata. Keep the original width and tape refusals.
  Require the full result to match before timing, with no omitted
  failed blocks. Reuse the size of the production scratch arena.
  Compare aligned input and identical handoff. Do not price a
  hypothetical free conversion.
* Start with the forward terminal version, one full-record store
  per ordinary meeting and no restoration pass. A second predeclared
  tradeoff is permitted only to test a **different** order cost. It
  may move one terminal-orientation decision per strict B winner
  into one backward pass per final band and a second sequential
  stream. If this cannot account even optimistically for a deficit,
  do not time it. No code-layout search. Guard exactness before
  each cell. Preserve any failing counterexample.
* Default and JCC32 Skylake, Rust 1.99.1. Inspect disassembly, warm
  then 12 balanced paired observations per block per build, CPU 2.
  Record all pairs, evaluate the ratio of sums of per-block medians.
  Run each valid cell once. Both held cells must pass the central
  3% screen before adapting a consumer. Require no material reversal
  on the full population. A survivor needs a new pre-timing extension
  with physical predictions and guardrails, charged complete direct
  and public calls including resources, refusals, malformed input
  and final output. All ordinary physical and review gates continue
  to apply. A failure stops the scoped representation.

## Pre-timing code-generation check

The first valid build 9bc4302a1 matched every band, command, edit
record and public byte in both controls. No timing data were taken.
Disassembly showed that `copy_from_slice` in the safe short BM8
counterpart lowered to **two calls** to `copy_from_slice_impl` plus
stack traffic per nonempty short join in the candidate alone.
Use direct fixed-array assignment at those same offsets before any
timing. Check both binaries have the 32-byte moves and no such
call in the hot loop. Preserve all bounds and both original operands.
This is a matched primitive requirement, without a new layout or
change to the induction or gate.

## Before the first valid clock

Use the following deliberately generous ceiling for the backward
alternative. Its orientation change concerns only strict B winners
(632,144 / 2,668,970 meetings on x1). For the observed forward ratio
r and their fraction p in each panel, first offer to delete those
meetings in full at the common average step price scaled by r, with
no charge for reversal. Also offer to delete **p of the entire new
constructor**, including setup, mixed steps, word puts and seal.
If even `r (1−p)` exceeds the optimistic +20% ceiling, stop both.
The ceiling describes a fixed proportional charge. It cannot exclude
a disproportionately costly branch or a different representation.
Keep the original registered criterion on the actual candidate.
The fixed-array assignment is still subject to bounds checks and a
temporary stack transfer. Charge them as compiled.

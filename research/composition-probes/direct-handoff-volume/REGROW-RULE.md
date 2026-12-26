# Does a small job make a later Program pay again?

26 December. In the first two ×1 controls of the
[whole-call observation](CONSUMER-RULE.md) the edge for
`Program::record` outside the chase accounted for about 51 million
simulated writes. JCC32 showed a call edge traversed 208 times,
though only four traversals reached one visible allocator path.
The first few storage records interleave long Programs and very
short literal blocks on ×1. I have not read held whole-call costs
or summed block-level growth. Searches through `a60552acc` include
`scratch.resize`, `Program::record`, `scratch.reserve_exact`,
`zeroing the tape`, `PAGE_CODES`, `zero fill`, `pre.resize` and
`scratch zero`. The stopped allocation strategies, caller output,
other sessions' spelling work and word layout are out of scope.

## Prediction from recorded lengths

Keep using the **same** profiler files and independent single-buffer
[storage census](VOLUME.md). Validate census digests on default and
JCC32, control and S. In a one-worker, one-epoch direct queue, the
front always takes a ready finish before the next plan, so only one
Buffer is in play. Behind it is `pre: Vec<u8>`. A non-Program sets
its length to the witnessed `pre`. A successful Program needs

    b = (floor(tape / 2 / 256) + 96 + 2) × 512 bytes

from `out_tail_tour/program.rs`. It fills only the extension
`max(b − old_len, 0)` and keeps `max(b, old_len)`. Do not confuse
the number of pages actually linked with the maximum reserved.
Check this recurrence against the original records for every
covered block. Track predecessor route, transitions with a full
extension at most 4 KiB short of b after a short job, bytes, and
how much the largest single Program would need in isolation.
Keep initial growth separate. Split extensions by currently
available capacity where measured, leave it unknown otherwise.

Forecasts before summation

* ×1 should yield exactly 208 extensions and 49–52 MB of zero
  filling. At least 85% of these bytes should immediately follow
  a non-Program of at most 4 KiB. ×4 should pay within 1% of four
  times that single-worker amount.
* Held 256 should pay less per Program despite larger individual
  tapes. Expect 16–34 MB total, 45–100 extensions, at least half
  of bytes directly after a non-Program of at most 4 KiB.
* Both arm/layout pairs should agree by block on the extension
  counts and sizes at the same file. Include the full distinct
  prefix and small guards for storage results.
* Locate the grow-call target from disassembly and source and its
  corresponding inclusive edge in each outer profile. Predict a
  fill call per extension, exactly. The conjecture for the large
  count is a repeat-string implementation charged once per byte.
  Test on both files, without fitting a conversion. Expect simulated
  writes on that edge within 5% of filled bytes on both. Report
  misses, including if a runtime implementation uses vector stores.
  No claim about retired instructions or time on the i9.

## Scope

Do not scale this one-buffer total to the physical pool. Multiple
outstanding tasks can change every reuse edge. Work out the
actual order in a separate follow-up if the mechanism survives.
A counterfactual keeping a separate high-water length for Programs
bounds how much of the zero fill could disappear on these paths.
It costs live storage, can move the tape within its buffer and
can change future write misses. No production change, speed claim,
timing or additional implementation in this check.

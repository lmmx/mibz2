# One follow-up after the queue replay

Frozen before writing or building the second decoder, and before any
matched wall timing. This closes the two-proposal budget. Keep Q's
decision and all of its timings independent. No other variant and no
composition with the pool under this plan.

## Evidence for changing where the table lives

The paired cache demand model exposed a countereffect. On the ten
preselected blocks, Q replaces 23,338 copy operations and the associated
metadata with ordinary page reads. Warm shared model fills go from
102,334 to 127,814 and dirty evictions from 102,265 to 127,756. Spelling
alone accounts for 24,291 additional fills. Writing the code pages into
gaps in a formerly sparse queue now leaves the output tail cold. This is
a reason to test a different live-range assignment. Tuning page sizes
would leave the overlap intact.

**Overlay** puts the wired links in the destination before its first
observable byte and the pages in the former induction arena. From the
successful wire to the last link load the two stores are disjoint.
After the last link load, output can overwrite the entire permutation.
On failure the unmodified queues, band cursors, labels and bands can
wire it again. Repeating induction or re-reading symbols is unnecessary.
A failed chase (before spelling starts) can just copy the restored table
back. Unlike Q this does not spend any queue data.

## Price and predictions

- Use the maximum page bound of Q and the very same tape, spell and
  settlement obligations. Need 4m ≤ n + 16 and maximum page bytes ≤
  min(4m, n), ordinary narrow links and an aligned destination. Check
  capacities and eligibility explicitly, with the release continuation
  on refusal and a single call of take. On this Wikidata ×1 release
  census 230/232 rank blocks fit by size. Blocks 41 and 56 are larger.
  Expected 25,906,758 overlaid links, 7,788,330 eliminated suffix copies
  in codes, 354,683 evacuated codes remaining including the non-rank block.
  No expected queue, chase or CRC work reduction. The distinct h06 is
  denser and should use this route less.
- The 230 permutations occupy 103,627,032 bytes in aggregate. Replacing
  them with at most the larger of the header/arena requirement and the
  page reservation in each block removes about 39 MB of nominal extent
  across the call. Reused capacity need not fall. No new per-worker or
  per-input allocation. The ordinary table and the new scratch requirement
  are bounded by the old per-block requirement. Do not count fewer
  allocations as a saving. Allow for earlier acquisition of the output
  and its different cache residency.
- The independently checked wire replay moves only the table and pages.
  Warm shared fills project to 62,174, dirty evictions 62,062. Equal
  partition projects 70,582 and 70,100 vs stock 106,832 and 106,580.
  The shared sensitivity is 80,363 fewer transfers × 64 B per ten blocks.
  At 23 such groups and 35 GB/s that is **3.38 ms** of interface demand
  if the entire delta were real, serialized and exposed. This clears the
  optimistic threshold. Cold fill plus writeback reduction is much less
  (40,325 lines per group). The model excludes other owners and rotating
  destinations. Much of the reduction is write allocation. Only 411
  demand load misses disappear at L3 in the warm projection. No claim
  of an equivalent time saving.
- Critical path forecast. The 12-chain dependency count stays fixed.
  Price at most a tenth of the warm interface reduction as a point
  exposure, plus 0.5 core-ms for Q's paging trade and minus 0.5 core-ms
  for the extra checks and changed acquisition. At ten-way service with
  the two-stage correction that suggests about 0.28 ms if worker-bound,
  near zero at a serial scanner bound. Model risk is asymmetric because
  wiring may acquire lines recently held by the consumer.
- VM predictions for both layouts against stock, Wikidata ×1 CPU 0.99,
  wall 1.00, RSS 0.99, text CPU and wall 1.00, h06 CPU 1.00. The VM's
  2 MiB private L2 makes cache transfer uncertain. The evidence worth
  paying for here is the cold/warm distinction and possible interaction
  at ten workers. The 5% gate stands even if the projected line savings
  are large.

## Checks and disposition

Use the same independent control, executable flags, eligibility, inputs,
rounds, error checks, paired intervals and stop rule as Q-PLAN.md. Form
fresh pairs of the release and Overlay. Keep the original release tests
unchanged. Do not edit an unsafe body. In the disposable export only,
make the already locked bytemuck 1.25.2 a direct dependency for its safe
checked slice cast. Verify the only lock change is that edge. Reject bad
alignment. Any adoption would need review of that dependency or a
separate equally safe implementation. No feature or dependency change
to the product. No C4 changes. Check generated code and report differences.

For the separate output-overlaid front in #4199, the table would have
to start at the used chunk boundary once FlatSlice is dead. Never write
it over still-live ranks. That different geometry, 227 of 232 by size
on these queue counts, requires new measurement with the repaired pin.
The later decision remains separate from this independent VM test.

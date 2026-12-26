# Tape scratch through the real pool

26 December. The [length recurrence](volume/regrow.txt) predicts
203,395,668 Program initialization bytes with one carrier on ×4.
The 10-worker amount remains unknown. No multi-worker sample or
replay used to set this forecast. Reuse the [earlier searches](REGROW-RULE.md)
and [existing control and S](S-HARNESS.md). No intervention. No
change to the pool policy, data buffers, allocation or queue window.
No elapsed clocks. Observe the actual order in these instrumented
decodes. A VM running ten threads can show that an order is possible
without saying how common it is on the i9.

## Freeze

One call per case. Default and JCC32, control and S. Direct 1 and 8,
public 10 and 20 on the same ten-core topology fixture as the
[clock checks](CLOCK-GRID.md). ×1, ×4 and held 256 at all widths.
Also the long distinct prefix at ten. Print the ordered jobs **after**
the epoch joins, never while processing a job. Use queue-locked event
ordinals only. Check the completed bytes and the original per-block
lengths, CRCs, routes, tape and requested page counts. For every
Program record its incoming and outgoing length and allocation
capacity. Reconstruct every exchange from a stack of returned
buffers. Verify identity by continuity of lengths and capacities,
order, and all four events per block. A rejected Program, a retry
of the same plan, changed output, refusal or unresolved mismatch
makes that cell unusable. Keep one-worker predictions as checks.
Sequence order can reflect the measurement overhead.

Distinguish a first extension, growth beyond the previous allocation,
and extension within capacity. Count initialization bytes after a
≤4 KiB non-Program separately. Calculate an **arithmetic alternative**
that retains the high-water length of each buffer's Program scratch
across non-Programs with order fixed. Count all initial growth against
it and charge storage separately. No implementation, uninitialized
data or timing.

## Predictions and decision

1. Single worker, both inputs with prior counts and ×4. Require exact
   equality to the length calculation on every job. Expect ≥85% of
   ×4 filled bytes to fit existing allocation. Capacity fills within
   the largest ever request can still require a reallocation if the
   backing vector changed.
2. ×4, 8, 10 and 20. Predict 50–175 MB of initialization per call,
   below the one-buffer cost. Expect >65% after short jobs, >60% of
   bytes fitting the allocation. At least 75% of fill could disappear
   under the separate high-water arithmetic, requiring <20 MB total
   Program high-water storage on that order. Report the remaining
   non-Program stock. Expect at least one block moving to a different
   worker for finish and one carrier reassigned to a different worker
   on every call. Report counts, payload and ordinary tiny-block effects.
3. Held 256, multi-worker. Predict less initialized per Program than
   on ×4 at the matching width and layout. Distinct, ten workers.
   Predict <120,000 bytes per Program. Its different structure is a
   transfer check.
4. Put retained fill on the ledger as a candidate for **paper** work
   if every ten-request ×4 case has ≥25 MB potentially avoidable on
   the fixed order, all accounting paths agree, and there is no
   repeated output computation. Otherwise record the obstruction.
   No fourth implementation. Include the cost of keeping another
   buffer and the risk of changing locality. No i9 speed extrapolation.

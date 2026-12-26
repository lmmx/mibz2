# Does any width penalty survive the clock ticks?

26 December. Follow-up on [the older pool](POOL.md). The first
calculation at `3cadb4662` already shows 8→10 increases in user CPU
of 25.83–34.17 worker-ms on ×4. This exceeds twice the allowance
of one tick plus one ms. System CPU and the combined result are
less clear. This fact about the means is already known. Recheck
it without rounding to displayed values. The default ×4 reader
mean at four was double rounded in the first text, 252.124750 is
252.12 to two decimals. No computation or decision uses that display.

1. For each contrast, give user and system independently one tick
   (10 ms) per difference of readings, plus the full allowance of
   1 ms (sensitivity 5 ms) on **each call**, producing 22 (30)
   worker-ms uncertainty on the contrast. No capacity cut or
   statistical averaging of the allowances. No adding the separate
   extremes to infer a total. Carry over every row and width and the
   original mask, path, code and process caveats. Report the threshold
   for differential biases that would remove a positive user result.
2. New influence checks on ×4. Retain all rows in the result. Ask
   separately what the lowest contrast would be after omitting any
   **one** row in either group (24 choices), omitting one on each side
   (144), and comparing all four pairs of first and last halves (six
   rows per half). Use all combinations of individual observations
   too. These are sensitivity cases with shared readings. Digit order
   is the recorded execution order. It cannot distinguish a placement
   effect from a host change between groups.
3. Predict the 4→10 user minimum stays positive after 22 ms of
   allowance in every deletion and half comparison. At 8→10 expect
   all four to survive the single deletion but at least one arm to
   lose the sign under either the double deletion or half comparison.
   Predict over a quarter of the individual 8→10 contrasts beat
   22 ms in each arm. Expect no sign for the change in system CPU at
   that width in the full means. Preserve failures, including ones
   where a predicted failure does not occur.
4. The ×4 fault increments look similar per extra worker for 4→8
   and 8→10, about 950–990. Use the unpinned endpoints at four and
   ten to predict eight by linear interpolation. Expect <1% absolute
   relative error at eight on ×4, and <5% on ×1. At 8→10 expect
   the smallest individual increment on ×4 to exceed 1,400 faults
   on each arm. Report misses. Faults need not be different pages.
   No attribution to specific allocations or additional CPU charge.

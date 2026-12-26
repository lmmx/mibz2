# Does the reader just pay a miss earlier?

26 December. Frozen after the [wiring-only check](CACHE.md) and
before collecting outside it. There S incurred 70,513–70,908 extra
lower-level data misses on ×1 at 256 KiB. The next call searches
the edited length and follows links into the Program. Some of the
endpoint and band traffic could be paid anyway. Subsequent changes
in code or data placement could also cost more than the thing
being measured. Searches through `a60552acc` included `displacement`,
`warm links`, `post-wire`, `handoff_wire`, `wiring cache`, `working set`,
`interval RLE` and `cache pressure`. The earlier post-wire contraction
work changed the graph. This is an observation of the existing S
pair and its consumers. No fourth intervention and no new timing.

## Measurement

Use the same four profiler executables and inputs, counted once
each on the two declared cache models, this time covering the
**entire forced direct call** with one worker. Set the outer
`--toggle-collect` to `*decode_direct_within`. Read the unmodified
global summary and inclusive call edges as in [the lane test](MASK-RULE.md).
This is a new scope. Neither use it as a replacement measurement
of the earlier bracket nor let it supersede that check.

* Require the same geometry, input and executable digests, full output
  bytes, no fallback of the direct call, one outer call matching
  all its global events and the same independently counted lane
  exchange on the writer. Report other discrepancies. Reject any
  unaccounted differences. Line statistics cannot be used as costs.
* Test against the earlier inner edge. Require identical calls, Ir,
  executed branches, data reads and writes for `handoff_wire`, and
  the same routes. Report all differences, including predictions
  and simulated misses that can depend on placement. Do not credit
  a cache contrast whose inner delta in lower data misses moves by
  more than max(2,000 events, 5% of its absolute previous delta).
* Check that dictionary capture, tape recording and Program emission
  each occur once per Program in both arms and that the ranks caller's
  capture edge accounts for all reached blocks. Count `capture`
  minus `record` as the length, edits and bookkeeping category.
  The final chase is included in `record`. Separate its inclusive
  edge from the rest if nested costs close. Keep the ordinary
  full blocks. Give them no ownership in the ranks handoff. Count
  `emit` separately. Use disjoint regions in a partition, including
  any unclassified remainder explicitly. Require nonnegative
  counts, including in residuals, and an exact sum by event.

## Decision and forecast

For both layouts and files on the **256 KiB** model each, define
W as S minus control in lower data misses in the *inner* edge,
C the same delta for all `capture` calls, and E for Program `emit`.
The primary statistic is (W+C)/W on the same execution pair.
A result ≤0.5 means a material offset, ≥1.5 means a material
reinforcement, in between means neither. If W ≤0 the ratio is
unresolved. Report each separately. Predict each of these eight
conditions per comparison.

1. W positive and within the repeatability gate.
2. Capture saves some misses, 0.65–0.98 for (W+C)/W.
3. Its non-record portion saves at least twice as many as the
   absolute change in `record`.
4. C+W+E stays positive with |E| < 0.10 W.
5. Whole-call lower data misses change by less than 1% of control.
6. Fewer instructions across the whole call, by at least 0.20%.
7. At least 95% of the absolute wiring instruction saving survives
   in the whole call. Use change in count, no credit for branches.
8. Whole-call change in lower data misses differs from W+C+E by
   <0.35 W in absolute value.

At **2 MiB** expect an absolute change for each of `capture` and
`emit` below 5,000 lower data miss events, and a whole-call
difference below 0.2%. This model had no stable positive W.
No ratios to W. Report either way. Show negative as well as
positive outcomes and any invalid pairs. On ×1 repeat the nominal
break-even calculation for W+C and the whole-call change, with
and without extra dirty replacements. No additive stage credit
and no revision of the physical test based on these results.

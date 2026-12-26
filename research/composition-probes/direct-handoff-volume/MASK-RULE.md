# Why do two Callgrind counters disagree?

26 December. The strict [cache check](CACHE-RULE.md) is already
blocked. It stays as written at `46eb57c69`. First four ×1 records
at 256 KiB. No repeat. The default control matched. Both S files have

    line totals Ir − global summary Ir = 2,865,004
    global summary Dw − line totals Dw = 2,865,004

The same transfer occurs from write to instruction miss counters
at each cache level and for dirty replacements. The textual log
matches the line totals. The summary matches the inclusive boundary
and the original instruction count. One JCC32 control has one extra
**predicted-wrong** branch relative to the original branch simulator.
Retain this difference. The held and larger model collections
were already in progress. No data from those files used here.
Searches through `a60552acc` include `guarded stores`,
`Callgrind summary`, `event group` and `VPMASKMOVD`.

## Independent mechanism test

The S plain writer in these binaries uses masked dword stores.
Debian's corresponding Valgrind 1:3.24.0-3 source uses a guarded
store per active lane. In `callgrind/main.c` compare `flushEvents`
and `addEvent_D_guarded`. The first registers ordinary writes in
the instruction's event set. The second goes straight to the
guarded helper after flushing. The writer updates both an
instruction-specific field and the cumulative state's write group
(`sim.c`). Summary and inclusive call costs use that full state.
Line totals use instruction events.

Reconstruct the count of active lanes **independently**, without
modifying the AVX2 writer. Stage an observer in the old S correctness
fixture on both layouts. Use the real safe queue reader with another
output and a safe callback, in order, before the queues disappear.
Provide enough edge storage to match the actual fast conditions,
including retained excess capacity. Rebuild all narrow edges and
match every one against the decoder. Keep the original link, metadata,
boundary, output and CRC checks, and compare every original block
record per layout. Count lane writes under the same three masked
sites. Test the partition of fast cases at boundaries. No unsafe
additions or edits. The ×1 witness should have exactly 2,865,004
active masked stores counted by lane in each layout. At held 256
predict 2–5 million and an exact match to the previously unseen
discrepancy there. Predict one count per file, independent of
the two models and layouts. No decoder or performance intervention.

## Reading the observations if independently identified

Keep the original strict failure visible. Allow only a separate,
explicitly conditional calculation from the **unmodified** global
summary and its incoming edges. No correction of line totals, new
collection, or reclassification of an original failed condition.

* Recheck the installed source's two paths and the three mask sites.
  Require each summary to equal its incoming edge for all 16 fields
  and every active/inactive check to pass at the global boundary.
  Require the ordinary controls to have no discrepancy. For S require
  the exact masked count in Ir/Dw and zero sum of every paired
  instruction and write discrepancy. Check all four pairs, including
  dirty replacements, with invariant data read and branch fields.
  Locate which writer contributes the discrepancy. All three
  classes of write miss discrepancy must be nonnegative and nested.
* The dynamic instruction, conditional and indirect branch
  **execution** counts must match the original exactly. Require
  each difference in predicted-miss fields to be within ten and
  report all differences. They enter no cache arithmetic. Keep the
  original exact match as the first verdict.
* If any check fails, leave the affected pair unresolved. If all
  pass, use only the independent global path for the conditional
  test at the **original** thresholds and prices. Exclude any
  specific source-line attributions. Preserve records, including
  the first mismatch. Direct verification of bytes is required
  in either case. No measurement of hardware latency follows.

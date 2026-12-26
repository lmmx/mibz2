# How large can the release's actual CPU hole be?

26 December 2026. Retrospective check, after [the proxy](LEDGER.md)
was known. Precommitted before reading the **values** of the parent
spawn and exit timestamps. The ×4 release archive has both timestamps
on every row. The separate pinned scaling run lacks them. Searches of
`t_spawn_unix_ns`, `t_exit_unix_ns`, `sampler_s`, “outside the call”,
“unoccupied capacity” and “non-API” through `1e842bc17d6d` included prior
clock comparisons. This is a capacity calculation on existing evidence.

## Prediction and rule

Use the original receipt checks and all 12 rounds for 0.5.38 at
10 and 20 requested on ×1 and ×4. Both use the same child source.
Require an otherwise single-threaded child outside the decoder except
for its sampler. Verify the source and time order, success, output,
plain child, no held spinner and at most ten decoder places on the
direct route. There should be no incomplete outer span, and no
negative uncovered-capacity upper bound. A contradiction invalidates
the affected estimate. Do not trim or impute rows.

In ms let E be parent exit less parent spawn, W child `wall`, T `api_s`
and Q child `cpu` after the sampler deduction. Assume the parent
Unix clock did not step, and that the kernel's CPU counters are accurate
up to the specified allowance. Charge the main thread **all** of E−T
outside the API, regardless of sleep. The sampler contributes at most
another E−W because its thread CPU read precedes only its exit tail
and occurs after W. Consequently C, CPU consumed by the decoder call
including active waiting, is at least Q−(E−T)−(E−W). Relative to the
proxy this widens the upper limit on lost occupancy at ten workers by
2(E−W)/10. Account for decimal rounding and 4 µs of time-value
truncation separately. Give a second sensitivity allowing the true
elapsed span 5 ms more than measured and Q another 1 ms too high per
row. No hard clock or scheduler guarantee.

Expect E−W in 3–15 ms at the median. Predict below 8 ms median lost
capacity at ×4, 10 requested, even after conservative charging, and
below 10 ms in every row before the extra sensitivity. Test 20 the
same way. Report every miss. Compute per-row ceilings and lower limits
on necessary CPU reduction, then medians. Only if the median upper
limit is below 10 ms including the sensitivity, conclude under those
assumptions that pure repacking is short by over 30 ms. This does not
bound gains that also reduce CPU cost, nor does it identify paid stalls
or assign their ownership. Keep the true current block-time split open.

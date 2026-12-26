# Separating user and system ticks

[Predeclared checks](TICKS-RULE.md) at `b070523da` · [Source](pool_ticks.py)
· [Every contrast](pool-ticks.txt) · [Scope, paths and limitations](POOL.md)

**The older cooperative pool spent more time scheduled in user
mode at ten than at eight on ×4**, conditional on the one-ms
clock allowance. The increase survives deleting any one call.
It does **not** survive all comparisons between halves of the
reader runs. These are changes in occupancy on an older i9
implementation. User time can include waiting for memory while
scheduled. Neither user time nor system time isolates a specific
decoder operation.

For a field, charge the full difference of the two endpoint
rounding errors (10 ms), plus 1 ms for clock-window differences,
per measured call. Let all errors have signs that hurt the result.
Then a raw increase of 22 worker-ms or less is inconclusive. The
sensitivity case changes the 1 ms allowance to 5 ms, requiring
over 30 worker-ms. These are limits on differential bias needed
to erase each **field** contrast. The joint CPU calculation in
[the first analysis](POOL.md) uses both fields together.

## Moving from eight to ten, ×4

All time columns are worker-ms per complete call, before charging
errors. Rows follow the original timer order within each width.
The minima remove one observation, remove one on each side, or
take any pair of first or last halves. The count uses all pairs
of individual calls, with no attempt to assign common rounds.

| Layout | Delivery | Δuser | Min 1 | Min 1+1 | Min halves | Pairs >22 out of 144 | Δsystem |
|---|---|---:|---:|---:|---:|---:|---:|
| Default | callback | 34.17 | 30.30 | 30.00 | 33.33 | 92 | 1.67 |
| Default | reader | 25.83 | 23.71 | 22.73 | 18.33 | 69 | 4.17 |
| JCC32 | callback | 30.83 | 29.17 | 28.18 | 23.33 | 94 | 0.00 |
| JCC32 | reader | 27.50 | 26.36 | 25.45 | 16.67 | 92 | 2.50 |

Dividing the four lower bounds on the full means by ten gives
**0.38–1.22 wall-ms equivalent** in user mode after the 22 ms
allowance. With 30 ms both readers admit zero. For system time
all four signs are unresolved even at 22 ms. In particular
this does not tighten the total CPU result to a definite sign.
At four to ten, even the least favorable deletion or half
comparison costs 45.00 worker-ms in user time before allowances.
All 17 checks on these CPU contrasts held.

## Where the forecast missed

Linear interpolation of the four- and ten-worker mean minor fault
counts predicts the eight-worker mean within 0.59% on ×4 and 1.96%
on ×1. All eight agreed with the rule. **All four predictions for
the smallest individual ×4 increase failed.** Moving from eight to
ten added a mean of 1,901–1,930 minor faults, but the smallest
observed changes were 1,125, 1,329, 1,371 and 1,339 against a
forecast above 1,400. No row was excluded.

Shared observations and placement order preclude treating these as
independent trials. A host change between widths could affect all
comparisons. No fault carries a separate charge in the time ledger.

    python3 -B "$P/pool_ticks.py" | diff -u "$P/pool-ticks.txt" -

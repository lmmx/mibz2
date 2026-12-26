# How sensitive is the eight-to-ten difference?

**A common CPU offset cancels.** To make mean scheduled work equal
at requests 10 and 16 would instead require a **difference** in
clock errors of about 91 worker-ms between the two masks.
The archive cannot rule that difference in or out. This leaves
the [measured API scaling loss](WIDTH.md) intact.

[Rule](WIDTH-ERROR-RULE.md) at `f7920b50b` · [Reader](width_error.py) ·
[Results](width-error.txt). Run `python3 -B "$P/width_error.py"`
after verifying [the original inputs and clocks](width.py).
All 15 checks held.

Call the difference between the proxy and true in-call CPU E.
Charging at most N workers over API time T forces E ≥ P − NT.
At zero E that test fails for 71 of the 96 candidate calls even
allowing clock rounding. For each layout one **common** error
of 23 worker-ms could make all records admissible. The minimum
common errors on printed readings are 22.08 and 22.73. This is
a capacity test, without an estimate of the actual error.

## Difference in error required at ten vs eight

Entries in worker-ms. At the tie threshold the change in CPU work
accounts for half the departure from ideal scaling. At the zero
threshold it accounts for none. Brackets are 95% paired t intervals
for a constant shift across 16 rounds. "Lower" additionally allows
adverse rounding, preserving the shared API term in each contrast.

| Build | Request | Tie [interval] | Lower | Zero [interval] | Lower |
|---|---:|---:|---:|---:|---:|
| Default | 10 | 38.05 [32.86, 43.24] | 32.65 | 91.62 [82.07, 101.17] | 81.86 |
| Default | 20 | 36.09 [33.87, 38.32] | 33.66 | 89.31 [86.16, 92.46] | 85.95 |
| JCC32 | 10 | 36.40 [32.30, 40.51] | 32.09 | 91.05 [84.01, 98.10] | 83.80 |
| JCC32 | 20 | 42.15 [34.43, 49.87] | 34.22 | 102.51 [85.97, 119.05] | 85.76 |

For every round, make the slack in worker-ms identical at all three
requests. This puts the entire departure on active work. Or make
the active worker-ms identical. This puts the entire departure on
slack. Both constructions allow nonnegative E, positive CPU and
every recorded T and P. The first needs at most 29.56 worker-ms of
error in these constructions, the second up to 192.15. Feasibility
alone assigns no probabilities. A paired CPU interval **within**
the API would discriminate them. No sensitivity result establishes
a mechanism such as contention or makes this older work current.

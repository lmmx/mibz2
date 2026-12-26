# All the diagnostic paths before review

26 December, 05:31 UTC. Supplementary **correctness** check, before
running the other files through the [logical fixture](i9/check.rs).
No change to S, the registration or the wall decision.

The original ordered-event checks used ×1 and 256 distinct blocks.
Cover the exact diagnostic grid without timing here. Keep those two
results. Apply the same two binaries to text, ×4 and the long prefix.
Compare every byte with the independent raw reference and check the
integer capacity, plan, finish and diagnostic identities. Require
the right file size, block count, each job once, nonnegative sums and
the right workers. The logical clock increments at observation points
regardless of what the CPU does. No local elapsed sample, throughput,
wait, transfer fraction or worker cost estimate.

| Input | Blocks | Ranks wirings | Scan width | Active width | Expected epochs, then with 4 KiB |
|---|---:|---:|---|---|---|
| Text | 52 | 0 | min(request,10) | min(request,8) | 2, 3 |
| ×4 | 1,724 | 928 | same | scan width | 1, 2 |
| Distinct | 3,532 | 2,928 | same | scan width | 1, 2 |

These are workload predictions from the earlier block records and T's
default control. Text was capped at eight and grew once. On the other
files the initial estimate held. Requests 1 and 8 use the diagnostic
direct attempt, 10 and 20 the public entry on the topology fixture.
Four is a separate forced-growth case. A different epoch count alone
is a forecast miss to explain. Any invalid ledger or output blocks
submission until understood. No repeat to improve an outcome.

As a second check, compare each regular cell to the registered score
reader's validity rules. The reader expects elapsed brackets, so feed
the exact logical total in the corresponding units, including the
rounding of the enclosing field. Use it only to exercise the parser.
No fake records go into a result bundle.

## Result on both diagnostic roles

26 December, 06:18 UTC. All **40 of 40** role, input and width
combinations closed. The [complete ordered-event grid](results-S/clock-grid.txt)
has ten rows per input. Each role ran requests 1, 8, 10 and 20 and
a four-worker call with a 4 KiB reservation. Existing ×1 results were
retained. All 40 job lists and decoded bytes matched. The 32 ordinary
cells and eight growth cells passed the registered reader’s accounting checks. The
original 256-block held-out checks remain separate.

On ×4 the one-epoch cases requested at 10 and 20 both used ten workers
and recorded exactly 928 ranks wirings. On the separate 3,532-block
dump both roles recorded 2,928 each. The text case reduced ten to
eight and took two epochs as predicted. Every growth count matched.
No missed forecasts. Re-reading the checks with `check_grid.py`
without `--record` reproduced the original output byte for byte.
All clock values were event ordinals. No duration, throughput or
transfer estimate follows from the order here.

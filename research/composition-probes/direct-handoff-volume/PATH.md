# Transfers forced by order alone

Even with **both planners and finishers free to change workers**,
61.7–81.9% of the switched payload on ×4 at ten must still change
workers on the respective [recorded orders](RECYCLE.md). On
distinct the corresponding fraction is 87.6–92.2%. Fix the event
order, individual jobs and earliest known worker arrivals. Only
worker identity is at issue. A different order can give a different
answer. Nothing here measures misses or residency on the i9.

[Rule](PATH-RULE.md) at `b8ad50ed6` · [Method](volume/paths.py) ·
[All cases](volume/paths.txt) · [Small examples](volume/paths-test.txt)

| ×4 at ten, MB | Originally switched | Must switch | Could stay local, individually | Of these, possible with no intervening job |
|---|---:|---:|---:|---:|
| Default control | 200.45 | 123.67 | 76.79 | 16.56 |
| Default S | 193.58 | 132.00 | 61.59 | 13.97 |
| JCC32 control | 190.95 | 156.30 | 34.65 | 9.03 |
| JCC32 S | 199.53 | 134.33 | 65.21 | 15.71 |

The third column of quantities credits each plan its **own** best
path, ignoring incompatible choices for others. It leaves between
4.39 and 5.07 times the [joint gain with fixed planners](LOCALITY.md)
nominally available. Only 21.6–26.1% of the movable bytes can travel
a path that lets the planner take **no other job** before this
finish. Even a direct handoff need not keep data in cache.
Declaring everyone available from the start changes movable ×4
stock at ten by at most 84 bytes and leaves all no-intervening-job
totals there unchanged.

## Why this is exact for one pair

Take one vertex per transition in mutex order. A plan contributes
an edge from issue to publication, a finish from pickup to return.
Each carries one worker. Place the remaining released workers on
edges to the next vertex. If none remain, that next-vertex edge
is absent. Supply one worker at each first recorded assignment and
remove the available workers after the last return. A worker's path
through a job skips all intervening transitions. Counts entering
each vertex plus any supply equal counts leaving.

The same worker can do plan i and finish i exactly when a path
leads from its publication to its pickup. A path for a different
worker relation bypasses the finish. It either crosses the pickup
on an intervening job or takes an available idle edge at pickup.
These are necessary by following the worker. For sufficiency,
extend a chosen path back to one arrival and forward to exit along
positive edges. Subtract one unit along this path. The remaining
flow is nonnegative, integral and conserved. It decomposes into
worker paths by following outgoing edges. Time order rules out
cycles. A path made entirely of idle edges between publication and
pickup gives a no-intervening-job choice.

For a **different** pair this construction can consume one of the
same edges. Adding the separately attainable values is just an upper
bound. It cannot resolve whether the larger estimates would cover
the original scheduling charge of 21.08 MB at a hypothetical 34 GB/s.

## Checks

All 24 numerical forecasts met. One worker forced every byte to
stay local. The proof includes the possibility that a previously
local job could move. For the largest optional local and largest
movable remote job in each applicable order and arrival convention,
160 complete schedule witnesses passed the queue checks. No claim
that reassigning a planner keeps its vector capacities, cache
contents or subsequent duration the same.

The [small test](volume/test_paths.py) classifies 119,220 pairs in
both arrival conventions. After grouping identical orders and
release epochs, it checks 86,772 legal worker labelings. With the
[archived traces](volume/README.md#following-a-carrier)

```sh
python3 -B "$P/volume/test_paths.py" | diff -u "$P/volume/paths-test.txt" -
python3 -B "$P/volume/paths.py" "$d" | diff -u "$P/volume/paths.txt" -
```

# A worker can keep a job and lose its data

In the recorded ×4 orders at ten, workers finished 30.89–34.76 MB
of their own plans **after doing other work**. In a 256 KiB byte
LRU model, jobs representing 72.4–90.8% of that delayed stock have
already lost room for every original byte before pickup. On the
held-out long prefix the model rules out 84.8–92.5%.

[Prior](DISTANCE-RULE.md) · [Accounting](volume/distance.py) ·
[All orders](volume/distance.txt) · [Limits without capacity](PATH.md).
The model is conditional. These are counts of candidate logical
bytes, with no cache counter, core assignment or elapsed time.

## When a job originally changed workers

Allow **all** worker choices to change. Keep every job interval,
first worker appearance and transition order. Let each originally
switched job choose its best legal path independently. There can be
no better joint assignment for this subset than the sum of these
individual ceilings. At 256 KiB, **8.74–17.03 MB** of the switched
data could still be present at pickup in this idealization. Only
21.3–25.2% of the [individually movable](PATH.md) stock survives
the capacity test. Between 79.2% and 94.0% of these bytes belong
to pairs that can be immediate on at least one legal path.

| ×4 request ten | Movable MB | 32 KiB | 256 KiB | 512 KiB | 1 MiB | 256 KiB, tape part only | At 34 MB/ms, 256 KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| default control | 76.786 | 2.163 | 17.034 | 20.651 | 49.948 | 14.461 | 0.501 ms |
| default S | 61.586 | 1.671 | 13.110 | 15.406 | 43.909 | 10.893 | 0.386 ms |
| JCC32 control | 34.648 | 1.114 | 8.741 | 9.902 | 21.643 | 7.147 | 0.257 ms |
| JCC32 S | 65.206 | 2.065 | 15.982 | 18.080 | 38.918 | 13.065 | 0.470 ms |

Capacity columns count MB at pickup. The tape column allocates
every available byte to the tape first. It is included in the
256 KiB total. Each ms figure gives full credit at the illustrative
DRAM price from [U](PRICES.md), including bytes for which no
DRAM interaction might be necessary. The sensitivity to assumed
throughput can work either way. Cache coherence costs can differ.
No worker policy has proved a wall benefit here.

For this metric a simultaneous optimum cannot rescue U at 256 KiB.
Even including already-local jobs, the sum of all individual ceilings
less the original model score ranges from 9.77 to 17.55 MB. That
difference bounds an improvement in the **model score**. Subtracting
two capacity ceilings does not bound physical traffic avoided. Some
original data may never have occupied private cache at all.

## Why count scratch?

| ×4 request ten | Just intermediate output | Also tape | Also verified rank links | Zero room / delayed MB on original worker |
|---|---:|---:|---:|---:|
| default control | 46.331 | 23.137 | 17.034 | 29.508 / 32.485 |
| default S | 40.203 | 19.540 | 13.110 | 25.889 / 32.441 |
| JCC32 control | 20.301 | 10.831 | 8.741 | 22.352 / 30.890 |
| JCC32 S | 40.046 | 20.514 | 15.982 | 30.222 / 34.756 |

The first three columns are separate 256 KiB limits on newly
local MB. Each limit allows its own best path. Counting just
output misses plans with large working sets. Ignoring the link
array alone changes the default control's position relative to
the 21.08 MB debit.

On the distinct 3,532 blocks, 72.53–124.83 MB of originally switched
data is individually movable, yet only **2.10–4.19 MB** passes
the 256 KiB test. This is 2.1–3.4% of individually movable stock.
Removing the link charge adds no bytes there. The larger tapes
already consume the relevant space. These are four orders only.

## Why it is an upper estimate

Give a worker a private cache with capacity C bytes. Fill it at
publication with any subset of the published data, packing bytes
perfectly. Use write allocation and LRU on individual bytes. Assume
no migration or prefetch. Until pickup there are no other references
to this live job. Model a finish as touching every byte of its own
disjoint output. The writer reads its own two-byte tape as it
spells each page in [Program::emit](../../../src/open/out_tail_tour/program.rs).
The [other routes](../../../src/placed/contiguous.rs) also write the
complete range. Skip their extra data. The [tape check](VOLUME.md)
verifies the planner's writes. For rank jobs the [link
oracle](links_audit.rs) verifies complete coverage of a separate
four-byte array. The calculation charges the production writes,
never the checking pass.

Between a particular publication and pickup, add all intervening
output lengths on the path to get Y. Take only the **largest** one-job
tape plus eligible link footprint B. The live output is disjoint
from those buffers. Reusing all other scratch cannot reduce the
number of distinct other bytes below Y + B. At most
`min(stock, max(0, C − Y − B))` of the original bytes can still
reside in this model. Exclude other scratch, worker code, dictionaries
of other jobs and the consumer's subsequent accesses. No implication
about a different replacement policy, cache-line fills, a shared LLC,
non-temporal stores, placements or actual misses.

To minimize Y + B, follow all positive-capacity edges of the
[event flow](volume/paths.py). Add a job charge only on a job
edge. At the same event a smaller running output total and no
larger scratch maximum can always do at least as well for every
remaining continuation. Retain all nondominated combinations
including the no-links variant. At most six survived at any event.
This matters even on small cases. In 12 tiny pair checks more than
one combination survived.

All five forecasts met. The [independent enumeration](volume/test_distance.py)
checks the original and least charges for 60,394 pairs across
923,428 complete worker assignments. Zero capacity and no eviction
recover zero and the prior eligibility counts for all 52 orders.
After [extracting the orders](volume/README.md#following-a-carrier)

```sh
v=$P/volume
python3 -B "$v/test_distance.py" | diff -u "$v/distance-test.txt" -
python3 -B "$v/distance.py" "$d" | diff -u "$v/distance.txt" -
```

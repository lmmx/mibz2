# Which jobs held the front?

The long distinct prefix and ×4 behave differently on the
[recorded orders](GATE.md). Each has a mixture of short jobs and
large ones. Only the former has many large, fully planned runs
outside the Program route. On the long input, **large runs account
for 38 of 41 early blockages**. The remaining three were Programs.
On ×4 the missing jobs were all Programs, spread over more than
half the 233 one-copy Program positions. The nominal price of the
missing plan alone is a weak predictor.

[Fixed comparisons](POSITION-RULE.md) at `f461080ce` ·
[Reader](volume/positions.py) · [All cases](volume/positions.txt) ·
[Independent tests](volume/test_positions.py)

## Recognizing a difficult position

Use an early gate only when a previously active worker had no job
left. Count each occurrence on all twelve multi-worker ×4 orders.
The 233 occurrences represent **125** one-copy positions. No
position accounts for more than eight. The most frequent ten
account for 55. The 28 cases with only the missing planner still
active span 25 positions. In four request-ten orders on distinct,
22 positions account for the 38 large cases, 13 recurring. Of
the 11 non-Program cases on held 256, all eleven were large runs,
ten at positions also seen on distinct. The prefix is shared
content, so these counts do not measure generalization to a new
corpus. Large means `pre` longer than 4,096 bytes.

Within each order, take the highest-priced quarter of **eligible
Programs**. Eligibility for this test means that another plan could
still be unissued beyond a full window. Use the old cost map and
compare it with plan price divided by the cost of planning the rest
of that window. Hits among the observed early gates follow.

| Orders | Gates | Highest price | Highest relative price | Both | Either |
|---|---:|---:|---:|---:|---:|
| ×4 | 233 | 112 | 119 | 101 | 130 |
| Of those, just one active job | 28 | 16 | 15 | 14 | 17 |
| ×1 | 68 | 33 | 33 | 29 | 37 |

This is a retrospective check of static charges. No position or
forecast information is supplied to the decoder.

## A necessary condition on the order

Let D be the worker count and v the vacant places just before
the missing front i publishes. The window contains 4D plans.
At most D−v are still planning, including i. At least **3D+v**
later plans therefore started and published during i. At ten
workers this is at least 31, rising to 39 when i is the only
remaining job. All observed early gates meet the bound.

Every plan or finish wholly enclosed between issue and publication
of i gives a service interval. Choose any chain in which each
interval ends before the next one starts, even if workers differ.
A sequence so ordered has to fit inside i, including any pauses
during i. Let K be the maximum total price of such a chain divided
by the price of i. If each recorded job's residence were between
c and k×c times its price, the chain would cost at least c times
its sum of prices and i at most k×c times its price. Hence **k ≥ K**
for any positive c. This does not require a single elapsed reading.

| Price shape on ×4 | Minimum K | Median K | Maximum K |
|---|---:|---:|---:|
| Original | 2.355 | 5.165 | 13.254 |
| Spelling sensitivity | 2.346 | 5.262 | 13.505 |
| Add 2 µs per job | 2.366 | 5.174 | 13.289 |
| Plans 20% cheaper | 2.416 | 5.474 | 13.800 |
| Plans 20% dearer | 2.355 | 5.096 | 12.889 |

Every one of these 233 intervals required more than a twofold
spread in residence per unit of price under **every** listed
shape. The baseline median was 5.686 when only one job remained,
5.098 for the others. This explains why ordinary fixed prices
miss the existence of these gates. It cannot distinguish service
from preemption, differences in published and old work, accounting
overhead or the VM's CPU quota. In particular, 5.165 is no
estimate of a slowdown or wall loss on the workstation.

All 13 comparisons met. The maximum was checked by weighted interval
scheduling, an independent longest-chain recurrence and every
individual worker chain. [Subset enumeration](volume/positions-test.txt)
agreed for 59,610 synthetic plans including 9,506 nonempty sets.

With `d` as in [the trace extraction](volume/README.md#following-a-carrier)

```sh
python3 -B "$P/volume/test_positions.py" | diff -u "$P/volume/positions-test.txt" -
python3 -B "$P/volume/positions.py" "$d" | diff -u "$P/volume/positions.txt" -
```

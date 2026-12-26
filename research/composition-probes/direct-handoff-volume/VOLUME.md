# How much data sits behind a finish job?

**274,361,244 bytes** of logical data behind the 1,724 ×4 jobs.
**151,712 bytes** of Buffer and Plan descriptors, counting each
assignment once. A descriptor names the heap data. Publishing it
does not copy the entire heap payload. There is no direct conversion
from either number to memory-controller bytes, cache misses or time.

[Storage prior](VOLUME-RULE.md) · [Owner prior](OWNER-RULE.md) ·
[Method and proof](volume/README.md) · [All results](volume/summary.txt).
For each of two layouts, each of the two writers and ten inputs,
compare the published lengths to the independently checked plan
transcript. Require identical logical data on each block and all
returned bytes, CRCs, boundaries and stream checks. All 24,664
records passed. The four copies agree, as does the held prefix
with the long input. Operation counters unique to S still have to
match its own transcript. The one-buffer witness counts lengths.
It does not sample a schedule.

## Inventory

| Exposed bytes at publication | ×4 | Distinct 3,532 |
|---|---:|---:|
| Two-byte code tape | 212,540,648 | 1,188,637,232 |
| Next-page links taken | 744,112 | 4,365,604 |
| Segment descriptors | 536,832 | 1,691,136 |
| Inline slots | 25,435,520 | 143,233,376 |
| Widths | 1,589,720 | 8,952,086 |
| Long storage | 33,478,736 | 63,723,435 |
| Other routes' pre-buffer | 35,580 | 28,816,322 |
| Other routes' live runs | 96 | 17,408 |
| **Total** | **274,361,244** | **1,439,436,599** |

Count a whole dictionary when live even if the finisher will not
use every entry. Distinct codes used within each ×4 block sum to
1,423,776, or 89.56% of the available IDs. A code can be used
many times. Program jobs account for 99.987% of the counted stock
on ×4 and 98.00% on the long prefix. Tape alone is 25.34% and
44.50% of output respectively. Tape length matched two bytes per
retained row of the older cost map on **every** ×1 block, including
zeros. The 932 ×4 Programs include four outside the fast ranks path.

The ×4 pages containing the tape occupy 236,302,336 bytes, 11.18%
above its 212,540,648 live bytes. The point was 11%, upper threshold
19%. The largest retained capacity of the single reused carrier is
1,169,024 bytes. Adding that capacity across successive jobs would
count reused storage repeatedly. Neither page slack nor this capacity
enters the table. A `Buffer` is 64 bytes, a `Plan` 24, their optional
forms 64 and 32, a `Work` 88, a boxed Program's contents 128 and a
`Run` 8. The inline 88 bytes per assignment amount to 0.0553% of
live data. No inference about number of copies of the descriptors.

**Eight of ten storage forecasts held.** I priced slots plus widths
at 100–180 MB. The actual 1,589,720 entries of 17 bytes each total
27.03 MB. That also puts overall stock below the 300–540 MB range.
The code tape, over three quarters of logical stock on ×4, matters
much more than the queue record size. S changes the work of
constructing links. It leaves this inventory unchanged.

## What the owner counters can tell us

For a set of jobs that change thread, compare its share of all
published bytes with its share of job count or output bytes.
[Total variation](volume/README.md) gives the maximum possible
absolute error over all such sets. The report includes a set
attaining each extremum by count and total weights. Real schedules
may impose tighter restrictions.

| Input | Worst count error | Worst output error | Minimum stock if at least half the output changes thread |
|---|---:|---:|---:|
| ×4 | 45.93 pp | 8.24 pp | 116,302,575 B (42.39%) |
| Distinct 3,532 | 16.51 pp | 3.38 pp | 671,075,181 B (46.62%) |

On ×4 at least half the output would also imply at least 86,893,659
tape bytes in those jobs. This conditional statement makes no
assumption about the frequency of the event. The [workstation
prediction](i9/RULE.md) is untested. Changing threads does not
establish a migration between cores. Keeping a job on the same
thread does not rule one out.

Here are three artificial cuts using the leading jobs in stream
order. The bounding calculation gets only c (count) and y (output).
It knows the workload's per-block sizes and nothing about the membership
of the set. The withheld column checks the bounds on this particular set.

| ×4 jobs | Output B | From count alone, MB | From c and y, MB | Withheld MB |
|---:|---:|---:|---:|---:|
| 574 | 279,000,235 | 0.010–187.130 | 74.524–113.867 | 90.501 |
| 862 | 419,400,392 | 15.100–259.261 | 116.306–158.056 | 137.181 |
| 1,149 | 558,900,530 | 86.966–274.351 | 160.202–199.575 | 182.165 |

Endpoints here are rounded for display. Use integer bytes in
[the output](volume/summary.txt). The implementation checked 14,404
tiny assignments and 1,587 negative cases. All artificial cuts
landed inside their bounds. **Twelve of 13 ownership forecasts
held.** The miss was the width of the half-file tape interval.
On the longer dump it was 8.18 percentage points versus 18.23 on
×4. I had expected a wider interval on the long input. Its output
is also a better proxy for total payload.

Once an eligible physical result passes the [pinned scorer](i9/score.py),
use its c and y for each individual row. Do not substitute the half-file
cut or the VM's scheduler. No change to the physical decision rule.

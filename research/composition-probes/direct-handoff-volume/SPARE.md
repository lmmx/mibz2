# One additional worker with the same affinity

[Rule](SPARE-RULE.md) at `ace14df8d` · [Reader](pool_spare.py)
· [Every contrast](pool-spare.txt) · [Original registration](../par-fused-lowt/README.md)

On the older block pool, adding a fifth or seventh place saved
**88.9–95.4% of the ideal reduction in wall time** on ×4.
Every mean needed more total worker time. Every one of 192
comparisons paid more minor faults. The processor clocks
cannot separate the extra CPU time from unoccupied time at this
step size. These observations bear on [the earlier width result](POOL.md).
They cannot fill in direct decoder timings.

## What the controls say

The two i9 runs were on 20 December (`6d1c8efa410a`) and 24 December
(`06f2cce2d376`). The cooperative pool file matches the breadth run
exactly. Kernels changed between the two runs. Each has a single
binary per layout. On the measured path the callback borrows its
input and the reader takes ownership. Both pass back individual
blocks and keep only their length and a use of their ends. Neither
returns a contiguous buffer. The comparison stays within the same
path, build and date.

On ×1 the spare pool at request two should run with three places,
just like strict at request three. Likewise for spare at three and
strict at four. The 16 group contrasts differ by at most **0.80%**
of mean wall time and **197** minor faults. All forecasts for these
controls held. Distinct groups can still see different host
conditions, mode selection and code layout. No subtraction.

## A paid fifth or seventh place on ×4

Let T be mean call time. Adding a place to a workers ideally saves
T_a/(a+1). The percentage below is the actual saving divided by
that amount. K = (a+1)T_{a+1} − aT_a is extra worker-ms. The
corresponding lost wall time against ideal scaling is K/(a+1).

| Dec | Build | Delivery | 4→5 saving | K | Extra faults | 6→7 saving | K | Extra faults |
|---|---|---|---:|---:|---:|---:|---:|---:|
| 20 | Default | callback | 88.9% | 27.47 | 992.5 | 95.3% | 7.89 | 1089.4 |
| 20 | Default | reader | 89.3% | 26.52 | 881.6 | 92.6% | 12.69 | 974.4 |
| 20 | JCC32 | callback | 95.3% | 11.73 | 855.7 | 95.4% | 7.95 | 1082.8 |
| 20 | JCC32 | reader | 92.0% | 20.13 | 929.8 | 90.7% | 15.98 | 1093.0 |
| 24 | Default | callback | 89.9% | 21.91 | 833.1 | 90.7% | 13.93 | 1006.2 |
| 24 | Default | reader | 93.5% | 14.47 | 814.0 | 93.2% | 10.44 | 1043.5 |
| 24 | JCC32 | callback | 93.0% | 15.24 | 822.5 | 91.9% | 12.10 | 1046.6 |
| 24 | JCC32 | reader | 91.9% | 17.75 | 905.4 | 91.6% | 12.83 | 966.8 |

K was positive in 172 of 192 rounds and all 32 half means. These
paired observations use the same nominal round, with six modes in
rotating order. The even and odd rounds reverse direction. For any
one arm the order only visits positions of one parity. The strict
and spare variants of the same delivery share that parity. This
does not cancel all within-round order effects.

For ×1, one to four places added 22.66–28.91 worker-ms and
3,988–4,172 faults in the unpinned groups. From four to five and
six to seven the time penalty was only 3.74–7.37 worker-ms.
**12 of the 208 predeclared checks missed.** On ×4 both 20 December
default 4→5 penalties exceeded the predicted 4–22 worker-ms.
The same day's JCC32 callback at 6→7 had positive K in only seven
rounds against eight required, with a minimum fault increase of
906 against a forecast under 800. On ×1 eight of 16 mean fault
changes at these steps fell below 1,000. All failures are marked
in [the record](pool-spare.txt). No association of faults with
specific buffers or time per fault follows.

## What was timed

The [harness](https://github.com/lmmx/mibz2/blob/6d1c8efa410ad72cd7e60248addac4e6857fb848/research/composition-probes/par-fused-lowt/harness/par_fused_lowt_bench.rs#L115-L145)
reads user and system fields of `/proc/self/stat` in ticks, despite
the description of microsecond readings. Each field's contrast
has the [same ±22 or ±30 worker-ms allowance](TICKS.md).
For total CPU use 21 or 25 ms per call and the raw and capacity
intervals from [the breadth analysis](POOL.md). No capacity
conflict. Every conditional ×4 total CPU range for the extra
worker contains both signs.

The [run script](https://github.com/lmmx/mibz2/blob/6d1c8efa410ad72cd7e60248addac4e6857fb848/research/composition-probes/par-fused-lowt/run.sh#L224-L295)
checks digests and samples thread counts on the first few
deliveries in a separate process retaining all bytes. In the
104 retained cells this sample matches the expected paid width
every time. The measured records import these counts, leaving the
actual timed routes and any fallback unverified. The reader checks
both receipts, all 768 verification records, both pairs of 672
malformed checks, and 9,216 timing rows. The 1,248 unpinned
Wikidata cooperative rows enter the calculation.

    python3 -B "$P/pool_spare.py" | diff -u "$P/pool-spare.txt" -

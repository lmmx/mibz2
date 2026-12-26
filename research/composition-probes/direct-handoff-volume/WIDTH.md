# What changed when this build went from eight workers to ten?

At request 10, **10.71 ms default and 10.93 ms JCC32 over ideal
scaling** in this archived ×4 comparison. The request-20 controls
give 10.64 and 12.07. This is a difference in wall time at fixed
input and code. We cannot turn it into a count of cache misses or
unoccupied slots.

[Rule](WIDTH-RULE.md) at `269048982` · [Reader](width.py) ·
[All estimates and misses](width.txt) · [Original study](../general-dispatch-x4-i9/README.md).
No new run. This is `30136eac`, **before** the current decoder.
Use `python3 -B "$P/width.py" "$S"` after the [replay](DISPATCH.md).

## Matched public calls

The earlier study's candidate binary uses 8 workers at request 16
on eight full cores, 10 at requests 10 and 20 on all ten cores, if
the direct admission succeeds. The masks retain both siblings.
Request 8 on four physical cores takes a different path. The budget
computed from the ordered block records fits all 838,800,784 bytes
in an initial estimate of 962,315,200. The receipts support the
registered environment. They do not log the actual route taken in
each call, each restricted mask, the final length or the result of
attempting the reservation. The registered wrapper, code, input,
output hash and successful verdict are consistent with the comparison.

Each row pairs 16 global rounds. Ratio is the geometric mean of
eight-worker over ten-worker API wall times. Delta in ms is the
mean of ten minus 0.8 times eight. Brackets are individual paired
95% intervals on log ratios or arithmetic differences.

| Layout | Ten request | Ratio | Delta | Batch 0 | Batch 1 |
|---|---:|---:|---:|---:|---:|
| Default | 10 | 1.158 [1.151, 1.165] | 10.71 [9.79, 11.64] | 10.20 | 11.23 |
| Default | 20 | 1.158 [1.156, 1.161] | 10.64 [10.31, 10.98] | 10.58 | 10.70 |
| JCC32 | 10 | 1.157 [1.151, 1.162] | 10.93 [10.24, 11.62] | 10.52 | 11.34 |
| JCC32 | 20 | 1.148 [1.134, 1.162] | 12.07 [10.27, 13.87] | 13.47 | 10.68 |

Even an entirely serial section would contribute a fifth of its
duration to this delta. Other contributors can include different
work at the new width, active stalls, frequency and scheduling.
Worker count and the number of physical cores change together here.
At fixed ten cores, 20 over 10 gives 0.9996 [0.9934, 1.0058] or
1.0076 [0.9950, 1.0203]. There is no evidence of twice as many
workers competing for ten cores.

## A failed CPU proxy

For this test Q is total child CPU less the sampler, W the child's
decode wall including file handling and verification, and T API
wall. P = Q − W + T approximates in-call CPU only if outside work
and the clocks line up. H = T − P/N should then roughly measure
time left unfilled per place. Negative values invalidate that use.

| Layout | Ten request | Change in Q, core-ms | Change in P / 10, ms | H₁₀ − 0.8 H₈, ms |
|---|---:|---:|---:|---:|
| Default | 10 | 91.18 | 9.16 | 1.55 |
| Default | 20 | 87.34 | 8.93 | 1.71 |
| JCC32 | 10 | 88.51 | 9.11 | 1.82 |
| JCC32 | 20 | 101.52 | 10.25 | 1.82 |

The algebra works and all four P contrasts clear the allowance in
the rule, with the same sign in all eight batch contrasts. **The
occupancy proxy fails.** H was negative in 72 of 96 records, including
all 32 at width eight. No support here for an unconditional split,
even though the charged CPU change is striking.

The [wrapper](../general-dispatch-x4-i9/child.sh#L34-L105) runs
`git`, `rustc -vV`, manifest checking and `ab cores-list` before
`exec taskset`. In [the pinned clock](https://github.com/lmmx/mibz2/blob/30136eaccde7646a3f9410d0d0eafad3936e3a7b/examples/ab.rs#L2515-L2569)
the wall interval starts in the executable, after these operations.
The CPU read sums Linux `RUSAGE_SELF` and `RUSAGE_CHILDREN` with
no starting snapshot for this in-process decoder. The wrapper's
previous CPU and collected subprocesses fall outside W but can be
charged to Q across exec. The discarded sampler and other process
edges give additional uncertainty. There is no baseline reading
to subtract, or bound on the difference in that excess between
the two masks. No clipping and no imputation. The [error thresholds](WIDTH-ERROR.md)
show what size of difference would change the interpretation.

This specific wrapper was absent from the direct-binary [adoption
run](../program-retained-ranks/adopt/run.sh#L13-L24) in [the #3940
comparison](BOUNDARY.md). The new [S test](i9/RULE.md) does use a
wrapper. Its decision uses API time, and its [call CPU](i9/resource.rs)
takes a difference of two process readings around the API. Treat
the general child CPU field there as a diagnostic only.

## Forecast check

20 of 30 width checks held. The eight-worker medians 168.32 and
169.29 ms fell below 170. All six median H values were negative.
JCC32 request 16 over 20 was 1.14793 against 1.15–1.25. That
ten-worker P change was 7.48% against 1–7%. Neither the P estimate
nor its numerical accuracy restores the failed occupancy reading.

Both additional switch checks held. At request 16 the candidate
API ratios against the then master were 0.9335 and 0.9421, child
ratios 0.9636 and 0.9734. These mix route and width. All 14 original
child comparisons reproduce. Both complete archives and both batch
receipts agree, allowing for the outer publication time appended to
the receipt by `bench/submit.sh`. The clock and sample conclusions
above use only the measured rows.

# Eight direct workers and ten in one older build

26 December. Before reading numerical API and CPU fields from the
[corrected general dispatch study](../general-dispatch-x4-i9/README.md)
on the i9. The [original child-wall comparisons](../../../frontier/deltas/2026-12-19-cpu-identity-free-dispatch-4.md),
source, schema and masks are known. Searches through `a60552acc7de`
covered `force direct`, `direct-8`, `10t_direct`, `1t_direct`,
`bench-general-dispatch-x4-i9`, `30136eac`, `8 cores 16T`,
`same binary direct`, `affinity and work`, `general-dispatch API`
and `work inflation`. The earlier concatenation mismatch is excluded.
No attempt, replacement of a measured arm or workload change.

## Why it may help

At the candidate pin `30136eac` the whole API attempts direct with
`min(request, physical)` on all-sibling masks of eight or more cores.
The child wrapper asks for 16 on eight physical cores and 10 or 20 on
all ten. On this file the estimated destination should fit within the
first 1 GiB and the budget should leave the requested physical widths
intact. In each layout these are the **same candidate executable**.
The record has no direct-route marker. Check the masks and route from
source and the budget against the known input. Treat the route and
reservation success as conditional. A request for 8 in this study has
only four physical cores and is ineligible. Never use that as the
direct-eight comparison. No one-thread direct call in these batches.

This predates the current decoder and has its own registered JCC32
flags. It uses a different source tree and clock harness from the
stage profile. No mixing of totals across archives. The comparison
changes the offered cores along with workers. CPU frequency, memory,
work, contention, placement, OS policy and order can all matter.

## Contracts

* Authenticate the complete receipt sequence, pin, plan, two batch
  digests and contents, regime fields, round and arm order, input
  membership and hash, single output hash from independent libbz2,
  unfiltered 448 successful observations and original score. Record
  missing evidence. The cooperative sample schema lacks an output
  length and exact per-call process envelope. A missing API or CPU
  observation invalidates that contrast. Require full matched sets
  for every reported estimate. Mark any route inconsistency.
* Show geometric API ratios, their 95% paired log intervals and
  medians by request, alongside child wall ratios, for all 14 original
  candidate vs master cells. The older base is a route comparison
  at 16. No attribution to workers alone there.
* For the candidate compare request 16 over 10, 16 over 20 and
  20 over 10 per layout by global round. Use the verified clock code.
  Report the two batches separately as well. At eight and ten
  eligible workers let P = Q − (W − T) with Q child CPU excluding
  the sampler, W child wall, T API and H = T − P/N. Keep negative H
  visible as a failed occupancy proxy. Show raw Q changes as well.
  The clocks cannot apply the outer and caller bounds here.
* For either ten comparison to eight, use the following mean
  identity and paired differences across 16 rounds, with individual
  95% Student intervals on the arithmetic contrasts. Report both
  components, signed. Exact scaling with unchanged per-call service
  would make the left hand side zero.

      T10 − 0.8 T8 = (P10 − P8)/10 + H10 − 0.8 H8

  The first term measures changes in attributed CPU work per ten
  places. It is a proxy. A sensitivity permits ±10 worker-ms of
  attribution error on each of the two calls, in adverse directions,
  in addition to clock rounding. Only identify a supported increase
  in attributed work if both layouts against both ten controls have
  positive lower paired endpoints after this allowance and agree
  in sign across batches. A positive result still cannot identify
  cache pollution as its cause.

## Forecasts

Predict median ×4 API 145–175 ms at ten and 170–210 ms at eight.
Expect 16 over 10 and 16 over 20 geometric API ratios 1.15–1.25 and
20 over 10 within 2% of unity, in each layout. Expect 10-worker P
higher by 1–7%, H below 10 ms on every group median and a positive
left hand side in the scaling identity. Predict the added CPU term
is larger than the H term in both layouts, but not necessarily robust
to the error allowance. For the switch from the older master route at
16 expect the candidate API wall change to have the same sign as the
published child change, with reduction at least 3% in both layouts.
Report every miss. Timing differences here can inform the question
about scaling. No result can replace a matched current direct trace.

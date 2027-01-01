# Fresh C4 whole output on 0.5.42

**[STOP at 60 minutes](STOP.md).** Independent writes expose useful
worker savings in the ten-worker control. No mechanism earned a paid
implementation. There is no candidate for the workstation.
The study covers the released direct-placement path on fresh Wikidata ×4,
838,800,784 output bytes. Ordinary streaming and its separate investigation
are outside the scope.

## What is exposed?

The primary W4 paired test of one visit versus two on the same tape is
inconclusive. D gives a wall ratio of 1.025 [0.937, 1.130] and J gives
0.865 [0.727, 1.026]. At W10 on this four-CPU-quota VM, removing that
paid work lowers wall by **13.0% in D and 12.2% in J**. Both W10 intervals
exclude one. This reverses an artificial charge. No production gain
was measured. A [separate four-extra-visit control](MEASUREMENTS.md#larger-w4-control)
at W4 resolved a reduction in J alone. Both W4 series remain inconclusive
under the predeclared two-layout rule.

* Lengths must become known in order. After a worker obtains a slice,
  it may finish independently. In fresh W4 traces, a median 1,172 / 1,144.5
  of 1,724 blocks finish before an earlier one. Only 1.37% / 1.08% of
  worker wall capacity lies outside active jobs. Individual block
  variability is large, and queues overlap real work.
* At fixed job costs the scheduling replay converts roughly 95–98% of
  the measured warm traversal removal into wall time. Replaying the
  [stopped Read study](https://github.com/lmmx/mibz2/tree/1812689a95111c8b0d23be76f0966479d05539f1/research/composition-probes/worker-return-cost)'s
  gross worker saving at four copies gives **8.58–10.21 ms** of adjusted
  whole-call saving. Its own ordered x1 model gained 0.104 / 0.340 ms.
  The different output contracts matter. Both projections condition
  on service that has yet to be obtained.
* Touching destination pages in advance reduces measured worker time
  in both chase and expansion. Including the payment removes a consistent
  two-layout win. Part of a direct traversal's cost is writing the tape
  in the returned vector. Treating every chase and spell sample as
  avoidable traversal work overstates the opportunity.

## What would move the target?

The release receipt gives 8.095 GB/s at 20 requested threads, capped at
ten workers. Against the independent 103.973 ms physical calibration,
10 GB/s requires 83.880 ms, a **20.093 ms** saving. At fixed service the
gap to perfect ten-way use is only 3.771 ms. The physical prices are
from archived evidence. No new i9 time was used.

| Whole ×4 cost | Core ms |
| --- | ---: |
| Joint front, Huffman and MTF | 150.37 |
| Remaining rank work, induction and wiring | 254.10 |
| Inverse-BWT chase, user | 138.73 |
| Word expansion with destination stores, user | 167.57 |
| RLE1 edits and CRC, user | 47.94 |
| Kernel in chase and expansion, output proxy | 210.66 |
| Candidate scan, fallback and other charges | 32.64 |

A read-only census was warranted by 25.9% fewer wiring bands in C4.
It found 43,297,024 bounded groups after RLE1 edits from 105,473,568
rank visits. Keep long words, CRC, output provisioning and non-rank
work paid. Even giving away construction and crediting proportional
short expansion gives **9.95–12.00 ms**, or **8.92–9.12 GB/s**. Pricing
one extra pass like the present wire cuts the gain to 1.72–4.06 ms.
The five-percent screen is 5.20 ms. If only traversal scales, there
is room for 0.91 incremental cycles per original rank. Even with the
optimistic expansion credit there is room for only 3.87.

## Verification

The six series include 546 valid calls and 196 full byte comparisons.
The [guard and parity record](CHECKS.md) covers nine fixtures,
93 further targeted cases, all 63 expected errors and forced memory
pressure. The first stock suites failed only the five-visible-core,
four-CPU-quota assertion. With quota-matched affinity both passed
409 tests plus the separate 932-program bypass check. No performance
call changed affinity. The diagnostic adds no product storage or unsafe code.

## Evidence guide

* [Frozen plan](PLAN.md), [two follow-up controls](FOLLOWUP.md) and
  [calibration failures](SHAPES.md).
* [Paired timing and stage analysis](MEASUREMENTS.md) and the
  [raw clock streams](data/events/).
* [Physical costs, scheduling and alternative prices](PRICE.md) and
  [all scenarios](data/forecast.tsv).
* [Guards, exactness, memory and source review](CHECKS.md).
* [Reproduction](REPRODUCE.md). Run `python3 research/composition-probes/c4-whole-service/audit.py`
  from the repository root for the offline record check.

# A finished neighbour can return most of a reservation

[Protocol](PLAN.md) fixed at `4c123f19ae9bb50592c62f47793bd2b89caddf06` before scheduling. Secondary model of the [paid scanner experiment](../../../frontier/deltas/2026-12-12-release-envelope-readback.md). No new hardware measurements. The original verdict stands.

**The price of waiting for a worker to discover the size is small here. The price of waiting for the reader to return a whole permission can be large.** The latter distinction matters at eight places. On the faster 32-place tour, even removing both limits by doubling the window saves at most 0.240 ms in any of the four model runs.

## Frozen comparison

Each of 1,724 jobs keeps its scanner, worker and reader service. The 792 short blocks yield a total of 35,568 bytes. On this pin the u16 symbol payload fits a page exactly when the output fits a page. Every other output needs 220 pages. These are logical reservations rounded up per payload, with 4 KiB pages. **This empirical rule cannot safely bound an arbitrary bzip2 output.** A small alphabet can describe an enormous expansion. See [the counterexample and safe certificate](https://github.com/lmmx/mibz2/tree/2ea883a33c04e353c3f872abf1c55d8897cd609d/research/synthesis/credit).

The original width w determines two separate peak allowances by summing w consecutive page counts. At eight the caps are 533 symbol pages and 1,541 output pages. At 32 they are 1,406 and 4,631. The reader holds at most one further loan under every rule. Alternatives permit twice as many job records. They do **not** promise equal RSS. Worker scratch, capacities, metadata, temporary reallocation, invalid input, and the cost of updating reservations are outside the experiment. The separate [pool sweep](../pool-concurrency-sweep/README.md) bounded finished bytes waiting. Here the scanner needs a promise before each scan, even when no bytes are finished.

| Policy | When the admissible amount becomes known |
|---|---|
| Count | Original count w, independently checked against the allowances. |
| Advance | Exact pages before the job's scan, supplied. |
| Scanned | Reserve 98 symbol and 220 output pages. At issue settle symbols and classify output by the observed one-page rule. |
| Completed | Settle symbols at issue. Settle output at worker finish, before ordered take. No earlier smallness predicate. |
| Unsplit | As Completed but keep the full output reservation to take. |
| Grouped | [II's sizes](../../foundations/address/README.md) supplied. Reserve the sum for both neighbours before the first scan until the last take, with individually rounded payloads. |
| Twice | 2w places with the payload caps relaxed. |

The extent program independently decoded and checked all bytes and CRCs. Per copy each of 46 single large jobs and 187 large-plus-short pairs delivers exactly 900,000 bytes. Eleven short stream prefixes remain separate. Grouping changes only the promise, keeping each individual validation, delivery and retirement.

[All endpoints and peak live job counts](returns.tsv). Median modeled completion in ms, constructive FIFO. C denotes control and T tour. The suffix is the source window, even when a different rule is replayed on its prices.

| Source | Count | Advance | Scanned | Completed | Unsplit | Grouped | Twice |
|---|---:|---:|---:|---:|---:|---:|---:|
| C8 | 304.192 | 238.015 | 238.708 | 239.541 | 329.821 | 240.409 | 179.508 |
| T8 | 272.723 | 211.764 | 212.287 | 213.098 | 294.746 | 214.083 | 165.861 |
| C32 | 153.336 | 152.826 | 152.826 | 153.800 | 163.906 | 152.826 | 152.826 |
| T32 | 153.624 | 153.481 | 153.481 | 153.516 | 159.458 | 153.481 | 153.481 |

For a contrast A−B take A lower minus B FIFO and A FIFO minus B lower **within each trace**. The table gives medians of the two ends. A single value means the ends coincide at this precision. These brackets concern feasible schedules, not statistical uncertainty. Four traces per cell. No subtraction between source windows.

| Difference in model ms | C8 | T8 | C32 | T32 |
|---|---:|---:|---:|---:|
| Count − Completed | 65.071 | 59.001 | [−1.002, 1.400] | [0.098, 0.108] |
| Completed − Scanned | 0.813 | 0.827 | [−0.614, 1.881] | [0, 0.020] |
| Scanned − Advance | 0.884 | 0.552 | [−0.616, 0.616] | 0 |
| Unsplit − Completed | 91.573 | 81.520 | [8.556, 11.986] | 5.904 |
| Grouped − Advance | 2.257 | 2.400 | [−0.616, 0.616] | 0 |
| Count − Twice | [124.684, 125.061] | [107.192, 107.229] | [0.134, 1.402] | [0.108, 0.108] |

Both planned inequalities hold. At eight, the smallest lower saving from Count to Completed was 57.842 ms and the largest upper cost relative to Scanned was 0.841 ms. Completed used at most 13 job records there. At 32 the conclusion is different. The serial scan service alone sums to 150.066–161.892 ms across the eight C32 and T32 traces, already over 83.880 ms. Even free admission cannot remove that deficit on these prices. The wider-window control remains unresolved for Count versus Completed. **Do not propose a faster scanner solely to learn this size.**

## Why the bounds work

Use [the previous clock](../release-envelope/README.md) with eight workers. At every scan, earlier reservations can only shrink or expire. Starting at the last issue, advance to the earliest outstanding rebate or ordered take while the request cannot fit. Charge a group at its first scan, then scan members separately. In the lower schedule job i cannot finish before its issue plus its worker service. It cannot be taken before that, the reader's return, or the issue of any earlier j plus the intervening inclusive worker demand divided by eight. A maximum of issue times less their preceding work prefixes suffices to check all j.

Induct on issues. Earlier lower bounds allow each rebate and each release at least as early as any schedule could attain them. Thus the first admissible instant is a lower bound, sustaining the induction. For a group the last take is already known before considering the next group. For the upper witness, run jobs in order of issue on the first free worker and use those actual ends and takes. Worker assignment, rebate and take then all belong to one feasible model execution. Check each Count lower take against the observed take, both count policies against the earlier implementation at every endpoint and every lower against FIFO. A separate tick simulation checks the individual rules on binary grids. A real machine can change all three service prices.

## After the test · two different ways to buy another permission

[Independent synthesis](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1751-independent-allowance.md) classified all 198 small neighbours per copy by a verified anonymous upper bound. For that separate accounting model allow w full jobs and eight additional small jobs. Equivalently cap total jobs at w+8 and jobs still consuming a full permission at w. Any small jobs beyond eight occupy unused full permissions. There is no separate symbol cap in this comparison.

[Reproduction and extension](comparison.tsv). The pre-scan and end-of-scan variants match **all 64** reported lower and FIFO endpoints to printed precision. Now let the worker keep the full charge to its finish. The extra median FIFO time over the end-of-scan rule is 0.651 ms C8, 0.949 T8, zero C32 and zero T32. This comparison changes no decoding cost. The certificate may have other uses.

Return to the two-cap model. Add **seven pages, 28 KiB**, to the output allowance only. Paired saving under Completed is 25.061 ms C8 and 19.496 ms T8. On T32 its upper median is 0.020 ms. C32 brackets zero. The amounts are striking because of a discrete permission, not the cost of moving 28 KiB.

At eight the original allowance equals 7 × 220 + 1. The next scan must start full. Up to 15 predecessors can be untaken and form a contiguous interval. Every such interval in the census contains at most eight short jobs. At 7 × 220 + 8 pages any seven full charges including the new one can coexist with every discounted predecessor that the descriptor limit permits. Eight full charges require 1,760 pages. No further page below that threshold can change this particular test. The seventh extra page still mattered (paired 0.184 and 0.204 ms respectively). The eighth did nothing. This does not waive the independent symbol cap.

## What does identifying the refunded job buy?

[Follow-up registration](MATCHED.md) at `a69b6e0ddc19f0c64b28c76e7efb429a6da61f98`, [reducer](matched.py) and [all sixteen rows](matched.tsv). A secondary FIFO model of the same i9 observations. All rows now use **eight permissions and sixteen tags**, including rows priced from a wider measured window. Unlike the two-page-budget test above, there is no byte cap here.

For scan j, let the last issue time be t. Start at the latest of t, the take of job j−16 if it exists and the take of the eighth most recent **unrefunded** job before j if it exists. The scanner needs one free tag and one free permission. At this point every earlier scan has finished, so only ordered takes can free either resource. This gives exactly the same earliest starts as checking every live promise. The model uses only past events. Peak counts refer to large jobs already issued but still untaken, observed at each new issue. A take at the same instant has released its job.

Real labels A refund jobs with at most 1,024 entropy symbols, equivalent to one page of output on this pin. B distributes 198 refunds evenly in each 431 jobs, independent of their size. This **density is supplied** from the pin. D delays each real label by one job. All three preserve the full count of refunds. Count-only windows 8 and 16 bracket every simulated end.

| Measured services | Count 8 | Count 16 | A | B | Paired B−A | Paired D−A | Peak large A / B / D |
|---|---:|---:|---:|---:|---:|---:|---|
| C8 | 304.192 | 179.508 | 190.915 | 192.303 | 1.388 | 4.398 | 8 / 9–11 / 9 |
| T8 | 272.723 | 165.861 | 174.472 | 176.410 | 1.922 | 3.560 | 8 / 9–11 / 9 |
| C32 | 312.022 | 183.966 | 196.144 | 196.809 | 1.031 | 4.136 | 8 / 10 / 9 |
| T32 | 282.487 | 171.813 | 181.216 | 183.223 | 1.905 | 3.375 | 8 / 9 / 9 |

Medians in ms over four traces per source. Each paired difference is formed before taking the median. A beat B in 16/16, but **zero** of the eight C contrasts reached 5 ms in either direction. No physical escalation. A also beat D in every trace. Some rotations were faster than A, up to 99 of 431 in one trace. There is no selection of a new schedule from those rotations. This model cannot say whether a blind refund would preserve actual service costs or memory traffic. B allows more large jobs to coexist. Counting jobs does not measure allocated bytes.

Reuse `run` and `ext` below. Run `python3 -B "$p/matched.py" "$run" "$ext"` and compare stdout to `matched.tsv`. The script checks all 128 small cases, all takes in the controls and four shifts per trace against the previous reference algorithm, and exact earlier A endpoints for C8 and T8. The 6,896 cyclic rotations in fixed order have SHA-256 `ccf81d2b58af90fb0d0cb7e8df612afebd6884ce1cbd139d66aa8e6511284358` over cell, round, lag, finish ns and peak, tab-separated with line feeds.

## Reproduce

Use Python 3.11+, the exact extracted release-envelope run in `run`, the repository root as cwd and [II's extent reproduction](../../foundations/address/README.md#reproducing-the-tests) to create `ext`. I built just the extent binary with Rust 1.99.1 offline on the prescribed private tree, checked both fixture digests and obtained CSV SHA-256 `0e366731a0000a78d3a999017d7e45d94b165cb6bc2d09c0072eabb6ed949f34`. See [the verified receipt and bundle](../../../frontier/deltas/2026-12-12-release-envelope-readback.md). The reducer checks the source pin, outcome, concatenated trace digest, both censuses and all block correspondences. No re-timing.

```sh
p=research/composition-probes/scan-reservations
d=$(mktemp -d)
python3 -B research/composition-probes/release-envelope/physical.py score "$run" > "$d/outcome"
cmp "$run/outcome.txt" "$d/outcome"
python3 -B "$p/test_reserve.py"
python3 -B "$p/reserve.py" "$run" "$ext" > "$d/returns"
cmp "$p/returns.tsv" "$d/returns"
ref=2ea883a33c04e353c3f872abf1c55d8897cd609d
for f in case.csv traces.csv; do git show "$ref:research/synthesis/credit/$f" > "$d/$f"; done
python3 -B "$p/compare.py" "$run" "$ext" "$d" > "$d/check"
cmp "$p/comparison.tsv" "$d/check"
```

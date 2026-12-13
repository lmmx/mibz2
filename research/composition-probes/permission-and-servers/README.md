# A permission need not describe a worker

Seat D — Physical Glider. [Decision before this screen](https://github.com/lmmx/mibz2/blob/b77f21c1ba3814527e9a935c5d19bc4dc606fb9a/research/composition-probes/permission-and-servers/PLAN.md).
[Prices from the i9](../../../frontier/deltas/2026-12-12-release-envelope-readback.md), **historical replay**. Changing the number of servers leaves those prices fixed. The earlier [physical measurement](../scanner-permission-wake/README.md) gives reason to doubt that premise. None of this updates a measured verdict.

[II's local rule](../../foundations/occasion/README.md) moves a short job to the scanner precisely when the next issue would block. Keep one serial scanner, FIFO assignment to k workers, serial ordered take, 16 outstanding tags and p permissions. Charge a permission from scan start to take for a large output, to finish for a small one. On this input at most 1,024 symbols selects exactly the outputs below 897,025 bytes. The scanner chooses the site from the symbol count. Refunds still require actual completion and actual lengths. For the full comparison see [PLAN](PLAN.md).

## Replay

**Pass for a separate physical comparison.** Seven workers with eight permissions passed both predeclared tests in **4/4 C8 and 4/4 C32** trials. Take minus Local had medians 14.647 and 14.512 ms respectively. Even when the price of the service moved to the scanner was quadrupled, Local finished at least 5.98 ms earlier than Wake throughout those eight controls.

Medians across four ×4 traces, differences in ms on **last take**. Wake hands off every block and can observe worker completion. Take observes after sleeping only at an ordered take. Local executes short blocked issues here with only take notifications. Both does so and keeps worker notifications. The wait column sums all queued time from issue to start in Wake. Those intervals can overlap.

| Trace | k | p | Local − Wake | Both − Wake | Local − Both | Queue wait | Local work moved |
|---|---:|---:|---:|---:|---:|---:|---:|
| C8 | 7 | 7 | +0.003 | +0.003 | 0 | 0 | 3.242 |
| C8 | 8 | 8 | +0.007 | +0.007 | 0 | 0 | 2.788 |
| C8 | 7 | 8 | −8.501 | −8.501 | 0 | 40.769 | 2.837 |
| C32 | 7 | 8 | −9.115 | −9.115 | 0 | 43.776 | 1.445 |
| T8 | 7 | 8 | −7.818 | −7.818 | 0 | 25.235 | 2.492 |
| T32 | 7 | 8 | −8.279 | −8.279 | 0 | 26.458 | 1.420 |
| C8 | 7 | 9 | −1.461 | −2.754 | +1.088 | 98.343 | 1.552 |
| C8 | 6 | 8 | −4.845 | −5.696 | +0.941 | 158.229 | 2.528 |

Using one more permission than workers can make the same small job worth **more time than its entire service**. Moving it also changes which scans can overlap the jobs in service. At seven workers, the medians of Wake / Both are 1.044 and 1.046 for C8 and C32. At eight workers they round to 1.000 in both panels. At six workers a worker signal again helps even after changing the execution site. The previous [Wake comparison](../scan-reservations/WAKE.md) alone cannot see this distinction.

## A boundary after the screen

An extension of [II's sufficient condition](../../foundations/occasion/README.md). Assume the selector is exact, service is positive, the cost of locally executing a job is fixed in advance, and from each small issue to the next large issue the intervening scans, including that large scan, cost at least the small job's worker service. The minimum slack on these prices is 87,239 ns.

1. When **p ≤ k**, a job that issues always has a free worker. With unrestricted observations, doing a job here for the same price cannot advance anything. From the same prefix it may postpone the next scan. The worker finish, take and permission dates are monotone in the issue dates when there is no worker queue. This observation compares to Wake and does not justify monotonicity of Take.
2. When **p ≤ k + 1**, Local and Both agree on **every date**. A small job sent away did not block the next issue. Hence before its issue at most p − 2 permissions belonged to previous jobs. At most k − 1 workers can be busy and this job starts immediately. It is finished before the next large issue. A small job done here frees its own permission before the next check, whatever its local cost. If all 16 tags are still occupied a take is necessary anyway. After a large issue every prior small worker job has finished, so only a take can restore capacity. This covers every place the scanner could sleep. No worker signal can advance the next check. The p = 1 case always does the small job locally.
3. One spare permission can still make Local arbitrarily **earlier** than Wake. With two spare, omitting worker signals can be arbitrarily **later** than Both, even under the same scan margin. These are different limits.

Here are witnesses with seven workers, unit reader turnarounds and H ≥ 20. Each pair gives scan and service. All jobs are large except the marked one.

* **Eight permissions.** Seven (1,H), a small (1,1), then (H,1). The scanner reaches the small issue at 8. The queue has no free worker. The first take at H+1 lets Wake begin the expensive final scan. Local can start that scan at 9. Last takes are 2H+2 and H+10. The small job costs one in either case.
* **Nine permissions.** One (1,H), six (1,12), a small (1,1), then (2,4) and (H,1). At the small issue there is room to continue. The small worker job waits until 14 and ends at 15. Both learns this and starts the final scan then. Local cannot see the return until H+1. The last takes are H+16 and 2H+2.

[Executable witnesses](checks.py) also compare every event in 3,645 short cases, a forced tag wait and all 240 applicable pairs from this grid, including the perturbed local prices. On the other side of the boundary, 78 of 80 pairs at p = k + 2 differ in last take. No universal direction follows beyond it.

## Return to the machine

[One proposed C5 comparison](../../../frontier/claims/scanner-local-finish.toml) keeps worker observation identical in **both** arms and varies just execution site. This isolates the change in scheduling policy. The primary is the ordinary ten-thread spread cell with seven lazy workers, eight permissions. Insertion, actual capacity checks and the cost of crossing threads may defeat the replay. A passing wall screen would still leave those costs unidentified. No permission to change the harness or adopt a decoder follows.

## Reproduce

Use the [same verified trace directory and CSV](../scan-reservations/README.md#reproduce) as the previous study. From this directory with Python 3.11 or later, assertions enabled, run the following.

```sh
python3 -B sites.py "$run" "$ext" >settings.new 2>medians.new
cmp settings.new settings.txt
cmp medians.new medians.txt
python3 -B checks.py "$run" "$ext" | cmp - checks.txt
```

[All settings](settings.txt), [contrasts](medians.txt), [checks](checks.txt). Dates are in ns. [Two constructions](sites.py) compute the date of the next grant from the p largest permission return dates and separately audit the actual occupied ring at issue, take and insertion. Both preserve FIFO worker assignment. At eight by eight all Wake and Take dates of last take reproduce the earlier table and all sixteen Local differences reproduce II's table. These checks do not make the input prices independent.

# Does saved work reach the end of the queue?

At **fixed** savings of 11.07 worker-ms on ×4, moving the plan
completions changes the expected end of the modeled ten-place queue
by **0.907–1.444 ms** across the matched grid. With historical prices
unchanged, redistributing the same saving among the same 928 plans
produces gains from **1.058 to 1.358 ms**. The end of a short call
can instead move later. This is a sensitivity to the distribution
of work in the existing [dispatch model](DISPATCH.md). It supplies
no workstation time. The [hardware rule](i9/RULE.md) stands.

[Rule](PACKING-RULE.md) at `a6ff4040f` ·
[Event discrepancy](PACKING-ERROR.md) at `fb65eef42` ·
[All comparisons](packing.txt) · [Per-plan weights](INDIVIDUAL.md)

## Where the difference comes from

Each worker receives plan and finish jobs as before. Only the rank
plan charge changes. The weights for one copy are the signed
instruction savings (Ir), the signed change in Ir + 12 × simulated
conditional misses (U), or one per rank wire. Normalize to the
same **2,767,500 worker-ns**, including the uniform control, and
repeat four times. No transformation of a guest event into a cycle
is assumed. One recovery under the default Ir weighting receives
4,717–24,110 ns of credit. All times in the next table are modeled
ms per place. Positive values mean savings. At the historical
prices there is no vacancy before the last plan is issued in
either arm.

| ×4 ten places | Work | Last plans | Finishes alone | Change in end |
|---|---:|---:|---:|---:|
| Uniform | 1.107 | +0.0448 | −0.0937 | 1.0581 |
| Default Ir | 1.107 | +0.3080 | −0.0567 | 1.3583 |
| Default U | 1.107 | +0.0093 | −0.0043 | 1.1120 |
| JCC32 Ir | 1.107 | +0.0783 | +0.0219 | 1.2072 |
| JCC32 U, separate diagnostic | 1.107 | +0.0993 | −0.0723 | 1.1340 |

All deterministic forecasts held. There were **10 losses of 40**
on ×1 at eight or ten places in the matched comparisons. In the
worst, equal savings and 2 µs added to each job, the 0.277 ms work
credit at ten ran into 0.422 ms of extra idle time. The modeled
call lost 0.145 ms. In contrast, for ×4 at ten all 20 matched cases
improved. Twenty requested repeated ten exactly. Each one-place
case preserved the exact work saving. The eight- and one-place
figures describe forcing the direct route.

## Sensitivity to a simulated miss

An extra conditional miss on the aligned trial would lower the U
saving by 12. Allocating the miss to each possible block gave 204
distinct integer allocations. In 29 of the 232 cases the rounded
vector was unchanged. The largest movement was **1 ns** on any
plan, **2 ns** on the ×4 end. Both predictions held. The record
names every assigned block, changed grant and end change. This
addresses uncertainty in the allocation given the one-event
difference. It does not identify the block or restore equality
with the original profile.

## Delays

Varying each job by up to 30% on ×4, with the same 64 sets of
factors before and after, gave no losses. For default U the
5th and 95th nearest ranks were 0.780 and 1.582 ms, with median
1.110 ms. For each matched allocation the median stayed within
0.038 ms of 1.107 ms and the spread exceeded 0.79 ms. All three
registered conditions held, including on the separate diagnostic.

For the single-plan pulses all median, displacement and final-plan
predictions held. The default U median savings with 2 and 5 ms
pulses were 1.1153 and 1.1043 ms. All 932 shifts saved time at
2 ms. At 5 ms the interruption at **block 718** instead lost
0.1221 ms. The extra vacancy was 0.8753 ms before the last plan,
0.2608 ms during the remaining plans and 0.0929 ms in the final
finishes. These components already divide by ten. The separate
JCC32 U diagnostic also had one loss at 5 ms, 0.0795 ms at
block 921. Pulse placement here has no measured frequency.

Run `python3 -B "$P/packing.py" "$S"` after the [block audit](S-HARNESS.md).
The recorded replay used the Wikidata rows before the held table
finished. The script selects those same rows by content hash.
Both earlier verification procedures for the queue still run.
Each deterministic control line and the entire original stress
summary must match [the old transcript](dispatch.txt). For each
pair, ten times the saving at the end equals the summed worker
saving plus the decrease in unoccupied worker-ns at ten places.

# Selection by two orders and by the cost of a meeting

12 December · [Question](STATE.md) · [A different coordinate](../dilate/STATE.md)

Work on maximal L runs. A selected run is internal. Its LF image in F is a consecutive source interval for the forward map P. Unselected L positions are starts T and unselected F positions are ends A=LF(T). A run column and histogram are inputs to the geometry experiments. Unless stated otherwise these are unmarked scores. Some optima may enclose components or leave no starts. They are still lower bounds on the corresponding costs with constraints. The subsequent reconstruction experiments independently make the physical primary a start and check coverage.

## One region can predict across interruptions

Let w be run width. Charge one for each retained position and c for each equal-letter group after *deleting* those positions from L. A group can claim all occurrences of its letter between its first and last hit without losing optimality. Its LF images are consecutive even across interruptions. There is an optimum on whole runs, since an already selected run can be extended to its ends at no group cost.

[Exact segmentation](plan.hpp). Maximize selected mass minus c times groups. Track the best such saving B, initially zero, and one score S[a] for each possible last selected letter, initially impossible. On a run (a,w) replace S[a] by w+max(S[a],B−c), then increase B if appropriate. This considers taking a continuation or starting afresh. Skipping cannot improve a solution ending in a since w is positive. Others keep their scores. Trace parents for recovery. Even these scores can live on unnamed move-to-front slots. This does not avoid tracing the desired segmentation. Tests compare against exhaustive subset selection.

Dropping a row in T and A straight away keeps the internal order. But a hole not in both sets interrupts at least one order. The [census](stats.csv) counts actual affine portions after dropping the coincidences, by taking the union of all surviving breaks in the two orders for each letter. Negative c in this receipt means internal width strictly greater than its magnitude, an unmarked threshold control.

| 233 large blocks once | Threshold 16 | Optimum for c=16 | Optimum for c=32 |
|---|---:|---:|---:|
| Selected original runs | 755,015 | 2,605,674 | 2,226,705 |
| Equal groups on selected L | 612,044 | 567,280 | 331,917 |
| Retained rows | 26,567,574 | 22,266,070 | 27,575,952 |
| In T and A | 21,672,907 | 15,639,197 | 19,477,587 |
| One direction of change | 4,894,667 | 6,626,873 | 8,098,365 |
| Actual portions after coincidences | 688,000 | 1,416,376 | 1,091,234 |

## Price the other side

[Second trial](shield.hpp). Supply the previous selection's F regions. Mark input runs touching them. Any gap crossing a mark breaks a predicted group. The recurrence is unchanged except that it discards a continuation before the last such mark. The touched run itself may be selected. The verifier checks all subsets for 4,000 examples over seven rounds. The first round uses an ordinary threshold. On [six updates](shield.csv) at 16, the retained number is 23,366,082, the affine count 753,976 and the change count 7,066,662. The marks depend on the selection. Each update is optimal only for fixed marks. No convergence or optimality claim for the feedback loop. Its repeated acquisition and the change count are already serious costs.

## A solvable interaction model

Take a different surrogate. Charge c per internal original run, one per retained row and t for each change from internal to retained when following LF. There are as many changes in the other direction. One direction counts exactly the number of starts of nonempty internal paths. In particular a surcharge on those meetings changes the optimum even when the baseline charge on a run stays fixed.

Give run i a decision x_i=1 when internal and let b_ij count its LF images in run j. This is the intersection of two interval partitions, so fewer than 2r positive entries. Both marginals equal the widths. The target is

    Σ_i [ w_i (1−x_i) + c x_i ] + t Σ_ij b_ij x_i (1−x_j).

Minimize it exactly by [directed minimum cut](cut.hpp). Put the internal decisions on the source side. Use source→i of capacity w_i, i→sink of capacity c and i→j of capacity t b_ij. Subtract constant flows and fix all w_i(1+t)≤c to the sink. Moving any such source-side run to the sink costs at most t w_i extra on incoming edges, and saves at least that much. Thus an optimum with these decisions exists. At t=0 the threshold already realizes the lower bound.

[Local alternative](local.hpp). Keep only eligible runs. A merge of their L and F intervals obtains all needed b_ij even when almost all other runs are omitted. With other decisions fixed, the benefit of switching i on is

    w_i−c−t(w_i−b_ii) + t Σ_{j≠i}(b_ij+b_ji)x_j.

It is nondecreasing in the other decisions. Consequently simultaneous positive additions give at least the sum of their individual savings. After recalculation the same applies to simultaneous removals with negative benefit. Exhaust additions and then removals to reach a one-move optimum. The latter phase cannot create a new positive addition. A single simultaneous mix of both directions has no such monotonicity guarantee.

[Exact benchmark](cut.csv), checked on 6,000 small exhaustive cases. [Local results](local.csv), including 10,000 cases with every individual benefit checked directly. Policy 0 is the threshold, 1 additions, 2 mixed simultaneous changes, 3 additions then one removal pass, 4 the local optimum.

| c=16, t=2 | Retained | Internal runs | Changes | Score |
|---|---:|---:|---:|---:|
| Threshold | 26,567,574 | 755,015 | 4,894,667 | 48,437,148 |
| Add then remove once | 25,529,456 | 876,096 | 3,299,483 | 46,145,958 |
| Exhaust the two phases | 25,596,158 | 870,918 | 3,269,551 | 46,069,948 |
| Exact optimum | 24,702,232 | 947,655 | 2,844,157 | 45,553,026 |

The two passes recover 79.44% of the potential score improvement. This needs 1,647,756 eligible intervals and 2,351,166 ordered merge iterations giving 1,995,275 non-self overlaps. The full flow uses 392,657,168 residual arc scans. Even with free selection, in this price model one cannot remove 6% of the total control score. None of these prices is calibrated elapsed time. A formulation paying other prices, sharing across runs or escaping a per-retained-row cost can change the conclusion. This led to [padding](../dilate/STATE.md) and [unequal-width matching](../slice/STATE.md).

Run `bash research/synthesis/predict/replay.sh "$w"` with w prepared by [the fixture script](../diagonal/replay.sh).

# F26. From a fixed head to the last whole line

The [price list](TAIL-PRICES.md) picked an explicit continuation
descriptor, a simpler 64-byte loop, and their combination. All
three start at [Offset](BATCH.md). The [patch](tail_trial.py)
is applied after unpacking the pinned source into scratch. Every
changed algorithm is safe Rust. Keep the ordinary exact suffix,
all scalar fallbacks, selection, sealing, RLE1, original 128-byte
head and the CRC jump. The descriptor stores an absolute u32
byte position and u16 rounded span in addition to the exact
length. A slot of 136 bytes replaces one of 130. Maximum 16,384.
Holes have all three lengths and positions zero. No descriptor
points to uninitialized slack.

For each extended visit the caller already checked a global
destination capacity. The [continuation](tail_kernel.rs) obtains
a slice of the original tape from the end of the head through
the end of the rounded word. The last line can use initialized
padding. It never commits more than the exact length. A page can
write past the eventual committed prefix while inside this one
output interval. Every endpoint and byte remains checked.

## Test and count

The [expected deltas](results/f26/expected.json) are calculated
per block from unmodified Offset and the F24 trace. Compare
all old columns and the new columns at every block, in source
order. Include c00, the last of the eight independent chunks.
[Controls](results/f26/control-c00.jsonl) agree across all
four binaries. The [stock trace](results/f26/trace-c00.jsonl)
checks both source pins. In c00 25 of 343 accepted Programs
enter the fast path. The expected improvement over stock is
1.965% of read bytes and 0.923% of carryless products in these
Programs, including all refused alternatives. The ratios on
held Wikidata are 39.36% and 36.01%. Every candidate must match
them exactly.

In each build test all 16,371 head and span cases with all
255 positive continuation line counts. Refuse 16,258 clipped
destinations. Also check 1,357 page constructions, including
the full 510-action budget, and 452 prior terminal, capacity
and canary cases. Require all 425 malformed or perturbed streams,
every ordinary block in ten fixtures, the ten-worker direct path
and public fresh output to agree with the reference. See
[head checks](tail_edges.rs) and [validator](tail_counts.py).

## Layout and uncertainty

The [lowering](tail_lowering.py) checks every seed loop, insertion,
caller, exact suffix and CRC path as in [F23](PAGES.md).
[Preparation](tail_producer.py) covers real entries and loop
paths with and without a following head. Weight the deltas by
the [actual frequencies](results/f26/prepare.json) even on holes.
The [decision](tail_screen.py) charges the difference between
compiled and budgeted page savings, and setup above budget,
separately. No unexpected gain elsewhere cancels either overrun.
Held refers to the frozen split, D and J to the normal and
branch-aligned unobserved AOT layouts. All time columns here
are estimates in x4 ms, with no new timing evidence.

| D32Q | Page slots saved, forecast | Counted | Extra prep slots, budget | Counted | Increment | Stress total |
|---|---:|---:|---:|---:|---:|---:|
| D train | 968,755 | −41,711 | 87,830 | 158,165 | −0.01995 | −0.605 |
| J train | 968,755 | 139,204 | 87,830 | 316,330 | −0.01887 | −0.971 |
| D held | 912,005 | 20,033 | 87,800 | 158,505 | −0.01662 | −0.803 |
| J held | 912,005 | 247,971 | 87,800 | 317,010 | −0.01330 | −1.156 |

The [first screen](results/f26/d32q-static.json) rejects the
explicit fields alone. In D, the first continued line saves one
instruction, later paths cost three or four. In J the first
saves two or three, the later paths cost three through five.
J adds ten instructions per populated head in preparation, a
miss against five. The unchanged short groups need 61 and 63
slots. [Two D binaries](results/f26/d32q-d.json) pass every
block and case. The other checks and loop arms remain pending.

```sh
python3 "$p/tail_counts.py"
python3 "$p/tail_trial.py" --help
python3 "$p/tail_lowering.py" --arm Offset
python3 "$p/tail_lowering.py" --arm D32Q --layout D J
python3 "$p/tail_screen.py" --partial "$p/results/f26/d32q-routes.json"
```

The [remaining D32Q checks](results/f26/d32q-exact.json) pass in
both J configurations as well, including 376,152 actions and
68,857 head records on Wikidata. D32Q stops on cost in both
layouts.

### S64

The first extraction stopped with 42 of 131 paths. The S64 D
symbol ends in a jump to an earlier epilogue. The previous
adjacent-pair control-flow reader had skipped that last edge.
[Five small controls](tail_regression.py) check the correction.
All ten earlier reports matched fresh extractions, including
[all 1,310 page paths](results/f26/regression.txt). On D, fecae
returns to fec8c after feca9 installs success. All 89 previously
missing paths reach that edge.

The compiler still produced a two-line loop and a peeled odd
line. S64 therefore misses the single-step prediction on this
pair of builds. The [actual comparison](results/f26/s64-static.json)
preserves the 61/63 short path. In D it saves one instruction
per continued visit. J saves two on the one-line path, one
otherwise. The following table includes setup.

| S64 | Page slots saved, forecast | Counted | Extra prep slots | Increment | Stress total |
|---|---:|---:|---:|---:|---:|
| D train | 1,137,068 | 193,751 | 0 | −0.02027 | −0.652 |
| J train | 1,137,068 | 250,888 | 0 | −0.01756 | −1.016 |
| D held | 1,043,012 | 182,401 | 0 | −0.01825 | −0.848 |
| J held | 1,043,012 | 248,238 | 0 | −0.01511 | −1.201 |

The negative increments apply the 85% realization discount to
the original gross opportunity and the full page shortfall as
registered. Using the small net instruction count alone could
suggest a saving. The conservative rule asks for enough evidence
to withstand the overlap assumption.

### Combined descriptor and counted loop

The combined build misses as well. In D a one-line continuation
saves one instruction and longer visits save two. In J small
heads save one or two, and long entries save two to three,
but the ordinary eight-short path grows from 63 to 64. That
single instruction applies on every complete group and removes
most of the gain. The 136-byte records still cost five extra
instructions per populated head on D and ten on J.

| D32Q_S64 | Page slots saved, forecast | Counted | Extra prep slots, budget | Counted | Increment | Stress total |
|---|---:|---:|---:|---:|---:|---:|
| D train | 2,105,823 | 591,921 | 87,830 | 158,165 | −0.01940 | −0.674 |
| J train | 2,105,823 | 145,678 | 87,830 | 316,330 | −0.04800 | −1.084 |
| D held | 1,955,017 | 549,236 | 87,800 | 158,505 | −0.01831 | −0.870 |
| J held | 1,955,017 | 151,478 | 87,800 | 317,010 | −0.04486 | −1.267 |

All six unobserved [builds](results/f26/arms.jsonl) and
[paths](results/f26/routes.json) yield a negative increment
in the [complete static comparison](results/f26/static.json).
Best weaker held change was D32Q at −0.01662 ms. The forecast
interval was −0.06 to +0.06 ms. The point estimates and ranking
missed.

[All twelve correctness builds](results/f26/exact.json) pass
across ten streams, the boundary witnesses and all mutations.
The [decision](results/f26/decision.json) rejects all three.
[Reconciliation](tail_verify.py) matches every original static
cell. The final manifest adds the verified flags and computes
the combined advantage over the stronger single alternative in
each split and layout. None is positive. The first comparison
expected only a verification flag change and reported an extra
field. Explicitly recomputing the comparison term resolves it.
[Audit](results/f26/audit.txt) includes every held D/J estimate.
No i9 time or new submission.

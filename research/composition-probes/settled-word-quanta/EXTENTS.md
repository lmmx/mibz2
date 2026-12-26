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

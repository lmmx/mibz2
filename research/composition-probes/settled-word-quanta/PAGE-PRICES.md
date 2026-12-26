# F22. Keep the destination proof alive

All [50 estimates](results/f22/rank.tsv) are incremental to the
F18-corrected [Offset](BATCH.md) control. This prices a new use
of the maximum rounded write, present in every admitted Program.
F20's CRC close is a separate experiment. The [full accounts](results/f22/prices.json)
preserve old and new instruction, byte, cycle and branch terms.
[Independent arithmetic](page_audit.py) recovers the totals and
the [three choices](results/f22/choice.json). Use
`python3 "$p/page_prices.py"` then `python3 "$p/page_audit.py"`.

## What a saving must pay for

[Training](BOUNDS.md) has 765,666 continuing LONG exits. The
actual D loop reloads the last view base, compares and clamps,
forms the bound and checks it, forms the address and rebases
the output index. At most six slots are already priced for
clamp and rebase. Credit up to six when the same window can
continue. Recover 85% of their issue price centrally, charging
all new instructions. Four setup slots and one serial cycle
per borrow allow for computing the limit and keeping another
quantity live. Allow one relative position operation per
exit. Also allow eight operations on the uncommon true room
failure or rebase. A fresh mark needs an absolute position,
or two slots per view can prepare a relative bias. A non-u16
index is charged one additional operation at a third of group
or exit sites for retaining the unmasked register. This is
a risk allowance, with explicit sensitivity below.

A full-page grant reserves a worst-case rounded write per
remaining code plus 4,096. This removes a comparison and a
branch on an authorized continuing exit but adds a product
and dispatch, a separate loop body and its alignment. Use
0.6 of a branch miss per observed change, one in the high
case. If the window cannot fit, retain the old page code and
charge dispatch. No proposed gain assumes a block-sized read,
an additional decoder pass for free or a change to the exact
suffix. The last two rows of the ranking cost an extra pass
and an extra sum during construction even before introducing
any new branches.

For an extended LONG the external action count currently has
a load, a pointer recovery, a store to a spill and another
store through the pointer. Defer the count, pay four slots
per page plus one per insertion, and keep the individual
insertion guard. Alternatively, check a fixed span of 256
available marks. Retire the check and branch as well. Charge
ten setup and commit slots per page and two slots per action.
See [the mark bound](BOUNDS.md#stricter-proof-and-mark-capacity).

## Order and sensitivity

The removal ceiling is x4 wall ms before composition. New charges
are x1 CPU ms. Each gain is x4 wall ms against the same Offset
control, after composition. D and J coincide on these increments.
The weaker total starts from +0.682 ms against the default.
Stress discounts all removed costs 10% and raises all new costs
25%. Only the three bold rows advance.

| Design | Mechanism | Free ceiling | New cost | Gain D / J | Stress total J |
|---|---|---:|---:|---:|---:|
| **LB64** | Bias, deferred count | 0.3040 | 0.2263 | +0.1372 | −0.8047 |
| L64 | Absolute position, deferred count | 0.3040 | 0.2382 | +0.1331 | −0.8109 |
| **TB64** | Bias, 256-slot span | 0.3259 | 0.2965 | +0.1284 | −0.8244 |
| B64 | Bias only | 0.2601 | 0.1707 | +0.1254 | −0.8093 |
| **W64** | Reuse alone | 0.2601 | 0.1826 | +0.1212 | −0.8155 |

The six basic window sizes, six bias options and six full-page
preflights separate setup from the marker stream. Further options
change mark representation, turn off retention for only one exit
class, prove the output extent by a separate pass, price per-line
continuation and combine the cursor and window treatments. Keep
the top basic, cursor and separate proof. The retained-count
choice leads centrally. Its margin over the span is only 0.009 ms.
Zeroing the non-u16 register allowance [moves LH512 to first](results/f22/audit.txt)
at +0.148 ms. The frozen choice stays unchanged. None of the
stress totals yet argues for a production change.

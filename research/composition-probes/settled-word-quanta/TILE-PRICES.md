# F19. The cost of passing an exact interval to CRC

The control is the single-offset speller from F17, rebased to the
[feasible mixed CRC paths](WINDOWS.md). That code passes all exact
checks. Each proposed change is independent of the hardware
submission. The latter remains frozen at its original pin.

## Inputs and accounting

[All 50 costs in order](results/f19/rank.tsv), [itemized operations,
group counts and debits](results/f19/prices.json), [policy
choice](results/f19/choice.json), [second derivation](tile_audit.py)
and [audit results](results/f19/audit.txt). Every proposal uses
the training observations. No held data or cloud timings inform
selection.

```sh
python3 "$p/tile_prices.py"
python3 "$p/tile_audit.py"
```

The removal ceiling gives the old operations for free at three
instructions per core cycle with no charge for the change or
composition penalty. The central price recovers 85% of those slots.
It charges each new instruction, extra hot byte, serial cycle and
outcome change separately. An outcome change costs 0.6 of an archived
branch miss at 3.65 ns. The high case uses one miss per change.
There is no added credit for a smaller memory footprint or for
avoiding masked loads that are already charged as instructions.
Use the same 209,691,304-byte normalization and overall composition
adjustment before differencing against the F18 control. Stress
discounts all removals 10% and increases all additions 25%.

IDs 01–10 change mark layout, terminal lookahead or the way the
ranges are checked. 11–17 change the destination view. 18–21
move work between producer, mask and prefix. 22–25 use an actual
small seam followed by a full group, advancing idle lanes by
another 64 bytes. A zero remainder gives only 2,123 such opportunities.
A 1–16 byte seam looks more promising until the estimated cost of
97,131 outcome changes. 26–31 price unrolling, regular-loop
state and the zero case. 32–35 change closing. 36–42 combine
disjoint pieces of the interval proof. 43–50 combine the latter
with changes to closing. The table gives the eligibility flag
from the 90% window coverage requirement. Names describe each
alternative. The full JSON preserves each term in original units.

## Choice before building

| ID | Change | Free ceiling | New cost, x1 CPU ms | Increment D / J | Stress total, weaker |
|---|---|---:|---:|---:|---:|
| 48 | Pass four lanes through to the next tile | 0.2264 | 0.1974 | 0.0922 / 0.0922 | −0.8490 |
| 47 | Complete each marked tile via eight bytes | 0.2278 | 0.2114 | 0.0883 / 0.0883 | −0.8552 |
| 41 | Keep each original tile reduction | 0.1903 | 0.1764 | 0.0738 / 0.0738 | −0.8657 |

All three share a sentinel at the actual tile end, the 65,599-byte
window and the shifted power lookup. The lookahead has at most
five removable instructions per interior mark. Retain the actual
load of the next start. The two checked ranges have at most ten
removable instructions per mark. Keep five for the new indexes
and remaining order proof. A length n in [129,16384] followed by
r in [0,63] guarantees 1 ≤ n + r − 128 ≤ 16,319. Masking this
value to 14 bits leaves it unchanged. Factor 128 plus the masked
index is always available. Credit two checks, charge a mask.
Allow six instructions and eight extra bytes per tile for the
sentinel, sixteen instructions for borrowing the outer window and
four serial cycles for dispatch. No charge disappears on a block
that rejected the speller.

The 232 instructions at the end include the function return.
Credit at most 218 for removing the final 64-byte table reduction.
A compact close must still combine four polynomial lanes, compact
the high half and issue the final eight-byte reduction. Charge
61 instructions, 64 hot bytes and six serial cycles per marked
tile. Passing unreduced lanes between calls retains a final
close per Program. Charge 30 instructions, 128 bytes and three
cycles per marked tile, with a further 40 instructions per
unmarked tile and ten per block. These estimates differ by just
0.0039 ms. Count changes to the actual lowering and to the
product total before accepting either one.

All F19 forecasts hold. A change to closing by itself saves
at most 0.0184 ms. None of the seam mergers recovers its cost
and no design survives the common stress case. Take the highest
price per closing policy, including 41 as the unmodified-close
control. No change to the queue, replay pin or public API.

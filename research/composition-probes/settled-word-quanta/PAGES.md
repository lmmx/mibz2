# F23. Keeping a view across adjacent LONG exits

Use the same dictionary and CRC as [Offset](BATCH.md).
The [overlay](page_trial.py) replaces the outer loop of its grouped
page. Every short has a known width from 0 to 16. At most 255 shorts
can precede a LONG on a page. All of the 128-byte head, even when it
exceeds the true width, and any rounded continuation therefore fit
if the remaining destination is at least 4,096 plus the maximum
rounded LONG width. Keep that same guard and run the same groups.

## Arithmetic and bounds

[The window](page_window.rs) includes 65,536 bytes plus the
128-byte head margin. Start it either at the current destination
or at the last legal full window. A new run must start at an
offset at most 61,440. The last possible LONG after 255 maximum
shorts starts at 65,520. Every actual started short and LONG
offset fits u16. The end of a store, or the completed run, can
exceed 65,535. Keep the full result as usize across the test.
On exhaustion leave the window, use a new clamped view if the
original global output guard passes, or finish on the same exact
suffix as before. One path can finish an entire page without any
LONG. It has no intervening guard or cursor action.

* **W64** forms the full address and subtracts the tile start on a
  marked word. Writes the original action cursor in place.
* **LB64** starts with the original cursor and commits it when
  leaving the page loop. The clamped base can precede the tile
  start. Its wrapping 32-bit difference plus the proven offset
  equals the actual tile-relative position modulo 2³². The actual
  result is below 32,768 + 256 × 16,384, so this is exact.
* **TB64** additionally borrows a fixed 256-action suffix and
  uses a page-local index. Each earlier mark committed at least
  129 bytes before a 32 KiB closing test, hence at most 254
  marks at page entry. All pages hold at most 256 codes. There is
  room for all marks within the existing 510. Use the local u8
  only on an insertion, before the index can reach 256. Restore
  the full count before the exact suffix.

## Checks

[New cases](page_edges.rs) include empty edits, exact and
clamped ends, the maximum word, multiple rebases on one page,
a negative base bias, high offsets straddling 65,535, and 254
previous marks followed by up to 256 new ones. Compare mark
positions, widths, code, CRC and bytes independently. The
[second replay](page_counts.py) checks every event on every
block against Offset, admitting only five new window counters.
It also checks all original positions, lengths and digests on
the two source pins for [c01](results/f23/trace-c01.jsonl).

[Lowering](page_lowering.py) follows successful page paths,
including both ways of reaching the exact suffix, empty returns
and the price of entering a view. Each marked copy receives the
actual number of 64-byte lines from the [F21 histograms](BOUNDS.md).
The two checks of the same unconsumed tape prefix cannot disagree.
Both Wikidata splits have zero mid-page restarts at 64 KiB. The
screen rejects a nonzero count because it would require another
transition. Other inputs receive full correctness testing.
The exact suffix must match after relocation of calls, jumps and
RIP-relative accesses. The [increment](page_screen.py) separately
checks the CRC paths, insertions, seed work, surrounding emit loop
and every opportunity for a new call. No bonus above paper.

## Decision

[All twelve exactness checks](results/f23/exact.json) pass.
The same nine streams include Wikidata x4 and c07 through c01.
The independent tests cover 1,357 assignments, 14 window
rebases, 16,247 negative mark cases, the full 510-mark
combination and 425 mutations. Every output, CRC, refusal
and observed error agrees. The new counters agree with
the reconstruction of the original tape.

| Alternative | Small D / J | First marked D / J | Train increment | Held increment | Held total D / J | Held stress D / J |
|---|---:|---:|---:|---:|---:|---:|
| Offset | 48 / 49 | 96 / 100 | 0 | 0 | 0.706 / 0.463 | −0.756 / −1.115 |
| W64 | 39 / 43 | 79 / 83 | +0.12125 | +0.11889 | 0.825 / 0.582 | −0.654 / −1.012 |
| LB64 | 36 / 40 | 78 / 83 | +0.13723 | +0.13384 | 0.840 / 0.597 | −0.644 / −1.002 |
| TB64 | 39 / 42 | 84 / 88 | +0.12839 | +0.12522 | 0.831 / 0.588 | −0.663 / −1.021 |

The first two columns count instructions on a continuing
path through an initial LONG. Every all-short group still
costs 61 / 63 slots D / J. No new continuing call. The other
columns give x4 ms in the model. The ceilings bind in all
twelve [cells](results/f23/decision.json). The first two
columns and best weaker increment meet the forecasts.
LB64 leads in each layout and split. The fixed mark view
adds pressure. In both held layouts, LB64 removes 1,011,597 stack
references whereas TB64 adds 1,605,127 relative to Offset.
Keep LB64 as the lead for a future combined screen, subject
to a fresh compilation and accounting of shared work. A
negative stressed total remains in both layouts. No i9
time is inferred from these paths.

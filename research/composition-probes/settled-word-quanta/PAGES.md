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

The [first two D configurations](results/f23/w64-d.json)
match every input and case. The [first comparison](results/f23/w64-static.json)
on both layouts and [LB64 D](results/f23/lb64-d-static.json)
are provisional. Follow the [log](LOG.md) for completion.

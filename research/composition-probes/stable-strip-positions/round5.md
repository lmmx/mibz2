# Round 5 · keep both final orders

[32 prices](results/prices5/prices.md), [every term](results/prices5/ledger.json),
[ranking and scope](results/prices5/rank.tsv), [calculator](round5_prices.py).
Again estimate incremental on Q3. Preserve the original comparison
to the master pinned on entry. No change to the physical W1 pin.

## What differs from earlier proposals

- Astra W2 in [carried-facts](../carried-facts/price.py) paid for a
  bottom ordinal, 16 B ticket scatter, 8-wide extra lanes and all
  variable exits on an earlier flat queue. It stopped on price.
  D09 keeps an explicit ordinal as an alternative. D04 and D02 use
  the terminal neighbour itself as the traversal and physical
  1008/1024 addresses from P24. No bottom assignment pass. No
  target ticket ordinal. No planned Band array. Both can also
  omit AA addresses because the separately tested Q3 edit no longer
  depends on them. The earlier 8-wide padding alone looks poor
  here too. Charge the 32-wide extra traffic, exit decisions and
  pointer dependency. Keep Astra's original conclusion for W2.
- The 17 December L-order thin-run path had many band crossings,
  and the 20 December D5 fused **top** order still needed bottom
  assignment. These proposals issue exactly one link per retained
  row, plus initialized guarded over-writes, without a row pass
  to change order. Start from the same active elimination and no
  altered terminal tagging as in the December Schur experiment.
  Preserve the six named STOPs, anchor and destination-first tours.
- Further evidence terms include bottom ordinal, post-elimination,
  linked bottom, physical position, two-ended wire, direct wire,
  band crossing, cursor bias, queue address, interleave ranks,
  wire refill, bottom order, short bands, overlap stores, width
  bucket and guard rows.

## Pricing

P24–28 give the 392,872 active cells, 398,488 logical bands,
415,473 clipped runs and, per writer, actual exposure to guard
and range work and private branch approximations. Replace at
most 23.933M U per training slice. Use 826,786/398,488 times
the original 4.881 U/ns conversion. The alternative unit based on
26,368,392/13,042,101 is saved in the ledger. Composition scaling
and overlap are unchanged. The reference subtracts the paper
W1 and Q3 gains first. The original dense ordinal method, a
32-rank paired loop and the two 16-/32-rank choices are separate
from varying the data structure. Only buy distinct bodies.

- Pay the larger branch estimate per width, plus address and
  descriptor costs. P28 top assumes 60% warm and 40% cold,
  removing only the old node-read allowance. Read-side 12/16 B
  at 32 uses the measured 16-wide **difference** vs 8 B over
  the corresponding 32-wide charges. One SSE2 step writes
  four ranks in four instructions. Interleaving a replicated
  high half instead of zero-extension and OR is assigned a 55%
  chance of saving one, plus additional setup. Guard cost includes
  initialization at ten streams even for isolated training.
- Detailed issue priors in `standard` include top physical address,
  link, range and encoding and bottom unpack, bounds and advance.
  Reuse existing width and next on D04 ordinary nodes. Add one
  stamp store even for entries without metadata. Pay to recover
  each of the 6,519 rare addresses. Pay the observed refill plus
  19 instructions and .95 misses for each boundary, 25 extra
  instructions and 4 U per extension, .51 U per descriptor for
  dependence and .2 for remaining guard pressure. Retain the R4
  contingency for BM8 and additional movement at the producer.
  The cost of serial pointer dependence, call splitting, LLVM
  lowering and new live ranges is uncertain. The opposed 20%
  sensitivities straddle zero for all leaders.
- Replay in an empty path with
  `python3 -B "$P/round5_prices.py" "$W/new-prices5"`.

## Selection and decision

1. D04, moved live cells. The original cells supply the new
   representation directly. Price +.244748 ms. Preserve the
   original header length for configuring the dictionary.
2. D05 is a strict coverage subset of D04. Keep it as a
   **conditional** option only if D04's growth is independently
   decisive and a capacity guard can save more than its cost.
3. D02, 8 B records in otherwise dead tape space, +.155471 ms.
   This tests both an alternative to the moved arena and a
   narrower consumer. The other prefix tables, extra passes
   and enter-at-aligned-only variants cost more or save less.

Take the first and third. Use D05 only under its condition.
Before each, fix the hypothesis and checks for its exact layout.
Use [the protocol](screen.md), uncorrected U throughout because
the original strip copy remains. Require exact blocks on both
streams and layouts, exact RLE edits and failure states, and
byte-exact whole output and malformed responses. Expected
allocation differences must be separated from route, shape
and content in the tables. No new unsafe or allocation via
uninitialized capacity. Check both fresh and recycled storage.
Require lower training **bottom + seal + wire**, lower **middle**
and a held plan+finish ratio below .9985 in both D and J vs Q3.
Also report the entire original contrast, third stream, issue-only
and double misses. Keep misses. One comparison, no layout retries.

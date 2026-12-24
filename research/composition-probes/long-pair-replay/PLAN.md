# Two LONGs, one copy and one CRC action

Freeze before measuring the pairs. Claim `decoder-composition--long-pair-replay`.
Shipped default Open/BM8 at b48edda38aa1e0ad51d221862831153ac2708dcf.
Does an earlier contiguous spelling of two LONGs and the same zero, one or two short
codes in between replace enough dispatch *and* tile CRC to matter on a fresh call?

Unlike [per-code reuse](../code-keyed-rle1-crc-census/INVESTIGATION.md)
(dead ends row 121), one hit can remove the two LONG dispatches and absorb
the gap without a checksum boundary. Unlike the interior and suffix arms
[here](../../../docs/journal/2026-12-20-astra-codesign.md) it copies the
whole tuple. Keep #3979 (eaa10a73, expansion refusal) and #3919 (5d5a7473,
patches) out. The historical ideal-parts matrix is stale.

## Scope

Use bench/wikidata.json (SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915).
Capture actual successful direct Programs. First 117 in block order are calibration,
last 116 prediction. No tuning, predict STOP on both. Each ×4 copy starts over.
No timing, one census and one deterministic simulation with the same input,
45 minutes and 12 CPU minutes for research, no production edits, unsafe or queue.
Repair broken instruments before accepting any data. The ordinary PR checks apply.

Only accept complete same-page code tuples, both ends LONG (>16 bytes)
with no dictionary edit anywhere in the tuple. Never carry data across a block.
The existing edited-length pass, Program and scratch limits including 2n,
fallback, errors, output length, block and stream checks all remain mandatory.
Reconstruct entry states including count entries from the original codes,
check each edited spelling and terminal state, verify all output against
independent bzip2 and the replay CRC against production. Report short gaps,
lengths, reuse, page and actual 32 KiB CRC boundaries. No credit for RLE1,
construction, chase, first touch or the final block check.

## Gates

1. Give away every repeated tuple after its first sighting, including overlaps,
   with unbounded indexing, free lookup, copy, recognition and CRC. At 9 ns per
   LONG, 0.60 ns per short (rounded up from the [i9 split](../../../docs/journal/2026-12-22-long-visit-residual.md),
   round 4), and 0.061 ns per output byte (50.732 core-ms / 838,800,784, #3919
   BRIDGE historical direct CRC), divide saved work ×4 by 10 × 143.6 ms fresh.
   Extrapolate each split to 233 blocks by block count. This is an optimistic
   conditional screen, not a universal bound. If either split falls below 1%
   stop before any kernel. Retain an accounting simulation even on STOP.
2. Model a 1024-slot direct-mapped table of 24-byte descriptors, exact code key
   and arity, source offset, length and zero-seeded residue. Probe at LONG,
   install on a miss, consume hits greedily. A miss can refer to a future
   endpoint, so only reuse a committed source. Charge 0.5 ns recognition per
   visited LONG, 1 ns per probe, 0.01 ns per metadata byte read, written or
   cleared, 2 ns plus 0.061 ns/B per built residue, 1 ns plus 0.01 ns/B per
   hit copy, 3 ns per append and 3 ns per additional ordinary CRC span
   finalisation over the tiled control. Charge even a miss never reused.
   These are optimistic explicit assumptions, not timings. Require at least
   1% net on both splits as well. If both gates clear, freeze a separate
   paid kernel comparison before timing. No model result qualifies i9.

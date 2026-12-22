# Registered prediction (written and pushed before any timing run)

Question: can a pull-form literal-pair patch be fused into production wiring (`wire_fwd_flatq_u16_avx2`) for at most 0.325 ns per retained row on top of the 0.453 ns/row wiring (0.5 x S_m, the Rank-3 gate), including class acquisition, word composition and edge updates?

## The mechanism under test (class acquisition without a gather)

Production wiring writes, per sealed band, `edges[dst..dst+span]` from a slice of byte `a`'s increasing queue with one code for the whole band. The class of a successor row v (is its own band literal, and is its byte in B) is therefore a property of the *band that contains row v*, constant over `[dst, dst+span)`. It does not depend on any Psi value. So:

1. Wire the buckets of bytes in B before the buckets of bytes in A (the loop already passes `dst` and per-bucket cursors; only the bucket order changes).
2. While wiring a literal band of a byte in B, set the bits `[dst, dst+span)` in a bitset `isB` (m bits, 14 KB mean, L1-resident). Bit-range fills only: about one per band.
3. For each 8-wide chunk of a literal band of a byte in A, the successors v are already in a register (the widened queue slice). Class = one L1 bit gather on `isB`. No gather from `edges`, no class byte array.
4. Only for eligible lanes: masked gather of `edges[v]` (its target w and, because a literal code is the byte, byte(v)), then an arithmetic pair code `P0 + ia[a]*64 + ib[byte(v)]` (two 256-entry byte tables, no dictionary, no minting), blend, store.
5. Liveness: only rows in B-literal bands can die, so the 8-lane chase anchors are drawn from rows with `isB = 0`; no dead bitmap is written. The start row's `isB` bit is cleared.

Difference from #3869 (drop composition): that writer tests every literal row against a dynamic property of the target (its link already final and short), reads `edges[t]` for every test (3.04 tests per absorption) and mints pair codes. This one decides eligibility from a static byte partition and a band-level bitset, reads `edges[v]` only for rows already known eligible (2.09 candidates per removal), and has no minting. Paid work avoided: the per-candidate `edges[t]` gather and the code lookup. Paid work kept: one bit gather per candidate, one `edges[v]` gather per removal.

## Numbers fixed before timing

Data (no timing): held-out cut with the frozen train partition is 19.69% unconstrained, 19.69% with |A| <= 64 and |B| <= 64 (|A| = 43), 19.48% at 32 + 32, 19.22% at 16 + 48. Candidates (literal rows with byte in A): 41.1% of m, 2.09 per removal.

Prediction of incremental cost over the replica's production-style wiring, scaled by 0.453 ns/row (VM ratio times the i9 anchor, the atlas method):
- point estimate **0.33 ns per retained row**, plausible range 0.25 to 0.50:
  bitset build about 0.05, candidate bit gather about 0.09 (41% of rows at about 0.23 ns), eligible work about 0.18 (19.7% of rows at about 0.9 ns: masked gather, byte-table lookup, blend), no dead-bit writes.
- That sits on the gate. A reading above 0.325 fails it; above 0.65 kills the family.
- Reduction on the 3,532-block distinct corpus: within 2 points of Wikidata x1 (17.7% to 21.7%).
- Exactness: 100% of blocks, three start rows each, byte-for-byte.

Decision rule (frozen): queue an i9 kernel only if the replica's incremental cost is at most 0.325 ns/row AND the distinct-corpus cut is at least 17% AND the consumer-side check below leaves a net of at least 2 ms wall. Otherwise STOP and record the remaining cost.

Net bound, in the atlas unit (wall = net x 0.416, 1 ns per retained row = 11.05 ms wall at x4, 10 threads): saving 0.663 ns/row at a 19.69% cut. At 0.325 incremental, net 0.338 ns/row = 3.7 ms wall (3.7%). At 0.45, 2.3 ms. Even a free construction is 7.3 ms wall, below the 15.25 ms gap.

Unpriced consumer-side risk (not measurable in this harness): each eliminated pair turns one literal row into one two-byte inline row. If an inline visit costs x ns more than a literal visit in spelling, the net falls by 0.197 x ns per row (x = 0.5 would cost 0.1).

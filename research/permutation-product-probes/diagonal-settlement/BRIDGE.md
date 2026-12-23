# Integration follow-up after the 0.9240 diagnostic

The frozen local ratio (14368ee46) asks for integration analysis. The first
reference checked the endpoint partition using dense Ψ and an edit vector
indexed by all n rows. It did **not** locate edits in retained words. That
dense array cannot be the paid bridge. Use one of the two allowed repairs
for the missing coordinates. No new timing, input, classifier or training.

Replay the exact same fixture to check this repair. Starting from each count
row x, repeatedly locate the containing L strip. If there is one, its LF
translation steps back a byte. Stop at the first retained row, or decline
after 4096 steps per hit or 65536 per block. Decline also for 4096 or more
hits. Deduct the prefix of deleted rows for the retained coordinate. Compare
each (row,offset) and the emitted word against the independent dense tour.
For every accepted block charge all binary probes and LF translations, the
affected words copied once per touched row and the dictionary slots needed
if edits are applied after seal, as in src/open/interval_rle.rs. Check the
head guard separately. Failure of any coordinate stops the bridge. Price only
mapped terms, state the remaining break-even condition explicitly. Leave
unpriced terms open, do not infer a paid gain from a partial sum.

## Second and final repair

The LF lift returned 228/233 and exhausted the 65536-hop cap on blocks
22, 116, 315, 344, 409. Its 19,342,196 extra comparisons on the completed
blocks exclude the five refusals (their probe column was only set on success).
The reported hops include all attempts. Keep that result unchanged.

Instead of walking to the start of the word, address its **end** through
the thin queue. If x is retained, patch its own offset zero. Otherwise
find the first thin edge reached going forward. Its final occurrence rank
in the concatenated thin queues is a key into the monotone Band.end array
(src/open.rs wire_fwd_edges_plain). The containing band gives both source
rank and raw word length, so offset = length minus forward distance. No
inverse table of m rows on the paid path. Compare the exact coordinate and
word against the same oracle using maximal consecutive equal-length
translations as an oracle partition (any subdivision gives the same answer).
Count actual rank probes separately from synthetic band probes. Charge a
conservative ceil(log2(actual bands+1)) per such lookup from the cost map.
Same caps, fallback, no timing. Check each successful hit and the head guard.

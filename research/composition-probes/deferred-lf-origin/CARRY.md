# Store a future LF code where the byte used to be

The first build (v1a) got .96 times dated32 CPU overall but took
1.027 and 1.001 times dated16 to construct random and records.
It missed the training rule. In the direct hot loop (2a7ab, 2a7af,
2aa10 and 2aa16) the selected byte is spilled and reloaded to address
a second dependent read of the cursor. The loop does more stack work
than dated32 even though a full column and reread have gone away.

Next use a 16-bit advancing LF code as the *only* MTF payload. The
list is a permutation of alphabet positions. Exactly one code per
position is live. The one at the head is the next code to write.
When a run extends it, advance the head only. At a tile boundary pack
the 256 live names and assign their new page codes, in unchanged
recency order. Recover letter counts using only these final cursors.
Delay mapping alphabet positions to bytes until the page directory
gets its final origins. If two active names have the same byte, take
the exact prior construction. This is also an exact check on the
injectivity premise without a per-row guard.

Same inputs, rivals, order, cost boundary and decision. Freeze before
timing. This uses the first of the two allowed structural repairs.

## Last repair for the training boundary

c1 passed both construction tests, .912/.901 on random and
.935/.956 on records. Combined CPU on random was 1.00457 against
dated32 and .99340 against dated16. Keep the former miss with all
rows, including the 126 ms direct sample. There is no new trial of
that build.

The generated hot path still passes through three separate seams
on every literal. The chronology counter spills to [rsp+0x160] and
the symbol span and output cursor are tracked separately. Process
a single intersection of one 64-move group, a contiguous compact
symbol span and a source tile, stopping at digits. Keep the group
index fixed. Its recency rotation and compaction are now outside
the loop. No additional tape. Same comparisons and limits.

## g1 clears training

The grouped candidate passed all four point comparisons for construction
and both combined tests. Build CPU ratios to dated32 and dated16 were
.732 and .770 on random and .663 and .741 on records. Combined CPU
ratios were .737 and .745, then .847 and .959. The records interval is
wide (including round 11's 135 ms). All rows stand. Freeze this exact
executable, SHA-256 0219d4d664622b7718bb648cd7add058e72b0e7660fde4dead39df80e7dea60a.
See data/g1-sources.sha256 for the staged sources. Continue to
the registered 20-pair held-out grid with the identical binary.

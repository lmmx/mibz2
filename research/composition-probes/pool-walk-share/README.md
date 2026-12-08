# Where in the pool's decode does the 16 ms sit? (existing traces only)

Investigation `decoder-composition--pool-walk-share`, lead 0 of `frontier/claims/decoder-composition.toml`.
8 December 2026. **No new timing, no i9 run, no pool intervention**: a re-analysis of three
frozen i9 bundles, made while the admission-window diagnosis (lead 0a, #2819) holds the
workstation. It does not assume that diagnosis's answer, and it does not overlap the per-block
held-bytes regression of `decoder-composition--pooltrace-wait-attribution`.

**Standing:** derived from existing i9 receipts; numbers are medians over the recorded rounds of
the traced arms unless stated. Correlations across rounds are observational, not paired
interventions. Nothing here is a speedup claim.

## Inputs

| bundle (evidence branch) | sha256 | arms used |
|---|---|---|
| `oracle-crossing-pooltrace/run-20261207T094420Z.tar.gz` | f1e50115…a6d7da | PCa0nL, PCa0nLt (9 pool workers) |
| `oracle-crossing-pool8/run-20261207T103622Z.tar.gz` | 3b123857…d323d4 | PCa0nL(t), P8Ca0nL(t) (9 and 8 pool workers) |
| `oracle-crossing-timeline/run-20261207T090829Z.tar.gz` | cb5c1741…d74b5204 | Ca0nL(t) (stream decoder, real scanning), SCa0nL(t) (faithful floor) |

`analyse.py PT_DIR POOL8_DIR TIMELINE_DIR` reproduces `findings.tsv` from the extracted bundles. The walk is `c_timed.replay_walk_ns`, summed wall of `lanes::walk`
in every Open block (`src/open.rs` around line 950); the edge copy is `replay_edge_copy_ns`; the
post-Huffman decode is the workers' `DecodeStart` to `DecodeEnd`; "the rest" is the difference
(MTF and run records, RLE1, CRC and glue). All arms decode the same 1,724 blocks with the same
kernel at 4.905 GHz; the per-block CPU correlates 0.985 to 0.989 between layouts by block index,
so the indices are the same blocks.

## Results

**1. The walk holds 85% of the pool's excess.** Post-Huffman decode, summed over workers:

| | pool, 9 workers | pool, 8 | stream | floor |
|---|---|---|---|---|
| post-Huffman decode ms | 719.5 | 649.1 | 561.7 | 597.0 |
| Open walk ms | 464.5 | 399.2 | 329.9 | 348.8 |
| edge copy ms | 5.9 | 4.5 | 4.4 | 5.3 |
| the rest ms | 251.5 | 243.6 | 227.6 | 240.6 |
| DRAM reads / writes GB per decode | 1.679 / 1.024 | 1.439 / 0.821 | 0.785 / 0.237 | 1.009 / 0.260 |
| finished blocks held for delivery, time-mean | 10.7 | 8.0 | 3.4 | 9.3 |

Pool (9) minus stream: +157.8 core-ms, of which the walk +134.7 (85%), the rest +23.9 (15%), the
edge copy +1.5. The 932 blocks that take the walk carry all of it (the 792 small blocks are
cheaper in the pool, 1.9 against 3.9 ms).

**2. The ceiling, in ms of the 16.** The pool's workers are saturated (96.9 ms of work each in a
101 ms wall), so summed core-ms divided by nine is wall. If every block's post-Huffman decode ran
at the stream decoder's rate, the pool would save at most **17.5 ms**: **15.0 ms from the walk**,
2.7 ms from the rest. That is the whole gap (about 16 ms) and no more: no change elsewhere in the
post-Huffman decode can close it, and Huffman reading (149.7 summed ms, the same cost the stream's
scanner pays, 145.5) is not where it is.

**3. Across rounds the walk moves with DRAM traffic and with the wall.** Nine workers, 24 rounds:
corr(walk, DRAM writes) 0.97 traced and 0.99 untraced; corr(walk, wall) 0.97 and 0.98. Eight
workers: 0.86 to 0.89. Observational, so not a cause; but whatever sets the pool's wall from
round to round acts through the walk, and the walk and the traffic go together.

**4. The excess is a property of conditions, not of the blocks.** Per block, the pool's CPU over
the stream's has median 1.227 (p10 1.098, p90 1.507) at nine workers. Block identity explains
only 33% of its variance across rounds (43% at eight; 72% for the floor, whose ratio is near 1),
and a block's ratio is uncorrelated with its size (r = −0.01). A content-shaped change to the
walk for particular blocks cannot recover it; what recovers it changes the conditions every
walk runs in.

**5. The extra traffic is about one write-back and one re-read of the whole output.** Output is
0.839 GB. The stream decoder and the floor write almost nothing beyond their 0.24 to 0.26 GB
baseline: their output never leaves cache before it is folded and its buffer reused. The pool
writes +0.787 GB more (0.94 of the output) and reads +0.894 GB more (1.07 of it). Eight workers:
+0.583 and +0.654. This is arithmetic agreement, not attribution: the socket counters cannot say
which lines they were.

**6. A counterexample to "finished blocks waiting" as the sole driver.** The floor holds **more**
finished undelivered blocks than the eight-worker pool (9.3 against 8.0, time-mean) and pays
**no** output write-back (+0.02 GB writes over the stream) and only +19.0 ms of walk; the
eight-worker pool pays +0.58 GB and +69.3 ms. So the count of blocks held, by itself, does not
decide the traffic. Whatever separates the pool from the floor at equal held count is still
needed. The pool's workers also stream each block's compressed input and write its Huffman
symbols (below) on the cores that then walk; the floor does neither. Also note that across rounds
the held count correlates 0.88 with the walk, and a slow walk makes blocks queue behind it, so a
regression of decode time on bytes held must separate that reverse direction.

**7. Symbol storage retained into the walk: a bound.** `decode_owned` already hands the symbol
buffer back before the walk (`src/lib.rs`, `take(n, std::mem::take(&mut b.syms))` before
`invert_runs`), so nothing reads it during Open; what remains is cache footprint. Wikidata x4 has
99,917,196 symbols per decode (4 × 24,979,299, `run-streak-swar-parse/census.json`), 0.200 GB
as `u16`, at most about 214 KB per Open block. Even if every symbol line were written back and
re-read on every block, that is at most 0.20 GB of writes, **at most 25% of the pool's +0.787 GB
write excess**, and at most nine buffers of about 214 KB (1.9 MB, under 10% of the 20 MB L3)
live at once. A handoff that keeps symbols out of memory (chunk-fused Huffman to MTF to run
records, `research/fused-scan-mtf/` V1, never integrated in the pool) can therefore act on the
pool's traffic only through footprint. It is worth its prototype only if the conditions in 4
to 6 turn out to be a capacity effect; on its own it cannot explain the excess.

## A hypothesis, labelled, with a frozen prediction for the diagnosis

Hypothesis (not established): the pool's live footprint per walk (output in flight and held, plus
the Huffman input and symbol lines on the same cores) sits near the L3's capacity, so output lines
are evicted before they are folded and reused; small changes then move traffic a lot. It agrees
with every existing intervention: eight workers less traffic (#2717 pool8), writer-affine recycling
picking an older buffer more traffic (#2807), gating with read-ahead (more symbols buffered)
more traffic (#2812). It also has to explain the floor (6), which it does only if the pool's
per-core Huffman input and symbols are the margin.

Frozen before the admission-window receipt (#2819) is read, as a check on this record, not on
that run's own rule: across its windows at nine workers, (a) the summed walk and DRAM writes move
together (rank correlation over the four windows at least 0.8); (b) at a window where DRAM writes
fall to 0.5 GB per decode or less, the walk's excess over 329.9 ms falls by at least half. If (a)
fails, the walk's inflation is not set by output traffic and this record's hypothesis is wrong.

## What it leaves for others

- The operation is the **Open walk under the pool's conditions**: 15.0 of the 16 ms at most;
  every lead 0 bet should report what it does to the summed walk, not only to wall and traffic.
- Bets on the rest (MTF/run records, RLE1, CRC) are capped at 2.7 ms; bets on symbol storage
  alone at 25% of the excess writes.
- The floor (6) is the comparison any wait or footprint explanation has to pass.

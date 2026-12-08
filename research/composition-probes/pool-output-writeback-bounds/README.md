# Where the pool's excess sits, and what it is not (lead 0, existing evidence only)

Investigation `decoder-composition--pool-output-writeback-bounds`, 8 December 2026. Accounting over
three existing i9 bundles and an exact block census. No workstation slot, no pool intervention, no
speedup claimed. It does not assume or pre-empt lead 0a's diagnosis (`pool-admission-window`); it
rules some readings in and out before that receipt lands.

## Sources

| bundle (evidence branch) | SHA-256 | pin |
|---|---|---|
| `oracle-crossing-timeline/run-20261207T090829Z.tar.gz` | `cb5c1741d74b5204d3ebf88fc4e7ae77a5556d8d22045f6926abdb755b06d976` | fa25974a |
| `oracle-crossing-pooltrace/run-20261207T094420Z.tar.gz` | `f1e501158a5cdd863af2c119d6055c97a69fdc2b7f59fadb65b38c43aca6d7da` | ba6faa7d |
| `oracle-crossing-pool8/run-20261207T103622Z.tar.gz` | `3b123857f4f2b56bbdb8024cadd83637eacac1bf5de1b4bac724d00212d323d4` | 7e477d58 |

pooltrace's pin is ineligible for a formal verdict (formatting-only CI failure; brief, lead 0); it
is used here as a replicate of pool8's nine-worker arm, which it matches on every quantity below.

`blocks_x4.tsv`: each of the 1,724 Wikidata x4 blocks' decoded bytes and Huffman symbol bytes, in
stream order, from `block_sizes.rs` (copy into `examples/` and run
`cargo run --release --example block_sizes -- wikidata.bz2 --x4`; it asserts its output equals
`mibz2::decode`'s). Corpus built by `bench/wikidata.py build` from the `bench-data` windows,
SHA-256 checked. Totals: 838,800,784 decoded bytes; 932 blocks of 64 KiB or more hold all but
35,568 of them; Huffman symbols 199,834,392 B (matches the 26 November census).

`analyse.py EVIDENCE_DIR` prints `measured.tsv`. Every arm's figure is the median over its 12 rounds.

## Results

### 1. The excess is in the walk

Traced decode time per block (DecodeStart to DecodeEnd, summed over workers), split with the run's own
`c_timed` walk counter:

| arm | decode | replayed walk | edge copy | rest (front, RLE1, CRC) | active decoders |
|---|---|---|---|---|---|
| floor SCa0nL (8 workers, scanning supplied) | 597.0 | 348.8 | 5.4 | 242.9 | 7.66 |
| stream Ca0nL (real serial scanning) | 561.7 | 329.9 | 4.4 | 227.4 | 3.81 |
| pool PCa0nL, nine workers (pool8) | 720.0 | 464.4 | 5.9 | 249.7 | 7.33 |
| pool P8Ca0nL, eight workers | 649.1 | 399.2 | 4.5 | 245.4 | 6.48 |

Against the stream decoder the nine-worker pool's excess is +158 core-ms, of which the walk is +134
(85%) and everything else +24. Against the floor, which runs as many decoders at once, the rest is
equal (249.7 against 242.9) and the whole excess is in the walk (+116). The ninth worker's
+71 core-ms is +65 in the walk.

**Bound:** at nine workers, the stages outside the walk carry at most about 24/9 = 2.7 ms of the
16 ms per worker, and against the equal-concurrency floor under 1 ms. A change confined to Huffman
reading, the symbol buffer, MTF/RLE2 or RLE1/CRC can recover at most that much, unless it also
changes what the walk meets in memory. The walk carries about 15 ms per worker.

### 2. The extra DRAM writes are (almost all) output lines

| arm | IMC reads GB | IMC writes GB |
|---|---|---|
| floor SCa0nL | 1.035 | 0.277 |
| stream Ca0nL | 0.781 | 0.232 |
| pool, nine (pool8) | 1.651 | 1.006 |
| pool, eight | 1.407 | 0.798 |

Every arm dirties the same families per decode: 0.839 GB of output (the walk, then RLE1 in place on
the same lines), 0.200 GB of Huffman symbols, about 0.134 GB of run records (the bundle's M store,
33,508,597 B per 431 blocks, times four), and small scratch. The stream decoder writes back 0.232 GB,
about the symbol volume alone: almost no output line reaches DRAM there. The pool writes back
1.006 GB, 0.77 GB more than the stream and 0.73 GB more than the floor, which is 87 to 92% of the
output volume. Symbols and run records together are 0.33 GB. So unless the walk's per-block scratch
is being dirtied and written back at more than about 0.4 GB a decode (not measured; its footprint
is small beside the output), at least 0.67 GB of the pool's write-back is output, against at most
0.23 GB in the stream. The reads rise by a similar 0.62 to 0.87 GB, consistent with those lines
coming back (write-allocate or the consumer's read); the counters cannot say which.

### 3. Counterexample: waiting bytes do not separate the pool from the floor

Time-averaged over each traced decode (first DecodeStart to last Taken), with block sizes from the census:

| arm | output MiB finished and waiting | blocks waiting (of them full) | output MiB under decode | IMC writes GB |
|---|---|---|---|---|
| floor SCa0nL | 1.58 | 9.29 (1.84) | 6.55 | 0.277 |
| pool, nine (pool8) | 1.78 | 10.65 (2.08) | 6.27 | 1.006 |
| pool, nine (pooltrace) | 1.84 | 10.79 (2.15) | 6.26 | 0.998 |
| pool, eight | 0.99 | 7.99 (1.16) | 5.54 | 0.798 |

The floor holds as many finished bytes waiting for delivery as the pool (1.58 against 1.78 MiB),
as many under decode (6.55 against 6.27 MiB) and as many decoders active (7.66 against 7.33), yet
writes back 0.73 GB less. At these levels neither waiting bytes nor concurrency, as counted, is what
puts output lines in DRAM. The "10.5 held blocks" of the pooltrace findings are mostly runts: 46% of
Wikidata x4's blocks are under 1.2 KiB, interleaved with the full ones, and only about two full
blocks (under 2 MiB, a tenth of the 20 MiB L3) wait at any time. Within the pool the eight-worker arm
holds less and writes less, but that comparison also moves the decoder count (the reason for 0a's
fixed-worker window sweep). What the pool does that the floor does not: each worker reads its own
Huffman symbols (1.5 workers at a time on average), taking an output buffer before it does, and every
block, runts included, takes a pooled output buffer.

### 4. Bound: the stream decoder's recycling policy would not remove it

The pool hands every candidate a pooled output buffer when it takes its job; the stream decoder pools
only blocks of 64 KiB or more and takes the buffer after the front (`src/parallel.rs`
`POOLED_FROM`). Replaying each traced round's order of takes and returns through a LIFO free list
reproduces the pool's own count of fresh buffers exactly (36 at nine workers, 32 at eight, every
round). Counting full-block output written into a buffer released more than T MiB of decoded output
earlier:

| arm | policy | > 4 MiB | > 8 MiB | > 16 MiB |
|---|---|---|---|---|
| pool, nine (pool8) | pool's own | 0.358 GB | 0.167 | 0.108 |
| pool, nine (pool8) | stream's | 0.155 | 0.108 | 0.086 |
| floor SCa0nL | stream's own | 0.170 | 0.086 | 0.068 |

On the pool's own trace the stream's policy moves 0.06 to 0.20 GB of output out of the long-reuse
class: at most about a quarter of the 0.73 to 0.77 GB write excess, and that only if every such byte
were written back and every other one were not. It is a cheap change, but it cannot be the main term.
(The replay holds the trace's timing fixed; a different policy might move the timing too.)

### 5. Counterexample: direct placement cannot remove this traffic under lending

Direct placement writes each block at its final offset in one destination, so every output line it
dirties is distinct: 838.8 MB, 13.1 million lines, of which at most the 20 MiB L3 can still be cached
when the decode ends. It must therefore write back at least 0.82 GB per decode, plus first-touch faults
on a fresh destination. The floor writes back 0.277 GB in all, because recycled buffers are
re-dirtied while still cached. So direct placement cannot reach the floor's traffic and at best
matches the pool's present output write-back (at least 0.67 GB); in the lending cell it removes no
part of the 16 ms by traffic. It stays a candidate only for an API whose destination must hold the
whole output anyway (a bulk `decode_into`), a different cell. For the same reason, earning final
offsets without a second decode buys nothing in this cell.

## What this leaves for the others

- About 15 of the 16 ms per worker is in the replayed walk, at the same concurrency as the floor.
- About 0.7 GB of output lines a decode reach DRAM in the pool and almost none in the floor or the
  stream decoder; held bytes, bytes under decode and decoder count are alike between the pool and the
  floor. 0a's window sweep varies held bytes at fixed workers: by result 3, held output bytes at the
  default window are already near the floor's, so a sweep that moves them little and moves traffic a
  lot would point elsewhere.
- Untested differences between the pool and the floor that remain candidates: Huffman reading on the
  decoding cores (its input and dirty symbol lines on the same L2 and L3 slices as the walk), the
  output buffer taken before Huffman reading, and which core last held a recycled buffer.
- Ruled out or bounded: stage-local changes outside the walk (at most 2.7 ms); the stream's recycling
  policy (at most about a quarter of the write excess); direct placement as a traffic remedy under
  lending (none).

Standing: accounting over measured counters and traced timelines at named pins; the ms figures are
per-worker shares of summed time, not a measured wall change. The gap is unchanged by this record.

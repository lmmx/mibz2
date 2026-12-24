# What the one-thread decoder pays to zero its scratch again after every small block

Investigation `decoder-composition--calling-thread-scratch-zeroing`, 24 December 2026, from master `01bde85c`.
Exploratory: nothing here changes `src/` or a default.

## Why this and not Pass 1

The question brought here was Pass 1 on the routes #3940 leaves out. Two investigations had just answered it: #3994 (held;
pooled, streaming and one-thread routes, with an i9 run to come) and #3989 (STOP, STOP at its own 0.97 bar). This one does
not repeat them. It takes a separate piece of repeated work that #3989 noticed on the one-thread route and did not price.

`decode_block_compact` inverts each block into `Scratch::ll`. The kernels end by cutting that buffer to the block's rows, and
start by growing it to `n + 16` with zeros. After a small block, the next large one zeroes about 900 KB which it then
overwrites. The pool and the stream decoder already avoid this (`POOLED_FROM`: small blocks never shorten a large buffer).

## Rule (written before any timing)

**Change.** Blocks under 64 KiB of rows (or of symbols, on the column route) use a second scratch buffer. Safe Rust.

**Arms.** One binary, a run-time switch, alternating order, one pinned CPU. Routes: `decode` (fresh output) and
`BzReader::new` read through 256 KiB buffers (recycled output).

**Inputs.** Wikidata x1, and `c03` and `c04`: the first 12 MiB of those chunks of `bench-data:prefix/wikidata-20261214`, cut to whole
blocks by `examples/windows`. Neither was used by #3940, #3989 or #3994.

- **Material** if the paired wall ratio's upper 95% bound is below 0.98 on x1 and below 1 on both held-out chunks, on the reader.
  Then: a separate change to `src/` for ordinary review and acceptance.
- **STOP** otherwise. One repeat is allowed only if an interval is wider than 4%, and it is then judged alone.
- **Guards:** same bytes everywhere; `text`, `runs`, `pattern`, `random` not wholly above 1; peak RSS up by at most 128 KiB.

**Predictions.** Bytes zeroed: about 180 MB of 210 MB on x1, 20 to 40 MB on each held-out chunk. At 10 to 20 GB/s that is 9 to
18 ms: 0.95 to 0.98 on x1 and 0.99 to 1.00 on the held-out chunks.

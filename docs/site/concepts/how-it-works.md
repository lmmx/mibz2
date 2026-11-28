---
description: "mibz2's scanner thread, its workers, run-compressed inversion, and the multi-chain inverse BWT."
---

# How it works

## Threads

- **The scanner.** One thread reads each block's header and Huffman-coded symbols in
  order. This is the one sequential phase: a block's end is known only once its symbols
  are read. It finds blocks exactly, not by searching for the block magic, so a magic
  inside a block's data is never taken for a block. It is roughly a tenth of a decode on
  well-compressed text, more on poorly compressible data.
- **The workers.** Each worker finishes a block: move-to-front (emitting run records on
  compressible blocks), the inverse BWT, RLE1 (undone in place on the worker's output
  buffer) and the block CRC.
- **The reader** takes the blocks in order. A block's error reaches the reader only once
  every block before it has been read.
- **Memory is bounded:** at most `slots` blocks are in flight (`SLOTS_PER_THREAD = 4`
  per thread by default in `decode_parallel` and `BzReader::parallel`, scaled to the
  active teams or trimmed workers when a plan uses fewer), and buffers are reused from
  block to block. Plain workers also cap decoded bytes waiting unread for the reader at
  `READY_BYTES` (12 MiB), holding the scanner and workers within `threads + 2` blocks
  ahead of the reader past that cap and bounding the recycled output pool in bytes so
  high-expansion run-only blocks cannot inflate peak memory.

With one thread, the same phases run in order on the calling thread. With multiple
threads, `Plan::for_threads` decides whether to run independent workers (a block each) or
cooperative teams sharing a block's table on larger machines where independent tables
would spill out of L3 cache.

## The walk

The inverse BWT is a chain of dependent loads: each step's row is the previous step's
load. A plain walk keeps one load in flight. mibz2 uses two complementary routes behind
`bwt::InverseBwt`, chosen per block:

**Run-compressed inversion (the default on compressible blocks).** On blocks with few
distinct symbols, move-to-front emits compact run records directly instead of expanding a
full per-row T-vector:

- On the calling thread (`decode`, `BzReader::new`, `decode_blocks`) and on parallel
  workers below 8 threads, mibz2 uses `bwt::Cells` (Rauzy–Veech induction over run
  records under a bounded admission gate).
- From 8 workers (`LAZY_FROM_THREADS`), workers switch to `bwt::OpenCells`: the
  open-return kernel eliminates thick whole-strip runs as an interval exchange and walks
  the smaller retained permutation (from both ends on large blocks via XOR links), falling
  back to `bwt::LazyCells` (lazy letter slots) on denser run blocks.

**Multi-chain T-vector fallback (`bwt::Segmented`).** Every block that `Cells` or
`OpenCells` does not admit — such as random bytes or dense binary records — falls back to
a full T-vector walked with memory-level parallelism
([Why 32 couriers beat one](couriers.md) explains why, and where it stops paying).
`Segmented` uses a backward LF pass (`walk_back_room`) where it fits and
`walk_segments_room` otherwise:

- 512 pseudo-random rows, the walk's first among them, are segment starts;
- each start is flagged in its own T-vector entry, which ends the segment before it;
- 32 lanes walk segments in lockstep, each taking the next segment when its own ends,
  and each lane's next entry is prefetched as soon as its row is known;
- the lanes step in passes of `room` rounds, `room` the fewest bytes any lane's buffer has
  spare, each byte written at its lane's base plus the pass's offset, so a step has no
  pointer store or buffer-end test (after libsais's chain decode,
  [#37](https://github.com/lmmx/mibz2/pull/37));
- the segments are joined in order.

Both routes match the plain walk on every block, lists of several cycles included. Flags
are cleared before a segmented walk returns, and blocks under 64 KiB are walked plainly.
Every kernel sits behind `bwt::InverseBwt` (`Cells`, `OpenCells`, `LazyCells`,
`Segmented`, `Plain`, and `Cooperative<K>` for multi-thread teams), so any walk can be
swapped and timed as part of the whole decoder.

## Kernels

`Kernels::detect()` chooses at run time: AVX2 (with BMI1) for move-to-front, RLE1 and
run-record generation, and PCLMULQDQ (with SSE4.1 and SSSE3) for the CRC. Each has a
scalar twin, used on any other CPU and on aarch64 (`Kernels::scalar()`), and
`Kernels::restrict` safely disables individual features. Both run-compressed inversion and
the multi-chain walk are portable scalar Rust, so their gains hold on any CPU.

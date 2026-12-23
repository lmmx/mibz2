# The whole-block pool over any `Read` (`stream-source-pool`)

Investigation `decoder-composition--stream-source-pool`, mechanism `chunked-source-whole-block-pool`.
Base: `origin/master` 0164e72d (0.5.35). Code: `src/pooled/stream_pool.rs` (feature `stream-pool`, off by default,
`#![forbid(unsafe_code)]`), `Scanner::at_block`/`accept` in `src/stream.rs`, `examples/stream_pool.rs`.

## Question

`BzReader::parallel` (files, pipes, sockets) puts one serial Huffman scanner in front of its workers. The in-memory
reader dropped that scanner in 0.5.34 and is faster for it. Is the scanner needed when the input is only a `Read`?

What the format makes serial is small: where the next block starts (known only once this one is read), and each stream's
combined CRC. What today's reader makes serial is larger: every block's Huffman decoding, and a symbol buffer handed
between threads. bzip2 marks blocks with a 48-bit magic, so a reader can guess the starts and check the guesses later.

## Design

- One feeder thread reads the source and looks for magics in the bytes it just read. It cuts segments at magics and
  copies the unfinished block to the front of the next segment, so no worker ever meets a seam.
- Workers read and decode whole candidate blocks.
- The caller owns the chain, using production's `Scanner`. It steps over blocks already decoded and decodes any missed
  block itself. A wrong guess costs one block, and every error comes from production's code at production's place.

Prior work this builds on: V8 of `decoder-composition-capability` (2 December, a 2-CPU VM, 0.740 of production,
preserved at 4f2f0888), never ported to `src/` or run on the i9; `par_fused` (0.5.34), whose block decode it calls.
What differs from both: no seam path in the workers, no fallback decoder, no scan-everything barrier before the first
block, and the chain is production's scanner.

## Frozen before any timing: VM screen

- Arms, one decode a process: `serial` (`BzReader::parallel(File, T)`), `pool` (`StreamPool(File, T)`), `mem` (the file
  read whole, then the in-memory pool on T threads; context only). T counts the caller in `pool` and `mem`; `serial`
  adds its scanner, feeder and caller to its T workers, so `pool` never has more threads.
- Timed: open to last block lent, so source reads, thread starts, allocation, magic scan, carry, CRC and ordered delivery
  are in. Process CPU and VmHWM too.
- Inputs: Wikidata x4 and 525 distinct Wikidata blocks (primary); text, random, zeros (guards). T = 4 and 2.
  15 rounds, arm order rotated, page cache warm. Paired geometric mean ratio with a 95% t interval.
- **GO to the i9** if at T = 4 both primaries' upper bounds are at most 0.95 and no guard's lower bound is above 1.05.
  Peak RSS above 1.10 of `serial` on any input is reported and must be explained. Otherwise diagnose; one repair allowed.
- Predictions: Wikidata x4 at T = 4, 0.80 (0.72 to 0.88); distinct 0.80; random 0.90; text and zeros 1.0 (0.9 to 1.1);
  `pool`/`mem` 1.00 (0.95 to 1.05); process CPU 0.95.

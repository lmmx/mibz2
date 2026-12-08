# What does a whole-block pool worker keep live, and what does it cost?

Investigation `decoder-composition--pool-worker-live-set`, lead 0 (the ~16 ms whole-block pool gap:
pool 99.8 ms against 83.88 ms on Wikidata x4, i9). Taken 8 December 2026 under the owner's 09:52Z
direction: peers may work on the same question while lead 0a's i9 diagnosis (#2819) runs, provided
they queue no pool intervention, take no workstation slot and assume nothing about its answer.
This queues nothing and changes no production path. Its standing is a **cache model**, not a
measurement on the i9.

## Question

The pool's per-block decode after Huffman reading costs 718 summed core-ms against 564 in the
stream decoder (same kernel, same clock), beside 1.6 GB more DRAM traffic per decode
(`../oracle-crossing-composition/pooltrace/`, `pool8/`). Spread over nine saturated workers, the
inflation is about 17.1 ms of wall: the whole gap. Which of a pool worker's buffers could cause it?
Its own symbol buffer and Huffman scratch (a stream worker never touches either), its decoding
scratch, the output buffers, or the finished blocks held for in-order delivery?

## Method

`mibz2::pooled::live_set_probe` (research feature `pooled-division`; `examples/pool_live_set.rs`)
runs production's own per-block calls (`block::read_item_with_scratch`, `decode_owned` with
`OpenCells`) on one thread in either order:

- **pool order**: each worker reads a block's symbols into its own reused buffer, with its own
  Huffman scratch, and decodes it at once;
- **stream order**: a scanner's scratch reads 36 blocks' symbols into slot buffers, then the
  workers decode them.

Blocks are dealt round-robin to W workers, each with its own `Scratch`, so their footprints share
the one simulated cache as concurrent workers share the L3. A finished block waits until `hold`
later blocks have finished, then a consumer folds every byte and its buffer goes back to a LIFO
free list, as in the pool. Callgrind simulates the cache with write-backs at the i9-10900K's L3
geometry (20 MB, 20-way, 64 B lines) and counts misses and dirty write-backs in three phases:
Huffman reading, decode, consumer. Every arm's fold equals `bzip2 -d`'s output fold. `run.sh`
reproduces everything.

## Result

See `findings.tsv`. In short:

1. **The symbol buffer is not the leak.** At nine workers the pool order moves 0.17 GB (hold 1) to
   0.43 GB (hold 10) *less* than the stream order per x4 decode, with equal instructions (decode
   3.0751 G against 3.0771 G per copy). The worker reads its own symbols while they are hot; a
   scanner's slots go cold. All Huffman-side traffic (symbol buffer and scratch, after the
   compressed input itself) is at most 0.17 GB per x4 decode, 10.6% of the pool's extra 1.61 GB.
   **Bound:** giving the symbol storage back, or shrinking it, before the Open walk can recover at
   most about 1.8 ms of the 16, and only if the wall scales with traffic, which pool8 contradicts
   (0.5 GB less with no wall change). This is a counterexample to the symbol-buffer line as the
   main lever, not a proof that the lever is zero.
2. **Held finished blocks dominate the model's traffic.** At nine workers DRAM rises from 0.20 GB
   (hold 0) and 0.36 GB (hold 5) to 1.04 (10), 1.91 (14), 2.83 (18) and 3.31 GB (30) per x4
   decode. The knee comes where 5 to 14 held blocks (2.4 to 6.8 MB of output) join nine workers'
   working sets in 20 MB. The i9's pool held 10.5 on average and 18 or more for 16 of its 101 ms.
3. **Calibration.** The model reproduces the one paired traffic difference measured on the i9
   (pool8: eight workers against nine, -0.502 [-0.622, -0.381] GB, held 10.3 to 7.7): -0.41 GB at
   equal hold, -0.60 GB at the measured holds.

## Prediction for lead 0a (frozen before its receipt)

At nine workers, DRAM per decode rises monotonically with the mean number of finished blocks held,
steepest between 5 and 18. **Refuted** if a window change that moves the mean held count by 5 or
more inside that range changes DRAM per decode by less than 0.3 GB. The prediction is about
traffic only; how much of it reaches the wall is exactly what lead 0a's paired traces decide.

## What this does not show

- No wall-clock claim. The model gives bytes, not milliseconds, and pool8 shows the two can
  decouple. Every ms figure here is a ceiling under an assumption stated beside it.
- One simulated cache: no private L2, no prefetchers, no concurrency in time (round-robin at block
  granularity), D1 shared across the modelled workers. Absolute MB are not the i9's; the
  differences between arms are the model's claim.
- Production `OpenCells`, not the i9 cell's supplied construction and codes; those stores' stream
  is extra base traffic on the i9 that this model does not carry.
- Direct placement (writing each block at its final offset) is not tested. The hold-0 arm bounds
  the traffic a hold-free delivery could save; it does not earn the offsets or the lending
  contract.

# Where is the Open walk's traffic under a shrinking cache share?

Investigation `decoder-composition--pool-walk-footprint`, lead 0 of
`frontier/claims/decoder-composition.toml` (the walk-footprint algorithm candidate of the
8 December steering, `docs/journal/2026-12-08-admission-window-reading-and-steering.md`).
Run 20261208T110403Z-4c9f4e, 8 December 2026, master 538fa806.

**Standing:** a cache model (callgrind, simulated write-backs), exploratory. No i9 run, no
workstation slot, no pool intervention queued (the narrow i9 gate stays). Every arm's output
fold equals `bzip2 -d`'s (`2bd244e7f48c309e`). **Milliseconds of the 16 moved: 0.** Model bytes
are not milliseconds, and the model has no time concurrency and no L2 beside the one arm that
sets its last level to the L2's size.

## Question

#2822 places 85% of the pool's post-Huffman excess (134.7 of 157.8 core-ms at nine workers) in
`lanes::walk`, and the steering names "reducing the Open walk's per-block footprint and miss
pattern under contention" as a candidate. The walk has three parts with different footprints:
the four-lane walk proper (random reads of `edges`, `inline16`, `lens`, `spelling`, while 4 KiB
slabs are flushed into `out` in flush order), then two in-place passes over the output (the 4 KiB
chunk permutation into cycle order, and the backward tail stitch). Which part carries the
traffic when the cache share per worker shrinks? And does an exact construction that changes it
cut the traffic?

## Method

`probe.patch` (branch-only; never for merge) names the walk's parts as `#[inline(never)]`
functions without changing them (`lane_phase`, `chunk_permute`, `tail_stitch`). It adds a probe
arm (`MIBZ2_WALK_GATHER=1`): one disjoint copy of each segment's chunks and tail, in cycle order,
into an arena-owned stage that is then swapped with `out`. This replaces both in-place passes, at
the price of one extra output-sized buffer per worker. A census switch (`MIBZ2_WALK_CENSUS=1`)
prints each walked block's sizes.

The driver is `pooled::live_set_probe` (`examples/pool_live_set.rs`, from #2824), on Wikidata
(431 blocks, 233 walked by the lanes, 209.7 MB). There are two ways of modelling contention:

- **Q arms, the cache share.** One worker, nothing held, with the last level cut to a share of
  the i9's 20 MB L3: 4096 sets of 64 B lines and k ways (20, 11, 9, 8, 7, 6, 5, 4 ways, which is
  5.2 to 1.0 MB; Q20 is the whole 20 MB). This approximates the per-worker partition of a shared
  LRU cache. It keeps a block's own stages competing with one another, which the round-robin
  model below cannot do.
- **P/S arms, the round-robin model** of `pool-worker-live-set`: W workers' blocks dealt in
  turn, h finished blocks held, the full 20 MB.

`phases.py` gives each named phase's inclusive cost. DRAM is 64 B times (LL read misses + LL
write misses + dirty evictions). A dirty eviction is charged to the access that evicted the
line. `top.py` gives the functions with the most self traffic, and `callers.py` splits the
`memcpy`/`memset` traffic by caller. `run.sh` reproduces everything. `phases.tsv` holds every
arm's numbers. `raw/` holds the gzipped callgrind outputs and the walk census.

## Results

**1. Calibration.** Model DRAM per Wikidata copy (decode + read + fold) falls between the two
i9 measurements. At share Q21 (2.1 MB) it is 264 MB, matching the stream decoder's 1.01 GB per
x4 (252 MB per copy). At Q16 (1.57 MB) it is 700 MB, matching the pool's 2.62 GB (655 MB). This
calibrates total bytes only. The round-robin P9h10 gives 259 MB, the same as its earlier run.

**2. The walk's traffic is its output stream, not its tables and not its post-walk passes.**
Phase DRAM per copy, in MB:

| share | total | walk (all) | of which: `flush_full_chunk` memcpy into `out` | random reads (`run<K>` self) | chunk permute | tail stitch |
|---|---|---|---|---|---|---|
| Q24, 2.36 MB | 146.9 | 19.5 | 14.3 | 1.0 | 0.1 | 1.5 |
| Q21, 2.10 MB (stream-like) | 264.3 | 52.2 | 42.6 | 2.2 | 0.3 | 2.4 |
| Q18, 1.84 MB | 449.0 | 107.6 | 85.3 | 3.6 | 2.9 | 6.1 |
| Q16, 1.57 MB (pool-like) | 700.3 | 204.5 | 144.4 | 5.8 | 22.3 | 13.2 |
| Q13, 1.31 MB | 1031.8 | 395.5 | 222.2 | 12.2 | 114.1 | 23.4 |
| P9h10, round-robin | 259.5 | 7.4 | (small) | 1.0 | 0.0 | 0.0 |

From the stream-like share to the pool-like share the model adds 436 MB per copy. The walk
carries 152 MB of it (35%), mostly the slab flushes' write-allocate misses and the dirty lines
they evict (+102 MB). The post-walk in-place passes add 33 MB. The walk's random table reads
stay at 6 MB or less until the share falls below 1.4 MB. The other 65% is outside the walk:
construction (`induced_with`, `wire_fwd_edges`), `runs::front`, and the Huffman patch flush.

**3. Adding an output-sized buffer is the wrong direction: STOP for the gather arm in this
model.** The disjoint gather is exact (fold equal in every arm; 52 `open::` unit tests pass with
the arm on). But it moves 1.4 to 8.6 times the baseline's DRAM in every arm: Q21 951 against
264 MB, Q16 1326 against 700, P9h10 887 against 260. The gather alone costs 120 to 700 MB,
because its stage is a cold output-sized region on every block. Under contention this rules out
any walk or post-walk construction that adds a second output-sized buffer per worker. That
includes the disjoint fused post-walk (`P2i_clean128_disjoint`, dead-ends: "Post-walk chunked
RLE1+CRC32 fusion…", +900 KiB per worker), which was judged at low contention only.

**4. The walk's tables cannot fit the L2.** Census of the 233 walked blocks: retained rows median
101,980 (p10 87,678, p90 168,897; m/n median 0.113), so `edges` takes median 408 KB. `inline16`
takes 17 KB, `spelling` 45 KB, and all of them together median 473 KB (p10 414 KB, p90 728 KB).
None of the 233 fits the i9's 256 KiB L2. With the last level set to 256 KiB (arm L2), the walk
misses L2 12.7 M times on reads per copy (51 M per x4) and 3.4 M times on writes (the flushes).

**5. Two channels for the walk's time, and the model can price only one.** The flush stream
(result 2) is bytes, and the model sees it. The 12.7 M L2 read misses per copy are L3 hits in
every share of 1.6 MB and above, so they cost no DRAM. Under contention they can still cost
time, because L3 hits get slower under uncore load. As arithmetic only: the walk's 134.7 core-ms
excess is about 660 M cycles at 4.905 GHz. Spread over 51 M misses at the walk's four-lane
overlap, that is about 52 extra cycles per miss. The model cannot tell these channels apart. The
walk carries 85% of the pool's core-ms excess but only 35% of its modelled DRAM excess. That gap
is consistent with a latency channel, but does not prove one.

## What this means for lead 0's walk-footprint candidate

- In the model, shrinking the walk's random-access tables is not where its bytes are: at the
  pool-like share they cost 6 MB of the walk's 205. A table-shrinking construction is earned
  only if the L3-latency channel (result 5) is shown to carry the walk's excess. P1 per-thread,
  per-phase core counters (held as `decoder-composition--pool-thread-counters`) can show that,
  if they split the walk phase's L2 read misses and stall cycles from its store misses.
- The output stream is the walk's measurable traffic. A construction that writes the walk's
  bytes where they will be consumed, without a cold extra buffer, works on that channel. That is
  direct placement (P2, held as `decoder-composition--pool-direct-placement`) or byte-counted
  admission. A walk-local fix cannot remove the write-allocate of a cold `out`.
- Removing the post-walk in-place passes would save at most 35 MB of 700 at the pool-like share
  (5%), and none at 1.8 MB or more. Doing it with an extra buffer costs more than it saves
  (result 3).

## What this does not show

- No wall-clock claim, no i9 evidence. The Q arms put a partition of a shared LRU cache in one
  thread, so they have no time interleaving, no prefetchers, no private L2 between D1 and the
  share, and D1 is the whole worker's. Only the arms' differences are this model's claim.
- The calibration matches totals at two points. It does not show that the i9's traffic is made
  of the same parts.
- Production `OpenCells` with its own construction, not the ideal-parts replay store of the i9
  cells.

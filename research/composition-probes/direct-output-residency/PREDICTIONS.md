# Predictions and rule, frozen before any replay or timing (23 December 2026)

Investigation `decoder-composition--direct-output-residency`. Source: `origin/master` 0164e72d (`src/` = v0.5.35).

**The boundary.** On `decode_parallel`'s direct route each block's output is written, checksummed in
32 KiB tiles and never read again. Nothing tells the cache. The shared L3 (20 MB, inclusive) keeps
it until it ages out, and what ages out with it is the workers' own reused buffers (symbols, run
records, queues, links, tour tape), which the next block's stages then fetch again.

**Why it looks real.** i9 stage counters at v0.5.33: MTF, Pass 1, induction, wiring and chase never
touch the output, yet cost 34, 74, 116, 164 and 108 M more cycles on the direct route than on the
streaming route (495 M of 7,248 M, 6.8%) at near-equal instructions. Wiring's IPC falls 1.55 to 1.02.

**Not tried before.** No record in the repository retires output lines (searched: clflush, cldemote,
back-invalidation, footprint, residency). Nearest: NT-store tiles (`K2`, STOP: it copies), whole-block
and 128 KiB populate (STOP: they change the kernel's side), READY_BYTES (STOP: ready queue, not output).

| | prediction |
|---|---|
| P1 | Ten-worker replay, shipped: at least 4,000 non-output lines a block come from DRAM (counters suggest about 10,000) |
| P2 | Output retired after its tile: that count falls by at least 60% |
| P3 | `clflushopt` after the tile CRC costs at most 4% of call time on this VM, whose L3 (260 MB) cannot show a gain |

**Rule.**
1. STOP the residency idea if the *ceiling* replay (output never cached) removes fewer than 3,000
   DRAM fills a block: at 50 cycles a fill that is under 2% of the call.
2. STOP `clflushopt` as the mechanism if it costs more than half of what the replay says it can save.
   A different mechanism for the same residue may then be tried.
3. A survivor goes to one registered i9 measurement. No `src/` change from this record.

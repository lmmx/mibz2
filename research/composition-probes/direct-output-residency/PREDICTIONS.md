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

## Addendum A, frozen before the arms below were built (23 December 2026)

Seen by now: the ten-worker replay (P1 held, P2 missed: 57% against 60%) and `clflushopt`'s price on this
VM (P3 missed: call 1.065 [1.029, 1.103], about 8 ns a line). Rule 2 stops `clflushopt`.

**Arm R: retained ranks that keep the tour's obligation.** `decode_parallel` captures every Open block as a
`Program`, whose length pass needs `RleMeta`. The retained-rank constructor is skipped whenever that
metadata is wanted (`RankSkipProgram`, 233 of 233 blocks). Release 0.5.35 tried the choice the other way,
retained ranks without the tour, and lost about 5%. The two are not exclusive: the constructor lacks one
item, `ret_start` (retained rows before each letter's bucket), which the strip list gives in one pass.

| | prediction |
|---|---|
| R1 | every decoded byte equal, and `RleMeta` equal field by field to the shipped construction's, on all Open blocks |
| R2 | call time on this VM, Wikidata x4, 4 workers: 0.965 to 0.99 |
| R3 | i9, ten threads: 0.97 to 0.985 (retained ranks took 4.1 of 98.6 ms on the warm route; same work, longer call) |

**Rule for R.** Carry to a production PR and one i9 measurement if exact and the paired interval's upper
end is below 1.00 on Wikidata x4 and on distinct blocks. Otherwise STOP.

**Arm O: one work buffer.** Symbols, run records, queues with word tape, and the tour tape take turns in one
allocation. Only arms that the replay ranked first are built. Same rule.

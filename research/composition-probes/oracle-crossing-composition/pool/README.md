# Does the whole-block pool restore the crossing with real scanning?

Part of investigation `decoder-composition--oracle-crossing-composition` (decoder-composition
leads 1 and 10). Registered 7 December 2026, **before any timing** (owner and Dot, 09:17-09:23).
Diagnostic only: no production path, adoption or release gate changes, no scanner swarm.

## Question

In lead 10's faithful lending cell, restoring the serial real scanner costs 71 ms
(`../realscan/`), and the timeline shows why: the scanner is busy 97% of the decode and workers
wait for it (`../timeline/findings.tsv`, SCANNER-WORK). Its busy work, 730.8 core-ms, fits ten
cores at 73.08 ms each in an optimistic screen. This run asks whether the existing whole-block
pool (`src/pooled.rs`, pooled-division-equal-cores-i9, #2668: a stride-4 block-magic finder in
disjoint stripes, workers that each read and decode whole blocks, and an exact bit chain on the
calling thread) recovers that cost in the same cell, with block discovery, chain verification and
the last straggler inside the clock.

| arm | scanning | threads (on the i9) | timed consumer |
|---|---|---|---|
| `SCa0nL` | supplied (lead 10's floor) | 8 workers, a scanner thread, the consuming thread | `fill_buf`, fold every byte |
| `Ca0nL` | the serial real scanner | the same | the same |
| `PCa0nL` | real, on the pool | 9 workers that find, read and decode whole blocks; the calling thread verifying the chain, delivering and folding | each delivered block folded in place (nothing copied out) |

All three: construction and codes and order supplied, MTF/RLE2 real without the per-byte count,
the scratch copy skipped. What crosses, if anything does, is the pooled design as a whole, with
its own allocation of cores, not a scheduling change alone. Each child records its layout.

## Block ordinals: no extra oracle

The supplied construction and codes are keyed by block number. The pool's worker binds each
candidate's **rank in its own finder's output** (`src/pooled.rs`, `enter_block(i)`). The finder runs
inside the clock, and the pool's chain verifies the blocks; no offset-to-ordinal map is supplied.
That rank equals the block number only if every candidate is a block. The child checks it after
the timed decode, outside the clock: the finder's candidates must number exactly the blocks, or the
child fails and the run voids. A false candidate would in any case make the replayed stores
disagree with the real block and the output hash fail.

## Implementation

Root crate: the faithful and timeline pins plus `src/pooled.rs` from master (#2668, unchanged)
and its `pooled-division` feature, and one research hook in the pool's worker: under the research
oracle features it binds the candidate's rank as the current block before `decode_owned`. Nothing
changes outside research features. `src/main.rs` is the timeline child with these three arms; the
pool arm decodes through `mibz2::pooled::decode_pooled_with(data, 10, 9, sink)`, and the record and
check passes stay on the stream decoder. If the pool's chain refuses anything it falls back to the
stream decoder, which would scan for real through the oracle's scanner; the child then fails its
count check and the run voids, so a fallback cannot pass for the pool.

VM smoke (2 vCPU, smoke corpus, no `perf`; not evidence of time): all three arms
libbzip2-identical, the pool arm's construction replays matching the stream arms', 4 candidates for
4 blocks. Seven scorer tests pass.

## Frozen contract

As the timeline run: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 against libbzip2; a fresh process per child, ten
requested threads, record pass, timed decode, hashed check pass; memory-controller bytes and
system-wide cycles and reference cycles around the timed decode. 12 complete paired rounds, arm
order from `random.Random(20261215 + round)`, per-child timeout 180 s. One attempt; measurement cap
1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the timeline run, plus: a pool arm whose timed path is not the pool, whose finder's
candidates do not equal the blocks, or any child without a recorded layout.

- **POOL-CROSSES** if `PCa0nL`'s median is at most 83.88 ms and at least 8 of 12 rounds are;
- otherwise **POOL-HELPS** if its paired 95% interval against `Ca0nL` lies wholly below 1,
  **POOL-HURTS** if wholly above, **POOL-UNRESOLVED** if neither.

Reported beside the class: `PCa0nL` against `Ca0nL` and against `SCa0nL` (paired ratios and
memory-controller byte differences), the share of the restored scanning cost the pool recovers,
`(Ca0nL - PCa0nL) / (Ca0nL - SCa0nL)` on medians, each arm's crossing, margin and effective clock.

## Running it

Workstation: `just submit bench-oracle-crossing-pool` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/pool/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/pool/test_physical.py`.

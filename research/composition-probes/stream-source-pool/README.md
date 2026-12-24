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

## VM screen, read back (4 CPUs, 23 December; `results/`)

**GO.** At T = 4 the pool takes 0.873 [0.848, 0.899] of the serial scanner's time on Wikidata x4 and 0.899 [0.860, 0.940]
on 525 distinct blocks. Random's peak memory was 1.275 of `serial`, because the feeder could hold 32 MiB of input ahead.
The one repair cut that to 8 MiB. Re-run on fresh rounds:

| input, T = 4 | wall | CPU | peak RSS |
|---|---|---|---|
| Wikidata x4 | 0.892 [0.860, 0.925] | 0.983 | 0.556 |
| 525 distinct blocks | 0.888 [0.844, 0.935] | 0.965 | 0.829 |
| text | 0.927 [0.877, 0.980] | 1.128 | 1.042 |
| random | 0.950 [0.902, 1.001] | 0.986 | 1.051 |
| zeros | 0.940 [0.905, 0.976] | 1.102 | 0.927 |

Predictions: Wikidata x4 (0.80) was too hopeful, and just outside its interval's 0.88; distinct (0.80) too hopeful; random, text and zeros held; `pool`/`mem`
held on Wikidata x4 (0.981) and missed on distinct (0.941, better); CPU (0.95) was 0.97 to 0.98 on the primaries.

At T = 2, outside the rule: Wikidata x4 0.741, distinct 0.780, text 0.987, but random 1.154 [1.049, 1.269]. `serial` at T = 2
keeps four threads busy on random (two workers, the scanner and the caller), the pool two and the feeder; its CPU is 0.908.
So any admission would start where the in-memory pool's does, not at 2.

## i9 registration (frozen before any i9 data)

`bench-stream-source-pool-i9`: `run.sh`, `i9.py`, `validate.py`. One decode a process, arms alternated, 12 rounds and a
dropped warm-up round, 2 s settle, page cache warm. Before timing, every arm's output CRC must agree on every input in both builds,
and the pool must have decoded every block itself (`repaired: 0`).

- **Cells.** Wikidata x4 and 1,200 distinct blocks: 10 unrestricted threads (default and jcc32 builds, with `mem` for context), 10 and 6 and 4
  pinned one a core, 8 and 4 unrestricted. Guards (text x8, random, zeros, pattern): 10 unrestricted, 6 pinned.
- **Rule**, `pool`/`serial` wall, paired geometric mean, 95% t interval, at 10 unrestricted threads:
  - KEEP: upper bound at most 0.90 on both primaries in both builds, and no guard's lower bound above 1.05.
  - GUARD: the primaries pass, a guard does not. The admission question is then per placement.
  - STOP: a primary's upper bound is above 1 in the default build. PARTIAL: anything else.
  - The other placements are reported and decide only where an admission could start. Peak RSS is reported under PERFORMANCE-POLICY section 2.
- **Predictions.** 10 unrestricted: Wikidata x4 0.76 (0.71 to 0.82), distinct 0.80 (0.74 to 0.87), `pool`/`mem` 0.99 (0.95 to 1.03).
  The first comes from the 0.5.35 History run, where the in-memory lent reader takes 26.4% less time than the streaming one.
  6 pinned 0.85; 4 unrestricted 1.0 to 1.1 (`par_fused` lost there); random 0.90; peak RSS 0.6 on Wikidata x4.
- **What it can decide.** KEEP justifies an adoption claim for `BzReader::parallel` (its dispatch, its C6 registration, B5 not needed as there is no new unsafe).
  Nothing here changes production.

## The other schedules, bounded by the same run

Process CPU over (wall x 4 CPUs), median of 15 rounds at T = 4, says how much idle time each division of work leaves:

| input | `serial` | `pool` | `mem` |
|---|---|---|---|
| Wikidata x4 | 0.885 | 0.974 | 0.939 |
| 525 distinct blocks | 0.893 | 0.969 | 0.938 |
| text (9 blocks) | 0.593 | 0.724 | 0.703 |
| random | 0.916 | 0.943 | 0.908 |

- **Splitting a block between cores, stealing stages, or starting costly blocks first** can only recover idle time. On
  many-block Wikidata input the pool leaves 2.6% (distinct 3.1%), before any cost of the split. Not built. Inputs of a
  few blocks are different: text leaves 28%, and that is where a split could pay.
- **Scanning all the input for magics first** (the in-memory pool) makes every thread wait at a barrier before the first
  block. That is one difference between `mem` and `pool`; reading the whole file first is the other, and this run does not separate them.
- What the format does require in order is the chain and the stream CRC. That work is a few operations a block.

These are 4-CPU numbers with 10 ms CPU ticks. The i9 run's rows give the same ratio at 10 threads.

## Correctness

`cargo test --release --features stream-pool --lib stream_pool`: whole, cut, padded and bit-flipped streams, each at five
settings (1 to 4 threads, 64-byte to 1 MiB segments, false candidates every 97 or 8,191 bits), compared with
`BzReader::parallel` for the bytes before the error and the error's text and place. Sources that return a few bytes,
are interrupted, fail or panic; readers dropped early. The default build's library disassembles to the same code as master's.

Known difference: a single block of more than 64 MiB compressed (possible only with padded code tables) may be refused at
a slightly different size, since how far production has read by then depends on its 4 MiB chunks.

## Review, and what changed after it (still before any i9 data)

An independent review of 6ee005af (review 6479067843) said FIT TO QUEUE. That commit cannot run, because the workstation refuses a pin
without its own queue row. The new head adds the row and fixes the review's findings:

- after the source fails, later reads repeat its error (kind and text), not `Cancelled`;
- a block decoded at the wrong level is counted once, and its buffer is kept;
- the check pass uses a table CRC (about 3 minutes less before timing).

The cells, rule and predictions are as they were. The guard text comes from tracked files, so the pin fixes its bytes.

## i9 result: GUARD (text-x8, pattern), 23 December

`bench-stream-source-pool-i9` at 2d864b5a; `origin/evidence` ad89b75d, sha256 382965fa; every row in `results/i9-summary.txt`; readback #3958.
The pool takes 0.754 [0.731, 0.778] of `BzReader::parallel`'s time on Wikidata x4 and 0.762 [0.747, 0.776] on distinct blocks at 10 unrestricted threads, and
loses text x8 (1.343) and `pattern` (1.310). The cause, a cap that removes it, and the next registration are in `gate/README.md`.

# Old STOPs whose price has changed, and the first pass on the recycled-buffer readers

Investigation `decoder-composition--recycled-front-ranks`, 24 December 2026. **Both candidates STOP.** Each is faster on this
VM, by 4 to 7% (A, 4 workers) and 4 to 9% (B, sequential reader), and neither met the bar frozen for it. **A was meant to time the
in-memory pool and timed the streaming decoder:** see the correction at the end. This record holds no timing of the pool.
The code is `candidate.patch`; nothing in `src` changes. Sections below are in the order they were written.

**Merged production** is master `db20935f`: 0.5.35's kernels plus #3628 (one decode above 1 GiB) and #3910.
**Proposed code** is #3940 at `c92ce3b1` (`front-ranks`, not merged, awaiting its i9 run), which reaches
`decode_parallel`'s fresh route only. This branch is both merged together, plus the feature
`front-ranks-owned`, off by default.

## Which old inequalities changed

The dead-ends ledger was read for rows whose stopping number contains Pass 1, the run records or the second
decode. Written before any timing here.

| old STOP | inequality it failed | what changed | recomputed | taken? |
|---|---|---|---|---|
| **A.** MTF fused into Open's first pass (`mtf-fold-batch-measure`; journal 2026-12-20 backward-observability, 4.2 to 4.4) | the sink had to cost under 2.1 ns a thin run and cost 2.50; `text` had to be at most 1.02 and was 1.36 | #3940's front queues each run as it is decoded, with no batch and no call, and declines on symbol and literal counts before the costly loop | 27.2 M cycles over 14.4 M thin runs is 1.9 cycles: 0.82 ns on the 2.3 GHz VM. In `plan.py`, in-memory at 10 threads: +0.96% at the old sink price, **-6.4%** at the new | **yes, first** |
| **B.** the fused settle at one thread (`single-thread-fused-settle`) | whole call at most 0.97, was 1.008 / 0.996; the sequential reader 1.006 / 1.004 | the row's own reopening condition (no append into fresh memory) is met by a reader that lends its block; swapping gave 0.981 / 0.970. A's front also removes Pass 1 there: -6.9% in `plan.py` | about 0.91 | **second** |
| **C.** Open's row cap above 0.30 n (`shared-cache-residual`) | held-out blocks at most 1.0 of the fallback; 0.36 n was 1.05 | construction is cheaper without Pass 1 | at most 21 of 948 full blocks move, under 3% of a call (#3935's own prediction) | no: held by #3935 |

Looked at and **not** changed: `strip-without-arena-node` (its 0.9% is node writes, which the new front leaves), the
literal-pair patch of `psi-closure-decay` (its cost is wiring: 31.2 M cycles before and after), `settle-then-install`
(its gain was the retained tape, which #3940 now contains), and the output-page rows (their inputs were under 1 GiB,
so #3628 does not touch them).

## Candidate A

`decode_owned` is the worker function of the in-memory pool and the streaming workers. Its new path:

1. the front queues the ranks in the worker's own scratch buffer (`Scratch::ll`), not in the block's output buffer;
2. Open is built from them and the block is settled in the same buffer (RLE1 undone, CRC taken);
3. only then is a pooled buffer taken. It becomes the scratch, and the scratch, holding the block, is handed on.

A block still has one buffer. Whatever declines has handed nothing over, so the shipped path decodes the
block from its symbols and words every error.

## Frozen rule (before any timing)

Arms, one source: `prod` (master's features), `base` (#3940's defaults), `cand` (`front-ranks-owned`). Each in the default
and the 32-byte-aligned build. Whole calls of a public reader, every output byte read inside the timer, a new
process per round, arms rotated; the round's value is the mean of calls after the first.

- **Exact:** same bytes on every input, and on damaged files the same bytes, or error kind, block and bit, as `base`.
- **Primary:** `BzReader::parallel_in_memory`, 4 workers on this 4-CPU VM, `cand`/`prod`, on Wikidata x1 and on held-out `h01`, both
  builds, 24 rounds. **CONTINUE** to an i9 registration if all four upper 95% bounds are below 0.97.
- **Guards:** `text`, `runs`, `pattern`, `records`, `random`, `onebyte`, same reader: point at most 1.02 in both builds, or an interval that
  includes 1 and equal instruction counts to within 0.5%. Peak RSS at most 1.03 on every input.
- **Consumer:** `BzReader::parallel` (streaming) must not lose: upper bound at most 1.02 on x1. `decode_parallel` must not move.
- **STOP** if the primary fails, after one distinct repair. Then candidate B on its own.
- VM figures decide only whether to ask for the i9. Nothing becomes a default here.

**Predictions.** In-memory 0.925 to 0.95. Streaming 0.96 to 1.00 (the model has the scanner binding on the i9; four
workers on this VM are not in that state). Guards level. RSS level.

Held-out: `h01` and `h06` are the first 12 MiB of chunks `c01` and `c06` of `bench-data:prefix/wikidata-20261214`, cut to whole blocks by
`examples/windows`. Neither was used by #3940.

## Candidate A: result, STOP

The first wiring queued the ranks in `Scratch::ll`, which the small blocks between a file's large ones leave short, so
each large block zeroed it again. The one allowed repair gives the queues a buffer of their own (`Scratch::queues`).
`cand`/`prod`, 24 rounds, 95% intervals; the bar is an upper bound under 0.97 in all four cells.

| wiring | build | x1 | h01 |
|---|---|---|---|
| first | default | 0.9605 [0.9397, 0.9818] | 0.9553 [0.9354, 0.9755] |
| repaired | default | 0.9591 [0.9389, 0.9798] | 0.9547 [0.9372, 0.9724] |
| repaired | JCC-32B | 0.9571 [0.9395, 0.9750] | 0.9324 [0.9160, 0.9491] |

One cell of the four clears it. The effect is there (every interval excludes 1, `base` is level with `prod`), at 4 to 7%
where 5 to 7.5% was predicted, but the rule asked for 3% with confidence and did not get it. The first wiring was not run
in the aligned build. The guards, the streaming reader and the damaged-file checks were not run for A: its rule had ended.

## Candidate B: the sequential reader (written before its code and before any timing)

`BzReader::new` on the calling thread. Production inverts a block into scratch, undoes RLE1 into the reader's buffer, then
takes the CRC in a third pass. The old attempt fused the last two but still copied the block (null), and with a swap in
place of the copy reached 0.981 / 0.970 against a line of 0.97. Two assumptions changed: the first pass can be written by
the front (A's path), and that path already leaves the finished block in a buffer that can be lent.

**Change.** `Seq::fill`, whose buffer is always empty there, decodes through `decode_owned`, which gives the block's own
buffer. No new `unsafe`. `read_to_end` keeps production's path: it appends to the caller's memory, the case that was null.

Arms: `prod`; `lend` (production's features plus `reader-owned`: the lending alone, no code from #3940); `cand`
(`reader-owned` and `front-ranks-owned`).

- **Primary:** one worker, one pinned CPU, output copied out through `read` into one 256 KiB buffer and every byte read, x1 and
  h01, both builds, 16 rounds. **CONTINUE** to an i9 registration if all four `cand`/`prod` upper 95% bounds are below 0.97.
- **Discriminator:** `lend`/`prod` says how much is the hand-off and how much the front. If `lend` alone clears the same
  bar, it is the change to propose, since it depends on nothing unmerged.
- **Exact, guards, RSS:** as A's, with this reader. Damaged files are compared with `prod`.
- **Consumer:** a caller using `fill_buf` must gain too (upper bound below 1); `read_to_end` must not move.
- **STOP** if the primary fails, after one distinct repair.

**Predictions.** `cand` 0.89 to 0.93, `lend` 0.97 to 0.98, guards and RSS level.

### B, first primary: missed, and the host was too noisy to say why

`cand` is spelled `candb` in the raw files. One cell of four has its upper bound under 0.97, so **the frozen primary was not met**.

| build | input | `lend` | `cand` |
|---|---|---|---|
| default | x1 | 0.9671 [0.8980, 1.0416] | 0.9120 [0.8126, 1.0236] |
| default | h01 | 0.9639 [0.9001, 1.0322] | 0.9591 [0.8832, 1.0415] |
| JCC-32B | x1 | 0.9996 [0.9356, 1.0680] | 0.8898 [0.8190, 0.9667] |
| JCC-32B | h01 | 0.9974 [0.9569, 1.0397] | 0.9434 [0.9076, 0.9806] |

The intervals are two to five times as wide as A's. `prod` alone, same file, pinned, ran from 285 to 370 ms. Callgrind on `w00`,
three calls: `cand` executes 0.884 of `prod`'s instructions and `lend` 0.954.

**Addendum, written before any more timing.** One replication, and only one. It is a second look, and is to be read as one.
The statistic, the inputs, the builds and the 0.97 bar do not change; the new rounds are judged alone, never pooled with the first.
What changes: 40 rounds, `prod` and `cand` only, and each cell starts once eight pinned calls of `prod` lie within 10% of each
other (a gate that never sees `cand`; at most ten tries, then the cell runs anyway and says so). **All four upper bounds below 0.97: CONTINUE. Otherwise STOP.**
A had no such second look because its intervals were already 2% wide: it missed by its size, not for want of rounds.

### B, second primary: STOP

`cand`/`prod`, 40 new rounds (`results/b-primary-2.txt`).

| build | x1 | h01 (held out) |
|---|---|---|
| default | 0.9161 [0.8964, 0.9363] | 0.9576 [0.9245, 0.9918] |
| JCC-32B | 0.9131 [0.8775, 0.9501] | 0.9534 [0.9348, 0.9724] |

x1 clears the bar in both builds. The held-out file clears it in neither. All four intervals exclude 1. By the addendum this is a STOP.

**Why the held-out gain is half of x1's** (exploratory, Callgrind, one call, `results/b-instructions.txt`). `cand` executes 0.866 of
`prod`'s instructions on x1 and 0.912 on h01. Much of the difference is one item: production's reader zeroes its scratch again
for each large block that follows a small one. Callgrind counts 181 M instructions in `memset` on x1, where output is 210 MB,
and 37 M on h01; `cand` has 16 M and 14 M. It counts each repetition of `rep stosb`, so these are close to bytes. x1 is full of
small blocks between large ones, so x1 flatters this change. The old attempt's swap kept that cost and did not name it.

The second-look price: two looks at one bar raise the chance of a false pass. There was no pass, so it cost nothing here.

### What was checked, and what was not

Checked with both features on: `x1`, `h01`, `h06`, `w00`, `text`, `random` and `records` decode to `prod`'s bytes through the sequential reader; 420
files (60 intact, the rest with flipped bits, overwritten runs or cut ends) give `prod`'s bytes and then its error, block and bit
through the sequential reader and the in-memory pool; the 334 library tests and `clippy -D warnings` pass. Peak RSS in B's
cells is 0.953 to 0.986 of `prod`'s.

Not run, because the rules had ended: timed guards, the streaming reader, `fill_buf` and `read_to_end` consumers, Miri, a comparison
with libbzip2 on `h01` and `h06`, tests of `decode_ranks`' decline paths. No `unsafe` is added, but #3940's `runs::ranks` gains two callers.

## What would reopen these

The VM can resolve about 2% at best and 5% on a bad hour, and both effects are of that order. These stops say "below 3% with
confidence here", not "no gain". Once #3940 is merged, either path is a small addition with no new `unsafe`, and the i9 can price both in one
run. That run needs its own rule, written with these numbers in view, and a corpus that is not x1 alone.

`candidate.patch` applies to the merge of master `db20935f` and #3940 at `c92ce3b1`, with features `front-ranks-owned` (A) and `reader-owned`
(B; alone it is `lend`). `pair.py` and `quiet.sh` are the timing.

## Correction, 24 December 2026: A was timed on the streaming decoder

Found by #3998 (`calling-thread-scratch-zeroing`), and confirmed here in the source. No figure and no verdict above changes; what they describe does.

A's driver, `owned_call` with route `lent`, calls `BzReader::parallel_in_memory` under a simulated machine, `Machine::of(4, 2, 20 << 20)`: four
cores with both siblings, unpinned. On fewer than eight shared cores `pool_workers` gives a pool only to two or three threads, so at
four it returns `None` and the call is `BzReader::parallel`. #3998 counted the threads: the scanner's and the reader's are among them.

- **A's STOP is a verdict on the streaming decoder at four workers.** Wherever A's sections say in-memory or pool for a timing, read streaming.
  `lent` in `results/a-primary.txt` is that route. The frozen rule named the pool, so on the pool A is unmeasured by its own rule, not stopped.
- A's 4 to 7% is better than the 0 to 4% predicted for streaming. The prediction for the pool, 5 to 7.5%, was not tested.
- **The pool's own figures are in #3994 and #3998.** #3994 has 0.925 and 0.918 on the pooled reader. #3998 replicated it on new chunks at 0.917 [0.907, 0.928], and
  has this patch at 0.933 [0.920, 0.947] on the real pool and 0.947 [0.937, 0.957] as it was timed here.
- Not affected: candidate B, whose reader has no such dispatch, and the damaged-file check, which asked for the pool explicitly
  (`parallel_in_memory_as` with two workers).

#3998 also timed the zeroing that the B section calls much of the difference between x1 and h01. It is about 1 of the 4 points. Callgrind's
counts are bytes, and warm bytes are cheap.

#3994 owns the continuation, its i9 run included. What this record said would reopen A is superseded by it. `first-wiring.patch` is the code of A's first,
unrepaired timing.

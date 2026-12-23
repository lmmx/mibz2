# What fresh output memory costs `decode_parallel`, measured with everything else held still

22 December 2026. Research only: no production source, default or public API changes. All
timings in sections 1 to 9 are from a 4-vCPU VM with the direct route forced. Section 10 is the
i9 result: asking for pages a block at a time makes `decode_parallel` slower there, and the arm is
closed.

Owner direction: prioritise the fresh-buffer i9 test; measure caller-owned buffer reuse apart
from persistent workers and scratch; use matched runs, not 257 against 131 ms across two APIs.

## Pins

| | |
|---|---|
| decoder source, every arm | `7dd82f53c5ea4aa477bbfb821487083e19020d2f` (`src/` as in 0.5.35) |
| registration, harness and predictions | `8c0e9f7be8` |
| Wikidata x4 | sha256 `0b820d14…`, 838,800,784 bytes out |
| 1,200 distinct Wikidata blocks | sha256 `7a5e6d1c…`, 853,199,974 bytes out |

The predictions were written before any reuse arm ran. They were pushed after one two-pass
trial of each arm had been seen, and before the factorial was read.

Method, rule and raw rows: `research/whole-output-provisioning/r2/`.

## 1. The matched memory cost is about 70 ms a call here

The same entry point, binary and work, with only the destination's pages already present:

| repeat calls | fresh ms | caller's buffer ms | ratio (default, aligned build) | matched cost |
|---|--:|--:|---|--:|
| Wikidata x4 | 346, 338 | 272, 271 | 0.768 [0.731, 0.807], 0.798 [0.788, 0.808] | 78, 68 ms |
| distinct blocks | 500, 504 | 426, 428 | 0.857 [0.832, 0.882], 0.884 [0.816, 0.957] | 75, 71 ms |

System time falls from about 310-340 ms to 14-18 ms a call. Freeing a fresh output costs a
further 30-35 ms after the call returns, which the caller also pays and a kept buffer avoids.

This replaces the comparison of the i9's 257 ms `decode_parallel` with its 131 ms lent reader.
Those differ in delivery, pool and scratch as well as memory. **The matched i9 cost is not
measured.**

## 2. The buffer alone gets most of it on large files

Repeat ratio against all-fresh, default then aligned build:

| kept between calls | Wikidata x4 | distinct blocks | 64 files of 2 MB |
|---|---|---|---|
| buffer | 0.768, 0.798 | 0.857, 0.884 | 0.901, 0.926 |
| scratch | 0.972, 0.981 | 0.989, 1.014 | 0.940, 0.929 |
| threads | 0.960, 1.001 | 1.028, 1.024 | 0.915, 0.873 |
| all three | 0.748, 0.792 | 0.884, 0.847 | 0.785, 0.737 |

The frozen rule asked for two thirds of the full saving. The buffer alone gives 92% and 97% on
x4, and 123% and 76% on distinct blocks. A figure over 100% is noise: those intervals overlap.
On small files it gives 46% and 28%, so there the threads and scratch matter as much.

**First calls gain nothing resolved on large files.** With the buffer, x4 reads 0.974 and
1.009, distinct 0.996 and 1.010, every interval containing 1. The pages are still new the first
time. On the small set the "first" pass is 64 calls, so later files in it already reuse.

Keeping the buffer does not raise peak memory (882 MiB either way on x4), but the caller goes
on holding it between calls.

## 3. The smallest API that exposes it (withdrawn as it stands: section 9)

```rust
/// Decodes into `out` and returns the bytes written. On error `out`'s contents are unspecified.
pub fn decode_parallel_into(data: &[u8], threads: usize, out: &mut [u8]) -> Result<usize, Error>;
```

One function, no type to own and no threads kept. A caller who does not know the size starts
with `decode_parallel` and passes that vector to later calls. A hidden function,
`placed::contiguous::try_decode_into`, already does this on the direct route. A public one
would still need:

- an error for a buffer that is too small, which `Error` does not have today;
- the same result where the direct route is not used: fewer than eight cores, a CPU quota, or
  output past the route's limit;
- the malformed-input tests, since a refused attempt leaves partial bytes in the caller's memory.

`&mut Vec<u8>` looks friendlier but is a worse fit: growing it safely means zeroing the slack,
which #3634 measured at 46 ms on a 210 MB output. `ParallelDecoder` is not justified by large
files. It could be by many small ones, which is a separate decision.

## 4. Asking for pages in batches recovers a small part

The arm for the i9 keeps the fresh buffer and asks for each block's pages in one request. In
the same factorial it read 0.966 [0.952, 0.980] and 0.975 [0.959, 0.991] on x4 repeats, and
0.980 [0.952, 1.008] and 0.979 [0.960, 0.998] on distinct blocks: roughly 10 ms of the 70. The
kernel still has to zero every page; batching saves only the separate faults.

The i9 prediction, frozen before any i9 data, is 0.97 on both. #3709 read 0.955 for the same
idea on 0.5.33.

## 5. The i9 test, and what stands between it and the queue

The recipe was re-pinned the same day to `f90814c81981a79478f63ddde203ea283016a7bf`, the 0.5.35
release candidate, still before any i9 data. #3873, the only `src/` change between the pins, sets
the stream decoder's workers at 10 threads and does not touch the direct route. The mutant,
refusal and dry-run checks were repeated there and pass.

`bench-direct-prefault-r2-i9` replaces #3709's recipe, which could not have run usefully:

- **Its pin is 0.5.33.** On 0.5.35 its staging would also have asked the lent reader's
  admission rule instead of `decode_parallel`'s.
- **The distinct corpus already pinned leaves the route under test.** It decodes to 2.67 GB; the
  direct route fills 1 GiB, discards it and starts again on the stream route. The new recipe
  cuts 1,200 blocks from the same chunks. The closed `spell-inline-long` transfer test used the
  full corpus, so its distinct-block row describes that fallback. Its verdict read x4 alone and
  stands.
- **Minor faults cannot show the switch worked**, because Linux counts populated pages too.
  Each row instead reports the bytes requested, and the scorer voids the run without them.

The dry run (`just validate-bench-direct-prefault-r2-i9`) passes on the VM.

**The reservation.** The #3628 lease (`contiguous-large-output`, parked) reserves `Justfile` and
`.just/bench.just`. The new recipe sits in `.just/stage-counters-i9.just`, so nothing has to
move for this test. #3628's head no longer changes `.just/bench.just` either; its holder can
drop that path. If #3628 merges first, `attempt_budget` changes and this pin should be restaged.

**Still needed, in order:** the 0.5.35 recalibration finishes and the release is tagged; an
independent review of the recipe's exact head; a live hold on `whole-output-provisioning`; the
queue row and ready signal.

**The queue row's claim.** The run-signal gate takes a row only from a workstation-queue claim that
names the recipe. The `whole-output-provisioning` card is neither, so that card edit has to land
with the row.

**Review.** Independent review 6457530613 at `7f36fa81` said NOT FIT TO QUEUE for one reason: the
registration demanded an unchanged `Cargo.lock`, which a release bump always changes. The arms,
`unsafe`, timing, scorer and run script held up. The condition now allows `mibz2`'s own version line
and nothing else. The same change makes the scorer read the harness's `err` field (it read `error`,
so that check did nothing), says what process wall covers, says that only a rise in peak RSS
guards, and makes a missing `lbzip2` stop the run with a message. No arm, threshold or prediction
changed, and there is still no i9 data. The corpus step needs the network the first time, so the
recipe cannot build its inputs under Podman housing.

**The admission gate.** Review 6457673062 at `b34494a1` said FIT TO QUEUE, but the workstation would
have refused that commit: since #3854 it takes only a recipe that CI validated at the pin, and CI
validates only recipes listed in the pin's own queue file. `python3 bench/ab_recipe_ci.py admit`
shows it without queueing anything. The branch now lists the recipe, without a pin, and the dry run
fetches `lbzip2` when the machine has none. The i9 run itself is unchanged.

## 6. Checks on the staged arm

- libbzip2's bytes on all five corpora in both builds, and across all nine reuse arms.
- 1,200 seeded mutants: the switched arm, the plain arm and one-thread `decode` give the same
  error every time. The switch had acted on 1,032 of them. No mutant decoded.
- With every page request refused (ENOMEM, EFAULT, EINVAL), the output is still exact.
- Under address-space limits both arms abort and succeed at the same sizes. The abort is an
  existing allocation failure, not new.
- **Not done:** a hard physical-memory limit. It is required, with a B5 review, before any
  production change.

## 7. Against the predictions

The large-file predictions for the buffer held on x4 (0.80) and were somewhat optimistic on
distinct blocks (0.83). Small files were wrong: scratch was predicted at 0.65 and read 0.93-0.94,
and all three at 0.60 against 0.74-0.79. First calls were predicted within 2% of all-fresh; no
clear departure appears, but the intervals are too wide to confirm it.

## 8. Parked

The one-thread production change waits for the i9 result above. Fusion alone was flat, so no
workstation slot goes to the one-thread combination before then.

## 9. Different files in sequence: the slice alone is not enough

Section 2 repeats one file, which is the best case for a kept buffer. Here six different pieces of
the distinct corpus (250 to 700 MB decoded) are each decoded once in one process, at `f90814c8`,
six paired rounds. `into` uses the proposed function as documented: keep the first output, decode
into it, and when a file does not fit, decode it fresh and keep that. `roomy` starts with a 1 GiB
buffer. Total time, calls and frees, against a fresh output every time (default, aligned build):

| order | `into` | `roomy` |
|---|---|---|
| largest first | 0.872 [0.831, 0.915], 0.914 [0.843, 0.991] | 0.866 [0.831, 0.903], 0.886 [0.789, 0.995] |
| mixed | 1.002 [0.955, 1.050], 1.009 [0.955, 1.065] | 0.850 [0.827, 0.874], 0.839 [0.795, 0.886] |
| smallest first | **1.645 [1.597, 1.694], 1.660 [1.578, 1.747]** | 0.880 [0.837, 0.925], 0.905 [0.869, 0.943] |

- **First call:** no arm shows a gain or loss beyond noise. Reuse pays from the second file.
- **A file that does not fit is decoded twice.** The route fills the buffer, finds no room and
  throws the work away: in mixed order the 700 MB file takes 816 ms against 534 ms fresh.
- **With room, different files keep the gain:** 10-16% of total time here.
- **Peak memory** is about the same in every arm (976-1,000 MiB, inputs included), but a kept
  buffer stays resident between calls.

The frozen rule required `into` to be no slower in all three orders. It fails in smallest-first, so
**the slice-only function is not proposed on its own.** The predictions were 0.84, 0.98 and 1.45;
the loss when files grow is larger than predicted.

**Next, before any API is chosen:** grow the buffer and continue instead of refusing. The route
already keeps its plans and block buffers when an epoch stops for room, and #3628 uses that to
avoid the second decode. The test is the same three orders with a `&mut Vec<u8>` that grows between
epochs, charging the copy of the finished prefix and the zeroing of new room.

Every arm gives the same bytes for each file, and each length matches the piece that was compressed.

## 10. The i9 result: SLOWER, and the arm is closed

`bench-direct-prefault-r2-i9` ran once on the i9-10900K, 12:28 to 12:36 UTC, at pin
`c866db5fb420d8167fdd89e6f4b2aa44fd9dba2d` (decoder source `f90814c8`, the same code as v0.5.35
apart from the version line). Bundle `direct-prefault-r2/run-20261222T122812Z.tar.gz` on `evidence`,
sha256 `1e108ba4a0ea2053a9c776941d29da57ca42cbd0b6330d3119d82d0e047f4702`. The reviewed scorer,
rerun on the raw rows, gives the same verdict. Rows and verdict: `r2/results/i9/`.

Default build, 10 threads, 16 paired rounds, batched requests over first touch:

| corpus | call ms | call time | process wall | CPU | peak RSS |
|---|--:|---|---|---|--:|
| Wikidata x4 | 136.5 to 142.8 | **1.0373 [1.0181, 1.0568]** | 1.0308 [1.0171, 1.0446] | 1.0027 | 0.9997 |
| 1,200 distinct blocks | 230.1 to 235.2 | **1.0289 [1.0143, 1.0438]** | 1.0184 [1.0071, 1.0298] | 1.0068 | 1.0008 |
| text-x8 | 64.9 to 65.0 | 1.0007 [0.9802, 1.0216] | 0.9958 [0.9797, 1.0120] | 0.9753 | 1.0010 |
| text (switch off) | 14.4 to 14.5 | 1.0154 [0.9825, 1.0495] | 1.0140 [0.9822, 1.0467] | 1.0089 | 1.0000 |
| random (switch off) | 14.0 to 14.1 | 1.0090 [0.9940, 1.0243] | 1.0054 [0.9909, 1.0200] | 1.0037 | 0.9937 |

- **Verdict:** SLOWER by the frozen rule, on both Wikidata corpora. The registration says that
  closes the arm, so there is no production candidate.
- **Aligned build** (reported, never deciding): 1.0388 [1.0215, 1.0564] and 1.0226 [1.0171, 1.0282].
- **Parity:** every row has libbzip2's bytes, and every row's arm checks passed.
- **Other load:** a median of at most 0.11 of a CPU on the Wikidata cells, about the same in both arms.
- **Against the prediction:** wrong. It was 0.97 on both, with 0.94-1.00 for x4. It also called the VM
  ratio an upper bound on the gain, but did not allow for a loss.

**What it shows.** System time fell, by 11 ms of CPU on x4 and 27 ms on distinct blocks, so the
requests did make page provisioning cheaper. Total CPU did not fall, because user time rose, and
the call took longer. The cause was not measured. Two candidates: the request zeroes about 880 KiB
before the copy, more than this CPU's 256 KiB L2, so the copy misses on lines first touch would have
left warm; and the request takes the process's memory-map lock, where ordinary faults on this
kernel can usually avoid it. The 128 KiB arm (#3882, #3884) bears on the first.

**A ceiling for the i9.** All system time in the plain call is 238 ms of CPU on x4. Spread evenly
over 10 threads that is about 24 ms of a 136.5 ms call, and it includes more than page provisioning.
That is arithmetic, not a matched measurement: the i9 cost of fresh memory still needs the
kept-buffer arm of section 1 run there. The 70 ms VM figure does not transfer.

**Not ruled out:** smaller requests, huge pages, and reused buffers, which remove the zeroing as
well as the faults. The one-thread combination's exploratory gain used this same whole-block
request on a VM, so it stays parked; it should not go to the i9 in that form.

**Queue order.** The owner asked for this run to follow the four 0.5.35 History rows. Its row was
placed after them, but the runner skips rows with no current ready signal, and theirs had not been
set, so this ran first, for 10 minutes. The author should have checked their signals, or held this
recipe, before merging the row. None of the four was signalled during the run.

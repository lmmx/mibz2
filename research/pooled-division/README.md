# Equal-core whole-block pool: the build and its VM screen

Claim: `pooled-division-equal-cores-i9`. This is the investigation's append-only record. Its
question is the claim's: at the same 10-core budget on the i9-10900K, does a pool of
whole-block workers beat the shipped plan (a serial scanner, OpenCells workers and the reader)
on Wikidata x4 wall, with the guards and peak RSS intact?

## Why this route

The serial scanner takes about 140 ms of the 174.9 ms v0.5.23 reference (Wikidata x4, 839 MB
decoded, pinned 10T), so no worker-side work can take the shipped plan past about 6 GB/s, and
10 GB/s is 83.9 ms ([DECODER.md](../../frontier/DECODER.md)). Prior attempts at removing the
serial scan, and how this differs from each:

- **Pooled scan (#942, KILL, 26 November).** Equal *worker* counts: the control kept its
  scanner core, so moving the scan onto the workers lost below the knee. It also kept a serial
  chain copy and a symbol queue. This arm has no scanner thread, no handover, and is compared
  at equal *cores*, after the forward lanes made the workers cheaper (#1775).
- **Within-block self-synchronisation (dead-ends, STOP):** about 30x redundant decode. Here every
  candidate is a 48-bit block magic, so each block is read once from its exact start; only
  magics inside a block's payload are wasted, and they are rare (none on Wikidata).
- **Whole-stream split (multistream-head-split, STOP on the i9):** independent full decodes and a
  serial append. Here blocks, not streams, are the unit, and delivery overlaps decoding.
- **The research pool (`decoder-composition-capability` V5/V6/V8):** the same shape, but with
  about 100 vendored unreviewed unsafe sites. This build uses production's own kernels inside
  the crate, and the finder is `#![forbid(unsafe_code)]`, so no new unsafe enters.

## The build (`src/pooled.rs`, feature `pooled-division`, never default)

1. A stride-4 finder (the F4 construction from `research/parallel-bitstream-scan`, proof in the
   module header) lists every block magic at any bit offset, in disjoint stripes on the workers.
2. Workers take candidates by an atomic counter, at most `4 x workers` past the block being
   delivered (production's `SLOTS_PER_THREAD`), and decode each with
   `block::read_item_with_scratch` and `decode_owned` on `Scratch<OpenCells>`, recycling
   output buffers the calling thread hands back.
3. The calling thread follows the exact chain: stream header, each block at the bit its
   predecessor ended, the end marker and the stream's combined CRC, the next stream or the
   end of input. The level a candidate was read at (that of the `BZh` just before it) must
   match its stream's.
4. Anything the chain does not accept (a gap, an error, a level mismatch, trailing bytes)
   decodes the input with `decode_parallel(data, threads)` instead, so errors and bytes are
   production's on every input.

`examples/ab.rs` gains `mibz2-pooled` (`threads - 1` workers beside the delivering thread) and
`mibz2-pooled-w` (`threads` workers). Both read the file whole inside the timed region and copy
the bytes through a 4 MiB buffer into the hash, as `drain` does for the production arm, so the
delivery copy is charged to both.

## Attempt 1: exactness and a VM screen (7 December 2026)

Pins: build on `292ee01a` plus this branch's working tree; Rust 1.99.1; a 4-vCPU Intel Xeon @
2.30 GHz cloud VM, unpinned, shared. Exploratory, not target-machine evidence.

- **Exactness** (`data/vm-check.txt`, `pooled_division check`): Wikidata (431 blocks,
  209,700,196 bytes, corpus SHA-256 checked) and eleven guard files, each at 1, 2, 3, 4 and 10
  threads, against `decode_parallel`: **60/60 identical**, bytes or `Error` values. The files:
  3 MB random (level 9), synthetic text at levels 1 and 9, their concatenation as one
  mixed-level multistream file, a tiny runs stream, the multistream file truncated, the same
  with a corrupted payload byte, a stored-CRC bit flip, trailing garbage, an empty file and a
  non-bzip2 file. (The log's final panic is a missing extra path on the command line, after
  the 60 checks.) The finder's unit test checks every bit offset against a bit-by-bit reference
  at 1, 2, 3 and 7 stripes.
- **VM timing** (`data/vm-ab-2-4t.jsonl`, `ab run --rounds 6 --settle 0`, Wikidata, ratios to
  the production `mibz2` arm, paired by round):

  | threads | arm | wall ratio [95% CI] | CPU ratio [95% CI] | peak RSS |
  |---|---|---|---|---|
  | 2 | `mibz2-pooled` | 1.461 [1.213, 1.760] | 0.716 [0.608, 0.843] | 25 vs 55 MB |
  | 2 | `mibz2-pooled-w` | 0.800 [0.687, 0.932] | 0.749 [0.663, 0.845] | 30 vs 55 MB |
  | 4 | `mibz2-pooled` | 0.840 [0.708, 0.998] | 0.729 [0.618, 0.860] | 36 vs 86 MB |
  | 4 | `mibz2-pooled-w` | 0.843 [0.723, 0.984] | 0.836 [0.729, 0.958] | 41 vs 86 MB |

  A second, in-process timer (`data/vm-time-{2,4}t.tsv`, `decode_parallel` against the pool's
  `Vec` output, 9 rotated rounds) agrees in sign: at 4 threads 171-177 ms against 220 ms, with
  0.81-0.84x the process CPU.
- **Reading.** The pool spends about a quarter less CPU than production for the same bytes:
  it has no scanner-to-worker symbol handover, no symbol queue, and a smaller window. With one
  worker fewer than threads it loses at 2 threads, where one worker must do everything; with
  as many workers as threads it wins at both counts on this VM. None of this prices the i9's
  10 physical cores, its L3 or the shipped pinned plan, which is the claim's question.

**Next:** freeze the C6 registration (below) against the shipped arm at the
i9's 10T budget, with the guard panel and RSS bars, before any physical data.

## Registration (frozen before any physical data, 7 December 2026)

`bench/cooperative/bench-pooled-division-i9.json`, schema 2, purpose `comparative-development`,
investigation `pooled-division-equal-cores-i9`. Diagnostic for this question: no production
default follows from any outcome (C1a); a PASS names the smallest adoption claim, which then
needs its own C6 adoption registration.

- **One executable.** `prepare` builds `ab` with `--features pooled-division` at the dispatched
  pin. The feature adds the `pooled` module and the two arms and changes no production code
  path, so the shipped arm `mibz2` (`BzReader::parallel`, the plan `StreamDecoder::new` chooses
  for the affinity it sees) and the pool arms differ only in the decoder called. No
  cross-executable confound.
- **Arms**, in registered order: `mibz2` (reference), `mibz2-pooled` (`T - 1` workers and the
  delivering thread: the primary arm), `mibz2-pooled-w` (`T` workers and the delivering thread:
  secondary, reported).
- **Threads and affinity:** 4, 10 and 20, `--spread` (a run of `T` threads where the machine has
  at least `T` physical cores is pinned to one CPU on each of `T` cores; at 20 it runs on every
  CPU). On the i9-10900K, 10 is the claim's equal 10-physical-core budget: production sees ten
  allowed CPUs on ten cores and chooses its pinned 10T plan (7 OpenCells workers, scanner,
  reader; `src/parallel.rs`, `TRIMMED_WORKERS`). Each run records its `cpus` set. 4 is the smaller machine; 20
  (SMT) is reported.
- **Files:** `corpora/wikidata.bz2` (primary), and the guards `text`, `runs` (the pinned A6b
  probe copies), `random` and `records` (`ab gen DIR 1` at this commit, deterministic; committed
  under `corpora/`). SHA-256 pinned in the plan.
- **Grid:** 2 batches of 6 global rounds (6 = 2 x 3 arms, each batch balanced by `ab`'s
  rotate-and-reverse order), 1 discarded warmup per batch, `--settle 0 --prespin-ms 100
  --sysfs-state`, 60 s settle before each batch; `batch_seconds` 600, `budget_seconds` 1200,
  `investigation_budget_seconds` 3600 (room for one evidence-informed variant, frozen here
  before its data). Regime keys as the A6b plans'.
- **Exactness:** every run of every arm on a file has one output hash (`verify_grid`); any
  mismatch is VOID.

### Frozen decision rule

Scoring runs only after `verify_grid` accepts the complete grid. Per (file, threads) cell,
paired by global round, the ratio of walls `arm / mibz2`, summarised by
`bench/coop_decoder.py`'s `geo_ci` (geometric mean, 95% t-interval; below 1 means the pool is
faster). The primary cell is `mibz2-pooled` on Wikidata at 10 threads.

1. **PASS** if all hold:
   - the primary cell's interval high end is below **0.97**;
   - its median `rss_kb` ratio to `mibz2` on Wikidata at 10 is at most **1.05**;
   - no guard cell at 10 (text, random, records, runs) has `mibz2-pooled / mibz2` with interval
     low end above **1.02**.
2. **STOP** if the primary cell's interval low end is at or above **0.99** (no gain at the
   claim's budget).
3. **RESCUE** if not PASS or STOP and the primary interval's high end is below 1.00: a real gain
   that misses a bar. The reading names which bar and the distinct mechanism a rescue would
   change (for example the delivering thread, the window or the guard's straggler shape); never
   an unchanged retry.
4. Otherwise **INCONCLUSIVE**.
5. **Reported in every case, not deciding:** `mibz2-pooled-w` in every cell; both pool arms at 4
   and 20; the process CPU-seconds ratio and RSS ratio in every cell; the `cpus` set and
   `observed_threads` each run records at 10 (a set that is not ten CPUs on ten distinct cores
   is flagged, since production then plans for a different affinity than the claim's control).

**Evidence-informed variant (pre-registered option, within the 3600 s ceiling).** After the
readback, at most one variant: more rounds in the cell with the widest primary interval, or the
pool's window (`WINDOW_PER_WORKER`) at 2 or 8, at 10 threads on Wikidata and text. Frozen in this
file before its data.

## Pre-data review corrections (C6, 7 December 2026)

One independent review by a different agent (not the author) of head `b1803771`: **REVISE**, two
blocking findings, eight non-blocking. The code was found exact and safe: no unsafe, production
paths untouched, the window free of deadlock, `--spread` at 10 confirmed to give production's
pinned lazy 7/28 plan (`spread_list` → `trimmed` → `pinned_one_a_core` → `trim_cell`), 0
fallbacks and 0 unconsumed candidates on all five registered corpora, and 275/275 identical
outputs or errors on 55 adversarial files (truncations, bit flips, shifted trailing copies, empty
and lone-header streams, lied levels, a fake trailing stream). This one targeted correction
round applies before any physical data; these clauses supersede the Registration above where
they differ.

**Code (blocking 2, non-blocking 3).** A candidate the chain passes (a magic inside a block's
payload) no longer keeps its result: `take` drops the results it skips into the capped buffer
pool, a worker discards a result the chain has passed, and a worker never starts a candidate
the chain has passed. Skipped work therefore holds no memory past the window. A drop guard halts
the workers however the chain ends, a panic included. New test `false_candidates_stay_exact`
injects a false candidate every 97 bits of a real multi-block stream: exact output at 1, 2 and 4
workers, and production's error on its truncation. `data/vm-check-2.txt`: 360/360 identical
(the registered corpora, the earlier guards and the reviewer's 55 adversarial files, at 1-10
threads). `roles.candidate` moves to the corrected source.

**Departures from the claim's stop test, stated (blocking 1).**
- *Wikidata x1, not x4.* Cooperative `measure` plans pin in-repository corpora by SHA-256 (as
  A6b's do); the x4 file (47 MB compressed) is not one. At x1 (209.7 MB decoded, about 50 ms a run
  on the i9) process start, the whole-file read and the finder pass are larger shares of the wall
  than at x4, so this grid is conservative for the pool's fixed costs, but its verdict is about
  **Wikidata x1**. The 174.9 ms / 839 MB figures in this record's opening are x4 and are not
  comparable with this grid. A PASS here makes an x4 confirmation a precondition of the
  adoption claim it names.
- *Settle.* The per-run busy gate is restored: `--settle 2` (2 s sampled before each run, as the
  stop test asks), plus the 60 s settle before each batch. Batches are resized accordingly (below).
- *RSS calibration.* `docs/notebook/2026-11-28-rss-bound-calibration.md` is the basis of the 1.05
  RSS bar: under the null, i9 k = 10 Wikidata paired geometric means reach about 1.037.
- *Finder.* The finder runs as a striped pre-pass on the worker threads; it is not overlapped
  with decoding, and no overlapped arm is built. Its time is charged inside the pool arms.
- *Bounded wasted work* is shown by construction and the injected-candidate test, not timed on a
  crafted corpus; a timed false-magic guard is a precondition of the adoption claim.

**Decision-rule clarifications (non-blocking 4-9).**
- *Codegen confound:* the `mibz2` arm is production's source compiled in a build that also
  contains the pool's callers, so its inlining may differ from shipped v0.5.23. It is the matched
  in-executable control, not a measurement of the released binary.
- *Guards:* in addition to the interval clause, **no guard cell at 10 has a point above 1.03**
  (`mibz2-pooled / mibz2`). Guard RSS ratios at 10 are reported, and one above 1.15 is flagged.
- *RSS statistic:* the median over rounds of the per-round paired ratio `rss_kb(arm) /
  rss_kb(mibz2)`.
- *No A/A arm:* both arms run in one executable and process shape, so the cross-executable
  shift A6b's A/A guarded against does not arise; the paired interval carries the noise.
- *Plan identity:* each run at 10 must record a `cpus` set of ten CPUs on ten distinct cores;
  otherwise the cell is flagged as mis-planned and not judged.
- *Fallback:* the chain's path is deterministic per input and was checked at this pin to take no
  fallback on any registered corpus; a timed run that fell back would show the shipped decoder's
  CPU signature added to the pool's, and a cell whose pool CPU exceeds `mibz2`'s by more than
  half is VOID.
- *Batch sizing:* 315 runs a batch (5 files x 3 threads x 3 arms x 7 rounds); with the 2 s gate,
  the 100 ms prespin and about 0.1-0.4 s a run, about 13-15 minutes. `batch_seconds` 1500,
  `budget_seconds` 3000 (within the 3600 s investigation budget).

## Attempt 2 registration: a harness defect, a budget-only re-registration (8 December 2026)

**What happened to attempt 1.** `bench-pooled-division-i9` ran at `b4249953` as attempt
`20261207T021258Z-b42499532d50` (receipts on `origin/evidence`). Batch 0 measured 270 samples in
680.7 s and was archived as a partial bundle (`sha256 f86fa715…`, evidence commit `cb94c459`).
Batch 1 measured and then the attempt ended with exit 1 at 02:38Z without final evidence. The
cause is in the harness, not the decoder: `bench/coop_measure.py`'s `verify_grid` required one
output hash across the *whole* grid, while this plan registers five corpora, each with its own
decoded output. Replaying the archived batch-0 record through the pin's verifier (a one-batch
copy of the plan) raises `output hashes differ: 5 distinct`; every one of the five files has
exactly one hash across all arms, thread counts and rounds. The final bundle therefore failed
`verify` inside `publish_batch` before it was tarred or submitted, so batch 1 survives only in
the workstation's local attempt state. This is the first multi-file `measure` plan; the
fixture's fake `ab` gave every file the same hash, which hid the defect. The fix checks one
hash per registered file, which is what the registration above already says ("every run of
every arm on a file has one output hash").

**Attempt 2.** A new experiment, the same question, arms, corpora, threads, grid, settle,
regime keys and frozen decision rule above, unchanged. Only two things differ from attempt 1:

- the pin: `bench/pooled-division-i9-r2`, which is `b4249953` plus the verifier fix (only
  `bench/coop_measure.py` and its test) and this re-registration. `git diff --quiet 16a38fbb
  <pin> -- src Cargo.toml Cargo.lock examples/ab.rs` holds, as the plan requires;
- the budget: `batch_seconds` 1100 and `budget_seconds` 2200 (was 1500 and 3000), so that the
  experiment fits the investigation's 3600 s ceiling even if attempt 1's unreceipted batch 1
  (about 700 s, by batch 0's 680.7 s) is charged with its receipted 680.7 s: 680.7 + 700 + 2200
  = 3580.7 s. A batch measured 680.7 s against the new 1100 s bound (1.6x).

Attempt 1's batch 0 is partial evidence only and is not pooled into attempt 2's scoring;
attempt 2 is scored on its own complete grid. The re-registering agent read batch 0's per-cell
medians before this re-registration; nothing here bears on the decision rule, which stays as
frozen above (C2 unchanged). Attempt 1's local batch 1 may still be published from the
workstation (`cooperative.py --verify` with the fixed verifier), but nothing waits on it.
With attempt 2's spend, the pre-registered evidence-informed variant has about 20 s of the
ceiling left, so it needs a new investigation budget decision before it can run.

## Attempt 2 readback: STOP (8 December 2026)

Bundle `bench-pooled-division-i9/20261208T011628Z-8454a44b7337-batch-0001.tar.gz` at evidence
commit `6261efa8`, SHA-256 `f6a9704e3e17fb13…` checked against the receipt; both batch records
match their `.sha256` files. Pin `8454a44b`, registration `ee572436f7caf2fd`, i9-10900K, exit 0,
`COMPLETE registered grid`. 540 samples (5 files x 3 thread counts x 3 arms x 12 paired rounds),
0 errors, one output hash per file across every arm, thread count and round. Scored with
`bench/coop_decoder.py`'s `geo_ci` on `arm / mibz2` wall, paired by (batch, round), exactly as
frozen above; attempt 1's partial batch 0 is not pooled.

**Primary cell** (`mibz2-pooled`, Wikidata x1, 10 threads `--spread`): geometric mean **1.1384**,
95% interval **[1.1315, 1.1454]**; median paired RSS ratio 1.503; process CPU ratio 1.291
(medians 56.7 against 49.8 ms wall, 0.475 against 0.368 CPU-s, 66.7 against 44.3 MB).
The interval's low end is above 0.99, so rule 2 applies: **STOP**. PASS fails every bar it can
(wall, RSS); the guard clauses hold (all four guards at 10 are faster: interval highs 0.75-0.92,
no point above 1.03) but cannot rescue a primary loss.

| Wikidata x1 | 4T | 10T | 20T |
|---|---|---|---|
| `mibz2` wall / CPU-s / RSS | 126.0 ms / 0.422 / 67.1 MB | 49.8 ms / 0.368 / 44.3 MB | 47.65 ms / 0.388 / 45.9 MB |
| `mibz2-pooled` ratio [95%] | 0.934 [0.915, 0.953] | 1.138 [1.132, 1.145] | 1.499 [1.457, 1.543] |
| `mibz2-pooled-w` ratio [95%] | 0.813 [0.800, 0.826] | 1.217 [1.206, 1.229] | 1.536 [1.484, 1.589] |
| pool CPU-s (pooled) | 0.357 | 0.475 | 0.782 |
| pool RSS ratio (pooled) | 0.52 | 1.50 | 2.52 |

Reported, not deciding: guards at 10 (`mibz2-pooled / mibz2`) text 0.898 [0.878, 0.919], runs
0.722 [0.691, 0.753], random 0.843 [0.827, 0.858], records 0.861 [0.841, 0.881]; the guards'
wins hold at 4 and 20 too (text 4T 0.989 [0.968, 1.011] the only interval spanning 1). Text's
CPU ratio is about 1.44 at 10 and 20. Both Wikidata 20T pool cells are VOID by the fallback
clause (pool CPU about 2.0x `mibz2`'s); they are reported only.

**Plan identity, stated.** `bench/coop_measure.py` keeps `arm, file, threads, round, position,
wall, cpu, rss_kb, hash, err, termination` from each `ab` record and drops the `cpus` and
`observed_threads` fields `ab` writes, so the bundle cannot show the per-run CPU set the rule
asks for at 10. The batch's machine record shows ten cores (`core_cpus` 0,10 ... 9,19) and the
full 20-CPU affinity; `--spread` at 10 maps to one CPU on each core by the path the C6 review
traced (`spread_list`). The verdict does not depend on it: whichever affinity the control saw,
the shipped arm is 47.65-49.8 ms at 10 and 20 threads while the pool is at least 13% slower at
both, so no plan production could have chosen at 10 moves the primary low end below 0.99.
Carrying `cpus` and `observed_threads` into cooperative samples is a harness repair for the
next multi-thread `measure` plan, outside this claim's paths.

**What it shows.** Below the knee the pool is the better division: at 4 threads it is 7%
faster (19% with T workers) on Wikidata with half the RSS and 15% less CPU, matching the VM
screen's 3-4 core result. Above it the pool's whole-process CPU grows with its thread count
(0.357 → 0.475 → 0.782 CPU-s) while the shipped plan's stays flat (0.42 → 0.37 → 0.39), and its
RSS grows with the window (about 6.7 MB a worker). The equal-core gain the VM extrapolated did
not survive the i9's ten cores at x1: the shipped plan's 49.8 ms there is under the pool's
4-to-10 scaling (117.65 → 56.7 ms, 2.07x for 2.5x the threads). Scoped: the unfused whole-block
pool with a striped, unoverlapped finder pre-pass, `WINDOW_PER_WORKER` as built, Wikidata x1,
i9-10900K. Not ruled out: a pool that bounds its above-knee CPU growth (where the growth goes:
idle-spin, finder stripes, window allocation) or that is used only below the knee; the
evidence-informed variant has no budget left in this investigation (about 20 s).

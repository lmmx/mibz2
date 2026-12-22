# Reusing the output buffer: the i9 experiment, and growing without decoding twice

22 December 2026. Research only: no `src/`, API or default change. The i9 recipe is designed and not
queued; the owner sees the reviewed design first. All timings below are from a 4-vCPU VM.

Owner direction: isolate output-buffer reuse from thread-pool and scratch reuse on the i9, first and
later calls apart, with distinct Wikidata blocks and sequences of differently sized files; in parallel,
grow and continue without decoding twice, building on #3628; charge every allocation, growth and copy.

## Pins

| | |
|---|---|
| decoder source, every arm | v0.5.35, `de62367f42d7912b58bc93cbffe32e556aa2a11a` |
| predictions, before any repeated growth run | `a0f0761be6f` (one unpaired pass of each arm had been seen; it is listed there) |
| registration, rule, harness | `research/whole-output-provisioning/r3/` |

## 1. Growing a kept buffer

#3628 already solves the decoding half. When a block does not fit, the workers join with it decoded and
unwritten, the destination grows, and the next epoch continues from the same plans. What it left as a
fallback is the growth: it reserves in place and zeroes the new bytes on one thread.

Six different files, 250 to 651 MB decoded, each decoded once in one process. Total of every call and
free against a fresh output each time, six paired rounds, default / aligned build:

| growth | smallest first | largest first | mixed | peak RSS |
|---|---|---|---|--:|
| zero in place (#3628) | 1.056 / 0.962 | 0.843 / 0.868 | 0.927 / 0.925 | up to 1.11 |
| new vector, prefix copied in parallel | 1.075 / 0.971 | 0.815 / 0.905 | 0.892 / 0.932 | up to 1.58 |
| replaced before decoding | 1.058 / 0.993 | 0.811 / 0.920 | 0.907 / 0.894 | up to 1.02 |
| **mapping extended before decoding** | **0.890 / 0.843** | **0.852 / 0.915** | **0.869 / 0.879** | up to 1.02 |
| 1 GiB from the start (ceiling) | 0.897 / 0.894 | 0.830 / 0.933 | 0.854 / 0.853 | up to 1.02 |

**The mapping shows no resolved cost over the ceiling: 0.874 against 0.876 over the six cells.** (Cell by
cell, against the ceiling itself, it is 0.94 to 1.03, with intervals up to 1.12.) The route already estimates
the output before decoding. Extending the mapping to that estimate costs address space and one system
call: the kernel moves page tables, not bytes, and untouched pages cost nothing. So the usual case is
no longer "grow and continue" but "make room first", and the epoch join is left for run-heavy blocks
that beat the estimate. The slice that r2 rejected took 1.65 smallest first.

Smallest first is where the others lose, and the one order where the mapping's lead over them is
resolved: each larger file pays to zero, copy or fault pages again.

**Limits.** `mremap` is Linux only and the mapping is not a `Vec`, so an API built on it returns its own
buffer type or needs a fallback elsewhere. A kept buffer stays resident between calls, about 0.9 GiB
here against 0.3 GiB when outputs are freed. #3634 and #3653 proposed buffer types; neither
tested growth during a decode.

## 2. Checks

- 576 decodes started from rooms of 1 byte to just over the output, at 1, 3, 4 and 10 workers, on eight
  small inputs including run-heavy and multi-stream ones: every one accepted, with one-thread `decode`'s
  bytes. Log: `r3/results/checks.txt`.
- 4,800 damaged inputs: no room accepts what one-thread `decode` rejects or refuses what the fresh route
  accepts. A good file decoded into the same room afterwards is exact.
- With every `mremap` refused, the larger file is refused and the room still decodes what fits.
- Not done: a hard physical-memory limit, and B5 on the two system calls. Both are required before any
  production change.

## 3. The i9 experiment

`bench-output-reuse-i9`; the rule and arms are in the registration's README. In short:

- One binary; buffer, scratch and threads each kept alone, then scratch with threads, then all three;
  plus the public `decode_parallel`, to show that the staged route stands for it.
- First call and later calls judged apart; call time decides, with process wall, CPU and peak RSS beside.
- The six files in three orders, two laps, fresh against the growing mapping and the 1 GiB ceiling.
- MATERIAL needs later calls at least 3% faster on both Wikidata corpora, beyond noise, against both the
  staged route and `decode_parallel` itself.

**Prediction:** 0.88 on Wikidata x4 and 0.91 on distinct blocks for later calls, nothing on the first,
and 0.92 for each sequence. The VM's 0.77 is not expected: on the i9 the plain call spends about 24 ms a
worker in the kernel, of 136.5 ms.

**Order.** It goes after #3884's 128 KiB test. A row that is ready runs before an earlier row that is
not signalled, so the row is not merged until that test has run.

## 4. Review

Review 6465438548 at `9dc10f68` said NOT FIT TO QUEUE. The comparison of the kept buffer with a new one and
the `unsafe` code held up. Two things blocked, both fixed before any i9 data:

- CI could not build Wikidata x4, because its machine has no `lbzip2` and the recipe no longer fetched it.
  The local dry run had missed this because the inputs already existed. It is now run from a clean checkout.
- In the two-arm guard cells the new-buffer arm always ran first, because rotating and then reversing two
  arms cancels. Orders now come in reversed pairs, and a test checks every pair of arms.

It also showed that rows of one arm could stand in for another without voiding the run. Each arm now has to
prove what it kept, and MATERIAL is also judged against `decode_parallel` itself. The arms, corpora,
rounds, thresholds and predictions are unchanged.

Review 6465750181 at `281a66fa` cleared both and found one more: the new page-fault check could void a
correct run on text-x8, whose 64 MB output is no larger than eight workers' scratch. That check now covers
only the Wikidata inputs and the sequences. The whole i9 plan was rehearsed on the VM at 10 workers, two
rounds on each build, 144 processes: none void. Arms that keep the buffer took at most 0.10 of the fresh
arm's later faults, and the others at least 0.92, against a line at 0.5. The dry run now uses 10 workers too.
One scorer test depended on set order and failed at random; it now passes under 40 hash seeds.

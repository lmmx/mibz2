# Reusing the output buffer: the i9 experiment, and growing without decoding twice

22 December 2026. Research only: no `src/`, API or default change. The i9 recipe was reviewed,
approved and run the same day: section 5 has its result. Timings in sections 1 to 4 are from a 4-vCPU VM.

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

## 5. The i9 result: MATERIAL WITH GUARDS; the growing sequence HOLDS

`bench-output-reuse-i9` ran once on the i9-10900K, 21:07 to 21:29 UTC on 22 December, at pin
`67c0573e918e6b98808284652fa7c007f0f2f3f9` (decoder v0.5.35, review 6466111675). Bundle
`output-reuse/run-20261222T210833Z.tar.gz` on `evidence`, sha256
`4cc6dcbb60a7ec96df621a1fb70c209d955d76cc61b716b51ba8affaa562190e`, as its receipt says. The pinned
scorer, rerun on the 616 rows, prints the archived verdict exactly: `r3/results/i9/verdict.txt`. No row
was void. This is about repeat calls. First-call page requests are a separate question, closed in
2026-12-22-direct-prefault-128k-readback.md.

**Same file, six calls a process** (default build, 12 paired rounds, ratio to keeping nothing):

| kept | x4, first call | x4, later calls | distinct, first call | distinct, later calls |
|---|---|---|---|---|
| nothing, ms | 136.5 | 138.1 | 232.2 | 230.3 |
| **output buffer** | 0.999 [0.987, 1.011] | **0.894 [0.892, 0.896]** | 1.000 [0.984, 1.016] | **0.923 [0.918, 0.928]** |
| scratch | 0.981 [0.965, 0.998] | 0.956 [0.954, 0.958] | 0.972 [0.966, 0.979] | 0.968 [0.963, 0.972] |
| threads | 1.012 [0.994, 1.030] | 0.996 [0.991, 1.000] | 1.000 [0.990, 1.011] | 0.989 [0.985, 0.994] |
| scratch and threads | 1.002 [0.983, 1.021] | 0.958 [0.954, 0.961] | 0.987 [0.970, 1.004] | 0.969 [0.965, 0.973] |
| all three | 0.989 [0.974, 1.004] | 0.843 [0.841, 0.846] | 0.989 [0.978, 1.001] | 0.897 [0.894, 0.901] |

- **Against `decode_parallel` itself** the buffer gives the same: 0.894 and 0.923. The staged route is
  REPRESENTATIVE (1.001 on both).
- **In time:** 14.5 ms of a 138 ms call on x4 (6.1 to 6.8 GB/s) and 17.5 ms of 230 ms on distinct blocks.
  That is 67% and 75% of what keeping all three saves.
- **The free is the larger cost.** Freeing a fresh x4 output takes the caller another 46 ms a call,
  outside the call's own time. With frees charged the buffer is at 0.729 and 0.815; process wall is
  0.809 and 0.859.
- **First calls do not change,** as expected: the buffer's pages are new then too.

**Six files of different sizes** (250 to 651 MB), each decoded once, buffer grown by extending its
mapping, all growth and frees charged:

| order | first pass | second pass | calls alone, first pass | peak RSS, MiB |
|---|---|---|---|--:|
| smallest first | 0.840 [0.828, 0.852] | 0.777 | 0.943 | 1033 to 1034 |
| largest first | 0.826 [0.814, 0.838] | 0.773 | 0.936 | 1034 to 1043 |
| mixed | 0.825 [0.817, 0.834] | 0.767 | 0.937 | 1038 to 1040 |

Growth cost nothing that could be resolved: calls against a 1 GiB buffer from the start are 0.998 to
1.001, no interval beyond 0.990 to 1.008. The size estimate was always enough, so no decode had to grow part way through.
That path has been tested for correctness only (section 1), not timed here.

**The guards that make it WITH GUARDS**

- **text (7.9 MB): later calls 1.109 [1.089, 1.128],** 10.5 to 11.7 ms, with four times the page faults.
  An exploratory VM check points at the allocator. When the caller frees an 8 MB output, glibc raises
  its mmap threshold and from then on recycles the workers' scratch as well; a kept buffer never
  triggers that. Stock, the kept buffer was at 1.12 there; with the threshold fixed low or high it was
  at 0.95 and 0.94. If that is the cause on the i9 too, keeping the scratch as well, or using a new
  buffer below some size, would avoid it. Neither was tested.
- **text-x8 (63.5 MB):** peak RSS 1.022; later calls 1.020 [1.000, 1.041], not resolved as slower.
- **random (2 MB):** peak RSS 1.051, under 2 MiB.
- **Memory between calls:** not a guard, but the main cost. The process holds 866 MiB instead of 69 after
  x4, and about 1,000 instead of 375 in the sequences.

**Small files** (32 of about 3.6 MB): buffer 0.918, all three 0.816. The staged route is not a fair
stand-in there: `decode_parallel` took 1.162 [1.099, 1.228] times as long. Not explained; no claim is
made against the public call on small files.

The aligned build, which never decides, agrees: 0.896 and 0.930; sequences 0.815 to 0.833.

**Against the predictions**

| predicted | measured | |
|---|---|---|
| buffer, later calls: x4 0.88 (0.82-0.94), distinct 0.91 (0.86-0.96) | 0.894, 0.923 | in range |
| first calls 1.00 (0.98-1.02) | 0.999, 1.000 | right |
| scratch 0.99 | 0.956, 0.968 | wrong: worth 6 to 8 ms |
| threads 0.99 | 0.996, 0.989 | right |
| all three 0.86, 0.90 | 0.843, 0.897 | close |
| sequences 0.92, second pass 0.90 | 0.83, 0.77 | wrong: frees cost more than allowed for |
| `roomy` within 0.01 of `map` | yes | right |
| small files: buffer 0.95, all three 0.80 | 0.918, 0.816 | close |
| guards, buffer 0.90-1.01 | text 1.109, text-x8 1.020 | wrong |

## 6. What it supports, and what it does not

The registration says this supports a proposal, not an acceptance run. The buffer alone gives most of the
saving, so the smallest API is one call and one buffer type:

```rust
pub struct OutputBuffer { /* private: a mapping on Linux, a Vec elsewhere */ }
pub fn decode_parallel_into<'a>(data: &[u8], workers: usize, out: &'a mut OutputBuffer)
    -> Result<&'a [u8], Error>;
```

The buffer is a type of the crate's, not a slice or a `Vec`: a slice cannot grow, and a `Vec` can grow
only by copying or by zeroing the new part. It would also need a way to give memory back.

Nothing is decided. Before any production change: the owner's choice of API; B5 on the mapping code; a
hard physical-memory limit test; a fallback where `mremap` does not exist, whose growth cost is
unmeasured; and an answer for text-sized outputs.

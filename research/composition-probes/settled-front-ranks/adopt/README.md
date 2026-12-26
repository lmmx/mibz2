# `bench-settled-front-ranks-adopt-i9`: may `settled-ranks` be a default?

Frozen before any i9 run (24 December 2026; the rule was tightened the same day after reviews 6497429956 and 6498431998, and the cells at 2 and 3 threads were redone for #4028. After review 6500868979 the source was changed to decline short last blocks. On 25 December the rounds of `text` were raised (below). All of this was still before any i9 data). It decides a production default under PERFORMANCE-POLICY section 2, on the contract
that release scaling uses. It replaces the exploratory `bench-settled-front-ranks-i9` of #3994, which never ran.

**Question.** `front-ranks` (#3940) lets the MTF front write Open's first pass itself, on `decode_parallel`'s fresh output only.
`settled-ranks` runs the same front on the routes that decode into recycled buffers. Is the public streaming reader faster for it on
the i9-10900K at few threads, at a cost elsewhere that the policy accepts?

## The change

- `decode_owned` (the streaming reader's workers, the in-memory pool, and #3923's pool) and `decode_block_compact` (`decode`,
  `BzReader::new`) queue a block's ranks in a buffer of the worker's own, build its table from them and take the output buffer only
  then. No dispatch, worker count, window, buffering or error path changes. Anything the front or the constructor declines is decoded
  by the shipped path from its untouched symbols. The front's `unsafe` is #3940's; the one check added to it (below) is `unsafe` only for its CPU features and reads slices with their bounds checked.
- Where the settling walk gives up part way, the shipped route starts again from its run records. Here the table is built again from
  the same queues.
- A stream's last block is mostly short, and its bound does not say so: `runs` and `text` each end in one that the front read whole and the
  kernel then refused. Now, where a block's literals pass 8% of its bound, one word of the bitmaps in eight says whether the block may be short. If so its rows
  are counted from the bitmaps, and one past the front's own limit of 16% literals is declined before its runs are read. `decode_parallel` does not ask for this check.
- The open kernel's row cap is known only near a block's end, so a late refusal costs the front's whole pass. So does a block
  the constructor then declines. After two in a row a worker asks for one block in 14. Refusals the block's header already decides are free, and are not counted.

**Unlike the prototype in #3994,** the queues are not in the output buffer: a refused block has taken no buffer, and symbols go
back to the scanner when the walk starts, as shipped. The price is about 1 MB a worker.

## VM evidence (4 vCPU, other tenants; whole process, paired, 95% t interval; not acceptance evidence)

| cell | wall |
|---|--:|
| x1, 1 thread (`BzReader::new`) | 0.949 [0.911, 0.990] |
| x1, 2 threads, Open workers | 0.955 [0.916, 0.996] |
| x1, 4 threads | 0.971 [0.942, 1.001] |
| held-out c07 (372 distinct blocks), 2 threads, Open workers | 0.943 [0.902, 0.985] |
| x1 recompressed at `-1`, 1 and 4 threads | 0.812 [0.757, 0.870], 0.864 [0.836, 0.893] |
| the same at `-2` | 0.816 [0.759, 0.878], 0.877 [0.825, 0.932] |
| `text`, 1 thread | 0.963 [0.921, 1.008] |
| `runs`, 1 and 4 threads | **1.042** [1.017, 1.069], **1.029** [1.007, 1.051] |

- **These times predate the last source change,** which stopped the pause skipping blocks it could take: x1 at 1 thread went from 0.950 to 0.927 of
  the base's instructions. A later sitting (15 rounds) at that source read x1 at 0.966 [0.932, 1.001] (1 thread), 0.939 [0.870, 1.014] (2 threads,
  Open workers) and 0.987 [0.944, 1.031] (4 threads). None of these resolves a gain.
- **The reader itself at 2 and 3 threads,** with #4028's `src/` change in both builds (29 rounds): x1 0.943 [0.910, 0.976] at 2 threads and
  0.962 [0.938, 0.987] at 3, and c07 0.943 [0.891, 0.997] at 2.
- **With the short-block check, the source this run measures:** `runs` 1.017 [0.970, 1.066], 0.974 [0.908, 1.044] and 0.983 [0.926, 1.045] at 1, 2 and 4 threads (60 rounds; the
  base against itself read 1.013 [0.975, 1.053]). Review 6500868979 had read 1.054, 1.036 and 1.035 without it. x1 0.929 [0.879, 0.983], 0.928 [0.887, 0.971] and 0.957 [0.932, 0.982] at
  1, 2 and 4 (29 rounds); `text` 1.027 [0.974, 1.083] at 1, unresolved. Instructions at 1 thread: x1 0.928, c07 0.913, `b1` 0.847, `text` 1.001, `runs` 1.005.
- Instructions, before those changes: one window of x1 0.934, `text` 1.006, `runs` 1.118. `runs` paid 5.2 million instructions, once.
  It and `text` each had one block the front reads whole and the kernel then refuses, the stream's short last one (508,269 and 441,643 rows).
  `max_len` does not say that a block is short.
- An earlier 12 to 16 round sitting read x1 at 0.962 [0.908, 1.019] (1 thread) and c07 at 1.000 [0.929, 1.077] (1 thread) and 1.010 [0.934, 1.091]
  (2 threads, Open workers). This machine cannot resolve 5% reliably.
- The rehearsal of this runner (2 rounds) read peak RSS at 1.11 to 1.17 of the base's on x1 from 8 threads, 1.02 to 1.08 below.

## The run

**Arms.** One source, this commit's default build, without and with `settled-ranks`, each also with branches aligned to 32 bytes. One
decode a process, reading a file, so the reuse of output pages between calls (#4004) does not arise.

**Cells.** 48 (`score.py grid`), 10 paired rounds, about 85 minutes. `text` has 200 rounds at 2 threads and 60 at 4 and 10 (below).
- **The contract:** Wikidata x1 through the harness's `mibz2` arm at 1, 2, 3, 4, 6, 8, 10, 12, 16 and 20 threads, placed as
  `bench-release-scaling` places it (one CPU a core, one other CPU held busy up to 10 threads). That arm is `BzReader::new` at one
  thread and `BzReader::parallel` above.
  At 2 and 3 threads that is the Open decoder from #4028 on, so this change now reaches the reader there. The base has #4028 too: none of its gain is counted here.
  Both arms have #4025's scanner, which reads the compressed input where it arrived.
  Both arms have 0.5.37's worker counts: 6 workers and a 24-block window at 10 threads (#4052), and 7 and 28 at 12, where the run is unpinned (#4046).
- **Checks:** x4 and 3,532 distinct blocks, pinned (1, 2, 4, 10) and unrestricted (4, 10); x1 in 100 and 200 kB blocks; `text`;
  `runs`, `pattern`, `records`, `random`; and x1, `text` and `runs` in the aligned layout.

**Rule** (`score.py`; paired geometric mean of wall, 95% t interval):

| verdict | when |
|---|---|
| OWNER OR REPAIR | a Wikidata loss, in either layout (below); `text` outside `bench/primary_tradeoff.py`'s envelope; a secondary corpus wholly above 1 with its point over 1.05 |
| NO GAIN | none of that, and no contract cell is faster |
| WEIGH MEMORY | a contract cell is faster, but peak RSS is over 1.10 somewhere without the gain of 5% or more that policy section 2 rule 4 asks for, or grows by more than 64 MiB. The author weighs the growth against the gain and records the reasoning, as that rule says |
| ACCEPT | a contract cell is faster, and none of the above |
| VOID | an error, a missing round, or outputs that differ |

**Only the shipped reader's gains can excuse a cost.** For `text` and for memory, the gain must be the public reader's on x1, x4 or the distinct blocks.
Small blocks are measured, and their losses count, but their gains excuse nothing.

**Why `text` has more rounds.** Changed on 25 December 2026, before any i9 data on this change, after #4025's i9 run (`bench-scanner-input-window-i9` at f6ae4608).
There the unchanged reader's `text` decodes at 2 threads fell into two groups, 11 of 16 at 16.3 to 17.2 ms and 5 at 19.7 to 21.0 ms, and at 4 and 10 threads
they varied by several per cent. The envelope reads the worst `text` point even where that cell is unresolved, so chance could decide the verdict.
The whole rule, simulated 300 to 400 times on that run's own times of the unchanged reader, with the gains predicted below (secondary corpora were given 1.2% noise):

| true `text` loss, every cell | OWNER OR REPAIR, 10 rounds everywhere | with the added rounds |
|---|--:|--:|
| none | not run | 7% |
| 0.5% | 64% | 26% |
| 1% | not run | 59% |
| 2% | not run | 100% |

The rule itself is unchanged.

**A gain** on a cell holds for all the Wikidata cells at once (Bonferroni).

**A Wikidata loss** is either of two things:
- a cell slower by that same corrected interval;
- a pool of cells wholly above 1 by its plain 95% interval, each round one sample. The pools are x1 at 1 to 6 threads, x1 at 8 to 20, x4 with the
  distinct blocks at 1, 2 and 4 threads, and the same two at 10.

A cell above 1 by its own interval alone is printed. In simulation at 2% noise a run, with everything else as predicted below:

| a true loss of | on x1 from 8 threads, caught | on x4 and distinct at 10 threads, caught |
|---|--:|--:|
| 2% | 99% | 97% |
| 1% | 62% | 57% |

With no loss anywhere, a change with the predicted gains is still flagged for a Wikidata loss 5% of the time, and one that does nothing 11%. That is the price of the pools.

**Predictions.** Contract: 1 thread 0.96 (0.94 to 0.985); 2 and 3 threads 0.96 (0.94 to 0.985); 4 threads 0.96 (0.94 to 0.98); 6 threads 0.98; 8 and more 1.00 (0.985 to 1.01),
because the serial scanner is the longest station there. `b1`, `b2` 0.80 to 0.92. `text` and `runs` 1.00 to 1.01.
Peak RSS up to 1.17 from 8 threads, about 1 MB a worker, so the likeliest good outcome is WEIGH MEMORY and not ACCEPT.

**What this does not claim.** Nothing from 8 threads up while the reader has its serial scanner. #3923's pool has none, so there the same saving could reach
every thread count; that is the composition's question, to be measured with both on, never by multiplying the two results.
A first look on the VM (x1, `examples/stream_pool.rs` of #3923 at 51ec555a merged with this source, 14 rounds, same output CRC), ratios of wall:

| threads | this change, in the pool | pool alone / reader | both / reader |
|--:|--:|--:|--:|
| 2 | 1.001 [0.928, 1.080] | 0.552 [0.517, 0.589] | 0.552 [0.521, 0.585] |
| 3 | 0.976 [0.926, 1.029] | 0.532 [0.504, 0.562] | 0.519 [0.498, 0.542] |
| 4 | 0.956 [0.915, 0.998] | 0.894 [0.859, 0.929] | 0.854 [0.826, 0.883] |

At 2 and 3 threads most of the pool's figure is the Open kernel, which #4028 also brings.

**After.** ACCEPT: once #3940 has merged, `settled-ranks` joins the defaults. WEIGH MEMORY: the same if the recorded weighing favours it. OWNER OR REPAIR: diagnose the named cell; no re-run to chase a
pass. NO GAIN: record it and leave the feature off.

## Result (26 December 2026)

**ACCEPT**, at `0a90f489`. The readback, with the predictions it missed, is `frontier/deltas/2026-12-26-settled-front-ranks-adopt-readback.md`.
One check in the source changed after it, for a loss on CI's smaller `runs` file; the readback says what and why.
`settled-ranks` is a default from #4027 on, so at a later commit `run.sh` would build the same decoder twice: the run is defined by its pin.

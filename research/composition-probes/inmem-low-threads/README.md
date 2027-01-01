# The in-memory pool with the joined front end on three and four cores only

`BzReader::parallel_in_memory` at two and three unpinned threads runs as many workers beside the calling
thread. Candidate 8efc8efe reads blocks there with `joined::Front`, the front end `decode_parallel`
already has. At any other thread count the pool is unchanged.

It is a new candidate after the LOSS of c72a380f (`bench-inmem-lent-delivery-i9`, #4255), which stays
frozen. That run found Wikidata 14% faster at two threads and level at ten, `pattern` 4.3 to 4.8% slower at
two, and `records` 3.1 MiB larger.

## Why `pattern` lost, and what differs here

`pattern` is 314 bytes compressed. Under callgrind both builds execute the same work on it (64.5 million
instructions for the shipped pool, 64.2 for c72a380f), with the same large allocations, and it never
reaches the joined front end. What differed was start-up: c72a380f starts its workers first and makes them
wait for each other at the end of the scan for block magics. With inputs under 1 MiB scanned by the calling
thread instead, `pattern` went from 1.020 [1.007, 1.034] of the shipped time to 0.957 [0.943, 0.970] on the
VM. Above that limit `random` and `records` still lost 1 to 4%. A limit of 4 MiB brought them level.

So this candidate takes the front end from c72a380f and leaves its thread arrangement behind:

- the shipped pool starts, scans, delivers and stops as before, with no scan barrier and no shared scratch shelf;
- a worker builds the front end's tables at the first block that is for it, as building them at the start
  cost the small files 2 to 4%;
- on three and four cores the calling thread scans inputs under 4 MiB alone;
- where the rank route declines a block, the block is intact and the shipped inverse takes it.

No `unsafe` is added (`par_fused.rs` forbids it).

## Checks

- The library suite: 412 passed, none failed, 7 ignored.
- Two new tests compare the joined reader with the shipped one block by block, over sound and damaged blocks of
  five kinds, and with false block magics inside the data. They assert that all three outcomes occur: read and
  inverted, read and declined, and not read.
- `vm/damaged.rs`: 3,122 damaged files, each with the streaming reader's bytes and error.

## VM timings

4 vCPUs, one process a sample, the arms' order shuffled in each round, default layout
(`vm/pair.py`, `vm/vm.jsonl`). The intervals use 2.4 standard errors. Candidate over b5154189, lent:

| file | 2 threads | 3 threads | peak RSS at 2, MiB |
|---|---|---|---|
| wikidata | 0.847 [0.835, 0.859] | 0.847 [0.840, 0.854] | 28.3 to 29.1 |
| wikidata-x4 | 0.851 [0.840, 0.862] | 0.844 [0.830, 0.858] | the load of the input hides it |
| json-x16 | 0.985 [0.979, 0.991] | 0.992 [0.976, 1.008] | 25.2 to 28.0 |
| pattern | 0.973 [0.962, 0.984] | 0.987 [0.969, 1.006] | 23.7 to 23.4 |
| random | 0.975 [0.968, 0.983] | 0.985 [0.977, 0.993] | 23.5 to 23.5 |
| records | 1.000 [0.994, 1.007] | 1.006 [0.996, 1.017] | 27.8 to 28.0 |
| text | 0.960 [0.952, 0.968] | 0.976 [0.962, 0.990] | 33.8 to 34.5 |
| runs | 0.915 [0.897, 0.934] | 0.877 [0.860, 0.894] | 14.9 to 14.9 |
| onebyte | 0.946 [0.914, 0.980] | 0.962 [0.940, 0.984] | 15.3 to 15.3 |
| pattern-gen | 0.996 [0.990, 1.003] | 0.982 [0.973, 0.991] | 27.2 to 27.2 |

## Forecast, frozen before any i9 sample

Wikidata, lent: **0.85 to 0.88 of the baseline's time at two threads and 0.85 to 0.90 at three**. At two threads
the i9 has timed this front end already (0.858, x4 0.849), with all three cores busy in both builds, so the
saving reaches the wall. Three threads have not been timed there; four busy cores are expected to
behave as three. `pattern` is expected at 0.95 to 1.02. The VM did not show c72a380f's full loss on it
(1.020 against 1.043), so this is the riskiest guard. Ten threads should be level, as nothing there changes.

## The gates

`i9/score.py`'s docstring is the rule. PASS needs Wikidata faster beyond noise at two and at three threads. Any
Wikidata cell slower beyond noise, any other file more than 3% slower beyond noise, or memory out of bounds is a
LOSS. c72a380f's own two-thread `pattern` cells would fail it.

**Scope of a PASS:** the in-memory reader at two and three unpinned threads. Three and four threads pinned one a
core give the same pool sizes and take the same path, and are not timed.

One attempt, behind the runs already queued.

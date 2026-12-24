# Can the front that writes Open's first pass help the routes `decode_parallel`'s fresh output leaves out?

Investigation `decoder-composition--settled-front-ranks`. Exploratory: nothing here changes a default.
It reuses, without modifying it, the producer of #3940 at `c92ce3b1`.

## Registration (written before any timing)

**Question.** #3940's front queues Open's retained ranks and lists its strips itself, on `decode_parallel`'s fresh
direct route only. These other routes still write run records and read them back in Open's first pass:

| route | entry | after the first pass |
|---|---|---|
| pooled in memory | `BzReader::parallel_in_memory` (`pooled::par_fused`) | retained-rank constructor, settling walk |
| stream decoder | `BzReader::parallel`, `decode_parallel` off the direct route | the same, behind one serial scanner |
| calling thread | `decode`, `BzReader::new` | retained-rank constructor, plain walk, RLE1 and CRC apart |

What whole-call wall time does removing the records and the first pass save on each?

**Not reused:** #3940's 0.92 to 0.96. Part of it (about 2%) is the retained-rank constructor, which these routes already have.

**Arms.** One binary, a run-time switch, alternating order, so code placement is common to both. A third arm adds a
fixed delay to each run-route block, which measures how much of a change in worker time reaches the wall.

**Rule.** A route is material if its paired wall ratio is wholly below 0.98 on both Wikidata x1 and a held-out
distinct chunk. A route that is not material stops here. A route where the delay's wall slope is under a quarter of
ideal is recorded as scanner-bound, whatever its CPU saving. Any difference in bytes or in an error voids the arm.

**Predictions.** Pooled 0.965 to 0.985. Stream: like pooled at 1 or 2 workers, 0.99 to 1.00 once the scanner binds.
Calling thread 0.965 to 0.985.

## Result on the VM (24 December)

Raw rows: `results/vm.txt`. Prototype: `settled-ranks.patch` on #3940's `c92ce3b1`, off by default, no new `unsafe`.

**What runs there today.** All three routes write run records and read them back in the first pass. All three then use the
retained-rank constructor, so only the records and the pass are left to delete.

| route | x1 | held-out c07 | c07, aligned build |
|---|--:|--:|--:|
| pooled, 4 threads | 0.925 [0.894, 0.957] | 0.918 [0.885, 0.952] | 0.905 [0.881, 0.928] |
| streaming default, 4 threads | 0.926 [0.886, 0.968] | not run | 0.937 [0.902, 0.973] |
| `decode`, one thread | 0.946 [0.884, 1.012] | 0.906 [0.849, 0.967] | 0.929 [0.921, 0.936] |

**By the rule:** the pooled route is material. The streaming route passes on the VM only because the VM's scanner is not its
longest station. `decode` misses on x1, whose interval includes 1, and passes on c07. All gains beat the predictions.

**It is the deleted work.** One window's instructions fall to 0.918 on the pool and 0.925 on one thread.

**Streaming does not carry over to the i9's default.** There the scanner takes about 133 ms of a 154 ms wall and each of six workers
about 118 ms (`results/i9-stations.txt`), and five to ten workers finish within 10 ms of one another. The VM shows the same thing
when its scanner is slowed until it binds: the gain goes from 0.914 to 1.000 [0.986, 1.014], and a delay added to every
block stops reaching the wall, while CPU still falls by 3 to 6%. So expect nothing at six or more workers, and a gain at four or fewer.

**Costs.** `text` executes 2.1% more instructions on one thread (wall 1.031 [1.007, 1.055]): the front reads one whole block
that the open kernel's row cap then refuses. #3940's front has the same case. Peak memory is unchanged. 400 damaged files give
the same bytes and the same error on four routes.

**Tests.** The library's 330 tests and all integration suites pass with the arm on from the start (`SETTLED_ON=1 cargo test --release
--features settled-ranks`). `kernel_routes` was compiled out, since it needs `kernel-hits`.

**Refusals.** The front fills the output buffer before the block is accepted, so the symbols are kept until the block is done and any
refusal decodes it again by the shipped path. On the streaming route a worker therefore returns its symbol buffer later.

**Next.** `i9/README.md`: whether the pooled gain survives on the i9. #3940's own gain went from about 0.92 on a VM to 0.96 there.
Adoption would also need #3940 merged first, the `text` refusal made cheaper, and the production lane.

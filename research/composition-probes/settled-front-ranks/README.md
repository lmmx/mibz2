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

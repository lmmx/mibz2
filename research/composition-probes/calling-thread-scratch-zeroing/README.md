# What the one-thread decoder pays to zero its scratch again after every small block

Investigation `decoder-composition--calling-thread-scratch-zeroing`, 24 December 2026, from master `01bde85c`.
Exploratory: nothing here changes `src/` or a default.

## Why this and not Pass 1

The question brought here was Pass 1 on the routes #3940 leaves out. Two investigations had just answered it: #3994 (held;
pooled, streaming and one-thread routes, with an i9 run to come) and #3989 (STOP, STOP at its own 0.97 bar). This one does
not repeat them. It takes a separate piece of repeated work that #3989 noticed on the one-thread route and did not price.

`decode_block_compact` inverts each block into `Scratch::ll`. The kernels end by cutting that buffer to the block's rows, and
start by growing it to `n + 16` with zeros. After a small block, the next large one zeroes about 900 KB which it then
overwrites. The pool and the stream decoder already avoid this (`POOLED_FROM`: small blocks never shorten a large buffer).

## Rule (written before any timing)

**Change.** Blocks under 64 KiB of rows (or of symbols, on the column route) use a second scratch buffer. Safe Rust.

**Arms.** One binary, a run-time switch, alternating order, one pinned CPU. Routes: `decode` (fresh output) and
`BzReader::new` read through 256 KiB buffers (recycled output).

**Inputs.** Wikidata x1, and `c03` and `c04`: the first 12 MiB of those chunks of `bench-data:prefix/wikidata-20261214`, cut to whole
blocks by `examples/windows`. Neither was used by #3940, #3989 or #3994.

- **Material** if the paired wall ratio's upper 95% bound is below 0.98 on x1 and below 1 on both held-out chunks, on the reader.
  Then: a separate change to `src/` for ordinary review and acceptance.
- **STOP** otherwise. One repeat is allowed only if an interval is wider than 4%, and it is then judged alone.
- **Guards:** same bytes everywhere; `text`, `runs`, `pattern`, `random` not wholly above 1; peak RSS up by at most 128 KiB.

**Predictions.** Bytes zeroed: about 180 MB of 210 MB on x1, 20 to 40 MB on each held-out chunk. At 10 to 20 GB/s that is 9 to
18 ms: 0.95 to 0.98 on x1 and 0.99 to 1.00 on the held-out chunks.

## Result: STOP

`results/vm.txt`; the change is `keep.patch`. The bytes were predicted well and their price was not.

| input | zeroed again, before / after | reader, on / off |
|---|--:|--:|
| x1 | 170 / 0.9 MB | 0.9872 [0.9860, 0.9885] |
| `c03` | 20 / 0.9 MB | 1.0024 [0.9977, 1.0071] |
| `c04` | 37 / 0.9 MB | 0.9957 [0.9947, 0.9966] |

It is a real gain of 1.3% on x1 and below 0.5% elsewhere, so it misses the rule. `decode` on x1 is 0.9891 [0.9852, 0.9929]. No guard moved.
The buffer is warm when it is zeroed: 170 MB cost 3.8 ms, about 45 GB/s, where 10 to 20 was assumed.

**What this corrects in #3989.** Its sequential reader gained twice as much on x1 as on held-out data, and the record named this zeroing as
much of the difference, from Callgrind counts (181 of 210 MB). Callgrind counts an instruction for each byte of `rep stosb`. In wall time the
zeroing is about 1 of those 4 points.

## Addendum: why #3994 and #3989 disagree on the pooled reader (written before any timing)

The same front on the same route gave 0.918 to 0.925 in #3994 and 0.955 to 0.959 in #3989 (default builds, 4 threads). An i9 run is
about to be registered on the first figure. Three things differ, and nobody has separated them:

| | #3994 | #3989 |
|---|---|---|
| timed consumer | never reads the output | reads every byte |
| base | the same binary, switched off | another binary |
| where the queues go | the block's output buffer | a worker's buffer, swapped with the output's |

**Cells.** Both patches unmodified in their decoder code, except that #3989's gets a run-time switch at its one gate. One driver for both.
Wiring {#3994, #3989} x consumer {none, reads} x {x1, `c03`, `c04`}, pooled reader, 4 threads on 4 CPUs, 24 rounds, order alternating.
`c03` and `c04` are new to both. This is a replication: it adopts nothing and changes neither verdict.

**Reading.** If a factor explains the gap, switching it alone moves the ratio by at least 0.02 on two of three inputs. If none does, the
rest is the separate-binary base or the host, and #3994's own registration should quote the range and not its best figure.

**Predictions.** The consumer explains under 0.01 (it adds a few percent of work to both arms). The wiring explains under 0.01. So most of the
gap is the separate binaries.

**A fourth difference, found while building the driver and before any timing.** #3989's `owned_call` runs its `lent` route under
`with_machine(Machine::of(4, 2, 20 MiB))`. `pool_workers` gives that machine (four cores, both siblings, unpinned, four threads) no pool,
so `parallel_in_memory` is the streaming decoder there: `pool which` counts seven threads, `mibz2-scan` and `mibz2-read` among them. This
follows from the simulated machine, not from the host. #3989's candidate A was therefore timed on the streaming route and not on
the pool it names. Three cells are added: #3989's wiring through that same dispatch, consumer reading. **Prediction:** the route explains
most of the gap: about 0.955 there, and 0.92 to 0.93 for the same wiring on the real pool.

**One extension, fixed after the first look and before it ran.** The first 24 rounds (`results/pool-replication.txt`) give intervals 4 to 6% to a
side, too wide to separate anything. Eight more passes over all 15 cells, 24 rounds a cell a pass, cells interleaved. A cell's figure is the
geometric mean of its eight passes and the interval is over passes. These passes alone are read, by the 0.02 rule above.

## Replication result: the route explains most of the gap

`results/pool-replication-ext-read.txt`, by `read_ext.py`; eight passes, 4 threads, x1, `c03` and `c04` together:

| wiring | route run | consumer | front on / off |
|---|---|---|--:|
| #3994 | pool | none | 0.912 [0.903, 0.921] |
| #3994 | pool | reads | **0.917 [0.907, 0.928]** |
| #3989 | pool | none | 0.924 [0.911, 0.937] |
| #3989 | pool | reads | 0.933 [0.920, 0.947] |
| #3989 | streaming, as it was timed | reads | 0.947 [0.937, 0.957] |

By the 0.02 rule, only the route counts: 0.025 on x1, 0.021 on `c03`, nothing on `c04`. The consumer moves one input of three by that
much, and so does the wiring. The evidence for the route's size is weaker than for its existence: over the three inputs its effect is 1.015
[0.995, 1.035], which includes no change. That the wrong route ran is certain, from the dispatch and the threads.

- **#3994's pooled figure stands**, on two held-out chunks it had not used and with a consumer that reads every byte.
- **#3989's candidate A never timed the pool.** Its verdict describes the streaming route. Its own wiring on the real pool is 0.933, with every
  per-input upper bound but one below 0.97 (`c04`, 0.977), in one build. That is not its frozen test, so it is not a pass.
- #3989's candidate B (`BzReader::new`) does not use this dispatch and is unaffected.
- The predictions: the route, right in direction, smaller than expected (0.947 and 0.933 against 0.955 and 0.92 to 0.93). The separate-binary
  base was not tested, and what is left of the gap may be that or the host.

**For the i9 run.** None of this says how much survives at ten threads. `settled_ab` times a consumer that never touches the output. That costs little
here and is untested there, so a cell that reads the output would be worth adding.

`pool.rs` is the driver. The two patches are #3994's `settled-ranks.patch` on `c92ce3b1`, and #3989's `candidate.patch` on its merge with
`db20935f`, with `settles_ranks` also reading a static switch.

**Later the same day.** #3989's author confirmed the route in the source and corrected that record and its ledger row on its branch.

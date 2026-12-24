# Old STOPs whose price has changed, and the first pass on the recycled-buffer readers

Investigation `decoder-composition--recycled-front-ranks`, 24 December 2026.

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

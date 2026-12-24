# Protocol: who releases the direct route's scratch, and when

Frozen before any timing. Investigation `decoder-composition--epoch-edge-scratch-ownership`, mechanism
`direct-route-worker-owned-scratch-release`. Source: v0.5.35, `de62367f42d7912b58bc93cbffe32e556aa2a11a`,
staged by `stage.py`; the checkout's `src/` is not edited.

## Mechanism

`attempt_budget` makes one `Decoder` a worker and up to a window of `Buffer`s. Workers fill them, join,
and the caller then frees all of them, alone, before it returns. That release is a fixed cost a call,
serial, on the critical path, and no ledger so far has timed it:

- `direct-route-wall-ledger` found workers 99.4% busy *inside* the epoch and timed the scan before it.
- `bench-output-reuse-i9` found kept scratch worth 0.956 / 0.968 of later calls, and 0.981 / 0.972 of
  *first* calls, where nothing was yet kept. Only the release is absent from such a first call.
- `bench-stage-counters-i9` has the caller's `other_overhead` at 8.6 ms or more, the other workers' at about 1.9 each.

Nothing in the format orders the release after the last block. It is there because the caller owns the
scratch. A worker that finds no more work can free its own while others still finish.

## Arms (one binary, selected at run time)

- `base`: the shipped sequence, with time stamps at the call's edges.
- `leak`: scratch and buffers forgotten. An oracle for a free release; not shippable.
- `own`: a worker with no work left drops its `Decoder` itself; once every block is planned, a finished
  buffer is dropped by its worker instead of going back to the free list, and the first worker to run out
  of work takes the free list with it.

## Measurement

Fresh process a sample, one call timed in it, 100 ms spin first, 4 workers (this VM's 4 vCPUs). Wall of the
call including every release inside it, and CPU. The caller's drop of the output is timed apart.
Order rotated and reversed by round. Output length and hash equal to one-thread `decode` for every sample.
Corpora: Wikidata x4, x1, 1,200 distinct blocks. Builds: default, then 32-byte branch-aligned.
Statistic: geometric mean of within-round ratios, t interval on logs.

## Rules

1. **Ceiling.** If `leak`/`base` has an upper 95% bound at or above 0.99 on x4 *and* at or above 0.98 on x1
   (default build), STOP: the release does not matter here.
2. **Candidate.** `own`/`base` advances to an i9 registration if its upper bound is below 1 on x1 in both
   builds, its point is at most 1.005 on x4 and distinct in both, and peak RSS is at most 1.01.
3. The stamps must show the mechanism: `own`'s span from join to return falls by at least half against
   `base`. A gain without that is unexplained, not confirmed.

Budget: at most 24 rounds a cell and one further changed mechanism. No i9 time from this protocol.

## Predictions

Release after the join, `base`: 4-10 ms at 4 workers on every corpus. `leak`: 0.98 on x4 and distinct, 0.93 on x1.
`own`: half to all of that. RSS unchanged.

# Amendment 1 (after the release arms stopped at rule 1; before any timing below)

`bench-stage-counters-i9` (v0.5.33) charges the direct route about 490 M more cycles than the stream route
in MTF, Pass 1, induction, wiring and chase together, the same kernels on the same blocks. `live.py`
rules out one cause, retained programs overflowing the L3. This asks about another.

**Question.** Does writing fresh output slow the *plan* half of a block (Huffman to chase), which never
touches the destination? If so, part of the fresh-output cost is charged to stages that look innocent.

**Arms**, one process each, 4 workers and 1 worker, Wikidata x4: `fresh` (a new demand-zero destination)
and `kept` (the destination already written by an identical call). The timed call is the second in both,
through the same `try_decode_into`; the first call's destination is dropped in `fresh`. Statistic:
summed plan time and summed emit time over blocks, paired by round, 12 rounds, order alternated.

**Rule.** INDIRECT if `fresh`/`kept` plan time at 4 workers has a lower 95% bound above 1.01; NONE if its
upper bound is below 1.01; otherwise UNRESOLVED. Prediction: UNRESOLVED or NONE on this VM, whose L2 is
2 MiB against the i9's 256 KiB. It is a cause for this machine only; the i9 needs its own counters.

# Direct contiguous route: outputs past the 1 GiB first reservation

Owner direction, 17 December 2026 (claim `contiguous-large-output`). From 0.5.31 the direct
route (`placed::contiguous::budget::attempt_budget`) clamped its estimate to `MAX_OUTPUT`
(1 GiB), so `capacity > limit` never refused: an output past 1 GiB filled the reservation,
was refused at the first block that did not fit, and `decode_parallel` decoded the whole
input again on the stream route.

## Change

- `budget()` returns the unclamped estimate (still at most 24x the input).
- `attempt_budget` reserves the whole estimate first, lazily zeroed (`demand_zero::try_zeroed`,
  `alloc_zeroed`): untouched pages cost neither time nor resident memory. Only where that
  allocation fails does it reserve the estimate clamped to `MAX_OUTPUT`, exactly the former
  reservation.
- Wherever the next block does not fit (a clamped reservation, or a run-heavy block expanding
  past its share of the estimate), the joined epoch carries every plan and buffer; the
  destination grows by `try_reserve_exact` (safe code, no new `unsafe`) to at least that
  block's end and the next epoch continues. No block is decoded twice; no prefix is discarded.
- `attempt_within(.., reserve, limit)` exposes an injected first reservation and a hard
  limit for tests: a limit refuses only an output that does not fit, wherever the estimate
  lies (the estimate is an upper bound only for ordinary blocks).

Every input accepted before is still accepted: its output fit `min(estimate, 1 GiB)`, and the
new first reservation is the estimate, or that same clamped reservation when the estimate
cannot be reserved.

## VM measurement (exploratory, 4 vCPU, not production evidence)

`examples/large_output.rs`, Wikidata (`bench/wikidata.json`, sha256 `82f65ace...`) repeated,
4 threads, 5 rounds, arms rotated per round, every output checked against the first:

| input | output bytes | refuse (before) | grow (fallback) | estimate (now) | stream |
|---|---:|---:|---:|---:|---:|
| x4 | 838,800,784 | 442.6 ms | 432.7 ms | 438.1 ms | 526.6 ms |
| x8 | 1,677,601,568 | 1597.4 ms (fell back) | 1066.8 ms | 786.0 ms | 1058.5 ms |

Medians. At x8 the attempt now takes 0.49 of the former route's time and beats the stream
route; at x4 (under 1 GiB) the three direct arms are the same code path. The growth fallback
pays a single-threaded zero fill of the extension, which is why it is the fallback, not the
route. Raw rows: `vm/`.

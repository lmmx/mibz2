# Worker-resident decode: the VM stage

*Claim `worker-resident-decode` (owner amendment, 18 December 2026). The prototype is the
branch `prototype/worker-resident-decode` (feature `worker-resident`, default off; not
merged; the harness here builds only against that branch, whose `src/` has the feature). This
directory is the record: [DESIGN.md](DESIGN.md) with its projection, frozen at
`40f09a05` before any code; every iteration's numbers; exactness; the i9 recipe.*

**Result.** Through the real parallel path (`StreamDecoder`'s scanner and window, the workers
draining it in file order into a caller's per-block consumer, each block decoded into its
worker's reused arena), resident decode takes **0.57-0.86 of the wall time of
`decode_parallel` followed by the same consumer** on Wikidata ×4 at 4 workers on the VM
(iteration 4, the measured version: hash 0.59/0.60, newline index 0.58/0.57, no consumer
0.82/0.71, JSON tokeniser 0.86/0.68, default/aligned). Page faults per call fall from about
214,000 to about 7,000-9,000, and instructions per output byte from 20.75 to 19.73. The gain is
the absent destination: the lent control (blocks consumed on the calling thread, no
destination) is within noise of resident at 4 workers, and four arenas or the shared pool's
buffers do as well as two, better with the tokeniser (whose serial in-order consumption makes
two arenas a worker throttle the decode). At 1 worker resident is near parity and noisy; under
the claim's VM rule **`none` and `tok` are killed early** (cells at 1 worker beyond the floor;
see "Verdicts"), and `hash` and `nl` go to the i9, which decides them at 10 workers.

**i9 read-back (10 workers; [i9/READBACK.md](i9/READBACK.md)).** Frozen verdict **KEEP** for
the hash (0.582 / 0.576 of decode-then-consume, default / aligned) and the newline index
(0.636 / 0.644); `none` and `tok` were failed at the VM stage. All 25 deliverables are exact.
Resident decode is no faster than the shipped lent API: `res:2`/`lent` is 1.014–1.022 for both
deciding consumers in both builds ([resident-vs-lent](../resident-vs-lent/README.md)). The gain
is the absent destination. The arena costs 0.6–2%, in-worker consumption adds nothing for hash
and nl, and fill-free construction is unpriced. Owner direction: no production qualification;
a post-mortem and attribution follow under `worker-resident-decode-followup`.

## The prototype (branch `prototype/worker-resident-decode`)

- [`src/parallel/resident.rs`](https://github.com/lmmx/mibz2/blob/prototype/worker-resident-decode/src/parallel/resident.rs),
  behind `worker-resident`; a few cfg-gated fields in `src/parallel.rs`. No `unsafe`.
- API: `mibz2::parallel::resident::{decode, decode_with, decode_to_vec, Consumer, Stats}`.
  `decode(data, threads, consumer)` returns the consumer and the drain's counts; `decode_with`
  takes `W` (arenas a worker; 0 = the shared pool's buffers); `decode_to_vec` is the
  ordered-output mode.
- Mechanism: [DESIGN.md](DESIGN.md). Unit tests in the module: exact and in order at 1-4
  workers and W = 0, 1, 2, 4 on two streams; errors equal to `decode_parallel`'s on 29
  truncated, bit-flipped and trailing-garbage inputs; the consumer stops before a corrupted
  block.

## Iterations (every one recorded, kept or not)

| # | change | VM result (Wikidata ×4, 4 workers, `res:2`/`base`) | kept? |
|---|---|---|---|
| 1 (`0ea79eac`) | resident drain + per-worker arenas, `OpenCells` workers at every count | 0.55-0.76; at 1 worker 0.52-0.71 on Wikidata but 1.20-1.49 on text ×4 (3 cells) | replaced: early-kill cells on text at 1 worker ([results/vm-summary-it1.md](results/vm-summary-it1.md)) |
| 2 (`8b3fb768`) | owner-first hand-off: a drainer leaves a ready block for its idle owner | owner share 0.30 → 0.77 (tokeniser), wall worse (tokeniser 0.64 → 0.77, one round) | discarded as default; opt-in `MIBZ2_RESIDENT_OWNER_FIRST`, an i9 arm |
| 3 (`1832223f`) | workers' kernel as the shipped plan's (`Cells` at 1-3, `OpenCells` at 4-7 or lazy) | 0.61-0.73; text at 1 worker back to parity except one cell (newline 1.20) | replaced: measured with the arena bug below ([results/vm-summary-it3.md](results/vm-summary-it3.md)) |
| 4 (`67a1971f`) | review fixes: a drained arena leaves its owner's out count (before, a worker stopped allocating below `W`: 4-7 arenas at W=2 × 4 workers); the caller never hands off; cancel wakes arena waiters | 0.57-0.86 | **kept**; the measured version |

Iteration 1's text regression at 1 worker was the kernel, not the drain: `StreamDecoder::new`
builds plain `Cells` workers at 1-3 threads, and `OpenCells` is slower on text there
([results/diag-text-t1.txt](results/diag-text-t1.txt), interleaved). Iteration 1's verdict
stands in its record; iteration 3 is a distinct variant measured under the same rule.

## Measurements (iteration 4; [results/vm-summary.md](results/vm-summary.md))

[run_vm.py](run_vm.py): 3 rounds × 2 builds × 2 corpora × 1 and 4 workers × 4 consumers, each
arm a fresh process of 4 calls (call 0 cold), arms rotated by round; statistic the median over
rounds of the median repeat call, ratios paired within a round. Raw:
[results/vm-timing.jsonl](results/vm-timing.jsonl) (iterations 1 and 3:
`results/vm-timing-it1.jsonl`, `results/vm-timing-it3.jsonl`).

| corpus, workers | consumer | `res:2`/`base` default / jcc32 | `lent`/`base` | `res:4`/`base` | `res:0`/`base` | faults `base` / `res:2` |
|---|---|--:|--:|--:|--:|---|
| Wikidata ×4, 4 | none | 0.818 / 0.711 | 0.893 / 0.807 | 0.727 / 0.687 | 0.744 / 0.705 | 215,416 / 7,166 |
| | hash | 0.585 / 0.597 | 0.613 / 0.551 | 0.562 / 0.508 | 0.563 / 0.560 | 214,059 / 8,768 |
| | newline index | 0.580 / 0.565 | 0.633 / 0.585 | 0.608 / 0.559 | 0.648 / 0.550 | 214,495 / 8,954 |
| | tokeniser | 0.855 / 0.680 | 0.574 / 0.673 | 0.614 / 0.598 | 0.585 / 0.593 | 212,660 / 7,796 |
| Wikidata ×4, 1 | none / hash / nl / tok | 0.905 / 0.987 / 0.767 / 0.884 (default); **1.249** / 0.884 / 0.832 / 0.833 (jcc32) | | | | |
| text ×4, 4 | none / hash / nl / tok | 0.903 / 0.799 / 0.839 / 0.645 (default); 0.886 / 0.895 / 0.865 / 0.682 (jcc32) | | | | |
| text ×4, 1 | none / hash / nl / tok | **1.158** / 0.923 / 1.073 / **1.133** (default); 0.814 / 0.777 / 0.827 / 0.998 (jcc32) | | | | |

Owner share at 4 workers on Wikidata: 0.33-0.38 (tokeniser 0.01).

Instructions (Cachegrind, 1 worker, 1 call, Wikidata ×1;
[results/cachegrind/ir-per-byte.txt](results/cachegrind/ir-per-byte.txt)): `base` 20.75 Ir
a byte, `res` 19.73, `lent` 19.74 with no consumer; the hash adds 0.64 in each. (At 1 worker
the shipped plan's kernel is `Cells`, about 20 a byte here; `OpenCells`, at 4-7 workers, is
about 13.)

**Noise at 1 worker.** The cells beyond the floor move between runs of the same mechanism:
the newline index on text at 1 worker (default) was 0.92, 1.20 and 1.07 in iterations 1, 3 and
4; the hash 1.20, 0.80 and 0.92; the no-consumer Wikidata cell (aligned) 0.53, 0.83 and 1.25.
Text ×4 varies by up to ±30% between identical calls on this VM (#3681). At 1 worker resident
is at parity within that noise; at 4 workers it is clearly faster.

## Exactness (R3)

- Every arm (`base`, `lent`, `res` at W = 0, 1, 2, 4) and consumer (none, hash, newline
  index, tokeniser) against sequential references over `mibz2::decode`'s bytes, on Wikidata ×4
  and text ×4 at 1 and 4 workers: 100 of 100; the ordered output (`decode_to_vec`) equals
  libbzip2's SHA-256 on both corpora ([results/exactness.txt](results/exactness.txt)).
- Malformed inputs ([results/malformed.txt](results/malformed.txt)): 121 inputs (truncations,
  40 bit flips a corpus, stored-CRC corruption of every eighth block, trailing garbage) on the
  first Wikidata window's stream and `ab gen` text, resident at W = 0, 1, 2 against
  `decode_parallel`: 363 of 363 the same error kind and block (or the same bytes).
- Memory safety: the prototype adds no `unsafe`. The harness's two `unsafe` sites are a
  `getrusage` call and consume-in-worker-cache's AVX2 newline scan, unchanged.

## The frozen prediction, scored

| predicted (DESIGN.md) | measured (iteration 4) | |
|---|---|---|
| resident `arena` vs fresh kept memory 0.60-0.85 at 1-4 workers | not re-measured here; #3681's 0.58-0.79 | (input) |
| hash and newline 0.65-0.80, tokeniser 0.70-0.85, at 4 workers | hash 0.59-0.60, newline 0.57-0.58, tokeniser 0.68-0.86 | hash and newline better than predicted; tokeniser within |
| faults under 2,000 a repeat call resident | about 7,000-9,000 | **missed**: each call builds a new decoder, so worker scratch and arenas fault every call (a persistent decoder would remove them; #3634) |
| owner drains its own block for at least half the blocks at 4 workers | 0.33-0.38 (tokeniser 0.01) | **missed**: the drainer that finds block `taken` ready drains what follows it too; owner-first raises the share but costs wall on the VM |
| on the i9 at 10 workers: resident/base ≤ 0.85 per consumer; DRAM ≤ 0.5 vs ≥ 1.5 B/B | queued | i9 |

What the projectors could not see, checked: the kernel's fault work (faults 214k → 7.7k a
call); waiting (arena waits and owner share counted per call); emission order (every consumer
checked against a sequential reference); exactness (above).

## Verdicts

- **VM early-kill rule** (the claim's: a VM regression beyond the 8.5% floor at 1 or 4
  workers kills early), applied per consumer as the claim's kill rule is, to the measured
  version (iteration 4): cells beyond the floor are `none` (text ×4, 1 worker, default, 1.158;
  Wikidata ×4, 1 worker, aligned, 1.249) and `tok` (text ×4, 1 worker, default, 1.133).
  **`none` and `tok` fail at the VM stage** and are recorded as failed; `hash` and `nl` pass.
  Earlier iterations' verdicts stand in their own records (iteration 3, with the arena bug,
  failed `nl`; iteration 1, with `OpenCells` at every count, failed `none` and `hash`). Every
  failing cell is at 1 worker and the failing consumer changes from run to run (above): the
  rule is applied as frozen, and its 1-worker cells are recorded as not resolved by this VM.
- `hash` and `nl` pass the VM screen. Rule R6: the i9 recipe `bench-worker-resident-decode-i9`
  ([i9/README.md](i9/README.md)) is queued, pinned to the prototype branch's SHA; it measures
  all four consumers and decides `hash` and `nl` at 10 workers.

## Limits

- The VM cannot show the i9's 7-10 worker L3 regime, so residence (consuming in the decoding
  core's cache) is not valued here; on this VM it is worth nothing over the lent control.
- The resident decoder is built per call; a persistent decoder (worker threads, scratch and
  arenas kept between calls) would remove the remaining ~7,000-9,000 faults a call.
- In-order consumption is serial: with the tokeniser (12.4 Ir a byte) the drain is the
  bottleneck at 4 workers whichever thread runs it.

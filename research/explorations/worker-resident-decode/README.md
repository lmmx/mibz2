# Worker-resident decode: the VM stage

*Claim `worker-resident-decode` (owner amendment, 18 December 2026). The prototype is the
branch `prototype/worker-resident-decode` (feature `worker-resident`, default off; not
merged). This directory is the record: [DESIGN.md](DESIGN.md) with its projection, frozen at
`40f09a05` before any code; every iteration's numbers; exactness; the i9 recipe.*

**Result.** Through the real parallel path (`StreamDecoder`'s scanner and window, the workers
draining it in file order into a caller's per-block consumer, each block decoded into its
worker's reused arena), resident decode takes **0.61-0.73 of the wall time of
`decode_parallel` followed by the same consumer** on Wikidata ×4 at 4 workers on the VM, for
all four consumers in both builds (none 0.70/0.73, hash 0.62/0.62, newline index 0.61/0.65,
JSON tokeniser 0.69/0.63, default/aligned). Page faults per call fall from about 214,000 to
about 7,700, and instructions per output byte from 20.75 to 19.73. The gain is the absent
destination: the lent control (blocks consumed on the calling thread, no destination) is within
noise of resident at 4 workers (`res:2`/`lent` 0.87-1.08), and per-worker arenas add nothing
over the shared pool's buffers on this VM (`res:0` ≈ `res:2`). Under the claim's VM rule one
consumer, the **newline index, is killed early** (one text ×4 cell at 1 worker, default build,
1.20; see "Verdicts"); `none`, `hash` and `tok` pass the VM screen, and the i9 decides them at
10 workers.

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
| 3 (`1832223f`) | workers' kernel as the shipped plan's (`Cells` at 1-3, `OpenCells` at 4-7 or lazy) | 0.61-0.73; text at 1 worker back to parity except one cell | **kept**; the measured version |

Iteration 1's text regression at 1 worker was the kernel, not the drain: `StreamDecoder::new`
builds plain `Cells` workers at 1-3 threads, and `OpenCells` is slower on text there
([results/diag-text-t1.txt](results/diag-text-t1.txt), interleaved). Iteration 1's verdict
stands in its record; iteration 3 is a distinct variant measured under the same rule.

## Measurements (iteration 3; [results/vm-summary.md](results/vm-summary.md))

[run_vm.py](run_vm.py): 3 rounds × 2 builds × 2 corpora × 1 and 4 workers × 4 consumers, each
arm a fresh process of 4 calls (call 0 cold), arms rotated by round; statistic the median over
rounds of the median repeat call, ratios paired within a round. Raw:
[results/vm-timing.jsonl](results/vm-timing.jsonl) (iteration 1:
[results/vm-timing-it1.jsonl](results/vm-timing-it1.jsonl)).

| corpus, workers | consumer | `res:2`/`base` default / jcc32 | `lent`/`base` | `res:0`/`base` | faults `base` / `res:2` |
|---|---|--:|--:|--:|---|
| Wikidata ×4, 4 | none | 0.704 / 0.726 | 0.744 / 0.742 | 0.702 / 0.672 | 214,573 / 7,650 |
| | hash | 0.618 / 0.624 | 0.614 / 0.638 | 0.567 / 0.594 | 214,412 / 7,779 |
| | newline index | 0.613 / 0.646 | 0.567 / 0.619 | 0.559 / 0.604 | 214,566 / 7,676 |
| | tokeniser | 0.688 / 0.626 | 0.666 / 0.659 | 0.634 / 0.680 | 213,523 / 7,769 |
| Wikidata ×4, 1 | none / hash / nl / tok | 0.875 / 0.981 / 0.733 / 1.048 (default); 0.829 / 0.905 / 0.954 / 0.826 (jcc32) | | | |
| text ×4, 4 | none / hash / nl / tok | 1.056 / 1.037 / 0.974 / 0.769 (default); 1.054 / 0.977 / 0.869 / 0.733 (jcc32) | | | |
| text ×4, 1 | none / hash / nl / tok | 1.040 / 0.796 / **1.202** / 1.002 (default); 0.867 / 0.908 / 0.852 / 1.044 (jcc32) | | | |

Instructions (Cachegrind, 1 worker, 1 call, Wikidata ×1;
[results/cachegrind/ir-per-byte.txt](results/cachegrind/ir-per-byte.txt)): `base` 20.75 Ir
a byte, `res` 19.73, `lent` 19.74 with no consumer; the hash adds 0.64 in each. (At 1 worker
the shipped plan's kernel is `Cells`, about 20 a byte here; `OpenCells`, at 4-7 workers, is
about 13.)

**Noise.** Text ×4 varies by up to ±30% between identical calls on this VM (#3681's
diagnostic); the text cells move between iterations (iteration 1's newline cell at 1 worker was
0.92, iteration 3's is 1.20, and the aligned build's is 0.85). The Wikidata cells are steadier.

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

| predicted (DESIGN.md) | measured (iteration 3) | |
|---|---|---|
| resident `arena` vs fresh kept memory 0.60-0.85 at 1-4 workers | not re-measured here; #3681's 0.58-0.79 | (input) |
| hash and newline 0.65-0.80, tokeniser 0.70-0.85, at 4 workers | hash 0.62, newline 0.61-0.65, tokeniser 0.63-0.69 | better than predicted |
| faults under 2,000 a repeat call resident | about 7,700 | **missed**: each call builds a new decoder, so worker scratch and arenas fault every call (a persistent decoder would remove them; #3634) |
| owner drains its own block for at least half the blocks at 4 workers | 0.30-0.38 (tokeniser 0.02) | **missed**: the drainer that finds block `taken` ready drains what follows it too; owner-first raises the share but costs wall on the VM |
| on the i9 at 10 workers: resident/base ≤ 0.85 per consumer; DRAM ≤ 0.5 vs ≥ 1.5 B/B | queued | i9 |

What the projectors could not see, checked: the kernel's fault work (faults 214k → 7.7k a
call); waiting (arena waits and owner share counted per call); emission order (every consumer
checked against a sequential reference); exactness (above).

## Verdicts

- **VM early-kill rule** (the claim's: a VM regression beyond the 8.5% floor at 1 or 4
  workers kills early), applied per consumer as the claim's kill rule is: iteration 3's one
  cell beyond the floor is the newline index on text ×4 at 1 worker, default build (1.202).
  **The newline index fails at the VM stage** and is recorded as failed. The i9 run still
  measures it (the claim reports every consumer), but its result cannot revive it under this
  claim.
- `none`, `hash` and `tok` pass the VM screen. Rule R6: the i9 recipe
  `bench-worker-resident-decode-i9` ([i9/README.md](i9/README.md)) is queued, pinned to the
  prototype branch's SHA, and decides them at 10 workers.

## Limits

- The VM cannot show the i9's 7-10 worker L3 regime, so residence (consuming in the decoding
  core's cache) is not valued here; on this VM it is worth nothing over the lent control.
- The resident decoder is built per call; a persistent decoder (worker threads, scratch and
  arenas kept between calls) would remove the remaining ~7,700 faults a call.
- In-order consumption is serial: with the tokeniser (12.4 Ir a byte) the drain is the
  bottleneck at 4 workers whichever thread runs it.

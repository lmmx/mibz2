# Reused worker arena: the VM screen

*Claim `reused-worker-arena` (owner direction, 18 December 2026, tier 1 of the ideation
batch). Exploratory record only (R1): a driver over mibz2's public kernels, no `src/` change.
The claim's question is decided on the i9 at 7-10 workers ([i9/README.md](i9/README.md)); this
VM stage screens it at 1, 2 and 4 workers.*

**Result.** On the 4-vCPU research VM, a worker that decodes every block into one reused arena
spends **21-42% less decode wall on Wikidata ×4** than the same worker writing each block into
fresh memory that is kept like a destination (`arena` / `fresh-keep` 0.58-0.79 at 1, 2 and 4
workers, both builds), with the same user-space instructions (15.63 against 15.61 `Ir` per
output byte, scan included) and about 206,000 fewer page faults a call. On text ×4 the gain is
smaller and within this VM's noise at 4 workers (0.72-0.98). The frozen early-kill rule is not
met, so the screen passes. The owner's amendment (#3679) then merged this claim into
`worker-resident-decode`, which builds the arena in the real decoder; this driver's i9 recipe
was therefore not queued (i9/ is kept as a reviewed harness), and the record is its input. The VM cannot show the 7-10
worker L3 regime the claim asks about: what it shows is that fresh output's cost on this
machine is the kernel's work and cold pages, not cache capacity (its L3 is 504 MiB).

## What was run

- Prototype: [src/main.rs](src/main.rs). Driver arms find block boundaries with `mibz2::scan`
  on the calling thread (serial, charged per call and reported apart), then `T` workers take
  blocks from an atomic counter and decode each with `block::read_item_with_scratch` and
  `decode_block::<bwt::OpenCells>` (the pool workers' inverse), each block's CRC checked and
  every stream's combined CRC checked by the scan. Arms: `arena` (one arena a worker, kept
  across calls), `arena4` (four, rotated), `cold` (worker state new each call), `fresh` (a new
  mapping a block, unmapped at once), `fresh-keep` (a new mapping a block, all freed after the
  workers finish: amendment 1), and the shipped `par` (`decode_parallel`), `into-reuse` /
  `into-fresh` (`try_decode_into`, #3653's reused and a fresh destination) and `pooled`.
- Frozen first: [PREDICTION.md](PREDICTION.md) at `c36aa817` (before any timing), amendment 1
  at `29306be8` (before any `fresh-keep` timing; written after seeing round 0's 1- and
  2-worker rows of the first run, which it says).
- Corpora: Wikidata ×4 (838,800,784 B out; `wikidata.bz2` rebuilt from the `bench-data`
  windows, SHA-256 `82f65ace…`, because Wikimedia no longer serves the 20261019 dump) and text
  ×4 (`ab gen` scale 8, four times, 19,060,420 B in, 127,002,968 B out).
- Timing: [run_bench.py](run_bench.py), 3 rounds × 2 builds (default, 32-byte branch-aligned)
  × 2 corpora × 1/2/4 workers, each arm a fresh process of 4 calls (call 0 cold); statistic
  per PREDICTION.md, by [summarise.py](summarise.py). Raw rows:
  [results/vm-timing.jsonl](results/vm-timing.jsonl) (all frozen arms) and
  [results/vm-timing-amend1.jsonl](results/vm-timing-amend1.jsonl) (`arena`, `fresh-keep`,
  `fresh`); tables: [results/vm-summary.md](results/vm-summary.md),
  [results/vm-summary-amend1.md](results/vm-summary-amend1.md).

## Exactness (R3)

- Every arm's whole output equals `bzip2 -dc` (libbzip2) on both corpora, at 1 and 4 workers,
  in both builds: 72 of 72 ([results/exactness.txt](results/exactness.txt)).
- Malformed inputs ([results/malformed.txt](results/malformed.txt)): 125 mutated inputs (10
  truncations, 40 bit flips and stored-CRC corruption of every eighth block, on the first
  Wikidata window's stream and on `ab gen` text), each driver arm's result (bytes, or the error
  kind and block index) against `mibz2::decode`'s: 625 of 625 the same. Kinds met: `BlockCrc`
  78, `Truncated` 20, `BlockTooLong` 14, `SelectorOverrun` 10, `RunTooLong` 2, `BadOrigPtr` 1.

## Results (repeat calls; decode wall = wall less the driver's scan)

`arena` against fresh output memory, paired within a round, median of three rounds
(amendment 1's run, where all three arms ran together):

| corpus | build | T | `arena` GB/s | `arena` / `fresh-keep` | `arena` / `fresh` | faults a call: `arena`, `fresh-keep` |
|---|---|--:|--:|--:|--:|---|
| Wikidata ×4 | default | 1 | 0.73 | **0.648** | 0.855 | 4, 205,900 |
| | | 2 | 1.24 | 0.734 | 0.801 | 8, 205,903 |
| | | 4 | 2.59 | **0.579** | 0.657 | 18, 205,913 |
| | jcc32 | 1 | 0.67 | **0.787** | 0.829 | 4, 205,900 |
| | | 2 | 1.31 | 0.780 | 0.756 | 8, 205,903 |
| | | 4 | 2.43 | **0.724** | 0.744 | 25, 205,919 |
| text ×4 | default | 1 | 0.27 | 0.843 | 0.847 | 0, 31,169 |
| | | 2 | 0.54 | 0.720 | 0.878 | 0, 31,169 |
| | | 4 | 0.86 | 0.979 | 0.898 | 170, 31,332 |
| | jcc32 | 1 | 0.21 | 0.865 | 0.941 | 0, 31,169 |
| | | 2 | 0.51 | 0.940 | 0.805 | 0, 31,169 |
| | | 4 | 0.97 | 0.964 | 0.975 | 137, 31,257 |

From the first run (all frozen arms), on Wikidata ×4 at 4 workers:

| ratio (paired) | default | jcc32 |
|---|--:|--:|
| `arena4` / `arena` | 0.987 | 0.991 |
| `cold` / `arena` | 1.015 | 0.997 |
| `into-reuse` / `par` (wall) | 0.605 | 0.548 |
| `into-fresh` / `par` (wall) | 0.819 | 0.862 |

(#3653 measured `into-reuse` / `par` 0.72-0.77 on Wikidata ×1. On text ×4 at 4 workers the
same ratios are 0.78 and 0.92, within that corpus's noise.)

**Instructions (R5).** Cachegrind, 1 worker, 1 call, Wikidata ×1: `arena` 3,278,541,988 Ir,
`fresh-keep` 3,274,246,367, for 209,700,196 bytes: **15.63 and 15.61 Ir per output byte**,
including the driver's serial scan (whose Huffman pass, `decode_runs_bmi2::<SymBuf>`, is 114.5M
Ir, about 0.55 per byte). The user-space work is the same; the difference is in the kernel
(faults, zeroing, unmapping) and in memory, which Cachegrind does not see.

**Noise.** Text ×4 on this VM varies by ±30% between identical calls in one process
([results/diag-text-arena-vs-cold.txt](results/diag-text-arena-vs-cold.txt): `arena` at 1
worker, 8 calls, 397-722 ms). An apparent `cold` < `arena` on text at 1 worker in the first
run is that noise (the diagnostic's medians 437-641 against 477-704 ms, interleaved). Text
cells are not resolved below about 15%; the Wikidata cells are steadier.

## The frozen prediction, scored

| predicted | measured | |
|---|---|---|
| `arena` faults < 1,000 a call | 4-25 (Wikidata), 0-170 (text) | held |
| `fresh` faults ≈ 205,000 (one a page) | 205,900 | held |
| `cold` ≈ 900 × threads faults | 1,128 / 2,274 / 4,330 | held |
| `fresh` system CPU ≈ 650 ms (Wikidata ×4) | 168-356 ms | **over-predicted** by 2-4× |
| `fresh` / `arena` CPU 1.08-1.15 | 1.14-1.44 (amendment run, paired) | under-predicted at 2-4 workers |
| `fresh` / `arena` decode wall, Wikidata, 1.08-1.14 at 1, 1.08-1.20 at 4 | 1.17-1.21 at 1, 1.34-1.52 at 4 | **under-predicted** |
| text 1.03-1.08 | 1.02-1.24 (noisy) | within noise |
| `arena4` / `arena` 0.97-1.03 | 0.99 at 4 workers; 0.92-1.10 elsewhere (noise) | held at 4 |
| `cold` / `arena` 0.99-1.02 | 1.00-1.02 at 4 workers (Wikidata) | held |
| `into-reuse` / `par` 0.70-0.85 at 4 (Wikidata) | 0.55-0.60 | over-predicted the ratio (reuse did better) |
| amendment: `fresh-keep` / `arena` 1.08-1.20 (Wikidata) | 1.27-1.73 | **under-predicted** |

The miss is informative. Kernel time per faulted megabyte is lower than #3653's figure, but
fresh output costs far more wall than its system time: `fresh-keep` is slower than `fresh`
even at 1 worker (1,859 against 1,387 ms on Wikidata ×4, default), where no TLB shootdown
happens. The likely cause (not isolated here): `fresh` unmaps each block's pages at once, so
the kernel hands the next block recently freed, cache-hot pages to zero and write; a kept
destination of 839 MB gets cold pages from the allocator and its zeroing and the decode's
writes stream through memory. A real whole-output destination is the `fresh-keep` case.

## What the projectors could not see, checked

- Kernel fault and zero-fill CPU: measured (system time, faults); the gap between system time
  and wall says cold-page traffic also counts.
- Contention as workers fault together: `fresh` / `arena` grows from 1.17-1.21 at 1 worker to
  1.34-1.52 at 4; `fresh-keep`'s from 1.27-1.54 to 1.38-1.73.
- Emission order and register pressure: unchanged (same kernel and calls; only `out` differs).
- Exactness: checked above.

## Limits

- The driver is not production's pool: it scans serially first (charged and reported), takes
  blocks in any order and delivers nowhere. `arena` is therefore a lower bound on what any
  deliverable costs: a consumer (claim `consume-in-worker-cache`) or a copy to a destination
  adds its own work.
- `arena` against a fresh destination measures the cost of fresh memory, not a route: the
  whole-output API still needs its 839 MB somewhere. #3653's `into-reuse` (a reused destination
  across calls) is the deliverable-preserving form, and it also beats `par` here.
- After the VM runs, an independent review of the i9 recipe added `free_ms` to the binary's
  JSON (the time `fresh-keep` spends freeing its output; nothing else in the binary changed)
  and made the `into-reuse` exactness dump write over a dirty buffer, as a reused destination
  holds; that dump is exact on both corpora.
- The VM has no 7-10 worker L3 regime and no hardware counters. The question goes to the i9
  with the flagship's prototype; [i9/](i9/README.md) is this driver's reviewed but unqueued
  recipe.

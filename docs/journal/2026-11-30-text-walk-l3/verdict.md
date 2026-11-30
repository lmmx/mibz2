# Text's walk cliff on the i9: verdict NOT-L3

Readback of `just bench-text-walk-l3` under the frozen rule in [`registration.md`](registration.md)
(claim `fallback-walk-footprint`, question (1)).

- Bundle: `origin/evidence` 93df8c47, `text-walk-l3/run-20261130T065145Z.tar.gz`, SHA-256
  `9bdebca00a7488c73b0def2fc9227e461962589dd1836b550eb0d3d87f0b8497` (checked against the
  `.sha256` beside it and recomputed locally).
- Commit run: 829ff1c7 (the recipe's ready tag). i9-10900K, governor `powersave`, cores 0-7 and
  0-9 (one CPU a physical core). Text `ab gen` scale 16, 55,619,011 bytes out, input SHA-256
  `0fe26ea7…`. 192 runs, none void; both arms produced the same output hash.
- Re-scored here from `counters.jsonl` with `bench/counters.py cores` at master: the same table
  and verdict as the bundle's `verdict.txt`.

## The verdict: NOT-L3

| clause | value | bar | |
|---|---|---|---|
| cliff (task-clock 10/8) | 1.343 [1.243, 1.373] | >= 1.15 | present |
| L3-miss stall time 10/8 | 1.218 [1.126, 1.360] | >= 1.5 | fails |
| reps above 1 | 12 of 12 | >= 10 | holds |
| instructions 10/8 | 0.997 | [0.98, 1.02] | holds |
| over the control | 1.218 / 1.018 = 1.196 | >= 1.3 | fails |
| explained | 11.0% | >= 50% | fails |

The cliff reproduces in one regime (same settle, no spinner): the same eight workers spend 1.34x
the CPU on 10 cores as on 8, and the six-worker control is flat (1.008). The 30 November
reading, that it was a regime artefact, is ruled out. But L3 misses explain 11% of it. As
registered, question (2), the walk-footprint admission cap sized floor(L3 / F), stops.

## What moved (primary, 10 cores over 8, per output byte, medians of paired ratios)

- **The same work, the same misses:** instructions 0.997, L1D load misses 1.001,
  LLC load misses 0.967, store-forward blocks 0.956. No added work and no added capacity misses.
- **Each miss costs more:** memory-stall time 1.449 [1.421, 1.522]; its non-L3 part (stalls
  with an L1D miss outstanding but no L3 miss) 1.565 [1.465, 1.609]. Of the added task-clock
  (+2.40 units), memory stalls account for about 77% (+1.86) and the non-L3 part about 64%
  (+1.55). Total stall cycles 1.387.
- **Not the kernel:** `cycles:k` 1.101, system CPU 1.050, voluntary switches 1.137 [0.907,
  1.227]; user CPU 1.349 and `cycles:u` 1.377 carry it. Involuntary switches fall 0.25 (the
  8-core cell is oversubscribed: 8 workers, scanner and reader on 8 cores).
- **Clock:** cycles per task-clock falls about 3.3% (cycles 1.265 against task-clock 1.343), so
  a little of the CPU is the lower all-core turbo, most is cycles.
- **Wall:** 59.95 ms at 8 cores, 66.65 ms at 10, per-rep ratio 1.108 (range 1.071-1.131, all
  12 above 1). The control: 55.35 and 55.85 ms (1.005). More cores make the same eight workers
  slower, and six workers on either count beat eight on text.

## Reading (derived, not measured)

The L1D misses are the same in number and are served without going to DRAM in the same
proportion, yet each costs about half as much again in stall. The extra latency sits between the
L1 and the L3: L2 misses served by the L3 or by another core's caches, slower when ten
memory-heavy threads run at once on the ring instead of eight. Two mechanisms fit and this cell
cannot separate them: shared-L3 and ring contention (latency or bandwidth under concurrent
fallback walks), and cross-core line transfers (snoop hits or modified-line hits, as when data
written by one thread is read on another core). The control's eight threads on eight or ten
cores are flat, so it is a concurrency threshold between eight and ten active text threads, not
a property of the core count. Uncore frequency was not recorded.

## What follows

- Question (2) as registered (a footprint cap, floor(L3 / F)) is stopped: its premise, L3
  capacity, is not the cause. Row in `frontier/dead-ends.tsv`.
- The advantage is not ruled out: on text, 8/32 is 11% slower in wall at 10 cores than at 8,
  and 6/24 is faster than both. A cap on concurrently active walks (a count, not a footprint)
  could still recover it, but its justification is now contention, so it needs its own rule
  after the next cell names the source.
- The next discriminating cell (the narrowed claim): the same four cells with
  `mem_load_retired.l2_hit`, `mem_load_retired.l3_hit`, `mem_load_l3_hit_retired.xsnp_hit`,
  `xsnp_hitm`, `xsnp_miss`, `l2_rqsts.miss` and `offcore_requests_outstanding` cycles, and the
  uncore clock if readable. Snoop hits rising points at cross-core sharing (a layout or handoff
  fix); L3-hit latency rising with the same snoop count points at ring contention (a concurrency
  cap). The recipe and `counters.py` need one more event set; no `src/` change.

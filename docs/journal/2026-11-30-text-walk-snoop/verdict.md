# Text's walk cliff on the i9: verdict IN-CORE (a demand-only counter scope)

Readback of `just bench-text-walk-snoop` under the frozen rule in [`registration.md`](registration.md)
(claim `fallback-walk-footprint`, question (3)).

- Bundle: `origin/evidence` 60b963b4, `text-walk-snoop/run-20261130T102024Z.tar.gz`, SHA-256
  `1cea4cbeb35f524cd4e0e3ffaea38f3172809ad072ad6821f28fac95b5d63440` (recomputed locally; matches
  the `.sha256` beside it).
- Commit run: fdddc673 (the recipe's ready tag). i9-10900K, cores 0-7 and 0-9 (one CPU a physical
  core). 384 runs, none void; every run's output 55,563,809 bytes, hash `42f93fc1f921e585`.
- Re-scored here from `counters.jsonl` with `bench/counters.py cores --events snoop` at master:
  byte-identical to the bundle's `verdict.txt`.

## The verdict: IN-CORE (frozen, C2)

| clause | value | bar | |
|---|---|---|---|
| cliff (task-clock 10/8) | 1.287 [1.266, 1.317] | >= 1.15 | present |
| replicated (non-L3 memory stall time) | 1.541 [1.366, 1.585] | >= 1.3 | holds |
| offcore explained | 10.6% of added task-clock | >= 40% | fails: IN-CORE |
| SHARING: snoop hits a byte | 1.054, 8/12 reps > 1, over control 0.978, share 5.6% | 1.5, 10/12, 1.3, 10% | all fail |
| CONTENTION: demand-read latency | 1.136, 12/12 reps > 1, over control 1.112, traffic 1.004 | 1.2, 10/12, 1.15, [0.9, 1.1] | two of four hold |

Check 3 decides. As registered, IN-CORE opens no `src/` change directly; the claim records what
moved and re-derives the next lever (below).

## What the verdict does and does not mean

The rule's *offcore explained* reads `OFFCORE_REQUESTS[_OUTSTANDING].DEMAND_DATA_RD` (B0/01,
60/01). Those count demand data reads only. `Segmented`'s flagged walk (`src/bwt.rs`,
`FLAGGED_LANES = 32`, `PREFETCH = PF_L1`) issues `prefetcht0` for every lane step, and software
prefetches are counted under `ALL_DATA_RD` (B0/08, 60/08), not `DEMAND_DATA_RD`. In this bundle
`offcore_ddr` is 0.082 a byte against `l2_miss` (24/3F, which includes software-prefetch misses)
1.43: the rule's offcore window saw about 5.7% of the L2 misses. The demand load that follows a
prefetch still in flight retires as a fill-buffer hit (D1/40), which none of the recorded load
sources count. So "added stall not spent waiting on L2 misses" is a statement about the 5.7% slice,
not about the walk (synthesis pass 49 first read it this way; confirmed here against the source).
IN-CORE stands as this bundle's verdict. It does **not** rule out L3 or ring contention, and no
later PMU cell on `Segmented` should reuse 60/01 or the D1/D2 load sources as its locator.

## What moved (derived from the printed figures, not a new rule)

- **Same work, same requests:** instructions 0.996, `l2_miss` 0.975, `offcore_ddr` 1.004,
  RFO misses 1.030, memory-ordering clears 1.015. Nothing extra is fetched.
- **Not sharing:** snoop hits 1.054 against the control's 1.078; tt is worker-private, and flat
  RFO misses and machine clears give no handoff mechanism.
- **Each request slower:** in the visible slice, latency 332 -> 378 cycles in 12/12 reps; the
  control 249 -> 255.
- **Aggregate L2-fill rate falls as concurrent walks rise** ([`fill_rate.py`](fill_rate.py),
  `l2_miss` x 64 B x output / median wall; wall includes the serial prefix, so this understates
  the walks' own rate equally in every cell):

  | arm | cores | wall ms | GB/s |
  |---|---:|---:|---:|
  | `occ-6-24` | 8 | 54.50 | 93.7 |
  | `occ-6-24` | 10 | 54.55 | 93.2 |
  | `occ-8-32` | 8 (8 workers, scanner, reader time-share) | 60.80 | 83.8 |
  | `occ-8-32` | 10 (all eight walk at once) | 68.60 | 72.4 |

  Six walkers move more lines a second than eight. That is not a bandwidth ceiling, where eight
  would match six; it is throughput falling as concurrency rises, the signature of queueing in the
  shared L3/ring or of per-core fill buffers (about a dozen a core, against 32 lanes of prefetch each) holding
  lines longer under load. Either way the lever is the number of walks at once, not their bytes.

## What follows

Question (4), on the claim: a count cap on concurrently active `Segmented` walks (a candidate
distinct from (2), the footprint cap that stopped). The pinned occupancy arms already price its
upside on text: six workers 54.6 ms against eight's 68.6 ms on ten cores (-20%) and 60.8 ms on
eight (-10%). It is adopted, if at all, under the claim's frozen stop test (2). A cheaper second
lever to price beside it: `FLAGGED_LANES` and `PREFETCH` were tuned "at one walk and at four at
once" on Wikidata, never at eight concurrent text walks. If a PMU cell is wanted first, it counts
B0/08 and 60/08 (with cmask 1) and D1/40, not this recipe's demand-only events.

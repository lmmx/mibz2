# Round 1 Checkpoint: Sweep Reconciliation, Q2 STOP, Q1 Gate PASS

Baseline: `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (`origin/master`, v0.5.38 + #4027).
Branch: `research/decode-parallel-scaling-heterogeneity`.

## 1. Reconciled v0.5.38 i9-10900K Worker-Count Sweeps (`reconcile_sweeps.py`)

Verified SHA-256 digests against `origin/evidence`:
- `release-scaling/decode-parallel-20261225T233125Z` (`f16f7db24`, `355dee144106626d681d281cb198038cdf3a4dffdaecf930e319f7aebf2a3b83`)
- `release-scaling/decode-parallel-20261225T225923Z` (`561f88233`, `08813cc68ab812abc111fc4bcbf88308550e8fa9891a485fedb80495bd67ede9`)
- `release-scaling/in-memory-20261225T230622Z` (`1d32e4c0c`, `61dcb0e0c25abb1aec0a42fdc5113de0fd83380cdd9f6e2f7a5479d3131f2b9c`)
- `release-scaling/run-20261225T224747Z` (`2c86a58c7`, `c935fdbda2f3bfa84576c00d16b5d1851619790e4172077e92b84a213df461b2`)
- `output-reuse/run-20261222T210833Z` (`8c57c8280`, `4cc6dcbb60a7ec96df621a1fb70c209d955d76cc61b716b51ba8affaa562190e`)

### Where the 41.89 ms gap (125.77 ms → 83.88 ms on Wikidata x4) sits

| Cost class | Measure (i9-10900K, v0.5.38) | CPU ms (x4) | Wall eq. @ 10W | Share of gap |
|---|---:|---:|---:|---:|
| **Ideal scaling base** (`inmem-lent` 1T) | 828.59 ms wall / 1T | 834.82 | 83.48 ms | (target = 83.88 ms) |
| **Concurrency tax** (`inmem-lent` 1T→10T) | `1T:834.8 → 2T:852.3 → 4T:911.4 → 8T:968.9 → 10T:1029.3` | **+194.5** | **+19.45 ms** | **46.4%** |
| **Direct/fresh-output delta** (`dp_x4` 10T − `inmem-lent` 10T) | `1209.22 − 1029.31` | **+179.9** | **+17.99 ms** | **42.9%** |
| **Serial / idle gap** (`api_s − api_cpu/10`) | `4.27 ms fixed + 0.14 ms/x1` | — | **+4.85 ms** | **11.6%** |
| **Sum** | vs `125.77 ms` measured | 1209.22 | 125.77 ms | (~0.4 ms rounding) |

Key scaling slopes (`inmem-lent`, `wikidata-x4`):
- `1T → 2T`: `+17.4 ms` (`+17.4 ms/worker`)
- `2T → 4T`: `+59.1 ms` (`+29.6 ms/worker`)
- `4T → 8T`: `+57.6 ms` (`+14.4 ms/worker`)
- **`8T → 10T`: `+60.4 ms` (`+30.2 ms/worker` — 2.1× the 4→8 slope)**
- Extra copy cost (`inmem − inmem-lent`): flat `+22.7..+25.9 ms` through 8T, **doubles to `+53.3 ms` at 10T and `+71.4 ms` at 12T**.
- Note on `dp_x1`: `T=1..10` pinned took `decode_parallel_shaped` (`pool/str`, `mibz2-scan`), whereas `T=12..20` unpinned (and `dp_x4` `T=10,20`) took `decode_parallel_direct` (`ab x10`). Hence the apparent 10.6 ms jump from `dp_x1` `10T` (47.80 ms, spinner overlap on CPU 9) to `dp_x4` `10T` (36.40 ms, direct route).

Fixed vs marginal per-x1 copy (`dp_x4`, 10T direct):
- `api_s = 6.62 ms fixed + 29.79 ms/x1`
- `api_cpu = 23.47 ms fixed + 296.44 ms/x1`
- `gap = 4.27 ms fixed + 0.14 ms/x1` (`12.1%` of x1, `3.9%` of x4)

## 2. Q2 (`outq-cold-bucket-compaction`): **STOP** (frozen gate failed)

Exact census of all 233 Open blocks in pinned `wikidata.bz2` (`results/census.txt`):
- `active = 85.9` buckets/block, `chunks = 173.0`, `alloc = 346.01 KiB`, `payload = 222.70 KiB`, `waste = 123.31 KiB (35.6%)`.
- `1..=64` cold buckets carry `49.87 KiB` raw waste (`40.4%`), and after charging a 256 B first-chunk stride (`t0 = 64`), reclaimable saving is **`34.36 KiB/block` (9.9% of `OutQ16`, ~2.4% of a worker's 1.43 MiB working set)** at the cost of **`+58.02` extra chunk allocations/block**.
- `>1008` hot buckets' partial last chunk is `35.78 KiB` (29.0%); `65..=1008` medium buckets are `37.65 KiB` (30.5%).
- Frozen gate required **>= 50 KiB/Open-block** reclaimable waste → **STOP Q2**, no implementation spent.

## 3. Q1 (`direct-pool-admission-and-lifecycle`): **PASS gate → proceeding to Round 2 candidate**

Exact 1,724-block discrete-event replay (`results/sim_pool.txt`, `finish_share = 0.35`, verified across `0.25..0.45`):
- Wikidata x1 has **233 Open blocks** and **198 tiny blocks (45.9%, ≤ 1,183 B)** interleaved 1-for-1.
- Under `base W=40`: `liveO = 28` Open buffers (26.74 MB cap; real 4-vCPU VM hits `peak_pending = 40`, `live = 43`, 41.06 MB cap / 9.89 MB live under preemption/jitter).
- Under **`runt-ex O=16`** (tiny blocks with `span < 4096 B` use a tiny pool and do not consume Open window slots; Open in-flight capped at 16, hard runt lookahead cap 128):
  - `wikidata-x4`: `0.67%` idle (`+0.00%`), **`liveO = 16` (−42.9% sim, −63% worst-case vs 43)**, `capMB = 15.28 MB`.
  - `wikidata-x1`: `1.15%` idle (`+0.00%`), **`liveO = 16` (−42.9%)**.
  - `stress-front-heavy`: `0.70%` idle (`+0.00%`), **`liveO = 16` (−42.9%)**.
  - `stress-alt-hetero`: `0.50%` idle (`+0.12%`), **`liveO = 16` (−38.5%)**.
  - `stress-runt-storm`: **`1.53%` idle (vs `6.23%`, −4.70%!)**, **`liveO = 16` (vs `44`, −63.6%)**.
- Cross-referenced with `fresh-output-pay-once` ledger: 39 `Program` buffers hold 4,284 page-tape pages + 1,850 slot pages; capping Open buffers at 16 eliminates ~23 buffers (~3,600 fewer minor faults/zeroings ≈ **~4.1 core-ms fixed**, **~0.6–0.7 ms serial `drop(carry)`**, and cuts worst-case L3-resident `pending` cap from 41.1 MB to 15.3 MB — **63% reduction**).
- Combined with **single-scope `candidates()` + `epoch()`** (eliminating 9 OS thread spawns/joins + redundant `header_level` pass) and **targeted wakeup** (`notify_one` on single-slot transitions instead of unconditional `notify_all`), Q1 clears our frozen gate cleanly.

## Next (Round 2)
Implement safe-Rust prototype (`#![forbid(unsafe_code)]`) for `src/placed/contiguous.rs` comparing:
- `base` (`29ce1ebc`)
- `M1A` (single-scope scan+epoch, 9 spawns instead of 18)
- `M1B` (runt-exempt + `O=16` Open-bounded admission + separate `free_tiny` pool + targeted wakeup)
- `M1AB` (combined)
- `M1AB_O12` (sensitivity arm, `O=12`)
Verify exact bytes, malformed-input refusal, stress tests, actual live `Buffer` / page / fault census, and deterministic Callgrind/Cachegrind simulation.

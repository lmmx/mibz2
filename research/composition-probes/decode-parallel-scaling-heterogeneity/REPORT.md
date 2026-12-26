# `decode-parallel-scaling-heterogeneity`

- **Investigation:** `decoder-composition--decode-parallel-scaling-heterogeneity`
- **Baseline:** `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (`origin/master`, v0.5.38 + #4027)
- **Branch:** `research/decode-parallel-scaling-heterogeneity`
- **Candidate patch:** [patches/m1ab_o16.patch](patches/m1ab_o16.patch) (`git apply --check` clean on `29ce1ebc`, zero `unsafe` added; 27/27 `placed::contiguous` tests pass)
- **Objective:** public Rust `mibz2::decode_parallel(&data, 10)` returning `838,800,784` fresh contiguous Wikidata ×4 bytes in **83.88 ms** (10 GB/s) on i9-10900K vs **125.77 ms** (6.669 GB/s) in v0.5.38 (**41.89 ms** gap).

> **Evidence boundary:** zero cloud wall timings are used as evidence. Every claim rests on SHA-256-verified `origin/evidence` i9-10900K bundles, exact deterministic censuses of pinned Wikidata (`82f65ace...915` / `0b820d14...08e`), deterministic discrete-event pool replay, fresh-process `minflt`/`VmHWM`/`PoolStats` counts, and deterministic Valgrind Cachegrind (`L1 = 32 KiB 8-way`, `L2 = 256 KiB 4-way`, `L3 = 2 MiB 16-way`).

---

## 1. Reconciled v0.5.38 i9-10900K Worker-Count Sweeps (`reconcile_sweeps.py`)

Verified bundles from `origin/evidence`:
- `release-scaling/decode-parallel-20261225T233125Z` (`f16f7db24`, sha256 `355dee14...2a3b83`)
- `release-scaling/decode-parallel-20261225T225923Z` (`561f88233`, sha256 `08813cc6...67ede9`)
- `release-scaling/in-memory-20261225T230622Z` (`1d32e4c0c`, sha256 `61dcb0e0...1f2b9c`)
- `release-scaling/run-20261225T224747Z` (`2c86a58c7`, sha256 `c935fdbd...f461b2`)
- `output-reuse/run-20261222T210833Z` (`8c57c8280`, sha256 `4cc6dcbb...562190e`)

### Where the 41.89 ms gap lives (Wikidata ×4, 10 unrestricted workers)

| Cost class | Observed i9-10900K measure (v0.5.38) | CPU ms (×4) | Wall eq. @ 10W | Share of gap |
|---|---:|---:|---:|---:|
| Ideal scaling base (`inmem-lent` 1T) | 828.59 ms wall / 1T | 834.82 | 83.48 ms | (target = 83.88 ms) |
| **Grows with concurrency** (`inmem-lent` 1T→10T) | `834.8 → 852.3 → 911.4 → 968.9 → 1029.3` | **+194.5** | **+19.45 ms** | **46.4%** |
| **Direct/fresh-output delta** (`dp_x4` 10T − `inmem-lent` 10T) | `1209.22 − 1029.31` | **+179.9** | **+17.99 ms** | **42.9%** |
| **Serial / idle gap** (`api_s − api_cpu/10`) | `4.27 ms fixed + 0.14 ms/x1` | — | **+4.85 ms** | **11.6%** |
| **Total** | vs `125.77 ms` measured | 1209.22 | 125.77 ms | (0.4 ms rounding) |

### Which costs scale, which grow with concurrency, and which serialize
- **Scales cleanly:** Huffman scan, MTF/RLE2, Pass 1, core induction instructions (`inmem-lent` 1T = 834.8 ms CPU, matching the 10 GB/s target at 10×).
- **Grows with concurrency (and accelerates 2.1× from 8T → 10T):**
  - `inmem-lent` CPU slope per added worker: `1T→2T` **+17.4 ms**, `2T→4T` **+29.6 ms**, `4T→8T` **+14.4 ms**, **`8T→10T` +30.2 ms**.
  - Output copy penalty (`inmem − inmem-lent`): flat **+22.7..+25.9 ms** through 8T, **doubles to +53.3 ms at 10T and +71.4 ms at 12T**.
  - Mechanism (from `pool-thread-counters` + `pool-contention-combined`): super-additive compound of shared 20 MiB L3 eviction (`~1.43 MiB` active + `0.88 MiB` `dst` = `2.31 MiB/worker > 2.0 MiB` share) and write-allocate streaming pressure (~26–28 GB/s IMC), driving walk demand L3 misses and prefetch collapse.
- **Serializes:** `api_s = 6.62 ms fixed + 29.79 ms/x1`; `api_cpu = 23.47 ms fixed + 296.44 ms/x1`; `gap = 4.27 ms fixed + 0.14 ms/x1` (12.1% of ×1, 3.9% of ×4). Composed of `candidates()` magic scan barrier (~2.4 ms on ×4 / ~0.6 ms on ×1), double `std::thread::scope` spawn/join (18 OS spawns), serial `Decoder::default()` init, serial `drop(carry)` (~2.1–2.8 ms on i9 for ~14K pages per `fresh-output-pay-once`), and tail drain.
- **Route mismatch note (`dp_x1`):** pinned `T = 1..10` takes `decode_parallel_shaped` (`pool/str`, with CPU 9 overlapping the spinner at `T=10`: `47.80 ms`), whereas unpinned `T = 12..20` and `dp_x4` `T = 10, 20` take `decode_parallel_direct` (`ab ×10`: `36.40 ms` on ×1, `125.77 ms` on ×4).

---

## 2. Prior STOPs & Non-Overlap Boundaries

Checked before claiming:
- **Existing STOPs honoured:** `local-finish-schedule` / #3912 (worker-owned teardown), `direct-output-residency` #3936 (`clflushopt`), `pooled-buffer-affinity-i9` (writer-affine recycling), `output-write-allocate`, `deferred-tour-writer-cost`, `producer-emitter-split`, `chunk-congruent-placement`, `small-block-window`, `direct-prefault-block`, `direct-prefault-128k`.
- **Active investigations not duplicated:** A2 (`Program::tape` + 64 KiB `s.ll` copy, #4104/#4109), H81/b2v9/LB64 (#4105/#4106), streaming scheduler (#3923), `O1-O3` buffer overlays (#3936), `fresh-output-pay-once`, `ten-worker-l3-residency`, forward-psi fallback arena (#4102).

---

## 3. Q2 (`outq-cold-bucket-compaction`): **STOP**

Exact census of all 233 Open blocks in pinned `wikidata.bz2` (`results/census.txt`):
- `active = 85.9` buckets/block, `chunks = 173.0`, `alloc = 346.01 KiB`, `payload = 222.70 KiB`, `waste = 123.31 KiB (35.6%)`.
- Breakdown: `1..=64` cold buckets = `49.87 KiB` raw (40.4%), `65..=1008` medium = `37.65 KiB` (30.5%), **`>1008` hot partial last chunk = `35.78 KiB` (29.0%)**.
- Tiered first-chunk simulation (`stride0 = next_pow2(t0+16)*2 B`, overflow `1008/1024`): best tier `t0 = 64` (`stride0 = 256 B`) reclaims only **`34.36 KiB/Open-block`** (9.9% of `OutQ16`, ~2.4% of a worker's 1.43 MiB set) while adding **`+58.02` extra chunk allocations/block**.
- Frozen gate required **>= 50 KiB/Open-block** reclaimable waste → **STOP Q2**, zero implementation spent.

---

## 4. Q1 (`direct-pool-admission-and-lifecycle`): **Runnable Candidate (`M1AB_O16`)**

### Design (`patches/m1ab_o16.patch`, zero `unsafe` added)
1. **M1A — Single-scope scan + decode + parallel lazy `Decoder` init:**
   - Pre-reserves lazily zeroed `dst` (`demand_zero::try_zeroed(min(24*len, MAX_OUTPUT))`), spawns `workers - 1` threads **once** (9 instead of 18), scans disjoint stripes in parallel, merges `bits` and computes `levels` once, and transitions surviving threads straight into `pool.worker` without joining/respawning.
   - `Decoder::default()` runs **after** the scan gate on each worker's own thread (parallel first-touch locality; zero decoder allocation on refused inputs like `malformed-dense` or unused threads when `shape.workers < workers`).
   - Returns without retry on malformed/validation errors (no double-decode).
2. **M1B — Runt-exempt, Open-bounded admission (`OPEN_IN_FLIGHT = 16`, `MAX_LOOKAHEAD = 128`) + `free_small` + waiter-gated wakeups:**
   - Wikidata ×1 has **233 Open blocks** and **198 tiny trailing stream-end blocks (45.9%, ≤ 1,183 B)** interleaved 1-for-1.
   - Candidates with compressed `span < 4096 B` (scheduling hint only, never trusted for correctness) bypass `OPEN_IN_FLIGHT` and use `free_small`; Open-sized candidates are strictly capped at `16` in flight (`12` in sensitivity arm).
   - If a small-span candidate actually expands past `RUNT_SPAN_BYTES`, it routes back to `free` only while `free.len() + open_in_flight < max_open`, otherwise drops outside the lock (strict Open-buffer bound even on bzip2 bombs).
   - Waiter-gated wakeups (`if st.waiters > 0`) skip `futex(FUTEX_WAKE)` when no thread sleeps and use `notify_one()` on single-slot transitions.

### Deterministic verification (`results/probe_matrix_v3.txt`, `results/cachegrind.txt`, `results/sim_pool.txt`)

| Corpus (`w=10`) | Arm | Exact hash | `minflt` (Δ) | `VmHWM` KiB (Δ) | `pOpen` | `pFreeO` | `liveO` | `spawns` |
|---|---|---|---:|---:|---:|---:|---:|---:|
| `wikidata-x4.bz2` | `base` | `f55c7b77f4962d85` | `220,687` | `929,968` | 40 | 42 | **42** | 18 |
| `wikidata-x4.bz2` | **`m1ab_o16`** | `f55c7b77f4962d85` | **`215,933` (−4,754)** | **`909,332` (−20.2 MiB)** | **16** | **16** | **16 (−62%)** | **9 (−50%)** |
| `wikidata-x4.bz2` | `m1ab_o12` | `f55c7b77f4962d85` | `215,715` (−4,972) | `908,464` (−21.0 MiB) | 12 | 12 | 12 (−71%) | 9 (−50%) |
| `wikidata.bz2` (×1) | `base` | `7e03818a3b10adaa` | `64,623` | `271,108` | 39 | 44 | **44** | 18 |
| `wikidata.bz2` (×1) | **`m1ab_o16`** | `7e03818a3b10adaa` | **`61,597` (−3,026)** | **`258,236` (−12.6 MiB)** | **15** | **16** | **16 (−64%)** | **9 (−50%)** |
| `runt-storm.bz2` | `base` | `cf04013903c4732e` | `64,436` | `270,556` | 39 | 43 | **43** | 18 |
| `runt-storm.bz2` | **`m1ab_o16`** | `cf04013903c4732e` | **`61,201` (−3,235)** | **`256,368` (−13.9 MiB)** | **16** | **16** | **16 (−63%)** | **9 (−50%)** |
| `bomb-tiny-span.bz2` | `base` / `m1ab_o16` | `REFUSED` | `190` / `231` | — | — | — | — | 18 / 9 |
| `malformed-dense.bz2` | `base` / `m1ab_o16` | `REFUSED` | `120` / `168` | — | — | — | — | 18 / 9 |
| `malformed-trunc.bz2` | `base` / `m1ab_o16` | `REFUSED` | `35,089` / `34,594` | — | — | — | — | 18 / 9 |
| `malformed-flip.bz2` | `base` / `m1ab_o16` | `REFUSED` | `29,891` / `30,495` | — | — | — | — | 18 / 9 |

Deterministic Cachegrind (`wikidata.bz2`, `w=10`, `I1/D1=32 KiB 8-way`, `LL=2 MiB 16-way`, `--no-hash`):
- `base`: `Ir = 2,361.0 M`, `Dr = 474.1 M`, `Dw = 299.7 M`, `LLd = 11.26 M` (`2.79 M rd / 8.48 M wr`)
- **`m1ab_o16`**: **`Ir = 2,330.2 M` (−30.8 M, −1.30%)**, `Dr = 473.7 M`, **`Dw = 269.1 M` (−30.6 M, −10.2%)**, `LLd = 11.40 M` (`2.80 M rd / 8.60 M wr`, +1.2% from standalone `drop_buf` churn on `s.ll`-swapped tiny blocks)
- `m1ab_o12`: `Ir = 2,332.1 M` (−28.9 M, −1.22%), `Dr = 477.3 M`, `Dw = 271.0 M` (−28.7 M, −9.6%), `LLd = 11.62 M` (+3.2%)

Discrete-event 10-worker pool replay (`results/sim_pool.txt`, `finish_share = 0.25..0.45`):
- `wikidata-x4`: `base` 0.67% idle / 28 `liveO` → **`O=16` 0.67% idle (+0.00%) / 16 `liveO` (−42.9%)**
- `stress-alt-hetero`: `base` 0.38% idle / 26 `liveO` → `O=16` 0.50% idle (+0.12%) / 16 `liveO` (−38.5%)
- `stress-runt-storm`: `base` 6.23% idle / 44 `liveO` → **`O=16` 1.53% idle (−4.70%) / 16 `liveO` (−63.6%)**

### Composition with A2 (#4104)
Because `src/placed/contiguous.rs:226` swaps 900 KiB `s.ll` onto `buf.pre` for tiny non-Open blocks, standalone `m1ab_o16` drops promoted `s.ll`-swapped buffers at `max_open`, creating the small `+1.2%` Valgrind `LLd wr` nudge. **With A2 (#4104) applied alongside `m1ab_o16`**, tiny blocks never swap `s.ll` onto `buf.pre`, so all 792 tiny blocks return straight to `free_small` with zero `drop_buf` churn — **the two changes are strictly complementary and should be qualified in a 2×2 i9 factorial (`base`, `A2`, `M1AB_O16`, `A2 + M1AB_O16`).**

---

## 5. Frozen i9-10900K Forecasts (before any physical run)

All forecasts are priced against archived v0.5.38 i9-10900K rates (`1.14 µs/fault`, `0.15–0.20 µs/page` serial drop, `125.77 ms` on `wikidata-x4`, `36.40 ms` on `wikidata` ×1):

| Corpus (10T unpinned) | `M1AB_O16` vs `base` wall Δ | Mechanism breakdown | `VmHWM` Δ |
|---|---:|---|---:|
| **`wikidata-x4.bz2`** | **−1.5 to −3.5 ms** (`0.972–0.988×`) | −0.5 ms kernel faults (`−4,754 × 1.14 µs / 10`), −0.9 ms serial `drop(carry)` (`−4,754 × 0.19 µs`), −0.3 ms 9 fewer spawns, −0.4 ms parallel `Decoder::default()`, 0 to −1.4 ms from lower `pending` L3 occupancy (41→15 MB cap) & −30.6 M `Dw` | **−16 to −22 MiB** |
| **`wikidata.bz2` (×1)** | **−1.5 to −3.0 ms** (`0.918–0.959×`) | Fixed per-call terms dominate (same −0.6 ms drop, −0.3 ms spawns, −0.4 ms parallel init, −0.3 ms kernel faults) | **−10 to −15 MiB** |
| **`runt-storm.bz2`** | **−2.0 to −5.0 ms** | Same fixed savings + eliminates runt-induced window dilution | **−12 to −16 MiB** |
| **`A2 + M1AB_O16` on ×4** | Expect **super-additive** vs `M1AB_O16` alone | A2 removes `Program::tape` memset + `s.ll` swap churn; `M1AB_O16` caps `liveO` at 16 and eliminates 9 spawns + serial `Decoder` init | — |

**Failure / falsification rule for i9 qualification:**
- **STOP `M1AB_O16`** if `wikidata-x4` paired 95% CI upper bound > `1.005` or `wikidata` ×1 > `1.005` or any guard (`text`, `runs`, `random`, `records`) > `1.02` or peak RSS rises.
- **Note on the remaining ~38–40 ms to 83.88 ms:** `M1AB_O16` attacks the **serial gap + scratch/pending L3 occupancy** (~2–4 ms). Reaching `83.88 ms` requires stacking orthogonal reductions across the **+19.5 ms concurrency tax** (worker working-set overlays `O1-O4` / #3936, `A2` / #4104, smaller walk table) and **+18.0 ms fresh-output / direct-route delta** (`H81/b2v9/LB64` / #4105/#4106, reduced per-block instructions).

---

## 6. Explicit Next Steps for Physical Qualification (no i9 dispatch executed here)

1. **Apply & wire production path:** wire `attempt_single_scope_with_stats` into `budget::attempt_budget` (preserving `attempt_within`'s clamped growth fallback when `try_zeroed(pre_cap)` fails or `cap > pre_cap`), keeping `patches/m1ab_o16.patch` free of `unsafe` and free of `A2` changes.
2. **Independent peer review:** verify deadlock freedom of `waiters`-gated `Condvar` transitions (`cancel`, `st.need`, `front == len`, `Plan(front)`, `Finish(is_open)`), verify `bomb-tiny-span` growth path under `attempt_budget`, and verify `cargo test --lib` + Miri on `demand_zero`.
3. **Register one 2×2 cooperative i9 recipe** (owner/queue authorized): arms `base` (`29ce1ebc`), `A2` (`#4104`), `M1AB_O16`, and `A2 + M1AB_O16` on `wikidata-x4`, `wikidata` ×1, `runt-storm`, `1,200 distinct blocks`, `text`, `runs`, `random`, `records` at 10 and 20 unpinned threads, recording `api_s`, `cpu_s`, `sys_s`, `minflt`, `VmHWM`, `uncore_imc` R/W, and `STALLS_L3_MISS`.
4. **If `O=16` clears cleanly with zero idle regression**, optionally include `O=12` as a single exploratory arm in the same run (not separately).

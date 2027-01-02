# Investigation Log: `decoder-composition--inmem-high-concurrency-delivery`

- **Started:** 2027-01-01 22:57 UTC (60m reassessment: 23:57 UTC; 90m diminishing-returns limit: 00:27 UTC)
- **Lease:** `decoder-composition--inmem-high-concurrency-delivery` (session `bc9b2f752d2b`), branch `research/inmem-high-concurrency-delivery`
- **Base commit (`origin/master`):** `272decc75e261166d70fc02a908b8c4007b56795` (includes `#4258` at `c83763d5a`, `#4268` at `a5d193ecd`, 0.5.43 opened at `0f327077b`)
- **Published baseline (`v0.5.42`):** `139e39d32f452fc86df4fcc0b93f2b9b2301da32`
- **Prior frozen evidence drawn on:**
  - `#4243` / `#4255` LOSS (`frontier/deltas/2027-01-01-inmem-lent-delivery-readback.md`): at 10T on i9, joined front end cut CPU 11% (1,004 -> 895 ms on x4) but wall stayed flat (0.986 lent, 1.001 Read); `json-x16` regressed +2.8% lent / +4.7% Read at 10T; `pattern` regressed +4.3..4.8% at 2T; `records` RSS +3.1 MiB at 2T.
  - `#4264` diagnostic (`frontier/deltas/2027-01-01-wait-reasons.md`): at 10T on i9, 94% [92, 96] of candidate's +78 ms added idle time was workers stopped at the window with front block already finished and unread. Caller hash rose from 85.5 ms (`0.5.42`) to 96.2 ms (`#4243`) and to 112 ms in both under `both limits x4`. With endpoint-touch (`ends`), `#4243` reached 87.9 ms (9.5 GB/s, 0.915 [0.900, 0.933]).
  - `#4258` PASS (`frontier/deltas/2027-01-01-inmem-low-threads.md`): joined front end on `JOINED_ON_CORES = 3..=4` only; DO NOT duplicate or modify `#4258`'s low-worker behaviour.
  - `#4268` / `#4269`: busy-neighbours / cache-or-traffic handle decode-worker processor-cost inflation; do not repeat.
  - `v0.5.42` calibration (`recal_driver`, cited in `#4243`): caller `step_by(64)` ran at 58.4 GB/s (IPC 0.504, 14.37 ms) in `stream` vs 16.3 GB/s (IPC 0.117, 51.40 ms, 96.5% BE-bound) in `memory` (`+37.03 ms` DRAM-eviction stall on main).
- **VM hardware:** 4 vCPUs (Intel Xeon Skylake-SP/Cascade Lake @ 2.0 GHz, AVX-512), 2 MiB L2 per pair, 38.5 MiB shared L3, no hardware PMU. Valgrind Cachegrind available for deterministic i9-sized cache simulation (`--I1=32768,8,64 --D1=32768,8,64 --LL=20971520,16,64` and scaled LL).

## Initial Hypotheses & Frozen Diagnostic Plan (before local measurements)

1. **H1 (Run-ahead / cold-consumer cache-eviction attractor):**
   - `par_fused` allows `window = 4 * cores` (40 blocks at 10T), `floor = cores + 4` (14 blocks), `READY_BYTE_CAP = 32 MiB`, `free_cap = 40`.
   - At 10T on the 20 MiB L3 i9, faster workers (`joined::Front`) keep the unread queue pinned near 20–32 MiB. Unread output buffers are evicted to DRAM before the caller hashes them, dropping consumer rate from L3 speed (~15–30 GB/s) to DRAM speed (~7.5–8.5 GB/s), which is slower than the 9.5 GB/s workers—locking the pool into a self-sustaining cold-DRAM attractor.
   - **Falsifier:** Measure (a) standalone consumer bandwidth across L1/L2/L3/DRAM under active decode contention, (b) real-hardware queue-depth sweep across this VM's 38.5 MiB L3 boundary, and (c) Cachegrind `DLmr`/`DLmw` per function (`Hash::update` vs `OpenCells`) under i9 20 MiB LL and scaled LL.

2. **H2 (Why naive cap tightening starved workers in `#4243`'s `cap_sweep.json`):**
   - Shrinking `WINDOW_PER_CORE` (block count) stalls workers whenever tiny blocks (< 100 B; 792 of 1,724 blocks in Wikidata x4) fill the block window behind one large block, even when unread bytes are tiny.
   - Moreover, `can_claim` does not distinguish `front block READY` (caller busy consuming—piling up more output only evicts L3!) from `front block IN FLIGHT` (caller will stall if workers stop!).
   - Also, `PoolRead::read()` holds `cur` (up to 900 KiB) un-recycled while the caller processes `buf[..n]`, and `Lent::next()` recycles and takes in separate lock acquisitions.

3. **H3 (Why `json-x16` regressed +2.8..4.7% at 10T in `#4243`):**
   - In `#4243`, `Front::read` ran unconditionally on all blocks (including 128/144 blocks of `json-x16` that `invert_joined` declines) AND contended on a shared `Shelf` mutex + scan barrier.
   - **Falsifier:** Measure `json-x16` CPU, Ir, and wall time comparing `0.5.42` vs `joined::Front` (lazy per-thread, no shelf/barrier) vs `joined::Front` with early refusal / skip.

4. **H4 (Output buffer lifetime vs worker occupancy mechanisms to design & screen):**
   - Candidate structural mechanisms (to be priced and screened independently, never merely tuning constants or hardcoding worker counts):
     - **M1 (Frontier-aware byte-budgeted admission / output-proximity backpressure):** decouple block-count window (large enough for tiny blocks) from unread-output byte budget; distinguish `front_ready` vs `front_inflight` so workers never pile up cold unread buffers past the cache-residency horizon while `front` is already ready for the caller, yet still maintain full occupancy during head-of-line decode stalls.
     - **M2 (Two-phase / deferred output materialization OR buffer-token gating before `take_buf`):** allow workers to finish front-end + BWT construction ahead when `ready_bytes` is at budget, gating only the 900 KiB output buffer materialization (`take_buf` + `walk_settle`) close to the consumption frontier—keeping output buffers L3-resident while keeping workers busy! (Must price whether holding pre-output state hurts L3 or helps!)
     - **M3 (Immediate recycle on `Read::read` + fused recycle/take + bounded hot-ring `free`):** recycle `cur` immediately when `Read::read` drains a block (before returning to caller's hash/consumer) and fuse `recycle + try_take` in one lock acquisition.
     - **M4 (High-concurrency `joined::Front` without `#4243`'s `json-x16`/`pattern`/RSS regressions):** extend `#4258`'s clean lazy per-thread `joined::Front` (no scan barrier, no shared shelf, lazy build, `< 4 MiB` solo scan) with an intrinsic per-block guard for declined blocks (`json-x16`) + frontier-proximity delivery!

## Append-Only Experimental Entries

### Entry 1 (2027-01-01 23:09 UTC) — Consumer Cache-Tier Microbenchmark (`consumer-bench`)
- **Pin:** `272decc7` (`origin/master`), default release build (`rustc 1.99.1`), 4-vCPU Xeon VM.
- **Command:** `inmem-hc-probe consumer-bench <SIZE_KIB> 256 <0|3> [corpora/wikidata.bz2]`
- **Result (256 MiB streamed per cell):**
  - Solo `AbHash`: 32 KiB–4 MiB = **14.32–15.17 GB/s** (17.7–18.7 ms); 8 MiB = 13.12 GB/s; 16 MiB = 11.80 GB/s; 32–131 MiB = **7.27–7.84 GB/s** (34.2–36.9 ms).
  - **Beside 3 active bzip2 decoding threads** (`noise=3`):
    - 32 KiB–4 MiB: **14.25–15.18 GB/s** (17.7–18.8 ms, **zero degradation**).
    - 8 MiB: **10.92 GB/s** (24.6 ms).
    - **16–131 MiB: 6.51–7.19 GB/s (37.3–41.2 ms — 2.19× slower, `hash_cpu_ms ≈ hash_ms`, 100% on-core stalls!)**.
  - `copy(4 MiB) + AbHash` beside 3 decoders: 32 KiB–1 MiB = **8.47–10.52 GB/s**; 4 MiB = **7.98 GB/s**; 16–64 MiB = **4.90–5.68 GB/s**.
  - Byte-wise `JsonScan`: compute-bound at **0.29–0.31 GB/s** (insensitive to L3; adding fast SWAR newline+quote consumer `lent-swar-nl` for realistic high-rate downstream scan).

### Entry 2 (2027-01-01 23:10 UTC) — Baseline Multi-Consumer Pricing (`master` `272decc7` / `v0.5.42` for `w >= 4`)
- **Validation:** `VALIDATE=1` exact hash match (`0bb184f44d120804` on `wikidata-x4`, `d8ef34d5d1890120` on `json-x16`).
- **`wikidata-x4` (838.8 MB, 1,724 blocks):**
  - `w=3` (`#4258`, `window=16`, joined front): `lent-hash` wall 343.7–348.3 ms, **`cons_cpu_ms` = 73.0–74.0 ms (11.4 GB/s)**, total CPU 1,355–1,367 ms, RSS 93.8 MiB; `lent-ends` wall 325.8–328.2 ms, CPU 1,287–1,290 ms; `read4m-hash` wall 356.9–371.7 ms, `cons_cpu_ms` 61.4 ms (hot copy buf), CPU 1,409–1,433 ms.
  - `w=4` (`0.5.42`, `window=20`, old front): `lent-hash` wall 503.9–509.9 ms, **`cons_cpu_ms` = 87.6–96.5 ms (9.1 GB/s)**, CPU 1,772–1,793 ms.
  - `w=9` (`0.5.42`, `window=40`, `cap=32MiB`): `lent-hash` wall 560.3–582.5 ms, **`cons_cpu_ms` = 114.2–114.7 ms (7.3 GB/s — +41 ms on-core stall vs w=3!)**, CPU 1,917–1,924 ms, RSS 109.5 MiB; `read4m-hash` wall 651.9–686.7 ms, RSS 118.3 MiB.
  - `w=19` (`0.5.42`, `window=80`): `lent-hash` wall 724.7–769.5 ms, `cons_cpu_ms` = **116.9–120.5 ms**, RSS **163.6 MiB** (`flt` 25,931).
- **`json-x16` (128.0 MB, 144 blocks):**
  - `w=3` (`#4258`): `lent-hash` wall 101.0–106.7 ms, `cons_cpu_ms` **11.1–11.7 ms**, CPU **400–414 ms**, RSS 42.7 MiB.
  - `w=4` (`0.5.42`): `lent-hash` wall 109.3–110.5 ms, `cons_cpu_ms` **14.1–14.7 ms**, CPU **425–426 ms**, RSS 52.8 MiB.
  - `w=9` (`0.5.42`): `lent-hash` wall 126.4–127.0 ms, `cons_cpu_ms` **20.0–21.3 ms (+80% slower hash!)**, CPU **486–487 ms**, RSS **108.8 MiB**.

### Entry 3 (2027-01-01 23:12 UTC) — Cachegrind i9-Sized LL Falsification (`wd-dist-64b`, 42.3 MB = 660,937 cache lines)
- **Command:** `valgrind --tool=cachegrind --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=<4M|16M>,16,64`
- **Results (`LL = 16 MiB`, closest power-of-2 to i9-10900K's 20 MiB L3):**
  - `w=3` (`window=16`, `#4258`): `Ir` 714.1M, total `DLmr` 340,690, **`AbHash::update` `DLmr` = 203,745 / 661,094 (30.8% L3 miss rate, 59.8% of all `DLmr`)**, total `DLmw` 827,658.
  - `w=9` (`window=40`, `0.5.42`): `Ir` 891.8M (+24.9%), total `DLmr` 813,027 (+139%), **`AbHash::update` `DLmr` = 660,959 / 661,083 (99.98% L3 miss rate — 81.3% of ALL `DLmr` in the process!)**, total `DLmw` 1,042,469 (+26.0%).
- **Results (`LL = 4 MiB`):**
  - `w=3`: `AbHash::update` `DLmr` = 646,393 / 661,081 (97.8%).
  - `w=9`: `AbHash::update` `DLmr` = 660,968 / 661,066 (99.99%).
- **Verdict on H1:** Cache-residency hypothesis **CONFIRMED** by deterministic hardware cache simulation AND real-hardware consumer timing. At 10-thread pool geometry (`window=40, cap=32MiB`), 99.98% of consumer reads miss 16 MiB L3.

### Frozen Forecasts Before Testing Candidate Mechanisms (2027-01-01 23:14 UTC)
- **M1a (Frontier-proximity claim-time admission):** decouple block `window` (`max(4*cores, 64)`) from L3-derived ready-byte budget `B_hot` (no `ahead < floor` bypass when `results[base].is_some()`; allow `B_hol = 2 * B_hot` when `results[base].is_none()`; tight `free_cap`; targeted `notify_one`).
  - *Forecast:* Cachegrind `LL=16M` `w=9` `AbHash::update` `DLmr` drops from `660,959` (99.98%) to `< 150,000` (< 23%); VM `w=9` `wikidata-x4` `cons_cpu_ms` drops from `114.5 ms` to `~68–80 ms`; `rss_kib` drops `~15–25 MiB` at `w=9` and `~40–60 MiB` at `w=19`; `lent-ends` stays within ±2% (no worker starvation).
- **M1b (Two-phase output-token gating inside `take_buf(i, rows)` + strict lowest-index frontier wakeup):** workers finish Phase 1 (Huffman + MTF/ranks + Open table build) freely up to `window`; `take_buf(i, rows)` gates Phase-2 output materialization for `i > base && rows >= POOLED_FROM && ready_bytes >= B_hot`, waking lowest-index `i` first upon `try_take` buffer recycle.
  - *Forecast:* Cachegrind `LL=16M` `w=9` `AbHash::update` `DLmr` drops to `< 100,000` (< 15%) with even lower output buffer lifetime `age_us` and zero Phase-1 head-of-line stalls; must check whether holding Phase-1 tables across waiting workers increases `OpenCells` `DLmr` or RSS vs M1a.
- **M2 (Immediate recycle in `PoolRead::read()` + fused `recycle_and_take` in `Lent::next()`):**
  - *Forecast:* Cuts `main` mutex acquisitions by 50%, returns hot 900 KiB buffer before caller hashes `Read` slice, reduces live output buffers by 1 on `Read`.
- **M3 (Clean high-concurrency `joined::Front` at `cores >= 5`, preserving `#4258` untouched at `cores <= 4`):**
  - *Forecast:* Cuts `wikidata-x4` decode CPU by ~11–14% at `w >= 4`; must verify `json-x16` wall/CPU/RSS and `pattern`/`records` guards (and add intrinsic per-block guard if `json-x16` shows waste).
  - *Composed i9-10900K 10T forecast (M1 + M2 + M3 on `wikidata-x4`, `lent-hash`):* 86–92 ms (**9.1–9.7 GB/s** with full-byte hashing), vs `0.5.42` 109.4 ms (7.67 GB/s) and `#4243` 104.9 ms (8.00 GB/s).

### Entry 4 (2027-01-01 23:24–23:48 UTC) — Controlled Mechanism Ablations & Falsifications
- **Method:** Independent feature flags (`m1a`, `m1b`, `m1c`, `m1d`, `m1p`, `m2`, `m3`) with `PAR_FUSED_DIAG=1` (measuring `peak_ready_kib`, `mean_ready_kib`, `mean_age_us`, `w_claim_unread_ms`, `w_claim_unfin_ms`, `w_front_ms`, `main_dec`, `wrk_dec`, `pool_hits`, `pool_misses`) and unconfounded Cachegrind (`PAR_FUSED_MAIN_NO_DEC=1` so `wrk_dec=100%, main_dec=0`, `--LL=16777216,16,64`).
- **Falsified / rejected mechanisms (STOP):**
  1. **`m1b` (two-phase output-token gating inside `take_buf` with `!earlier_waiting`):** Serialized Phase-2 workers behind lowest-index waiters (`w_front_ms` 738 ms, `sys_ms` 179–220 ms, `busy` dropped to 2.29–2.37). **Falsified.**
  2. **`m1p` (`notify_one()` when `next_front_ready`):** Left sleeping workers parked across bursts of tiny blocks, dropping `delay200` `busy` from 2.87 to 2.33 (wall 649 → 810 ms) and tripling `w_claim_unfin_ms` at `w=9`. **Falsified.**
  3. **`m1a` at tight 4 MiB cap (bang-bang `ready_bytes < 4 MiB` without in-flight accounting):** Triggered sawtooth all-stop waves under `CALLER_DELAY_US=200` (wall 723 → 794 ms, `main_dec` 201 → 273, `peak_ready_kib` spikes to 16.7 MiB). **Superseded.**
  4. **`m1c` (full-weight `ready_bytes + in_flight * avg < budget` in both `front_ready` and `!front_ready` states, with `free_cap` uncapped by stock window):**
     - Eliminated the `m1a` sawtooth and cut `LL=16M` `json-x16` `AbHash DLmr` by −91.7% (1,999,946 → 165,836) and `DLmw` by −37.7% (1,766,861 → 1,100,279), and `wd-dist-64b` `AbHash DLmr` by −64.8% (660,714 → 232,286).
     - **Two flaws caught by paired screening (`w=9` `json-x16` and `w=3` `wikidata`):**
       - Charging full `in_flight * 889 KiB` even when `!front_ready` parked active workers behind preempted Phase-1 threads (`w_claim_unfin_ms` = 100–179 ms on `json-w9-hash`, `w_front_ms` = 5.5–11.9 ms, `busy` dropped 3.42 → 2.54, wall regressed +5.8..+11.0% on `json-w9-hash`).
       - Allowing `free_cap` to exceed `stock_window` (`4 * cores`) grew `wd-w3-hash` RSS from 34.4 MiB to 39.4–42.9 MiB.
     - **Superseded by `m1d`.**
- **L3 budget sensitivity (`LL=16M` Cachegrind):** `10 MiB` overshot the 16 MiB LL knee (`wd-dist-64b` `DLmw` jumped from 989,833 at 8 MiB to 1,352,452 at 10 MiB; `AbHash DLmr` jumped from 232,286 to 480,987). Clamping `hot_cap = (l3 * 2 / 5).clamp(4 MiB, 8 MiB)` sets `8 MiB` on both 20 MiB desktop L3 (i9-10900K) and 38.5 MiB server L3 while scaling proportionally down on smaller L3 caches.

### Entry 5 (2027-01-01 23:49 UTC) — Incident & Bug Fix Note
- During early `m2` testing, a draft `PoolRead::recycle_if_drained()` reset `self.at = 0` unconditionally even when `recycle_cur()` declined to clear `self.cur`, causing an infinite loop on `read4m-hash` under `MODE=stock` (`task-204`). Fixed immediately by returning `bool` from `Lent::recycle_cur()` and resetting `self.at = 0` only when `true`.
- At 23:49 UTC, a `ps` check discovered one orphaned `inmem-hc-probe` process (`pid 40602`) left behind by that cancelled `task-204`, consuming 1 vCPU (~25% of the 4-vCPU VM) during earlier exploratory sweeps (`task-259`, `task-296`, `task-312`). Process `40602` was immediately terminated (`kill -9`) and confirmed gone before the clean `m1d` confirmation (Entry 6) and all final D/J paired screening runs. (Note: Cachegrind runs are deterministic instruction/cache counts unaffected by host CPU load.)

### Entry 6 (2027-01-01 23:50–23:52 UTC) — Frontier-Split L3-Bounded Admission (`m1d + m2 + m3`): Clean VM & Cachegrind Proof
- **Mechanism (`m1d + m2 + m3`):**
  1. **Frontier-split L3-bounded admission:**
     - `hot_cap = (l3 * 2 / 5).clamp(4 MiB, 8 MiB)`, `hol_cap = (hot_cap * 2).min(32 MiB)`.
     - `stock_window = (4 * cores).max(4)`, `window = stock_window.max(64)` (decouples tiny-block runs from byte throttling), `free_cap = ((hot_cap / 512 KiB) + 2).min(stock_window).max(4)` (never exceeds stock retention at `cores <= 4`, caps idle pool at 18 buffers at `cores = 10..20`).
     - In `can_claim`: when `front_ready` (`results[base].is_some()`), admit iff `ready_bytes + in_flight * (avg_block_bytes / 2) < hot_cap` (smooth half-weight Phase-2 projection prevents overshoot waves); when `!front_ready`, admit iff `ready_bytes < hol_cap` (zero `in_flight` throttling during head-of-line stalls). Panic-safe `ClaimGuard` maintains `in_flight`.
  2. **Fused ordered handover & eager `Read` recycle (`m2`):** `try_take(i, spent)` recycles previous buffer and claims next in one mutex acquisition with off-lock drops; `PoolRead::recycle_if_drained()` recycles drained buffers before returning from `Read::read`.
  3. **High-concurrency lazy `joined::Front` (`m3`):** `JOINED_FROM_CORES = 3` preserves `#4258`'s `3..=4` low-worker behaviour and `SCANNED_ALONE = 4 MiB` guard while extending lazy per-thread `joined::Front` to `cores >= 5`.
- **Clean-VM 5-round paired results (`probe-stock-D` vs `m1d,m2,m3` at `hot_cap = 8 MiB`, exact hashes verified):**
  - `wikidata-x4` `w=9` `lent-hash`: wall **524.0 ms (−12.7% vs 600.0 ms)**, CPU **1,654.3 ms (−18.2% vs 2,022.6 ms)**, `cons_cpu` 113.5 vs 123.0 ms.
  - `wikidata-x4` `w=9` `lent-ends`: wall **441.9 ms (−16.0% vs 525.9 ms)**, CPU **1,504.9 ms (−16.5% vs 1,801.8 ms)**, `busy` 3.41 vs 3.46 (no occupancy loss).
  - `wikidata-x4` `w=9` `read4m-hash`: wall **529.6 ms (−9.4% vs 584.6 ms)**, CPU **1,668.4 ms (−18.8% vs 2,054.2 ms)**.
  - `json-x16` `w=9` `lent-ends`: wall **125.1 ms (−1.7% vs 127.3 ms)**, CPU **458.6 ms (−5.3%)**, RSS **72.4 vs 75.4 MiB (−3.0 MiB)**.
  - `json-x16` `w=9` `lent-hash`: CPU **475.9 ms (−4.7% vs 499.3 ms)**, `cons_cpu` **16.1 vs 17.5 ms**, RSS **74.0 vs 75.2 MiB (−1.2 MiB)**; wall 136.2 vs 129.6 ms (+5.1% on 2.5× oversubscribed 4-vCPU VM due to CFS preemption during `main` cooperative decode, `w_claim_unfin_ms = 0`, `w_front_ms = 0.3 ms`).
  - `wikidata-x4` `w=3` pinned `0-3` `CALLER_DELAY_US=200`: wall **485.9 ms (−8.1% vs 528.8 ms)**, CPU **1,764.2 ms (−2.3%)**, `busy` **3.68 vs 3.57**, RSS **91.4 vs 91.6 MiB**.
  - `wikidata` `w=3` pinned `0-3` (`#4258` low-worker check): wall **90.8 ms (−3.1% vs 93.8 ms)**, CPU **356.6 ms (−0.7%)**, `busy` 3.93 vs 3.91, RSS **34.1 vs 34.1 MiB (identical)**.
- **Deterministic Cachegrind `LL=16 MiB` proof (`PAR_FUSED_MAIN_NO_DEC=1`, `w=9`, `wrk_dec=100%`):**
  - `wd-dist-64b` (42.3 MB = 661k cache lines): `Ir` **720.5M (−19.2% vs 891.8M)**, total `DLmr` **468,658 (−41.4% vs 800,147)**, `AbHash::update` `DLmr` **324,444 (−50.9% vs 660,714 [99.95%])**, `pool_misses` **11 vs 25**, `w_claim_unfin_ms = 0.000 ms`, `peak_ready_kib = 8,789 KiB`, `mean_ready_kib = 5,782 KiB`.
  - `json-x16` (128.0 MB = 2.00M cache lines): `Ir` **2,777.7M (−5.1% vs 2,928.4M)**, total `LLd misses` **2,522,293 (−38.0% vs 4,067,852)**, `DLmr` **893,283 (−61.2% vs 2,300,991)**, `AbHash::update` `DLmr` **560,761 (−72.0% vs 1,999,946 [99.99%])**, `DLmw` **1,629,010 (−7.8% vs 1,766,861 stock, −14.3% vs 1,900,542 `m3`-alone)**, `pool_misses` **11 vs 39**, `w_claim_unfin_ms = 0.000 ms`, `peak_ready_kib = 8,691 KiB`.

### Entry 7 (2027-01-01 23:57–2027-01-02 00:16 UTC) — 60-Minute Reassessment, `147a2084a` Refinement & Full 146-Cell D/J Paired Screen
- **60-minute reassessment (23:57 UTC):** Credible, counter-backed mechanism confirmed across both real-hardware timing and deterministic 16 MiB Cachegrind simulation. Committed clean initial candidate `792422b36`, passed all 34 unit/integration tests + `--no-default-features` zero-warning check. Decided to **continue** into full D/J screening and targeted `json-x16` refinement within the 90-minute limit (00:27 UTC).
- **Refinement (`792422b36` -> `147a2084ada26f1076aa822beb01df2552595cae`):**
  - Partial D-layout screen of `792422b36` showed strong Wikidata gains (`wikidata-x4` `w=9` `lent-hash` 0.843, `lent-ends` 0.818, `read4m-hash` 0.893, `lent-json` 0.875) but flagged `json-x16` `w=9` (+7.6% `lent-hash`, +11.2% `lent-ends`, `busy` 3.53 vs 3.82) caused by half-weight `in_flight` subtraction leaving only 4 ready blocks on 889 KiB blocks plus `read_joined` building unused rank queues on 128/144 declined blocks.
  - Simplified `can_claim` to pure frontier-split L3 byte budget (`ready_bytes < hot_cap` when `front_ready`, `ready_bytes < hol_cap` when `!front_ready`, removing `in_flight`/`ClaimGuard`/`avg_block_bytes` complexity) and added intrinsic per-thread decline backoff (`b.max_len >= 65_536`, 2 consecutive `invert_joined` declines -> skip `read_joined` for 8 blocks before re-probing).
  - Head-to-head D check (`cand2` vs `cand1`): cut `json-w9-hash` (+9.4% -> +4.9%, CPU −2.3%, RSS −9.0 MiB), `json-w9-ends` (+7.6% -> +3.3%, RSS −8.8 MiB), improved `wdx4-w9-ends` (−16.2% -> −18.1%, `busy` 3.59 > stock 3.49) and `wdx4-w9-r4m` (−6.4% -> −7.0%).
- **Full 146-cell paired D & JCC32 screen on exact `147a2084a` vs `272decc75` (`screen.tsv`, exact output bytes & hashes verified on all 146 cells):**
  - **`wikidata-x4` `w=9` (5 paired rounds each, D & J pooled):**
    - `lent-hash`: D 0.8587, J 0.8509 [0.820, 0.883], **pooled wall 0.8548 (−14.5%), CPU 0.8419 (−15.8%)**, RSS +9.8 / +7.7 MiB.
    - `lent-ends`: D 0.8065 [0.737, 0.882], J 0.8002 [0.749, 0.855], **pooled wall 0.8033 (−19.7%), CPU 0.8338 (−16.6%)**.
    - `lent-swar-nl`: D 0.8995 [0.849, 0.953], J 0.9047 [0.830, 0.986], **pooled wall 0.9021 (−9.8%), CPU 0.8535 (−14.6%)**.
    - `read4m-hash`: D 0.8894 [0.825, 0.959], J 0.8747 [0.821, 0.932], **pooled wall 0.8820 (−11.8%), CPU 0.8411 (−15.9%)**.
    - `read64k-hash`: D 0.8896, J 0.8751 [0.795, 0.963], **pooled wall 0.8823 (−11.8%), CPU 0.8399 (−16.0%)**.
  - **`wikidata` (x1) `w=9` (5 paired rounds, D & J pooled):** `lent-hash` **0.8744** (CPU 0.8466), `lent-ends` **0.8321**, `lent-swar-nl` **0.8762**, `read4m-hash` **0.8326**, `read64k-hash` **0.8647**, `lent-json` **0.9833** (D 0.9076 [0.824, 1.000], J 1.0654).
  - **`wd-dist-431b` (distinct corpus, `w=9`, 5 paired rounds):** `lent-hash` **0.9283** (D 0.8862 [0.856, 0.918], J 0.9723, CPU **0.8643**), `lent-ends` **0.8897**, `read4m-hash` **0.9323** (CPU **0.8438**).
  - **Caller-delay stress (`CALLER_DELAY_US=200`):** `w=3` pinned `0-3` **0.9575** (D 0.9585, J 0.9566, RSS +0.0/+0.1 MiB); `w=9` unpinned **0.9834** (CPU **0.8664**).
  - **Worker sweep 1–20 (`wikidata` & `wikidata-x4`, 3 paired rounds, D & J pooled):**
    - `req=1, 2, 4`: neutral to faster (`0.958–1.014`, RSS neutral; `wikidata-x4 req=3` 0.9933, `req=4` 0.9807).
    - `req=5, 8, 10, 12, 16, 20`: **every high-worker cell faster in both D and J**: `5` 0.9055, `8` 0.8345, `10` 0.8744, `12` 0.8177, `16` 0.8900, `20` **0.8101** (CPU **0.7971**, RSS **−5.98 / −1.88 MiB**; `wikidata-x4 req=20` **0.8628**, CPU **0.8399**).
    - Public dispatch `req=10, 20` on 4-vCPU VM takes `StreamDecoder` fallback (1.0026 / 0.9713, confirming `Inner::Par` untouched).
  - **Guard corpora (11 corpora total, 3 paired rounds):** `pattern-gen`, `records`, `random`, `runs`, `onebyte`, `json-x16 (req=2, 4, 20)` neutral or faster (`json-x16 req=20` **0.9789 wall, −20.6 / −9.3 MiB RSS**).
  - **Explicit VM guardrail watch-items for physical i9 qualification:**
    1. `json-x16` `w=9` on 2.5× oversubscribed 4-vCPU VM: `lent-ends` 1.0103 (CPU 0.9851, RSS −6.9/−9.0 MiB), `lent-hash` 1.0605 (D 1.1004 [0.917, 1.321], J 1.0221 [0.949, 1.101], CPU 1.0043, RSS −6.0/−8.2 MiB), `read4m-hash` 1.0915 (CI crosses 1.0 in both D and J, RSS −10.0/−10.3 MiB), `lent-swar-nl` 1.1303 (CPU 1.0193, RSS −6.6/−10.9 MiB). Physical 10-core i9 (no oversubscription) is needed to resolve whether `hot_cap = 8 MiB` eliminates the oversubscribed `busy` dip and exposes the −72% `AbHash DLmr` / −38% `LLd` miss reduction.
    2. `wikidata-x4` `w=9` RSS delta (+7.7 to +13.7 MiB from lazy per-thread `Joined` scratch across 9 workers; flips to −1.0 to −6.0 MiB at `w=19` where `free_cap = 18` bounds recycled buffers).
- **Disposition (00:17 UTC, within 90m limit):** **Independently review** exact candidate `147a2084ada26f1076aa822beb01df2552595cae` on PR; **no i9 workstation queue row added**; release `0.5.43` (`#4267`) untouched.




### Entry 8 (2027-01-02 01:08–02:02 UTC): Resolving Ten-Worker RSS & JSON Watch-Items, Worker-Curve Cache Admission, and Physical i9 Qualification Kit (`9358730e4`)

- **Goal:** Eliminate both PR #4271 (`147a2084a`) watch-items (ten-worker RSS `+7.7..+13.7 MiB` and `json-x16` `w=9` slowdown `+1..+13%`), verify cache admission across the 1–20 worker curve, preserve `#4258` low-worker gains, and prepare the physical i9 qualification kit (`bench-inmem-high-concurrency-i9`) for execution after `0.5.43` release work and independent exact-head review.
- **Root causes diagnosed & fixed (commits `563afb421` + merge `075f22f96` + `9358730e4` on latest `origin/master` `66b7e2799`):**
  1. **Ten-worker RSS duplication & buffer-churn page faults:**
     - `Joined` previously allocated a separate `j.words` (512 KiB × 10 threads = +5.1 MiB) and separate `j.ranks` + `j.queues` (~1.9 MiB × 10 threads), duplicating `Scratch::settled` on fallback blocks. Under `#[cfg(feature = "settled-ranks")]` (default), `Joined` now shares `Scratch::settled` (`ranks`, `queues`, `refused`) and calls `OpenCells::invert_ranks` (which reuses `queues[used..]` in-place as the word tape; `run_ranks_with_words`/`invert_ranks_with_words` gated behind `not(feature = "settled-ranks")` for zero warnings).
     - Raising `window` to `64` during `!front_ready` while capping `free_cap = 18` caused `take_buf` to allocate up to 33–64 output buffers and drop excess buffers above 18 (`munmap`/`mmap` churn: minor faults jumped `12k -> 26k` on `wdx4-w9`). Matching `free_cap = stock_window` (`4 * cores`) and bounding full-size `!front_ready` lookahead to `stock_window` eliminated buffer churn (`flt 12,029 -> 12,196`) and dropped `wikidata-x4` `w=9` RSS delta to **`-0.05 / +0.86 MiB`**.
  2. **`json-x16` slowdown (at both `w=3` and `w=9`):**
     - `147a2084a`'s `joined_skip` skipped `read_joined` (the fast AVX2 Huffman lane), forcing `json-x16` onto the slower scalar `read_item_compact_with_scratch` (adding +7–10% CPU even at `w=3`!). Furthermore, when `invert_joined` declined, fallback `decode_owned` ran `queue_ranks` (`try_front`) a second time on the same declined block.
     - Fixed by keeping `read_joined`'s fast AVX2 Huffman lane active on 100% of blocks, skipping only `invert_joined` for 14 blocks after 2 consecutive full-size declines (`PAUSE = 2, RESUME = 16`), calling `crate::decode_owned_without_ranks` on declined/skipped blocks (zero double `try_front`), and tracking `State::caller_decoding` so cooperative caller decodes do not trigger `front_ready` throttling of background workers.
  3. **Falsified intermediate variant (`cand5`, commit `075f22f96` — STOP on Cachegrind):**
     - Adding a `trickle = cores / 2` active-worker floor up to `hol_cap = 24 MiB` improved VM `wdx4` busy slightly, but deterministic Cachegrind (`LL = 16 MiB`) across `w = 3, 9, 19` immediately falsified it: at `w = 9` (`trickle = 5`) and `w = 19` (`trickle = 10`), trickle workers pumped `ready_bytes` past 16 MiB to `hol_cap = 24 MiB`, dropping `wd-dist-64b` `AbHash DLmr` savings to **0.0%** (`660,960` vs `660,954`) and worsening `json-x16 w=3` `AbHash DLmr` (`148k -> 304k`).
     - **Repair (`9358730e4`):** removed `trickle` and restored strict `ready_bytes < hot_cap` (`8 MiB`) when `front_ready` and `hol_cap = 2 * hot_cap` (`16 MiB`, bounded by `stock_window`) when `!front_ready`.
- **Cache admission verified across the worker curve (`LL = 16 MiB`, `9358730e4` vs `66b7e2799`, `lent-hash`):**
  - Default Valgrind scheduler (`cg6`):
    - `wd-dist-64b`: `w=3` `AbHash DLmr = 0` (`TOTAL DLmr 98.3k -> 97.0k`); `w=9` `AbHash DLmr = 222,885` (−66.3% below 100%-miss `660,960`, `Ir 865M -> 783M`); `w=19` `Ir 898M -> 728M` (−18.9%), `AbHash DLmr 661k -> 594k` (−10.1%), `TOTAL DLmr 818k -> 742k` (−9.3%).
    - `json-x16`: `w=3` `AbHash DLmr 231k -> 102k` (**−55.7%**), `TOTAL DLmr 496k -> 261k` (**−47.3%**), `DLmw 586k -> 497k` (**−15.1%**); `w=19` `AbHash DLmr 1,410k -> 356k` (**−74.8%**), `TOTAL DLmr 1,690k -> 628k` (**−62.8%**), `DLmw 1,611k -> 881k` (**−45.3%**).
  - Fair-scheduled Valgrind (`--fair-sched=yes`, simulating concurrent multi-worker interleaving):
    - `wd-dist-64b`: `w=3` `TOTAL DLmr 304k -> 277k` (**−9.1%**), `AbHash DLmr 131k -> 116k` (**−11.8%**); `w=9` `Ir 852M -> 725M` (**−14.9%**), `TOTAL DLmr 1,360k -> 1,113k` (**−18.2%**), `DLmw 2,421k -> 2,272k` (**−6.2%**); `w=19` `Ir 874M -> 746M` (**−14.6%**), `TOTAL DLmr 2,320k -> 1,956k` (**−15.7%**), `AbHash DLmr 659k -> 611k` (**−7.2%**).
    - `json-x16`: `w=3` `DLmw 608k -> 530k` (**−12.8%**), `AbHash` 99.9% L3 hit; `w=9` `Ir 2,922M -> 2,811M` (**−3.8%**), `TOTAL DLmr 2,547k -> 2,474k` (**−2.9%**); `w=19` `Ir 2,951M -> 2,843M` (**−3.6%**), `TOTAL DLmr 5,020k -> 4,833k` (**−3.7%**).
- **148-cell paired D/J VM screen (`screen-v2.tsv`, `9358730e4` vs `66b7e2799`, 5 rounds/cell, 148/148 exact hashes, outside-timing validation):**
  - `wikidata-x4` `w=9`: `lent-hash` **0.8571** (D 0.8629, J 0.8514, CPU 0.8425, RSS **−0.05 / +0.86 MiB**); `lent-ends` **0.7799** (CPU 0.7978, RSS **−0.03 / −0.07 MiB**); `lent-swar-nl` **0.8438** (CPU 0.8065, RSS **−0.56 / −0.09 MiB**); `read4m-hash` **0.8606** (CPU 0.8290, RSS **−0.35 / +0.21 MiB**); `read64k-hash` **0.8708** (CPU 0.8324, RSS **−0.14 / −0.43 MiB**).
  - `wikidata` `w=9`: `lent-hash` **0.8596** (RSS **+0.27 / +0.98 MiB**), `read4m-hash` **0.8315**, `lent-json` **0.8097** (RSS −3.0/−1.9 MiB).
  - `wd-dist-431b` `w=9`: `lent-hash` **0.9150** (CPU 0.8657, RSS **−9.45 / −6.28 MiB**), `lent-ends` **0.8672** (RSS −2.2/−10.8 MiB).
  - `json-x16` `w=9` **(watch-item resolved!)**: `lent-hash` **0.9830** (CPU **0.9405**, RSS **−7.59 / −6.84 MiB**), `lent-ends` **0.9925** (CPU **0.9711**, RSS **−10.82 / −9.68 MiB**), `read4m-hash` **1.0107** (CPU **0.9557**, RSS **−7.27 / −11.98 MiB**), `lent-swar-nl` **1.0201** (CPU **0.9631**, RSS **−9.82 / −12.21 MiB**), `lent-json` **0.8296** (CPU **0.8680**, RSS **−12.87 / −13.79 MiB**); `json-x16` `w=3` **0.9410** (RSS −1.7/−4.3 MiB), `w=19` **0.9736** (CPU 0.9131, RSS **−10.9 / −16.1 MiB**).
  - `#4258` low-worker preservation: `wikidata-x4` `req=2 (0-1)` 0.9797, `req=3 (0-2)` 0.9858, `req=4 w=3 (0-3)` 0.9891 (RSS +0.07/+0.16 MiB); `wikidata` `req=4 w=3 (0-3)` 0.9798, `req=4 pub` 0.9803.
  - High-worker sweep (`req = 5..20`): every count faster in D and J (`req=5` 0.8378, `req=8` 0.8766, `req=10` 0.8596, `req=12` 0.8211, `req=16` 0.8920, `req=20` **0.8153** RSS −9.4/−7.8 MiB; `wikidata-x4 req=20` **0.7951** CPU 0.7831 RSS **−9.9 / −6.1 MiB**).
  - Guard transparency note: `pattern-gen` at `w=19` (20 threads) was 0.8945 wall (−10.6%) with +16.6/+23.1 MiB RSS (within the 64 MiB policy bound, caused by lazy `Front` + `Settled` on 20 threads vs stock's non-joined 20T path).
- **Physical i9 qualification kit prepared:** `research/composition-probes/inmem-high-concurrency-delivery/i9/{arms.py,child.sh,score.py,validate.py,wikidata-x4.made,json-x16.made}`, `bench/cooperative/bench-inmem-high-concurrency-i9.json`, `.just/inmem-high-concurrency-i9.just`, `Justfile`, `bench/ab-validation-inputs.json`. Pins `66b7e2799` vs `9358730e4` across 3, 6, 10, 20 unpinned threads, 10 files, 60 paired rounds, D & J layouts (`lent`) + D (`Read`), zero queue row added before independent exact-head review.

### Entry 9 (2027-01-02 03:16 UTC): Addressing Independent Review (`3529dd177e70b102`) Blocking Plan & CI Feedback

- **Independent review summary at `0a80d511b` (`3529dd177e70b102`):**
  - Decoder approved with zero remaining objections ("I have no remaining objection to the decoder"): confirmed `json-x16` repaired (`0.997` at 3w, `1.008` at 9w), confirmed limits no longer cost time (`0.956` wall / `0.969` CPU on `wikidata` over `272decc7` admission; withdrew demand for a 3rd build), confirmed memory level on `wikidata` (`64.4` vs `64.6 MiB`) and lower on `json-x16` (`80.2 -> 68.7 MiB`, 512 MB JSON `89.1 -> 80.9 MiB`), confirmed 1,179 mixed reads and 3,852 damaged files match `BzReader::parallel` with 415/415 library tests passing.
  - All three CI fixes already landed in `0f221702b` (`b5ea7637c` `Vec<u8>` annotation for `--features python`, `frontier/ledger.tsv` row for PR #4271, `Claim:` first line in PR body) and passed green on GitHub Actions (`rust`, `ledger`, `frontier/check`, `ab-recipe-validation`, `pre-commit`, `no-ai-attribution`, `fuzz-smoke`, `submit`, `occupancy`, `walk-stats`, `bench`, all OS/Python wheels).
- **Blocking plan changes applied (zero change to `src/`, keeping `b5ea7637c` intact for short re-review):**
  1. Expanded `bench-inmem-high-concurrency-i9` thread counts from `[3, 6, 10, 20]` to **`[2, 3, 13, 14, 10, 20]`** (adding `13` and `14` pinned one-per-core in `i9/child.sh` matching `inmem-low-threads`, dropping `6`, raising budget to 3 batches × 20 rounds = 60 rounds, `budget_seconds = 5400`, `investigation_budget_seconds = 5400`) so all four `#4258` counts are qualified directly alongside `10` and `20`.
  2. Added the requested **1.5% (`SMALL = 1.015`) margin** on low-count (`2, 3, 13, 14`) Wikidata cells where no gain is expected (`LOSS` if slower beyond noise by `> 1.5%`, `note` if within `<= 1.5%`), eliminating the ~1-in-3 multiple-testing false-positive risk across 16 neutral cells while keeping zero-tolerance slowdown guards on high-concurrency (`10, 20`) Wikidata.
  3. Corrected README/plan text to state accurately that admission and shared scratch apply at every count (`join = false` below 3 cores) and that the two-build run qualifies the combined change as a whole (not crediting the limits alone).

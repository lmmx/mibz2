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


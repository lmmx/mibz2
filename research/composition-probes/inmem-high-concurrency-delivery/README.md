# High-Concurrency In-Memory Delivery and Cache Lifetime (`inmem-high-concurrency-delivery`)

- **Investigation / Claim:** `decoder-composition--inmem-high-concurrency-delivery`
- **Branch / Exact Candidate Source SHA:** `research/inmem-high-concurrency-delivery` at `b5ea7637c303896b1799540e22b551772da8fa31` (identical runtime code to `9358730e4`; adds explicit `Vec<u8>` annotation in `#[cfg(test)]` for `--features python`; PR `#4271`)
- **Base (`origin/master`):** `66b7e2799e7786248da6f815b08188cbe3723860` (includes `#4258` low-worker joined front end at `c83763d5a` and all `0.5.43` release gates `#4272`)
- **Published Baseline (`v0.5.42`):** `139e39d32f452fc86df4fcc0b93f2b9b2301da32` (byte-identical to `66b7e2799` in `par_fused` for `cores >= 5`)
- **Physical Qualification Recipe:** `bench-inmem-high-concurrency-i9` (`bench/cooperative/bench-inmem-high-concurrency-i9.json`, `i9/{arms.py,child.sh,score.py,validate.py}`, `.just/inmem-high-concurrency-i9.just`)
- **Disposition:** **LOSS on the i9** (2 January 2027, one attempt, [readback/verdict.json](readback/verdict.json), [frontier/deltas/2027-01-02-inmem-high-concurrency-i9.md](../../../frontier/deltas/2027-01-02-inmem-high-concurrency-i9.md)). The source is not merged and stays at `b5ea7637c`. The forecasts and virtual-machine results below were written before that run.

## Problem & Root Cause (Pricing Output Lifetime and Cache Residency)

Prior frozen i9 evidence (`#4243`/`#4255` LOSS and `#4264` `wait-reasons` diagnostic) showed that extending `joined::Front` to 10 threads cut worker CPU by 11% (1,004 -> 895 ms on `wikidata-x4`) and pushed endpoint-touch (`lent-ends`) to 9.5 GB/s (87.9 ms), yet left full-byte hashing (`lent-hash`) flat (0.986x) and regressed `json-x16` (+2.8% lent, +4.7% `Read`) and `pattern` (+4.3..4.8% at 2T). Quadrupling both queue limits slowed hashing by a further 14–19 ms.

Controlled measurements here falsified competing explanations and established four mechanisms:

1. **Real-hardware consumer cache-residency cliff (`consumer-bench`, 256 MiB streamed beside 3 active bzip2 decoders on 4-vCPU Xeon VM):**
   - Exact `ab.rs` 4-lane `AbHash`: **14.25–15.18 GB/s** at 32 KiB–4 MiB (zero slowdown vs solo), **10.92 GB/s** at 8 MiB, and **6.51–7.19 GB/s (2.19× slower, `hash_cpu_ms ≈ hash_wall_ms` — 100% on-core stalls)** at 16–131 MiB.
   - `memcpy(4 MiB) + AbHash`: **8.47–10.52 GB/s** at ≤1 MiB, **7.98 GB/s** at 4 MiB, and **4.90–5.68 GB/s** at 16–64 MiB.
2. **Deterministic 16 MiB LL Cachegrind proof (`--LL=16777216,16,64`):**
   - In stock `v0.5.42` (`window = 40`, `floor = 14`, `READY_BYTE_CAP = 32 MiB`), unread decoded buffers pile up beyond L3 before the caller reads them: under unconfounded `wrk_dec = 100%` at `w = 9`, **`AbHash::update` suffers a 99.95% LL read miss rate on `wd-dist-64b` (660,714 / 661,016 lines — 82.6% of all process `DLmr`) and 99.99% on `json-x16` (1,999,946 / 2,000,100 lines — 86.9% of all `DLmr`)**.
3. **Why four intermediate designs were falsified (`LOG.md` Entries 4 & 8):**
   - **`m1b` (Falsified):** two-phase output-token gating inside `take_buf` with `!earlier_waiting` serialized Phase-2 workers (`w_front_ms = 738 ms`, `busy = 2.29`).
   - **`m1p` (Falsified):** `notify_one()` when `next_front_ready` starved tiny-block bursts (`delay200` 649 -> 810 ms).
   - **`m1c` (Superseded):** full-weight `in_flight` throttling during `!front_ready` caused phantom preemption stalls (`w_claim_unfin_ms = 100–179 ms` on `json-x16`).
   - **`cand5` (`075f22f96`, Falsified by worker-curve Cachegrind):** allowing a `cores / 2` active-worker trickle above `hot_cap` up to `hol_cap = 24 MiB` let high-concurrency workers pump `ready_bytes` past 16 MiB L3, dropping `wd-dist-64b` `AbHash DLmr` savings to **0.0%** at `w = 9` and `w = 19` and worsening `json-x16 w = 3` (`148k -> 304k`).
4. **Root causes of the Phase 1 (`147a2084a`) watch-items — both resolved in `9358730e4` (`LOG.md` Entry 8):**
   - **Ten-worker RSS (+7.7..+13.7 MiB):** `Joined` allocated a separate 512 KiB `j.words` and duplicate 1.9 MiB `j.ranks`/`j.queues` alongside `Scratch::settled`, and `window = 64` with `free_cap = 18` churned output buffers (`munmap`/`mmap` doubled minor page faults from `12k` to `26k`).
   - **`json-x16` slowdown (+1..+13%):** `147a2084a`'s `joined_skip` skipped `read_joined` (disabling the fast AVX2 Huffman lane even at `w=3`!) and fallback `decode_owned` ran `queue_ranks` a second time on declined blocks.

## Candidate Mechanism (`9358730e4`, `#![forbid(unsafe_code)]` in `par_fused.rs`, zero new `unsafe`)

Five composable structural changes across `src/lib.rs`, `src/open.rs`, `src/parallel.rs`, `src/pooled.rs`, `src/pooled/par_fused.rs`, and `src/read.rs`:

1. **Strict frontier-split L3-bounded admission (`Pool::can_claim`):**
   - Queries physical L3 once per process via cached `l3_bytes_here()` (fallback 16 MiB), setting `hot_cap = (l3 * 2 / 5).clamp(4 MiB, 8 MiB)` and `hol_cap = (hot_cap * 2).min(32 MiB)`.
   - While `front_ready && !caller_decoding` (`results[base].is_some()` and the caller is consuming rather than cooperatively decoding), admits new claims strictly while `ready_bytes < hot_cap` (`8 MiB`), keeping unread output warm in L3 across all worker counts (`1–20`).
   - While `!front_ready || caller_decoding` (head-of-line stall or cooperative assist), expands to `ready_bytes < hol_cap` (`16 MiB`) bounded by `stock_window = 4 * cores` on full-size blocks (matching `free_cap = stock_window` to eliminate buffer-churn page faults and never exceeding stock peak RSS), while letting bursts of tiny (`< 64 KiB`) blocks look ahead up to `MIN_BLOCK_WINDOW = 64` whenever `ready_bytes < hot_cap`.
2. **Fused ordered handover & eager `Read::read` recycle:**
   - `Lent::next()` and `decode_into_inner()` pass spent buffers into `Walk::try_next` -> `Pool::try_take(i, spent)`, recycling and taking in one lock acquisition (dropping excess buffers off-lock).
   - `PoolRead::recycle_if_drained()` recycles drained block buffers before returning from `Read::read()`.
3. **High-concurrency lazy `joined::Front` (`JOINED_FROM_CORES = 3`) sharing `Scratch::settled`:**
   - Under default feature `settled-ranks`, `Joined` holds only `front: Front` and shares `self.scratch.settled` (`ranks`, `queues`, `refused`), calling `OpenCells::invert_ranks` (in-place word-tape reuse in `queues[used..]`) — removing 512 KiB `j.words` and duplicate 1.9 MiB `j.queues` per thread.
4. **Fast-lane preservation with rank-only refusal backoff:**
   - `read_joined` (fast AVX2 Huffman lane) stays active on 100% of eligible blocks; after two consecutive full-size `invert_joined` declines, skips only `invert_joined` for 14 blocks (`PAUSE = 2, RESUME = 16`) and calls `crate::decode_owned_without_ranks` so declined/skipped blocks never double-run `queue_ranks`.
5. **Low-worker counts (`#4258` preservation, qualified directly):**
   - `join = false` below `3` cores and `SCANNED_ALONE = 4 MiB` solo-scan guard remain intact; because frontier-split admission (`hot_cap`/`hol_cap`), `MIN_BLOCK_WINDOW = 64`, fused handover, and shared `Scratch::settled` apply at every count, all four `#4258` counts (`2, 3` unpinned and `13, 14` = `3, 4` pinned one-per-core) are directly timed in `bench-inmem-high-concurrency-i9`.

## Cache Admission Verification Across the Worker Curve (`LL = 16 MiB`, `9358730e4` vs `66b7e2799`)

Deterministic Valgrind 3.22 Cachegrind (`--LL=16777216,16,64`, `lent-hash`) confirms cache admission and lower miss/instruction traffic across low (`w = 3`), high (`w = 9`), and SMT (`w = 19`) concurrency:

| Scheduler | Corpus | Workers | `Ir` (stock -> cand) | Total `DLmr` (stock -> cand) | `AbHash::update` `DLmr` | Total `DLmw` (stock -> cand) |
|---|---|---:|---:|---:|---:|---:|
| `--fair-sched=yes` | `wd-dist-64b` | `w = 3` | 716.5M -> 709.3M (−1.0%) | 304.3k -> **276.7k (−9.1%)** | 131.2k -> **115.7k (−11.8%)** | 1,216k -> 1,231k |
| `--fair-sched=yes` | `wd-dist-64b` | `w = 9` | 851.6M -> **724.6M (−14.9%)** | 1,360k -> **1,113k (−18.2%)** | 604.9k -> **579.9k (−4.1%)** | 2,421k -> **2,272k (−6.2%)** |
| `--fair-sched=yes` | `wd-dist-64b` | `w = 19` | 873.6M -> **746.3M (−14.6%)** | 2,320k -> **1,956k (−15.7%)** | 658.6k -> **611.2k (−7.2%)** | 2,973k -> 2,967k |
| `--fair-sched=yes` | `json-x16` | `w = 3` | 2,766M -> 2,813M | 264.9k -> 264.7k | 0.6k -> 2.1k (99.9% hit) | 607.8k -> **529.7k (−12.8%)** |
| `--fair-sched=yes` | `json-x16` | `w = 9` | 2,922M -> **2,811M (−3.8%)** | 2,547k -> **2,474k (−2.9%)** | 1,740k -> 1,832k | 5,163k -> **5,106k (−1.1%)** |
| `--fair-sched=yes` | `json-x16` | `w = 19` | 2,951M -> **2,843M (−3.6%)** | 5,020k -> **4,833k (−3.7%)** | 1,865k -> 1,900k | 6,866k -> 7,068k |
| Default sched | `json-x16` | `w = 3` | 2,861M -> 2,841M | 496.0k -> **261.3k (−47.3%)** | 231.3k -> **102.4k (−55.7%)** | 585.6k -> **497.0k (−15.1%)** |
| Default sched | `json-x16` | `w = 19` | 2,952M -> **2,852M (−3.4%)** | 1,690k -> **628.1k (−62.8%)** | 1,410k -> **356.0k (−74.8%)** | 1,611k -> **881.1k (−45.3%)** |
| Unconfounded `wrk_dec=100%` | `wd-dist-64b` | `w = 9` | 891.8M -> **720.5M (−19.2%)** | 800.1k -> **468.7k (−41.4%)** | 660.7k -> **324.4k (−50.9%)** | 1,042k -> 1,062k |

## VM Paired Screening Summary (D and JCC32 Layouts, `9358730e4` vs `66b7e2799`)

Alternating paired rounds on the 4-vCPU Xeon VM (`screen.py --suite all --rounds 5`, raw data in `screen-v2.tsv`, 148 cells across D and JCC32 layouts, exact decoded bytes and output hashes matched on **148/148 cells**, full-output validation outside timing):

### High-Concurrency Multi-Consumer & Distinct Corpus (`req = 10`, `w = 9`, 5 paired rounds)

| Corpus | Consumer | D wall ratio | J wall ratio | Pooled wall | Pooled CPU | RSS Δ (D / J MiB) |
|---|---|---:|---:|---:|---:|---:|
| `wikidata-x4` | `lent-hash` | 0.8629 | 0.8514 | **0.8571 (−14.3%)** | **0.8425 (−15.8%)** | **−0.05 / +0.86** |
| `wikidata-x4` | `lent-ends` | 0.7705 | 0.7894 | **0.7799 (−22.0%)** | **0.7978 (−20.2%)** | **−0.03 / −0.07** |
| `wikidata-x4` | `lent-swar-nl` | 0.8363 | 0.8513 | **0.8438 (−15.6%)** | **0.8065 (−19.4%)** | **−0.56 / −0.09** |
| `wikidata-x4` | `read4m-hash` | 0.8655 | 0.8558 | **0.8606 (−13.9%)** | **0.8290 (−17.1%)** | **−0.35 / +0.21** |
| `wikidata-x4` | `read64k-hash` | 0.8734 | 0.8682 | **0.8708 (−12.9%)** | **0.8324 (−16.8%)** | **−0.14 / −0.43** |
| `wikidata` (x1) | `lent-hash` | 0.8625 | 0.8568 | **0.8596 (−14.0%)** | **0.8392 (−16.1%)** | **+0.27 / +0.98** |
| `wikidata` (x1) | `lent-ends` | 0.7949 | 0.8767 | **0.8348 (−16.5%)** | **0.8265 (−17.4%)** | **−0.24 / +0.05** |
| `wikidata` (x1) | `read4m-hash` | 0.8189 | 0.8443 | **0.8315 (−16.9%)** | **0.8236 (−17.6%)** | **+0.04 / +0.40** |
| `wikidata` (x1) | `lent-json` | 0.6665 | 0.9837 | **0.8097 (−19.0%)** | **0.8168 (−18.3%)** | **−3.02 / −1.86** |
| `wd-dist-431b` | `lent-hash` | 0.9235 | 0.9066 | **0.9150 (−8.5%)** | **0.8657 (−13.4%)** | **−9.45 / −6.28** |
| `wd-dist-431b` | `lent-ends` | 0.8530 | 0.8816 | **0.8672 (−13.3%)** | **0.8416 (−15.8%)** | **−2.23 / −10.84** |
| `json-x16` | `lent-hash` | 1.0289 | 0.9391 | **0.9830 (−1.7%)** | **0.9405 (−6.0%)** | **−7.59 / −6.84** |
| `json-x16` | `lent-ends` | 1.0070 | 0.9783 | **0.9925 (−0.8%)** | **0.9711 (−2.9%)** | **−10.82 / −9.68** |
| `json-x16` | `read4m-hash` | 1.0193 | 1.0022 | 1.0107 | **0.9557 (−4.4%)** | **−7.27 / −11.98** |
| `json-x16` | `lent-swar-nl` | 1.0337 | 1.0067 | 1.0201 | **0.9631 (−3.7%)** | **−9.82 / −12.21** |
| `json-x16` | `lent-json` | 0.6794 | 1.0129 | **0.8296 (−17.0%)** | **0.8680 (−13.2%)** | **−12.87 / −13.79** |
| `wikidata-x4` (`delay=200µs`) | `lent-hash` (`w=3`, `0-3`) | 0.9490 | 0.9727 | **0.9608 (−3.9%)** | 0.9994 | +0.19 / +0.19 |
| `wikidata-x4` (`delay=200µs`) | `lent-hash` (`w=9`, unpin) | 0.9117 | 0.9598 | **0.9354 (−6.5%)** | **0.8497 (−15.0%)** | −0.44 / +0.50 |

### Requested Worker Sweep (`1–20`) & `#4258` Low-Worker Preservation

- **Low workers (`#4258` preserved):** `wikidata-x4` `req=2 (0-1)` **0.9797** (+0.19 MiB), `req=3 (0-2)` **0.9858** (+0.19 MiB), `req=4 w=3 (0-3)` **0.9891** (+0.07/+0.16 MiB); `wikidata` `req=4 w=3 (0-3)` **0.9798**, `req=4 pub (unpinned)` **0.9803**; `json-x16` `req=4 w=3` **0.9410** (−1.65/−4.34 MiB).
- **High workers (`cores = 5..20`, both D and J faster at every count):** `req=5 (w=4)` **0.8378**, `req=8 (w=7)` **0.8766**, `req=10 (w=9)` **0.8596** (x4 **0.8571**), `req=12 (w=11)` **0.8211**, `req=16 (w=15)` **0.8920** (RSS −7.1/−3.4 MiB), `req=20 (w=19)` **0.8153** (RSS −9.4/−7.8 MiB; x4 **0.7951**, CPU **0.7831**, RSS **−9.93 / −6.08 MiB**).
- **Guard corpora (11 corpora):** `records`, `random`, `runs`, `onebyte`, `json-x16 (req=4, 10, 20)` neutral or faster (`json-x16 req=20`: **0.9736 wall, CPU 0.9131, RSS −10.9/−16.1 MiB**). On `pattern-gen` at `req=20 (w=19)`, wall is **0.8945 (−10.6%)** with +16.6/+23.1 MiB RSS (within the 64 MiB policy bound, from lazy per-thread `Front`/`Settled` on 20 threads).

## Correctness, Safety, and Qualification Readiness (`9358730e4`)

- **Safety:** `#![forbid(unsafe_code)]` preserved in `src/pooled/par_fused.rs`; zero `unsafe` added across all six touched `src/` files.
- **Rust test & feature matrix:** `cargo fmt --check`, `cargo check --no-default-features`, `--features par-fused`, `--features "par-fused,front-ranks"`, `--all-targets` (0 warnings); `cargo test --lib par_fused` (11/11), `cargo test --test decode --test read_api --test reader_panic` (23/23).
- **Physical i9 qualification recipe (`bench-inmem-high-concurrency-i9`):**
  - `bench/cooperative/bench-inmem-high-concurrency-i9.json` pins baseline `66b7e2799` against candidate `b5ea7637c` in D and JCC32 (`lent`) and D (`Read`) across all six counts (`2, 3, 13, 14, 10, 20` — all four `#4258` counts including `13`/`14` pinned one-per-core, plus `10T` and `20T` high concurrency) and all 10 qualification files (60 paired rounds in 5 balanced 12-round cycles across 3 batches of 20 rounds, budget 5400 s). Low-count Wikidata cells (`2, 3, 13, 14`, where no gain is expected) use a 1.5% margin beyond noise (`LOSS > 1.5%`, note `<= 1.5%`) to avoid multiple-testing false positives across 16 neutral cells; high-concurrency Wikidata (`10, 20`) keeps zero tolerance for slowdown beyond noise.
  - Validated with `just validate-bench-inmem-high-concurrency-i9` (`i9/validate.py --dry`).
  - **Frozen i9-10900K Forecast (VM screen and simulated 16 MiB cache only — not physical i9 evidence; lower limits have not been tried on the i9, and `#4243` was level at 10T with a similar VM gain):** `wikidata-x4@10T lent` **0.85–0.92×**, `wikidata@10T lent` **0.85–0.93×**, `wikidata-x4@10T read` **0.86–0.94×**, `wikidata-x4@20T lent` **0.84–0.92×**, low counts (`2, 3, 13, 14`) `wikidata` **0.985–1.015×**, `json-x16@10T lent` **0.96–1.015×**, `json-x16@2T lent` **0.99–1.025×**, peak RSS within `±5 MiB` on `wikidata`/`wikidata-x4` and lower on `json-x16`.

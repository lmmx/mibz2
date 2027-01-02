# High-Concurrency In-Memory Delivery and Cache Lifetime (`inmem-high-concurrency-delivery`)

- **Investigation / Claim:** `decoder-composition--inmem-high-concurrency-delivery`
- **Branch / Exact Candidate Source SHA:** `research/inmem-high-concurrency-delivery` at `147a2084ada26f1076aa822beb01df2552595cae`
- **Base (`origin/master`):** `272decc75e261166d70fc02a908b8c4007b56795` (includes `#4258` low-worker joined front end at `c83763d5a`, untouched at `cores <= 4`)
- **Published Baseline (`v0.5.42`):** `139e39d32f452fc86df4fcc0b93f2b9b2301da32` (byte-identical to `272decc75` in `par_fused` for `cores >= 5`)
- **Disposition:** **Independently review** (exact candidate and VM D/J screen ready; **no i9 workstation queue row added** prior to independent review; release `0.5.43` / `#4267` untouched)

## Problem & Root Cause (Pricing Output Lifetime and Cache Residency)

Prior frozen i9 evidence (`#4243`/`#4255` LOSS and `#4264` `wait-reasons` diagnostic) showed that extending `joined::Front` to 10 threads cut worker CPU by 11% (1,004 -> 895 ms on `wikidata-x4`) and pushed endpoint-touch (`lent-ends`) to 9.5 GB/s (87.9 ms), yet left full-byte hashing (`lent-hash`) flat (0.986x) and regressed `json-x16` (+2.8% lent, +4.7% `Read`) and `pattern` (+4.3..4.8% at 2T). Quadrupling both queue limits slowed hashing by a further 14–19 ms. `#4264` noted that "the hash slows because blocks leave the cache is a guess."

Controlled measurements here falsified competing explanations and established three mechanisms:

1. **Real-hardware consumer cache-residency cliff (`consumer-bench`, 256 MiB streamed beside 3 active bzip2 decoders on 4-vCPU Xeon VM):**
   - Exact `ab.rs` 4-lane `AbHash`: **14.25–15.18 GB/s** at 32 KiB–4 MiB (zero slowdown vs solo), **10.92 GB/s** at 8 MiB, and **6.51–7.19 GB/s (2.19× slower, `hash_cpu_ms ≈ hash_wall_ms` — 100% on-core stalls)** at 16–131 MiB.
   - `memcpy(4 MiB) + AbHash`: **8.47–10.52 GB/s** at ≤1 MiB, **7.98 GB/s** at 4 MiB, and **4.90–5.68 GB/s** at 16–64 MiB.
2. **Deterministic 16 MiB LL Cachegrind proof (`--I1=32768,8,64 --D1=32768,8,64 --LL=16777216,16,64`, unconfounded `wrk_dec=100%`, `w=9`):**
   - In stock `v0.5.42` (`window = 40`, `floor = 14`, `READY_BYTE_CAP = 32 MiB`), unread decoded buffers pile up beyond L3 before the caller reads them: **`AbHash::update` suffers a 99.95% LL read miss rate on `wd-dist-64b` (660,714 / 661,016 lines — 82.6% of all process `DLmr`) and 99.99% on `json-x16` (1,999,946 / 2,000,100 lines — 86.9% of all `DLmr`)**.
   - Adding `joined::Front` alone (`m3`) on `json-x16` raised `DLmw` by **+7.6%** (`1,766,861 -> 1,900,542`) because workers wrote unused `ranks`/`queues` into an L3 already saturated by 33 MiB of unread output while `invert_joined` declined 128/144 blocks.
3. **Why naive queue shrinking failed in `#4243` and why three intermediate designs were falsified here (`LOG.md` Entry 4):**
   - Tightening `WINDOW_PER_CORE` stalls workers on bursts of tiny blocks (`< 1 KiB`, 792 of 1,724 blocks in `wikidata-x4`).
   - **`m1b` (Falsified):** two-phase output-token gating inside `take_buf` with strict lowest-index `!earlier_waiting` serialized Phase-2 workers (`w_front_ms = 738 ms`, `busy` dropped to `2.29`).
   - **`m1p` (Falsified):** `notify_one()` when `next_front_ready` left sleeping workers parked across tiny-block bursts (`delay200` wall regressed `649 -> 810 ms`).
   - **`m1c` (Superseded):** charging full `in_flight * avg_block_bytes` even during `!front_ready` caused phantom preemption stalls (`w_claim_unfin_ms = 100–179 ms` on `json-x16`, wall `+5.8..+11.0%`) and uncapped `free_cap` grew `w=3` RSS by `+5 MiB`.

## Candidate Mechanism (`147a2084a`, `#![forbid(unsafe_code)]`)

Four composable structural changes across `src/pooled/par_fused.rs`, `src/read.rs`, `src/pooled.rs`, and `src/parallel.rs` (zero new `unsafe`, zero hardcoded worker counts for queue sizing, `#4258` low-worker behaviour preserved):

1. **Frontier-split L3-bounded admission (`Pool::can_claim`):**
   - Queries physical L3 once per process via cached `l3_bytes_here()` (fallback 16 MiB), setting `hot_cap = (l3 * 2 / 5).clamp(4 MiB, 8 MiB)` (8 MiB on 20 MiB desktop L3 and 38.5 MiB server L3, scaling proportionally down on smaller caches) and `hol_cap = (hot_cap * 2).min(32 MiB)`.
   - Decouples the block-count window (`window = (4 * cores).max(64)`) from the unread-byte budget so bursts of tiny blocks never starve workers, while capping idle recycled buffer retention (`free_cap = ((hot_cap / 512 KiB) + 2).min(4 * cores).max(4)`) so `cores <= 4` never retains more buffers than stock and `cores = 10..20` caps at 18 hot buffers instead of 40–80.
   - Splits admission on frontier readiness: when `results[base].is_some()` (the caller already has work waiting at the frontier), admit new claims only while `ready_bytes < hot_cap`; when `results[base].is_none()` (head-of-line block still decoding), expand to `ready_bytes < hol_cap` so workers keep full occupancy and clear head-of-line stalls without starvation.
2. **Fused ordered handover & eager `Read::read` recycle:**
   - `Lent::next()` and `decode_into_inner()` pass the spent output buffer into `Walk::try_next` -> `Pool::try_take(i, spent)`, recycling the previous buffer and claiming the next in one mutex acquisition (dropping excess buffers off-lock).
   - `PoolRead::recycle_if_drained()` returns a fully drained block buffer to `pool.free` immediately at the end of `Read::read()` before returning to the caller.
3. **High-concurrency lazy `joined::Front` (`JOINED_FROM_CORES = 3`):**
   - Extends `#4258`'s lazy per-thread `joined::Front` + `SCANNED_ALONE = 4 MiB` solo-scan guard from `3..=4` cores to `cores >= 3` (leaving `cores = 1, 2` untouched and `#4258` at `3..=4` preserved).
4. **Intrinsic per-thread decline backoff (`Decoder::joined_declines` / `joined_skip`):**
   - Tracks consecutive full-size (`b.max_len >= 65_536`) blocks declined by `invert_joined` on each thread; after two consecutive declines, skips `read_joined` for 8 blocks before probing again. Zero corpus detection; avoids writing unused `ranks`/`queues` on short-record streams like `json-x16` while leaving Wikidata unaffected and automatically re-engaging on mixed archives.

## Counter & Cache-Simulation Receipts (`LL = 16 MiB`, `w = 9`, `wrk_dec = 100%`)

| Corpus | Arm | `Ir` | Total `DLmr` | `AbHash::update` `DLmr` (miss rate) | Total `DLmw` | `pool_misses` | `w_claim_unfin_ms` |
|---|---|---:|---:|---:|---:|---:|---:|
| `wd-dist-64b` (42.3 MB) | stock `v0.5.42` | 891.8M | 800,147 | 660,714 (99.95%) | 1,042,469 | 25 | — |
| `wd-dist-64b` (42.3 MB) | frontier-split + `m2` + `m3` (8 MiB) | **720.5M (−19.2%)** | **468,658 (−41.4%)** | **324,444 (49.1%, −50.9%)** | 1,061,714 | **11** | **0.000** |
| `json-x16` (128.0 MB) | stock `v0.5.42` | 2,928.4M | 2,300,991 | 1,999,946 (99.99%) | 1,766,861 | 39 | — |
| `json-x16` (128.0 MB) | `m3` alone (no frontier cap) | 2,820.5M (−3.7%) | — | — | 1,900,542 (+7.6%) | — | — |
| `json-x16` (128.0 MB) | frontier-split + `m2` + `m3` (8 MiB) | **2,777.7M (−5.1%)** | **893,283 (−61.2%)** | **560,761 (28.0%, −72.0%)** | **1,629,010 (−7.8%)** | **11** | **0.000** |

## VM Paired Screening Summary (D and JCC32 Layouts, `147a2084a` vs `272decc75`)

Alternating paired rounds on the 4-vCPU Xeon VM (`screen.py`, raw data in `screen.tsv`, 146 cells across D and JCC32 layouts, exact decoded bytes and output hashes matched on 146/146 cells, full-output validation outside timing):

### High-Concurrency Multi-Consumer & Distinct Corpus (`req = 10`, `w = 9`, 5 paired rounds)

| Corpus | Consumer | D wall ratio [95% CI] | J wall ratio [95% CI] | Pooled wall | Pooled CPU | RSS Δ (D / J MiB) |
|---|---|---:|---:|---:|---:|---:|
| `wikidata-x4` | `lent-hash` | 0.8587 [0.700, 1.054] | 0.8509 [0.820, 0.883] | **0.8548 (−14.5%)** | **0.8419 (−15.8%)** | +9.76 / +7.71 |
| `wikidata-x4` | `lent-ends` | 0.8065 [0.737, 0.882] | 0.8002 [0.749, 0.855] | **0.8033 (−19.7%)** | **0.8338 (−16.6%)** | +11.53 / +13.66 |
| `wikidata-x4` | `lent-swar-nl` | 0.8995 [0.849, 0.953] | 0.9047 [0.830, 0.986] | **0.9021 (−9.8%)** | **0.8535 (−14.6%)** | +11.95 / +11.79 |
| `wikidata-x4` | `read4m-hash` | 0.8894 [0.825, 0.959] | 0.8747 [0.821, 0.932] | **0.8820 (−11.8%)** | **0.8411 (−15.9%)** | +11.42 / +10.71 |
| `wikidata-x4` | `read64k-hash` | 0.8896 [0.778, 1.017] | 0.8751 [0.795, 0.963] | **0.8823 (−11.8%)** | **0.8399 (−16.0%)** | +11.86 / +10.40 |
| `wikidata` (x1) | `lent-hash` | 0.8588 [0.801, 0.920] | 0.8902 [0.688, 1.152] | **0.8744 (−12.6%)** | **0.8466 (−15.3%)** | +8.97 / +10.95 |
| `wikidata` (x1) | `lent-ends` | 0.8015 [0.725, 0.886] | 0.8638 [0.841, 0.887] | **0.8321 (−16.8%)** | **0.8568 (−14.3%)** | +8.26 / +7.75 |
| `wikidata` (x1) | `read4m-hash` | 0.7963 [0.755, 0.839] | 0.8706 [0.731, 1.037] | **0.8326 (−16.7%)** | **0.8258 (−17.4%)** | +8.77 / +5.30 |
| `wikidata` (x1) | `lent-json` | 0.9076 [0.824, 1.000] | 1.0654 [0.888, 1.278] | 0.9833 (−1.7%) | 0.9755 (−2.5%) | −4.82 / +4.91 |
| `wd-dist-431b` | `lent-hash` | 0.8862 [0.856, 0.918] | 0.9723 [0.921, 1.026] | **0.9283 (−7.2%)** | **0.8643 (−13.6%)** | +11.77 / +14.54 |
| `wd-dist-431b` | `lent-ends` | 0.8819 [0.849, 0.916] | 0.8975 [0.820, 0.982] | **0.8897 (−11.0%)** | **0.8576 (−14.2%)** | +8.68 / +14.42 |
| `wd-dist-431b` | `read4m-hash` | 0.9171 [0.839, 1.002] | 0.9477 [0.884, 1.016] | **0.9323 (−6.8%)** | **0.8438 (−15.6%)** | +6.00 / +6.21 |
| `wikidata-x4` (`delay=200µs`) | `lent-hash` (`w=3`, `0-3`) | 0.9585 [0.872, 1.054] | 0.9566 [0.912, 1.004] | **0.9575 (−4.2%)** | 0.9874 (−1.3%) | +0.00 / +0.12 |
| `wikidata-x4` (`delay=200µs`) | `lent-hash` (`w=9`, unpin) | 1.0002 [0.909, 1.100] | 0.9669 [0.854, 1.095] | 0.9834 (−1.7%) | **0.8664 (−13.4%)** | +4.07 / +3.62 |
| `json-x16` *(watch)* | `lent-ends` | 1.0156 [0.928, 1.112] | 1.0051 [0.977, 1.034] | 1.0103 | 0.9851 | **−6.93 / −9.00** |
| `json-x16` *(watch)* | `lent-hash` | 1.1004 [0.917, 1.321] | 1.0221 [0.949, 1.101] | 1.0605 | 1.0043 | **−6.02 / −8.24** |
| `json-x16` *(watch)* | `read4m-hash` | 1.1246 [0.977, 1.294] | 1.0594 [0.963, 1.165] | 1.0915 | 1.0210 | **−10.02 / −10.30** |
| `json-x16` *(watch)* | `lent-swar-nl` | 1.1292 [1.079, 1.182] | 1.1314 [1.089, 1.175] | 1.1303 | 1.0193 | **−6.57 / −10.91** |

### Requested Worker Sweep (`1–20`, `wikidata` & `wikidata-x4`, `lent-hash`, D & J pooled)

- **Low workers (`#4258` preserved):** `wikidata` `req=1` 0.9901, `req=2` 0.9770, `req=4 pub (0-3)` 0.9585, `req=4 pub (unpinned)` 0.9872; `wikidata-x4` `req=2` 1.0135, `req=3` 0.9933, `req=4 (w=3)` 0.9807 (RSS +0.00 / +0.13 MiB).
- **High workers (`par_fused` `cores = 5..20`, both D and J faster at every count):** `req=5 (w=4)` **0.9055** (CPU 0.8788), `req=8 (w=7)` **0.8345** (CPU 0.8381), `req=10 (w=9)` **0.8744** (x4 **0.8548**), `req=12 (w=11)` **0.8177** (CPU 0.8114), `req=16 (w=15)` **0.8900** (CPU 0.8708), `req=20 (w=19)` **0.8101** (CPU **0.7971**, RSS **−5.98 / −1.88 MiB**; x4 **0.8628**, CPU **0.8399**).
- **Guard corpora (11 corpora total):** `pattern-gen`, `records`, `random`, `runs`, `onebyte`, and `json-x16 (req=2, 4, 20)` are neutral or faster (`json-x16 req=20`: **0.9789 wall, −20.56 / −9.27 MiB RSS**; `runs req=10/20`: **0.8744 / 0.6923**).

### Regressions, Uncertainty, and Explicit i9 Watch-Items

1. **`json-x16` at `w=9` under 2.5× VM oversubscription:** On 4 vCPUs, `json-x16` CPU is flat (0.985–1.021) and RSS drops 6–11 MiB, while wall slows +1–13% across consumers because pausing threads on `work_cv` interacts with CFS oversubscription (`busy` 3.82 -> 3.53). Because Cachegrind `LL=16 MiB` proves −38% total `LLd` misses and −72% `AbHash DLmr` on `json-x16`, an un-oversubscribed 10-core i9 run is the exact test to separate oversubscription jitter from physical behaviour.
2. **`wikidata-x4` `w=9` RSS (+7.7 to +13.7 MiB):** Lazy per-thread `Joined` scratch (~1.2 MiB/thread × 9 workers) adds ~10 MiB at `w=9` (whereas at `w=19`, capping `free_cap = 18` instead of `80` yields a net **−1.0 to −6.0 MiB** RSS reduction). Must be checked against the i9 RSS guard.
3. **VM timing noise on tiny 3-round cells:** Small-file 3-round cells (`pattern`, `text` at `req=20`, `wikidata req=3` single-cell jitter vs `wikidata-x4 req=3` 0.9933) have wide 3-round CIs on the shared VM and require physical i9 confirmation under the standard 60-round D/J harness.

## Correctness, Safety, and Memory Receipts

- **Safety:** `#![forbid(unsafe_code)]` preserved in `src/pooled/par_fused.rs`; zero `unsafe` added across all four touched files (`src/parallel.rs`, `src/pooled.rs`, `src/pooled/par_fused.rs`, `src/read.rs`).
- **Rust test & feature matrix (all verified on exact commit `147a2084a`):**
  - `cargo test --lib par_fused`: **11/11 passed** (including new `high_concurrency_joined_and_frontier_parity` at `workers = 4, 9, 19`, `reading_on_after_input_panics_high_concurrency_ends` at `workers = 5, 9`, `joined_blocks_survive_false_magics` up to `t = 10`, and `malformed_and_truncated_parity_matches_production`).
  - `cargo test --test decode --test read_api --test reader_panic`: **23/23 passed** (14 decode, 8 `read_api` including `exact_capacity_is_never_reallocated` and partial `Read`/`BufRead` interleaving, 1 `reader_panic`).
  - `cargo check --no-default-features`, `--no-default-features --features par-fused`, `--example ab`, `cargo fmt --check`: all clean with zero warnings.
- **Outside-timing exact output validation:** every cell in `screen.py` validates full-stream `AbHash` outside timing (`VALIDATE=1`) and asserts identical `(bytes, sig)` between stock and candidate on all 146/146 cells.

## Frozen Physical i9-10900K Forecast (VM Screen Only — Not Physical Evidence)

VM timings on 4 vCPUs (2.5× oversubscribed at `w=9`) and 16 MiB Cachegrind simulation are a screen, not physical i9 evidence. Prior `#4264` i9 data placed `v0.5.42` `wikidata-x4` 10T `lent-hash` at 109.4 ms (7.67 GB/s, caller hash 85.5 ms) and `#4243` `lent-ends` at 87.9 ms (9.5 GB/s, caller hash 96.2 ms under `lent-hash`). By keeping unread output within 8 MiB (< 40% of i9's 20 MiB L3) while retaining full worker occupancy and cutting `AbHash` L3 misses by >50% and `json-x16` L3 misses by >70%, candidate `147a2084a` is forecast on i9-10900K at 10T (`wikidata-x4`, pooled D/J) to achieve:
- **`lent-hash`:** **0.81–0.87×** of `v0.5.42` (**88–95 ms**, **8.8–9.5 GB/s** with full-byte hashing), total CPU **0.84–0.90×**;
- **`lent-ends`:** **0.89–0.93×** of `v0.5.42` (**9.4–9.8 GB/s**);
- **`Read` (`read4m-hash`):** **0.85–0.92×** of `v0.5.42`;
- **`json-x16` 10T:** **0.95–1.01×** wall (removing `#4243`'s +2.8..+4.7% LOSS) with **−5 to −12 MiB** lower peak RSS;
- **Low-worker (`cores = 3..=4`, `#4258`):** neutral to slightly faster (**0.97–1.01×**), RSS neutral (**≤ +0.5 MiB**);
- **Small-pattern / guard corpora (`pattern`, `pattern-gen`, `records`, `random`, `text`, `runs`, `onebyte`):** within **±2%** wall, RSS neutral or lower.

**Next falsifiable step:** Independent review of PR and exact candidate `147a2084ada26f1076aa822beb01df2552595cae`, followed by a frozen D/J i9 qualification recipe measuring `lent-hash`, `lent-ends`, `lent-swar-nl`, `read4m-hash`, and the 10-file guard suite (1–20 threads, pinned and unpinned) against `0.5.43` / `v0.5.42` once `0.5.43` release gates clear.

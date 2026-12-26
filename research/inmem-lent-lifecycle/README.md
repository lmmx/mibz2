# `BzReader::parallel_in_memory` (lent `fill_buf`) gap reconciliation & lifecycle optimization

Investigation branch: `research/inmem-lent-lifecycle` (based on `master` `bfa29cfd`).
No changes to `bench/workstation-queue.txt`, `#4110`, `#4111`, `#4113`, or production defaults.

## 1. Reconciling `0.5.38` History (7.762 GB/s) vs `#3789` (8.877 GB/s)

Both raw `origin/evidence` archives were fetched and SHA-256 verified byte-for-byte:
- `0.5.38` History: `release-scaling/in-memory-20261225T230622Z.tar.gz` at `1d32e4c0` (`sha256: 61dcb0e0c25abb1aec0a42fdc5113de0fd83380cdd9f6e2f7a5479d3131f2b9c`, tag `v0.5.38` / `d89d109f`).
- `#3789` (`bench-retained-rank-i9`): `bench-retained-rank-i9/20261220T024603Z-2f939084a13d-batch-0001.tar.gz` at `ae848ebc` (`sha256: b96652b40291c688a56ccb4740d5f84c23775487fe99e980133d4c12403dabec`, pins `6efb039e` and `b607368c`).

| Dimension | `0.5.38` History (`d89d109f`) | `#3789` base (`6efb039e`) | `#3789` rank (`b607368c`) | `master` (`bfa29cfd`) |
|---|---|---|---|---|
| Compiler | `rustc 1.99.1` (LLVM 23.1.1) | `rustc 1.99.1` (LLVM 23.1.1) | `rustc 1.99.1` (LLVM 23.1.1) | `rustc 1.100.0` (local VM) |
| Features | `default` (`atlas-elim-bm8`, `atlas-magic-avx2`, `atlas-settle-v6`, `front-ranks`, `out-scratch-flat`, `par-fused`, `retained-ranks`, `worker-kernel-stack`) | `par-fused, worker-kernel-stack, split-flatq` (STOPped in `#3800`) | same + `retained-ranks` (`split16::retained`) | `v0.5.38` + `settled-ranks` (`#4027`) |
| `src/pooled/par_fused.rs` | identical | identical | identical | identical (pre-patch) |
| Interface | `BzReader::parallel_in_memory` via `fill_buf`/`consume` | `par_fused::decode_into_with_stats` callback | same | both |
| Input prep | `fs::read("wikidata-x4.bz2")` (`read_s = 21.005 ms`, excluded from span) | `fs::read("wikidata.bz2").repeat(4)` into `Arc<[u8]>` (excluded) | same | matched `Arc<[u8]>` |
| Warm-up | **none** (fresh process) | **1 full untimed decode** | same | both `fresh` and `warm` |
| Affinity | **`--spread` (CPUs `0..=9` pinned)** | **`--unpinned` (20 CPUs allowed)** | same | local 4-core Xeon 8581C |
| Settle / prespin | `--settle 2`, no prespin | `--settle 60`, `--prespin-ms 100` | same | — |
| Consumer inside timer | **`examples/ab.rs` 4-lane `Hash::update` over all 838,800,784 B** | **`len` + `first` + `last` (2 B/block = 3,448 B)** | same | both matched |
| Timer boundary | `last_byte_s - read_s` (includes `new`, scan, spawn, decode, `Hash::update`, `Lent::stop()`/join on EOF) | `Instant::now()` around `decode_into_with_stats` (scan, spawn, decode, endpoint sum, join) | same | matched (`drop_s` measured separately) |
| i9 Wall (x4, 10T) | **108.072 ms** (`7.7615 GB/s`, 106.79–108.70) | **98.614 ms** (`8.5059 GB/s`, 97.24–99.64) | **94.494 ms** (`8.8768 GB/s`, 93.08–108.48) | — |
| i9 CPU | **1,049.6 ms** (includes 21 ms `read_s` → ~1,028.6 ms span CPU; `main=0.13s`, 9×`ab=0.09s`) | **960.0 ms** | **925.0 ms** | — |
| i9 Peak RSS | **89,200 KiB** | **116,730 KiB** | **115,222 KiB** | — |

Notes:
- `#3800` (`6efb039e` `split-flatq`) was **STOP** (`runs_10t 1.1459x`, `runs_1t 1.0950x`, RSS `1.214x`). Not resurrected.
- `#3857`/`#3858` (`S*`) shipped `worker-kernel-stack`, `retained-ranks`, `atlas-elim-bm8`, `atlas-settle-v6`, `atlas-magic-avx2` (leaving `atlas-elim-v6c`, `atlas-fused-seal-wire`, `split-flatq` off).
- `#4027` (`settled-ranks`) landed on `master` *after* `v0.5.38`. On `StreamDecoder`, the serial scanner masked its 5–6% CPU win at ≥8T. **`par_fused` has no serial scanner.**

## 2. Matched local stage & feature attribution (4-core Xeon 8581C, `rustc 1.100.0`)

Because this VM has 4 shared vCPUs (no `perf`), wall times are noisy; deterministic counters (`cpu_ms`, `first_buf_s`, `consumer_s`, `drop_s`, `minflt`, `ncsw`, `rss_kb`, `par_fused::Stats`) carry the primary signal.

- **Consumer hash (`Hash::update` over 838.8 MB)**:
  - Standalone L2/L3-hot `hash_only`: **86.62 ms** (900 KB slice) / **91.36 ms** (486.5 KB slice) single-threaded on 2.1 GHz Xeon.
  - Inside `par_fused`: `consumer_s` is `0.35–0.53 ms` (endpoint) vs **`95–140 ms`** (`abhash`), shifting `main_dec` from `458–488` → `380–406` (4T) and `234` → `171` (10T).
  - On the ~4.9 GHz i9-10900K, `Hash::update` is roughly ~38–42 ms of `main` CPU (~4 ms amortized across 10 cores, consistent with `inmem-0538`'s `main=0.109s` vs workers `0.09s`).
- **`settled-ranks` (`#4027`, `master` vs `v0538_feats`)**:
  - `T=4 internal_endpoint` CPU: `master` **`960 ms` fresh / `950 ms` warm** vs `v0538_feats` **`1,060 / 1,080 ms`**, `pin_6efb039e` **`1,050 / 1,040 ms`**, `pin_b607368c` **`1,020 / 1,080 ms`**.
  - Cost charged: at `T=1 warm`, `master` takes **`455–457` minor page faults** vs **`103–104`** for `v0538_feats` (`+353` faults ≈ `+1.4 MiB` per worker for `q.queues` `ROOM`).
- **`atlas-magic-avx2` (`first_buf_s`)**: `master`/`v0538_feats` **`6.0–12.2 ms`** vs `6efb039e`/`b607368c` (scalar scan) **`21.6–32.2 ms`**.
- **Public `fill_buf` EOF join boundary**: `drop_s` after EOF is `0.08–0.42 ms` (`Lent::stop()` joins workers inside `fill_buf()` on EOF, matching `decode_into_inner`).
- **Warm vs fresh page faults**: every `par_fused` call drops `Pool`, thread stacks, `Decoder` scratches, and output `Vec<u8>` buffers; `T=4` takes `~5,500–5,800` minor faults (~22 MB) and `T=10` takes `~12,100–12,800` minor faults (~50 MB) in **both** `fresh` and `warm`.

Raw outputs: `results/baseline-4t.jsonl` (160 runs), `results/baseline-1t.jsonl` (48 runs).

## 3. Mechanism implemented: scheduling & buffer lifecycle (`src/pooled/par_fused.rs`)

Kept strictly inside `src/pooled/par_fused.rs` (`#![forbid(unsafe_code)]`, zero `split-flatq` code, zero retained state after `drop(reader)`):

1. **Single-generation scan→decode workers**: spawn the `cores - 1` background OS threads once; each scans its stripe, waits once at a `ScanState`/`scan_cv` barrier while the caller merges `cands`/`levels` into `OnceLock`, then enters `worker_loop` on the exact same OS thread (eliminates half of all thread spawns/joins/stacks per call).
2. **Fused `try_take_or_claim` + caller local buffer reuse**: fuses `recycle` + `try_take` + false-magic skip + `try_claim_work` + `front_cv` wait into one mutex acquisition; when `Waiting` causes the caller to help-decode, it keeps its just-consumed buffer locally (`main_local_reuse`) without bouncing through `free`.
3. **Lock-free `LocalCounts`**: moves `small_blocks` (plus `main_local_reuse`/`local_pool_hits`) out of the global mutex, flushing once at exit. Eliminates a useless global lock on all 792 `< 64 KiB` Wikidata x4 blocks (45.9% of all blocks).
4. **Targeted `work_cv.notify_one()`**: wakes 1 worker when advancing `base` by 1 instead of broadcasting `notify_all()` to every sleeping worker (`notify_all()` retained for multi-block skips and `halt()`).

### Deterministic counter diff (`counters-base.jsonl` vs `counters-opt.jsonl`)

| Workload | Threads / Mode | `threads_spawned` | `lock_acquires` | `worker_waits` | `notify_all` | `notify_one` | `main_local_reuse` | `max_free` | `max_ready_mb` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata-x4` | 1T endpoint | 0 → 0 | 9,555 → **5,932** (−37.9%) | 0 → 0 | 0 → 0 | 0 → 0 | 0 → **176** | 1 → 1 | 0.86 → 0.86 |
| `wikidata-x4` | 4T endpoint | 6 → **3** (−50%) | 8,387 → **6,083** (−27.5%) | 1,209 → **458** (−62.1%) | 1,704 → **0** | 0 → 1,694 | 0 → **31** | 13 → 13 | 11.16 → 10.30 |
| `wikidata-x4` | 10T endpoint | 18 → **9** (−50%) | 8,119 → **6,106** (−24.8%) | 2,260 → **611** (−73.0%) | 1,716 → **0** | 0 → 1,711 | 0 → **20** | 25 → 26 | 20.60 → 21.46 |
| `wikidata-x4` | 10T abhash | 18 → **9** (−50%) | 8,041 → **6,116** (−23.9%) | 1,716 → **805** (−53.1%) | 1,708 → **0** | 0 → 1,723 | 0 → **10** | 26 → 26 | 21.46 → 21.46 |
| `text` x4 | 4T endpoint | 6 → **3** (−50%) | 175 → **131** (−25.1%) | 0 → 0 | 0 → 0 | 0 → 0 | 0 → **4** | 9 → 14 | 6.96 → 12.20 |
| `text` x4 | 10T endpoint | 18 → **9** (−50%) | 179 → **140** (−21.8%) | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 | 29 → 31 | 26.30 → 24.05 |
| `runs` x1 | 4T / 10T endpoint | 6→3 / 18→9 | 12→10 / 18→16 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 | 1→0 / 1→0 | 2.38 → 2.38 |
| `pattern` x1 | 4T endpoint | 6 → **3** (−50%) | 42 → **30** (−28.6%) | 0 → 0 | 0 → 0 | 0 → 0 | 0 → **1** | 5 → 4 | 3.81 → 2.10 |

### Interleaved paired VM matrix (`master` vs `master_opt`)

- **10T** (5 rotated rounds, oversubscribed on 4 cores; `results/ab-master-vs-opt-10t.jsonl`):
  - `ncsw` (involuntary context switches): `402→155` (−61%), `402→144` (−64%), `804→226` (−72%), `710→181` (−75%).
  - `rss_KB`: fresh `107,984→107,416` (−568 KiB), `107,864→107,656` (−208 KiB); warm endpoint `114,980→113,864` (−1,116 KiB), warm abhash `113,956→114,572` (+616 KiB).
  - Paired wall median (`master_opt / master`): fresh endpoint `0.9743` (−10.8 ms), fresh abhash `0.8786` (−77.7 ms), warm endpoint `0.8245` (−99.3 ms), warm abhash `0.7707` (−128.0 ms). *(Shared noisy VM — directional only, not an i9 claim.)*
  - **`drop_s` (10T warm)**: `0.45→0.20 ms` (`abhash`), `0.54→0.20 ms` (`endpoint`).
  - **Regression flag to check on i9**: `first_buf_s` median rose `+1 to +5 ms` (e.g. `10T fresh public_endpoint 7.40→10.72 ms`, `abhash 6.35→11.36 ms`; `4T warm public_endpoint 9.45→12.61 ms`), likely from the `scan_cv` wakeup/barrier ordering on oversubscribed CPUs.
- **4T** (7 rotated rounds, `results/ab-master-vs-opt-4t.jsonl`): `ncsw` down in every cell; `rss_KB` down `76–104 KiB` in every cell; wall ratios mixed (`0.8694–1.0361`) within VM noise; CPU flat (`950–1,010 ms` endpoint, `1,020–1,060 ms` abhash).

### Verification & matched codegen

- Exact hashes matched `master` on `wikidata-x4` (`8ce2b0adf3117fb8`, `ends 0000000000042fc4`), `wikidata` x1 (`40382fa4613ca1ba`), `text` x4 (`d4d990654bfef922`), `runs` (`bc4387a8319e0091`), and `pattern` (`c7e0d78b6510b1f2`) across `T=1, 4, 10`.
- `cargo test --lib pooled::par_fused::tests` (5/5 pass, including malformed/truncated parity, false magics, runt blocks, empty streams, early drop) and `cargo test --test read_api` (7/7 pass).
- Codegen (`nm -C -S`, `size`): **0** decoder kernel symbols (`open`, `runs`, `bwt`, `huff`, `mtf`, `crc`, `magic_avx2`) changed. Binary `.text` grew `+14,680 B` (`1,149,523 → 1,164,203 B`, `+1.28%`, strictly inside `par_fused`/`PoolRead::fill_buf`/probe wrappers; includes `quicksort::<u64>` `+2,591 B` from `extra` in `decode_into_inner`). `text` x4 10T `pool_misses` moved `29 → 32` (`window=40 > 32` blocks, scheduling-order variance).

## 4. Proposed short matched i9 diagnostic (not queued)

- **Pins**: `master` (`bfa29cfd`) with `default` and `v0.5.38` feature set vs `research/inmem-lent-lifecycle` HEAD, both default and `jcc32`, `rustc 1.99.1`, **~2–3 min**, 8 rotated paired rounds (1 discarded warmup round).
- **Arms** (Wikidata x4, `T=10`, both `--unpinned` and `--spread`):
  1. `v0538_feats` `public_endpoint` (fresh & warm) — anchors `0.5.38` without `Hash::update`.
  2. `master` `internal_endpoint` vs `public_endpoint` (fresh & warm) — isolates pure `fill_buf` adapter cost and measures `settled-ranks` (`#4027`) on `par_fused`.
  3. `master` `public_abhash` (fresh) — prices `ab.rs`'s `Hash::update` directly on the i9.
  4. `master_opt` `public_endpoint` (fresh & warm) & `public_abhash` (fresh) — tests single-generation scan→decode + fused `try_take_or_claim` + `notify_one()`.
- **Guards**: `text.bz2` x4 10T and `runs.bz2` 10T (`public_endpoint`), exact hashes + wall/RSS.
- **Decision rule**: Keep `master_opt` only if `master_opt / master` paired wall median ≤ `0.995` on `public_endpoint` (fresh or warm), `first_buf_s` and guard walls ≤ `1.005`, and peak RSS delta ≤ `+1 MiB`. Otherwise keep only the attribution and isolate `notify_one()` + lock-free `small_blocks` without the `scan_cv` barrier.

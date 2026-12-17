# Reuse Memory Between Decodes: Caller-Supplied Output Buffer vs Reusable Parallel Decoder

- **Claim ID:** `decoder-composition--reuse-memory-between-decodes`
- **Draws on:** `parallel-decoder-pool-and-sysfs-cache` (`f49c30fab1ecfbb9b30e69b96be99b070da2b29d`), `docs/journal/2026-11-27-explore/parallel-lifecycle-ramp-drain-teardown.md`, `origin/build/sysfs-cache-and-zero-copy-slice` (`d00cad45`)
- **Date:** 2026-12-17
- **Branch:** `research/reuse-memory-between-decodes` (Draft PR only; no `src/` merged before v0.5.33 tag and owner API sign-off)
- **Frozen plan:** [`PLAN.md`](PLAN.md)
- **Proposed public API:** [`API_PROPOSAL.md`](API_PROPOSAL.md)
- **Raw data & scripts:** [`run_bench.py`](run_bench.py), [`data/summary.json`](data/summary.json), [`data/large.jsonl`](data/large.jsonl), [`data/small.jsonl`](data/small.jsonl), [`data/sysfs.jsonl`](data/sysfs.jsonl), [`examples/reuse_bench.rs`](../../../examples/reuse_bench.rs)
- **Environment (C5 disclosure):** 4-vCPU KVM VM (`Intel(R) Xeon(R) CPU @ 2.30GHz`, Haswell, AVX2 + PCLMULQDQ, 45 MiB L3, 15 GiB RAM, Ubuntu 24.04, `rustc 1.99.1`), all builds/tests/benchmarks serialized under `flock /tmp/mibz2-heavy.lock`. All measurements are paired alternating rounds (5 rounds, fresh OS subprocess per arm/round) with zero CPU-specific gates.

---

## 1. Executive Summary

1. **Both reuse axes win, and they dominate opposite workloads:**
   - **On one large file (`1× wikidata.bz2`, 209.7 MB decoded, 431 blocks, 12 streams, `t = 4`):**
     - **Caller-supplied output buffer ONLY (`O_caller_slice`, `try_decode_into`-style)** delivers most of the repeat-call gain: repeat wall drops **`604.6 -> 493.2 ms` (`-18.4%` vs `decode_parallel`, `-10.5%` vs ungated fresh direct `551.1 ms`)**, cutting minor page faults **`-90.5%` (`59,255 -> 5,623`)** and kernel `stime` **`-91.5%` (`219.0 -> 18.6 ms`)**. Reason: `~51,000` of the `56,500` page faults are demand-zeroing the fresh 210 MB output buffer.
     - **Reusable decoder ONLY (`D_reusable_vec`, fresh `Vec<u8>` output)** saves `~5,050` scratch faults and `~11 ms` `stime`, but fresh 210 MB output allocation still dominates (`555.5 ms` repeat, `51,430` faults, `164.8 ms` `stime`).
     - **Combining BOTH (`DO_slice` / `DO_buf`)** wins across every metric: repeat wall **`481.6 ms` (`DO_slice`, `-20.3%` vs baseline)** / **`482.3 ms` (`DO_buf`, `-20.2%`)**, cutting repeat minor faults **`-99.6%` (`258` / `188` vs `59,255`)**, repeat kernel `stime` **`-99.1%` (`1.9 ms` / `4.1 ms` vs `219.0 ms`)**, and peak RSS **`-16.6%` (`236.1 MB` vs `283.0 MB`)** — while **first-call** total time (including `0.80 ms` constructor) is ALSO **`-13.6%` faster** than baseline (`530.2 / 533.5 ms` vs `613.7 ms`) because ungated direct placement removes the feeder/assembler copy and extra RSS!
   - **On many small files (128 mixed `.bz2` files, 30.73 MB decoded, 204 blocks, `t = 4`):**
     - Shipped `decode_parallel(data, 4)` (`368.1 ms` repeat, `243.6 ms` kernel `stime`) is **`1.61×` SLOWER than single-threaded `mibz2::decode`** (`229.3 ms`) because per-file thread spawn/teardown dominates.
     - Here the dominance order **inverts**: **reusable decoder ONLY (`D_reusable_vec`: `205.6 ms` repeat, `9.9 ms` `stime`)** beats **caller-buffer ONLY (`O_caller_slice`: `211.3 ms`, `24.7 ms` `stime`)**, because small output `Vec`s stay warm in glibc's heap while per-file `Scratch<OpenCells>` + thread spawn churn dominates!
     - **Combining BOTH (`DO_buf`: `198.1 ms` repeat, `130` faults, `10.6 ms` `stime`, `24.6 MB` RSS)** is **`-46.2%` (`1.86×` faster) vs `decode_parallel`** and **`-13.6%` faster than single-threaded `decode`** at the **exact same `24.6 MB` peak RSS**! Even on Pass 0 (cold process + constructor), `DO_buf` (`219.6 ms`) and `DO_slice` (`207.8 ms`) beat both `decode_parallel` (`406.5 ms`) and single-threaded `decode` (`242.3 ms`)!
2. **Quantified safe-Rust `&mut Vec<u8>` `memset` tax vs `OutputBuf`:**
   - Reusing a plain `&mut Vec<u8>` via `out.clear(); dec.decode_into(data, &mut out)` requires safe Rust to re-zero the cleared capacity via `resize(budget, 0)` before direct placement, costing **`+46.2 ms` (`+9.6%`)** on 1× Wikidata (`528.5 ms` vs `482.3 ms`).
   - A 100% safe **`OutputBuf`** (holding initialized backing memory behind `valid_len`) matches raw `&mut [u8]` (`482.3 vs 481.6 ms` on large, `198.1 vs 204.6 ms` on small) with **zero `memset`**, **zero `unsafe`**, **auto-growing capacity**, and **lowest RSS (`236.1 MB`)**.
3. **Quantified `0`-`unsafe` vs B5-audited `ScopedPool` trade-off:**
   - `#![forbid(unsafe_code)]` `SafeParallelDecoder` (`DO_slice_safe`: `502.9 ms` large repeat, `255.8 MB` RSS; `DO_vec_copy`: `202.4 ms` small repeat) adds **`+21.3 ms` (`+4.4%`) and `+18.7 MB` RSS** on 1× Wikidata (from copying compressed input + block buffers) compared to B5-audited `ScopedPool` (`DO_slice` `481.6 ms`, `DO_buf` `482.3 ms`, `236.1 MB`), while still delivering `-16.8%` on large and `-45.0%` on small vs baseline. Both can sit behind the exact same public API.
4. **Internal `StreamDecoder::new` sysfs topology cache (`MachineCache`):**
   - Caching immutable per-CPU `(physical_package_id, core_id)` pairs inside `MachineCache` while keeping `/proc/self/status` `Cpus_allowed_list` live on every call cuts warm `Plan::for_threads(4)` time **`-77.1%` (`100.39 -> 22.98 µs`, `4.37×` faster on 4-vCPU VM)** while reacting immediately to runtime affinity changes (verified by `Recording` unit test).
5. **Strict error safety verified:**
   - Every arm matches `mibz2::decode` / `mibz2::decode_parallel` output hash (`38e3c98a3b10adaa` on Wikidata, `92d3a620f526a06e` on 128 small files) and exact `Error { kind, block, bit }` across adversarial corrupt mid-block, bad block CRC, bad stream combined CRC (including stream 2 of a 2-stream input), truncated, trailing garbage, empty, high-expansion RLE1, `BufferTooSmall`, and worker/caller panic unwind tests — never exposing unverified bytes as valid.

---

## 2. Prior Evidence Summary

- `frontier/claims/parallel-decoder-pool-and-sysfs-cache.toml` & `docs/journal/2026-11-27-explore/parallel-lifecycle-ramp-drain-teardown.md`: Established that single-use `StreamDecoder` pays `3,103–10,937` minor faults and `10–40 ms` kernel `stime` per warm call from per-call thread spawn + glibc arena churn, and `StreamDecoder::new` re-opened `2 × N_cpus` sysfs files per call (`0.36–0.61 ms` on 2-vCPU VM, `~1–2 ms` on 20-CPU i9). A safe `WarmPool` cut warm wall `-12.6%` (`wikidata t=8`) to `-56.8%` (`onebyte`).
- `origin/build/sysfs-cache-and-zero-copy-slice` (`d00cad45`): Preserved prototype for per-CPU sysfs caching + zero-copy `SliceSource` `decode_parallel`. On current `origin/master` (`f49c30fab`), `MachineCache` (`FACTS`) caches `l3`, `i9_cpus`, and `machine`, but `physical_cores_of()` STILL re-opens `2 × N_cpus` sysfs files on every `Plan::for_threads` / `StreamDecoder::new` call.
- `src/placed/contiguous.rs` (`#3486`, `#3612`): Introduced `placed::contiguous::try_decode_into(data, dst: &mut [u8], workers) -> Option<usize>` and `#3612`'s deferred interval tour (`Program::finish`, 5.76 GB/s on Wikidata x4 on i9), currently CPU-gated inside `decode_parallel` via `parallel::pool_workers_here` (i9-10900K unpinned at >=10 threads) and spawning fresh scoped threads + fresh `Decoder`/`Buffer` on every call.

---

## 3. Measured Results (5 Paired Alternating Rounds, `t = 4`, Fresh Subprocess per Arm/Round)

### 3.1 Large File: `1× wikidata.bz2` (`11,854,933 B -> 209,700,196 B`, 431 blocks, 12 streams)

Every arm verified bit-exact (FNV-64 `38e3c98a3b10adaa`, `209,700,196` bytes) across all 5 rounds × 5 calls.

| Arm | Ctor (ms) | First Total (ms, IQR) | Repeat (ms, IQR) | vs B0 (1st / Rep) | 1st Flt | Rep Flt | 1st User+Sys (ms) | Rep User+Sys (ms) | Peak RSS (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `B0_baseline_par` (`decode_parallel`) | 0.00 | 613.7 `[610.2, 628.3]` | 604.6 `[601.7, 613.0]` | baseline | 60,689 | 59,255 | 981.3 + 257.4 | 963.3 + 219.0 | 283.0 |
| `B1_fresh_direct` (ungated direct) | 0.00 | 547.1 `[544.6, 562.7]` | 551.1 `[550.5, 559.0]` | `-10.9%` / `-8.8%` | 56,378 | 56,481 | 943.6 + 174.4 | 933.2 + 176.0 | 241.9 |
| `O_caller_slice` (caller buf only) | 0.03 | 529.4 `[528.5, 546.8]` | 493.2 `[486.8, 515.3]` | `-13.7%` / **`-18.4%`** | 56,259 | 5,623 | 975.2 + 158.7 | 909.5 + 18.6 | 242.6 |
| `D_reusable_vec` (decoder only) | 1.17 | 562.3 `[555.6, 563.1]` | 555.5 `[553.7, 572.2]` | `-8.4%` / `-8.1%` | 56,470 | 51,430 | 932.4 + 186.3 | 933.8 + 164.8 | 236.9 |
| **`DO_slice`** (decoder + `&mut [u8]`) | 0.80 | **530.2** `[529.7, 531.8]` | **481.6** `[481.4, 495.0]` | **`-13.6%` / `-20.3%`** | 56,336 | **258** | 921.0 + 168.0 | **884.5 + 1.9** | 237.1 |
| **`DO_buf`** (decoder + `OutputBuf`) | 0.80 | **533.5** `[529.7, 546.3]` | **482.3** `[479.8, 487.3]` | **`-13.1%` / `-20.2%`** | 56,269 | **188** | 910.8 + 159.7 | **885.0 + 4.1** | **236.1** |
| `DO_vec_resize` (decoder + `&mut Vec`) | 0.82 | 532.2 `[526.5, 535.3]` | 528.5 `[526.6, 533.4]` | `-13.3%` / `-12.6%` | 56,309 | 2,141 | 964.5 + 137.7 | 930.7 + 6.3 | 266.8* |
| `DO_vec_copy` (0-unsafe + `&mut Vec`) | 0.73 | 587.0 `[580.1, 621.2]` | 514.9 `[505.1, 525.0]` | `-4.4%` / `-14.8%` | 61,561 | 151 | 969.4 + 200.4 | 980.8 + 3.7 | 255.7 |
| `DO_slice_safe` (0-unsafe + `&mut [u8]`) | 0.98 | 581.4 `[576.2, 615.6]` | 502.9 `[496.6, 505.2]` | `-5.3%` / `-16.8%` | 61,546 | 160 | 949.8 + 209.4 | 938.5 + 3.0 | 255.8 |

*\*Why `DO_vec_resize` incurs both `+46.2 ms` repeat wall AND `+30.7 MB` higher RSS (`266.8 vs 236.1 MB`): on Call 0, `demand_zero::try_zeroed(budget)` (~240 MB virtual) faults only the `209.7 MB` actually written; the ~30 MB budget slack stays unfaulted. With `OutputBuf` (`DO_buf`), repeat calls never re-zero `buf`, keeping the 30 MB slack unfaulted (`188` repeat faults, `236.1 MB` RSS, `482.3 ms`). With plain `&mut Vec<u8>` (`out.clear()` + safe `out.resize(budget, 0)`), Call 1 explicitly `memset`s all ~240 MB, faulting the extra ~7,966 pages (`+30.7 MB` RSS) and paying `+46.2 ms` of `memset` on every repeat call.*

### 3.2 Many Small Files: 128 Mixed `.bz2` Files (`3,715,658 B -> 30,729,184 B`, 204 blocks, max file `1.55 MB`)

Corpus composition: 32 tiny 1-block (1–32 KiB), 48 medium 1-block (64–450 KiB), 32 small multi-block (2–4 blocks), 8 multi-stream, 8 empty streams. Every arm verified bit-exact (FNV-64 `92d3a620f526a06e`, `30,729,184` bytes).

| Arm | Ctor (ms) | File 0 (ms) | Pass 0 Total (ms, IQR) | Repeat Pass (ms, IQR) | vs B0_par (P0 / Rep) | vs B0_seq (Rep) | P0 Flt | Rep Flt | Rep User+Sys (ms) | Peak RSS (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `B0_baseline_par` (`decode_parallel`) | 0.00 | 3.28 | 406.5 `[392.4, 406.6]` | 368.1 `[363.2, 378.5]` | baseline | `+60.5%` | 14,823 | 6,540 | 343.1 + 243.6 | 30.5 |
| `B0_baseline_seq` (`decode`, 1T) | 0.00 | 0.41 | 242.3 `[240.3, 243.3]` | 229.3 `[222.1, 231.7]` | `-40.4%` / `-37.7%` | baseline | 10,441 | 6,010 | 208.9 + 17.1 | **24.6** |
| `B1_fresh_direct` (ungated direct) | 0.00 | 1.60 | 469.9 `[446.8, 481.2]` | 411.2 `[410.0, 420.1]` | `+15.6%` / `+11.7%` | `+79.3%` | 18,060 | 5,713 | 408.6 + 213.6 | 34.1 |
| `O_caller_slice` (caller buf only) | 0.01 | 0.53 | 224.1 `[223.7, 231.7]` | 211.3 `[209.1, 212.0]` | `-44.9%` / `-42.6%` | `-7.9%` | 5,479 | 1,498 | 273.5 + 24.7 | **24.6** |
| `D_reusable_vec` (decoder only) | 0.80 | **0.26** | 227.2 `[225.0, 230.5]` | 205.6 `[200.9, 207.9]` | `-44.1%` / `-44.1%` | `-10.3%` | 9,699 | 968 | 247.0 + **9.9** | 26.6 |
| `DO_slice` (decoder + `&mut [u8]`) | 1.19 | **0.25** | **207.8** `[205.3, 227.8]` | 204.6 `[197.8, 213.8]` | **`-48.9%`** / `-44.4%` | `-10.8%` | 4,426 | 135 | 244.3 + 11.2 | **24.6** |
| **`DO_buf`** (decoder + `OutputBuf`) | 0.66 | 0.45 | 219.6 `[215.7, 220.4]` | **198.1** `[191.5, 205.0]` | `-46.0%` / **`-46.2%`** | **`-13.6%`** | 4,469 | **130** | **236.1 + 10.6** | **24.6** |
| `DO_vec_resize` (decoder + `&mut Vec`) | 0.78 | 0.26 | 216.6 `[214.4, 227.8]` | 204.5 `[199.9, 206.2]` | `-46.7%` / `-44.5%` | `-10.8%` | 4,418 | 162 | 243.0 + 15.5 | **24.6** |
| `DO_vec_copy` (0-unsafe + `&mut Vec`) | 0.91 | 0.34 | 230.5 `[223.3, 240.3]` | 202.4 `[198.3, 216.0]` | `-43.3%` / `-45.0%` | `-11.7%` | 4,742 | 153 | 256.0 + 12.1 | 25.2 |
| `DO_slice_safe` (0-unsafe + `&mut [u8]`) | 0.94 | **0.24** | 223.5 `[215.6, 224.8]` | 205.8 `[202.5, 206.9]` | `-45.0%` / `-44.1%` | `-10.3%` | 4,602 | 156 | 252.2 + 14.0 | 24.7 |

*(Thread-scaling check on `DO_buf` over the same 128 small files: `t = 1` achieves `0` repeat minor faults, `0.0 ms` repeat `stime`, and `14.0 MB` peak RSS at `~244 ms`; `t = 2` reaches `~210 ms` at `17.7 MB` RSS; `t = 4` reaches `198.1 ms` at `24.6 MB` RSS — scaling monotonically with zero small-file regression.)*

### 3.3 Sysfs Topology Cache Microbenchmark (5 Fresh Procs × 50 Warm Iters)

| Operation | Median (µs) | IQR `[Q1, Q3]` (µs) | Notes |
|---|---:|---:|---|
| Uncached `physical_cores` (`/proc/self/status` + `2×4` sysfs opens) | 100.39 | `[99.89, 100.87]` | Scales linearly with `N_cpus` (`~1–2 ms` on 20-CPU i9) |
| Cached `Plan::for_threads(4)` (cold first call) | 230.27 | `[230.15, 232.25]` | Populates `FACTS` once per process |
| Cached `Plan::for_threads(4)` (warm repeat calls) | **22.98** | `[22.93, 23.18]` | **`-77.1%` (`4.37×` faster)**; still reads `/proc/self/status` live |
| `StreamDecoder::new(4, 16, k)` (warm, with sysfs cache) | 233.90 | `[233.86, 236.84]` | Spawns 4 workers + scanner per call |
| `ParallelDecoder::new(4)` (one-time pool construction) | **151.28** | `[147.49, 158.39]` | Paid once; amortized to `0 µs` across all subsequent decodes |

---

## 4. Verification & Error-Safety Testing

- **Full `cargo test` suite passed with 0 failures** across all unit tests, integration tests, and doc-tests (`tests/in_place.rs`, `tests/lazy_admission.rs`, `tests/lazy_workers.rs`, `tests/mtf_checkpoints.rs`, `tests/mtf_kernels.rs`, `tests/pipelined.rs`, `tests/read_api.rs`, `tests/reader_panic.rs`, `tests/service.rs`, `tests/service_default.rs`, `src/lib.rs` unit + doc tests).
- Dedicated unit & adversarial tests in `src/reusable.rs`, `src/reusable_safe.rs`, and `src/parallel.rs`:
  - Byte-exactness across empty streams, 1-block, multi-block, multi-stream, and >900 KiB high-expansion RLE1 across `t ∈ {1, 2, 4}` and repeat calls (including after `shrink_to_fit()`).
  - Adversarial error injection (`empty`, `not-bz2`, `header-only`, corrupt mid-stream block, bad block CRC, bad combined CRC on stream 1 and on stream 2 of a 2-stream input, truncated mid/tail, trailing garbage, and `BufferTooSmall` at `[0, 1, 1024, len/2, len-1]`):
    - Exact `Error { kind, block, bit }` parity against `mibz2::decode`.
    - `decode_into(&mut Vec<u8>)` preserves pre-existing prefix (`b"KEEP_ME"` / `b"SAFE_PREFIX"`) and NEVER advances `len`.
    - `decode_into_buf(&mut OutputBuf)` resets `as_slice()` to `&[]`.
    - `decode_into_slice(&mut [u8])` scrubs written prefix bytes to `0` (verified no 32-byte plaintext window survives in `dst`).
    - Decoder remains completely healthy and reusable after all errors.
  - `ScopedPool` panic/unwind safety: both simulated worker panic and simulated caller panic unwind cleanly through `FinishGuard`, join all workers, and leave the pool reusable.
  - `MachineCache::physical_cores` reactivity test: verifies repeat calls open ONLY `/proc/self/status` (zero sysfs opens) and immediately reflect `Cpus_allowed_list` changes (`0-7 -> 0-3`).
- Full proposed public API shape and owner decision points are documented in [`API_PROPOSAL.md`](API_PROPOSAL.md).

# In-memory `fill_buf` throughput gap: reconciliation and `par_fused` single-phase lifecycle

Investigating why `v0.5.38` History shows **7.762 GB/s (~108.1 ms)** on `BzReader::parallel_in_memory` (`fill_buf`, Wikidata ×4, 10 threads, i9-10900K) while `#3789` measured **8.877 GB/s (94.494 ms)** using `decode_into_with_stats`.

**Chosen distinct mechanism:** **scheduling and buffer lifecycle** inside `src/pooled/par_fused.rs` (`#![forbid(unsafe_code)]`, zero changes to hot decode kernels, `Cargo.toml`, `src/read.rs`, `src/parallel.rs`, or `#4110/#4111/#4113` queue registrations).

No hardware queue run, no heavy CI, and no production merge were performed here. All local timings below are from a 4-vCPU **Intel Xeon Platinum 8581C** VM (Rust `1.99.1`), NOT the i9-10900K.

## 1. Independent reconciliation (historical runs are NOT apples-to-apples)

| Dimension | `#3789` (`b607368c`, `94.494 ms` / `8.877 GB/s`) | `bench-factorial-v5-i9` (`arm15_RBSM` = `S*`, `98.64 ms` / `8.50 GB/s`) | `v0.5.38` History (`bench-release-in-memory`, `108.07 ms` / `7.762 GB/s`) |
|---|---|---|---|
| Source & features | `b607368c`: `par-fused,worker-kernel-stack,split-flatq,retained-ranks` (on `#3780` `6efb039e`, `98.614 ms`) | `1b0559de`: `par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2` (no `split-flatq`, `#3800` STOP) | `d89d109f`: default `0.5.38` (`S*` + `front-ranks,out-scratch-flat,settled-ranks`) |
| Entrypoint | `par_fused::decode_into_with_stats` | `par_fused::decode_into_with_stats` | `BzReader::parallel_in_memory` (`PoolRead::fill_buf`/`consume` over same `par_fused.rs`) |
| Warm-up | 1 full 838.8 MB warm decode in-process (`research/retained-rank-transfer/clock.rs`) | 1 full 838.8 MB warm decode in-process (`v5/clock.rs`) | **Fresh process, zero warm decode** (`examples/ab.rs`) |
| Consumer work inside timer | `len` + `first` + `last` only (`VERIFY=false`) | `len` + `first` + `last` only (`VERIFY=false`) | **Full 4-lane multiply-rotate `Hash::update` on all 838,800,784 bytes on the calling thread (`worker #10`)** |
| Input & CRC | `wikidata.bz2.repeat(4)` in memory outside timer; all block + stream CRCs inside | same | `fs::read("wikidata-x4.bz2")` outside `last_byte_s - read_s`; all block + stream CRCs inside |
| Thread affinity | `--unpinned` (20 logical CPUs, `--prespin-ms 100`) | `--unpinned` (20 logical CPUs) | **Pinned** 1 CPU/core (10 CPUs, `settle_policy.py --family pinned`) |
| Timer boundaries | `decode_into_with_stats` entry to return (includes thread spawn, scan, decode, join, pool drop) | same | `last_byte_s - read_s` (includes `Machine::here()`/`pool_workers_here`, `Lent::new`, decode, `Hash::update`, and `stop()` join + free inside EOF `fill_buf`; excludes `drop(reader)`) |

**Key structural facts verified from git history:**
1. **`src/pooled/par_fused.rs` is byte-for-byte identical between `b607368c` and `master` (`bfa29cfd` / `0.5.38`).** There is zero hidden adapter regression between `#3789` and `0.5.38`.
2. **Release History jump (i9-10900K, `wikidata-x4`, 10T, `bench/release-in-memory/`):**
   - `0.5.33` (pre-`par-fused`): `5,611.0 MB/s` lent
   - `0.5.34` (`par-fused`): `7,101.7 MB/s` lent (`6,845.3` read)
   - `0.5.35` (`S*`): `7,735.8 MB/s` lent (`7,240.7` read)
   - `0.5.38` (`S*`): `7,761.5 MB/s` lent (`7,207.9` read, `mem_lent` `6,049.4`)
3. **Why the 13.6 ms (`94.494 -> 108.07 ms`) gap splits into two distinct parts:**
   - **Decoder/pin gap (`94.494 -> 98.64 ms`, +4.15 ms):** `#3789` (`b607368c`, `split-flatq` + `retained-ranks`, no B/S/M) vs `v5` `arm15_RBSM` (`S*` = R+B+S+M, no `split-flatq`). Note `#3800` stopped `split-flatq` because `runs_10t` regressed `1.1459x` on non-Open blocks and `l2_rqsts.miss` was flat (`0.9996x` D / `0.9953x` J), while gains came from `branch-misses` (`0.9572x`) and `LLC-load-misses` (`0.9160x`). Also `6efb039e` itself drifted from `98.614 ms` (`#3789`) to `101.53 ms` (`#3800`) across separate days.
   - **Harness/lifecycle gap (`98.64 -> 108.07 ms`, +9.43 ms):** `ab.rs` runs `Hash::update` over 838.8 MB **on the calling thread inside the timer**, runs **fresh** (no warm-up), calls `Machine::here()`, and runs **pinned** to 10 cores.

## 2. Same-source (`bfa29cfd` / `0.5.38`) matched reproduction & stage pricing (4-vCPU Xeon 8581C)

From `results/baseline-4t-10t-cpu-faults.log` and `results/baseline-4t-stages.log` (Wikidata ×4, 838,800,784 B, 1,724 blocks; **932 Open ≥850 KiB + 792 runt <64 KiB**, `p25 = 24 B`):

- **`Machine::here()` + `pool_workers` (`dispatch`):** `498.1 µs` fresh, `110.2 µs` warm (`< 0.5 ms`).
- **Matched endpoint-only internal vs public `fill_buf`:**
  - `4T` warm: `int-end` `956.8 ms` CPU vs `pub-end` `1,015.8 ms` CPU (earlier 5-round run: `977.7` vs `955.6 ms` CPU) — **level within noise**.
  - `10T` warm: `int-end` `993.6 ms` CPU vs `pub-end` `1,003.4 ms` CPU (`+9.8 ms` total CPU = `~1 ms` wall on 10 cores).
- **Adding `ab.rs` `Hash::update` on the calling thread (`int-hash` / `pub-hash` vs `end`):**
  - `4T` warm: `956.8 -> 1,094.6 ms` CPU (`+137.8 ms` CPU; `hash_ms` inside loop `106.0–112.7 ms`).
  - `10T` warm: `993.6 -> 1,186.3 ms` CPU (`+192.7 ms` CPU; `hash_ms` inside loop `111.5–114.2 ms`).
  - `pub-read4m-hash` (`read` 4 MiB): `hash_ms` `74.8–85.0 ms` (faster per byte after `memcpy`, which itself costs the `inmem` vs `inmem_lent` gap: `7,207.9` vs `7,761.5 MB/s` on i9).
- **Lifecycle waste discovered on every call (even warm!):**
  - `t=4`: `minflt = 5,447–5,764` (~22.5 MiB), `pool_misses = 12–13`, `small_blocks = 792`.
  - `t=10`: `minflt = 12,076–13,335` (**~51 MiB** of demand-zero faults every call, `sys = 34.6–61.6 ms`!), `pool_misses = 25–26` (~24.8 MiB of ~956 KiB buffers), `small_blocks = 792` (**45.9%** of all blocks).
  - Baseline `strace -c -f` at `10T pub-end_fresh`: **`clone3 = 18`**, `mmap = 130`, `munmap = 105` (two-phase spawn: 9 threads for `magic_scan`, join all 9, spawn 9 new threads for decode, join all 9).

## 3. Matched `clock.rs` pin comparison (10T, 7 interleaved rounds, Xeon 8581C)

From `results/pins-clock-10t.log` (all builds verified exact hash `8ce2b0adf3117fb8-0000000000042fc4`, `838,800,784 B`):

| Build (exact `clock.rs`, locked Rust 1.99.1) | CPU median (ms) | CPU vs HEAD | Wall median (ms) | Peak RSS (KiB) |
|---|---:|---:|---:|---:|
| `6efb039e` (`split-flatq`) | `1,090.0` | `1.1237x` | `593.37` | `120,164` |
| `b607368c` (`split-flatq` + `retained-ranks`) | `1,080.0` | `1.1134x` | `574.40` | `124,064` |
| `HEAD` `bfa29cfd` (`0.5.38` `S*`) | **`970.0`** | **`1.0000x`** | `588.68` | `125,852` |

`HEAD` (`S*`) used **11.3% less CPU** than `b607368c` in **7/7** rounds on Xeon 8581C. Because Xeon 8581C has a different cache/branch geometry than Comet Lake i9-10900K, we do **not** resurrect `split-flatq` here; the i9 diagnostic below compares `b607368c` vs `HEAD` directly on the i9.

## 4. Mechanism implemented & kept (`src/pooled/par_fused.rs`, `#![forbid(unsafe_code)]`)

Only `src/pooled/par_fused.rs` changed (`+293 / -115` lines):
1. **Single-phase worker pool (`Pool::new_shell` + `worker_entry` + `finish_scan` + `OnceLock<ScanPlan>`):** spawns the `cores - 1` background workers **once** for both magic scanning and block decoding (zero second spawn/join; handles `MAX_BLOCKS`, spawn failure, panic, and early drop via `abort_scan`/`halt`). Single-lock `worker_entry` avoids unlock+relock between stripe publish and barrier wait.
2. **Lockless per-worker `LocalStats`:** accumulates `small_blocks`, `pool_hits`, `pool_misses`, `main_decoded`, `worker_decoded` in thread-local structs and merges once at exit (`decode_into_inner`; `Lent` skips unused stats merges). Eliminates `792` mutex acquisitions on Wikidata ×4's `< 64 KiB` runt blocks.
3. **Fused `try_take_with_recycle(i, spent)`:** recycles the previously delivered buffer inside the same mutex acquisition that checks/takes `results[i]` (eliminates back-to-back lock/unlock on every delivered block).

**Rejected variant (`WINDOW_PER_CORE = 2`, `results/fault-probe-cand-w2.log` & `results/ab-3way-w4-w2.log`):**
Even though `W=2` reduced `pool_misses` (`26 -> 15` at 10T, `13 -> 7` at 4T), `minflt` (`12,085 -> 9,738`), and `maxrss` (`96,328 -> 93,862 kB`), it **more than doubled `nvcsw`** (`409 -> 903` at 4T end, `1,485 -> 4,222` at 10T end, `1,992 -> 4,650` at 10T hash) and **regressed wall time in every cell** (`546 -> 718 ms`, `801 -> 965 ms`, `574 -> 646 ms`, `642 -> 739 ms`) by starving workers behind the calling thread. Reverted to `WINDOW_PER_CORE = 4`.

## 5. Verification (deterministic counters, A/B, exactness, malformed parity, codegen)

- **OS syscall counters (`strace -c -f`, `10T pub-end_fresh`, `results/strace-final-cand.txt`):**
  - `clone3`: **`18 -> 9`** (-50% thread spawns/joins)
  - `mmap`: **`130 -> 121`** (-9 mappings)
  - `munmap`: **`105 -> 100`** (-5 unmappings)
- **Interleaved paired A/B (`BASE` `bfa29cfd` vs `CAND` `W=4`):**
  - 3-way interleaved (`results/ab-3way-w4-w2.log`, 6 rounds):
    - `t=4 pub-end_fresh`: CPU `977.3 -> 923.0 ms` (`-5.6%`), wall `652.6 -> 545.8 ms` (`-16.4%`)
    - `t=4 pub-hash_fresh`: CPU `1,060.3 -> 1,031.4 ms` (`-2.7%`), wall `844.7 -> 801.0 ms` (`-5.2%`)
    - `t=10` (oversubscribed on 4 vCPUs): CPU `1,022.6 -> 1,020.3 ms` (`end_fresh`), `1,110.8 -> 1,124.4 ms` (`hash_fresh`), `eof_ms` `5.20 -> 1.66 ms`.
  - Earlier 10-round paired A/B (`results/ab-10r-base-vs-cand.log`, pre-single-lock `worker_entry`): `t=10 pub-hash_fresh` CPU `1,181.2 -> 1,140.5 ms` (`0.9767 [0.9607, 0.9930]`).
- **Tests & lint:** `cargo test --release --locked --lib pooled::par_fused::tests` (`5/5 passed`), `cargo clippy --locked --lib -- -D warnings` (clean).
- **Held-out corpora & malformed parity (`results/heldout-malformed.txt`, `t ∈ {1, 2, 4, 10}`):**
  - 9/9 corpora exact (`wikidata`, `wikidata-x4`, `text`, `text-x8`, `runs`, `pattern`, `records`, `random`, `onebyte`) across `BzReader::parallel_in_memory_as` (`fill_buf`), `decode_into_with_stats`, and `BzReader::parallel`.
  - 132 malformed/truncated/trailing-junk/bit-flip cases (3 corpora × 4 thread counts × 11 cases) matched `BzReader::parallel` prefix bytes, `ErrorKind`, and message.
- **Hot-kernel codegen:** zero edits outside `src/pooled/par_fused.rs`; `#![forbid(unsafe_code)]`; `nm -C` over `mibz2::{open,runs,crc,magic_avx2}::` reports `140` symbols in both `diag_base` and `diag_cand`, differing only in `Lent::next`'s closure index (`{closure#0}` vs `{closure#1}`).

## 6. Proposed short, matched i9 diagnostic (NOT queued)

Run on the i9-10900K (~2–3 minutes wall, no edits to `bench/workstation-queue.txt` or `#4110/#4111/#4113`):

1. Build three locked release libraries (`target/base`, `target/cand`, and `b607368c` `clock.rs`) with Rust `1.99.1`, then compile `research/inmem-lent-gap-lifecycle/diag.rs` against `base` and `cand`.
2. Run 10 interleaved rounds on `wikidata-x4.bz2` at 10 threads:
   - **Attribution (on `base`):** `{int-end, pub-end, pub-hash}` × `{fresh, warm}` × `{taskset -c 0-9 (pinned), unpinned}` — isolates exact i9 ms cost of (a) `ab.rs` `Hash::update`, (b) fresh vs warm, (c) pinned vs unpinned, and (d) `fill_buf` adapter vs `decode_into_with_stats`.
   - **Candidate A/B (`cand` vs `base`):** `pub-end_fresh`, `pub-hash_fresh`, `pub-end_warm` (unpinned and pinned 10T), checking `wall_ms`, `user_ms`, `sys_ms`, `minflt`, `nvcsw`, `create_ms`, `eof_ms`, `rss_kb`.
   - **Pin check (`b607368c` vs `base`):** `clock.rs` (unpinned 10T, 10 paired rounds) to resolve whether `split-flatq`'s Comet Lake branch/LLC advantage still beats `0.5.38` `S*` on the same clock.
3. **Decision rule (pre-registered):** adopt single-phase `par_fused` only if `pub-end_fresh` and `pub-hash_fresh` show `wall_ratio <= 0.995` (or upper 95% CI `< 1.00`) without regressing `pub-end_warm` or peak RSS (`<= 1.02x`). Only open a `split-flatq` subset follow-up if `b607368c` beats `base` (`0.5.38` `S*`) beyond the 95% CI on matched `clock.rs`.

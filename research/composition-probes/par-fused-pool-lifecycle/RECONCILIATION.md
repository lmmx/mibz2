# Historical Reconciliation: `0.5.38` History (`7.762 GB/s`) vs `#3789` (`8.877 GB/s`) vs `S*` vs `master`

All pins, diffs, and runner settings below were verified directly from this clone (`origin/master` = `d870a2a507eedc3171ce3de4f20aa15831b74179`, Rust `1.99.1 (58cf8f9c3 2026-10-13)`).

## 1. Exact Feature Sets, Commits, and Recorded i9-10900K Results (Wikidata x4, 838,800,784 B, 1,724 blocks, 10T)

| Label | Exact Commit | Cargo Features | Runner & Sink | Affinity | Warm-up | Recorded i9 Wall / GB/s | Verdict / Status |
|---|---|---|---|---|---|---:|---|
| `#3780` control | `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` | `par-fused,worker-kernel-stack,split-flatq` | `clock.rs` (`decode_into_with_stats`, 2 B/block endpoint) | `--unpinned` (20 CPUs) | 1 in-proc warm | `98.614 ms` (`8.506 GB/s`) D / `99.295 ms` J | `#3800` STOP (`runs_10t` `1.1459x`, RSS `1.214x`) |
| `#3786`/`#3789` A1 | `b607368cb83d9449b9428da01ed86b6e6b2c4481` | `par-fused,worker-kernel-stack,split-flatq,retained-ranks` | `clock.rs` (`decode_into_with_stats`, 2 B/block endpoint) | `--unpinned` (20 CPUs) | 1 in-proc warm | **`94.494 ms` (`8.877 GB/s`) D** / `94.980 ms` J | KEEP (development screen only) |
| `#3857` `S*` (`arm15_RBSM`) | `1b0559ded49b8db768ea1b15fd95e8f22ece7794` | `par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2` (no `split-flatq`) | `runner.rs` (`decode_into_with_stats`, no hash in clock) | `--unpinned` (20 CPUs) | 1 in-proc warm | `98.64 ms` (`8.50 GB/s`) D / `98.73 ms` J | `#3858` shipped `S*` in `0.5.35` |
| `v0.5.38` History | `d89d109f5d5f2458df3f8b4fb45db764ed0a9d83` | `default` (`S*` + `out-scratch-flat` + `front-ranks`; no `split-flatq`, no `settled-ranks`) | `examples/ab.rs` `mibz2-inmem-lent` (`BzReader::parallel_in_memory`, `fill_buf`, **4-lane `Hash::update` on all 838.8 MB**) | `--spread` (**pinned CPUs 0–9**) | **fresh process** (no warm decode) | **`108.07 ms` (`7.762 GB/s`)** (`inmem` copy: `116.37 ms`) | `0.5.38` History record |
| `master` (post-`#4027`) | `d870a2a507eedc3171ce3de4f20aa15831b74179` | `default` (**+ `settled-ranks` `#4027` at `1e842bc17`**) | Both APIs share identical `src/pooled/par_fused.rs` | depends on caller | both measured here | VM probe below | Current `master` |

**Verified zero-diff check:**
- `git diff 6efb039e..HEAD -- src/pooled/par_fused.rs`: **0 lines**.
- `git diff b607368c..HEAD -- src/pooled/par_fused.rs`: **0 lines**.
- `git diff v0.5.38..HEAD -- src/pooled/par_fused.rs src/read.rs src/parallel.rs`: **0 lines**.

So the entire `13.58 ms` (`108.07 - 94.494 ms`) historical gap splits into **two disjoint parts**:
1. **`4.15 ms` (`98.64 - 94.494 ms`) — decoder/feature delta (NO `fill_buf`, NO `Hash::update`):**
   - `#3789` (`b607368c`) ran `split-flatq` + `retained-ranks` (`src/runs/split16/retained.rs`), **without** `atlas-elim-bm8`, `atlas-settle-v6`, `atlas-magic-avx2`, or `front-ranks`.
   - `S*` (`#3857`/`#3858`, `0.5.35`–`0.5.38`) dropped `split-flatq` (STOP in `#3800` due to `runs_10t` `1.1459x` and RSS `1.214x` on non-Open blocks) and added `B+S+M`.
   - Current `master` additionally includes `#4027` (`settled-ranks`, `src/runs/ranks.rs`, replacing the two-pass front on recycled-buffer readers).
2. **`9.43 ms` (`108.07 - 98.64 ms`) — harness, consumer work, affinity, warm-up, and public-entry delta:**
   - **Consumer hashing inside timer (`ab.rs` vs `clock.rs`):** `clock.rs` reads only 2 bytes/block (`first` + `last`, `3,448 B` total). `ab.rs` `drain_lent` runs 4-lane `Hash::update` over **all `838,800,784 B`** on the **calling thread** (which is also the 10th worker of `par_fused`!).
   - **Thread affinity:** `bench-release-in-memory` (`.just/bench.just:511`) passes `--spread` (**pinned CPUs 0–9**, 1 CPU per physical core). `bench-retained-rank-i9.json` and `bench-factorial-v5-i9` passed **`--unpinned`** (all 20 logical CPUs).
   - **Warm-up:** `clock.rs` executes 1 full in-process warm decode before `Instant::now()`. `ab.rs` runs 1 fresh subprocess per sample with zero warm decode.
   - **Timer boundary:** `ab.rs` `last_byte_s - read_s` wraps `pool_workers_here` (`Machine::here()` sysfs/affinity/cgroup probe) + `Pool::new` + worker spawn + `fill_buf`/`consume` + `Hash::update` + `Lent::stop()` (join + `st.free` drop + `st.results` drop). `clock.rs` wraps `decode_into_with_stats` (same `Pool::new` + spawn + decode + join + drop, minus `pool_workers_here` and minus `Hash::update`).

## 2. Release History Context (`wikidata-x4`, 10T, `bench/release-in-memory/`)

| Release | `inmem` (`Read` 4 MiB) | `inmem_lent` (`fill_buf`) | `inmem_lent` ms | `mem_lent` (`BzReader::parallel`) |
|---|---:|---:|---:|---:|
| `0.5.33` (pre-`par-fused`) | `5594.0 MB/s` | `5611.0 MB/s` | `149.49 ms` | `5634.8 MB/s` |
| `0.5.34` (`+par-fused`, `#3801`) | `6845.3 MB/s` | `7101.7 MB/s` | `118.11 ms` | `5657.5 MB/s` |
| `0.5.35` (`+S*`, `#3858`) | `7240.7 MB/s` | `7735.8 MB/s` | `108.43 ms` | `5692.3 MB/s` |
| `0.5.36` | `7262.1 MB/s` | `7753.3 MB/s` | `108.19 ms` | `5694.0 MB/s` |
| `0.5.37` | `7214.5 MB/s` | `7770.5 MB/s` | `107.95 ms` | `5694.9 MB/s` |
| `0.5.38` (`+#4025` in `mem`) | `7207.9 MB/s` | `7761.5 MB/s` | `108.07 ms` | `6049.4 MB/s` |

## 3. Exactness Note on `v0.5.38` vs `master` (`settled-ranks`)

`master` (`d870a2a50`) adds `settled-ranks` (`#4027`, default feature depending on `front-ranks`) which had **not** shipped in `v0.5.38` (`d89d109f`). In our matched probe we compile `v0538_routes` directly on `master` by disabling `settled-ranks` while keeping all other 0.5.38 default features enabled.

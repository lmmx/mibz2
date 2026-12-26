# `BzReader::parallel_in_memory` (`fill_buf`) vs `#3789` Gap Reconciliation & Adapter Coordination

Claim: `decoder-composition--inmem-lent-adapter-coordination`  
Mechanism: `par-fused-lent-delivery-mutex-fusion`  
Branch: `research/inmem-lent-adapter-coordination` (base `bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0`)

## Summary

We reconciled the **13.58 ms** (108.07 ms vs 94.494 ms) gap between `v0.5.38` History's `BzReader::parallel_in_memory` lent reader (**7.761 GB/s**) and `#3789`'s experimental internal worker (**8.877 GB/s**) on Wikidata ×4 (`838,800,784` B, `1,724` blocks) at 10 threads on the i9-10900K, implemented a cheapest-viable zero-allocation `#![forbid(unsafe_code)]` adapter coordination patch in `src/pooled/par_fused.rs`, verified exact hashes and malformed parity across Wikidata ×4/×1 and 5 held-out corpora, and drafted one short matched i9 diagnostic ([`i9-diagnostic.md`](i9-diagnostic.md), NOT queued).

**Main finding:** the largest part of the History-vs-`#3789` gap is **harness/consumer framing, not thread affinity and not `PoolRead`/`Lent` indirection**:
1. **`ab::Hash::update` on the calling thread** (838.8 MB inside `examples/ab.rs`'s `drain_lent` timer) vs `#3789`/`#3857`'s endpoint/byte-count sink accounts for the dominant **~9 ms wall / ~79 ms CPU** gap between `0.5.38` History (`108.07 ms`, `~1,028.6 ms` timed CPU) and `#3857` `S*` (`99.10 ms`, `950.1 ms` timed CPU). In `0.5.38`'s raw `runs.jsonl` (`origin/evidence` `1d32e4c0`, SHA-256 `61dcb0e0...1f2b9c`), `main` is pinned at `0.12–0.13 s` total (`~0.10–0.11 s` timed after `21 ms` file read) while the 9 background workers sit at `0.09 s` each — hashing saturates the calling thread and removes it from cooperative decoding (`94.494 × 10/9 = 104.99 ms`, `99.10 × 10/9 = 110.11 ms`).
2. **Thread affinity (`--spread` vs `--unpinned`) accounts for `≤ 0.7 ms`:** in `0.5.38` History's exact `runs.jsonl`, 10T pinned (`cpus=0,1,2,3,4,5,6,7,8,9`) is **108.07 ms / 1,049.6 ms CPU**, 12T unpinned (`cpus=all`) is **108.73 ms / 1,049.4 ms CPU**, and 20T unpinned (`cpus=all`) is **108.84 ms / 1,048.5 ms CPU**.
3. **Remaining decoder delta (`S*` vs `#3789` `b607368c`):** **~4.60 ms wall / ~25.1 ms CPU** on the i9-10900K across separate runs (`#3857` `99.10 ms` / `950.1 ms` CPU vs `#3789` `94.494 ms` / `925 ms` CPU). `src/pooled/par_fused.rs` is byte-identical between `b607368c`, `v0.5.38`, and `master` (`bfa29cfd`).
4. **Master already improved over `v0.5.38`:** `#4027` (`settled-ranks`) is on `master` (`bfa29cfd`) but not in `v0.5.38` (`d89d109f`). In our matched 8-round alternating Xeon check, `master` beat `v0.5.38` by **0.9460 [0.9174, 0.9756]** in CPU (`1046.8 → 973.0 ms`) on `internal_ep` warm.

## 1. Complete Reconciliation Table (i9-10900K Evidence Pins)

| Source / Record | Commit & Features | Affinity | Warm-up | Timed Consumer Work | API | Wall (ms) | GB/s | Timed CPU (ms) |
|---|---|---|---|---|---|---:|---:|---:|
| `0.5.38` History (`10T`, `runs.jsonl`) | `d89d109f`: `S*` + `front-ranks` | `--spread` (CPUs 0–9) | fresh | `ab::Hash::update` (838.8 MB) | `BzReader::parallel_in_memory` (`fill_buf`/`consume`) | **108.07** | **7.761** | **~1,028.6** (`1,049.6 − 21.0 read`) |
| `0.5.38` History (`12T`, `runs.jsonl`) | `d89d109f`: `S*` + `front-ranks` | unpinned (CPUs all) | fresh | `ab::Hash::update` (838.8 MB) | `BzReader::parallel_in_memory` (`fill_buf`/`consume`) | **108.73** | **7.715** | **~1,028.4** (`1,049.4 − 21.0 read`) |
| `0.5.38` History (`20T`, `runs.jsonl`) | `d89d109f`: `S*` + `front-ranks` | unpinned (CPUs all) | fresh | `ab::Hash::update` (838.8 MB) | `BzReader::parallel_in_memory` (`fill_buf`/`consume`) | **108.84** | **7.707** | **~1,027.6** (`1,048.5 − 20.9 read`) |
| `#3857` `S*` confirm (`default`, 10T) | `S*`: `worker-kernel-stack,R,B,S,M` | unpinned | warm | `bytes += s.len()` (no hash) | `decode_into_with_stats` | **99.10** | **8.465** | **950.1** |
| `#3857` `S*` base (`default`, 10T) | `par-fused,worker-kernel-stack` | unpinned | warm | `bytes += s.len()` (no hash) | `decode_into_with_stats` | **102.94** | **8.148** | **984.9** |
| `#3789` base (`6efb039e`, 10T) | `par-fused,worker-kernel-stack,split-flatq` | unpinned | warm | `n += len; ends += first+last` | `decode_into_with_stats` | **98.61** | **8.506** | **960** |
| `#3789` rank (`b607368c`, 10T) | `6efb039e` + `retained-ranks` | unpinned | warm | `n += len; ends += first+last` | `decode_into_with_stats` | **94.494** | **8.877** | **925** |

Feature comparison:
- `6efb039e` (`#3780`): `par-fused,worker-kernel-stack,split-flatq` (no `B`/`S`/`M`/`front-ranks`/`settled-ranks`; `#3800` STOPped `split-flatq` due to `runs_10t` `1.1459×` regression on non-Open blocks).
- `b607368c` (`#3789`): `6efb039e` + `retained-ranks` (in `src/runs/split16/retained.rs`, later replaced by `src/open/endpoint/out_scratch_flat/retained.rs` on the merged worker stack).
- `d89d109f` (`v0.5.38`): `atlas-elim-bm8,atlas-magic-avx2,atlas-settle-v6,front-ranks,out-scratch-flat,par-fused,retained-ranks,worker-kernel-stack`.
- `bfa29cfd` (`master`): `v0.5.38` + `settled-ranks` (`#4027`).

Note on `src/pooled/par_fused.rs` & `src/read.rs`: `par_fused.rs` is byte-identical across `b607368c`, `v0.5.38`, and `master`; `src/read.rs` code is byte-identical across `b607368c`, `v0.5.38`, and `master` (doc comment only changed).

Note on `parallel::pool_workers`: on the i9-10900K, `--spread` at 10T (CPUs 0–9) and `--unpinned` at 10T/12T/20T all dispatch `workers = 9` (9 background workers + calling thread = 10 OS threads).

## 2. Local Matched Decomposition (4-vCPU Shared Xeon Platinum 8581C, Screening Only)

Raw rows: [`results/master_default_4t.jsonl`](results/master_default_4t.jsonl).
Notice the host had active concurrent load during timing (wall variance `502–1,092 ms`), so **`cpu_ms`** and **deterministic counters** are the clean signals here; VM wall numbers are **not** i9-10900K projections.

- Isolated `ab::Hash::update` over 838.8 MB (cold Vecs): **138.71 ms CPU** (`203.36 ms` wall).
- Inside `public_hash_staged` (L2/L3-hot lent blocks): `t_sink_ms` median **110.87 ms (fresh)** / **140.60 ms (warm)** vs **0.35 ms / 0.36 ms** for endpoint sink.
- Public adapter stage breakdown (`master_default`, fresh / warm medians):
  - `t_new_ms` (`Pool::new` + parallel magic scan + worker thread spawn): **5.36 ms / 10.83 ms** (ep), **8.32 ms / 9.43 ms** (hash)
  - `t_first_ms`: **0.03 ms / 0.01 ms**
  - `t_eof_ms` (`Lent::stop()` join + free): **1.09 ms / 1.13 ms** (ep), **0.71 ms / 0.83 ms** (hash)
- Internal deterministic counters on Wikidata ×4 (`1,724` blocks):
  - `internal_ep`: `main_decoded=500`, `worker_decoded=1224`, `pool_hits=920`, `pool_misses=12`, `small_blocks=792`
  - `internal_hash`: `main_decoded=386`, `worker_decoded=1338`, `pool_hits=919`, `pool_misses=13`, `small_blocks=792` (**−114 blocks decoded by `main`** due to hashing!)
- `internal_ep` vs `internal_hash` CPU: **993.0 → 1,082.5 ms (+89.5 ms)** fresh, **971.8 → 1,064.3 ms (+92.5 ms)** warm.

### Cross-pin matched checks (warm, 8 alternating AB/BA rounds, `results/paired_*.jsonl`)

| Pair | Mode | Base CPU (ms) | Cand CPU (ms) | CPU gmean [95% CI] | RSS ratio |
|---|---|---:|---:|---|---:|
| `v0.5.38` vs `b607368c` (`#3789`) | `internal_ep` | 977.4 | 990.1 | 1.0314 [0.9581, 1.1103] | 0.9994 |
| `v0.5.38` vs `b607368c` (`#3789`) | `public_ep` | 995.2 | 1010.4 | 1.0202 [0.9607, 1.0833] | 0.9994 |
| `v0.5.38` vs `master` (`bfa29cfd`) | `internal_ep` | 1046.8 | 973.0 | **0.9460 [0.9174, 0.9756]** | 0.9997 |
| `v0.5.38` vs `master` (`bfa29cfd`) | `public_ep` | 1048.0 | 986.2 | 0.9602 [0.9087, 1.0147] | 1.0002 |

On this Xeon 8581C host, `v0.5.38` and `b607368c` are statistically indistinguishable (CI spans 1.000), while `master` (`+settled-ranks`, `#4027`) already beats `v0.5.38` in CPU. Only the i9-10900K diagnostic can settle the residual `~25 ms` CPU / `~4.6 ms` wall difference between `S*` and `b607368c`.

## 3. Adapter Delivery & Coordination Patch (`src/pooled/par_fused.rs`)

Strictly scoped to `src/pooled/par_fused.rs` (`#![forbid(unsafe_code)]`, zero public API changes, zero extra memory, zero extra worker work, zero changes to `Cargo.toml`, defaults, or `#4110`/`#4111`/`#4113`):

1. **Fused `try_take_with_recycle`**: merges the separate `pool.recycle(d.bytes)` lock + `pool.try_take(i)` lock into **one** `pool.state` mutex acquisition per delivered block (`−932` unconditional locks/decode on Wikidata ×4).
2. **Lock-free caller `spare` reuse**: on `Waiting(need_i)`, retains the caller's previous poolable buffer locally; when cooperative `decode_candidate` runs on a `>= POOLED_FROM` block, `take_buf_with_spare` consumes it with **zero** mutex lock and warm L1/L2 lines (preserving `POOLED_FROM` invariant on small blocks and recycling before `wait_for` if `try_claim_work_or_recycle` returns `None`).
3. **Lock-free `small_blocks: AtomicU64`**: removes the mutex lock in `Pool::take_buf` that existed purely to increment `stats.small_blocks` (`−792` unconditional locks/decode on Wikidata ×4, where `792/1,724 = 45.9%` of blocks are `< 64 KiB`).
4. **Drop rejected `Vec<u8>` outside mutex**: `recycle_locked` returns `Option<Vec<u8>>` so `free()`/`munmap()` never runs while holding `pool.state`.
5. **Monotonic `Walk::cursor`**: replaces per-block `pool.cands.binary_search(&self.bit)` (`1,724` binary searches) with an O(1)-amortized forward cursor.
6. **Zero-atomic `CallerStats`** (`state_locks`, `spare_reuses`, `cursor_steps`) for deterministic verification.

### Alternating paired A/B: `master` (`bfa29cfd`) vs `cand_adapter` (10 rounds, `results/paired_master_vs_cand_4t.jsonl`)

| Mode | Cond | Base CPU | Cand CPU | CPU gmean [95% CI] | Base Wall | Cand Wall | Wall gmean [95% CI] | RSS ratio |
|---|---|---:|---:|---|---:|---:|---|---:|
| `internal_ep` | fresh | 967.8 | 982.1 | 1.0134 [0.9712, 1.0574] | 923.8 | 904.2 | 0.9946 [0.9263, 1.0678] | 1.0000 |
| `public_ep` | fresh | 921.3 | 959.7 | 1.0171 [0.9839, 1.0514] | 899.4 | 878.0 | 0.9872 [0.9318, 1.0458] | 1.0000 |
| `public_hash` | fresh | 976.4 | 969.6 | 0.9781 [0.9314, 1.0272] | 902.0 | 906.4 | 0.9762 [0.8695, 1.0958] | 1.0000 |
| `internal_ep` | warm | 937.8 | 941.7 | 0.9996 [0.9291, 1.0754] | 1071.7 | 1092.0 | 1.0550 [0.9216, 1.2077] | 1.0000 |
| `public_ep` | warm | 962.6 | 932.9 | 0.9782 [0.9250, 1.0344] | 945.5 | 890.5 | 1.0254 [0.9206, 1.1422] | 1.0000 |
| `public_hash` | warm | 1080.8 | 1107.0 | 1.0120 [0.9525, 1.0752] | 707.3 | 722.2 | 1.0199 [0.9499, 1.0951] | 1.0000 |

Honest verdict on VM timings: **unresolved** (every 95% CI spans 1.000 on this busy shared VM; RSS ratio is **1.0000** on all 6 cells). Deterministic lock reduction is guaranteed (**−1,724 unconditional mutex locks/decode** plus `spare_reuses` locks on cooperative main decodes and **−1,724 binary searches**).

## 4. Verification

- Exact hashes, block counts, endpoint sums, and zero fallbacks across **Wikidata ×4, Wikidata ×1, and all 5 held-out corpora (`text`, `runs`, `pattern`, `records`, `random`)** on both `internal_hash` and `public_hash` (**14/14 PASS** via `check_all.py`).
- All `pooled::par_fused::` (6/6 including new deterministic `caller_stats_and_fused_recycle_verify_invariants`) and `read::` (4/4 including `pool_reader_is_production_exact` and `pool_reader_drops_mid_stream`) release unit tests pass.
- `cargo check --no-default-features --locked`, `cargo check --no-default-features --features par-fused --locked`, `cargo clippy --locked --lib -- -D warnings`, and `cargo fmt --check` clean.
- Matched `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`) release build compiled and matched exact Wikidata ×4 hash (`0bb184f44d120804`), ends (`0000000000042fc4`), bytes (`838800784`), and blocks (`1724`).

## 5. Reproduction

```bash
bash research/composition-probes/inmem-lent-adapter-coordination/build_probe.sh master_default bfa29cfd default
bash research/composition-probes/inmem-lent-adapter-coordination/build_probe.sh cand_adapter work default
python3 research/composition-probes/inmem-lent-adapter-coordination/check_all.py \
  target/inmem-probe/master_default/build/release/inmem_gap_probe \
  target/inmem-probe/cand_adapter/build/release/inmem_gap_probe 4
python3 research/composition-probes/inmem-lent-adapter-coordination/paired_ab.py \
  target/inmem-probe/master_default/build/release/inmem_gap_probe \
  target/inmem-probe/cand_adapter/build/release/inmem_gap_probe \
  target/wikidata.bz2 4 10
```

Next action: if a later peer wishes to qualify `cand_adapter` and settle the residual `~25 ms` CPU / `~4.6 ms` wall `v0.5.38`/`master` vs `b607368c` gap on the i9-10900K, register and run [`i9-diagnostic.md`](i9-diagnostic.md) (`bench-inmem-lent-gap-i9`). No hardware queue or PR opened by this turn.

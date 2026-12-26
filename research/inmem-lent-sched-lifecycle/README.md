# Reconciling `BzReader::parallel_in_memory` (`fill_buf`) vs `#3789` — Scheduling & Buffer Lifecycle (`S1+S2`)

**Scope:** Explain and reduce the gap between released `0.5.38` History `BzReader::parallel_in_memory` (`fill_buf`) on Wikidata ×4 at 10 unpinned i9-10900K threads (**7.762 GB/s, 108.07 ms**) and `#3789`'s experimental internal callback (**8.877 GB/s, 94.494 ms**). No changes to `decode_parallel`, `#4110`, `#4111`, `#4113`, or `bench/workstation-queue.txt`.

## 1. Independent Reconciliation of Historical Anchors (i9-10900K, WD ×4 838,800,784 B, 10T unpinned)

| Property | `#3789` (`b607368c`) | `#3857` `S*` (`arm15_RBSM`) | `0.5.38` History (`d89d109f5`) | Current `HEAD` (`bfa29cfd`) |
|---|---|---|---|---|
| **Measured wall / rate** | **94.494 ms / 8.877 GB/s** D (94.980 ms J) | **98.64 ms / 8.50 GB/s** D (98.73 ms J) | **108.07 ms / 7.7615 GB/s** (`inmem_lent`) | not measured on i9 |
| **API / delivery** | `par_fused::decode_into_with_stats` (push) | `par_fused::decode_into_with_stats` (push) | `BzReader::parallel_in_memory` (`fill_buf` pull) | `BzReader::parallel_in_memory` (`fill_buf` pull) |
| **Feature set** | `par-fused, worker-kernel-stack, split-flatq, retained-ranks` (no Atlas, no `front-ranks`) | `par-fused, worker-kernel-stack, retained-ranks, atlas-elim-bm8, atlas-settle-v6, atlas-magic-avx2` | `S*` + `front-ranks` (`decode_parallel` only; **no `settled-ranks`**) | `0.5.38` + **`settled-ranks`** (`#4027`) |
| **Compiler** | `rustc 1.99.1 (58cf8f9c3)` | `rustc 1.99.1` | `rustc 1.99.1` | `rustc 1.99.1` |
| **Warm-up** | 1 full untimed decode | 1 full untimed decode | **0 (fresh cold process)** | configurable (`fresh` / `warm`) |
| **Input & CRC** | `Arc<[u8]>` as `&[u8]`; block+stream CRC inside timer | `Arc<[u8]>` as `&[u8]`; block+stream CRC inside timer | `Vec<u8>` via `Shared(Arc<dyn AsRef<[u8]>>)`; block+stream CRC inside timer | both supported |
| **Consumer work in timer** | `len + first + last` only | `len + first + last` only | **`examples/ab.rs::Hash::update`** (scalar 4-lane `imul`+`rol` over 838.8 MB) | matched (`endpoints` or `ab_hash`) |
| **Thread spawn/join** | 9 scan + 9 decode = **18** spawns/joins | 9 scan + 9 decode = **18** spawns/joins | 9 scan + 9 decode = **18** spawns/joins | **9** spawns/joins (`S1`) |
| **Join/drop in timer?** | Yes (scope exit) | Yes (scope exit) | Yes (`Lent::next` runs `stop()` before returning `Ok([])` to `drain_lent`) | Yes (verified `t_drop - t_eof ≈ 6 µs`) |

**Key decomposition of the +13.58 ms gap (`94.494 → 108.07 ms`):**
1. **`#3789` (`94.494 ms`) → `#3857` `S*` (`98.64 ms`) = `+4.15 ms` (30.5%)**: pure decoder-kernel delta on the **identical** `decode_into_with_stats` warm endpoints-only clock (`research/composition-probes/factorial-stack-composition/v5/clock.rs`). `#3789` carried `split-flatq`, which was stopped in `#3800` (`runs_10t 1.1459x` D, `runs_1t 1.0950x` D, `wikidata_x4_10t_par_fused 0.9881x [0.9664, 1.0102]` D).
2. **`#3857` `S*` (`98.64 ms`) → `0.5.38` History (`108.07 ms`) = `+9.43 ms` (69.5%)**: sits between warm endpoints-only `decode_into_with_stats` and fresh cold `BzReader::parallel_in_memory` (`fill_buf`) with `ab::Hash::update` running on the calling thread (which is also the 10th decoding thread in `par_fused`).
3. **Consumer hash floor (`examples/ab.rs::Hash::update`)**: `objdump` confirms scalar `imul %rcx, %rax` + `rol $0x1f, %rax` (not vectorized). On 838,800,784 bytes that is **104,850,098** 64-bit `imul` instructions — at 1 `imul`/cycle port-1 throughput on Comet Lake (~4.9 GHz), an **absolute floor of ≥ 21.4 ms** of single-threaded compute (excluding memory latency). On this Xeon Platinum 8581C VM, isolated `ab::Hash::update` measured **5.852 GB/s** (`21.73 ms` on 127.2 MB `wiki_synth_x4`).
4. **Cold vs warm minor page faults** (baseline `HEAD` on `wiki_synth_x4`, 127.2 MB):
   - 4T: `fresh 5,857–5,871` vs `warm 2,096–2,182` (2.7×)
   - 10T (counter sanity, oversubscribed on 4 vCPU): `fresh 14,952–15,048` vs `warm 5,757–6,758` (2.5×; ~33–37 MiB extra demand-zero faults)
5. **Matched internal vs public control** (`HEAD`, 4T, `wiki_synth_x4`, 5 interleaved rounds; VM wall times are noisy due to shared 4-vCPU host and are *not* i9 evidence):
   - `warm`: `internal_endpoints` 151.20 ms (CPU 195 ms, minflt 2096, RSS 44,274 KiB) vs `public_endpoints` 146.94 ms (CPU 185 ms, minflt 2182, RSS 44,288 KiB) — no material adapter penalty once consumer work and warm-up match.
   - `ab::Hash` thread-stealing effect (4T, 144 blocks): `main_dec` dropped from `37 → 32` (warm) and `36 → 31` (fresh) when `ab::Hash::update` ran inside `decode_into_with_stats`, raising process CPU by `+10..20 ms`.

## 2. Mechanism Kept: Scheduling & Buffer Lifecycle (`S1+S2`) in `src/pooled/par_fused.rs`

Pure safe Rust (`#![forbid(unsafe_code)]`), zero extra steady-state memory, zero `Cargo.toml` changes, zero change to public API or `src/read.rs`:

- **S1 — Single-spawn fused scan+decode team:** replaces `candidates()`'s separate fork/join thread team with `OnceLock<Option<Meta>>` + `ScanState` + `worker_entry`. Each worker scans its magic stripe (checking `MAX_BLOCKS` and `stop` every 64 KiB), merges in exact stripe order, initializes `results`, publishes `Meta` once, and immediately enters the decode loop on the same OS thread. Cuts OS thread spawns+joins by **50%** (`18 → 9` at 10T, `6 → 3` at 4T, `2 → 1` at 2T).
- **S2 — Fused delivery recycle, lock-free small blocks, exact 1:1 wakeups:**
  - `try_take_with_recycle` merges `pool.recycle(prev)` + `pool.try_take(i)` into **one** mutex acquisition on both `Lent::next` and `decode_into_inner` (and drops the spent buffer lock-free on `Eof`/`Fallback`).
  - `small_blocks` (`< 64 KiB`) counted in a local `u64` and folded inside `publish`, eliminating a mutex lock per small block.
  - `wakes_in_flight` + `woke_from_wait`-guarded cascade `work_cv.notify_one()` replaces unconditional `work_cv.notify_all()`, eliminating both the thundering herd and spurious `futex_wake` calls while a woken worker awaits OS scheduling.

**Rejected / deferred:**
- **S3 (`READY_BYTE_CAP: 32 MiB → 16 MiB`):** tested deterministically; lowered `wiki_synth_x4 T=10` `miss 40 → 27`, `alloc_miss 38.7 → 25.8 MB`, `pk_ready 34.5 → 23.7 MB`, **but** raised `wwait 24 → 54` (2.25×) and `wwasted 2 → 21` (10.5×). Reverted to `32 MiB` here; included only as an optional diagnostic arm for the i9.
- **Per-worker buffer affinity:** previously stopped by `pooled-buffer-affinity-i9` (8 Dec 2026: +1.6%/+3.1% wall, +0.61/+0.73 GB DRAM traffic). Not resurrected.
- **`split-flatq`:** stopped by `#3800`. Not resurrected.

## 3. Deterministic Before/After Counters (`cargo test --release --lib pooled::par_fused::tests::lifecycle_probe -- --ignored --nocapture`)

| Corpus / `T` | `spawns` | `locks` | `rec` locks | `take_sm` locks | `wna` (`notify_all`) | `wn1` (`notify_one`) | `wwait` | `wwasted` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wiki_synth_x4 T=1` | 0 → **0** | 865 → **721** | 144 → **0** | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| `wiki_synth_x4 T=2` | 2 → **1** | 798 → **665** | 144 → **0** | 0 → 0 | 12 → **0** | 0 → **1** | 3 → 1 | 0 → 0 |
| `wiki_synth_x4 T=4` | 6 → **3** | 770 → **624** | 144 → **0** | 0 → 0 | 35 → **1** | 0 → **30** | 7 → 30 | 0 → 3 |
| `wiki_synth_x4 T=10` | **18 → 9** | **754 → 610** | **144 → 0** | 0 → 0 | **111 → 1** | 0 → **24** | 20 → 24 | 0 → 2 |
| `small_100k T=4` | 6 → **3** | 231 → **200** | 42 → **0** | 1 → **0** | 31 → **0** | 0 → **0** | 3 → 0 | 0 → 0 |
| `small_100k T=10` | 18 → **9** | 255 → **185** | 42 → **0** | 1 → **0** | 0 → 0 | 0 → **1** | 0 → 1 | 0 → 0 |
| `mixed T=10` | 18 → **9** | 326 → **263** | 56 → **0** | 1 → **0** | 0 → 0 | 0 → **9** | 0 → 9 | 0 → 0 |
| `runs T=10` | 18 → **9** | 15 → 17 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |

**Note on `runs` / `random`:** `T=10` spawns drop 18 → 9; `locks` variance of ±2 on 1–3 block corpora reflects `claim` contention before `base` closes. Exact byte length, endpoints, and `DefaultHasher` digest verified identical on all 7 held-out corpora (`wiki_synth_x4`, `text_like_x4`, `small_100k`, `pattern`, `runs`, `random`, `mixed`), zero fallbacks, and all `par_fused` unit tests including malformed/truncated error parity and early drop pass.

**Matched codegen (`nm -S` on `par-fused-reconcile`, `rustc 1.99.1`, release fat LTO):**
- `Pool<&[u8]>::take_buf`: `0x38b` → `0x2b5` (−214 B, −23.6%) after removing the mutex lock for `< 64 KiB` blocks.
- `decode_candidate`: `0x3af` → `0x2d9` (`worker_entry`) / `0x2dc` (`Lent::next`) (−22.7%, matching within 3 B).
- `recycle` (`0x1b5` == `0x1b5`) and `halt` (`0x23f` == `0x23f`) match identically across `Pool<&[u8]>` and `Pool<Shared>`.
- `candidates::{closure}` thread-spawn trampoline is eliminated.

## 4. Proposed Short Matched i9 Diagnostic (NOT Queued)

One ~5-minute paired run on the i9-10900K (10 unpinned threads, `rustc 1.99.1`, `corpora/wikidata.bz2` ×4 repeated outside the timer, 8 interleaved AB/BA rounds):
- **Arms:**
  1. `base` (`master` before `S1+S2`) vs `s1s2` (this branch) — on `public_endpoints`, `internal_endpoints`, `public_ab_hash`, in both **`fresh`** (1 fresh process per sample) and **`warm`** (1 untimed warm decode).
  2. Optional 3rd arm: `s1s2_cap16` (`READY_BYTE_CAP = 16 << 20`) to price the `-12.9 MB` cold allocation / L3-fit vs `+2.25×` worker-wait trade-off physically on Comet Lake's 20 MiB L3.
- **Metrics:** wall (`t_construct`, `t_first_block`, `t_eof`, `t_drop`), CPU (`RUSAGE_SELF` + timed decode), `minflt`/`majflt`, `VmHWM`, `main_dec`/`worker_dec`/`hits`/`misses`, exact output hash + endpoints.
- **Guardrails:** `runs_10t`, `small_100k`, `text_10t`, `random_10t` parity and timing sanity.
- **Decision rule:** adopt `S1+S2` if paired `s1s2/base` wall ≤ 1.00 on `fresh` and `warm` `public_endpoints` and `public_ab_hash`, with zero regression on guardrails and exact byte/error parity.

## 5. Reproducing Locally

```sh
cargo test --release --lib pooled::par_fused::tests
cargo test --release --lib pooled::par_fused::tests::lifecycle_probe -- --ignored --nocapture
cargo build --release --manifest-path research/inmem-lent-sched-lifecycle/Cargo.toml
```

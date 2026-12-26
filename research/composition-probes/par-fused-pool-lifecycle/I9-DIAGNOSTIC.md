# Proposed Short Matched i9-10900K Diagnostic (Draft Only — NOT Queued)

> Draft diagnostic proposal for later qualification. **Not** appended to `bench/workstation-queue.txt`, **no** heavy CI triggered, **no** changes to `#4110`, `#4111`, or `#4113`.

## 1. Question

On the physical i9-10900K (`Rust 1.99.1`), how much of the remaining gap between `BzReader::parallel_in_memory` lent (`0.5.38` History: `7.762 GB/s`, `108.07 ms`) and internal `decode_into_with_stats` (`#3789`: `8.877 GB/s`, `94.494 ms`; `S*`: `98.64 ms`) is recovered by:
1. Current `master`'s already-landed `settled-ranks` (`#4027`, separating `v0.5.38` vs `master`), and
2. `v4_single_spawn_cascade_clean.patch` (`single-spawn` fused scan+decode pool cutting OS thread spawns/joins `18 -> 9`, plus `work_cv.notify_one()` with cascade wake cutting `work_waits` `-50% to -64%` and `nvcsw` `-40% to -56%`)?

## 2. Exact Pins & Builds

- **Control A (`v0538_routes`):** `origin/master` (`d870a2a507eedc3171ce3de4f20aa15831b74179`) built with `--no-default-features --features atlas-elim-bm8,atlas-magic-avx2,atlas-settle-v6,front-ranks,out-scratch-flat,par-fused,retained-ranks,worker-kernel-stack` (`0.5.38` routes).
- **Control B (`base`):** `origin/master` (`d870a2a507eedc3171ce3de4f20aa15831b74179`), default features (`+settled-ranks`).
- **Candidate (`v4`):** `base` + [`v4_single_spawn_cascade_clean.patch`](v4_single_spawn_cascade_clean.patch) (`#![forbid(unsafe_code)]`, zero new `unsafe`, zero changes to `WINDOW_PER_CORE`, `READY_BYTE_CAP`, or `free_cap`).
- **Builds:** `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`), locked Rust `1.99.1`.
- **Harness:** [`probe.rs`](probe.rs) staged into disposable scratch trees (same binary measures internal & public APIs with matched consumer work).

## 3. Grid & Budget (Estimated ~8 Minutes Total)

- **Primary cells** (`wikidata-x4.bz2`, SHA-256 `4 x` `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `838,800,784 B`, `1,724` blocks, `10` threads, both `--spread` pinned CPUs `0..9` and `--unpinned` `20` CPUs, `12` interleaved paired rounds):
  - `internal_endpoint` (`warm` & `fresh`) — mirrors `#3789` `clock.rs`
  - `public_endpoint` (`warm` & `fresh`) — exact same work via `BzReader::parallel_in_memory` `fill_buf`
  - `public_abhash` (`warm` & `fresh`) — mirrors `0.5.38` History `mibz2-inmem-lent`
  - `internal_abhash` (`warm`) — isolates `ab::Hash::update` from `PoolRead`/`Lent`
- **Guard cells** (`10T` & `4T`, `default` & `jcc32`, `8` paired rounds): `text`, `runs`, `pattern`, `records`, `random` (explicitly checking `runs_10t`, `pattern_10t`, and `wikidata-x4 4T` `public_abhash` where our VM CI straddled `1.00`).
- **Unmultiplexed `perf stat` counters** (`wikidata-x4 10T`, `10` reps, both builds):
  - `cycles,instructions,branch-misses,context-switches,cpu-migrations,minor-faults`
- **Frozen decision rule (for that future registration):**
  - `STOP`: any hash mismatch, malformed parity mismatch, fallback on valid corpus, or `runs`/`pattern`/`text`/`records`/`random` loss outside `PERFORMANCE-POLICY.md` §2 rule 3.
  - `KEEP` (for adoption study): paired `v4 / base` wall `< 1.00` on `public_endpoint` or `public_abhash` in **both** `default` and `jcc32` builds, `context-switches` ratio `< 0.85` (confirming thundering-herd mechanism), no peak RSS increase (`<= 1.02x`).
  - `HOLD` / `UNEXPLAINED`: otherwise.
- **Estimated wall time:** `~8 min` (`batch_seconds = 600`, `budget_seconds = 900`).

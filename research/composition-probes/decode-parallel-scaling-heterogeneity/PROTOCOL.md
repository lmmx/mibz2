# Protocol: `decode-parallel-scaling-heterogeneity`

- **Investigation:** `decoder-composition--decode-parallel-scaling-heterogeneity`
- **Baseline pin:** `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (`origin/master`, v0.5.38 + #4027 + #4103 + #4107)
- **Objective:** public Rust `mibz2::decode_parallel(&data, 10)` returning `838,800,784` fresh contiguous bytes on `wikidata-x4.bz2` in **83.88 ms** (10 GB/s) on i9-10900K vs **125.77 ms** (6.669 GB/s) in v0.5.38 (`41.89 ms` gap).
- **Evidence boundary:** zero cloud wall timings are used as evidence. Every claim rests on:
  1. Archived physical i9-10900K bundles from `origin/evidence` (SHA-256 verified),
  2. Exact deterministic censuses of pinned corpora (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `wikidata-x4.bz2` SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`),
  3. Deterministic discrete-event replay of the 10-worker pool (`src/placed/contiguous.rs`),
  4. Deterministic `valgrind --tool=cachegrind --cache-sim=yes` on i9-10900K cache geometry (`L1 = 32 KiB 8-way`, `L2 = 256 KiB 4-way`, `L3 share = 2 MiB 16-way`, `L3 roomy = 16 MiB 16-way`).

## Non-overlap boundaries

This investigation explicitly excludes and does not duplicate:
- **A2** (`Program::tape` separation + 64 KiB `s.ll` copy): `decoder-composition--ten-worker-memory-traffic` (PR #4104 / #4109).
- **H81 / b2v9 / LB64** strip constructor & width-class spelling: `decoder-composition--strip-constructor-lb64-i9` (PR #4105 / #4106).
- **Streaming scheduler**: `decoder-composition--stream-source-pool` (PR #3923).
- **Fresh-output lifetime ledger**: `decoder-composition--fresh-output-pay-once`.
- **Direct-finish handoff / worker L3 footprint**: `decoder-composition--ten-worker-l3-residency`.
- **`O1-O3` buffer overlays & `clflushopt`**: PR #3936 (`direct-output-residency`).
- **Worker-owned teardown / early-length**: #3912 (`epoch-edge-scratch-ownership`) and `local-finish-schedule`.
- **Forward-psi fallback arena**: PR #4102 (`fallback-forward-table-cost`).

## Frozen questions & decision rules (frozen before local prototyping)

### Q0 — Worker-count sweep reconciliation
Reconcile `v0.5.38` `origin/evidence` sweeps across `T = 1..20`:
- `release-scaling/decode-parallel-20261225T233125Z` (`f16f7db24`, sha256 `355dee14...2a3b83`)
- `release-scaling/decode-parallel-20261225T225923Z` (`561f88233`, sha256 `08813cc6...67ede9`)
- `release-scaling/in-memory-20261225T230622Z` (`1d32e4c0c`, sha256 `61dcb0e0...1f2b9c`)
- `release-scaling/run-20261225T224747Z` (`2c86a58c7`, sha256 `c935fdbd...f461b2`)
- `output-reuse/run-20261222T210833Z` (`8c57c8280`, sha256 `4cc6dcbb...562190e`)
Classify every millisecond into: (a) perfectly scaling work, (b) concurrency-growing tax (and its `8 -> 10` slope), (c) fixed per-call / serial cost.

### Q1 — `direct-pool-admission-and-lifecycle` (`src/placed/contiguous.rs`)
Measure and replay the exact 1,724-block sequence of `wikidata-x4.bz2` (and stress sequences: all-small/all-big alternating, front-loaded slow Open blocks, single stream, malformed input):
- **Mechanism 1A (single-scope scan + epoch):** fuse `candidates()` and `Decode::epoch()` into one `std::thread::scope` with a lightweight phase barrier, eliminating 9 OS thread spawns/joins and redundant `header_level` passes per call.
- **Mechanism 1B (runt-aware / Open-bounded admission + targeted wakeup):** exempt tiny non-Open blocks (`buf.settled_crc.is_some()` or small `max_len`/span) from consuming `window` slots or Open-sized `Buffer`s, bound live in-flight Open `Buffer`s (sweep `W_open = 10, 12, 16, 20, 24, 32, 40`), and replace unconditional `notify_all()` on `Finish` dispatch with targeted wakeup.
- **Gate to build candidate patch:** combined expected whole-call i9 saving >= **2.0 ms** (1.6%) on `wikidata-x4` (or >= **3.0 ms** [8%] on `wikidata` x1) **OR** cuts `peak_pending_live_MB` by **>= 40%** at **<= 1.0%** simulated idle increase on both `wikidata-x4` and heterogeneous stress inputs, preserving exact bytes, malformed-input refusal, and `#![forbid(unsafe_code)]` / B5 safety.

### Q2 — `outq-cold-bucket-compaction` (`src/runs/ranks.rs`, `src/open/outq.rs`)
First run an exact per-block, per-byte-bucket rank-count census across all 233 Open blocks of `wikidata.bz2` (plus synthetic `text` / `records` / `random` stress blocks):
- Decompose `OutQ16`'s **122.8 KiB/Open-block** chunk waste (`343.8 KiB` alloc vs `221.0 KiB` payload) into: (a) cold buckets (`total <= 64`, `<= 128`, `<= 256`, `<= 512` ranks) vs (b) partial final chunks of hot buckets (`total > 1008`).
- **Gate to prototype two-tier `OutQ16`:** ONLY prototype if cold buckets alone account for **>= 50 KiB/Open-block** of reclaimable waste AND the tiered design adds **<= +0.5% `Ir`** with **strictly fewer `2M` `DLmw`** in Callgrind/Cachegrind. Otherwise record an immediate data-backed **STOP** for Q2 and do not waste cycles implementing it.

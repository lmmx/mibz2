claim: decoder-composition--par-fused-pool-lifecycle
by: antigravity
outcome: partial
verdict: vm-keep-ready-for-i9-diagnostic
evidence: research/composition-probes/par-fused-pool-lifecycle/{README.md,RECONCILIATION.md,RESULTS.md,I9-DIAGNOSTIC.md,v4_single_spawn_cascade_clean.patch,results/*.jsonl}; base d870a2a507eedc3171ce3de4f20aa15831b74179

# Scheduling and buffer-lifecycle gap in `BzReader::parallel_in_memory` (`par_fused`)

**Reconciliation (`RECONCILIATION.md`).** `src/pooled/par_fused.rs` has **0 lines diff** across `#3780` (`6efb039e`), `#3789` (`b607368c`), `v0.5.38` (`d89d109f`), and `origin/master` (`d870a2a50`). The `13.58 ms` historical gap (`0.5.38` History `108.07 ms` / `7.762 GB/s` vs `#3789` `94.494 ms` / `8.877 GB/s`) splits into:
- **`4.15 ms` (`98.64 - 94.494 ms`)** decoder/feature delta (`#3789` ran `split-flatq` + `retained-ranks`; `S*` dropped `split-flatq` after `#3800` STOP on `runs_10t` `1.1459x` / RSS `1.214x` and added `B+S+M`).
- **`9.43 ms` (`108.07 - 98.64 ms`)** harness/consumer/affinity/warm-up delta: `ab.rs` runs 4-lane `Hash::update` over `838.8 MB` on core 0 inside the clock (`141.39 ms` single-threaded CPU on 2.1 GHz Xeon, dropping `main_dec` from `~237` to `~95` blocks and driving `work_waits` to `3,398-6,012`), runs `--spread` (pinned CPUs `0..9`) vs `--unpinned`, and runs fresh subprocesses vs in-process warm. `master` also adds `#4027` (`settled-ranks`), which measured faster than `v0538_routes` on `wikidata-x4` 10T (`v0538_routes/base` `1.028-1.139x` wall, `1.046-1.112x` CPU).

**Mechanism variants tested (VM, 4-vCPU Xeon Platinum 8581C, Rust 1.99.1, exact `wikidata-x4.bz2`):**
- **`V2` (`win2_free_c4`, shrinking `WINDOW_PER_CORE: 4 -> 2`, `READY_BYTE_CAP: 32 -> 16 MiB`, `free_cap: 40 -> 14`): STOP.** Cut `minflt` (`-21%`), `pool_misses` (`26 -> 15-17`), and RSS (`103 -> 94 MiB`), but regressed wall across every mode (`1.131-1.252x`, `0/6-1/6` wins) while CPU stayed flat.
- **`V4` (`v4_single_spawn_cascade_clean.patch`, `#![forbid(unsafe_code)]`, zero warnings): KEEP for i9 diagnostic.** Combines:
  1. Single-spawn fused magic-scan + decode worker pool (`OnceLock` + startup barrier; OS thread spawns/joins `18 -> 9` at 10T, `6 -> 3` at 4T).
  2. `work_cv.notify_one()` on single-block `base` advances + cascade wake inside `claim_work_blocking()` (`notify_all()` kept for multi-block skips and `halt()`), cutting `work_waits` `-50% to -64%` and `nvcsw` `-40% to -56%` with zero lost wakeups.

**Final VM paired results (`v4` / `base`, 10 rounds, `wikidata-x4` 10T):**
- `default`: `internal_endpoint` `0.9066` warm (`9/10`), `0.9462` fresh (`8/10`); `public_endpoint` `0.9149` warm (`9/10`), `0.9368` fresh (`8/10`); `public_abhash` `0.9338` warm (`10/10`), `1.0152` fresh (`4/10`).
- `jcc32`: `internal_endpoint` `0.8866` warm (`9/10`), `0.9549` fresh (`9/10`); `public_endpoint` `0.8871` warm (`10/10`), `0.9749` fresh (`6/10`); `public_abhash` `0.8978` warm (`10/10`), `0.9755` fresh (`8/10`).
- Held-out `runs.bz2` 10T: `0.8435` warm / `0.8826` fresh (`default`), `0.8081` warm / `0.8662` fresh (`jcc32`, `8/8`), CPU `-19% to -26%`, RSS `-14% to -27%`. `text-x8`, `records`, `random` neutral-to-faster; `pattern` 10T (`1.020-1.038x`) and `wikidata-x4` 4T `public_abhash` (`1.025-1.036x`) CIs include `1.00`.

**Exactness & safety:** Exact byte parity across 9 corpora (4T & 10T) and malformed parity (38 cases/corpus) vs `decode_parallel`; `#![forbid(unsafe_code)]`.

**Next action:** One ~8-minute matched i9-10900K diagnostic drafted in `I9-DIAGNOSTIC.md` (not queued; no heavy CI, no production merges, `#4110/#4111/#4113` untouched).

incidents: none

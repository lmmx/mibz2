# Protocol: Ten-worker L3 residency and direct-finish scaling (`decode_parallel`)

Investigation: `decoder-composition--ten-worker-l3-residency`
Base pin: `29ce1ebc829a26a770188988df7dc0b1af9ec30c` (`origin/master`, post-0.5.38)
Target objective: `decode_parallel(data, 10)` fresh contiguous output, `wikidata-x4.bz2`
(838,800,784 bytes, 1,724 blocks: 932 Open, 792 small), `83.88 ms` (10 GB/s) vs `125.77 ms` in v0.5.38.

## Non-overlap boundary

This investigation does **not** duplicate:
- **A2** (`#4104` / `#4109`, `decoder-composition--ten-worker-memory-traffic`): separate `Program::tape` + small-block `s.ll` copy.
- **b2v9 / H81 / LB64** (`#4105` / `#4106`, `decoder-composition--strip-constructor-lb64-i9`).
- **Sparse rank handoff S** (`#4100`).
- **Streaming reader placement** (`#3923`, `decoder-composition--stream-source-pool`).
- **Fallback forward table** (`#4102`, `decoder-composition--fallback-forward-table-cost`).
- **Fresh-output lifetime ledger** (`decoder-composition--fresh-output-pay-once`, discovery-only).

## Frozen questions

1. **Q1 (Reconciliation):** Reconcile the archived i9 worker-count sweeps (`release-decode-parallel`, `release-scaling`, `release-in-memory`, `release-decode-parallel-x4`, `stage-counters-i9`, `pool-concurrency-sweep`, `pool-thread-counters`, `pool-contention-combined`, `contended-first-touch`, `epoch-edge-scratch-ownership`, `local-finish-schedule`) and classify every cost as (a) scales with workers, (b) grows with concurrency (L3/DRAM knee), or (c) serializes/idles.
2. **Q2 (Working-set & cliff attribution):** Measure exact per-block heterogeneity, byte footprints (`b.syms`, `r.lit`/`r.one`, `r.strips`, `OutQ16` chunk occupancy, `FlatSlice` bytes, `s.rle`, `self.edges`, `Program`, `Buffer::pre`, `dst`), `Plan -> Finish` cross-worker handoff (`p2f_diff`), and `pending` residency across all 431 blocks of `wikidata.bz2` and 1,724 blocks of `wikidata-x4.bz2` at 10 workers.
3. **Q3 (Deterministic L3 scaling model):** Use Valgrind Cachegrind pinned to i9-10900K geometry (`L1i/L1d = 32 KiB 8-way`, `L2 = 256 KiB 4-way`, `LL = 2 MiB 16-way` [10W share], `2.5 MiB 20-way` [8W share], `3.3 MiB 16-way` [6W share], `16 MiB 16-way` [1W]) to verify which structures cross the 2 MiB/worker cliff, and **build a deterministic multi-worker trace-driven pool+L3 simulator** if needed to price `p2f_diff`, `pending` window, and `dst` eviction.
4. **Q4 (Candidate mechanisms):** Prototype and test strictly non-overlapping candidates:
   - **C1 (`direct-front` + worker-owned `Buffer` recycle + `notify_one`):** in `placed::contiguous`, when `Plan(i, buf)` completes for `i == st.front`, execute `Finish(buf, dst)` immediately on the same worker under one lock acquisition; keep per-worker recycled `Buffer`s (`spare[wid]`) instead of bouncing through global `st.free`; notify only when actually unlocking work.
   - **C2 (`tile-evict`):** in `Program::emit`, after `crc::update_with` consumes a 32 KiB tile of freshly written `dst`, issue asynchronous `_mm_clflushopt` on interior aligned 64-byte lines (zero extra copy, zero WC stall, no per-line `sfence`) to cap `dst`'s live L3 occupancy at ~32 KiB instead of ~879 KiB (`2.31 MiB -> 1.46 MiB/worker`). Measure both exact `Ir`/issue cost and 2 MiB L3 `DLmr`/`DLmw` reduction (noting explicitly that Cachegrind cannot time hardware writeback queues, so physical i9 qualification is mandatory before any wall-clock claim).
   - **C3 (`OutQ16` / `FlatSlice` / `edges` compaction):** inspect exact chunk occupancy and `s.rle`/`edges` over-allocation; prototype any layout change only if expected L3 `DLmw`+`DLmr` savings outweigh `Ir`/branch cost under the 2 MiB model. (Do not blindly retry `program-retained-ranks B` without demonstrating a materially different mechanism or L3-cliff payoff.)
   - **C4 (`pending` window / byte-bounded admission & tiny-block coalescing):** measure exact `peak_pending` and idle time under 10-worker block-cost heterogeneity before building.
   - **C5 (`direct` admission / thread reuse check):** check `candidates()` + `Decode::epoch` thread reuse and `budget.rs` worker capping across corpora.

## Evidence boundaries & frozen decision rules

- **No VM wall timings** are treated as i9 evidence for L3-residency or `clflushopt` effects (this VM has 4 vCPUs, 2 MiB L2, 45 MiB L3 vs i9-10900K's 10 cores, 256 KiB L2, 20 MiB L3).
- **Exactness gate (mandatory for every prototype):** byte-identical output on `wikidata.bz2` (1W, 4W, 10W), `wikidata-x4.bz2` (10W), `text`/synthetic corpora, multi-stream empty/tiny/huge-run blocks, and malformed-input error equality (`ErrorKind`, `block`, `bit`).
- **Safety gate:** new/changed `unsafe` (if any, e.g., `clflushopt` intrinsic in C2) must pass explicit B5 bounds/alignment/feature-detection proofs and miri-compatible safe fallback.
- **Advance to physical i9 registration draft** only if (a) exactness passes 100%, (b) deterministic Cachegrind (`2 MiB 16-way`) or 10-worker census shows material reduction in the demonstrated cliff (`>= 50 MB/x4` traffic or `>= 1.0%` instructions or `>= 50%` `p2f_diff` drop), and (c) priced whole-call saving on the i9 (using calibrated `pool-thread-counters` / `pool-contention-combined` / `stage-counters-i9` rates) clears `>= 0.5 ms` net (or `>= 1.0 ms` for unsafe `C2`).
- **No heavy CI, no i9 dispatch, no production merges, no release changes.**

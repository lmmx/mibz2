# `par-fused-pool-lifecycle`: Scheduling & Buffer-Lifecycle Gap in `BzReader::parallel_in_memory`

Investigation: `decoder-composition--par-fused-pool-lifecycle`
Mechanisms: `single-spawn-worker-scan-lifecycle`, `par-fused-window-buffer-lifecycle`
Checkpoint branch: `research/par-fused-pool-lifecycle`
Base commit: `d870a2a507eedc3171ce3de4f20aa15831b74179` (`origin/master`, post-`v0.5.38` + `#4027` `settled-ranks`)

## 1. Frozen Question

1. **Reconciliation:** On the exact same current source (`master` with and without `settled-ranks`, plus historical pins `v0.5.38`, `6efb039e`, `b607368c`), what accounts for the observed gap between `0.5.38` History `BzReader::parallel_in_memory` lent (`7.762 GB/s`, `108.07 ms`) and `#3789` internal `decode_into_with_stats` (`8.877 GB/s`, `94.494 ms`) on Wikidata x4 at 10 threads on the i9-10900K?
2. **Mechanism (Category 2 — scheduling & buffer lifecycle, disjoint from sibling `par-fused-lent-delivery-mutex-fusion`):**
   - `V1` (`single_spawn`): Fuse `candidates()` parallel stride-4 magic scanning into the single persistent worker pool so each call spawns and joins `workers` OS threads **once** (`9` on 10T) instead of **twice** (`18` on 10T), keeping worker TLS and stacks warm from scan into decode.
   - `V2` (`window_lifecycle`): Sweep `(WINDOW_PER_CORE, free_cap, READY_BYTE_CAP)` under deterministic counters (`pool_hits`, `pool_misses`, `peak_free_len`, `peak_ready_bytes`, `peak_live_bufs`, `mmap_alloc_bytes`, `minflt`, `majflt`, `rss_kb`, `main_decoded`, `worker_decoded`) to test whether the stock `4 * cores` (40 x ~956 KiB = ~38 MiB) pool over-allocates and pays avoidable cold `mmap` + minor page-fault + `munmap` TLB-shootdown cost.
   - `V3` (`parallel_free_drain`): Overlap `st.free` buffer `munmap()` drops across exiting workers before `join()` completes instead of serially dropping all pooled buffers on the main thread inside `stop()`.

## 2. Contract & Exactness Gates

- Zero new `unsafe` (`#![forbid(unsafe_code)]` preserved in `src/pooled/par_fused.rs`).
- Zero changes to production defaults, `#4110`, `#4111`, `#4113`, or workstation queue.
- Exact byte-for-byte SHA-256 and `ab::Hash` parity across all tested corpora: `wikidata.bz2`, `wikidata-x4.bz2`, `text-x8.bz2`, `text.bz2`, `records.bz2`, `random.bz2`, `runs.bz2`, `pattern.bz2`, `onebyte.bz2`.
- Malformed and truncated input parity matching `decode_parallel` (empty, short headers, truncated prefixes, trailing junk, trailing `BZh`, bit-flips, dense false magics, runt blocks, early drop).
- Matched consumer work when comparing internal `decode_into_with_stats` vs public `BzReader::parallel_in_memory`:
  - `endpoint`: exact 2-byte (`first` + `last`) block endpoint checksum matching `#3789` `clock.rs`.
  - `ab_hash`: exact `examples/ab.rs` 4-lane `Hash::update` over every delivered byte matching `0.5.38` History `mibz2-inmem-lent`.
- Both **warm** (1 in-process warm decode before timing) and **fresh** (new subprocess per sample, cold allocator and page faults) conditions measured on the exact same binary and source.
- Charge all extra worker work, allocations, CPU time, and peak RSS (`VmHWM`).

## 3. Decision Rule & Finite Budget

- **Stop on any contract failure** (hash mismatch, malformed mismatch, fallback on valid corpus, extra `unsafe`).
- **Keep the cheapest viable mechanism** that strictly lowers deterministic cost (thread spawns/joins, `mmap`/page-fault churn, or teardown tail) **and** shows consistent non-regression across held-out corpora (`text-x8`, `records`, `random`, `runs`, `pattern`) on this 4-vCPU Xeon VM (`Intel Xeon Platinum 8581C`, Rust `1.99.1`), in both default and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds.
- **VM scope honesty:** Physical 10-thread i9-10900K throughput (`GB/s`) cannot be claimed from a 4-vCPU VM; VM results price deterministic counters, stage ratios, and mechanism plausibility, and define one short matched i9 diagnostic for later qualification.
- **Budget:** <= 45 minutes VM wall time; 0 i9 workstation queue time; 0 heavy CI runs.

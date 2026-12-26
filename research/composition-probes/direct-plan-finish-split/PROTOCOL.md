# Protocol: `decoder-composition--direct-plan-finish-split`

Frozen before any prototype timing or cache simulation on `29ce1ebc829a26a770188988df7dc0b1af9ec30c`.

## 1. Hypotheses and Scope

From archived i9-10900K data (`stage-counters-i9` on v0.5.33, `pool-concurrency-sweep`, `pool-contention-combined`, `release-decode-parallel`, and `release-decode-parallel-x4` through v0.5.38), `decode_parallel` on Wikidata x4 (838,800,784 B, 10 unrestricted threads) runs at **125.77 ms** (1,209.2 in-API core-ms, 9.61 busy cores) vs **83.88 ms** target (10 GB/s).

We test two non-overlapping scheduling designs against the demonstrated concurrency losses (NOT overlapping A2/#4104, #4105/#4106, #3923, `ten-worker-l3-residency`, or `fresh-output-pay-once`):

1. **Role-split asymmetric pool (`role_split(P, F)`):**
   - `P` Plan-only workers hold `Decoder` (`OpenCells`, `ScanScratch`, `SymBuf`, `Ranks`) and only execute `Plan` (Huffman + MTF/front-ranks + pass1 + induction + wiring + chase/capture).
   - `F` Finish-only workers hold zero `Decoder` scratch and only execute `Finish` (`Program::emit` / `Buffer::finish` + CRC + destination page provisioning).
   - Two target operating points on the 10C/20T i9-10900K:
     - **Same-core-count (`T=10`):** `7P+3F`, `8P+2F`, `6P+4F` keep active `OpenCells` decoders ≤ 8 (below `pool-concurrency-sweep`'s cliff between 8 and 9 workers, where +64.2 core-ms and +0.32 GB DRAM appeared).
     - **Idle-SMT (`T=11..20`):** `10P+F` (`F ∈ {2, 4, 6, 8, 10}`) exploits otherwise-idle SMT siblings (today `MAX_WORKERS=10` leaves 10 hardware threads idle; `T=20` is identical to `T=10`, 126.02 vs 125.77 ms) without `#3296`'s 19-`OpenCells` blowup (192.89 ms, 1.71× RSS).
   - Sub-variants: `strict` (Plan never finishes) and `elastic` (Plan helps Finish when window is full; Finish never allocates a `Decoder`).

2. **Temporal phase isolation (`two_phase` and `wave(K)`):**
   - **`two_phase`:** Phase 1 runs `Plan` on all blocks with zero `dst` allocated (no faults, no zeroing, no write-allocate RFOs, no 838.8 MB streaming eviction during `wiring`/`chase`/`pass1`/`induction`). Between phases: verify `valid()` (refusing malformed input with zero `dst` allocation), optionally drop all `Decoder`s, allocate exact `dst = try_zeroed(total_len)` (no over-allocation, no growth epochs, no `shrink_to_fit`). Phase 2 runs `Finish` with zero `Mutex`/`Condvar`/HoL waits under three schedules: `atomic` (`fetch_add`), `contiguous` (byte-balanced contiguous block ranges so adjacent pages are never faulted by different cores), and `lpt` (longest-first).
   - **`wave(K)`:** Alternates `Plan` waves of up to `K` blocks (`K ∈ {16, 24, 40, 64, 128}`) and `Finish` waves draining those `K` blocks, bounding buffered `Program`+tape memory without paying `two_phase`'s full-input DRAM round-trip.

3. **Ablation:** `base_fused_scan` keeps `base`'s homogeneous worker pool but fuses `candidates()` and `epoch()` into one `std::thread::scope` + barrier, isolating double-spawn/join overhead.

## 2. Correctness and Safety Contract

Every arm must:
- Preserve exact public fresh-output semantics (`&[u8] -> Vec<u8>`, no caller buffer reuse).
- Match `mibz2::decode_parallel` byte-for-byte and SHA-256 on every corpus:
  - `wikidata.bz2` (431 blocks, 209,700,196 B)
  - `wikidata-x4.bz2` (1,724 blocks, 838,800,784 B)
  - `wikidata-distinct.bz2` (1,200 distinct blocks, if built)
  - Stress corpora: `text`, `random`, `records`, `runs`, `pattern`, multi-stream concat, bzip2 `-1`/`-5`/`-9`, empty/truncated/corrupted/false-magic inputs (must refuse cleanly to `None` and match production's exact result/error).
- No new `unsafe` outside strictly checked disjoint slice splitting (or zero new `unsafe` via `split_at_mut` / `chunks_mut`). In `two_phase` and `wave`, all slice disjointness is established sequentially before spawning Phase 2 threads using safe `split_at_mut` into `Vec<&mut [u8]>`.
- Bound `two_phase` pending buffer memory (`<= max(512 MiB, 8 * data.len())`) so hostile inputs fall back cleanly rather than OOMing.

## 3. Measurements (This 4-vCPU Non-SMT VM)

1. **Exact block telemetry (`29ce1ebc`):** Per-block `plan_ns`, `finish_ns`, `out_bytes`, `is_open`, `is_program`, `tape_bytes`, `slots_bytes`, `widths_bytes`, `long_bytes`, `segs_bytes`, `pre_cap`, and `base` cross-worker handoff rate on Wikidata x1, Wikidata x4, and stress corpora.
2. **Cachegrind i9-10900K L3 model (`--LL=20971520,20,64`):** Instruction-accurate and address-accurate L3 read/write misses (total DRAM-equivalent bytes = `DLmr + DLmw + ILmr`, 64 B lines) comparing `homo(10)`, `split(8,2)`, `split(7,3)`, `split(6,4)`, `wave(K)`, and `two_phase` on real Wikidata blocks with exact `29ce1ebc` machine code.
3. **VM wall / CPU / RSS / minor-faults (`W=4` fresh processes, interleaved rotated rounds):**
   - `base`, `base_fused_scan`, `role_split(3,1)` (`strict` & `elastic`), `role_split(2,2)`, `wave(16/32/64)`, `two_phase(atomic/contiguous/lpt, drop/keep)` on Wikidata x4, Wikidata x1, and stress corpora (`text`, `random`, `records`, `pattern`).
   - Reported with geometric-mean paired ratios and 95% t-intervals.
   - Explicitly labeled **VM-only (4 cores, no SMT, nested paging, 2 MiB L2 / large L3)** — never presented as i9 wall timings.
4. **Frozen i9-10900K Forecast & Qualification Plan:** Priced from `29ce1ebc` block telemetry + Callgrind L3 DRAM deltas + archived `pool-concurrency-sweep` / `pool-contention-combined` / `stage-counters-i9` slopes, with explicit falsifiers and a bounded one-attempt i9 comparison plan.

## 4. Stop / Advance Criteria

- **Advance** an arm as a runnable i9 candidate only if: (a) 100% byte/error-exact across all corpora and stress cases, (b) zero unjustified RSS blowup (report exact peak RSS delta), and (c) either its VM wall/CPU or its i9-L3 Cachegrind DRAM model predicts **>= 2.0% (>= 2.5 ms)** whole-call saving on Wikidata x4 at `T=10` or `T=20` after charging its measured buffering/barrier/synchronization overhead.
- **Stop** any arm whose modeled or measured overhead exceeds its ceiling (e.g., if `two_phase`'s `Program`+tape DRAM round-trip outweighs temporal isolation).

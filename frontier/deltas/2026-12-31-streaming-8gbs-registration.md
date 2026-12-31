claim: explore--streaming-8gbs
by: antigravity
outcome: partial
evidence: research/composition-probes/streaming-8gbs/{README.md,HANDOFF.md,ledger.py,cfar_residency.py,storage_effects.py,patches/streaming-8gbs.patch,i9/,results/}, bench/cooperative/bench-streaming-8gbs-i9.json, base 15d3d5821 (0.5.42 master, 0 diff vs 970c8c7c5 in src/Cargo and 0 diff vs v0.5.41 e29814536 on streaming), candidate 521b7fcb8

# Unified progressive StreamPool registered for one i9 qualification against 0.5.42 master

**What was asked:** finish the StreamPool investigation targeting 8.00 GB/s on the ordinary public streaming reader (`BzReader::parallel` via `std::io::Read`, `ab` arm `mibz2`) on Wikidata x1 at unrestricted 10 threads on the physical i9-10900K, verify the release baseline pin, obtain independent correctness and qualification review, and run one registered i9 qualification after the 0.5.42 release work.

**Baseline pin verification:**
- Exact released `v0.5.41` annotated tag commit: `e29814536da3d462767b2eb2032c88b2379842aa`.
- Current `origin/master` (`15d3d5821b89e5ee11a82313d74577af9e9741e8`) has 0 diff vs `970c8c7c5` (0.5.42 release candidate) in `src/`, `Cargo.toml`, and `Cargo.lock`, and 0 diff vs `v0.5.41` (`e29814536`) across the entire streaming reader path (`src/read.rs`, `src/pooled/`, `src/stream.rs`, `src/parallel.rs`, `src/joined/`).
- Rebased cleanly onto `15d3d5821` with zero conflicts; C4 fresh whole-output (`src/placed/contiguous.rs`) is completely untouched.

**Candidate mechanisms (`521b7fcb8`, zero new `unsafe`):**
1. Unified progressive whole-block `StreamPool` (`src/pooled/stream_pool.rs`, `src/stream.rs`, `src/read.rs`) with 256 KiB -> 1 MiB (adapting to 2 MiB on incompressible inputs) feeder, AVX2 stride-2 magic scan, exact candidate `until` bounds, and deadlock-free `FallbackGate(6)` eliminating sacrificial `StreamDecoder` spawn/handover.
2. Fused `joined::Front` + verified storage-effects `queues`-in-`out` overlay (`R |> K |> I = A <= A`) with `try_walk_settle_keep_len` and `Done { bytes, len }` so recycled demand-zeroed `ROOM` buffers never truncate or fault untouched tail pages, plus per-worker `non_open_streak` overlay bypass.
3. Separated slot window (`WINDOW_PER_CORE = 4`) vs L3 byte residency cap (`READY_BYTE_CAP = 8 MiB`, `free_cap = cores + 2`) and immediate `Read::read` buffer recycling (`release_if_spent`).
4. Single-pass per-CPU sysfs cache in `MachineCache` (`src/parallel.rs`, fresh `Machine::here` `0.795 -> 0.390 ms` on 4 vCPUs).
5. Fast EOF worker exit with parallel idle-buffer teardown (`drop_ms` `2.11 -> 0.41 ms` on VM).

**Pre-i9 VM reconciliation:** on 4 vCPUs T=4, ordinary `mibz2` improved `155.00 -> 101.10 ms` (`0.652`, contract test `98.10 ms` / `2137.6 MB/s`), `cpu -19.3%`, Callgrind `Ir -19.05%` (vs `[-16%, -22%]` forecast), `minflt -19.4%`, peak RSS `-28.2%`; `text` `0.913`, `random` `0.990`, `records` `0.976`, `runs` `0.988`, `onebyte` `0.927`; exact `stock` vs `cand` in both D and J layouts won on both `wikidata` (`D=0.762`, `J=0.891`) and `wikidata-h06` (`D=0.713`, `J=0.751`).

**Frozen i9 forecast & decision rule (`bench/cooperative/bench-streaming-8gbs-i9.json`):** one 4-batch (128-round) unrestricted 10-thread attempt on `ab child mibz2` in D and J layouts (`stock` = `15d3d5821` vs `cand` = `521b7fcb8`), recording wall, throughput (GB/s vs 8.00 GB/s), CPU occupancy (`cpu / wall`), drop time, peak RSS, and proportionate breadth-guard trade-offs.

**Next:** CI (`ab-recipe-validation`), independent correctness and qualification review at exact head SHA, queue-only PR to `master` behind 0.5.42 release work, then physical i9 execution and readback.

incidents: none

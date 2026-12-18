# Frozen Evaluation Protocol: Whole-Output Provisioning (`whole-output-provisioning`)

- **Claim:** `whole-output-provisioning`
- **Date frozen:** 2026-12-18 (pre-data; C1a/C2)
- **Baseline pin:** `19dc3bc561695b0b277dd36375bcac97c47a300a` (`origin/master`, v0.5.33 + Qbase deferred interval tour + direct contiguous placement `src/placed/contiguous/budget.rs`)
- **Host (VM diagnostic):** 4-vCPU Intel Xeon x86_64 KVM, Linux 6.18.65, 16 GiB RAM, `thp/enabled=[madvise]`, `thp/defrag=[madvise]`, `HugePages_Total=0`, rustc 1.99.1. Local VM timing is diagnostic only (C5); bare-metal i9 requires a frozen cooperative recipe (`bench/cooperative/`) run by Louis.
- **Path coordination:** Does NOT modify `src/placed/contiguous.rs`, `src/placed/contiguous/budget.rs`, or `src/demand_zero.rs` (held by `contiguous-large-output`, PR #3628), nor duplicate `bench-direct-output-hugetlb-i9` (held by `decoder-composition--whole-output-page-provisioning`, PR #3478/#3703). All direct-route arm variants are staged into an isolated temporary copy from `baseline` via `git archive` (leaving production `src/` clean during screening).

## Question

On the shipped 0.5.33 fixed-capacity direct contiguous whole-output route (`try_zeroed(shape.capacity)` + `Decode::epoch` + `truncate` + `shrink_to_fit`), how do all three provisioning arms perform on complete API latency (`api_s`), total wall (`wall_s`), `drop_s`, `user_s`, `sys_s`, total CPU (`cpu_s`), minor page faults (`minflt`), peak RSS (`VmHWM`), `VmPeak`, and live `AnonHugePages` across both `default` and 32-byte branch-aligned (`JCC-32B`: `RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`) builds?

## Corpora (all byte-exact against libbzip2 / sequential `mibz2::decode`)

1. **`wikidata-x4`** (`47,419,732 B` -> `838,800,784 B`, 1,724 blocks, primary workload).
2. **`text-x4`** (`4,768,000 B` approx., `4 × text.bz2` -> `31,750,700 B`, primary guard) and **`text-x8`** (`9,536,000 B` approx., `63,501,400 B`).
3. **`random`** (`1,729,409 B` -> `2,000,000 B`, secondary guard; tests over-faulting when `shape.capacity` exceeds decoded length).

## Arms

### Baseline
- **`B0_direct`**: Unmodified shipped `attempt_budget` direct contiguous route (`try_zeroed(shape.capacity)` + `Decode::epoch` + `truncate` + `shrink_to_fit`), `GLIBC_TUNABLES` unset.
- **`B0_fallback`**: Unmodified shipped `decode_parallel_shaped` (`src/whole.rs` fallback, diagnostic reference).

### Arm (a): Huge-page provisioning of the output
- **`A1_hugetlb`**: `B0_direct` with `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` (allocator-only contrast; i9 measurement already registered in PR #3478 / #3703 `bench-direct-output-hugetlb-i9`, NOT duplicated here).
- **`A2_madv_hp`**: `B0_direct` with whole-buffer `madvise(aligned_2m_interior, len, MADV_HUGEPAGE)` immediately after `try_zeroed(shape.capacity)` (fixed-capacity non-growing mapping).
- **Mandatory Arm (a) diagnostics:**
  - `strace -e trace=mremap,madvise` check on `A2_madv_hp` (`try_zeroed` + interior `MADV_HUGEPAGE` + `shrink_to_fit`) confirming `0` `mremap` `EFAULT` on shrink-only fixed-capacity allocation, contrasted against #3466's growing-`Vec` `mremap` `EFAULT` (root-caused in #3478 Part 1/2).
  - Explicit `mmap(MAP_HUGETLB)` check confirming `ENOMEM` when `/proc/meminfo` `HugePages_Free == 0` (non-default; requires admin `vm.nr_hugepages`).
  - Constrained-allocation `RLIMIT_AS` suite (`680 MiB`, `384 MiB`, `256 MiB`).

### Arm (b): Parallel / batched pre-faulting of the fixed-capacity direct contiguous output
All Arm (b) variants operate on ordinary 4 KiB pages (zero THP compaction hazard, zero VMA splitting):
- **`B1_worker_mpw`**: Zero extra threads. Inside `Work::Finish(buf, dst, stored)`, immediately before `buf.finish(dst, k)`, the owning worker calls `madvise(page_aligned_interior(dst), len, MADV_POPULATE_WRITE)` on its own exclusive slice `dst`. Zero over-faulting, zero extra threads, zero RSS bloat; replaces ~205k page-fault exceptions with ~1,724 batched kernel populate syscalls.
- **`B2_async_mpw`**: `P` helper threads (`P = 2`) calling `madvise(chunk, MADV_POPULATE_WRITE)` on disjoint 2 MiB chunks strictly ahead of `assigned` and strictly bounded by `planned_bytes` (the exact sum of `plan.len` across completed `Work::Plan`s, so zero over-faulting on `random`/`text`), with lock-guarded disjoint range tracking (`in_flight` ranges never overlap any range handed to `Work::Finish`).
- **`B3_async_touch`**: Same bounded-horizon disjoint-chunk design as `B2_async_mpw`, using portable 4 KiB stride user-space writes (`ptr.add(off).write(0)`) instead of `MADV_POPULATE_WRITE` (zero syscalls/FFI; models overlapped prefaulting portable to non-Linux / pre-5.14 kernels).
- **`B4_sync_par_mpw`**: Parallel `MADV_POPULATE_WRITE` across all `W` workers over `dst[..cap]` immediately after `try_zeroed(cap)` and before `Decode::epoch` (diagnostic upper-bound on raw parallel kernel zeroing without overlap, and prices over-faulting on `random`/`text`).

Arm (b) is measured in two concurrency regimes on the 4-vCPU VM:
1. **`W = 4` (saturated cores):** 4 decode workers (+ 2 async helpers for `B2`/`B3` contending for the same 4 vCPUs). Tests whether `MADV_POPULATE_WRITE` saves real CPU/wall even with zero idle cores.
2. **`W = 2` (idle-core overlap regime):** 2 decode workers (+ 2 async helpers for `B2`/`B3` on the 2 otherwise-idle vCPUs). Models the i9-10900K's 10 decode workers on 20 logical CPUs (10 idle SMT siblings) for overlapped prefaulting.

### Arm (c): Caller-supplied reusable output buffer API (`decode_into` / `OutputBuf`)
- **`C1_reuse_buf`**: Pre-allocated 4 KiB `Vec<u8>` buffer passed into direct placement (`try_decode_into`-style), measuring Call 0 (cold) and Calls 1..3 (warm repeat, zero `memset`, zero output page faults) on `wikidata-x4` (838.8 MB), `text-x4`, and `random`, in both `default` and `JCC-32B` builds.
- **`C2_reuse_vec_clear`**: Same reusable `Vec<u8>`, cleared and safely re-zeroed (`clear()` + `resize(cap, 0)`) on each repeat call (prices the safe `&mut Vec<u8>` re-zeroing penalty on 838.8 MB).
- **Mandatory Arm (c) checks:** Error-safety parity (corrupt/truncated/bad-CRC inputs never expose unverified bytes) and consolidated Rust + Python public API shape recorded in `frontier/claims/whole-output-provisioning.toml`'s `needs_louis` (RULES D).

## Measurement & Pairing Discipline

- Fresh subprocess per invocation (so kernel page tables, `VmHWM`, `VmPeak`, `minflt`, `user_s`, `sys_s`, and `AnonHugePages` are completely isolated per arm).
- **5 interleaved shuffled paired rounds** per `(build, regime, corpus)` after 1 untimed warmup per build, for both `default` and `JCC-32B` builds.
- Every run records: `api_s` (complete API latency to returned `Vec`/slice), `wall_s` (through full output FNV/checksum verification), `drop_s` (buffer deallocation / `munmap`), `user_s`, `sys_s`, `cpu_s`, `minflt`, `majflt`, `vm_hwm_kib`, `vm_peak_kib`, `anon_huge_kib` (read while output is live), `out_len`, `out_hash`.
- Paired log-ratio geometric mean and 95% t-interval computed per `(arm, baseline)` across rounds.

## Pre-Registered Decision Rules (Immutable under C2)

1. **Hard gate (all arms, §1):** 100% byte-exact match against sequential `mibz2::decode` / `libbzip2` on all corpora, full malformed-input parity, zero `RLIMIT_AS` panics/aborts on constrained fixtures, and Miri/B5 safety on any `unsafe` destined for `src/`. Failure = immediate **STOP**.
2. **Arm (a) (Huge pages):**
   - Do not duplicate `bench-direct-output-hugetlb-i9` (PR #3478/#3703).
   - Unconditional `madvise(MADV_HUGEPAGE)` inside `src/` (`A2_madv_hp`) is **STOP (scoped dead-end)** if it fails to beat `B0_direct` on `api_s` across both `default` and `JCC-32B` on `wikidata-x4` or exhibits THP compaction/RSS hazards (corroborating #3621/#3623/#3653/#3655).
   - Explicit `MAP_HUGETLB` is **NOT-DEFAULT** when `HugePages_Free == 0` (`ENOMEM`).
3. **Arm (b) (Parallel / batched pre-faulting):**
   - **CLEAR TO i9 REGISTRATION** if any Arm (b) variant (`B1_worker_mpw`, `B2_async_mpw`, `B3_async_touch`, `B4_sync_par_mpw`) achieves:
     - `api_s` ratio `<= 0.97` (95% CI upper `< 1.00`) on `wikidata-x4` in **both** `default` and `JCC-32B` builds in `W = 4` **or** `W = 2` (idle-core overlap);
     - `text-x4` and `random` `api_s` ratios `<= 1.05` (point estimate, `PERFORMANCE-POLICY.md §2`);
     - peak RSS growth `<= +10%` or `<= +64 MiB` bounded (§2 rule 4).
   - **STOP (scoped dead-end)** for every Arm (b) variant that fails the bar across both builds (record exact numbers in `frontier/dead-ends.tsv`).
   - Any clearing Arm (b) variant gets a short, frozen cooperative i9 recipe (`bench/cooperative/bench-direct-prefault-i9.json`, `expect=15m`) or direct production follow-up (respecting #3628's exclusive hold on `src/placed/contiguous.rs` and `src/placed/contiguous/budget.rs`).
4. **Arm (c) (Reusable output buffer API):**
   - Report measured `wikidata-x4` (838.8 MB), `text-x4`, and `random` Call 0 + Repeat `api_s`, `wall_s`, `sys_s`, `minflt`, and `VmHWM` in both `default` and `JCC-32B` builds; consolidate with PR #3634 and PR #3653 into `frontier/claims/whole-output-provisioning.toml`'s `needs_louis` (RULES D) with concrete Rust + Python API shape and recommendation.

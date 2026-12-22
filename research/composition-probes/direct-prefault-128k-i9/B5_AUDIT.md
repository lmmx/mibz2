# B5 Safety Audit Scope: `prov128.rs` (`bench-direct-prefault-128k-i9`)

**Status:** Pre-promotion audit package prepared by the implementer. **Independent B5 review by a
different agent is mandatory before any production promotion** (`docs/team/RULES.md` B5/O2).
Self-review is ineligible.

## 1. `unsafe` Surface & Module Boundary

- All `unsafe` code added for provisioning lives in a single function,
  `prov128::call_madvise(lo: usize, len: usize) -> bool` (in `prov128.rs`, staged at `src/prov128.rs`).
- `src/placed/contiguous.rs`, `src/placed/contiguous/budget.rs`, and
  `src/open/out_tail_tour/program.rs` add **zero `unsafe`** (`src/open/out_tail_tour/program.rs`
  retains `#![forbid(unsafe_code)]`).
- `examples/ab.rs` adds one `getrusage(0, &mut r)` call matching the existing `rusage` helper.
- Production `src/` is unmodified on this branch; both staged release builds emit **zero warnings**.

## 2. Safety Argument for `call_madvise`

```rust
let r = unsafe { madvise(lo as *mut core::ffi::c_void, len, MADV_POPULATE_WRITE) };
```

Preconditions verified before every call:
1. **Page alignment & non-zero length:** `aligned_block_range` (`direct-mpw-block`) and
   `next_chunk_range` (`direct-mpw-128k`) compute `lo` rounded upward and `hi` rounded downward to
   `PAGE = 4096` using `checked_add` / `saturating_add`. Both return `None` when `hi <= lo` or on
   any `usize` overflow. On architectures with a larger page size, `madvise` can only refuse with
   `EINVAL`, which falls through safely to ordinary demand-zero faulting.
2. **Exclusive live writable borrow:** Both `provision_block(dst)` and `provision_chunk(dst, ..)`
   borrow `dst: &mut [u8]` exclusively for the entire synchronous syscall. `base <= lo < lo + len <= base + dst.len()`.
   No aliasing reference exists on any thread (each block's slice is peeled disjointly by
   `split_at_mut` inside `Pool::take`).
3. **Kernel advice semantics (`MADV_POPULATE_WRITE = 23`, Linux >= 5.14):** Only populates/faults
   existing anonymous pages in the VMA with write permission. Never unmaps, never changes mapping
   permissions, never modifies already-initialized contents.
4. **Error handling & fallback:** Return code is checked immediately. Failures increment `FAILED`
   and record `ERRNO`; `EINVAL` (22) or `ENOSYS` (38) latch `UNSUPPORTED` so older kernels incur at
   most one failed syscall. In `provision_chunk`, any failure sets `*prov_end = dst.len()` so that
   block stops issuing syscalls and completes via normal demand-zero faulting.

## 3. Structural Reusable-Buffer Exclusion

No global active flag can leak into caller-owned reusable buffers:
- `Decode::provision_mode: u8` defaults to `0` in `Decode::new`.
- Only `placed::contiguous::budget::attempt_budget` sets `decode.provision_mode = prov128::mode_for_fresh(shape.capacity)`
  immediately after allocating a fresh `demand_zero::try_zeroed(shape.capacity)` buffer (and only
  when `capacity >= 16 MiB`).
- `placed::contiguous::try_decode_into` calls `place` -> `Decode::new`, so `provision_mode` is
  always `0` even if another thread concurrently runs `decode_parallel` with arm `1` or `2`.
- **Production note:** Before any production promotion, `prov128::ARM` / `UNSUPPORTED` / telemetry
  atomics are replaced with the single production policy (no global mutable arm selector needed).

## 4. Verification Receipts (VM, exact `v0.5.35` source, staged stamp `85273e12179a`)

| check | result | artifact |
|---|---|---|
| Nightly Miri (`prov128::tests`: provenance, monotonic chunking, scoped-thread atomics) | **6/6 PASS** (`114.30s`, `rustc 1.103.0-nightly`, `miri 0.1.0`, zero UB) | `results/miri.txt` |
| Pure-Rust bounds, overflow & provenance unit tests (`prov128::tests`) | 6/6 PASS (`0.01s`) | `cargo test --lib prov128::tests` |
| Existing direct-route unit tests (`placed::contiguous::`) | 21/21 PASS (`1.88s`) | `cargo test --lib placed::contiguous::` |
| Zero-warning release builds (`default` `2ae4cfb0…`, `jcc32` `94cdcc38…`) | PASS (0 warnings) | `run.sh validate` |
| Exact byte/CRC parity (8 corpora, arms `0`/`1`/`2`, incl. `runs`/`pattern` fallback) | 8/8 PASS | `results/checks.txt` |
| Reusable-buffer `try_decode_into` zero-provisioning (3 corpora × arms `1`/`2` × 3 passes) | 18/18 PASS (`calls=0`, `bytes=0`) | `results/checks.txt` |
| `LD_PRELOAD` `madvise` refusal (`EINVAL`, `ENOSYS`, `ENOMEM`, `EFAULT`) | PASS (exact output; `EINVAL`/`ENOSYS` latch after 1 call; `ENOMEM`/`EFAULT` 1 fail/block) | `results/checks.txt` |
| Standalone partial mid-block refusal (`direct-mpw-128k`, `REFUSE_AFTER=3`, `ENOMEM`) | PASS (`calls=67`, `bytes=393216`, `failed=64`, exact) | `results/checks.txt` |
| Seeded malformed-input parity (`text.bz2`, 1,200 mutants, exact error-string equality) | 1,200/1,200 PASS (`ok=1`, `err=1199`) | `results/checks.txt` |
| Targeted above-16-MiB malformed parity (`text-x8.bz2`, 63.5 MB, exact error strings) | 16/16 PASS (`ok=2`, `err=14`, `calls=[0, 913, 7383]`) | `results/checks.txt` |
| Targeted above-16-MiB malformed parity (`wikidata-x4.bz2`, 838.8 MB, exact error strings) | 16/16 PASS (`ok=1`, `err=15`, `calls=[0, 13418, 93919]`) | `results/checks.txt` |
| `RLIMIT_AS` parity (`384 MiB` `text-x8`, `512 MiB` `wikidata-x4`) | PASS (all 3 arms `rc=0` exact at `384 MiB`; all 3 `rc=134` at `512 MiB`, identical `189678928` B) | `results/checks.txt` |
| Hard physical-memory limits (Docker cgroup v2, zero swap, 28 cases incl. tight + `ENOMEM`) | PASS (identical exit codes & RSS across all 3 arms; clean `137` below working set; zero corruption) | `results/memlimit_checks.md` |

## 5. Known Caveats / Open Items for Production Promotion

1. **Miri scope:** `prov128::tests` covers the pure-Rust range math, real slice provenance,
   monotonic chunking, and scoped-thread atomics. The `extern "C" fn madvise` kernel syscall itself
   cannot run inside Miri and is covered by `LD_PRELOAD` refusal, above-16-MiB malformed parity,
   `RLIMIT_AS`, and Docker cgroup v2 hard physical-memory-limit tests.
2. **Independent B5 review + i9 confirmation:** Neither self-review nor VM timings qualify
   production promotion. The production PR also needs clean removal of `prov128` global arm
   selection and any staging-only `#[cfg(test)]` wrapper.

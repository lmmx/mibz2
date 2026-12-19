# Proposed Public API Shape: Reusable Parallel Decoder & Caller-Supplied Output Buffers

- **Claim:** `decoder-composition--reuse-memory-between-decodes`
- **Draws on:** `parallel-decoder-pool-and-sysfs-cache`
- **Status:** Proposal for owner review (no `src/` changes merged; v0.5.33 pending)

---

## 1. Design Goals & Invariants

1. **Zero CPU-specific gates:** Identical dispatch on every x86-64 and aarch64 CPU (`Kernels::detect()` selects SIMD instructions only).
2. **Strict error safety (never expose unverified bytes as valid after an error):**
   - On ANY decode error (bad header, corrupt Huffman/MTF/BWT/RLE, bad block CRC, bad stream combined CRC, truncated stream, trailing garbage) or panic unwind, the caller can never observe unverified bytes as valid output.
   - `&mut Vec<u8>` is unconditionally truncated back to its pre-call length (`initial_len`) via a `Drop` guard (pre-existing bytes `0..initial_len` preserved untouched).
   - `OutputBuf` resets `valid_len = 0` at entry and scrubs any dirty prefix on error/unwind; `as_slice()` returns `&[]`.
   - `&mut [u8]` returns `Err(DecodeSliceError::BufferTooSmall | Decode(Error))` and scrubs every written prefix byte to `0` on error/unwind.
3. **Semver-safe error types:** `mibz2::ErrorKind` is not `#[non_exhaustive]`, so fixed-slice decoding returns a dedicated `DecodeSliceError` enum rather than adding a breaking variant to `ErrorKind`.
4. **Bounded memory & clean teardown:**
   - All worker threads are joined synchronously on `Drop` (no detached threads or leaked memory).
   - `ParallelDecoder::shrink_to_fit()` releases retained per-worker scratch and block/program buffers while keeping worker threads alive.
   - `OutputBuf::shrink_to_fit()` / `OutputBuf::shrink_to(min_cap)` lets callers bound peak retained output memory after an unusually large file.
5. **Single-block / small-file fast path built in:**
   - When an input is small (`< 128 KiB` compressed) or has `<= 1` block, `ParallelDecoder` scans and decodes inline on the calling thread using worker 0's warm scratch with zero mutex locks and zero thread wakeups — eliminating the `1.6×` parallel regression that `decode_parallel` currently suffers on small files.

---

## 2. Proposed Rust Public API

### 2.1 Types & Trait Bounds

```rust
/// Reusable parallel bzip2 decoder keeping persistent worker threads,
/// per-worker scratch memory, and recycled block/program buffers across decodes.
///
/// `Send` (can be moved between threads or wrapped in `Mutex<ParallelDecoder>`).
/// Methods take `&mut self` to enforce exclusive use at compile time without
/// an outer serialization lock or accidental oversubscription.
pub struct ParallelDecoder { /* private */ }

/// Reusable, auto-growing output buffer that keeps its backing memory initialized
/// across decodes so repeat calls avoid both OS page faults and whole-buffer
/// zeroing (`memset`), while never exposing unverified bytes on error.
///
/// 100% safe Rust. Implements `Default`, `Debug`, `AsRef<[u8]>`, `Deref<Target = [u8]>`.
/// `Send + Sync`.
pub struct OutputBuf { /* private */ }

/// Error returned when decoding into a fixed-capacity caller slice (`&mut [u8]`).
/// Implements `Clone`, `Debug`, `PartialEq`, `Eq`, `Display`, `std::error::Error`,
/// and `From<Error>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeSliceError {
    /// Destination slice was too small for the decoded output.
    /// Any bytes written before overflow detection have been scrubbed to zero.
    BufferTooSmall,
    /// Input was not a valid bzip2 stream (exact `Error` parity with `decode`).
    /// Any bytes written before error detection have been scrubbed to zero.
    Decode(Error),
}
```

### 2.2 Constructors & Memory Lifecycle

```rust
impl ParallelDecoder {
    /// Create a reusable decoder with `threads` total worker threads
    /// (including the calling thread; clamped to >= 1) using `Kernels::detect()`.
    pub fn new(threads: usize) -> Self;

    /// Create a reusable decoder with explicit SIMD `Kernels`.
    pub fn with_kernels(threads: usize, kernels: Kernels) -> Self;

    /// Total worker threads configured (including the calling thread).
    pub fn threads(&self) -> usize;

    /// Kernels configured for this decoder.
    pub fn kernels(&self) -> Kernels;

    /// Release retained per-worker scratch and block/program buffers without
    /// destroying the persistent worker threads.
    pub fn shrink_to_fit(&mut self);
}

impl OutputBuf {
    pub fn new() -> Self;
    pub fn with_capacity(capacity: usize) -> Self;
    pub fn as_slice(&self) -> &[u8];
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn capacity(&self) -> usize;
    /// Set logical valid length to 0 while keeping warm initialized capacity.
    pub fn clear(&mut self);
    pub fn shrink_to_fit(&mut self);
    pub fn shrink_to(&mut self, min_capacity: usize);
    /// Truncate to `self.len()` and take ownership as a `Vec<u8>`.
    pub fn into_vec(self) -> Vec<u8>;
}
```

### 2.3 Decode Methods

```rust
impl ParallelDecoder {
    /// Decode a whole `.bz2` slice into a fresh `Vec<u8>`, reusing threads and scratch.
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<u8>, Error>;

    /// Decode a whole `.bz2` slice, appending verified bytes to `out` and returning
    /// the number of bytes appended.
    ///
    /// On ANY error or panic unwind, `out` is truncated back to its original length
    /// before this call; pre-existing bytes are untouched and unverified bytes are
    /// never exposed.
    pub fn decode_into(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<usize, Error>;

    /// Decode a whole `.bz2` slice into a reusable `OutputBuf`, replacing any prior
    /// verified contents without re-zeroing warm capacity (zero `memset`, zero faults
    /// on repeat calls).
    ///
    /// On ANY error or panic unwind, `out.as_slice()` is empty and any dirty prefix
    /// is scrubbed to zero.
    pub fn decode_into_buf(&mut self, data: &[u8], out: &mut OutputBuf) -> Result<usize, Error>;

    /// Decode a whole `.bz2` slice directly into a fixed-capacity caller slice `dst`,
    /// returning the verified byte count `n` (`&dst[..n]` is valid).
    ///
    /// On ANY error (`BufferTooSmall` or `Decode`) or panic unwind, every byte
    /// written to `dst` during the attempt is scrubbed to zero.
    pub fn decode_into_slice(
        &mut self,
        data: &[u8],
        dst: &mut [u8],
    ) -> Result<usize, DecodeSliceError>;
}
```

### 2.4 Optional Stateless Caller-Buffer Free Function?

Should we also expose a top-level stateless `mibz2::decode_into_slice(data, dst, threads)` or `mibz2::decode_into(data, out, threads)`?
- **Recommendation:** Start with methods on `ParallelDecoder` (plus `OutputBuf` and `DecodeSliceError`). If a caller wants to reuse an output buffer across decodes, constructing one `ParallelDecoder::new(threads)` takes only **~0.15 ms** (`151 µs` on 4-vCPU VM) and immediately beats stateless `decode_into_slice_fresh` on **both** large files (`481.6 vs 493.2 ms`, `-95%` repeat page faults) and small files (`198.1 vs 211.3 ms`, `-91%` repeat page faults). Keeping the top-level surface compact (`decode`, `decode_parallel`, `BzReader`, `StreamDecoder`, `ParallelDecoder`, `OutputBuf`, `DecodeSliceError`) avoids API sprawl.

---

## 3. Decision Points for Owner Review

### Decision 1: Backend Implementation — B5-Audited `ScopedPool` vs `#![forbid(unsafe_code)]` `SafeParallelDecoder`
The exact same public API above can be backed by either implementation:

| Backend | `unsafe` | Large 1× Wikidata repeat (4T) | Large RSS | 128 Small Files repeat (4T) | Small RSS |
|---|---:|---:|---:|---:|---:|
| **B5 `ScopedPool` (Recommended)** | 1 isolated ~90-line module (`execute` lifetime erasure + dual RAII guards) | **481.6 ms** (`DO_slice`) / **482.3 ms** (`DO_buf`) (`-20.3%` vs baseline) | **236.1 MB** (`-46.9 MB`) | **198.1 ms** (`DO_buf`, `-46.2%` vs par / `-13.6%` vs seq) | **24.6 MB** |
| **`#![forbid(unsafe_code)]` `SafeParallelDecoder`** | **0** | **502.9 ms** (`DO_slice_safe`, `+4.4%` vs B5, still `-16.8%` vs baseline) | 255.8 MB (`+19.7 MB`) | **202.4 ms** (`DO_vec_copy`, `-45.0%` vs par) | 25.2 MB |

- **Recommendation:** Use B5-audited `ScopedPool` (with Miri + panic/unwind tests, matching the crate's existing B5 standard in `src/whole.rs` and `src/demand_zero.rs`) for zero intermediate copies, lowest RSS, and direct use of `#3612`'s deferred interval tour (`Program::finish`). If zero new `unsafe` is preferred, `SafeParallelDecoder` delivers ~80–90% of the win behind the identical API.

### Decision 2: Include `OutputBuf` Alongside `&mut Vec<u8>` and `&mut [u8]`?
- **Why yes:** On a 210 MB file, reusing plain `&mut Vec<u8>` via `out.clear(); dec.decode_into(data, &mut out)` pays **`+46.2 ms` (`+9.6%`)** on every repeat call solely to re-zero (`memset`) the cleared vector in safe Rust (`528.5 ms` vs `482.3 ms`). `OutputBuf` eliminates that entire `46 ms` `memset` in 100% safe Rust without requiring callers to know bzip2's uncompressed size up front (unlike `&mut [u8]`).
- **Alternative:** If minimal type count is preferred, ship `ParallelDecoder` + `DecodeSliceError` with `decode`, `decode_into(&mut Vec<u8>)`, and `decode_into_slice(&mut [u8])`, and add `OutputBuf` later if requested. (Even simpler: `decode_into` on `ParallelDecoder` can use `OutputBuf` internally or document the `memset` trade-off.)

### Decision 3: Internal `StreamDecoder::new` Sysfs Cache (Zero Public API Change)
- Caching immutable per-CPU `(physical_package_id, core_id)` pairs inside `MachineCache` (`FACTS`) while reading `/proc/self/status` `Cpus_allowed_list` live on every call cuts `Plan::for_threads` warm overhead by **`-77.1%` (`100.4 -> 23.0 µs`, `4.37×` faster on 4-vCPU VM; larger on 20-CPU i9)** while preserving immediate reactivity to runtime `sched_setaffinity`. Safe to land independently after v0.5.33.

### Decision 4: Python Binding Follow-Up (Optional, Deferred)
- A natural Python mirror after Rust API sign-off is a reusable `mibz2.ParallelDecoder(threads=None)` context manager (`with mibz2.ParallelDecoder(4) as dec: ...`) supporting:
  - `dec.decompress(data) -> bytes` (reuses threads & scratch, hands off via `bytes_from_vec`), and
  - `dec.decompress_into(data, buf) -> int` (writes into a caller-supplied writable buffer protocol object like `bytearray` / `memoryview`, releasing the GIL and scrubbing on error).
- Not implemented in this Rust-focused investigation; ready as a thin follow-up once the Rust API is approved.

### Fit With Existing APIs
- `mibz2::decode(&[u8])` / `mibz2::decode_parallel(&[u8], usize)`: remain unchanged one-shot convenience functions.
- `mibz2::BzReader`: remains the `std::io::Read` / `BufRead` streaming adaptor for `Read` sources.
- `mibz2::StreamDecoder`: remains the push/pull streaming decoder (and benefits internally from the `MachineCache` per-CPU sysfs cache).
- `mibz2::ParallelDecoder`: fills the exact gap for multi-file / batch / server workloads that decode many `.bz2` buffers in memory and want zero thread-spawn churn, zero scratch page faults, and optional caller-owned output buffer reuse.

# Proposed Public API Shape: Output Memory Reuse & Reusable Parallel Decoder (For Owner Review)

- **Claim ID:** `decoder-composition--reuse-output-slab-pool`
- **Builds on:** PR #3634 (`research/reuse-memory-between-decodes`, `API_PROPOSAL.md`) and Neon #9 (`docs/journal/2026-12-17-neon-moonshots.md`).
- **Status:** Proposal only — **zero `src/` edits merged** until owner reviews and approves the public API shape (`needs_louis`).

## 1. Unified Public API Surface

Two complementary usage patterns emerged from PR #3634 and this slab-pool investigation:
1. **Caller-owned buffer reuse** (`OutputBuf`, `&mut [u8]`, `&mut Vec<u8>`) on a reusable `ParallelDecoder` — zero global state, zero `MADV_FREE` FFI required in the base tier, 0-unsafe possible.
2. **Pool-owned reclaimable buffer return** (`DecodedBuf: Deref<Target = [u8]>` from an explicit or process-local `SlabPool` using `MADV_FREE` on Linux) — drop-in replacement for callers who want an owned return value (`Result<DecodedBuf, Error>`) without managing an `OutputBuf` lifetime, while remaining lazily OS-reclaimable under memory pressure (`LazyFree`).

```rust
/// Reusable parallel decoder keeping persistent worker threads, per-worker scratch
/// (`Scratch<OpenCells>`, `ScanScratch`, `SymBuf`), and recycled block/program buffers
/// across decodes. Zero CPU-name gates.
pub struct ParallelDecoder { /* private */ }

/// Caller-owned reusable, auto-growing output buffer.
/// Backed by demand-zeroed 4 KiB pages by default (never triggers synchronous THP
/// compaction on Call 0). Reuses warm pages on repeat calls with zero `memset` and
/// zero output page faults.
pub struct OutputBuf { /* private */ }

/// Contiguous decoded output buffer returned by a reclaimable `SlabPool`.
/// Implements `Deref<Target = [u8]>` and `AsRef<[u8]>`.
/// On `Drop`, returns its backing slab to the pool (marking pages `MADV_FREE` on Linux
/// so the OS can reclaim them under memory pressure without swapping or unmapping).
pub struct DecodedBuf { /* private */ }

/// Error returned when decoding into a fixed-capacity caller slice (`&mut [u8]`).
/// Kept separate from `mibz2::ErrorKind` (which is not `#[non_exhaustive]`) for semver safety.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeSliceError {
    /// Destination slice was too small for the decoded output.
    /// Every byte written during the attempt has been scrubbed to zero.
    BufferTooSmall,
    /// Input was not a valid bzip2 stream (exact `Error { kind, block, bit }` parity).
    /// Every byte written during the attempt has been scrubbed to zero.
    Decode(Error),
}
```

### 1.1 Methods on `ParallelDecoder`

```rust
impl ParallelDecoder {
    pub fn new(threads: usize) -> Self;
    pub fn with_kernels(threads: usize, kernels: Kernels) -> Self;
    pub fn threads(&self) -> usize;
    pub fn kernels(&self) -> Kernels;
    pub fn shrink_to_fit(&mut self);

    /// Decode into a fresh `Vec<u8>` (reuses threads & worker scratch only).
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<u8>, Error>;

    /// Decode and append verified bytes to `out: &mut Vec<u8>`.
    /// Note: callers reusing a cleared `Vec<u8>` via `out.clear()` pay safe re-zeroing
    /// (~+9.6% on 210 MB); prefer `decode_into_buf` to avoid that `memset`.
    pub fn decode_into(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<usize, Error>;

    /// Decode into a caller-owned `OutputBuf`, replacing prior contents without re-zeroing
    /// warm pages (zero `memset`, zero output page faults on repeat calls).
    pub fn decode_into_buf(&mut self, data: &[u8], out: &mut OutputBuf) -> Result<usize, Error>;

    /// Decode directly into a fixed-capacity caller slice `dst`.
    pub fn decode_into_slice(
        &mut self,
        data: &[u8],
        dst: &mut [u8],
    ) -> Result<usize, DecodeSliceError>;

    /// (Optional Tier 2) Decode into a contiguous `DecodedBuf` backed by a reclaimable
    /// 4 KiB `MADV_FREE` slab pool (no caller buffer management; lazily OS-reclaimable).
    pub fn decode_pooled(&mut self, data: &[u8]) -> Result<DecodedBuf, Error>;
}
```

### 1.2 Methods on `OutputBuf` & `DecodedBuf`

```rust
impl OutputBuf {
    pub fn new() -> Self;
    pub fn with_capacity(capacity: usize) -> Self;
    pub fn as_slice(&self) -> &[u8];
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn capacity(&self) -> usize;
    /// Resets logical length to 0 while retaining warm pages.
    pub fn clear(&mut self);
    pub fn shrink_to_fit(&mut self);
    pub fn into_vec(self) -> Vec<u8>;
}

impl DecodedBuf {
    pub fn as_slice(&self) -> &[u8];
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    /// Copies or moves into a standard owned `Vec<u8>` (returning slab to pool if slab-backed).
    pub fn into_vec(self) -> Vec<u8>;
}
// + Deref<Target = [u8]>, AsRef<[u8]>, Drop (MADV_FREE checkin to pool)
```

---

## 2. Strict Error-Safety Guarantees (Never Expose Unverified Bytes)

Every method enforces the invariant that **no unverified byte is ever observable as valid output after any error (`Error`, `BufferTooSmall`, or panic unwind)**:
1. **`decode_into(&mut Vec<u8>)`:** On any error or unwind, `out.truncate(initial_len)` runs unconditionally; pre-existing bytes in `out[..initial_len]` are untouched and `len` never advances.
2. **`decode_into_buf(&mut OutputBuf)`:** `valid_len` is reset to `0` before decoding and updated ONLY after every block CRC, every stream combined CRC, and exact EOF checks succeed. On any error, `out.as_slice()` is `&[]` and dirty bytes are scrubbed (or backing slab unmapped so untouched pages are not faulted).
3. **`decode_into_slice(&mut [u8])`:** On `BufferTooSmall`, `Decode(err)`, or unwind, the entire written destination slice is scrubbed to `0` before returning `Err(...)`. Verified by adversarial tests checking no 32-byte plaintext window survives in `dst`.
4. **`decode_pooled(...) -> Result<DecodedBuf, Error>`:** On any error, the speculative slab is **unmapped immediately (`drop(slab)`)** — never returned to the caller AND never returned to the pool — and exact `Err(Error)` is returned.

---

## 3. Owner Decision Points (`needs_louis`)

1. **Tier 1 only (`ParallelDecoder` + `OutputBuf` + `DecodeSliceError`) vs Tier 1 + Tier 2 (`+ DecodedBuf` / `MADV_FREE` `SlabPool`):**
   - **Evidence:** Both achieve the same `-21%` to `-30%` repeat speedup on Wikidata (`-12%` to `-21%` on `text_x4`) and `-14%` to `-29%` lower peak RSS.
   - **Trade-off:** `OutputBuf` requires 0 new Linux-specific `madvise` FFI and has `0.0 ms` drop cost; `DecodedBuf` + `MADV_FREE` gives callers an owned `Deref<Target = [u8]>` return value with automatic OS memory-pressure reclaim (`200 MB LazyFree`, `0` output re-faults across 10 repeats) at the cost of ~160 lines of B5-audited Linux `mmap`/`madvise` FFI (with safe fallback on non-Linux).
   - **Recommendation:** Ship Tier 1 (`ParallelDecoder` + `OutputBuf` + `DecodeSliceError`) first, and add `DecodedBuf` / `decode_pooled` if callers want zero-ceremony owned-return reuse with automatic OS reclaim.
2. **Default Page Size (`4 KiB` vs `MADV_HUGEPAGE`):**
   - **Evidence:** Unconditional `MADV_HUGEPAGE` failed frozen rule K3 (`+78%` to `+91%` Call-0 latency spikes up to `1,286 ms` from synchronous kernel compaction under `thp/defrag=[madvise]`) while gaining only `3–6%` on repeats over 4 KiB warm pages.
   - **Recommendation:** **Default strictly to 4 KiB demand-zeroed pages**; keep `MADV_HUGEPAGE` opt-in only (if exposed at all), pending bare-metal i9 confirmation.
3. **B5-Audited `ScopedPool` vs Zero-`unsafe` Backend (from PR #3634):**
   - B5 `ScopedPool` (~90 lines isolated `unsafe`) saves `+4.4%` repeat wall and `-19.7 MB` RSS vs `#![forbid(unsafe_code)]` `SafeParallelDecoder` behind the identical public API.

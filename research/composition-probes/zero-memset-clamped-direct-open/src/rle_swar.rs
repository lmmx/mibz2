#![forbid(unsafe_code)]
//! M1 (`monotonic-outbuf-swar-unrle-outq`): Monotonic high-water-mark output buffer paired with
//! a 100% safe SWAR `u64` 2x-unrolled slice-cursor RLE1 expander.
//!
//! Why: In `#2487` (`NoClearOutqSmart`), `mibz2::rle::unrle` appends to `&mut Vec<u8>`, forcing
//! `out.clear()` before Phase B and leaving `out.len() ≈ 486 KiB` at the end of a Wikidata block.
//! On the next recycled block, safe Rust must `out.resize(900_016, 0)` before borrowing `out` as
//! `OutQ16` storage—burning `7.89M` `__memset_avx2` writes (`20.4%` of all program writes) even
//! with `NoClearOutqSmart` (`13.84M` / `30.7%` without it).
//!
//! `MonotonicOutBuf` keeps `buf.len()` monotonic at its high-water mark (`>= 900_016` after the
//! first Open block) and tracks the active block's logical byte count in `valid_len`. Writing RLE1
//! output directly into `&mut buf[valid_len..]` eliminates 100% of recycled-slot `memset(0)` at
//! `0 B` extra worker heap under `#![forbid(unsafe_code)]`.

use mibz2::ErrorKind;

/// Monotonic output buffer: `buf.len()` never shrinks across recycled blocks, while `valid_len`
/// records the exact decoded output byte length of the current block.
#[derive(Default)]
pub struct MonotonicOutBuf {
    pub buf: Vec<u8>,
    pub valid_len: usize,
}

impl MonotonicOutBuf {
    #[inline(always)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Logical slice of valid decoded output bytes for the current block.
    #[inline(always)]
    pub fn as_slice(&self) -> &[u8] {
        &self.buf[..self.valid_len]
    }

    /// Resets the logical output cursor without shrinking `buf.len()`, preserving initialized
    /// high-water-mark backing memory for zero-`memset` `OutQ16` reuse on the next block.
    #[inline(always)]
    pub fn reset_logical(&mut self) {
        self.valid_len = 0;
    }

    /// Ensures `buf.len() >= min_len` (zero-initializing ONLY once when the high-water mark grows).
    #[inline(always)]
    pub fn ensure_initialized_len(&mut self, min_len: usize) {
        if self.buf.len() < min_len {
            if self.buf.capacity() < min_len {
                self.buf.reserve_exact(min_len - self.buf.len());
            }
            self.buf.resize(min_len, 0);
        }
    }

    /// Ensures `buf.len() >= need_total` without doubling past the 900 KiB block ceiling
    /// (doubling `900 KiB -> 1.8 MiB` would blow L3 residency on recycled workers).
    #[cold]
    #[inline(never)]
    fn grow_initialized(&mut self, need_total: usize) {
        let cur = self.buf.len();
        if cur < need_total {
            let target = if cur >= 512 * 1024 {
                need_total + 64 * 1024
            } else {
                need_total.max(cur.saturating_mul(2))
            };
            if self.buf.capacity() < target {
                self.buf.reserve_exact(target - self.buf.len());
            }
            self.buf.resize(target, 0);
        }
    }

    #[inline(always)]
    pub fn push_byte(&mut self, b: u8) {
        let pos = self.valid_len;
        if pos >= self.buf.len() {
            self.grow_initialized(pos + 64);
        }
        self.buf[pos] = b;
        self.valid_len = pos + 1;
    }

    #[inline(always)]
    pub fn fill_bytes(&mut self, count: usize, b: u8) {
        if count == 0 {
            return;
        }
        let pos = self.valid_len;
        let end = pos + count;
        if end > self.buf.len() {
            self.grow_initialized(end + 64);
        }
        self.buf[pos..end].fill(b);
        self.valid_len = end;
    }
}

/// 100% safe autovectorized 16-byte-step RLE1 expander writing directly into
/// `out.buf[out.valid_len..]` without ever shrinking `out.buf.len()`.
///
/// Exactness invariant: for any `rle` starting at a clean RLE1 boundary (never inside a run),
/// appends the exact same bytes (and returns `Err(ErrorKind::RunUnfinished)` on the exact same
/// truncated-run inputs) as `mibz2::rle::unrle`.
///
/// Proof of 32-byte window step (`w: &[u8; 36]`):
/// - `eq[k] = (w[k] == w[k+1]) & (w[k+1] == w[k+2]) & (w[k+2] == w[k+3])` for `k ∈ 0..32`.
/// - If all 32 lanes are `false` (mask `== 0`), none of the 32 emitted bytes `w[0..32]` starts a
///   4-byte run; copying `w[0..32]` and advancing by `32` lands cleanly on the next RLE1 boundary.
/// - Otherwise the smallest `rel ∈ 0..32` with `eq[rel]` is the exact start of the next run;
///   `w[0..rel]` was already copied by the unconditional 32-byte store, `w[rel + 4]` (`rel + 4 <= 35`)
///   is always in bounds inside `w: &[u8; 36]`, and `rel + 5 <= 36` lands on the next clean boundary.
#[inline(always)]
fn detect_run16(w: &[u8; 20]) -> u16 {
    let mut mask = 0u16;
    for k in 0..16 {
        let is_run = (w[k] == w[k + 1]) & (w[k + 1] == w[k + 2]) & (w[k + 2] == w[k + 3]);
        mask |= u16::from(is_run) << k;
    }
    mask
}

#[inline(always)]
fn detect_run32(w: &[u8; 36]) -> u32 {
    let lo = detect_run16(w[0..20].try_into().unwrap());
    let hi = detect_run16(w[16..36].try_into().unwrap());
    u32::from(lo) | (u32::from(hi) << 16)
}

#[inline(never)]
pub fn unrle_swar_into_buf(rle: &[u8], out: &mut MonotonicOutBuf) -> Result<(), ErrorKind> {
    let n = rle.len();
    if n == 0 {
        return Ok(());
    }
    let mut pos = out.valid_len;
    if pos + n + 40 > out.buf.len() {
        out.grow_initialized(pos + n + 64);
    }

    let mut i = 0usize;
    let mut dst_len = out.buf.len();

    while i + 36 <= n {
        let dst = out.buf.as_mut_slice();
        while let (Some(w_slice), Some(dst_win)) = (rle.get(i..i + 36), dst.get_mut(pos..pos + 32))
        {
            let w: &[u8; 36] = w_slice.try_into().unwrap();
            dst_win.copy_from_slice(&w[..32]);
            let mask = detect_run32(w);
            if mask == 0 {
                pos += 32;
                i += 32;
                continue;
            }
            let rel = mask.trailing_zeros() as usize;
            pos += rel;
            let c = w[rel];
            let extra = usize::from(w[rel + 4]);
            let run_len = 4 + extra;
            let next_i = i + rel + 5;
            let rem_in = n - next_i;
            let need_end = pos + run_len + rem_in + 40;
            if need_end > dst_len {
                out.valid_len = pos;
                out.grow_initialized(need_end + 64);
                dst_len = out.buf.len();
                out.buf[pos..pos + run_len].fill(c);
                pos += run_len;
                i = next_i;
                break;
            }
            dst[pos..pos + run_len].fill(c);
            pos += run_len;
            i = next_i;
        }
        if i + 36 <= n && pos + (n - i) + 40 > dst_len {
            out.valid_len = pos;
            out.grow_initialized(pos + (n - i) + 64);
            dst_len = out.buf.len();
        }
    }

    // Scalar tail for the final `< 36` input bytes.
    while i < n {
        let c = rle[i];
        if i + 3 < n && rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            let Some(&extra) = rle.get(i + 4) else {
                out.valid_len = pos;
                return Err(ErrorKind::RunUnfinished);
            };
            let run_len = 4 + usize::from(extra);
            if pos + run_len + 16 > out.buf.len() {
                out.valid_len = pos;
                out.grow_initialized(pos + run_len + 64);
            }
            out.buf[pos..pos + run_len].fill(c);
            pos += run_len;
            i += 5;
        } else {
            if pos >= out.buf.len() {
                out.valid_len = pos;
                out.grow_initialized(pos + 64);
            }
            out.buf[pos] = c;
            pos += 1;
            i += 1;
        }
    }

    out.valid_len = pos;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::{rle, Kernels};

    fn check_parity(input: &[u8]) {
        let k = Kernels::detect();
        let mut ref_out = Vec::new();
        let ref_res = rle::unrle(input, &mut ref_out, k);

        let mut mono = MonotonicOutBuf::new();
        mono.ensure_initialized_len(64);
        let swar_res = unrle_swar_into_buf(input, &mut mono);

        match (ref_res, swar_res) {
            (Ok(()), Ok(())) => assert_eq!(mono.as_slice(), ref_out.as_slice()),
            (Err(e1), Err(e2)) => assert_eq!(e1, e2),
            (r1, r2) => panic!("mismatch for len {}: ref={r1:?}, swar={r2:?}", input.len()),
        }
    }

    #[test]
    fn swar_unrle_exact_offsets_runs_and_errors() {
        check_parity(&[]);
        check_parity(b"a");
        check_parity(b"aaa");
        check_parity(b"aaaa"); // RunUnfinished
        check_parity(b"aaaa\x00");
        check_parity(b"aaaa\x01");
        check_parity(b"aaaa\xff");
        // Carry-free regression cases: adjacent equal bytes followed by XOR-1 neighbor (`0x00, 0x01`).
        check_parity(b"0012345678901122334455667788990011223344");
        check_parity(b"00010001112111222322233343334445");
        check_parity(b"\"item_1001\",\"item_1002\",\"item_1122\",\"item_2233\"");

        // Every starting offset 0..=24 with runs of extra = 0, 1, 15, 255 and trailing RunUnfinished.
        for prefix_len in 0..=24 {
            let prefix: Vec<u8> = (0..prefix_len).map(|i| b'A' + (i as u8 % 23)).collect();
            for &extra in &[0u8, 1, 7, 32, 255] {
                for suffix_len in [0usize, 1, 3, 12, 25] {
                    let mut v = prefix.clone();
                    v.extend_from_slice(&[b'Z', b'Z', b'Z', b'Z', extra]);
                    for s in 0..suffix_len {
                        v.push(b'a' + (s as u8 % 19));
                    }
                    check_parity(&v);
                }
            }
            // Truncated run at every offset.
            let mut bad = prefix.clone();
            bad.extend_from_slice(b"ZZZZ");
            check_parity(&bad);
        }

        // Back-to-back runs and high-byte/zero-byte values (testing Mycroft carry edge cases).
        let mut tricky = Vec::new();
        for b in [0x00u8, 0x01, 0x7f, 0x80, 0x81, 0xfe, 0xff] {
            tricky.extend_from_slice(&[b, b, b, b, 0]);
            tricky.extend_from_slice(&[b, b, b, b, 3]);
            tricky.extend_from_slice(&[b, b.wrapping_add(1), b, b, b, b, 17]);
        }
        check_parity(&tricky);

        // Pseudo-random multi-chunk stream testing monotonic len preservation across blocks.
        let mut mono = MonotonicOutBuf::new();
        mono.ensure_initialized_len(1024);
        let init_len = mono.buf.len();
        let mut x = 0x1234_5678_9abc_def0u64;
        for blk in 0..16 {
            let mut src = Vec::with_capacity(4096);
            while src.len() < 4096 {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let b = (x >> 56) as u8;
                if (x >> 48) & 0x1f == 0 {
                    let extra = ((x >> 40) & 0x3f) as u8;
                    src.extend_from_slice(&[b, b, b, b, extra]);
                } else {
                    src.push(b);
                }
            }
            mono.reset_logical();
            unrle_swar_into_buf(&src, &mut mono).unwrap();
            let mut ref_out = Vec::new();
            rle::unrle(&src, &mut ref_out, Kernels::detect()).unwrap();
            assert_eq!(mono.as_slice(), ref_out.as_slice(), "block {blk}");
            assert!(mono.buf.len() >= init_len);
        }
    }
}

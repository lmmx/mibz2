#![forbid(unsafe_code)]
//! Exact arbitrary-bit-offset 48-bit bzip2 magic finders (`BLOCK_MAGIC` and `END_MAGIC`).
//!
//! ## Completeness and disjointness proof (stride-4 aligned `u16` probe)
//!
//! A 48-bit magic `M` starting at MSB-first bit offset `bit = 8*p + b` (`0 <= b <= 7`,
//! `bit + 48 <= 8 * data.len()`) occupies bits `[bit, bit + 48)`.
//! Let `k = 1 + (bit / 32)`, `q = 4 * k`, and `d = 32 - (bit % 32) in 1..=32`. Then:
//! - `8 * q - d = bit`;
//! - `8 * q = bit + d >= bit + 1 > bit`;
//! - `8 * q + 16 = bit + d + 16 <= bit + 48 <= 8 * data.len()`, so `q + 2 <= data.len()`.
//!
//! Thus the two aligned bytes `data[q..q + 2]` lie strictly inside `M` at bit offset `d`
//! from `M`'s MSB: `u_be = ((M >> (32 - d)) & 0xFFFF) as u16`.
//! Conversely, each `q = 4 * k` (`k >= 1`) owns the exact disjoint 32-bit start-offset
//! interval `[8 * q - 32, 8 * q - 1]`. Every valid magic start offset in `[0, 8*len - 48]`
//! therefore belongs to exactly one probe `q = 4 * k <= ((len - 2) / 4) * 4`, giving 100%
//! recall, zero duplicates across stripes, and zero tail special cases.

use mibz2::block::{BLOCK_MAGIC, END_MAGIC};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MagicKind {
    Block,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MagicHit {
    pub bit: u64,
    pub kind: MagicKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinderVariant {
    /// F0: exact bit-by-bit reference finder (ground truth).
    RefBitscan,
    /// F1: stride-4 aligned native-endian u16 with 8 KiB L1d bitset.
    Stride4U16,
    /// F2: stride-4 u64-batched (4x unrolled = 32 B/iter, 1 branch/32 B) with 8 KiB L1d bitset.
    Stride4U64,
    /// F3: stride-4 u64-batched with 1 KiB folded prefilter before 8 KiB / 48-bit confirmation.
    Stride4Compact1K,
    /// F4: `chunks_exact(32)` + `#[cold] #[inline(never)]` block confirmation over 8 KiB bitset (0 spills, 0 bounds checks).
    Chunks32Nospill8K,
    /// F5: `chunks_exact(32)` + `#[cold] #[inline(never)]` block confirmation over 1 KiB folded bitset (0 spills, 0 bounds checks).
    Chunks32Nospill1K,
}

impl FinderVariant {
    pub const ALL: [FinderVariant; 6] = [
        FinderVariant::RefBitscan,
        FinderVariant::Stride4U16,
        FinderVariant::Stride4U64,
        FinderVariant::Stride4Compact1K,
        FinderVariant::Chunks32Nospill8K,
        FinderVariant::Chunks32Nospill1K,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FinderVariant::RefBitscan => "F0_ref_bitscan",
            FinderVariant::Stride4U16 => "F1_stride4_u16_8k",
            FinderVariant::Stride4U64 => "F2_stride4_u64_8k",
            FinderVariant::Stride4Compact1K => "F3_stride4_u64_1k",
            FinderVariant::Chunks32Nospill8K => "F4_chunks32_8k",
            FinderVariant::Chunks32Nospill1K => "F5_chunks32_1k",
        }
    }
}

#[derive(Clone, Copy)]
struct TableEntry {
    u_ne: u16,
    d: u8,
    kind: MagicKind,
}

const fn be_u16_to_ne(u_be: u16) -> u16 {
    u16::from_ne_bytes(u_be.to_be_bytes())
}

#[inline(always)]
const fn fold13(u_ne: u16) -> usize {
    ((u_ne.wrapping_mul(0x9E37) >> 3) & 0x1FFF) as usize
}

const fn build_entries() -> [TableEntry; 64] {
    let mut entries = [TableEntry {
        u_ne: 0,
        d: 0,
        kind: MagicKind::Block,
    }; 64];
    let mut idx = 0;
    let mut d = 1u8;
    while d <= 32 {
        let u_blk = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        entries[idx] = TableEntry {
            u_ne: be_u16_to_ne(u_blk),
            d,
            kind: MagicKind::Block,
        };
        idx += 1;
        let u_end = ((END_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        entries[idx] = TableEntry {
            u_ne: be_u16_to_ne(u_end),
            d,
            kind: MagicKind::End,
        };
        idx += 1;
        d += 1;
    }
    // Sort by u_ne ascending, then d descending (so emitted bits 8*q - d are strictly increasing).
    let mut i = 1;
    while i < 64 {
        let key = entries[i];
        let mut j = i;
        while j > 0 {
            let prev = entries[j - 1];
            let greater = (prev.u_ne > key.u_ne) || (prev.u_ne == key.u_ne && prev.d < key.d);
            if !greater {
                break;
            }
            entries[j] = prev;
            j -= 1;
        }
        entries[j] = key;
        i += 1;
    }
    entries
}

const fn build_bitset_8k(entries: &[TableEntry; 64]) -> [u64; 1024] {
    let mut bits = [0u64; 1024];
    let mut i = 0;
    while i < 64 {
        let u = entries[i].u_ne as usize;
        bits[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    bits
}

const fn build_bitset_1k(entries: &[TableEntry; 64]) -> [u64; 128] {
    let mut bits = [0u64; 128];
    let mut i = 0;
    while i < 64 {
        let h = fold13(entries[i].u_ne);
        bits[h >> 6] |= 1u64 << (h & 63);
        i += 1;
    }
    bits
}

const ENTRIES: [TableEntry; 64] = build_entries();
const BITSET_8K_NE: [u64; 1024] = build_bitset_8k(&ENTRIES);
const BITSET_1K_NE: [u64; 128] = build_bitset_1k(&ENTRIES);

/// Read the 48 MSB-first bits starting at `bit` in `data`, or `None` if `bit + 48 > 8*len`.
#[inline(always)]
pub fn read_48_at(data: &[u8], bit: u64) -> Option<u64> {
    let total_bits = (data.len() as u64).checked_mul(8)?;
    if bit.checked_add(48)? > total_bits {
        return None;
    }
    let p = (bit / 8) as usize;
    let b = (bit % 8) as u32;
    let v = if let Some(chunk) = data.get(p..p + 8) {
        u64::from_be_bytes(chunk.try_into().unwrap())
    } else {
        let mut buf = [0u8; 8];
        let rem = data.len() - p;
        buf[..rem].copy_from_slice(&data[p..]);
        u64::from_be_bytes(buf)
    };
    Some((v << b) >> 16)
}

#[inline(always)]
fn bitset8k_test(u_ne: u16) -> u64 {
    let idx = u_ne as usize;
    (BITSET_8K_NE[idx >> 6] >> (idx & 63)) & 1
}

#[inline(always)]
fn bitset1k_test(u_ne: u16) -> u64 {
    let h = fold13(u_ne);
    (BITSET_1K_NE[h >> 6] >> (h & 63)) & 1
}

/// Maximum valid stride-4 probe offset `q = 4*k` (`q + 2 <= data.len()`), or 0 if `len < 6`.
#[inline]
pub fn max_probe_byte(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

/// Confirm a bitset hit at probe position `q` (aligned multiple of 4, `q >= 4`, `q + 2 <= len`).
#[cold]
#[inline(never)]
fn confirm_probe(data: &[u8], q: usize, u_ne: u16, out: &mut Vec<MagicHit>) {
    // Binary search for the first entry with `entry.u_ne == u_ne`.
    let mut lo = 0usize;
    let mut hi = ENTRIES.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if ENTRIES[mid].u_ne < u_ne {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    let mut i = lo;
    while i < ENTRIES.len() && ENTRIES[i].u_ne == u_ne {
        let e = ENTRIES[i];
        let bit = (q as u64) * 8 - (e.d as u64);
        if let Some(m) = read_48_at(data, bit) {
            let want = match e.kind {
                MagicKind::Block => BLOCK_MAGIC,
                MagicKind::End => END_MAGIC,
            };
            if m == want {
                out.push(MagicHit { bit, kind: e.kind });
            }
        }
        i += 1;
    }
}

/// F0: exact bit-by-bit reference finder over bit start positions in `[bit_start, bit_end)`.
pub fn find_ref_bitscan(data: &[u8], bit_start: u64, bit_end: u64, out: &mut Vec<MagicHit>) {
    let total_bits = (data.len() as u64) * 8;
    if total_bits < 48 {
        return;
    }
    let limit = bit_end.min(total_bits - 47);
    let mut bit = bit_start;
    while bit < limit {
        if let Some(m) = read_48_at(data, bit) {
            if m == BLOCK_MAGIC {
                out.push(MagicHit {
                    bit,
                    kind: MagicKind::Block,
                });
            } else if m == END_MAGIC {
                out.push(MagicHit {
                    bit,
                    kind: MagicKind::End,
                });
            }
        }
        bit += 1;
    }
}

/// F1: stride-4 native-endian `u16` probe over `q in (start_byte..=end_byte)` step 4.
///
/// Requires `start_byte` and `end_byte` to be multiples of 4 with `end_byte <= max_probe_byte(data.len())`.
/// Finds every magic whose start bit lies in `[8 * start_byte, 8 * end_byte)`.
pub fn find_stride4_u16_range(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<MagicHit>,
) {
    debug_assert_eq!(start_byte % 4, 0);
    debug_assert_eq!(end_byte % 4, 0);
    let end = end_byte.min(max_probe_byte(data.len()));
    let mut q = start_byte + 4;
    while q <= end {
        let u = u16::from_ne_bytes([data[q], data[q + 1]]);
        if bitset8k_test(u) != 0 {
            confirm_probe(data, q, u, out);
        }
        q += 4;
    }
}

/// F2: stride-4 `u64`-batched (4x unrolled = 32 bytes/iter, 1 branch/32 B) over 8 KiB bitset.
pub fn find_stride4_u64_range(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<MagicHit>,
) {
    debug_assert_eq!(start_byte % 4, 0);
    debug_assert_eq!(end_byte % 4, 0);
    let end = end_byte.min(max_probe_byte(data.len()));
    let mut q = start_byte + 4;
    // Fast 32-byte loop: reads data[q..q+32], checking q, q+4, q+8, q+12, q+16, q+20, q+24, q+28.
    let fast_end = end.saturating_sub(28).min(data.len().saturating_sub(32));
    while q <= fast_end {
        let blk = &data[q..q + 32];
        let w0 = u64::from_ne_bytes(blk[0..8].try_into().unwrap());
        let w1 = u64::from_ne_bytes(blk[8..16].try_into().unwrap());
        let w2 = u64::from_ne_bytes(blk[16..24].try_into().unwrap());
        let w3 = u64::from_ne_bytes(blk[24..32].try_into().unwrap());

        let u0 = w0 as u16;
        let u1 = (w0 >> 32) as u16;
        let u2 = w1 as u16;
        let u3 = (w1 >> 32) as u16;
        let u4 = w2 as u16;
        let u5 = (w2 >> 32) as u16;
        let u6 = w3 as u16;
        let u7 = (w3 >> 32) as u16;

        let any = bitset8k_test(u0)
            | bitset8k_test(u1)
            | bitset8k_test(u2)
            | bitset8k_test(u3)
            | bitset8k_test(u4)
            | bitset8k_test(u5)
            | bitset8k_test(u6)
            | bitset8k_test(u7);
        if any != 0 {
            let us = [u0, u1, u2, u3, u4, u5, u6, u7];
            for (i, &u) in us.iter().enumerate() {
                if bitset8k_test(u) != 0 {
                    confirm_probe(data, q + i * 4, u, out);
                }
            }
        }
        q += 32;
    }
    while q <= end {
        let u = u16::from_ne_bytes([data[q], data[q + 1]]);
        if bitset8k_test(u) != 0 {
            confirm_probe(data, q, u, out);
        }
        q += 4;
    }
}

/// F3: stride-4 `u64`-batched with 1 KiB folded bitset prefilter (16 L1d cache lines).
pub fn find_stride4_compact1k_range(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<MagicHit>,
) {
    debug_assert_eq!(start_byte % 4, 0);
    debug_assert_eq!(end_byte % 4, 0);
    let end = end_byte.min(max_probe_byte(data.len()));
    let mut q = start_byte + 4;
    let fast_end = end.saturating_sub(28).min(data.len().saturating_sub(32));
    while q <= fast_end {
        let blk = &data[q..q + 32];
        let w0 = u64::from_ne_bytes(blk[0..8].try_into().unwrap());
        let w1 = u64::from_ne_bytes(blk[8..16].try_into().unwrap());
        let w2 = u64::from_ne_bytes(blk[16..24].try_into().unwrap());
        let w3 = u64::from_ne_bytes(blk[24..32].try_into().unwrap());

        let u0 = w0 as u16;
        let u1 = (w0 >> 32) as u16;
        let u2 = w1 as u16;
        let u3 = (w1 >> 32) as u16;
        let u4 = w2 as u16;
        let u5 = (w2 >> 32) as u16;
        let u6 = w3 as u16;
        let u7 = (w3 >> 32) as u16;

        let any = bitset1k_test(u0)
            | bitset1k_test(u1)
            | bitset1k_test(u2)
            | bitset1k_test(u3)
            | bitset1k_test(u4)
            | bitset1k_test(u5)
            | bitset1k_test(u6)
            | bitset1k_test(u7);
        if any != 0 {
            let us = [u0, u1, u2, u3, u4, u5, u6, u7];
            for (i, &u) in us.iter().enumerate() {
                if bitset8k_test(u) != 0 {
                    confirm_probe(data, q + i * 4, u, out);
                }
            }
        }
        q += 32;
    }
    while q <= end {
        let u = u16::from_ne_bytes([data[q], data[q + 1]]);
        if bitset8k_test(u) != 0 {
            confirm_probe(data, q, u, out);
        }
        q += 4;
    }
}

/// Outlined cold path for F4/F5 so zero probe values stay live across the hot branch.
#[cold]
#[inline(never)]
fn confirm_block32(data: &[u8], q: usize, out: &mut Vec<MagicHit>) {
    for i in 0..8 {
        let pos = q + i * 4;
        let u = u16::from_ne_bytes([data[pos], data[pos + 1]]);
        if bitset8k_test(u) != 0 {
            confirm_probe(data, pos, u, out);
        }
    }
}

/// F4: `chunks_exact(32)` + outlined `confirm_block32` over 8 KiB bitset (0 spills, 0 bounds checks).
#[inline(never)]
pub fn find_chunks32_8k_range(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<MagicHit>,
) {
    debug_assert_eq!(start_byte % 4, 0);
    debug_assert_eq!(end_byte % 4, 0);
    let end = end_byte.min(max_probe_byte(data.len()));
    let q0 = start_byte + 4;
    if q0 > end {
        return;
    }
    let limit = (end + 4).min(data.len());
    let mut q = q0;
    for blk in data[q0..limit].as_chunks::<32>().0 {
        let w0 = u64::from_ne_bytes(blk[0..8].try_into().unwrap());
        let w1 = u64::from_ne_bytes(blk[8..16].try_into().unwrap());
        let w2 = u64::from_ne_bytes(blk[16..24].try_into().unwrap());
        let w3 = u64::from_ne_bytes(blk[24..32].try_into().unwrap());
        let any = bitset8k_test(w0 as u16)
            | bitset8k_test((w0 >> 32) as u16)
            | bitset8k_test(w1 as u16)
            | bitset8k_test((w1 >> 32) as u16)
            | bitset8k_test(w2 as u16)
            | bitset8k_test((w2 >> 32) as u16)
            | bitset8k_test(w3 as u16)
            | bitset8k_test((w3 >> 32) as u16);
        if any != 0 {
            confirm_block32(data, q, out);
        }
        q += 32;
    }
    while q <= end {
        let u = u16::from_ne_bytes([data[q], data[q + 1]]);
        if bitset8k_test(u) != 0 {
            confirm_probe(data, q, u, out);
        }
        q += 4;
    }
}

/// F5: `chunks_exact(32)` + outlined `confirm_block32` over 1 KiB folded bitset (0 spills, 0 bounds checks).
#[inline(never)]
pub fn find_chunks32_1k_range(
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<MagicHit>,
) {
    debug_assert_eq!(start_byte % 4, 0);
    debug_assert_eq!(end_byte % 4, 0);
    let end = end_byte.min(max_probe_byte(data.len()));
    let q0 = start_byte + 4;
    if q0 > end {
        return;
    }
    let limit = (end + 4).min(data.len());
    let mut q = q0;
    for blk in data[q0..limit].as_chunks::<32>().0 {
        let w0 = u64::from_ne_bytes(blk[0..8].try_into().unwrap());
        let w1 = u64::from_ne_bytes(blk[8..16].try_into().unwrap());
        let w2 = u64::from_ne_bytes(blk[16..24].try_into().unwrap());
        let w3 = u64::from_ne_bytes(blk[24..32].try_into().unwrap());
        let any = bitset1k_test(w0 as u16)
            | bitset1k_test((w0 >> 32) as u16)
            | bitset1k_test(w1 as u16)
            | bitset1k_test((w1 >> 32) as u16)
            | bitset1k_test(w2 as u16)
            | bitset1k_test((w2 >> 32) as u16)
            | bitset1k_test(w3 as u16)
            | bitset1k_test((w3 >> 32) as u16);
        if any != 0 {
            confirm_block32(data, q, out);
        }
        q += 32;
    }
    while q <= end {
        let u = u16::from_ne_bytes([data[q], data[q + 1]]);
        if bitset8k_test(u) != 0 {
            confirm_probe(data, q, u, out);
        }
        q += 4;
    }
}

/// Dispatch any finder variant over the disjoint byte stripe `[start_byte, end_byte)`.
pub fn find_range(
    variant: FinderVariant,
    data: &[u8],
    start_byte: usize,
    end_byte: usize,
    out: &mut Vec<MagicHit>,
) {
    match variant {
        FinderVariant::RefBitscan => {
            let b0 = (start_byte as u64) * 8;
            let b1 = (end_byte as u64) * 8;
            find_ref_bitscan(data, b0, b1, out);
        }
        FinderVariant::Stride4U16 => find_stride4_u16_range(data, start_byte, end_byte, out),
        FinderVariant::Stride4U64 => find_stride4_u64_range(data, start_byte, end_byte, out),
        FinderVariant::Stride4Compact1K => {
            find_stride4_compact1k_range(data, start_byte, end_byte, out)
        }
        FinderVariant::Chunks32Nospill8K => find_chunks32_8k_range(data, start_byte, end_byte, out),
        FinderVariant::Chunks32Nospill1K => find_chunks32_1k_range(data, start_byte, end_byte, out),
    }
}

/// Find all 48-bit bzip2 magics in `data` using `variant`.
pub fn find_all(variant: FinderVariant, data: &[u8]) -> Vec<MagicHit> {
    let mut out = Vec::new();
    let end_byte = max_probe_byte(data.len());
    match variant {
        FinderVariant::RefBitscan => {
            find_ref_bitscan(data, 0, (data.len() as u64) * 8, &mut out);
        }
        _ => find_range(variant, data, 0, end_byte, &mut out),
    }
    out
}

/// Count raw prefilter trigger hits (before 48-bit confirmation) for diagnostic FP-rate reporting.
pub fn count_prefilter_hits(variant: FinderVariant, data: &[u8]) -> (usize, usize) {
    let end = max_probe_byte(data.len());
    let mut probes = 0usize;
    let mut hits = 0usize;
    let mut q = 4usize;
    while q <= end {
        let u = u16::from_ne_bytes([data[q], data[q + 1]]);
        probes += 1;
        let hit = match variant {
            FinderVariant::RefBitscan => 0,
            FinderVariant::Stride4U16
            | FinderVariant::Stride4U64
            | FinderVariant::Chunks32Nospill8K => bitset8k_test(u),
            FinderVariant::Stride4Compact1K | FinderVariant::Chunks32Nospill1K => bitset1k_test(u),
        };
        if hit != 0 {
            hits += 1;
        }
        q += 4;
    }
    (probes, hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_magic_bits(buf: &mut [u8], bit: usize, magic: u64) {
        for i in 0..48 {
            let mbit = ((magic >> (47 - i)) & 1) as u8;
            let pos = bit + i;
            let byte = pos / 8;
            let shift = 7 - (pos % 8);
            buf[byte] = (buf[byte] & !(1 << shift)) | (mbit << shift);
        }
    }

    #[test]
    fn exhaustive_completeness_all_shifts_alignments_fills_lengths() {
        let magics = [(BLOCK_MAGIC, MagicKind::Block), (END_MAGIC, MagicKind::End)];
        let fills = [0x00u8, 0xFFu8, 0xAAu8, 0x55u8];
        for len in 0..=64 {
            for &fill in &fills {
                let base = vec![fill; len];
                let ref_empty = find_all(FinderVariant::RefBitscan, &base);
                for v in &FinderVariant::ALL[1..] {
                    assert_eq!(find_all(*v, &base), ref_empty, "fill={fill:#x} len={len}");
                }
                if len * 8 < 48 {
                    continue;
                }
                let max_bit = len * 8 - 48;
                // Exhaustively test every bit position in [0, min(max_bit, 64)] and near the tail.
                let mut test_bits: Vec<usize> = (0..=max_bit.min(64)).collect();
                for tail in max_bit.saturating_sub(32)..=max_bit {
                    if !test_bits.contains(&tail) {
                        test_bits.push(tail);
                    }
                }
                for &(magic, kind) in &magics {
                    for &bit in &test_bits {
                        let mut buf = vec![fill; len];
                        write_magic_bits(&mut buf, bit, magic);
                        let expected = find_all(FinderVariant::RefBitscan, &buf);
                        assert!(
                            expected.contains(&MagicHit {
                                bit: bit as u64,
                                kind
                            }),
                            "reference missed magic at bit={bit} len={len}"
                        );
                        for v in &FinderVariant::ALL[1..] {
                            let got = find_all(*v, &buf);
                            assert_eq!(
                                got,
                                expected,
                                "{} mismatch at bit={bit} len={len} fill={fill:#x}",
                                v.name()
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn disjoint_stripe_partition_matches_full_scan_every_cut() {
        // Place multiple magics at arbitrary bit offsets, then test every multiple-of-4 split point.
        let mut buf = vec![0x3Cu8; 128];
        write_magic_bits(&mut buf, 0, BLOCK_MAGIC);
        write_magic_bits(&mut buf, 48, END_MAGIC);
        write_magic_bits(&mut buf, 103, BLOCK_MAGIC);
        write_magic_bits(&mut buf, 255, END_MAGIC);
        write_magic_bits(&mut buf, 256, BLOCK_MAGIC);
        write_magic_bits(&mut buf, 511, BLOCK_MAGIC);
        write_magic_bits(&mut buf, 976, END_MAGIC);
        let full = find_all(FinderVariant::RefBitscan, &buf);
        let qmax = max_probe_byte(buf.len());
        for cut in (0..=qmax).step_by(4) {
            for &v in &FinderVariant::ALL[1..] {
                let mut combined = Vec::new();
                find_range(v, &buf, 0, cut, &mut combined);
                find_range(v, &buf, cut, qmax, &mut combined);
                assert_eq!(combined, full, "{} failed split at cut={cut}", v.name());
            }
        }
    }

    #[test]
    fn adjacent_and_overlapping_magics_exact() {
        let mut buf = vec![0u8; 40];
        // Back-to-back magics at bit 3 and bit 51.
        write_magic_bits(&mut buf, 3, BLOCK_MAGIC);
        write_magic_bits(&mut buf, 51, BLOCK_MAGIC);
        write_magic_bits(&mut buf, 99, END_MAGIC);
        let expected = find_all(FinderVariant::RefBitscan, &buf);
        assert_eq!(expected.len(), 3);
        for &v in &FinderVariant::ALL[1..] {
            assert_eq!(find_all(v, &buf), expected);
        }
    }
}

#![forbid(unsafe_code)]
//! Safe stride-4 aligned `u16` 8 KiB bitset finder (`F4`) for both 48-bit bzip2 magics
//! (`BLOCK_MAGIC` and `END_MAGIC`), supporting both full-stream scanning and bounded
//! bidirectional outward range probing for `JumpScout`.
//!
//! Completeness theorem (`research/parallel-bitstream-scan`):
//! Any 48-bit magic starting at bit `b` (`b + 48 <= 8 * data.len()`) occupies aligned
//! bytes `data[q..q + 2]` where `q = 4 * (1 + b / 32)` at bit offset `d = 32 - (b % 32)`
//! (`d in 1..=32`) from its first bit. Each `q = 4k` owns the disjoint 32-bit interval
//! `[8q - 32, 8q)`. Thus probing `q` with stride 4 over a range finds every magic whose
//! start bit lies in `[8 * q_lo - 32, 8 * q_hi)` exactly once with zero missed hits.

use mibz2::block::{BLOCK_MAGIC, END_MAGIC};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagicKind {
    Block,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MagicHit {
    pub bit: u64,
    pub kind: MagicKind,
}

const fn build_patterns() -> [u16; 64] {
    let mut p = [0u16; 64];
    let mut i = 0;
    let mut d = 1u8;
    while d <= 32 {
        let b = ((BLOCK_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i] = u16::from_ne_bytes(b.to_be_bytes());
        let e = ((END_MAGIC >> (32 - d as u32)) & 0xFFFF) as u16;
        p[i + 1] = u16::from_ne_bytes(e.to_be_bytes());
        i += 2;
        d += 1;
    }
    p
}

const PATTERNS: [u16; 64] = build_patterns();

const fn build_bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 64 {
        let u = PATTERNS[i] as usize;
        s[u >> 6] |= 1u64 << (u & 63);
        i += 1;
    }
    s
}

static BITSET: [u64; 1024] = build_bitset();

#[inline(always)]
fn hit_u16(u: u16) -> u64 {
    let u = u as usize;
    (BITSET[u >> 6] >> (u & 63)) & 1
}

/// Read the 48 MSB-first bits starting at `bit`, if wholly inside `data`.
#[inline(always)]
pub fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit >> 3) as usize;
    let mut buf = [0u8; 8];
    let n = (data.len() - p).min(8);
    buf[..n].copy_from_slice(&data[p..p + n]);
    Some((u64::from_be_bytes(buf) << (bit & 7)) >> 16)
}

#[inline(always)]
pub fn last_probe(len: usize) -> usize {
    if len < 6 {
        0
    } else {
        ((len - 2) / 4) * 4
    }
}

#[cold]
#[inline(never)]
fn confirm_probe(data: &[u8], q: usize, out: &mut Vec<MagicHit>) {
    if q < 4 || q + 2 > data.len() {
        return;
    }
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    // Largest `d` first so start bits come out strictly ascending.
    for d in (1..=32u8).rev() {
        let base = (d as usize - 1) * 2;
        let pb = PATTERNS[base];
        if pb == u {
            let bit = (q as u64) * 8 - d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(MagicHit {
                    bit,
                    kind: MagicKind::Block,
                });
            }
        }
        let pe = PATTERNS[base + 1];
        if pe == u {
            let bit = (q as u64) * 8 - d as u64;
            if read48(data, bit) == Some(END_MAGIC) {
                out.push(MagicHit {
                    bit,
                    kind: MagicKind::End,
                });
            }
        }
    }
}

#[cold]
#[inline(never)]
fn confirm_chunk32(data: &[u8], base_q: usize, out: &mut Vec<MagicHit>) {
    for i in 0..8 {
        let q = base_q + 4 * i;
        if hit_u16(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_probe(data, q, out);
        }
    }
}

/// Find every `BLOCK_MAGIC` and `END_MAGIC` whose stride-4 probe `q` lies in `[q_lo, q_hi]`
/// (both rounded to multiples of 4, `q >= 4`, `q <= last_probe(data.len())`), ascending.
/// Returns the exact number of compressed bytes covered by the scanned probe range.
pub fn find_magics_in_probe_range(
    data: &[u8],
    q_lo: usize,
    q_hi: usize,
    out: &mut Vec<MagicHit>,
) -> usize {
    let last = last_probe(data.len());
    if last < 4 {
        return 0;
    }
    let q_start = ((q_lo + 3) & !3).max(4);
    let q_end = (q_hi & !3).min(last);
    if q_start > q_end {
        return 0;
    }
    let bytes_scanned = (q_end - q_start) + 4;
    let mut q = q_start;
    let limit = (q_end + 4).min(data.len());
    let slice = &data[q..limit];
    for chunk in slice.chunks_exact(32) {
        let w0 = u64::from_ne_bytes(chunk[0..8].try_into().unwrap());
        let w1 = u64::from_ne_bytes(chunk[8..16].try_into().unwrap());
        let w2 = u64::from_ne_bytes(chunk[16..24].try_into().unwrap());
        let w3 = u64::from_ne_bytes(chunk[24..32].try_into().unwrap());
        let any = hit_u16(w0 as u16)
            | hit_u16((w0 >> 32) as u16)
            | hit_u16(w1 as u16)
            | hit_u16((w1 >> 32) as u16)
            | hit_u16(w2 as u16)
            | hit_u16((w2 >> 32) as u16)
            | hit_u16(w3 as u16)
            | hit_u16((w3 >> 32) as u16);
        if any != 0 {
            confirm_chunk32(data, q, out);
        }
        q += 32;
    }
    while q <= q_end {
        if hit_u16(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm_probe(data, q, out);
        }
        q += 4;
    }
    bytes_scanned
}

/// Find every `BLOCK_MAGIC` and `END_MAGIC` whose start bit lies in `[min_bit, max_bit]`
/// (inclusive). Returns `(bytes_scanned, cache_lines_touched)`.
pub fn find_magics_in_bit_range(
    data: &[u8],
    min_bit: u64,
    max_bit: u64,
    out: &mut Vec<MagicHit>,
) -> (usize, usize) {
    if min_bit > max_bit || data.len() < 6 {
        return (0, 0);
    }
    // Start bit `b` is owned by probe `q = 4 * (1 + b / 32)`.
    let q_lo = (4 * (1 + (min_bit / 32))) as usize;
    let q_hi = (4 * (1 + (max_bit / 32))) as usize;
    let before = out.len();
    let bytes = find_magics_in_probe_range(data, q_lo, q_hi, out);
    // Trim any hits owned by boundary probes outside `[min_bit, max_bit]`.
    if out.len() > before {
        let mut write = before;
        for read in before..out.len() {
            let h = out[read];
            if h.bit >= min_bit && h.bit <= max_bit {
                out[write] = h;
                write += 1;
            }
        }
        out.truncate(write);
    }
    let lines = if bytes == 0 {
        0
    } else {
        let lo_byte = q_lo.min(data.len().saturating_sub(1));
        let hi_byte = (q_hi + 2).min(data.len()).saturating_sub(1);
        (hi_byte / 64).saturating_sub(lo_byte / 64) + 1
    };
    (bytes, lines)
}

/// Full-stream `F4` scan of `data` (single-threaded control). Returns `(hits, bytes_scanned, cache_lines)`.
pub fn find_all_magics_f4(data: &[u8]) -> (Vec<MagicHit>, usize, usize) {
    let mut out = Vec::new();
    let last = last_probe(data.len());
    let bytes = find_magics_in_probe_range(data, 4, last, &mut out);
    let lines = data.len().div_ceil(64);
    (out, bytes, lines)
}

/// Exact bit-by-bit reference finder (for exhaustive unit tests only).
#[cfg(test)]
pub fn find_all_magics_reference(data: &[u8]) -> Vec<MagicHit> {
    let mut out = Vec::new();
    let total_bits = data.len() as u64 * 8;
    if total_bits < 48 {
        return out;
    }
    for bit in 0..=(total_bits - 48) {
        if let Some(v) = read48(data, bit) {
            if v == BLOCK_MAGIC {
                out.push(MagicHit {
                    bit,
                    kind: MagicKind::Block,
                });
            } else if v == END_MAGIC {
                out.push(MagicHit {
                    bit,
                    kind: MagicKind::End,
                });
            }
        }
    }
    out
}

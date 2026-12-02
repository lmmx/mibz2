#![forbid(unsafe_code)]
//! Safe 4-byte-stride bit-aligned `BLOCK_MAGIC` (`0x3141_5926_5359`) finder.
//!
//! For any 48-bit occurrence starting at bit offset `8 * q + s` (`s in 0..8`),
//! the 6-byte magic spans 6 or 7 bytes, so at least one 4-byte aligned position `p`
//! has `(data[p], data[p + 1])` equal to a shifted adjacent byte pair of `BLOCK_MAGIC`
//! at one of `4` byte phases × `8` bit shifts = 32 possible pairs. Two 256-byte bitmask
//! tables (`M0[b0] & M1[b1]`) filter >99.9% of positions in one 4-byte stride.

pub const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
pub const END_MAGIC: u64 = 0x1772_4538_5090;

struct MagicMasks {
    m0: [u32; 256],
    m1: [u32; 256],
    /// For each bit `k in 0..32`, `(byte_back, shift)` where magic starts at
    /// byte `p - byte_back`, bit shift `shift` (`0..8`).
    info: [(u8, u8); 32],
}

const fn build_masks() -> MagicMasks {
    let mut m0 = [0u32; 256];
    let mut m1 = [0u32; 256];
    let mut info = [(0u8, 0u8); 32];
    // For each shift `s in 0..8`, the 48-bit magic shifted right by `s` inside 56 bits
    // has 4 full inner byte positions starting at byte offset `back in 1..=4`?
    // Check: magic occupies bits `[s .. s + 48)` inside a 7-byte (56-bit) window `[0..7]`.
    // Bytes 1, 2, 3, 4, 5 are ALWAYS 100% determined by `BLOCK_MAGIC` (bits 8..48 lie inside
    // `[s..s+48)` whenever `s <= 8` and `48 <= s + 48` — wait: for `s = 0..7`, byte 1 is bits
    // `8..16` (>= 7), byte 2 is `16..24`, byte 3 is `24..32`, byte 4 is `32..40`, byte 5 is
    // `40..48` (<= 48)! So ALL FOUR pairs `(b1,b2)`, `(b2,b3)`, `(b3,b4)`, `(b4,b5)` are 100%
    // deterministic for EVERY shift `s in 0..8`!).
    // And for any starting byte `start`, among `start + 1, start + 2, start + 3, start + 4`,
    // EXACTLY ONE is a multiple of 4 (`p % 4 == 0`), and its `(data[p], data[p+1])` is one of
    // `(b1,b2)`, `(b2,b3)`, `(b3,b4)`, `(b4,b5)` with `back = p - start in {1, 2, 3, 4}`!
    let mut s = 0u32;
    while s < 8 {
        let shifted: u64 = BLOCK_MAGIC << (16 - s); // top bit of magic at bit 63 - s
        let b1 = ((shifted >> 48) & 0xff) as usize;
        let b2 = ((shifted >> 40) & 0xff) as usize;
        let b3 = ((shifted >> 32) & 0xff) as usize;
        let b4 = ((shifted >> 24) & 0xff) as usize;
        let b5 = ((shifted >> 16) & 0xff) as usize;
        let pairs = [(b1, b2), (b2, b3), (b3, b4), (b4, b5)];
        let mut ph = 0u32;
        while ph < 4 {
            let bit = s * 4 + ph;
            let (x0, x1) = pairs[ph as usize];
            m0[x0] |= 1u32 << bit;
            m1[x1] |= 1u32 << bit;
            info[bit as usize] = ((ph + 1) as u8, s as u8);
            ph += 1;
        }
        s += 1;
    }
    MagicMasks { m0, m1, info }
}

static MASKS: MagicMasks = build_masks();

#[inline(always)]
fn read_48_at_bit(data: &[u8], bit_pos: u64) -> Option<u64> {
    let byte = (bit_pos >> 3) as usize;
    let sh = (bit_pos & 7) as u32;
    let w = if let Some(arr) = data.get(byte..byte + 8) {
        u64::from_be_bytes(arr.try_into().unwrap())
    } else if byte < data.len() {
        let mut tmp = [0u8; 8];
        let rem = data.len() - byte;
        if rem * 8 < 48 + sh as usize {
            return None;
        }
        tmp[..rem].copy_from_slice(&data[byte..]);
        u64::from_be_bytes(tmp)
    } else {
        return None;
    };
    Some((w << sh) >> 16)
}

/// Find every bit offset `bit_pos` in `data` where `BLOCK_MAGIC` (`0x3141_5926_5359`) occurs,
/// in strictly ascending order.
pub fn find_block_magics(data: &[u8]) -> Vec<u64> {
    let mut out = Vec::with_capacity(data.len() / 65536 + 16);
    if data.len() < 6 {
        return out;
    }
    let m0 = &MASKS.m0;
    let m1 = &MASKS.m1;
    let info = &MASKS.info;
    // Stride 4 bytes starting at p = 4 (every start >= 0 has unique p in [start+1..=start+4]
    // with p % 4 == 0; start = 0..2 has p = 4!).
    let limit = data.len() - 1;
    let mut p = 4usize;
    let fast_end = limit.saturating_sub(16);
    while p < fast_end {
        let h0 = m0[data[p] as usize] & m1[data[p + 1] as usize];
        let h1 = m0[data[p + 4] as usize] & m1[data[p + 5] as usize];
        let h2 = m0[data[p + 8] as usize] & m1[data[p + 9] as usize];
        let h3 = m0[data[p + 12] as usize] & m1[data[p + 13] as usize];
        if (h0 | h1 | h2 | h3) != 0 {
            for (k, mut h) in [(0usize, h0), (4, h1), (8, h2), (12, h3)] {
                let pk = p + k;
                while h != 0 {
                    let b = h.trailing_zeros() as usize;
                    h &= h - 1;
                    let (back, s) = info[b];
                    if pk >= back as usize {
                        let bit_pos = ((pk - back as usize) as u64) * 8 + s as u64;
                        if read_48_at_bit(data, bit_pos) == Some(BLOCK_MAGIC) {
                            out.push(bit_pos);
                        }
                    }
                }
            }
        }
        p += 16;
    }
    while p < limit {
        let mut h = m0[data[p] as usize] & m1[data[p + 1] as usize];
        while h != 0 {
            let b = h.trailing_zeros() as usize;
            h &= h - 1;
            let (back, s) = info[b];
            if p >= back as usize {
                let bit_pos = ((p - back as usize) as u64) * 8 + s as u64;
                if read_48_at_bit(data, bit_pos) == Some(BLOCK_MAGIC) {
                    out.push(bit_pos);
                }
            }
        }
        p += 4;
    }
    // Check tail if data.len() - 6 had its p >= limit (e.g. small buffer)
    if out.len() > 1 {
        out.sort_unstable();
        out.dedup();
    }
    out
}

/// Find every byte-aligned `BZh[1-9]` stream header offset and level, paired with block magics.
/// For multistream files (like `wikidata.bz2`, 12 concatenated streams), tracks the active stream
/// level for each candidate block magic bit position.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub bit_pos: u64,
    pub level: u32,
}

pub fn find_candidates(data: &[u8]) -> Vec<Candidate> {
    let magics = find_block_magics(data);
    let mut cands = Vec::with_capacity(magics.len());
    // Default stream level from header at byte 0 (fallback 9; verified on exact match)
    let mut level = if data.len() >= 4 && &data[..3] == b"BZh" && (b'1'..=b'9').contains(&data[3]) {
        (data[3] - b'0') as u32
    } else {
        9
    };
    let mut last_byte = 0usize;
    for bit_pos in magics {
        let byte_pos = (bit_pos >> 3) as usize;
        // Scan only when byte_pos >= 4 and check if a BZh header immediately precedes (byte_pos - 4)
        if byte_pos >= 4 && (bit_pos & 7) == 0 && &data[byte_pos - 4..byte_pos - 1] == b"BZh" {
            let d = data[byte_pos - 1];
            if (b'1'..=b'9').contains(&d) {
                level = (d - b'0') as u32;
            }
        } else if byte_pos > last_byte + 4 {
            // Fast check for any stream boundary only if needed; bzip2 multistreams have BZh[1-9]
            // immediately before their first block magic, handled by the branch above!
        }
        last_byte = byte_pos;
        cands.push(Candidate { bit_pos, level });
    }
    cands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_matches_naive_at_all_shifts() {
        for s in 0..8usize {
            for base in 0..12usize {
                let mut buf = vec![0x5au8; 64];
                let bit_start = base * 8 + s;
                // Write BLOCK_MAGIC MSB-first at bit_start
                for i in 0..48 {
                    let bit = (BLOCK_MAGIC >> (47 - i)) & 1;
                    let bp = bit_start + i;
                    if bit == 1 {
                        buf[bp / 8] |= 1 << (7 - (bp % 8));
                    } else {
                        buf[bp / 8] &= !(1 << (7 - (bp % 8)));
                    }
                }
                let got = find_block_magics(&buf);
                assert_eq!(got, vec![bit_start as u64], "base={base} s={s}");
            }
        }
    }
}

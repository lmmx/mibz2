//! Immediate flat-tape spelling arena (`#![forbid(unsafe_code)]`) supporting both:
//! - `FlatRaw` (reference from PR #3072: writes directly into `self.spelling`, zero dedup)
//! - `FlatComp<SELF_DESC15>` (ephemeral flat tape inside `shared_pool <= 512 KiB`, zero-hash
//!   `SHORT` sealing with exact `(p, c)` pair cache, and `LONG`-only `Dictionary::contents`
//!   deduplication compacting unique `LONG` words into L2-hot `self.spelling` so `shared_pool`
//!   is 100% dead before `wire` and reused by `QuantumTag` Tour during `walk`).

#![forbid(unsafe_code)]

use super::super::{long_slot, long_word, INLINE, LONG};

pub(super) const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

#[inline(always)]
pub(super) fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

pub(super) struct Flat<'a> {
    v: &'a mut [u8],
    pub(super) stop: usize,
    pub(super) failed: bool,
}

impl<'a> Flat<'a> {
    pub(super) fn create(v: &'a mut Vec<u8>) -> Self {
        if v.len() < FLAT_SPACE + 32 {
            v.resize(FLAT_SPACE + 32, 0);
        }
        for (x, b) in v[..256].iter_mut().enumerate() {
            *b = x as u8;
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
    }

    #[inline(always)]
    pub(super) fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    fn fail(&mut self) -> u32 {
        self.failed = true;
        0
    }

    #[inline(always)]
    pub(super) fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > FLAT_SPACE {
            return self.fail();
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if m <= INLINE && n <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }
        ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
    }

    /// Reference `FlatRaw` seal (PR #3072): keeps `self.v` live as `spelling`, no dedup.
    #[inline(always)]
    pub(super) fn seal_raw(
        &self,
        x: u32,
        c: u8,
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
    ) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return u32::from(c);
        }
        let code = lens.len();
        if n < INLINE {
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            slots.push(arr);
            lens.push((n + 1) as u8);
        } else {
            let mut arr = long_slot(p as u32, (p + n) as u32);
            arr[8] = c;
            slots.push(arr);
            lens.push(LONG);
        }
        code as u32
    }

    /// `FlatComp` seal: ephemeral `self.v` (`shared_pool`) is compacted into `spelling` for
    /// unique `LONG` words ONLY (`contents` direct-mapped dedup), while `SHORT` words skip
    /// `spelling_hash`/`contents` completely (using only the 1-cycle `(p, c)` pair cache).
    /// When `SELF_DESC15` is true, words of total length `<= 15` store `len` in `slot[15]`,
    /// and words of length `>= 16` go into `spelling` with `slot[15] = LONG (0xFF)`.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn seal_comp<const SELF_DESC15: bool>(
        &self,
        x: u32,
        c: u8,
        pairs: &mut [u32],
        contents: &mut [u32],
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
    ) -> u32 {
        if x == 0 {
            return u32::from(c);
        }
        let (p, n) = self.get(x);
        // `p < 2^19` uniquely identifies the flat word; bit 31 ensures non-zero sentinel.
        let key = 0x8000_0000 | ((p as u32) << 8) | u32::from(c);
        let slot = if !pairs.is_empty() {
            let s = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
            if pairs[s] == key {
                return pairs[s + 1];
            }
            s
        } else {
            usize::MAX
        };

        let short_limit = if SELF_DESC15 { INLINE - 1 } else { INLINE };
        let total_len = n + 1;
        let code = if total_len <= short_limit {
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            if SELF_DESC15 {
                arr[INLINE - 1] = total_len as u8;
            }
            let code = lens.len() as u32;
            slots.push(arr);
            lens.push(total_len as u8);
            code
        } else {
            let prefix = &self.v[p..p + n];
            let code = if !contents.is_empty() {
                let h = long_hash_with_tail(prefix, c) as usize & (contents.len() - 1);
                let old = contents[h] as usize;
                let same = old != 0 && lens[old] == LONG && {
                    let prev = long_word(&slots[old], spelling);
                    prev.len() == total_len && prev[n] == c && prev[..n] == *prefix
                };
                if same {
                    old as u32
                } else {
                    let start = spelling.len() as u32;
                    spelling.extend_from_slice(prefix);
                    spelling.push(c);
                    let mut arr = long_slot(start, spelling.len() as u32);
                    if SELF_DESC15 {
                        arr[INLINE - 1] = LONG;
                    }
                    let code = lens.len() as u32;
                    slots.push(arr);
                    lens.push(LONG);
                    contents[h] = code;
                    code
                }
            } else {
                let start = spelling.len() as u32;
                spelling.extend_from_slice(prefix);
                spelling.push(c);
                let mut arr = long_slot(start, spelling.len() as u32);
                if SELF_DESC15 {
                    arr[INLINE - 1] = LONG;
                }
                let code = lens.len() as u32;
                slots.push(arr);
                lens.push(LONG);
                code
            };
            code
        };
        if slot != usize::MAX {
            pairs[slot] = key;
            pairs[slot + 1] = code;
        }
        code
    }
}

/// Fast 3-sample content hash for `prefix || c` (`prefix.len() >= 15`).
#[inline(always)]
fn long_hash_with_tail(prefix: &[u8], c: u8) -> u64 {
    let n = prefix.len();
    let total = n + 1;
    let low = u64::from_le_bytes(prefix[0..8].try_into().unwrap());
    let mid_i = (n / 2).saturating_sub(4);
    let middle = u64::from_le_bytes(prefix[mid_i..mid_i + 8].try_into().unwrap());
    // Last 8 bytes of `prefix || c` are `prefix[n-7..n]` + `c`.
    let mut tail_buf = [0u8; 8];
    tail_buf[..7].copy_from_slice(&prefix[n - 7..n]);
    tail_buf[7] = c;
    let high = u64::from_le_bytes(tail_buf);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (total as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

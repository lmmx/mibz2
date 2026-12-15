//! Immediate flat-tape spelling arenas for `Open::Kernel`:
//! - `RAW_FLAT` (`#[cfg(flat_raw)]`): PR #3070/#3072 unbounded 512 KiB append-only tape,
//!   no deduplication (`FLAT_LONG = true`).
//! - `CF` (`#[cfg(flat_compact)]`): Selective-LONG compact deduplicating flat spelling.
//!   Elimination writes into a dynamically grown transient `flat_scratch` (never retained as
//!   `self.spelling`); short words (`len <= 16`) skip hashing and copy directly to `inline16`,
//!   while live `LONG` words (`len >= 17`, ~450/block) are compacted and deduplicated through
//!   a 4 KiB stack direct-mapped table into an L2-resident `self.spelling` (`FLAT_LONG = false`).
//! - `CFS` (`#[cfg(flat_compact_short)]`): `CF` plus a zero-loop 1-probe 8 KiB L1-resident
//!   direct-mapped `u128` hash table for short words (`len <= 16`), restoring both `inline16`
//!   (L1d-resident) and `spelling` (L2-resident) residency without DAG or DFS overhead.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::super::{long_slot, long_word, INLINE, LONG};

pub(super) const FLAT_SPACE: usize = 1 << 19; // 512 KiB hard ceiling (19-bit offset)
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

const MASK16: [u128; 16] = [
    0x0000_0000_0000_0000_0000_0000_0000_0000,
    0x0000_0000_0000_0000_0000_0000_0000_00FF,
    0x0000_0000_0000_0000_0000_0000_0000_FFFF,
    0x0000_0000_0000_0000_0000_0000_00FF_FFFF,
    0x0000_0000_0000_0000_0000_0000_FFFF_FFFF,
    0x0000_0000_0000_0000_0000_00FF_FFFF_FFFF,
    0x0000_0000_0000_0000_0000_FFFF_FFFF_FFFF,
    0x0000_0000_0000_0000_00FF_FFFF_FFFF_FFFF,
    0x0000_0000_0000_0000_FFFF_FFFF_FFFF_FFFF,
    0x0000_0000_0000_00FF_FFFF_FFFF_FFFF_FFFF,
    0x0000_0000_0000_FFFF_FFFF_FFFF_FFFF_FFFF,
    0x0000_0000_00FF_FFFF_FFFF_FFFF_FFFF_FFFF,
    0x0000_0000_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
    0x0000_00FF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
    0x0000_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
    0x00FF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
];

#[inline(always)]
pub(super) fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

#[inline(always)]
fn long_hash(bytes: &[u8]) -> usize {
    let n = bytes.len();
    let p0 = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
    let p1 = u64::from_le_bytes(bytes[n - 8..n].try_into().unwrap());
    let mid = n / 2 - 4;
    let p2 = u64::from_le_bytes(bytes[mid..mid + 8].try_into().unwrap());
    let h = p0.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ p1.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ p2.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & 1023
}

pub(super) struct Flat<'a> {
    v: &'a mut Vec<u8>,
    pub(super) stop: usize,
    pub(super) failed: bool,
}

impl<'a> Flat<'a> {
    /// Prepare the flat elimination tape.
    /// In raw mode (`flat_raw`), behaves identically to PR #3070/#3072 (`FLAT_SPACE + 32`).
    /// In compact modes (`flat_compact*`), grows dynamically from 64 KiB up to `FLAT_SPACE + 32`
    /// so small blocks and typical Wikidata blocks never over-allocate.
    pub(super) fn create(v: &'a mut Vec<u8>, raw_prealloc: bool) -> Self {
        let init_len = if raw_prealloc {
            FLAT_SPACE + 32
        } else {
            64 * 1024 + 32
        };
        if v.len() < init_len {
            let was_empty = v.len() < 256;
            v.resize(init_len, 0);
            if was_empty {
                for (x, b) in v[..256].iter_mut().enumerate() {
                    *b = x as u8;
                }
            }
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_to(&mut self, need_stop: usize) {
        let target = (self.v.len() + (self.v.len() >> 1))
            .max(need_stop + 32)
            .min(FLAT_SPACE + 32);
        self.v.resize(target, 0);
    }

    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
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
        if stop + 32 > self.v.len() {
            self.grow_to(stop);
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

    /// Raw PR #3070/#3072 seal (leaves LONG words inside `self.v` = `self.spelling`,
    /// requires `FLAT_LONG = true` during walk).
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

    /// Selective-LONG compact deduplicating seal (`CF` when `SHORT_DEDUP = false`,
    /// `CFS` when `SHORT_DEDUP = true`).
    /// Compacts & deduplicates ONLY live `LONG` words (`len >= 17`, including `c`) into
    /// `spelling` (`FLAT_LONG = false`).
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn seal_compact<const SHORT_DEDUP: bool>(
        &self,
        x: u32,
        c: u8,
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
        long_ht: &mut [u32; 1024],
        short_ht: &mut [u32; 2048],
    ) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return u32::from(c);
        }
        if n < INLINE {
            let raw: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            if SHORT_DEDUP {
                let len = (n + 1) as u8;
                let key = (u128::from_le_bytes(raw) & MASK16[n]) | ((c as u128) << (8 * n));
                let lo = key as u64;
                let hi = (key >> 64) as u64;
                let h = lo.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ hi.wrapping_mul(0xBF58_476D_1CE4_E5B9)
                    ^ (len as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
                let idx = ((h ^ (h >> 30)) as usize) & 2047;
                let old = short_ht[idx] as usize;
                if old != 0 && lens[old] == len && u128::from_le_bytes(slots[old]) == key {
                    return old as u32;
                }
                let code = lens.len() as u32;
                slots.push(key.to_le_bytes());
                lens.push(len);
                short_ht[idx] = code;
                code
            } else {
                let mut arr = raw;
                arr[n] = c;
                let code = lens.len() as u32;
                slots.push(arr);
                lens.push((n + 1) as u8);
                code
            }
        } else {
            let start = spelling.len();
            spelling.extend_from_slice(&self.v[p..p + n]);
            spelling.push(c);
            let bytes = &spelling[start..];
            let idx = long_hash(bytes);
            let old = long_ht[idx] as usize;
            if old != 0 && lens[old] == LONG && long_word(&slots[old], spelling) == bytes {
                spelling.truncate(start);
                return old as u32;
            }
            let code = lens.len() as u32;
            slots.push(long_slot(start as u32, spelling.len() as u32));
            lens.push(LONG);
            long_ht[idx] = code;
            code
        }
    }
}

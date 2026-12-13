//! Immediate flat-tape spelling arenas:
//! - `RawFlat` (`512 KiB` permanent tape in `spelling`, matching PR #3072 `FT` reference).
//! - `ActionFlat` (`384 KiB` temporary tape in `shared_arena`, zero short-word hashing,
//!   dual-purpose CRC-32 `LONG` deduplication into L2-resident `~43.5 KiB` `compact_spelling`,
//!   and optional precompiled `RLE1 x CRC32` `LongAction` table).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::super::fused_rle_crc::{compile_long_action, LongAction};
use super::super::{long_slot, long_word, INLINE, LONG};
use crate::Kernels;

/// Reference PR #3072 flat tape size (512 KiB).
pub(super) const RAW_FLAT_SPACE: usize = 1 << 19;
const RAW_FLAT_MASK: u32 = (RAW_FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

/// Lifetime-multiplexed temporary elimination tape size for `ActionFlat` (384 KiB).
/// Fits 100% of Wikidata Open blocks (max live `313,398 B` < `393,216 B`) with 0 overflows,
/// and is immediately reclaimed as `FrontierDrainTour`'s bounded page ring after `seal()`.
pub(super) const ACTION_FLAT_SPACE: usize = 384 * 1024;

#[inline(always)]
pub(super) fn flat_atom(c: u8) -> u32 {
    (RAW_FLAT_SPACE as u32) | u32::from(c)
}

pub(super) struct FlatTape<'a> {
    v: &'a mut [u8],
    limit: usize,
    pub(super) stop: usize,
    pub(super) failed: bool,
}

impl<'a> FlatTape<'a> {
    pub(super) fn create(v: &'a mut Vec<u8>, limit: usize) -> Self {
        debug_assert!(limit <= RAW_FLAT_SPACE);
        if v.len() < limit + 32 {
            v.resize(limit + 32, 0);
        }
        for (x, b) in v[..256].iter_mut().enumerate() {
            *b = x as u8;
        }
        Self {
            v,
            limit,
            stop: 256,
            failed: false,
        }
    }

    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & RAW_FLAT_MASK) as usize;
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
        if stop > self.limit {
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

    /// Reference PR #3072 raw seal (points directly into the 512 KiB tape, no LONG dedup).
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

    /// Dual-purpose CRC-Action seal:
    /// - Short bands (`n < 16`): zero hashing, copied directly into `inline16`.
    /// - `LONG` bands (`n >= 16`): copied with trailing `c` into `compact_spelling`, hashed once
    ///   via exact CRC-32 (`compile_long_action`), deduplicated through `long_dedup` (`1024`-slot
    ///   direct-mapped table -> `~43.5 KiB` L2-resident `compact_spelling`), and optionally stored
    ///   in `actions` for O(1) GF(2) emission.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn seal_action(
        &self,
        x: u32,
        c: u8,
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        compact_spelling: &mut Vec<u8>,
        long_dedup: &mut [u32; 1024],
        actions: &mut Vec<LongAction>,
        kernels: Kernels,
        need_action: bool,
        long_total: &mut usize,
        long_dedup_hits: &mut usize,
    ) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return u32::from(c);
        }
        if n < INLINE {
            let code = lens.len();
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            slots.push(arr);
            lens.push((n + 1) as u8);
            return code as u32;
        }
        *long_total += 1;
        let start = compact_spelling.len();
        compact_spelling.extend_from_slice(&self.v[p..p + n]);
        compact_spelling.push(c);
        let end = compact_spelling.len();
        let bytes = &compact_spelling[start..end];

        let (word_crc, act) = compile_long_action(bytes, kernels, need_action);
        let bucket = (word_crc as usize) & 1023;
        let old = long_dedup[bucket] as usize;
        if old != 0 && long_word(&slots[old], compact_spelling) == bytes {
            compact_spelling.truncate(start);
            *long_dedup_hits += 1;
            return old as u32;
        }

        let code = lens.len();
        slots.push(long_slot(start as u32, end as u32));
        lens.push(LONG);
        if need_action {
            if actions.len() <= code {
                actions.resize(code + 1, LongAction::default());
            }
            actions[code] = act;
        }
        long_dedup[bucket] = code as u32;
        code as u32
    }
}

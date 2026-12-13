//! Unique-Ownership Reclaiming-Compacting L2-Resident Flat Arena (`RC-Flat`)
//! plus Action-Class Split Table (`ActionTable`) and Reference 512 KiB `Flat`.
//!
//! `#![forbid(unsafe_code)]` — zero edits to repository `src/`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use super::super::{long_slot, INLINE, LONG};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

// --- Telemetry counters (Stage 0 census + capacity tracking) ---
pub static RC_COMPACTIONS: AtomicUsize = AtomicUsize::new(0);
pub static RC_LIFO_APPEND_HITS: AtomicUsize = AtomicUsize::new(0);
pub static RC_LIFO_SHIFT_HITS: AtomicUsize = AtomicUsize::new(0);
pub static RC_LIFO_REWIND_HITS: AtomicUsize = AtomicUsize::new(0);
pub static RC_PUT_CALLS: AtomicUsize = AtomicUsize::new(0);
pub static RC_LONG_DEDUP_HITS: AtomicUsize = AtomicUsize::new(0);
pub static RC_LONG_BANDS: AtomicUsize = AtomicUsize::new(0);
pub static RC_PEAK_STOP: AtomicUsize = AtomicUsize::new(0);
pub static RC_PEAK_LIVE_AFTER_COMPACT: AtomicUsize = AtomicUsize::new(0);
pub static RC_FALLBACKS: AtomicUsize = AtomicUsize::new(0);
pub static ACT_SHORT7_TOTAL: AtomicUsize = AtomicUsize::new(0);
pub static ACT_MID15_TOTAL: AtomicUsize = AtomicUsize::new(0);
pub static ACT_LONG_TOTAL: AtomicUsize = AtomicUsize::new(0);
pub static ACT_PEAK_TABLE_BYTES: AtomicUsize = AtomicUsize::new(0);

pub fn reset_rc_stats() {
    for v in [
        &RC_COMPACTIONS,
        &RC_LIFO_APPEND_HITS,
        &RC_LIFO_SHIFT_HITS,
        &RC_LIFO_REWIND_HITS,
        &RC_PUT_CALLS,
        &RC_LONG_DEDUP_HITS,
        &RC_LONG_BANDS,
        &RC_PEAK_STOP,
        &RC_PEAK_LIVE_AFTER_COMPACT,
        &RC_FALLBACKS,
        &ACT_SHORT7_TOTAL,
        &ACT_MID15_TOTAL,
        &ACT_LONG_TOTAL,
        &ACT_PEAK_TABLE_BYTES,
    ] {
        v.store(0, Relaxed);
    }
}

pub fn rc_stats() -> [usize; 14] {
    [
        &RC_COMPACTIONS,
        &RC_LIFO_APPEND_HITS,
        &RC_LIFO_SHIFT_HITS,
        &RC_LIFO_REWIND_HITS,
        &RC_PUT_CALLS,
        &RC_LONG_DEDUP_HITS,
        &RC_LONG_BANDS,
        &RC_PEAK_STOP,
        &RC_PEAK_LIVE_AFTER_COMPACT,
        &RC_FALLBACKS,
        &ACT_SHORT7_TOTAL,
        &ACT_MID15_TOTAL,
        &ACT_LONG_TOTAL,
        &ACT_PEAK_TABLE_BYTES,
    ]
    .map(|v| v.load(Relaxed))
}

// ============================================================================
// 1. Reference 512 KiB append-only Flat (exact PR #3072 baseline for FT arm)
// ============================================================================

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
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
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

    #[inline(always)]
    pub(super) fn seal(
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
}

// ============================================================================
// 2. Action-Class Split Table (zero widths[] lookup, zero inline16[0..256])
// ============================================================================

/// Non-literal action tables partitioned into three contiguous code ranges:
/// - `0..short7.len()`: words of length `2..=7` (`[b0..b6, len]`, 8 B/entry)
/// - `short7.len()..mid15_end`: words of length `8..=15` (`[b0..b14, len]`, 16 B/entry)
/// - `mid15_end..`: words of length `>= 16` (`[start | (extra << 24), prefix_len]`, 8 B/entry)
#[derive(Default)]
pub struct ActionTable {
    pub short7: Vec<[u8; 8]>,
    pub mid15: Vec<[u8; 16]>,
    /// `[start_u24 | (extra_byte << 24), prefix_len]`
    pub longs: Vec<[u32; 2]>,
    pub active: bool,
}

impl ActionTable {
    pub fn clear(&mut self) {
        self.short7.clear();
        self.mid15.clear();
        self.longs.clear();
        self.active = false;
    }

    pub fn total_codes(&self) -> usize {
        256 + self.short7.len() + self.mid15.len() + self.longs.len()
    }

    pub fn live_bytes(&self) -> usize {
        self.short7.len() * 8 + self.mid15.len() * 16 + self.longs.len() * 8
    }

    pub fn cap_bytes(&self) -> usize {
        self.short7.capacity() * 8 + self.mid15.capacity() * 16 + self.longs.capacity() * 8
    }

    /// Cold fallback: materialize stock `inline16` + `lens` if a block cannot use SWCT.
    #[cold]
    pub fn materialize_inline(
        &self,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
    ) {
        inline16.clear();
        lens.clear();
        let total = self.total_codes();
        inline16.reserve(total);
        lens.reserve(total);
        for b in 0..=255u8 {
            let mut arr = [0u8; INLINE];
            arr[0] = b;
            inline16.push(arr);
            lens.push(1);
        }
        for &e in &self.short7 {
            let mut arr = [0u8; INLINE];
            arr[..7].copy_from_slice(&e[..7]);
            inline16.push(arr);
            lens.push(e[7]);
        }
        for &e in &self.mid15 {
            let mut arr = e;
            let len = e[15];
            arr[15] = 0;
            inline16.push(arr);
            lens.push(len);
        }
        for &[w0, len] in &self.longs {
            let start = w0 & 0x00FF_FFFF;
            let extra = (w0 >> 24) as u8;
            let mut arr = long_slot(start, start + len);
            arr[8] = extra;
            inline16.push(arr);
            lens.push(LONG);
        }
    }
}

// ============================================================================
// 3. Unique-Ownership Reclaiming-Compacting L2-Resident Flat (`RC-Flat`)
// ============================================================================

/// Default hard cap for RC-Flat tape: 128 KiB (half of 256 KiB L2, 4x smaller than 512 KiB Flat).
pub(super) const RC_MAX_SPACE: usize = 1 << 17; // 128 KiB
pub(super) const RC_OFF_BITS: u32 = 17;
pub(super) const RC_OFF_MASK: u32 = (1 << RC_OFF_BITS) - 1;
/// Inline length field has 15 bits: `0..=32766` directly, `32767` uses 4-byte LE prefix at `p-4..p`.
pub(super) const RC_ESC: usize = (u32::MAX >> RC_OFF_BITS) as usize; // 32767

#[inline(always)]
pub(super) fn rc_atom(c: u8) -> u32 {
    (1u32 << RC_OFF_BITS) | u32::from(c)
}

#[inline(always)]
pub(super) fn rc_is_dynamic(x: u32) -> bool {
    x != 0 && (x & RC_OFF_MASK) >= 256
}

#[inline(always)]
pub(super) fn rc_pack(p: usize, len: usize) -> u32 {
    ((len.min(RC_ESC) as u32) << RC_OFF_BITS) | (p as u32)
}

pub(super) struct RcFlat<'a> {
    pub(super) v: &'a mut [u8],
    pub(super) stop: usize,
    pub(super) cap: usize,
    pub(super) failed: bool,
}

impl<'a> RcFlat<'a> {
    pub(super) fn create(v: &'a mut Vec<u8>, cap: usize) -> Self {
        let cap = cap.min(RC_MAX_SPACE).max(1024);
        let need = cap + 32;
        if v.len() < need {
            v.resize(need, 0);
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            stop: 256,
            cap,
            failed: false,
        }
    }

    #[inline(always)]
    pub(super) fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & RC_OFF_MASK) as usize;
        let n = (x >> RC_OFF_BITS) as usize;
        if n >= RC_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    pub(super) fn rewind_if_top(&mut self, x: u32) {
        if rc_is_dynamic(x) {
            let (p, len) = self.get(x);
            if p + len == self.stop {
                let prefix = if len >= RC_ESC { 4 } else { 0 };
                self.stop = p - prefix;
                #[cfg(census)]
                RC_LIFO_REWIND_HITS.fetch_add(1, Relaxed);
            }
        }
    }

    /// Try to allocate `x || y` without compaction, exploiting unique ownership for O(1) LIFO
    /// in-place append (when `x_dead` sits at `stop`) or in-place short shift (when `y_dead` sits
    /// at `stop`). Returns `Some(handle)` on success, or `None` if compaction is needed.
    #[inline(always)]
    pub(super) fn try_put(&mut self, x: u32, y: u32, x_dead: bool, y_dead: bool) -> Option<u32> {
        #[cfg(census)]
        RC_PUT_CALLS.fetch_add(1, Relaxed);

        // Empty-operand fast paths preserving strict unique ownership (no dynamic aliasing!).
        if x == 0 {
            if y == 0 || y_dead || !rc_is_dynamic(y) {
                return Some(y);
            }
            return self.try_clone_word(y);
        }
        if y == 0 {
            if x_dead || !rc_is_dynamic(x) {
                return Some(x);
            }
            return self.try_clone_word(x);
        }

        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        let prefix = if len >= RC_ESC { 4 } else { 0 };

        // Fast Path 1: `x` is dead and sits directly at the top of the tape -> append `y` in place!
        if x_dead && a >= 256 && a + m == self.stop && m < RC_ESC && prefix == 0 {
            let new_stop = a + len;
            if new_stop <= self.cap {
                if n <= INLINE {
                    let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
                    self.v[a + m..a + m + INLINE].copy_from_slice(&w);
                } else {
                    self.v.copy_within(b..b + n, a + m);
                }
                self.stop = new_stop;
                #[cfg(census)]
                RC_LIFO_APPEND_HITS.fetch_add(1, Relaxed);
                return Some(rc_pack(a, len));
            }
            return None;
        }

        // Fast Path 2: `y` is dead, short, and sits at the top of the tape -> prepend `x` in place!
        if y_dead && b >= 256 && b + n == self.stop && n <= INLINE && m <= INLINE && prefix == 0 {
            let new_stop = b + len;
            if new_stop <= self.cap {
                let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
                let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
                self.v[b..b + INLINE].copy_from_slice(&u);
                self.v[b + m..b + m + INLINE].copy_from_slice(&w);
                self.stop = new_stop;
                #[cfg(census)]
                RC_LIFO_SHIFT_HITS.fetch_add(1, Relaxed);
                return Some(rc_pack(b, len));
            }
            return None;
        }

        // General append at `stop`.
        let new_stop = self.stop + len + prefix;
        if new_stop > self.cap {
            return None;
        }
        let p = self.stop + prefix;
        self.stop = new_stop;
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
        Some(rc_pack(p, len))
    }

    #[inline(always)]
    fn try_clone_word(&mut self, x: u32) -> Option<u32> {
        let (a, m) = self.get(x);
        let prefix = if m >= RC_ESC { 4 } else { 0 };
        let new_stop = self.stop + m + prefix;
        if new_stop > self.cap {
            return None;
        }
        let p = self.stop + prefix;
        self.stop = new_stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(m as u32).to_le_bytes());
        }
        if m <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
        } else {
            self.v.copy_within(a..a + m, p);
        }
        Some(rc_pack(p, m))
    }

    #[inline(always)]
    pub(super) fn slice(&self, x: u32) -> &[u8] {
        let (p, n) = self.get(x);
        &self.v[p..p + n]
    }
}

/// Fast 64-bit hash for selective `LONG`-only deduplication (`n >= 15` bytes + terminal byte `c`).
#[inline(always)]
pub(super) fn long_hash(bytes: &[u8], c: u8) -> usize {
    let n = bytes.len();
    let lo = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
    let hi = u64::from_le_bytes(bytes[n - 8..n].try_into().unwrap());
    let mid = u64::from_le_bytes(bytes[n / 2 - 4..n / 2 + 4].try_into().unwrap());
    let h = lo.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ hi.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ ((n as u64) << 8 | u64::from(c)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & 1023
}

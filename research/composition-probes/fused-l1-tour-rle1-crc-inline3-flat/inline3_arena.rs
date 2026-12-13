//! Inline3 register-packed flat-tape arena with preserved LONG-word deduplication & compaction.
//!
//! Handle layout (`u32`):
//! - `0`: empty word (`len == 0`).
//! - `bit 31 == 0`, `x != 0`: inline `1..=3` byte word packed directly in the `u32`:
//!     - `bits 0..24`: bytes `b0 | (b1 << 8) | (b2 << 16)` (unused high bytes strictly 0)
//!     - `bits 24..26`: length `len` in `1..=3`
//!   Concatenations with `m + n <= 3` execute purely in registers with ZERO tape reads/writes.
//! - `bit 31 == 1`: tape word (`len >= 4`) in a `256 KiB` (`1 << 18`) L2-resident scratch tape:
//!     - `bits 0..18`: byte offset `p` (`4 <= p < INLINE3_SPACE`)
//!     - `bits 18..31`: length `n` in `0..=8190`, or `8191` (`ESC`) -> 4-byte LE length at `v[p-4..p]`.
//!
//! At `seal(x, c)`:
//! - Short words (`len + 1 <= 16`) skip hashing completely (`1..=3` B inline words don't even touch
//!   the scratch tape `v`).
//! - `LONG` words (`len + 1 >= 17`) are deduplicated via a direct-mapped table in the dead `edges`
//!   prefix and compacted contiguously (with trailing byte `c` included) into L2-resident
//!   `self.spelling` (`~43.5 KiB` live). After `induced_inline3_flat` returns, the scratch tape
//!   is completely dead.

#![forbid(unsafe_code)]

use super::super::{long_slot, long_word, INLINE, LONG};

pub(super) const INLINE3_SPACE: usize = 1 << 19; // 512 KiB address cap (lazily grown in 64 KiB steps)
const INLINE3_MASK: u32 = (INLINE3_SPACE as u32) - 1;
const INLINE3_TAPE_BIT: u32 = 1 << 31;
const INLINE3_ESC: usize = 4095;
const INLINE3_STEP: usize = 64 * 1024;

#[inline(always)]
pub(super) fn inline3_atom(c: u8) -> u32 {
    (1u32 << 24) | u32::from(c)
}

#[inline(always)]
fn long_hash_with_byte(prefix: &[u8], c: u8) -> u64 {
    let m = prefix.len();
    // m >= 16 guaranteed for LONG words
    let low = u64::from_le_bytes(prefix[0..8].try_into().unwrap());
    let mid = u64::from_le_bytes(prefix[m / 2 - 4..m / 2 + 4].try_into().unwrap());
    let mut tail = [0u8; 8];
    tail[..7].copy_from_slice(&prefix[m - 7..m]);
    tail[7] = c;
    let high = u64::from_le_bytes(tail);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ ((m + 1) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

pub(super) struct Inline3Flat<'a> {
    v: &'a mut Vec<u8>,
    limit: usize,
    pub(super) stop: usize,
    pub(super) failed: bool,
    pub(super) puts_total: u64,
    pub(super) puts_inline3: u64,
    pub(super) long_seals: u64,
    pub(super) long_dedup_hits: u64,
}

impl<'a> Inline3Flat<'a> {
    pub(super) fn create(v: &'a mut Vec<u8>) -> Self {
        let init = INLINE3_STEP + 32;
        if v.len() < init {
            v.reserve_exact(init - v.len());
            v.resize(init, 0);
        }
        let limit = (v.len() - 32).min(INLINE3_SPACE);
        Self {
            v,
            limit,
            stop: 4, // reserve 4 bytes so `p - 4` is always valid for ESC prefix
            failed: false,
            puts_total: 0,
            puts_inline3: 0,
            long_seals: 0,
            long_dedup_hits: 0,
        }
    }

    #[cold]
    #[inline(never)]
    fn grow(&mut self, need: usize) -> bool {
        if need > INLINE3_SPACE {
            self.failed = true;
            return false;
        }
        let next = need.next_multiple_of(INLINE3_STEP).min(INLINE3_SPACE);
        let want = next + 32;
        if self.v.len() < want {
            self.v.reserve_exact(want - self.v.len());
            self.v.resize(want, 0);
        }
        self.limit = (self.v.len() - 32).min(INLINE3_SPACE);
        true
    }

    #[inline(always)]
    fn get_tape(&self, x: u32) -> (usize, usize) {
        let p = (x & INLINE3_MASK) as usize;
        let n = ((x >> 19) & 0x0FFF) as usize;
        if n >= INLINE3_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    pub(super) fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        #[cfg(diag)]
        {
            self.puts_total += 1;
        }
        let x_inline = (x as i32) >= 0;
        let y_inline = (y as i32) >= 0;
        if x_inline && y_inline {
            let m = (x >> 24) as usize;
            let n = (y >> 24) as usize;
            let len = m + n;
            if len <= 3 {
                #[cfg(diag)]
                {
                    self.puts_inline3 += 1;
                }
                return ((len as u32) << 24) | (x & 0x00FF_FFFF) | ((y & 0x00FF_FFFF) << (m * 8));
            }
            // len in 4..=6: spill to tape without any tape reads!
            let p = self.stop;
            let stop = p + len;
            if stop > self.limit && !self.grow(stop) {
                return 0;
            }
            self.stop = stop;
            let xb = x.to_le_bytes();
            let yb = y.to_le_bytes();
            self.v[p..p + 4].copy_from_slice(&xb);
            self.v[p + m..p + m + 4].copy_from_slice(&yb);
            return INLINE3_TAPE_BIT | ((len as u32) << 19) | (p as u32);
        }

        // At least one operand is already on the tape (`len >= 5`).
        let (ax, m) = if x_inline {
            (0usize, (x >> 24) as usize)
        } else {
            self.get_tape(x)
        };
        let (by, n) = if y_inline {
            (0usize, (y >> 24) as usize)
        } else {
            self.get_tape(y)
        };
        let len = m + n;
        let prefix = if len >= INLINE3_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > self.limit && !self.grow(stop) {
            return 0;
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if x_inline {
            let xb = x.to_le_bytes();
            self.v[p..p + 4].copy_from_slice(&xb);
        } else if m <= INLINE {
            let u: [u8; INLINE] = self.v[ax..ax + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
        } else {
            self.v.copy_within(ax..ax + m, p);
        }
        if y_inline {
            let yb = y.to_le_bytes();
            self.v[p + m..p + m + 4].copy_from_slice(&yb);
        } else if n <= INLINE {
            let w: [u8; INLINE] = self.v[by..by + INLINE].try_into().unwrap();
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(by..by + n, p + m);
        }
        INLINE3_TAPE_BIT | ((len.min(INLINE3_ESC) as u32) << 19) | (p as u32)
    }

    #[inline(always)]
    pub(super) fn seal(
        &mut self,
        x: u32,
        c: u8,
        long_dedup: &mut [u32],
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
    ) -> u32 {
        if x == 0 {
            return u32::from(c);
        }
        if (x as i32) >= 0 {
            // Inline 1..=3 bytes -> total length 2..=4 bytes: ZERO tape reads, ZERO hashing!
            let m = (x >> 24) as usize;
            let packed = (x & 0x00FF_FFFF) | (u32::from(c) << (m * 8));
            let pb = packed.to_le_bytes();
            let mut arr = [0u8; INLINE];
            arr[0] = pb[0];
            arr[1] = pb[1];
            arr[2] = pb[2];
            arr[3] = pb[3];
            let code = lens.len();
            slots.push(arr);
            lens.push((m + 1) as u8);
            return code as u32;
        }
        let (p, m) = self.get_tape(x);
        if m < INLINE {
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[m] = c;
            let code = lens.len();
            slots.push(arr);
            lens.push((m + 1) as u8);
            return code as u32;
        }
        // LONG word (total length m + 1 >= 17): deduplicate and compact into L2-resident `spelling`!
        #[cfg(diag)]
        {
            self.long_seals += 1;
        }
        let prefix = &self.v[p..p + m];
        if !long_dedup.is_empty() {
            let idx = long_hash_with_byte(prefix, c) as usize & (long_dedup.len() - 1);
            let old = long_dedup[idx] as usize;
            if old != 0 && lens[old] == LONG {
                let existing = long_word(&slots[old], spelling);
                if existing.len() == m + 1 && existing[m] == c && &existing[..m] == prefix {
                    #[cfg(diag)]
                    {
                        self.long_dedup_hits += 1;
                    }
                    return old as u32;
                }
            }
            let start = spelling.len() as u32;
            spelling.extend_from_slice(prefix);
            spelling.push(c);
            let end = spelling.len() as u32;
            let code = lens.len() as u32;
            slots.push(long_slot(start, end));
            lens.push(LONG);
            long_dedup[idx] = code;
            return code;
        }
        let start = spelling.len() as u32;
        spelling.extend_from_slice(prefix);
        spelling.push(c);
        let end = spelling.len() as u32;
        let code = lens.len() as u32;
        slots.push(long_slot(start, end));
        lens.push(LONG);
        code
    }
}

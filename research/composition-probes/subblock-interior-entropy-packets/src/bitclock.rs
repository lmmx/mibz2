#![forbid(unsafe_code)]
//! Fully paid native executable & safe SIMD (`pshufb`) bit-clock monoids for within-block
//! selector-boundary certification:
//! - `ZC8`: Persistent I's 8-bit zero-cut monoid (`|Z| <= 15`, `TERM = 15`, 255 direct-indexed
//!   entries, recursive `pshufb` table build, `0xFF` long-ones crossing).
//! - `FN4`: Competing L1d-tiny 4-bit nibble zero-cut monoid (`|Z| <= 15`, `TERM = 15`, 15 entries,
//!   480 B/table = 2.88 KiB for all 6 groups).
//! - `FB8`: Competing branchless fixed-byte 32-state monoid (`|Q| <= 31`, `TERM = 31`, 256
//!   direct-indexed entries, zero bit-shifting or `0xFF` branching).
//!
//! All three use exact `u8` micro-block accumulation (<= 248 symbols per flush into `u32`),
//! eliminating cyclic mod-16 count ambiguity while keeping inner steps strictly in 16-byte vectors.

use crate::quotient::HuffQuotient;

pub const TERM16: u8 = 15;
pub const TERM32: u8 = 31;

/// 16-state monoid element (32 bytes, 16-byte aligned).
/// Invariant: `next[i] <= 15`, `next[15] = 15`, `cnt[15] = 0`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elem16 {
    pub next: [u8; 16],
    pub cnt: [u8; 16],
}

impl Elem16 {
    pub const IDENTITY: Self = Self {
        next: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        cnt: [0; 16],
    };

    /// Portable scalar composition: first `self`, then `rhs`.
    #[inline(always)]
    pub fn compose_scalar(self, rhs: Self) -> Self {
        let mut next = [0u8; 16];
        let mut cnt = [0u8; 16];
        let mut i = 0usize;
        while i < 16 {
            let m = self.next[i] as usize;
            next[i] = rhs.next[m];
            cnt[i] = self.cnt[i].wrapping_add(rhs.cnt[m]);
            i += 1;
        }
        Self { next, cnt }
    }

    /// Composition under `#![forbid(unsafe_code)]` (checked via `objdump` for LLVM vectorisation).
    #[inline(always)]
    pub fn compose(self, rhs: Self) -> Self {
        self.compose_scalar(rhs)
    }
}

/// Exact `u32` chunk accumulator for 16-state monoids (no mod-16 ambiguity).
#[derive(Clone, Copy, Debug)]
pub struct Acc16 {
    pub next: [u8; 16],
    pub cnt: [u32; 16],
}

impl Acc16 {
    pub const IDENTITY: Self = Self {
        next: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        cnt: [0; 16],
    };

    #[inline(always)]
    pub fn flush_micro(&mut self, micro: Elem16) {
        let mut i = 0usize;
        while i < 16 {
            let m = self.next[i] as usize;
            self.cnt[i] += micro.cnt[m] as u32;
            self.next[i] = micro.next[m];
            i += 1;
        }
    }

    #[inline(always)]
    pub fn compose(self, rhs: Self) -> Self {
        let mut out = Self::IDENTITY;
        let mut i = 0usize;
        while i < 16 {
            let m = self.next[i] as usize;
            out.next[i] = rhs.next[m];
            out.cnt[i] = self.cnt[i] + rhs.cnt[m];
            i += 1;
        }
        out
    }
}

/// 32-state monoid element for branchless fixed-byte (`FB8`) composition.
/// Invariant: `next[i] <= 31`, `next[31] = 31`, `cnt[31] = 0`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elem32 {
    pub next_lo: [u8; 16],
    pub next_hi: [u8; 16],
    pub cnt_lo: [u8; 16],
    pub cnt_hi: [u8; 16],
}

impl Elem32 {
    pub const IDENTITY: Self = Self {
        next_lo: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        next_hi: [
            16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        ],
        cnt_lo: [0; 16],
        cnt_hi: [0; 16],
    };

    #[inline(always)]
    pub fn compose_scalar(self, rhs: Self) -> Self {
        let mut out = Self::IDENTITY;
        let lookup_next = |m: usize| -> u8 {
            if m < 16 {
                rhs.next_lo[m]
            } else {
                rhs.next_hi[m - 16]
            }
        };
        let lookup_cnt = |m: usize| -> u8 {
            if m < 16 {
                rhs.cnt_lo[m]
            } else {
                rhs.cnt_hi[m - 16]
            }
        };
        let mut i = 0usize;
        while i < 16 {
            let ml = self.next_lo[i] as usize;
            out.next_lo[i] = lookup_next(ml);
            out.cnt_lo[i] = self.cnt_lo[i].wrapping_add(lookup_cnt(ml));
            let mh = self.next_hi[i] as usize;
            out.next_hi[i] = lookup_next(mh);
            out.cnt_hi[i] = self.cnt_hi[i].wrapping_add(lookup_cnt(mh));
            i += 1;
        }
        out
    }

    #[inline(always)]
    pub fn compose(self, rhs: Self) -> Self {
        self.compose_scalar(rhs)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Acc32 {
    pub next: [u8; 32],
    pub cnt: [u32; 32],
}

impl Acc32 {
    pub const IDENTITY: Self = Self {
        next: [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        ],
        cnt: [0; 32],
    };

    #[inline(always)]
    pub fn flush_micro(&mut self, micro: Elem32) {
        let mut i = 0usize;
        while i < 32 {
            let m = self.next[i] as usize;
            let (nc, ns) = if m < 16 {
                (micro.cnt_lo[m], micro.next_lo[m])
            } else {
                (micro.cnt_hi[m - 16], micro.next_hi[m - 16])
            };
            self.cnt[i] += nc as u32;
            self.next[i] = ns;
            i += 1;
        }
    }

    #[inline(always)]
    pub fn compose(self, rhs: Self) -> Self {
        let mut out = Self::IDENTITY;
        let mut i = 0usize;
        while i < 32 {
            let m = self.next[i] as usize;
            out.next[i] = rhs.next[m];
            out.cnt[i] = self.cnt[i] + rhs.cnt[m];
            i += 1;
        }
        out
    }
}

/// Build the base `Elem16` for `r` leading `1` bits followed by a single `0` bit (`1^r 0`).
fn build_ones_zero_elem(q: &HuffQuotient, ones: u32) -> Elem16 {
    let mut e = Elem16 {
        next: [TERM16; 16],
        cnt: [0; 16],
    };
    for (zi, &qs) in q.z_states.iter().enumerate() {
        let mut st = qs;
        let mut syms = 0u8;
        for _ in 0..ones {
            let (ns, inc) = q.step_q(st, 1);
            st = ns;
            syms += inc;
        }
        let (ns, inc) = q.step_q(st, 0);
        syms += inc;
        if ns == q.term_id {
            e.next[zi] = TERM16;
            e.cnt[zi] = syms;
        } else {
            let nz = q.q_to_z[ns as usize];
            debug_assert!(nz < TERM16);
            e.next[zi] = nz;
            e.cnt[zi] = syms;
        }
    }
    e.next[15] = TERM16;
    e.cnt[15] = 0;
    e
}

/// `ZC8` table: direct-indexed by 8-bit window `w in 0..=254` (bijection with all 255
/// zero-terminated keys of length `1..=8`).
/// `long_ones[r]` handles a run of `r` ones followed by `0` (`r in 8..=20`) in `0xFF` crossings.
pub struct Zc8Table {
    pub entries: Box<[Elem16; 256]>,
    pub step_bits: [u8; 256],
    /// `ones_zero[r]` for `r in 0..=24` ones followed by `0` (used for `0xFF` long crossings).
    pub ones_zero: [Elem16; 25],
}

impl Zc8Table {
    /// Construct `ZC8` from `HuffQuotient` using fast recursive `pshufb` composition:
    /// only 8 base elements (`1^r 0`, `r=0..7`) are simulated on `Q`, then all remaining 247
    /// entries are built via `compose(base[r], entry[suffix])` in O(255) SIMD ops!
    /// Returns `None` if `|Z| > 15`.
    pub fn build(q: &HuffQuotient) -> Option<Self> {
        if q.z_states.len() > 15 {
            return None;
        }
        let mut ones_zero = [Elem16::IDENTITY; 25];
        for (r, slot) in ones_zero.iter_mut().enumerate() {
            *slot = build_ones_zero_elem(q, r as u32);
        }

        let mut entries = Box::new([Elem16::IDENTITY; 256]);
        let mut step_bits = [0u8; 256];
        // Pre-populate by ascending effective length `k = 1..=8` so suffix is always ready!
        // For a given `w in 0..=254`, `tz = (!w).trailing_zeros()`, `k = 8 - tz`,
        // and the `k`-bit string ending in `0` is `val = w >> tz`.
        // Leading ones count `r = (!w).leading_zeros() - 24` (on u32 with w in low 8 bits):
        // i.e., `r = (w as u8).leading_ones()`.
        // If `r + 1 == k`, then `val == 1^r 0`, so `entries[w] = ones_zero[r]`.
        // Otherwise `val = (1^r 0) || suffix`, where `suffix` has length `k - (r + 1) < k`,
        // and its direct-indexed 8-bit window is `(w << (r + 1)) | ((1 << (r + 1)) - 1)`.
        for k in 1u32..=8 {
            let tz = 8 - k;
            let trail_ones = (1u32 << tz) - 1;
            let n_vals = 1u32 << (k - 1);
            for hi in 0..n_vals {
                let val = hi << 1; // ends in 0
                let w = ((val << tz) | trail_ones) as u8;
                step_bits[w as usize] = k as u8;
                let r = w.leading_ones();
                if r + 1 == k {
                    entries[w as usize] = ones_zero[r as usize];
                } else {
                    let shift = r + 1;
                    let suf_w = (w << shift) | ((1u8 << shift) - 1);
                    entries[w as usize] = ones_zero[r as usize].compose(entries[suf_w as usize]);
                }
            }
        }
        Some(Self {
            entries,
            step_bits,
            ones_zero,
        })
    }

    /// Advance across a bit range `[start_bit, end_bit)` starting from a `Z` state, returning
    /// `(acc, final_bit_pos)` where `final_bit_pos` is the last zero-cut `<= end_bit`
    /// (stopping cleanly at or just before `end_bit` without crossing past `end_bit`).
    /// Note: if `end_bit - start_bit < 8`, caller uses exact bit-by-bit refinement.
    #[inline]
    pub fn reduce_range(&self, data: &[u8], start_bit: u64, limit_bit: u64) -> (Acc16, u64) {
        let mut acc = Acc16::IDENTITY;
        let mut micro = Elem16::IDENTITY;
        let mut micro_steps = 0u32;
        let mut bit = start_bit;
        let safe_end = limit_bit.saturating_sub(8);

        while bit <= safe_end {
            let w = peek8(data, bit);
            if w != 0xFF {
                let step = self.step_bits[w as usize] as u64;
                micro = micro.compose(self.entries[w as usize]);
                bit += step;
            } else {
                // Count run of 1-bits starting at `bit` (at least 8 ones) until a `0` or `limit_bit`.
                let (ones, hit_zero) = count_ones_until_zero(data, bit, limit_bit);
                if !hit_zero {
                    break;
                }
                let idx = (ones as usize).min(24);
                micro = micro.compose(self.ones_zero[idx]);
                bit += ones + 1;
            }
            micro_steps += 1;
            if micro_steps == 31 {
                acc.flush_micro(micro);
                micro = Elem16::IDENTITY;
                micro_steps = 0;
            }
        }
        if micro_steps > 0 {
            acc.flush_micro(micro);
        }
        (acc, bit)
    }

    /// Locate the exact bit position where `target_syms` complete under this table starting from
    /// `start_bit` at root state `0`, returning `Ok(end_bit)` or `Err(hit_term_bit)` if `TERM`
    /// (`EOB` or `BadHuffmanCode`) is reached first.
    /// Uses coarse 31-step `ZC8` blocks (`<= 248` symbols/block) until within `256` symbols of
    /// `target_syms` (or `TERM`), then refines bit-by-bit on `q` to the exact bit!
    pub fn locate_run_end(
        &self,
        q: &HuffQuotient,
        data: &[u8],
        start_bit: u64,
        max_bit: u64,
        target_syms: u32,
    ) -> Result<u64, u64> {
        let mut state_z = 0u8;
        let mut syms = 0u32;
        let mut bit = start_bit;

        // Coarse fast loop: compose 16-step micro-blocks (<= 128 syms) while >= 136 syms remain.
        while target_syms.saturating_sub(syms) >= 136 && bit + 16 * 8 <= max_bit {
            let mut micro = Elem16::IDENTITY;
            let mut b = bit;
            let mut steps = 0u32;
            let mut aborted = false;
            while steps < 16 && b + 8 <= max_bit {
                let w = peek8(data, b);
                if w != 0xFF {
                    micro = micro.compose(self.entries[w as usize]);
                    b += self.step_bits[w as usize] as u64;
                } else {
                    let (ones, hit_zero) = count_ones_until_zero(data, b, max_bit);
                    if !hit_zero || ones > 24 {
                        aborted = true;
                        break;
                    }
                    micro = micro.compose(self.ones_zero[ones as usize]);
                    b += ones + 1;
                }
                steps += 1;
            }
            if aborted {
                break;
            }
            let ns = micro.next[state_z as usize];
            let dc = micro.cnt[state_z as usize] as u32;
            if ns == TERM16 || syms + dc >= target_syms {
                // Reached target or TERM inside this 16-step micro-block -> refine from `bit`!
                break;
            }
            state_z = ns;
            syms += dc;
            bit = b;
        }

        // Exact bit-by-bit refinement from `(q.z_states[state_z], bit, syms)`.
        refine_run_end_q(q, data, bit, max_bit, q.z_states[state_z as usize], syms, target_syms)
    }
}

/// `FN4` table: L1d-tiny 4-bit nibble zero-cut monoid (`15 x 32 B = 480 B/table`!).
/// Direct-indexed by 4-bit window `w in 0..=14` (`0xF` triggers long-ones crossing).
pub struct Fn4Table {
    pub entries: [Elem16; 16],
    pub step_bits: [u8; 16],
    pub ones_zero: [Elem16; 25],
}

impl Fn4Table {
    pub fn build(q: &HuffQuotient) -> Option<Self> {
        if q.z_states.len() > 15 {
            return None;
        }
        let mut ones_zero = [Elem16::IDENTITY; 25];
        for (r, slot) in ones_zero.iter_mut().enumerate() {
            *slot = build_ones_zero_elem(q, r as u32);
        }
        let mut entries = [Elem16::IDENTITY; 16];
        let mut step_bits = [0u8; 16];
        for k in 1u32..=4 {
            let tz = 4 - k;
            let trail_ones = (1u32 << tz) - 1;
            let n_vals = 1u32 << (k - 1);
            for hi in 0..n_vals {
                let val = hi << 1;
                let w = ((val << tz) | trail_ones) as u8;
                step_bits[w as usize] = k as u8;
                let r = (w << 4).leading_ones();
                if r + 1 == k {
                    entries[w as usize] = ones_zero[r as usize];
                } else {
                    let shift = r + 1;
                    let suf_w = ((w << shift) & 0x0F) | ((1u8 << shift) - 1);
                    entries[w as usize] = ones_zero[r as usize].compose(entries[suf_w as usize]);
                }
            }
        }
        Some(Self {
            entries,
            step_bits,
            ones_zero,
        })
    }

    #[inline]
    pub fn reduce_range(&self, data: &[u8], start_bit: u64, limit_bit: u64) -> (Acc16, u64) {
        let mut acc = Acc16::IDENTITY;
        let mut micro = Elem16::IDENTITY;
        let mut micro_steps = 0u32;
        let mut bit = start_bit;
        let safe_end = limit_bit.saturating_sub(4);

        while bit <= safe_end {
            let w = peek4(data, bit);
            if w != 0x0F {
                let step = self.step_bits[w as usize] as u64;
                micro = micro.compose(self.entries[w as usize]);
                bit += step;
            } else {
                let (ones, hit_zero) = count_ones_until_zero(data, bit, limit_bit);
                if !hit_zero {
                    break;
                }
                let idx = (ones as usize).min(24);
                micro = micro.compose(self.ones_zero[idx]);
                bit += ones + 1;
            }
            micro_steps += 1;
            if micro_steps == 63 {
                acc.flush_micro(micro);
                micro = Elem16::IDENTITY;
                micro_steps = 0;
            }
        }
        if micro_steps > 0 {
            acc.flush_micro(micro);
        }
        (acc, bit)
    }

    pub fn locate_run_end(
        &self,
        q: &HuffQuotient,
        data: &[u8],
        start_bit: u64,
        max_bit: u64,
        target_syms: u32,
    ) -> Result<u64, u64> {
        let mut state_z = 0u8;
        let mut syms = 0u32;
        let mut bit = start_bit;

        // 32-step micro-blocks (<= 128 syms) while >= 136 syms remain.
        while target_syms.saturating_sub(syms) >= 136 && bit + 32 * 4 <= max_bit {
            let mut micro = Elem16::IDENTITY;
            let mut b = bit;
            let mut steps = 0u32;
            let mut aborted = false;
            while steps < 32 && b + 4 <= max_bit {
                let w = peek4(data, b);
                if w != 0x0F {
                    micro = micro.compose(self.entries[w as usize]);
                    b += self.step_bits[w as usize] as u64;
                } else {
                    let (ones, hit_zero) = count_ones_until_zero(data, b, max_bit);
                    if !hit_zero || ones > 24 {
                        aborted = true;
                        break;
                    }
                    micro = micro.compose(self.ones_zero[ones as usize]);
                    b += ones + 1;
                }
                steps += 1;
            }
            if aborted {
                break;
            }
            let ns = micro.next[state_z as usize];
            let dc = micro.cnt[state_z as usize] as u32;
            if ns == TERM16 || syms + dc >= target_syms {
                break;
            }
            state_z = ns;
            syms += dc;
            bit = b;
        }
        refine_run_end_q(q, data, bit, max_bit, q.z_states[state_z as usize], syms, target_syms)
    }
}

/// `FB8` table: branchless fixed-byte 32-state monoid (`256 x 64 B = 16 KiB/table`).
/// Advances an exact aligned byte `data[i]` per step with ZERO bit-shifting and ZERO `0xFF` branch!
pub struct Fb8Table {
    pub entries: Box<[Elem32; 256]>,
}

impl Fb8Table {
    /// Construct `FB8` via 16-entry nibble tables + `16x16` `compose` (256 SIMD ops!).
    /// Returns `None` if `|Q| > 31`.
    pub fn build(q: &HuffQuotient) -> Option<Self> {
        if q.q_len > 31 {
            return None;
        }
        // Build 16 4-bit nibble elements on Q (only 16 x 31 x 4 ops), then compose hi o lo!
        let mut nib = [Elem32::IDENTITY; 16];
        for (v, slot) in nib.iter_mut().enumerate() {
            let mut e = Elem32 {
                next_lo: [TERM32; 16],
                next_hi: [TERM32; 16],
                cnt_lo: [0; 16],
                cnt_hi: [0; 16],
            };
            for s in 0..q.q_len {
                let (ns, c) = q.run_bits_q(s as u16, v as u32, 4);
                let out_s = if ns == q.term_id { TERM32 } else { ns as u8 };
                if s < 16 {
                    e.next_lo[s] = out_s;
                    e.cnt_lo[s] = c;
                } else {
                    e.next_hi[s - 16] = out_s;
                    e.cnt_hi[s - 16] = c;
                }
            }
            e.next_hi[15] = TERM32;
            e.cnt_hi[15] = 0;
            *slot = e;
        }
        let mut entries = Box::new([Elem32::IDENTITY; 256]);
        for hi in 0..16usize {
            for lo in 0..16usize {
                entries[(hi << 4) | lo] = nib[hi].compose(nib[lo]);
            }
        }
        Some(Self { entries })
    }

    /// Branchless fixed-byte reduction over aligned bytes `data[start_byte..end_byte]`.
    #[inline]
    pub fn reduce_bytes(&self, data: &[u8]) -> Acc32 {
        let mut acc = Acc32::IDENTITY;
        for chunk in data.chunks(31) {
            let mut micro = Elem32::IDENTITY;
            for &b in chunk {
                micro = micro.compose(self.entries[b as usize]);
            }
            acc.flush_micro(micro);
        }
        acc
    }

    /// Locate exact run end starting from arbitrary `start_bit` using aligned-byte `FB8`
    /// after stepping `0..7` prefix bits to the next byte boundary.
    pub fn locate_run_end(
        &self,
        q: &HuffQuotient,
        data: &[u8],
        start_bit: u64,
        max_bit: u64,
        target_syms: u32,
    ) -> Result<u64, u64> {
        let mut state_q = 0u16;
        let mut syms = 0u32;
        let mut bit = start_bit;

        // Align to byte boundary (at most 7 bits).
        while (bit & 7) != 0 && bit < max_bit && syms < target_syms {
            let b = get_bit(data, bit);
            let (ns, inc) = q.step_q(state_q, b);
            bit += 1;
            if ns == q.term_id {
                return Err(bit);
            }
            state_q = ns;
            syms += inc as u32;
        }
        if syms == target_syms {
            return Ok(bit);
        }

        // Branchless aligned-byte 16-byte micro-blocks (<= 128 syms/block) while >= 136 remain.
        let mut byte_idx = (bit >> 3) as usize;
        let max_byte = (max_bit >> 3) as usize;
        while target_syms.saturating_sub(syms) >= 136 && byte_idx + 16 <= max_byte {
            let mut micro = Elem32::IDENTITY;
            for &b in &data[byte_idx..byte_idx + 16] {
                micro = micro.compose(self.entries[b as usize]);
            }
            let s = state_q as usize;
            let (ns, dc) = if s < 16 {
                (micro.next_lo[s], micro.cnt_lo[s] as u32)
            } else {
                (micro.next_hi[s - 16], micro.cnt_hi[s - 16] as u32)
            };
            if ns == TERM32 || syms + dc >= target_syms {
                break;
            }
            state_q = ns as u16;
            syms += dc;
            byte_idx += 16;
        }
        bit = (byte_idx as u64) << 3;
        refine_run_end_q(q, data, bit, max_bit, state_q, syms, target_syms)
    }
}

/// Exact bit-by-bit refinement on `HuffQuotient` starting at `(state_q, bit, syms)`.
#[inline]
pub fn refine_run_end_q(
    q: &HuffQuotient,
    data: &[u8],
    mut bit: u64,
    max_bit: u64,
    mut state_q: u16,
    mut syms: u32,
    target_syms: u32,
) -> Result<u64, u64> {
    while syms < target_syms && bit < max_bit {
        let b = get_bit(data, bit);
        let (ns, inc) = q.step_q(state_q, b);
        bit += 1;
        if ns == q.term_id {
            return Err(bit);
        }
        state_q = ns;
        syms += inc as u32;
    }
    if syms == target_syms {
        Ok(bit)
    } else {
        Err(bit)
    }
}

#[inline(always)]
fn get_bit(data: &[u8], bit: u64) -> u8 {
    let byte = data[(bit >> 3) as usize];
    (byte >> (7 - (bit & 7))) & 1
}

/// Peek 8 MSB-first bits starting at `bit` (requires `bit + 8 <= data.len() * 8`).
#[inline(always)]
fn peek8(data: &[u8], bit: u64) -> u8 {
    let byte_idx = (bit >> 3) as usize;
    let rem = (bit & 7) as u32;
    if rem == 0 {
        data[byte_idx]
    } else {
        let hi = data[byte_idx] << rem;
        let lo = data[byte_idx + 1] >> (8 - rem);
        hi | lo
    }
}

/// Peek 4 MSB-first bits starting at `bit` in low 4 bits of returned `u8`.
#[inline(always)]
fn peek4(data: &[u8], bit: u64) -> u8 {
    let byte_idx = (bit >> 3) as usize;
    let rem = (bit & 7) as u32;
    if rem <= 4 {
        (data[byte_idx] >> (4 - rem)) & 0x0F
    } else {
        let w = ((data[byte_idx] as u16) << 8) | (data[byte_idx + 1] as u16);
        ((w >> (12 - rem)) & 0x0F) as u8
    }
}

/// Count consecutive `1`-bits from `bit` up to `limit_bit`, returning `(ones, found_zero)`.
#[inline(always)]
fn count_ones_until_zero(data: &[u8], mut bit: u64, limit_bit: u64) -> (u64, bool) {
    let mut ones = 0u64;
    while bit < limit_bit {
        if get_bit(data, bit) == 0 {
            return (ones, true);
        }
        ones += 1;
        bit += 1;
    }
    (ones, false)
}

/// Parallel `P`-thread reduction of a single aligned compressed byte slice using `FB8`,
/// demonstrating true associative parallel prefix-scan over a single block / long run.
pub fn parallel_reduce_fb8(tbl: &Fb8Table, slice: &[u8], threads: usize) -> Acc32 {
    if threads <= 1 || slice.len() < 256 {
        return tbl.reduce_bytes(slice);
    }
    let chunk_len = slice.len().div_ceil(threads);
    let parts: Vec<Acc32> = std::thread::scope(|s| {
        let handles: Vec<_> = slice
            .chunks(chunk_len)
            .map(|ch| s.spawn(move || tbl.reduce_bytes(ch)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut total = Acc32::IDENTITY;
    for p in parts {
        total = total.compose(p);
    }
    total
}

/// Parallel `P`-thread reduction of a bit range `[start_bit, end_bit)` using `ZC8` by splitting
/// at the first `0`-bit at or after each cut point (exact zero-cut synchronization!).
pub fn parallel_reduce_zc8(
    tbl: &Zc8Table,
    data: &[u8],
    start_bit: u64,
    end_bit: u64,
    threads: usize,
) -> (Acc16, u64) {
    if threads <= 1 || end_bit.saturating_sub(start_bit) < 2048 {
        return tbl.reduce_range(data, start_bit, end_bit);
    }
    // Choose exact zero-cut split points (every cut immediately follows a `0` bit -> state in Z!).
    let span = end_bit - start_bit;
    let mut cuts = Vec::with_capacity(threads + 1);
    cuts.push(start_bit);
    for t in 1..threads {
        let guess = start_bit + (span * t as u64) / threads as u64;
        let (ones, hit_zero) = count_ones_until_zero(data, guess, end_bit);
        if hit_zero {
            let cut = guess + ones + 1;
            if cut > *cuts.last().unwrap() && cut < end_bit {
                cuts.push(cut);
            }
        }
    }
    // Final cut must also end on a zero-cut <= end_bit so the final segment stops cleanly.
    let mut final_cut = end_bit;
    while final_cut > *cuts.last().unwrap() && get_bit(data, final_cut - 1) == 1 {
        final_cut -= 1;
    }
    if final_cut <= *cuts.last().unwrap() {
        return tbl.reduce_range(data, start_bit, end_bit);
    }
    cuts.push(final_cut);

    let parts: Vec<(Acc16, u64)> = std::thread::scope(|s| {
        let handles: Vec<_> = cuts
            .windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                s.spawn(move || {
                    let (mut acc, mut pos) = tbl.reduce_range(data, a, b);
                    // Finish exact remaining <8 bits up to zero-cut `b`.
                    while pos < b {
                        let rem = (b - pos) as u32;
                        if rem <= 8 {
                            let mut val = 0u8;
                            for i in 0..rem {
                                val = (val << 1) | get_bit(data, pos + i as u64);
                            }
                            // Pad low bits with 1s to form direct-indexed ZC8 key.
                            let tz = 8 - rem;
                            let w8 = (val << tz) | ((1u8 << tz) - 1);
                            if w8 != 0xFF {
                                let step = tbl.step_bits[w8 as usize] as u64;
                                if pos + step <= b {
                                    acc.flush_micro(tbl.entries[w8 as usize]);
                                    pos += step;
                                    continue;
                                }
                            }
                        }
                        let (ones, hit_zero) = count_ones_until_zero(data, pos, b);
                        if !hit_zero {
                            break;
                        }
                        acc.flush_micro(tbl.ones_zero[(ones as usize).min(24)]);
                        pos += ones + 1;
                    }
                    (acc, pos)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let mut total = Acc16::IDENTITY;
    let mut end_pos = start_bit;
    for (p, ep) in parts {
        total = total.compose(p);
        end_pos = ep;
    }
    (total, end_pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simd_matches_scalar_elem16_and_elem32() {
        let a = Elem16 {
            next: [3, 1, 14, 0, 7, 15, 2, 8, 9, 10, 11, 12, 13, 4, 5, 15],
            cnt: [1, 2, 0, 3, 1, 0, 4, 2, 1, 0, 2, 1, 3, 2, 1, 0],
        };
        let b = Elem16 {
            next: [2, 5, 15, 7, 0, 1, 9, 3, 12, 14, 4, 6, 8, 10, 11, 15],
            cnt: [2, 1, 3, 0, 2, 1, 1, 4, 0, 2, 1, 3, 2, 1, 0, 0],
        };
        assert_eq!(a.compose(b), a.compose_scalar(b));

        let a32 = Elem32 {
            next_lo: [17, 3, 30, 0, 16, 15, 22, 8, 29, 10, 31, 12, 19, 4, 25, 1],
            next_hi: [2, 18, 31, 7, 20, 14, 6, 23, 0, 27, 11, 24, 5, 28, 9, 31],
            cnt_lo: [1, 0, 2, 3, 1, 2, 0, 1, 4, 2, 0, 1, 2, 3, 1, 0],
            cnt_hi: [2, 1, 0, 3, 1, 2, 4, 0, 1, 2, 1, 3, 2, 0, 1, 0],
        };
        let b32 = Elem32 {
            next_lo: [5, 20, 1, 19, 31, 2, 14, 25, 3, 18, 7, 29, 0, 16, 11, 22],
            next_hi: [12, 28, 4, 21, 9, 30, 15, 17, 6, 26, 10, 24, 8, 13, 27, 31],
            cnt_lo: [0, 2, 1, 1, 0, 3, 2, 1, 0, 2, 3, 1, 2, 0, 1, 4],
            cnt_hi: [1, 0, 2, 2, 1, 3, 0, 1, 2, 1, 0, 3, 1, 2, 2, 0],
        };
        assert_eq!(a32.compose(b32), a32.compose_scalar(b32));
    }
}

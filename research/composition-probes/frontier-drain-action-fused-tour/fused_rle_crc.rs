//! Exact sequential RLE1 + CRC-32/BZIP2 fused emission consumer and GF(2) LONG-word action monoid.
//!
//! Two compile-time-specialized consumers sharing one exact RLE1 finite-state machine:
//! - `MONOID = false` (`StripeFused`): writes raw bytes directly into `out` in `STRIPE = 8 KiB`
//!   L1d-hot stripes, running existing AVX2 `rle::find_runs` and PCLMULQDQ `crc::update_with`
//!   immediately from L1d (zero extra pass over the 900 KiB block, zero out-of-order stitching).
//! - `MONOID = true` (`ActionMonoid`): precompiles each `LONG` (`>= 16 B`) dictionary word into
//!   `(rle_clean, seam_sig, word_crc, crc_shift)` so clean seam-safe `LONG` visits copy bytes once
//!   and update CRC-32 in O(1) via exact 4-way parallel GF(2) multiplication modulo `0x04C11DB7`.

#![forbid(unsafe_code)]
#![allow(dead_code)]

use crate::crc::{self, POLY};
use crate::rle::{self, Run};
use crate::{ErrorKind, Kernels};

/// L1d-hot stripe size for fused `find_runs` + `crc::update_with` (`8 KiB` = 1/4 of 32 KiB L1d).
pub const STRIPE: usize = 8 * 1024;

/// Single-byte CRC-32/BZIP2 lookup table `T0[b] = b * x^32 mod P` (1 KiB).
const fn make_t0() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 {
                (c << 1) ^ POLY
            } else {
                c << 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static T0: [u32; 256] = make_t0();

/// Multiply polynomial `a` by `x` modulo `P = x^32 + POLY` (MSB-first).
#[inline(always)]
const fn mul_x(a: u32) -> u32 {
    let hi = ((a as i32) >> 31) as u32;
    (a << 1) ^ (hi & POLY)
}

/// Multiply polynomial `a` by `x^8` modulo `P` using one table lookup.
#[inline(always)]
fn mul_x8(a: u32) -> u32 {
    (a << 8) ^ T0[(a >> 24) as usize]
}

/// Const-eval GF(2) multiply `a * b mod P` (used only at compile time to build shift tables).
const fn gf2_mul_const(a: u32, mut b: u32) -> u32 {
    let mut res = 0u32;
    let mut cur = a;
    while b != 0 {
        if (b & 1) != 0 {
            res ^= cur;
        }
        cur = mul_x(cur);
        b >>= 1;
    }
    res
}

/// Precomputed `x^(8 * L) mod P` for `L = 0..256` (1 KiB, covers >95% of LONG words in 1 lookup).
const fn make_xpow8_small() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut cur = 1u32;
    let x8 = {
        let mut v = 1u32;
        let mut k = 0;
        while k < 8 {
            v = mul_x(v);
            k += 1;
        }
        v
    };
    let mut i = 0;
    while i < 256 {
        t[i] = cur;
        cur = gf2_mul_const(cur, x8);
        i += 1;
    }
    t
}

/// Precomputed `x^(8 * 2^k) mod P` for `k = 0..20` (covers lengths up to `1 MiB`).
const fn make_xpow8_pow2() -> [u32; 20] {
    let mut t = [0u32; 20];
    let mut cur = 1u32;
    let mut k = 0;
    while k < 8 {
        cur = mul_x(cur);
        k += 1;
    }
    let mut i = 0;
    while i < 20 {
        t[i] = cur;
        cur = gf2_mul_const(cur, cur);
        i += 1;
    }
    t
}

static XPOW8_SMALL: [u32; 256] = make_xpow8_small();
static XPOW8_POW2: [u32; 20] = make_xpow8_pow2();

/// Exact 4-way parallel branchless GF(2) polynomial multiplication `a * b mod P` (8 serial steps).
///
/// Decomposes `b = b0 + b1*x^8 + b2*x^16 + b3*x^24` and runs four independent 8-step chains
/// over `(a, a*x^8, a*x^16, a*x^24) mod P`.
#[inline(always)]
pub fn gf2_mul_mod_p(a: u32, b: u32) -> u32 {
    let mut c0 = a;
    let mut c1 = mul_x8(c0);
    let mut c2 = mul_x8(c1);
    let mut c3 = mul_x8(c2);

    let b0 = b & 0xFF;
    let b1 = (b >> 8) & 0xFF;
    let b2 = (b >> 16) & 0xFF;
    let b3 = b >> 24;

    let (mut r0, mut r1, mut r2, mut r3) = (0u32, 0u32, 0u32, 0u32);
    let mut i = 0u32;
    while i < 8 {
        r0 ^= c0 & 0u32.wrapping_sub((b0 >> i) & 1);
        r1 ^= c1 & 0u32.wrapping_sub((b1 >> i) & 1);
        r2 ^= c2 & 0u32.wrapping_sub((b2 >> i) & 1);
        r3 ^= c3 & 0u32.wrapping_sub((b3 >> i) & 1);
        c0 = mul_x(c0);
        c1 = mul_x(c1);
        c2 = mul_x(c2);
        c3 = mul_x(c3);
        i += 1;
    }
    (r0 ^ r1) ^ (r2 ^ r3)
}

/// Exact `x^(8 * len) mod P` for any `len < 2^20`.
#[inline]
pub fn crc_shift(len: usize) -> u32 {
    if len < 256 {
        return XPOW8_SMALL[len];
    }
    let mut acc = XPOW8_SMALL[len & 0xFF];
    let mut rem = len >> 8;
    let mut bit = 8usize;
    while rem != 0 {
        if (rem & 1) != 0 {
            acc = gf2_mul_mod_p(acc, XPOW8_POW2[bit]);
        }
        rem >>= 1;
        bit += 1;
    }
    acc
}

/// Precompiled `RLE1 x CRC32` monoid action for one dictionary word (16 bytes, cache-friendly).
#[derive(Clone, Copy, Default, Debug)]
pub struct LongAction {
    /// Raw CRC-32 polynomial remainder `crc::update_with(0, word, k)`.
    pub word_crc: u32,
    /// `x^(8 * word.len()) mod P` (`0` if `!clean` or not a `LONG` word).
    pub crc_shift: u32,
    /// First byte of the word.
    pub head_byte: u8,
    /// Leading run length of `head_byte` (`1..=3` when `clean`).
    pub head_run: u8,
    /// Last byte of the word.
    pub tail_byte: u8,
    /// Trailing run length of `tail_byte` (`1..=3` when `clean`).
    pub tail_run: u8,
    /// `1` iff `word.len() >= 16` and `word` contains no 4 consecutive identical bytes.
    pub clean: u8,
    pub _pad: [u8; 3],
}

/// Compile a `LONG` (`len >= 16`) word into its `LongAction` + exact `word_crc` in one pass.
///
/// The returned `word_crc` is identical to `crc::update_with(0, word, k)` regardless of `clean`,
/// so `ActionFlat` can reuse it directly as a zero-extra-cost `LONG` deduplication hash.
#[inline]
pub fn compile_long_action(word: &[u8], k: Kernels, need_action: bool) -> (u32, LongAction) {
    let word_crc = crc::update_with(0, word, k);
    if !need_action || word.len() < 16 {
        return (word_crc, LongAction::default());
    }
    // Single linear scan checking for any 4 consecutive equal bytes + boundary runs.
    let head_byte = word[0];
    let mut head_run = 1usize;
    while head_run < word.len() && head_run < 4 && word[head_run] == head_byte {
        head_run += 1;
    }
    let mut clean = head_run < 4;
    if clean {
        let mut prev = word[0];
        let mut run = 1u32;
        for &b in &word[1..] {
            if b == prev {
                run += 1;
                if run == 4 {
                    clean = false;
                    break;
                }
            } else {
                prev = b;
                run = 1;
            }
        }
    }
    if !clean {
        return (
            word_crc,
            LongAction {
                word_crc,
                crc_shift: 0,
                head_byte: 0,
                head_run: 0,
                tail_byte: 0,
                tail_run: 0,
                clean: 0,
                _pad: [0; 3],
            },
        );
    }
    let last = word[word.len() - 1];
    let mut tail_run = 1u8;
    while (tail_run as usize) < word.len()
        && tail_run < 4
        && word[word.len() - 1 - tail_run as usize] == last
    {
        tail_run += 1;
    }
    // Since word.len() >= 16 and clean, tail_run is strictly 1..=3.
    let shift = crc_shift(word.len());
    (
        word_crc,
        LongAction {
            word_crc,
            crc_shift: shift,
            head_byte,
            head_run: head_run as u8,
            tail_byte: last,
            tail_run,
            clean: 1,
            _pad: [0; 3],
        },
    )
}

/// Reusable scratch for fused sequential `Spell -> RLE1 + CRC32` emission (`<= 12 KiB` total).
#[derive(Default)]
pub struct FusedScratch {
    /// Small staging copy used ONLY on rare stripes that contain an RLE1 run (`<= ~9 KiB`).
    tmp_stripe: Vec<u8>,
    /// Reusable run list for `rle::find_runs` on L1-hot `8 KiB` stripes.
    runs: Vec<Run>,
    /// Per-code precompiled `LongAction` table (`<= ~4k * 16 B = 64 KiB` only when `MONOID`).
    pub actions: Vec<LongAction>,
    /// Telemetry counters for the current block (accumulated into global atomics on completion).
    pub monoid_hits: usize,
    pub monoid_misses: usize,
    pub clean_stripes: usize,
    pub dirty_stripes: usize,
}

impl FusedScratch {
    pub fn capacity_bytes(&self) -> usize {
        self.tmp_stripe.capacity()
            + self.runs.capacity() * std::mem::size_of::<Run>()
            + self.actions.capacity() * std::mem::size_of::<LongAction>()
    }
}

/// Sequential fused RLE1 + CRC-32 emitter appending final decoded bytes directly into `out`.
pub struct FusedEmitter<'a, const MONOID: bool> {
    out: &'a mut Vec<u8>,
    scratch: &'a mut FusedScratch,
    kernels: Kernels,
    /// Starting length of `out` on entry (preserved for `decode_block` append semantics).
    base: usize,
    /// Next raw/emitted write cursor in `out` (always `<= out.len() - 16` while spelling).
    d: usize,
    /// Start offset in `out` of the current unflushed raw stripe (`stripe_start <= d`).
    stripe_start: usize,
    /// Total raw BWT bytes consumed so far (checked against `n`).
    raw_bytes: usize,
    /// Expected total raw BWT bytes (`n`).
    n: usize,
    /// Running CRC-32/BZIP2 register (initialized to `!0`).
    crc_reg: u32,
    /// Exact RLE1 FSM state at `stripe_start`: last raw byte and consecutive count (`0..=4`).
    prev: u8,
    run: u8,
    /// Set if raw byte count overflows `n` (triggers clean fallback).
    pub overflow: bool,
}

impl<'a, const MONOID: bool> FusedEmitter<'a, MONOID> {
    pub fn new(
        out: &'a mut Vec<u8>,
        scratch: &'a mut FusedScratch,
        n: usize,
        kernels: Kernels,
    ) -> Self {
        let base = out.len();
        // Reserve `n + n/16 + 64` (matching worker fresh buffer) plus 16-byte inline slack.
        let init_len = base + n + n / 16 + 80;
        if out.capacity() < init_len {
            out.reserve(init_len - out.capacity());
        }
        out.resize(init_len, 0);
        scratch.monoid_hits = 0;
        scratch.monoid_misses = 0;
        scratch.clean_stripes = 0;
        scratch.dirty_stripes = 0;
        Self {
            out,
            scratch,
            kernels,
            base,
            d: base,
            stripe_start: base,
            raw_bytes: 0,
            n,
            crc_reg: !0u32,
            prev: 0,
            run: 0,
            overflow: false,
        }
    }

    #[inline(always)]
    fn ensure_room(&mut self, need: usize) {
        let req = self.d + need + 16;
        if req > self.out.len() {
            self.grow_out(req);
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_out(&mut self, req: usize) {
        let new_len = req.max(self.out.len() + (self.out.len() >> 2) + 4096);
        self.out.resize(new_len, 0);
    }

    /// Emit one short word (`1..=15` bytes) from `slot` directly into the current L1d-hot stripe.
    #[inline(always)]
    pub fn push_short(&mut self, slot: &[u8; 16], len: usize) {
        self.raw_bytes += len;
        if self.raw_bytes > self.n {
            self.overflow = true;
            return;
        }
        self.ensure_room(16);
        self.out[self.d..self.d + 16].copy_from_slice(slot);
        self.d += len;
        if self.d - self.stripe_start >= STRIPE {
            self.flush_stripe();
        }
    }

    /// Emit one `LONG` (`>= 16` bytes) word `word` (with optional trailing `extra_byte` if `FLAT_LONG`).
    #[inline(always)]
    pub fn push_long(&mut self, code: usize, word: &[u8], extra_byte: Option<u8>) {
        let extra = usize::from(extra_byte.is_some());
        let wlen = word.len() + extra;
        self.raw_bytes += wlen;
        if self.raw_bytes > self.n {
            self.overflow = true;
            return;
        }
        if MONOID && extra == 0 {
            let act = self.scratch.actions[code];
            if self.d > self.stripe_start {
                self.flush_stripe();
            }
            if act.clean != 0
                && self.run != 4
                && (self.run == 0
                    || self.prev != act.head_byte
                    || self.run + act.head_run < 4)
            {
                self.ensure_room(wlen);
                self.out[self.d..self.d + wlen].copy_from_slice(word);
                self.crc_reg = gf2_mul_mod_p(self.crc_reg, act.crc_shift) ^ act.word_crc;
                self.prev = act.tail_byte;
                self.run = act.tail_run;
                self.d += wlen;
                self.stripe_start = self.d;
                self.scratch.monoid_hits += 1;
                return;
            }
            self.scratch.monoid_misses += 1;
            self.emit_rle_slow_slice(word);
            return;
        }
        // StripeFused path: append directly to current stripe and flush once >= STRIPE.
        self.ensure_room(wlen);
        self.out[self.d..self.d + word.len()].copy_from_slice(word);
        if let Some(b) = extra_byte {
            self.out[self.d + word.len()] = b;
        }
        self.d += wlen;
        if self.d - self.stripe_start >= STRIPE {
            self.flush_stripe();
        }
    }

    /// Flush the pending raw stripe `out[stripe_start..d]` through RLE1 + CRC32 while hot in L1d.
    #[inline(never)]
    pub fn flush_stripe(&mut self) {
        if self.d == self.stripe_start {
            return;
        }
        let s = self.stripe_start;
        let e = self.d;
        let len = e - s;
        // 1. Check left seam against `(self.prev, self.run)`.
        let left_clean = if self.run == 4 {
            false
        } else if self.run > 0 {
            let need = (4 - self.run) as usize;
            let check = need.min(len);
            let mut same = 0usize;
            while same < check && self.out[s + same] == self.prev {
                same += 1;
            }
            (self.run as usize + same) < 4
        } else {
            true
        };

        if left_clean {
            self.scratch.runs.clear();
            let raw = &self.out[s..e];
            if rle::find_runs_pub(raw, &mut self.scratch.runs, self.kernels).is_ok()
                && self.scratch.runs.is_empty()
            {
                // Clean stripe fast path: zero copy, L1d-hot hardware CRC-32!
                self.crc_reg = crc::update_with(self.crc_reg, raw, self.kernels);
                let last = raw[len - 1];
                let mut trail = 1usize;
                while trail < len && trail < 4 && raw[len - 1 - trail] == last {
                    trail += 1;
                }
                if trail == len && self.run > 0 && self.prev == last {
                    self.run += trail as u8;
                } else {
                    self.prev = last;
                    self.run = trail as u8;
                }
                self.stripe_start = e;
                self.scratch.clean_stripes += 1;
                return;
            }
        }

        // Rare dirty stripe: copy only this ~8 KiB stripe to `tmp_stripe`, decode RLE1 into `out`.
        self.scratch.dirty_stripes += 1;
        self.scratch.tmp_stripe.clear();
        self.scratch.tmp_stripe.extend_from_slice(&self.out[s..e]);
        self.d = s;
        let tmp_len = self.scratch.tmp_stripe.len();
        self.decode_tmp_stripe(tmp_len);
    }

    #[cold]
    #[inline(never)]
    fn decode_tmp_stripe(&mut self, tmp_len: usize) {
        let start = self.d;
        let mut idx = 0usize;
        while idx < tmp_len {
            let b = self.scratch.tmp_stripe[idx];
            idx += 1;
            if self.run == 4 {
                let extra = usize::from(b);
                if extra > 0 {
                    self.ensure_room(extra);
                    self.out[self.d..self.d + extra].fill(self.prev);
                    self.d += extra;
                }
                self.run = 0;
            } else if self.run > 0 && b == self.prev {
                self.ensure_room(1);
                self.out[self.d] = b;
                self.d += 1;
                self.run += 1;
            } else {
                self.ensure_room(1);
                self.out[self.d] = b;
                self.d += 1;
                self.prev = b;
                self.run = 1;
            }
        }
        if self.d > start {
            self.crc_reg = crc::update_with(self.crc_reg, &self.out[start..self.d], self.kernels);
        }
        self.stripe_start = self.d;
    }

    #[cold]
    #[inline(never)]
    fn emit_rle_slow_slice(&mut self, raw: &[u8]) {
        let start = self.d;
        for &b in raw {
            if self.run == 4 {
                let extra = usize::from(b);
                if extra > 0 {
                    self.ensure_room(extra);
                    self.out[self.d..self.d + extra].fill(self.prev);
                    self.d += extra;
                }
                self.run = 0;
            } else if self.run > 0 && b == self.prev {
                self.ensure_room(1);
                self.out[self.d] = b;
                self.d += 1;
                self.run += 1;
            } else {
                self.ensure_room(1);
                self.out[self.d] = b;
                self.d += 1;
                self.prev = b;
                self.run = 1;
            }
        }
        if self.d > start {
            self.crc_reg = crc::update_with(self.crc_reg, &self.out[start..self.d], self.kernels);
        }
        self.stripe_start = self.d;
    }

    /// Abort mid-block (e.g., multi-cycle / corrupt graph fallback), restoring `out` to `base`.
    pub fn abort(self) {
        self.out.truncate(self.base);
    }

    /// Finalize the block after all `m` visits have been emitted.
    /// Returns `None` if raw byte count != `n` (restoring `out` to `base` so caller falls back cleanly),
    /// or `Some(Err(UnexpectedEof))` on truncated trailing RLE1 run, or `Some(Ok(crc32))`.
    pub fn finish(mut self) -> Option<Result<u32, ErrorKind>> {
        if self.overflow || self.raw_bytes != self.n {
            self.out.truncate(self.base);
            return None;
        }
        self.flush_stripe();
        self.out.truncate(self.d);
        if self.run == 4 {
            return Some(Err(ErrorKind::RunUnfinished));
        }
        Some(Ok(!self.crc_reg))
    }
}

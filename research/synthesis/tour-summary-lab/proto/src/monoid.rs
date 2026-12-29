//! Exact RLE1 compositional summaries (`Hybrid(QF4 | TwoTrackNF)`, `TwoTrackNF`, `FiveCase`),
//! O(1) lossless promotion, O(log q) periodic powering, GF(2) CRC-32/BZIP2 shift-combine,
//! and L1/L2-hot speculative SIMD settle + head repair.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]
#![allow(dead_code)]

use mibz2::{crc, rle, Kernels};

/// Encoded RLE1 automaton state (1,025 reachable states):
/// - `0` = `Idle`
/// - `1 + (byte as u16) * 4 + (run_len - 1)` for `(byte, run_len)` with `run_len in 1..=4`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct RleState(pub u16);

impl RleState {
    pub const IDLE: Self = Self(0);

    #[inline(always)]
    pub const fn run(byte: u8, k: u8) -> Self {
        debug_assert!(k >= 1 && k <= 4);
        Self(1 + (byte as u16) * 4 + (k as u16 - 1))
    }

    #[inline(always)]
    pub const fn is_idle(self) -> bool {
        self.0 == 0
    }

    #[inline(always)]
    pub const fn is_pending(self) -> bool {
        self.0 != 0 && ((self.0 - 1) & 3) == 3
    }

    #[inline(always)]
    pub const fn decode(self) -> Option<(u8, u8)> {
        if self.0 == 0 {
            None
        } else {
            let v = self.0 - 1;
            Some(((v >> 2) as u8, ((v & 3) as u8) + 1))
        }
    }

    /// Single-byte eager RLE1 transition: returns `(next_state, emitted_len)`.
    #[inline(always)]
    pub const fn step(self, x: u8) -> (Self, u32) {
        if self.0 == 0 {
            (Self::run(x, 1), 1)
        } else {
            let v = self.0 - 1;
            let c = (v >> 2) as u8;
            let k = (v & 3) as u8 + 1;
            if k == 4 {
                (Self::IDLE, x as u32)
            } else if x == c {
                (Self::run(c, k + 1), 1)
            } else {
                (Self::run(x, 1), 1)
            }
        }
    }

    /// Classify an incoming state into one of the 5 entering cases for a segment starting with `first_b`.
    #[inline(always)]
    pub const fn classify(self, first_b: u8) -> u8 {
        if self.0 == 0 {
            0
        } else {
            let v = self.0 - 1;
            let c = (v >> 2) as u8;
            let k = (v & 3) as u8 + 1;
            if k == 4 {
                4
            } else if c == first_b {
                k // 1, 2, or 3
            } else {
                0
            }
        }
    }
}

/// Exact `TwoTrackNF` summary (`cut-cocycle-decoder`), fair `u32`-aligned 16-byte layout.
///
/// Represents either:
/// - Empty (`tag == 0`)
/// - Single homogeneous run `head_b^n_len` (`tag == 1`)
/// - Break form `head_b^m d v` (`tag == 2`): `m5 = m % 5`, `a_state`, `b_state`, `n_len = N`, `d_delta = D`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct TwoTrackNF {
    pub tag: u8,     // 0 = empty, 1 = single run, 2 = break
    pub head_b: u8,  // first byte
    pub m5: u8,      // m % 5 (for tag == 2)
    pub _pad: u8,
    pub a_state: RleState,
    pub b_state: RleState,
    pub n_len: u32,  // m (if tag == 1) or N (if tag == 2)
    pub d_delta: i32, // D = (d - 1) + L_B(v) - L_A(v) (if tag == 2)
}

const _: () = assert!(std::mem::size_of::<TwoTrackNF>() == 16);

impl TwoTrackNF {
    pub const EMPTY: Self = Self {
        tag: 0,
        head_b: 0,
        m5: 0,
        _pad: 0,
        a_state: RleState::IDLE,
        b_state: RleState::IDLE,
        n_len: 0,
        d_delta: 0,
    };

    #[inline(always)]
    pub const fn single_run(b: u8, m: u32) -> Self {
        Self {
            tag: 1,
            head_b: b,
            m5: 0,
            _pad: 0,
            a_state: RleState::IDLE,
            b_state: RleState::IDLE,
            n_len: m,
            d_delta: 0,
        }
    }

    #[inline(always)]
    pub const fn break_form(
        b: u8,
        m5: u8,
        a_state: RleState,
        b_state: RleState,
        n_len: u32,
        d_delta: i32,
    ) -> Self {
        Self {
            tag: 2,
            head_b: b,
            m5,
            _pad: 0,
            a_state,
            b_state,
            n_len,
            d_delta,
        }
    }

    /// Evaluate exact `(exit_state, emitted_len)` from any of the 1,025 entering states.
    #[inline(always)]
    pub const fn eval(&self, st: RleState) -> (RleState, u32) {
        if self.tag == 0 {
            return (st, 0);
        }
        let b = self.head_b;
        let case = st.classify(b) as u32;
        if self.tag == 1 {
            let m = self.n_len;
            let phase = (case + m) % 5;
            let exit = if phase == 0 {
                RleState::IDLE
            } else {
                RleState::run(b, phase as u8)
            };
            let q = (m + case) / 5;
            let len = (m as i64 + (b as i64 - 1) * q as i64) as u32;
            (exit, len)
        } else {
            const I_STAR_LUT: [u32; 5] = [4, 3, 2, 1, 0];
            let m5 = self.m5 as u32;
            let i_star = I_STAR_LUT[m5 as usize];
            let eps = if m5 + case >= 5 { b as i64 - 1 } else { 0 };
            let delta = if case == i_star {
                self.d_delta as i64
            } else {
                0
            };
            let len = (self.n_len as i64 + eps + delta) as u32;
            let exit = if case == i_star {
                self.b_state
            } else {
                self.a_state
            };
            (exit, len)
        }
    }

    /// Exact O(1) monoid composition (`cutglue.py:nf_compose`).
    #[inline]
    pub const fn compose(&self, rhs: &Self) -> Self {
        if self.tag == 0 {
            return *rhs;
        }
        if rhs.tag == 0 {
            return *self;
        }
        if self.tag == 1 {
            let b = self.head_b;
            let m1 = self.n_len;
            if rhs.tag == 1 {
                if rhs.head_b == b {
                    return Self::single_run(b, m1 + rhs.n_len);
                } else {
                    // Break happens at first byte of rhs (d = rhs.head_b)
                    let (sa, la) = rhs.eval(RleState::IDLE);
                    let (sb, lb) = rhs.eval(RleState::run(b, 4));
                    let head_base = (m1 as i64 + (b as i64 - 1) * (m1 / 5) as i64) as i64;
                    let n_len = (head_base + la as i64) as u32;
                    let d_delta = (lb as i64 - la as i64) as i32;
                    return Self::break_form(b, (m1 % 5) as u8, sa, sb, n_len, d_delta);
                }
            } else {
                // self = run(b, m1), rhs = brk(b2, m2_5, a2, b2_st, n2, d2)
                if rhs.head_b == b {
                    let m5_new = ((m1 + rhs.m5 as u32) % 5) as u8;
                    let carry_q = (m1 + rhs.m5 as u32) / 5;
                    let extra = (m1 as i64 + (b as i64 - 1) * carry_q as i64) as i64;
                    let n_len = (rhs.n_len as i64 + extra) as u32;
                    return Self::break_form(
                        b,
                        m5_new,
                        rhs.a_state,
                        rhs.b_state,
                        n_len,
                        rhs.d_delta,
                    );
                } else {
                    let (sa, la) = rhs.eval(RleState::IDLE);
                    let (sb, lb) = rhs.eval(RleState::run(b, 4));
                    let head_base = (m1 as i64 + (b as i64 - 1) * (m1 / 5) as i64) as i64;
                    let n_len = (head_base + la as i64) as u32;
                    let d_delta = (lb as i64 - la as i64) as i32;
                    return Self::break_form(b, (m1 % 5) as u8, sa, sb, n_len, d_delta);
                }
            }
        } else {
            // self is break form; evaluate rhs at self.a_state and self.b_state
            let (sa, la) = rhs.eval(self.a_state);
            let (sb, lb) = rhs.eval(self.b_state);
            let n_len = self.n_len + la;
            let d_delta = self.d_delta + (lb as i64 - la as i64) as i32;
            Self::break_form(self.head_b, self.m5, sa, sb, n_len, d_delta)
        }
    }

    /// Build `TwoTrackNF` directly from a byte slice (single pass once tracks synchronize at `sigma`).
    /// Also returns `(sigma_index, idle_exit_state, idle_out_len)`.
    #[inline]
    pub fn from_bytes_with_sigma(bytes: &[u8]) -> (Self, usize, RleState, u32) {
        if bytes.is_empty() {
            return (Self::EMPTY, 0, RleState::IDLE, 0);
        }
        let b = bytes[0];
        let mut m = 1usize;
        while m < bytes.len() && bytes[m] == b {
            m += 1;
        }
        if m == bytes.len() {
            let nf = Self::single_run(b, m as u32);
            let (st, len) = nf.eval(RleState::IDLE);
            return (nf, bytes.len(), st, len);
        }
        let d = bytes[m];
        let mut sa = RleState::run(d, 1);
        let mut sb = RleState::IDLE;
        let mut la: i64 = 0;
        let mut lb: i64 = 0;
        let mut i = m + 1;
        // Run both tracks ONLY until they merge (typically 1..4 bytes after break!).
        while i < bytes.len() && sa != sb {
            let x = bytes[i];
            let (na, da) = sa.step(x);
            let (nb, db) = sb.step(x);
            sa = na;
            sb = nb;
            la += da as i64;
            lb += db as i64;
            i += 1;
        }
        let sigma = i;
        // After synchronization (sa == sb), both tracks emit identically!
        if sa == sb {
            while i < bytes.len() {
                let (na, da) = sa.step(bytes[i]);
                sa = na;
                la += da as i64;
                lb += da as i64;
                i += 1;
            }
            sb = sa;
        }
        let head_base = m as i64 + (b as i64 - 1) * (m / 5) as i64;
        let n_len = (head_base + 1 + la) as u32;
        let d_delta = ((d as i64 - 1) + (lb - la)) as i32;
        let nf = Self::break_form(b, (m % 5) as u8, sa, sb, n_len, d_delta);
        let (idle_exit, idle_len) = nf.eval(RleState::IDLE);
        (nf, sigma, idle_exit, idle_len)
    }

    /// Build `TwoTrackNF` from a byte slice in O(sigma) when the idle output length & exit state
    /// are ALREADY known from an AVX2 SIMD `unrle` pass! (Zero second pass over the tail!)
    #[inline]
    pub fn from_bytes_given_idle(
        bytes: &[u8],
        idle_exit: RleState,
        idle_out_len: u32,
    ) -> (Self, usize, u32) {
        if bytes.is_empty() {
            return (Self::EMPTY, 0, 0);
        }
        let b = bytes[0];
        let mut m = 1usize;
        while m < bytes.len() && bytes[m] == b {
            m += 1;
        }
        if m == bytes.len() {
            return (Self::single_run(b, m as u32), bytes.len(), idle_out_len);
        }
        let d = bytes[m];
        let mut sa = RleState::run(d, 1);
        let mut sb = RleState::IDLE;
        let mut la: i64 = 0;
        let mut lb: i64 = 0;
        let mut i = m + 1;
        while i < bytes.len() && sa != sb {
            let x = bytes[i];
            let (na, da) = sa.step(x);
            let (nb, db) = sb.step(x);
            sa = na;
            sb = nb;
            la += da as i64;
            lb += db as i64;
            i += 1;
        }
        let sigma = i;
        let head_base = m as i64 + (b as i64 - 1) * (m / 5) as i64;
        // Idle entering state is case 0.
        // If i_star == 0 (i.e. m % 5 == 4), idle follows Track B; otherwise idle follows Track A!
        let m5 = (m % 5) as u8;
        let idle_head_out = if m5 == 4 {
            (head_base + d as i64 + lb) as u32
        } else {
            (head_base + 1 + la) as u32
        };
        if sa == sb {
            // Merged at sigma! Both tracks emit identical tail bytes of length `tail_out` and exit at `idle_exit`.
            let tail_out = idle_out_len as i64 - idle_head_out as i64;
            let total_la = la + tail_out;
            let total_lb = lb + tail_out;
            let n_len = (head_base + 1 + total_la) as u32;
            let d_delta = ((d as i64 - 1) + (total_lb - total_la)) as i32;
            (
                Self::break_form(b, m5, idle_exit, idle_exit, n_len, d_delta),
                sigma,
                idle_head_out,
            )
        } else {
            // Never merged within the segment (sigma == bytes.len()): we already ran the whole segment!
            let n_len = (head_base + 1 + la) as u32;
            let d_delta = ((d as i64 - 1) + (lb - la)) as i32;
            (Self::break_form(b, m5, sa, sb, n_len, d_delta), sigma, idle_head_out)
        }
    }

    /// O(log q) repeated-squaring power for periodic wraparounds (`w^q`).
    pub fn pow(self, mut q: u32) -> Self {
        let mut acc = Self::EMPTY;
        let mut base = self;
        while q > 0 {
            if (q & 1) != 0 {
                acc = acc.compose(&base);
            }
            q >>= 1;
            if q > 0 {
                base = base.compose(&base);
            }
        }
        acc
    }
}

/// Exact 28-bit `QF4` bitfield helpers (`tag_bit = 1 << 31` distinguishes inline `QF4` vs cold `TwoTrackNF` idx).
pub const PROMOTED_TAG: u32 = 1 << 31;

#[inline(always)]
pub const fn qf4_pack(head_b: u8, next_b: u8, tail_b: u8, head_run: u8, tail_run: u8) -> u32 {
    debug_assert!(head_run >= 1 && head_run <= 3);
    debug_assert!(tail_run >= 1 && tail_run <= 3);
    (head_b as u32)
        | ((next_b as u32) << 8)
        | ((tail_b as u32) << 16)
        | ((head_run as u32) << 24)
        | ((tail_run as u32) << 26)
}

#[inline(always)]
pub const fn qf4_unpack(bits: u32) -> (u8, u8, u8, u8, u8) {
    let head_b = (bits & 0xFF) as u8;
    let next_b = ((bits >> 8) & 0xFF) as u8;
    let tail_b = ((bits >> 16) & 0xFF) as u8;
    let head_run = ((bits >> 24) & 3) as u8;
    let tail_run = ((bits >> 26) & 3) as u8;
    (head_b, next_b, tail_b, head_run, tail_run)
}

/// O(1) construction of packed 28-bit `QF4` from a slice ALREADY KNOWN to be quartet-free
/// (only touches at most the first 4 bytes and last 3 bytes — zero full-slice scan!).
#[inline(always)]
pub fn qf4_from_qf_slice(bytes: &[u8]) -> u32 {
    let len = bytes.len();
    debug_assert!(len > 0);
    let head_b = bytes[0];
    let mut head_run: u8 = 1;
    if len > 1 && bytes[1] == head_b {
        head_run = 2;
        if len > 2 && bytes[2] == head_b {
            head_run = 3;
        }
    }
    let next_b = if (head_run as usize) < len {
        bytes[head_run as usize]
    } else {
        0
    };
    let tail_b = bytes[len - 1];
    let mut tail_run: u8 = 1;
    if len > 1 && bytes[len - 2] == tail_b {
        tail_run = 2;
        if len > 2 && bytes[len - 3] == tail_b {
            tail_run = 3;
        }
    }
    qf4_pack(head_b, next_b, tail_b, head_run, tail_run)
}

/// O(1) lossless promotion from packed 28-bit `QF4` + `raw_len` into `TwoTrackNF` (zero byte scans!).
/// Matches `autolifter.py:qf4_promote_to_twotrack` bit-for-bit.
#[inline(always)]
pub const fn qf4_promote_to_twotrack(bits: u32, raw_len: u32) -> TwoTrackNF {
    let (a, d, b, h, t) = qf4_unpack(bits);
    if raw_len == h as u32 {
        TwoTrackNF::single_run(a, raw_len)
    } else {
        let rem = raw_len - h as u32 - 1;
        let sa = RleState::run(b, t);
        let sb = if rem == 0 {
            RleState::IDLE
        } else {
            let tb = if (t as u32) < rem { t } else { rem as u8 };
            RleState::run(b, tb)
        };
        TwoTrackNF::break_form(a, h, sa, sb, raw_len, (d as i32) - 1)
    }
}

/// O(1) exact `QF4` closure composition: returns `Some((bits, len))` if seam is quartet-free,
/// or `None` if `tail1 == head2 && t1 + h2 >= 4` (seam quartet -> trigger O(1) promotion!).
#[inline(always)]
pub const fn qf4_compose_closed(
    bits1: u32,
    len1: u32,
    bits2: u32,
    len2: u32,
) -> Option<(u32, u32)> {
    let (a1, d1, b1, h1, t1) = qf4_unpack(bits1);
    let (a2, d2, b2, h2, t2) = qf4_unpack(bits2);
    if b1 == a2 && t1 + h2 >= 4 {
        return None;
    }
    let mono1 = len1 == h1 as u32;
    let mono2 = len2 == h2 as u32;
    let (new_h, new_d) = if mono1 {
        if a2 == a1 {
            // Merged head run stays <= 3 (checked above)
            let nh = h1 + h2;
            let nd = if mono2 { 0 } else { d2 };
            (nh, nd)
        } else {
            (h1, a2)
        }
    } else {
        (h1, d1)
    };
    let new_t = if mono2 && b1 == b2 { t1 + t2 } else { t2 };
    Some((qf4_pack(a1, new_d, b2, new_h, new_t), len1 + len2))
}

/// Evaluate a packed `QF4` + `raw_len` directly at any entering `RleState` in O(1) without promoting!
#[inline(always)]
pub const fn qf4_eval(bits: u32, raw_len: u32, st: RleState) -> (RleState, u32) {
    if raw_len == 0 {
        return (st, 0);
    }
    let (a, d, b, h, t) = qf4_unpack(bits);
    let case = st.classify(a);
    if raw_len == h as u32 {
        // Monochrome quartet-free segment a^h (1 <= h <= 3)
        let phase = case + h;
        if phase < 5 {
            let exit = RleState::run(a, phase);
            (exit, raw_len)
        } else {
            // Triggered count byte inside a^h: phase >= 5, so 1 count byte `a` was consumed
            let rem_phase = phase - 5;
            let exit = if rem_phase == 0 {
                RleState::IDLE
            } else {
                RleState::run(a, rem_phase)
            };
            let len = (raw_len as i64 + (a as i64 - 1)) as u32;
            (exit, len)
        }
    } else {
        let i_star = 4 - h; // since 1 <= h <= 3, i_star in 1..=3
        if case == i_star {
            let rem = raw_len - h as u32 - 1;
            let exit = if rem == 0 {
                RleState::IDLE
            } else {
                let tb = if (t as u32) < rem { t } else { rem as u8 };
                RleState::run(b, tb)
            };
            let len = (raw_len as i64 + (d as i64 - 1)) as u32;
            (exit, len)
        } else if case + h >= 5 {
            // case == 4 (pending) or case + h >= 5 (only possible when case == 4, since case < 4 & case != 4-h => case+h != 4, could be > 4!)
            let exit = RleState::run(b, t);
            let len = (raw_len as i64 + (a as i64 - 1)) as u32;
            (exit, len)
        } else {
            (RleState::run(b, t), raw_len)
        }
    }
}

/// Standalone `Hybrid(QF4 | TwoTrackNF)` summary: **8 bytes** (`u32`-aligned) inline + cold `TwoTrackNF` pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct HybridSummary {
    pub tag_or_bits: u32, // bit 31 == 0 => inline 28-bit QF4; bit 31 == 1 => cold idx = tag_or_bits & 0x7FFF_FFFF
    pub raw_len: u32,     // 0 => empty identity
}

const _: () = assert!(std::mem::size_of::<HybridSummary>() == 8);

impl HybridSummary {
    pub const EMPTY: Self = Self {
        tag_or_bits: 0,
        raw_len: 0,
    };

    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.raw_len == 0
    }

    #[inline(always)]
    pub const fn is_qf4(self) -> bool {
        self.raw_len != 0 && (self.tag_or_bits & PROMOTED_TAG) == 0
    }

    #[inline(always)]
    pub const fn from_qf4(bits: u32, raw_len: u32) -> Self {
        Self {
            tag_or_bits: bits,
            raw_len,
        }
    }

    #[inline(always)]
    pub fn from_twotrack(nf: TwoTrackNF, raw_len: u32, pool: &mut Vec<TwoTrackNF>) -> Self {
        let idx = pool.len() as u32;
        pool.push(nf);
        Self {
            tag_or_bits: PROMOTED_TAG | idx,
            raw_len,
        }
    }

    /// Build exact `HybridSummary` from an arbitrary byte slice (using AVX2 `has_rle1_quartet`).
    #[inline]
    pub fn from_bytes(bytes: &[u8], pool: &mut Vec<TwoTrackNF>) -> Self {
        if bytes.is_empty() {
            return Self::EMPTY;
        }
        if !crc::has_rle1_quartet(bytes) {
            Self::from_qf4(qf4_from_qf_slice(bytes), bytes.len() as u32)
        } else {
            let (nf, _, _, _) = TwoTrackNF::from_bytes_with_sigma(bytes);
            Self::from_twotrack(nf, bytes.len() as u32, pool)
        }
    }

    #[inline(always)]
    pub fn to_twotrack(self, pool: &[TwoTrackNF]) -> TwoTrackNF {
        if self.raw_len == 0 {
            TwoTrackNF::EMPTY
        } else if (self.tag_or_bits & PROMOTED_TAG) == 0 {
            qf4_promote_to_twotrack(self.tag_or_bits, self.raw_len)
        } else {
            pool[(self.tag_or_bits & !PROMOTED_TAG) as usize]
        }
    }

    #[inline(always)]
    pub fn eval(self, st: RleState, pool: &[TwoTrackNF]) -> (RleState, u32) {
        if self.raw_len == 0 {
            (st, 0)
        } else if (self.tag_or_bits & PROMOTED_TAG) == 0 {
            qf4_eval(self.tag_or_bits, self.raw_len, st)
        } else {
            pool[(self.tag_or_bits & !PROMOTED_TAG) as usize].eval(st)
        }
    }

    /// Exact O(1) monoid composition with automatic O(1) seam promotion when needed.
    #[inline(always)]
    pub fn compose(self, rhs: Self, pool: &mut Vec<TwoTrackNF>) -> Self {
        if self.raw_len == 0 {
            return rhs;
        }
        if rhs.raw_len == 0 {
            return self;
        }
        if ((self.tag_or_bits | rhs.tag_or_bits) & PROMOTED_TAG) == 0 {
            if let Some((bits, len)) =
                qf4_compose_closed(self.tag_or_bits, self.raw_len, rhs.tag_or_bits, rhs.raw_len)
            {
                return Self::from_qf4(bits, len);
            }
            // Seam quartet: O(1) lossless promotion!
            let lnf = qf4_promote_to_twotrack(self.tag_or_bits, self.raw_len);
            let rnf = qf4_promote_to_twotrack(rhs.tag_or_bits, rhs.raw_len);
            return Self::from_twotrack(lnf.compose(&rnf), self.raw_len + rhs.raw_len, pool);
        }
        let lnf = self.to_twotrack(pool);
        let rnf = rhs.to_twotrack(pool);
        Self::from_twotrack(lnf.compose(&rnf), self.raw_len + rhs.raw_len, pool)
    }

    /// In-place accumulator composition: reuses a single hot `TwoTrackNF` slot once promoted
    /// (zero cold-pool growth during segment folding!).
    #[inline(always)]
    pub fn compose_into_acc(
        acc_is_qf4: &mut bool,
        acc_qf4_bits: &mut u32,
        acc_raw_len: &mut u32,
        acc_nf: &mut TwoTrackNF,
        rhs_tag_or_bits: u32,
        rhs_raw_len: u32,
        rhs_pool: &[TwoTrackNF],
    ) {
        if rhs_raw_len == 0 {
            return;
        }
        if *acc_raw_len == 0 {
            *acc_raw_len = rhs_raw_len;
            if (rhs_tag_or_bits & PROMOTED_TAG) == 0 {
                *acc_is_qf4 = true;
                *acc_qf4_bits = rhs_tag_or_bits;
            } else {
                *acc_is_qf4 = false;
                *acc_nf = rhs_pool[(rhs_tag_or_bits & !PROMOTED_TAG) as usize];
            }
            return;
        }
        if *acc_is_qf4 && (rhs_tag_or_bits & PROMOTED_TAG) == 0 {
            if let Some((bits, len)) =
                qf4_compose_closed(*acc_qf4_bits, *acc_raw_len, rhs_tag_or_bits, rhs_raw_len)
            {
                *acc_qf4_bits = bits;
                *acc_raw_len = len;
                return;
            }
            // Seam quartet: promote accumulator once in O(1)!
            let lnf = qf4_promote_to_twotrack(*acc_qf4_bits, *acc_raw_len);
            let rnf = qf4_promote_to_twotrack(rhs_tag_or_bits, rhs_raw_len);
            *acc_nf = lnf.compose(&rnf);
            *acc_is_qf4 = false;
            *acc_raw_len += rhs_raw_len;
            return;
        }
        if *acc_is_qf4 {
            *acc_nf = qf4_promote_to_twotrack(*acc_qf4_bits, *acc_raw_len);
            *acc_is_qf4 = false;
        }
        let rnf = if (rhs_tag_or_bits & PROMOTED_TAG) == 0 {
            qf4_promote_to_twotrack(rhs_tag_or_bits, rhs_raw_len)
        } else {
            rhs_pool[(rhs_tag_or_bits & !PROMOTED_TAG) as usize]
        };
        *acc_nf = acc_nf.compose(&rnf);
        *acc_raw_len += rhs_raw_len;
    }

    /// O(log q) periodic wraparound powering (`w^q`).
    pub fn pow(self, mut q: u32, pool: &mut Vec<TwoTrackNF>) -> Self {
        let mut acc = Self::EMPTY;
        let mut base = self;
        while q > 0 {
            if (q & 1) != 0 {
                acc = acc.compose(base, pool);
            }
            q >>= 1;
            if q > 0 {
                base = base.compose(base, pool);
            }
        }
        acc
    }
}

/// Fair `u32`-aligned `FiveCase` summary (**32 bytes** exact) for 3-way Rust microbenchmarking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct FiveCase {
    pub first_b: u8,
    pub is_empty: u8,
    pub exits: [RleState; 5],
    pub lens: [u32; 5],
}

const _: () = assert!(std::mem::size_of::<FiveCase>() == 32);

impl FiveCase {
    pub const EMPTY: Self = Self {
        first_b: 0,
        is_empty: 1,
        exits: [RleState::IDLE; 5],
        lens: [0; 5],
    };

    pub fn from_twotrack(nf: &TwoTrackNF) -> Self {
        if nf.tag == 0 {
            return Self::EMPTY;
        }
        let b = nf.head_b;
        let reps = [
            RleState::IDLE,
            RleState::run(b, 1),
            RleState::run(b, 2),
            RleState::run(b, 3),
            RleState::run(b, 4),
        ];
        let mut exits = [RleState::IDLE; 5];
        let mut lens = [0u32; 5];
        for i in 0..5 {
            let (e, l) = nf.eval(reps[i]);
            exits[i] = e;
            lens[i] = l;
        }
        Self {
            first_b: b,
            is_empty: 0,
            exits,
            lens,
        }
    }

    #[inline(always)]
    pub const fn compose(&self, rhs: &Self) -> Self {
        if self.is_empty != 0 {
            return *rhs;
        }
        if rhs.is_empty != 0 {
            return *self;
        }
        let rb = rhs.first_b;
        let mut exits = [RleState::IDLE; 5];
        let mut lens = [0u32; 5];
        let mut i = 0;
        while i < 5 {
            let c = self.exits[i].classify(rb) as usize;
            exits[i] = rhs.exits[c];
            lens[i] = self.lens[i] + rhs.lens[c];
            i += 1;
        }
        Self {
            first_b: self.first_b,
            is_empty: 0,
            exits,
            lens,
        }
    }
}

// ============================================================================
// Exact GF(2) CRC-32/BZIP2 shift-combine (MSB-first, POLY = 0x04C1_1DB7)
// ============================================================================

const fn gf2_mul_bit(state: u32) -> u32 {
    if (state & 0x8000_0000) != 0 {
        (state << 1) ^ crc::POLY
    } else {
        state << 1
    }
}

const fn gf2_mat_vec(mat: &[u32; 32], vec: u32) -> u32 {
    let mut sum = 0u32;
    let mut i = 0;
    while i < 32 {
        let mask = 0u32.wrapping_sub((vec >> i) & 1);
        sum ^= mat[i] & mask;
        i += 1;
    }
    sum
}

const fn gf2_mat_square(mat: &[u32; 32]) -> [u32; 32] {
    let mut out = [0u32; 32];
    let mut i = 0;
    while i < 32 {
        out[i] = gf2_mat_vec(mat, mat[i]);
        i += 1;
    }
    out
}

/// Precomputed GF(2) operator matrices `M[k]`: shifting a bzip2 CRC register by `2^k` zero bytes
/// (`8 * 2^k` bits), for `k = 0..32`.
const fn build_crc_shift_tables() -> [[u32; 32]; 32] {
    // Base operator: shift by 1 bit (`x mod P`).
    let mut one_bit = [0u32; 32];
    let mut i = 0;
    while i < 32 {
        one_bit[i] = gf2_mul_bit(1u32 << i);
        i += 1;
    }
    // 1 byte = 8 bits -> square 3 times.
    let two_bits = gf2_mat_square(&one_bit);
    let four_bits = gf2_mat_square(&two_bits);
    let one_byte = gf2_mat_square(&four_bits);

    let mut tables = [[0u32; 32]; 32];
    tables[0] = one_byte;
    let mut k = 1;
    while k < 32 {
        tables[k] = gf2_mat_square(&tables[k - 1]);
        k += 1;
    }
    tables
}

static CRC_SHIFT_TABLES: [[u32; 32]; 32] = build_crc_shift_tables();

/// Advance raw (uninverted) CRC register `reg` by `len` zero bytes: `reg * x^(8*len) mod P`.
#[inline]
pub fn crc_shift_zeros(mut reg: u32, mut len: usize) -> u32 {
    let mut k = 0usize;
    while len != 0 {
        if (len & 1) != 0 {
            reg = gf2_mat_vec(&CRC_SHIFT_TABLES[k], reg);
        }
        len >>= 1;
        k += 1;
    }
    reg
}

/// Combine raw CRC register `reg_a` (of prefix A) with zero-seeded raw CRC `crc0_b = update_with(0, B)`
/// of length `len_b`: returns raw CRC register of `A || B`.
///
/// For whole-block bzip2 CRC-32: start with `reg = !0u32`, fold each segment via
/// `reg = crc_combine_raw(reg, crc0_seg, seg_len)`, then finish with `!reg`.
#[inline]
pub fn crc_combine_raw(reg_a: u32, crc0_b: u32, len_b: usize) -> u32 {
    crc_shift_zeros(reg_a, len_b) ^ crc0_b
}

/// Combine a segment repeated `q` times (`w^q`) in O(log q) shifts.
pub fn crc_repeat_raw(crc0_w: u32, len_w: usize, mut q: usize) -> (u32, usize) {
    let mut acc_crc = 0u32;
    let mut acc_len = 0usize;
    let mut base_crc = crc0_w;
    let mut base_len = len_w;
    while q > 0 {
        if (q & 1) != 0 {
            acc_crc = crc_combine_raw(acc_crc, base_crc, base_len);
            acc_len += base_len;
        }
        q >>= 1;
        if q > 0 {
            base_crc = crc_combine_raw(base_crc, base_crc, base_len);
            base_len *= 2;
        }
    }
    (acc_crc, acc_len)
}

// ============================================================================
// Exact RLE1 Expansion From Arbitrary Entering State + Speculative Settle
// ============================================================================

/// Expand `raw` starting from an arbitrary entering `RleState` into `out`,
/// returning the exact exit `RleState`. Uses SIMD `rle::unrle` fast path for the synced tail!
pub fn unrle_from_state(raw: &[u8], start: RleState, out: &mut Vec<u8>, k: Kernels) -> RleState {
    if raw.is_empty() {
        return start;
    }
    if start.is_idle() {
        // Fast path: use shipped SIMD `rle::unrle` when raw does not end in a pending quartet,
        // or run scalar on the last few bytes if needed.
        // Wait: `rle::unrle` returns Err(RunUnfinished) if the slice ends in pending (c, 4)!
        // For a mid-block segment, ending in (c, 4) IS legal (count byte is in the NEXT segment!).
        // Check if the tail ends in a pending quartet (rare) and split off the last <=5 bytes if so.
        return unrle_idle_allow_pending(raw, out, k);
    }
    // Step scalar ONLY until we reach `Idle` or a clean byte boundary where we can hand off,
    // actually once we hit a literal byte with run_len == 1 after breaking out of `start`,
    // wait: if `st = (c, 1)` on byte `c`, handing off to `Idle` on `raw[i..]` would miss `c`!
    // Instead, step scalar until `st == Idle` OR until we finish a run break where `raw[i] != c`
    // and we can step one more... even simpler: step scalar until `st.is_idle()` OR up to at most
    // `raw.len()` when `start` is active; notice for `head_raw` (length ~3..6 bytes) or a single
    // segment, finding the first byte where `raw[i]` doesn't continue a quartet takes ~2-5 bytes!
    let mut st = start;
    let mut i = 0usize;
    while i < raw.len() {
        let x = raw[i];
        if st.is_idle() {
            // Exact clean Idle state! Hand the entire rest to SIMD `unrle_idle_allow_pending`!
            return unrle_idle_allow_pending(&raw[i..], out, k);
        }
        let (c, run_k) = st.decode().unwrap();
        if run_k == 4 {
            out.resize(out.len() + usize::from(x), c);
            st = RleState::IDLE;
            i += 1;
            continue;
        }
        if x == c {
            out.push(x);
            st = RleState::run(c, run_k + 1);
            i += 1;
        } else {
            // `x != c`: transitions to `(x, 1)`. Instead of emitting `x` now and losing `Idle`,
            // notice that from `Idle` reading `raw[i..]` ALSO transitions to `(x, 1)` and emits `x`!
            // SO `raw[i..]` from `Idle` is 100% IDENTICAL to `raw[i..]` from `(c, run_k < 4)`!
            return unrle_idle_allow_pending(&raw[i..], out, k);
        }
    }
    st
}

/// Exact `Idle`-entry RLE1 expansion using 0.5.40 SIMD `rle::unrle`, cleanly handling a segment
/// that ends in pending state `(c, 4)` (where `rle::unrle` would return `RunUnfinished`).
#[inline]
pub fn unrle_idle_allow_pending(raw: &[u8], out: &mut Vec<u8>, k: Kernels) -> RleState {
    if raw.is_empty() {
        return RleState::IDLE;
    }
    // Call shipped AVX2 `rle::unrle` directly (avoids scalar `has_rle1_quartet` pre-scan!).
    let start_len = out.len();
    match rle::unrle(raw, out, k) {
        Ok(()) => exact_idle_exit_state(raw),
        Err(_) => {
            out.truncate(start_len);
            let mut st = RleState::IDLE;
            for &x in raw {
                if let Some((c, 4)) = st.decode() {
                    out.resize(out.len() + usize::from(x), c);
                    st = RleState::IDLE;
                } else {
                    let (ns, _) = st.step(x);
                    out.push(x);
                    st = ns;
                }
            }
            st
        }
    }
}

/// Exact exit state of `raw` entered from `Idle` (fast backward scan: O(1) unless trailing bytes
/// form a long chain of quartets, in which case exact forward scan over the trailing run).
#[inline]
pub fn exact_idle_exit_state(raw: &[u8]) -> RleState {
    let n = raw.len();
    if n == 0 {
        return RleState::IDLE;
    }
    // A position `pos` is a GUARANTEED synchronization point (same state as Idle entering `raw[pos..]`)
    // whenever `raw[pos-4..pos]` contains no quartet AND `raw[pos] != raw[pos-1]`...
    // More rigorously: walking backwards from `n`, find the rightmost index `p` such that
    // `p == 0` OR (`p >= 4` and the 4 bytes `raw[p-4..p]` are NOT all equal AND `raw[p-1]` cannot
    // be a count byte, i.e., no quartet ends at `p-2`, AND `raw[p] != raw[p-1]`).
    // Wait: if `raw[p-5..p]` has no quartet at all (i.e. no 4 equal consecutive bytes in `raw[p-5..p]`),
    // then entering `p-1` cannot be pending (4), so if `raw[p] != raw[p-1]` then at `p` the state
    // BEFORE reading `raw[p]` is `(raw[p-1], 1..=3)` with `raw[p-1] != raw[p]`, which behaves
    // IDENTICALLY to `Idle` on `raw[p..]`!
    // Check that window starting near `n`:
    let mut p = n.saturating_sub(1);
    while p >= 5 {
        if raw[p] != raw[p - 1] && !crc::has_rle1_quartet(&raw[p - 5..p]) {
            let mut st = RleState::IDLE;
            for &x in &raw[p..] {
                st = st.step(x).0;
            }
            return st;
        }
        p -= 1;
    }
    let mut st = RleState::IDLE;
    for &x in raw {
        st = st.step(x).0;
    }
    st
}

/// Result of speculative L1/L2-hot settle + summary of one segment (used by Org3A, Org3B, Org5).
#[derive(Clone, Debug)]
pub struct SpeculativeSegment {
    pub summary: HybridSummary,
    /// Zero-seeded CRC-32 of the idle-speculated `out_bytes` (`crc::update_with(0, &out_bytes, k)`).
    pub crc0_idle: u32,
    /// Idle-speculated expanded bytes (when QF4, identical to raw bytes!).
    pub out_bytes: Vec<u8>,
    /// Raw bytes up to sync point `sigma` (kept ONLY for seam repair; empty if never needed,
    /// typically 3..6 bytes!).
    pub head_raw: Vec<u8>,
    /// Number of bytes in `out_bytes` produced by `head_raw` under `Idle` entry.
    pub head_idle_out_len: u32,
    /// Whether this segment was quartet-free (`QF4` fast path taken).
    pub is_qf4: bool,
}

/// Speculatively expand + CRC + summarize one raw segment in a single L1/L2-hot pass.
/// When `use_hybrid_qf4 == true`, quartet-free segments take the zero-expansion, 6-byte O(1) QF4 path.
/// When `use_hybrid_qf4 == false` (TwoTrackNF ablation), every segment builds `TwoTrackNF` directly.
pub fn speculative_settle_segment(
    raw: &[u8],
    use_hybrid_qf4: bool,
    cold_pool: &mut Vec<TwoTrackNF>,
    k: Kernels,
) -> SpeculativeSegment {
    if raw.is_empty() {
        return SpeculativeSegment {
            summary: HybridSummary::EMPTY,
            crc0_idle: 0,
            out_bytes: Vec::new(),
            head_raw: Vec::new(),
            head_idle_out_len: 0,
            is_qf4: true,
        };
    }
    let has_q = crc::has_rle1_quartet(raw);
    if !has_q && use_hybrid_qf4 {
        // ZERO RLE1 expansion, ZERO second-track scan!
        let bits = qf4_from_qf_slice(raw);
        let summary = HybridSummary::from_qf4(bits, raw.len() as u32);
        let crc0_idle = crc::update_with(0, raw, k);
        // For QF4, sync point sigma is at most head_run + 1 (<= 4 bytes)!
        let (_, _, _, h, _) = qf4_unpack(bits);
        let sigma = ((h as usize) + 1).min(raw.len());
        let mut out_bytes = Vec::with_capacity(raw.len());
        out_bytes.extend_from_slice(raw);
        return SpeculativeSegment {
            summary,
            crc0_idle,
            out_bytes,
            head_raw: raw[..sigma].to_vec(),
            head_idle_out_len: sigma as u32,
            is_qf4: true,
        };
    }
    // Quartet-bearing segment (or TwoTrackNF ablation):
    let mut out_bytes = Vec::with_capacity(raw.len() + 64);
    let idle_exit = unrle_idle_allow_pending(raw, &mut out_bytes, k);
    let crc0_idle = crc::update_with(0, &out_bytes, k);
    let (nf, sigma, head_idle_out_len) =
        TwoTrackNF::from_bytes_given_idle(raw, idle_exit, out_bytes.len() as u32);
    let summary = HybridSummary::from_twotrack(nf, raw.len() as u32, cold_pool);
    SpeculativeSegment {
        summary,
        crc0_idle,
        out_bytes,
        head_raw: raw[..sigma].to_vec(),
        head_idle_out_len,
        is_qf4: false,
    }
}

/// Zero-allocation, zero-redundant-copy in-place version of `speculative_settle_segment`.
/// Caller places raw bytes into `seg_buf[..raw_len]`. On the QF4 fast path, `seg_buf` is
/// kept IN PLACE (zero copy, zero malloc!). On quartet-bearing segments, expands into reusable
/// `exp_scratch` and swaps pointers (`mem::swap`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn speculative_settle_into(
    seg_buf: &mut Vec<u8>,
    raw_len: usize,
    exp_scratch: &mut Vec<u8>,
    head_buf: &mut Vec<u8>,
    use_hybrid_qf4: bool,
    cold_nf: &mut Option<TwoTrackNF>,
    k: Kernels,
) -> (HybridSummary, u32, u32, usize, bool) {
    head_buf.clear();
    *cold_nf = None;
    if raw_len == 0 {
        return (HybridSummary::EMPTY, 0, 0, 0, true);
    }
    let raw = &seg_buf[..raw_len];
    if use_hybrid_qf4 {
        if let Some(crc0_idle) = crc::try_update_clean_rle1_with(0, raw, k) {
            let bits = qf4_from_qf_slice(raw);
            let summary = HybridSummary::from_qf4(bits, raw_len as u32);
            let (_, _, _, h, _) = qf4_unpack(bits);
            let sigma = ((h as usize) + 1).min(raw_len);
            head_buf.extend_from_slice(&raw[..sigma]);
            return (summary, crc0_idle, sigma as u32, raw_len, true);
        }
    }
    exp_scratch.clear();
    let idle_exit = unrle_idle_allow_pending(raw, exp_scratch, k);
    let out_len = exp_scratch.len();
    let crc0_idle = crc::update_with(0, exp_scratch, k);
    let (nf, sigma, head_idle_out_len) =
        TwoTrackNF::from_bytes_given_idle(raw, idle_exit, out_len as u32);
    head_buf.extend_from_slice(&raw[..sigma]);
    std::mem::swap(seg_buf, exp_scratch);
    *cold_nf = Some(nf);
    let summary = HybridSummary {
        tag_or_bits: PROMOTED_TAG,
        raw_len: raw_len as u32,
    };
    (summary, crc0_idle, head_idle_out_len, out_len, false)
}

/// Zero-allocation repair helper operating directly on borrowed `out_bytes` and `head_raw` slices.
pub fn repair_slices_for_enter<'a>(
    out_bytes: &'a [u8],
    head_raw: &[u8],
    head_idle_out_len: u32,
    crc0_idle: u32,
    enter: RleState,
    k: Kernels,
) -> (Vec<u8>, &'a [u8], u32) {
    let mut head_out = Vec::with_capacity(head_raw.len() + 32);
    let _ = unrle_from_state(head_raw, enter, &mut head_out, k);
    let tail = &out_bytes[head_idle_out_len as usize..];
    let head_idle = &out_bytes[..head_idle_out_len as usize];
    let crc0_head_idle = crc::update_with(0, head_idle, k);
    let crc0_tail = crc0_idle ^ crc_shift_zeros(crc0_head_idle, tail.len());
    let crc0_head_new = crc::update_with(0, &head_out, k);
    let crc0_repaired = crc_combine_raw(crc0_head_new, crc0_tail, tail.len());
    (head_out, tail, crc0_repaired)
}

#[inline(always)]
pub fn needs_head_repair_fields(
    summary: HybridSummary,
    is_qf4: bool,
    enter: RleState,
    pool: &[TwoTrackNF],
) -> bool {
    if summary.is_empty() || enter.is_idle() {
        return false;
    }
    if is_qf4 {
        let (a, _, _, h, _) = qf4_unpack(summary.tag_or_bits);
        let c = enter.classify(a);
        c == 4 || (c > 0 && c + h >= 4)
    } else {
        let nf = summary.to_twotrack(pool);
        enter.classify(nf.head_b) != 0
    }
}

/// Check whether a segment's idle-speculated output needs head repair under true entering `enter`.
/// Returns `false` (ZERO repair work!) whenever `enter.classify(first_b) == 0` OR when the segment
/// is `QF4` and `enter` neither triggers a seam quartet nor is pending!
#[inline(always)]
pub fn needs_head_repair(seg: &SpeculativeSegment, enter: RleState, pool: &[TwoTrackNF]) -> bool {
    if seg.summary.is_empty() || enter.is_idle() {
        return false;
    }
    if seg.is_qf4 {
        let (a, _, _, h, _) = qf4_unpack(seg.summary.tag_or_bits);
        let c = enter.classify(a);
        // On a QF4 segment, entering state changes output bytes iff c == 4 (pending) OR c + h >= 4!
        c == 4 || (c > 0 && c + h >= 4)
    } else {
        let nf = seg.summary.to_twotrack(pool);
        let c = enter.classify(nf.head_b);
        // On a general segment, case 0 behaves identically to Idle!
        c != 0
    }
}

/// Repair a segment whose entering state differs from `Idle`, returning `(repaired_head, tail_slice, crc0_repaired)`.
/// Only called on the rare segments where `needs_head_repair == true`!
pub fn repair_segment_for_enter<'a>(
    seg: &'a SpeculativeSegment,
    enter: RleState,
    k: Kernels,
) -> (Vec<u8>, &'a [u8], u32) {
    let mut head_out = Vec::with_capacity(seg.head_raw.len() + 32);
    let _ = unrle_from_state(&seg.head_raw, enter, &mut head_out, k);
    let tail = &seg.out_bytes[seg.head_idle_out_len as usize..];
    // Compute exact zero-seeded CRC of `head_out || tail` without rescanning `tail`!
    // Wait: we have `crc0_idle = crc_shift(crc0(head_idle), tail.len()) ^ crc0(tail)`!
    // Therefore `crc0(tail) = crc0_idle ^ crc_shift(crc0(head_idle), tail.len())`!
    // That means EVEN ON REPAIRED SEGMENTS, we NEVER rescan `tail` for CRC!!
    let head_idle = &seg.out_bytes[..seg.head_idle_out_len as usize];
    let crc0_head_idle = crc::update_with(0, head_idle, k);
    let crc0_tail = seg.crc0_idle ^ crc_shift_zeros(crc0_head_idle, tail.len());
    let crc0_head_new = crc::update_with(0, &head_out, k);
    let crc0_repaired = crc_combine_raw(crc0_head_new, crc0_tail, tail.len());
    (head_out, tail, crc0_repaired)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ref_unrle(raw: &[u8], start: RleState) -> (Vec<u8>, RleState) {
        let mut out = Vec::new();
        let mut st = start;
        for &x in raw {
            if let Some((c, 4)) = st.decode() {
                out.resize(out.len() + usize::from(x), c);
                st = RleState::IDLE;
            } else {
                let (ns, _) = st.step(x);
                out.push(x);
                st = ns;
            }
        }
        (out, st)
    }

    #[test]
    fn exhaustive_qf4_promotion_and_compose() {
        let k = Kernels::detect();
        // Test tricky words including monochrome, seam quartets, count bytes across seam, etc.
        let words: &[&[u8]] = &[
            b"a",
            b"aa",
            b"aaa",
            b"ab",
            b"aab",
            b"aaab",
            b"baaa",
            b"aaba",
            b"abaa",
            b"baa",
            b"abca",
            b"aaaa\x00",
            b"aaaa\x05b",
            b"xaaaa\x03aaaa\x02y",
            b"aaabbbccc",
            b"zzzz\x00zzzz",
            b"aaaa", // ends pending!
            b"abaaaa", // ends pending!
        ];
        let test_states = [
            RleState::IDLE,
            RleState::run(b'a', 1),
            RleState::run(b'a', 2),
            RleState::run(b'a', 3),
            RleState::run(b'a', 4),
            RleState::run(b'b', 1),
            RleState::run(b'b', 3),
            RleState::run(b'b', 4),
            RleState::run(b'z', 4),
        ];

        let mut pool = Vec::new();
        for &w1 in words {
            let h1 = HybridSummary::from_bytes(w1, &mut pool);
            let nf1 = TwoTrackNF::from_bytes_with_sigma(w1).0;
            let fc1 = FiveCase::from_twotrack(&nf1);
            for &st in &test_states {
                let (ref_out, ref_st) = ref_unrle(w1, st);
                assert_eq!(h1.eval(st, &pool), (ref_st, ref_out.len() as u32));
                assert_eq!(nf1.eval(st), (ref_st, ref_out.len() as u32));
                let mut fast_out = Vec::new();
                let fast_st = unrle_from_state(w1, st, &mut fast_out, k);
                assert_eq!((fast_out, fast_st), (ref_out, ref_st));
            }
            for &w2 in words {
                let mut cat = Vec::new();
                cat.extend_from_slice(w1);
                cat.extend_from_slice(w2);
                let h2 = HybridSummary::from_bytes(w2, &mut pool);
                let nf2 = TwoTrackNF::from_bytes_with_sigma(w2).0;
                let fc2 = FiveCase::from_twotrack(&nf2);
                let hc = h1.compose(h2, &mut pool);
                let nfc = nf1.compose(&nf2);
                let fcc = fc1.compose(&fc2);
                for &st in &test_states {
                    let (ref_out, ref_st) = ref_unrle(&cat, st);
                    assert_eq!(
                        hc.eval(st, &pool),
                        (ref_st, ref_out.len() as u32),
                        "Hybrid mismatch on {:?} ++ {:?} from {:?}",
                        w1,
                        w2,
                        st
                    );
                    assert_eq!(nfc.eval(st), (ref_st, ref_out.len() as u32));
                    let c = st.classify(fcc.first_b) as usize;
                    assert_eq!((fcc.exits[c], fcc.lens[c]), (ref_st, ref_out.len() as u32));
                }
            }
        }
    }

    #[test]
    fn crc_combine_and_speculative_repair_exact() {
        let k = Kernels::detect();
        let pieces: &[&[u8]] = &[
            b"hello world aa",
            b"aa\x07this is a seam quartet! bbb",
            b"b\x00and another one zzzz\x04end",
            b"aaaa", // ends pending!
            b"\x09after pending!",
        ];
        let mut whole_raw = Vec::new();
        for p in pieces {
            whole_raw.extend_from_slice(p);
        }
        let (want_out, want_st) = ref_unrle(&whole_raw, RleState::IDLE);
        let want_crc = crc::crc32(&want_out, k);

        let mut pool = Vec::new();
        let segs: Vec<_> = pieces
            .iter()
            .map(|p| speculative_settle_segment(p, true, &mut pool, k))
            .collect();

        let mut enter = RleState::IDLE;
        let mut crc_reg = !0u32;
        let mut got_out = Vec::new();
        for seg in &segs {
            let (next_st, expected_len) = seg.summary.eval(enter, &pool);
            if needs_head_repair(seg, enter, &pool) {
                let (head, tail, c0) = repair_segment_for_enter(seg, enter, k);
                assert_eq!(head.len() + tail.len(), expected_len as usize);
                got_out.extend_from_slice(&head);
                got_out.extend_from_slice(tail);
                crc_reg = crc_combine_raw(crc_reg, c0, head.len() + tail.len());
            } else {
                assert_eq!(seg.out_bytes.len(), expected_len as usize);
                got_out.extend_from_slice(&seg.out_bytes);
                crc_reg = crc_combine_raw(crc_reg, seg.crc0_idle, seg.out_bytes.len());
            }
            enter = next_st;
        }
        assert_eq!(enter, want_st);
        assert_eq!(got_out, want_out);
        assert_eq!(!crc_reg, want_crc);
    }

    #[test]
    fn periodic_power_exact() {
        let mut pool = Vec::new();
        // (aa)^100 promotes to ("run", 'a', 200)
        let h_aa = HybridSummary::from_bytes(b"aa", &mut pool);
        let h_pow = h_aa.pow(100, &mut pool);
        let (want, want_st) = ref_unrle(&vec![b'a'; 200], RleState::IDLE);
        assert_eq!(h_pow.eval(RleState::IDLE, &pool), (want_st, want.len() as u32));

        // (aaba)^100 stays QF4!
        let h_aaba = HybridSummary::from_bytes(b"aaba", &mut pool);
        let h_pow2 = h_aaba.pow(100, &mut pool);
        assert!(h_pow2.is_qf4());
        let mut rep = Vec::new();
        for _ in 0..100 {
            rep.extend_from_slice(b"aaba");
        }
        let (want2, want_st2) = ref_unrle(&rep, RleState::IDLE);
        assert_eq!(h_pow2.eval(RleState::IDLE, &pool), (want_st2, want2.len() as u32));
    }

    #[test]
    fn c5_r0_interior_start_take_n_and_run_unfinished_parity() {
        let k = Kernels::detect();
        // Model an Open-block tour starting at interior offset r0 > 0 within word 0,
        // crossing word seams, and clipped to arbitrary n (including mid-quartet!).
        let words: &[&[u8]] = &[
            b"xyz_aa",      // r0 = 4 -> suffix "aa"
            b"aa\x03mid",   // completes seam quartet aaaa\x03
            b"tail_bbbb",   // ends with quartet bbbb!
            b"\x02done",    // count byte 2 + "done"
        ];
        let mut full_after_r0 = Vec::new();
        full_after_r0.extend_from_slice(&words[0][4..]);
        for w in &words[1..] {
            full_after_r0.extend_from_slice(w);
        }

        // Test every possible truncation length n in 1..=full_after_r0.len()
        let mut pool = Vec::new();
        for n in 1..=full_after_r0.len() {
            // Split clipped tour into word pieces (starting at r0=4 in word 0)
            let mut rem = n;
            let mut acc = HybridSummary::EMPTY;
            let mut raw_pieces: Vec<&[u8]> = Vec::new();
            for (wi, &w) in words.iter().enumerate() {
                if rem == 0 {
                    break;
                }
                let slice = if wi == 0 { &w[4..] } else { w };
                let take = rem.min(slice.len());
                let piece = &slice[..take];
                raw_pieces.push(piece);
                let h = HybridSummary::from_bytes(piece, &mut pool);
                acc = acc.compose(h, &mut pool);
                rem -= take;
            }
            let clipped = &full_after_r0[..n];
            let (st, out_len) = acc.eval(RleState::IDLE, &pool);

            // Check exact parity against shipped mibz2::rle::unrle (including RunUnfinished!)
            let mut shipped_out = Vec::new();
            let shipped_res = rle::unrle(clipped, &mut shipped_out, k);
            if st.is_pending() {
                assert!(
                    shipped_res.is_err(),
                    "n={n}: summary reported RunUnfinished (pending), but mibz2::rle::unrle succeeded!"
                );
            } else {
                shipped_res.unwrap_or_else(|e| {
                    panic!("n={n}: summary reported valid exit {st:?}, but mibz2::rle::unrle errored: {e:?}")
                });
                assert_eq!(out_len as usize, shipped_out.len(), "n={n}: output len mismatch");

                // Also verify speculative settle + seam repair + GF(2) CRC matches exact bytes & CRC!
                let segs: Vec<_> = raw_pieces
                    .iter()
                    .map(|p| speculative_settle_segment(p, true, &mut pool, k))
                    .collect();
                let mut enter = RleState::IDLE;
                let mut crc_reg = !0u32;
                let mut got = Vec::new();
                for seg in &segs {
                    let (nst, elen) = seg.summary.eval(enter, &pool);
                    if needs_head_repair(seg, enter, &pool) {
                        let (head, tail, c0) = repair_segment_for_enter(seg, enter, k);
                        assert_eq!(head.len() + tail.len(), elen as usize);
                        got.extend_from_slice(&head);
                        got.extend_from_slice(tail);
                        crc_reg = crc_combine_raw(crc_reg, c0, elen as usize);
                    } else {
                        got.extend_from_slice(&seg.out_bytes);
                        crc_reg = crc_combine_raw(crc_reg, seg.crc0_idle, seg.out_bytes.len());
                    }
                    enter = nst;
                }
                assert_eq!(enter, st);
                assert_eq!(got, shipped_out);
                assert_eq!(!crc_reg, crc::crc32(&shipped_out, k));
            }
        }
    }

    #[test]
    fn c5_short_cycle_repeat_and_crc_repeat_exact() {
        let k = Kernels::detect();
        let mut pool = Vec::new();

        // Case 1: QF4-preserving short cycle (aaba)^q + truncated prefix of length rem_n
        let cyc_qf4 = b"aaba";
        let h_qf4 = HybridSummary::from_bytes(cyc_qf4, &mut pool);
        assert!(h_qf4.is_qf4());
        let c0_qf4 = crc::update_with(0, cyc_qf4, k);

        for &q in &[1u32, 2, 7, 31, 100] {
            let h_q = h_qf4.pow(q, &mut pool);
            assert!(h_q.is_qf4());
            let mut raw = Vec::new();
            for _ in 0..q {
                raw.extend_from_slice(cyc_qf4);
            }
            let (st, len) = h_q.eval(RleState::IDLE, &pool);
            assert!(!st.is_pending());
            assert_eq!(len as usize, raw.len());
            let (c0_rep, rep_len) = crc_repeat_raw(c0_qf4, cyc_qf4.len(), q as usize);
            assert_eq!(rep_len, raw.len());
            let got_crc = !crc_combine_raw(!0u32, c0_rep, rep_len);
            assert_eq!(got_crc, crc::crc32(&raw, k));
        }

        // Case 2: Promoting short cycle (aa)^q clipped to arbitrary n (hits RunUnfinished when n % 5 == 4!)
        let cyc_mono = b"aa";
        let h_mono = HybridSummary::from_bytes(cyc_mono, &mut pool);
        for n in 1usize..=27 {
            let full_reps = (n / 2) as u32;
            let rem = n % 2;
            let mut h_total = h_mono.pow(full_reps, &mut pool);
            if rem > 0 {
                let h_rem = HybridSummary::from_bytes(&cyc_mono[..rem], &mut pool);
                h_total = h_total.compose(h_rem, &mut pool);
            }
            let raw = vec![b'a'; n];
            let (st, out_len) = h_total.eval(RleState::IDLE, &pool);
            let mut shipped_out = Vec::new();
            let shipped_res = rle::unrle(&raw, &mut shipped_out, k);
            if n % 5 == 4 {
                assert!(st.is_pending(), "n={n}: expected RunUnfinished pending state");
                assert!(shipped_res.is_err());
            } else {
                assert!(!st.is_pending(), "n={n}: unexpected pending state");
                shipped_res.unwrap();
                assert_eq!(out_len as usize, shipped_out.len());
            }
        }
    }
}

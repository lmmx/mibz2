#![forbid(unsafe_code)]
//! Exact fixed-budget linear sequential generator detectors and periodicity classifiers:
//! - Class A: F_2 8-bitplane Berlekamp-Massey (bit-packed), exact F_2[x] polynomial LCM,
//!   and Ho-Kalman minimal joint state dimension (block-Hankel rank over F_2).
//! - Class B: GF(2^8) byte-field Berlekamp-Massey (AES polynomial x^8+x^4+x^3+x+1).
//! - Class C1: Z/256Z finite-difference arithmetic laws (Delta^r = 0 mod 256, r in 1..=4).
//! - Class C2: Pigeonhole sparse-exception F_2 bitplane LSM detector.
//! - Strict periodicity and already-absorbed Open exclusion classifier.

/// Arbitrary-degree polynomial over F_2 stored as little-endian u64 limbs.
/// Bit `i` is the coefficient of x^i.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyF2 {
    limbs: Vec<u64>,
}

impl PolyF2 {
    pub fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    pub fn one() -> Self {
        Self { limbs: vec![1] }
    }

    pub fn from_bits_slice(bits: &[u8]) -> Self {
        let mut p = Self::zero();
        for (i, &b) in bits.iter().enumerate() {
            if (b & 1) != 0 {
                p.set_bit(i);
            }
        }
        p.trim();
        p
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub fn degree(&self) -> Option<usize> {
        let last = self.limbs.len().checked_sub(1)?;
        let w = self.limbs[last];
        debug_assert!(w != 0);
        Some(last * 64 + (63 - w.leading_zeros() as usize))
    }

    #[inline]
    pub fn get_bit(&self, i: usize) -> bool {
        let w = i >> 6;
        if w >= self.limbs.len() {
            false
        } else {
            ((self.limbs[w] >> (i & 63)) & 1) != 0
        }
    }

    #[inline]
    pub fn set_bit(&mut self, i: usize) {
        let w = i >> 6;
        if w >= self.limbs.len() {
            self.limbs.resize(w + 1, 0);
        }
        self.limbs[w] |= 1u64 << (i & 63);
    }

    #[inline]
    fn xor_bit(&mut self, i: usize) {
        let w = i >> 6;
        if w >= self.limbs.len() {
            self.limbs.resize(w + 1, 0);
        }
        self.limbs[w] ^= 1u64 << (i & 63);
    }

    fn trim(&mut self) {
        while matches!(self.limbs.last(), Some(&0)) {
            self.limbs.pop();
        }
    }

    /// Multiply by x^shift and XOR into `self`.
    fn xor_shl(&mut self, other: &PolyF2, shift: usize) {
        if other.is_zero() {
            return;
        }
        let word_shift = shift >> 6;
        let bit_shift = shift & 63;
        let need = other.limbs.len() + word_shift + usize::from(bit_shift != 0);
        if self.limbs.len() < need {
            self.limbs.resize(need, 0);
        }
        if bit_shift == 0 {
            for (i, &w) in other.limbs.iter().enumerate() {
                self.limbs[i + word_shift] ^= w;
            }
        } else {
            let rshift = 64 - bit_shift;
            for (i, &w) in other.limbs.iter().enumerate() {
                self.limbs[i + word_shift] ^= w << bit_shift;
                self.limbs[i + word_shift + 1] ^= w >> rshift;
            }
        }
        self.trim();
    }

    pub fn mul(&self, other: &PolyF2) -> PolyF2 {
        if self.is_zero() || other.is_zero() {
            return PolyF2::zero();
        }
        let mut out = PolyF2::zero();
        for (wi, &w) in other.limbs.iter().enumerate() {
            let mut rem = w;
            while rem != 0 {
                let b = rem.trailing_zeros() as usize;
                out.xor_shl(self, wi * 64 + b);
                rem &= rem - 1;
            }
        }
        out
    }

    pub fn div_rem(&self, divisor: &PolyF2) -> (PolyF2, PolyF2) {
        let d_deg = divisor.degree().expect("division by zero polynomial");
        let mut rem = self.clone();
        let mut quot = PolyF2::zero();
        while let Some(r_deg) = rem.degree() {
            if r_deg < d_deg {
                break;
            }
            let shift = r_deg - d_deg;
            quot.xor_bit(shift);
            rem.xor_shl(divisor, shift);
        }
        quot.trim();
        (quot, rem)
    }

    pub fn gcd(a: &PolyF2, b: &PolyF2) -> PolyF2 {
        let mut x = a.clone();
        let mut y = b.clone();
        while !y.is_zero() {
            let (_, r) = x.div_rem(&y);
            x = y;
            y = r;
        }
        x
    }

    pub fn lcm(a: &PolyF2, b: &PolyF2) -> PolyF2 {
        if a.is_zero() || b.is_zero() {
            return PolyF2::zero();
        }
        let g = Self::gcd(a, b);
        let (q, r) = a.div_rem(&g);
        debug_assert!(r.is_zero());
        q.mul(b)
    }

    /// Construct the exact monic minimal annihilating polynomial of degree `l`:
    ///   m(x) = x^l * C(1/x) = sum_{j=0..=l} c_j * x^(l - j),
    /// where `c` is the connection polynomial from Berlekamp-Massey (`c_0 = 1`).
    pub fn annihilating_from_connection(l: usize, c: &PolyF2) -> PolyF2 {
        let mut m = PolyF2::zero();
        for j in 0..=l {
            if c.get_bit(j) {
                m.set_bit(l - j);
            }
        }
        m.trim();
        debug_assert_eq!(m.degree(), Some(l));
        m
    }

    /// Convert a monic annihilating polynomial `m(x)` of degree `l` back to its
    /// connection polynomial `C(x) = x^l * m(1/x)`.
    pub fn connection_from_annihilating(m: &PolyF2) -> (usize, PolyF2) {
        let l = m.degree().expect("non-zero annihilating polynomial");
        let mut c = PolyF2::zero();
        for j in 0..=l {
            if m.get_bit(l - j) {
                c.set_bit(j);
            }
        }
        c.trim();
        (l, c)
    }
}

/// Exact F_2 Berlekamp-Massey for sequences up to `max_len <= 1024` bits.
/// Returns `(linear_complexity, connection_poly)` where `connection_poly` has bit 0 = 1
/// and satisfies `s[t] ^ XOR_{j=1..=L} (c_j & s[t-j]) == 0` for all `L <= t < bits.len()`.
///
/// If `early_stop_budget` is `Some(b)`, stops early and returns `None` as soon as `L > b`.
pub fn bm_f2(bits: &[u8], early_stop_budget: Option<usize>) -> Option<(usize, PolyF2)> {
    let n = bits.len();
    if n == 0 {
        return Some((0, PolyF2::one()));
    }
    if n <= 128 {
        return bm_f2_u128(bits, early_stop_budget);
    }
    bm_f2_wide(bits, early_stop_budget)
}

#[inline]
pub fn bm_f2_u128(bits: &[u8], early_stop_budget: Option<usize>) -> Option<(usize, PolyF2)> {
    debug_assert!(bits.len() <= 128);
    let mut c: u128 = 1;
    let mut b: u128 = 1;
    let mut l: usize = 0;
    let mut m: usize = 1;
    let mut rev_hist: u128 = 0;
    for (idx, &bit) in bits.iter().enumerate() {
        rev_hist = (rev_hist << 1) | u128::from(bit & 1);
        let d = ((c & rev_hist).count_ones() & 1) != 0;
        if d {
            let t = c;
            if m < 128 {
                c ^= b << m;
            }
            if 2 * l <= idx {
                l = idx + 1 - l;
                if let Some(budget) = early_stop_budget {
                    if l > budget {
                        return None;
                    }
                }
                b = t;
                m = 1;
            } else {
                m += 1;
            }
        } else {
            m += 1;
        }
    }
    let mut poly = PolyF2::zero();
    let lo = c as u64;
    let hi = (c >> 64) as u64;
    if hi != 0 {
        poly.limbs = vec![lo, hi];
    } else if lo != 0 {
        poly.limbs = vec![lo];
    }
    Some((l, poly))
}

/// Bit-packed F_2 Berlekamp-Massey for sequences up to 1024 bits (16 x u64 limbs).
pub fn bm_f2_wide(bits: &[u8], early_stop_budget: Option<usize>) -> Option<(usize, PolyF2)> {
    let n = bits.len();
    let words = (n + 64) / 64;
    let mut c = vec![0u64; words];
    let mut b = vec![0u64; words];
    let mut tmp = vec![0u64; words];
    let mut rev_hist = vec![0u64; words];
    c[0] = 1;
    b[0] = 1;
    let mut l: usize = 0;
    let mut m: usize = 1;
    for (idx, &bit) in bits.iter().enumerate() {
        // Shift rev_hist left by 1 and insert bit at position 0.
        let mut carry = u64::from(bit & 1);
        let active_words = (idx >> 6) + 1;
        for w in rev_hist.iter_mut().take(active_words) {
            let next_carry = *w >> 63;
            *w = (*w << 1) | carry;
            carry = next_carry;
        }
        // Compute discrepancy = parity(c & rev_hist) over active limbs.
        let mut ones = 0u32;
        let c_words = (l >> 6) + 1;
        for k in 0..c_words.min(active_words) {
            ones ^= (c[k] & rev_hist[k]).count_ones();
        }
        if (ones & 1) != 0 {
            let need_update_b = 2 * l <= idx;
            if need_update_b {
                tmp.copy_from_slice(&c);
            }
            // c ^= b << m
            let ws = m >> 6;
            let bs = m & 63;
            if bs == 0 {
                for k in 0..words.saturating_sub(ws) {
                    c[k + ws] ^= b[k];
                }
            } else {
                let rs = 64 - bs;
                for k in 0..words.saturating_sub(ws) {
                    c[k + ws] ^= b[k] << bs;
                    if k + ws + 1 < words {
                        c[k + ws + 1] ^= b[k] >> rs;
                    }
                }
            }
            if need_update_b {
                l = idx + 1 - l;
                if let Some(budget) = early_stop_budget {
                    if l > budget {
                        return None;
                    }
                }
                b.copy_from_slice(&tmp);
                m = 1;
            } else {
                m += 1;
            }
        } else {
            m += 1;
        }
    }
    let mut poly = PolyF2 { limbs: c };
    poly.trim();
    Some((l, poly))
}

/// Scalar reference F_2 Berlekamp-Massey for cross-checking unit tests.
pub fn bm_f2_reference(bits: &[u8]) -> (usize, Vec<u8>) {
    let n = bits.len();
    let mut c = vec![0u8; n + 1];
    let mut b = vec![0u8; n + 1];
    c[0] = 1;
    b[0] = 1;
    let mut l = 0usize;
    let mut m = 1usize;
    for i in 0..n {
        let mut d = bits[i] & 1;
        for j in 1..=l {
            d ^= c[j] & (bits[i - j] & 1);
        }
        if d != 0 {
            let t = c.clone();
            for j in 0..=(n - m) {
                c[j + m] ^= b[j];
            }
            if 2 * l <= i {
                l = i + 1 - l;
                b = t;
                m = 1;
            } else {
                m += 1;
            }
        } else {
            m += 1;
        }
    }
    c.truncate(l + 1);
    (l, c)
}

/// Verify that `bits[start..]` satisfies connection polynomial `(l, c)` over F_2.
pub fn verify_f2_recurrence(bits: &[u8], l: usize, c: &PolyF2, verify_from: usize) -> bool {
    let start = verify_from.max(l);
    for t in start..bits.len() {
        let mut acc = bits[t] & 1;
        for j in 1..=l {
            if c.get_bit(j) {
                acc ^= bits[t - j] & 1;
            }
        }
        if acc != 0 {
            return false;
        }
    }
    true
}

/// Exact minimal state dimension of an 8-output F_2 linear sequential machine generating
/// `bytes[0..fit_len]` via the F_2 rank of the block Hankel matrix of height `horizon`
/// (with `horizon = l_lcm + 1 <= 65` and width `fit_len - l_lcm <= 128`).
pub fn ho_kalman_rank_f2(bytes: &[u8], l_lcm: usize) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    let cols = bytes.len().saturating_sub(l_lcm).min(128);
    if cols == 0 {
        return 0;
    }
    let rows_per_block = l_lcm + 1;
    // Gaussian elimination on rows packed into u128 (up to 128 columns).
    let mut basis: Vec<u128> = Vec::with_capacity(65);
    for lag in 0..rows_per_block {
        for plane in 0..8usize {
            let mut row: u128 = 0;
            for col in 0..cols {
                let bit = (bytes[col + lag] >> plane) & 1;
                if bit != 0 {
                    row |= 1u128 << col;
                }
            }
            for &b in &basis {
                let lead = b.trailing_zeros();
                if ((row >> lead) & 1) != 0 {
                    row ^= b;
                }
            }
            if row != 0 {
                basis.push(row);
            }
        }
    }
    basis.len()
}

/// GF(2^8) arithmetic with fixed AES modulus x^8 + x^4 + x^3 + x + 1 (0x11B).
pub struct Gf256 {
    exp: [u8; 512],
    log: [u8; 256],
}

impl Gf256 {
    pub fn new() -> Self {
        // Generator 0x03 (x + 1) has order 255 in GF(2^8) mod 0x11B.
        let mut exp = [0u8; 512];
        let mut log = [0u8; 256];
        let mut x = 1u8;
        for i in 0..255usize {
            exp[i] = x;
            exp[i + 255] = x;
            log[usize::from(x)] = i as u8;
            // Multiply x by 0x03 = (x << 1) ^ x mod 0x11B
            let x2 = (x << 1) ^ if (x & 0x80) != 0 { 0x1b } else { 0 };
            x ^= x2;
        }
        exp[510] = exp[0];
        exp[511] = exp[1];
        Self { exp, log }
    }

    #[inline(always)]
    pub fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[usize::from(self.log[usize::from(a)]) + usize::from(self.log[usize::from(b)])]
        }
    }

    #[inline(always)]
    pub fn inv(&self, a: u8) -> u8 {
        debug_assert!(a != 0);
        let l = usize::from(self.log[usize::from(a)]);
        self.exp[255 - l]
    }

    #[inline(always)]
    pub fn div(&self, a: u8, b: u8) -> u8 {
        debug_assert!(b != 0);
        if a == 0 {
            0
        } else {
            let la = usize::from(self.log[usize::from(a)]);
            let lb = usize::from(self.log[usize::from(b)]);
            self.exp[la + 255 - lb]
        }
    }

    /// Exact Berlekamp-Massey over GF(2^8).
    /// Returns `(L, C)` where `C[0] = 1` and `s[t] ^ sum_{j=1..=L} C[j]*s[t-j] == 0`.
    pub fn bm(&self, seq: &[u8], early_stop_budget: Option<usize>) -> Option<(usize, Vec<u8>)> {
        let n = seq.len();
        let mut c = vec![0u8; n + 1];
        let mut b = vec![0u8; n + 1];
        c[0] = 1;
        b[0] = 1;
        let mut l = 0usize;
        let mut m = 1usize;
        let mut bb = 1u8;
        for i in 0..n {
            let mut d = seq[i];
            for j in 1..=l {
                d ^= self.mul(c[j], seq[i - j]);
            }
            if d == 0 {
                m += 1;
            } else {
                let coef = self.div(d, bb);
                let need_update = 2 * l <= i;
                let t = if need_update { Some(c.clone()) } else { None };
                for j in 0..=(n - m) {
                    let bj = b[j];
                    if bj != 0 {
                        c[j + m] ^= self.mul(coef, bj);
                    }
                }
                if let Some(prev_c) = t {
                    l = i + 1 - l;
                    if let Some(budget) = early_stop_budget {
                        if l > budget {
                            return None;
                        }
                    }
                    b = prev_c;
                    bb = d;
                    m = 1;
                } else {
                    m += 1;
                }
            }
        }
        c.truncate(l + 1);
        Some((l, c))
    }

    pub fn verify_recurrence(&self, seq: &[u8], l: usize, c: &[u8], verify_from: usize) -> bool {
        let start = verify_from.max(l);
        for t in start..seq.len() {
            let mut acc = seq[t];
            for j in 1..=l {
                acc ^= self.mul(c[j], seq[t - j]);
            }
            if acc != 0 {
                return false;
            }
        }
        true
    }
}

impl Default for Gf256 {
    fn default() -> Self {
        Self::new()
    }
}

/// Class C1: Check smallest order `r in 1..=max_order` (up to 4) such that
/// `Delta^r seq[t] == 0 (mod 256)` for all `t >= r`.
pub fn check_mod256_diff(seq: &[u8], max_order: usize) -> Option<usize> {
    if seq.len() <= max_order {
        return None;
    }
    let mut cur = seq.to_vec();
    for r in 1..=max_order {
        let mut all_zero = true;
        for i in 0..(cur.len() - 1) {
            let d = cur[i + 1].wrapping_sub(cur[i]);
            cur[i] = d;
            if d != 0 {
                all_zero = false;
            }
        }
        cur.pop();
        if all_zero {
            return Some(r);
        }
    }
    None
}

/// Exact minimal period of a slice via KMP prefix function: `n - pi[n-1]`.
pub fn minimal_period_bytes(s: &[u8]) -> usize {
    let n = s.len();
    if n <= 1 {
        return n;
    }
    let mut pi = vec![0usize; n];
    let mut j = 0usize;
    for i in 1..n {
        while j > 0 && s[i] != s[j] {
            j = pi[j - 1];
        }
        if s[i] == s[j] {
            j += 1;
        }
        pi[i] = j;
    }
    n - pi[n - 1]
}

/// Exact check whether `s` is eventually periodic with transient `t0 in 0..=n/2`
/// and period `p in 1..=min(budget, (n - t0)/2)` such that `s[t] == s[t - p]` for all `t >= t0 + p`.
/// Returns `Some((t0, p))` with minimal `p` (then minimal `t0`), or `None`.
pub fn find_eventually_periodic_bytes(s: &[u8], budget: usize) -> Option<(usize, usize)> {
    let n = s.len();
    let max_p = budget.min(n / 2);
    for p in 1..=max_p {
        // Find the largest index `t >= p` where `s[t] != s[t - p]`.
        let mut last_mismatch: Option<usize> = None;
        for t in (p..n).rev() {
            if s[t] != s[t - p] {
                last_mismatch = Some(t);
                break;
            }
        }
        match last_mismatch {
            None => return Some((0, p)),
            Some(lm) => {
                // Periodicity holds for all t >= lm + 1, so t0 + p = lm + 1 => t0 = lm + 1 - p.
                let t0 = lm + 1 - p;
                if t0 <= n / 2 && n - t0 >= 2 * p {
                    return Some((t0, p));
                }
            }
        }
    }
    None
}

/// Same eventual-periodicity check on a single bit-plane (values 0/1).
pub fn is_plane_eventually_periodic(bits: &[u8], budget: usize) -> Option<(usize, usize)> {
    find_eventually_periodic_bytes(bits, budget)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeriodicityClass {
    AlreadyAbsorbedOpen,
    PeriodicShort { period: usize },
    EventuallyPeriodicShort { transient: usize, period: usize },
    MultiPeriodSuperposition { max_plane_period: usize },
    GenuinelyNonperiodic,
}

/// Strict deterministic periodicity and Open-absorption classifier per PROTOCOL.md §1.4.
pub fn classify_window(window: &[u8], open_edges: usize, budget: usize) -> PeriodicityClass {
    if open_edges <= 2 {
        return PeriodicityClass::AlreadyAbsorbedOpen;
    }
    let n = window.len();
    let p_min = minimal_period_bytes(window);
    if p_min <= budget || 2 * p_min <= n {
        return PeriodicityClass::PeriodicShort { period: p_min };
    }
    if let Some((t0, p)) = find_eventually_periodic_bytes(window, budget) {
        return PeriodicityClass::EventuallyPeriodicShort {
            transient: t0,
            period: p,
        };
    }
    // Check if every single bit-plane is individually periodic / eventually periodic with p <= budget.
    let mut max_p = 0usize;
    let mut all_planes_periodic = true;
    let mut plane_buf = vec![0u8; n];
    for plane in 0..8usize {
        for (dst, &byte) in plane_buf.iter_mut().zip(window.iter()) {
            *dst = (byte >> plane) & 1;
        }
        if let Some((_, p)) = is_plane_eventually_periodic(&plane_buf, budget) {
            max_p = max_p.max(p);
        } else {
            all_planes_periodic = false;
            break;
        }
    }
    if all_planes_periodic {
        return PeriodicityClass::MultiPeriodSuperposition {
            max_plane_period: max_p,
        };
    }
    PeriodicityClass::GenuinelyNonperiodic
}

/// Result of Class A (F_2 8-bitplane LSM) check on one window.
#[derive(Clone, Debug)]
pub struct ClassAResult {
    pub plane_complexities: [usize; 8],
    pub max_plane_l: usize,
    pub l_lcm: Option<usize>,
    pub d_min: Option<usize>,
    pub verified_exact: bool,
}

/// Evaluate Class A (F_2 8-bitplane LSM) on `window` with fit prefix `fit_len` and state budget `budget`.
/// If `compute_full_profile` is false, stops early as soon as any bit-plane exceeds `budget`.
pub fn eval_class_a(
    window: &[u8],
    fit_len: usize,
    budget: usize,
    compute_full_profile: bool,
) -> ClassAResult {
    let n = window.len();
    let fit = fit_len.min(n);
    let mut plane_l = [0usize; 8];
    let mut plane_polys: Vec<(usize, PolyF2)> = Vec::with_capacity(8);
    let mut plane_bits = vec![0u8; n];
    let mut all_under_budget = true;

    for (plane, plane_slot) in plane_l.iter_mut().enumerate() {
        for (dst, &byte) in plane_bits.iter_mut().zip(window.iter()) {
            *dst = (byte >> plane) & 1;
        }
        let early = if compute_full_profile {
            None
        } else {
            Some(budget)
        };
        match bm_f2(&plane_bits[..fit], early) {
            Some((l, c)) => {
                *plane_slot = l;
                if l > budget {
                    all_under_budget = false;
                }
                plane_polys.push((l, c));
            }
            None => {
                *plane_slot = budget + 1;
                all_under_budget = false;
                break;
            }
        }
    }

    let max_plane_l = plane_l.into_iter().max().unwrap_or(0);
    if !all_under_budget {
        return ClassAResult {
            plane_complexities: plane_l,
            max_plane_l,
            l_lcm: None,
            d_min: None,
            verified_exact: false,
        };
    }

    // Compute exact common annihilating polynomial LCM across all 8 bit-planes.
    let mut lcm_poly = PolyF2::one();
    for &(l, ref c) in &plane_polys {
        let m = PolyF2::annihilating_from_connection(l, c);
        lcm_poly = PolyF2::lcm(&lcm_poly, &m);
        if lcm_poly.degree().unwrap_or(0) > budget {
            return ClassAResult {
                plane_complexities: plane_l,
                max_plane_l,
                l_lcm: lcm_poly.degree(),
                d_min: None,
                verified_exact: false,
            };
        }
    }

    let (l_lcm, c_lcm) = PolyF2::connection_from_annihilating(&lcm_poly);
    // Verify the ENTIRE window (especially unseen suffix fit..n) under the common recurrence!
    let mut verified_exact = true;
    for plane in 0..8usize {
        for (dst, &byte) in plane_bits.iter_mut().zip(window.iter()) {
            *dst = (byte >> plane) & 1;
        }
        if !verify_f2_recurrence(&plane_bits, l_lcm, &c_lcm, l_lcm) {
            verified_exact = false;
            break;
        }
    }

    let d_min = if verified_exact {
        Some(ho_kalman_rank_f2(&window[..fit], l_lcm))
    } else {
        None
    };

    ClassAResult {
        plane_complexities: plane_l,
        max_plane_l,
        l_lcm: Some(l_lcm),
        d_min,
        verified_exact,
    }
}

/// Class C2: Pigeonhole sparse-exception F_2 bitplane LSM check on a window of length >= 256.
/// Splits into 4 consecutive 64-byte sub-blocks, runs Class A (budget=16, fit=32, verify=32)
/// on each sub-block. If any sub-block is a genuinely nonperiodic survivor with l_lcm <= 16,
/// propagates its common recurrence across the full window (forward from that sub-block,
/// and backward if c_{l_lcm} == 1) and returns the minimum exception byte count across the
/// full window.
pub fn eval_class_c2_sparse_exception(window: &[u8], open_edges: usize) -> Option<usize> {
    if window.len() < 256 || open_edges <= 2 {
        return None;
    }
    let mut best_exc: Option<usize> = None;
    let mut plane_bits = vec![0u8; window.len()];

    for sb in 0..4usize {
        let start = sb * 64;
        let sub = &window[start..start + 64];
        // Sub-block must itself be nonperiodic (excluding period <= 16 or <= 32).
        let sub_class = classify_window(sub, 3, 16);
        if sub_class != PeriodicityClass::GenuinelyNonperiodic {
            continue;
        }
        let mut lcm_poly = PolyF2::one();
        let mut ok = true;
        for plane in 0..8usize {
            let mut sb_bits = [0u8; 64];
            for (i, &byte) in sub.iter().enumerate() {
                sb_bits[i] = (byte >> plane) & 1;
            }
            if let Some((l, c)) = bm_f2_u128(&sb_bits[..32], Some(16)) {
                if !verify_f2_recurrence(&sb_bits, l, &c, 32) {
                    ok = false;
                    break;
                }
                let m = PolyF2::annihilating_from_connection(l, &c);
                lcm_poly = PolyF2::lcm(&lcm_poly, &m);
                if lcm_poly.degree().unwrap_or(0) > 16 {
                    ok = false;
                    break;
                }
            } else {
                ok = false;
                break;
            }
        }
        if !ok {
            continue;
        }
        let (l_lcm, c_lcm) = PolyF2::connection_from_annihilating(&lcm_poly);
        if l_lcm == 0 {
            continue;
        }
        // Reconstruct the full window from the clean seed `window[start..start+l_lcm]`:
        // forward for t >= start + l_lcm, and backward (if c_lcm[l_lcm] == 1) for t < start.
        let invertible = c_lcm.get_bit(l_lcm);
        let mut pred = vec![0u8; window.len()];
        pred[start..start + l_lcm].copy_from_slice(&window[start..start + l_lcm]);
        for plane in 0..8usize {
            for i in start..(start + l_lcm) {
                plane_bits[i] = (window[i] >> plane) & 1;
            }
            for t in (start + l_lcm)..window.len() {
                let mut bit = 0u8;
                for j in 1..=l_lcm {
                    if c_lcm.get_bit(j) {
                        bit ^= plane_bits[t - j];
                    }
                }
                plane_bits[t] = bit;
                pred[t] |= bit << plane;
            }
            if invertible {
                for t in (0..start).rev() {
                    // s[t + l_lcm] ^ sum_{j=1..l_lcm-1} c_j s[t + l_lcm - j] ^ s[t] = 0
                    let mut bit = plane_bits[t + l_lcm];
                    for j in 1..l_lcm {
                        if c_lcm.get_bit(j) {
                            bit ^= plane_bits[t + l_lcm - j];
                        }
                    }
                    plane_bits[t] = bit;
                    pred[t] |= bit << plane;
                }
            }
        }
        let eval_start = if invertible { 0 } else { start };
        let eval_len = window.len() - eval_start;
        if eval_len < 128 {
            continue;
        }
        let mut exc = 0usize;
        for t in eval_start..window.len() {
            if pred[t] != window[t] {
                exc += 1;
            }
        }
        best_exc = Some(best_exc.map_or(exc, |prev| prev.min(exc)));
    }
    best_exc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bm_f2_matches_reference_exhaustive_and_random() {
        // Exhaustive length 1..=12
        for len in 1..=12usize {
            let limit = 1usize << len;
            for mask in 0..limit {
                let bits: Vec<u8> = (0..len).map(|i| ((mask >> i) & 1) as u8).collect();
                let (l_ref, c_ref) = bm_f2_reference(&bits);
                let (l_fast, c_fast) = bm_f2(&bits, None).unwrap();
                assert_eq!(l_fast, l_ref, "len={len} mask={mask}");
                for (j, &cr) in c_ref.iter().enumerate().take(l_ref + 1) {
                    assert_eq!(c_fast.get_bit(j), cr != 0, "j={j}");
                }
            }
        }
        // Seeded lengths 64, 128, 256, 512
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for &len in &[64usize, 128, 200, 256, 384] {
            for _ in 0..40 {
                let mut bits = Vec::with_capacity(len);
                for _ in 0..len {
                    state = state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    bits.push(((state >> 33) & 1) as u8);
                }
                let (l_ref, c_ref) = bm_f2_reference(&bits);
                let (l_fast, c_fast) = bm_f2(&bits, None).unwrap();
                assert_eq!(l_fast, l_ref, "len={len}");
                for (j, &cr) in c_ref.iter().enumerate().take(l_ref + 1) {
                    assert_eq!(c_fast.get_bit(j), cr != 0);
                }
                assert!(verify_f2_recurrence(&bits, l_fast, &c_fast, l_fast));
            }
        }
    }

    #[test]
    fn periodicity_classifier_rejects_periodic_transient_and_superposition() {
        // Pure periodic (period 7)
        let per: Vec<u8> = (0..256).map(|i| b"abcdefg"[i % 7]).collect();
        assert_eq!(
            classify_window(&per, 100, 64),
            PeriodicityClass::PeriodicShort { period: 7 }
        );

        // Transient (5 bytes) + periodic (period 11)
        let mut trans = vec![b'X', b'Y', b'Z', b'!', b'?'];
        for i in 0..251 {
            trans.push(b"0123456789A"[i % 11]);
        }
        assert_eq!(
            classify_window(&trans, 100, 64),
            PeriodicityClass::EventuallyPeriodicShort {
                transient: 5,
                period: 11
            }
        );

        // Multi-period superposition: plane 0 period 7, plane 1 period 11, plane 2 period 13
        // Byte period = 7*11*13 = 1001 > 256, yet every bit-plane has period <= 13 <= 64!
        let superpos: Vec<u8> = (0..256)
            .map(|i| {
                let b0 = u8::from(i % 7 == 0);
                let b1 = u8::from(i % 11 == 0);
                let b2 = u8::from(i % 13 == 0);
                b0 | (b1 << 1) | (b2 << 2)
            })
            .collect();
        assert_eq!(
            classify_window(&superpos, 100, 64),
            PeriodicityClass::MultiPeriodSuperposition {
                max_plane_period: 13
            }
        );
    }

    #[test]
    fn gf256_bm_recovers_primitive_lfsr() {
        let gf = Gf256::new();
        // s[t] = 0x02*s[t-1] ^ 0x05*s[t-2] ^ 0x09*s[t-3] ^ 0x03*s[t-4]
        let mut s = vec![0x11u8, 0x22, 0x33, 0x44];
        for t in 4..256 {
            let next = gf.mul(0x02, s[t - 1])
                ^ gf.mul(0x05, s[t - 2])
                ^ gf.mul(0x09, s[t - 3])
                ^ gf.mul(0x03, s[t - 4]);
            s.push(next);
        }
        let (l, c) = gf.bm(&s[..16], Some(8)).unwrap();
        assert_eq!(l, 4);
        assert!(gf.verify_recurrence(&s, l, &c, 16));
        assert_eq!(
            classify_window(&s, 100, 64),
            PeriodicityClass::GenuinelyNonperiodic
        );
    }

    #[test]
    fn mod256_diff_detects_nonperiodic_ramp() {
        // y[t] = (7 + 3*t) mod 256 -> period 256, Delta^2 = 0
        let ramp: Vec<u8> = (0..256)
            .map(|t| 7u8.wrapping_add(3u8.wrapping_mul(t as u8)))
            .collect();
        assert_eq!(check_mod256_diff(&ramp, 4), Some(2));
        // Note: plane 0 has period 2, plane 1 period 4, ..., plane 6 period 128 > 64!
        assert_eq!(
            classify_window(&ramp, 100, 64),
            PeriodicityClass::GenuinelyNonperiodic
        );
    }
}

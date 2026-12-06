#![forbid(unsafe_code)]
//! Executable positive-control witness for Section 5 (Subfield-Coset First-Return Theorem)
//! and Section 6 (Fixed-Batch Observability-Matrix Emitter & One-Pass Recogniser) of
//! `standardisation-and-first-return-induction-synthesis.md`.

use crate::algebra::{classify_window, eval_class_a, PeriodicityClass};
use std::collections::HashSet;

/// Primitive LFSR companion map on F_2^d:
///   b(x) = parity(c_mask & x), with c_0 = 1 (bit 0 of `c_mask` is 1),
///   A(x) = (x >> 1) | (b(x) << (d - 1)).
/// Column: L[i] = b(i + 1) for 0 <= i < 2^d - 1.
#[derive(Clone, Debug)]
pub struct LfsrColumnSpec {
    pub d: u32,
    /// Feedback mask c = sum_{j=0..d} c_j * 2^j, with c_0 == 1.
    pub c_mask: u32,
}

impl LfsrColumnSpec {
    /// Primitive d=12: x^12 + x^6 + x^4 + x + 1 -> c_mask bits {0, 1, 4, 6} = 0x0053?
    /// Let's verify primitivity directly by orbit order == 2^d - 1!
    /// For companion right-shift A(x) = (x >> 1) | (b(x) << (d-1)),
    /// the characteristic polynomial is x^d + sum_{j=0}^{d-1} c_j x^j (with c_0 = 1).
    pub fn primitive_d12() -> Self {
        // x^12 + x^6 + x^4 + x + 1 is primitive over F_2 (period 4095).
        Self {
            d: 12,
            c_mask: (1 << 0) | (1 << 1) | (1 << 4) | (1 << 6),
        }
    }

    /// Primitive d=16: x^16 + x^5 + x^3 + x^2 + 1 is primitive over F_2 (period 65535).
    pub fn primitive_d16() -> Self {
        Self {
            d: 16,
            c_mask: (1 << 0) | (1 << 2) | (1 << 3) | (1 << 5),
        }
    }

    #[inline(always)]
    pub fn n(&self) -> usize {
        (1usize << self.d) - 1
    }

    #[inline(always)]
    pub fn b(&self, x: u32) -> u8 {
        ((self.c_mask & x).count_ones() & 1) as u8
    }

    #[inline(always)]
    pub fn step_a(&self, x: u32) -> u32 {
        let bit = u32::from(self.b(x));
        (x >> 1) | (bit << (self.d - 1))
    }

    /// Inverse companion map A^{-1}(y):
    /// Since A(x) = (x >> 1) | (b(x) << (d-1)), bit (d-1) of y is b(x) = x_0 ^ parity((c_mask & ~1) & x),
    /// and bits 0..d-1 of y are x_1..x_{d-1}, so x_0 = y_{d-1} ^ parity((c_mask >> 1) & (y & ((1<<(d-1))-1))).
    #[inline(always)]
    pub fn step_a_inv(&self, y: u32) -> u32 {
        let low = y & ((1u32 << (self.d - 1)) - 1);
        let top = (y >> (self.d - 1)) & 1;
        let x0 = top ^ (((self.c_mask >> 1) & low).count_ones() & 1);
        (low << 1) | x0
    }

    /// Build the exact BWT L-column over symbols `{b'0', b'1'}` (or `{0u8, 1u8}`):
    /// `L[i] = base + b(i + 1)` for `0 <= i < 2^d - 1`.
    pub fn build_column(&self, zero_sym: u8, one_sym: u8) -> Vec<u8> {
        let n = self.n();
        let mut l = Vec::with_capacity(n);
        for i in 0..n {
            let bit = self.b((i + 1) as u32);
            l.push(if bit == 0 { zero_sym } else { one_sym });
        }
        l
    }

    /// Section 6 one-pass recogniser: scans L once without building any permutation table,
    /// acquires c_j = L[2^j - 1], verifies c_0 == 1 and L[x - 1] == parity(c & x) for all x = 1..=n.
    pub fn recognise_from_column(l: &[u8]) -> Option<(u32, u32, u8, u8)> {
        let n = l.len();
        let n_plus_1 = n + 1;
        if n < 3 || !n_plus_1.is_power_of_two() {
            return None;
        }
        let d = n_plus_1.trailing_zeros();
        // Identify the two ordered symbols from the first two positions (x=1, x=2).
        let mut min_sym = u8::MAX;
        let mut max_sym = u8::MIN;
        for &sym in l {
            if sym < min_sym {
                min_sym = sym;
            }
            if sym > max_sym {
                max_sym = sym;
            }
        }
        if min_sym == max_sym {
            return None;
        }
        let mut c_mask = 0u32;
        for x in 1..=n {
            let sym = l[x - 1];
            let bit = if sym == min_sym {
                0u32
            } else if sym == max_sym {
                1u32
            } else {
                return None;
            };
            if x.is_power_of_two() {
                let j = x.trailing_zeros();
                if bit == 1 {
                    c_mask |= 1u32 << j;
                }
            } else {
                let expected = (c_mask & (x as u32)).count_ones() & 1;
                if bit != expected {
                    return None;
                }
            }
        }
        if (c_mask & 1) == 0 {
            return None;
        }
        Some((d, c_mask, min_sym, max_sym))
    }
}

/// Summary of exhaustive Section 5 Theorem verification.
#[derive(Debug)]
pub struct Theorem5Receipt {
    pub d: u32,
    pub e: u32,
    pub f: u32,
    pub n: usize,
    pub h_de: usize,
    pub h_df: usize,
    pub section_e_size: usize,
    pub distinct_return_words: usize,
    pub recogniser_ok: bool,
}

/// Exhaustively verify all 5 claims of the Section 5 Theorem plus the Section 6 recogniser
/// for `(d, e, f)` with `f | e | d` and marked row `orig_ptr`.
pub fn verify_theorem_5(spec: &LfsrColumnSpec, e: u32, f: u32, orig_ptr: u32) -> Theorem5Receipt {
    let n = spec.n();
    assert!(spec.d.is_multiple_of(e) && e.is_multiple_of(f));
    let h_de = n / ((1usize << e) - 1);
    let h_ef = ((1usize << e) - 1) / ((1usize << f) - 1);
    let h_df = n / ((1usize << f) - 1);
    assert_eq!(h_de * h_ef, h_df);

    // Build column L over {b'0', b'1'}.
    let l = spec.build_column(b'0', b'1');

    // Claim 1: Check std(L)(i) == A(i+1) - 1 for ALL 0 <= i < n, and verify single primitive cycle!
    let mut c0 = 0usize;
    for &b in &l {
        if b == b'0' {
            c0 += 1;
        }
    }
    let mut rank0 = 0usize;
    let mut rank1 = c0;
    let mut lf = vec![0u32; n];
    for (i, &sym) in l.iter().enumerate() {
        let r = if sym == b'0' {
            let v = rank0;
            rank0 += 1;
            v
        } else {
            let v = rank1;
            rank1 += 1;
            v
        };
        lf[i] = r as u32;
        let expected_lf = spec.step_a((i + 1) as u32) - 1;
        assert_eq!(lf[i], expected_lf, "Claim 1 failed at row {i}");
        // Also verify A^{-1}(A(x)) == x
        assert_eq!(spec.step_a_inv(expected_lf + 1), (i + 1) as u32);
    }

    // Verify primitivity (single cycle of length n).
    let z = orig_ptr + 1;
    let mut cur = z;
    let mut orbit = Vec::with_capacity(n);
    let mut seen = vec![false; n + 1];
    for _ in 0..n {
        assert!(!seen[cur as usize], "not primitive: repeated state {cur}");
        seen[cur as usize] = true;
        orbit.push(cur);
        cur = spec.step_a(cur);
    }
    assert_eq!(cur, z, "orbit did not close at period n");

    // Claim 2 & 3: Coset section H_e = { A^{k * h_de}(z) : 0 <= k < 2^e - 1 }.
    let section_e_size = (1usize << e) - 1;
    let mut in_he = vec![false; n + 1];
    let mut he_states = Vec::with_capacity(section_e_size);
    for k in 0..section_e_size {
        let st = orbit[k * h_de];
        in_he[st as usize] = true;
        he_states.push(st);
    }
    let mut return_words: HashSet<Vec<u8>> = HashSet::with_capacity(section_e_size);
    let mut he_next = vec![0u32; n + 1];
    let mut he_word: Vec<Option<Vec<u8>>> = vec![None; n + 1];
    for (k, &st) in he_states.iter().enumerate() {
        let mut x = st;
        let mut word = Vec::with_capacity(h_de);
        let mut steps = 0usize;
        loop {
            word.push(spec.b(x));
            x = spec.step_a(x);
            steps += 1;
            if in_he[x as usize] {
                break;
            }
        }
        assert_eq!(steps, h_de, "Claim 2: constant return time failed");
        assert_eq!(
            x,
            he_states[(k + 1) % section_e_size],
            "Claim 2: induced transition mismatch"
        );
        return_words.insert(word.clone());
        he_next[st as usize] = x;
        he_word[st as usize] = Some(word);
    }
    // Claim 5: If h_de >= d, all 2^e - 1 return words are distinct.
    if h_de >= spec.d as usize {
        assert_eq!(
            return_words.len(),
            section_e_size,
            "Claim 5: return words not all distinct"
        );
    }

    // Claim 4: Nested induction f | e | d equals direct induction to H_f.
    let section_f_size = (1usize << f) - 1;
    let mut in_hf = vec![false; n + 1];
    let mut hf_states = Vec::with_capacity(section_f_size);
    for k in 0..section_f_size {
        let st = orbit[k * h_df];
        in_hf[st as usize] = true;
        hf_states.push(st);
    }
    for &st in &hf_states {
        // Direct return from st to H_f
        let mut x = st;
        let mut direct_word = Vec::with_capacity(h_df);
        let mut direct_clock = 0usize;
        loop {
            direct_word.push(spec.b(x));
            x = spec.step_a(x);
            direct_clock += 1;
            if in_hf[x as usize] {
                break;
            }
        }
        // Nested return via H_e
        let mut y = st;
        let mut nested_word = Vec::with_capacity(h_df);
        let mut nested_clock = 0usize;
        loop {
            nested_word.extend_from_slice(he_word[y as usize].as_ref().unwrap());
            y = he_next[y as usize];
            nested_clock += h_de;
            if in_hf[y as usize] {
                break;
            }
        }
        assert_eq!(y, x, "Claim 4: nested destination mismatch");
        assert_eq!(nested_clock, direct_clock, "Claim 4: nested clock mismatch");
        assert_eq!(nested_word, direct_word, "Claim 4: nested word mismatch");
    }

    // Verify Section 6 one-pass recogniser.
    let rec = LfsrColumnSpec::recognise_from_column(&l);
    let recogniser_ok = rec == Some((spec.d, spec.c_mask, b'0', b'1'));
    assert!(recogniser_ok, "Section 6 recogniser failed");

    Theorem5Receipt {
        d: spec.d,
        e,
        f,
        n,
        h_de,
        h_df,
        section_e_size,
        distinct_return_words: return_words.len(),
        recogniser_ok,
    }
}

/// Section 6 Fixed-Batch Observability-Matrix Emitter (w = 64, d = 16).
/// Precompiled coefficients:
/// - `j_cols[bit]` = A^{-64}(e_bit) (forward BWT walk uses FL = A^{-1}, emitting F[x] = L[FL(x)]!)
/// - `o_cols[bit]` = 64-bit output mask produced by basis vector e_bit over 64 consecutive FL steps.
///
/// Total coefficient footprint: 16 * 2 + 16 * 8 = 160 bytes (exactly d^2 + w*d = 1280 bits)!
///
/// We also provide a nibble-sliced lookup variant (`4 * 16 * (2 + 8) = 640 bytes`) that computes
/// the exact same linear map `O_64 x` and `J x` with 4 XORs per 64 emitted bytes.
#[derive(Clone)]
pub struct LfsrBatchEmitter16 {
    /// Column-major 16x16 jump matrix J = (A^{-1})^64: `j_cols[bit]` is image of `1 << bit`.
    pub j_cols: [u16; 16],
    /// Column-major 64x16 observability matrix O_64: bit `k` of `o_cols[bit]` is `b(FL^{k+1}(1 << bit))`.
    pub o_cols: [u64; 16],
    /// 4-bit nibble tables derived directly from `j_cols` and `o_cols` (640 bytes total).
    j_nib: [[u16; 16]; 4],
    o_nib: [[u64; 16]; 4],
    pub zero_sym: u8,
    pub one_sym: u8,
    pub spec: LfsrColumnSpec,
}

impl LfsrBatchEmitter16 {
    pub fn compile(spec: &LfsrColumnSpec, zero_sym: u8, one_sym: u8) -> Self {
        assert_eq!(spec.d, 16);
        let mut j_cols = [0u16; 16];
        let mut o_cols = [0u64; 16];
        // Note: In forward BWT order (matching `mibz2::bwt::walk` / `OpenCells`), starting at row `orig_ptr`:
        // state `x_0 = orig_ptr + 1`, step k advances `x_{k+1} = A^{-1}(x_k)` and emits `L[x_{k+1} - 1] = b(x_{k+1})`.
        for bit in 0..16usize {
            let mut x = 1u32 << bit;
            let mut bits64 = 0u64;
            for k in 0..64usize {
                x = spec.step_a_inv(x);
                if spec.b(x) != 0 {
                    bits64 |= 1u64 << k;
                }
            }
            j_cols[bit] = x as u16;
            o_cols[bit] = bits64;
        }
        let mut j_nib = [[0u16; 16]; 4];
        let mut o_nib = [[0u64; 16]; 4];
        for nib in 0..4usize {
            for val in 0..16usize {
                let mut jv = 0u16;
                let mut ov = 0u64;
                for b in 0..4usize {
                    if ((val >> b) & 1) != 0 {
                        jv ^= j_cols[nib * 4 + b];
                        ov ^= o_cols[nib * 4 + b];
                    }
                }
                j_nib[nib][val] = jv;
                o_nib[nib][val] = ov;
            }
        }
        Self {
            j_cols,
            o_cols,
            j_nib,
            o_nib,
            zero_sym,
            one_sym,
            spec: spec.clone(),
        }
    }

    /// Emit `n` bytes in forward BWT order using the 160-byte matrix directly (pure Boolean ops).
    pub fn emit_matrix_160b(&self, orig_ptr: u32, n: usize, out: &mut Vec<u8>) {
        out.clear();
        out.resize(n, self.zero_sym);
        let mut x = (orig_ptr + 1) as u16;
        let diff = self.one_sym.wrapping_sub(self.zero_sym);
        let mut pos = 0usize;
        while pos + 64 <= n {
            let mut bits64 = 0u64;
            let mut next_x = 0u16;
            let mut rem = x;
            while rem != 0 {
                let b = rem.trailing_zeros() as usize;
                bits64 ^= self.o_cols[b];
                next_x ^= self.j_cols[b];
                rem &= rem - 1;
            }
            x = next_x;
            let dst = &mut out[pos..pos + 64];
            let mut w = bits64;
            for byte in dst.iter_mut() {
                *byte = self.zero_sym.wrapping_add(diff.wrapping_mul((w & 1) as u8));
                w >>= 1;
            }
            pos += 64;
        }
        // Scalar tail (< 64 bytes)
        let mut xs = u32::from(x);
        while pos < n {
            xs = self.spec.step_a_inv(xs);
            out[pos] = if self.spec.b(xs) != 0 {
                self.one_sym
            } else {
                self.zero_sym
            };
            pos += 1;
        }
    }

    /// Emit `n` bytes in forward BWT order using the 640-byte nibble-sliced observability tables.
    pub fn emit_nibble_640b(&self, orig_ptr: u32, n: usize, out: &mut Vec<u8>) {
        out.clear();
        out.resize(n, self.zero_sym);
        let mut x = (orig_ptr + 1) as u16;
        let diff = self.one_sym.wrapping_sub(self.zero_sym);
        let mut pos = 0usize;
        while pos + 64 <= n {
            let n0 = (x & 0xF) as usize;
            let n1 = ((x >> 4) & 0xF) as usize;
            let n2 = ((x >> 8) & 0xF) as usize;
            let n3 = ((x >> 12) & 0xF) as usize;
            let bits64 =
                self.o_nib[0][n0] ^ self.o_nib[1][n1] ^ self.o_nib[2][n2] ^ self.o_nib[3][n3];
            x = self.j_nib[0][n0] ^ self.j_nib[1][n1] ^ self.j_nib[2][n2] ^ self.j_nib[3][n3];
            let dst = &mut out[pos..pos + 64];
            let mut w = bits64;
            for byte in dst.iter_mut() {
                *byte = self.zero_sym.wrapping_add(diff.wrapping_mul((w & 1) as u8));
                w >>= 1;
            }
            pos += 64;
        }
        let mut xs = u32::from(x);
        while pos < n {
            xs = self.spec.step_a_inv(xs);
            out[pos] = if self.spec.b(xs) != 0 {
                self.one_sym
            } else {
                self.zero_sym
            };
            pos += 1;
        }
    }
}

/// Positive-control calibration check: build an 8-bitplane nonperiodic byte stream from a single
/// primitive d=16 LFSR (8 distinct linear output functionals of the 16-bit state), plus the
/// 1-bit binary LFSR BWT output, and verify that Class A recovers 100% of windows as
/// `GenuinelyNonperiodic` with `l_lcm == 16`, `d_min == 16`, and `verified_exact == true`.
pub fn verify_detector_positive_controls() -> (usize, usize) {
    let spec = LfsrColumnSpec::primitive_d16();
    // 1. 1-bit LFSR BWT output (over {b'0', b'1'})
    let emitter = LfsrBatchEmitter16::compile(&spec, b'0', b'1');
    let mut bin_out = Vec::new();
    emitter.emit_nibble_640b(12345, spec.n(), &mut bin_out);
    let mut bin_ok = 0usize;
    for chunk in bin_out.as_chunks::<256>().0.iter().take(64) {
        let pclass = classify_window(chunk, 128, 64);
        assert_eq!(pclass, PeriodicityClass::GenuinelyNonperiodic);
        let res = eval_class_a(chunk, 128, 64, true);
        assert!(res.verified_exact);
        // Bit-plane 0 has irreducible degree-16 minimal polynomial p_16(x);
        // bit-planes 4 and 5 are constant 1 (b'0'=0x30, b'1'=0x31) with minimal poly (x+1);
        // hence exact LCM is (x+1)*p_16(x) of degree 17 and exact Ho-Kalman rank is 17.
        assert_eq!(res.l_lcm, Some(17));
        assert_eq!(res.d_min, Some(17));
        bin_ok += 1;
    }

    // 2. 8-bitplane LFSR byte stream: 8 independent linear functionals of the same 16-bit register!
    let masks: [u32; 8] = [
        0x0001, 0x0006, 0x0018, 0x0060, 0x0180, 0x0600, 0x1800, 0xE000,
    ];
    let mut x = 0xACE1u32;
    let mut byte_stream = Vec::with_capacity(16384);
    for _ in 0..16384 {
        let mut byte = 0u8;
        for (p, &m) in masks.iter().enumerate() {
            let bit = ((x & m).count_ones() & 1) as u8;
            byte |= bit << p;
        }
        byte_stream.push(byte);
        x = spec.step_a(x);
    }
    let mut byte_ok = 0usize;
    for chunk in byte_stream.as_chunks::<256>().0 {
        let pclass = classify_window(chunk, 128, 64);
        assert_eq!(pclass, PeriodicityClass::GenuinelyNonperiodic);
        let res = eval_class_a(chunk, 128, 64, true);
        assert!(res.verified_exact);
        assert_eq!(res.l_lcm, Some(16));
        assert_eq!(res.d_min, Some(16));
        byte_ok += 1;
    }
    (bin_ok, byte_ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theorem_5_d12_and_d16_exhaustive() {
        let r12 = verify_theorem_5(&LfsrColumnSpec::primitive_d12(), 6, 3, 17);
        assert_eq!(r12.n, 4095);
        assert_eq!(r12.h_de, 65);
        assert_eq!(r12.distinct_return_words, 63);
        assert!(r12.recogniser_ok);

        let r16 = verify_theorem_5(&LfsrColumnSpec::primitive_d16(), 8, 4, 12345);
        assert_eq!(r16.n, 65535);
        assert_eq!(r16.h_de, 257);
        assert_eq!(r16.distinct_return_words, 255);
        assert!(r16.recogniser_ok);
    }

    #[test]
    fn emitter_16_matches_reference_bwt_walk() {
        let spec = LfsrColumnSpec::primitive_d16();
        let l = spec.build_column(b'0', b'1');
        let orig_ptr = 12345u32;
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[usize::from(b)] += 1;
        }
        let mut tv = mibz2::bwt::TVector::default();
        mibz2::bwt::build(&l, &counts, &mut tv);
        let mut expected = Vec::new();
        mibz2::bwt::walk(&tv, orig_ptr, &mut expected);

        let em = LfsrBatchEmitter16::compile(&spec, b'0', b'1');
        let mut got1 = Vec::new();
        let mut got2 = Vec::new();
        em.emit_matrix_160b(orig_ptr, spec.n(), &mut got1);
        em.emit_nibble_640b(orig_ptr, spec.n(), &mut got2);
        assert_eq!(got1, expected);
        assert_eq!(got2, expected);
    }

    #[test]
    fn positive_controls_100_percent_detected() {
        let (bin_ok, byte_ok) = verify_detector_positive_controls();
        assert_eq!(bin_ok, 64);
        assert_eq!(byte_ok, 64);
    }
}

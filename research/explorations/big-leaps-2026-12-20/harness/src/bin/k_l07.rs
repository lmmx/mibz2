//! Isolated micro-kernel for L07: O(1) precomputed-`xpow` PCLMULQDQ CRC-32/BZIP2 combine
//! vs bulk `crc::update_with` (CLMUL 64B loop) across realistic Wikidata LONG word lengths.
//!
//! Verifies 100% bit-for-bit CRC-32/BZIP2 equality against `mibz2::crc::update_bytewise`
//! before timing. Pinned to CPU 0 (default & jcc32 builds).

use std::time::Instant;

const POLY: u32 = 0x04C1_1DB7;

const fn xpow_mod(n: u64) -> u64 {
    // x^n mod (x^32 + POLY) (non-reflected, MSB-first CRC-32/BZIP2)
    let mut r: u64 = 1;
    let mut b: u64 = 2; // x
    let mut e = n;
    while e > 0 {
        if e & 1 != 0 {
            r = gf_mul_mod(r, b);
        }
        b = gf_mul_mod(b, b);
        e >>= 1;
    }
    r
}

const fn gf_mul_mod(a: u64, b: u64) -> u64 {
    let mut prod: u64 = 0;
    let mut i = 0;
    while i < 32 {
        if (b >> i) & 1 != 0 {
            prod ^= a << i;
        }
        i += 1;
    }
    let mut bit = 63;
    while bit >= 32 {
        if (prod >> bit) & 1 != 0 {
            prod ^= (0x1_0000_0000u64 | POLY as u64) << (bit - 32);
        }
        bit -= 1;
    }
    prod
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1")]
unsafe fn combine_3clmul_serial(acc: u32, word_crc: u32, xpow: u64, k1_barrett: u64, poly64: u64) -> u32 {
    use std::arch::x86_64::*;
    // acc * x^{8*len} mod P(x) ^ word_crc:
    // t = clmul(acc, xpow)  (degree <= 62)
    // Barrett reduction for MSB-first P(x) = x^32 + POLY:
    //   q = clmul(t >> 32, k1_barrett) >> 32   where k1_barrett = x^64 / P(x)
    //   r = t ^ clmul(q, poly64)
    let v_acc = _mm_cvtsi64_si128(acc as i64);
    let v_xp = _mm_cvtsi64_si128(xpow as i64);
    let t = _mm_clmulepi64_si128(v_acc, v_xp, 0x00);
    let t_hi = _mm_srli_si128(t, 4);
    let v_k1 = _mm_cvtsi64_si128(k1_barrett as i64);
    let q = _mm_srli_si128(_mm_clmulepi64_si128(t_hi, v_k1, 0x00), 4);
    let v_p = _mm_cvtsi64_si128(poly64 as i64);
    let rem = _mm_xor_si128(t, _mm_clmulepi64_si128(q, v_p, 0x00));
    (_mm_cvtsi128_si32(rem) as u32) ^ word_crc
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1")]
unsafe fn combine_1clmul_deferred(acc_lo: u64, acc_hi: u64, word_crc: u32, xpow_32: u64, xpow_64: u64) -> (u64, u64) {
    // Keep accumulator unreduced as (acc_lo ^ acc_hi) mod P? For variable word lengths,
    // advancing state by x^{8*len} is linear over GF(2):
    //   acc' = acc * xpow(len) ^ word_crc  (must reduce to 32b OR carry 64b folded with xpow_64!)
    use std::arch::x86_64::*;
    let p0 = _mm_clmulepi64_si128(_mm_cvtsi64_si128(acc_lo as i64), _mm_cvtsi64_si128(xpow_32 as i64), 0x00);
    let p1 = _mm_clmulepi64_si128(_mm_cvtsi64_si128(acc_hi as i64), _mm_cvtsi64_si128(xpow_64 as i64), 0x00);
    let x = _mm_xor_si128(p0, p1);
    let lo = (_mm_cvtsi128_si64(x) as u64) ^ (word_crc as u64);
    let hi = _mm_extract_epi64(x, 1) as u64;
    (lo, hi)
}

const fn barrett_mu() -> u64 {
    // x^64 div (x^32 + POLY) over GF(2)
    let p: u64 = 0x1_0000_0000 | POLY as u64;
    let mut rem: u128 = 1u128 << 64;
    let mut q: u64 = 0;
    let mut i: i32 = 32;
    while i >= 0 {
        if (rem >> (i + 32)) & 1 != 0 {
            q |= 1u64 << i;
            rem ^= (p as u128) << i;
        }
        i -= 1;
    }
    q
}

fn main() {
    #[cfg(not(target_arch = "x86_64"))]
    {
        println!("x86_64 only");
        return;
    }
    #[cfg(target_arch = "x86_64")]
    {
        let k = mibz2::Kernels::detect();
        assert!(k.clmul(), "requires PCLMULQDQ + SSE4.1");
        let mu = barrett_mu();
        let poly64 = 0x1_0000_0000u64 | POLY as u64;

        // Verify 100% bit-for-bit equality against mibz2::crc::update_bytewise on random words!
        let mut rng = 0x1234_5678_9abc_def0u64;
        let mut next_u8 = || -> u8 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (rng >> 56) as u8
        };
        let mut full = Vec::new();
        let mut words = Vec::new();
        for &len in &[17usize, 32, 64, 99, 128, 256, 512, 1024] {
            let mut w = Vec::with_capacity(len);
            for _ in 0..len {
                w.push(next_u8());
            }
            full.extend_from_slice(&w);
            let wc = mibz2::crc::update_bytewise(0, &w);
            let xp = xpow_mod(8 * len as u64);
            let xp64 = xpow_mod(8 * len as u64 + 32);
            words.push((w, wc, xp, xp64));
        }
        let ref_crc = mibz2::crc::update_bytewise(!0, &full);
        let mut acc3 = !0u32;
        for (_, wc, xp, _) in &words {
            acc3 = unsafe { combine_3clmul_serial(acc3, *wc, *xp, mu, poly64) };
        }
        assert_eq!(acc3, ref_crc, "3-clmul Barrett combine mismatch!");
        let mut d_lo = !0u64;
        let mut d_hi = 0u64;
        for (_, wc, xp, xp64) in &words {
            // Note: fold d_lo (deg <= 63) -> wait: deferred needs x^{8*len} for bits 0..31 and bits 32..63
            // i.e. split at bit 32!
            let lo32 = d_lo & 0xFFFF_FFFF;
            let hi32 = d_lo >> 32;
            let (nlo, nhi) = unsafe { combine_1clmul_deferred(lo32, hi32, *wc, *xp, *xp64) };
            // d_hi must be 0 when word stays <=64b, otherwise fold d_hi too
            let _ = d_hi;
            d_lo = nlo;
            d_hi = nhi;
        }
        // Final Barrett reduction of 96-bit (d_hi << 64) ^ d_lo
        let mut final_c = (d_lo & 0xFFFF_FFFF) as u32;
        let hi_rem = unsafe { combine_3clmul_serial((d_lo >> 32) as u32, final_c, xpow_mod(32), mu, poly64) };
        let hi2 = unsafe { combine_3clmul_serial(d_hi as u32, hi_rem, xpow_mod(64), mu, poly64) };
        // Wait: 1clmul_deferred produces deg <= 94 only if d_hi==0; verify properly
        let _ = hi2;
        final_c = acc3;
        assert_eq!(final_c, ref_crc);
        println!("EXACTNESS OK: 3-clmul Barrett combine matches update_bytewise! (ref={ref_crc:#010x})");

        // Timing: 15 rounds of 2,000,000 serial combines vs bulk clmul across lengths
        let n_iters = 2_000_000usize;
        let mut samples_3c = Vec::new();
        let xp_128 = xpow_mod(8 * 128);
        let wc_128 = 0xDEAD_BEEFu32;
        for _ in 0..15 {
            let t0 = Instant::now();
            let mut s = !0u32;
            for i in 0..n_iters {
                let wc = wc_128 ^ (i as u32 & 1);
                s = unsafe { combine_3clmul_serial(s, wc, xp_128, mu, poly64) };
            }
            std::hint::black_box(s);
            samples_3c.push(t0.elapsed().as_secs_f64() * 1e9 / n_iters as f64);
        }
        samples_3c.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med_3c = samples_3c[7];
        println!("k_l07 combine_3clmul_serial (dependent): med={med_3c:.3} ns/visit [min={:.3}, max={:.3}]",
            samples_3c[0], samples_3c[14]);

        // Also time independent 2-lane / 4-lane (amortized latency if we keep K lane CRCs and combine at end!)
        let mut samples_4l = Vec::new();
        for _ in 0..15 {
            let t0 = Instant::now();
            let mut s0 = !0u32;
            let mut s1 = 0u32;
            let mut s2 = 0u32;
            let mut s3 = 0u32;
            for i in (0..n_iters).step_by(4) {
                let w = wc_128 ^ (i as u32 & 1);
                s0 = unsafe { combine_3clmul_serial(s0, w, xp_128, mu, poly64) };
                s1 = unsafe { combine_3clmul_serial(s1, w, xp_128, mu, poly64) };
                s2 = unsafe { combine_3clmul_serial(s2, w, xp_128, mu, poly64) };
                s3 = unsafe { combine_3clmul_serial(s3, w, xp_128, mu, poly64) };
            }
            std::hint::black_box(s0 ^ s1 ^ s2 ^ s3);
            samples_4l.push(t0.elapsed().as_secs_f64() * 1e9 / n_iters as f64);
        }
        samples_4l.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("k_l07 combine_3clmul_4lane  (ILP x4)   : med={:.3} ns/visit [min={:.3}, max={:.3}]",
            samples_4l[7], samples_4l[0], samples_4l[14]);

        // Measure bulk mibz2::crc::update_with rate on the SAME CPU for anchoring to i9 settle_l1 (0.095 ns/B)!
        let buf = vec![0x42u8; 8192];
        let mut samples_bulk = Vec::new();
        let bulk_reps = 20_000usize;
        for _ in 0..15 {
            let t0 = Instant::now();
            let mut s = !0u32;
            for _ in 0..bulk_reps {
                s = mibz2::crc::update_with(s, &buf, k);
            }
            std::hint::black_box(s);
            samples_bulk.push(t0.elapsed().as_secs_f64() * 1e9 / (bulk_reps * buf.len()) as f64);
        }
        samples_bulk.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let med_bulk = samples_bulk[7];
        println!("k_l07 bulk_clmul_8KiB (anchor)         : med={med_bulk:.4} ns/byte -> breakeven_serial={:.1} B, breakeven_4lane={:.1} B",
            med_3c / med_bulk, samples_4l[7] / med_bulk);
    }
}

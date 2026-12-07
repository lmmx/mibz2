//! Knuth pf1a eq. (182)-(183), "CRC by MXOR an octabyte at a time", generalised to
//! CRC-32/BZIP2 and run on x86 GFNI (`vgf2p8affineqb` is MMIX's MXOR of an octabyte by an
//! 8x8 matrix, applied to each byte), as 8 interleaved octabyte lanes in one 512-bit
//! register (fold distance 64 bytes: the matrices are those of x^(512 + 24) mod P).
//! Deferred reduction: each lane keeps an unreduced octabyte; the bytes a lane's product
//! pushes below x^0 (Knuth's carried byte c, here three) belong to the next lane's top
//! three bytes, so they are rotated one lane up (lane 7's into lane 0 one step later).
//! Exploration probe only: not production, no `src/` change.
use std::arch::x86_64::*;
use std::time::Instant;

const POLY: u32 = 0x04C1_1DB7;

fn pmod(mut a: u128) -> u32 {
    let p: u128 = (1u128 << 32) | POLY as u128;
    while a >> 32 != 0 {
        let d = 127 - a.leading_zeros();
        a ^= p << (d - 32);
    }
    a as u32
}

/// x^e mod P by square-and-multiply
fn xpow(e: u32) -> u32 {
    let mut r: u32 = 1;
    let mut b: u32 = 2;
    let mut e = e;
    let mul = |a: u32, b: u32| -> u32 {
        let mut acc: u128 = 0;
        for i in 0..32 {
            if b >> i & 1 == 1 {
                acc ^= (a as u128) << i;
            }
        }
        pmod(acc)
    };
    while e > 0 {
        if e & 1 == 1 {
            r = mul(r, b);
        }
        b = mul(b, b);
        e >>= 1;
    }
    r
}

/// The four GFNI matrices for a(x) x^(8*fold + 24) mod P = sum_j beta_j(a) x^(8j):
/// matrix j's row r (output bit r) is the mask of input bits i with bit 8j+r of col i,
/// stored in byte 7-r (`vgf2p8affineqb`'s convention)
fn matrices(fold_bytes: u32) -> [u64; 4] {
    let cols: Vec<u32> = (0..8).map(|i| xpow(i + 8 * fold_bytes + 24)).collect();
    let mut m = [0u64; 4];
    for (j, mj) in m.iter_mut().enumerate() {
        for r in 0..8 {
            let mut row = 0u64;
            for (i, c) in cols.iter().enumerate() {
                row |= (((*c >> (8 * j + r)) & 1) as u64) << i;
            }
            *mj |= row << (8 * (7 - r));
        }
    }
    m
}

/// The CRC register after `data` from register `s` (as mibz2's `crc::update`), 64 bytes a
/// step in 8 octabyte lanes; the tail (< 64 bytes) by `mibz2::crc::update`
#[target_feature(enable = "avx512f,avx512bw,gfni")]
unsafe fn update_gfni8(s: u32, data: &[u8], m: &[u64; 4]) -> u32 {
    let blocks = data.len() / 64;
    if blocks < 2 {
        return mibz2::crc::update(s, data);
    }
    // big-endian octabytes: byte-reverse each qword
    let bswap = _mm512_set_epi64(
        0x08090a0b0c0d0e0f, 0x0001020304050607, 0x08090a0b0c0d0e0f, 0x0001020304050607,
        0x08090a0b0c0d0e0f, 0x0001020304050607, 0x08090a0b0c0d0e0f, 0x0001020304050607,
    );
    let ld = |i: usize| -> __m512i {
        // SAFETY: i < blocks, so the 64 bytes are inside `data`
        let v = unsafe { _mm512_loadu_si512(data.as_ptr().add(64 * i) as *const _) };
        _mm512_shuffle_epi8(v, bswap)
    };
    let (m0, m1, m2, m3) = (
        _mm512_set1_epi64(m[0] as i64),
        _mm512_set1_epi64(m[1] as i64),
        _mm512_set1_epi64(m[2] as i64),
        _mm512_set1_epi64(m[3] as i64),
    );
    // the register enters the first octabyte's top half
    let mut a = _mm512_xor_si512(ld(0), _mm512_maskz_set1_epi64(1, (s as i64) << 32));
    let mut c7 = _mm512_setzero_si512(); // lane 7's carry, waiting for lane 0
    let rot = _mm512_set_epi64(6, 5, 4, 3, 2, 1, 0, 7);
    for i in 1..blocks {
        let u0 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m0);
        let u1 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m1);
        let u2 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m2);
        let u3 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m3);
        let hi = _mm512_ternarylogic_epi64::<0x96>(
            u3,
            _mm512_srli_epi64::<8>(u2),
            _mm512_xor_si512(_mm512_srli_epi64::<16>(u1), _mm512_srli_epi64::<24>(u0)),
        );
        let lo = _mm512_ternarylogic_epi64::<0x96>(
            _mm512_slli_epi64::<56>(u2),
            _mm512_slli_epi64::<48>(u1),
            _mm512_slli_epi64::<40>(u0),
        );
        let lo = _mm512_permutexvar_epi64(rot, lo); // lane s's carry to lane s+1; lane 7's to 0
        let carry = _mm512_mask_blend_epi64(1, lo, c7);
        c7 = lo;
        a = _mm512_ternarylogic_epi64::<0x96>(ld(i), hi, carry);
    }
    let mut lanes = [0u64; 8];
    _mm512_storeu_si512(lanes.as_mut_ptr() as *mut _, a);
    let mut c = [0u64; 8];
    _mm512_storeu_si512(c.as_mut_ptr() as *mut _, c7);
    let mut bytes = [0u8; 64];
    for (k, l) in lanes.iter().enumerate() {
        bytes[8 * k..8 * k + 8].copy_from_slice(&l.to_be_bytes());
    }
    // lane 7's last carry sits at x^-24..x^-1 below the message: (c x^-24) x^32 = c x^8
    let reg = mibz2::crc::update(0, &bytes) ^ (((c[0] >> 40) as u32) << 8);
    mibz2::crc::update(reg, &data[64 * blocks..])
}

/// Two 512-bit registers, 16 octabyte lanes, fold distance 128 bytes: the same carry
/// rotation across both (A's lane 7 to B's lane 0 at once; B's lane 7 to A's lane 0 a step later)
#[target_feature(enable = "avx512f,avx512bw,gfni")]
unsafe fn update_gfni16(s: u32, data: &[u8], m: &[u64; 4]) -> u32 {
    let blocks = data.len() / 128;
    if blocks < 2 {
        return update_gfni8(s, data, &matrices(64));
    }
    let bswap = _mm512_set_epi64(
        0x08090a0b0c0d0e0f, 0x0001020304050607, 0x08090a0b0c0d0e0f, 0x0001020304050607,
        0x08090a0b0c0d0e0f, 0x0001020304050607, 0x08090a0b0c0d0e0f, 0x0001020304050607,
    );
    let ld = |i: usize| -> __m512i {
        // SAFETY: the caller keeps 64 * (i + 1) <= data.len()
        let v = unsafe { _mm512_loadu_si512(data.as_ptr().add(64 * i) as *const _) };
        _mm512_shuffle_epi8(v, bswap)
    };
    let (m0, m1, m2, m3) = (
        _mm512_set1_epi64(m[0] as i64),
        _mm512_set1_epi64(m[1] as i64),
        _mm512_set1_epi64(m[2] as i64),
        _mm512_set1_epi64(m[3] as i64),
    );
    let step = |a: __m512i| -> (__m512i, __m512i) {
        let u0 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m0);
        let u1 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m1);
        let u2 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m2);
        let u3 = _mm512_gf2p8affine_epi64_epi8::<0>(a, m3);
        let hi = _mm512_ternarylogic_epi64::<0x96>(
            u3,
            _mm512_srli_epi64::<8>(u2),
            _mm512_xor_si512(_mm512_srli_epi64::<16>(u1), _mm512_srli_epi64::<24>(u0)),
        );
        let lo = _mm512_ternarylogic_epi64::<0x96>(
            _mm512_slli_epi64::<56>(u2),
            _mm512_slli_epi64::<48>(u1),
            _mm512_slli_epi64::<40>(u0),
        );
        (hi, _mm512_permutexvar_epi64(_mm512_set_epi64(6, 5, 4, 3, 2, 1, 0, 7), lo))
    };
    let mut a = _mm512_xor_si512(ld(0), _mm512_maskz_set1_epi64(1, (s as i64) << 32));
    let mut b = ld(1);
    let mut cb = _mm512_setzero_si512(); // B's lane 7 carry, waiting for A's lane 0
    for i in 1..blocks {
        let (ha, la) = step(a);
        let (hb, lb) = step(b);
        // A's lanes 1..7 take A's 0..6 carries; A's lane 0 takes B's lane 7 from the last step
        let ca = _mm512_mask_blend_epi64(1, la, cb);
        // B's lanes 1..7 take B's 0..6; B's lane 0 takes A's lane 7 now
        let cbn = _mm512_mask_blend_epi64(1, lb, la);
        cb = lb;
        a = _mm512_ternarylogic_epi64::<0x96>(ld(2 * i), ha, ca);
        b = _mm512_ternarylogic_epi64::<0x96>(ld(2 * i + 1), hb, cbn);
    }
    let mut lanes = [0u64; 16];
    _mm512_storeu_si512(lanes.as_mut_ptr() as *mut _, a);
    _mm512_storeu_si512(lanes.as_mut_ptr().add(8) as *mut _, b);
    let mut c = [0u64; 8];
    _mm512_storeu_si512(c.as_mut_ptr() as *mut _, cb);
    let mut bytes = [0u8; 128];
    for (k, l) in lanes.iter().enumerate() {
        bytes[8 * k..8 * k + 8].copy_from_slice(&l.to_be_bytes());
    }
    let reg = mibz2::crc::update(0, &bytes) ^ (((c[0] >> 40) as u32) << 8);
    mibz2::crc::update(reg, &data[128 * blocks..])
}

fn main() {
    assert!(is_x86_feature_detected!("gfni") && is_x86_feature_detected!("avx512bw"));
    let m = matrices(64);
    let m16 = matrices(128);
    let k = mibz2::Kernels::detect();
    // exactness: random lengths and contents against the shipped CRC
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut checks = 0;
    for len in (0..2000).chain([4096, 65536, 900_000, 900_001]) {
        for _ in 0..if len < 2000 { 3 } else { 2 } {
            let d: Vec<u8> = (0..len).map(|_| rnd() as u8).collect();
            let want = mibz2::crc::crc32(&d, k);
            // SAFETY: features asserted above
            let got = !unsafe { update_gfni8(!0, &d, &m) };
            assert_eq!(got, want, "len {len}");
            assert_eq!(!unsafe { update_gfni16(!0, &d, &m16) }, want, "16 len {len}");
            checks += 1;
        }
    }
    for d in [vec![0u8; 1000], vec![0xffu8; 1000], b"abcdefgh".repeat(200)] {
        assert_eq!(!unsafe { update_gfni8(!0, &d, &m) }, mibz2::crc::crc32(&d, k));
        checks += 1;
    }
    println!("exact: {checks}/{checks} against mibz2::crc::crc32");
    // timing: interleaved arms, 900 kB (one bzip2 block) and 32 KiB (a slab), L1/L2 warm
    for &len in &[32 * 1024usize, 900_000] {
        let d: Vec<u8> = (0..len).map(|_| rnd() as u8).collect();
        let reps = (200_000_000 / len).max(10);
        let mut best = [f64::MAX; 4];
        let mut sink = 0u32;
        for _round in 0..15 {
            for arm in 0..4 {
                let t = Instant::now();
                for _ in 0..reps {
                    sink ^= match arm {
                        0 => mibz2::crc::crc32(std::hint::black_box(&d), k),
                        1 => !mibz2::crc::update(!0, std::hint::black_box(&d)),
                        2 => !unsafe { update_gfni8(!0, std::hint::black_box(&d), &m) },
                        _ => !unsafe { update_gfni16(!0, std::hint::black_box(&d), &m16) },
                    };
                }
                let ns = t.elapsed().as_nanos() as f64 / (reps * len) as f64;
                best[arm] = best[arm].min(ns);
            }
        }
        println!(
            "len {len}: ns/byte min of 15 interleaved rounds: shipped(PCLMUL) {:.4}  slice16 {:.4}  mxor-gfni8 {:.4}  mxor-gfni16 {:.4}  (GB/s {:.1} / {:.1} / {:.1} / {:.1})  sink {sink:x}",
            best[0], best[1], best[2], best[3], 1.0 / best[0], 1.0 / best[1], 1.0 / best[2], 1.0 / best[3]
        );
    }
}

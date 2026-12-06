//! Knuth's MXOR CRC (pf1a 7.1.3 eqs. (179)-(183)) generalised to CRC-32/BZIP2 and mapped to
//! x86: four 8x8 GF(2) matrices per octabyte fold (see ../mxor_crc32.py for the derivation and
//! the bit-exact Python reference). Each octabyte stripe keeps Knuth's state (t, c):
//!   T' = W ^ U0 ^ (U1 << 8) ^ (U2 << 16) ^ (U3 << 24) ^ C,   C' = (U1 >> 56) ^ (U2 >> 48) ^ (U3 >> 40)
//! in little-endian lanes, U_i = A_i applied to every byte of T. 16 stripes (4 groups x 4 lanes),
//! gathered, then combined by x^(8L) mod P and the shipped kernel finishes the tail.
//! `affine` is either GF2P8AFFINEQB (GFNI hosts) or two VPSHUFB nibble lookups (AVX2 only: the
//! pinned i9-10900K's instruction set). Usage: mxor-bench [ROUNDS]
use mibz2::crc;
use mibz2::Kernels;
use std::arch::x86_64::*;
use std::hint::black_box;
use std::time::Instant;

const POLY: u64 = 0x1_04C1_1DB7;

fn pmod(mut a: u128) -> u32 {
    while a >> 32 != 0 {
        let d = 127 - a.leading_zeros();
        a ^= (POLY as u128) << (d - 32);
    }
    a as u32
}

/// TAB[i][a]: byte i (0 = highest) of a(x) x^(64+24) mod P
fn tables() -> [[u8; 256]; 4] {
    let mut t = [[0u8; 256]; 4];
    for a in 0..256u128 {
        let r = pmod(a << 88);
        for (i, ti) in t.iter_mut().enumerate() {
            ti[a as usize] = (r >> (24 - 8 * i)) as u8;
        }
    }
    t
}

/// GF2P8AFFINEQB matrix: output bit i is parity(A.byte[7 - i] & x)
fn gfni_matrix(tab: &[u8; 256]) -> i64 {
    let mut m = 0u64;
    for i in 0..8 {
        let mut row = 0u64;
        for j in 0..8 {
            if tab[1 << j] >> i & 1 == 1 {
                row |= 1 << j;
            }
        }
        m |= row << (8 * (7 - i));
    }
    m as i64
}

fn mulmod(a: u32, b: u32) -> u32 {
    let mut p: u128 = 0;
    for i in 0..32 {
        if b >> i & 1 == 1 {
            p ^= (a as u128) << i;
        }
    }
    pmod(p)
}

fn xpow(n: u64) -> u32 {
    let (mut r, mut base, mut e) = (1u32, 2u32, n);
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod(r, base);
        }
        base = mulmod(base, base);
        e >>= 1;
    }
    r
}

struct Mxor {
    tab: [[u8; 256]; 4],
    gf: [i64; 4],
    lo: [[u8; 16]; 4],
    hi: [[u8; 16]; 4],
    /// (stripe length L, x^(8L) mod P): the combine's constant for the last length seen
    cache: std::cell::Cell<(usize, u32)>,
}

impl Mxor {
    fn new() -> Self {
        let tab = tables();
        let mut lo = [[0u8; 16]; 4];
        let mut hi = [[0u8; 16]; 4];
        for i in 0..4 {
            for n in 0..16 {
                lo[i][n] = tab[i][n];
                hi[i][n] = tab[i][n << 4];
            }
        }
        Mxor {
            gf: tab.map(|t| gfni_matrix(&t)),
            tab,
            lo,
            hi,
            cache: (0, 0).into(),
        }
    }

    #[inline(always)]
    unsafe fn aff_gfni(&self, x: __m256i, i: usize) -> __m256i {
        let m = _mm256_set1_epi64x(self.gf[i]);
        _mm256_gf2p8affine_epi64_epi8::<0>(x, m)
    }

    #[inline(always)]
    unsafe fn aff_pshufb(&self, x: __m256i, i: usize) -> __m256i {
        let lo =
            _mm256_broadcastsi128_si256(_mm_loadu_si128(self.lo[i].as_ptr() as *const __m128i));
        let hi =
            _mm256_broadcastsi128_si256(_mm_loadu_si128(self.hi[i].as_ptr() as *const __m128i));
        let nib = _mm256_set1_epi8(0x0f);
        let l = _mm256_shuffle_epi8(lo, _mm256_and_si256(x, nib));
        let h = _mm256_shuffle_epi8(hi, _mm256_and_si256(_mm256_srli_epi16::<4>(x), nib));
        _mm256_xor_si256(l, h)
    }

    /// The CRC register after `data` from `s`, as `crc::update_with`
    unsafe fn update<const GFNI: bool>(&self, s: u32, data: &[u8], k: Kernels) -> u32 {
        if GFNI {
            self.update_gfni(s, data, k)
        } else {
            self.update_avx2(s, data, k)
        }
    }

    #[target_feature(enable = "avx2,gfni")]
    unsafe fn update_gfni(&self, s: u32, data: &[u8], k: Kernels) -> u32 {
        self.body::<true>(s, data, k)
    }

    #[target_feature(enable = "avx2")]
    unsafe fn update_avx2(&self, s: u32, data: &[u8], k: Kernels) -> u32 {
        self.body::<false>(s, data, k)
    }

    #[inline(always)]
    unsafe fn body<const GFNI: bool>(&self, s: u32, data: &[u8], k: Kernels) -> u32 {
        const STRIPES: usize = 16;
        let l = (data.len() / STRIPES) & !7;
        if l < 16 {
            return crc::update_with(s, data, k);
        }
        let p = data.as_ptr();
        let idx = _mm256_setr_epi64x(0, l as i64, 2 * l as i64, 3 * l as i64);
        let gather = |g: usize, off: usize| {
            _mm256_i64gather_epi64::<1>(p.add(g * 4 * l + off) as *const i64, idx)
        };
        let aff = |x: __m256i, i: usize| {
            if GFNI {
                self.aff_gfni(x, i)
            } else {
                self.aff_pshufb(x, i)
            }
        };
        let mut t = [gather(0, 0), gather(1, 0), gather(2, 0), gather(3, 0)];
        let mut c = [_mm256_setzero_si256(); 4];
        let mut off = 8;
        while off < l {
            for g in 0..4 {
                let w = gather(g, off);
                let (u0, u1, u2, u3) = (aff(t[g], 0), aff(t[g], 1), aff(t[g], 2), aff(t[g], 3));
                let lo = _mm256_xor_si256(
                    _mm256_xor_si256(_mm256_slli_epi64::<8>(u1), _mm256_slli_epi64::<16>(u2)),
                    _mm256_xor_si256(_mm256_slli_epi64::<24>(u3), c[g]),
                );
                c[g] = _mm256_xor_si256(
                    _mm256_xor_si256(_mm256_srli_epi64::<56>(u1), _mm256_srli_epi64::<48>(u2)),
                    _mm256_srli_epi64::<40>(u3),
                );
                t[g] = _mm256_xor_si256(_mm256_xor_si256(w, u0), lo);
            }
            off += 8;
        }
        // each stripe's zero-init register: (t x^32 + c x^8) mod P, t and c big-endian
        let (cached_l, cached_x) = self.cache.get();
        let x8l = if cached_l == l {
            cached_x
        } else {
            let v = xpow(8 * l as u64);
            self.cache.set((l, v));
            v
        };
        let mut reg = s; // Horner: reg = reg x^(8L) + R_stripe, stripe by stripe
        for g in 0..4 {
            let mut tl = [0u64; 4];
            let mut cl = [0u64; 4];
            _mm256_storeu_si256(tl.as_mut_ptr() as *mut __m256i, t[g]);
            _mm256_storeu_si256(cl.as_mut_ptr() as *mut __m256i, c[g]);
            for lane in 0..4 {
                let tb = tl[lane].swap_bytes() as u128;
                let cb = cl[lane];
                let cbe = ((cb & 0xff) << 16) | ((cb >> 8 & 0xff) << 8) | (cb >> 16 & 0xff);
                let r = pmod((tb << 32) ^ ((cbe as u128) << 8));
                reg = mulmod(reg, x8l) ^ r;
            }
        }
        crc::update_with(reg, &data[STRIPES * l..], k)
    }
}

fn main() {
    let rounds: usize = std::env::args().nth(1).map_or(11, |s| s.parse().unwrap());
    let k = Kernels::detect();
    let gfni = is_x86_feature_detected!("gfni") && is_x86_feature_detected!("avx2");
    let m = Mxor::new();
    // sanity: the 8x8 tables are what the Python derivation printed
    assert_eq!(m.tab[0][1], 0x5b);
    // exactness: every length 0..=4096 and two block sizes, both variants, against the shipped CRC
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let big: Vec<u8> = (0..900_000 + 4096).map(|_| rnd() as u8).collect();
    let mut checked = 0;
    for n in (0..=4096).chain([65_536, 65_537, 900_000, 900_007]) {
        for start in [0usize, 3] {
            let d = &big[start..start + n];
            let want = crc::crc32(d, k);
            // SAFETY: AVX2 (and GFNI for the GFNI variant) were detected
            unsafe {
                if gfni {
                    assert_eq!(!m.update::<true>(!0, d, k), want, "gfni n={n}");
                }
                assert_eq!(!m.update::<false>(!0, d, k), want, "pshufb n={n}");
            }
            checked += 1;
        }
    }
    println!(
        "exact: {checked} buffers (lengths 0..=4096, 64 KiB, 900 KB; 2 alignments), gfni={gfni}"
    );
    for &n in &[65_536usize, 900_000] {
        let d = &big[..n];
        let reps = (64 << 20) / n;
        let mut res: Vec<(&str, Vec<f64>)> = vec![
            ("shipped", vec![]),
            ("mxor_pshufb", vec![]),
            ("mxor_gfni", vec![]),
        ];
        for _ in 0..rounds {
            for (name, v) in res.iter_mut() {
                if *name == "mxor_gfni" && !gfni {
                    continue;
                }
                let t0 = Instant::now();
                let mut acc = 0u32;
                for _ in 0..reps {
                    acc ^= match *name {
                        "shipped" => crc::crc32(black_box(d), k),
                        // SAFETY: as above
                        "mxor_pshufb" => unsafe { !m.update::<false>(!0, black_box(d), k) },
                        _ => unsafe { !m.update::<true>(!0, black_box(d), k) },
                    };
                }
                black_box(acc);
                v.push((n * reps) as f64 / t0.elapsed().as_secs_f64() / 1e9);
            }
        }
        for (name, v) in &mut res {
            if v.is_empty() {
                continue;
            }
            let raw = v
                .iter()
                .map(|x| format!("{x:.3}"))
                .collect::<Vec<_>>()
                .join(",");
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!(
                "n={n} {name}: median {:.3} GB/s min {:.3} max {:.3} raw [{raw}]",
                v[v.len() / 2],
                v[0],
                v[v.len() - 1]
            );
        }
    }
}

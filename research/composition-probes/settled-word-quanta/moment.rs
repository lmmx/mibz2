//! Per-word inverse seed. The optional second result is the complete
//! interior-quartet certificate plus capped suffix length at raw seal.
#![forbid(unsafe_code)]

use crate::crc::POLY;

pub(super) const JOIN: bool = SQ_JOIN;
pub(super) const LIMIT: usize = 16384;

#[inline(always)]
fn count(key: &'static str, n: usize) {
    #[cfg(feature = "sq-count")]
    crate::sq::inc(key, n);
    #[cfg(not(feature = "sq-count"))]
    let _ = (key, n);
}

const fn back8(mut x: u32) -> u32 {
    let mut i = 0;
    while i < 64 {
        x = if x & 1 == 0 {
            x >> 1
        } else {
            ((x ^ POLY) >> 1) | (1 << 31)
        };
        i += 1;
    }
    x
}

const fn ahead8() -> u32 {
    let mut x = 1u32;
    let mut i = 0;
    while i < 64 {
        x = if x >> 31 == 0 {
            x << 1
        } else {
            (x << 1) ^ POLY
        };
        i += 1;
    }
    x
}

const fn keys() -> [u128; LIMIT / 16] {
    let mut a = [0; LIMIT / 16];
    let mut x = 1;
    let mut i = 0;
    while i < a.len() {
        let hi = back8(x);
        x = back8(hi);
        a[i] = x as u128 | ((hi as u128) << 64);
        i += 1;
    }
    a
}

static INV: [u128; LIMIT / 16] = keys();

const fn masks() -> [[u8; 16]; 17] {
    let mut out = [[0x80; 16]; 17];
    let mut n = 1;
    while n <= 16 {
        let mut i = 16 - n;
        while i < 16 {
            out[n][i] = (31 - n - i) as u8;
            i += 1;
        }
        n += 1;
    }
    out
}

static MASK: [[u8; 16]; 17] = masks();

#[cfg(SQ_AOT)]
mod arch {
    use safe_arch::{
        cmp_eq_mask_i8_m128i, m128i, move_mask_i8_m128i, mul_i64_carryless_m128i,
        shuffle_av_i8z_all_m128i,
    };
    pub(super) type V = m128i;

    #[inline(always)]
    pub(super) fn add(s: V, x: V, m: V, k: V) -> V {
        let a = shuffle_av_i8z_all_m128i(x, m);
        s ^ mul_i64_carryless_m128i::<0>(a, k) ^ mul_i64_carryless_m128i::<17>(a, k)
    }

    #[inline(always)]
    pub(super) fn finish(v: V) -> u64 {
        let k = V::from(super::ahead8() as u128);
        // The high half has degree at most 30. Folding it by x^64
        // therefore leaves no more than 64 live bits.
        u128::from(v ^ mul_i64_carryless_m128i::<1>(v, k)) as u64
    }

    #[inline(always)]
    pub(super) fn equal(a: V, b: V) -> u32 {
        move_mask_i8_m128i(cmp_eq_mask_i8_m128i(a, b)) as u32
    }
}

#[cfg(not(SQ_AOT))]
mod arch {
    #[derive(Copy, Clone)]
    pub(super) struct V(u128);

    impl From<u128> for V {
        fn from(x: u128) -> Self {
            Self(x)
        }
    }

    impl From<[u8; 16]> for V {
        fn from(x: [u8; 16]) -> Self {
            Self(u128::from_le_bytes(x))
        }
    }

    fn product(x: u64, mut y: u32) -> u128 {
        let mut z = 0;
        while y != 0 {
            z ^= (x as u128) << y.trailing_zeros();
            y &= y - 1;
        }
        z
    }

    pub(super) fn add(s: V, x: V, m: V, k: V) -> V {
        let a = x.0.to_le_bytes();
        let b =
            u128::from_le_bytes(
                m.0.to_le_bytes()
                    .map(|i| if i == 0x80 { 0 } else { a[i as usize] }),
            );
        V(s.0 ^ product(b as u64, k.0 as u32) ^ product((b >> 64) as u64, (k.0 >> 64) as u32))
    }

    pub(super) fn finish(v: V) -> u64 {
        (v.0 ^ product((v.0 >> 64) as u64, super::ahead8())) as u64
    }

    pub(super) fn equal(a: V, b: V) -> u32 {
        let mut m = 0;
        for (i, v) in (a.0 ^ b.0).to_le_bytes().iter().enumerate() {
            m |= u32::from(*v == 0) << i;
        }
        m
    }
}

use arch::{add, equal, finish, V};

#[inline(always)]
fn load(a: &[u8]) -> V {
    let bytes: [u8; 16] = a[..16].try_into().unwrap();
    bytes.into()
}

#[inline(always)]
fn window(edges: u32, carry: u32) -> u32 {
    let e = edges << 2 | carry;
    e & (e >> 1) & (e >> 2)
}

#[inline(always)]
fn suffix(a: &[u8]) -> u8 {
    let n = a.len();
    let b = a[n - 1];
    if a[n - 2] != b {
        1
    } else if a[n - 3] != b {
        2
    } else if a[n - 4] != b {
        3
    } else {
        4
    }
}

// With B=x^8 the complete value is the XOR of each big-endian
// chunk at byte j times B^(-j-16). In the partial last term, pad on
// the right before applying the same key. In the shared scan the
// last eligible adjacent edge is the one ending at byte n-2.
#[inline(never)]
pub(super) fn compute<const FLAGS: bool>(a: &[u8]) -> (u64, u8) {
    let n = a.len();
    assert!((129..=LIMIT).contains(&n));
    let count_edges = if FLAGS { n - 2 } else { n };
    let span = count_edges & !15;
    let rev = V::from(MASK[16]);
    let mut s = V::from(0u128);
    let mut any = 0;
    let mut carry = 0;
    if FLAGS {
        for ((p, q), &key) in a[..span]
            .chunks_exact(16)
            .zip(a[1..1 + span].chunks_exact(16))
            .zip(&INV[..span / 16])
        {
            let v = load(p);
            let edges = equal(v, load(q));
            any |= window(edges, carry);
            carry = edges >> 14;
            s = add(s, v, rev, V::from(key));
        }
    } else {
        for (p, &key) in a[..span].chunks_exact(16).zip(&INV[..span / 16]) {
            s = add(s, load(p), rev, V::from(key));
        }
    }
    let flags = if FLAGS {
        let leftover = count_edges - span;
        if leftover != 0 {
            let end = equal(load(&a[n - 18..]), load(&a[n - 17..]));
            any |= window(end >> (16 - leftover), carry);
        }
        (u8::from(any != 0) << 3) | suffix(a)
    } else {
        0
    };
    if FLAGS && n - span >= 16 {
        s = add(s, load(&a[span..]), rev, V::from(INV[span / 16]));
    }
    if n & 15 != 0 {
        s = add(
            s,
            load(&a[n - 16..]),
            V::from(MASK[n & 15]),
            V::from(INV[n / 16]),
        );
        count("weighted_partial", 1);
    }
    count("seed_words", 1);
    count("seed_bytes", n);
    count("weighted_vectors", n.div_ceil(16));
    count("poly_mul", 2 * n.div_ceil(16) + 1);
    if FLAGS {
        count("joined_words", 1);
        count("joined_bytes", n);
        count("equality_steps", (n - 2).div_ceil(16));
    }
    let h = finish(s);
    #[cfg(feature = "sq-count")]
    {
        check_value(a, h);
        if FLAGS {
            assert_eq!(flags, super::interval_rle::scan_long_word_flags(a));
            assert_eq!(flags, equality_oracle(a));
        }
    }
    (h, flags)
}

#[inline(always)]
pub(super) fn at_seal(active: bool, a: &[u8], slot: &mut [u8; 16]) -> u8 {
    if JOIN && active && (129..=LIMIT).contains(&a.len()) {
        let (h, f) = compute::<true>(a);
        slot[8..].copy_from_slice(&h.to_le_bytes());
        f
    } else {
        super::interval_rle::scan_long_word_flags(a)
    }
}

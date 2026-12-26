//! Four unreduced lanes. The final shuffle both reverses each 16-byte
//! input and suppresses the preceding word suffix at the jump seam.
#![forbid(unsafe_code)]

use super::{action_seed, count, precondition, Action, FORWARD};
use crate::crc;
use safe_arch::{m128i, mul_i64_carryless_m128i, shuffle_av_i8z_all_m128i};

const REVERSE: [u8; 16] = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];

const fn seams() -> [[u8; 64]; 64] {
    let mut rows = [[0x80; 64]; 64];
    let mut n = 0;
    while n < 64 {
        let mut i = 0;
        while i < 64 {
            let b = i ^ 15;
            if b >= 64 - n {
                rows[n][i] = (b & 15) as u8;
            }
            i += 1;
        }
        n += 1;
    }
    rows
}

static SEAM: [[u8; 64]; 64] = seams();

#[inline(always)]
fn vector(a: &[u8]) -> m128i {
    let bytes: [u8; 16] = a[..16].try_into().unwrap();
    bytes.into()
}

#[inline(always)]
fn lane(v: m128i, key: m128i, data: m128i, mask: m128i) -> m128i {
    let hi = mul_i64_carryless_m128i::<17>(v, key);
    let lo = mul_i64_carryless_m128i::<0>(v, key);
    hi ^ lo ^ shuffle_av_i8z_all_m128i(data, mask)
}

#[inline(always)]
fn step(v: &mut [m128i; 4], key: m128i, data: &[u8; 64], masks: [m128i; 4]) {
    v[0] = lane(v[0], key, vector(data), masks[0]);
    v[1] = lane(v[1], key, vector(&data[16..]), masks[1]);
    v[2] = lane(v[2], key, vector(&data[32..]), masks[2]);
    v[3] = lane(v[3], key, vector(&data[48..]), masks[3]);
    count("poly_mul", 8);
}

#[inline(always)]
fn regular(v: &mut [m128i; 4], gap: &[u8]) {
    debug_assert_eq!(gap.len() % 64, 0);
    count("full64", gap.len() / 64);
    count("output_read", gap.len());
    for a in gap.chunks_exact(64) {
        step(
            v,
            FORWARD[64].into(),
            a.try_into().unwrap(),
            [REVERSE.into(); 4],
        );
    }
}

#[inline(never)]
pub(super) fn four(s: u32, dst: &[u8], marks: &[Action], slots: &[[u8; 16]]) -> u32 {
    let end = marks[0].start as usize;
    let r = end % 64;
    let mut first = [0; 64];
    first[64 - r..].copy_from_slice(&dst[..r]);
    let mut v = [m128i::from(0u128); 4];
    v[3] = (precondition(s, 0) as u128).into();
    step(&mut v, FORWARD[r].into(), &first, [REVERSE.into(); 4]);
    count("output_read", r);
    count("initial64", 1);
    regular(&mut v, &dst[r..end]);
    for (i, &mark) in marks.iter().enumerate() {
        let n = usize::from(mark.len);
        let from = mark.start as usize + n;
        let stop = marks.get(i + 1).map_or(dst.len(), |m| m.start as usize);
        let rem = (stop - from) % 64;
        let at = from + rem;
        let data = dst[at - 64..at].try_into().unwrap();
        let m = &SEAM[rem];
        let mask = [
            vector(m),
            vector(&m[16..]),
            vector(&m[32..]),
            vector(&m[48..]),
        ];
        v[3] ^= m128i::from(action_seed(mark, slots));
        step(&mut v, FORWARD[n + rem].into(), data, mask);
        count("output_read", 64);
        count("jump64", 1);
        regular(&mut v, &dst[at..stop]);
    }
    let mut buf = [0; 64];
    for (dst, x) in buf.chunks_exact_mut(16).zip(v) {
        dst.copy_from_slice(&u128::from(x).to_be_bytes());
    }
    crc::update(0, &buf)
}

#![forbid(unsafe_code)]
use super::loan::Loan;
use super::packet::{Carry, Packet, Powers, NULL};
use safe_arch::*;
pub const WIDTH: usize = 64;

#[inline(always)]
pub fn starts(c: u64) -> u64 {
    let mut g = ((c << 1) | 1) & !c;
    let mut z = !c;
    z &= z << 1;
    z &= z << 2;
    z &= z << 4;
    g |= z & (g << 8);
    z &= z << 8;
    g |= z & (g << 16);
    z &= z << 16;
    g |= z & (g << 32);
    (g & !(c << 1)) | c
}
pub fn planes(c: u64, s: u64, n: usize) -> [u64; 4] {
    let mut borrow = population_extract_u64(c, s);
    let count = s.count_ones();
    let mut out = [0u64; 4];
    for (i, mask) in [
        0xaaaaaaaaaaaaaaaau64,
        0xcccccccccccccccc,
        0xf0f0f0f0f0f0f0f0,
        0xff00ff00ff00ff00,
    ]
    .into_iter()
    .enumerate()
    {
        let a = population_extract_u64(mask, s);
        let b = (a >> 1) | ((((n as u64) >> i) & 1) << (count - 1));
        out[i] = b ^ a ^ borrow;
        borrow = (!b & a) | (!(a ^ b) & borrow);
    }
    out
}
#[inline(always)]
fn half(v: &[u16], l: &mut [u8]) -> u32 {
    let a = m256i::from(<[u16; 16]>::try_from(&v[..16]).unwrap());
    let b = m256i::from(<[u16; 16]>::try_from(&v[16..32]).unwrap());
    let p = m256i::from([255i16; 16]);
    let q = pack_i16_to_i8_m256i(cmp_gt_mask_i16_m256i(a, p), cmp_gt_mask_i16_m256i(b, p));
    let mask = move_mask_i8_m256i(shuffle_ai_i64_all_m256i::<0xd8>(q)) as u32;
    let bytes: [u8; 32] = shuffle_ai_i64_all_m256i::<0xd8>(pack_i16_to_u8_m256i(a, b)).into();
    l[..32].copy_from_slice(&bytes);
    mask
}
#[inline(always)]
fn pack(v: &[u16], l: &mut [u8; 72]) -> u64 {
    assert!(v.len() <= 64);
    if v.len() == 64 {
        (half(v, l) as u64) | ((half(&v[32..], &mut l[32..]) as u64) << 32)
    } else {
        let mut c = 0;
        for (i, &a) in v.iter().enumerate() {
            l[i] = a as u8;
            c |= u64::from(a >= 256) << i;
        }
        c
    }
}
const fn masks() -> [u64; 9] {
    let mut v = [0u64; 9];
    let mut i = 0;
    while i < 8 {
        v[i + 1] = (v[i] << 8) | 255;
        i += 1;
    }
    v
}
pub const MASK: [u64; 9] = masks();

#[inline(always)]
pub fn scan<const PLANE: bool>(v: &[u16], h: &[u64], mut emit: impl FnMut(Packet)) {
    if v.is_empty() {
        return;
    }
    let mut l = [0u8; 72];
    let c = pack(v, &mut l);
    let mut s = starts(c) & (u64::MAX >> (64 - v.len()));
    let mut w = if PLANE { planes(c, s, v.len()) } else { [0; 4] };
    let mut a = s.trailing_zeros() as usize;
    while s != 0 {
        s &= s - 1;
        let b = (s.trailing_zeros() as usize).min(v.len());
        let j = v[a] as usize;
        let front = a + usize::from(j >= 256);
        let r = if PLANE {
            let x = (w[0] & 1) | ((w[1] & 1) << 1) | ((w[2] & 1) << 2) | ((w[3] & 1) << 3);
            for y in &mut w {
                *y >>= 1;
            }
            x as usize
        } else {
            b - front
        };
        let bits = u64::from_le_bytes(l[front..front + 8].try_into().unwrap());
        let p = Packet {
            high: h[j] ^ NULL[r],
            literals: (bits & MASK[r]).swap_bytes(),
        };
        emit(p);
        a = b;
    }
}
#[inline(never)]
pub fn produce<const SAVE: usize, const PLANE: bool>(
    g: &Powers,
    ids: &[u16],
    h: &[u64],
    y: &mut Vec<Packet>,
    loan: &mut Loan,
) -> u32 {
    let mut at = 0;
    let mut c = Carry::new(!0);
    if SAVE == 1 {
        y.clear();
    }
    if SAVE == 2 {
        loan.start(ids.len());
    }
    for v in ids.chunks(WIDTH) {
        scan::<PLANE>(v, h, |p| {
            c.put(g, p);
            if SAVE == 1 {
                y.push(p);
            }
            if SAVE == 2 {
                loan.issue(&mut at, p);
            }
        });
    }
    if SAVE == 2 {
        loan.literals.truncate(at + 8);
    }
    !c.finish()
}

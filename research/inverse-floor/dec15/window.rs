//! All pairs occur in a single overlapping sequence. Also implement
//! the obvious two-byte linear layout as a matched footprint control.
use super::{LOG, S, SLOTS, WIDTH};
const Q: usize = WIDTH as usize;
pub(super) const SCALE: usize = if cfg!(linear) { 2 } else { 1 };
const ROWS: usize = SLOTS * SCALE / 16 + 1;
const fn build() -> [[u8; 16]; ROWS] {
    let mut d = [[0; 16]; ROWS];
    let mut at = 0;
    let mut a = 0;
    while a < Q {
        if !cfg!(linear) {
            d[at / 16][at % 16] = a as u8 + S as u8;
            at += 1;
        }
        let mut b = if cfg!(linear) { 0 } else { a + 1 };
        while b < Q {
            d[at / 16][at % 16] = a as u8 + S as u8;
            at += 1;
            d[at / 16][at % 16] = b as u8 + S as u8;
            at += 1;
            b += 1;
        }
        a += 1;
    }
    assert!(at == SCALE * SLOTS);
    d[at / 16][at % 16] = S as u8;
    d
}
const WORDS: [[u8; 16]; ROWS] = build();
pub(super) fn append(v: &mut Vec<[u8; 16]>) {
    v.extend_from_slice(&WORDS)
}
const fn inverse() -> [u16; SLOTS] {
    let mut seen = [u16::MAX; SLOTS];
    let mut x = 0;
    while x < SLOTS {
        let i = x * SCALE;
        let a = WORDS[i / 16][i % 16] as usize - S as usize;
        let b = WORDS[(i + 1) / 16][(i + 1) % 16] as usize - S as usize;
        let key = a * Q + b;
        assert!(seen[key] == u16::MAX);
        seen[key] = x as u16;
        x += 1;
    }
    seen
}
static MAP: [u16; SLOTS] = inverse();
#[inline(always)]
pub(super) fn pair(a: u32, b: u32) -> u32 {
    let at = ((a as usize) << LOG) | (b as usize & (Q - 1));
    if cfg!(linear) {
        at as u32
    } else {
        MAP[at & (SLOTS - 1)] as u32
    }
}
#[inline(always)]
pub(in crate::open) fn get(slots: &[[u8; 16]], limit: usize, w: usize) -> &[u8] {
    let k = if slots.len() < limit {
        limit - SLOTS
    } else {
        limit
    };
    let offset = (w * 16).min((16 - SCALE) * k + w * SCALE);
    &slots.as_flattened()[offset..][..16]
}

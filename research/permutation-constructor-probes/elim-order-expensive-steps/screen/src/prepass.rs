//! (1,1)-block pre-contraction (research screen only).
//!
//! A (1,1) block of E is a row interval [p, p + w) that is exactly one top piece X (domain)
//! and exactly one bottom piece Y (image). Eliminating it is one *equal* step at the interior
//! cut p + w: X takes Y's place on the top list, Y leaves both lists, word(X) <- word(X)||word(Y).
//! An equal step splits nothing, so every other (1,1) block stays (1,1); the only change to
//! another block is that a top piece Y may be replaced by X (forwarded through `repl`).
//! By confluence the contracted arena, eliminated by the shipped right-end loop, yields the
//! shipped final prefix lists, widths and words (checked on every block).
use super::*;

#[derive(Default)]
pub struct Scratch {
    pub pairs: Vec<(u32, u32)>,
    pub repl: Vec<u32>,
}

#[inline(always)]
fn pv(a: &[u32], id: u32, s: usize) -> u32 { unsafe { *a.get_unchecked(id as usize * 4 + s) & 0xFFFF } }
#[inline(always)]
fn nx(a: &[u32], id: u32, s: usize) -> u32 { unsafe { *a.get_unchecked(id as usize * 4 + s) >> 16 } }
#[inline(always)]
fn wd(a: &[u32], id: u32) -> u32 { unsafe { *a.get_unchecked(id as usize * 4 + 2) } }
#[inline(always)]
fn wo(a: &[u32], id: u32) -> u32 { unsafe { *a.get_unchecked(id as usize * 4 + 3) } }
#[inline(always)]
fn set_p(a: &mut [u32], id: u32, s: usize, to: u32) { unsafe { let w = a.get_unchecked_mut(id as usize * 4 + s); *w = (*w & 0xFFFF_0000) | to } }
#[inline(always)]
fn set_n(a: &mut [u32], id: u32, s: usize, to: u32) { unsafe { let w = a.get_unchecked_mut(id as usize * 4 + s); *w = (*w & 0xFFFF) | (to << 16) } }

/// Find the (1,1) blocks by a merge walk of both lists from the cut m. Returns them in
/// increasing coordinate order.
#[inline(never)]
pub fn detect(a: &[u32], m: u32, out: &mut Vec<(u32, u32)>) {
    out.clear();
    // skip the prefix on both lists
    let skip = |s: usize| {
        let mut x = nx(a, 0, s);
        let mut c = 0u32;
        while c < m { c += wd(a, x); x = nx(a, x, s); }
        debug_assert_eq!(c, m);
        x
    };
    let (mut xt, mut yb) = (skip(0), skip(1));
    let (mut ex, mut ey) = (m + wd(a, xt), m + wd(a, yb));
    let mut start_common = true;
    while xt != 0 && yb != 0 {
        if ex == ey {
            if start_common {
                // the segment since the last common cut is one piece on each side iff both
                // pieces started at that cut, i.e. the previous step was common too
                out.push((xt, yb));
            }
            xt = nx(a, xt, 0); yb = nx(a, yb, 1);
            if xt == 0 || yb == 0 { break }
            ex += wd(a, xt); ey += wd(a, yb);
            start_common = true;
        } else if ex < ey {
            xt = nx(a, xt, 0);
            ex += wd(a, xt);
            start_common = false;
        } else {
            yb = nx(a, yb, 1);
            ey += wd(a, yb);
            start_common = false;
        }
    }
}

/// Contract every detected (1,1) block (equal steps), right to left. Returns rows removed.
#[inline(never)]
pub unsafe fn contract(a: &mut [u32], tape: &mut [u8], stop: &mut usize, s: &mut Scratch) -> u32 {
    let nodes = a.len() / 4;
    if s.repl.len() < nodes { s.repl.resize(nodes, 0) }
    let len = tape.len();
    let limit = len.saturating_sub(32).min(FLAT_SPACE);
    let v = tape.as_mut_ptr();
    let mut rows = 0u32;
    for k in (0..s.pairs.len()).rev() {
        let (x0, y) = *s.pairs.get_unchecked(k);
        // current top piece of the block: X, or what replaced it
        let mut x = x0;
        loop {
            let r = *s.repl.get_unchecked(x as usize);
            if r == 0 { break }
            x = r;
        }
        rows += wd(a, x);
        if x == y {
            // a block mapped onto itself: the self-close step pops it from both lists
            for side in 0..2 {
                let (p, q) = (pv(a, x, side), nx(a, x, side));
                set_n(a, p, side, q); set_p(a, q, side, p);
            }
            continue;
        }
        let (wx, wy) = (wo(a, x), wo(a, y));
        let word = if wx == 0 { wy } else if wy == 0 { wx } else {
            let (mm, nn) = ((wx >> 19) as usize, (wy >> 19) as usize);
            let p = *stop;
            let end = p + mm + nn;
            if mm <= 32 && nn <= 32 && end <= limit {
                use std::arch::x86_64::*;
                let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
                let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
                _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                _mm256_storeu_si256(v.add(p + mm) as *mut __m256i, t);
                *stop = end;
                (((mm + nn) as u32) << 19) | (p as u32)
            } else {
                let (w, st, f) = kernel_copy::put_cold_bm8_pub(v, len, limit, *stop, wx, wy);
                assert!(!f, "tape");
                *stop = st;
                w
            }
        };
        // unlink x from the top list
        let (px, nxx) = (pv(a, x, 0), nx(a, x, 0));
        set_n(a, px, 0, nxx); set_p(a, nxx, 0, px);
        // x takes y's top place
        let (py0, ny0) = (pv(a, y, 0), nx(a, y, 0));
        set_p(a, x, 0, py0); set_n(a, x, 0, ny0);
        set_n(a, py0, 0, x); set_p(a, ny0, 0, x);
        // y leaves the bottom list
        let (py1, ny1) = (pv(a, y, 1), nx(a, y, 1));
        set_n(a, py1, 1, ny1); set_p(a, ny1, 1, py1);
        *a.get_unchecked_mut(x as usize * 4 + 3) = word;
        *s.repl.get_unchecked_mut(y as usize) = x;
    }
    // leave the forwarding table zero for the next block
    for &(_, y) in s.pairs.iter() { *s.repl.get_unchecked_mut(y as usize) = 0 }
    rows
}

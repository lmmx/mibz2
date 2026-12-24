//! Two-front Narrow elimination (research screen only): the eliminated region E is cut at a
//! common boundary c into segments B = (m, c] and A = (c, M], each with its own sentinel node,
//! and one loop advances both fronts by right-end steps of their own segment, interleaved.
//! Exactness: every step is an elimination step of the current interval exchange (a right-end
//! step of a block-conjugate arrangement), so by confluence of first return the final prefix
//! lists, widths and words are the shipped ones (checked on every block).
//!
//! Register state per front: tails x, y, their widths and words. Widths of the tails are
//! written through (the other front may read them); when one front's step makes the other's
//! tail change (y_F == x_G: a composite enters G's top list at its tail; x_F == y_G likewise on
//! the bottom list), the other front's state is handed over.
use super::*;
use std::arch::x86_64::*;

#[derive(Clone, Copy)]
struct A(*mut u32);
impl A {
    #[inline(always)]
    unsafe fn half(self, id: u32, side: usize, high: usize) -> *mut u16 {
        (self.0.add(id as usize * 4 + side) as *mut u16).add(high)
    }
    #[inline(always)]
    unsafe fn prev(self, id: u32, s: usize) -> u32 { u32::from(*self.half(id, s, 0)) }
    #[inline(always)]
    unsafe fn next(self, id: u32, s: usize) -> u32 { u32::from(*self.half(id, s, 1)) }
    #[inline(always)]
    unsafe fn set_prev(self, id: u32, s: usize, to: u32) { *self.half(id, s, 0) = to as u16 }
    #[inline(always)]
    unsafe fn set_next(self, id: u32, s: usize, to: u32) { *self.half(id, s, 1) = to as u16 }
    #[inline(always)]
    unsafe fn width(self, id: u32) -> u32 { *self.0.add(id as usize * 4 + 2) }
    #[inline(always)]
    unsafe fn set_width(self, id: u32, w: u32) { *self.0.add(id as usize * 4 + 2) = w }
    #[inline(always)]
    unsafe fn word(self, id: u32) -> u32 { *self.0.add(id as usize * 4 + 3) }
    #[inline(always)]
    unsafe fn set_word(self, id: u32, w: u32) { *self.0.add(id as usize * 4 + 3) = w }
}

#[derive(Clone, Copy, Default)]
pub struct Front {
    pub s: u32,
    pub x: u32,
    pub y: u32,
    pub aw: u32,
    pub bw: u32,
    pub wx: u32,
    pub wy: u32,
    pub left: u32,
}

/// What a step did to the other front's view: a node that became its top or bottom tail.
const NONE: u32 = u32::MAX;

/// One right-end step of front `f`. Returns (new top tail for the front owning sentinel
/// `ts`, new bottom tail for the front owning sentinel `bs`) handoffs as (sentinel, node).
#[inline(always)]
unsafe fn step(a: A, v: *mut u8, len: usize, limit: usize, stop: &mut usize, failed: &mut bool,
               f: &mut Front, g: &mut Front) {
    let w = f.aw.min(f.bw);
    f.left -= w;
    let (x, y) = (f.x, f.y);
    if x == y {
        let (px, py) = (a.prev(x, 0), a.prev(x, 1));
        a.set_next(px, 0, f.s);
        a.set_prev(f.s, 0, px);
        a.set_next(py, 1, f.s);
        a.set_prev(f.s, 1, py);
        f.x = px; f.y = py;
        f.aw = a.width(px); f.bw = a.width(py);
        f.wx = a.word(px); f.wy = a.word(py);
        return;
    }
    let (wx, wy) = (f.wx, f.wy);
    let word = if wx == 0 {
        wy
    } else if wy == 0 {
        wx
    } else {
        let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
        let p = *stop;
        let end = p + m + n;
        if m <= 32 && n <= 32 && end <= limit {
            let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
            let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
            let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
            _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
            _mm256_storeu_si256(v.add(p + m) as *mut __m256i, t);
            *stop = end;
            (((m + n) as u32) << 19) | (p as u32)
        } else {
            let (word, s, fl) = kernel_copy::put_cold_bm8_pub(v, len, limit, *stop, wx, wy);
            *stop = s;
            *failed = fl;
            word
        }
    };
    let (aw, bw) = (f.aw, f.bw);
    if aw < bw {
        // x moves after y on the top list; y keeps bw - aw
        let px = a.prev(x, 0);
        a.set_next(px, 0, f.s);
        a.set_prev(f.s, 0, px);
        let ny = a.next(y, 0);
        a.set_prev(x, 0, y);
        a.set_next(x, 0, ny);
        a.set_next(y, 0, x);
        a.set_prev(ny, 0, x);
        a.set_width(x, aw);
        a.set_word(x, word);
        f.bw = bw - aw;
        a.set_width(y, f.bw);
        if x == g.y {
            // x keeps its image (g's bottom tail) with the joined word
            g.wy = word;
        }
        if ny == f.s {
            f.wx = word;
        } else {
            if ny == g.s {
                // y was g's top tail: x is now g's top tail
                g.x = x; g.aw = aw; g.wx = word;
            }
            f.x = px; f.aw = a.width(px); f.wx = a.word(px);
        }
    } else if aw > bw {
        let py = a.prev(y, 1);
        a.set_next(py, 1, f.s);
        a.set_prev(f.s, 1, py);
        let nx = a.next(x, 1);
        a.set_prev(y, 1, x);
        a.set_next(y, 1, nx);
        a.set_next(x, 1, y);
        a.set_prev(nx, 1, y);
        a.set_width(y, bw);
        a.set_word(y, word);
        f.aw = aw - bw;
        a.set_width(x, f.aw);
        if y == g.x {
            g.wx = word;
        }
        if nx == f.s {
            f.wy = word;
        } else {
            if nx == g.s {
                g.y = y; g.bw = bw; g.wy = word;
            }
            f.y = py; f.bw = a.width(py); f.wy = a.word(py);
        }
    } else {
        // x takes y's place on the top list; y leaves both lists
        let px = a.prev(x, 0);
        a.set_next(px, 0, f.s);
        a.set_prev(f.s, 0, px);
        let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
        a.set_prev(x, 0, py0);
        a.set_next(x, 0, ny0);
        a.set_next(py0, 0, x);
        a.set_prev(ny0, 0, x);
        let py1 = a.prev(y, 1);
        a.set_next(py1, 1, f.s);
        a.set_prev(f.s, 1, py1);
        a.set_width(x, aw);
        a.set_word(x, word);
        if x == g.y {
            g.wy = word;
        }
        if ny0 == f.s {
            f.wx = word;
        } else {
            if ny0 == g.s {
                g.x = x; g.aw = aw; g.wx = word;
            }
            f.x = px; f.aw = a.width(px); f.wx = a.word(px);
        }
        f.y = py1; f.bw = a.width(py1); f.wy = a.word(py1);
    }
}

#[inline(always)]
unsafe fn load(a: A, s: u32, left: u32) -> Front {
    let (x, y) = (a.prev(s, 0), a.prev(s, 1));
    Front { s, x, y, aw: a.width(x), bw: a.width(y), wx: a.word(x), wy: a.word(y), left }
}

/// Control: the same step code, segment A to completion, then segment B (no interleaving).
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn eliminate2_seq(arena: &mut [u32], tape: &mut [u8], sa: u32, la: u32, sb: u32, lb: u32) -> (usize, usize, bool) {
    let a = A(arena.as_mut_ptr());
    let len = tape.len();
    let limit = len.saturating_sub(32).min(FLAT_SPACE);
    let v = tape.as_mut_ptr();
    let (mut stop, mut failed) = (256usize, false);
    let mut fa = load(a, sa, la);
    let mut fb = Front { s: sb, ..Default::default() };
    let mut steps = 0usize;
    while fa.left != 0 && !failed {
        step(a, v, len, limit, &mut stop, &mut failed, &mut fa, &mut fb);
        steps += 1;
    }
    fb = load(a, sb, lb);
    while fb.left != 0 && !failed {
        step(a, v, len, limit, &mut stop, &mut failed, &mut fb, &mut fa);
        steps += 1;
    }
    (steps, stop, failed)
}

/// Eliminate both segments. `sa`, `sb`: sentinel ids; `la`, `lb`: their row counts.
#[target_feature(enable = "avx2")]
#[inline(never)]
pub unsafe fn eliminate2(arena: &mut [u32], tape: &mut [u8], sa: u32, la: u32, sb: u32, lb: u32) -> (usize, usize, bool) {
    let a = A(arena.as_mut_ptr());
    let len = tape.len();
    let limit = len.saturating_sub(32).min(FLAT_SPACE);
    let v = tape.as_mut_ptr();
    let (mut stop, mut failed) = (256usize, false);
    let mut fa = load(a, sa, la);
    let mut fb = load(a, sb, lb);
    let mut steps = 0usize;
    while fa.left != 0 && fb.left != 0 && !failed {
        step(a, v, len, limit, &mut stop, &mut failed, &mut fa, &mut fb);
        steps += 1;
        if fb.left == 0 || failed { break; }
        step(a, v, len, limit, &mut stop, &mut failed, &mut fb, &mut fa);
        steps += 1;
    }
    while fa.left != 0 && !failed {
        step(a, v, len, limit, &mut stop, &mut failed, &mut fa, &mut fb);
        steps += 1;
    }
    while fb.left != 0 && !failed {
        step(a, v, len, limit, &mut stop, &mut failed, &mut fb, &mut fa);
        steps += 1;
    }
    (steps, stop, failed)
}

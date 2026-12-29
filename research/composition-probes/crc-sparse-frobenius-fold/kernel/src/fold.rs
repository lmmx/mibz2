//! CRC-32/BZIP2 by a sparse linear recurrence on 32-byte words (../../PREDICTIONS.md).
//! `v[i] = d[i] ^ v[i-t0] ^ v[i-t1] ^ ... ^ v[i-R]`, the last tap `R` being the ring's length.
use mibz2::{crc, Kernels};

pub const WORD: usize = 32;
type Word = [u8; WORD];

/// Cache-line aligned, so that no ring access is split across two lines.
#[repr(align(64))]
struct Ring<const R: usize>([Word; R]);

pub struct Fold<const R: usize, const T: usize> {
    taps: [usize; T],
    ring: Box<Ring<R>>,
    /// Slot of the next word, which now holds the word `R` before it.
    pos: usize,
    /// Register to enter with the next word (only before the first).
    state: u32,
}

pub fn five() -> Fold<300, 4> {
    Fold::new([145, 183, 211, 300])
}
pub fn six() -> Fold<203, 5> {
    Fold::new([17, 80, 118, 124, 203])
}

impl<const R: usize, const T: usize> Fold<R, T> {
    pub fn new(taps: [usize; T]) -> Self {
        assert!(taps[T - 1] == R && taps.windows(2).all(|w| w[0] < w[1]) && taps[0] > 0);
        Fold {
            taps,
            ring: Box::new(Ring([[0; WORD]; R])),
            pos: 0,
            state: 0,
        }
    }

    pub fn start(&mut self, state: u32) {
        self.ring.0.fill([0; WORD]);
        self.pos = 0;
        self.state = state;
    }

    /// Takes whole words, and returns the bytes taken.
    pub fn take(&mut self, data: &[u8]) -> usize {
        let mut words = data.len() / WORD;
        let used = words * WORD;
        if words == 0 {
            return 0;
        }
        let mut at = 0;
        if self.state != 0 {
            let mut first: Word = data[..WORD].try_into().unwrap();
            for (b, s) in first.iter_mut().zip(self.state.to_be_bytes()) {
                *b ^= s;
            }
            self.state = 0;
            // the ring is all zero: the first word is its own value
            debug_assert!(self.pos == 0);
            self.ring.0[0] = first;
            self.pos = 1 % R;
            at = WORD;
            words -= 1;
        }
        while words > 0 {
            // Up to the next slot where some tap wraps. Slot p's tap t is p - t, or p - t + R.
            let p = self.pos;
            let mut end = R;
            for &t in &self.taps[..T - 1] {
                if t > p {
                    end = end.min(t);
                }
            }
            // No tap may read a word written in the same step.
            let count = (end - p).min(words);
            let mut from = [0usize; T];
            for (f, &t) in from.iter_mut().zip(&self.taps) {
                *f = if p >= t { p - t } else { p + R - t };
            }
            let src = &data[at..at + count * WORD];
            // SAFETY: AVX2 was checked by the caller of `detect`; every range is checked inside.
            unsafe { self.span(src, &from, p, count) };
            at += count * WORD;
            words -= count;
            self.pos = if p + count == R { 0 } else { p + count };
        }
        used
    }

    #[target_feature(enable = "avx2")]
    #[inline]
    unsafe fn span(&mut self, src: &[u8], from: &[usize; T], to: usize, count: usize) {
        use std::arch::x86_64::*;
        assert!(src.len() == count * WORD && to + count <= R);
        assert!(from.iter().all(|&f| f + count <= R));
        let ring = self.ring.0.as_mut_ptr() as *mut __m256i;
        let s = src.as_ptr() as *const __m256i;
        let word = |i: usize| {
            let mut v = _mm256_loadu_si256(s.add(i));
            for &f in from {
                v = _mm256_xor_si256(v, _mm256_load_si256(ring.add(f + i)));
            }
            _mm256_store_si256(ring.add(to + i), v);
        };
        let mut i = 0;
        while i + 4 <= count {
            word(i);
            word(i + 1);
            word(i + 2);
            word(i + 3);
            i += 4;
        }
        while i < count {
            word(i);
            i += 1;
        }
    }

    /// The register after every word taken, then `rest` (shorter than a word, or anything).
    pub fn finish(&mut self, rest: &[u8], k: Kernels) -> u32 {
        if self.state != 0 {
            return crc::update_with(self.state, rest, k);
        }
        // Oldest first, and undo the folds that came from words still in the ring.
        let mut u = [[0u8; WORD]; R];
        let (a, b) = self.ring.0.split_at(self.pos);
        u[..b.len()].copy_from_slice(b);
        u[b.len()..].copy_from_slice(a);
        for j in (1..R).rev() {
            for &t in &self.taps {
                if t <= j {
                    let w = u[j - t];
                    for (x, y) in u[j].iter_mut().zip(w) {
                        *x ^= y;
                    }
                }
            }
        }
        // SAFETY: an array of byte arrays is `R * WORD` plain bytes.
        let flat = unsafe { std::slice::from_raw_parts(u.as_ptr() as *const u8, R * WORD) };
        crc::update_with(crc::update_with(0, flat, k), rest, k)
    }
}

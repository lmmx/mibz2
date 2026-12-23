//! Dense compact MTF. The current head is separate and the other 255
//! positions are a sequence of at most 32 right-aligned 16-byte buckets.
//! The signed, biased, inclusive ends are ranks in the full list.
//!
//! Moving k discards one byte in the first bucket with end >= k and
//! inserts the old head at the front. Precisely the ends below k increase.
//! No output byte or row payload affects the next rank comparison.

use super::{ErrorKind, MAX_RUN_WEIGHT};
use std::arch::x86_64::*;

#[inline]
pub(super) fn prefer(bytes: &[u8]) -> bool {
    bytes.len() >= 8192 && bytes[..256].iter().filter(|&&x| x >= 33).count() >= 128
}

#[repr(align(64))]
struct Queue {
    slots: [[u8; 16]; 32],
    ends: __m256i,
    base: usize,
    ticker: u8,
    head: u8,
}

const fn masks() -> [[u8; 16]; 16] {
    let mut a = [[0; 16]; 16];
    let mut r = 0;
    while r < 16 {
        let mut j = 0;
        while j < 16 {
            a[r][j] = if j == 0 {
                128
            } else if j <= r {
                (j - 1) as u8
            } else {
                j as u8
            };
            j += 1;
        }
        r += 1;
    }
    a
}
static REMOVE: [[u8; 16]; 16] = masks();

#[inline(always)]
fn ends(x: __m256i) -> [u8; 32] {
    // SAFETY: integer vector and array have the same size, all bit
    // patterns are valid, and the bit cast is by value.
    unsafe { std::mem::transmute::<__m256i, [u8; 32]>(x) }
}
#[inline(always)]
fn vector(x: [u8; 32]) -> __m256i {
    // SAFETY: same pair of types as in ends, in reverse.
    unsafe { std::mem::transmute::<[u8; 32], __m256i>(x) }
}

impl Queue {
    fn new(a: &[u8; 256]) -> Self {
        let mut slots = [[0u8; 16]; 32];
        slots.as_flattened_mut()[256..].copy_from_slice(a);
        Self {
            slots,
            ends: Self::reset(),
            base: 15,
            ticker: 0,
            head: a[0],
        }
    }
    #[inline(always)]
    fn reset() -> __m256i {
        // Empty new row, 15 bytes from a[1..16], then 15 full rows.
        // Past the final row all ends stay at rank 255.
        vector(std::array::from_fn(|i| match i {
            0 => 128,
            1..=16 => ((16 * i - 1) as u8) ^ 128,
            _ => 127,
        }))
    }
    #[inline(never)]
    fn pack(slots: &mut [[u8; 16]; 32], p: [u8; 32]) {
        // A bucket ending at P belongs just before 257+P. Write its
        // full width. Later writes replace the padding. At most 16
        // bytes per remaining row guarantees no unread row is covered.
        for j in (0..32).rev() {
            let at = 241 + (p[j] ^ 128) as usize;
            let row = slots[j];
            slots.as_flattened_mut()[at..at + 16].copy_from_slice(&row);
        }
    }
    #[inline(always)]
    fn advance(&mut self) {
        self.ticker = self.ticker.wrapping_add(1);
        if self.ticker & 15 == 0 {
            if self.ticker == 0 {
                Self::pack(&mut self.slots, ends(self.ends));
                self.base = 15;
                self.ends = Self::reset();
            } else {
                self.base -= 1;
                let mut p = ends(self.ends);
                p.copy_within(..31, 1);
                p[0] = 128;
                self.ends = vector(p);
            }
        }
    }

    /// # Safety
    /// Caller has established AVX2. The input rank is one through 255.
    #[inline(always)]
    unsafe fn shift(&mut self, rank: u8) -> u8 {
        debug_assert!(rank > 0);
        let before = self.ends;
        // SAFETY: these register operations require AVX2, guaranteed
        // by fill. No loads through pointers or unchecked array indices.
        let j = unsafe {
            let inc = _mm256_cmpgt_epi8(_mm256_set1_epi8((rank ^ 128) as i8), before);
            self.ends = _mm256_sub_epi8(before, inc);
            _mm256_movemask_epi8(inc).trailing_ones() as usize
        };
        debug_assert!(self.base + j < 32);
        let end = ends(before)[j & 31];
        // True index is 15+rank-P. Modulo 16 discards the sign bias.
        let pos = (rank.wrapping_sub(end).wrapping_sub(1) & 15) as usize;
        debug_assert_eq!(pos, 15 + rank as usize - (end ^ 128) as usize);
        let part = &mut self.slots[(self.base + j) & 31];
        let next = part[pos];
        // SAFETY: both casts are by value between 16-byte integer
        // types with no invalid representations. AVX2 includes SSSE3.
        // All slots, including padding, are initialised at construction.
        unsafe {
            let mask = std::mem::transmute::<[u8; 16], __m128i>(REMOVE[pos]);
            let v = std::mem::transmute::<[u8; 16], __m128i>(*part);
            *part = std::mem::transmute::<__m128i, [u8; 16]>(_mm_shuffle_epi8(v, mask));
        }
        // After insertion the active bucket contains 1..16 entries.
        // If it was the selected bucket, insert only after its shuffle.
        let front = (ends(self.ends)[0].wrapping_neg() & 15) as usize;
        debug_assert_eq!(front, 16 - (ends(self.ends)[0] ^ 128) as usize);
        self.slots[self.base & 31][front] = self.head;
        self.head = next;
        self.advance();
        next
    }
}

/// # Safety
/// AVX2 must be available. No assumption about ranks, patch order or
/// validity of the compressed stream is required for memory safety.
#[target_feature(enable = "avx2")]
pub(super) unsafe fn fill(
    alphabet: &[u8; 256],
    max: usize,
    bytes: &[u8],
    pos256: &[u32],
    ll: &mut Vec<u8>,
    counts: &mut [u32; 256],
) -> Result<usize, ErrorKind> {
    ll.clear();
    ll.reserve(max);
    *counts = [0; 256];
    let mut q = Queue::new(alphabet);
    let mut cursor = 0;
    let mut n = 0;
    let result = (|| {
        let out = &mut ll.spare_capacity_mut()[..max];
        for at in pos256.iter().map(|&x| Some(x as usize)).chain([None]) {
            let stop = at.unwrap_or(bytes.len());
            if at.is_some() && (stop >= bytes.len() || stop < cursor) {
                return Err(ErrorKind::Internal("unsorted pos256".into()));
            }
            let mut span = &bytes[cursor..stop];
            while let Some((&s, tail)) = span.split_first() {
                if s <= 1 {
                    let (mut run, mut weight) = (0u32, 1u32);
                    // Keep the run overflow check before the block cap.
                    while let Some(&sb @ 0..=1) = span.first() {
                        if weight >= MAX_RUN_WEIGHT {
                            return Err(ErrorKind::RunTooLong);
                        }
                        run += (sb as u32 + 1) * weight;
                        weight <<= 1;
                        span = &span[1..];
                    }
                    if run as usize > max - n {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    let next = n + run as usize;
                    counts[q.head as usize] += run;
                    out[n..next].fill(std::mem::MaybeUninit::new(q.head));
                    n = next;
                } else {
                    if n >= max {
                        return Err(ErrorKind::BlockTooLong);
                    }
                    // SAFETY: fill requires AVX2 and s is in 2..=255.
                    let c = unsafe { q.shift(s - 1) };
                    counts[c as usize] += 1;
                    out[n].write(c);
                    n += 1;
                    span = tail;
                }
            }
            if at.is_some() {
                if n >= max {
                    return Err(ErrorKind::BlockTooLong);
                }
                // SAFETY: fill requires AVX2. The exceptional code
                // represents rank 255, including when byte data is zero.
                let c = unsafe { q.shift(255) };
                counts[c as usize] += 1;
                out[n].write(c);
                n += 1;
                cursor = stop + 1;
            }
        }
        Ok(n)
    })();
    // SAFETY: after clear and reserve the first max spare slots exist.
    // n advances only after writing a byte or the entire corresponding
    // run. On all returns, including errors, [0,n) is initialised and
    // the mutable spare slice has expired. No allocation while borrowed.
    unsafe {
        ll.set_len(n);
    }
    result
}

#[cfg(test)]
mod checks;

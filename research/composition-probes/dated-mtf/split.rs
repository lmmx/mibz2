//! The current head is separate. Position i stores a former head.
//! The set bits in positions 1..next are the live list, oldest first.
//! Every not-yet-used position (including the rest of the last word)
//! is a one. The suffix ordinal can never select that part of a word.

use super::{ErrorKind, MAX_RUN_WEIGHT};
use std::arch::x86_64::*;

#[repr(align(64))]
struct Storage {
    values: [u8; 2048],
    live: [u64; 32],
}
struct Queue {
    ends: __m256i,
    next: usize,
    head: u8,
}

#[inline(always)]
fn ends(x: __m256i) -> [u8; 32] {
    // SAFETY: equal sizes, every bit pattern valid.
    unsafe { std::mem::transmute::<__m256i, [u8; 32]>(x) }
}
#[inline(always)]
fn vector(x: [u8; 32]) -> __m256i {
    // SAFETY: equal sizes, every bit pattern valid.
    unsafe { std::mem::transmute::<[u8; 32], __m256i>(x) }
}

impl Queue {
    fn new(a: &[u8; 256]) -> (Self, Storage) {
        let mut data = Storage {
            values: [0; 2048],
            live: [!0; 32],
        };
        let q = Self {
            ends: Self::reset(),
            next: 256,
            head: a[0],
        };
        data.live[0] = !1;
        for j in 1..256 {
            data.values[j] = a[256 - j];
        }
        (q, data)
    }
    #[inline(always)]
    fn reset() -> __m256i {
        vector(std::array::from_fn(|i| ((i * 64).min(255) as u8) ^ 128))
    }
    #[inline(never)]
    fn pack(values: &mut [u8; 2048], live: &[u64; 32]) {
        let mut at = 1;
        for (j, &mut_bits) in live.iter().enumerate() {
            let mut bits = mut_bits;
            while bits != 0 {
                let src = (j << 6) + bits.trailing_zeros() as usize;
                debug_assert!(at <= src);
                values[at] = values[src];
                at += 1;
                bits &= bits - 1;
            }
        }
        debug_assert_eq!(at, 256);
    }
    /// # Safety
    /// AVX2 and BMI2 must be available.
    #[inline(always)]
    unsafe fn shift(&mut self, data: &mut Storage, rank: u8) -> u8 {
        debug_assert_ne!(rank, 0);
        let before = self.ends;
        // SAFETY: register operations only. Caller guarantees AVX2.
        let j = unsafe {
            let inc = _mm256_cmpgt_epi8(_mm256_set1_epi8((rank ^ 128) as i8), before);
            self.ends = _mm256_sub_epi8(before, inc);
            _mm256_movemask_epi8(inc).trailing_ones() as usize
        };
        let suffix = ends(before)[j & 31].wrapping_sub(rank ^ 128) & 63;
        let group = (self.next >> 6).wrapping_sub(j) & 31;
        let mask = data.live[group];
        // SAFETY: one register operation. Caller guarantees BMI2.
        let taken = unsafe { _pdep_u64(1u64 << suffix, mask) };
        debug_assert_ne!(taken, 0);
        let src = (group << 6) + (taken.trailing_zeros() as usize & 63);
        debug_assert!(src < self.next);
        data.live[group] = mask ^ taken;
        let next = data.values[src];
        data.values[self.next & 2047] = self.head;
        self.head = next;
        self.next += 1;
        if self.next & 63 == 0 {
            if self.next == 2048 {
                Self::pack(&mut data.values, &data.live);
                data.live = [!0; 32];
                data.live[0] = !1;
                self.ends = Self::reset();
                self.next = 256;
            } else {
                let mut p = ends(self.ends);
                p.copy_within(..31, 1);
                p[0] = 128;
                self.ends = vector(p);
            }
        }
        next
    }
}
/// # Safety
/// AVX2 and BMI2 must be available. No assumption about ranks, patch order or
/// validity of the compressed stream is required for memory safety.
#[target_feature(enable = "avx2,bmi2")]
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
    let (mut q, mut data) = Queue::new(alphabet);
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
                    // SAFETY: fill requires AVX2 and BMI2 and s is in 2..=255.
                    let c = unsafe { q.shift(&mut data, s - 1) };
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
                // SAFETY: fill requires AVX2 and BMI2. The exceptional code
                // represents rank 255, including when byte data is zero.
                let c = unsafe { q.shift(&mut data, 255) };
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

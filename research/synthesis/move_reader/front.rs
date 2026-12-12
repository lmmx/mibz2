//! Resolve the register names and retire a move in its own word.
#![forbid(unsafe_code)]
use super::*;
use std::arch::x86_64::*;
#[derive(Default)]
pub(crate) struct Tape {
    pub(crate) w: Vec<u32>,
    pub(crate) begin: usize,
    pub(crate) end: usize,
    pub(crate) active: bool,
    pub(crate) records: usize,
}
#[inline]
#[target_feature(enable = "avx2")]
fn load(v: &[u8]) -> __m128i {
    let get = |i| i64::from_le_bytes(v[i..i + 8].try_into().unwrap());
    _mm_set_epi64x(get(8), get(0))
}
#[cold]
#[inline(never)]
fn take(v: &mut [u8], k: usize, c: u8) -> u8 {
    let x = v[k];
    v.copy_within(..k, 1);
    v[0] = c;
    x
}
impl Tape {
    #[target_feature(enable = "avx2")]
    pub(super) fn apply(&mut self, b: &Symbols) -> usize {
        let mut stack = b.seq_to_unseq;
        let mut lo = load(&stack);
        let mut hi = load(&stack[16..]);
        let tail = &mut stack[32..];
        let mut rows = 0u64;
        let mut records = self.end - self.begin;
        for d in &mut self.w[self.begin..self.end] {
            let k = (*d & 127) as usize;
            let width = *d >> 7;
            rows += u64::from(width);
            if width > 127 {
                records += ((width - 1) / 127) as usize;
            }
            if k < 32 {
                let s = &STEPS[k];
                let t = _mm_or_si128(
                    _mm_shuffle_epi8(lo, load(&s.a)),
                    _mm_shuffle_epi8(hi, load(&s.b)),
                );
                hi = _mm_or_si128(
                    _mm_shuffle_epi8(hi, load(&s.c)),
                    _mm_shuffle_epi8(lo, load(&s.d)),
                );
                lo = t;
            } else {
                let v = take(tail, k - 32, _mm_extract_epi8::<15>(hi) as u8);
                hi = _mm_alignr_epi8::<15>(hi, lo);
                lo = _mm_or_si128(_mm_slli_si128::<1>(lo), _mm_cvtsi32_si128(v as i32));
            }
            *d = width | ((_mm_cvtsi128_si32(lo) as u32) << 24);
        }
        self.records = records;
        rows as usize
    }
}

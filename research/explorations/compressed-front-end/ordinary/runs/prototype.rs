//! `rle::find_runs_avx2` as it is shipped, and the same answer without a branch on the runs
use std::arch::x86_64::*;
pub type Run = (u32, u8, u8);
pub fn scalar(rle: &[u8], runs: &mut Vec<Run>, mut i: usize) -> Result<(), ()> {
    let n = rle.len();
    while i + 3 < n {
        let c = rle[i];
        if rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            let Some(&extra) = rle.get(i + 4) else { return Err(()) };
            runs.push((i as u32, c, extra));
            i += 5;
        } else { i += 1; }
    }
    Ok(())
}
#[target_feature(enable = "avx2,bmi1")]
pub unsafe fn shipped(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ()> {
    let n = rle.len();
    let p = rle.as_ptr();
    let mut i = 0;
    while i + 65 <= n {
        let equal = |at: usize| {
            let v = _mm256_loadu_si256(p.add(at) as *const __m256i);
            let next = _mm256_loadu_si256(p.add(at + 1) as *const __m256i);
            u64::from(_mm256_movemask_epi8(_mm256_cmpeq_epi8(v, next)) as u32)
        };
        let m = equal(i) | equal(i + 32) << 32;
        let mut starts = m & (m >> 1) & (m >> 2);
        i += 62;
        while starts != 0 {
            let k = starts.trailing_zeros() as usize;
            let j = i - 62 + k;
            let Some(&extra) = rle.get(j + 4) else { return Err(()) };
            runs.push((j as u32, rle[j], extra));
            if k + 5 >= 62 { i = j + 5; break; }
            starts &= u64::MAX << (k + 5);
        }
    }
    scalar(rle, runs, i)
}
/// Places a slice of the block may hold
const PART: usize = 62 * 64;
/// Every place where four bytes are equal is listed without a branch on their number (up to `FEW` a window), then the list is
/// gone through once: a place inside the run before it is passed over by a conditional move.
///
/// # Safety
/// AVX2 and BMI1; `rle` below 2^32 - 8 bytes
#[target_feature(enable = "avx2,bmi1,popcnt")]
pub unsafe fn listed(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ()> {
    const FEW: usize = 3;
    let n = rle.len();
    let p = rle.as_ptr();
    let mut list = [0u32; PART + 64];
    let mut i = 0usize;
    let mut free = 0u32; // the first byte past the last run
    while i + 66 <= n {
        let stop = (i + PART).min(n - 65);
        let mut k = 0usize;
        while i < stop {
            // SAFETY: i + 66 <= n
            let e = |at: usize| _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_loadu_si256(p.add(at).cast()), _mm256_loadu_si256(p.add(at + 1).cast()))) as u32 as u64;
            let m = e(i) | e(i + 32) << 32;
            let mut s = m & (m >> 1) & (m >> 2);
            let c = s.count_ones() as usize;
            // SAFETY: at most 62 places a window, and 64 to spare past the windows of a part
            let mut to = list.as_mut_ptr().add(k);
            let end = to.add(c);
            loop {
                for j in 0..FEW {
                    *to.add(j) = i as u32 + s.trailing_zeros();
                    s = _blsr_u64(s);
                }
                to = to.add(FEW);
                if to >= end { break; }
            }
            k += c;
            i += 62;
        }
        runs.reserve(k + 1);
        let mut out = runs.as_mut_ptr().add(runs.len()).cast::<u64>();
        for &j in list.get_unchecked(..k) {
            // SAFETY: j <= i + 61 for the window it was found in, and i + 66 <= n
            let c = *p.add(j as usize) as u64;
            let x = *p.add(j as usize + 4) as u64;
            // (u32, u8, u8) as this compiler lays it out, checked by the caller's test
            *out = j as u64 | c << 32 | x << 40;
            let ok = j >= free;
            out = out.add(ok as usize);
            free = if ok { j + 5 } else { free };
        }
        let len = out.offset_from(runs.as_ptr().cast::<u64>()) as usize;
        runs.set_len(len);
    }
    scalar(rle, runs, i.max(free as usize))
}

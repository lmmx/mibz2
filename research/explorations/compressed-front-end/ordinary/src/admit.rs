//! Whether Open may take a block, from its run records: `open.rs`'s `within_cap` by vectors.
//!
//! That scan joins the pieces of a run cut at 127 rows, adds the rows of runs of at most `LIMIT` (`m`) and counts the longer
//! ones (`strips`), and refuses the block once either passes its cap. The run that holds the primary row, if it is a
//! long one, counts as one row and up to two strips.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// `open::LIMIT`: the most rows of a thin run
const LIMIT: i16 = 16;
/// Records between two looks at the caps
const PART: usize = 1024;

/// `within_cap(records, p, 16, cap)` for any `p`, or `None` where the answer hangs on where the primary row lies.
///
/// `m` and `strips` here are the scan's for a block whose primary row is in no long run. If it is in one, that run gives one row and one
/// or two strips where this counts one strip. So the scan's totals are these or up to one more each: past a cap here is past
/// it there, and one below both caps here is within them there. Both only grow along the records, so stopping early
/// changes nothing.
///
/// Two neighbouring records may have one byte only where a run was cut (`Runs::is_injective`: the first has 127 rows). Then
/// a record that repeats the byte before it is the rest of a long run, and adds nothing.
///
/// # Safety
///
/// AVX2 must be available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx,avx2")]
pub unsafe fn count(records: &[u16], cap_m: u32, cap_strips: usize) -> Option<bool> {
    let (mut m, mut strips) = (0u64, 0u64);
    let one = |x: u16, before: Option<u16>, m: &mut u64, strips: &mut u64| {
        let rest = before.is_some_and(|b| b >> 8 == x >> 8);
        let w = u64::from(x & 0xff);
        if !rest {
            if w > LIMIT as u64 {
                *strips += 1;
            } else {
                *m += w;
            }
        }
    };
    let n = records.len();
    if n > 0 {
        one(records[0], None, &mut m, &mut strips);
    }
    let low = _mm256_set1_epi16(0xff);
    let limit = _mm256_set1_epi16(LIMIT);
    let zero = _mm256_setzero_si256();
    let mut i = 1;
    while i + 16 <= n {
        // (a lane of `thick` counts to 64 at most)
        let stop = (i + PART).min(n - 15);
        let (mut rows, mut thick) = (zero, zero);
        while i < stop {
            // SAFETY: 1 <= i and i + 16 <= n
            let (x, b) = unsafe {
                let at = records.as_ptr().add(i);
                (_mm256_loadu_si256(at.cast()), _mm256_loadu_si256(at.sub(1).cast()))
            };
            let w = _mm256_and_si256(x, low);
            let long = _mm256_cmpgt_epi16(w, limit);
            let rest = _mm256_srai_epi16::<8>(_mm256_cmpeq_epi8(x, b));
            rows = _mm256_add_epi64(rows, _mm256_sad_epu8(_mm256_andnot_si256(_mm256_or_si256(long, rest), w), zero));
            thick = _mm256_sub_epi16(thick, _mm256_andnot_si256(rest, long));
            i += 16;
        }
        m += sum(rows);
        strips += sum(_mm256_sad_epu8(thick, zero));
        if m > u64::from(cap_m) || strips > cap_strips as u64 {
            return Some(false);
        }
    }
    for i in i..n {
        one(records[i], Some(records[i - 1]), &mut m, &mut strips);
    }
    if m > u64::from(cap_m) || strips > cap_strips as u64 {
        return Some(false);
    }
    (m < u64::from(cap_m) && strips < cap_strips as u64).then_some(true)
}

/// The simple alternative: `true` only if the scan would refuse the block. A lower bound of its rows: the records of at most 16, less
/// 16 for each record of 127 (the rest of a cut run may be one of them) and 16 to spare.
///
/// # Safety
///
/// AVX2 must be available.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx,avx2")]
pub unsafe fn surely_over(records: &[u16], cap_m: u32) -> bool {
    let low = _mm256_set1_epi16(0xff);
    let limit = _mm256_set1_epi16(LIMIT);
    let most = _mm256_set1_epi16(127);
    let zero = _mm256_setzero_si256();
    let mut least = 0i64;
    for part in records.chunks(PART) {
        let (mut rows, mut cut) = (zero, zero);
        for x in part.chunks_exact(16) {
            // SAFETY: 16 records
            let w = _mm256_and_si256(unsafe { _mm256_loadu_si256(x.as_ptr().cast()) }, low);
            rows = _mm256_add_epi64(rows, _mm256_sad_epu8(_mm256_andnot_si256(_mm256_cmpgt_epi16(w, limit), w), zero));
            cut = _mm256_sub_epi16(cut, _mm256_cmpeq_epi16(w, most));
        }
        least += sum(rows) as i64 - 16 * sum(_mm256_sad_epu8(cut, zero)) as i64;
        if least - 16 > i64::from(cap_m) {
            return true;
        }
    }
    false
}

/// The sum of the four lanes
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx,avx2")]
#[inline]
unsafe fn sum(x: __m256i) -> u64 {
    let y = _mm_add_epi64(_mm256_castsi256_si128(x), _mm256_extracti128_si256::<1>(x));
    (_mm_cvtsi128_si64(y) + _mm_extract_epi64::<1>(y)) as u64
}

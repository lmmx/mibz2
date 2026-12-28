//! Whether the open kernel may take a block, from its run records: `within_cap` by vectors.
//!
//! That scan joins the pieces of a run cut at 127 rows, adds the rows of runs of at most `LIMIT`
//! (`m`) and counts the longer ones (`strips`), and refuses the block once either passes its cap.
//! The run that holds the primary row, if it is a long one, counts as one row and up to two strips.
use std::arch::x86_64::*;

use super::Cap;

/// `open::LIMIT`: the most rows of a thin run
const LIMIT: i16 = super::LIMIT as i16;
const _: () = assert!(super::LIMIT < 255);
/// Records between two looks at the caps
const PART: usize = 1024;

/// `within_cap(records, p, LIMIT, cap)` for any `p`, or `None` where the answer hangs on where the
/// primary row lies.
///
/// `m` and `strips` here are the scan's for a block whose primary row is in no long run. If it is
/// in one, that run gives one row and one or two strips where this counts one strip. So the scan's
/// totals are these or up to one more each: past a cap here is past it there, and one below both
/// caps here is within them there. Both only grow along the records, so stopping early changes
/// nothing.
///
/// Two neighbouring records may have one byte only where a run was cut (`Runs::is_injective`: the
/// first has 127 rows). Then a record that repeats the byte before it is the rest of a long run,
/// and adds nothing.
///
/// # Safety
///
/// AVX2 must be available.
#[target_feature(enable = "avx,avx2")]
pub(super) unsafe fn count(records: &[u16], cap: Cap) -> Option<bool> {
    let (m, strips) = totals(records, cap);
    let (cap_m, cap_strips) = (u64::from(cap.m), cap.strips as u64);
    if m > cap_m || strips > cap_strips {
        return Some(false);
    }
    (m < cap_m && strips < cap_strips).then_some(true)
}

/// The strips that the kernel's first pass lists of these records, all of them, for the primary row
/// `p`: the strips of `totals`, and one more where the row parts a long run in two.
///
/// # Safety
///
/// As `count`.
#[target_feature(enable = "avx,avx2")]
pub(super) unsafe fn strips(records: &[u16], p: u32) -> usize {
    let (_, strips) = totals(records, Cap::NONE);
    let rows = |x: u16| u32::from(x & 0xff);
    // the record that holds the row, `i`, and its first row
    let (mut i, mut at) = (0, 0);
    for part in records.chunks(PART) {
        let more: u32 = part.iter().map(|&x| rows(x)).sum();
        if p - at < more {
            break;
        }
        (i, at) = (i + part.len(), at + more);
    }
    while i < records.len() && p - at >= rows(records[i]) {
        (i, at) = (i + 1, at + rows(records[i]));
    }
    if i == records.len() {
        return strips as usize;
    }
    // and its run
    let mine = |x: u16| x >> 8 == records[i] >> 8;
    let before = records[..i].iter().rev().take_while(|&&x| mine(x));
    let after = records[i..].iter().take_while(|&&x| mine(x));
    let before = p - at + before.map(|&x| rows(x)).sum::<u32>();
    let after = after.map(|&x| rows(x)).sum::<u32>() - (p - at) - 1;
    let parted = before > 0 && after > 0 && before + 1 + after > super::LIMIT;
    strips as usize + usize::from(parted)
}

/// The rows in runs of at most `LIMIT`, and the longer runs; of the records up to where either
/// passes its cap, seen every `PART`.
///
/// # Safety
///
/// As `count`.
#[target_feature(enable = "avx,avx2")]
#[inline]
unsafe fn totals(records: &[u16], cap: Cap) -> (u64, u64) {
    let (cap_m, cap_strips) = (u64::from(cap.m), cap.strips as u64);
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
                (
                    _mm256_loadu_si256(at.cast()),
                    _mm256_loadu_si256(at.sub(1).cast()),
                )
            };
            let w = _mm256_and_si256(x, low);
            let long = _mm256_cmpgt_epi16(w, limit);
            let rest = _mm256_srai_epi16::<8>(_mm256_cmpeq_epi8(x, b));
            rows = _mm256_add_epi64(
                rows,
                _mm256_sad_epu8(_mm256_andnot_si256(_mm256_or_si256(long, rest), w), zero),
            );
            thick = _mm256_sub_epi16(thick, _mm256_andnot_si256(rest, long));
            i += 16;
        }
        m += sum(rows);
        strips += sum(_mm256_sad_epu8(thick, zero));
        if m > cap_m || strips > cap_strips {
            return (m, strips);
        }
    }
    for i in i..n {
        one(records[i], Some(records[i - 1]), &mut m, &mut strips);
    }
    (m, strips)
}

/// The sum of the four lanes
#[target_feature(enable = "avx,avx2")]
#[inline]
unsafe fn sum(x: __m256i) -> u64 {
    let y = _mm_add_epi64(_mm256_castsi256_si128(x), _mm256_extracti128_si256::<1>(x));
    (_mm_cvtsi128_si64(y) + _mm_extract_epi64::<1>(y)) as u64
}

#[cfg(all(test, target_os = "linux"))]
mod tests;

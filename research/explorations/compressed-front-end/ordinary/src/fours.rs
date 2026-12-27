//! Where RLE1's runs are in an inverted block: `rle::find_runs_avx2` without a branch on the bytes.
//!
//! RLE1 writes a run of four or more as four bytes and a count. The shipped scan takes 62 places at a time, and in each window it
//! branches on whether another run starts there and on whether one goes past the window's end. Here every place where four equal bytes
//! start is put on a list, three to a window whether there are any or not; then one pass over the list drops the places inside the run before
//! by a conditional move.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;
use std::mem::{offset_of, size_of, MaybeUninit};

/// `rle::Run`: where the four bytes start, their byte, the count after them
pub type Run = (u32, u8, u8);

/// Places a window looks at: a place needs the three bytes after it, and 64 comparisons are at hand
const WINDOW: usize = 62;
/// Windows listed before the pass over the list
const PART: usize = 64;
/// Places stored without a look at how many there are
const FEW: usize = 3;
/// The most places of a part, and what the last window's last turn of stores may write past them
const ROOM: usize = PART * WINDOW + FEW;

/// The runs that start in `rle` below the place returned, appended to `runs`; from that place on the shipped scalar loop goes on (it
/// is no place inside a run). At most the last 70 bytes are left to it.
///
/// A run's five bytes are taken whole, so a place is a run's if it is not among the five of the run before. The scalar loop finds
/// the same: it goes from place to place and past each run. The one error, a run whose count is past the end, cannot come up here,
/// as every place listed has its fifth byte inside.
///
/// # Safety
///
/// AVX2, BMI1 and POPCNT must be available, and `rle` must be shorter than 2^32 bytes.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,popcnt")]
pub unsafe fn find(rle: &[u8], runs: &mut Vec<Run>) -> usize {
    const { assert!(size_of::<Run>() == 8) };
    let n = rle.len();
    let p = rle.as_ptr();
    let mut list = [MaybeUninit::<u32>::uninit(); ROOM];
    let list = list.as_mut_ptr().cast::<u32>();
    let mut i = 0;
    // the first byte past the last run
    let mut free = 0u32;
    while i + WINDOW + 4 <= n {
        // windows that end four bytes or more before the block's end
        let windows = ((n - 4 - i) / WINDOW).min(PART);
        // where the next window's places go
        let mut to = list;
        for _ in 0..windows {
            _mm_prefetch::<_MM_HINT_T0>(p.wrapping_add(i + 512).cast());
            // SAFETY (the loads): the last byte read is `i + 64`, and `i + 66 <= n`
            let equal = |at: usize| {
                let next = _mm256_loadu_si256(p.add(at + 1).cast());
                u64::from(_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_loadu_si256(p.add(at).cast()), next)) as u32)
            };
            let m = equal(i) | equal(i + 32) << 32;
            // bit j, below 62: the bytes from i + j to i + j + 3 are equal
            let mut s = m & (m >> 1) & (m >> 2);
            // SAFETY: at most `WINDOW` places a window, and a turn of stores starts below the window's last place, or is its first
            let end = to.add(s.count_ones() as usize);
            loop {
                for j in 0..FEW {
                    *to.add(j) = (i as u32).wrapping_add(s.trailing_zeros());
                    s = _blsr_u64(s);
                }
                to = to.add(FEW);
                if to >= end {
                    break;
                }
            }
            to = end;
            i += WINDOW;
        }
        let k = to.offset_from(list) as usize;
        // every place may be written, and one more than are kept
        runs.reserve(k + 1);
        let mut out = runs.as_mut_ptr().add(runs.len());
        for j in 0..k {
            // SAFETY: the first `k` entries were written; a place is at most `i + 61` for its window, and `i + 66 <= n`
            let from = *list.add(j);
            let byte = u64::from(*p.add(from as usize)) << (8 * offset_of!(Run, 1));
            let count = u64::from(*p.add(from as usize + 4)) << (8 * offset_of!(Run, 2));
            let x = u64::from(from) << (8 * offset_of!(Run, 0)) | byte | count;
            // SAFETY: at most `j` runs were kept, and there is room for `k + 1`
            out.cast::<u64>().write_unaligned(x);
            let run = from >= free;
            out = out.add(usize::from(run));
            free = if run { from + 5 } else { free };
        }
        // SAFETY: all entries below `out` are written
        let len = out.offset_from(runs.as_ptr()) as usize;
        runs.set_len(len);
    }
    i.max(free as usize)
}

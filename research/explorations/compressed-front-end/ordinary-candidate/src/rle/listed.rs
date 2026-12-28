//! RLE1's runs in an inverted block, as `find_runs_avx2` finds them, but without a branch on the
//! bytes where runs are close.
//!
//! That scan takes 62 places at a time, and in each window it branches on whether another run
//! starts there and on whether one goes past the window's end. In text that is a guess each time;
//! in a block with few runs it is none. So the block is taken in parts of 64 windows. A part after
//! one with few runs is scanned as there. In the others every place where four equal bytes start is
//! put on a list, three to a window whether there are any or not; then one pass over the list drops
//! the places inside the run before by a conditional move.
//!
//! The list is on the stack, 16 kB. The runs' own buffer grows as `find_runs_avx2` makes it grow,
//! by the runs that there are: a part has up to five times as many places as runs, and to ask for
//! room for all of them would leave a worker with a larger buffer than its blocks need.
use std::arch::x86_64::*;
use std::mem::MaybeUninit;

use super::Run;

/// Places a window looks at: a place needs the three bytes after it, and 64 comparisons are at hand
const WINDOW: usize = 62;
/// Windows of a part
const PART: usize = 64;
/// A part with a run for every this many windows, or more, has the next one listed
const FEWEST: usize = 8;
/// Places stored without a look at how many there are
const FEW: usize = 3;
/// The most places of a part, and what the last window's last turn of stores may write past them
const ROOM: usize = PART * WINDOW + FEW;
// (that turn begins below the last window's last place, a multiple of `FEW` behind its first)
const _: () = assert!((PART - 1) * WINDOW + (WINDOW - 1) / FEW * FEW + FEW <= ROOM);

/// Bit j, below 62, of the window at `p`: the bytes from j to j + 3 are equal
///
/// # Safety
///
/// AVX2; 65 bytes at `p`.
#[target_feature(enable = "avx,avx2")]
#[inline]
unsafe fn window(p: *const u8) -> u64 {
    let equal = |p: *const u8| {
        let next = _mm256_loadu_si256(p.add(1).cast());
        u64::from(
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_loadu_si256(p.cast()), next)) as u32,
        )
    };
    let m = equal(p) | equal(p.add(32)) << 32;
    m & (m >> 1) & (m >> 2)
}

/// The runs that start in `rle` below the place returned, appended to `runs`; from that place on
/// the shipped scalar loop goes on (it is no place inside a run). At most the last 70 bytes are
/// left to it.
///
/// A run's five bytes are taken whole, so a place is a run's if it is not among the five of the run
/// before. The scalar loop finds the same: it goes from place to place and past each run. The one
/// error, a run whose count is past the end, cannot come up here, as every place found has its
/// fifth byte inside.
///
/// # Safety
///
/// AVX2, BMI1 and POPCNT must be available, and `rle` must be shorter than 2^32 bytes.
#[target_feature(enable = "avx,avx2,bmi1,popcnt")]
pub(super) unsafe fn find(rle: &[u8], runs: &mut Vec<Run>) -> usize {
    let n = rle.len();
    let p = rle.as_ptr();
    let mut list = [MaybeUninit::<u32>::uninit(); ROOM];
    let list = list.as_mut_ptr().cast::<u32>();
    // the next window, and the first byte past the last run of the list (one found as shipped ends
    // at `i` or before)
    let (mut i, mut free) = (0, 0u32);
    let mut many = false;
    // (every window here ends four bytes or more before the block's end)
    while i + WINDOW + 4 <= n {
        let windows = ((n - 4 - i) / WINDOW).min(PART);
        let before = runs.len();
        if !many {
            // as shipped
            i = i.max(free as usize);
            let stop = i + windows * WINDOW;
            while i < stop && i + WINDOW + 4 <= n {
                // SAFETY: 66 bytes are left at `i`
                let mut s = window(p.add(i));
                i += WINDOW;
                while s != 0 {
                    let at = i - WINDOW + s.trailing_zeros() as usize;
                    // SAFETY: a place is at most 61 past the window's first, and its fifth byte 65
                    runs.push((at as u32, *p.add(at), *p.add(at + 4)));
                    if at + 5 >= i {
                        i = at + 5;
                        break;
                    }
                    s &= u64::MAX << (at + 5 + WINDOW - i);
                }
            }
        } else {
            // where the next window's places go
            let mut to = list;
            for _ in 0..windows {
                // SAFETY: 66 bytes are left at `i`
                let mut s = window(p.add(i));
                // SAFETY: at most `WINDOW` places a window, and a turn of stores starts below the
                // window's last place, or is its first
                let end = to.add(s.count_ones() as usize);
                loop {
                    #[cfg(any(test, debug_assertions))]
                    assert!(to.offset_from(list) as usize + FEW <= ROOM);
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
            if runs.capacity() - before < k {
                // There may be no room for as many: run by run, so that the buffer grows by the
                // runs, and to the size that it ever had for them
                for j in 0..k {
                    // SAFETY: as below
                    let from = *list.add(j);
                    if from >= free {
                        runs.push((from, *p.add(from as usize), *p.add(from as usize + 4)));
                        free = from + 5;
                    }
                }
            } else {
                let mut out = runs.as_mut_ptr().add(before);
                for j in 0..k {
                    // SAFETY: the first `k` entries were written; a place is at most 61 past its
                    // window's first, and its fifth byte 65
                    let from = *list.add(j);
                    // SAFETY: at most `j` places before this one were kept, and there is room for
                    // `k` more than there were
                    out.write((from, *p.add(from as usize), *p.add(from as usize + 4)));
                    let run = from >= free;
                    out = out.add(usize::from(run));
                    free = if run { from + 5 } else { free };
                }
                // SAFETY: all entries below `out` are written
                let len = out.offset_from(runs.as_ptr()) as usize;
                runs.set_len(len);
            }
        }
        many = (runs.len() - before) * FEWEST >= windows;
    }
    i.max(free as usize)
}

#[cfg(all(test, target_os = "linux"))]
mod tests;

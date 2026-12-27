//! The LF table of a block from its run records, eight rows at a time.
//!
//! The shipped loop takes a record at a time and stores its rows eight to a step, so the width of every run decides a branch. Here a
//! record is one store, of the entry its first row gets, at that row's place in a small tile; and the rows without a store
//! take the entry before them, plus the distance, in a second pass that has no branch on the data.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;
use std::mem::MaybeUninit;

/// Rows gathered in the tile before a pass over it. (Not 2,048: the tile's halves would then lie 4,096 bytes apart, and a load in one half looks
/// to the CPU like a store to the other that is still under way.)
pub const ROWS: usize = 2560;
/// Rows of one step of that pass
const STEP: usize = 32;
/// Records of one step of the gathering
const TURN: usize = 8;
/// The most rows of a record
const CAP: usize = 127;
/// The tile's room: a turn of records may start at the last row before `ROWS`, and the rows a pass leaves are moved a
/// whole step at a time
const ROOM: usize = ROWS + TURN * CAP + STEP;
/// A row where no record starts. An entry is below 2^28 (`MOST`), and so is 256 times a row. So `BIAS` + 256 * row - entry is positive
/// and `BIAS` + 256 * row - `NONE` negative.
const NONE: u32 = 0x8000_0000;
const BIAS: u32 = 1 << 29;
/// The rows of a block taken here are fewer
pub const MOST: usize = 1 << 20;

#[repr(C, align(64))]
struct Tile([u32; ROOM]);

/// For each set of rows where no record starts (a bit a row): the nearest row at or before each row where one does, or the sign
/// bit where there is none among the eight
#[repr(C, align(64))]
struct Nearest([[u32; 8]; 256]);
static NEAREST: Nearest = Nearest(nearest());

const fn nearest() -> [[u32; 8]; 256] {
    let mut t = [[1 << 31; 8]; 256];
    let mut set = 0;
    while set < 256 {
        let mut row = 0;
        let mut last = 1 << 31;
        while row < 8 {
            if set >> row & 1 == 0 {
                last = row as u32;
            }
            t[set][row] = last;
            row += 1;
        }
        set += 1;
    }
    t
}

/// Every lane the last lane of `y`; `last` holds sevens. (Written out because the compiler makes two shuffles of it.)
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn last_of(y: __m256i, last: __m256i) -> __m256i {
    let x;
    std::arch::asm!("vpermd {x}, {last}, {y}", x = lateout(ymm_reg) x, last = in(ymm_reg) last, y = in(ymm_reg) y,
        options(pure, nomem, nostack, preserves_flags));
    x
}

/// The bounds the text beside the code claims, asserted where the crate is built with `checked` (`check fill seams`)
macro_rules! holds {
    ($($x:tt)*) => {
        if cfg!(feature = "checked") {
            assert!($($x)*);
        }
    };
}
#[cfg(feature = "checked")]
thread_local! {
    /// What the full tiles were like: rows done, rows left over, distance from the middle back to the record before it
    pub static SEEN: std::cell::RefCell<std::collections::BTreeSet<(usize, usize, usize)>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// `p` in a register of its own: an address without an index takes one slot in every instruction, and a store to it can use the third
/// address port
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn own<T>(p: *mut T) -> *mut T {
    let q;
    // SAFETY: no instruction at all
    unsafe { std::arch::asm!("/* {q} */", q = inlateout(reg) p => q, options(pure, nomem, nostack, preserves_flags)) };
    q
}

/// The table of `fill_avx2_trusted`, entry for entry.
///
/// # Safety
///
/// AVX2 must be available. `runs` must tile `[0, n)` with `n < MOST`: every record has `1 <= (x & 0xff) <= 127`, and the records of
/// each byte `c` sum to its count, of which `next` holds the exclusive prefix sums (whose total is `n`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
pub unsafe fn fill(runs: &[u16], n: u32, mut next: [u32; 256], tt: &mut Vec<u32>) {
    debug_assert!((n as usize) < MOST);
    tt.clear();
    tt.reserve(n as usize + 8);
    let mut out = tt.as_mut_ptr();
    let (first, room) = (out, n as usize + 8);
    for (c, v) in next.iter_mut().enumerate() {
        *v = *v << 8 | c as u32;
    }
    let next = next.as_mut_ptr();
    let none = _mm256_set1_epi32(NONE as i32);
    // (written here once; `Tile([NONE; ROOM])` is built elsewhere on the stack and copied)
    let mut tile = MaybeUninit::<Tile>::uninit();
    let tile = own(tile.as_mut_ptr().cast::<u32>());
    const { assert!(ROOM % 8 == 0) };
    for at in (0..ROOM).step_by(8) {
        _mm256_store_si256(tile.add(at).cast(), none);
    }

    let last = _mm256_set1_epi32(7);
    let nearest = NEAREST.0.as_ptr().cast::<u8>();
    let (one, two) = (_mm256_set1_epi32(8 << 8), _mm256_set1_epi32(16 << 8));
    // `BIAS` + 256 * row for the next eight rows. Only differences between rows count, so a row may have any number that grows by one a row
    let mut rows = _mm256_add_epi32(_mm256_set1_epi32(BIAS as i32), _mm256_setr_epi32(0, 256, 512, 768, 1024, 1280, 1536, 1792));
    // that of the row where the last record started, less its entry
    let mut carry = _mm256_setzero_si256();

    let full = tile.add(ROWS);
    let mut at = tile;
    let mut rec = runs.as_ptr();
    let end = rec.add(runs.len());
    let turns = rec.add(runs.len() / TURN * TURN);
    macro_rules! record {
        ($k:expr) => {{
            let w = *rec.add($k).cast::<u8>() as u32;
            let c = *rec.add($k).cast::<u8>().add(1) as usize;
            holds!(rec.add($k) < end && (1..=CAP).contains(&(w as usize)));
            holds!(at >= tile && at < tile.add(ROOM) && *at == NONE);
            let v = *next.add(c);
            *at = v;
            at = own(at.add(w as usize));
            *next.add(c) = v + (w << 8);
        }};
    }
    // eight rows: `at` in the tile, their entries to `to`
    macro_rules! eight {
        ($at:expr, $to:expr, $rows:expr, $carry:expr) => {{
            holds!($at >= tile && $at.add(8) <= tile.add(ROOM) && ($at.offset_from(tile) as usize).is_multiple_of(8));
            holds!($to >= first && $to.offset_from(first) as usize + 8 <= room);
            let at = $at.cast::<__m256i>();
            let t = _mm256_sub_epi32($rows, _mm256_load_si256(at));
            let empty = _mm256_movemask_ps(_mm256_castsi256_ps(t)) as u32 as usize;
            let from = _mm256_load_si256(nearest.add(empty << 5).cast());
            _mm256_store_si256(at, none);
            let y = _mm256_permutevar8x32_epi32(t, from);
            let y = _mm256_castps_si256(_mm256_blendv_ps(_mm256_castsi256_ps(y), _mm256_castsi256_ps($carry), _mm256_castsi256_ps(from)));
            $carry = last_of(y, last);
            _mm256_storeu_si256($to.cast(), _mm256_sub_epi32($rows, y));
        }};
    }
    'all: loop {
        while at < full {
            if rec >= turns {
                break 'all;
            }
            record!(0);
            record!(1);
            record!(2);
            record!(3);
            record!(4);
            record!(5);
            record!(6);
            record!(7);
            rec = rec.add(TURN);
        }
        // The tile's rows in two halves side by side, so that a step need not wait for the carry of the one before it. The second
        // half's rows are numbered as the first's are, and its first carry is the last record before it.
        let whole = at.offset_from(tile) as usize & !(STEP - 1);
        let half = whole / 2;
        let mut before = half;
        let set = loop {
            holds!(before >= 8);
            before -= 8;
            let t = _mm256_load_si256(tile.add(before).cast());
            let set = !_mm256_movemask_ps(_mm256_castsi256_ps(t)) & 255;
            if set != 0 {
                break set;
            }
        };
        before += 31 - set.leading_zeros() as usize;
        let row = _mm256_extract_epi32::<0>(rows) as u32;
        let mut carry2 = _mm256_set1_epi32(row.wrapping_sub(((half - before) << 8) as u32).wrapping_sub(*tile.add(before)) as i32);
        let (mut a, mut b, mut to) = (tile, own(tile.add(half)), out);
        let stop = tile.add(half);
        while a < stop {
            let second = _mm256_add_epi32(rows, one);
            eight!(a, to, rows, carry);
            eight!(b, to.add(half), rows, carry2);
            eight!(a.add(8), to.add(8), second, carry);
            eight!(b.add(8), to.add(half + 8), second, carry2);
            rows = _mm256_add_epi32(rows, two);
            a = own(a.add(16));
            b = own(b.add(16));
            to = own(to.add(16));
        }
        carry = carry2;
        out = out.add(whole);
        #[cfg(feature = "checked")]
        {
            let left = at.offset_from(tile) as usize - whole;
            assert!(left < STEP && whole + STEP <= ROOM);
            SEEN.with_borrow_mut(|s| s.insert((whole, left, half - before)));
        }
        // the rows left over
        for k in 0..STEP / 8 {
            let from = tile.add(whole + 8 * k).cast::<__m256i>();
            let t = _mm256_load_si256(from);
            _mm256_store_si256(from, none);
            _mm256_store_si256(tile.add(8 * k).cast(), t);
        }
        at = at.sub(whole);
        holds!((STEP..ROOM).all(|k| *tile.add(k) == NONE));
    }
    while rec < end {
        record!(0);
        rec = rec.add(1);
    }
    let mut a = tile;
    while a < at {
        eight!(a, out, rows, carry);
        rows = _mm256_add_epi32(rows, one);
        a = a.add(8);
        out = out.add(8);
    }
    holds!(rec == end && out.offset_from(first) - a.offset_from(tile) + at.offset_from(tile) == n as isize);
    tt.set_len(n as usize);
}

/// Whether this fill is the better one for a block of `records` records in `n` rows. It does the same work for every row, and the
/// shipped loop does little for the rows of a long run. A short block does not earn back the tile and the lookup table.
pub fn takes(records: usize, n: usize) -> bool {
    (SHORT..MOST).contains(&n) && records * LEAST >= n
}
/// (`takes`) the fewest rows
const SHORT: usize = 4096;
/// (`takes`) a record for this many rows or fewer
const LEAST: usize = 12;

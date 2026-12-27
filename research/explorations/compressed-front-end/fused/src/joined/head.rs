//! A block's header: its fields, the selectors as runs, the code lengths. Anything irregular is `None`, and the
//! shipped reader is asked instead, which finds the same thing and names it.
use super::lanes::SLACK;
use super::tree::{Build, Tree, MAX_ALPHA, TREE, USED_AT};
use std::arch::x86_64::*;
use std::mem::MaybeUninit;

pub const GROUP: usize = 50;
pub const MAX_SELECTORS: usize = 18002;
pub const TABLES: usize = 6;

/// A selector run for the lanes: the table's offset in bytes, and above it the run's symbols
pub fn run(table: usize, groups: usize) -> u64 {
    (table * TREE) as u64 | ((groups * GROUP) as u64) << 32
}

/// The bytes of a buffer for the symbols of `groups` groups and the list of their runs, which lies at its end (`lanes`, point 6)
pub fn room(groups: usize) -> usize {
    groups * GROUP + SLACK + 8 + 7
}

#[derive(Clone)]
pub struct Head {
    pub crc: u32,
    pub orig_ptr: u32,
    /// the bytes in use, in order
    pub seq: [u8; 256],
    pub alpha: usize,
    pub max_len: usize,
    pub runs: usize,
    /// where the first run's record is, in bytes from the start of the buffer for the symbols
    pub list: usize,
    /// the first bit after the header
    pub bit: u64,
}

/// Most significant bit first; zeros past the end
#[derive(Clone, Copy)]
struct Rd<'a> {
    /// (8 bytes or more)
    d: &'a [u8],
    pos: usize,
    buf: u64,
    live: u32,
}

impl<'a> Rd<'a> {
    #[inline(always)]
    fn at(d: &'a [u8], bit: u64) -> Rd<'a> {
        assert!(d.len() >= 8);
        let mut r = Rd {
            d,
            pos: (bit / 8) as usize,
            buf: 0,
            live: 0,
        };
        r.fill();
        r.skip((bit % 8) as u32);
        r
    }
    /// 56 bits or more
    #[inline(always)]
    fn fill(&mut self) {
        let w = if self.pos <= self.d.len() - 8 {
            // SAFETY: 8 bytes from `pos` are in the slice (its length is at least 8, `at`)
            unsafe { word(self.d, self.pos) }
        } else {
            last(self.d, self.pos)
        };
        self.buf |= w >> self.live;
        self.pos += ((self.live ^ 63) >> 3) as usize;
        self.live |= 56;
    }
    #[inline(always)]
    fn skip(&mut self, n: u32) {
        self.buf <<= n & 63;
        self.live -= n;
    }
    /// 1 to 56 bits
    #[inline(always)]
    fn bits(&mut self, n: u32) -> u64 {
        self.fill();
        let v = self.buf >> (64 - n);
        self.skip(n);
        v
    }
    fn bit(&self) -> u64 {
        self.pos as u64 * 8 - u64::from(self.live)
    }
}

/// The 8 bytes at `pos`, the first highest.
///
/// # Safety
/// `pos + 8 <= d.len()`
#[inline(always)]
unsafe fn word(d: &[u8], pos: usize) -> u64 {
    // SAFETY: the caller's
    u64::from_be(unsafe { d.as_ptr().add(pos).cast::<u64>().read_unaligned() })
}

/// The 8 bytes at `pos`, those past the end zero
#[cold]
#[inline(never)]
fn last(d: &[u8], pos: usize) -> u64 {
    (0..8).fold(0, |v, k| {
        v << 8 | u64::from(d.get(pos + k).copied().unwrap_or(0))
    })
}

/// The header at `bit` of a block that ends before `until` if it is sound: tables into `trees` (those that a selector names), and the runs into `out`, whose content is dropped: it is the buffer for the block's symbols, and
/// grows here if it must, but only for a header that is sound and as far as the block can use it. The records of the runs, 8 bytes each and aligned, end with the mark's, flush
/// with byte `room(groups)`; selectors past those groups are read and dropped.
///
/// # Safety
/// The processor has the features.
///
/// What the lanes rely on, after `Some`: the `runs` records from `list` on name only trees that `b` has built, the runs together hold at most
/// `MAX_OUT` symbols, each a whole number of groups and at least one, and the record behind them is the end mark, on `trees[TABLES]`; that record begins at least
/// `SLACK` bytes behind the place of the last symbol; and `bit` is past byte 8 of `d` and inside it.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
pub unsafe fn read<B: Build>(
    d: &[u8],
    bit: u64,
    until: u64,
    level: u32,
    out: &mut Vec<u8>,
    trees: &mut [Tree; TABLES + 1],
    b: &mut B,
) -> Option<Head> {
    if d.len() < 8 || bit / 8 >= d.len() as u64 {
        return None;
    }
    let mut r = Rd::at(d, bit);
    if r.bits(48) != 0x3141_5926_5359 {
        return None;
    }
    let crc = r.bits(32) as u32;
    // (a randomised block has the top bit set and is refused with the origins out of range)
    let orig_ptr = r.bits(25) as u32;
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return None;
    }
    let mut rows = r.bits(16) as u16;
    let mut seq = [0u8; 256];
    let mut n = 0usize;
    while rows != 0 {
        let hi = rows.leading_zeros();
        rows ^= 0x8000 >> hi;
        let mut w = r.bits(16) as u16;
        while w != 0 {
            let lo = w.leading_zeros();
            w ^= 0x8000 >> lo;
            seq[n & 255] = (hi * 16 + lo) as u8;
            n += 1;
        }
    }
    let tables = r.bits(3) as usize;
    let sels = r.bits(15) as usize;
    if n == 0 || !(2..=TABLES).contains(&tables) || sels == 0 {
        return None;
    }
    let alpha = n + 2;
    trees.iter_mut().for_each(|t| t.used = 0);
    // (those past the most that a block may have are read and dropped)
    let mut groups = sels.min(MAX_SELECTORS);
    out.clear();
    if out.capacity() < room(groups) {
        // SAFETY: the features are the caller's
        let end = unsafe { sound(r, tables, sels, alpha) }?;
        // A symbol is a bit or more, and a row or more if it is not the last: a header does not get room for symbols that cannot be there
        let most = until.saturating_sub(end).min(max_len as u64 + 1);
        groups = groups.min(most.div_ceil(GROUP as u64) as usize).max(1);
        if out.capacity() < room(groups) {
            *out = Vec::new(); // (given back before a larger one is asked for)
            out.reserve_exact(room(groups));
        }
    }
    // SAFETY: any bytes are a `MaybeUninit<u64>`
    let (before, words, _) =
        unsafe { out.spare_capacity_mut()[..room(groups)].align_to_mut::<MaybeUninit<u64>>() };
    let from = words.len().checked_sub(groups + 1)?;
    let (at, list) = (before.len() + from * 8, &mut words[from..]);
    let runs = if sels == groups && r.pos + sels + 16 <= d.len() {
        let first = r.bit();
        let (runs, end) = selectors(d, first, tables, sels, list, trees)?;
        r = Rd::at(d, end);
        runs
    } else {
        many(&mut r, tables, sels, groups, list, trees)?
    };
    // flush with the end: then as many groups are left behind each record as there are records, or more
    list.copy_within(..=runs, groups - runs);
    let list = at + (groups - runs) * 8;
    let mut lens = [0u8; MAX_ALPHA + 8];
    for tree in &mut trees[..tables] {
        r = lengths(r, &mut lens, alpha)?;
        if tree.used != 0 {
            b.build(&lens[..alpha], tree);
        }
    }
    (r.bit() <= d.len() as u64 * 8).then_some(Head {
        crc,
        orig_ptr,
        seq,
        alpha,
        max_len,
        runs,
        list,
        bit: r.bit(),
    })
}

/// The rest of a header, from its selectors on, read and dropped: the bit after it if it is sound. A buffer grows only for such a one, so that damage
/// costs no memory
///
/// # Safety
/// The processor has the features.
#[cold]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn sound(mut r: Rd<'_>, tables: usize, sels: usize, alpha: usize) -> Option<u64> {
    let mut left = sels;
    while left > 0 {
        r.fill();
        // 56 bits, the first one highest; each zero ends a selector
        let x = r.buf >> 8;
        let mut zeros = !x & ((1 << 56) - 1);
        for _ in left..zeros.count_ones() as usize {
            zeros &= zeros - 1;
        }
        // (with no zero at all, all 56 bits are looked at and are too many ones)
        let end = zeros.trailing_zeros() % 64;
        let x = x >> end;
        if (1..tables).fold(x, |t, _| t & (t << 1)) != 0 {
            return None;
        }
        left -= zeros.count_ones() as usize;
        r.skip(56 - end);
    }
    let mut lens = [0u8; MAX_ALPHA + 8];
    for _ in 0..tables {
        // SAFETY: the features are the caller's
        r = unsafe { lengths(r, &mut lens, alpha) }?;
    }
    Some(r.bit()).filter(|&bit| bit <= r.d.len() as u64 * 8)
}

/// Row j: positions of a list after its j-th was taken to the front
static TAKE: [[u32; 8]; 8] = {
    let mut t = [[0u32; 8]; 8];
    let mut j = 0;
    while j < 8 {
        let mut k = 0;
        while k < 8 {
            t[j][k] = if k == 0 {
                j as u32
            } else if k <= j {
                k as u32 - 1
            } else {
                k as u32
            };
            k += 1;
        }
        j += 1;
    }
    t
};

/// The selectors from bit `at` as runs, an end mark after them (table `TABLES`, which has no codes: a lane stays there until
/// it leaves, so the mark must have room for a symbol); how many, and the bit after the selectors. Marks the tables named.
///
/// A selector is so many ones and a zero: how far back in the order the table stands that is taken to the front. So every
/// zero is a selector, and every one that follows a one begins a run. A window of 57 bits is turned into two masks, the first ones and the
/// zeros that end them, and the runs are read off the masks, with nothing carried from one to the next but the order.
///
/// The caller has seen that `sels + 16` bytes from `at` on are in `d`.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn selectors(
    d: &[u8],
    mut at: u64,
    tables: usize,
    sels: usize,
    list: &mut [MaybeUninit<u64>],
    trees: &mut [Tree; TABLES + 1],
) -> Option<(usize, u64)> {
    assert!((at / 8) as usize + sels + 16 <= d.len() && sels < list.len());
    let trees = trees.as_mut_ptr().cast::<u8>();
    let first = list.as_mut_ptr().cast::<[u32; 2]>();
    let mut to = first;
    // the tables' offsets, in the selectors' order
    let mut order = _mm256_mullo_epi32(
        _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 6),
        _mm256_set1_epi32(TREE as i32),
    );
    let mut now = 0u32;
    // the first selector on its own, so that no run is empty
    // SAFETY: the bytes the caller has seen
    let j = (!(unsafe { word(d, (at / 8) as usize) } << (at % 8))).leading_zeros() as usize;
    if j >= tables {
        return None;
    }
    let take = |order: __m256i, j: usize| {
        // SAFETY: `j < 8` (at most 5: see the calls), a row of 32 bytes
        let order = _mm256_permutevar8x32_epi32(order, unsafe {
            _mm256_loadu_si256(TAKE.as_ptr().add(j).cast())
        });
        (order, _mm256_cvtsi256_si32(order) as u32)
    };
    if j > 0 {
        (order, now) = take(order, j);
    }
    at += j as u64 + 1;
    let mut left = sels - 1;
    // where the selector stands that began the run, from the window's start; the run has `here - began` selectors up to `here`
    let mut began = -1i64;
    while left > 0 {
        // SAFETY: a selector takes 6 bits at most once `far` below has passed it, so `at` is within `sels` bytes and one of where it began
        let mut x =
            (unsafe { word(d, (at / 8) as usize) } << (at % 8)).reverse_bits() & ((1 << 57) - 1);
        let mut end = 57u32;
        let zeros = !x & ((1 << 57) - 1);
        let mut n = zeros.count_ones() as usize;
        if n >= left {
            // the last window: up to the last selector's zero
            let z = (1..left).fold(zeros, |z, _| z & (z - 1));
            end = z.trailing_zeros() + 1;
            x &= (1 << end) - 1;
            n = left;
        }
        let far = (1..tables).fold(x, |t, _| t & (t << 1));
        if far != 0 {
            return None;
        }
        let mut starts = x & !(x << 1);
        let mut ends = !x & (x << 1) & ((1 << 57) - 1);
        while ends != 0 {
            let (s, e) = (
                i64::from(starts.trailing_zeros()),
                i64::from(ends.trailing_zeros()),
            );
            starts &= starts - 1;
            ends &= ends - 1;
            // SAFETY: every run holds a selector of its own, so there are at most `sels < list.len()` with the last one, and a place is left for the mark; `now` is an
            // offset of one of the first six trees (`order` holds only those in its first six places, and `j < tables` by `far`)
            unsafe {
                *to = [now, (s - began) as u32 * GROUP as u32];
                to = to.add(1);
                *trees.add(now as usize + USED_AT) = 1;
            }
            (order, now) = take(order, (e - s) as usize);
            began = e;
        }
        // (ones that the window cuts are read again from their first)
        if starts != 0 {
            end = starts.trailing_zeros();
        }
        began -= i64::from(end);
        at += u64::from(end);
        left -= n;
    }
    // SAFETY: as above; and one mark
    unsafe {
        *to = [now, -began as u32 * GROUP as u32];
        *trees.add(now as usize + USED_AT) = 1;
        *to.add(1) = [(TABLES * TREE) as u32, GROUP as u32];
        Some((to.offset_from(first) as usize + 1, at))
    }
}

/// The same a selector at a time: near the input's end; and where there are more than `most`, those past it
/// are read and dropped, as libbzip2 1.0.8 does past `MAX_SELECTORS`
#[cold]
#[inline(never)]
fn many(
    r: &mut Rd,
    tables: usize,
    sels: usize,
    most: usize,
    list: &mut [MaybeUninit<u64>],
    trees: &mut [Tree; TABLES + 1],
) -> Option<usize> {
    let mut order = [0usize, 1, 2, 3, 4, 5];
    let (mut n, mut run_, mut g) = (0, 0, 0);
    for i in 0..sels {
        r.fill();
        let j = (!r.buf).leading_zeros() as usize;
        if j >= tables {
            return None;
        }
        r.skip(j as u32 + 1);
        if i >= most {
            continue;
        }
        order[..=j].rotate_right(1);
        if run_ > 0 && order[0] != g {
            list[n].write(run(g, run_));
            n += 1;
            run_ = 0;
        }
        g = order[0];
        trees[g].used = 1;
        run_ += 1;
    }
    list[n].write(run(g, run_));
    list[n + 1].write(run(TABLES, 1));
    Some(n + 1)
}

/// What 8 bits say of the code lengths that begin there. Byte 0: the bits used. Byte 1: the lengths ended (0 to 4). Byte 2: the
/// change over all of them, or -100 where steps go both ways within the entry's bits (the range check fails then, and the slow way is taken). Bytes 4 to 7: each ended length's
/// change from the start, as one sum (a change down borrows from the byte above, and the addition of the start gives it back).
///
/// An entry takes lengths as long as none turns back, so that every value on the way is between the first and the last.
static STEPS: [u64; 256] = {
    let mut t = [0u64; 256];
    let mut p = 0usize;
    while p < 256 {
        let (mut at, mut ended, mut change, mut used, mut kept, mut each) =
            (0u32, 0u64, 0i64, 0u32, 0i64, 0u64);
        let (mut up, mut down, mut both) = (false, false, false);
        while ended < 4 {
            // one length: its steps, then a zero, within the 8 bits
            while at + 2 <= 8 && p >> (7 - at) & 1 == 1 {
                if p >> (6 - at) & 1 == 1 {
                    change -= 1;
                    down = true;
                } else {
                    change += 1;
                    up = true;
                }
                at += 2;
            }
            both = up && down;
            if both || at >= 8 || p >> (7 - at) & 1 == 1 {
                break;
            }
            at += 1;
            each = each.wrapping_add((change as u64) << (32 + 8 * ended));
            ended += 1;
            (used, kept) = (at, change);
        }
        if ended == 0 {
            // not one length ends here: its steps alone
            (used, kept) = (at, if both { -100 } else { change });
        }
        t[p] = used as u64 | ended << 8 | ((kept & 255) as u64) << 16 | each;
        p += 1;
    }
    t
};

/// One table's code lengths: 5 bits to start from, then for each some steps (`10` up, `11` down) and a `0`
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn lengths<'a>(
    mut r: Rd<'a>,
    lens: &mut [u8; MAX_ALPHA + 8],
    alpha: usize,
) -> Option<Rd<'a>> {
    let before = r;
    let mut now = r.bits(5) as u32;
    // the values met, by their low six bits: each must be 1 to 20
    let mut met = 1u64 << now;
    let mut n = 0usize;
    'all: while n + 4 <= alpha {
        r.fill();
        for _ in 0..6 {
            let e = STEPS[(r.buf >> 56) as usize];
            r.skip(e as u32 & 15);
            let four = (e >> 32) as u32;
            lens[n..n + 4]
                .copy_from_slice(&(four.wrapping_add(now.wrapping_mul(0x0101_0101))).to_le_bytes());
            now = now.wrapping_add((e >> 16) as u8 as i8 as u32);
            met |= 1 << (now & 63);
            n += (e >> 8 & 7) as usize;
            if n + 4 > alpha {
                break 'all;
            }
        }
        if r.pos > r.d.len() + 8 {
            return None;
        }
    }
    for l in lens[..alpha].iter_mut().skip(n) {
        r.fill();
        // the first zero among the first bits of the pairs
        let two = (!r.buf & 0xAAAA_AAAA_AAAA_AA00 | 0x80).leading_zeros();
        let steps = two / 2;
        // the pairs' second bits: the steps down
        let down = (r.buf & !(u64::MAX >> two) & 0x5555_5555_5555_5555).count_ones();
        now = now.wrapping_add(steps).wrapping_sub(2 * down);
        met |= u64::from((down != 0) & (down != steps) | (two == 56)) | 1 << (now & 63);
        *l = now as u8;
        // (56 is as far as a `fill` goes: `met` is set, and the lengths are read again)
        r.skip((two + 1).min(56));
    }
    if met & !0x1f_fffe != 0 {
        return one_by_one(before, &mut lens[..alpha]);
    }
    Some(r)
}

/// What four steps do, each up (0) or down (1), the first one's bit highest: the change, and the lowest and the highest value after any of them, from the start
static FOUR: [[i8; 3]; 16] = {
    let mut t = [[0i8; 3]; 16];
    let mut i = 0;
    while i < 16 {
        let (mut at, mut low, mut high, mut k) = (0i8, 9i8, -9i8, 4);
        while k > 0 {
            k -= 1;
            at += 1 - 2 * (i >> k & 1) as i8;
            low = if at < low { at } else { low };
            high = if at > high { at } else { high };
        }
        t[i] = [at, low, high];
        i += 1;
    }
    t
};

/// The same, with every value on the way seen to. A length may go up and down for ever in a sound header, so four steps are taken at once
#[cold]
#[inline(never)]
fn one_by_one<'a>(mut r: Rd<'a>, lens: &mut [u8]) -> Option<Rd<'a>> {
    let mut now = r.bits(5) as i32;
    for l in lens {
        loop {
            if !(1..=20).contains(&now) || r.pos > r.d.len() + 8 {
                return None;
            }
            r.fill();
            // (behind the input there are zeros, so this ends)
            while r.live >= 8 && r.buf >> 56 & 0xaa == 0xaa {
                let x = (r.buf >> 56) as usize & 0x55;
                let x = (x | x >> 1) & 0x33;
                let [change, low, high] = FOUR[(x | x >> 2) & 15].map(i32::from);
                if now + low < 1 || now + high > 20 {
                    return None;
                }
                now += change;
                r.skip(8);
            }
            if r.bits(1) == 0 {
                break;
            }
            now += 1 - 2 * r.bits(1) as i32;
        }
        *l = now as u8;
    }
    Some(r)
}

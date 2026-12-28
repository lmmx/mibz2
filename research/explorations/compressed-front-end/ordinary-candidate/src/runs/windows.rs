//! The records front by traced windows: `front_avx2_u8`'s records for a block of many literals,
//! without its chain from each literal to the next.
//!
//! The shipped front moves its list of bytes a literal at a time, and each move waits for the last.
//! Here 64 literals are a window and the list stands still through it. Each literal's rank is
//! traced back through the moves of the literals before it in the window, for 32 windows side by
//! side, which gives the place of its byte in the list as the window found it (`trace`; the
//! windows' own loops do it for the next 32, woven in between their literals). Then the window's
//! literals are read and written at their places in any order, the places read are marked, the
//! new entries stand behind the list, and the list closes up over the marked ones (`turns`). An
//! entry has its byte and that byte's rows so far, so the counts come with it. The symbols are
//! parted into literals and their runs' rows by shuffles, 32 at a time (`structure`).
//!
//! What it leaves is what `front_avx2_u8` leaves: a record `byte << 8 | rows` for each run in
//! order, runs over 127 rows in pieces, each byte's rows, and the block's length. Every small block
//! is left to that front, and what this one has no arithmetic for; and one that has more rows than
//! its bound, of which nothing is said here but that (`Left`): which error it is, that front says to
//! a caller that asks.
//!
//! **Its memory.** It works in a `State` of some 105 kB. That is not kept by the worker, and not
//! asked for either: it lies in what the block's own symbols leave free of their buffer
//! (`state_behind`). A decoder's buffer has room for the most symbols that a block may have
//! (`block::MAX_SYMS`, 900,100), whatever the block's level, and a block that takes the records'
//! path has at most three symbols for every four rows of its bound: so 225,000 bytes are free at
//! least. Nothing is made and nothing given back, whichever way a block ends. A buffer with less
//! room (none of the decoder's) leaves its block to the shipped front.
//!
//! **What is unsafe here.** Every function that is `unsafe` wants AVX2, BMI1, BMI2, LZCNT and
//! POPCNT, for which `front` has asked, and pointers to the one `State` that `front` has made,
//! which nothing else knows of. What more one wants it says.
use std::arch::asm;
use std::arch::x86_64::*;
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::addr_of_mut;

use super::{room, room_for_records, Runs};
use crate::block::CompactSymbols;
use crate::Kernels;

/// Literals a window, windows a batch
const W: usize = 64;
const LANES: usize = 32;
const BATCH: usize = W * LANES;
/// Symbols the structure pass takes at a time
const CHUNK: usize = 2048;
/// Bytes that pass may read past a chunk
const OVER: usize = 160;
/// What a window's loop has woven in of the next batch's trace: nothing; two eights of rows, each
/// after the moves inside it; an eight after the moves of an earlier one. The first `INSIDES`
/// windows of a batch have the eights' own moves, the other 28 the pairs of eights.
const ALONE: u8 = 0;
const INSIDE: u8 = 1;
const ACROSS: u8 = 2;
const INSIDES: usize = 4;
/// The marks' addresses differ in their low byte alone for places under 256, in the low two for all
/// (a `State` begins a page)
const _: () = assert!(FROM_M % 256 == 0 && FROM_M / 4096 == (FROM_M + 256 + W + 31) / 4096);
/// What is stored and loaded aligned
const _: () = {
    assert!(
        offset_of!(State, m) % 32 == 0
            && offset_of!(State, ws) % 32 == 0
            && offset_of!(State, q) % 32 == 0
            && offset_of!(State, far) % 32 == 0
    );
    assert!(
        offset_of!(State, x) == 0
            && offset_of!(State, fresh) % 32 == 0
            && offset_of!(State, places16) % 32 == 0
            && offset_of!(State, lit) % 32 == 0
    );
    assert!(
        offset_of!(Batch, s) == 0
            && offset_of!(Batch, w) % 32 == 0
            && offset_of!(Batch, t) % 32 == 0
            && offset_of!(Batch, v) % 32 == 0
            && offset_of!(Batch, off) % 32 == 0
    );
};
/// The most rows a record holds
const CAP: u32 = 127;
/// The most run symbols of one run that is no error
const DIGITS: u32 = 21;
/// Blocks that may be longer keep the shipped front: a list entry has 24 bits for its byte's rows,
/// and a batch may pass the block's bound by the rows of its short runs and by one bound's worth of
/// long ones before that is seen. And a run of more than `DIGITS` symbols, which has 2^22 - 1 rows
/// or more, is over the bound of every block that is taken.
const LONGEST: usize = (1 << 22) - 2;
const _: () = assert!(LONGEST < (2 << DIGITS) - 1);
const _: () = assert!(2 * LONGEST + BATCH * (CAP as usize) < 1 << 24);

/// The least symbols of a block taken here. A block has a row or more for each symbol, so the table
/// that the inverse makes of it, of four bytes a row, is as large as a `State` or larger. (A
/// shorter block would not earn back the zeros that the `State` begins with.)
pub(super) const LEAST: usize = size_of::<State>() / 4;

/// What the front reads of a block
struct Block<'a> {
    syms: &'a [u8],
    pos256: &'a [u32],
    seq: &'a [u8; 256],
    max_len: usize,
}

/// 2,048 literals and what is worked out about them
#[repr(C, align(64))]
struct Batch {
    /// each literal's symbol (rank + 1; 0 for symbol 256) and its run's rows (at most 127)
    s: [u8; BATCH + CHUNK + 64],
    w: [u8; BATCH + CHUNK + 64],
    /// by rows, literal `i` of the 32 windows: the ranks less a bias. Once they are traced: each
    /// literal's place, or its low byte (and a window's worth more, which is read and not used)
    t: [u8; BATCH + W],
    /// by rows: the positions traced back; two classes: what brings a rank under 64 to the scale of
    /// the others
    v: [u8; BATCH],
    off: [u8; BATCH],
    longs: usize,
    n: usize,
    /// the runs over 127 rows, and a last one that no literal has; the others are never read, and
    /// hold what the memory held
    long: [MaybeUninit<Long>; BATCH + CHUNK + 1],
}

/// A run over 127 rows (C's order: the assembly reads the literal at a distance that it knows)
#[repr(C)]
#[derive(Clone, Copy)]
struct Long {
    /// its literal's number in the batch
    at: u32,
    rows: u32,
}

#[repr(C, align(4096))]
struct State {
    /// the list, oldest first, an entry `rows so far << 8 | byte`; 64 new entries after it, and
    /// room for what a store of eight writes past them
    x: [u32; 256 + W + 64],
    /// the places read in this window hold its stamp
    m: [u8; 256 + W + 32],
    /// a window's widths `<< 8`, in the order of `SPREAD`, half after half
    ws: [u32; W],
    /// the bytes of the window's literals, for the records that are made a window later
    fresh: [u8; W],
    /// two classes: its places, of every 32 in the order 0-7, 16-23, 8-15, 24-31
    places16: [u16; W],
    /// what the turn of a window keeps out of its registers
    turn: Turn,
    /// a chunk of symbols: each and the next in a byte; for each 32 the literals, the widths of 64
    /// and more, and the low half of the address that the batch's next literal went to
    q: [u8; CHUNK + OVER],
    lit: [u32; CHUNK / 32 + 8],
    far: [u32; CHUNK / 32],
    places: [u32; CHUNK / 32],
    /// the block's last symbols, with literals after them
    ends: [u8; CHUNK + 2 * OVER],
    batch: [Batch; 2],
}

/// What a window's turn keeps in memory
#[repr(C, align(64))]
struct Turn {
    /// four times the list's places; four times the marks' address
    la4: usize,
    m4: usize,
    /// the list's places and a window's new ones
    read: usize,
    /// where the next records go
    out: *mut u16,
    /// the literal to stop at
    end: usize,
    /// the next run over 127 rows that has no records yet
    long: *const Long,
    /// for each window, where the rows of the next batch are that its loop traces, and the moves
    pairs: [[*mut u8; 2]; LANES],
    /// one more than the second byte of the marks' address
    base: [u8; 32],
}
/// The distances that the assembly has as numbers: `const` operands came with a later compiler than
/// the crate asks for. Each is asserted.
macro_rules! offsets {
    ($($name:ident = $is_said:literal: $is:expr;)*) => {
        macro_rules! at { $(($name) => { $is_said };)* }
        const _: () = { $(assert!($is == at!($name));)* };
    };
}
// (the crate's oldest compiler does not count a use inside an unnamed constant)
#[allow(dead_code)]
const FROM_M: usize = offset_of!(State, m);
#[allow(dead_code)]
const TURN: usize = offset_of!(State, turn) - FROM_M;
offsets! {
    apart = 4160: offset_of!(Batch, w) - offset_of!(Batch, s);
    w = 4160: offset_of!(Batch, w);
    t = 8320: offset_of!(Batch, t);
    off = 2048: offset_of!(Batch, off) - offset_of!(Batch, v);
    far = 288: offset_of!(State, far) - offset_of!(State, lit);
    places = 544: offset_of!(State, places) - offset_of!(State, lit);
    widths = 352: offset_of!(State, ws) - FROM_M;
    fresh = 608: offset_of!(State, fresh) - FROM_M;
    places16 = 672: offset_of!(State, places16) - FROM_M;
    la4 = 832: TURN + offset_of!(Turn, la4);
    m4 = 840: TURN + offset_of!(Turn, m4);
    read = 848: TURN + offset_of!(Turn, read);
    out = 856: TURN + offset_of!(Turn, out);
    end = 864: TURN + offset_of!(Turn, end);
    long = 872: TURN + offset_of!(Turn, long);
    literal = 0: offset_of!(Long, at);
    pairs = 880: TURN + offset_of!(Turn, pairs);
    base = 1392: TURN + offset_of!(Turn, base);
    live = 6144: offset_of!(Tables, live);
    bytes = 7168: offset_of!(Tables, bytes);
}

/// The symbols in `bytes`, and a `State` in the room behind them, of zeros but for its lists of long
/// runs, which are as the memory was; `None` where that room is too small.
///
/// It is the last page of the buffer that a `State` fits behind, so the same one for every block
/// that comes in it, as near to the processor as a buffer of the worker's own would be. What the
/// reader of the next block writes there it writes before it reads. The lists take 16 of the 26
/// pages, and are written from their start on as far as a batch has long runs: so most of their
/// pages are never touched, and a worker of the decoder's holds eleven or twelve pages more for the
/// `State`, not 26.
fn state_behind(bytes: &mut Vec<u8>) -> Option<(&[u8], *mut State)> {
    let (m, room) = (bytes.len(), bytes.capacity());
    let p = bytes.as_mut_ptr();
    let last = (p as usize + room).checked_sub(size_of::<State>())?;
    let at = (last & !(std::mem::align_of::<State>() - 1)).checked_sub(p as usize)?;
    if at < m {
        return None;
    }
    // SAFETY: `m <= at` and `at + size_of::<State>() <= room`: the `State` is in the buffer's own
    // memory and behind its bytes, and aligned, as `at` was made so. Every field is an integer, a
    // pointer or an array of them, for which zeros will do, but for `Batch::long`, the last of each
    // batch, whose elements need not be anything (`MaybeUninit`). Both pointers come from one
    // `as_mut_ptr`, so neither ends the other's right to its bytes, and the buffer is borrowed as
    // long as the slice lives.
    unsafe {
        let st = p.add(at);
        st.write_bytes(0, offset_of!(State, batch) + offset_of!(Batch, long));
        let second = offset_of!(State, batch) + size_of::<Batch>();
        st.add(second).write_bytes(0, offset_of!(Batch, long));
        Some((std::slice::from_raw_parts(p, m), st.cast()))
    }
}

#[repr(C, align(64))]
struct Tables {
    /// for a set of literals among eight symbols: their places in order; the same plus 8
    pack: [[u8; 8]; 256],
    pack8: [[u8; 8]; 256],
    /// how many they are
    many: [u64; 256],
    /// for a set of dead entries among eight: the places of the others, three bits each; 4 times
    /// their number
    live: [u32; 256],
    bytes: [u64; 256],
}
static TABLES: Tables = tables();
const fn tables() -> Tables {
    let mut t = Tables {
        pack: [[0x80; 8]; 256],
        pack8: [[0x80; 8]; 256],
        many: [0; 256],
        live: [0; 256],
        bytes: [0; 256],
    };
    let mut m = 0;
    while m < 256 {
        let (mut k, mut j, mut l) = (0, 0, 0);
        while k < 8 {
            if m >> k & 1 == 1 {
                t.pack[m][j] = k as u8;
                t.pack8[m][j] = k as u8 + 8;
                j += 1;
            } else {
                t.live[m] |= (k as u32) << (3 * l);
                l += 1;
            }
            k += 1;
        }
        t.many[m] = j as u64;
        t.bytes[m] = 4 * l as u64;
        m += 1;
    }
    t
}

/// Why a block was left
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Left {
    /// It has more rows than its bound: every front gives an error. (Said of a block as the reader
    /// of the bits leaves it, whose list of symbols 256 names places of 255s, in order.)
    TooLong,
    /// The shipped front decides.
    Undecided,
}
use Left::{TooLong, Undecided};

/// The list's places: the alphabet's bytes, rounded up. (Those past it hold what `seq` has there,
/// as in the shipped list.)
fn places(eob: u16) -> usize {
    usize::from(eob)
        .saturating_sub(1)
        .clamp(1, 256)
        .next_multiple_of(32)
}

/// The records of `b`, each byte's rows and its length into `r`, as `front_avx2_u8` leaves them,
/// and the length returned; or nothing in `r`, and why. Behind the symbols, what their buffer has
/// free is written to; the symbols are as they were.
pub(super) fn front(b: &mut CompactSymbols, r: &mut Runs, k: Kernels) -> Result<usize, Left> {
    // (first of all: were this to stop part way, nobody may take the last block's word for `runs`)
    (r.trusted, r.len, r.injective) = (false, 0, false);
    r.runs.clear();
    let m = b.syms.bytes.len();
    if !super::front_fast(k) || !(LEAST..1 << 24).contains(&m) || b.max_len > LONGEST {
        return Err(Undecided);
    }
    let (syms, st) = state_behind(&mut b.syms.bytes).ok_or(Undecided)?;
    let s = Block {
        syms,
        pos256: &b.syms.pos256,
        seq: &b.seq_to_unseq,
        max_len: b.max_len,
    };
    let la = places(b.eob);
    // SAFETY: the CPU has every feature these enable (`front_fast`). `st` is a `State` as
    // `state_behind` makes it, that nothing else points to, and `la` a multiple of 32, at most 192
    // for one class of ranks and at most 256 for two. The symbols are fewer than 2^24 and the bound
    // at most `LONGEST`.
    let n = unsafe {
        if la <= 192 {
            block::<false>(&s, la, st, r)
        } else {
            block::<true>(&s, la, st, r)
        }
    }?;
    #[cfg(any(test, feature = "ideal-mtf"))]
    {
        r.per = [0; 256];
        for &x in &r.runs {
            r.per[usize::from(x >> 8)] += 1;
        }
    }
    // (below 2^24 rows: `LONGEST`)
    (r.trusted, r.len) = (true, n);
    r.injective = super::seq_is_injective(&b.seq_to_unseq, b.eob);
    Ok(n)
}

/// `front` for one class of ranks (an alphabet of at most 192 bytes) or two.
///
/// # Safety
/// `st` is a whole `State`, of zeros but for its lists, that nothing else reads or writes. `la` is a
/// multiple of 32, at most 256, and at most 192 without `TWO`. `b.syms` has fewer than 2^24 symbols
/// and `b.max_len` is at most `LONGEST`. (Then the records fit what is reserved below: every literal
/// is one of the symbols, and the pieces beyond a run's first hold 127 rows each of rows that are
/// counted against `max_len` before they are written, in `far` and here.)
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn block<const TWO: bool>(
    b: &Block,
    la: usize,
    st: *mut State,
    r: &mut Runs,
) -> Result<usize, Left> {
    let m = b.syms.len();
    // ---- the list, and the run before the first literal, which is of its first byte
    let mut sum0 = 0u32;
    for p in 0..la {
        (*st).x[la - 1 - p] = u32::from(b.seq[p]);
        sum0 += u32::from(b.seq[p]);
    }
    let digits = b
        .syms
        .iter()
        .take(DIGITS as usize + 1)
        .take_while(|&&s| s < 2)
        .count();
    if digits > DIGITS as usize {
        return Err(TooLong);
    }
    let open: u32 = b.syms[..digits]
        .iter()
        .enumerate()
        .map(|(k, &s)| (1 + u32::from(s)) << k)
        .sum();
    if open as usize > b.max_len {
        return Err(TooLong);
    }
    // A record a literal, and further ones only for a run over 127 rows, whose rows are held to
    // `max_len`. A window writes 64 whatever it has, and a store at most 16 past what it means: so
    // 160 records more than the shipped front asks for, which is all that this one may add to what
    // a worker holds.
    const { assert!(2 * W + 32 == super::SPARE) };
    room(&mut r.runs, room_for_records(m, b.max_len));
    let out0 = r.runs.as_mut_ptr();
    let mut out = out0;
    if open > 0 {
        (*st).x[la - 1] += open << 8;
        out = pieces(out, u16::from(b.seq[0]) << 8, open);
    }
    (*st).turn.la4 = 4 * la;
    let marks = addr_of_mut!((*st).m) as usize;
    (*st).turn.m4 = marks.wrapping_mul(4);
    (*st).turn.base = [(marks >> 8) as u8 + 1; 32];
    (*st).turn.read = la + W;
    let mut work = Work {
        st,
        la,
        stamp: 0,
        big: open as usize,
        max_len: b.max_len,
        top: _mm256_setzero_si256(),
        over: [0; 256],
    };

    // ---- the batches
    let mut src = Source {
        syms: b.syms,
        pos256: b.pos256,
        at: 0,
    };
    let mut cur = addr_of_mut!((*st).batch).cast::<Batch>();
    let mut next = cur.add(1);
    ((*cur).n, (*cur).longs) = (0, 0);
    work.fill(&mut src, cur)?;
    let mut lits = 0;
    if (*cur).n > 0 {
        rows_in::<TWO>(cur);
        trace::<TWO>(cur);
        rows_out::<TWO>(cur, la);
    }
    while (*cur).n > 0 {
        let n = (*cur).n.min(BATCH);
        lits += n;
        hand_over(cur, next);
        work.fill(&mut src, next)?;
        work.begin::<TWO>(cur, out);
        if (*next).n > 0 {
            // The next batch's trace goes into the loops over the 32 windows of this batch, which
            // is full since another follows
            rows_in::<TWO>(next);
            (*st).turn.pairs = pairs(next);
            work.windows::<TWO, INSIDE>(cur, 0, INSIDES * W);
            work.windows::<TWO, ACROSS>(cur, INSIDES * W, BATCH);
            rows_out::<TWO>(next, la);
        } else {
            work.windows::<TWO, ALONE>(cur, 0, n.next_multiple_of(W));
        }
        out = work.last(cur, n.next_multiple_of(W));
        // the rows so far, from the list's entries
        if work.rows(sum0) as usize > b.max_len {
            return Err(TooLong);
        }
        std::mem::swap(&mut cur, &mut next);
    }
    if !src.pos256.is_empty()
        || _mm256_movemask_epi8(_mm256_cmpeq_epi8(
            work.top,
            _mm256_min_epu8(work.top, _mm256_set1_epi8(la.min(255) as u8 as i8)),
        )) != -1
    {
        return Err(Undecided);
    }
    out = out.sub(lits.next_multiple_of(W) - lits);
    let n = work.rows(sum0) as usize + work.over.iter().map(|&n| n as usize).sum::<usize>();
    if n > b.max_len {
        return Err(TooLong);
    }
    r.counts = work.over;
    for &e in &(&(*st).x)[..la] {
        r.counts[(e & 255) as usize] += e >> 8;
    }
    // SAFETY: a record for each literal and piece, all written, within what was reserved
    r.runs.set_len(out.offset_from(out0) as usize);
    Ok(n)
}

/// The records of a run of `rows` of the byte in `byte`'s upper half: all but the last of 127 rows.
/// The place after them is returned.
///
/// # Safety
/// `rows` is at least 1, and `out` has room for the run's records and 15 more.
#[inline]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn pieces(out: *mut u16, byte: u16, rows: u32) -> *mut u16 {
    let more = ((rows - 1) / CAP) as usize;
    let v = _mm256_set1_epi16((byte | CAP as u16) as i16);
    let mut k = 0;
    while k < more {
        _mm256_storeu_si256(out.add(k).cast(), v);
        k += 16;
    }
    *out.add(more) = byte | (rows - CAP * more as u32) as u16;
    out.add(more + 1)
}

struct Source<'a> {
    syms: &'a [u8],
    pos256: &'a [u32],
    at: usize,
}

struct Work {
    st: *mut State,
    la: usize,
    stamp: u32,
    /// the rows of runs over 127
    big: usize,
    max_len: usize,
    /// the largest symbol in each lane
    top: __m256i,
    /// each byte's rows over the 127 that the list has of a run
    over: [u32; 256],
}

/// What a batch has past its 2,048 literals begins the next
///
/// # Safety
/// `from` and `to` are the two batches of the `State`, `from` filled. (It has at most `CHUNK`
/// literals and as many long runs past the 2,048, for which a batch has room, and whole vectors of
/// them.)
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn hand_over(from: *mut Batch, to: *mut Batch) {
    let n = (*from).n.saturating_sub(BATCH);
    let (s, w) = ((*from).s.as_ptr().add(BATCH), (*from).w.as_ptr().add(BATCH));
    let (s1, w1) = ((*to).s.as_mut_ptr(), (*to).w.as_mut_ptr());
    let mut k = 0;
    while k < n {
        _mm256_store_si256(s1.add(k).cast(), _mm256_load_si256(s.add(k).cast()));
        _mm256_store_si256(w1.add(k).cast(), _mm256_load_si256(w.add(k).cast()));
        k += 32;
    }
    (*to).n = n;
    (*to).longs = 0;
    for k in 0..(*from).longs {
        // (`far` has written the first `longs`)
        let Long { at, rows } = (*from).long[k].assume_init();
        if at as usize >= BATCH {
            let at = at - BATCH as u32;
            (*to).long[(*to).longs].write(Long { at, rows });
            (*to).longs += 1;
        }
    }
}

impl Work {
    /// The rows in the list's entries, whose bytes add up to `bytes`
    ///
    /// # Safety
    /// `st` is the `State` (its list has `la` entries, a multiple of 8).
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn rows(&self, bytes: u32) -> u32 {
        let x = (*self.st).x.as_ptr();
        let mut a = _mm256_setzero_si256();
        let mut k = 0;
        while k < self.la {
            a = _mm256_add_epi32(a, _mm256_load_si256(x.add(k).cast()));
            k += 8;
        }
        let v: [u32; 8] = std::mem::transmute(a);
        // (the sum is under 2^32: the rows are under 2^24, and the 256 bytes' own sum is what is
        // taken away)
        v.iter()
            .fold(0u32, |a, &b| a.wrapping_add(b))
            .wrapping_sub(bytes)
            >> 8
    }

    /// Literals until the batch has 2,048 or the symbols are over; then literals that change
    /// nothing, to its end.
    ///
    /// # Safety
    /// `b` is a batch of the `State`, with `n` and `longs` set. (`structure` is called with `OVER`
    /// bytes readable past the chunk: the symbols' own, or those of `ends`; and with fewer than
    /// 2,048 literals in the batch, so a place in it is below 4,096 + 64.)
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn fill(&mut self, src: &mut Source, b: *mut Batch) -> Result<(), Left> {
        let m = src.syms.len();
        while (*b).n < BATCH && src.at < m {
            let left = m - src.at;
            let n = left.min(CHUNK);
            let s = if left >= CHUNK + OVER {
                src.syms.as_ptr().add(src.at)
            } else {
                let e = &mut (*self.st).ends;
                e[..left].copy_from_slice(&src.syms[src.at..]);
                e[left..].fill(2);
                e.as_ptr()
            };
            let turns = n.div_ceil(64) * 2;
            self.structure(b, s, turns)?;
            (*b).n -= 32 * turns - n;
            // symbol 256 is a 255 whose place is in the side list
            while let Some((&p, rest)) = src.pos256.split_first() {
                let p = (p as usize).wrapping_sub(src.at);
                if p >= n {
                    if p >= m {
                        return Err(Undecided);
                    }
                    break;
                }
                // (one that is no 255, or not after the one before it, the shipped front does not
                // meet)
                if *s.add(p) != 255 || rest.first().is_some_and(|&q| q as usize <= src.at + p) {
                    return Err(Undecided);
                }
                let lit = &(*self.st).lit;
                let k = (lit[p / 32] & ((1 << (p % 32)) - 1)).count_ones();
                (*b).s[self.place(b, p / 32) + k as usize] = 0;
                src.pos256 = rest;
            }
            src.at += n;
        }
        if (*b).n < BATCH {
            let n = (*b).n;
            (&mut (*b).s)[n..BATCH].fill(1);
            (&mut (*b).w)[n..BATCH].fill(0);
        }
        Ok(())
    }

    /// The literals among `32 * turns` symbols from `s`, and their runs' rows, after the batch's
    /// others.
    ///
    /// # Safety
    /// `s` is readable for `32 * turns + OVER` bytes, `turns` is even and at most `CHUNK / 32`, and
    /// the batch has fewer than `BATCH` literals. (So a store of 8 ends inside the batch's arrays,
    /// which have room for a chunk more and 64. The first pass reads to `32 * turns + 129` and
    /// leaves 128 bytes and four masks more than there are symbols, for which `q` and `lit` have
    /// room.)
    #[inline]
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn structure(&mut self, b: *mut Batch, s: *const u8, turns: usize) -> Result<(), Left> {
        let st = self.st;
        // (from the whole `State` and the whole batch: the assembly goes from `lit` to `far` and
        // `places`, from `s` to `w`)
        let (q, lit) = (
            addr_of_mut!((*st).q).cast::<u8>(),
            addr_of_mut!((*st).lit).cast::<u32>(),
        );
        // Two symbols of 0 (one row), 1 (two) or 2 (a literal) in a byte, the first in bits 0-1,
        // the next in bits 2-3; and which are literals. `$lit` is an eighth of `$at`.
        macro_rules! first {
            ($at:literal, $lit:literal) => {
                concat!(
                    "vpminub {c}, {two}, ymmword ptr [{p} + ",
                    $at,
                    "]\n",
                    "vpminub {e}, {two}, ymmword ptr [{p} + ",
                    $at,
                    " + 1]\n",
                    "vpsllw {e}, {e}, 2\n",
                    "vpor {c}, {c}, {e}\n",
                    "vmovdqa ymmword ptr [{q} + ",
                    $at,
                    "], {c}\n",
                    // (a literal's own bits are 2)
                    "vpsllw {c}, {c}, 6\n",
                    "vpmovmskb {i:e}, {c}\n",
                    "mov dword ptr [{lit} + ",
                    $lit,
                    "], {i:e}\n",
                )
            };
        }
        // by such a byte: one more than the two symbols' rows; whether both are run symbols; 4 and
        // 16 times their rows
        macro_rules! lanes {
            ($($x:expr),*) => { _mm256_broadcastsi128_si256(_mm_setr_epi8($($x),*)) };
        }
        let one = lanes!(4, 5, 1, 0, 6, 7, 1, 0, 2, 3, 1, 0, 0, 0, 0, 0);
        let both = lanes!(-1, -1, 0, 0, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
        let four = lanes!(12, 16, 0, 0, 20, 24, 0, 0, 4, 8, 0, 0, 0, 0, 0, 0);
        let sixteen = lanes!(48, 64, 0, 0, 80, 96, 0, 0, 16, 32, 0, 0, 0, 0, 0, 0);
        // sixteen symbols: `$lit` their masks, `$x` and `$y` the symbols and the widths
        macro_rules! close_up {
            ($lit:expr, $x:literal, $y:literal) => {
                concat!(
                    "movzx {i:e}, byte ptr [{lit} + ", $lit, "]\n",
                    "movzx {j:e}, byte ptr [{lit} + ", $lit, " + 1]\n",
                    "vmovq {k:x}, qword ptr [{t} + 8*{i}]\n",
                    "vmovhps {k:x}, {k:x}, qword ptr [{t} + 8*{j} + 2048]\n",
                    "vpshufb {", $x, ":x}, {", $x, ":x}, {k:x}\n",
                    "vpshufb {", $y, ":x}, {", $y, ":x}, {k:x}\n",
                    "vmovq qword ptr [{to}], {", $x, ":x}\n",
                    "vmovq qword ptr [{to} + ", at!(apart), "], {", $y, ":x}\n",
                    "add {to}, qword ptr [{t} + 8*{i} + 4096]\n",
                    "vmovhps qword ptr [{to}], {", $x, ":x}\n",
                    "vmovhps qword ptr [{to} + ", at!(apart), "], {", $y, ":x}\n",
                    "add {to}, qword ptr [{t} + 8*{j} + 4096]\n",
                )
            };
        }
        // 32 symbols: `$at` their place, `$lit` that of their masks
        macro_rules! second {
            ($at:literal, $lit:literal) => {
                concat!(
                    "mov dword ptr [{lit} + ",
                    $lit,
                    " + ",
                    at!(places),
                    "], {to:e}\n",
                    "vmovdqu {a}, ymmword ptr [{q} + ",
                    $at,
                    " + 1]\n",
                    "vmovdqu {c}, ymmword ptr [{q} + ",
                    $at,
                    " + 3]\n",
                    "vpshufb {e}, {sixteen}, ymmword ptr [{q} + ",
                    $at,
                    " + 5]\n",
                    "vpshufb {f}, {both}, {c}\n",
                    "vpand {e}, {e}, {f}\n",
                    "vpshufb {c}, {four}, {c}\n",
                    "vpaddb {e}, {e}, {c}\n",
                    "vpshufb {f}, {both}, {a}\n",
                    "vpand {e}, {e}, {f}\n",
                    "vpshufb {a}, {one}, {a}\n",
                    "vpaddb {a}, {a}, {e}\n",
                    "vpcmpgtb {e}, {a}, {big}\n",
                    "vpmovmskb {i:e}, {e}\n",
                    "mov dword ptr [{lit} + ",
                    $lit,
                    " + ",
                    at!(far),
                    "], {i:e}\n",
                    "vmovdqu {c}, ymmword ptr [{p} + ",
                    $at,
                    "]\n",
                    "vpmaxub {top}, {top}, {c}\n",
                    "vmovdqu {f:x}, xmmword ptr [{p} + ",
                    $at,
                    " + 16]\n",
                    "vextracti128 {e:x}, {a}, 1\n",
                    close_up!($lit, "c", "a"),
                    close_up!(concat!($lit, " + 2"), "f", "e"),
                )
            };
        }
        let start = addr_of_mut!((*b).s).cast::<u8>().add((*b).n);
        let end: *mut u8;
        // The first pass goes 128 symbols ahead of the second: so what the second loads across two
        // stores has left the store queue, and the symbols are asked for at the pace of both.
        asm!(
            first!("0", "0"),
            first!("32", "4"),
            first!("64", "8"),
            first!("96", "12"),
            ".p2align 5",
            "2:",
            first!("128", "16"),
            first!("160", "20"),
            second!("0", "0"),
            second!("32", "4"),
            "add {p}, 64",
            "add {q}, 64",
            "add {lit}, 8",
            "cmp {q}, {end}",
            "jb 2b",
            p = inout(reg) s => _, q = inout(reg) q => _, lit = inout(reg) lit => _, end = in(reg) q.add(32 * turns),
            to = inout(reg) start => end, t = in(reg) &TABLES, i = out(reg) _, j = out(reg) _,
            two = in(ymm_reg) _mm256_set1_epi8(2), one = in(ymm_reg) one, both = in(ymm_reg) both, four = in(ymm_reg) four, sixteen = in(ymm_reg) sixteen,
            big = in(ymm_reg) _mm256_set1_epi8(63), top = inout(ymm_reg) self.top,
            a = out(ymm_reg) _, c = out(ymm_reg) _, e = out(ymm_reg) _, f = out(ymm_reg) _, k = out(ymm_reg) _, options(nostack),
        );
        (*b).n = end.offset_from((*b).s.as_ptr()) as usize;

        // ---- runs of six run symbols or more
        let zero = _mm256_setzero_si256();
        let far = addr_of_mut!((*st).far).cast::<u32>();
        let mut some = 0u64;
        for k in 0..CHUNK / 1024 {
            let f = |j: usize| {
                let at = 32 * k + 8 * j;
                let m = _mm256_and_si256(
                    _mm256_load_si256(far.add(at).cast()),
                    _mm256_load_si256(lit.add(at).cast()),
                );
                _mm256_store_si256(far.add(at).cast(), m);
                _mm256_cmpeq_epi32(m, zero)
            };
            let none = _mm256_packs_epi16(
                _mm256_packs_epi32(f(0), f(1)),
                _mm256_packs_epi32(f(2), f(3)),
            );
            let none = _mm256_permutevar8x32_epi32(none, _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7));
            some |= u64::from(!_mm256_movemask_epi8(none) as u32) << (32 * k);
        }
        some &= u64::MAX >> (64 - turns);
        if some != 0 {
            return self.far(b, s, some);
        }
        Ok(())
    }

    /// The number of the literal that a chunk's `v`th 32 symbols begin with (the batch's arrays are
    /// shorter than 2^32)
    ///
    /// # Safety
    /// `structure` has gone over the chunk for the batch `b`.
    #[inline]
    unsafe fn place(&self, b: *const Batch, v: usize) -> usize {
        (*self.st).places[v].wrapping_sub((*b).s.as_ptr() as usize as u32) as usize
    }

    /// The runs of six run symbols or more in the 32s of symbols that `some` names: those of seven
    /// are over 127 rows, and are noted
    ///
    /// # Safety
    /// As `structure`, which has gone over the chunk. Each bit of `some` is a 32 of it with a bit
    /// in `far`, and each of those a literal with a run. (So `longs` stays within the batch's
    /// literals.)
    #[inline(never)]
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn far(&mut self, b: *mut Batch, s: *const u8, mut some: u64) -> Result<(), Left> {
        let st = self.st;
        let one = _mm256_set1_epi8(1);
        let mut longs = (*b).longs;
        let mut v = some.trailing_zeros() as usize;
        let mut far = (*st).far[v];
        // (one loop, not one in another: how many a 32 has is not foreseen)
        while some != 0 {
            let j = far.trailing_zeros();
            // (at most 31 + 1 + 32 bytes from the 32's first)
            let x = _mm256_loadu_si256(s.add(32 * v + j as usize + 1).cast());
            let k = (!_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_min_epu8(x, one), x)) as u32)
                .trailing_zeros();
            if k > DIGITS {
                return Err(TooLong);
            }
            let ones = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x, one)) as u32;
            let rows = (1 << k) + (ones & ((1 << k) - 1));
            let i = self.place(b, v) as u32 + ((*st).lit[v] & ((1 << j) - 1)).count_ones();
            // (written always, kept if it is one: which of the two is not foreseen)
            let long = addr_of_mut!((*b).long).cast::<Long>();
            long.add(longs).write(Long { at: i, rows });
            (*b).w[i as usize] = rows.min(CAP) as u8;
            longs += usize::from(k > 6);
            self.big += rows as usize;
            // the next in this 32, or the first of the next that has one
            let rest = far & (far - 1);
            some = if rest == 0 { some & (some - 1) } else { some };
            v = some.trailing_zeros() as usize % 64;
            let first = (*st).far[v];
            far = if rest == 0 { first } else { rest };
        }
        (*b).longs = longs;
        if self.big > self.max_len {
            return Err(TooLong);
        }
        Ok(())
    }

    /// What the turns of a batch's windows want ready
    ///
    /// # Safety
    /// `b` is a batch of the `State`, filled and traced.
    #[inline]
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn begin<const TWO: bool>(&mut self, b: *mut Batch, out: *mut u16) {
        let st = self.st;
        ready::<TWO>(st, b);

        // no literal is this far
        let none = Long {
            at: u32::MAX,
            rows: 0,
        };
        (*b).long[(*b).longs].write(none);
        (*st).turn.long = addr_of_mut!((*b).long).cast::<Long>();
        (*st).turn.out = out;
        if self.stamp + LANES as u32 > 255 {
            (*st).m = [0; 256 + W + 32];
            self.stamp = 0;
        }
    }

    /// The windows that hold the batch's literals from `i` to `end`, their places known: records,
    /// and the list after them. `WOVEN`: what of the next batch's trace is in their loops.
    ///
    /// # Safety
    /// As `turns`, for the windows from `i` to `end`; `begin` has been called for the batch.
    #[inline]
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn windows<const TWO: bool, const WOVEN: u8>(
        &mut self,
        b: *mut Batch,
        mut i: usize,
        end: usize,
    ) {
        let turn = addr_of_mut!((*self.st).turn);
        (*turn).end = end;
        while i < end {
            let i0 = i;
            i = turns::<TWO, WOVEN>(self.st, b, self.stamp + 1, i);
            self.stamp += ((i - i0) / W) as u32;
            // (it stops for a window whose records it has made as if no run were over 127 rows)
            if i >= 2 * W && ((*(*turn).long).at as usize) < i - W {
                (*turn).out = self.in_pieces((*turn).out.sub(W), i - 2 * W);
            }
        }
    }

    /// The last window's records
    ///
    /// # Safety
    /// `windows` has gone to `end`, the batch's end, a multiple of 64 and not 0. (`turn.out` has
    /// room for that window's 64 records and its pieces.)
    #[inline]
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn last(&mut self, b: *mut Batch, end: usize) -> *mut u16 {
        let turn = addr_of_mut!((*self.st).turn);
        let (a, w) = (
            addr_of_mut!((*self.st).fresh).cast::<u8>(),
            addr_of_mut!((*b).w).cast::<u8>().add(end - W),
        );
        for h in 0..2 {
            let a = _mm256_load_si256(a.add(32 * h).cast());
            let w =
                _mm256_permute4x64_epi64::<0b11_01_10_00>(_mm256_load_si256(w.add(32 * h).cast()));
            _mm256_storeu_si256((*turn).out.add(32 * h).cast(), _mm256_unpacklo_epi8(w, a));
            _mm256_storeu_si256(
                (*turn).out.add(32 * h + 16).cast(),
                _mm256_unpackhi_epi8(w, a),
            );
        }
        if ((*(*turn).long).at as usize) < end {
            return self.in_pieces((*turn).out, end - W);
        }
        (*turn).out.add(W)
    }

    /// The records of the window from literal `from`, at `out`, with runs over 127 rows: each is
    /// given its pieces, and the records after it move on. The rows over 127 go to the byte's count
    /// here: only their sum is wanted, so they need not go through the list.
    ///
    /// # Safety
    /// The window's 64 records are written at `out`, and behind them is room for its pieces, 64
    /// more and what a store writes past them. `turn.long` is at the window's first long run or
    /// past it, in a list that ends with a literal past all.
    #[inline(never)]
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn in_pieces(&mut self, mut out: *mut u16, from: usize) -> *mut u16 {
        let mut r = [0u16; 2 * W];
        std::ptr::copy_nonoverlapping(out, r.as_mut_ptr(), W);
        let mut long = (*self.st).turn.long;
        while ((*long).at as usize) < from + W {
            let Long { at, rows } = *long;
            let i = at as usize - from;
            self.over[usize::from(r[i] >> 8)] += rows - CAP;
            // (`out` stands where the window's first record would, had it no long run before this
            // one)
            let next = pieces(out.add(i), r[i] & 0xFF00, rows);
            for h in 0..4 {
                _mm256_storeu_si256(
                    next.add(16 * h).cast(),
                    _mm256_loadu_si256(r.as_ptr().add(i + 1 + 16 * h).cast()),
                );
            }
            out = next.sub(i + 1);
            long = long.add(1);
        }
        (*self.st).turn.long = long;
        out.add(W)
    }
}

/// The rows of the trace by eights, first each after its own moves (two a window), then each after
/// the moves of every eight before it, the nearest first: where the rows and the moves begin
fn pairs(b: *mut Batch) -> [[*mut u8; 2]; LANES] {
    // SAFETY: both are inside the batch's arrays
    let eights = |i: usize, u: usize| unsafe {
        [
            addr_of_mut!((*b).v).cast::<u8>().add(8 * LANES * i),
            addr_of_mut!((*b).t).cast::<u8>().add(8 * LANES * u),
        ]
    };
    let mut p = [[std::ptr::null_mut(); 2]; LANES];
    for (n, p) in p[..INSIDES].iter_mut().enumerate() {
        *p = eights(2 * n, 2 * n);
    }
    let mut n = INSIDES;
    for i in 1..W / 8 {
        for u in (0..i).rev() {
            p[n] = eights(i, u);
            n += 1;
        }
    }
    p
}

#[repr(C, align(32))]
struct Lanes([u32; 8]);
static BYTE: Lanes = Lanes([255; 8]);
static SIXTY_FOUR: Lanes = Lanes([0x4040_4040; 8]);
/// the first rank of the second class, as `rows_in` leaves it; less one
static FIRST: Lanes = Lanes([0xC0C0_C0C0; 8]);
static LESS: Lanes = Lanes([u32::MAX; 8]);
/// after the packs, 32-bit pieces: literals 0-3 8-11 16-19 24-27, then 4-7 12-15 20-23 28-31;
/// wanted 0-7 16-23, 8-15 24-31
static ORDER: Lanes = Lanes([0, 4, 2, 6, 1, 5, 3, 7]);
/// where a place's three bits begin
static BITS: Lanes = Lanes([0, 3, 6, 9, 12, 15, 18, 21]);

/// By shuffles in lanes from 32 widths, `<< 8`: literals 0-3 and 16-19, then 4-7 and 20-23, 8-11
/// and 24-27, 12-15 and 28-31
#[repr(C, align(32))]
struct Spread([[u8; 32]; 4]);
static SPREAD: Spread = Spread(spread());
const fn spread() -> [[u8; 32]; 4] {
    let mut s = [[0x80; 32]; 4];
    let mut k = 0;
    while k < 32 {
        s[k % 16 / 4][k / 16 * 16 + 4 * (k % 4) + 1] = k as u8 % 16;
        k += 1;
    }
    s
}

// ---- transpositions

/// Byte `c` of row `k` of sixteen to byte `k` of row `c`, in each half. Four rounds, each trading a
/// bit of the row's number for one of the byte's: two of unpacks by fours of rows, then one that
/// trades four bytes and one that trades eight, which are mostly shifts and blends since one port
/// has all the shuffles. Row `c` is then in `$r[row_of(c)]`.
macro_rules! turned {
    ($r:ident) => {
        for q in 0..4 {
            let q = 4 * q;
            let (a, b) = (
                _mm256_unpacklo_epi8($r[q], $r[q + 1]),
                _mm256_unpackhi_epi8($r[q], $r[q + 1]),
            );
            let (c, d) = (
                _mm256_unpacklo_epi8($r[q + 2], $r[q + 3]),
                _mm256_unpackhi_epi8($r[q + 2], $r[q + 3]),
            );
            ($r[q], $r[q + 2]) = (_mm256_unpacklo_epi16(a, c), _mm256_unpackhi_epi16(a, c));
            ($r[q + 1], $r[q + 3]) = (_mm256_unpacklo_epi16(b, d), _mm256_unpackhi_epi16(b, d));
        }
        for q in 0..4 {
            for h in [0, 8] {
                let (a, b) = ($r[q + h], $r[q + h + 4]);
                $r[q + h] = _mm256_blend_epi32::<0b1010_1010>(a, _mm256_slli_epi64::<32>(b));
                $r[q + h + 4] = _mm256_blend_epi32::<0b1010_1010>(_mm256_srli_epi64::<32>(a), b);
            }
            for h in [0, 4] {
                let (a, b) = ($r[q + h], $r[q + h + 8]);
                let t = _mm256_castps_si256(_mm256_shuffle_ps::<0b01_00_11_10>(
                    _mm256_castsi256_ps(a),
                    _mm256_castsi256_ps(b),
                ));
                $r[q + h] = _mm256_blend_epi32::<0b1100_1100>(a, t);
                $r[q + h + 8] = _mm256_blend_epi32::<0b1100_1100>(t, b);
            }
        }
    };
}
/// (the row's number with its bits in another order)
const fn row_of(c: usize) -> usize {
    (c >> 1 & 1) << 3 | (c & 1) << 2 | (c >> 2 & 1) << 1 | c >> 3
}

/// Literal `i` of the 32 windows side by side, less a bias
///
/// # Safety
/// `b` is a batch of the `State` (its arrays hold 2,048 bytes and more, on 32).
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn rows_in<const TWO: bool>(b: *mut Batch) {
    // rank - 64, or rank ^ 0x80 (rank - 128)
    let bias = _mm256_set1_epi8(if TWO { 127 } else { -65 });
    let s = (*b).s.as_ptr();
    let t = (*b).t.as_mut_ptr();
    for c in 0..W / 16 {
        let mut r: [__m256i; 16] = std::array::from_fn(|k| {
            let p = s.add(W * k + 16 * c);
            _mm256_inserti128_si256::<1>(
                _mm256_castsi128_si256(_mm_load_si128(p.cast())),
                _mm_load_si128(p.add(16 * W).cast()),
            )
        });
        turned!(r);
        for k in 0..16 {
            _mm256_store_si256(
                t.add(32 * (16 * c + k)).cast(),
                _mm256_add_epi8(bias, r[row_of(k)]),
            );
        }
    }
}

/// The places, window by window
///
/// # Safety
/// As `rows_in`; the batch is traced.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn rows_out<const TWO: bool>(b: *mut Batch, la: usize) {
    // place = la - 66 - v, or la - 130 - v and 64 more for ranks under 64 (`off`); its low byte
    let from = _mm256_set1_epi8((la as i32 - if TWO { 130 } else { 66 }) as u8 as i8);
    let (v, o) = ((*b).v.as_ptr(), (*b).off.as_ptr());
    let z = (*b).t.as_mut_ptr();
    for c in 0..W / 16 {
        let mut r: [__m256i; 16] = std::array::from_fn(|k| {
            let x = _mm256_sub_epi8(from, _mm256_load_si256(v.add(32 * (16 * c + k)).cast()));
            if TWO {
                _mm256_add_epi8(x, _mm256_load_si256(o.add(32 * (16 * c + k)).cast()))
            } else {
                x
            }
        });
        turned!(r);
        for k in 0..16 {
            let p = z.add(W * k + 16 * c);
            _mm_store_si128(p.cast(), _mm256_castsi256_si128(r[row_of(k)]));
            _mm_store_si128(
                p.add(16 * W).cast(),
                _mm256_extracti128_si256::<1>(r[row_of(k)]),
            );
        }
    }
}

/// What a batch's first window wants ready: its widths and, with two classes, its places. (Every
/// other window's are made in the turn before its own.)
///
/// # Safety
/// `b` is a batch of the `State` `st`, filled and traced, and `turn.base` is set.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn ready<const TWO: bool>(st: *mut State, b: *mut Batch) {
    let (w, s, z) = ((*b).w.as_ptr(), (*b).s.as_ptr(), (*b).t.as_ptr());
    let (ws, code) = ((*st).ws.as_mut_ptr(), (*st).places16.as_mut_ptr());
    for h in 0..2 {
        let x = _mm256_load_si256(w.add(32 * h).cast());
        for g in 0..4 {
            _mm256_store_si256(
                ws.add(8 * g + 32 * h).cast(),
                _mm256_shuffle_epi8(x, _mm256_load_si256(SPREAD.0[g].as_ptr().cast())),
            );
        }
        if TWO {
            // A place of 256 or more is a literal's of the same window, so its rank is under 64 and
            // its low byte too; and a rank under 64 has no other place whose low byte is under 64.
            let z = _mm256_load_si256(z.add(32 * h).cast());
            let r = _mm256_add_epi8(
                _mm256_load_si256(s.add(32 * h).cast()),
                _mm256_set1_epi8(-1),
            );
            let hi = _mm256_cmpeq_epi8(
                _mm256_setzero_si256(),
                _mm256_subs_epu8(_mm256_set1_epi8(64), _mm256_or_si256(r, z)),
            );
            let hi = _mm256_add_epi8(hi, _mm256_loadu_si256((*st).turn.base.as_ptr().cast()));
            _mm256_store_si256(code.add(32 * h).cast(), _mm256_unpacklo_epi8(z, hi));
            _mm256_store_si256(code.add(32 * h + 16).cast(), _mm256_unpackhi_epi8(z, hi));
        }
    }
}

/// The list position of each literal's byte before its window: back through the moves of the
/// literals before it. (All of it at once, for a block's first batch; the others' is in the loops
/// of the batch before.)
///
/// # Safety
/// As `rows_in`, which has been called for the batch.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn trace<const TWO: bool>(b: *mut Batch) {
    let t = (*b).t.as_ptr().cast::<__m256i>();
    let v = (*b).v.as_mut_ptr().cast::<__m256i>();
    let o = (*b).off.as_mut_ptr().cast::<__m256i>();
    let less = _mm256_set1_epi8(-1);
    for i in 0..W / 8 {
        let mut off = [_mm256_setzero_si256(); 8];
        let mut r: [__m256i; 8] = std::array::from_fn(|k| {
            let x = _mm256_load_si256(t.add(8 * i + k));
            if TWO {
                off[k] = _mm256_and_si256(
                    _mm256_set1_epi8(64),
                    _mm256_cmpgt_epi8(_mm256_set1_epi8(-64), x),
                );
                _mm256_add_epi8(_mm256_add_epi8(x, less), off[k])
            } else {
                _mm256_add_epi8(x, less)
            }
        });
        macro_rules! step {
            ($u:expr, $from:expr) => {{
                let m = _mm256_load_si256(t.add($u));
                for k in $from..8 {
                    let m = if TWO { _mm256_adds_epi8(m, off[k]) } else { m };
                    r[k] = _mm256_add_epi8(r[k], _mm256_cmpgt_epi8(m, r[k]));
                }
            }};
        }
        step!(8 * i + 6, 7);
        step!(8 * i + 5, 6);
        step!(8 * i + 4, 5);
        step!(8 * i + 3, 4);
        step!(8 * i + 2, 3);
        step!(8 * i + 1, 2);
        step!(8 * i, 1);
        for u in (0..8 * i).rev() {
            step!(u, 0);
        }
        for k in 0..8 {
            _mm256_store_si256(v.add(8 * i + k), r[k]);
            if TWO {
                _mm256_store_si256(o.add(8 * i + k), off[k]);
            }
        }
    }
}

// ---- the loop over a window's literals

/// A literal: its place at `$c`, its width at `$w`, its new entry at `$i`; `$more` is what is woven
/// in after it
macro_rules! literal {
    ($place:literal, $c:expr, $w:expr, $i:expr, $more:expr) => {
        concat!(
            "mov ",
            $place,
            " ptr [{code} + ",
            $c,
            "]\n",
            "mov {e:e}, dword ptr [{y} + 4*{a}]\n",
            "add {e:e}, dword ptr [{ws} + ",
            $w,
            "]\n",
            "mov byte ptr [{a}], {stamp:l}\n",
            "mov dword ptr [{new} + ",
            $i,
            "], {e:e}\n",
            $more,
        )
    };
}
/// Eight literals: the number of their places' eight, of their widths' two fours, and their own;
/// and what is woven in
macro_rules! eight {
    (1, $c:literal, $w0:literal, $w1:literal, $i:literal, $($m:expr),*) => { eight!(@ "{a:l}, byte", concat!("8*", $c), "1", $w0, $w1, $i, $($m),*) };
    (2, $c:literal, $w0:literal, $w1:literal, $i:literal, $($m:expr),*) => { eight!(@ "{a:x}, word", concat!("16*", $c), "2", $w0, $w1, $i, $($m),*) };
    (@ $size:literal, $c:expr, $by:literal, $w0:literal, $w1:literal, $i:literal, $m0:expr, $m1:expr, $m2:expr, $m3:expr, $m4:expr, $m5:expr, $m6:expr, $m7:expr) => {
        concat!(
            literal!($size, concat!($c, "+0*", $by, "-64"), concat!("16*", $w0, "+0-128"), concat!("32*", $i, "+0-128"), $m0),
            literal!($size, concat!($c, "+1*", $by, "-64"), concat!("16*", $w0, "+4-128"), concat!("32*", $i, "+4-128"), $m1),
            literal!($size, concat!($c, "+2*", $by, "-64"), concat!("16*", $w0, "+8-128"), concat!("32*", $i, "+8-128"), $m2),
            literal!($size, concat!($c, "+3*", $by, "-64"), concat!("16*", $w0, "+12-128"), concat!("32*", $i, "+12-128"), $m3),
            literal!($size, concat!($c, "+4*", $by, "-64"), concat!("16*", $w1, "+0-128"), concat!("32*", $i, "+16-128"), $m4),
            literal!($size, concat!($c, "+5*", $by, "-64"), concat!("16*", $w1, "+4-128"), concat!("32*", $i, "+20-128"), $m5),
            literal!($size, concat!($c, "+6*", $by, "-64"), concat!("16*", $w1, "+8-128"), concat!("32*", $i, "+24-128"), $m6),
            literal!($size, concat!($c, "+7*", $by, "-64"), concat!("16*", $w1, "+12-128"), concat!("32*", $i, "+28-128"), $m7),
        )
    };
}
/// One move of the next batch's trace over one row of eight, `ymm15` its rank
macro_rules! row1 {
    ($k:literal) => {
        concat!(
            "vpcmpgtb ymm14, ymm15, ymm",
            $k,
            "\nvpaddb ymm",
            $k,
            ", ymm",
            $k,
            ", ymm14\n"
        )
    };
}
macro_rules! row2 {
    ($k:literal, $off:expr) => {
        concat!(
            "vpaddsb ymm14, ymm15, ",
            $off,
            "\nvpcmpgtb ymm14, ymm14, ymm",
            $k,
            "\nvpaddb ymm",
            $k,
            ", ymm",
            $k,
            ", ymm14\n"
        )
    };
}
/// Eight literals with one move over eight rows: `$u` is the move, from the last of its eight to
/// the first
macro_rules! woven {
    (1, $c:literal, $w0:literal, $w1:literal, $i:literal, $u:literal) => {
        concat!(
            "vmovdqa ymm15, ymmword ptr [{moves} + 32*",
            $u,
            "]\n",
            eight!(
                1,
                $c,
                $w0,
                $w1,
                $i,
                row1!("0"),
                row1!("1"),
                row1!("2"),
                row1!("3"),
                row1!("4"),
                row1!("5"),
                row1!("6"),
                row1!("7")
            ),
        )
    };
    (2, $c:literal, $w0:literal, $w1:literal, $i:literal, $u:literal) => {
        concat!(
            "vmovdqa ymm15, ymmword ptr [{moves} + 32*",
            $u,
            "]\n",
            eight!(
                2,
                $c,
                $w0,
                $w1,
                $i,
                row2!("0", "ymm8"),
                row2!("1", "ymm9"),
                row2!("2", "ymm10"),
                row2!("3", "ymm11"),
                row2!("4", "ymm12"),
                row2!("5", "ymm13"),
                row2!("6", concat!("ymmword ptr [{rows} + 32*6 + ", at!(off), "]")),
                row2!("7", concat!("ymmword ptr [{rows} + 32*7 + ", at!(off), "]"))
            ),
        )
    };
}
/// The eight rows, `$r` bytes on, from and to memory; what brings the first six moves to their
/// scale
macro_rules! rows_load {
    ($r:literal, $($k:literal),*) => { concat!($("vmovdqa ymm", $k, ", ymmword ptr [{rows} + 32*", $k, " + ", $r, "]\n"),*) };
}
macro_rules! rows_store {
    ($r:literal, $($k:literal),*) => { concat!($("vmovdqa ymmword ptr [{rows} + 32*", $k, " + ", $r, "], ymm", $k, "\n"),*) };
}
macro_rules! offs_load {
    (1, $r:literal) => {
        ""
    };
    (2, $r:literal) => {
        concat!(
            "vmovdqa ymm8, ymmword ptr [{rows} + 32*0 + ",
            at!(off),
            " + ",
            $r,
            "]\n",
            "vmovdqa ymm9, ymmword ptr [{rows} + 32*1 + ",
            at!(off),
            " + ",
            $r,
            "]\n",
            "vmovdqa ymm10, ymmword ptr [{rows} + 32*2 + ",
            at!(off),
            " + ",
            $r,
            "]\n",
            "vmovdqa ymm11, ymmword ptr [{rows} + 32*3 + ",
            at!(off),
            " + ",
            $r,
            "]\n",
            "vmovdqa ymm12, ymmword ptr [{rows} + 32*4 + ",
            at!(off),
            " + ",
            $r,
            "]\n",
            "vmovdqa ymm13, ymmword ptr [{rows} + 32*5 + ",
            at!(off),
            " + ",
            $r,
            "]\n",
        )
    };
}
/// Row `$k` of the eight `$r` bytes on, for one or two classes of ranks
macro_rules! row {
    (1, $r:literal, $k:literal) => {
        row1!($k)
    };
    (2, $r:literal, "1") => {
        row2!("1", "ymm9")
    };
    (2, $r:literal, "2") => {
        row2!("2", "ymm10")
    };
    (2, $r:literal, "3") => {
        row2!("3", "ymm11")
    };
    (2, $r:literal, "4") => {
        row2!("4", "ymm12")
    };
    (2, $r:literal, "5") => {
        row2!("5", "ymm13")
    };
    (2, $r:literal, $k:literal) => {
        row2!(
            $k,
            concat!(
                "ymmword ptr [{rows} + 32*",
                $k,
                " + ",
                at!(off),
                " + ",
                $r,
                "]"
            )
        )
    };
}
/// The same after the eight's move `$u` is loaded
macro_rules! first_row {
    ($n:tt, $r:literal, $u:literal, $k:tt) => {
        concat!(
            "vmovdqa ymm15, ymmword ptr [{moves} + 32*",
            $u,
            " + ",
            $r,
            "]\n",
            row!($n, $r, $k)
        )
    };
}
/// An eight's rows from its ranks: the positions before any move, and what brings the moves to the
/// scale of each
macro_rules! begin_rows {
    (1, $r:literal, $($k:literal),*) => { concat!("vpcmpeqb ymm15, ymm15, ymm15\n", $("vpaddb ymm", $k, ", ymm15, ymmword ptr [{moves} + 32*", $k, " + ", $r, "]\n"),*) };
    (2, $r:literal, $($k:tt),*) => { concat!("vmovdqa ymm15, ymmword ptr [rip + {first}]\n", $(begin_row!($r, $k)),*) };
}
macro_rules! begin_row {
    ($r:literal, "0") => {
        begin_row!($r, "0", "ymm8")
    };
    ($r:literal, "1") => {
        begin_row!($r, "1", "ymm9")
    };
    ($r:literal, "2") => {
        begin_row!($r, "2", "ymm10")
    };
    ($r:literal, "3") => {
        begin_row!($r, "3", "ymm11")
    };
    ($r:literal, "4") => {
        begin_row!($r, "4", "ymm12")
    };
    ($r:literal, "5") => {
        begin_row!($r, "5", "ymm13")
    };
    ($r:literal, $k:literal) => {
        begin_row!($r, $k, "ymm14")
    };
    ($r:literal, $k:literal, $off:literal) => {
        concat!(
            "vmovdqa ymm",
            $k,
            ", ymmword ptr [{moves} + 32*",
            $k,
            " + ",
            $r,
            "]\n",
            "vpcmpgtb ",
            $off,
            ", ymm15, ymm",
            $k,
            "\n",
            "vpand ",
            $off,
            ", ",
            $off,
            ", ymmword ptr [rip + {sixty_four}]\n",
            "vmovdqa ymmword ptr [{rows} + 32*",
            $k,
            " + ",
            at!(off),
            " + ",
            $r,
            "], ",
            $off,
            "\n",
            "vpaddb ymm",
            $k,
            ", ymm",
            $k,
            ", ",
            $off,
            "\n",
            "vpaddb ymm",
            $k,
            ", ymm",
            $k,
            ", ymmword ptr [rip + {less}]\n",
        )
    };
}
/// 32 literals, given by fours of numbers as for `eight!`, with the 28 steps inside one eight of
/// rows: every move of its literals over the rows after it, the latest first
macro_rules! inside {
    ($n:tt, $r:literal, ($($a:literal),*), ($($b:literal),*), ($($c:literal),*), ($($d:literal),*)) => {
        concat!(
            eight!($n, $($a),*, begin_rows!($n, $r, "7", "6", "5"), begin_rows!($n, $r, "4", "3", "2"), begin_rows!($n, $r, "1", "0"),
                first_row!($n, $r, "6", "7"), first_row!($n, $r, "5", "6"), row!($n, $r, "7"), first_row!($n, $r, "4", "5"), row!($n, $r, "6")),
            eight!($n, $($b),*, row!($n, $r, "7"), first_row!($n, $r, "3", "4"), row!($n, $r, "5"), row!($n, $r, "6"), row!($n, $r, "7"),
                first_row!($n, $r, "2", "3"), row!($n, $r, "4"), row!($n, $r, "5")),
            eight!($n, $($c),*, row!($n, $r, "6"), row!($n, $r, "7"), first_row!($n, $r, "1", "2"), row!($n, $r, "3"), row!($n, $r, "4"), row!($n, $r, "5"),
                row!($n, $r, "6"), row!($n, $r, "7")),
            eight!($n, $($d),*, first_row!($n, $r, "0", "1"), row!($n, $r, "2"), row!($n, $r, "3"), row!($n, $r, "4"), row!($n, $r, "5"), row!($n, $r, "6"),
                row!($n, $r, "7"), rows_store!($r, "0", "1", "2", "3", "4", "5", "6", "7")),
        )
    };
}

/// What `eight!` weaves in when there is nothing
macro_rules! plain {
    ($n:tt, $c:literal, $w0:literal, $w1:literal, $i:literal) => {
        eight!($n, $c, $w0, $w1, $i, "", "", "", "", "", "", "", "")
    };
}
/// A window's widths, four from each lane of each half
macro_rules! spread {
    ($g:literal) => {
        concat!(
            "vmovdqa ymm2, ymmword ptr [rip + {spread} + 32*",
            $g,
            "]\n",
            "vpshufb ymm3, ymm0, ymm2\n",
            "vmovdqa ymmword ptr [{ws} + 32*",
            $g,
            " - 128], ymm3\n",
            "vpshufb ymm3, ymm1, ymm2\n",
            "vmovdqa ymmword ptr [{ws} + 32*",
            $g,
            "], ymm3\n",
        )
    };
}
/// The bytes of half a window's new entries, their first eight `$first`
macro_rules! fresh {
    ($e:literal, $first:literal, $to:literal) => {
        concat!(
            "vpand ymm0, ymm3, ",
            $first,
            "\n",
            "vpand ymm1, ymm3, ymmword ptr [{code} + ",
            $e,
            " + 32]\n",
            "vpackusdw ymm0, ymm0, ymm1\n",
            "vpand ymm1, ymm3, ymmword ptr [{code} + ",
            $e,
            " + 64]\n",
            "vpand ymm2, ymm3, ymmword ptr [{code} + ",
            $e,
            " + 96]\n",
            "vpackusdw ymm1, ymm1, ymm2\n",
            "vpackuswb ymm0, ymm0, ymm1\n",
            "vpermd ymm0, ymm4, ymm0\n",
            "vmovdqa ymmword ptr [{m} + ",
            at!(fresh),
            " + ",
            $to,
            "], ymm0\n",
        )
    };
}
/// Half of the records of the window before
macro_rules! half {
    ($h:literal, $out:literal) => {
        concat!(
            "vmovdqa ymm0, ymmword ptr [{m} + ",
            at!(fresh),
            " + ",
            $h,
            "]\n",
            "vpermq ymm2, ymmword ptr [{b} + {i} + ",
            at!(w),
            " - 64 + ",
            $h,
            "], 0xD8\n",
            "vpunpcklbw ymm1, ymm2, ymm0\n",
            "vmovdqu ymmword ptr [{ws} + ",
            $out,
            "], ymm1\n",
            "vpunpckhbw ymm0, ymm2, ymm0\n",
            "vmovdqu ymmword ptr [{ws} + ",
            $out,
            " + 32], ymm0\n",
        )
    };
}
/// The entry from which the list has to be closed up, from the window's places: a whole number of
/// 64s from the start, none of them with a dead entry. (Whole 64s, since the end of the pack's loop
/// is not foreseen as it is: 32s would skip more and miss more, 128s the reverse; both were
/// dearer.)
macro_rules! first_dead {
    (1) => {
        concat!(
            "vmovdqa ymm0, ymmword ptr [{b} + {i} + ",
            at!(t),
            "]\n",
            "vpminub ymm0, ymm0, ymmword ptr [{b} + {i} + ",
            at!(t),
            " + 32]\n",
            "vextracti128 xmm1, ymm0, 1\n",
            "vpminub xmm0, xmm0, xmm1\n",
            "vpsrlw xmm1, xmm0, 8\n",
            "vpminub xmm0, xmm0, xmm1\n",
            "vphminposuw xmm0, xmm0\n",
            "vmovd {moves:e}, xmm0\n",
            "and {moves:e}, 0xC0\n",
        )
    };
    (2) => {
        concat!(
            "vmovdqa ymm0, ymmword ptr [{m} + ",
            at!(places16),
            "]\n",
            "vpminuw ymm0, ymm0, ymmword ptr [{m} + ",
            at!(places16),
            " + 32]\n",
            "vpminuw ymm0, ymm0, ymmword ptr [{m} + ",
            at!(places16),
            " + 64]\n",
            "vpminuw ymm0, ymm0, ymmword ptr [{m} + ",
            at!(places16),
            " + 96]\n",
            "vextracti128 xmm1, ymm0, 1\n",
            "vpminuw xmm0, xmm0, xmm1\n",
            "vphminposuw xmm0, xmm0\n",
            "vmovd {moves:e}, xmm0\n",
            "sub {moves:e}, {m:e}\n",
            "and {moves:e}, 0x1C0\n",
        )
    };
}
/// Eight entries at `$at`, `$a` the dead ones among them: the others go to the end of the list, and
/// as many as they are count
macro_rules! close_up_eight {
    ($a:literal, $at:expr) => {
        concat!(
            "vpbroadcastd ymm1, dword ptr [{moves} + 4*",
            $a,
            " + ",
            at!(live),
            "]\n",
            "vpsrlvd ymm1, ymm1, ymm2\n",
            "vpermd ymm1, ymm1, ymmword ptr [{code} + ",
            $at,
            "]\n",
            "vmovdqu ymmword ptr [{ws}], ymm1\n",
            "add {ws}, qword ptr [{moves} + 8*",
            $a,
            " + ",
            at!(bytes),
            "]\n",
        )
    };
}
macro_rules! close_up_32 {
    ($m:literal, $at:literal) => {
        concat!(
            "vpcmpeqb ymm1, ymm0, ymmword ptr [{new} + ",
            $m,
            "]\n",
            "vpmovmskb {a:e}, ymm1\n",
            "movzx {e:e}, {a:l}\n",
            close_up_eight!("{e}", concat!($at, " + 0")),
            "movzx {e:e}, {a:h}\n",
            "shr {a:e}, 16\n",
            close_up_eight!("{e}", concat!($at, " + 32")),
            "movzx {e:e}, {a:l}\n",
            "movzx {a:e}, {a:h}\n",
            close_up_eight!("{e}", concat!($at, " + 64")),
            close_up_eight!("{a}", concat!($at, " + 96")),
        )
    };
}
/// Where a window's places are, and 64 bytes more
macro_rules! code_at {
    (1) => {
        concat!("lea {code}, [{b} + {i} + ", at!(t), " + 64]")
    };
    (2) => {
        concat!("lea {code}, [{m} + ", at!(places16), " + 64]")
    };
}
/// Two classes: the next window's places in 16 bits (`ready` says why the ninth is right)
macro_rules! widen {
    (1) => {
        "/* {sixty_four} */"
    };
    (2) => {
        concat!(
            "lea {code}, [{b} + {i} + 64]\n",
            "vpcmpeqb ymm4, ymm4, ymm4\n",
            "vpxor xmm5, xmm5, xmm5\n",
            "vmovdqa ymm6, ymmword ptr [rip + {sixty_four}]\n",
            widen!("0", "0"),
            widen!("32", "64"),
        )
    };
    ($at:literal, $to:literal) => {
        concat!(
            "vmovdqa ymm0, ymmword ptr [{code} + ",
            at!(t),
            " + ",
            $at,
            "]\n",
            "vpaddb ymm1, ymm4, ymmword ptr [{code} + ",
            $at,
            "]\n",
            "vpor ymm1, ymm1, ymm0\n",
            "vpsubusb ymm1, ymm6, ymm1\n",
            "vpcmpeqb ymm1, ymm1, ymm5\n",
            "vpaddb ymm1, ymm1, ymmword ptr [{m} + ",
            at!(base),
            "]\n",
            "vpunpcklbw ymm2, ymm0, ymm1\n",
            "vmovdqa ymmword ptr [{m} + ",
            at!(places16),
            " + ",
            $to,
            "], ymm2\n",
            "vpunpckhbw ymm0, ymm0, ymm1\n",
            "vmovdqa ymmword ptr [{m} + ",
            at!(places16),
            " + ",
            $to,
            " + 32], ymm0\n",
        )
    };
}
/// The windows' turns, `$body` the loop over a window's literals
macro_rules! turns {
    ($st:ident, $b:ident, $stamp:ident, $i:ident, $n:tt, [$($body:expr),*]) => {
        asm!(
            "/* {first} and {less} are for two classes */",
            ".p2align 5",
            "2:",
            // -- the window's literals. (The displacements are from the middle, so that each is a
            // byte.)
            code_at!($n),
            concat!("lea {ws}, [{m} + ", at!(widths), " + 128]"),
            // (`{a}` holds the marks' address, and a literal's place is written over its low byte
            // or two: so the mark goes to an address of one register, which a third port can make)
            "mov {a}, {m}",
            "mov {y}, {x}",
            concat!("sub {y}, qword ptr [{m} + ", at!(m4), "]"),
            concat!("mov {new}, qword ptr [{m} + ", at!(la4), "]"),
            "lea {new}, [{x} + {new} + 128]",
            $($body,)*
            first_dead!($n),
            // -- what the next window wants ready, while the last marks and entries leave the store
            // queue. (After the batch's last window: something, from arrays that are longer.)
            concat!("vmovdqa ymm0, ymmword ptr [{b} + {i} + ", at!(w), " + 64]"),
            concat!("vmovdqa ymm1, ymmword ptr [{b} + {i} + ", at!(w), " + 96]"),
            spread!("0"),
            spread!("1"),
            spread!("2"),
            spread!("3"),
            widen!($n),
            // (the pack goes to the same copy and may write over the first eight of the new
            // entries)
            concat!("mov {y}, qword ptr [{m} + ", at!(la4), "]"),
            "vmovdqu ymm5, ymmword ptr [{x} + {y}]",
            // -- the window before's records, a window late: their stores may miss the cache, and
            // what comes next has few stores
            "test {i}, {i}",
            "jz 3f",
            concat!("mov {ws}, qword ptr [{m} + ", at!(out), "]"),
            half!("0", "0"),
            half!("32", "64"),
            "sub {ws}, -128",
            concat!("mov qword ptr [{m} + ", at!(out), "], {ws}"),
            "3:",
            // -- the entries whose places do not hold the stamp, in order, close up
            "vmovd xmm0, {stamp:e}",
            "vpbroadcastb ymm0, xmm0",
            "vmovdqa ymm2, ymmword ptr [rip + {bits}]",
            "lea {ws}, [{x} + 4*{moves}]",
            "lea {code}, [{ws} + 128]",
            "lea {new}, [{m} + {moves}]",
            concat!("mov {rows}, qword ptr [{m} + ", at!(read), "]"),
            "sub {rows}, {moves}",
            "lea {moves}, [rip + {tables}]",
            // (signed: places that no sound block has may all be past the list, and the pack's
            // beginning with them, at 192 at most. Then nothing or 32 entries are gone over, inside
            // the array.)
            "sub {rows}, 64",
            "jl 5f",
            "4:",
            close_up_32!("0", "0 - 128"),
            close_up_32!("32", "128 - 128"),
            "add {code}, 256",
            "add {new}, 64",
            "sub {rows}, 64",
            "jge 4b",
            "5:",
            "test {rows:l}, 32",
            "jz 6f",
            close_up_32!("0", "0 - 128"),
            "6:",
            // -- the bytes of the new entries, which have left the store queue
            "lea {code}, [{x} + {y}]",
            "vmovdqa ymm3, ymmword ptr [rip + {byte}]",
            "vmovdqa ymm4, ymmword ptr [rip + {order}]",
            fresh!("0", "ymm5", "0"),
            fresh!("128", "ymmword ptr [{code} + 128]", "32"),
            // -- a run over 127 rows among those records: out
            "inc {stamp:e}",
            concat!("mov {a}, qword ptr [{m} + ", at!(long), "]"),
            "mov {e}, {i}",
            "add {i}, 64",
            concat!("cmp dword ptr [{a} + ", at!(literal), "], {e:e}"),
            "jb 7f",
            concat!("cmp {i}, qword ptr [{m} + ", at!(end), "]"),
            "jb 2b",
            "7:",
            b = in(reg) $b, m = in(reg) addr_of_mut!((*$st).m), x = in(reg) addr_of_mut!((*$st).x),
            stamp = inout(reg) $stamp => _, i = inout(reg) $i, code = out(reg) _, ws = out(reg) _, new = out(reg) _,
            rows = out(reg) _, moves = out(reg) _, y = out(reg) _, a = out(reg_abcd) _, e = out(reg_abcd) _,
            sixty_four = sym SIXTY_FOUR, first = sym FIRST, less = sym LESS,
            spread = sym SPREAD, byte = sym BYTE, order = sym ORDER, bits = sym BITS, tables = sym TABLES,
            out("ymm0") _, out("ymm1") _, out("ymm2") _, out("ymm3") _, out("ymm4") _, out("ymm5") _, out("ymm6") _, out("ymm7") _,
            out("ymm8") _, out("ymm9") _, out("ymm10") _, out("ymm11") _, out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
            options(nostack),
        )
    };
}
/// The pair of eights that a window has: its 16th of `i`
macro_rules! pair {
    () => {
        concat!(
            "mov {moves}, {i}\n",
            "shr {moves}, 2\n",
            "mov {rows}, qword ptr [{m} + {moves} + ",
            at!(pairs),
            "]\n",
            "mov {moves}, qword ptr [{m} + {moves} + ",
            at!(pairs),
            " + 8]\n",
        )
    };
}

/// Windows from literal `i` on, to the batch's `end` or to one after a window with a run over 127
/// rows; the next literal is returned. A window's literals: each one's entry read at its place, its
/// rows added, the place marked dead, the entry written anew after the list. Then the window
/// before's records, the list closed up where it is, and the new entries' bytes kept for the next
/// turn. `WOVEN`: and between the literals steps of the next batch's trace.
///
/// # Safety
/// `i` and `turn.end` are multiples of 64, `i` under `end`, `end` at most `BATCH`; with `WOVEN`
/// `turn.pairs` point into another batch's `v` and `t`, to 256 bytes each, or 512 with `INSIDE`.
/// `la` is a multiple of 32, at most 256, and 192 without `TWO`. Every place that is read is under
/// 256 + `W`, whatever the ranks: one class's are a byte, and two classes' have the ninth bit only
/// with a low byte under 64. So what is read and written at places is inside the list and the
/// marks. The pack reads to entry `la + W`, a multiple of 32, or 32 entries from one that is at
/// most 192, and writes eight where at most those it has read have gone, so none past those.
/// `turn.out` has room for 64 records a window, `turn.long` points to a list that ends with a
/// literal past all. `stamp` is under 256 for every window, and no mark holds one of theirs.
#[inline]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn turns<const TWO: bool, const WOVEN: u8>(
    st: *mut State,
    b: *mut Batch,
    stamp: u32,
    mut i: usize,
) -> usize {
    match (TWO, WOVEN) {
        (false, ALONE) => turns!(
            st,
            b,
            stamp,
            i,
            1,
            [
                plain!(1, "0", "0", "2", "0"),
                plain!(1, "1", "4", "6", "1"),
                plain!(1, "2", "1", "3", "2"),
                plain!(1, "3", "5", "7", "3"),
                plain!(1, "4", "8", "10", "4"),
                plain!(1, "5", "12", "14", "5"),
                plain!(1, "6", "9", "11", "6"),
                plain!(1, "7", "13", "15", "7")
            ]
        ),
        (true, ALONE) => turns!(
            st,
            b,
            stamp,
            i,
            2,
            [
                plain!(2, "0", "0", "2", "0"),
                plain!(2, "2", "4", "6", "1"),
                plain!(2, "1", "1", "3", "2"),
                plain!(2, "3", "5", "7", "3"),
                plain!(2, "4", "8", "10", "4"),
                plain!(2, "6", "12", "14", "5"),
                plain!(2, "5", "9", "11", "6"),
                plain!(2, "7", "13", "15", "7")
            ]
        ),
        (false, ACROSS) => turns!(
            st,
            b,
            stamp,
            i,
            1,
            [
                pair!(),
                rows_load!("0", "0", "1", "2", "3", "4", "5", "6", "7"),
                woven!(1, "0", "0", "2", "0", "7"),
                woven!(1, "1", "4", "6", "1", "6"),
                woven!(1, "2", "1", "3", "2", "5"),
                woven!(1, "3", "5", "7", "3", "4"),
                woven!(1, "4", "8", "10", "4", "3"),
                woven!(1, "5", "12", "14", "5", "2"),
                woven!(1, "6", "9", "11", "6", "1"),
                woven!(1, "7", "13", "15", "7", "0"),
                rows_store!("0", "0", "1", "2", "3", "4", "5", "6", "7")
            ]
        ),
        (true, ACROSS) => turns!(
            st,
            b,
            stamp,
            i,
            2,
            [
                pair!(),
                rows_load!("0", "0", "1", "2", "3", "4", "5", "6", "7"),
                offs_load!(2, "0"),
                woven!(2, "0", "0", "2", "0", "7"),
                woven!(2, "2", "4", "6", "1", "6"),
                woven!(2, "1", "1", "3", "2", "5"),
                woven!(2, "3", "5", "7", "3", "4"),
                woven!(2, "4", "8", "10", "4", "3"),
                woven!(2, "6", "12", "14", "5", "2"),
                woven!(2, "5", "9", "11", "6", "1"),
                woven!(2, "7", "13", "15", "7", "0"),
                rows_store!("0", "0", "1", "2", "3", "4", "5", "6", "7")
            ]
        ),
        (false, INSIDE) => turns!(
            st,
            b,
            stamp,
            i,
            1,
            [
                pair!(),
                inside!(
                    1,
                    "0",
                    ("0", "0", "2", "0"),
                    ("1", "4", "6", "1"),
                    ("2", "1", "3", "2"),
                    ("3", "5", "7", "3")
                ),
                inside!(
                    1,
                    "256",
                    ("4", "8", "10", "4"),
                    ("5", "12", "14", "5"),
                    ("6", "9", "11", "6"),
                    ("7", "13", "15", "7")
                )
            ]
        ),
        (true, INSIDE) => turns!(
            st,
            b,
            stamp,
            i,
            2,
            [
                pair!(),
                inside!(
                    2,
                    "0",
                    ("0", "0", "2", "0"),
                    ("2", "4", "6", "1"),
                    ("1", "1", "3", "2"),
                    ("3", "5", "7", "3")
                ),
                inside!(
                    2,
                    "256",
                    ("4", "8", "10", "4"),
                    ("6", "12", "14", "5"),
                    ("5", "9", "11", "6"),
                    ("7", "13", "15", "7")
                )
            ]
        ),
        _ => unreachable!(),
    }
    i
}

#[cfg(all(test, target_os = "linux"))]
mod tests;

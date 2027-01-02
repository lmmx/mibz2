//! The MTF/RLE2 front that writes Open's first pass itself (`front-ranks`).
//!
//! The shipped decoder writes a record for each run, and Open's first pass reads it back to
//! queue the run's retained ranks under its byte, or to list it as a strip. The front knows the
//! byte, the width and the rows so far when it writes the record, so here it queues the ranks
//! and lists the strips, in the retained constructor's coordinates, and there is no record and
//! no first pass. The queues are `outq`'s, read by the shipped wiring.
//!
//! Only a block that passes the symbol-share test is attempted. Whatever this declines, the
//! shipped front and first pass decide from the untouched symbols.

use super::{seq_is_injective, CAP, STEPS};
use crate::open::{self, OpenCells, RankQueues, LIMIT};
#[cfg(feature = "out-scratch-flat")]
use crate::placed::contiguous::frames::Frame;
use crate::Kernels;
use std::marker::PhantomData;

/// The least symbols worth an attempt: one for every `MIN_SHARE` rows the block may have. What
/// the front saves grows with its runs, and a block of a few long runs would pay for the queues'
/// buffer and then be refused. (Wikidata's full blocks have 7% and more; `runs` has 1.8%.)
const MIN_SHARE: usize = 25;

/// The most literals worth an attempt, in percent of the rows the block may have. A block has a
/// run for each, and the open kernel refuses one that keeps too many rows (`Cap::dense`), which
/// is known only near its end. The bitmaps give the count before the runs are read and before
/// the queues' buffer is touched. (Chosen on `runs`, whose one large block has 17.7%.)
const MAX_LITERALS: usize = 16;

/// Room beyond the block's length for a part-filled chunk of every byte. A small block's own length
/// holds fewer chunks than it may have bytes in use (48 at 100,000 rows), and running out costs the
/// whole attempt. With this room a block that keeps at most 27% of its rows (`Cap::dense`) cannot
/// run out: its full chunks hold `CHUNK` ranks each, so the block's own length has room for them.
const SPARE: usize = 256 * 2 * open::STRIDE;

/// The queues' buffer for any block the front takes: no block makes a buffer of this length grow
#[cfg(feature = "settled-ranks")]
pub(crate) const ROOM: usize = 900_000 + 16 + SPARE;

/// A block's strips and totals beside its queues
#[derive(Default)]
pub struct Ranks {
    /// `Runs`' bitmaps, for this front alone (`bitmaps`). Nothing of this front is kept in `Runs`:
    /// every decoder's scratch holds one, and 4 KiB more there changed routes that never come here.
    lit: Vec<u64>,
    one: Vec<u64>,
    /// three words a strip: first row, retained rows of its byte before it, `width << 8 | byte`
    pub(crate) strips: Vec<u32>,
    pub(crate) queues: RankQueues,
    pub(crate) rows: Table,
    pub(crate) thin: Table,
    pub(crate) thick: Table,
    pub(crate) m: u32,
    pub(crate) n: usize,
    pub(crate) mark: u32,
    pub(crate) runs: usize,
}

pub(crate) struct Table(pub(crate) [u32; 256]);

impl Default for Table {
    fn default() -> Self {
        Table([0; 256])
    }
}

/// `try_front`'s checks that read only the block's header and tables, before any pass over it
pub(crate) fn admits(b: &crate::block::CompactSymbols, k: Kernels) -> bool {
    !(!k.avx2
        || !(std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt"))
        || b.max_len == 0
        || b.max_len > 900_000
        || b.syms.bytes.len().saturating_mul(MIN_SHARE) < b.max_len
        || !b.syms.pos256.is_empty()
        || !open::sym_open_compact(b)
        || !seq_is_injective(&b.seq_to_unseq, b.eob))
}

/// The block's rows once its queues are in `out` and `r` is filled, or `None`: the
/// shipped front decides.
///
/// With `short`, a block that may be short of its bound has its rows estimated from the bitmaps, so
/// that one whose literals are too many for the rows it has is declined before its runs are read:
/// a stream's last block is mostly the short one, and the bound does not say so.
#[cfg_attr(not(feature = "settled-ranks"), allow(dead_code))]
pub(crate) fn try_front(
    b: &crate::block::CompactSymbols,
    r: &mut Ranks,
    out: &mut Vec<u8>,
    k: Kernels,
    short: bool,
) -> Option<usize> {
    if !admits(b, k) {
        return None;
    }
    // SAFETY: the CPU has every feature this enables
    let records = unsafe { attempt(b, r, out, short) }?;
    accept(b, r, records)
}

/// `try_front` with each chunk a frame of its own: chunk `i` is `used[i]`, or `spare[i - used.len()]`.
/// `lend` is asked once the block is to be read. It has the block's literals and how many frames any
/// block of its bound may need, and gives as many, or declines.
#[cfg(feature = "out-scratch-flat")]
pub(crate) fn try_front_in<'l, 'f: 'l>(
    b: &crate::block::CompactSymbols,
    r: &mut Ranks,
    k: Kernels,
    lend: impl FnOnce(usize, usize) -> Option<[&'l mut [&'f mut Frame]; 2]>,
) -> Option<usize> {
    if !admits(b, k) {
        return None;
    }
    // SAFETY: the CPU has every feature this enables
    let literals = unsafe { screen(b, r) }?;
    let [used, spare] = lend(literals, room(b) / (2 * open::STRIDE))?;
    let mut seats = seat(used, spare);
    // SAFETY: the CPU has every feature this enables, and `screen` has filled `r`'s bitmaps from `b`
    let records = unsafe { front(b, literals, r, &mut seats) }?;
    accept(b, r, records)
}

/// Where each frame starts, to write all of it. The frames stay borrowed for `'a`, so nothing else
/// reaches them while this lives, and each is as long as the front's stores need.
struct Seats<'a>(Vec<*mut u8>, PhantomData<&'a mut [u8; 2 * open::STRIDE]>);

impl<'a> FromIterator<&'a mut [u8; 2 * open::STRIDE]> for Seats<'a> {
    fn from_iter<I: IntoIterator<Item = &'a mut [u8; 2 * open::STRIDE]>>(frames: I) -> Self {
        let starts = frames.into_iter().map(|f| f.as_mut_ptr());
        Seats(starts.collect(), PhantomData)
    }
}

fn seat<'a, 'f>(used: &'a mut [&'f mut Frame], spare: &'a mut [&'f mut Frame]) -> Seats<'a> {
    used.iter_mut()
        .chain(spare.iter_mut())
        .map(|f| &mut **f)
        .collect()
}

/// Whether the open kernel takes a block the front has read
fn accept(b: &crate::block::CompactSymbols, t: &Ranks, records: usize) -> Option<usize> {
    let cap = OpenCells::cap(records, t.n, b.orig_ptr)?;
    // (a block below the density floor needs its step budget checked, which reads the records)
    if cap == crate::open::Cap::SPARSE {
        return None;
    }
    (t.m > 0 && t.m <= cap.m && t.strips.len() / 3 <= cap.strips).then_some(t.n)
}

/// The bytes of queues a block may have
fn room(b: &crate::block::CompactSymbols) -> usize {
    b.max_len + 16 + SPARE
}

/// Whether the block has more strips than any construction here takes, which is otherwise known
/// only when every run has been read: past the dense cap's where the literals alone, a record
/// each at least, hold the block to that cap, and past what narrow links hold anywhere.
#[inline]
fn too_many_strips(
    b: &crate::block::CompactSymbols,
    literals: usize,
    lit: &[u64],
    one: &[u64],
) -> bool {
    let most = if literals * open::DENSE_FROM >= b.max_len {
        open::DENSE_STRIPS
    } else {
        open::NARROW_STRIPS
    };
    // (a strip has four run symbols at least, so most blocks need no count)
    b.syms.bytes.len() - literals >= 4 * most && strip_runs(lit, one) > most
}

/// Runs of more than `LIMIT` rows, a few of the last left out: never more than there are.
///
/// `lit` marks the literals and `one` every symbol but `RUNA`. A literal and the run symbols after
/// it stand for one row and `d_0 + 2 d_1 + 4 d_2 + ..`, with `RUNA` 1 and `RUNB` 2. So three run symbols
/// give at most 15 rows, four give 16 if all are `RUNA` and more if not, and five at least 32.
/// Symbols past the last read as run symbols, which can only add the last literal's run: it is
/// taken off. (The run before the first literal is not counted.)
#[inline]
fn strip_runs(lit: &[u64], one: &[u64]) -> usize {
    const { assert!(LIMIT == 16) };
    let mut n = 0;
    for (l, o) in lit.windows(2).zip(one.windows(2)) {
        let at = |w: &[u64], k: u32| w[0] >> k | w[1] << (64 - k);
        let four = !(at(l, 1) | at(l, 2) | at(l, 3) | at(l, 4));
        let more = !at(l, 5) | at(o, 1) | at(o, 2) | at(o, 3) | at(o, 4);
        n += (l[0] & four & more).count_ones() as usize;
    }
    n.saturating_sub(1)
}

/// Whether the block is short of its bound and has too many literals for the rows it does have
/// (`MAX_LITERALS`). One word of the bitmaps in eight says whether it may be short, which a block
/// inside a file is not; only then are they all read. (The estimate is from half to twice the
/// truth on Wikidata's blocks, so it declines none by itself.)
///
/// # Safety
/// The CPU has POPCNT and the rest. (The bitmaps are read as slices, with their bounds checked.)
#[cfg_attr(not(feature = "settled-ranks"), allow(dead_code))]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn short_of_rows(b: &crate::block::CompactSymbols, literals: usize, r: &Ranks) -> bool {
    let of = |step: usize| {
        let (l, n) = rows_in(&r.lit, &r.one, b.syms.bytes.len(), step);
        (literals * n) / l.max(1)
    };
    4 * of(8) < 3 * b.max_len && literals * 100 > of(1) * MAX_LITERALS
}

/// The literals of every `step`th word of the bitmaps, and the rows they and their runs stand for.
///
/// A literal is a row, and the run symbol `j` places after it `2^(j-1)` rows for a `RUNA` and
/// twice that for a `RUNB`. The block's last two words are left out, a run being read into the next.
///
/// # Safety
/// As `short_of_rows`.
#[cfg_attr(not(feature = "settled-ranks"), allow(dead_code))]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn rows_in(lit: &[u64], one: &[u64], m_syms: usize, step: usize) -> (usize, usize) {
    /// 2^21 rows are more than any block has
    const DIGITS: u32 = 21;
    let (mut literals, mut rows) = (0, 0);
    for i in (0..(m_syms / 64).saturating_sub(1)).step_by(step) {
        let mut run = lit[i];
        literals += run.count_ones() as usize;
        for j in 1..=DIGITS {
            run &= !(lit[i] >> j | lit[i + 1] << (64 - j));
            if run == 0 {
                break;
            }
            let b = run & (one[i] >> j | one[i + 1] << (64 - j));
            rows += ((run.count_ones() + b.count_ones()) as usize) << (j - 1);
        }
    }
    (literals, literals + rows)
}

/// The bitmaps, what they can decline, and the runs
///
/// # Safety
/// The CPU has AVX2, BMI1, BMI2, LZCNT and POPCNT.
#[cfg_attr(not(feature = "settled-ranks"), allow(dead_code))]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn attempt(
    b: &crate::block::CompactSymbols,
    r: &mut Ranks,
    out: &mut Vec<u8>,
    short: bool,
) -> Option<usize> {
    let literals = screen(b, r)?;
    if short && short_of_rows(b, literals, r) {
        return None;
    }
    // Made only once a block is to be read (zeroed by the allocator, so only the pages the queues
    // reach are touched): a file whose blocks are all declined above needs none
    #[cfg(feature = "settled-ranks")]
    if short && out.is_empty() {
        *out = vec![0; ROOM];
    }
    if out.len() < room(b) {
        out.resize(room(b), 0);
    }
    let mut seats: Seats = out
        .chunks_exact_mut(2 * open::STRIDE)
        .map(|c| c.try_into().expect("a chunk"))
        .collect();
    front(b, literals, r, &mut seats)
}

/// The bitmaps, and the block's literals if they do not decline it
///
/// # Safety
/// As `attempt`.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn screen(b: &crate::block::CompactSymbols, r: &mut Ranks) -> Option<usize> {
    bitmaps(&b.syms.bytes, r);
    let literals: usize = r.lit.iter().map(|w| w.count_ones() as usize).sum();
    let no =
        literals * 100 > b.max_len * MAX_LITERALS || too_many_strips(b, literals, &r.lit, &r.one);
    (!no).then_some(literals)
}

/// The bitmaps `front` reads, `lit` and `one` of `f`: `m / 64 + 3` words each, the literals and
/// every symbol but `RUNA`, with a bit of `one` after the last symbol. Apart from `front` so that
/// a block can be declined by them, and `front` holds its loop alone.
///
/// # Safety
/// The CPU has AVX2. (`m / 64 + 3` words are reserved and written.)
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn bitmaps(syms: &[u8], f: &mut Ranks) {
    use std::arch::x86_64::*;
    let m_syms = syms.len();
    let sp = syms.as_ptr();
    // ---- Pass 1: 64-symbol `u8` bitmaps (identical to `front_avx2_u8`) ----
    let words = m_syms / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    let v1 = _mm256_set1_epi8(1);
    let n64 = m_syms >> 6;
    let mut wi = 0usize;
    while wi < n64 {
        let p0 = sp.add(wi * 64);
        let x0 = _mm256_loadu_si256(p0 as *const __m256i);
        let x1 = _mm256_loadu_si256(p0.add(32) as *const __m256i);
        let r0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x0), v0)) as u32;
        let r1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_andnot_si256(v1, x1), v0)) as u32;
        let a0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x0, v0)) as u32;
        let a1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x1, v0)) as u32;
        *lit_base.add(wi) = !((r0 as u64) | ((r1 as u64) << 32));
        *one_base.add(wi) = !((a0 as u64) | ((a1 as u64) << 32));
        wi += 1;
    }
    let rem = m_syms & 63;
    let (mut l64, mut o64) = (0u64, 0u64);
    let tail_p = sp.add(wi * 64);
    for t in 0..rem {
        let s = *tail_p.add(t);
        o64 |= ((s != 0) as u64) << t;
        l64 |= ((s > 1) as u64) << t;
    }
    o64 |= 1u64 << rem;
    *lit_base.add(wi) = l64;
    *one_base.add(wi) = o64;
    *lit_base.add(wi + 1) = 0;
    *one_base.add(wi + 1) = 0;
    *lit_base.add(wi + 2) = 0;
    *one_base.add(wi + 2) = 0;
    f.lit.set_len(wi + 3);
    f.one.set_len(wi + 3);
}

/// `runs::front_avx2_u8`'s second pass over the bitmaps, each run queued or listed. Returns the records the
/// shipped front would have written, which the open kernel's admission reads.
///
/// # Safety
/// - The CPU has AVX2, BMI1, BMI2, LZCNT and POPCNT.
/// - Bitmaps: `bitmaps` has filled `f` from `syms`; a length other than `m / 64 + 3` words is refused.
/// - Queues: chunk `id` is the `2 * open::STRIDE` bytes from seat `id`, and `Seats` keeps every other
///   access away until this returns. Only chunks below the number of seats are taken, `open::CHUNK`
///   ranks of each used. A byte's cursor is in its last chunk at most `CHUNK` ranks in, so a 16-rank
///   store there ends within the chunk (`CHUNK + 16 <= STRIDE`). A byte with no chunk has null for its
///   cursor and its end and nothing is stored at its cursor: a run has at least one row, so it goes to
///   `grow`, which skips that store.
/// - `next` holds `in_out` links, and a link is written only for a chunk taken. `cuts` holds
///   `EPOCHS` rows of 256, and a crossing with `epoch == EPOCHS` returns before it writes one: thin
///   runs are not held to `max_len` as they come, only at the end.
/// - Strips: each push checks the reserved end. (A strip has more than `LIMIT` rows and all of them
///   fit `max_len`, but for the pieces the primary row cuts, so the reserve is enough.)
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn front(
    b: &crate::block::CompactSymbols,
    literals: usize,
    f: &mut Ranks,
    seats: &mut Seats<'_>,
) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    const CHUNK: u32 = open::CHUNK as u32;
    const NONE: u32 = u32::MAX;
    const EPOCHS: usize = 900_000 / open::EPOCH as usize + 1;
    // what the queue store and the 16-bit ranks below rest on
    const {
        assert!(open::CHUNK + 16 <= open::STRIDE);
        assert!(LIMIT <= 16);
        assert!(open::EPOCH == 1 << 16);
    }
    let syms = &b.syms.bytes[..];
    let m_syms = syms.len();
    let sp = syms.as_ptr();
    if b.max_len > 900_000 || m_syms >= (1 << 24) {
        return None;
    }

    let words = m_syms / 64 + 3;
    if f.lit.len() != words || f.one.len() != words {
        return None;
    }

    // ---- Pass 2: 2-cycle `(f0, f1)` MTF + direct `LIMIT = 16` split ----
    let s2u = &b.seq_to_unseq;
    let mut f0 = _mm_loadu_si128(s2u.as_ptr() as *const __m128i);
    let mut f1 = _mm_loadu_si128(s2u.as_ptr().add(16) as *const __m128i);
    #[repr(align(64))]
    struct AlignedRows {
        _data: [u8; 224],
    }
    let mut rows = MaybeUninit::<AlignedRows>::uninit();
    let tail = rows.as_mut_ptr() as *mut u8;
    std::ptr::copy_nonoverlapping(s2u.as_ptr().add(32), tail, 224);
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    let steps = STEPS.as_ptr();

    // (by the block's bound, not its symbols: one size for every block of a file, so the list is
    // allocated once)
    let strip_cap = b.max_len / (LIMIT as usize + 1) + 4;
    f.strips.clear();
    f.strips.reserve(3 * strip_cap);
    let strip0 = f.strips.as_mut_ptr();
    let mut sout = strip0;
    let strip_end = strip0.add(3 * strip_cap);

    let in_out = u32::try_from(seats.0.len()).ok()?;
    let (next, cuts) = f.queues.begin(in_out as usize, EPOCHS);
    let seats = seats.0.as_ptr();
    let iota16 = _mm256_setr_epi16(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    // where a byte's next rank goes, and where its chunk ends (byte pointers: a chunk is not known to
    // be aligned for `u16`): the 256 cursors, then the 256 ends, so that one index does for both
    let mut at = [std::ptr::null_mut::<u8>(); 512];
    // twice a byte's rows so far, less its cursor's address, in 32 bits
    let mut done = [0u32; 256];
    macro_rules! rows {
        ($a:expr) => {
            done[$a].wrapping_add(at[$a] as usize as u32) / 2
        };
    }
    let (mut heads, mut tails) = ([NONE; 256], [NONE; 256]);
    let mut chunks = 0u32;
    let mut thick = [0u32; 256];
    let mut thick_rows = [0u32; 256];
    // the retained rows so far are `epoch << 16 | low`
    let (mut low, mut epoch) = (0u16, 0usize);
    let mut strip_rows = 0u32;
    let mut strip_rows_before_p = 0u32;
    let mut mark = NONE;
    let mut strip_records = 0usize;
    let mut strip_runs = 0usize;
    let p = b.orig_ptr;
    let max_len = b.max_len as u64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();

    // the `w` ranks from here, 1 to 16 of them, under byte `a`
    macro_rules! queue {
        ($a:expr, $w:expr) => {{
            let (a, w): (usize, usize) = ($a, $w);
            let cur = at.as_mut_ptr().add(a);
            let end = cur.add(256);
            let (at, to) = (*cur, (*cur).wrapping_add(2 * w));
            let ranks = _mm256_add_epi16(_mm256_set1_epi16(low as i16), iota16);
            if to <= *end {
                _mm256_storeu_si256(at.cast(), ranks);
                *cur = to;
            } else {
                // the chunk's last ranks, then the rest in a new one
                let k = (*end as usize - at as usize) / 2;
                if k > 0 {
                    _mm256_storeu_si256(at.cast(), ranks);
                }
                if chunks == in_out {
                    return None;
                }
                let id = chunks;
                chunks += 1;
                *next.add(id as usize) = NONE;
                if heads[a] == NONE {
                    heads[a] = id;
                } else {
                    *next.add(tails[a] as usize) = id;
                }
                tails[a] = id;
                let base = *seats.add(id as usize);
                done[a] = done[a]
                    .wrapping_add(*end as usize as u32)
                    .wrapping_sub(base as usize as u32);
                let rest = _mm256_add_epi16(ranks, _mm256_set1_epi16(k as i16));
                _mm256_storeu_si256(base.cast(), rest);
                *cur = base.add(2 * (w - k));
                *end = base.add(2 * CHUNK as usize);
            }
            let (l, crossed) = low.overflowing_add(w as u16);
            low = l;
            if crossed {
                // every queue's length when the retained rows reached the multiple of 2^16
                if epoch == EPOCHS {
                    return None;
                }
                let row = cuts.add(256 * epoch);
                for j in 0..256 {
                    *row.add(j) = rows!(j);
                }
                *row.add(a) -= u32::from(l);
                epoch += 1;
            }
        }};
    }
    macro_rules! strip {
        ($a:expr, $from:expr, $w:expr) => {{
            let (a, w): (usize, u32) = ($a, $w);
            if sout == strip_end {
                return None;
            }
            *sout = $from;
            *sout.add(1) = rows!(a);
            *sout.add(2) = (w << 8) | a as u32;
            sout = sout.add(3);
            thick[a] += 1;
            thick_rows[a] += w;
            strip_rows += w;
        }};
    }
    macro_rules! emit {
        ($c:expr, $total:expr, $span:expr) => {{
            let (c, total): (u64, u64) = ($c, $total);
            let a = c as usize;
            if total <= LIMIT as u64 {
                queue!(a, total as usize);
            } else {
                let from = ((epoch as u32) << 16 | u32::from(low)) + strip_rows;
                if $span > 22 || u64::from(from) + total > max_len {
                    return None;
                }
                let w = total as u32;
                strip_records += w.div_ceil(CAP) as usize;
                strip_runs += 1;
                if p.wrapping_sub(from) >= w {
                    strip!(a, from, w);
                    if from < p {
                        strip_rows_before_p = strip_rows;
                    }
                } else {
                    // the primary row is kept: a run of one between what is left of the strip
                    if from < p {
                        strip!(a, from, p - from);
                    }
                    mark = (epoch as u32) << 16 | u32::from(low);
                    queue!(a, 1);
                    if p + 1 < from + w {
                        strip!(a, p + 1, from + w - p - 1);
                    }
                }
            }
        }};
    }

    let last = m_syms / 64;
    let (mut wi, mut w) = (0usize, *litp);
    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                w = *litp.add(wi);
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            let bits =
                ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }

    let first = seek!();
    let q = first.map_or(m_syms, |t| wi * 64 + t);
    if q > 21 {
        return None;
    }
    let open_len = _bzhi_u64(*onep, q as u32 + 1) - 1;
    if open_len > 0 {
        emit!(*s2u.as_ptr() as u64, open_len, q);
    }
    if let Some(mut tz) = first {
        let mut after = *onep.add(wi) >> 1;
        let mut spw = sp.add(wi * 64);
        loop {
            let s = *spw.add(tz) as usize;
            if s < 33 {
                let t = steps.add(s - 1);
                let a = _mm_load_si128((*t).a.as_ptr() as *const __m128i);
                let b_ = _mm_load_si128((*t).b.as_ptr() as *const __m128i);
                let c_ = _mm_load_si128((*t).c.as_ptr() as *const __m128i);
                let d_ = _mm_load_si128((*t).d.as_ptr() as *const __m128i);
                let nf0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b_));
                f1 = _mm_or_si128(_mm_shuffle_epi8(f1, c_), _mm_shuffle_epi8(f0, d_));
                f0 = nf0;
            } else {
                let v = super::second(tail, s - 33, f1, idx);
                f1 = _mm_alignr_epi8::<15>(f1, f0);
                f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
            }
            let c = _mm_cvtsi128_si32(f0) as u8 as u64;
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                emit!(c, _bzhi_u64(after, t2 as u32) >> tz, t2 - tz);
                tz = t2;
            } else {
                let q = wi * 64 + tz;
                let next = seek!();
                let q2 = next.map_or(m_syms, |t| wi * 64 + t);
                if q2 - q > 22 {
                    return None;
                }
                emit!(c, count!(q, q2), q2 - q);
                match next {
                    Some(t) => (tz, after, spw) = (t, *onep.add(wi) >> 1, sp.add(wi * 64)),
                    None => break,
                }
            }
        }
    }

    let m = (epoch as u32) << 16 | u32::from(low);
    let n = (m + strip_rows) as usize;
    if n > b.max_len || p as usize >= n {
        return None;
    }
    f.strips.set_len(sout.offset_from(strip0) as usize);
    f.queues.finish(heads, in_out, chunks, epoch);
    for a in 0..256 {
        f.thin.0[a] = rows!(a);
        f.rows.0[a] = f.thin.0[a] + thick_rows[a];
    }
    f.thick.0 = thick;
    f.m = m;
    f.n = n;
    f.mark = if mark == NONE {
        p - strip_rows_before_p
    } else {
        mark
    };
    f.runs = literals + usize::from(open_len > 0);
    Some(f.runs - strip_runs + strip_records)
}

#[cfg(test)]
mod tests {
    use super::super::Runs;
    use super::*;
    use crate::block::{CompactSymbols, SymBuf};

    const N9: usize = 900_000;

    /// The symbols a bzip2 encoder writes for these maximal runs, the list starting as 0..=255
    fn symbols(runs: &[(u8, u32)], p: u32, max_len: usize) -> CompactSymbols {
        let mut list: Vec<u8> = (0..=255).collect();
        let mut bytes = Vec::new();
        let digits = |bytes: &mut Vec<u8>, mut left: u32| {
            while left > 0 {
                let d = if left % 2 == 1 { 1 } else { 2 };
                bytes.push(d as u8 - 1);
                left = (left - d) / 2;
            }
        };
        for (i, &(c, w)) in runs.iter().enumerate() {
            let at = list.iter().position(|&x| x == c).unwrap();
            if at == 0 {
                assert_eq!(i, 0, "maximal runs");
                digits(&mut bytes, w);
            } else {
                bytes.push(u8::try_from(at + 1).unwrap());
                list[..=at].rotate_right(1);
                digits(&mut bytes, w - 1);
            }
        }
        CompactSymbols {
            syms: SymBuf {
                bytes,
                pos256: Vec::new(),
            },
            eob: 257,
            seq_to_unseq: std::array::from_fn(|i| i as u8),
            orig_ptr: p,
            crc: 0,
            max_len,
        }
    }

    /// Every output against a row-by-row model, and the record count against the shipped front's
    fn check(runs: &[(u8, u32)], p: u32) {
        check_in(runs, p, N9, vec![0xA5u8; N9 + 16 + SPARE]);
    }

    fn check_in(runs: &[(u8, u32)], p: u32, max_len: usize, mut out: Vec<u8>) {
        let b = symbols(runs, p, max_len);
        let mut r = Ranks::default();
        // SAFETY: `on` has checked the CPU's features
        let records = unsafe { attempt(&b, &mut r, &mut out, false) }.expect("taken");
        let n: u32 = runs.iter().map(|r| r.1).sum();
        let (mut strips, mut queues) = (Vec::new(), vec![Vec::new(); 256]);
        let (mut thick, mut rows) = ([0u32; 256], [0u32; 256]);
        let (mut x, mut m, mut mark) = (0u32, 0u32, None);
        for &(c, w) in runs {
            let a = usize::from(c);
            let inside = (x..x + w).contains(&p);
            let pieces = match (w <= LIMIT, inside) {
                (true, _) => vec![(x, w, true)],
                (false, false) => vec![(x, w, false)],
                (false, true) => vec![
                    (x, p - x, false),
                    (p, 1, true),
                    (p + 1, x + w - p - 1, false),
                ],
            };
            for (from, w, kept) in pieces.into_iter().filter(|q| q.1 > 0) {
                if kept {
                    if (from..from + w).contains(&p) {
                        mark = Some(m + p - from);
                    }
                    queues[a].extend(m..m + w);
                    m += w;
                } else {
                    strips.extend([from, queues[a].len() as u32, (w << 8) | u32::from(c)]);
                    thick[a] += 1;
                }
            }
            rows[a] += w;
            x += w;
        }
        let t = &r;
        assert_eq!(
            (t.n as u32, t.m, Some(t.mark), t.runs),
            (n, m, mark, runs.len())
        );
        assert_eq!(t.strips, strips);
        assert_eq!((t.thick.0, t.rows.0), (thick, rows));
        for (a, queue) in queues.iter().enumerate() {
            assert_eq!(t.thin.0[a] as usize, queue.len());
            assert_eq!(&t.queues.ranks(&out[..], a, queue.len()), queue, "byte {a}");
        }
        let mut shipped = Runs::default();
        assert_eq!(
            super::super::front_compact(&b, &mut shipped, Kernels::detect()),
            Ok(n as usize)
        );
        assert_eq!(records, shipped.records().len());
        #[cfg(feature = "out-scratch-flat")]
        in_frames(&b, &r, &out, records);
    }

    /// The same block with each chunk in a frame, the frames in no order and full of another
    /// block's bytes, against `r` and its queues in `out`. One frame too few declines.
    #[cfg(feature = "out-scratch-flat")]
    fn in_frames(b: &CompactSymbols, r: &Ranks, out: &[u8], records: usize) {
        if cfg!(miri) {
            return; // `miri_front_ranks_in_frames_on_a_small_block`: these are too many frames for it
        }
        let need = r.queues.chunks();
        for (lent, split) in [(need + 3, need / 2), (need, need), (need - 1, 0)] {
            let mut bytes = vec![0xC3u8; (2 * lent + 2) * 2 * open::STRIDE];
            let mut every: Vec<&mut Frame> = bytes
                .chunks_exact_mut(2 * open::STRIDE)
                .map(|f| f.try_into().unwrap())
                .collect();
            // every second frame is not lent
            let kept: Vec<_> = (0..every.len())
                .rev()
                .filter(|i| i % 2 == 0)
                .map(|i| every.swap_remove(i))
                .collect();
            let mut all = every;
            all.truncate(lent);
            let mut spare = all.split_off(split);
            spare.reverse();
            let mut f = Ranks::default();
            // SAFETY: `on` has checked the CPU's features
            let got = unsafe {
                let literals = screen(b, &mut f).expect("taken");
                let mut seats = seat(&mut all, &mut spare);
                front(b, literals, &mut f, &mut seats)
            };
            assert!(kept.iter().all(|f| f.iter().all(|&b| b == 0xC3)));
            if lent < need {
                assert_eq!(got, None);
                continue;
            }
            assert_eq!(got, Some(records));
            assert_eq!(f.queues.chunks(), need);
            all.append(&mut spare);
            assert_eq!((f.n, f.m, f.mark, f.runs), (r.n, r.m, r.mark, r.runs));
            assert_eq!(f.strips, r.strips);
            assert_eq!(
                (f.rows.0, f.thin.0, f.thick.0),
                (r.rows.0, r.thin.0, r.thick.0)
            );
            for (a, &len) in r.thin.0.iter().enumerate() {
                assert_eq!(
                    f.queues.ranks(&all[..], a, len as usize),
                    r.queues.ranks(out, a, len as usize)
                );
            }
        }
    }

    fn on() -> bool {
        Kernels::detect().avx2
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt")
    }

    #[cfg(not(miri))]
    #[test]
    fn front_ranks_is_the_first_pass_at_every_primary_row() {
        if !on() {
            return;
        }
        let runs = [
            (0, 3),
            (7, 16),
            (0, 17),
            (9, 1),
            (7, 40),
            (200, 2),
            (7, 300),
            (255 - 1, 18),
            (0, 1),
        ];
        let n: u32 = runs.iter().map(|r| r.1).sum();
        for p in 0..n {
            check(&runs, p);
        }
        for w in [1, 15, 16, 17, 126, 127, 128, 254, 255, 381, 5000] {
            for p in [0, w / 2, w - 1, w] {
                check(&[(5, w), (0, 1)], p);
                check(&[(0, w), (5, 1)], p);
            }
        }
    }

    /// The loop's raw reads and writes under Miri (`miri.yml` has a step built with the CPU
    /// features the front needs; without them there is nothing to run): symbol counts on both
    /// sides of 32 and 64, a list step from each depth, strips on both sides of the primary row, a
    /// chunk filled to its last rank and a run split across two, and one crossing of 2^16
    /// retained rows
    #[test]
    fn miri_front_ranks_stays_inside_its_buffers() {
        if !on() {
            if cfg!(target_feature = "avx2") {
                panic!("built for the front, yet it is off");
            }
            return;
        }
        let two = |k: u32, w: u32| (0..k).map(move |i| ((i % 2) as u8, w));
        for tail in [0, 1, 7, 8, 30, 31, 32, 33, 61, 62, 63, 64, 65, 69] {
            check(&two(tail + 1, 3).collect::<Vec<_>>(), tail);
        }
        // a byte first seen at each depth of the list: both registers and the rows past them
        let deep: Vec<(u8, u32)> = (0..=253).map(|c| (c, 1 + u32::from(c % 16))).collect();
        check(&deep, 1000);
        for p in [0, 5, 39, 40] {
            check(&[(9, 40), (7, 2), (9, 17)], p);
        }
        // 63 runs of 16 fill a chunk of 1008; 15 leaves the next run to be split
        for first in [16, 15] {
            let mut runs = vec![(0, first), (1, 1)];
            runs.extend(two(130, 16));
            check(&runs, 3);
        }
        let mut epoch: Vec<(u8, u32)> = two(4095, 16).collect();
        epoch.extend([(5, 14), (6, 9), (5, 16)]);
        check(&epoch, 65_530);
    }

    #[cfg(not(miri))]
    #[test]
    fn front_ranks_is_the_first_pass_across_chunks_and_epochs() {
        if !on() {
            return;
        }
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |k: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 33) as u32 % k
        };
        // few bytes fill chunks and carry one queue across several epochs; many leave queues
        // empty across them
        for (alphabet, wide, target) in [
            (3, 0, 200_000),
            (4, 20, 300_000),
            (250, 9, 230_000),
            (2, 0, 140_000),
        ] {
            for _ in 0..4 {
                let (mut runs, mut n, mut last) = (Vec::new(), 0, 256);
                while n < target {
                    let mut c = next(alphabet);
                    if c == last {
                        c = (c + 1) % alphabet;
                    }
                    let w = if next(100) < wide {
                        17 + next(900)
                    } else {
                        1 + next(16)
                    };
                    runs.push((c as u8, w));
                    (last, n) = (c, n + w);
                }
                for p in [0, n / 2, 65_535, 65_536, n - 1] {
                    check(&runs, p);
                }
            }
        }
        // a run that ends exactly on, one row before and one row after a multiple of 2^16
        for extra in [15, 16, 14] {
            let mut runs: Vec<(u8, u32)> = (0..4095).map(|i| ((i % 2) as u8, 16)).collect();
            runs.extend([(5, extra), (6, 3), (5, 16)]);
            check(&runs, 65_530);
        }
    }

    /// A small block with most byte values in use, in a buffer the front sizes itself: more queues
    /// than its own length has chunks. And a block that keeps nearly every row, the only kind left
    /// that runs out of them
    #[cfg(not(miri))]
    #[test]
    fn front_ranks_has_a_chunk_for_every_byte_of_a_small_block() {
        if !on() {
            return;
        }
        for max_len in [65_536, 100_000, 200_000] {
            let own = max_len / (2 * open::STRIDE);
            // thin runs of every byte value in turn, then one strip to fill the block
            let mut runs: Vec<(u8, u32)> = (0..max_len as u32 / 50)
                .map(|i| ((i % 251) as u8, 1 + i % 16))
                .collect();
            let thin: u32 = runs.iter().map(|r| r.1).sum();
            runs.push((252, max_len as u32 - thin));
            assert!(251 > own);
            for p in [0, thin, max_len as u32 - 1] {
                check_in(&runs, p, max_len, Vec::new());
            }
        }
        let kept: Vec<(u8, u32)> = (0..N9 as u32 / 16).map(|i| ((i % 2) as u8, 16)).collect();
        let b = symbols(&kept, 0, N9);
        const { assert!(N9 / open::CHUNK > (N9 + 16 + SPARE) / (2 * open::STRIDE)) };
        // SAFETY: `on` has checked the CPU's features
        assert!(unsafe { attempt(&b, &mut Ranks::default(), &mut Vec::new(), false) }.is_none());
    }

    /// The strips counted from the bitmaps against the runs themselves, and a block just over and
    /// just at the limit
    #[test]
    fn miri_front_ranks_counts_strips_before_it_reads_the_runs() {
        let mut seed = 0xA076_1D64_78BD_642Fu64;
        let mut next = move |k: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            ((seed >> 20) % k) as u32
        };
        for case in 0..if cfg!(miri) { 8 } else { 400 } {
            let mut c = 0;
            let runs: Vec<(u8, u32)> = (0..1 + next(400))
                .map(|_| {
                    c = (c + 1 + next(200)) % 250;
                    let w = [1 + next(18), 14 + next(5), 1 + next(70), 1 + next(5000)];
                    (c as u8, w[next(4) as usize])
                })
                .collect();
            let b = symbols(&runs, 0, N9);
            let words = b.syms.bytes.len() / 64 + 3;
            let (mut lit, mut one) = (vec![0u64; words], vec![0u64; words]);
            for (i, &s) in b.syms.bytes.iter().enumerate() {
                lit[i / 64] |= u64::from(s > 1) << (i % 64);
                one[i / 64] |= u64::from(s != 0) << (i % 64);
            }
            one[b.syms.bytes.len() / 64] |= 1 << (b.syms.bytes.len() % 64);
            let strips = runs.iter().filter(|r| r.1 > LIMIT).count();
            let got = strip_runs(&lit, &one);
            // short of the truth by the first run and the last at most, never over it
            assert!(
                got <= strips && strips <= got + 2,
                "case {case}: {got}, {strips}"
            );
        }
    }

    /// The rows counted from the bitmaps against the runs, and a stream's short last block of too
    /// many literals declined where the caller asks, but the same runs filling a block not
    #[test]
    fn miri_front_ranks_counts_a_short_blocks_rows() {
        if !on() {
            return;
        }
        let some = if cfg!(miri) { 2_000 } else { 40_000 };
        // (18 literals in every 100 rows, then 6 in every 100)
        for (wide, declined) in [(4, true), (20, false)] {
            let runs: Vec<(u8, u32)> = (0..some)
                .map(|i| {
                    (
                        (i % 3) as u8 + 1,
                        if i % 5 == 0 { wide * 5 } else { 1 + i % 3 },
                    )
                })
                .collect();
            let n: u32 = runs.iter().map(|r| r.1).sum();
            let b = symbols(&runs, 0, n as usize * 2);
            let mut r = Ranks::default();
            // SAFETY: `on` has checked the CPU's features
            unsafe {
                bitmaps(&b.syms.bytes, &mut r);
                let (literals, rows) = rows_in(&r.lit, &r.one, b.syms.bytes.len(), 1);
                // the last two words of 64 symbols and the first run are left out
                assert!(literals <= runs.len() && literals + 192 >= runs.len());
                assert!(rows <= n as usize && rows + 192 * 100 >= n as usize);
                assert_eq!(short_of_rows(&b, runs.len(), &r), declined, "{wide}");
                let full = symbols(&runs, 0, n as usize);
                assert!(!short_of_rows(&full, runs.len(), &r), "{wide}");
            }
        }
    }

    #[cfg(not(miri))]
    #[test]
    fn front_ranks_declines_only_what_the_constructor_would() {
        if !on() {
            return;
        }
        // (strips of 20 rows and thin runs of one: outright by its records, then dense by them)
        for (most, thin, max_len) in [
            (open::NARROW_STRIPS, 0, N9),
            (open::DENSE_STRIPS, 40_000, 400_000),
        ] {
            for (strips, taken) in [(most, true), (most + 3, false)] {
                let mut runs: Vec<(u8, u32)> =
                    (0..strips).map(|i| ((i % 2) as u8 + 1, 20)).collect();
                runs.extend((0..thin).map(|i| ((i % 2) as u8 + 3, 1)));
                let b = symbols(&runs, 0, max_len);
                // SAFETY: `on` has checked the CPU's features
                let got = unsafe { attempt(&b, &mut Ranks::default(), &mut Vec::new(), false) };
                assert_eq!(got.is_some(), taken, "{strips} strips, {thin} thin");
            }
        }
    }

    /// Symbols no encoder writes: whenever this front finishes, so does the shipped one, with the
    /// same rows and records
    #[cfg(not(miri))]
    #[test]
    fn front_ranks_agrees_on_arbitrary_symbols() {
        if !on() {
            return;
        }
        let mut seed = 0xD1B5_4A32_D192_ED03u64;
        let mut next = move |k: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) % k
        };
        let (mut taken, mut out) = (0, vec![0u8; N9 + 16]);
        for _ in 0..4000 {
            let (len, runs, top) = (next(3000) as usize, next(100), 2 + next(253));
            let mut b = symbols(&[(0, 1)], next(200) as u32, 1 + next(60_000) as usize);
            b.syms.bytes = (0..len)
                .map(|_| {
                    (if next(100) < runs {
                        next(2)
                    } else {
                        2 + next(top)
                    }) as u8
                })
                .collect();
            let (mut r, mut shipped) = (Ranks::default(), Runs::default());
            // SAFETY: `on` has checked the CPU's features
            let got = unsafe { attempt(&b, &mut r, &mut out, false) };
            if let Some(records) = got {
                taken += 1;
                let n = super::super::front_compact(&b, &mut shipped, Kernels::detect());
                assert_eq!(n, Ok(r.n));
                assert_eq!(records, shipped.records().len());
            }
        }
        assert!(taken > 500, "{taken}");
    }

    #[test]
    fn miri_front_ranks_declines_what_it_cannot_finish() {
        if !on() {
            return;
        }
        let run = |b: &CompactSymbols, out: usize| {
            // SAFETY: `on` has checked the CPU's features
            unsafe { attempt(b, &mut Ranks::default(), &mut vec![0; out], false) }
        };
        let runs = [(3u8, 200u32), (4, 9), (3, 5)];
        assert!(run(&symbols(&runs, 0, 214), N9).is_some());
        // one row past the block's bound, by a strip or by a thin run; the primary past the end
        assert!(run(&symbols(&runs, 0, 213), N9).is_none());
        assert!(run(&symbols(&runs, 0, 199), N9).is_none());
        assert!(run(&symbols(&runs, 214, 900), N9).is_none());
        // strips of 2^32 rows and a little: the total wraps to a length that fits, so each strip
        // has to be held to the bound as it comes
        let mut wraps: Vec<(u8, u32)> = (0..2048).map(|i| (3 + (i % 2) as u8, 1 << 21)).collect();
        wraps.push((9, 100));
        assert!(run(&symbols(&wraps, 5, N9), N9).is_none());
        // more literals than the front takes on
        let thin: Vec<(u8, u32)> = (0..1700).map(|i| (3 + (i % 2) as u8, 5)).collect();
        assert!(run(&symbols(&thin, 0, 11_000), N9).is_some());
        assert!(run(&symbols(&thin, 0, 10_000), N9).is_none());
        // 22 run symbols and more
        for digits in [22, 23, 64, 65, 200] {
            let mut b = symbols(&runs, 0, N9);
            b.syms.bytes.extend(vec![0; digits]);
            assert!(run(&b, N9).is_none(), "{digits}");
        }
        // an empty block has no row
        let mut b = symbols(&runs, 0, N9);
        b.syms.bytes.clear();
        assert!(run(&b, N9).is_none());
    }

    /// The safe route on a small block, twice over the same frames in different orders, and lends it
    /// must decline: small enough for Miri, which checks the stores by address
    #[cfg(feature = "out-scratch-flat")]
    #[test]
    fn miri_front_ranks_in_frames_on_a_small_block() {
        if !on() {
            if cfg!(target_feature = "avx2") {
                panic!("built for the front, yet it is off");
            }
            return;
        }
        // 65_536 bound: >= 2622 symbols, <= 10485 literals
        let mut runs: Vec<(u8, u32)> = (0..1300u32).map(|i| ((i % 5) as u8, 1 + i % 16)).collect();
        runs.extend((0..60u32).map(|i| (7 + (i % 3) as u8, 900)));
        let b = symbols(&runs, 77, 65_536);
        let most = room(&b) / (2 * open::STRIDE);
        let mut slab = crate::placed::contiguous::frames::Slab::new(most);
        let frames = slab.frames();
        let (mut used, mut spare) = (vec![], vec![]);
        assert!(frames.swap(&mut vec![], &mut used, &mut spare, 0, most));
        spare.reverse();
        used.extend(spare.drain(..7));
        used[3].fill(0xEE);
        let mut r = Ranks::default();
        for round in 0..2 {
            let n = try_front_in(&b, &mut r, Kernels::detect(), |_, m| {
                assert_eq!(m, most);
                Some([&mut used[..], &mut spare[..]])
            });
            assert_eq!(n, Some(runs.iter().map(|r| r.1 as usize).sum()), "{round}");
            let k = r.queues.chunks();
            frames.keep(&mut used, &mut spare, k);
            let mut m = 0;
            let mut q = vec![vec![]; 256];
            for &(c, w) in &runs {
                if w <= LIMIT {
                    q[c as usize].extend(m..m + w);
                    m += w;
                }
            }
            for (a, expected) in q.iter().enumerate().take(10) {
                assert_eq!(
                    &r.queues.ranks(&used[..], a, r.thin.0[a] as usize),
                    expected
                );
            }
            used.rotate_left(1);
        }
        // none lent, then too few
        assert_eq!(
            try_front_in(&b, &mut r, Kernels::detect(), |_, _| Some([
                &mut [],
                &mut []
            ])),
            None
        );
        assert_eq!(
            try_front_in(&b, &mut r, Kernels::detect(), |_, _| Some([
                &mut used[..2],
                &mut []
            ])),
            None
        );

        // A queue-to-tape exchange must actually recycle the returned frames.
        let count = used.len();
        let mut tape = Vec::new();
        assert!(frames.swap(&mut used, &mut tape, &mut spare, count, count));
        assert_eq!(tape.len(), count);
    }

    /// A malformed block may exceed its claimed row limit before the final
    /// length check. Lend enough frames that exhaustion cannot mask the
    /// fifteenth 65536-row crossing, which has no row in the cuts table.
    #[cfg(all(not(miri), feature = "out-scratch-flat"))]
    #[test]
    fn front_ranks_refuses_the_first_unrepresentable_epoch() {
        if !on() {
            return;
        }
        let runs: Vec<_> = (0..65_536).map(|i| (1 + (i % 2) as u8, 15)).collect();
        let b = symbols(&runs, 0, N9);
        let mut ranks = Ranks::default();
        let mut storage = vec![[0xa5; 2048]; 1024];
        let mut frames: Vec<_> = storage.iter_mut().collect();
        let result = try_front_in(&b, &mut ranks, Kernels::detect(), |_, _| {
            Some([&mut frames, &mut []])
        });
        assert_eq!(result, None);
        // Each alternating queue got half the rows. The last store precedes
        // the epoch check and ends with the low 16 bits of rank 983039.
        let rows: usize = 983_040 / 2;
        let last = 2 * rows.div_ceil(open::CHUNK) - 1;
        let offset = 2 * ((rows - 1) % open::CHUNK);
        assert_eq!(&storage[last][offset..offset + 2], &[0xff, 0xff]);
        assert_eq!(storage[last + 1], [0xa5; 2048]);
    }

    /// Arbitrary symbols through frames against the slab route; no byte outside lent frames changes
    #[cfg(all(not(miri), feature = "out-scratch-flat"))]
    #[test]
    fn front_ranks_agrees_on_arbitrary_symbols_in_frames() {
        if !on() {
            return;
        }
        let mut seed = 0xD1B5_4A32_D192_ED03u64;
        let mut next = move |k: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) % k
        };
        let (mut taken, mut out) = (0, vec![0u8; N9 + 16 + SPARE]);
        for case in 0..3000 {
            let (len, rn, top) = (next(9000) as usize, next(100), 2 + next(253));
            let mut b = symbols(&[(0, 1)], next(200) as u32, 1 + next(200_000) as usize);
            b.syms.bytes = (0..len)
                .map(|_| {
                    (if next(100) < rn {
                        next(2)
                    } else {
                        2 + next(top)
                    }) as u8
                })
                .collect();
            let mut r = Ranks::default();
            let lits = b.syms.bytes.iter().filter(|&&s| s > 1).count();
            // SAFETY: on() checked every target feature of attempt.
            let got = unsafe { attempt(&b, &mut r, &mut out, false) };
            let lent = 1 + next(320) as usize;
            let mut bytes = vec![0xC3u8; 700 * 2048];
            let mut every: Vec<&mut Frame> = bytes
                .chunks_exact_mut(2048)
                .map(|f| f.try_into().unwrap())
                .collect();
            for i in (1..every.len()).rev() {
                every.swap(i, next(i as u64 + 1) as usize);
            }
            let mut mine = every.split_off(700 - lent);
            let mut f = Ranks::default();
            // SAFETY: on() checked the target features. A successful screen
            // supplies front's bitmaps for this block, with exclusive seats.
            let res = unsafe {
                match screen(&b, &mut f) {
                    None => None,
                    Some(l) => {
                        let mut seats = seat(&mut mine, &mut []);
                        front(&b, l, &mut f, &mut seats)
                    }
                }
            };
            assert!(
                every.iter().all(|f| f.iter().all(|&b| b == 0xC3)),
                "{case}: {lits}"
            );
            // guard: ranks past CHUNK + 16 of a frame are never written
            assert!(mine
                .iter()
                .all(|f| f[2 * (open::CHUNK + 16)..].iter().all(|&b| b == 0xC3)));
            if let Some(rec) = got {
                let need = r.queues.chunks();
                assert_eq!(res, (need <= lent).then_some(rec), "{case} {need} {lent}");
                if res.is_some() {
                    taken += 1;
                    for a in 0..256 {
                        let l = r.thin.0[a] as usize;
                        assert_eq!(
                            f.queues.ranks(&mine[..], a, l),
                            r.queues.ranks(&out[..], a, l)
                        );
                    }
                }
            } else {
                assert_eq!(res, None);
            }
        }
        eprintln!("taken {taken}");
        assert!(taken > 100);
    }
}

//! The dense literal front: what `runs::ranks::try_front` leaves for the constructor, made in passes
//! over batches of `BATCH` symbols. `README.md`'s section on this kernel has the design and prices.
//!
//! 1. `structure`: for each literal its rank and its run's width, 1 to 16, or 0 for a strip, in two
//!    bytes, literals only (compacted by a table of byte shuffles). And the sets of strips.
//! 2. `append`: one step a literal, with no branch on the width. `P` holds for each of 32 slots the list
//!    position of the byte that owns it, so the slot that equals the rank names the byte and its
//!    queue's cursor. The run's ranks are stored, 16 always, and the cursor moves by the width; so
//!    a strip appends nothing. The cursor is logged. One branch a literal, on the carry of that sum: a
//!    chunk's end, or a rank past the slots, which finds none and reads a cursor that always carries.
//!    A block with many such ranks goes on with 64 slots.
//! 3. `strips`: each strip's record, its byte and count read back from the log.
//!
//! A batch that reaches a multiple of 2^16 retained rows is appended in two parts, the queues' lengths taken
//! between them. If the primary row falls in a strip, the batch is undone and run again with that row as a
//! literal of its own.
//!
//! With the feature `portable` (and under Miri) the parts in assembly have stand-ins in plain code.
use crate::fused::Feed;
use mibz2::cfe::{Canon, Syms};
#[cfg(not(any(miri, feature = "portable")))]
use std::arch::asm;
use std::arch::x86_64::*;
use std::mem::offset_of;
use std::ptr::{addr_of, addr_of_mut};

// ---- the shipped layout (`open/outq.rs`, `runs/ranks.rs`)
/// Ranks a chunk of a queue holds, and ranks from one chunk to the next
const CHUNK: u32 = 1008;
const STRIDE: u32 = 1024;
const LIMIT: u32 = 16;
const SPARE: usize = 256 * 2 * STRIDE as usize;
/// The queues' buffer where the caller asks for `short`: for any block
const ROOM: usize = MAX_ROWS + 16 + SPARE;
const MAX_ROWS: usize = 900_000;
const MAX_LITERALS: usize = 16;
const DENSE_FROM: usize = 10;
const DENSE_STRIPS: usize = 16_384;
const NARROW_STRIPS: usize = (1 << 16) / 3 - 1;
/// The most rows a run record holds
const CAP: u32 = 127;
/// Run symbols of the longest run there is: 21 of them are more rows than any block has
const DIGITS: usize = 21;
const NONE: u32 = u32::MAX;
/// What a cursor counts beyond its place, so that a cursor's chunk is still its number by 1,024. With it the carry out of
/// the low eight bits comes at the places 241, 497, 753 and 1009 of a chunk, and the last is the first that a chunk does not
/// hold.
const LEAD: u32 = 15;
const _: () = assert!(CHUNK + LEAD == STRIDE - 1 && CHUNK + 16 <= STRIDE && STRIDE == 1024);

/// Symbols a batch
const BATCH: usize = 2048;
const WORDS: usize = BATCH / 32;
/// Entries before a batch's first literal
const PRE: usize = 16;
/// Literals a turn of the append loop takes
const TURN: usize = 16;
/// Entries after those of a batch's symbols: one for the primary row's literal, 32 of no width that end a batch, and what a turn or a
/// store of 16 bytes may write past the last
const PAST: usize = 64;
const _: () = assert!(1 + 2 * TURN + TURN <= PAST && 8 <= PAST);
/// Chunks the kernel can name: those of a block that keeps all its rows, a part-filled one of every byte, and the first
const CHUNKS: usize = 1152;
const _: () = assert!(MAX_ROWS / CHUNK as usize + 256 + 1 <= CHUNKS);
/// Bytes a batch may be read past its last symbol
const OVER: usize = 128;
/// The end of the list of sets: a set of one, and a number with the sign bit
const LAST: (u32, u32) = (1, 1 << 31);

// ---- when a block goes on with 64 slots (`README.md`, prices): a literal costs 1.8 cycles more there, a rank of 32 to 63 spares 57,
// so one of these for every 32 literals pays. The first symbols, whose ranks come from the alphabet's order, are not counted, and
// the next are a sample at least.
const SETTLED: usize = 4 * BATCH;
const SAMPLE: usize = 6 * BATCH;
const DEEP_SHARE: usize = 32;

#[repr(C, align(64))]
pub struct State {
    /// `P` (for each slot the list position of the byte that owns it) and the next 16 ranks
    p: [u8; 64],
    v: [u16; 16],
    /// a turn's widths, each in both halves of a word, in the order that an unpacking inside 16 bytes leaves
    wide: [u32; TURN],
    /// each slot's cursor: the place its next rank goes to, counted in ranks of the buffer, and `LEAD`. After the 32 or 64 slots
    /// in use, the cursor that a rank of no slot reads, from which any number but 0 carries
    slots: [u32; 72],
    /// each slot's byte; then the bytes at list positions 32 and up in their order (`append` reads the byte before them too)
    name: [u8; 64],
    tail: [u8; 256],
    /// a literal's width in the low byte, its rank in the high byte
    pairs: [u16; PRE + BATCH + PAST],
    /// a literal's cursor after its append
    log: [u32; PRE + BATCH + PAST],
    /// for each 32 symbols: the literals, and the index of the literal after them (with `PRE`)
    words: [(u32, u32); WORDS + 2],
    /// the 32s of symbols that hold a strip: the strips, and 8 times the 32's number; then `LAST`
    some: [(u32, u32); WORDS + 2],
    /// the cursors of bytes that hold no slot
    by: [u32; 256],
    /// for each byte: its strips' rows in the low half, its strips in the high
    thick: [u64; 256],
    owner: [u8; CHUNKS],
    /// retained rows of the chunk's byte before the chunk, less a cursor at the chunk's start
    base: [u32; CHUNKS],
    next: [u32; CHUNKS],
    before: [u32; CHUNKS],
    heads: [u32; 256],
    tails: [u32; 256],
    chunks: u32,
    in_out: u32,
    /// slots there are, 32 or 64, and those in use, fewer for a small alphabet
    count: usize,
    held: usize,
    /// ranks of 32 to 63 since the block's start, while there are 32 slots
    deep: u32,
    /// no chunk was left
    failed: bool,
    // ---- the strip pass's running values: strips' rows; what is added to them for a first row; the last
    // retained rank (its low 16 bits)
    rows: u64,
    lead: u32,
    last: u32,
    // ---- a batch's start, to go back to
    p0: [u8; 64],
    v0: [u16; 16],
    name0: [u8; 64],
    tail0: [u8; 256],
    chunks0: u32,
    /// the last symbols of the block, with literals after them
    ends: [u8; BATCH + 2 * OVER],
}
// what the aligned loads and stores rest on, and `append`'s store over the byte before `tail`
const _: () = assert!(offset_of!(State, p) % 32 == 0 && offset_of!(State, v) % 32 == 0 && offset_of!(State, wide) % 32 == 0);
const _: () = assert!(offset_of!(State, tail) == offset_of!(State, name) + 64);
// `strips` reads the halves of `words`' and `some`'s pairs at 0 and 4, an order that the language does not promise
const _: () = assert!(std::mem::size_of::<(u32, u32)>() == 8 && offset_of!((u32, u32), 0) == 0 && offset_of!((u32, u32), 1) == 4);

/// The tracer's mark where a part begins, for prices by part: nothing without the feature `parts`
#[inline(always)]
fn part(_id: u32) {
    #[cfg(feature = "parts")]
    mibz2::cfe::mark(_id);
}

/// For each set of literals among eight, the places of their pairs of bytes in order
static PACK: Pack = pack();
#[repr(align(64))]
struct Pack([[u8; 16]; 256]);
const fn pack() -> Pack {
    let mut t = [[0x80u8; 16]; 256];
    let mut m = 0;
    while m < 256 {
        let (mut k, mut j) = (0, 0);
        while k < 8 {
            if m >> k & 1 == 1 {
                t[m][2 * j] = 2 * k as u8;
                t[m][2 * j + 1] = 2 * k as u8 + 1;
                j += 1;
            }
            k += 1;
        }
        m += 1;
    }
    Pack(t)
}

/// A block as the front reads it
#[derive(Clone, Copy)]
struct Block<'a> {
    syms: &'a [u8],
    seq: &'a [u8; 256],
    /// the symbol past the alphabet's
    eob: usize,
    max_len: usize,
    /// the primary row
    p: u32,
}

pub struct Dense {
    st: Box<State>,
    out: Vec<u8>,
    strips: Vec<u32>,
    cuts: Vec<[u32; 256]>,
    rows: [u32; 256],
    thin: [u32; 256],
    thick: [u32; 256],
    m: u32,
    n: usize,
    mark: u32,
    runs: usize,
    /// rows of the run before the first literal
    first: u32,
    /// the pieces of the strip that the primary row cut
    cut: Option<(u32, u32)>,
    /// decline a block that may be short of its bound and has too many literals for its rows (`try_front`'s `short`)
    short: bool,
    way: Way,
}

/// How a block is run: all but `Own` are for tests
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// as it asks for
    Own,
    /// by `plain`
    Plain,
    /// with 64 slots from the batch that starts at this symbol
    Wide(usize),
}

impl Default for Dense {
    fn default() -> Self {
        // SAFETY: every field is an integer, an array of them or a bool, and may be zero
        let st = unsafe { Box::<State>::new_zeroed().assume_init() };
        Dense {
            st,
            out: Vec::new(),
            strips: Vec::new(),
            cuts: Vec::new(),
            rows: [0; 256],
            thin: [0; 256],
            thick: [0; 256],
            m: 0,
            n: 0,
            mark: 0,
            runs: 0,
            first: 0,
            cut: None,
            short: false,
            way: Way::Own,
        }
    }
}

impl Dense {
    /// For the caller that passes `short`: a file's last block may be far under its bound
    pub fn short() -> Self {
        Dense { short: true, ..Default::default() }
    }

    /// The way of blocks that want every chunk, for every block
    pub fn plainly() -> Self {
        Dense { way: Way::Plain, ..Default::default() }
    }

    /// With 64 slots for every block, from its start or, if `later`, from its second batch
    pub fn wide(later: bool) -> Self {
        Dense { way: Way::Wide(if later { BATCH } else { 0 }), ..Default::default() }
    }
}

impl Dense {
    pub fn whole(&mut self, s: &Syms, feed: &mut Feed) -> bool {
        if !(std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt"))
            || !s.admits()
        {
            return false;
        }
        // SAFETY: the CPU has every feature this enables, and the block is admitted
        unsafe { self.attempt(s, feed) }.is_some()
    }

    /// The queues read as the shipped `ReaderOf<1008, 1024>` reads them, from the same links and cuts
    pub fn canon(&self) -> Canon {
        let ranks = (0..256)
            .map(|a| {
                let (mut v, mut c, mut e) = (Vec::new(), self.st.heads[a], 0);
                while v.len() < self.thin[a] as usize {
                    assert!(c < self.st.chunks);
                    for k in 0..CHUNK.min(self.thin[a] - v.len() as u32) {
                        while e < self.cuts.len() && self.cuts[e][a] as usize <= v.len() {
                            e += 1;
                        }
                        let at = 2 * (c * STRIDE + k) as usize;
                        v.push((e as u32) << 16 | u32::from(u16::from_le_bytes([self.out[at], self.out[at + 1]])));
                    }
                    c = self.st.next[c as usize];
                }
                v
            })
            .collect();
        Canon {
            ranks,
            strips: self.strips.clone(),
            rows: self.rows.to_vec(),
            thin: self.thin.to_vec(),
            thick: self.thick.to_vec(),
            m: self.m,
            n: self.n,
            mark: self.mark,
            runs: self.runs,
        }
    }
}

/// Where the shipped front asks for too many of something before it reads a run, from the symbols alone
impl Block<'_> {
    fn too_many_literals(&self, literals: usize) -> bool {
        literals * 100 > self.max_len * MAX_LITERALS
    }

    /// The strips that the shipped front takes, for so many literals
    fn most(&self, literals: usize) -> usize {
        if literals * DENSE_FROM >= self.max_len {
            DENSE_STRIPS
        } else {
            NARROW_STRIPS
        }
    }

    /// Literals of more than `LIMIT` rows, but for the block's last (the shipped `strip_runs`)
    #[cold]
    fn long_runs(&self) -> usize {
        let s = self.syms;
        let mut starts = (0..s.len()).filter(|&i| s[i] > 1);
        let Some(mut i) = starts.next() else { return 0 };
        let mut n = 0;
        for next in starts {
            n += usize::from(next - i > DIGITS || 1 + rows(&s[i + 1..next]) > LIMIT);
            i = next;
        }
        n
    }

    /// 64 for each word of the shipped front's bitmaps that its estimate reads: all but the last two
    fn counted(&self) -> usize {
        (self.syms.len() / 64).saturating_sub(1) * 64
    }

    /// The rows by the literals of every `step`th 64 symbols
    #[cold]
    fn estimate(&self, literals: usize, step: usize) -> usize {
        let (mut l, mut n) = (0, 0);
        for from in (0..self.counted()).step_by(64 * step) {
            for i in (from..from + 64).filter(|&i| self.syms[i] > 1) {
                let run = self.syms[i + 1..].iter().take(DIGITS).take_while(|&&s| s < 2).count();
                l += 1;
                n += 1 + rows(&self.syms[i + 1..i + 1 + run]) as usize;
            }
        }
        literals * n / l.max(1)
    }

    /// The shipped `short_of_rows`. `all`: `estimate(literals, 1)`
    fn short_of_rows(&self, literals: usize, all: impl FnOnce() -> usize) -> bool {
        let enough = |n: usize| literals * 100 <= n * MAX_LITERALS;
        4 * self.estimate(literals, 8) < 3 * self.max_len && !enough(all())
    }

    /// `estimate(literals, 1)` once the block's `n` rows are known, `first` of them of no literal
    fn estimate_from(&self, literals: usize, n: usize, first: u32) -> usize {
        let s = &self.syms[self.counted()..];
        let (mut l, mut left) = (0, 0);
        let mut i = s.iter().take_while(|&&s| s < 2).count();
        while i < s.len() {
            let run = s[i + 1..].iter().take_while(|&&s| s < 2).count();
            l += 1;
            left += 1 + rows(&s[i + 1..i + 1 + run]) as usize;
            i += 1 + run;
        }
        literals * (n - left - first as usize) / (literals - l).max(1)
    }

    /// Whether the shipped front declines the block before it reads the runs
    ///
    /// # Safety
    /// The CPU has the features.
    #[cold]
    #[inline(never)]
    unsafe fn declined(&self, short: bool) -> bool {
        let literals = count(self.syms);
        let most = self.most(literals);
        self.too_many_literals(literals)
            || self.syms.len() - literals >= 4 * most && self.long_runs() > most
            || short && self.short_of_rows(literals, || self.estimate(literals, 1))
    }
}

/// The rows of run symbols, at most `DIGITS` of them
fn rows(digits: &[u8]) -> u32 {
    digits.iter().take(DIGITS).enumerate().map(|(k, &s)| (1 + u32::from(s)) << k).sum()
}

impl Dense {
    /// The whole front: the queues, records and totals of the block in `self`. Nothing if the shipped front, or the constructor by its
    /// `OpenCells::cap`, refuses it
    ///
    /// # Safety
    /// The CPU has the features, and the block is one that `admits` takes: no byte is twice in its alphabet.
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn attempt(&mut self, s: &Syms, feed: &mut Feed) -> Option<()> {
        let mut b = Block { syms: s.bytes(), seq: s.seq(), eob: s.alphabet(), max_len: s.max_len(), p: s.orig_ptr() };
        if b.max_len > MAX_ROWS || b.syms.len() >= 1 << 24 || b.eob < 2 {
            return None;
        }
        // How many chunks there are depends on the largest block that the buffer was made for. So it grows for the blocks for
        // which the shipped front's grows, and only then is what that front asks first asked first here.
        let need = if self.short && self.out.is_empty() { ROOM } else { b.max_len + 16 + SPARE };
        if self.out.len() < need {
            feed.upto(usize::MAX);
            b.syms = feed.all();
            if b.declined(self.short) {
                return None;
            }
            self.out.resize(need, 0);
        }
        self.st.failed = self.way == Way::Plain;
        let mut found = None;
        if !self.st.failed {
            found = self.front(&b, feed);
        }
        // (whatever became of the front, the symbols are read to their end)
        feed.upto(usize::MAX);
        b.syms = feed.all();
        let b = &b;
        if found.is_none() && self.st.failed {
            found = self.plain(b);
        }
        let literals = found?;
        // ---- what the shipped front asks first, from the bitmaps
        let (n, m, strips) = (self.n, self.m, self.strips.len() / 3);
        let most = b.most(literals);
        if b.too_many_literals(literals)
            || strips > most && b.long_runs() > most
            || self.short && self.runs_short(b, literals)
        {
            return None;
        }
        // ---- what the constructor would refuse (`OpenCells::cap`)
        let class = |r: usize| (r * 64 >= n) as u32 + (r * 10 >= n) as u32 + (r * 100 >= n * 21) as u32;
        // a strip is a record, and at most one more for every `CAP` rows; the bounds nearly always agree
        let class = match (class(self.runs), class(self.runs + (n - m as usize + 1) / CAP as usize)) {
            (a, b) if a == b => a,
            _ => class(self.runs + self.more_records()),
        };
        let (cap_m, cap_strips) = match class {
            1 => (u32::MAX, usize::MAX),
            2 => (256_000.min((n as u64 * 27 / 100) as u32), DENSE_STRIPS),
            _ => return None,
        };
        (m > 0 && m <= cap_m && strips <= cap_strips).then_some(())
    }

    /// `short_of_rows` after the runs were read. Its second half is asked first, which the rows answer
    fn runs_short(&self, b: &Block, literals: usize) -> bool {
        let all = b.estimate_from(literals, self.n, self.first);
        literals * 100 > all * MAX_LITERALS && b.short_of_rows(literals, || all)
    }

    /// The records the shipped front's strips take beyond one each
    #[cold]
    fn more_records(&self) -> usize {
        let more = |w: u32| w.div_ceil(CAP) as usize - 1;
        let k: usize = self.strips.chunks_exact(3).map(|r| more(r[2] >> 8)).sum();
        // the pieces of the strip the primary row cut are one run
        let piece = |w: u32| if w > 0 { more(w) } else { 0 };
        self.cut.map_or(k, |(a, b)| k - piece(a) - piece(b) + more(a + b + 1))
    }

    /// Returns the literals. Nothing if the shipped front refuses the block, or, with `failed`, if chunks ran out.
    ///
    /// # Safety
    /// The CPU has the features; `out` has `max_len + 16 + SPARE` bytes.
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn front(&mut self, b: &Block, feed: &mut Feed) -> Option<usize> {
        let (syms, max_len, p) = (b.syms, b.max_len, b.p);
        let mut len = feed.upto(feed.first);
        let bytes = b.eob - 1;
        let alphabet = &b.seq[..bytes];
        let most = max_len * MAX_LITERALS / 100;
        let mut literals = 0;
        let in_out = (self.out.len() / (2 * STRIDE as usize)).min(CHUNKS);
        if bytes + 1 > in_out {
            self.st.failed = true;
            return None;
        }
        // room for the strips of `max_len` rows and a batch more: the rows are held to `max_len` at each batch's end
        self.strips.clear();
        // (exactly: the shipped front may have made this list a little smaller, and it would grow to twice that)
        self.strips.reserve_exact(3 * (max_len / (LIMIT as usize + 1) + 4 + BATCH / 4) + 2);
        self.cuts.clear();
        self.cut = None;
        // Every pointer into these three comes from the one here, and the fields are not named again until the block is done
        let q = self.out.as_mut_ptr();
        let sout0 = self.strips.as_mut_ptr();
        let st: *mut State = &mut *self.st;
        begin(st, b.seq, bytes, in_out as u32);
        let mut sout = sout0;
        let mut mark = NONE;
        let mut m = 0u32;

        // ---- the run before the first literal is of the list's first byte
        let open = syms[..len].iter().take(DIGITS + 2).take_while(|&&s| s < 2).count();
        if open > DIGITS {
            return None;
        }
        let first = rows(&syms[..open]);
        if first > 0 {
            if first as usize > max_len {
                return None;
            }
            if first <= LIMIT {
                m = first;
                if p < first {
                    mark = p;
                }
            } else if p >= first {
                sout = piece(st, sout, b.seq[0], 0, 0, first);
                (*st).rows = u64::from(first);
            } else {
                (m, mark) = (1, 0);
                sout = pieces(st, sout, &mut self.cut, b.seq[0], 0, 0, first, p);
                (*st).rows = u64::from(first) - 1;
            }
            for k in 0..m {
                q.add(2 * ((*st).slots[0] - LEAD + k) as usize).cast::<u16>().write_unaligned(k as u16);
            }
            (*st).slots[0] += m;
            (*st).v = std::array::from_fn(|k| k as u16 + m as u16);
        }

        // ---- the batches (none if that run is all: an alphabet of one byte has no literal)
        let mut at = if open == len { open } else { 0 };
        if at == 0 && b.eob < 3 {
            return None;
        }
        let (mut literals0, mut deep0) = (0, 0);
        while at < len {
            part(6);
            len = feed.upto(at + BATCH + OVER);
            feed.want = at + 2 * BATCH + OVER;
            part(2);
            let left = len - at;
            let sp = if left >= BATCH + OVER {
                syms.as_ptr().add(at)
            } else {
                let e = addr_of_mut!((*st).ends).cast::<u8>();
                std::ptr::copy_nonoverlapping(syms.as_ptr().add(at), e, left);
                e.add(left).write_bytes(2, BATCH + 2 * OVER - left);
                e.cast_const()
            };
            let some = left.min(BATCH);
            let words = some.div_ceil(64) * 2;
            // ---- too many literals, or by the first batches perhaps, or so many deep ranks that 64 slots cost less
            if at == 4 * BATCH && literals * syms.len() * 10 > most * at * (if feed.lane.end.is_some() { 9 } else { 12 }) && b.too_many_literals({
                len = feed.upto(usize::MAX);
                count(&syms[..len])
            }) {
                return None;
            }
            if at == SETTLED {
                (literals0, deep0) = (literals, (*st).deep);
            }
            if (*st).count == 32 {
                let deep = ((*st).deep - deep0) as usize;
                if at >= SETTLED + SAMPLE && deep * DEEP_SHARE > literals - literals0 || self.way == Way::Wide(at) {
                    widen(st, bytes);
                }
            }
            part(10);
            let all = structure(st, sp, words, b.eob)?;
            part(2);
            let mut dense = all - (32 * words - some);
            literals += dense;
            if literals > most {
                return None;
            }
            end_pairs(st, dense);
            save(st);
            part(11);
            let epochs = self.cuts.len();
            appends(st, q, &mut self.cuts, m, dense, alphabet, feed);
            part(12);
            let rows0 = (*st).rows;
            ((*st).lead, (*st).last) = ((m & !0xFFFF) + 1, (m & 0xFFFF).wrapping_sub(1));
            let from = sout;
            sout = strips(st, sp, q, sout)?;
            part(2);
            let mut m1 = reached(st, m);
            if m1 >> 16 != m >> 16 {
                lift(from, sout, m, rows0);
            }
            let row0 = u64::from(m) + rows0;
            if (row0..u64::from(m1) + (*st).rows).contains(&u64::from(p)) && !(*st).failed {
                // the strips' rows before the primary row, or the strip that holds it
                let (mut r, mut before) = (from, rows0);
                while r < sout && *r + (*r.add(2) >> 8) <= p {
                    before += u64::from(*r.add(2) >> 8);
                    r = r.add(3);
                }
                if r == sout || *r > p {
                    mark = p - before as u32;
                } else {
                    // Again, with the row as a literal of its own after the strip's: one row of the list's front
                    let k = r.offset_from(from) as usize / 3;
                    while sout > from {
                        sout = sout.sub(3);
                        let x = *sout.add(2);
                        (*st).thick[x as u8 as usize] -= 1 << 32 | u64::from(x >> 8);
                    }
                    back(st, dense);
                    ((*st).rows, (*st).last) = (rows0, (m & 0xFFFF).wrapping_sub(1));
                    let some = (*st).some;
                    let (x, bit) = strip_at(st, k);
                    let (far, off) = some[x];
                    let i = index(st, 4 * off as usize + bit as usize) + 1;
                    let pairs = addr_of_mut!((*st).pairs).cast::<u16>();
                    std::ptr::copy(pairs.add(i), pairs.add(i + 1), PRE + dense - i);
                    *pairs.add(i) = 1;
                    dense += 1;
                    end_pairs(st, dense);
                    self.cuts.truncate(epochs);
                    appends(st, q, &mut self.cuts, m, dense, alphabet, feed);
                    if (*st).failed {
                        return None;
                    }
                    m1 = reached(st, m);
                    // the strips of these sets
                    let again = |st: *mut State, sout: *mut u32, sets: &[&[(u32, u32)]]| {
                        let mut to = addr_of_mut!((*st).some).cast::<(u32, u32)>();
                        for &x in sets.iter().copied().flatten().filter(|x| x.0 != 0) {
                            *to = x;
                            to = to.add(1);
                        }
                        *to = LAST;
                        let rows = (*st).rows;
                        let end = strips(st, sp, q, sout)?;
                        if m1 >> 16 != m >> 16 {
                            lift(sout, end, m, rows);
                        }
                        Some(end)
                    };
                    let below = (1 << bit) - 1;
                    sout = again(st, sout, &[&some[..x], &[(far & below, off)]])?;
                    let rows = (*st).rows as u32;
                    again(st, sout, &[&[(1 << bit, off)]])?;
                    let (from, count, w, a) = (*sout, *sout.add(1), *sout.add(2) >> 8, *sout.add(2) as u8);
                    debug_assert!(from <= p && p < from + w);
                    mark = from - rows;
                    (*st).thick[usize::from(a)] -= 1 << 32 | u64::from(w);
                    (*st).rows -= 1;
                    sout = pieces(st, sout, &mut self.cut, a, from, count, w, p);
                    // (the literals after it have moved on by one)
                    for k in 0..words {
                        (*st).words[k].1 += 1;
                    }
                    let rest = some[x + 1..].iter().position(|&x| x == LAST).unwrap();
                    sout = again(st, sout, &[&[(far & !below & !(1 << bit), off)], &some[x + 1..x + 1 + rest]])?;
                }
            }
            // (more strips than any construction takes: `long_runs` would say so at the end)
            let many = sout.offset_from(sout0) as usize > 3 * (NARROW_STRIPS + 4);
            if (*st).failed || many || u64::from(m1) + (*st).rows > max_len as u64 {
                return None;
            }
            m = m1;
            at += some;
        }

        let n = m as usize + (*st).rows as usize;
        if n > max_len || p as usize >= n {
            return None;
        }
        self.strips.set_len(sout.offset_from(sout0) as usize);
        self.thin = [0; 256];
        lengths(st, alphabet, &mut self.thin);
        for a in 0..256 {
            (*st).heads[a] |= if self.thin[a] == 0 { NONE } else { 0 };
        }
        self.totals();
        (self.m, self.n, self.mark, self.first) = (m, n, mark, first);
        self.runs = literals + usize::from(first > 0);
        Some(literals)
    }

    /// `thick` and `rows`
    fn totals(&mut self) {
        for a in 0..256 {
            let t = self.st.thick[a];
            self.thick[a] = (t >> 32) as u32;
            self.rows[a] = self.thin[a] + t as u32;
        }
    }

    /// The same, a symbol at a time, when chunks have run out: a byte takes its first at its first retained row, and no
    /// chunk is left out, so that a block is refused for want of one only if the shipped front refuses it
    ///
    /// # Safety
    /// None but for the calls: every access is by a checked index, or to an array on this frame.
    #[cold]
    #[inline(never)]
    unsafe fn plain(&mut self, b: &Block) -> Option<usize> {
        let (syms, max_len, p) = (b.syms, b.max_len, b.p);
        let st: *mut State = &mut *self.st;
        let in_out = (self.out.len() / (2 * STRIDE as usize)).min(CHUNKS) as u32;
        ((*st).heads, (*st).tails, (*st).thick, (*st).chunks) = ([NONE; 256], [NONE; 256], [0; 256], 0);
        self.strips.clear();
        self.cuts.clear();
        (self.cut, self.thin, self.first) = (None, [0; 256], 0);
        let (mut m, mut n, mut runs, mut mark) = (0u32, 0u32, 0, NONE);
        let mut list = *b.seq;
        let (mut i, mut literals) = (0, 0);
        loop {
            let a = usize::from(list[0]);
            let digits = syms[i..].iter().take(DIGITS + 1).take_while(|&&s| s < 2).count();
            if digits > DIGITS {
                return None;
            }
            let w = rows(&syms[i..i + digits]) + u32::from(literals > 0);
            if literals == 0 {
                self.first = w;
            }
            i += digits;
            if n as usize + w as usize > max_len {
                return None;
            }
            runs += usize::from(w > 0);
            let holds = p.wrapping_sub(n) < w;
            if holds {
                mark = m + if w > LIMIT { 0 } else { p - n };
            }
            let kept = if w <= LIMIT { w } else { u32::from(holds) };
            if w > LIMIT {
                let mut r = [0; 6];
                // (two records at most)
                let end = if holds {
                    pieces(st, r.as_mut_ptr(), &mut self.cut, a as u8, n, self.thin[a], w, p)
                } else {
                    piece(st, r.as_mut_ptr(), a as u8, n, self.thin[a], w)
                };
                self.strips.extend(&r[..end.offset_from(r.as_ptr()) as usize]);
            }
            for _ in 0..kept {
                let k = self.thin[a] % CHUNK;
                if k == 0 {
                    if (*st).chunks == in_out {
                        return None;
                    }
                    let id = (*st).chunks;
                    (*st).chunks += 1;
                    match (*st).tails[a] {
                        NONE => (*st).heads[a] = id,
                        t => (*st).next[t as usize] = id,
                    }
                    ((*st).tails[a], (*st).next[id as usize]) = (id, NONE);
                }
                let at = 2 * ((*st).tails[a] * STRIDE + k) as usize;
                self.out[at..at + 2].copy_from_slice(&(m as u16).to_le_bytes());
                self.thin[a] += 1;
                m += 1;
                if m % (1 << 16) == 0 {
                    self.cuts.push(self.thin);
                }
            }
            n += w;
            if i == syms.len() {
                break;
            }
            let r = usize::from(syms[i]) - 1;
            if r + 1 >= b.eob {
                return None;
            }
            i += 1;
            literals += 1;
            list[..=r].rotate_right(1);
        }
        if p >= n {
            return None;
        }
        self.totals();
        (self.m, self.n, self.mark, self.runs) = (m, n as usize, mark, runs);
        Some(literals)
    }
}

/// The records of the strip of `w` rows from `x` that holds the primary row, which is not in them
///
/// # Safety
/// `out` has room for two records.
#[cold]
unsafe fn pieces(st: *mut State, mut out: *mut u32, cut: &mut Option<(u32, u32)>, a: u8, x: u32, count: u32, w: u32, p: u32) -> *mut u32 {
    let (one, two) = (p - x, x + w - p - 1);
    *cut = Some((one, two));
    if one > 0 {
        out = piece(st, out, a, x, count, one);
    }
    if two > 0 {
        out = piece(st, out, a, p + 1, count + 1, two);
    }
    out
}

/// A batch's appends, those of its `n` literals after `m` retained rows. In two parts if they reach a multiple of 2^16: every
/// queue's length there is a row of `cuts`
///
/// # Safety
/// As `append`.
#[inline]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn appends(st: *mut State, q: *mut u8, cuts: &mut Vec<[u32; 256]>, m: u32, n: usize, alphabet: &[u8], feed: &mut Feed) {
    let few = (*st).count == 32;
    let mut run = move |from, n| if few { both::<32>(st, q, from, n, feed) } else { both::<64>(st, q, from, n, feed) };
    let left = (1 << 16) - (m & 0xFFFF);
    let mut from = 0;
    if left as usize <= LIMIT as usize * n {
        if let Some((k, over)) = crossing(st, n, left) {
            let next = addr_of_mut!((*st).pairs).cast::<u16>().add(PRE + k).cast::<[u16; TURN]>();
            let kept = next.replace([0; TURN]);
            run(0, k);
            next.write(kept);
            let mut row = [0; 256];
            lengths(st, alphabet, &mut row);
            // (that literal's rows past the multiple. Wrapping: a block out of chunks has no lengths, and is refused)
            let a = usize::from((*st).owner[((*st).log[PRE + k - 1] / STRIDE) as usize]);
            row[a] = row[a].wrapping_sub(over);
            cuts.push(row);
            from = k;
        }
    }
    run(from, n);
}

/// Literals of no width at the list's front, which change nothing, to the end of the append loop's last turn
///
/// # Safety
/// `dense` is at most `BATCH + 1`: they end inside `PAST`.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn end_pairs(st: *mut State, dense: usize) {
    const { assert!(TURN <= 32) };
    let p = addr_of_mut!((*st).pairs).cast::<u16>().add(PRE + dense);
    _mm256_storeu_si256(p.cast(), _mm256_setzero_si256());
    _mm256_storeu_si256(p.add(16).cast(), _mm256_setzero_si256());
}

/// The retained rows after a batch, from those before it: a batch retains at most 16 for each symbol
///
/// # Safety
/// `st` is a block's state.
unsafe fn reached(st: *const State, m: u32) -> u32 {
    const { assert!(LIMIT as usize * (BATCH + 1) < 1 << 16) };
    m + u32::from((*st).v[0].wrapping_sub(m as u16))
}

/// The literals
///
/// # Safety
/// The CPU has the features.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn count(s: &[u8]) -> usize {
    let (one, zero) = (_mm256_set1_epi8(1), _mm256_setzero_si256());
    let mut digits = zero;
    let whole = s.len() / 128 * 128;
    // SAFETY (of the reads): `whole` is within the slice, and every step reads 128 bytes from a multiple of 128
    let (mut p, end) = (s.as_ptr(), s.as_ptr().add(whole));
    while p < end {
        let stop = p.add(128 * 60).min(end);
        let mut few = zero;
        while p < stop {
            for k in 0..4 {
                let m = p.add(32 * k).cast();
                let x = _mm256_min_epu8(one, _mm256_loadu_si256(m));
                few = _mm256_sub_epi8(few, _mm256_cmpeq_epi8(x, _mm256_loadu_si256(m)));
            }
            p = p.add(128);
        }
        digits = _mm256_add_epi64(digits, _mm256_sad_epu8(few, zero));
    }
    let d: [u64; 4] = std::mem::transmute(digits);
    s.len() - d.iter().sum::<u64>() as usize - s[whole..].iter().filter(|&&x| x < 2).count()
}

/// Every byte of the alphabet takes a chunk at once, so that an append always has a place and a cursor always names
/// its byte. The buffer's first chunk is left out: no logged cursor is 0, and `strips` reads the rank before one.
///
/// # Safety
/// `bytes`, the alphabet's size, is under `in_out`, which is at most `CHUNKS`. The first `bytes` of `seq` differ (`admits`), or two
/// slots would share a queue.
unsafe fn begin(st: *mut State, seq: &[u8; 256], bytes: usize, in_out: u32) {
    let s = &mut *st;
    s.p = std::array::from_fn(|k| k as u8);
    s.v = std::array::from_fn(|k| k as u16);
    s.in_out = in_out;
    s.failed = false;
    s.heads = [NONE; 256];
    s.tails = [NONE; 256];
    s.thick = [0; 256];
    (s.rows, s.lead, s.last) = (0, 0, 0);
    s.pairs[PRE - 1] = 0;
    s.log[PRE - 1] = STRIDE;
    // (the slots past a small alphabet are never matched: `structure` has shown that no rank reaches them)
    s.slots = [STRIDE + LEAD; 72];
    (s.count, s.deep) = (32, 0);
    s.slots[32] = STRIDE - 1;
    for (k, &a) in seq[..bytes].iter().enumerate() {
        let id = k as u32 + 1;
        let cursor = id * STRIDE + LEAD;
        if k < 32 {
            s.slots[k] = cursor;
        }
        s.by[usize::from(a)] = cursor;
        s.owner[id as usize] = a;
        s.base[id as usize] = cursor.wrapping_neg();
        s.next[id as usize] = NONE;
        s.before[id as usize] = NONE;
        s.heads[usize::from(a)] = id;
        s.tails[usize::from(a)] = id;
    }
    s.name.copy_from_slice(&seq[..64]);
    s.tail[..224].copy_from_slice(&seq[32..]);
    s.held = bytes.min(32);
    s.chunks = bytes as u32 + 1;
}

/// A strip's record, written by hand
///
/// # Safety
/// `out` has room for it.
unsafe fn piece(st: *mut State, out: *mut u32, a: u8, from: u32, count: u32, w: u32) -> *mut u32 {
    *out = from;
    *out.add(1) = count;
    *out.add(2) = w << 8 | u32::from(a);
    (*st).thick[usize::from(a)] += 1 << 32 | u64::from(w);
    out.add(3)
}

#[cfg(any(miri, feature = "portable"))]
fn opaque(x: *const u8) -> *const u8 {
    x
}

/// `x`, which the compiler cannot see through: a constant stays in its register and a pointer is not made an index
#[cfg(not(any(miri, feature = "portable")))]
#[inline(always)]
fn opaque(mut x: *const u8) -> *const u8 {
    // SAFETY: nothing is done
    unsafe { asm!("/* {0} */", inout(reg) x, options(pure, nomem, nostack, preserves_flags)) };
    x
}

/// Ranks and widths of the literals among `32 * words` symbols, to `pairs`, and the sets that the strip pass reads, to `words` and
/// `some`. Returns the literals; nothing if a symbol is past the alphabet's last, so that every rank left is under its size.
///
/// # Safety
/// `s` is readable for `32 * words + OVER` bytes; `words <= WORDS`. (Then there are at most `BATCH` pairs, and a store of 16
/// bytes for the last of them ends within `PAST`.)
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn structure(st: *mut State, mut s: *const u8, words: usize, eob: usize) -> Option<usize> {
    macro_rules! lanes {
        ($($x:expr),*) => {
            _mm256_broadcastsi128_si256(_mm_setr_epi8($($x),*))
        };
    }
    let two = _mm256_set1_epi8(2);
    // by two symbols of 0 (one row), 1 (two) or 2 (a literal): the first in bits 0-1, the next in bits 2-3
    let near = lanes!(4, 5, 1, 0, 6, 7, 1, 0, 2, 3, 1, 0, 0, 0, 0, 0);
    let both = lanes!(-1, -1, 0, 0, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    let next = lanes!(12, 16, 0, 0, 20, 24, 0, 0, 4, 8, 0, 0, 0, 0, 0, 0);
    let limit = _mm256_set1_epi8(29);
    let less = _mm256_set1_epi8(-1);
    let mut top = _mm256_setzero_si256();
    macro_rules! code {
        ($k:expr) => {{
            let c = _mm256_min_epu8(two, _mm256_loadu_si256(s.add($k).cast()));
            let d = _mm256_min_epu8(two, _mm256_loadu_si256(s.add($k + 1).cast()));
            _mm256_or_si256(c, _mm256_slli_epi16::<2>(d))
        }};
    }
    let pairs = addr_of_mut!((*st).pairs).cast::<u16>();
    let to = addr_of_mut!((*st).words).cast::<u8>();
    let some = addr_of_mut!((*st).some).cast::<(u32, u32)>();
    let mut held = 0;
    let mut n = PRE;
    let mut c = code!(0);
    let mut off = 0;
    while off < 8 * words {
        let c2 = code!(32);
        let mid = _mm256_permute2x128_si256::<0x21>(c, c2);
        let one = _mm256_alignr_epi8::<1>(mid, c);
        let three = _mm256_alignr_epi8::<3>(mid, c);
        let w = _mm256_add_epi8(
            _mm256_shuffle_epi8(near, one),
            _mm256_and_si256(_mm256_shuffle_epi8(both, one), _mm256_shuffle_epi8(next, three)),
        );
        // over 16 rows, or 16 and a fifth run symbol
        let most = _mm256_avg_epu8(_mm256_min_epu8(two, _mm256_loadu_si256(s.add(5).cast())), limit);
        let strip = _mm256_cmpgt_epi8(w, most);
        let w = _mm256_andnot_si256(strip, w);
        top = _mm256_max_epu8(top, _mm256_loadu_si256(s.cast()));
        let r = _mm256_add_epi8(less, _mm256_loadu_si256(s.cast()));
        // (a literal's own bits are 2)
        let m = _mm256_movemask_epi8(_mm256_slli_epi16::<6>(c)) as u32;
        let far = _mm256_movemask_epi8(strip) as u32 & m;
        *some.add(held) = (far, off as u32);
        held += usize::from(far != 0);
        let (lo, hi) = (_mm256_unpacklo_epi8(w, r), _mm256_unpackhi_epi8(w, r));
        // (a mask's byte times 16; `rorx` keeps the mask where a shift would copy it first)
        macro_rules! row {
            ($by:literal) => {{
                #[cfg(any(miri, feature = "portable"))]
                let x = m.rotate_right($by);
                #[cfg(not(any(miri, feature = "portable")))]
                let x: u32;
                #[cfg(not(any(miri, feature = "portable")))]
                asm!(concat!("rorx {0:e}, {1:e}, ", $by), out(reg) x, in(reg) m, options(pure, nomem, nostack, preserves_flags));
                (x & 0xFF0) as usize
            }};
        }
        let t = PACK.0.as_ptr() as *const u8;
        let (a, b, c_, d) = (row!(28), row!(4), row!(12), row!(20));
        let two_rows = |x: usize, y: usize| {
            _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_load_si128(t.add(x).cast())), _mm_load_si128(t.add(y).cast()))
        };
        let lo = _mm256_shuffle_epi8(lo, two_rows(a, c_));
        let hi = _mm256_shuffle_epi8(hi, two_rows(b, d));
        _mm_storeu_si128(pairs.add(n).cast(), _mm256_castsi256_si128(lo));
        n += a.count_ones() as usize;
        _mm_storeu_si128(pairs.add(n).cast(), _mm256_castsi256_si128(hi));
        n += b.count_ones() as usize;
        _mm_storeu_si128(pairs.add(n).cast(), _mm256_extracti128_si256::<1>(lo));
        n += c_.count_ones() as usize;
        _mm_storeu_si128(pairs.add(n).cast(), _mm256_extracti128_si256::<1>(hi));
        n += d.count_ones() as usize;
        *to.add(off).cast::<(u32, u32)>() = (m, n as u32);
        c = c2;
        s = opaque(s.add(32));
        off += 8;
    }
    *some.add(held) = LAST;
    // (`eob` is at most 257, and a symbol a byte)
    let past = _mm256_cmpeq_epi8(top, _mm256_max_epu8(top, _mm256_set1_epi8(eob.min(255) as u8 as i8)));
    if _mm256_movemask_epi8(past) != 0 && eob < 256 {
        return None;
    }
    Some(n - PRE)
}

/// Strip `k` of the batch: its entry of `some` and its bit there
///
/// # Safety
/// `some` holds more than `k` strips.
#[cold]
unsafe fn strip_at(st: *const State, mut k: usize) -> (usize, u32) {
    let mut e = 0;
    loop {
        let mut far = (*st).some[e].0;
        while far != 0 {
            if k == 0 {
                return (e, far.trailing_zeros());
            }
            far &= far - 1;
            k -= 1;
        }
        e += 1;
    }
}

/// The index of the literal at a symbol's place, with `PRE`
///
/// # Safety
/// `words` is of this batch, and the place in it.
#[inline(always)]
unsafe fn index(st: *const State, at: usize) -> usize {
    let (lit, end) = (*st).words[at >> 5];
    (end - (lit >> (at & 31)).count_ones()) as usize
}

/// Remember the batch's start
///
/// # Safety
/// `st` is a block's state between two batches.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn save(st: *mut State) {
    let s = &mut *st;
    (s.p0, s.v0, s.name0, s.tail0) = (s.p, s.v, s.name, s.tail);
    s.chunks0 = s.chunks;
}

/// Go back to it, from the log of the batch's `n` literals
///
/// # Safety
/// Between `save` and this the batch was appended, and had every chunk it asked for.
#[cold]
#[inline(never)]
unsafe fn back(st: *mut State, n: usize) {
    let s = &mut *st;
    for k in 0..s.held {
        s.by[usize::from(s.name[k])] = s.slots[k];
    }
    for i in (PRE..PRE + n).rev() {
        let (w, c) = (s.pairs[i] & 0xFF, s.log[i]);
        let id = c / STRIDE;
        let (start, mut to) = (id * STRIDE + LEAD, c - u32::from(w));
        if id >= s.chunks0 && to <= start {
            // the literal that took the chunk: its first ranks filled the one before
            to = s.before[id as usize] * STRIDE + STRIDE - 1 - (start - to);
        }
        s.by[usize::from(s.owner[id as usize])] = to;
    }
    (s.p, s.v, s.name, s.tail) = (s.p0, s.v0, s.name0, s.tail0);
    for k in 0..s.held {
        s.slots[k] = s.by[usize::from(s.name[k])];
    }
    while s.chunks > s.chunks0 {
        s.chunks -= 1;
        let id = s.chunks as usize;
        release(s, id);
    }
}

/// Take chunk `id`, the last its byte took, from it
fn release(s: &mut State, id: usize) {
    let (a, b) = (usize::from(s.owner[id]), s.before[id]);
    s.tails[a] = b;
    s.next[b as usize] = NONE;
}

/// The batch's appends: its literals `from..n`. `SLOTS`: `count`, 32 or 64.
///
/// # Safety
/// - `q` starts `2 * STRIDE * in_out` bytes that nothing else uses.
/// - Every rank of the pairs from `PRE` is under the alphabet's size (`structure`), so it is the position of a slot in use
///   or of an entry of `tail` in use. The pairs to `PRE + n` are followed by `TURN` of rank and width 0, so a turn that starts at
///   any literal reads pairs of the batch or of those, which change nothing and never carry.
/// - `P` over the slots in use is a permutation of the first list positions. So a rank under `SLOTS` finds one slot, and after the
///   list step of one that is not, one slot stands at `SLOTS`.
/// - A slot's cursor less `LEAD` is at most `CHUNK` ranks into a chunk its byte owns, so 16 ranks stored there end
///   inside it. It moves only by a width that fits, the carry being the test, or by `grow`. The cursor that a rank
///   of no slot reads is at the same place of the buffer's first chunk, which no byte owns.
#[cfg(not(any(miri, feature = "portable")))]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn append<const SLOTS: usize>(st: *mut State, q: *mut u8, from: usize, n: usize) {
    const { assert!(SLOTS == 32 || SLOTS == 64) };
    let at = addr_of_mut!((*st).p).cast::<__m256i>();
    let (mut p, mut p1) = (_mm256_load_si256(at), _mm256_load_si256(at.add(1)));
    let mut v = _mm256_load_si256(addr_of!((*st).v).cast());
    let slots = addr_of_mut!((*st).slots).cast::<u32>();
    let wide = addr_of_mut!((*st).wide).cast::<u32>().wrapping_sub(TURN);
    let mut pp = addr_of!((*st).pairs).cast::<u16>().add(PRE + from);
    let mut lp = addr_of_mut!((*st).log).cast::<u32>().wrapping_add(PRE + from).wrapping_sub(TURN);
    let end = pp.add(n - from);
    let to = q.wrapping_sub(2 * LEAD as usize);
    // The registers, named so that the hot loops' branches can be kept off the borders of 32 bytes of code (there some processors
    // read them slowly). A literal is 64 bytes of code, or 96 with 64 slots:
    //     r9   the turn's pairs           ymm0 (, ymm4)  `P`
    //     r10  the end of the pairs       ymm1           the next 16 ranks
    //     rcx  the turn's log, less 64    ymm2, ymm3     spare; a literal's rank, its slot
    //     rdi  `wide`, less 64            rdx, rax       a literal's slot, its cursor
    //     rsi  `slots`                    r11            the literal at which the loop is left
    //     r8   the buffer, less `LEAD`    r12 to r15     spare
    // Literal `i` of a turn. Its list step is over before the carry is tested, and nothing after the test is done.
    macro_rules! literal {
        ($i:literal, $name:literal, $at:literal) => {
            concat!(
                "vpbroadcastb ymm2, byte ptr [r9 + 2*", $i, " + 1]\n",
                "vpcmpeqb ymm3, ymm0, ymm2\n",
                "vpcmpgtb ymm2, ymm2, ymm0\n",
                "vpsubb ymm0, ymm0, ymm2\n",
                "vpandn ymm0, ymm3, ymm0\n",
                "vpmovmskb edx, ymm3\n",
                "tzcnt edx, edx\n",
                "mov eax, dword ptr [rsi + 4*rdx]\n",
                "vmovdqu ymmword ptr [r8 + 2*rax], ymm1\n",
                "add al, byte ptr [rdi + ", $at, "]\n",
                "jc 7", $name, "f\n",
                "6", $name, ":\n",
                "vpbroadcastd ymm2, dword ptr [rdi + ", $at, "]\n",
                "vpaddw ymm1, ymm1, ymm2\n",
                "mov dword ptr [rsi + 4*rdx], eax\n",
                "mov dword ptr [rcx + 4*", $i, " + 64], eax\n",
            )
        };
    }
    // A carry: a quarter of a chunk is full, and the next begins; or the chunk is, or the literal has no slot
    macro_rules! full {
        ($i:literal, $name:literal, $at:literal) => {
            concat!(
                ".p2align 5\n",
                "7", $name, ":\n",
                "add eax, 256\n",
                "test eax, 768\n",
                "jnz 6", $name, "b\n",
                "mov r11d, ", $i, "\n",
                "mov r12d, ", $at, "\n",
                ".nops 4\n",
                "call 91f\n",
                "jnc 6", $name, "b\n",
                "jmp 90f\n",
            )
        };
    }
    // The same with two registers of 32 slots. (The longer forms of two instructions make it 96 bytes)
    macro_rules! literal64 {
        ($i:literal, $name:literal, $at:literal) => {
            concat!(
                "vpbroadcastb ymm2, byte ptr [r9 + 2*", $i, " + 1]\n",
                "{{vex3}} vpcmpeqb ymm3, ymm0, ymm2\n",
                "vpcmpeqb ymm5, ymm4, ymm2\n",
                "vpcmpgtb ymm6, ymm2, ymm4\n",
                "vpcmpgtb ymm2, ymm2, ymm0\n",
                "vpsubb ymm0, ymm0, ymm2\n",
                "vpsubb ymm4, ymm4, ymm6\n",
                "vpandn ymm0, ymm3, ymm0\n",
                "vpandn ymm4, ymm5, ymm4\n",
                "vpmovmskb r12d, ymm5\n",
                "vpmovmskb edx, ymm3\n",
                "shl r12, 32\n",
                "or rdx, r12\n",
                "tzcnt rdx, rdx\n",
                "mov eax, dword ptr [rsi + 4*rdx]\n",
                "vmovdqu ymmword ptr [r8 + 2*rax], ymm1\n",
                "add al, byte ptr [rdi + ", $at, "]\n",
                "jc 7", $name, "f\n",
                "6", $name, ":\n",
                "vpbroadcastd ymm2, dword ptr [rdi + ", $at, "]\n",
                "vpaddw ymm1, ymm1, ymm2\n",
                "mov dword ptr [rsi + 4*rdx], eax\n",
                "{{disp32}} mov dword ptr [rcx + 4*", $i, " + 64], eax\n",
            )
        };
    }
    // (without the call: a rank past 64 slots is rare)
    macro_rules! full64 {
        ($i:literal, $name:literal) => {
            concat!(
                ".p2align 5\n",
                "7", $name, ":\n",
                "add eax, 256\n",
                "test eax, 768\n",
                "jnz 6", $name, "b\n",
                "mov r11d, ", $i, "\n",
                "jmp 90f\n",
            )
        };
    }
    while pp < end {
        let (k, i): (usize, usize);
        // leaves with `i` 16 at the end of the pairs, else with the literal that has no slot or no room, half done
        if SLOTS == 32 {
            asm!(
                ".p2align 5",
                ".nops 4",
                "20:",
                "vpand ymm2, {both}, ymmword ptr [r9]",
                "vpmaddubsw ymm2, ymm2, {ones}",
                "vpunpcklwd ymm3, ymm2, ymm2",
                "vmovdqa ymmword ptr [rdi + 64], ymm3",
                "vpunpckhwd ymm2, ymm2, ymm2",
                "vmovdqa ymmword ptr [rdi + 96], ymm2",
                literal!("0", "0", "64 + 0"),
                literal!("1", "1", "64 + 4"),
                literal!("2", "2", "64 + 8"),
                literal!("3", "3", "64 + 12"),
                literal!("4", "4", "64 + 32"),
                literal!("5", "5", "64 + 36"),
                literal!("6", "6", "64 + 40"),
                literal!("7", "7", "64 + 44"),
                literal!("8", "8", "64 + 16"),
                literal!("9", "9", "64 + 20"),
                literal!("10", "10", "64 + 24"),
                literal!("11", "11", "64 + 28"),
                literal!("12", "12", "64 + 48"),
                literal!("13", "13", "64 + 52"),
                literal!("14", "14", "64 + 56"),
                literal!("15", "15", "64 + 60"),
                "add r9, 32",
                "add rcx, 64",
                "cmp r9, r10",
                "jb 20b",
                "mov r11d, 16",
                "jmp 90f",
                full!("0", "0", "64 + 0"),
                full!("1", "1", "64 + 4"),
                full!("2", "2", "64 + 8"),
                full!("3", "3", "64 + 12"),
                full!("4", "4", "64 + 32"),
                full!("5", "5", "64 + 36"),
                full!("6", "6", "64 + 40"),
                full!("7", "7", "64 + 44"),
                full!("8", "8", "64 + 16"),
                full!("9", "9", "64 + 20"),
                full!("10", "10", "64 + 24"),
                full!("11", "11", "64 + 28"),
                full!("12", "12", "64 + 48"),
                full!("13", "13", "64 + 52"),
                full!("14", "14", "64 + 56"),
                full!("15", "15", "64 + 60"),
                // A rank of 32 to 95 with room: its byte takes the slot whose byte has passed the last place. The tail moves on by
                // one, up to where that byte was. Returns without a carry when the literal is appended, as far as `6..` has it; else
                // with one, and `k` is under 32 if its slot is known and its chunk is full
                ".p2align 5",
                "91:",
                "movzx r13d, byte ptr [r9 + 2*r11 + 1]",
                "cmp edx, 32",
                "jb 92f",
                "cmp r13d, 96",
                "jae 92f",
                "cmp r13d, 64",
                "adc dword ptr [rsi + {deep}], 0",
                "vpcmpeqb ymm3, ymm0, {c32}",
                "vpandn ymm0, ymm3, ymm0",
                "vpmovmskb edx, ymm3",
                "tzcnt edx, edx",
                "vpbroadcastb ymm2, byte ptr [r9 + 2*r11 + 1]",
                "vmovdqu {a0}, ymmword ptr [rsi + {tail} - 1]",
                "vmovdqu {a1}, ymmword ptr [rsi + {tail} + 31]",
                "vpsubb ymm3, ymm2, {k1}",
                "vpblendvb {a0}, {a0}, ymmword ptr [rsi + {tail}], ymm3",
                "vpsubb ymm3, ymm3, {c32}",
                "vpblendvb {a1}, {a1}, ymmword ptr [rsi + {tail} + 32], ymm3",
                "movzx r13d, byte ptr [rsi + r13 + {tail} - 32]",
                "movzx r14d, byte ptr [rsi + rdx + {name}]",
                "vmovdqu ymmword ptr [rsi + {tail}], {a0}",
                "vmovdqu ymmword ptr [rsi + {tail} + 32], {a1}",
                "mov byte ptr [rsi + {tail}], r14b",
                "mov byte ptr [rsi + rdx + {name}], r13b",
                "mov r15d, dword ptr [rsi + 4*rdx]",
                "mov eax, dword ptr [rsi + 4*r13 + {by}]",
                "mov dword ptr [rsi + 4*r14 + {by}], r15d",
                "vmovdqu ymmword ptr [r8 + 2*rax], ymm1",
                "movzx r13d, byte ptr [r9 + 2*r11]",
                "imul r14d, r13d, 65537",
                "mov dword ptr [rdi + r12], r14d",
                "add al, r13b",
                "jc 93f",
                "ret",
                "93:",
                "add eax, 256",
                "test eax, 768",
                "jz 94f",
                "ret",
                // its chunk is full: as one of a slot, from the cursor before
                "94:",
                "sub eax, r13d",
                "mov dword ptr [rsi + 4*rdx], eax",
                "92:",
                "stc",
                "ret",
                "90:",
                inout("r9") pp,
                inout("rcx") lp,
                inout("ymm0") p,
                inout("ymm1") v,
                out("rdx") k,
                out("rax") _,
                out("r11") i,
                out("ymm2") _,
                out("ymm3") _,
                in("rsi") slots,
                in("rdi") wide,
                in("r8") to,
                in("r10") end,
                out("r12") _,
                out("r13") _,
                out("r14") _,
                out("r15") _,
                both = in(ymm_reg) _mm256_set1_epi16(0xE0FFu16 as i16),
                ones = in(ymm_reg) _mm256_set1_epi8(1),
                a0 = out(ymm_reg) _, a1 = out(ymm_reg) _,
                c32 = in(ymm_reg) _mm256_set1_epi8(32),
                k1 = in(ymm_reg) _mm256_setr_epi8(32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63),
                tail = const offset_of!(State, tail) as isize - offset_of!(State, slots) as isize,
                name = const offset_of!(State, name) as isize - offset_of!(State, slots) as isize,
                by = const offset_of!(State, by) as isize - offset_of!(State, slots) as isize,
                deep = const offset_of!(State, deep) as isize - offset_of!(State, slots) as isize,
            );
        } else {
            asm!(
                ".p2align 5",
                ".nops 4",
                "20:",
                "vpand ymm2, {both}, ymmword ptr [r9]",
                "vpmaddubsw ymm2, ymm2, {ones}",
                "vpunpcklwd ymm3, ymm2, ymm2",
                "vmovdqa ymmword ptr [rdi + 64], ymm3",
                "vpunpckhwd ymm2, ymm2, ymm2",
                "vmovdqa ymmword ptr [rdi + 96], ymm2",
                literal64!("0", "0", "64 + 0"),
                literal64!("1", "1", "64 + 4"),
                literal64!("2", "2", "64 + 8"),
                literal64!("3", "3", "64 + 12"),
                literal64!("4", "4", "64 + 32"),
                literal64!("5", "5", "64 + 36"),
                literal64!("6", "6", "64 + 40"),
                literal64!("7", "7", "64 + 44"),
                literal64!("8", "8", "64 + 16"),
                literal64!("9", "9", "64 + 20"),
                literal64!("10", "10", "64 + 24"),
                literal64!("11", "11", "64 + 28"),
                literal64!("12", "12", "64 + 48"),
                literal64!("13", "13", "64 + 52"),
                literal64!("14", "14", "64 + 56"),
                literal64!("15", "15", "64 + 60"),
                "add r9, 32",
                "add rcx, 64",
                "cmp r9, r10",
                "jb 20b",
                "mov r11d, 16",
                "jmp 90f",
                full64!("0", "0"),
                full64!("1", "1"),
                full64!("2", "2"),
                full64!("3", "3"),
                full64!("4", "4"),
                full64!("5", "5"),
                full64!("6", "6"),
                full64!("7", "7"),
                full64!("8", "8"),
                full64!("9", "9"),
                full64!("10", "10"),
                full64!("11", "11"),
                full64!("12", "12"),
                full64!("13", "13"),
                full64!("14", "14"),
                full64!("15", "15"),
                "90:",
                inout("r9") pp,
                inout("rcx") lp,
                inout("ymm0") p,
                inout("ymm1") v,
                inout("ymm4") p1,
                out("rdx") k,
                out("rax") _,
                out("r11") i,
                out("r12") _,
                out("ymm2") _,
                out("ymm3") _,
                out("ymm5") _,
                out("ymm6") _,
                in("rsi") slots,
                in("rdi") wide,
                in("r8") to,
                in("r10") end,
                both = in(ymm_reg) _mm256_set1_epi16(0xC0FFu16 as i16),
                ones = in(ymm_reg) _mm256_set1_epi8(1),
                options(nostack),
            );
        }
        if i == TURN {
            break;
        }
        pp = pp.add(i);
        lp = lp.wrapping_add(i);
        let (w, r) = (u32::from(*pp & 0xFF), usize::from(*pp >> 8));
        let mut slot = k;
        let mut full = true;
        if k >= SLOTS {
            // Every slot has gone one place down the list, unless the rank is a negative byte; the one now past the last
            // place gives its slot to the literal's byte
            let rank = _mm256_set1_epi8(r as i8);
            let less = _mm256_cmpgt_epi8(_mm256_setzero_si256(), rank);
            (p, p1) = (_mm256_sub_epi8(p, less), _mm256_sub_epi8(p1, less));
            let past = _mm256_set1_epi8(SLOTS as i8);
            let e = _mm256_cmpeq_epi8(p, past);
            p = _mm256_andnot_si256(e, p);
            slot = (_mm256_movemask_epi8(e) as u32).trailing_zeros() as usize;
            if SLOTS == 64 {
                let e = _mm256_cmpeq_epi8(p1, past);
                p1 = _mm256_andnot_si256(e, p1);
                if slot == 32 {
                    slot += (_mm256_movemask_epi8(e) as u32).trailing_zeros() as usize;
                }
            }
            enter::<SLOTS>(st, slot, r);
            let c = *slots.add(slot);
            _mm256_storeu_si256(q.add(2 * (c - LEAD) as usize).cast(), v);
            full = (c & (STRIDE - 1)) + w >= STRIDE;
            if !full {
                *slots.add(slot) = c + w;
                *lp.wrapping_add(TURN) = c + w;
            }
        }
        if full {
            *lp.wrapping_add(TURN) = grow(st, q, slot, w, &v);
        }
        v = _mm256_add_epi16(v, _mm256_set1_epi16(w as i16));
        pp = pp.add(1);
        lp = lp.wrapping_add(1);
    }
    _mm256_store_si256(at, p);
    if SLOTS == 64 {
        _mm256_store_si256(at.add(1), p1);
    }
    _mm256_store_si256(addr_of_mut!((*st).v).cast(), v);
}

/// The same without assembly
///
/// # Safety
/// The same.
#[cfg(any(miri, feature = "portable"))]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn append<const SLOTS: usize>(st: *mut State, q: *mut u8, from: usize, n: usize) {
    let mut v = _mm256_load_si256(addr_of!((*st).v).cast());
    for i in PRE + from..PRE + n {
        let (w, r) = (u32::from((*st).pairs[i] & 0xFF), usize::from((*st).pairs[i] >> 8));
        // each slot before it goes one place down the list, and its own to the front
        let mut slot = SLOTS;
        for k in 0..SLOTS {
            match usize::from((*st).p[k]) {
                x if x < r => (*st).p[k] += 1,
                x if x == r => (slot, (*st).p[k]) = (k, 0),
                _ => {}
            }
        }
        if slot == SLOTS {
            slot = (0..SLOTS).find(|&k| usize::from((*st).p[k]) == SLOTS).unwrap();
            (*st).p[slot] = 0;
            (*st).deep += u32::from(r < 64);
            enter::<SLOTS>(st, slot, r);
        }
        let c = (*st).slots[slot];
        _mm256_storeu_si256(q.add(2 * (c - LEAD) as usize).cast(), v);
        (*st).log[i] = if (c & (STRIDE - 1)) + w >= STRIDE {
            grow(st, q, slot, w, &v)
        } else {
            (*st).slots[slot] = c + w;
            c + w
        };
        v = _mm256_add_epi16(v, _mm256_set1_epi16(w as i16));
    }
    _mm256_store_si256(addr_of_mut!((*st).v).cast(), v);
}

/// The literals `from..n`, with lookups beside them while the block's lane has some
///
/// # Safety
/// As `append`
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn both<const SLOTS: usize>(st: *mut State, q: *mut u8, from: usize, n: usize, feed: &mut Feed) {
    let pairs = addr_of!((*st).pairs).cast::<u16>().add(PRE);
    let log = addr_of_mut!((*st).log).cast::<u32>().add(PRE);
    let mut at = from;
    while at < n {
        let Some(turn) = feed.turn(n - at, SLOTS == 64) else {
            part(13);
            append::<SLOTS>(st, q, at, n);
            break;
        };
        let e = feed.run(turn, [
            pairs.add(at) as u64,
            log.add(at) as u64,
            pairs.add(n) as u64,
            0,
            addr_of_mut!((*st).slots) as u64,
            q.wrapping_sub(2 * LEAD as usize) as u64,
        ]);
        at = (e - pairs as u64) as usize / 2;
    }
    crate::fused::note(|| {
        let l = std::slice::from_raw_parts(log.add(from), n - from);
        crate::fused::hash(l.iter().map(|&x| x.into()).chain((&(*st).slots)[..SLOTS].iter().map(|&x| x.into())).chain((&(*st).p)[..SLOTS].iter().map(|&x| x.into())))
    });
}

pub const OFF_P: isize = offset_of!(State, p) as isize - offset_of!(State, slots) as isize;
pub const OFF_V: isize = offset_of!(State, v) as isize - offset_of!(State, slots) as isize;
pub const OFF_TAIL: isize = offset_of!(State, tail) as isize - offset_of!(State, slots) as isize;
pub const OFF_NAME: isize = offset_of!(State, name) as isize - offset_of!(State, slots) as isize;
pub const OFF_BY: isize = offset_of!(State, by) as isize - offset_of!(State, slots) as isize;
pub const OFF_DEEP: isize = offset_of!(State, deep) as isize - offset_of!(State, slots) as isize;
const _: () = assert!(offset_of!(State, wide) + 64 == offset_of!(State, slots));

#[repr(C)]
pub struct Two(u64, u64);

/// What a fused turn does not do itself: a literal whose chunk is full (`k` its slot), or of a rank past 95 (32). `p` and `v` are in `State`. The new cursor
/// and the slot
///
/// # Safety
/// From `cfe_deep` only
#[unsafe(no_mangle)]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe extern "sysv64" fn cfe_cold(slots: *mut u32, q: *mut u8, k: u64, pair: *const u16) -> Two {
    let st = slots.byte_sub(offset_of!(State, slots)).cast::<State>();
    let q = q.wrapping_add(2 * LEAD as usize);
    let (w, r) = (u32::from(*pair & 0xFF), usize::from(*pair >> 8));
    let v = _mm256_load_si256(addr_of!((*st).v).cast());
    let mut slot = k as usize;
    if slot >= 32 {
        let at = addr_of_mut!((*st).p).cast::<__m256i>();
        let p = _mm256_load_si256(at);
        let less = _mm256_cmpgt_epi8(_mm256_setzero_si256(), _mm256_set1_epi8(r as i8));
        let p = _mm256_sub_epi8(p, less);
        let e = _mm256_cmpeq_epi8(p, _mm256_set1_epi8(32));
        _mm256_store_si256(at, _mm256_andnot_si256(e, p));
        slot = (_mm256_movemask_epi8(e) as u32).trailing_zeros() as usize;
        enter::<32>(st, slot, r);
        let c = *slots.add(slot);
        _mm256_storeu_si256(q.add(2 * (c - LEAD) as usize).cast(), v);
        if (c & (STRIDE - 1)) + w < STRIDE {
            return Two(u64::from(c + w), slot as u64);
        }
    }
    Two(grow(st, q, slot, w, &v).into(), slot as u64)
}

/// The same with 64 slots
///
/// # Safety
/// From `cfe_deep64` only
#[unsafe(no_mangle)]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe extern "sysv64" fn cfe_cold64(slots: *mut u32, q: *mut u8, k: u64, pair: *const u16) -> Two {
    let st = slots.byte_sub(offset_of!(State, slots)).cast::<State>();
    let q = q.wrapping_add(2 * LEAD as usize);
    let (w, r) = (u32::from(*pair & 0xFF), usize::from(*pair >> 8));
    let v = _mm256_load_si256(addr_of!((*st).v).cast());
    let mut slot = k as usize;
    if slot >= 64 {
        let at = addr_of_mut!((*st).p).cast::<__m256i>();
        let less = _mm256_cmpgt_epi8(_mm256_setzero_si256(), _mm256_set1_epi8(r as i8));
        let mut found = 0u64;
        for j in 0..2 {
            let p = _mm256_sub_epi8(_mm256_load_si256(at.add(j)), less);
            let e = _mm256_cmpeq_epi8(p, _mm256_set1_epi8(64));
            _mm256_store_si256(at.add(j), _mm256_andnot_si256(e, p));
            found |= u64::from(_mm256_movemask_epi8(e) as u32) << (32 * j);
        }
        slot = found.trailing_zeros() as usize;
        enter::<64>(st, slot, r);
        let c = *slots.add(slot);
        _mm256_storeu_si256(q.add(2 * (c - LEAD) as usize).cast(), v);
        if (c & (STRIDE - 1)) + w < STRIDE {
            return Two(u64::from(c + w), slot as u64);
        }
    }
    Two(grow(st, q, slot, w, &v).into(), slot as u64)
}

/// 64 slots from here on, the second 32 to the bytes at the list positions 32 to 63
///
/// # Safety
/// `bytes` is the alphabet's size, and `count` is 32.
#[cold]
unsafe fn widen(st: *mut State, bytes: usize) {
    let s = &mut *st;
    s.count = 64;
    s.held = bytes.min(64);
    for j in 32..64 {
        s.p[j] = j as u8;
        s.name[j] = s.tail[j - 32];
        s.slots[j] = if j < bytes { s.by[usize::from(s.name[j])] } else { STRIDE + LEAD };
    }
    // (the cursor of a rank of no slot)
    s.slots[64] = STRIDE - 1;
}

/// The byte at list position `r`, past the slots, takes slot `k`, whose byte was last of the slots and is now the first after
/// them
///
/// # Safety
/// `k < SLOTS <= r < 256`
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn enter<const SLOTS: usize>(st: *mut State, k: usize, r: usize) {
    let t = addr_of_mut!((*st).tail).cast::<u8>().add(SLOTS - 32);
    let mut d = r - SLOTS;
    let name = addr_of_mut!((*st).name).cast::<u8>().add(k);
    let (x, y) = (*t.add(d), *name);
    // t[0..d] one place on: whole blocks from the far end, then 64 bytes of which those past `d` stay. All of it is
    // within `name`'s last byte (which is read alone, and not kept) and `tail`, for `d < 224`
    let some = _mm256_set1_epi8(32);
    let mut last = _mm256_set1_epi8(d as i8);
    while d >= 64 {
        _mm256_storeu_si256(t.add(d - 31).cast(), _mm256_loadu_si256(t.add(d - 32).cast()));
        d -= 32;
        last = _mm256_sub_epi8(last, some);
    }
    let iota = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    );
    let (at, on) = (t.cast::<__m256i>(), t.sub(1).cast::<__m256i>());
    let (a, b) = (_mm256_loadu_si256(at), _mm256_loadu_si256(at.add(1)));
    let (c, e) = (_mm256_loadu_si256(on), _mm256_loadu_si256(on.add(1)));
    // (a place past `d`: the sign of the difference)
    let first = _mm256_sub_epi8(last, iota);
    _mm256_storeu_si256(at, _mm256_blendv_epi8(c, a, first));
    _mm256_storeu_si256(at.add(1), _mm256_blendv_epi8(e, b, _mm256_sub_epi8(first, some)));
    *t = y;
    *name = x;
    let c = (*st).by[usize::from(x)];
    (*st).by[usize::from(y)] = (*st).slots[k];
    (*st).slots[k] = c;
}

/// A new chunk for slot `k`, whose chunk has no room for `w` ranks more, and the new cursor. The ranks from the first of `v` on
/// fill the old chunk already; those past it are stored in the new one.
///
/// # Safety
/// `k` is a slot in use, and its chunk the last of its byte's; `w <= 16`. `q` as for `append`.
#[cold]
#[inline(never)]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn grow(st: *mut State, q: *mut u8, k: usize, w: u32, v: &__m256i) -> u32 {
    let s = &mut *st;
    let c = s.slots[k];
    if s.chunks == s.in_out {
        // the batch goes on inside the chunk the byte has, and the block is refused after it
        s.failed = true;
        s.slots[k] = (c & !(STRIDE - 1)) + LEAD;
        return s.slots[k];
    }
    let room = STRIDE - 1 - (c & (STRIDE - 1));
    let a = usize::from(s.name[k]);
    let id = s.chunks;
    s.chunks += 1;
    let old = s.tails[a];
    s.next[old as usize] = id;
    s.next[id as usize] = NONE;
    s.before[id as usize] = old;
    s.tails[a] = id;
    s.owner[id as usize] = a as u8;
    let start = id * STRIDE + LEAD;
    s.base[id as usize] = s.base[old as usize].wrapping_add(c + room).wrapping_sub(start);
    let left = _mm256_add_epi16(*v, _mm256_set1_epi16(room as i16));
    _mm256_storeu_si256(q.add(2 * (id * STRIDE) as usize).cast(), left);
    s.slots[k] = start + w - room;
    s.slots[k]
}

/// The records of the batch's strips, those of `some`, to `out`. Nothing if a run is longer than any block's.
///
/// The last retained rank before a strip is read back from the queue of the literal before it: a rank below a cursor is
/// never written again. (If that literal is a strip too, it is what was last for that strip.) Both cursors are in the log,
/// and a logged cursor's chunk names its byte and what the byte had before the chunk.
///
/// # Safety
/// As `append`, after it, for the same batch at `s`; `out` has room for them and one byte. `some` holds sets of `words`' literals
/// with their places, and ends with `LAST`: it is read one entry ahead. So each index is of a literal of the batch, `PRE` at least, and its
/// cursor and the one before it are ones that `append` logged, or the entry that `begin` made, at place 1 or later of a chunk.
#[cfg(not(any(miri, feature = "portable")))]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn strips(st: *mut State, s: *const u8, q: *const u8, mut out: *mut u32) -> Option<*mut u32> {
    let mut e = addr_of!((*st).some).cast::<(u32, u32)>();
    let (far, off) = *e;
    if (off as i32) < 0 {
        return Some(out);
    }
    let two = _mm256_set1_epi8(2);
    // (with `lead` in it on the way)
    let mut rows = (*st).rows + u64::from((*st).lead);
    let mut last = (*st).last;
    let k: u32;
    // (These are 14 general registers, all that a build with frame pointers has: one more operand and it, and Cargo's `dev` profile, do not
    // compile.)
    asm!(
        ".p2align 5",
        "2:",
        // the strip's place among 32 symbols, and its index among the literals
        "tzcnt {a:e}, {far:e}",
        "lea {b:r}, [{s} + 4*{off}]",
        "vpminub {y}, {two}, ymmword ptr [{b:r} + {a} + 1]",
        "mov {b:e}, dword ptr [{st} + {off} + {words}]",
        "mov {c:e}, dword ptr [{st} + {off} + {words} + 4]",
        "shrx {b:e}, {b:e}, {a:e}",
        "popcnt {b:e}, {b:e}",
        "sub {c:e}, {b:e}",
        // the next strip: of this set, or the first of the next set
        "lea {b:r}, [{e} + 8]",
        "blsr {far:e}, {far:e}",
        "cmovz {far:e}, dword ptr [{e} + 8]",
        "cmovz {off:e}, dword ptr [{e} + 12]",
        "cmovz {e}, {b:r}",
        // its width: a bit for each run symbol, set for the second kind, and one past them
        "vpsllw {z}, {y}, 6",
        "vpmovmskb {b:e}, {z}",
        "tzcnt {b:e}, {b:e}",
        "cmp {b:e}, {most}",
        "ja 3f",
        "vpsllw {y}, {y}, 7",
        "vpmovmskb {w:e}, {y}",
        "bzhi {w:e}, {w:e}, {b:e}",
        "bts {w:e}, {b:e}",
        // the last retained rank, and with it the first row
        "mov {b:e}, dword ptr [{st} + 4*{c} + {log} - 4]",
        "mov {d:e}, dword ptr [{st} + 4*{c} + {log}]",
        "cmp byte ptr [{st} + 2*{c} + {pairs} - 2], 0",
        "movzx {b:e}, word ptr [{q} + 2*{b:r}]",
        "cmovne {last:e}, {b:e}",
        "lea {b:e}, [{rows} + {last:r}]",
        "mov dword ptr [{out}], {b:e}",
        // its byte and the ranks that byte had
        "mov {b:e}, {d:e}",
        "shr {b:e}, 10",
        "movzx {c:e}, byte ptr [{st} + {b:r} + {owner}]",
        "add {d:e}, dword ptr [{st} + 4*{b:r} + {base}]",
        "mov dword ptr [{out} + 4], {d:e}",
        // (the fourth byte is the next record's first)
        "mov byte ptr [{out} + 8], {c:l}",
        "mov dword ptr [{out} + 9], {w:e}",
        "add {out}, 12",
        "add {rows}, {w}",
        "bts {w}, 32",
        "add {w}, qword ptr [{st} + 8*{c} + {thick}]",
        "mov qword ptr [{st} + 8*{c} + {thick}], {w}",
        "test {off:e}, {off:e}",
        "jns 2b",
        "xor {b:e}, {b:e}",
        "3:",
        st = in(reg) st,
        s = in(reg) s,
        q = in(reg) q.wrapping_sub(2 * LEAD as usize + 2),
        most = const DIGITS,
        out = inout(reg) out,
        e = inout(reg) e,
        far = inout(reg) far => _,
        off = inout(reg) u64::from(off) => _,
        rows = inout(reg) rows,
        last = inout(reg) last,
        a = out(reg) _,
        b = out(reg) k,
        c = out(reg) _,
        d = out(reg) _,
        w = out(reg) _,
        y = out(ymm_reg) _,
        z = out(ymm_reg) _,
        two = in(ymm_reg) two,
        words = const offset_of!(State, words),
        log = const offset_of!(State, log),
        pairs = const offset_of!(State, pairs),
        owner = const offset_of!(State, owner),
        base = const offset_of!(State, base),
        thick = const offset_of!(State, thick),
        options(nostack),
    );
    let _ = e;
    if k as usize > DIGITS {
        return None;
    }
    ((*st).rows, (*st).last) = (rows - u64::from((*st).lead), last);
    Some(out)
}

/// The same without assembly
///
/// # Safety
/// The same.
#[cfg(any(miri, feature = "portable"))]
unsafe fn strips(st: *mut State, s: *const u8, q: *const u8, mut out: *mut u32) -> Option<*mut u32> {
    let mut rows = (*st).rows + u64::from((*st).lead);
    for e in 0.. {
        let (mut far, off) = (*st).some[e];
        if (far, off) == LAST {
            break;
        }
        while far != 0 {
            let a = far.trailing_zeros() as usize;
            far &= far - 1;
            let i = index(st, 4 * off as usize + a);
            let at = s.add(4 * off as usize + a + 1);
            let digits = (0..=DIGITS).take_while(|&j| *at.add(j) < 2).count();
            if digits > DIGITS {
                return None;
            }
            let w = 1 + self::rows(std::slice::from_raw_parts(at, digits));
            if (*st).pairs[i - 1] & 0xFF != 0 {
                let before = q.add(2 * ((*st).log[i - 1] - LEAD - 1) as usize);
                (*st).last = u32::from(before.cast::<u16>().read_unaligned());
            }
            let c = (*st).log[i];
            let id = (c / STRIDE) as usize;
            let a = (*st).owner[id];
            *out = (rows as u32).wrapping_add((*st).last);
            *out.add(1) = c.wrapping_add((*st).base[id]);
            *out.add(2) = w << 8 | u32::from(a);
            out = out.add(3);
            rows += u64::from(w);
            (*st).thick[usize::from(a)] += 1 << 32 | u64::from(w);
        }
    }
    (*st).rows = rows - u64::from((*st).lead);
    Some(out)
}

/// In a batch whose retained rows crossed a multiple of 2^16 the strips past it are 2^16 rows further on.
/// `rows`: the strips' rows before the first of these
///
/// # Safety
/// `r..end` are records.
#[cold]
#[inline(never)]
unsafe fn lift(mut r: *mut u32, end: *mut u32, m: u32, mut rows: u64) {
    while r < end {
        if (*r).wrapping_sub(rows as u32) < m {
            *r += 1 << 16;
        }
        rows += u64::from(*r.add(2) >> 8);
        r = r.add(3);
    }
}

/// The literals of the batch's `n` to the one with which `left` rows are retained, and the rows it has beyond them;
/// nothing if the batch retains fewer
///
/// # Safety
/// `pairs` holds the batch's `n` and 32 more, of width 0.
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn crossing(st: *const State, n: usize, left: u32) -> Option<(usize, u32)> {
    let pairs = addr_of!((*st).pairs).cast::<u16>().add(PRE);
    let (low, zero) = (_mm256_set1_epi16(0xFF), _mm256_setzero_si256());
    // (past the last pair there are 32 of width 0)
    let rows = |i: usize| _mm256_sad_epu8(_mm256_and_si256(low, _mm256_loadu_si256(pairs.add(i).cast())), zero);
    let sum = |x: __m256i| {
        let y = _mm_add_epi64(_mm256_castsi256_si128(x), _mm256_extracti128_si256::<1>(x));
        _mm_cvtsi128_si32(_mm_add_epi64(y, _mm_unpackhi_epi64(y, y))) as u32
    };
    let mut all = zero;
    for i in (0..n).step_by(32) {
        all = _mm256_add_epi64(all, _mm256_add_epi64(rows(i), rows(i + 16)));
    }
    if sum(all) < left {
        return None;
    }
    let (mut i, mut kept) = (0, 0);
    loop {
        let w = sum(rows(i));
        if kept + w >= left {
            break;
        }
        kept += w;
        i += 16;
    }
    while kept < left {
        kept += u32::from(*pairs.add(i) & 0xFF);
        i += 1;
    }
    Some((i, kept - left))
}

/// Every queue's length now
///
/// # Safety
/// `st` is a block's state between two calls of `append`.
unsafe fn lengths(st: *mut State, alphabet: &[u8], to: &mut [u32; 256]) {
    let s = &mut *st;
    for k in 0..s.held {
        s.by[usize::from(s.name[k])] = s.slots[k];
    }
    for &a in alphabet {
        let a = usize::from(a);
        to[a] = s.base[s.tails[a] as usize].wrapping_add(s.by[a]);
    }
}

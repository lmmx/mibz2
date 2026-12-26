//! The dense literal front: what `runs::ranks::try_front` leaves for the constructor, made in passes
//! over batches of `BATCH` symbols. `README.md`'s section on this kernel has the design and prices.
//!
//! 1. `structure`: for each literal its rank and its run's width, 1 to 16, or 0 for a strip, in two
//!    bytes, literals only (compacted by a table of byte shuffles). And the sets of strips.
//! 2. `append`: one step a literal, with no branch on the width. `P` holds for each of 32 slots the list
//!    position of the byte that owns it, so the slot that equals the rank names the byte and its
//!    queue's cursor. The run's ranks are stored, 16 always, and the cursor moves by the width; so
//!    a strip appends nothing. The cursor is logged. One branch a literal, on the carry of that sum: a
//!    chunk's end, or a rank of 32 or more, which finds no slot and reads a cursor that always carries.
//! 3. `strips`: each strip's record, its byte and count read back from the log.
//!
//! What a batch may hold only rarely is put right after it: a multiple of 2^16 retained rows by counting
//! back through the log, and a primary row inside a strip by undoing the batch and running it again
//! with that row as a literal of its own.
use crate::Front;
use mibz2::cfe::{Canon, Syms};
use std::arch::asm;
use std::arch::x86_64::*;

// ---- the shipped layout (`open/outq.rs`, `runs/ranks.rs`)
/// Ranks a chunk of a queue holds, and ranks from one chunk to the next
const CHUNK: u32 = 1008;
const STRIDE: u32 = 1024;
const LIMIT: u32 = 16;
const SPARE: usize = 256 * 2 * STRIDE as usize;
const MAX_LITERALS: usize = 16;
const DENSE_FROM: usize = 10;
const DENSE_STRIPS: usize = 16_384;
const NARROW_STRIPS: usize = (1 << 16) / 3 - 1;
/// The most rows a run record holds
const CAP: u32 = 127;
const NONE: u32 = u32::MAX;
/// What a cursor counts beyond its place, so that a cursor's chunk is still its number by 1,024. With it the carry out of the low eight bits comes at the places
/// 241, 497, 753 and 1009 of a chunk, and the last is the first that a chunk does not hold.
const LEAD: u32 = 15;
const _: () = assert!(CHUNK + LEAD == STRIDE - 1 && CHUNK + 16 <= STRIDE && STRIDE == 1024);

/// Symbols a batch
const BATCH: usize = 2048;
const WORDS: usize = BATCH / 32;
/// Entries before a batch's first literal
const PRE: usize = 16;
/// Literals a turn of the append loop takes
const TURN: usize = 16;
/// Chunks the kernel can name (a full block's buffer holds 695)
const CHUNKS: usize = 1024;
/// Bytes a batch may be read past its last symbol
const OVER: usize = 128;

#[repr(C, align(64))]
struct State {
    /// `P` (for each slot the list position, 0 to 31, of the byte that owns it) and the next 16 ranks
    p: [u8; 32],
    v: [u16; 16],
    /// each slot's cursor: the place its next rank goes to, counted in ranks of the buffer, and `LEAD`; and the
    /// cursor that a rank of no slot reads, from which any number but 0 carries
    slots: [u32; 40],
    name: [u8; 32],
    /// list positions 32 and up, with room for a store before them
    gap: [u8; 32],
    tail: [u8; 256],
    /// a turn's widths, each in both halves of a word, and its ranks, each in the four bytes of one, both in the
    /// order that an unpacking inside 16 bytes leaves
    wide: [u32; 2 * TURN],
    /// a literal's width in the low byte, its rank in the high byte
    pairs: [u16; PRE + BATCH + 64],
    /// a literal's cursor after its append
    log: [u32; PRE + BATCH + 64],
    /// for each 32 symbols: the literals, and the index of the literal after them (with `PRE`)
    words: [(u32, u32); WORDS + 2],
    /// the 32s of symbols that hold a strip: the strips, and 8 times the 32's number
    some: [(u32, u32); WORDS + 2],
    list: [u16; BATCH / 4 + 16],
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
    /// slots in use, fewer than 32 for a small alphabet
    held: usize,
    /// no chunk was left
    failed: bool,
    // ---- the strip pass's running values: strips' rows; what is added to them for a first row; the last
    // retained rank (its low 16 bits)
    rows: u64,
    lead: u32,
    last: u32,
    // ---- a batch's start, to go back to
    p0: [u8; 32],
    v0: [u16; 16],
    slots0: [u32; 40],
    name0: [u8; 32],
    tail0: [u8; 256],
    chunks0: u32,
    undo: usize,
    undone: [(u8, u32); BATCH + 64],
    /// the last symbols of the block, with literals after them
    ends: [u8; BATCH + 2 * OVER],
}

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
    cut: Option<(u32, u32)>,
    /// for tests: every block by `plain`
    plainly: bool,
}

impl Default for Dense {
    fn default() -> Self {
        // SAFETY: every field is an integer, an array of them or a bool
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
            cut: None,
            plainly: false,
        }
    }
}

impl Dense {
    /// The way of blocks that want every chunk, for every block
    pub fn plainly() -> Self {
        Dense { plainly: true, ..Default::default() }
    }
}

impl Front for Dense {
    fn front(&mut self, s: &Syms) -> bool {
        if !(std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi1")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("lzcnt")
            && std::is_x86_feature_detected!("popcnt"))
        {
            return false;
        }
        // SAFETY: the CPU has every feature this enables
        unsafe { self.attempt(s) }.is_some()
    }

    /// The queues read as the shipped `ReaderOf<1008, 1024>` reads them, from the same links and cuts
    fn canon(&self) -> Canon {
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

impl Dense {
    /// # Safety
    /// The CPU has the features.
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn attempt(&mut self, s: &Syms) -> Option<()> {
        let (syms, max_len) = (s.bytes(), s.max_len());
        if max_len > 900_000 || syms.len() >= 1 << 24 || s.alphabet() < 2 {
            return None;
        }
        // ---- what the shipped front declines before it reads the runs. (Not counted when there are too few
        // symbols for it.)
        if syms.len() * 100 > max_len * MAX_LITERALS && count(syms) * 100 > max_len * MAX_LITERALS {
            return None;
        }
        self.st.failed = self.plainly;
        let mut found = None;
        if !self.plainly {
            found = self.front(syms, s.seq(), s.alphabet(), max_len, s.orig_ptr());
        }
        if found.is_none() && self.st.failed {
            found = self.plain(syms, s.seq(), s.alphabet(), max_len, s.orig_ptr());
        }
        let literals = found?;
        // (the shipped front counts these from its bitmaps before it reads the runs)
        let most = if literals * DENSE_FROM >= max_len { DENSE_STRIPS } else { NARROW_STRIPS };
        if self.strips.len() / 3 > most && self.counted(syms) > most {
            return None;
        }
        // ---- what the constructor would refuse (`OpenCells::cap`)
        let (n, m, strips) = (self.n, self.m, self.strips.len() / 3);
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

    /// The runs of more than `LIMIT` rows: a record each, but for the one that the primary row cut
    fn long_runs(&self) -> usize {
        let (whole, pieces) = self.cut.map_or((0, 0), |(a, b)| (1, usize::from(a > 0) + usize::from(b > 0)));
        self.strips.len() / 3 + whole - pieces
    }

    /// What the shipped `strip_runs` counts: those of literals, but for the block's last
    #[cold]
    fn counted(&self, syms: &[u8]) -> usize {
        let rows = |d: &[u8]| d.iter().take(22).enumerate().map(|(k, &s)| (1 + u32::from(s)) << k).sum::<u32>();
        let first = syms.iter().take_while(|&&s| s < 2).count();
        let end = syms.len() - syms.iter().rev().take_while(|&&s| s < 2).count();
        let opening = rows(&syms[..first]) > LIMIT;
        let last = end > 0 && 1 + rows(&syms[end..]) > LIMIT;
        self.long_runs() - usize::from(opening) - usize::from(last)
    }

    /// The records the shipped front's strips take beyond one each
    #[cold]
    fn more_records(&self) -> usize {
        let of = |w: u32| w.div_ceil(CAP) as usize;
        let mut k: usize = self.strips.chunks_exact(3).map(|r| of(r[2] >> 8)).sum();
        // the pieces of the strip the primary row cut are one run
        if let Some((a, b)) = self.cut {
            k = k - of(a) - of(b) + of(a + b + 1);
        }
        k - self.long_runs()
    }

    /// Returns the literals. `eob`: the symbol past the alphabet's
    #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
    unsafe fn front(&mut self, syms: &[u8], seq: &[u8; 256], eob: usize, max_len: usize, p: u32) -> Option<usize> {
        let bytes = eob - 1;
        let mut literals = 0;
        let need = max_len + 16 + SPARE;
        if self.out.len() < need {
            self.out.resize(need, 0);
        }
        let in_out = (self.out.len() / (2 * STRIDE as usize)).min(CHUNKS);
        if bytes + 1 > in_out {
            self.st.failed = true;
            return None;
        }
        // room for the strips of `max_len` rows and a batch more: the rows are held to `max_len` at each batch's end
        self.strips.clear();
        self.strips.reserve(3 * (max_len / (LIMIT as usize + 1) + 4 + BATCH / 4) + 2);
        self.cuts.clear();
        self.cut = None;
        let q = self.out.as_mut_ptr();
        let st = &mut *self.st as *mut State;
        begin(st, seq, bytes, in_out as u32);
        let sout0 = self.strips.as_mut_ptr();
        let mut sout = sout0;
        let mut mark = NONE;
        let mut m = 0u32;

        // ---- the run before the first literal is of the list's first byte
        let open = syms.iter().take(23).take_while(|&&s| s < 2).count();
        if open > 21 {
            return None;
        }
        let first: u32 = syms[..open].iter().enumerate().map(|(k, &s)| (1 + u32::from(s)) << k).sum();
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
                sout = piece(st, sout, seq[0], 0, 0, first);
                (*st).rows = u64::from(first);
            } else {
                (m, mark) = (1, 0);
                sout = self.pieces(st, sout, seq[0], 0, 0, first, p);
                (*st).rows = u64::from(first) - 1;
            }
            for k in 0..m {
                q.add(2 * ((*st).slots[0] - LEAD + k) as usize).cast::<u16>().write_unaligned(k as u16);
            }
            (*st).slots[0] += m;
            (*st).v = std::array::from_fn(|k| k as u16 + m as u16);
        }

        // ---- the batches (none if that run is all: an alphabet of one byte has no literal)
        let mut at = if open == syms.len() { open } else { 0 };
        if at == 0 && eob < 3 {
            return None;
        }
        while at < syms.len() {
            let left = syms.len() - at;
            let sp = if left >= BATCH + OVER {
                syms.as_ptr().add(at)
            } else {
                let e = &mut (*st).ends;
                e[..left].copy_from_slice(&syms[at..]);
                e[left..].fill(2);
                e.as_ptr()
            };
            let some = left.min(BATCH);
            let words = some.div_ceil(64) * 2;
            part(10);
            let (all, held) = structure(st, sp, words, eob)?;
            part(2);
            let mut dense = all - (32 * words - some);
            literals += dense;
            end_pairs(st, dense);
            save(st);
            part(11);
            append(st, q, dense);
            part(12);
            let rows0 = (*st).rows;
            ((*st).lead, (*st).last) = ((m & !0xFFFF) + 1, (m & 0xFFFF).wrapping_sub(1));
            let from = sout;
            sout = strips(st, sp, q, held, sout)?;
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
                    back(st);
                    ((*st).rows, (*st).last) = (rows0, (m & 0xFFFF).wrapping_sub(1));
                    let listed = list(st, held);
                    let l = (*st).list.as_ptr();
                    let i = index(st, usize::from(*l.add(k))) + 1;
                    let pairs = (*st).pairs.as_mut_ptr();
                    std::ptr::copy(pairs.add(i), pairs.add(i + 1), PRE + dense - i);
                    *pairs.add(i) = 1;
                    dense += 1;
                    end_pairs(st, dense);
                    append(st, q, dense);
                    if (*st).failed {
                        return None;
                    }
                    m1 = reached(st, m);
                    let again = |st: *mut State, sout: *mut u32, a: usize, b: usize, shift: usize| {
                        let rows = (*st).rows;
                        let end = strips_listed(st, sp, q, l.add(a), l.add(b), shift, sout)?;
                        if m1 >> 16 != m >> 16 {
                            lift(sout, end, m, rows);
                        }
                        Some(end)
                    };
                    sout = again(st, sout, 0, k, 0)?;
                    let rows = (*st).rows as u32;
                    again(st, sout, k, k + 1, 0)?;
                    let (x, count, w, a) = (*sout, *sout.add(1), *sout.add(2) >> 8, *sout.add(2) as u8);
                    debug_assert!(x <= p && p < x + w);
                    mark = x - rows;
                    (*st).thick[usize::from(a)] -= 1 << 32 | u64::from(w);
                    (*st).rows -= 1;
                    sout = self.pieces(st, sout, a, x, count, w, p);
                    sout = again(st, sout, k + 1, listed, 1)?;
                }
            }
            // (more strips than any construction takes: `counted` would say so at the end)
            let many = sout.offset_from(sout0) as usize > 3 * (NARROW_STRIPS + 4);
            if (*st).failed || many || u64::from(m1) + (*st).rows > max_len as u64 {
                return None;
            }
            if m1 >> 16 != m >> 16 {
                self.cuts.push([0; 256]);
                cut(st, &seq[..bytes], self.cuts.last_mut().unwrap(), m1, dense);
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
        lengths(st, &seq[..bytes], &mut self.thin);
        self.totals();
        for a in 0..256 {
            (*st).heads[a] |= if self.thin[a] == 0 { NONE } else { 0 };
        }
        (self.m, self.n, self.mark) = (m, n, mark);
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
    #[cold]
    #[inline(never)]
    unsafe fn plain(&mut self, syms: &[u8], seq: &[u8; 256], eob: usize, max_len: usize, p: u32) -> Option<usize> {
        let st = &mut *self.st as *mut State;
        self.out.resize(self.out.len().max(max_len + 16 + SPARE), 0);
        let in_out = (self.out.len() / (2 * STRIDE as usize)).min(CHUNKS) as u32;
        ((*st).heads, (*st).tails, (*st).thick, (*st).chunks) = ([NONE; 256], [NONE; 256], [0; 256], 0);
        self.strips.clear();
        self.cuts.clear();
        (self.cut, self.thin) = (None, [0; 256]);
        let (mut m, mut n, mut runs, mut mark) = (0u32, 0u32, 0, NONE);
        let mut list = *seq;
        let (mut i, mut literals) = (0, 0);
        loop {
            let a = usize::from(list[0]);
            let digits = syms[i..].iter().take(22).take_while(|&&s| s < 2).count();
            if digits > 21 {
                return None;
            }
            let more: u32 = syms[i..i + digits].iter().enumerate().map(|(k, &s)| (1 + u32::from(s)) << k).sum();
            let w = more + u32::from(literals > 0);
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
                    self.pieces(st, r.as_mut_ptr(), a as u8, n, self.thin[a], w, p)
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
            if r + 1 >= eob {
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

    /// The records of the strip of `w` rows from `x` that holds the primary row, which is not in them
    #[cold]
    unsafe fn pieces(&mut self, st: *mut State, mut out: *mut u32, a: u8, x: u32, count: u32, w: u32, p: u32) -> *mut u32 {
        let (one, two) = (p - x, x + w - p - 1);
        self.cut = Some((one, two));
        if one > 0 {
            out = piece(st, out, a, x, count, one);
        }
        if two > 0 {
            out = piece(st, out, a, p + 1, count + 1, two);
        }
        out
    }
}

/// Literals of no width at the list's front, which change nothing, to the end of the append loop's last turn
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn end_pairs(st: *mut State, dense: usize) {
    const { assert!(TURN <= 32) };
    let p = (*st).pairs.as_mut_ptr().add(PRE + dense);
    _mm256_storeu_si256(p.cast(), _mm256_setzero_si256());
    _mm256_storeu_si256(p.add(16).cast(), _mm256_setzero_si256());
}

/// The retained rows after a batch, from those before it: a batch retains at most 16 for each symbol
unsafe fn reached(st: *const State, m: u32) -> u32 {
    const { assert!(LIMIT as usize * (BATCH + 1) < 1 << 16) };
    m + u32::from((*st).v[0].wrapping_sub(m as u16))
}

/// The literals
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn count(s: &[u8]) -> usize {
    let (one, zero) = (_mm256_set1_epi8(1), _mm256_setzero_si256());
    let mut digits = zero;
    let whole = s.len() / 128 * 128;
    // SAFETY (reads): `whole` is within the slice, and every step reads 128 bytes from a multiple of 128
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
    // (the slots of an alphabet under 32 are never matched: `structure` has shown that no rank reaches them)
    s.slots = [STRIDE + LEAD; 40];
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
    s.name.copy_from_slice(&seq[..32]);
    s.tail[..224].copy_from_slice(&seq[32..]);
    s.held = bytes.min(32);
    s.chunks = bytes as u32 + 1;
}

/// A strip's record, written by hand
unsafe fn piece(st: *mut State, out: *mut u32, a: u8, from: u32, count: u32, w: u32) -> *mut u32 {
    *out = from;
    *out.add(1) = count;
    *out.add(2) = w << 8 | u32::from(a);
    (*st).thick[usize::from(a)] += 1 << 32 | u64::from(w);
    out.add(3)
}

/// `x`, which the compiler cannot see through: a constant stays in its register and a pointer is not made an index
#[inline(always)]
fn opaque(mut x: u64) -> u64 {
    // SAFETY: nothing is done
    unsafe { asm!("/* {0} */", inout(reg) x, options(pure, nomem, nostack, preserves_flags)) };
    x
}

/// Ranks and widths of the literals among `32 * words` symbols, and the masks the strip pass reads.
/// Returns the literals and the entries of `some`; nothing if a symbol is past the alphabet's last.
///
/// # Safety
/// `s` is readable for `32 * words + 66` bytes; `words <= WORDS`.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn structure(st: *mut State, mut s: *const u8, words: usize, eob: usize) -> Option<(usize, usize)> {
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
    let pairs = (*st).pairs.as_mut_ptr();
    let to = (*st).words.as_mut_ptr().cast::<u8>();
    let some = (*st).some.as_mut_ptr();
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
                let x: u32;
                asm!(concat!("rorx {0:e}, {1:e}, ", $by), out(reg) x, in(reg) m, options(pure, nomem, nostack, preserves_flags));
                (x & 0xFF0) as usize
            }};
        }
        let t = PACK.0.as_ptr() as *const u8;
        let (a, b, c_, d) = (row!("28"), row!("4"), row!("12"), row!("20"));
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
        s = opaque(s.add(32) as u64) as *const u8;
        off += 8;
    }
    // the end of `some`: a set of one, and a number with the sign bit
    *some.add(held) = (1, 1 << 31);
    // (`eob` is at most 257, and a symbol a byte)
    let past = _mm256_cmpeq_epi8(top, _mm256_max_epu8(top, _mm256_set1_epi8(eob.min(255) as u8 as i8)));
    if _mm256_movemask_epi8(past) != 0 && eob < 256 {
        return None;
    }
    Some((n - PRE, held))
}

/// The batch's strips by their symbols' places, for `strips_listed`
#[cold]
#[inline(never)]
unsafe fn list(st: *mut State, held: usize) -> usize {
    let s = &mut *st;
    let mut n = 0;
    for &(mut far, off) in &s.some[..held] {
        while far != 0 {
            s.list[n] = (4 * off + far.trailing_zeros()) as u16;
            far &= far - 1;
            n += 1;
        }
    }
    n
}

/// The dense index of the literal at a symbol's place
#[inline(always)]
unsafe fn index(st: *const State, at: usize) -> usize {
    let (lit, end) = (*st).words[at >> 5];
    (end - (lit >> (at & 31)).count_ones()) as usize
}

/// Remember the batch's start
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn save(st: *mut State) {
    let s = &mut *st;
    (s.p0, s.v0, s.slots0, s.name0, s.tail0) = (s.p, s.v, s.slots, s.name, s.tail);
    (s.chunks0, s.undo) = (s.chunks, 0);
}

/// Go back to it
#[cold]
#[inline(never)]
unsafe fn back(st: *mut State) {
    let s = &mut *st;
    (s.p, s.v, s.slots, s.name, s.tail) = (s.p0, s.v0, s.slots0, s.name0, s.tail0);
    while s.undo > 0 {
        s.undo -= 1;
        let (a, c) = s.undone[s.undo];
        s.by[usize::from(a)] = c;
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

/// The batch's appends.
///
/// # Safety
/// - `q` starts `2 * STRIDE * in_out` bytes that nothing else uses.
/// - Every rank of the `n` pairs from `PRE` is under the alphabet's size (`structure`), so it is the position of a
///   slot in use or of an entry of `tail` in use. The pairs are followed by 2 * `TURN` of rank and width 0, so a turn
///   that starts at any literal reads pairs of the batch or of those.
/// - A slot's cursor less `LEAD` is at most `CHUNK` ranks into a chunk its byte owns, so 16 ranks stored there end
///   inside it. It moves only by a width that fits, the carry being the test, or by `grow`. The cursor that a rank
///   of no slot reads is at the same place of the buffer's first chunk, which no byte owns.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn append(st: *mut State, q: *mut u8, n: usize) {
    let mut p = _mm256_load_si256((*st).p.as_ptr().cast());
    let mut v = _mm256_load_si256((*st).v.as_ptr().cast());
    let slots = (*st).slots.as_mut_ptr();
    let wide = (*st).wide.as_mut_ptr();
    let mut pp = (*st).pairs.as_ptr().add(PRE);
    let mut lp = (*st).log.as_mut_ptr().add(PRE);
    let end = pp.add(n);
    // Literal `i` of a turn. Its list step is over before the carry is tested, and nothing after the test is done.
    macro_rules! literal {
        ($i:literal, $name:literal, $at:literal) => {
            concat!(
                "vpbroadcastb {b}, byte ptr [{pp} + 2*", $i, " + 1]\n",
                "vpcmpeqb {e}, {p}, {b}\n",
                "vpcmpgtb {b}, {b}, {p}\n",
                "vpsubb {p}, {p}, {b}\n",
                "vpandn {p}, {e}, {p}\n",
                "vpmovmskb {k:e}, {e}\n",
                "tzcnt {k:e}, {k:e}\n",
                "mov {c:e}, dword ptr [{slots} + 4*{k}]\n",
                "vmovdqu ymmword ptr [{q} + 2*{c}], {v}\n",
                "add {c:l}, byte ptr [{wide} + ", $at, "]\n",
                "jc 7", $name, "f\n",
                "6", $name, ":\n",
                "vpbroadcastd {b}, dword ptr [{wide} + ", $at, "]\n",
                "vpaddw {v}, {v}, {b}\n",
                "mov dword ptr [{slots} + 4*{k}], {c:e}\n",
                "mov dword ptr [{lp} + 4*", $i, "], {c:e}\n",
            )
        };
    }
    // A carry: a quarter of a chunk is full, and the next begins; or the chunk is, and literal `i` stands half done
    macro_rules! full {
        ($i:literal, $name:literal) => {
            concat!(
                "7", $name, ":\n",
                "add {c:e}, 256\n",
                "test {c:e}, 768\n",
                "jnz 6", $name, "b\n",
                "mov {i:e}, ", $i, "\n",
                "jmp 90f\n",
            )
        };
    }
    while pp < end {
        let (k, i): (usize, usize);
        // leaves with `i` 16 at the end of the pairs, else with the literal that has no slot or no room
        asm!(
            ".p2align 5",
            "20:",
            "vpand {b}, {both}, ymmword ptr [{pp}]",
            "vpmaddubsw {b}, {b}, {ones}",
            "vpunpcklwd {e}, {b}, {b}",
            "vmovdqa ymmword ptr [{wide}], {e}",
            "vpunpckhwd {b}, {b}, {b}",
            "vmovdqa ymmword ptr [{wide} + 32], {b}",
            literal!("0", "0", "0"),
            literal!("1", "1", "4"),
            literal!("2", "2", "8"),
            literal!("3", "3", "12"),
            literal!("4", "4", "32"),
            literal!("5", "5", "36"),
            literal!("6", "6", "40"),
            literal!("7", "7", "44"),
            literal!("8", "8", "16"),
            literal!("9", "9", "20"),
            literal!("10", "10", "24"),
            literal!("11", "11", "28"),
            literal!("12", "12", "48"),
            literal!("13", "13", "52"),
            literal!("14", "14", "56"),
            literal!("15", "15", "60"),
            "add {pp}, 32",
            "add {lp}, 64",
            "cmp {pp}, {end}",
            "jb 20b",
            "mov {i:e}, 16",
            "jmp 90f",
            full!("0", "0"),
            full!("1", "1"),
            full!("2", "2"),
            full!("3", "3"),
            full!("4", "4"),
            full!("5", "5"),
            full!("6", "6"),
            full!("7", "7"),
            full!("8", "8"),
            full!("9", "9"),
            full!("10", "10"),
            full!("11", "11"),
            full!("12", "12"),
            full!("13", "13"),
            full!("14", "14"),
            full!("15", "15"),
            "90:",
            pp = inout(reg) pp,
            lp = inout(reg) lp,
            p = inout(ymm_reg) p,
            v = inout(ymm_reg) v,
            k = out(reg) k,
            c = out(reg_abcd) _,
            i = out(reg) i,
            b = out(ymm_reg) _,
            e = out(ymm_reg) _,
            slots = in(reg) slots,
            wide = in(reg) wide,
            q = in(reg) q.wrapping_sub(2 * LEAD as usize),
            end = in(reg) end,
            both = in(ymm_reg) _mm256_set1_epi16(0xE0FFu16 as i16),
            ones = in(ymm_reg) _mm256_set1_epi8(1),
            options(nostack),
        );
        if i == TURN {
            break;
        }
        pp = pp.add(i);
        lp = lp.add(i);
        let (w, r) = (u32::from(*pp & 0xFF), usize::from(*pp >> 8));
        let mut slot = k;
        let mut full = true;
        if k >= 32 {
            // Every slot has gone one place down the list, unless the rank is a negative byte; the one now past the last
            // place gives its slot to the literal's byte
            let rank = _mm256_set1_epi8(pp.cast::<i8>().add(1).read());
            p = _mm256_sub_epi8(p, _mm256_cmpgt_epi8(_mm256_setzero_si256(), rank));
            let e = _mm256_cmpeq_epi8(p, _mm256_set1_epi8(32));
            p = _mm256_andnot_si256(e, p);
            slot = (_mm256_movemask_epi8(e) as u32).trailing_zeros() as usize;
            enter(st, slot, r, rank);
            let c = *slots.add(slot);
            _mm256_storeu_si256(q.add(2 * (c - LEAD) as usize).cast(), v);
            full = (c & (STRIDE - 1)) + w >= STRIDE;
            if !full {
                *slots.add(slot) = c + w;
                *lp = c + w;
            }
        }
        if full {
            *lp = grow(st, q, slot, w, &v);
        }
        v = _mm256_add_epi16(v, _mm256_set1_epi16(w as i16));
        pp = pp.add(1);
        lp = lp.add(1);
    }
    _mm256_store_si256((*st).p.as_mut_ptr().cast(), p);
    _mm256_store_si256((*st).v.as_mut_ptr().cast(), v);
}

/// The byte at list position `r`, 32 or more, takes slot `k`, whose byte was last of the slots and is now the first after
/// them
///
/// # Safety
/// `k < 32`; `32 <= r < 256`, and `rank` is `r` in every byte
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline]
unsafe fn enter(st: *mut State, k: usize, r: usize, rank: __m256i) {
    let t = (*st).tail.as_mut_ptr();
    let mut d = r - 32;
    let name = (*st).name.as_mut_ptr().add(k);
    let (x, y) = (*t.add(d), *name);
    // tail[0..d] one place on: whole blocks from the far end, then 64 bytes of which those past `d` stay. All of it is
    // within `gap` and `tail`, for `d < 224`
    let some = _mm256_set1_epi8(32);
    let mut last = _mm256_sub_epi8(rank, some);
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
    let by = (*st).by.as_mut_ptr();
    let slot = (*st).slots.as_mut_ptr().add(k);
    let c = *by.add(usize::from(x));
    let undo = (*st).undo;
    *(*st).undone.as_mut_ptr().add(undo) = (x, c);
    (*st).undo = undo + 1;
    *by.add(usize::from(y)) = *slot;
    *slot = c;
}

/// A new chunk for slot `k`, whose chunk has no room for `w` ranks more
#[cold]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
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

/// The strip at symbol `at`, literal `i`: its record at `out`. Leaves the function if the run is longer than any block's.
///
/// The last retained rank before it is read back from the queue of the literal before it: a rank below a cursor is
/// never written again. Both cursors are in the log, and a logged cursor's chunk names its byte and what the byte had
/// before the chunk.
macro_rules! strip {
    ($st:ident, $s:ident, $q:ident, $two:ident, $rows:ident, $last:ident, $ten:ident, $at:expr, $i:expr, $out:ident) => {{
        let i = $i;
        let c = _mm256_min_epu8($two, _mm256_loadu_si256($s.add($at + 1).cast()));
        let k = (_mm256_movemask_epi8(_mm256_slli_epi16::<6>(c)) as u32).trailing_zeros();
        if k > 21 {
            return None;
        }
        let w = _bzhi_u32(_mm256_movemask_epi8(_mm256_slli_epi16::<7>(c)) as u32, k) | 1 << k;
        let cur = *(*$st).log.as_ptr().add(i);
        // (if the literal before is a strip too, that strip's)
        let prior = *(*$st).log.as_ptr().add(i - 1) as usize;
        let r = u32::from($q.wrapping_add(2 * prior).wrapping_sub(2 * LEAD as usize + 2).cast::<u16>().read_unaligned());
        let kept = *(*$st).pairs.as_ptr().add(i - 1).cast::<u8>() != 0;
        $last = std::hint::select_unpredictable(kept, r, $last);
        let id = (u64::from(cur) >> ($ten & 63)) as usize;
        let a = *(*$st).owner.as_ptr().add(id);
        *$out = $last.wrapping_add($rows as u32);
        *$out.add(1) = cur.wrapping_add(*(*$st).base.as_ptr().add(id));
        *$out.add(2).cast::<u8>() = a;
        // (the fourth byte is the next record's first)
        $out.add(2).cast::<u8>().add(1).cast::<u32>().write_unaligned(w);
        $out = $out.add(3);
        $rows += u64::from(w);
        *(*$st).thick.as_mut_ptr().add(usize::from(a)) += u64::from(w) | 1 << 32;
    }};
}

/// The records of the batch's strips, those of the `held` entries of `some`.
///
/// # Safety
/// As `append`, after it, for the same batch at `s`; `out` has room for them and one byte.
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[inline(never)]
unsafe fn strips(st: *mut State, s: *const u8, q: *const u8, held: usize, mut out: *mut u32) -> Option<*mut u32> {
    if held == 0 {
        return Some(out);
    }
    let two = _mm256_set1_epi8(2);
    // (with `lead` in it on the way)
    let mut rows = (*st).rows + u64::from((*st).lead);
    let mut last = (*st).last;
    let ten = opaque(10);
    let mut e = (*st).some.as_ptr();
    let (mut far, mut off) = ((*e).0 as usize, (*e).1 as usize);
    let words = (*st).words.as_ptr().cast::<u8>();
    loop {
        let bit = (far as u32).trailing_zeros();
        let (lit, end) = *words.add(off).cast::<(u32, u32)>();
        let i = (end - (lit >> bit).count_ones()) as usize;
        let at = 4 * off + bit as usize;
        // the next: of this set, or the first of the next set
        asm!(
            "lea {t}, [{e} + 8]",
            "blsr {far:e}, {far:e}",
            "cmovz {far:e}, dword ptr [{e} + 8]",
            "cmovz {off:e}, dword ptr [{e} + 12]",
            "cmovz {e}, {t}",
            t = out(reg) _,
            far = inout(reg) far,
            off = inout(reg) off,
            e = inout(reg) e,
            options(readonly, nostack),
        );
        strip!(st, s, q, two, rows, last, ten, at, i, out);
        if (off as i32) < 0 {
            break;
        }
    }
    ((*st).rows, (*st).last) = (rows - u64::from((*st).lead), last);
    Some(out)
}

/// The records of the strips listed, of a batch run again. `shift` is the literals put in before them.
///
/// # Safety
/// As `strips`
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
#[cold]
#[inline(never)]
unsafe fn strips_listed(
    st: *mut State,
    s: *const u8,
    q: *const u8,
    mut l: *const u16,
    end: *const u16,
    shift: usize,
    mut out: *mut u32,
) -> Option<*mut u32> {
    let two = _mm256_set1_epi8(2);
    // (with `lead` in it on the way)
    let mut rows = (*st).rows + u64::from((*st).lead);
    let mut last = (*st).last;
    let ten = opaque(10);
    while l < end {
        let at = usize::from(*l);
        l = l.add(1);
        strip!(st, s, q, two, rows, last, ten, at, index(st, at) + shift, out);
    }
    ((*st).rows, (*st).last) = (rows - u64::from((*st).lead), last);
    Some(out)
}

/// In a batch whose retained rows crossed a multiple of 2^16 the strips past it are 2^16 rows further on.
/// `rows`: the strips' rows before the first of these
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

/// Every queue's length when the retained rows reached the multiple of 2^16 at or before `m1`
#[cold]
#[inline(never)]
unsafe fn cut(st: *mut State, alphabet: &[u8], row: &mut [u32; 256], m1: u32, n: usize) {
    lengths(st, alphabet, row);
    let mut over = m1 & 0xFFFF;
    let mut i = PRE + n;
    while over > 0 {
        i -= 1;
        let w = u32::from((*st).pairs[i] as u8);
        let a = (*st).owner[((*st).log[i] / STRIDE) as usize];
        row[usize::from(a)] -= w.min(over);
        over -= w.min(over);
    }
}

/// Every queue's length now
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

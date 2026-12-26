//! The lookup loops: one lane, two over two blocks, three over three. The assembly is in `lanes.s` and `three.s`.
//!
//! What makes the assembly's reads and writes sound, for each lane, whenever a loop is entered or a run begins in it:
//!
//! 1. Input. A symbol takes at most 20 bits, so a group 125 bytes. `inp` is at most 8 bytes past the next bit's byte, and a refill
//!    reads 8 bytes there. A run begins only where `inp` + 125 bytes a group is at least `MARGIN` = 16 bytes before the end: `go`
//!    sees to that by cutting a run short, a run end by its guard (200 bytes a group, one `lea`). A run end also reads the 8 bytes before
//!    `inp`; they are in the input because a block's header comes before its first symbol.
//! 2. Output. `stop` is at most `MAX_OUT` bytes into the buffer (at an end mark, whose table has no codes, a group more, but nothing
//!    moves there). A lookup writes 4 bytes from the next symbol's place, which is before `stop` and at most `MAX_OUT`; `SLACK` holds the rest.
//! 3. Tables. `tab` is one of `trees`, all of them as `Build` promises; the index is 10 bits, the second level's `at` + `d` bits.
//! 4. Runs. `next` is at most the end mark's record, for a lane never gets past the end mark: it has 50 symbols to come, and no lookup there gives one.
//! 5. Places of symbol 256. One is noted for a symbol at most, and only with a table of 258 symbols, for which `new` reserves `MAX_OUT`.
//!
//! After `new`, only the assembly, `go`, `step`, `put` and `meet` change the registers. The buffers do not move while a lane lives: it has them borrowed.
use crate::head::{Head, GROUP, RUNS, TABLES};
use crate::tree::{LEN_AT, ROOT, SUB_AT, TREE, Tree};

/// What leaves ten bits of a word; the table registers carry it in their low six bits
const SHIFT: u64 = 64 - ROOT as u64;
const _: () = assert!(SHIFT == 54 && std::mem::align_of::<Tree>() % 64 == 0);

/// Bytes the loops may write past the last symbol
pub const SLACK: usize = 4;
/// Bytes that must follow a run's furthest `inp` (point 1)
const MARGIN: usize = 16;

/// A lane's registers and what its run ends read. The layout is the assembly's.
///
/// `lanes.s` says what the first five hold. All addresses are of borrowed buffers whose provenance was exposed in `Lane::new`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Regs {
    buf: u64,
    acc: i64,
    tab: u64,
    stop: u64,
    inp: u64,
    /// the next run's record, and the tables' base + `SHIFT`
    next: u64,
    trees: u64,
    /// `MARGIN` bytes before the input's end
    end: u64,
    /// where the next place of a symbol 256 is noted: the low half of its address
    marks: u64,
}

const _: () = assert!(std::mem::size_of::<Regs>() == 72 && LEN_AT == 4096 && SUB_AT == 4352);

core::arch::global_asm!(include_str!("lanes.s"));
core::arch::global_asm!(include_str!("three.s"));

unsafe extern "sysv64" {
    /// Runs lane 0 of `r` until it cannot go on; what is returned is a `Left`
    fn cfe_lane_one(r: *mut Regs) -> u64;
    /// Runs both until one cannot go on: `Left`, bit 0 the lane
    fn cfe_lane_two(r: *mut Regs) -> u64;
    /// Runs three until one cannot go on: the lane, and 4 if it was the guard
    fn cfe_lane_three(r: *mut Regs) -> u64;
}

/// Why a lane left (bit 1): an entry that is not for the loop, or a run that may read past the input's end
const GUARD: u64 = 2;

/// How a block ended
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// the end of block was read; the bit after it
    Whole(u64),
    /// malformed or cut short: for the shipped decoder to name
    Bad,
}

/// Counts of the loop's exits, for the price's table
#[derive(Default, Clone, Copy, Debug)]
pub struct Exits {
    pub looked: u64,
    pub guard: u64,
    pub split: u64,
    pub careful: u64,
}

/// A block between header and end: the lane and what its exits need
pub struct Lane<'a> {
    r: Regs,
    d: &'a [u8],
    trees: &'a [Tree],
    list: &'a mut [u64; RUNS],
    out: &'a mut Vec<u8>,
    pos256: &'a mut Vec<u32>,
    /// the record that holds the rest of a run cut short
    cut: usize,
    pub exits: Exits,
    pub end: Option<End>,
}

impl<'a> Lane<'a> {
    /// A lane at the first bit after `h`. `list` holds its runs and the end mark, `trees` its tables and, last, the one without codes: all
    /// as `head::read` left them.
    pub fn new(d: &'a [u8], h: &Head, trees: &'a [Tree], list: &'a mut [u64; RUNS], out: &'a mut Vec<u8>, pos256: &'a mut Vec<u32>) -> Lane<'a> {
        let most: usize = MAX_OUT + SLACK;
        out.clear();
        pos256.clear();
        out.reserve(most);
        // (a block has places for symbol 256 only where its alphabet has it)
        pos256.reserve(if h.alpha > 257 { MAX_OUT } else { 0 });
        let r = Regs {
            buf: 0,
            acc: 0,
            tab: 0,
            stop: out.as_mut_ptr().expose_provenance() as u64,
            inp: 0,
            next: list.as_ptr().expose_provenance() as u64,
            trees: trees.as_ptr().expose_provenance() as u64 + SHIFT,
            end: (d.as_ptr().expose_provenance() as u64 + d.len() as u64).saturating_sub(MARGIN as u64),
            marks: pos256.as_mut_ptr().expose_provenance() as u64,
        };
        let mut l = Lane { r, d, trees, list, out, pos256, cut: usize::MAX, exits: Exits::default(), end: None };
        l.step();
        l.go(h.bit);
        l
    }

    /// The index of the record the lane reads next
    fn next(&self) -> usize {
        (self.r.next - self.list.as_ptr().addr() as u64) as usize / 8
    }

    /// The next run, the one before being over
    fn step(&mut self) {
        let x = self.list[self.next()];
        self.r.tab = self.r.trees + (x & 0xffff_ffff);
        self.r.stop += x >> 32;
        self.r.acc -= (x >> 32 << 6) as i64;
        self.r.next += 8;
    }

    /// The table in use, `None` past the last run
    fn table(&self) -> Option<&'a Tree> {
        self.trees[..TABLES].get((self.r.tab - self.r.trees) as usize / TREE)
    }

    /// The next bit
    fn at(&self) -> u64 {
        (self.r.inp - self.d.as_ptr().addr() as u64) * 8 + (self.r.acc & 63) as u64 - 63
    }

    /// Symbols that the run still wants
    fn left(&self) -> usize {
        -(self.r.acc >> 6) as usize
    }

    /// Symbols written
    fn written(&self) -> usize {
        self.r.stop as usize - self.left() - self.out.as_ptr().addr()
    }

    /// Set the lane up at bit `at` if its run cannot read past the input, cutting the run short if need be;
    /// otherwise read the block's rest with care. Either the lane may run after this, or `end` is set.
    fn go(&mut self, at: u64) {
        // a run cut short here before, and not left since: whole again first
        if self.next() == self.cut {
            let rest = self.list[self.cut] >> 32;
            self.r.stop += rest;
            self.r.acc -= (rest << 6) as i64;
            self.r.next += 8;
        }
        self.cut = usize::MAX;
        let (left, part) = (self.left() / GROUP, self.left() % GROUP);
        let byte = (at / 8) as usize;
        // a symbol takes 20 bits at most, so a group 125 bytes; `inp` is 7 bytes on
        let room = self.d.len().saturating_sub(byte + 7 + MARGIN + usize::from(part > 0) * 125) / 125;
        let fits = self.d.len() >= byte + 7 + MARGIN + usize::from(part > 0) * 125;
        if !fits || (left > 0 && room == 0) {
            self.exits.careful += 1;
            self.careful(at);
            return;
        }
        if room < left {
            // the groups that fit; the rest of the run is given back to the list
            self.exits.split += 1;
            let k = self.next() - 1;
            let rest = ((left - room) * GROUP) as u64;
            self.list[k] = self.list[k] & 0xffff_ffff | rest << 32;
            self.cut = k;
            self.r.stop -= rest;
            self.r.acc += (rest << 6) as i64;
            self.r.next = self.list[k..].as_ptr().expose_provenance() as u64;
        }
        let w = u64::from_be_bytes(self.d[byte..byte + 8].try_into().unwrap());
        self.r.buf = w << (at & 7);
        self.r.inp = self.d.as_ptr().addr() as u64 + byte as u64 + 7;
        self.r.acc = self.r.acc & !63 | (7 + (at & 7)) as i64;
    }

    /// Twenty bits at `at`, zeros past the end
    fn peek(&self, at: u64) -> u32 {
        let byte = (at / 8) as usize;
        let w = (0..4).fold(0u32, |v, k| v << 8 | u32::from(self.d.get(byte + k).copied().unwrap_or(0)));
        w << (at & 7) >> 12
    }

    /// Append one symbol; false at the end of block, whose end is then set
    fn put(&mut self, t: &Tree, s: u16, at: u64) -> bool {
        let n = self.written();
        if u32::from(s) + 1 == t.alpha {
            // SAFETY: the lane wrote every byte before its pointer, and never moved it past what was reserved
            unsafe { self.out.set_len(n) };
            let marks = (self.r.marks as usize - self.pos256.as_ptr().addr()) / 4;
            // SAFETY: one was noted for each symbol 256, and there are no more than symbols
            unsafe { self.pos256.set_len(marks) };
            let first = self.out.as_ptr().addr() as u32;
            self.pos256.iter_mut().for_each(|p| *p = p.wrapping_sub(first));
            self.end = Some(End::Whole(at));
            return false;
        }
        assert!(n < MAX_OUT);
        if s == 256 {
            let k = (self.r.marks as usize - self.pos256.as_ptr().addr()) / 4;
            assert!(k < self.pos256.capacity());
            // SAFETY: within the capacity
            unsafe { self.pos256.as_mut_ptr().add(k).write((self.out.as_ptr().addr() + n) as u32) };
            self.r.marks += 4;
        }
        // SAFETY: `n` is below the reserved capacity (`new`)
        unsafe { self.out.as_mut_ptr().add(n).write(s.min(255) as u8) };
        self.r.acc += 64;
        true
    }

    /// After an exit: do by hand what the loop does not, and set the lane up again, or end it
    fn meet(&mut self, guard: bool) {
        let mut at = self.at();
        if guard {
            self.exits.guard += 1;
        } else {
            self.exits.looked += 1;
            // the end of block, no code, or no selectors left
            let Some((t, (s, l))) = self.table().and_then(|t| Some((t, t.walk(self.peek(at))?))) else {
                self.end = Some(End::Bad);
                return;
            };
            at += u64::from(l);
            if !self.put(t, s, at) {
                return;
            }
            if self.left() == 0 {
                self.step();
            }
        }
        self.go(at);
    }

    /// To the block's end a symbol at a time, with the input's end tested after every group, as libbzip2's order of checks has it
    fn careful(&mut self, mut at: u64) {
        while let Some(t) = self.table() {
            while self.left() > 0 {
                let Some((s, l)) = t.walk(self.peek(at)) else { break };
                at += u64::from(l);
                if !self.put(t, s, at) {
                    return;
                }
                if self.left() % GROUP == 0 && at > self.d.len() as u64 * 8 {
                    break;
                }
            }
            if self.left() > 0 || at > self.d.len() as u64 * 8 {
                break;
            }
            self.step();
        }
        self.end = Some(End::Bad);
    }
}

/// The most symbols a block's selectors allow
pub const MAX_OUT: usize = crate::head::MAX_SELECTORS * GROUP;

/// Run a lane to its block's end.
///
/// The caller has seen BMI1 and BMI2 (`able`), as for `two` and `three`.
pub fn one(a: &mut Lane) {
    while a.end.is_none() {
        // SAFETY: points 1 to 5 above; `go` has set the lane up
        let e = unsafe { cfe_lane_one(&mut a.r) };
        a.meet(e & GUARD != 0);
    }
}

/// Run two lanes until both blocks end: together while both live, then the one that is left.
pub fn two<'a>(a: &mut Lane<'a>, b: &mut Lane<'a>) {
    if a.end.is_none() && b.end.is_none() {
        let mut r = [a.r, b.r];
        loop {
            // SAFETY: as in `one`, for each; the lanes share no memory that either writes
            let e = unsafe { cfe_lane_two(r.as_mut_ptr()) };
            (a.r, b.r) = (r[0], r[1]);
            let (x, y) = if e & 1 == 0 { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
            x.meet(e & GUARD != 0);
            // the other lane may have stopped inside a batch: its bits again from where it is
            y.go(y.at());
            if a.end.is_some() || b.end.is_some() {
                break;
            }
            r = [a.r, b.r];
        }
    }
    one(a);
    one(b);
}

/// Run three lanes until all blocks end: together while all live, then the two that are left.
pub fn three<'a>(l: [&mut Lane<'a>; 3]) {
    if l.iter().all(|l| l.end.is_none()) {
        let mut r = [l[0].r, l[1].r, l[2].r];
        while l.iter().all(|l| l.end.is_none()) {
            for k in 0..3 {
                r[k] = l[k].r;
            }
            // SAFETY: as in `two`
            let e = unsafe { cfe_lane_three(r.as_mut_ptr()) };
            for k in 0..3 {
                l[k].r = r[k];
                if e as usize & 3 == k {
                    l[k].meet(e & 4 != 0);
                } else {
                    l[k].go(l[k].at());
                }
            }
        }
    }
    let [a, b, c] = l;
    if a.end.is_some() {
        two(b, c)
    } else if b.end.is_some() {
        two(a, c)
    } else {
        two(a, b)
    }
    [a, b, c].into_iter().for_each(|l| one(l));
}

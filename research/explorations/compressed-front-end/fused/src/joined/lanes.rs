//! The lookup loop. The assembly is in `lanes.s`.
//!
//! What makes the assembly's reads and writes sound whenever the loop is entered or a run begins in it:
//!
//! 1. Input. A symbol takes at most 20 bits, so a group 125 bytes. `inp` is at most 8 bytes past the next bit's byte, and a refill
//!    reads 8 bytes there. A run begins only where `inp` + 125 bytes a group is at least `MARGIN` = 16 bytes before the end: `go`
//!    sees to that by cutting a run short, a run end by its guard (200 bytes a group, one `lea`). A run end also reads the 8 bytes before
//!    `inp`; they are in the input because a block's header comes before its first symbol.
//! 2. Output. `stop` is at most as many bytes into the buffer as the block's runs have symbols, `MAX_OUT` or fewer (at an end mark, whose table has no codes, a group more, but nothing
//!    moves there). A lookup writes 4 bytes from the next symbol's place, which is before `stop` and at most that many; `SLACK` holds the rest.
//! 3. Tables. `tab` is one of `trees`, all of them as `Build` promises; the index is 10 bits, the second level's `at` + `d` bits. A lookup reads one byte
//!    past its entry, after the last one of `root` the first of `len`.
//! 4. Runs. The last record read is the end mark's, for a lane never gets past it: it has 50 symbols to come, and no lookup there gives one. `next` is then
//!    one past that record, perhaps the buffer's end, and nothing is read there.
//! 5. Places of symbol 256. One is noted for a symbol at most, and only with a table of 258 symbols, for which `new` reserves `MAX_OUT`.
//! 6. The list of runs lies in the output buffer, behind the symbols, and is written over as they come; no record is before it was read for the last time. The mark's begins
//!    `SLACK` bytes or more behind the last symbol that the runs may give, and the others lie before it, 8 bytes each (`head::read`). In a run with n runs behind it nothing is
//!    written past its own last symbol and `SLACK`. Each of the n has a group or more, so that lies 50 n + `SLACK` bytes or more before the mark's record, and the next record to be read
//!    8 n before it. The record of a run cut short (`go`) is read twice, and one group or more of that run is still to come then: 50 bytes for its 8.
//!
//! After `new`, only the assembly (`fused.s` too, by the same macros), `go`, `step`, `put` and `meet` change the registers. The buffers do
//! not move while a lane lives: it has the input borrowed and owns the rest, in vectors whose length and capacity nobody changes until the
//! block has ended.
use super::head::{Head, GROUP, TABLES};
use super::tree::{Tree, LEN_AT, ROOT, SUB_AT, TREE};

/// What leaves ten bits of a word; the table registers carry it in their low six bits
const SHIFT: u64 = 64 - ROOT as u64;
const _: () = assert!(SHIFT == 54 && std::mem::align_of::<Tree>() % 64 == 0);

/// Bytes the loops may write past the last symbol
pub const SLACK: usize = 4;
/// Bytes that must follow a run's furthest `inp` (point 1)
const MARGIN: usize = 16;

/// A lane's registers and what its run ends read. The layout is the assembly's.
///
/// `lanes.s` says what the first five hold. All addresses are of buffers whose provenance was exposed in `Lane::new`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Regs {
    buf: u64,
    acc: i64,
    tab: u64,
    inp: u64,
    stop: u64,
    /// the next run's record, and the tables' base + `SHIFT`
    next: u64,
    trees: u64,
    /// `MARGIN` bytes before the input's end
    end: u64,
    /// where the next place of a symbol 256 is noted: the low half of its address
    marks: u64,
}

const _: () = assert!(std::mem::size_of::<Regs>() == 72 && LEN_AT == 4096 && SUB_AT == 4352);

/// Its mangled name is this build's own, and the loop's name and labels are made from it: so any two copies of this crate may be
/// linked into one program, with link-time optimisation too, which makes one text of both copies' assembly. (A `static`, for
/// one is never merged with another of the same value; `used`, or an optimiser may rename it after the text has its name.)
#[used]
static HERE: u8 = 0;

// (The macros' names are given back at the end, for the same reason.)
core::arch::global_asm!(include_str!("lanes.s"), "LANE .L{0}, {0}_lane", ".purgem REFILL", ".purgem PAD", ".purgem BYTES", ".purgem STEP", ".purgem RUNEND", ".purgem ODD", ".purgem TAKE", ".purgem GIVE", ".purgem PUSH", ".purgem ENTER", ".purgem LEAVES", ".purgem ONE", ".purgem LANE", sym HERE);

/// Runs the lane until it cannot go on: `GUARD` if its run may read past the input's end, else 0, and it stands at an entry that is not for the loop
type Loop = unsafe extern "sysv64" fn(r: *mut Regs) -> u64;
pub(super) const GUARD: u64 = 4;

/// The loop of `lanes.s`. Only the assembler knows its name, so it is asked for the address.
fn lane_loop() -> Loop {
    let f: *const ();
    // SAFETY: takes the address of the function that `LANE` has made, of this type, and does nothing else
    unsafe {
        core::arch::asm!("lea {0}, [rip + {1}_lane_one]", out(reg) f, sym HERE, options(pure, nomem, nostack, preserves_flags));
        std::mem::transmute::<*const (), Loop>(f)
    }
}

/// How a block ended
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// the end of block was read; the bit after it
    Whole(u64),
    /// malformed or cut short: for the shipped decoder to name
    Bad,
}

/// A block between header and end: the lane and what its exits need. It owns its tables, runs and output until it ends.
pub struct Lane<'d> {
    pub(super) r: Regs,
    pub d: &'d [u8],
    /// the block's tables, and last the one without codes
    pub trees: Vec<Tree>,
    /// the symbols, and behind them the runs (point 6)
    pub out: Vec<u8>,
    /// where `out` stands: what the loops write by, and what a front reads by that does not wait for the block's end (`fused.rs` says which
    /// bytes)
    pub(super) symbols: *mut u8,
    /// the first run's record, in bytes from there; and how many runs there are
    list: usize,
    runs: usize,
    pub pos256: Vec<u32>,
    /// the symbols of all its runs: the block has no more
    pub(super) most: usize,
    /// the record that holds the rest of a run cut short
    cut: usize,
    pub end: Option<End>,
}

/// A lane's tables, kept between blocks
pub fn trees() -> Vec<Tree> {
    (0..=TABLES).map(|_| Tree::default()).collect()
}

impl<'d> Lane<'d> {
    /// A lane at the first bit after `h`
    ///
    /// # Safety
    /// `h` is what `head::read` made of `d`, and `trees` and `out` are as it left them, not changed since: the assembly follows its runs and its tables unseen. The
    /// processor has BMI1 and BMI2. What `run` then relies on besides is the lane's own: nobody else changes `trees`, `out` or `pos256` before `end` is set.
    pub unsafe fn new(
        d: &'d [u8],
        h: &Head,
        trees: Vec<Tree>,
        mut out: Vec<u8>,
        mut pos256: Vec<u32>,
    ) -> Lane<'d> {
        // (points 2 and 6, seen once more)
        let mark = h.list + h.runs * 8;
        assert!(trees.len() > TABLES && out.is_empty() && mark + 8 <= out.capacity());
        let symbols = out.as_mut_ptr();
        let runs = (0..h.runs).map(|i| {
            // SAFETY: a record that `head::read` wrote, before the mark's
            let x = unsafe { symbols.add(h.list + i * 8).cast::<u64>().read() };
            assert!(x >> 32 >= GROUP as u64);
            (x >> 32) as usize
        });
        let most = runs.sum::<usize>();
        assert!(most <= MAX_OUT && most + SLACK <= mark);
        pos256.clear();
        // (a block has places for symbol 256 only where its alphabet has it)
        pos256.reserve(if h.alpha > 257 { MAX_OUT } else { 0 });
        let r = Regs {
            buf: 0,
            acc: 0,
            tab: 0,
            stop: symbols as usize as u64,
            inp: 0,
            next: (symbols as usize + h.list) as u64,
            trees: trees.as_ptr() as usize as u64 + SHIFT,
            end: (d.as_ptr() as usize as u64 + d.len() as u64).saturating_sub(MARGIN as u64),
            marks: pos256.as_mut_ptr() as usize as u64,
        };
        let mut l = Lane {
            r,
            d,
            trees,
            out,
            symbols,
            list: h.list,
            runs: h.runs,
            pos256,
            most,
            cut: usize::MAX,
            end: None,
        };
        l.step();
        l.go(h.bit);
        l
    }

    /// The index of the record the lane reads next
    fn next(&self) -> usize {
        (self.r.next as usize - self.out.as_ptr() as usize - self.list) / 8
    }

    /// The `i`-th run's record, the mark's behind the last
    fn record(&mut self, i: usize) -> *mut u64 {
        assert!(i <= self.runs);
        // SAFETY: within the buffer (`new`), and aligned
        unsafe { self.symbols.add(self.list + i * 8).cast() }
    }

    /// The next run, the one before being over
    fn step(&mut self) {
        let i = self.next();
        // SAFETY: a record not yet written over (point 6)
        let x = unsafe { self.record(i).read() };
        self.r.tab = self.r.trees + (x & 0xffff_ffff);
        self.r.stop += x >> 32;
        self.r.acc -= (x >> 32 << 6) as i64;
        self.r.next += 8;
    }

    /// The table in use, `None` past the last run
    fn table(&self) -> Option<usize> {
        Some((self.r.tab - self.r.trees) as usize / TREE).filter(|&t| t < TABLES)
    }

    /// The next bit
    fn at(&self) -> u64 {
        (self.r.inp - self.d.as_ptr() as usize as u64) * 8 + (self.r.acc & 63) as u64 - 63
    }

    /// Symbols that the run still wants
    fn left(&self) -> usize {
        -(self.r.acc >> 6) as usize
    }

    /// Symbols written, when the lane stands still. It never goes back
    pub(super) fn written(&self) -> usize {
        self.r.stop as usize - self.left() - self.out.as_ptr() as usize
    }

    /// Set the lane up at bit `at` if its run cannot read past the input, cutting the run short if need be;
    /// otherwise read the block's rest with care. Either the lane may run after this, or `end` is set.
    fn go(&mut self, at: u64) {
        // a run cut short here before, and not left since: whole again first
        if self.next() == self.cut {
            // SAFETY: the lane has not come to the record again since it was written below (point 6)
            let rest = unsafe { self.record(self.cut).read() } >> 32;
            self.r.stop += rest;
            self.r.acc -= (rest << 6) as i64;
            self.r.next += 8;
        }
        self.cut = usize::MAX;
        let (left, part) = (self.left() / GROUP, self.left() % GROUP);
        let byte = (at / 8) as usize;
        // a symbol takes 20 bits at most, so a group 125 bytes; `inp` is 7 bytes on
        let room = self
            .d
            .len()
            .saturating_sub(byte + 7 + MARGIN + usize::from(part > 0) * 125)
            / 125;
        let fits = self.d.len() >= byte + 7 + MARGIN + usize::from(part > 0) * 125;
        if !fits || (left > 0 && room == 0) {
            self.careful(at);
            return;
        }
        if room < left {
            // the groups that fit; the rest of the run is given back to the list
            let k = self.next() - 1;
            let rest = ((left - room) * GROUP) as u64;
            let record = self.record(k);
            // SAFETY: the run's own record; a group or more of it is still to come, so no symbol is there yet and none will be before it is read again (point 6)
            unsafe { record.write(record.read() & 0xffff_ffff | rest << 32) };
            self.cut = k;
            self.r.stop -= rest;
            self.r.acc += (rest << 6) as i64;
            self.r.next = record as usize as u64;
        }
        let w = u64::from_be_bytes(self.d[byte..byte + 8].try_into().unwrap());
        self.r.buf = w << (at & 7);
        self.r.inp = self.d.as_ptr() as usize as u64 + byte as u64 + 7;
        self.r.acc = self.r.acc & !63 | (7 + (at & 7)) as i64;
    }

    /// Twenty bits at `at`, zeros past the end
    fn peek(&self, at: u64) -> u32 {
        let byte = (at / 8) as usize;
        let w = (0..4).fold(0u32, |v, k| {
            v << 8 | u32::from(self.d.get(byte + k).copied().unwrap_or(0))
        });
        w << (at & 7) >> 12
    }

    /// Append one symbol; false at the end of block, whose end is then set
    fn put(&mut self, t: usize, s: u16, at: u64) -> bool {
        let n = self.written();
        if u32::from(s) + 1 == self.trees[t].alpha {
            // SAFETY: the lane wrote every byte before its pointer, and never moved it past what was reserved
            unsafe { self.out.set_len(n) };
            let marks = (self.r.marks as usize - self.pos256.as_ptr() as usize) / 4;
            // SAFETY: one was noted for each symbol 256, and there are no more than symbols
            unsafe { self.pos256.set_len(marks) };
            let first = self.out.as_ptr() as usize as u32;
            self.pos256
                .iter_mut()
                .for_each(|p| *p = p.wrapping_sub(first));
            self.end = Some(End::Whole(at));
            return false;
        }
        // (before the next record, which has not been read: point 6)
        assert!(n < self.list + self.next() * 8);
        if s == 256 {
            let k = (self.r.marks as usize - self.pos256.as_ptr() as usize) / 4;
            assert!(k < self.pos256.capacity());
            // SAFETY: within the capacity
            unsafe {
                self.pos256
                    .as_mut_ptr()
                    .add(k)
                    .write((self.out.as_ptr() as usize + n) as u32)
            };
            self.r.marks += 4;
        }
        // SAFETY: `n` is before a record, so within the buffer
        unsafe { self.out.as_mut_ptr().add(n).write(s.min(255) as u8) };
        self.r.acc += 64;
        true
    }

    /// After an exit: do by hand what the loop does not, and set the lane up again, or end it
    pub(super) fn meet(&mut self, guard: bool) {
        let mut at = self.at();
        if guard {
        } else {
            // the end of block, no code, or no selectors left
            let Some((t, (s, l))) = self
                .table()
                .and_then(|t| Some((t, self.trees[t].walk(self.peek(at))?)))
            else {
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
                let Some((s, l)) = self.trees[t].walk(self.peek(at)) else {
                    break;
                };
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
pub const MAX_OUT: usize = super::head::MAX_SELECTORS * GROUP;

/// Runs the lane to its block's end
///
/// # Safety
/// It is from `Lane::new`, whose contract still holds.
pub unsafe fn run(l: &mut Lane) -> End {
    let lane = lane_loop();
    loop {
        if let Some(end) = l.end {
            return end;
        }
        // SAFETY: points 1 to 5 above; `new` or `go` has set the lane up
        let why = unsafe { lane(&mut l.r) };
        l.meet(why == GUARD);
    }
}

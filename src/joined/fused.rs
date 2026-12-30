//! A block's lookups and its own literal front in one loop, and the block as the front sees it while a lane still reads it. The assembly
//! is in `fused.s`.
//!
//! # Which bytes of the symbols may be read when
//!
//! The lane writes the symbols through `Lane::symbols`, and the front reads them through the same pointer. No reference to them is made
//! before the block has ended. Both run on one thread, so the lane stands still whenever the front reads. When it stands still at
//! `Lane::written` symbols:
//!
//! - the bytes before that place are the block's symbols and are never written again. A lookup stores from the next symbol's place on, and
//!   a run's end only gives back what lies past the run;
//! - the bytes from there on are anything: up to three that a lookup stored for nothing, and what an earlier block left.
//!
//! So the front reads below `Feed::len`, which `Feed::upto` alone sets, to `written` or to the whole block's length, and which is never
//! made less. The turns themselves read no symbol: the front has made pairs of them before.
//!
//! # What the turns rest on
//!
//! 1. The lookups: points 1 to 5 of `lanes.rs`. `turns` and `solo` enter the loops only with a lane that `Lane::new`, `go` or an exit at a
//!    batch's border has set up, and every other exit goes through `meet`, which sets it up again. A turn has three whole batches of four
//!    lookups, and is entered at its first; so each batch begins with as many bits as in the lane's own loop. An exit in its middle leaves
//!    the lane exact, and the next turn begins with a whole batch once more.
//! 2. The literals: what `dense::append` asks for, 32 slots. The front has seen to it by symbols that are written, before the turns that
//!    need it: `dense::beside` looks at the alphabet, the level and the queues' room; `dense::structure` lets no rank past the alphabet;
//!    `dense::end_pairs` puts literals of no width behind a batch's last. None of it says that the block is sound, and nothing here takes
//!    it to be.
//! 3. A turn begins at a pair below `end` and reads 16; it writes as many entries of the log. `end_pairs` and `PAST` have both.
//! 4. The two halves write to different places: the lane to the symbols and its own `Regs`, the literals to `State` and the queues. A block
//!    with a symbol 256 in its alphabet is not read here (`dense::beside`). These loops have no way for that symbol: they would leave it to
//!    `meet`, as they leave what no code is.
//! 5. `far` is called with the stack as its convention wants it, and with every register of the lane kept. It never unwinds: what it holds
//!    while it runs ends the program when a panic drops it. (The compiler does that for an `extern "sysv64"` function only from 1.81 on.)
use super::lanes::{run, End, Lane, Regs, GUARD};

/// Its mangled name makes this file's names in assembly, as `lanes::HERE` does that file's
#[used]
static HERE: u8 = 0;

core::arch::global_asm!(
    include_str!("lanes.s"),
    include_str!("fused.s"),
    "FUSED .L{0}, {0}, {1}",
    ".purgem REFILL", ".purgem PAD", ".purgem BYTES", ".purgem STEP", ".purgem RUNEND", ".purgem ODD", ".purgem TAKE", ".purgem GIVE", ".purgem PUSH", ".purgem ENTER",
    ".purgem LEAVES", ".purgem ONE", ".purgem LANE", ".purgem LITERAL", ".purgem CARRY", ".purgem LOOK", ".purgem LOOKR", ".purgem RARE", ".purgem RARER", ".purgem DEEP",
    ".purgem TURNS", ".purgem GOAL", ".purgem FUSED",
    sym HERE,
    sym super::dense::far,
);

/// What the turns read: the lane, and the literals to append. The layout is the assembly's
#[repr(C)]
struct Turns {
    lane: Regs,
    lits: Literals,
}

/// Literals to append, as `dense::append` has them. Every pointer but `queues` is into one `State`
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Literals {
    /// the next one, its place in the log, and the end of all
    pub(super) pairs: *const u16,
    pub(super) log: *mut u32,
    pub(super) end: *const u16,
    pub(super) slots: *mut u32,
    /// the queues' buffer less `LEAD` ranks
    pub(super) queues: *mut u8,
}

/// What the lane up to a goal reads: the lane, and an address
#[repr(C)]
struct Goal {
    lane: Regs,
    goal: u64,
}

const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(Turns, lits) == 72 && offset_of!(Goal, goal) == 72);
    assert!(offset_of!(Literals, log) == 8 && offset_of!(Literals, end) == 16);
    assert!(offset_of!(Literals, slots) == 24 && offset_of!(Literals, queues) == 32);
};

/// Both return `DONE` once they have done what they were asked for, else what the lane's own loop returns
const DONE: u64 = 8;

/// The loop of turns
fn turns_loop() -> unsafe extern "sysv64" fn(*mut Turns) -> u64 {
    let f: *const ();
    // SAFETY: takes the address of the function that `TURNS` has made, of this type, and does nothing else
    unsafe {
        core::arch::asm!("lea {0}, [rip + {1}_turns]", out(reg) f, sym HERE, options(pure, nomem, nostack, preserves_flags));
        std::mem::transmute(f)
    }
}

/// The lane's own loop up to a goal
fn goal_loop() -> unsafe extern "sysv64" fn(*mut Goal) -> u64 {
    let f: *const ();
    // SAFETY: the same of `GOAL`
    unsafe {
        core::arch::asm!("lea {0}, [rip + {1}_goal]", out(reg) f, sym HERE, options(pure, nomem, nostack, preserves_flags));
        std::mem::transmute(f)
    }
}

/// A block's symbols as the front asks for them: all there, or some, and a lane that reads the others
pub(super) struct Feed<'a, 'd> {
    at: *const u8,
    len: usize,
    lane: Option<&'a mut Lane<'d>>,
}

impl<'a, 'd> Feed<'a, 'd> {
    /// A block that has been read
    pub(super) fn whole(syms: &'a [u8]) -> Self {
        Feed {
            at: syms.as_ptr(),
            len: syms.len(),
            lane: None,
        }
    }

    /// The block of a lane, whatever it has read of it
    ///
    /// # Safety
    /// The lane is from `Lane::new`, whose contract holds for `'a`; the processor has AVX2 and LZCNT besides.
    pub(super) unsafe fn of(lane: &'a mut Lane<'d>) -> Self {
        Feed {
            at: lane.symbols,
            len: 0,
            lane: Some(lane),
        }
    }

    /// Where the symbols stand. What `upto` last returned are there to be read
    pub(super) fn at(&self) -> *const u8 {
        self.at
    }

    /// Whether a lane is still reading
    pub(super) fn reads(&self) -> bool {
        self.lane.is_some()
    }

    /// All symbols, once `upto(usize::MAX)` has returned
    pub(super) fn all(&self) -> &[u8] {
        assert!(!self.reads());
        // SAFETY: the block has been read, so these are its symbols, and nobody writes them while the lane, or the slice, is borrowed
        unsafe { std::slice::from_raw_parts(self.at, self.len) }
    }

    /// How many symbols there are, once there are `n` or the block has ended: its lane reads on alone for them. `None` for a block found
    /// bad
    pub(super) fn upto(&mut self, n: usize) -> Option<usize> {
        let Some(lane) = &mut self.lane else {
            return Some(self.len);
        };
        if n == usize::MAX {
            // SAFETY: the lane is as `of` asks, and stands as point 1 has it
            unsafe { run(lane) };
        }
        while lane.end.is_none() && lane.written() < n {
            // SAFETY: the same
            unsafe { solo(lane, n) };
        }
        match lane.end {
            None => self.len = lane.written(),
            Some(End::Whole(_)) => {
                self.len = lane.out.len();
                self.lane = None;
            }
            Some(End::Bad) => return None,
        }
        Some(self.len)
    }

    /// Appends literals by turns, with lookups beside them, for as long as the lane reads on: how many. The others are left as they were
    ///
    /// # Safety
    /// What `dense::append` asks for from `lits.pairs` to `lits.end`, with 32 slots
    pub(super) unsafe fn turns(&mut self, lits: Literals) -> usize {
        let Some(lane) = &mut self.lane else {
            return 0;
        };
        let turns = turns_loop();
        let mut t = Turns { lane: lane.r, lits };
        while t.lits.pairs < t.lits.end && lane.end.is_none() {
            t.lane = lane.r;
            #[cfg(test)]
            let (from, before) = (t.lits.pairs, lane.written());
            // SAFETY: points 1 to 5 above
            let why = unsafe { turns(&mut t) };
            lane.r = t.lane;
            // SAFETY: both are pairs of the same batch
            #[cfg(test)]
            seen::note(why, unsafe { t.lits.pairs.offset_from(from) } as usize % 16);
            #[cfg(test)]
            seen::read(lane.written() - before);
            if why != DONE {
                lane.meet(why == GUARD);
            }
        }
        // SAFETY: both are pairs of the same batch
        unsafe { t.lits.pairs.offset_from(lits.pairs) as usize }
    }
}

/// The lane alone, until it has `n` symbols or a few more, or cannot go on
///
/// # Safety
/// As `lanes::run`, and the lane has not ended
unsafe fn solo(lane: &mut Lane, n: usize) {
    let mut g = Goal {
        lane: lane.r,
        goal: lane.symbols as usize as u64 + n as u64,
    };
    // SAFETY: the caller's; the goal is only compared with
    let why = unsafe { goal_loop()(&mut g) };
    #[cfg(test)]
    seen::alone(why);
    lane.r = g.lane;
    // (at the goal it stands as it does at its guard: exact, and to be set up again)
    lane.meet(why == GUARD || why == DONE);
}

/// Why turns were left on this thread, and with how many of a turn's literals done; the symbols that they have read; why the lane alone
/// stopped; and calls of `far`
#[cfg(test)]
pub(super) mod seen {
    use std::cell::Cell;

    thread_local! {
        static AT: [Cell<[usize; 16]>; 9] = const { [const { Cell::new([0; 16]) }; 9] };
        static READ: Cell<usize> = const { Cell::new(0) };
        static ALONE: Cell<[usize; 9]> = const { Cell::new([0; 9]) };
        static FAR: Cell<usize> = const { Cell::new(usize::MAX) };
    }

    pub(super) fn note(why: u64, literals: usize) {
        AT.with(|a| {
            let mut x = a[why as usize].get();
            x[literals] += 1;
            a[why as usize].set(x);
        });
    }

    pub(super) fn read(symbols: usize) {
        READ.with(|r| r.set(r.get() + symbols));
    }

    pub(super) fn alone(why: u64) {
        ALONE.with(|a| {
            let mut x = a.get();
            x[why as usize] += 1;
            a.set(x);
        });
    }

    /// How often the lane alone stopped for each reason, since it was last asked
    pub(in crate::joined) fn alones() -> [usize; 9] {
        ALONE.with(Cell::take)
    }

    /// `far` has been called: a panic, if one is due
    pub(in crate::joined) fn far() {
        let left = FAR.get();
        FAR.set(left.wrapping_sub(1));
        assert!(left != 0, "a panic below the assembly");
    }

    /// The call of `far` after `n` more is to panic
    pub(in crate::joined) fn panic_after(n: usize) {
        FAR.set(n);
    }

    /// The symbols, since it was last asked
    pub(in crate::joined) fn symbols() -> usize {
        READ.with(Cell::take)
    }

    /// How often for `why`, by the literals done, since it was last asked
    pub(in crate::joined) fn take(why: u64) -> [usize; 16] {
        AT.with(|a| a[why as usize].take())
    }
}

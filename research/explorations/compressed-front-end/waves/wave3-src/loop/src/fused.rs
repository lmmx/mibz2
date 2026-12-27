//! The fused turns' other half: what calls them. `Feed` is the block's lane as the front sees it.
use crate::dense::{OFF_BY, OFF_DEEP, OFF_NAME, OFF_P, OFF_TAIL, OFF_V};
use crate::lanes::{Lane, Regs};
use std::cell::RefCell;

std::arch::global_asm!(
    ".set OBJ, 1",
    ".set ST_P, {p}", ".set ST_V, {v}", ".set ST_TAIL, {tail}", ".set ST_NAME, {name}", ".set ST_BY, {by}", ".set ST_DEEP, {deep}",
    include_str!("lanes.s"),
    "ONE .L, cfe_lane_one",
    "GOAL .L, cfe_lane_goal",
    include_str!("fused.s"),
    p = const OFF_P, v = const OFF_V, tail = const OFF_TAIL, name = const OFF_NAME, by = const OFF_BY, deep = const OFF_DEEP,
);

unsafe extern "sysv64" {
    pub fn cfe_lane_one(r: *mut Regs) -> u64;
    fn cfe_lane_goal(c: *mut Ctx) -> u64;
}
include!("turns.rs");

/// What the assembly reads: the lane; then the turn's pairs, log, end of pairs, goal (an address), slots, buffer less `LEAD`
#[repr(C)]
#[derive(Default)]
pub struct Ctx {
    r: Regs,
    x: [u64; 6],
}
const _: () = assert!(std::mem::offset_of!(Ctx, x) == 72);

type Turn = unsafe extern "sysv64" fn(*mut Ctx) -> u64;

#[derive(Default, Debug, Clone, Copy)]
pub struct Counts {
    pub solo_calls: u64,
    pub solo_symbols: u64,
    pub fused_calls: u64,
    pub fused_symbols: u64,
    pub fused_literals: u64,
    pub meets: u64,
}

pub struct Feed<'a, 'd> {
    pub lane: Lane<'d>,
    base: *const u8,
    turn: Option<Turn>,
    pub counts: Counts,
    /// symbols that a solo stretch reads past what is asked for
    ahead: usize,
    /// symbols before the first batch, and those that the batch after the present one wants
    pub first: usize,
    pub want: usize,
    /// with the turn `auto`: turns so far, each as its lookups, and the symbols they gave
    auto: bool,
    looked: usize,
    gave: usize,
    pub used: [u32; 3],
    p: std::marker::PhantomData<&'a ()>,
}

impl<'d> Feed<'_, 'd> {
    pub fn new(lane: Lane<'d>, name: &str, ahead: usize) -> Self {
        let base = lane.out.as_ptr();
        let turn = TURNS.iter().find(|t| t.0 == name || name.starts_with("auto") && t.0 == "e16x12").map(|t| t.1);
        let auto = name.starts_with("auto");
        // (two symbols a lookup until it is known)
        Feed { lane, base, turn, counts: Counts::default(), ahead, first: if auto { 2048 + 128 } else { 4096 + 128 }, want: 0, auto, looked: 64, gave: 128, used: [0; 3], p: std::marker::PhantomData }
    }

    fn ended(&self) -> bool {
        self.lane.end.is_some()
    }

    /// Symbols there are, once there are `n` at least or the block has ended
    pub fn upto(&mut self, n: usize) -> usize {
        while !self.ended() && self.lane.written() < n {
            self.counts.solo_calls += 1;
            let before = self.lane.written();
            let e = if n == usize::MAX {
                // SAFETY: the lane is as `go` or an exit at a batch's border left it
                unsafe { cfe_lane_one(&mut self.lane.r) }
            } else {
                let mut c = Ctx { r: self.lane.r, x: [0, 0, 0, self.base as u64 + n as u64, 0, 0] };
                // SAFETY: the same
                let e = unsafe { cfe_lane_goal(&mut c) };
                self.lane.r = c.r;
                e
            };
            self.counts.solo_symbols += (self.lane.written() - before) as u64;
            if e == 8 {
                self.lane.go(self.lane.at());
            } else {
                self.lane.meet(e & 4 != 0);
            }
        }
        if self.ended() { self.lane.out.len() } else { self.lane.written() }
    }

    /// All symbols of a block that has ended
    pub fn all(&self) -> &'static [u8] {
        assert!(self.ended());
        // SAFETY: for this harness: the buffer outlives the front's use of it
        unsafe { std::slice::from_raw_parts(self.base, self.lane.out.len()) }
    }

    pub fn turn(&mut self, literals: usize, wide: bool) -> Option<(Turn, usize)> {
        if self.ended() {
            return None;
        }
        let turn = self.turn?;
        if !self.auto {
            return Some((if wide { cfe_fuse_w16x12 } else { turn }, 12));
        }
        // the lookups a turn that would bring the symbols that the next batch wants
        let need = (self.want + self.ahead).saturating_sub(self.lane.written());
        let turns = literals.div_ceil(16);
        let have = turns * self.gave;
        let x = need * self.looked;
        let k = if x > have * 12 { 2 } else { 1 };
        self.used[k] += 1;
        if wide {
            return Some(if k == 2 { (cfe_fuse_w16x16, 16) } else { (cfe_fuse_w16x12, 12) });
        }
        Some([(AUTO[0], 8), (AUTO[1], 12), (AUTO[2], 16)][k])
    }

    /// Runs turns until the pairs or the lane end. The first pair not done
    ///
    /// # Safety
    /// `x` as `dense::both` makes it
    pub unsafe fn run(&mut self, (t, looks): (Turn, usize), x: [u64; 6]) -> u64 {
        let mut c = Ctx { r: self.lane.r, x };
        let before = self.lane.written();
        // SAFETY: the caller's
        let e = unsafe { t(&mut c) };
        self.lane.r = c.r;
        self.counts.fused_calls += 1;
        self.counts.fused_symbols += (self.lane.written() - before) as u64;
        self.counts.fused_literals += (c.x[0] - x[0]) / 2;
        self.gave += self.lane.written() - before;
        self.looked += (c.x[0] - x[0]) as usize / 32 * looks;
        if e != 8 {
            self.counts.meets += 1;
            self.lane.meet(e & 4 != 0);
        }
        c.x[0]
    }
}

static AUTO: [Turn; 3] = [cfe_fuse_e16x8, cfe_fuse_e16x12, cfe_fuse_e16x16];

thread_local! {
    pub static NOTES: RefCell<Option<Vec<u64>>> = const { RefCell::new(None) };
}

pub fn hash(x: impl Iterator<Item = u64>) -> u64 {
    x.fold(0xcbf2_9ce4_8422_2325, |h, x| (h ^ x).wrapping_mul(0x100_0000_01b3).rotate_left(23))
}

/// For the comparison of logs, slots and `P` after every batch's appends
#[inline(always)]
pub fn note(f: impl FnOnce() -> u64) {
    if CHECKING.load(std::sync::atomic::Ordering::Relaxed) {
        slow(f());
    }
}
pub static CHECKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cold]
#[inline(never)]
fn slow(x: u64) {
    NOTES.with_borrow_mut(|n| n.get_or_insert_default().push(x));
}

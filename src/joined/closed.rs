//! Blocks whose input, symbols, queues and tables each end right before a closed page: a byte read or written past one of them ends the
//! test program. (`lanes.rs` and `fused.rs` say what keeps the loops inside; no answer shows when they are not.)
use super::made::coded;
use super::tests::{encoded, in_turn, on, some_runs, Pair, Rng};
use super::{fused::seen, lanes::GUARD};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;

extern "C" {
    fn mmap(at: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
}
const PAGE: usize = 4096;
/// Addresses for all that is ever asked for, 2 GB so far: none is used twice, so what is given back stays closed
const ARENA: usize = 1 << 34;
const OPEN: i32 = 3;
const CLOSED: i32 = 0;
/// private, anonymous, no room kept for it; and at this address
const NEW: i32 = 0x4022;
const THERE: i32 = NEW | 0x10;

static FROM: OnceLock<usize> = OnceLock::new();
static USED: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// The allocator of the crate's test program: the system's, but for what a thread asks for inside `closed`
struct Closed;

#[global_allocator]
static CLOSED_PAGES: Closed = Closed;

/// The open pages of `l` at `p`
fn pages(p: *mut u8, l: Layout) -> (*mut u8, usize) {
    (
        p.wrapping_sub(p as usize % PAGE),
        l.size().next_multiple_of(PAGE),
    )
}

fn ours(p: *mut u8) -> bool {
    FROM.get()
        .is_some_and(|&from| (p as usize).wrapping_sub(from) < ARENA)
}

// SAFETY: outside `closed` it is the system's allocator, and what that one gave goes back to it. Inside, every block has pages of its own from
// addresses that nothing else has, `l.size()` bytes that end at the last multiple of `l.align()` where they fit; the pages are zeros
unsafe impl GlobalAlloc for Closed {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !ON.get() || l.align() > PAGE {
            return System.alloc(l);
        }
        let n = l.size().next_multiple_of(PAGE);
        let at = USED.fetch_add(n + PAGE, Relaxed);
        assert!(at + n + PAGE <= ARENA);
        let at = (FROM.get().unwrap() + at) as *mut u8;
        if mmap(at, n, OPEN, THERE, -1, 0) != at {
            return std::ptr::null_mut();
        }
        at.add((n - l.size()) / l.align() * l.align())
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if ON.get() && l.align() <= PAGE {
            self.alloc(l)
        } else {
            System.alloc_zeroed(l)
        }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if ours(p) {
            let (at, n) = pages(p, l);
            mmap(at, n, CLOSED, THERE, -1, 0);
        } else {
            System.dealloc(p, l);
        }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if !ON.get() && !ours(p) {
            return System.realloc(p, l, n);
        }
        let to = self.alloc(Layout::from_size_align_unchecked(n, l.align()));
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(p, to, n.min(l.size()));
            self.dealloc(p, l);
        }
        to
    }
}

/// All that `f` asks for on this thread ends right before a closed page (or as near as its alignment lets it: bytes always do)
fn closed<T>(f: impl FnOnce() -> T) -> T {
    /// (a panic in `f` must not leave it on)
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            ON.set(false);
        }
    }
    FROM.get_or_init(|| {
        // SAFETY: new pages, at an address of the system's choice
        let p = unsafe { mmap(std::ptr::null_mut(), ARENA, CLOSED, NEW, -1, 0) };
        assert_ne!(p as isize, -1, "no addresses");
        p as usize
    });
    ON.set(true);
    let _off = Off;
    f()
}

/// `Pair::check` with new buffers: the input as it is and not a byte more, room for the symbols that the lane asks for, the queues'
/// buffer of a block of this level
struct Shut(Pair);

impl Shut {
    fn check(&mut self, what: &str, d: &[u8]) -> [bool; 3] {
        let d = closed(|| d.to_vec());
        self.0.syms = Default::default();
        closed(|| self.0.check(what, &d))
    }
}

/// Codes of 20 bits alone, the most input that symbols take, and the input cut at each of its last 500 bytes, and anywhere: the lane leaves
/// its loops in time, beside the front and alone
#[test]
fn an_input_of_the_longest_codes_cut_anywhere() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x20);
    let mut x = Shut(closed(|| Pair::new(k)));
    let kinds = 100;
    let syms: Vec<u16> = (0..6_400).map(|i| 2 + (i * 7 % 90) as u16).collect();
    // (runs of one group and of many: the guard counts by the run)
    for turn in [1, 40] {
        let of: Vec<usize> = (0..128).map(|i| i / turn % 2).collect();
        let tables = [0, 1].map(|_| vec![20; kinds + 2]);
        let d = coded(0, kinds, &tables, &of, &syms).bytes;
        let _ = (seen::take(GUARD), seen::alones());
        let near = (0..500).map(|i| d.len() - i);
        let any = (0..300).map(|_| 2_000 + rng.below(d.len() - 2_500));
        for n in near.chain(any.collect::<Vec<_>>()) {
            let what = format!("runs of {turn} groups, {n} bytes of {}", d.len());
            assert_eq!(x.check(&what, &d[..n]), [false; 3], "{what}");
        }
        let (beside, alone) = (seen::take(GUARD), seen::alones()[GUARD as usize]);
        assert!(beside.iter().sum::<usize>() > 100, "{beside:?}");
        assert!(alone > 100, "{alone}");
    }
}

/// Blocks that have as many symbols as their selectors allow, and no end: the last lookup stores its bytes behind the last symbol
#[test]
fn symbols_up_to_the_last_that_there_may_be() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x5);
    let mut x = Shut(closed(|| Pair::new(k)));
    for case in 0..40 {
        let kinds = 5 + rng.below(200);
        let groups = 82 + rng.below(200);
        let syms = some_runs(&mut rng, kinds, 5, groups * 50, 90_000);
        let tables = [0, 1].map(|_| super::made::balanced(kinds + 2));
        let of: Vec<usize> = (0..groups).map(|i| i * case / 40 % 2).collect();
        let mut b = coded(0, kinds, &tables, &of, &syms);
        (0..200).for_each(|i| b.push(i * 37 % 256, 8));
        let what = format!("{groups} groups of {kinds}");
        assert_eq!(x.check(&what, &b.bytes), [false; 3], "{what}");
    }
}

/// Blocks that want more chunks than the queues' buffer has: the last one ends less than a chunk before the buffer's end
#[test]
fn queues_up_to_the_last_chunk() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0xc);
    let mut x = Shut(closed(|| Pair::new(k)));
    for case in 0..12 {
        let kinds = 235 + rng.below(16);
        let head = some_runs(&mut rng, kinds, 5, 4_100, 20_000);
        // (304 chunks, of which each byte has one, and one belongs to none; 63 times 16 ranks fill one)
        let turns = (303 - kinds) * 63 + 100 + rng.below(200);
        let d = encoded(&mut rng, 5, kinds, &in_turn(&head, turns));
        let what = format!("case {case}: {turns} times 16 rows, {kinds} bytes");
        assert_eq!(x.check(&what, &d), [true, false, true], "{what}");
        assert!(x.0.spent, "{what}");
    }
}

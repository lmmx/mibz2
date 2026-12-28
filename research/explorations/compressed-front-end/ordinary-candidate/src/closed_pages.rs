//! (test only) The test program's allocator: the system's, but it knows what each thread holds, and
//! what a thread asks for inside `closed` ends right before a page that may not be touched.
//!
//! A kernel that reads or writes a byte past such a buffer ends the program, where no answer would
//! show it. (`runs::windows`, `runs::by_rows`, `open::count`, `rle::listed`.)
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;

extern "C" {
    fn mmap(at: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
}
const PAGE: usize = 4096;
/// Addresses for all that is ever asked for: none is used twice, so what is given back stays closed
const ARENA: usize = 1 << 41;
const OPEN: i32 = 3;
const CLOSED: i32 = 0;
/// private, anonymous, no room kept for it; and at this address
const NEW: i32 = 0x4022;
const THERE: i32 = NEW | 0x10;

static FROM: OnceLock<usize> = OnceLock::new();
static USED: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    /// what this thread has asked for and not given back, and the most that this ever was
    static NOW: Cell<isize> = const { Cell::new(0) };
    static MOST: Cell<isize> = const { Cell::new(0) };
    /// the largest block that this thread has given back
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

struct Closed;

#[global_allocator]
static CLOSED_PAGES: Closed = Closed;

fn more(n: isize) {
    NOW.set(NOW.get() + n);
    MOST.set(MOST.get().max(NOW.get()));
}

fn ours(p: *mut u8) -> bool {
    FROM.get()
        .is_some_and(|&from| (p as usize).wrapping_sub(from) < ARENA)
}

// SAFETY: outside `closed` it is the system's allocator, and what that one gave goes back to it.
// Inside, every block has pages of its own from addresses that nothing else has, `l.size()` bytes
// that end at the last multiple of `l.align()` where they fit; the pages are zeros
unsafe impl GlobalAlloc for Closed {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        more(l.size() as isize);
        if !ON.get() || l.align() > PAGE {
            return System.alloc(l);
        }
        let n = l.size().next_multiple_of(PAGE);
        let at = USED.fetch_add(n + PAGE, Relaxed);
        if at + n + PAGE > ARENA {
            return std::ptr::null_mut();
        }
        let at = (FROM.get().unwrap() + at) as *mut u8;
        if mmap(at, n, OPEN, THERE, -1, 0) != at {
            return std::ptr::null_mut();
        }
        at.add((n - l.size()) / l.align() * l.align())
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if ON.get() && l.align() <= PAGE {
            return self.alloc(l);
        }
        more(l.size() as isize);
        System.alloc_zeroed(l)
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        more(-(l.size() as isize));
        LARGEST.set(LARGEST.get().max(l.size()));
        if ours(p) {
            let at = p.wrapping_sub(p as usize % PAGE);
            mmap(at, l.size().next_multiple_of(PAGE), CLOSED, THERE, -1, 0);
        } else {
            System.dealloc(p, l);
        }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if !ON.get() && !ours(p) {
            // (what it grows by, as if in place: the old block and the new one share their pages)
            more(n as isize - l.size() as isize);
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

/// All that `f` asks for on this thread ends right before a closed page (or as near as its
/// alignment lets it: bytes always do)
pub(crate) fn closed<T>(f: impl FnOnce() -> T) -> T {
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

/// What `f` gives; the bytes that this thread holds more after it than before it; and the most that
/// it held more at any time in between
pub(crate) fn counted<T>(f: impl FnOnce() -> T) -> (T, isize, isize) {
    let (before, most) = (NOW.get(), MOST.get());
    MOST.set(before);
    let got = f();
    let (held, peak) = (NOW.get() - before, MOST.get() - before);
    MOST.set(most.max(MOST.get()));
    (got, held, peak)
}

/// What this thread has asked for and not given back: what another one gave back counts as held
pub(crate) fn held() -> isize {
    NOW.get()
}

/// The most that `held` ever was
pub(crate) fn most_held() -> isize {
    MOST.get()
}

/// The largest block that this thread has given back, whole: one that is cut where it lies does not
/// count
pub(crate) fn largest_given_back() -> usize {
    LARGEST.get()
}

/// xorshift, for made cases
pub(crate) struct Rnd(pub(crate) u64);

impl Rnd {
    pub(crate) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 9) % n.max(1) as u64) as usize
    }

    pub(crate) fn one_of<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

#[test]
fn what_is_held_is_counted_and_a_closed_buffer_ends_at_its_page() {
    let (v, held, peak) = counted(|| {
        let v: Vec<u8> = Vec::with_capacity(1000);
        drop(Vec::<u64>::with_capacity(500));
        v
    });
    assert_eq!((held, peak), (1000, 5000));
    let ((), held, peak) = counted(|| drop(v));
    assert_eq!((held, peak), (-1000, 0));
    let (mut v, held, _) = counted(|| closed(|| vec![7u8; 5000]));
    assert_eq!((held, (v.as_ptr() as usize + 5000) % PAGE), (5000, 0));
    let ((), held, _) = counted(|| v.reserve_exact(4000));
    assert_eq!((held, v[4999]), (4000, 7));
    assert!(std::panic::catch_unwind(|| closed(|| panic!("(as wanted)"))).is_err());
    assert!(!ON.get());
}

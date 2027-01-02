//! Measurement only (research/explorations/wait-reasons): what each thread of the in-memory pool was doing, as spans.
//! A wait is recorded with the reason its own condition gave when it began. `instrument.py` adds this to a tree.
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub thread: u32,
    pub kind: &'static str,
    pub from_ns: u64,
    pub to_ns: u64,
    pub cpu_ns: u64,
}

static SPANS: Mutex<Vec<Span>> = Mutex::new(Vec::new());

/// A thread keeps its own spans, so that closing one takes no lock. They join the others when the thread ends, or at `take`.
struct Kept(Vec<Span>);

impl Drop for Kept {
    fn drop(&mut self) {
        SPANS.lock().unwrap().append(&mut self.0);
    }
}

thread_local!(static KEPT: RefCell<Kept> = const { RefCell::new(Kept(Vec::new())) });
static NEXT: AtomicU32 = AtomicU32::new(0);
thread_local!(static ME: Cell<u32> = const { Cell::new(u32::MAX) });

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}
extern "C" {
    fn clock_gettime(clock: i32, to: *mut Timespec) -> i32;
}

/// This thread's processor time (Linux's CLOCK_THREAD_CPUTIME_ID)
fn cpu() -> u64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: a plain out-parameter of the C struct's layout on 64-bit Linux
    assert_eq!(unsafe { clock_gettime(3, &mut t) }, 0);
    t.sec as u64 * 1_000_000_000 + t.nsec as u64
}

pub fn now() -> u64 {
    static ZERO: OnceLock<Instant> = OnceLock::new();
    ZERO.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

fn me() -> u32 {
    ME.with(|m| {
        if m.get() == u32::MAX {
            m.set(NEXT.fetch_add(1, Ordering::Relaxed));
        }
        m.get()
    })
}

pub struct Open {
    kind: &'static str,
    from_ns: u64,
    /// None for a wait: it is closed under the pool's lock, and nothing reads its processor time
    cpu: Option<u64>,
}

/// `WAITS_RECORD=0` reads no clock and keeps nothing: what the recording costs is the difference
fn recording() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| lever("WAITS_RECORD", 1) == 1)
}

pub fn open(kind: &'static str) -> Open {
    match recording() {
        true => Open { kind, from_ns: now(), cpu: Some(cpu()) },
        false => Open { kind, from_ns: 0, cpu: None },
    }
}

pub fn wait(kind: &'static str) -> Open {
    Open { kind, from_ns: if recording() { now() } else { 0 }, cpu: None }
}

/// A worker has begun: it is counted even if it never decodes or waits
pub fn here() {
    drop(wait("here"));
}

impl Drop for Open {
    fn drop(&mut self) {
        if !recording() {
            return;
        }
        let s = Span { thread: me(), kind: self.kind, from_ns: self.from_ns, to_ns: now(), cpu_ns: self.cpu.map_or(0, |c| cpu() - c) };
        KEPT.with(|k| k.borrow_mut().0.push(s));
    }
}

/// Every span since the last call, of this thread and of those that have ended
pub fn take() -> Vec<Span> {
    KEPT.with(|k| SPANS.lock().unwrap().append(&mut k.borrow_mut().0));
    std::mem::take(&mut *SPANS.lock().unwrap())
}

fn lever(name: &str, or: usize) -> usize {
    std::env::var(name).map_or(or, |v| v.parse().expect("a whole number"))
}

/// Blocks a thread may run ahead (the release's 4)
pub fn window() -> usize {
    static V: OnceLock<usize> = OnceLock::new();
    *V.get_or_init(|| lever("WAITS_WINDOW", 4))
}

/// Unread bytes past which a claim is held back (the release's 32 MiB)
pub fn cap() -> usize {
    static V: AtomicUsize = AtomicUsize::new(0);
    match V.load(Ordering::Relaxed) {
        0 => {
            let v = lever("WAITS_CAP_MIB", 32) << 20;
            V.store(v, Ordering::Relaxed);
            v
        }
        v => v,
    }
}

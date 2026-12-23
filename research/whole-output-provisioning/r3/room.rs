//! Research staging only (`research/whole-output-provisioning/r3`), never production: the
//! destinations a decode can be given, what each does when a block does not fit, and threads
//! that outlive a decode. Outside `src/placed*`, which forbids `unsafe`.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;

/// The public `decode_parallel` took the direct route (reported by the `api` arm).
pub static DIRECT: AtomicBool = AtomicBool::new(false);
pub static EPOCHS: AtomicU64 = AtomicU64::new(0);
pub static GROWS: AtomicU64 = AtomicU64::new(0);
pub static COPIED: AtomicU64 = AtomicU64::new(0);
pub static ZEROED: AtomicU64 = AtomicU64::new(0);
/// Decoders (one a worker) this process has used, those of them kept from an earlier call, and
/// jobs run on kept threads: what the `S` and `W` arms have to prove.
pub static USED: AtomicU64 = AtomicU64::new(0);
pub static WARM: AtomicU64 = AtomicU64::new(0);
pub static CREWED: AtomicU64 = AtomicU64::new(0);

/// A VM without eight physical cores never takes the direct route. `WOP_FORCE_WORKERS=N` takes it
/// anyway; a workstation row that used it is void.
pub fn forced() -> Option<usize> {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    *F.get_or_init(|| std::env::var("WOP_FORCE_WORKERS").ok()?.parse().ok())
}

/// A fully initialised destination that a caller may keep between decodes.
pub trait Room {
    fn bytes(&mut self) -> &mut [u8];
    /// Before the first epoch, with the route's own estimate of the output.
    fn begin(&mut self, estimate: usize) -> Option<()>;
    /// Between epochs, no worker running: at least `want` bytes, `target` if the room chooses to
    /// ask for more. Bytes `..at` are output and must survive. `None` leaves them as they were.
    fn grow(&mut self, at: usize, want: usize, target: usize, workers: usize) -> Option<()>;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    /// refuse: the slice API, and production's own fresh destination
    Refuse,
    /// #3628's `grow`: reserve in place, then zero the new bytes on this thread
    Resize,
    /// a new lazily zeroed vector, the finished prefix copied into it by the workers
    Copy,
    /// as `Copy`, but a vector smaller than the estimate is replaced before the first epoch, when
    /// there is no prefix to copy
    Replace,
}

/// An ordinary vector whose whole length is initialised. The part past the output is lazily
/// zeroed, so it costs address space and no memory until it is written.
pub struct Kept {
    pub v: Vec<u8>,
    pub how: How,
}

impl Room for Kept {
    fn bytes(&mut self) -> &mut [u8] {
        &mut self.v
    }
    fn begin(&mut self, estimate: usize) -> Option<()> {
        if self.v.is_empty() || (self.how == How::Replace && self.v.len() < estimate) {
            // freed before the larger one is asked for
            self.v = Vec::new();
            self.v = crate::demand_zero::try_zeroed(estimate)?;
        }
        Some(())
    }
    fn grow(&mut self, at: usize, want: usize, target: usize, workers: usize) -> Option<()> {
        match self.how {
            How::Refuse => return None,
            How::Resize => {
                let old = self.v.len();
                self.v.try_reserve_exact(target.checked_sub(old)?).ok()?;
                self.v.resize(target, 0);
                ZEROED.fetch_add((target - old) as u64, Relaxed);
            }
            How::Copy | How::Replace => {
                let mut new = crate::demand_zero::try_zeroed(target)
                    .or_else(|| crate::demand_zero::try_zeroed(want))?;
                let part = at.div_ceil(workers.max(1)).max(1 << 20);
                std::thread::scope(|s| {
                    for (d, o) in new[..at].chunks_mut(part).zip(self.v[..at].chunks(part)) {
                        s.spawn(move || d.copy_from_slice(o));
                    }
                });
                self.v = new;
                COPIED.fetch_add(at as u64, Relaxed);
            }
        }
        GROWS.fetch_add(1, Relaxed);
        Some(())
    }
}

#[cfg(target_os = "linux")]
mod sys {
    use core::ffi::c_void;
    extern "C" {
        pub fn mmap(a: *mut c_void, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut c_void;
        pub fn mremap(a: *mut c_void, old: usize, new: usize, flags: i32, ...) -> *mut c_void;
        pub fn munmap(a: *mut c_void, n: usize) -> i32;
    }
    pub const READ_WRITE: i32 = 1 | 2;
    pub const PRIVATE_ANON: i32 = 0x02 | 0x20;
    pub const MAYMOVE: i32 = 1;
    pub const FAILED: isize = -1;
}

/// An anonymous private mapping, extended by `mremap`. The kernel moves page tables, not bytes, and
/// the new pages read as zero, so growth neither copies nor zeroes. It extends to the estimate
/// before the first epoch: that is address space, not memory.
#[cfg(target_os = "linux")]
pub struct Map {
    p: *mut u8,
    n: usize,
}

#[cfg(target_os = "linux")]
impl Map {
    pub const fn new() -> Self {
        Map { p: core::ptr::NonNull::dangling().as_ptr(), n: 0 }
    }
    fn to(&mut self, len: usize) -> Option<()> {
        let n = len.max(1).checked_next_multiple_of(4096)?;
        if n <= self.n {
            return Some(());
        }
        if n > isize::MAX as usize {
            return None;
        }
        // SAFETY: a new private anonymous mapping (no address asked for), or the extension of the
        // one this value exclusively owns at exactly its recorded length. `&mut self` proves that
        // no slice of it is alive, so it may move. On failure the old mapping is untouched.
        let p = unsafe {
            if self.n == 0 {
                sys::mmap(core::ptr::null_mut(), n, sys::READ_WRITE, sys::PRIVATE_ANON, -1, 0)
            } else {
                sys::mremap(self.p.cast(), self.n, n, sys::MAYMOVE)
            }
        };
        if p as isize == sys::FAILED {
            return None;
        }
        (self.p, self.n) = (p.cast(), n);
        Some(())
    }
}

#[cfg(target_os = "linux")]
impl Drop for Map {
    fn drop(&mut self) {
        if self.n != 0 {
            // SAFETY: the mapping this value owns, at its recorded length; no slice outlives it.
            unsafe { sys::munmap(self.p.cast(), self.n) };
        }
    }
}

#[cfg(target_os = "linux")]
impl Room for Map {
    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `n` bytes mapped readable and writable, zero-filled by the kernel or written
        // since, borrowed exclusively through `&mut self`. Empty: dangling, aligned, length 0.
        unsafe { core::slice::from_raw_parts_mut(self.p, self.n) }
    }
    fn begin(&mut self, estimate: usize) -> Option<()> {
        // a refused extension still leaves the room as it was, and the decode may fit
        self.to(estimate).or_else(|| (self.n != 0).then_some(()))
    }
    fn grow(&mut self, _at: usize, want: usize, target: usize, _workers: usize) -> Option<()> {
        self.to(target).or_else(|| self.to(want))?;
        GROWS.fetch_add(1, Relaxed);
        Some(())
    }
}

type Task = dyn Fn(usize) + Sync;
struct Job(*const Task);
// SAFETY: `Crew::run` keeps the pointee alive until every worker has reported back.
unsafe impl Send for Job {}

/// Threads that outlive a decode (the `W` factor).
pub struct Crew {
    to: Vec<Sender<Job>>,
    done: Receiver<bool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Drop for Crew {
    /// Ends and joins the threads, so that their teardown is in the time of the drop.
    fn drop(&mut self) {
        self.to.clear();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

impl Crew {
    /// `n` participants: the caller and `n - 1` threads.
    pub fn new(n: usize) -> Self {
        let (tell, done) = channel();
        let (to, threads) = (1..n)
            .map(|i| {
                let (tx, rx) = channel::<Job>();
                let tell = tell.clone();
                let t = std::thread::spawn(move || {
                    for job in rx {
                        // SAFETY: `run` blocks until this thread's report, so the task lives.
                        let f = unsafe { &*job.0 };
                        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(i)));
                        let _ = tell.send(ok.is_ok());
                    }
                });
                (tx, t)
            })
            .unzip();
        Crew { to, done, threads }
    }

    pub fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
        assert!(n >= 1 && n <= self.to.len() + 1);
        CREWED.fetch_add(1, Relaxed);
        // SAFETY: only the lifetime changes; every borrow ends before this function returns, because
        // it first waits for all n - 1 reports. A failed `send` aborts rather than unwinds past
        // running jobs.
        let task: *const Task = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync), *const Task>(f) };
        for tx in &self.to[..n - 1] {
            if tx.send(Job(task)).is_err() {
                std::process::abort();
            }
        }
        let mine = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(0)));
        let mut ok = mine.is_ok();
        for _ in 1..n {
            match self.done.recv() {
                Ok(one) => ok &= one,
                Err(_) => std::process::abort(),
            }
        }
        assert!(ok, "a crew task panicked");
    }
}

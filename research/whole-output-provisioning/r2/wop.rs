//! Research staging only (`research/whole-output-provisioning/r2`), never production.
//! The one switch of `bench-direct-prefault-r2-i9`, its telemetry, and the reuse study's
//! persistent threads. Outside `src/placed*`, which forbids `unsafe`.
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;

/// Asked for by the arm.
pub static ASKED: AtomicBool = AtomicBool::new(false);
/// Asked for, and the reservation is at least `MIN_CAP`: read by every finish job, in both arms.
pub static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The direct attempt produced the output.
pub static DIRECT: AtomicBool = AtomicBool::new(false);
pub static CALLS: AtomicU64 = AtomicU64::new(0);
pub static BYTES: AtomicU64 = AtomicU64::new(0);
pub static FAILED: AtomicU64 = AtomicU64::new(0);
pub static ERRNO: AtomicI32 = AtomicI32::new(0);
/// Reservations below this keep the ordinary first touch.
pub const MIN_CAP: usize = 16 << 20;

/// A VM without eight physical cores never takes the direct route. `WOP_FORCE_WORKERS=N`
/// takes it anyway; a workstation row that used it is void.
pub fn forced() -> Option<usize> {
    static F: OnceLock<Option<usize>> = OnceLock::new();
    *F.get_or_init(|| std::env::var("WOP_FORCE_WORKERS").ok()?.parse().ok())
}

pub fn reserve(capacity: usize) {
    ACTIVE.store(ASKED.load(Relaxed) && capacity >= MIN_CAP, Relaxed);
}

#[cfg(target_os = "linux")]
extern "C" {
    fn madvise(addr: *mut core::ffi::c_void, len: usize, advice: i32) -> i32;
}

/// Ask for the pages wholly inside `dst` in one request. A refusal (an older kernel's EINVAL,
/// ENOMEM, EFAULT) is counted and otherwise ignored: the ordinary stores then fault as before.
#[inline]
pub fn provision(dst: &mut [u8]) {
    if !ACTIVE.load(Relaxed) {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        const PAGE: usize = 4096;
        const MADV_POPULATE_WRITE: i32 = 23;
        let start = dst.as_mut_ptr() as usize;
        let lo = start.next_multiple_of(PAGE);
        let hi = (start + dst.len()) & !(PAGE - 1);
        if hi > lo {
            // SAFETY: [lo, hi) is page-aligned and lies inside `dst`, which is live, writable
            // and exclusively borrowed for the call. The advice only makes pages present; it
            // keeps their contents and the mapping.
            let r = unsafe { madvise(lo as *mut _, hi - lo, MADV_POPULATE_WRITE) };
            CALLS.fetch_add(1, Relaxed);
            if r == 0 {
                BYTES.fetch_add((hi - lo) as u64, Relaxed);
            } else {
                let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(-1);
                FAILED.fetch_add(1, Relaxed);
                ERRNO.store(e, Relaxed);
            }
        }
    }
}

type Task = dyn Fn(usize) + Sync;
struct Job(*const Task);
// SAFETY: `Crew::run` keeps the pointee alive until every worker has reported back.
unsafe impl Send for Job {}

/// Threads that outlive a decode (the reuse study's `W` factor).
pub struct Crew {
    to: Vec<Sender<Job>>,
    done: Receiver<bool>,
}

impl Crew {
    /// `n` participants: the caller and `n - 1` threads.
    pub fn new(n: usize) -> Self {
        let (tell, done) = channel();
        let to = (1..n)
            .map(|i| {
                let (tx, rx) = channel::<Job>();
                let tell = tell.clone();
                std::thread::spawn(move || {
                    for job in rx {
                        // SAFETY: `run` blocks until this thread's report, so the task lives.
                        let f = unsafe { &*job.0 };
                        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(i)));
                        let _ = tell.send(ok.is_ok());
                    }
                });
                tx
            })
            .collect();
        Crew { to, done }
    }

    pub fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
        assert!(n >= 1 && n <= self.to.len() + 1);
        // SAFETY: only the lifetime changes; every borrow ends before this function returns,
        // because it first waits for all n - 1 reports. The one gap is a failed `send` below, which
        // would unwind with earlier jobs running. It needs a dead crew thread, and those catch
        // their tasks' panics and exit only once the crew is dropped. Research use only.
        let task: *const Task = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync), *const Task>(f) };
        for tx in &self.to[..n - 1] {
            tx.send(Job(task)).expect("crew thread");
        }
        let mine = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(0)));
        let rest = (1..n).fold(true, |ok, _| self.done.recv().expect("crew thread") & ok);
        assert!(mine.is_ok() && rest, "a crew task panicked");
    }
}

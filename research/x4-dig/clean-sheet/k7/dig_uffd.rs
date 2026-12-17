//! K7 (x4-dig clean-sheet, research only): install fresh destination pages with
//! `UFFDIO_COPY` from a hot staging buffer, so the kernel neither zero-fills them nor takes a
//! trap per page. Any other store into the registered range (edge pages, other routes,
//! fallbacks) takes a userfault that a server thread answers with a zero page, so every path
//! stays correct; a store never blocks for longer than one served fault.
//!
//! Registration is one global slot: a second concurrent call does not register and keeps the
//! plain path. All failures (no userfaultfd, permission, ENOMEM) fall back to the plain path.
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::Mutex;

const UFFDIO_API: u64 = 0xc018aa3f;
const UFFDIO_REGISTER: u64 = 0xc020aa00;
const UFFDIO_UNREGISTER: u64 = 0x8010aa01;
const UFFDIO_COPY: u64 = 0xc028aa03;
const UFFDIO_ZEROPAGE: u64 = 0xc020aa04;
const UFFDIO_WAKE: u64 = 0x8010aa02;
const UFFD_API: u64 = 0xaa;
const UFFD_USER_MODE_ONLY: i32 = 1;
const O_CLOEXEC: i32 = 0o2000000;
const O_NONBLOCK: i32 = 0o4000;
const SYS_USERFAULTFD: i64 = 323;
const EEXIST: i32 = 17;
const PG: usize = 4096;

extern "C" {
    fn syscall(n: i64, ...) -> i64;
    fn ioctl(fd: i32, req: u64, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, buf: *mut std::ffi::c_void, n: usize) -> isize;
    fn poll(fds: *mut PollFd, n: u64, timeout: i32) -> i32;
    fn eventfd(init: u32, flags: i32) -> i32;
    fn write(fd: i32, buf: *const std::ffi::c_void, n: usize) -> isize;
    fn __errno_location() -> *mut i32;
}
#[repr(C)]
struct PollFd { fd: i32, events: i16, revents: i16 }
#[repr(C)]
struct Api { api: u64, features: u64, ioctls: u64 }
#[repr(C)]
struct Range { start: u64, len: u64 }
#[repr(C)]
struct Register { range: Range, mode: u64, ioctls: u64 }
#[repr(C)]
struct Copy { dst: u64, src: u64, len: u64, mode: u64, copy: i64 }
#[repr(C)]
struct Zero { range: Range, mode: u64, zeropage: i64 }

fn errno() -> i32 {
    // SAFETY: libc's thread-local errno
    unsafe { *__errno_location() }
}

/// The registered range [START, END) and its descriptor; FD < 0 when none.
static FD: AtomicI32 = AtomicI32::new(-1);
static START: AtomicUsize = AtomicUsize::new(0);
static END: AtomicUsize = AtomicUsize::new(0);
static SLOT: Mutex<()> = Mutex::new(());
pub(crate) static INSTALLED: AtomicUsize = AtomicUsize::new(0);
pub(crate) static SERVED: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct Guard {
    fd: i32,
    ev: i32,
    start: usize,
    len: usize,
    server: Option<std::thread::JoinHandle<()>>,
}

/// Register the page-aligned interior of `dst` (a fresh, untouched allocation). None keeps
/// the plain path.
pub(crate) fn register(dst: &mut [u8]) -> Option<Guard> {
    if std::env::var_os("DIG_UFFD_OFF").is_some() {
        return None;
    }
    let _slot = SLOT.try_lock().ok()?;
    if FD.load(Ordering::Acquire) >= 0 {
        return None;
    }
    let a = (dst.as_ptr() as usize + PG - 1) & !(PG - 1);
    let e = (dst.as_ptr() as usize + dst.len()) & !(PG - 1);
    if e <= a + 16 * PG {
        return None;
    }
    // SAFETY: plain syscalls on descriptors we own; structs are the kernel's layouts.
    unsafe {
        let fd = syscall(SYS_USERFAULTFD, O_CLOEXEC | O_NONBLOCK | UFFD_USER_MODE_ONLY) as i32;
        if fd < 0 {
            return None;
        }
        let mut api = Api { api: UFFD_API, features: 0, ioctls: 0 };
        let mut reg = Register { range: Range { start: a as u64, len: (e - a) as u64 }, mode: 1, ioctls: 0 };
        let ev = eventfd(0, O_CLOEXEC);
        if ev < 0 || ioctl(fd, UFFDIO_API, &mut api) != 0 || ioctl(fd, UFFDIO_REGISTER, &mut reg) != 0 {
            close(fd);
            if ev >= 0 {
                close(ev);
            }
            return None;
        }
        let server = std::thread::spawn(move || serve(fd, ev));
        START.store(a, Ordering::Release);
        END.store(e, Ordering::Release);
        FD.store(fd, Ordering::Release);
        Some(Guard { fd, ev, start: a, len: e - a, server: Some(server) })
    }
}

/// Answer each missing-page fault with the zero page (an ordinary COW fault follows a write).
fn serve(fd: i32, ev: i32) {
    let mut msg = [0u8; 32];
    loop {
        let mut fds = [PollFd { fd, events: 1, revents: 0 }, PollFd { fd: ev, events: 1, revents: 0 }];
        // SAFETY: two valid pollfds
        if unsafe { poll(fds.as_mut_ptr(), 2, -1) } < 0 {
            continue;
        }
        if fds[1].revents != 0 {
            return;
        }
        // SAFETY: 32-byte uffd_msg into a 32-byte buffer
        while unsafe { read(fd, msg.as_mut_ptr().cast(), 32) } == 32 {
            if msg[0] != 0x12 {
                continue; // UFFD_EVENT_PAGEFAULT only
            }
            let addr = u64::from_le_bytes(msg[16..24].try_into().unwrap()) & !(PG as u64 - 1);
            zeropage_or_wake(fd, addr as usize);
            SERVED.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn zeropage_or_wake(fd: i32, addr: usize) {
    let mut z = Zero { range: Range { start: addr as u64, len: PG as u64 }, mode: 0, zeropage: 0 };
    // SAFETY: ioctls on our registered descriptor
    unsafe {
        if ioctl(fd, UFFDIO_ZEROPAGE, &mut z) != 0 && errno() == EEXIST {
            let mut r = Range { start: addr as u64, len: PG as u64 };
            ioctl(fd, UFFDIO_WAKE, &mut r);
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _slot = SLOT.lock();
        FD.store(-1, Ordering::Release);
        // SAFETY: our descriptors and the range we registered
        unsafe {
            let mut r = Range { start: self.start as u64, len: self.len as u64 };
            ioctl(self.fd, UFFDIO_UNREGISTER, &mut r);
            let one = 1u64.to_ne_bytes();
            write(self.ev, one.as_ptr().cast(), 8);
        }
        if let Some(h) = self.server.take() {
            let _ = h.join();
        }
        // SAFETY: closing our descriptors once
        unsafe {
            close(self.fd);
            close(self.ev);
        }
    }
}

/// Copy `src` to `dst` (equal lengths). Whole pages inside the registered range are
/// installed by the kernel from `src`; the rest is stored, first mapping the zero page so the
/// store takes an ordinary fault rather than a served one. Returns false when no range is
/// registered (the caller then stores as usual).
pub(crate) fn install(dst: &mut [u8], src: &[u8]) -> bool {
    let fd = FD.load(Ordering::Acquire);
    if fd < 0 {
        return false;
    }
    debug_assert_eq!(dst.len(), src.len());
    let (rs, re) = (START.load(Ordering::Acquire), END.load(Ordering::Acquire));
    let base = dst.as_ptr() as usize;
    let end = base + dst.len();
    let a = ((base + PG - 1) & !(PG - 1)).min(end);
    let e = (end & !(PG - 1)).max(a);
    let mut done = a - base; // the head [base, a) is stored below
    if e > a && a >= rs && e <= re {
        let mut c = Copy { dst: a as u64, src: src[a - base..].as_ptr() as u64, len: (e - a) as u64, mode: 0, copy: 0 };
        // SAFETY: dst pages [a, e) lie in our registered range and inside `dst`, which we
        // borrow mutably; src holds (e - a) readable bytes at that offset.
        let r = unsafe { ioctl(fd, UFFDIO_COPY, &mut c) };
        let copied = if r == 0 { (e - a) as i64 } else { c.copy.max(0) };
        INSTALLED.fetch_add(copied as usize / PG, Ordering::Relaxed);
        done += copied as usize;
    }
    // edges and anything not installed: ordinary stores
    for (lo, hi) in [(0usize, a - base), (done, dst.len())] {
        if lo >= hi {
            continue;
        }
        let mut p = (base + lo) & !(PG - 1);
        while p < base + hi {
            if p >= rs && p < re {
                let mut z = Zero { range: Range { start: p as u64, len: PG as u64 }, mode: 0, zeropage: 0 };
                // SAFETY: an ioctl on our registered descriptor; EEXIST is expected
                unsafe { ioctl(fd, UFFDIO_ZEROPAGE, &mut z) };
            }
            p += PG;
        }
        dst[lo..hi].copy_from_slice(&src[lo..hi]);
    }
    true
}

/// Whether `dst` lies inside the registered range (so staged spelling pays off).
pub(crate) fn covers(dst: &[u8]) -> bool {
    FD.load(Ordering::Acquire) >= 0
        && dst.as_ptr() as usize + dst.len() > START.load(Ordering::Acquire)
        && (dst.as_ptr() as usize) < END.load(Ordering::Acquire)
}

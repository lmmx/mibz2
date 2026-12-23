//! Research only. Finished output pages, installed whole.
//!
//! The decoder writes into a recycled tile whose offsets are congruent to the destination's
//! modulo the page size, takes the CRC there, and hands complete pages to the kernel with
//! `UFFDIO_COPY`: a page appears already holding its bytes, never zero-filled, never faulted.
//! Not production code; it needs an independent B5 review before any promotion.
use crate::{crc, Kernels};
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed};

pub const PLAIN: u8 = 0;
pub const TILE: u8 = 1;
pub const TILE_INSTALL: u8 = 2;
pub const SETTLE: u8 = 3;
pub const SETTLE_INSTALL: u8 = 4;

pub static ARM: AtomicU8 = AtomicU8::new(PLAIN);
pub static TILE_BYTES: AtomicUsize = AtomicUsize::new(32 << 10);
/// 0: real. 1: refuse the descriptor. 2: fail every install after registration.
pub static FAIL: AtomicU8 = AtomicU8::new(0);
pub static CALLS: AtomicU64 = AtomicU64::new(0);
pub static INSTALLED: AtomicU64 = AtomicU64::new(0);
pub static REGISTERED: AtomicU64 = AtomicU64::new(0);

const PAGE: usize = 4096;
const MIN_CAP: usize = 16 << 20;

pub fn arm() -> u8 {
    ARM.load(Relaxed)
}
pub fn tiles() -> bool {
    matches!(arm(), TILE | TILE_INSTALL)
}
pub fn settles() -> bool {
    matches!(arm(), SETTLE | SETTLE_INSTALL)
}
fn installs() -> bool {
    matches!(arm(), TILE_INSTALL | SETTLE_INSTALL)
}

mod sys {
    use core::ffi::{c_int, c_long, c_ulong, c_void};
    extern "C" {
        pub fn syscall(n: c_long, ...) -> c_long;
        pub fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
        pub fn close(fd: c_int) -> c_int;
    }
    pub const SYS_USERFAULTFD: c_long = 323; // x86-64
    pub const CLOEXEC_USER_ONLY: c_int = 0o2000000 | 1;
    pub const API: c_ulong = 0xc018_aa3f;
    pub const REGISTER: c_ulong = 0xc020_aa00;
    pub const UNREGISTER: c_ulong = 0x8010_aa01;
    pub const COPY: c_ulong = 0xc028_aa03;
    pub const ZEROPAGE: c_ulong = 0xc020_aa04;
    pub const FEATURE_SIGBUS: u64 = 1 << 7;
    pub const EEXIST: i32 = 17;
    pub const EAGAIN: i32 = 11;
    pub fn ptr<T>(x: &mut T) -> *mut c_void {
        (x as *mut T).cast()
    }
    pub fn errno() -> i32 {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
    }
}

/// A registration of the whole pages inside one exclusively borrowed, never touched
/// destination. Dropped (unregistered) before the destination is returned or freed.
pub struct Region {
    fd: i32,
    lo: usize,
    hi: usize,
}

static FD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static LO: AtomicUsize = AtomicUsize::new(0);
static HI: AtomicUsize = AtomicUsize::new(0);

impl Region {
    /// `None` leaves ordinary memory: every arm then uses ordinary stores.
    pub fn new(dst: &mut [u8]) -> Option<Region> {
        if !installs() || dst.len() < MIN_CAP || FAIL.load(Relaxed) == 1 {
            return None;
        }
        let base = dst.as_mut_ptr() as usize;
        let lo = base.next_multiple_of(PAGE);
        let hi = (base + dst.len()) / PAGE * PAGE;
        // SAFETY: plain system calls on a new descriptor; every structure is live, writable and
        // of the size its request number encodes. Registration changes no memory contents.
        unsafe {
            let fd = sys::syscall(sys::SYS_USERFAULTFD, sys::CLOEXEC_USER_ONLY) as i32;
            if fd < 0 {
                return None;
            }
            let mut api = [0xAAu64, sys::FEATURE_SIGBUS, 0];
            let mut reg = [lo as u64, (hi - lo) as u64, 1, 0];
            if sys::ioctl(fd, sys::API, sys::ptr(&mut api)) != 0
                || sys::ioctl(fd, sys::REGISTER, sys::ptr(&mut reg)) != 0
            {
                sys::close(fd);
                return None;
            }
            FD.store(fd, Relaxed);
            LO.store(lo, Relaxed);
            HI.store(hi, Relaxed);
            REGISTERED.fetch_add(1, Relaxed);
            Some(Region { fd, lo, hi })
        }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        FD.store(-1, Relaxed);
        let mut r = [self.lo as u64, (self.hi - self.lo) as u64];
        // SAFETY: the descriptor is ours and open; closing it also ends any registration left.
        unsafe {
            sys::ioctl(self.fd, sys::UNREGISTER, sys::ptr(&mut r));
            sys::close(self.fd);
        }
    }
}

fn inside(at: usize, len: usize) -> bool {
    FD.load(Relaxed) >= 0 && at >= LO.load(Relaxed) && at + len <= HI.load(Relaxed)
}

/// Whole pages of `dst` take the bytes of `src`.
fn whole(dst: &mut [u8], src: &[u8]) -> Option<()> {
    assert_eq!(dst.len(), src.len());
    let at = dst.as_mut_ptr() as usize;
    if dst.is_empty() {
        return Some(());
    }
    if !inside(at, dst.len()) {
        dst.copy_from_slice(src);
        return Some(());
    }
    if FAIL.load(Relaxed) == 2 {
        return None;
    }
    debug_assert!(at % PAGE == 0 && dst.len() % PAGE == 0);
    let mut done = 0;
    while done < src.len() {
        // dst, src, len, mode (do not wake: nobody waits), result
        let mut c = [
            (at + done) as u64,
            src.as_ptr() as u64 + done as u64,
            (src.len() - done) as u64,
            1,
            0,
        ];
        // SAFETY: the target pages lie in `dst`, exclusively borrowed here; the source is a
        // shared borrow of the same length. The kernel writes only absent pages and reports
        // how many bytes it placed. No reference observes a page before it is complete.
        let ok = unsafe { sys::ioctl(FD.load(Relaxed), sys::COPY, sys::ptr(&mut c)) } == 0;
        CALLS.fetch_add(1, Relaxed);
        if ok {
            done = src.len();
            break;
        }
        if sys::errno() != sys::EAGAIN {
            return None;
        }
        done += usize::try_from(c[4] as i64).unwrap_or(0);
    }
    INSTALLED.fetch_add(done as u64, Relaxed);
    Some(())
}

/// Part of one page, which a neighbouring block may share: make the page present, then store.
fn part(dst: &mut [u8], src: &[u8]) -> Option<()> {
    if dst.is_empty() {
        return Some(());
    }
    let page = dst.as_mut_ptr() as usize / PAGE * PAGE;
    if inside(page, PAGE) {
        if FAIL.load(Relaxed) == 2 {
            return None;
        }
        let mut z = [page as u64, PAGE as u64, 1, 0];
        // SAFETY: gives an absent page zero contents, which is what it already reads as; a page
        // a neighbour made present is left alone (EEXIST).
        while unsafe { sys::ioctl(FD.load(Relaxed), sys::ZEROPAGE, sys::ptr(&mut z)) } != 0 {
            match sys::errno() {
                sys::EEXIST => break,
                sys::EAGAIN => continue,
                _ => return None,
            }
        }
    }
    dst.copy_from_slice(src);
    Some(())
}

/// `src` becomes `dst`, whole pages at once and the shared edge pages by stores.
pub fn place(dst: &mut [u8], src: &[u8]) -> Option<()> {
    if dst.len() != src.len() {
        return None;
    }
    let head = (dst.as_ptr() as usize).wrapping_neg() % PAGE;
    let head = head.min(dst.len());
    let body = (dst.len() - head) / PAGE * PAGE;
    let (a, rest) = dst.split_at_mut(head);
    let (b, c) = rest.split_at_mut(body);
    part(a, &src[..head])?;
    whole(b, &src[head..head + body])?;
    part(c, &src[head + body..])
}

#[repr(C, align(4096))]
#[derive(Clone, Copy)]
struct Page([u8; PAGE]);

thread_local! {
    static STORE: std::cell::RefCell<Vec<Page>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A block's bytes on their way out: `tile[at..fill]` are written and not yet placed, and
/// `tile[i]` belongs to the destination address congruent to `i` modulo a page.
pub struct Sink<'a> {
    dst: &'a mut [u8],
    pages: Vec<Page>,
    at: usize,
    fill: usize,
    left: usize,
    sum: u32,
    limit: usize,
    k: Kernels,
}

impl<'a> Sink<'a> {
    pub fn new(dst: &'a mut [u8], k: Kernels) -> Self {
        let at = dst.as_ptr() as usize % PAGE;
        let limit = TILE_BYTES.load(Relaxed);
        let mut pages = STORE.with(|s| std::mem::take(&mut *s.borrow_mut()));
        let need = limit / PAGE + 3;
        if pages.len() < need {
            pages.resize(need, Page([0; PAGE]));
        }
        Sink {
            left: dst.len(),
            dst,
            pages,
            at,
            fill: at,
            sum: !0,
            limit,
            k,
        }
    }
    fn bytes(&mut self) -> &mut [u8] {
        let n = self.pages.len() * PAGE;
        // SAFETY: `Page` is an array of bytes without padding; the borrow is exclusive.
        unsafe { std::slice::from_raw_parts_mut(self.pages.as_mut_ptr().cast(), n) }
    }
    /// `put` writes at the front of the room it is given and returns how much, or `None` when
    /// the room is too small. It is then asked again, from the same state, with more.
    pub fn with(&mut self, put: impl Fn(&mut [u8]) -> Option<usize>) -> Option<()> {
        loop {
            let (fill, end) = (self.fill, self.at + self.left);
            let bytes = self.bytes();
            let room = bytes.len().min(end);
            if let Some(n) = put(&mut bytes[fill..room]) {
                self.fill += n;
                break;
            }
            if room == end {
                return None; // more than the block's planned length
            }
            let n = self.pages.len();
            self.pages.resize(2 * n, Page([0; PAGE]));
        }
        if self.fill >= self.limit {
            self.flush(false)?;
        }
        Some(())
    }
    fn flush(&mut self, last: bool) -> Option<()> {
        let to = if last {
            self.fill
        } else {
            self.fill / PAGE * PAGE
        };
        if to <= self.at {
            return Some(());
        }
        let n = to - self.at;
        let (at, k, sum) = (self.at, self.k, self.sum);
        let dst = std::mem::take(&mut self.dst);
        let (now, later) = dst.split_at_mut_checked(n)?;
        let bytes = self.bytes();
        let sum = crc::update_with(sum, &bytes[at..to], k);
        place(now, &bytes[at..to])?;
        self.sum = sum;
        let fill = self.fill;
        self.bytes().copy_within(to..fill, 0);
        self.dst = later;
        self.left -= n;
        self.at = 0;
        self.fill = fill - to;
        Some(())
    }
    /// The CRC, if exactly the destination was filled.
    pub fn finish(mut self) -> Option<u32> {
        self.flush(true)?;
        self.dst.is_empty().then_some(!self.sum)
    }
}

impl Drop for Sink<'_> {
    fn drop(&mut self) {
        let pages = std::mem::take(&mut self.pages);
        STORE.with(|s| *s.borrow_mut() = pages);
    }
}

/// Bytes, or a repeated byte, a tile at a time.
pub fn put(s: &mut Sink, mut src: &[u8]) -> Option<()> {
    while !src.is_empty() {
        let n = src.len().min(16 << 10);
        s.with(|room| {
            room.get_mut(..n)?.copy_from_slice(&src[..n]);
            Some(n)
        })?;
        src = &src[n..];
    }
    Some(())
}
pub fn fill(s: &mut Sink, byte: u8, mut n: usize) -> Option<()> {
    while n > 0 {
        let m = n.min(16 << 10);
        s.with(|room| {
            room.get_mut(..m)?.fill(byte);
            Some(m)
        })?;
        n -= m;
    }
    Some(())
}

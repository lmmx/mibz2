//! `decode_parallel_into`: a whole .bz2 decoded into memory the caller keeps between calls
//! (claim `whole-output-provisioning`, arm (c); prototype).
//!
//! Most of what a kept buffer saves is the kernel's: a fresh output is a page fault and a zeroed
//! page for every 4 KiB, and its free gives each one back. An [`OutputBuffer`] keeps the pages,
//! and grows without decoding any block twice:
//!
//! - before a decode it is extended to the route's own estimate of the output;
//! - if a block still does not fit, the route's threads join with that block decoded and not yet
//!   placed, the buffer grows with its finished prefix kept, and the decode goes on from there.
//!
//! The routes are `decode_parallel`'s: the direct one where it is admitted, else the
//! `StreamDecoder` assembly. Both write into the same [`Room`]. On 64-bit Linux that is [`Map`], an
//! anonymous mapping extended by `mremap`: the kernel moves page tables, so growth copies and
//! zeroes nothing. Elsewhere it is [`Plain`], a lazily zeroed vector: one that is too small is
//! replaced before the decode, when there is nothing to copy, and grows by copying its prefix.
//!
//! Safety: all of the `unsafe` is in `Map`, and each block of it carries its argument. `b5` below
//! holds the tests, Miri's among them.

use crate::placed::contiguous::kept::{attempt_into, Spare};
use crate::{parallel, whole, Error, Kernels};

/// Fully initialised bytes that a decode writes into and that may outlive it.
pub(crate) trait Room {
    fn bytes(&mut self) -> &mut [u8];
    /// Before a decode, nothing in the room being wanted: at least `len` bytes. `None` if the
    /// memory is refused; the room is then usable at whatever length it has.
    fn fit(&mut self, len: usize) -> Option<()>;
    /// During a decode, no thread holding the bytes: at least `want` bytes, `target` if they
    /// can be had. The first `at` bytes survive. `None`, with the room as it was, if refused.
    fn grow(&mut self, at: usize, want: usize, target: usize) -> Option<()>;
}

/// The room of a system without `mremap`, and the tests' reference for [`Map`]. No `unsafe`.
#[cfg_attr(
    all(
        all(
            target_os = "linux",
            target_pointer_width = "64",
            not(target_arch = "mips64")
        ),
        not(mibz2_plain_room)
    ),
    allow(dead_code)
)]
#[derive(Default)]
pub(crate) struct Plain(Vec<u8>);

impl Room for Plain {
    fn bytes(&mut self) -> &mut [u8] {
        &mut self.0
    }
    fn fit(&mut self, len: usize) -> Option<()> {
        if self.0.len() < len {
            // freed first, so that the two are never held together
            self.0 = Vec::new();
            self.0 = crate::demand_zero::try_zeroed(len)?;
        }
        Some(())
    }
    fn grow(&mut self, at: usize, want: usize, target: usize) -> Option<()> {
        let mut new = crate::demand_zero::try_zeroed(target.max(want))
            .or_else(|| crate::demand_zero::try_zeroed(want))?;
        new[..at].copy_from_slice(&self.0[..at]);
        self.0 = new;
        Some(())
    }
}

#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
#[cfg_attr(mibz2_plain_room, allow(dead_code))]
mod sys {
    use core::ffi::{c_int, c_long, c_void};
    // On 64-bit Linux `off_t` is `long`, and these flag values hold on every architecture but
    // mips64, which takes `Plain`
    extern "C" {
        pub fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: c_int,
            flags: c_int,
            fd: c_int,
            off: c_long,
        ) -> *mut c_void;
        pub fn mremap(addr: *mut c_void, old: usize, new: usize, flags: c_int, ...) -> *mut c_void;
        pub fn munmap(addr: *mut c_void, len: usize) -> c_int;
    }
    pub const PROT_READ_WRITE: c_int = 1 | 2;
    pub const MAP_PRIVATE_ANONYMOUS: c_int = 0x02 | 0x20;
    pub const MREMAP_MAYMOVE: c_int = 1;
}

/// A private anonymous mapping of `len` bytes at `ptr`, owned by this value alone; no mapping, and
/// a dangling pointer, while `len` is 0.
#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
#[cfg_attr(mibz2_plain_room, allow(dead_code))]
pub(crate) struct Map {
    ptr: core::ptr::NonNull<u8>,
    len: usize,
}

// SAFETY: the mapping is ordinary memory, reachable only through this value, with no tie to the
// thread that made it. Shared access gives nothing out (`bytes` needs `&mut`).
#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
unsafe impl Send for Map {}
// SAFETY: as above.
#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
unsafe impl Sync for Map {}

#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
impl Default for Map {
    fn default() -> Self {
        Map {
            ptr: core::ptr::NonNull::dangling(),
            len: 0,
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
#[cfg_attr(mibz2_plain_room, allow(dead_code))]
impl Map {
    /// Lengths are asked for in whole units of this: a multiple of every Linux page size
    const UNIT: usize = 64 << 10;

    /// At least `len` bytes, the present ones kept and the rest zero.
    fn extend(&mut self, len: usize) -> Option<()> {
        if len <= self.len {
            return Some(());
        }
        let new = len.checked_next_multiple_of(Self::UNIT)?;
        if new > isize::MAX as usize {
            return None;
        }
        // SAFETY: with `len` 0, a new private anonymous mapping at an address of the kernel's
        // choosing, which overlaps nothing. Otherwise the extension of the mapping this value
        // owns, given at exactly the address and length recorded for it, so no other mapping is
        // touched; `&mut self` proves that no slice of it is alive, so it may move. The kernel
        // fills new pages with zeros. A failure leaves the old mapping as it was.
        let p = unsafe {
            if self.len == 0 {
                sys::mmap(
                    core::ptr::null_mut(),
                    new,
                    sys::PROT_READ_WRITE,
                    sys::MAP_PRIVATE_ANONYMOUS,
                    -1,
                    0,
                )
            } else {
                sys::mremap(self.ptr.as_ptr().cast(), self.len, new, sys::MREMAP_MAYMOVE)
            }
        };
        if p as isize == -1 {
            return None;
        }
        self.ptr = core::ptr::NonNull::new(p.cast())?;
        self.len = new;
        Some(())
    }
}

#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
impl Drop for Map {
    fn drop(&mut self) {
        if self.len != 0 {
            // SAFETY: the mapping this value owns, at its recorded address and length. Every slice
            // of it borrowed this value, so none is alive.
            unsafe { sys::munmap(self.ptr.as_ptr().cast(), self.len) };
        }
    }
}

#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    not(target_arch = "mips64")
))]
impl Room for Map {
    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `len` bytes mapped readable and writable and at most `isize::MAX`, each zero from
        // the kernel or written since, borrowed exclusively for as long as `self` is. With `len` 0
        // the pointer is dangling, non-null and aligned, as an empty slice needs.
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
    fn fit(&mut self, len: usize) -> Option<()> {
        self.extend(len)
    }
    fn grow(&mut self, _at: usize, want: usize, target: usize) -> Option<()> {
        self.extend(target.max(want)).or_else(|| self.extend(want))
    }
}

/// `--cfg mibz2_plain_room` builds Linux with the other systems' room, to test and time it.
#[cfg(all(
    all(
        target_os = "linux",
        target_pointer_width = "64",
        not(target_arch = "mips64")
    ),
    not(mibz2_plain_room)
))]
type Held = Map;
#[cfg(not(all(
    all(
        target_os = "linux",
        target_pointer_width = "64",
        not(target_arch = "mips64")
    ),
    not(mibz2_plain_room)
)))]
type Held = Plain;

/// What the last decode into a buffer did (tests and measurement).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    /// the direct route produced the output
    pub direct: bool,
    /// times the room grew with output already in it
    pub grows: usize,
    /// decoders that came from an earlier call
    pub warm: usize,
}

/// Memory for [`decode_parallel_into`]'s output, kept between calls.
///
/// It grows to the largest output it has held and stays that size: [`release`](Self::release)
/// gives the memory back, as dropping the buffer does. Making one allocates nothing.
pub struct OutputBuffer {
    room: Held,
    spare: Spare,
    keep_spare: bool,
    /// the largest output `settle` has seen
    settled: usize,
    trace: Trace,
}

impl Default for OutputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for OutputBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutputBuffer").finish_non_exhaustive()
    }
}

impl OutputBuffer {
    pub fn new() -> Self {
        Self::keeping(true)
    }

    /// With or without the workers' scratch kept beside the output (measurement).
    #[doc(hidden)]
    pub fn keeping(scratch: bool) -> Self {
        OutputBuffer {
            room: Held::default(),
            spare: Spare::default(),
            keep_spare: scratch,
            settled: 0,
            trace: Trace::default(),
        }
    }

    /// Gives back all the memory it holds. The next decode starts as a new buffer's does.
    pub fn release(&mut self) {
        self.room = Held::default();
        self.spare = Spare::default();
    }

    #[doc(hidden)]
    pub fn trace(&self) -> Trace {
        self.trace
    }
}

/// [`decode_parallel`](crate::decode_parallel) into memory kept in `out`: the same bytes, or the
/// same error. The output is borrowed from `out` until its next use.
///
/// The first call costs what `decode_parallel` does. Later ones save the kernel's work of
/// supplying and taking back the output's pages. `out` holds that memory in between: see
/// [`OutputBuffer::release`].
///
/// As `decode_parallel` does, it aborts the process if memory for the output is refused.
pub fn decode_parallel_into<'a>(
    data: &[u8],
    threads: usize,
    out: &'a mut OutputBuffer,
) -> Result<&'a [u8], Error> {
    let n = decode_into_room(
        data,
        threads,
        parallel::whole_output_workers_here(threads, Kernels::detect()),
        &mut out.room,
        &mut out.spare,
        &mut out.trace,
    );
    if !out.keep_spare {
        out.spare = Spare::default();
    }
    let n = n?;
    if out.keep_spare && !out.trace.direct && n > out.settled {
        settle(n);
        out.settled = n;
    }
    Ok(&out.room.bytes()[..n])
}

/// Leaves glibc's allocator as `decode_parallel`'s caller does when it frees an output of `n`
/// bytes. Freeing a block that has its own mapping, up to 32 MiB, raises the size from which
/// blocks get one, so from then on the `StreamDecoder`'s buffers come from memory the process
/// already has. A kept output is never freed, and without this every call on a file of a few
/// megabytes maps those buffers, faults them in and unmaps them again. The block is never
/// written, so it costs two system calls and no memory. (The direct route keeps its own.)
fn settle(n: usize) {
    if cfg!(all(target_os = "linux", target_env = "gnu")) && n < 32 << 20 {
        let mut v = Vec::<u8>::new();
        // (refused: nothing is lost)
        let _ = v.try_reserve_exact(n);
        // an unused allocation may otherwise be optimised away
        std::hint::black_box(v.as_mut_ptr());
    }
}

/// `decode_parallel`'s dispatch into `room`: the length of the output, a prefix of it.
fn decode_into_room<R: Room>(
    data: &[u8],
    threads: usize,
    workers: Option<usize>,
    room: &mut R,
    spare: &mut Spare,
    trace: &mut Trace,
) -> Result<usize, Error> {
    *trace = Trace::default();
    if let Some(w) = workers {
        if let Some(n) = attempt_into(data, w, room, spare, trace) {
            trace.direct = true;
            return Ok(n);
        }
        // as `decode_parallel` drops a refused attempt whole before production decides
        *spare = Spare::default();
        *trace = Trace::default();
    }
    let shape = whole::Shape::for_input(data.len());
    crate::with_stream_blocks(data, threads, |next| {
        whole::assemble_into(shape, room, &mut trace.grows, next)
    })
}

#[cfg(test)]
mod b5;

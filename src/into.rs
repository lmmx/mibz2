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
//! `StreamDecoder` assembly. Both write into the same [`Room`]. On 64-bit Linux that is `Map`, an
//! anonymous mapping extended by `mremap`: the kernel moves page tables, so growth copies and
//! zeroes nothing. Elsewhere it is [`Plain`], a vector, which the general route (the only one those
//! systems have) fills and grows by `decode_parallel`'s own code.
//!
//! Safety: all of the `unsafe` is in `into/map.rs`, each block with its argument. `b5` below
//! holds the tests, Miri's among them.

use crate::placed::contiguous::kept::{attempt_into, Spare};
use crate::{parallel, whole, Error, Kernels};

/// Fully initialised bytes that a decode writes into and that may outlive it.
pub(crate) trait Room {
    fn bytes(&mut self) -> &mut [u8];
    /// The bytes of memory it holds: at least `bytes`' length.
    fn held(&mut self) -> usize {
        self.bytes().len()
    }
    /// Before a decode, nothing in the room being wanted: at least `len` bytes. `None` if the
    /// memory is refused; the room is then usable at whatever length it has.
    fn fit(&mut self, len: usize) -> Option<()>;
    /// During a decode, no thread holding the bytes: at least `want` bytes, `target` if they
    /// can be had. The first `at` bytes survive. `None`, with the room as it was, if refused.
    fn grow(&mut self, at: usize, want: usize, target: usize) -> Option<()>;
    /// The general route: the blocks `next` yields, assembled from the room's start.
    fn assemble(
        &mut self,
        shape: whole::Shape,
        grows: &mut usize,
        next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,
    ) -> Result<usize, Error>
    where
        Self: Sized,
    {
        whole::assemble_into(shape, self, grows, next)
    }
}

/// The room of a system without `mremap`, and the tests' reference for `Map`. No `unsafe`.
#[allow(dead_code)] // (where `Map` is used, by the tests alone)
#[derive(Default)]
pub(crate) struct Plain(Vec<u8>);

impl Room for Plain {
    fn bytes(&mut self) -> &mut [u8] {
        &mut self.0
    }
    fn held(&mut self) -> usize {
        self.0.capacity()
    }
    fn fit(&mut self, len: usize) -> Option<()> {
        // (after `assemble`, the length is the last output's)
        self.0.resize(self.0.capacity(), 0);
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
    /// As `decode_parallel` assembles, so that growth is the allocator's `realloc`, which may move
    /// pages where a new vector must copy.
    fn assemble(
        &mut self,
        shape: whole::Shape,
        grows: &mut usize,
        next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,
    ) -> Result<usize, Error> {
        self.0.clear();
        whole::assemble_onto(&mut self.0, shape, grows, next)?;
        Ok(self.0.len())
    }
}

/// The target's own room. An allow-list: `Map`'s constants were checked on each architecture named.
#[cfg(all(
    target_os = "linux",
    target_pointer_width = "64",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "powerpc64",
        target_arch = "s390x",
        target_arch = "loongarch64"
    )
))]
#[path = "into/map.rs"]
mod best;
#[cfg(not(all(
    target_os = "linux",
    target_pointer_width = "64",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "powerpc64",
        target_arch = "s390x",
        target_arch = "loongarch64"
    )
)))]
mod best {
    pub(crate) type Best = super::Plain;
}

/// `--cfg mibz2_plain_room` builds Linux with the other systems' room, to test and time it.
#[cfg(not(mibz2_plain_room))]
type Held = best::Best;
#[cfg(mibz2_plain_room)]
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
    /// bytes of output memory held after the call
    pub room: usize,
}

/// Memory for [`decode_parallel_into`]'s output, kept between calls.
///
/// **What it holds.** Room for the largest output so far, and the decoder's working memory (some
/// tens of megabytes), until [`release`](Self::release) or drop: after an output of 839 MB, about
/// 907 MiB, where a process that frees each `decode_parallel` output holds about 70. No decode that
/// succeeds gives any of it back. The room is reserved before the output's size is known, so its
/// address space can be several times the output's: at first four times the *input's* length, or 1
/// MiB if that is more. The part never written takes no physical memory on Linux.
///
/// Making a buffer allocates nothing. One buffer serves one decode at a time; it can move between
/// threads.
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

    /// Gives back all the memory it holds, as dropping it does. The next decode starts as a new
    /// buffer's does. It takes the time that freeing the output would have: about 45 ms for 839 MB,
    /// on a machine where decoding it took 117. (The allocator may itself keep memory that a decode
    /// has freed, as after `decode_parallel`.)
    pub fn release(&mut self) {
        self.room = Held::default();
        self.spare = Spare::default();
        self.trace.room = 0;
    }

    #[doc(hidden)]
    pub fn trace(&self) -> Trace {
        self.trace
    }
}

/// [`decode_parallel`](crate::decode_parallel) into memory kept in `out`: the same bytes, or the
/// same error. The output is borrowed from `out` until its next use.
///
/// For decoding several inputs, of any sizes, in one process. The first call costs what
/// `decode_parallel` does. Later ones save the system's work of supplying the output's pages and
/// taking them back, and in exchange `out` holds that memory in between: see [`OutputBuffer`]. With
/// few threads most of that saving is in not freeing each output, after the call. For a single
/// input `decode_parallel` is the simpler call and as fast.
///
/// # Errors
///
/// Exactly `decode_parallel`'s, and as there no part of the output comes with one. `out` can be
/// used again at once. A decode that fails without having grown the buffer leaves its memory held;
/// one that had grown it gives back all of the output's memory, what was held before included.
///
/// As `decode_parallel` does, it aborts the process if memory for the output is refused.
///
/// ```
/// # fn main() -> Result<(), mibz2::Error> {
/// # let files = [
/// #     &b"\x42\x5a\x68\x39\x31\x41\x59\x26\x53\x59\xc1\xc0\x80\xe2\x00\x00\x01\x41\x00\x00\x10\x02\x44\xa0\x00\x30\xcd\x00\xc3\x46\x29\x97\x17\x72\x45\x38\x50\x90\xc1\xc0\x80\xe2"[..],
/// #     &b"\x42\x5a\x68\x39\x31\x41\x59\x26\x53\x59\x1d\x5e\x59\xd5\x00\x00\x00\xc1\x00\x00\x10\x00\x60\x20\x00\x21\x98\x19\x84\x61\x77\x24\x53\x85\x09\x01\xd5\xe5\x9d\x50"[..],
/// # ];
/// # let mut all = Vec::new();
/// let mut out = mibz2::OutputBuffer::new();
/// for file in files {
///     let text: &[u8] = mibz2::decode_parallel_into(file, 4, &mut out)?;
///     // `text` borrows `out` until the next call
/// #   all.extend_from_slice(text);
/// }
/// # assert_eq!(all, b"hello\nhi\n");
/// out.release(); // or drop it
/// # Ok(())
/// # }
/// ```
pub fn decode_parallel_into<'a>(
    data: &[u8],
    threads: usize,
    out: &'a mut OutputBuffer,
) -> Result<&'a [u8], Error> {
    let held = out.room.held();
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
    if n.is_err() && out.room.held() > held {
        // room made for an output there turned out not to be
        out.room = Held::default();
    }
    out.trace.room = out.room.held();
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
/// written: it costs two system calls. The threshold is the process's, so freed buffers then stay
/// in the heap, tens of megabytes, as they do after `decode_parallel`. (The direct route keeps
/// its own scratch.)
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
        trace.warm = 0; // (its growths are still this decode's)
    }
    let shape = whole::Shape::for_input(data.len());
    crate::with_stream_blocks(data, threads, |next| {
        room.assemble(shape, &mut trace.grows, next)
    })
}

#[cfg(test)]
mod b5;

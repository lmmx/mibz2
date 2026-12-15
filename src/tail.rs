//! A whole output handed to Python without holding it twice (claim `python-zero-extra-copy`,
//! mechanism `python-uninit-pybytes-tail-fill`).
//!
//! `decompress()` and a reader's whole `read()` decode into one `Vec<u8>`, and a Python
//! `bytes` must own its storage inline, so the bytes are copied once into the result. Under the
//! abi3 Limited API there is no `_PyBytes_Resize`, so the result can only be made at its final
//! length once the length is known, and PyO3's `PyBytes::new` / `new_with` then hold the source
//! and a fully resident result at once: about 2x the output at the peak (`new_with` zero-fills
//! the result before its closure runs, faulting in every page while the source is still live).
//!
//! Here the result is made uninitialised (`PyBytes_FromStringAndSize(NULL, n)`, whose pages a
//! large allocation leaves untouched until written) and filled from its tail in windows of at
//! most `window` bytes; after each window the source is truncated and shrunk, which for a
//! large glibc allocation is an in-place `mremap` that returns the consumed pages. The peak is
//! about the output plus one window. Every byte is still copied exactly once.
//!
//! Shrinking a large allocation in place is what glibc and musl do; another allocator may
//! instead move the shrunk block, copying it each time, so [`SHRINKS_IN_PLACE`] limits the
//! shrinking to Linux and elsewhere the source is dropped whole once copied (the old peak,
//! never worse).
//!
//! Safety: the one `unsafe` operation is [`uninit_slice`], which views memory the caller owns
//! exclusively as `MaybeUninit<u8>`; `b5` below runs it under Miri over an allocation made the
//! same way (uninitialised, exclusively owned), and the Python caller's argument is at its call.

use std::mem::MaybeUninit;

/// Whether shrinking the source returns its pages without moving it (glibc's and musl's
/// `realloc` shrink a large `mmap`ped block in place by `mremap`)
pub(crate) const SHRINKS_IN_PLACE: bool = cfg!(target_os = "linux");

/// The most bytes copied between shrinks of the source: the peak's excess over the output
pub(crate) const WINDOW: usize = 8 << 20;

/// `src` written over `dst` (equal lengths). Safe code: the loop is recognised as a `memcpy`
/// (`write_copy_of_slice` is not stable at the crate's MSRV)
#[inline]
fn write_into(dst: &mut [MaybeUninit<u8>], src: &[u8]) {
    debug_assert_eq!(dst.len(), src.len());
    for (d, s) in dst.iter_mut().zip(src) {
        *d = MaybeUninit::new(*s);
    }
}

/// Fill all of `dst` with `src` (whose length must equal it), from the tail, `window` bytes at
/// a time; when `shrink`, `src` is truncated and shrunk to its unread head after each window, so
/// its pages go back as they are consumed. Returns with every byte of `dst` written, `src`
/// freed. Panics, writing nothing, if the lengths differ
pub(crate) fn drain_tail_into(
    dst: &mut [MaybeUninit<u8>],
    mut src: Vec<u8>,
    window: usize,
    shrink: bool,
) {
    assert_eq!(dst.len(), src.len(), "result and source lengths differ");
    let window = window.max(1);
    if !shrink {
        write_into(dst, &src);
        return;
    }
    let mut end = src.len();
    while end > 0 {
        let start = end.saturating_sub(window);
        write_into(&mut dst[start..end], &src[start..end]);
        src.truncate(start);
        src.shrink_to_fit();
        end = start;
    }
}

/// `len` bytes at `ptr` as uninitialised bytes to write.
///
/// # Safety
///
/// `ptr` must be valid for writes of `len` bytes, those bytes must not be read, written or
/// freed through any other path for `'a`, and `len <= isize::MAX` (the same contract as
/// `slice::from_raw_parts_mut`; `MaybeUninit<u8>` makes no claim that they are initialised)
#[inline]
pub(crate) unsafe fn uninit_slice<'a>(ptr: *mut u8, len: usize) -> &'a mut [MaybeUninit<u8>] {
    // SAFETY: the caller's contract above is `from_raw_parts_mut`'s; `MaybeUninit<u8>` has
    // `u8`'s size and alignment, and any bit pattern (or none) is a valid `MaybeUninit<u8>`
    unsafe { std::slice::from_raw_parts_mut(ptr.cast::<MaybeUninit<u8>>(), len) }
}

#[cfg(test)]
mod b5 {
    //! `uninit_slice` over an uninitialised allocation, as the Python caller makes one, filled
    //! by `drain_tail_into` at every window and length boundary; Miri checks that no byte is
    //! read before it is written and that the views stay in bounds
    //! (`cargo miri test --lib tail::b5`)
    use super::*;
    use std::alloc::{alloc, dealloc, Layout};

    fn source(len: usize, seed: u8) -> Vec<u8> {
        (0..len)
            .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
            .collect()
    }

    /// `src` through an uninitialised allocation, read back only after the fill
    fn through_uninit(src: Vec<u8>, window: usize, shrink: bool) -> Vec<u8> {
        let len = src.len();
        if len == 0 {
            let mut dst: [MaybeUninit<u8>; 0] = [];
            drain_tail_into(&mut dst, src, window, shrink);
            return Vec::new();
        }
        let layout = Layout::array::<u8>(len).unwrap();
        // SAFETY: a non-zero layout; the pointer is checked for null below
        let ptr = unsafe { alloc(layout) };
        assert!(!ptr.is_null());
        {
            // SAFETY: `ptr` is a fresh allocation of `len` bytes, used through nothing else
            // while `dst` lives
            let dst = unsafe { uninit_slice(ptr, len) };
            drain_tail_into(dst, src, window, shrink);
        }
        // SAFETY: `drain_tail_into` wrote every byte of the `len` just viewed; `ptr` is live
        let out = unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec();
        // SAFETY: allocated above with this layout, not freed elsewhere
        unsafe { dealloc(ptr, layout) };
        out
    }

    #[test]
    fn miri_tail_fill_every_boundary() {
        for len in [0usize, 1, 2, 7, 8, 9, 16, 17, 63, 64, 65] {
            for window in [0usize, 1, 3, 8, 64, 100] {
                for shrink in [false, true] {
                    let src = source(len, len as u8 ^ window as u8);
                    let want = src.clone();
                    assert_eq!(
                        through_uninit(src, window, shrink),
                        want,
                        "len {len} window {window} shrink {shrink}"
                    );
                }
            }
        }
    }

    #[test]
    fn miri_tail_fill_spare_capacity() {
        // the decoder's Vec usually has spare capacity past its length
        let mut src = Vec::with_capacity(100);
        src.extend_from_slice(&source(37, 5));
        let want = src.clone();
        assert_eq!(through_uninit(src, 8, true), want);
    }

    #[test]
    #[should_panic(expected = "lengths differ")]
    fn mismatched_lengths_panic_before_writing() {
        let mut dst = [MaybeUninit::<u8>::uninit(); 4];
        drain_tail_into(&mut dst, vec![1, 2, 3], 2, true);
    }

    #[test]
    fn large_source_returns_its_pages_as_it_goes() {
        // not under Miri (too large to interpret): 48 MiB in 8 MiB windows, exact
        if cfg!(miri) {
            return;
        }
        let len = 48 << 20;
        let src = source(len, 9);
        let want = src.clone();
        assert_eq!(through_uninit(src, WINDOW, SHRINKS_IN_PLACE), want);
    }
}

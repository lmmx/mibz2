//! The Python whole-output handover's safe half (`python::bytes_from_vec`, claim
//! `python-zero-extra-copy`): moving a decoded `Vec` into an uninitialised destination from
//! the back while the source shrinks behind. It has no PyO3 dependency, so its B5 tests
//! (`b5::miri_*`) run under the crate's Miri job without the `python` feature.
#![cfg_attr(not(feature = "python"), allow(dead_code))]

use std::mem::MaybeUninit;

/// `src` written over the start of `dst` (`dst.len() >= src.len()`). Safe code: the loop is
/// recognised as a `memcpy` (as `whole::write_into`)
#[inline]
pub(crate) fn write_into(dst: &mut [MaybeUninit<u8>], src: &[u8]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = MaybeUninit::new(*s);
    }
}

/// `src` moved into `dst` (`dst.len() == src.len()`) from the back, `step` bytes at a time,
/// `src` truncated and shrunk behind each step, so the two hold no more than `step` bytes in
/// common: where the allocator returns a shrunk large allocation's pages (glibc's `realloc`
/// of an `mmap`ped chunk is an `mremap`), the source's pages go as the destination's are
/// faulted in. Every byte of `dst` is written. Safe code (the caller's `dst` may be
/// uninitialised: it is written, never read)
pub(crate) fn move_back_first(dst: &mut [MaybeUninit<u8>], mut src: Vec<u8>, step: usize) {
    assert_eq!(dst.len(), src.len());
    let step = step.max(1);
    while !src.is_empty() {
        let end = src.len();
        let at = end.saturating_sub(step);
        write_into(&mut dst[at..end], &src[at..]);
        src.truncate(at);
        if cfg!(all(target_os = "linux", target_env = "gnu")) {
            // (elsewhere a shrinking `realloc` may move the rest: keep it, as before)
            src.shrink_to(at);
        }
    }
}

#[cfg(test)]
mod b5 {
    use super::move_back_first;
    use std::mem::MaybeUninit;

    /// `move_back_first` writes every byte of an uninitialised destination exactly from the
    /// source, at every length against every step (none, one, partial and many steps; a
    /// step of 0 is taken as 1). Miri checks no uninitialised byte is read.
    #[test]
    fn miri_move_back_first_writes_every_byte() {
        for n in [0usize, 1, 2, 7, 8, 9, 63, 64, 65, 257] {
            for step in [0usize, 1, 3, 8, 64, 65, 300] {
                let src: Vec<u8> = (0..n).map(|i| (i * 131 + 7) as u8).collect();
                let want = src.clone();
                let mut dst: Vec<MaybeUninit<u8>> = Vec::with_capacity(n);
                dst.resize_with(n, MaybeUninit::uninit);
                move_back_first(&mut dst, src, step);
                // SAFETY: move_back_first wrote all n bytes (what this test checks; under
                // Miri, reading an unwritten byte here is reported)
                let got: Vec<u8> = dst.iter().map(|b| unsafe { b.assume_init() }).collect();
                assert_eq!(got, want, "n {n} step {step}");
            }
        }
    }

    #[test]
    #[should_panic]
    fn move_back_first_rejects_a_length_mismatch() {
        let mut dst = vec![MaybeUninit::<u8>::uninit(); 3];
        move_back_first(&mut dst, vec![1, 2], 1);
    }
}

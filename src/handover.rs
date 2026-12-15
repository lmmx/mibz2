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
/// faulted in. Each step's range is split among at most `copiers` threads (scoped; none given
/// less than `piece` bytes, the last piece written by this thread), which spreads the
/// destination's first-touch faults as `whole`'s copiers do (claim
/// `python-decompress-shrink-behind`). Every byte of `dst` is written. Safe code (the
/// caller's `dst` may be uninitialised: it is written, never read)
pub(crate) fn move_back_first(
    mut dst: &mut [MaybeUninit<u8>],
    mut src: Vec<u8>,
    step: usize,
    piece: usize,
    copiers: usize,
) {
    assert_eq!(dst.len(), src.len());
    let step = step.max(1);
    while !src.is_empty() {
        let at = src.len().saturating_sub(step);
        let (head, tail) = std::mem::take(&mut dst).split_at_mut(at);
        let from = &src[at..];
        let per = from.len().div_ceil(copiers.max(1)).max(piece.max(1));
        if per >= from.len() {
            write_into(tail, from);
        } else {
            // pieces whose thread the OS refused (`Scope::spawn` would panic: EAGAIN under a
            // thread or pids limit), written here once the scope has joined the rest
            let mut refused: Vec<usize> = Vec::new();
            std::thread::scope(|s| {
                let mut pieces = tail.chunks_mut(per).zip(from.chunks(per)).enumerate();
                let last = pieces.next_back();
                for (i, (d, f)) in pieces {
                    if spawn_refused()
                        || std::thread::Builder::new()
                            .spawn_scoped(s, move || write_into(d, f))
                            .is_err()
                    {
                        refused.push(i);
                    }
                }
                if let Some((_, (d, f))) = last {
                    write_into(d, f);
                }
            });
            for i in refused {
                let at = i * per; // (a refused piece is never the last, so it is `per` long)
                write_into(&mut tail[at..at + per], &from[at..at + per]);
            }
        }
        dst = head;
        src.truncate(at);
        if cfg!(all(target_os = "linux", target_env = "gnu")) {
            // (elsewhere a shrinking `realloc` may move the rest: keep it, as before)
            src.shrink_to(at);
        }
    }
}

/// Whether to treat the next copier as refused by the OS (tests: [`REFUSE_SPAWNS`])
#[inline]
fn spawn_refused() -> bool {
    #[cfg(test)]
    {
        REFUSE_SPAWNS.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        false
    }
}

// Tests: every copier counts as refused, so the fallback writes its piece. Per thread, so the
// refusal test does not leak into tests libtest runs beside it (the copiers' own coverage)
#[cfg(test)]
std::thread_local! {
    static REFUSE_SPAWNS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
                move_back_first(&mut dst, src, step, 1, 1);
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
        move_back_first(&mut dst, vec![1, 2], 1, 1, 1);
    }

    /// With copiers: every length, step, piece and copier count (0 and 1 are this thread
    /// alone) writes every byte of an uninitialised destination exactly; under Miri the
    /// copiers' hand-over is checked by its data-race detector too
    #[test]
    fn miri_move_back_first_with_copiers() {
        for n in [0usize, 1, 2, 7, 9, 64, 65, 257] {
            for step in [0usize, 1, 5, 64, 300] {
                for piece in [0usize, 1, 3, 40] {
                    for copiers in [0usize, 1, 2, 3, 5] {
                        if cfg!(miri) && (piece == 1 && n > 64) {
                            continue; // (Miri: one thread per byte of a long output is slow)
                        }
                        let src: Vec<u8> = (0..n).map(|i| (i * 131 + 7) as u8).collect();
                        let want = src.clone();
                        let mut dst: Vec<MaybeUninit<u8>> = Vec::with_capacity(n);
                        dst.resize_with(n, MaybeUninit::uninit);
                        move_back_first(&mut dst, src, step, piece, copiers);
                        // SAFETY: as above
                        let got: Vec<u8> = dst.iter().map(|b| unsafe { b.assume_init() }).collect();
                        assert_eq!(
                            got, want,
                            "n {n} step {step} piece {piece} copiers {copiers}"
                        );
                    }
                }
            }
        }
    }

    /// With every copier refused (as under a thread limit), the calling thread writes every
    /// piece: the same bytes, no panic
    #[test]
    fn miri_move_back_first_when_threads_are_refused() {
        super::REFUSE_SPAWNS.with(|r| r.set(true));
        for n in [0usize, 1, 9, 65, 257] {
            for (step, piece, copiers) in [(0, 0, 3), (64, 1, 2), (300, 3, 5), (7, 0, 4)] {
                let src: Vec<u8> = (0..n).map(|i| (i * 131 + 7) as u8).collect();
                let want = src.clone();
                let mut dst: Vec<MaybeUninit<u8>> = Vec::with_capacity(n);
                dst.resize_with(n, MaybeUninit::uninit);
                move_back_first(&mut dst, src, step, piece, copiers);
                // SAFETY: as above
                let got: Vec<u8> = dst.iter().map(|b| unsafe { b.assume_init() }).collect();
                assert_eq!(
                    got, want,
                    "n {n} step {step} piece {piece} copiers {copiers}"
                );
            }
        }
        super::REFUSE_SPAWNS.with(|r| r.set(false));
    }
}

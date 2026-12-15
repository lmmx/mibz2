//! Research only. Append a disjoint prefix of fresh output without first
//! touching pages on the caller. The planner has no unsafe privileges.
use std::mem::{self, MaybeUninit};
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[derive(Default)]
struct Counts {
    carved: AtomicUsize,
    complete: AtomicUsize,
}

enum Storage<'a> {
    Existing(&'a mut [u8]),
    Fresh(&'a mut [MaybeUninit<u8>], &'a Counts),
}

impl Storage<'_> {
    fn len(&self) -> usize {
        match self {
            Self::Existing(buf) => buf.len(),
            Self::Fresh(buf, _) => buf.len(),
        }
    }
}

/// Sole owner of the unassigned suffix. Only this module constructs fresh
/// storage or records progress. Neither a tail nor a piece can be cloned.
pub(crate) struct Tail<'a>(Storage<'a>);

pub(crate) struct Piece<'a> {
    buf: Storage<'a>,
    used: usize,
}

impl<'a> Tail<'a> {
    pub(crate) fn existing(bytes: &'a mut [u8]) -> Self {
        Self(Storage::Existing(bytes))
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn carve(&mut self, len: usize) -> Option<Piece<'a>> {
        if len > self.len() {
            return None;
        }
        let buf = match &mut self.0 {
            Storage::Existing(rest) => {
                let (head, next) = mem::take(rest).split_at_mut(len);
                *rest = next;
                Storage::Existing(head)
            }
            Storage::Fresh(rest, counts) => {
                let (head, next) = mem::take(rest).split_at_mut(len);
                *rest = next;
                // Disjoint subranges of a single spare slice. Even the sum of
                // all requests cannot overflow. Dropping a piece leaves a debt.
                counts.carved.fetch_add(len, Relaxed);
                Storage::Fresh(head, *counts)
            }
        };
        Some(Piece { buf, used: 0 })
    }
}

impl Piece<'_> {
    pub(crate) fn len(&self) -> usize {
        self.buf.len()
    }

    pub(crate) fn written(&self) -> usize {
        self.used
    }

    pub(crate) fn copy(&mut self, src: &[u8]) -> Option<()> {
        let end = self.used.checked_add(src.len())?;
        match &mut self.buf {
            Storage::Existing(buf) => buf.get_mut(self.used..end)?.copy_from_slice(src),
            Storage::Fresh(buf, _) => {
                for (dst, &b) in buf.get_mut(self.used..end)?.iter_mut().zip(src) {
                    dst.write(b);
                }
            }
        }
        self.used = end;
        Some(())
    }

    pub(crate) fn fill(&mut self, n: usize, byte: u8) -> Option<()> {
        let end = self.used.checked_add(n)?;
        match &mut self.buf {
            Storage::Existing(buf) => buf.get_mut(self.used..end)?.fill(byte),
            Storage::Fresh(buf, _) => buf.get_mut(self.used..end)?.fill(MaybeUninit::new(byte)),
        }
        self.used = end;
        Some(())
    }

    /// Read a finished CRC tile while this piece is exclusively owned.
    pub(crate) fn bytes(&self, range: Range<usize>) -> Option<&[u8]> {
        if range.end > self.used {
            return None;
        }
        match &self.buf {
            Storage::Existing(buf) => buf.get(range),
            Storage::Fresh(buf, _) => {
                let prefix = buf.get(range)?;
                // SAFETY: used starts at zero. Only copy and fill advance it,
                // after writing every byte between old and new used. The range
                // is ordered and in bounds by get, with end <= used. u8 has
                // the size and alignment of MaybeUninit<u8>, accepts all bit
                // patterns and has no padding. The result borrows self, so no
                // further write or completion can overlap this read.
                Some(unsafe { std::slice::from_raw_parts(prefix.as_ptr().cast(), prefix.len()) })
            }
        }
    }

    /// Consume the unique piece. No safe call can settle this range twice.
    pub(crate) fn finish(self) -> Option<()> {
        if self.used != self.len() {
            return None;
        }
        if let Storage::Fresh(_, counts) = self.buf {
            counts.complete.fetch_add(self.used, Relaxed);
        }
        Some(())
    }
}

/// The caller reserves fallibly before entering. The scoped writer can
/// neither resize the vector nor export a reference into this epoch.
pub(crate) fn append<R>(
    dst: &mut Vec<u8>,
    end: usize,
    write: impl for<'a> FnOnce(Tail<'a>) -> Option<R>,
) -> Option<R> {
    let before = dst.len();
    let wanted = end.checked_sub(before)?;
    let mut counts = Counts::default();
    let data = dst.spare_capacity_mut().get_mut(..wanted)?;
    let result = write(Tail(Storage::Fresh(data, &counts)))?;
    // Exclusive access again, including when the writer used scoped threads.
    let n = *counts.carved.get_mut();
    if n > wanted || n != *counts.complete.get_mut() {
        return None;
    }
    // SAFETY: the only fresh tail is the prefix of spare_capacity_mut above.
    // Each carve takes the next disjoint prefix by split_at_mut. Finish can
    // credit its length only once and only after initialising the entire piece.
    // The totals are bounded by wanted, so equality proves there is no hole,
    // even if a piece was dropped or forgotten. The higher-ranked callback is
    // over and the exclusive vector borrow is back. before+n <= end <= capacity.
    // Panics, errors and incomplete writes leave the old length unchanged.
    unsafe { dst.set_len(before + n) };
    Some(result)
}

#[cfg(test)]
mod pooled_spare {
    use super::*;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    fn start() -> Vec<u8> {
        let mut buf = Vec::with_capacity(37);
        buf.extend_from_slice(b"old");
        buf
    }

    #[test]
    fn out_of_order_scoped_writes_commit_only_the_assigned_prefix() {
        let mut v = start();
        let result = append(&mut v, 35, |mut tail| {
            let mut a = tail.carve(5)?;
            let mut b = tail.carve(4)?;
            let mut c = tail.carve(6)?;
            assert_eq!(tail.len(), 17);
            std::thread::scope(|s| {
                let job = s.spawn(move || {
                    c.fill(1, b'_')?;
                    c.copy(b"abcde")?;
                    assert_eq!(c.bytes(0..6)?, b"_abcde");
                    c.finish()
                });
                b.copy(b"last")?;
                b.finish()?;
                job.join().unwrap()?;
                a.copy(b"one")?;
                a.fill(2, b'!')?;
                a.finish()
            })
        });
        assert_eq!(result, Some(()));
        assert_eq!(v, b"oldone!!last_abcde");
        let end = v.len();
        assert_eq!(append(&mut v, end, |mut tail| tail.carve(0)?.finish()), Some(()));
        assert_eq!(v, b"oldone!!last_abcde");
        v.try_reserve_exact(4096).unwrap();
        append(&mut v, end + 4096, |mut tail| {
            let mut p = tail.carve(2)?;
            p.copy(b"ok")?;
            p.finish()
        }).unwrap();
        assert_eq!(v, b"oldone!!last_abcdeok");
    }

    #[test]
    fn writer_never_exposes_the_future_or_advances_on_error() {
        let mut v = start();
        append(&mut v, 9, |mut t| {
            assert!(t.carve(7).is_none());
            let mut p = t.carve(6)?;
            assert!(p.bytes(0..1).is_none());
            assert_eq!(p.bytes(0..0)?, b"");
            p.copy(b"abc")?;
            assert_eq!(p.bytes(1..3)?, b"bc");
            assert!(p.bytes(0..4).is_none());
            assert!(p.bytes(4..usize::MAX).is_none());
            assert!(p.copy(b"DEFG").is_none());
            assert!(p.fill(usize::MAX, b'x').is_none());
            assert_eq!(p.written(), 3);
            p.fill(3, b'Y')?;
            assert_eq!(p.bytes(0..6)?, b"abcYYY");
            p.finish()
        }).unwrap();
        assert_eq!(v, b"oldabcYYY");
        assert!(append(&mut v, 0, |_| Some(())).is_none());
        assert!(append(&mut v, usize::MAX, |_| Some(())).is_none());
        assert_eq!(v, b"oldabcYYY");
    }

    #[test]
    fn a_forgotten_piece_partial_write_or_false_success_never_commits() {
        for i in 0..4 {
            let mut v = start();
            assert_eq!(append(&mut v, 35, |mut t| {
                let mut p = t.carve(4)?;
                let mut q = t.carve(6)?;
                let mut r = t.carve(1)?;
                p.copy(b"done")?;
                p.finish()?;
                r.fill(1, 10)?;
                r.finish()?;
                q.copy(b"ab")?;
                match i {
                    0 => {
                        let _forgotten = std::mem::ManuallyDrop::new(q);
                    }
                    1 => assert!(q.finish().is_none()),
                    2 => {
                        q.fill(4, 2)?;
                        q.finish()?;
                        return None;
                    }
                    _ => (),
                }
                Some(())
            }), None);
            assert_eq!(v, b"old");
        }
    }

    #[test]
    #[cfg(panic = "unwind")]
    fn unwinding_even_after_finish_preserves_the_original_vector() {
        for after in [false, true] {
            let mut v = start();
            let caught = catch_unwind(AssertUnwindSafe(|| {
                append::<()>(&mut v, 9, |mut t| {
                    let mut p = t.carve(6)?;
                    p.fill(2, 3)?;
                    if after {
                        p.fill(4, 7)?;
                        p.finish()?;
                    }
                    panic!("abort this epoch")
                })
            }));
            assert!(caught.is_err());
            assert_eq!(v, b"old");
        }
    }

    fn exercise(seed: u64) {
        let mut x = seed.wrapping_add(1);
        let mut roll = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as usize % n
        };
        let mut v = start();
        let mut oracle = v.clone();
        for _ in 0..3 {
            let max = roll(383);
            let end = v.len() + max;
            v.try_reserve_exact(max).unwrap();
            let mut add = Vec::new();
            let abort = roll(8) == 0;
            let result = append(&mut v, end, |mut tail| {
                let mut todo = Vec::new();
                while tail.len() > 0 && roll(9) != 0 {
                    let len = 1 + roll(tail.len().min(79));
                    let data: Vec<_> = (0..len).map(|_| roll(256) as u8).collect();
                    add.extend_from_slice(&data);
                    todo.push((tail.carve(len)?, data));
                }
                while !todo.is_empty() {
                    let (mut piece, data) = todo.swap_remove(roll(todo.len()));
                    let mut i = 0;
                    while i < data.len() {
                        let n = 1 + roll(data.len() - i);
                        if n == 1 {
                            piece.fill(1, data[i])?;
                        } else {
                            piece.copy(&data[i..i + n])?;
                        }
                        i += n;
                        assert_eq!(piece.bytes(0..i)?, &data[..i]);
                        assert!(piece.bytes(0..i + 1).is_none());
                    }
                    piece.finish()?;
                }
                (!abort).then_some(())
            });
            assert_eq!(result.is_some(), !abort);
            if !abort {
                oracle.extend(add);
            }
            assert_eq!(v, oracle);
        }
    }

    #[test]
    fn differential_append_and_partial_failure() {
        for seed in 0..if cfg!(miri) { 4 } else { 4096 } {
            exercise(seed);
        }
    }

    #[test]
    fn credits_are_local_to_their_own_allocation() {
        let mut outer = start();
        let mut inner = start();
        let mut existing = [0u8; 6];
        let result = append(&mut outer, 9, |mut a| {
            let mut missing = a.carve(6)?;
            missing.copy(b"x")?;
            let mut other = Tail::existing(&mut existing).carve(6)?;
            other.copy(b"public")?;
            other.finish()?;
            append(&mut inner, 9, |mut b| {
                let mut complete = b.carve(6)?;
                complete.copy(b"inside")?;
                complete.finish()
            })?;
            // Neither an unrelated complete append nor an existing slice
            // can discharge the unfilled part of this epoch.
            Some(())
        });
        assert!(result.is_none());
        assert_eq!(outer, b"old");
        assert_eq!(inner, b"oldinside");
        assert_eq!(existing, *b"public");
    }

    #[test]
    fn empty_pieces_do_not_mask_a_hole() {
        let mut v = start();
        let got = append(&mut v, 9, |mut tail| {
            tail.carve(0)?.finish()?;
            let missing = tail.carve(1)?;
            let mut after = tail.carve(5)?;
            assert_eq!(missing.written(), 0);
            after.copy(b"after")?;
            after.finish()?;
            tail.carve(0)?.finish()
        });
        assert!(got.is_none());
        assert_eq!(v, b"old");
    }
}

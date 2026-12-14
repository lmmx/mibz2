//! `decode_parallel`'s whole-output assembly (claim `decode-parallel-prefault-output`).
//!
//! The reader thread used to append every block with `extend_from_slice` into one fresh
//! `Vec`, so each output page's first-touch fault and kernel zero fill ran serially on that
//! thread, behind the copies (22% of `decode_parallel`'s wall at four threads on the session
//! VM, research/composition-probes/whole-output-prefault). Here the output is reserved in
//! epochs of spare capacity (the first `max(4 x input, 1 MiB)`, then doubling the total;
//! glibc grows a large allocation by mremap, so growth copies nothing), and within each epoch
//! a scoped helper thread writes one byte per page of the spare capacity, `piece` bytes at a
//! time, and hands each piece over a bounded channel at most `ahead` pieces in front of the
//! reader. The reader copies each block into the pieces it receives, in order, from the start
//! of the spare capacity, and the epoch's prefix it filled becomes part of the `Vec` with one
//! `set_len`. The over-reservation is returned by `shrink_to_fit` at the end.
//!
//! The faults still happen, on the helper, so total work is unchanged; what changes is that
//! they no longer serialise behind the reader's copies. Extra peak memory is bounded by the
//! pieces touched ahead of the reader, `(ahead + 2) x piece`: the reader's partly written
//! piece, `ahead` waiting in the channel, and the one the helper is blocked on in `send`.
//!
//! Safety: the one `unsafe` operation is the `set_len` in [`assemble`]; its argument is
//! there, and `b5` below holds the tests (Miri's among them) that check it.

use crate::Error;
use std::mem::MaybeUninit;
use std::sync::mpsc::sync_channel;

/// The epoch and touch policy: production's is [`Shape::for_input`]; the tests use tiny ones
/// so that every boundary (piece, epoch, block) is crossed in every combination
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shape {
    /// the first epoch's spare capacity, in bytes (later epochs double the total)
    pub first: usize,
    /// the bytes the helper touches before it hands a piece over
    pub piece: usize,
    /// at most this many pieces wait in the channel, touched, ahead of the reader
    pub ahead: usize,
    /// the stride of the helper's writes: one byte per `page` bytes
    pub page: usize,
}

impl Shape {
    /// production's policy: 1 MiB pieces, at most 2 ahead, 4 KiB pages, so at most 4 MiB is
    /// touched ahead of the reader and the zeroed pages are still in the last-level cache when
    /// the reader overwrites them (the probe's 8 MiB pieces put up to 32 MiB ahead, beyond the
    /// i9's 20 MiB L3, and cost CPU there: research/decode-parallel-prefault-output, r1); the
    /// first epoch's floor is 1 MiB, so a small input does not touch more than it uses; the
    /// first epoch is `4 x input`, the shipped append's `with_capacity`, so the reservation
    /// never exceeds the previous assembly's (an `8 x input` first epoch aborted under an
    /// address-space limit where the append succeeded: #3294 review 6323285680)
    pub(crate) fn for_input(input_len: usize) -> Self {
        Shape {
            first: input_len.saturating_mul(4).max(1 << 20),
            piece: 1 << 20,
            ahead: 2,
            page: 4096,
        }
    }
}

/// The blocks, in order, as `next(spent)` yields them (`spent` is the previous block's
/// buffer, given back for reuse; empty the first time), assembled into one `Vec`. `None` ends
/// the output; an error ends it and is returned, with no bytes.
pub(crate) fn assemble(
    shape: Shape,
    mut next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,
) -> Result<Vec<u8>, Error> {
    let piece = shape.piece.max(1);
    let page = shape.page.max(1);
    let mut out: Vec<u8> = Vec::new();
    let mut carry: Vec<u8> = Vec::new();
    let mut carry_at = 0usize;
    loop {
        // (an epoch ends full, len == capacity, or at the end of the output)
        let want = if out.capacity() == 0 {
            shape.first.max(1)
        } else {
            out.capacity()
        };
        out.reserve(want);
        let len = out.len();
        let (n, end) = fill_epoch(
            out.spare_capacity_mut(),
            &mut next,
            &mut carry,
            &mut carry_at,
            piece,
            shape.ahead,
            page,
        );
        // SAFETY: `fill_epoch` returns `n` only after it has written every one of the first
        // `n` elements of the spare capacity it was given, which starts at index `len` of
        // `out`'s allocation: the helper hands the spare capacity over as consecutive
        // `chunks_mut(piece)` from its start, in order, through a FIFO channel with one
        // sender; the reader takes the next piece only once the current one is exhausted,
        // and writes each piece from its start with no gap (`write_into`), adding each
        // write's length to `n` (`fill_epoch`'s invariant: `n` is the length of the written
        // prefix). So `n <= spare.len() = capacity - len`, and the elements `len..len + n`
        // are initialised. The borrow of the spare capacity ended when `fill_epoch`
        // returned, the helper having been joined by its scope.
        unsafe { out.set_len(len + n) };
        if let Some(r) = end {
            r?;
            break;
        }
    }
    // the over-reservation, and any touched but unused tail, go back (mremap shrink)
    out.shrink_to_fit();
    Ok(out)
}

/// `src` written over the start of `dst` (`dst.len() >= src.len()`). Safe code: the loop is
/// recognised as a `memcpy` (`write_copy_of_slice` is not stable at the crate's MSRV).
#[inline]
fn write_into(dst: &mut [MaybeUninit<u8>], src: &[u8]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = MaybeUninit::new(*s);
    }
}

/// One epoch: the blocks (from the rest of `carry`, at `carry_at`) copied into `spare` from
/// its start, while a helper thread first-touches `spare` a piece at a time ahead of the
/// copies. Returns the length of the prefix of `spare` written, and the output's end (or
/// error) if it was reached; otherwise the epoch is full and `carry` keeps what is left.
fn fill_epoch(
    spare: &mut [MaybeUninit<u8>],
    next: &mut dyn FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,
    carry: &mut Vec<u8>,
    carry_at: &mut usize,
    piece: usize,
    ahead: usize,
    page: usize,
) -> (usize, Option<Result<(), Error>>) {
    // invariant: `written` is the length of the prefix of `spare` written by `write_into`
    let mut written = 0usize;
    let mut end: Option<Result<(), Error>> = None;
    std::thread::scope(|s| {
        let (tx, rx) = sync_channel::<&mut [MaybeUninit<u8>]>(ahead);
        s.spawn(move || {
            for p in spare.chunks_mut(piece) {
                for b in p.iter_mut().step_by(page) {
                    // the page's first touch, and its fault, are taken here
                    *b = MaybeUninit::new(0);
                }
                if tx.send(p).is_err() {
                    return; // the reader is done with this epoch
                }
            }
        });
        let mut cur: &mut [MaybeUninit<u8>] = &mut [];
        'blocks: loop {
            // the rest of the current block first, then the next one
            while *carry_at < carry.len() {
                if cur.is_empty() {
                    match rx.recv() {
                        Ok(p) => cur = p,
                        // every piece taken: the epoch is full; carry keeps the rest
                        Err(_) => break 'blocks,
                    }
                }
                let src = &carry[*carry_at..];
                let k = cur.len().min(src.len());
                let (dst, rest) = std::mem::take(&mut cur).split_at_mut(k);
                write_into(dst, &src[..k]);
                cur = rest;
                *carry_at += k;
                written += k;
            }
            // the spent block's buffer goes back to the decoder for reuse
            match next(std::mem::take(carry)) {
                None => {
                    end = Some(Ok(()));
                    break;
                }
                Some(Err(e)) => {
                    end = Some(Err(e));
                    break;
                }
                Some(Ok(b)) => {
                    *carry = b;
                    *carry_at = 0;
                }
            }
        }
        drop(rx); // the helper stops at its next send
    });
    (written, end)
}

#[cfg(test)]
mod b5 {
    use super::*;
    use crate::ErrorKind;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> usize {
            (self.next() % n) as usize
        }
    }

    /// Blocks of random lengths (some empty, some longer than a piece or an epoch), each
    /// byte distinct by position so a misplaced copy is seen
    fn blocks(r: &mut Rng, count: usize, max: u64) -> Vec<Vec<u8>> {
        let mut at = 0u32;
        (0..count)
            .map(|_| {
                let n = if r.below(5) == 0 { 0 } else { r.below(max + 1) };
                (0..n)
                    .map(|_| {
                        at = at.wrapping_add(1);
                        (at.wrapping_mul(2654435761) >> 24) as u8
                    })
                    .collect()
            })
            .collect()
    }

    /// `assemble` over `bs` (an error after `fail_at` blocks if given), checking that each
    /// spent buffer given back is the previous block's
    fn run(shape: Shape, bs: &[Vec<u8>], fail_at: Option<usize>) -> Result<Vec<u8>, Error> {
        let mut i = 0usize;
        assemble(shape, |spent| {
            if i == 0 {
                assert!(spent.is_empty() && spent.capacity() == 0);
            } else {
                assert_eq!(spent, bs[i - 1], "the spent buffer is the previous block");
            }
            if fail_at == Some(i) {
                return Some(Err(Error {
                    kind: ErrorKind::Truncated,
                    block: Some(i as u64),
                    bit: None,
                }));
            }
            let b = bs.get(i).cloned();
            i += 1;
            b.map(Ok)
        })
    }

    fn sweep(cases: usize, seed: u64, max_block: u64) {
        let mut r = Rng(seed);
        for case in 0..cases {
            let shape = Shape {
                first: r.below(40),
                piece: r.below(18),
                ahead: r.below(4),
                page: 1 + r.below(6),
            };
            let count = r.below(12);
            let bs = blocks(&mut r, count, max_block);
            let want: Vec<u8> = bs.concat();
            let got = run(shape, &bs, None).unwrap();
            assert!(
                got == want,
                "case {case} {shape:?}: {} vs {}",
                got.len(),
                want.len()
            );
            assert_eq!(got.capacity(), got.len(), "case {case}: shrunk");
            if !bs.is_empty() {
                let at = r.below(bs.len() as u64 + 1);
                let e = run(shape, &bs, Some(at)).unwrap_err();
                assert_eq!(
                    e.block,
                    Some(at as u64),
                    "case {case}: the error is returned"
                );
            }
        }
    }

    #[test]
    fn assembles_every_boundary() {
        sweep(4000, 0x9e3779b97f4a7c15, 100);
    }

    /// the first reservation is the shipped append's (`4 x input`, at least 1 MiB), no more
    #[test]
    fn production_first_epoch_is_the_shipped_reservation() {
        let cases = [
            (0usize, 1usize << 20),
            (1, 1 << 20),
            (1 << 18, 1 << 20),
            ((1 << 18) + 1, (1 << 20) + 4),
            (60 << 20, 240 << 20),
            (usize::MAX / 2, usize::MAX),
        ];
        for (n, want) in cases {
            assert_eq!(Shape::for_input(n).first, want, "{n}");
        }
    }

    #[test]
    fn production_shape_small_and_across_a_piece() {
        let mut r = Rng(7);
        for (count, max) in [
            (0, 0),
            (1, 0),
            (3, 1000),
            (40, 1 << 20),
            (6, 9 << 20),
            (300, 5000),
        ] {
            let bs = blocks(&mut r, count, max);
            let got = run(Shape::for_input(1 << 10), &bs, None).unwrap();
            assert!(got == bs.concat());
        }
    }

    /// Miri (`cargo miri test --lib -- miri_`): the `set_len`, the pieces' hand-over between
    /// threads and the copies, on tiny shapes; Stacked Borrows and the data-race detector
    #[test]
    fn miri_whole_output_assembly() {
        sweep(if cfg!(miri) { 60 } else { 600 }, 0x2545f4914f6cdd1d, 40);
    }
    fn bz2(data: &[u8], level: u32) -> Vec<u8> {
        use std::io::Write;
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    /// The real parallel decoder through tiny shapes (every block crosses pieces and
    /// epochs) against the sequential decode, on several blocks and two streams, and on
    /// corrupt input the same error as the sequential decode's kind
    #[test]
    fn decode_parallel_differential_on_tiny_shapes() {
        let mut r = Rng(11);
        let text: Vec<u8> = (0..450_000)
            .map(|i| b"abcab racecar"[(i * 7 + (r.next() as usize % 3)) % 13])
            .collect();
        let mut z = bz2(&text, 1);
        z.extend_from_slice(&bz2(&text[..70_000], 9));
        let want = crate::decode(&z).unwrap();
        for shape in [
            Shape {
                first: 0,
                piece: 1,
                ahead: 0,
                page: 1,
            },
            Shape {
                first: 1000,
                piece: 4097,
                ahead: 1,
                page: 4096,
            },
            Shape {
                first: 123_457,
                piece: 65_536,
                ahead: 2,
                page: 4096,
            },
            Shape::for_input(z.len()),
        ] {
            for threads in [1, 3] {
                let got = crate::decode_parallel_shaped(&z, threads, shape).unwrap();
                assert!(got == want, "{shape:?} at {threads}");
            }
        }
        let mut bad = z.clone();
        let at = bad.len() / 2;
        bad[at] ^= 0x10;
        let seq = crate::decode(&bad).unwrap_err();
        for shape in [
            Shape {
                first: 7,
                piece: 3,
                ahead: 1,
                page: 2,
            },
            Shape::for_input(bad.len()),
        ] {
            let e = crate::decode_parallel_shaped(&bad, 3, shape).unwrap_err();
            assert_eq!(
                std::mem::discriminant(&e.kind),
                std::mem::discriminant(&seq.kind)
            );
            assert_eq!(e.block, seq.block);
        }
    }
}

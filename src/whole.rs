//! `decode_parallel`'s whole-output assembly (claim `whole-output-parallel-placement-production`,
//! successor of `decode-parallel-prefault-output`).
//!
//! Producing 210 MB of fresh output is the bound of `decode_parallel` on the i9, not the
//! decode (#3340's readback): each output page's first-touch fault and kernel zero fill, and
//! each byte's copy, ran on one helper and one reader thread (#3294). Faulting and copying
//! fresh memory scales with threads (research/composition-probes/whole-output-parallel-
//! placement), so here they are spread over `copiers` scoped threads:
//!
//! - the output is reserved in epochs of spare capacity, as before (the first `max(4 x input,
//!   1 MiB)`, then doubling the total; glibc grows a large allocation by mremap, so growth
//!   copies nothing);
//! - the reader takes the blocks in order and carves each one's final destination from the
//!   start of the epoch's unwritten spare capacity, in pieces of at most `piece` bytes, so
//!   every offset is exact by construction and the carved prefix has no gap;
//! - each piece (the block shared, its range, its destination) goes to whichever copier is
//!   free, which writes it, so a page's fault is taken by the copier that first writes it;
//! - a block's buffer goes back to the decoder for reuse once its last piece is written (the
//!   holder that drops the last share takes it, `Arc::into_inner`), on a later `read_block`;
//! - the blocks shared with the copiers are bounded in bytes (`inflight`, past one block): the
//!   reader waits for a copier to finish a piece before it takes another block, so memory is
//!   bounded however far the decoder runs ahead;
//! - a block that would cross the epoch's end is copied up to it by the reader itself and the
//!   rest is carried into the next epoch; the epoch's scope joins its copiers, so every carved
//!   byte is written before the epoch's prefix becomes part of the `Vec`.
//!
//! With `copiers == 0` the reader copies every piece itself (the tests' inline cell).
//!
//! Safety: the one `unsafe` operation is the `set_len` in [`assemble`]; its argument is
//! there, and `b5` below holds the tests (Miri's among them) that check it.

use crate::Error;
use std::mem::MaybeUninit;
use std::sync::mpsc::{channel, sync_channel, Receiver};
use std::sync::{Arc, Mutex};

/// The epoch and placement policy: production's is [`Shape::for_input`]; the tests use tiny
/// ones so that every boundary (piece, epoch, block) is crossed in every combination
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shape {
    /// the first epoch's spare capacity, in bytes (later epochs double the total)
    pub first: usize,
    /// the largest piece of a block one copier writes
    pub piece: usize,
    /// the copier threads (0: the reader copies)
    pub copiers: usize,
    /// the bytes of blocks shared with the copiers past which the reader waits for one
    pub inflight: usize,
}

impl Shape {
    /// production's policy: the first epoch is `4 x input`, the shipped append's
    /// `with_capacity`, so the reservation never exceeds the previous assembly's (an `8 x
    /// input` first epoch aborted under an address-space limit where the append succeeded:
    /// #3294 review 6323285680), with a 1 MiB floor; 1 MiB pieces (a Wikidata block is about
    /// 0.5 MB, so a piece is mostly a block, and a 46 MB run-only block spreads over every
    /// copier); at most 16 MiB of blocks shared with the copiers (the order of the decoder's
    /// own 12 MiB `READY_BYTES`, and inside the i9's 20 MiB L3); and [`copiers`] copiers
    pub(crate) fn for_input(input_len: usize) -> Self {
        Shape {
            first: input_len.saturating_mul(4).max(1 << 20),
            piece: 1 << 20,
            copiers: copiers(std::thread::available_parallelism().map_or(1, |n| n.get())),
            inflight: 16 << 20,
        }
    }
}

/// The copiers for a machine of `cpus` logical CPUs: `ceil(cpus / 5)`, at least 2 and at
/// most 4 (4 on the i9's 20). Writing fresh memory is a property of the machine (its page
/// fault and zeroing rate scales to about 4 threads on one socket: research/composition-
/// probes/whole-output-parallel-placement), not of the decode's `threads` (`decode_parallel`'s
/// `threads` is not passed to the assembly). Two replace the previous helper-and-reader pair;
/// a copier with nothing to write waits on its channel, so a decode slower than the copiers
/// costs one blocked thread each.
pub(crate) fn copiers(cpus: usize) -> usize {
    cpus.div_ceil(5).clamp(2, 4)
}

/// A piece for a copier: the block, the start of the piece in it, the piece's destination
/// (its length is the piece's)
type Piece<'a> = (Arc<Vec<u8>>, usize, &'a mut [MaybeUninit<u8>]);

/// `src` written over the start of `dst` (`dst.len() >= src.len()`). Safe code: the loop is
/// recognised as a `memcpy` (`write_copy_of_slice` is not stable at the crate's MSRV).
#[inline]
fn write_into(dst: &mut [MaybeUninit<u8>], src: &[u8]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = MaybeUninit::new(*s);
    }
}

/// A piece written: the block's buffer, if this was its last share
fn place(piece: Piece<'_>) -> Option<Vec<u8>> {
    let (b, at, dst) = piece;
    write_into(dst, &b[at..at + dst.len()]);
    Arc::into_inner(b)
}

/// The assembly's state across epochs
struct Asm {
    /// the block crossing an epoch's end, and how much of it is written
    carry: Option<(Arc<Vec<u8>>, usize)>,
    /// buffers whose blocks are written, to give back to the decoder
    free: Vec<Vec<u8>>,
    /// bytes of the blocks not yet given back (carried, or shared with copiers)
    held: usize,
    /// the output's end (or error), once reached
    end: Option<Result<(), Error>>,
}

impl Asm {
    fn back(&mut self, b: Vec<u8>) {
        self.held -= b.len();
        self.free.push(b);
    }
}

/// The blocks, in order, as `next(spent)` yields them (`spent` is a block this returned
/// before, given back for reuse, or an empty `Vec`), assembled into one `Vec`. `None` ends the
/// output; an error ends it and is returned, with no bytes.
pub(crate) fn assemble(
    shape: Shape,
    mut next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,
) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let mut a = Asm {
        carry: None,
        free: Vec::new(),
        held: 0,
        end: None,
    };
    loop {
        // (an epoch ends full, len == capacity, or at the end of the output)
        let want = if out.capacity() == 0 {
            shape.first.max(1)
        } else {
            out.capacity()
        };
        out.reserve(want);
        let len = out.len();
        let n = fill_epoch(out.spare_capacity_mut(), &mut next, &mut a, shape);
        // SAFETY: `fill_epoch` returns `n` only after every one of the first `n` elements of
        // the spare capacity it was given, which starts at index `len` of `out`'s
        // allocation, has been written: it carves destinations from the start of that spare
        // capacity in order with no gap (`split_at_mut` of the unwritten rest), adding each
        // carved length to `n` (`n` is the length of the carved prefix); each carved
        // destination is written in full, by the reader (`place` inline, or the head of a
        // block crossing the epoch's end) or by a copier (`place`), and every copier has been
        // joined by `fill_epoch`'s scope before it returns, so no write is outstanding and no
        // borrow of the spare capacity remains. So `n <= capacity - len`, and the elements
        // `len..len + n` are initialised.
        unsafe { out.set_len(len + n) };
        if let Some(r) = a.end.take() {
            r?;
            break;
        }
    }
    // the over-reservation goes back (mremap shrink)
    out.shrink_to_fit();
    Ok(out)
}

/// One epoch: the blocks (the carried one first) carved from the start of `spare` and
/// written there, by the copiers or inline. Returns the length of the carved prefix, all of
/// it written; sets `a.end` if the output's end (or an error) was reached, and otherwise the
/// epoch is full.
fn fill_epoch(
    spare: &mut [MaybeUninit<u8>],
    next: &mut dyn FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,
    a: &mut Asm,
    shape: Shape,
) -> usize {
    let piece = shape.piece.max(1);
    // invariant: `carved` is the length of the prefix of `spare` handed out for writing
    let mut carved = 0usize;
    let (tx, rx) = sync_channel::<Piece<'_>>(shape.copiers.max(1) * 2);
    let rx = Mutex::new(rx);
    let rx: &Mutex<Receiver<Piece<'_>>> = &rx;
    let (done_tx, done) = channel::<Option<Vec<u8>>>();
    std::thread::scope(|s| {
        for _ in 0..shape.copiers {
            let done_tx = done_tx.clone();
            s.spawn(move || loop {
                // (the lock is held only to take a piece)
                let p = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
                let Ok(p) = p else { return };
                if done_tx.send(place(p)).is_err() {
                    return;
                }
            });
        }
        // pieces sent and not yet reported done
        let mut outstanding = 0usize;
        let mut rest: &mut [MaybeUninit<u8>] = spare;
        'epoch: loop {
            for d in done.try_iter() {
                outstanding -= 1;
                if let Some(b) = d {
                    a.back(b);
                }
            }
            let (b, mut at) = match a.carry.take() {
                Some(c) => c,
                None => {
                    // bounded sharing: wait for a copier while too much is held
                    while a.held > shape.inflight && outstanding > 0 {
                        let Ok(d) = done.recv() else { break };
                        outstanding -= 1;
                        if let Some(b) = d {
                            a.back(b);
                        }
                    }
                    match next(a.free.pop().unwrap_or_default()) {
                        None => {
                            a.end = Some(Ok(()));
                            break 'epoch;
                        }
                        Some(Err(e)) => {
                            a.end = Some(Err(e));
                            break 'epoch;
                        }
                        Some(Ok(b)) => {
                            a.held += b.len();
                            (Arc::new(b), 0)
                        }
                    }
                }
            };
            while at < b.len() {
                if rest.is_empty() {
                    // the epoch is full: the rest of the block is carried
                    a.carry = Some((b, at));
                    break 'epoch;
                }
                let k = piece.min(b.len() - at).min(rest.len());
                let (dst, r) = std::mem::take(&mut rest).split_at_mut(k);
                rest = r;
                carved += k;
                let p = (Arc::clone(&b), at, dst);
                at += k;
                if shape.copiers == 0 {
                    if let Some(v) = place(p) {
                        a.back(v);
                    }
                } else {
                    outstanding += 1;
                    if let Err(e) = tx.send(p) {
                        // (unreachable while the scope runs, the receiver being alive; kept so
                        // that no piece could go unwritten)
                        outstanding -= 1;
                        if let Some(v) = place(e.0) {
                            a.back(v);
                        }
                    }
                }
            }
            // the reader's own share, the last one if every piece is already written
            if let Some(v) = Arc::into_inner(b) {
                a.back(v);
            }
        }
        drop(tx); // the copiers end once the pieces queued are written
    });
    // every copier has been joined: each piece carved is written
    drop(done_tx);
    for d in done.try_iter().flatten() {
        a.back(d);
    }
    carved
}

/// The bytes [`move_tail_first`] writes per step in production: 32 MiB, so the output and
/// its source overlap by at most one step (a Wikidata `decompress` is 210 MB)
#[cfg_attr(not(feature = "python"), allow(dead_code))]
pub(crate) const MOVE_STEP: usize = 32 << 20;

/// The least bytes [`move_tail_first`] gives one copier in production: a thread is not
/// started for less than 1 MiB
#[cfg_attr(not(feature = "python"), allow(dead_code))]
pub(crate) const MOVE_PIECE: usize = 1 << 20;

/// `src` written over all of `dst` (claim `python-decompress-shrink-behind`): from the end
/// back, `step` bytes at a time (at least 1). Each step's range is split among at most
/// `copiers` threads, none given less than `piece` bytes (the last piece is written by this
/// thread), and, with `shrink`, `src` is then truncated to the bytes still to be written and
/// shrunk to them, so that the destination's pages are faulted as the source's are given back
/// (a large allocation shrinks in place by `mremap` on Linux: the two full-size buffers never
/// coexist). `src` is dropped at the end. Safe code throughout.
///
/// # Panics
/// If `dst.len() != src.len()`.
#[cfg_attr(not(feature = "python"), allow(dead_code))]
pub(crate) fn move_tail_first(
    mut dst: &mut [MaybeUninit<u8>],
    mut src: Vec<u8>,
    step: usize,
    piece: usize,
    copiers: usize,
    shrink: bool,
) {
    assert_eq!(dst.len(), src.len(), "move_tail_first: lengths differ");
    let step = step.max(1);
    while !src.is_empty() {
        let at = src.len().saturating_sub(step);
        let (head, tail) = std::mem::take(&mut dst).split_at_mut(at);
        let from = &src[at..];
        let per = from.len().div_ceil(copiers.max(1)).max(piece.max(1));
        std::thread::scope(|s| {
            let mut pieces = tail.chunks_mut(per).zip(from.chunks(per));
            let last = pieces.next_back();
            for (d, f) in pieces {
                s.spawn(move || write_into(d, f));
            }
            if let Some((d, f)) = last {
                write_into(d, f);
            }
        });
        dst = head;
        src.truncate(at);
        if shrink {
            src.shrink_to_fit();
        }
    }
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
    /// spent buffer given back is empty or an earlier block's, given back once and only after
    /// it was yielded (every block's bytes are distinct by position, so the content names it)
    fn run(shape: Shape, bs: &[Vec<u8>], fail_at: Option<usize>) -> Result<Vec<u8>, Error> {
        let mut i = 0usize;
        let mut back = vec![false; bs.len()];
        assemble(shape, |spent| {
            if !spent.is_empty() {
                let j = (0..i)
                    .find(|&j| !back[j] && bs[j] == spent)
                    .expect("a spent buffer is an earlier block's, not given back before");
                back[j] = true;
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
                copiers: r.below(4),
                inflight: r.below(60),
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

    /// production's copier policy: `ceil(cpus / 5)`, at least 2, at most 4
    #[test]
    fn production_copiers() {
        for (n, want) in [
            (0, 2),
            (1, 2),
            (4, 2),
            (8, 2),
            (10, 2),
            (11, 3),
            (12, 3),
            (16, 4),
            (20, 4),
            (64, 4),
        ] {
            assert_eq!(copiers(n), want, "{n}");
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
                copiers: 0,
                inflight: 0,
            },
            Shape {
                first: 1000,
                piece: 4097,
                copiers: 1,
                inflight: 1,
            },
            Shape {
                first: 123_457,
                piece: 65_536,
                copiers: 3,
                inflight: 200_000,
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
                copiers: 2,
                inflight: 5,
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

    /// `move_tail_first` against a plain copy over every small length, step, piece and
    /// copier count (both shrink modes): every byte lands at its own position, and the
    /// lengths must match
    fn move_sweep(max_len: usize, seed: u64) {
        let mut r = Rng(seed);
        for len in 0..=max_len {
            let src: Vec<u8> = (0..len)
                .map(|i| ((i as u32).wrapping_mul(2654435761) >> 24) as u8)
                .collect();
            for _ in 0..3 {
                let step = r.below(len as u64 + 3);
                let piece = r.below(len as u64 + 3);
                let copiers = r.below(5);
                let shrink = r.below(2) == 0;
                let mut src_v = src.clone();
                if r.below(2) == 0 {
                    src_v.reserve(r.below(64)); // spare capacity to shrink away
                }
                let mut dst = vec![MaybeUninit::new(0xa5u8); len];
                move_tail_first(&mut dst, src_v, step, piece, copiers, shrink);
                let got: Vec<u8> = dst.iter().map(|b| unsafe { b.assume_init() }).collect();
                assert!(
                    got == src,
                    "len {len} step {step} piece {piece} copiers {copiers} shrink {shrink}"
                );
            }
        }
    }

    #[test]
    fn move_tail_first_every_boundary() {
        move_sweep(300, 0x51ed270b);
    }

    /// production's step and piece on outputs around them, from uninitialised memory
    #[test]
    fn move_tail_first_production_shape() {
        for len in [0, 1, MOVE_PIECE - 1, MOVE_PIECE + 1, 3 * MOVE_PIECE + 7] {
            let src: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            let mut dst: Vec<MaybeUninit<u8>> = Vec::with_capacity(len);
            dst.resize_with(len, MaybeUninit::uninit);
            move_tail_first(&mut dst, src.clone(), MOVE_PIECE, MOVE_PIECE, 3, true);
            assert!(dst
                .iter()
                .zip(&src)
                .all(|(d, s)| unsafe { d.assume_init() } == *s));
        }
    }

    #[test]
    #[should_panic(expected = "lengths differ")]
    fn move_tail_first_refuses_unequal_lengths() {
        let mut dst = vec![MaybeUninit::new(0u8); 3];
        move_tail_first(&mut dst, vec![1, 2], 1, 1, 1, true);
    }

    /// Miri (`cargo miri test --lib -- miri_`): the steps' hand-over between threads, from
    /// uninitialised memory (a byte left unwritten is a read of uninitialised memory here)
    #[test]
    fn miri_move_tail_first() {
        let mut r = Rng(0x2545f491);
        for len in [0usize, 1, 2, 7, 33, 64, 97] {
            for _ in 0..if cfg!(miri) { 6 } else { 60 } {
                let src: Vec<u8> = (0..len).map(|i| (i * 7 + 3) as u8).collect();
                let mut dst: Vec<MaybeUninit<u8>> = Vec::with_capacity(len);
                dst.resize_with(len, MaybeUninit::uninit);
                let (step, piece) = (r.below(len as u64 + 2), r.below(len as u64 + 2));
                let (copiers, shrink) = (r.below(4), r.below(2) == 0);
                move_tail_first(&mut dst, src.clone(), step, piece, copiers, shrink);
                let got: Vec<u8> = dst.iter().map(|b| unsafe { b.assume_init() }).collect();
                assert_eq!(
                    got, src,
                    "len {len} step {step} piece {piece} copiers {copiers}"
                );
            }
        }
    }
}

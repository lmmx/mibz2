//! B5: the mapping, the growth on both routes, and parity with `decode_parallel`.
use super::*;
use crate::whole::Shape;

/// The target's own room, whatever `--cfg mibz2_plain_room` says
type Other = best::Best;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// A room that ignores the estimate past `start` bytes, and refuses to pass `most`
struct Tight<R: Room> {
    room: R,
    start: usize,
    most: usize,
    len: usize,
}
impl<R: Room> Tight<R> {
    fn new(room: R, start: usize, most: usize) -> Self {
        Tight {
            room,
            start,
            most,
            len: 0,
        }
    }
}
impl<R: Room> Room for Tight<R> {
    fn bytes(&mut self) -> &mut [u8] {
        &mut self.room.bytes()[..self.len]
    }
    fn fit(&mut self, len: usize) -> Option<()> {
        let n = len.min(self.start);
        self.room.fit(n)?;
        self.len = n;
        Some(())
    }
    fn grow(&mut self, at: usize, want: usize, _target: usize) -> Option<()> {
        if want > self.most {
            return None;
        }
        self.room.grow(at, want, want)?;
        self.len = want;
        Some(())
    }
}

fn growth<R: Room + Default>(rounds: usize, unit: usize) {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let mut room = R::default();
    assert!(room.bytes().is_empty());
    for round in 0..rounds {
        if round % 5 == 4 {
            room = R::default();
        }
        let first = 1 + r.below(unit);
        room.fit(first).unwrap();
        let mut len = room.bytes().len();
        assert!(len >= first);
        let mut at = 0usize;
        for _ in 0..3 {
            for i in (at.next_multiple_of(257)..len).step_by(257) {
                room.bytes()[i] = (i % 251) as u8 + 1;
            }
            at = len;
            let want = len + 1 + r.below(unit);
            room.grow(at, want, want + r.below(unit)).unwrap();
            let b = room.bytes();
            assert!(b.len() >= want);
            for i in (0..at).step_by(257) {
                assert!(
                    b[i] == (i % 251) as u8 + 1,
                    "round {round}: byte {i} of the prefix"
                );
            }
            // (Miri interprets each step)
            let step = if cfg!(miri) { 101 } else { 1 };
            assert!(
                b[at..].iter().step_by(step).all(|&x| x == 0),
                "new bytes are zero"
            );
            len = b.len();
        }
    }
    let len = room.bytes().len();
    for smaller in [1, len / 2 + 1, len] {
        room.fit(smaller).unwrap();
        assert_eq!(room.bytes().len(), len, "a smaller output keeps the room");
    }
    room.fit(len + 1).unwrap();
    assert!(room.bytes().len() > len, "a larger one is made room for");
    let len = room.bytes().len();
    room.bytes()[0] = 77;
    // refused by the length's own bound, and (not under Miri) by the kernel or the allocator
    let most = if cfg!(miri) {
        usize::MAX
    } else {
        isize::MAX as usize / 2
    };
    for too_much in [usize::MAX, isize::MAX as usize + 1, most] {
        assert!(room.grow(len, too_much, too_much).is_none());
        assert_eq!(room.bytes().len(), len, "a refusal changes nothing");
        assert_eq!(room.bytes()[0], 77, "a refusal changes nothing");
        assert_eq!(room.bytes()[len - 1], 0);
    }
    room.grow(len, len + 1, most)
        .expect("the need, where the target is refused");
    assert!(room.bytes().len() > len && room.bytes()[0] == 77);
}

/// Miri: every operation of the mapping, over moves, reuse and drops
#[test]
fn miri_rooms_keep_their_prefix_and_zero_the_rest() {
    let (n, unit) = if cfg!(miri) {
        (3, 70_000)
    } else {
        (200, 3 << 20)
    };
    growth::<Plain>(n, unit);
    growth::<Other>(n, unit);
}

/// Miri: the assembly's threads writing into the mapping, over growth, reuse and errors
#[test]
fn miri_assembly_into_a_room() {
    fn one<R: Room>(r: &mut Rng, room: &mut R, own: bool) {
        let shape = Shape {
            first: r.below(40),
            piece: r.below(18),
            copiers: r.below(4),
            inflight: r.below(60),
        };
        let blocks: Vec<Vec<u8>> = (0..r.below(9))
            .map(|_| (0..r.below(41)).map(|_| r.below(256) as u8).collect())
            .collect();
        let want = blocks.concat();
        let (mut it, mut grows) = (blocks.into_iter(), 0);
        let n = if own {
            room.assemble(shape, &mut grows, |_| it.next().map(Ok))
        } else {
            crate::whole::assemble_into(shape, room, &mut grows, |_| it.next().map(Ok))
        };
        assert!(room.bytes()[..n.unwrap()] == want[..], "{shape:?}");
        let e = room.assemble(shape, &mut grows, |_| {
            Some(Err(Error::new(crate::ErrorKind::Truncated)))
        });
        assert!(e.is_err());
    }
    let mut r = Rng(7);
    let (mut kept, mut vector) = (Other::default(), Plain::default());
    for _ in 0..if cfg!(miri) { 12 } else { 2000 } {
        one(&mut r, &mut kept, true);
        one(&mut r, &mut vector, true);
        one(&mut r, &mut Plain::default(), true);
        one(&mut r, &mut Plain::default(), false);
        // (as the direct route takes the room next)
        let len = r.below(90);
        vector.fit(len).unwrap();
        assert!(vector.bytes().len() >= len);
    }
}

/// The vector's room is its capacity, whatever the last output's length, and its growths count
#[test]
fn a_vector_holds_its_capacity() {
    let (mut room, mut grows) = (Plain::default(), 0);
    let shape = Shape::for_input(1);
    for (blocks, grew) in [(5, true), (5, false), (1, false)] {
        let mut it = vec![vec![7u8; 700_000]; blocks].into_iter();
        let before = (room.held(), std::mem::take(&mut grows));
        let n = room.assemble(shape, &mut grows, |_| it.next().map(Ok));
        assert_eq!(n.unwrap(), blocks * 700_000);
        assert_eq!(grows > 0, grew, "{before:?}");
        assert!(room.held() >= 3_500_000 && room.held() >= before.0);
    }
}

#[test]
fn an_output_buffer_is_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<OutputBuffer>();
}

#[cfg(not(miri))]
mod decodes {
    use super::*;

    fn bz2(data: &[u8], level: u32) -> Vec<u8> {
        use std::io::Write;
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }
    fn text(n: usize, seed: u64) -> Vec<u8> {
        let mut r = Rng(seed);
        let words = ["alpha", "beta ", "gamma\n", "xxxxxxxxxx", " 42,", "delta"];
        let mut v = Vec::with_capacity(n + 10);
        while v.len() < n {
            v.extend_from_slice(words[r.below(6)].as_bytes());
        }
        v.truncate(n);
        v
    }
    fn files() -> Vec<Vec<u8>> {
        let mut two = bz2(&text(250_000, 3), 1);
        two.extend(bz2(&text(1000, 4), 9));
        two.extend(bz2(b"", 9));
        vec![
            bz2(&text(1_500_000, 1), 1),
            bz2(b"", 9),
            bz2(b"a", 1),
            two,
            bz2(&text(2_500_000, 2), 9),
            // far past any estimate: each compressed byte is thousands of output bytes
            bz2(&vec![0; 30_000_000], 9),
            bz2(&text(700_000, 5), 1),
        ]
    }
    /// `None`: the general route; else the direct one on so many workers
    const ROUTES: [Option<usize>; 5] = [None, Some(1), Some(3), Some(4), Some(10)];

    fn into<R: Room>(
        z: &[u8],
        w: Option<usize>,
        room: &mut R,
        spare: &mut Spare,
    ) -> (Result<Vec<u8>, Error>, Trace) {
        let mut t = Trace::default();
        let n = decode_into_room(z, 3, w, room, spare, &mut t);
        (n.map(|n| room.bytes()[..n].to_vec()), t)
    }

    fn sequence<R: Room + Default>() {
        let files = files();
        let want: Vec<_> = files.iter().map(|z| crate::decode(z).unwrap()).collect();
        for w in ROUTES {
            let (mut room, mut spare) = (R::default(), Spare::default());
            for lap in 0..2 {
                for (i, z) in files.iter().enumerate() {
                    let (got, t) = into(z, w, &mut room, &mut spare);
                    assert!(got.unwrap() == want[i], "{w:?} lap {lap} file {i}");
                    if want[i].len() > 1 {
                        assert_eq!(t.direct, w.is_some(), "{w:?} lap {lap} file {i}");
                    }
                    assert!(lap == 0 || t.grows == 0, "a second lap grows nothing");
                }
            }
        }
    }
    #[test]
    fn files_of_different_sizes_in_sequence() {
        sequence::<Plain>();
        sequence::<Other>();
    }

    /// Growth from almost nothing and from just short, on the direct route: no refusal, the
    /// same bytes, and every block planned once (a repeat would trip `Pool`'s accounting)
    fn forced<R: Room + Default>() {
        for z in [&files()[0], &files()[3], &files()[5]] {
            let want = crate::decode(z).unwrap();
            for start in [1, 4096, want.len() / 3, want.len() - 1, want.len()] {
                for w in [1, 3, 10] {
                    let mut room = Tight::new(R::default(), start, usize::MAX);
                    let (mut spare, mut t) = (Spare::default(), Trace::default());
                    let n = attempt_into(z, w, &mut room, &mut spare, &mut t).expect("accepted");
                    assert!(room.bytes()[..n] == want[..], "start {start} workers {w}");
                    // (the estimate itself can fall short of the most compressible inputs)
                    assert!(
                        t.grows > 0 || start >= want.len(),
                        "start {start} workers {w}"
                    );
                }
            }
        }
    }
    #[test]
    fn growth_during_a_decode() {
        forced::<Plain>();
        forced::<Other>();
    }

    /// A refused growth refuses the attempt, and the room still serves what fits it
    #[test]
    fn a_refused_growth() {
        let (small, big) = (bz2(&text(90_000, 8), 1), bz2(&text(900_000, 9), 1));
        let mut room = Tight::new(Other::default(), 100_000, 100_000);
        let (mut spare, mut t) = (Spare::default(), Trace::default());
        for _ in 0..3 {
            assert!(attempt_into(&big, 3, &mut room, &mut spare, &mut t).is_none());
            let n = attempt_into(&small, 3, &mut room, &mut spare, &mut t).unwrap();
            assert!(room.bytes()[..n] == text(90_000, 8)[..]);
        }
    }

    /// Damaged inputs: `decode_parallel`'s bytes or its very error, on every route, in a room
    /// that other decodes have filled, and nothing stale in the next good output
    fn damaged<R: Room + Default>(count: usize, seed: u64) {
        let mut r = Rng(seed);
        let good = [bz2(&text(420_000, 6), 1), files()[3].clone()];
        let want = good.clone().map(|z| crate::decode(&z).unwrap());
        let (mut room, mut spare) = (R::default(), Spare::default());
        let mut errors = 0;
        for i in 0..count {
            let g = i % 2;
            let mut bad = good[g].clone();
            let at = r.below(bad.len());
            match i % 5 {
                0 => bad[at] ^= 1 << r.below(8),
                1 => bad.truncate(at),
                2 => {
                    let end = (at + r.below(64)).min(bad.len());
                    bad[at..end].fill(r.below(256) as u8);
                }
                3 => bad.extend_from_slice(&good[1 - g][..r.below(5000)]),
                _ => {
                    bad.drain(at..(at + r.below(3)).min(good[g].len()));
                }
            }
            let w = ROUTES[r.below(ROUTES.len())];
            let (got, _) = into(&bad, w, &mut room, &mut spare);
            assert_eq!(got, crate::decode_parallel(&bad, 3), "case {i} {w:?}");
            errors += got.is_err() as usize;
            if i % 3 == 0 {
                let (got, _) = into(&good[g], w, &mut room, &mut spare);
                assert!(
                    got.unwrap() == want[g],
                    "case {i} {w:?}: after a damaged input"
                );
            }
        }
        assert!(errors > count / 2);
    }
    #[test]
    fn damaged_inputs_match_decode_parallel() {
        damaged::<Other>(400, 21);
        damaged::<Plain>(150, 22);
    }

    /// A room that notes the longest it was asked to be
    #[derive(Default)]
    struct Noted<R: Room>(R, usize);
    impl<R: Room> Room for Noted<R> {
        fn bytes(&mut self) -> &mut [u8] {
            self.0.bytes()
        }
        fn fit(&mut self, len: usize) -> Option<()> {
            self.1 = self.1.max(len);
            self.0.fit(len)
        }
        fn grow(&mut self, at: usize, want: usize, target: usize) -> Option<()> {
            assert!(target <= 2 * self.0.bytes().len(), "growth is geometric");
            self.1 = self.1.max(want).max(target);
            self.0.grow(at, want, target)
        }
    }

    /// A few hundred bytes that claim hundreds of megabytes after a fault `decode_parallel` meets
    /// first: the room must not grow past the fault, and keeps nothing it grew for an error
    #[test]
    fn a_fault_before_a_bomb_costs_no_memory() {
        let zeros = bz2(&vec![0; 45_000_000], 9);
        let small = bz2(&text(30_000, 11), 1);
        let bombs = zeros.repeat(6);
        let mut crc = small.clone();
        let at = crc.len() - 3; // in the stream's combined CRC, whatever the padding
        crc[at] ^= 0x10;
        let mut level = small.clone();
        level.extend_from_slice(b"BZh0");
        let mut trailing = small.clone();
        trailing.push(0);
        for (name, head) in [("crc", crc), ("level", level), ("trailing", trailing)] {
            let z = [&head[..], &bombs[..]].concat();
            let want = crate::decode_parallel(&z, 3).unwrap_err();
            for w in ROUTES {
                let (mut room, mut spare) = (Noted::<Other>::default(), Spare::default());
                let (got, _) = into(&z, w, &mut room, &mut spare);
                assert_eq!(got.unwrap_err(), want, "{name} {w:?}");
                assert!(
                    room.1 <= 8 << 20,
                    "{name} {w:?}: asked for {} bytes",
                    room.1
                );
            }
        }
        // without a fault: growth in proportion
        for w in ROUTES {
            let (mut room, mut spare) = (Noted::<Other>::default(), Spare::default());
            let (got, t) = into(&bombs, w, &mut room, &mut spare);
            assert!(got.unwrap().len() == 270_000_000 && t.grows > 0, "{w:?}");
            assert!(room.1 <= 2 * 270_000_000, "{w:?}: asked for {}", room.1);
        }
        // good streams first: the room grows as `decode_parallel`'s output does, then goes back
        let mut late = [&small[..], &bombs[..]].concat();
        late.push(0);
        let mut out = OutputBuffer::new();
        for before in [false, true] {
            if before {
                decode_parallel_into(&small, 4, &mut out).unwrap();
            }
            let held = out.room.held();
            assert_eq!(
                decode_parallel_into(&late, 4, &mut out).unwrap_err(),
                crate::decode_parallel(&late, 4).unwrap_err()
            );
            assert!(out.room.held() <= held);
        }
        // an error in a room that did not grow keeps it
        decode_parallel_into(&bombs, 4, &mut out).unwrap();
        let held = out.room.held();
        decode_parallel_into(&late[..small.len() - 1], 4, &mut out).unwrap_err();
        assert_eq!(out.room.held(), held);
    }

    /// The scratch is kept, and `release` and a refusal drop it
    #[test]
    fn the_scratch_is_kept_until_release() {
        let z = bz2(&text(700_000, 5), 1);
        let mut out = OutputBuffer::new();
        let decode = |out: &mut OutputBuffer, z: &[u8]| {
            decode_into_room(z, 3, Some(3), &mut out.room, &mut out.spare, &mut out.trace)
                .map(|_| out.trace.warm)
        };
        assert_eq!(decode(&mut out, &z), Ok(0));
        assert_eq!(decode(&mut out, &z), Ok(3));
        out.release();
        assert_eq!(decode(&mut out, &z), Ok(0));
        assert!(decode(&mut out, &z[..z.len() / 2]).is_err());
        assert_eq!(
            decode(&mut out, &z),
            Ok(0),
            "a refused attempt's is dropped"
        );
        // refused before it takes the scratch: production still has the room
        assert!(decode(&mut out, b"BZh9").is_err());
        assert_eq!(decode(&mut out, &z), Ok(0));
    }

    /// Drop and `release` unmap: 64 leaked rooms would be 64 GiB of address space
    #[cfg(target_os = "linux")]
    #[test]
    fn memory_goes_back() {
        fn mapped() -> usize {
            // (in kB, whatever the page size)
            let s = std::fs::read_to_string("/proc/self/status").unwrap();
            let v = s.lines().find_map(|l| l.strip_prefix("VmSize:")).unwrap();
            v.trim().trim_end_matches(" kB").parse::<usize>().unwrap() * 1024
        }
        const GIB: usize = 1 << 30;
        let before = mapped();
        let mut out = OutputBuffer::new();
        for i in 0..64 {
            let mut m = Other::default();
            m.fit(GIB / 2).unwrap();
            m.grow(0, GIB, GIB).unwrap();
            m.bytes()[GIB - 1] = 1;
            drop(m);
            out.room.fit(GIB).unwrap();
            out.room.bytes()[i] = 1;
            out.release();
        }
        let more = mapped().saturating_sub(before);
        assert!(more < 16 * GIB, "{more} bytes still mapped");
    }

    #[test]
    fn the_public_call() {
        let files = files();
        for scratch in [true, false] {
            let mut out = OutputBuffer::keeping(scratch);
            for lap in 0..3 {
                for z in &files {
                    for threads in [1, 4, 16] {
                        let want = crate::decode_parallel(z, threads).unwrap();
                        assert!(decode_parallel_into(z, threads, &mut out).unwrap() == want);
                    }
                }
                let bad = &files[0][..files[0].len() / 2];
                assert_eq!(
                    decode_parallel_into(bad, 4, &mut out).unwrap_err(),
                    crate::decode_parallel(bad, 4).unwrap_err()
                );
                assert_eq!(
                    decode_parallel_into(&[], 4, &mut out).unwrap_err(),
                    crate::decode_parallel(&[], 4).unwrap_err()
                );
                if lap == 1 {
                    out.release();
                    assert!(out.room.bytes().is_empty());
                    out.release();
                }
            }
        }
    }
}

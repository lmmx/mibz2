//! The windows' front against the shipped one: at the borders of its arrays, on blocks of anything,
//! and as the decoder asks it.
use super::*;
use crate::block::SymBuf;
use crate::closed_pages::{closed, counted, Rnd};
use crate::made_blocks::compact;

/// The kernels, where this front is taken
fn on() -> Option<Kernels> {
    let k = Kernels::detect();
    crate::runs::front_fast(k).then_some(k)
}

/// A block in the making: its symbols, and where symbol 256 is
#[derive(Default, Clone)]
struct Made {
    v: Vec<u8>,
    w: Vec<u32>,
}

impl Made {
    fn literal(&mut self, rank: usize) {
        if rank == 255 {
            self.w.push(self.v.len() as u32);
        }
        self.v.push((rank + 1).min(255) as u8);
    }
    fn digits(&mut self, g: &mut Rnd, k: usize) {
        (0..k).for_each(|_| self.v.push(g.below(2) as u8));
    }
    fn rows(&self) -> usize {
        let (mut n, mut k) = (0, 0u32);
        for &s in &self.v {
            if s < 2 {
                n += (1 + usize::from(s)) << k.min(40);
                k += 1;
            } else {
                n += 1;
                k = 0;
            }
        }
        n
    }
}

/// A list of all bytes in any order
fn list(g: &mut Rnd) -> [u8; 256] {
    let mut s: [u8; 256] = std::array::from_fn(|x| x as u8);
    for i in 0..255 {
        s.swap(i, i + g.below(256 - i));
    }
    s
}

/// A rank where the kernel's arithmetic turns
fn edge(g: &mut Rnd, bytes: usize) -> usize {
    let l = bytes - 1;
    let e = [
        1, 2, 31, 32, 33, 62, 63, 64, 65, 127, 128, 129, 190, 191, 192, 193, l,
    ];
    let e = match g.below(20) {
        0 => l.max(2) - 1,
        1..=3 => l.saturating_sub(62 + g.below(4)),
        _ => g.one_of(&e),
    };
    e.clamp(1, l)
}

#[derive(Default, Debug)]
struct Seen {
    same: usize,
    refused: usize,
    /// of those, the ones that this front has seen to be too long
    known: usize,
    left: usize,
}

struct Test {
    k: Kernels,
    shipped: Runs,
    seen: Seen,
}

impl Test {
    fn new(k: Kernels) -> Test {
        Test {
            k,
            shipped: Runs::default(),
            seen: Seen::default(),
        }
    }

    /// Both fronts on one block, the kernel with its symbols, their places of symbol 256, the
    /// records and the `State` each right before a closed page. `sound`: it has to take the block.
    fn go(
        &mut self,
        m: &Made,
        seq: &[u8; 256],
        eob: u16,
        max_len: usize,
        sound: bool,
        what: &dyn Fn() -> String,
    ) {
        let b = CompactSymbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: *seq,
            syms: SymBuf::default(),
            eob,
            max_len,
        };
        let want = crate::runs::front_compact_with_syms(&b, &m.v, &m.w, &mut self.shipped, self.k);
        let (got, r) = closed(|| {
            let (syms, pos256) = (m.v.as_slice().to_vec(), m.w.as_slice().to_vec());
            // (what a list of long runs has before it is written is anything)
            let mut room = Vec::with_capacity(size_of::<State>());
            room.resize(size_of::<State>(), 0xa5);
            room.clear();
            let mut r = Runs::default();
            let s = Block {
                syms: &syms,
                pos256: &pos256,
                seq,
                max_len,
            };
            let la = places(eob);
            // SAFETY: as in `front`: the CPU has every feature (`on`), and the `State` is new
            let got = unsafe {
                let (none, st) = state_behind(&mut room).unwrap();
                assert!(none.is_empty());
                if la <= 192 {
                    block::<false>(&s, la, st, &mut r)
                } else {
                    block::<true>(&s, la, st, &mut r)
                }
            };
            (got, r)
        });
        match (&want, got) {
            (Ok(n), Ok(k)) => {
                assert_eq!(*n, k, "{}: the length", what());
                assert!(self.shipped.runs == r.runs, "{}: the records", what());
                assert!(self.shipped.counts == r.counts, "{}: the counts", what());
                self.seen.same += 1;
            }
            (Err(e), Ok(_)) => panic!("{}: taken, and the shipped front says {e:?}", what()),
            (Ok(_), Err(left)) => {
                assert!(!sound, "{}: a sound block was left", what());
                // (every block that a reader of the bits has read: each symbol 256 a 255)
                let read = m.w.windows(2).all(|x| x[0] < x[1])
                    && m.w.iter().all(|&i| m.v.get(i as usize) == Some(&255));
                assert!(!read || left == Undecided, "{}: not too long", what());
                self.seen.left += 1;
            }
            (Err(_), Err(left)) => {
                self.seen.refused += 1;
                self.seen.known += usize::from(left == TooLong);
            }
        }
    }

    /// `go` with the bound far off, at the block's rows and one below them
    fn bounds(&mut self, m: &Made, seq: &[u8; 256], bytes: usize, what: &dyn Fn() -> String) {
        let n = m.rows();
        for max in [LONGEST, n, n - 1] {
            let sound = max >= n && max <= LONGEST;
            let what = || format!("{}, {bytes} bytes, {n} rows, bound {max}", what());
            self.go(m, seq, bytes as u16 + 1, max, sound, &what);
        }
    }
}

/// A run of 0 to 23 symbols from every place about a chunk's end, and ends of every kind after it
#[test]
fn runs_from_every_place_about_a_chunks_end() {
    let Some(k) = on() else { return };
    let (mut t, mut g) = (Test::new(k), Rnd(0x1234_5678_9abc_def1));
    let ends = [
        0, 1, 2, 63, 64, 71, 72, 73, 94, 95, 96, 97, 98, 126, 127, 128, 129, 159, 160, 161, 2047,
        2048, 2049,
    ];
    for start in CHUNK - 26..CHUNK + 3 {
        for digits in 0..=23 {
            for kind in 0..3 {
                for after in [g.one_of(&ends), g.one_of(&ends)] {
                    let bytes = g.one_of(&[2, 16, 17, 190, 192, 193, 208, 256]);
                    let (seq, mut m) = (list(&mut g), Made::default());
                    (0..start).for_each(|_| m.literal(edge(&mut g, bytes)));
                    match kind {
                        2 => m.digits(&mut g, digits),
                        d => m.v.resize(start + digits, d),
                    }
                    (0..after).for_each(|_| m.literal(edge(&mut g, bytes)));
                    let what = || format!("start {start}, {digits} of kind {kind}, {after} after");
                    if digits <= 21 {
                        t.bounds(&m, &seq, bytes, &what);
                    } else {
                        t.go(&m, &seq, bytes as u16 + 1, LONGEST, false, &what);
                    }
                }
            }
        }
    }
    assert!(
        t.seen.same > 5_000 && t.seen.refused > 2_500,
        "{:?}",
        t.seen
    );
}

/// Numbers of literals about the ends of windows and batches, and runs over 127 rows on whole
/// windows and at their ends
#[test]
fn literals_about_the_ends_of_windows_and_batches() {
    let Some(k) = on() else { return };
    let (mut t, mut g) = (Test::new(k), Rnd(0xfeed_5678_9abc_def1));
    let about = [
        64, 128, 1792, 1856, 1920, 1984, 2048, 2112, 4096, 6144, 14336, 16384,
    ];
    let counts = [1, 2, 18433]
        .into_iter()
        .chain(about.into_iter().flat_map(|x| [x - 1, x, x + 1]));
    for lits in counts {
        for how in 0..12 {
            for bytes in [
                g.one_of(&[2, 3, 65, 129, 161, 192]),
                g.one_of(&[193, 209, 255, 256]),
            ] {
                let (seq, mut m) = (list(&mut g), Made::default());
                if g.below(3) == 0 {
                    let k = g.below(9);
                    m.digits(&mut g, k);
                }
                // (one rank throughout moves the list as often as can be; where the two classes meet,
                // each on either side)
                let one = match how {
                    1 => 1 + g.below(bytes - 1),
                    _ => (61 + g.below(4)).min(bytes - 1),
                };
                for i in 0..lits {
                    m.literal(match how % 4 {
                        0 => edge(&mut g, bytes),
                        1 => one,
                        2 => 1 + g.below(bytes - 1),
                        _ => 1 + g.below(2).min(bytes - 2),
                    });
                    let long = match how / 2 {
                        0 => i % 2048 < 64,
                        1 => i % 64 == 63 || i % 64 == 0,
                        2 => i % 2048 == 2047 || i % 2048 == 0 || i + 1 == lits,
                        3 => (1728..1920).contains(&(i % 2048)),
                        4 => i / 64 == (lits - 1) / 64,
                        _ => g.below(20) == 0,
                    };
                    let k = if long {
                        6 + g.below(3)
                    } else {
                        g.one_of(&[0, 0, 1, 2, 5])
                    };
                    m.digits(&mut g, k);
                }
                if m.rows() <= LONGEST {
                    t.bounds(&m, &seq, bytes, &|| format!("{lits} literals, how {how}"));
                }
            }
        }
    }
    assert!(t.seen.same > 1_000 && t.seen.refused > 500, "{:?}", t.seen);
}

/// A long run on every literal up to the bound: the most records that there can be
#[test]
fn as_many_records_as_there_can_be() {
    let Some(k) = on() else { return };
    let (mut t, mut g) = (Test::new(k), Rnd(0xabcd_5678_9abc_def1));
    for case in 0..120 {
        let bytes = [2, 40, 192, 193, 256][case % 5];
        let (seq, mut m) = (list(&mut g), Made::default());
        let k = g.one_of(&[7, 7, 8, 12, 21]);
        let cap = [900_000, 100_000, LONGEST]
            [usize::from(case % 3 != 0) * (1 + usize::from(case % 60 == 1))];
        let open = g.below(22);
        m.digits(&mut g, open);
        let mut n = m.rows();
        if n > cap {
            m.v.clear();
            n = 0;
        }
        loop {
            let mut run = Made::default();
            if case % 2 == 0 {
                run.v = vec![0; k];
            } else {
                run.digits(&mut g, k);
            }
            if n + run.rows() + 1 > cap {
                break;
            }
            n += run.rows() + 1;
            m.literal(edge(&mut g, bytes));
            m.v.extend(run.v);
        }
        while n < cap && g.below(5000) != 0 {
            m.literal(1 + g.below(bytes - 1));
            n += 1;
        }
        let what = || format!("case {case}: runs of {k}");
        t.bounds(&m, &seq, bytes, &what);
        t.go(&m, &seq, bytes as u16 + 1, cap, true, &what);
    }
    assert!(t.seen.same > 300 && t.seen.refused > 100, "{:?}", t.seen);
}

/// A sound block that begins with a run of nearly all the rows that it may have, and is long enough
/// behind it for this front: that run's rows are counted for its byte beside the literals'
#[test]
fn a_first_run_of_nearly_the_whole_block() {
    let Some(k) = on() else { return };
    let (mut t, mut g) = (Test::new(k), Rnd(0x7531_5678_9abc_def1));
    for bytes in [40, 192, 193, 256] {
        for run in [524_287, 524_288, 524_289, 850_000, 866_000] {
            let (seq, mut m) = (list(&mut g), Made::default());
            let mut left = run;
            while left > 0 {
                m.v.push(u8::from(left & 1 == 0));
                left = (left - 1) / 2;
            }
            assert_eq!(m.rows(), run);
            for _ in 0..30_000 {
                m.literal(edge(&mut g, bytes));
                if g.below(16) == 0 {
                    m.v.push(g.below(2) as u8);
                }
            }
            let what = || format!("{run} rows first, {bytes} bytes");
            t.go(&m, &seq, bytes as u16 + 1, 900_000, true, &what);
        }
    }
    assert_eq!(t.seen.same, 20);
}

/// Long runs whose rows are far over the block's bound: the records are held to it before they are
/// written, by the first run, by the runs after it, and by both together
#[test]
fn runs_far_over_the_bound() {
    let Some(k) = on() else { return };
    let (mut t, mut g) = (Test::new(k), Rnd(0x1357_5678_9abc_def1));
    for cap in [100_000, 900_000] {
        for how in 0..4 {
            for lits in [1, 70, 2100, 5000] {
                let (seq, mut m) = (list(&mut g), Made::default());
                let digits = if cap == 100_000 { 15 } else { 18 };
                match how {
                    0 => m.v.extend([1; 21]),
                    1 | 3 => (),
                    _ => m.v.extend(vec![1; digits]),
                }
                for i in 0..lits {
                    m.literal(1 + i % 9);
                    if how == 1 {
                        m.v.extend([1; 21]);
                    }
                }
                if how == 3 {
                    m.v.extend([0; 32]);
                }
                if how == 2 {
                    m.v.extend(vec![1; digits]);
                }
                let what = || format!("bound {cap}, how {how}, {lits} literals");
                t.go(&m, &seq, 41, cap, false, &what);
            }
        }
    }
    // (and each is seen to be too long by this front alone)
    assert!(t.seen.refused == 32 && t.seen.known == 32, "{:?}", t.seen);
}

/// Symbol 256 at every place of 32 and about the ends of chunks, runs after it, plain 255s beside
/// it; and its places in another order, or one of them where no 255 is
#[test]
fn symbol_256_at_every_place() {
    let Some(k) = on() else { return };
    let (mut t, mut g) = (Test::new(k), Rnd(0x5678_5678_9abc_def1));
    for at in (0..70).chain(1950..2060).chain(4090..4100) {
        for digits in [0, 1, 5, 6, 7, 21, 22, g.below(23)] {
            let tail = g.one_of(&[0, 1, 40, 97, 2200]);
            let (seq, mut m) = (list(&mut g), Made::default());
            (0..at).for_each(|_| m.literal(g.one_of(&[254, 254, 1, 255, 63])));
            m.literal(255);
            m.digits(&mut g, digits);
            (0..tail).for_each(|_| m.literal(g.one_of(&[254, 255, 255, 200, 64])));
            let what = || format!("symbol 256 at {at}, a run of {digits}, {tail} after");
            t.go(&m, &seq, 257, LONGEST, digits <= 21, &what);
            // (no reader leaves such lists: whatever is made of them, no answer may differ)
            if m.w.len() > 1 {
                let mut other = m.clone();
                let i = g.below(m.w.len() - 1);
                other.w.swap(i, i + 1);
                t.go(&other, &seq, 257, LONGEST, false, &what);
                other.w = m.w.clone();
                other.w[i] = g.below(m.v.len() + 40) as u32;
                t.go(&other, &seq, 257, LONGEST, false, &what);
            }
        }
    }
    assert!(t.seen.same > 1_000 && t.seen.refused > 200, "{:?}", t.seen);
}

/// Any bytes, places, lists, alphabet sizes and bounds: nothing is read or written past its array,
/// and what is taken is right
#[test]
fn anything_at_all() {
    let Some(k) = on() else { return };
    let (mut t, mut g) = (Test::new(k), Rnd(0x9999_5678_9abc_def1));
    for case in 0..12_000 {
        let seq: [u8; 256] = std::array::from_fn(|_| g.below(256) as u8);
        let n = match case % 6 {
            0 => g.below(300),
            1 => CHUNK - 3 + g.below(6),
            2 => CHUNK + OVER - 3 + g.below(6),
            3 => 2 * CHUNK + g.below(200),
            4 => g.below(9000),
            _ => 8 * CHUNK + g.below(3),
        };
        // (5: one symbol throughout, most often past a small alphabet)
        let (mode, one) = (g.below(6), g.below(256) as u8);
        let v: Vec<u8> = (0..n)
            .map(|_| match mode {
                0 => g.below(256) as u8,
                1 => 255,
                2 => 2 + g.below(254) as u8,
                3 => g.one_of(&[254, 255, 2, 65, 64, 66]),
                5 if g.below(400) != 0 => one,
                _ if g.below(3) == 0 => g.below(2) as u8,
                _ => g.below(256) as u8,
            })
            .collect();
        let places = g.below(20);
        let mut w: Vec<u32> = (0..places).map(|_| g.below(n + 5) as u32).collect();
        if g.below(2) == 0 {
            w.sort_unstable();
            w.dedup();
        }
        if g.below(2) == 0 {
            w = (0..n as u32).filter(|&i| v[i as usize] == 255).collect();
        }
        let eob = if g.below(2) == 0 {
            g.below(400)
        } else {
            g.below(140)
        } as u16;
        let less = 1 + g.below(20_000);
        let max = g.one_of(&[less, 900_000, 0, LONGEST]);
        let what = || format!("case {case}: mode {mode}, {n} symbols, end {eob}, bound {max}");
        t.go(&Made { v, w }, &seq, eob, max, false, &what);
    }
    assert!(t.seen.same > 500 && t.seen.refused > 1_000, "{:?}", t.seen);
}

/// Runs as text has them, `bytes` values
fn text_runs(g: &mut Rnd, bytes: usize, rows: u32) -> Vec<(u8, u32)> {
    let (mut v, mut n) = (Vec::new(), 0);
    while n < rows {
        let mut c = g.below(bytes) as u8;
        if v.last().is_some_and(|x: &(u8, u32)| x.0 == c) {
            c = if usize::from(c) + 1 < bytes { c + 1 } else { 0 };
        }
        let w = if g.below(60) == 0 {
            1 + g.below(300)
        } else {
            1 + g.below(3)
        } as u32;
        v.push((c, w.min(rows - n)));
        n += w;
    }
    v
}

fn same(a: &Runs, b: &Runs) -> bool {
    (&a.runs, a.counts, a.per, a.trusted, a.len, a.injective)
        == (&b.runs, b.counts, b.per, b.trusted, b.len, b.injective)
}

/// `front` on blocks of `LEAST` symbols and one less, in buffers with room for a `State` and with
/// one byte less than that: it takes the ones that it should; what it leaves is the shipped
/// front's; it writes to one `State` behind the symbols and nowhere else; and it asks for nothing
/// but room for the records
#[test]
fn front_takes_what_it_should_and_works_behind_the_symbols() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x7777_5678_9abc_def1);
    let size = size_of::<State>();
    let (mut r, mut shipped) = (Runs::default(), Runs::default());
    for (case, less) in [0, 1].into_iter().cycle().take(24).enumerate() {
        let bytes = [2, 90, 192, 193, 255, 256][case / 2 % 6];
        let mut b = compact(&text_runs(&mut g, bytes, 200_000), 0, 900_000);
        if case % 8 > 5 {
            // (an alphabet that has a byte twice: no file has it, and `injective` says so)
            b.seq_to_unseq[1] = b.seq_to_unseq[0];
        }
        // (a literal last, so that what is left is a block)
        let m = LEAST - less + if case < 12 { 0 } else { less + g.below(5_000) };
        while b.syms.bytes[m - 1] < 2 {
            b.syms.bytes[m - 1] = 2;
        }
        b.syms.bytes.truncate(m);
        b.syms
            .pos256
            .retain(|&i| (i as usize) < m && b.syms.bytes[i as usize] == 255);
        let want = crate::runs::front_compact_with_syms(
            &b,
            &b.syms.bytes,
            &b.syms.pos256,
            &mut shipped,
            k,
        );
        let n = want.unwrap();
        for room in [m + size + 4095, m + size - 1, m + size + 40_000, m] {
            // a buffer with a known byte wherever there are no symbols
            let mut buf = vec![0xa5u8; room];
            buf[..m].copy_from_slice(&b.syms.bytes);
            buf.truncate(m);
            let mut c = CompactSymbols {
                syms: SymBuf {
                    bytes: buf,
                    pos256: b.syms.pos256.clone(),
                },
                ..compact(&[(1, 1)], 0, 900_000)
            };
            (c.eob, c.seq_to_unseq) = (b.eob, b.seq_to_unseq);
            // the last word may be another block's
            (r.trusted, r.len) = (true, n);
            let asked = m + 900_000 / 127 + 2 + 160;
            let more = 2 * asked.saturating_sub(r.runs.capacity()) as isize;
            let (got, held, peak) = counted(|| front(&mut c, &mut r, k).ok());
            let what = format!("case {case}: {m} symbols, room for {room}");
            let fits = room >= m + size + 4095;
            assert_eq!(got, (m >= LEAST && fits).then_some(n), "{what}");
            if got.is_some() {
                assert!(same(&r, &shipped), "{what}");
                assert_eq!((held, peak), (more, more), "{what}");
            } else {
                assert!(!r.trusted && r.len == 0 && r.runs.is_empty(), "{what}");
                assert_eq!((held, peak), (0, 0), "{what}");
            }
            assert!(c.syms.bytes == b.syms.bytes, "{what}: the symbols");
            // SAFETY: all of the buffer was written above
            unsafe { c.syms.bytes.set_len(room) };
            let (first, last) = (
                c.syms.bytes[m..].iter().position(|&x| x != 0xa5),
                c.syms.bytes[m..].iter().rposition(|&x| x != 0xa5),
            );
            if got.is_some() {
                let (first, last) = (m + first.unwrap(), m + last.unwrap());
                assert!(last - first < size, "{what}");
                assert!(last < room, "{what}");
                // (what it has not touched of its pages, the process need not hold)
                let at = c.syms.bytes.as_ptr() as usize;
                let touched = (first..=last)
                    .filter(|&i| c.syms.bytes[i] != 0xa5)
                    .map(|i| (at + i) / 4096);
                let pages: std::collections::BTreeSet<_> = touched.collect();
                assert!(pages.len() <= 12, "{what}: {} pages", pages.len());
            } else {
                assert_eq!((first, last), (None, None), "{what}");
            }
            // and all of it: the shipped front takes over what this one leaves
            c.syms.bytes.truncate(m);
            assert_eq!(
                crate::runs::front_compact(&mut c, &mut r, k),
                Ok(n),
                "{what}"
            );
            assert!(same(&r, &shipped), "{what}");
        }
        // and no block whose bound the list's entries could not count to
        for (max_len, takes) in [(LONGEST, m >= LEAST), (LONGEST + 1, false)] {
            b.max_len = max_len;
            let want = takes.then_some(n).ok_or(Undecided);
            assert_eq!(front(&mut b, &mut r, k), want, "case {case}");
        }
    }
}

/// Blocks that are refused, most of them at their very end: `front_compact` says what the shipped
/// front says and leaves what that leaves, the worker holds no more than before, and the next block
/// is right
#[test]
fn a_block_refused_late_leaves_nothing_behind() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x3333_5678_9abc_def1);
    let (mut r, mut shipped) = (Runs::default(), Runs::default());
    let mut refused = 0;
    for case in 0..60 {
        let bytes = g.one_of(&[3, 90, 192, 193, 250, 256]);
        let rows = 110_000 + g.below(60_000) as u32;
        let mut b = compact(&text_runs(&mut g, bytes, rows), 0, 900_000);
        let m = b.syms.bytes.len();
        assert!(m >= LEAST);
        let sound = case % 5 == 0;
        match case % 5 {
            0 => b.max_len = rows as usize,
            1 => b.max_len = rows as usize - 1,
            // a run of 22 symbols at the end
            2 => b.syms.bytes.extend([0; 22]),
            // a symbol past the alphabet
            3 if bytes < 250 => {
                let at = m - 1 - g.below(100);
                b.syms.bytes[at] = 1 + bytes as u8 + g.below(4) as u8;
            }
            _ => b.max_len = g.below(rows as usize),
        }
        let want = crate::runs::front_compact_with_syms(
            &b,
            &b.syms.bytes,
            &b.syms.pos256,
            &mut shipped,
            k,
        );
        assert!(!sound || want == Ok(rows as usize));
        refused += usize::from(want.is_err());
        let had = b.syms.bytes.clone();
        // (its buffers are made: what more it holds after this block it has made for this block)
        r.runs.reserve_exact(1_000_000);
        r.lit.reserve_exact(20_000);
        r.one.reserve_exact(20_000);
        let (got, held, peak) = counted(|| crate::runs::front_compact(&mut b, &mut r, k));
        assert_eq!(got, want, "case {case}");
        assert_eq!((held, peak), (0, 0), "case {case}");
        assert!(b.syms.bytes == had, "case {case}: the symbols");
        // (a block too long is read once, whether the worker asks for the error or for no more than
        // whether it is sound: no bitmaps are made for it, which the shipped front begins with)
        for which in [false, true] {
            let mut once = Runs::default();
            if which {
                let got = crate::runs::front_compact(&mut b, &mut once, k);
                assert_eq!(got, want, "case {case}");
            } else {
                let got = crate::runs::front_compact_or_none(&mut b, &mut once, k);
                assert_eq!(got, want.as_ref().ok().copied(), "case {case}");
            }
            if case % 5 != 3 || bytes >= 250 {
                assert_eq!(once.lit.capacity(), 0, "case {case}");
            }
        }
        if want.is_ok() {
            assert!(same(&r, &shipped), "case {case}");
        } else {
            assert!(!r.trusted && !r.injective, "case {case}");
        }
    }
    assert!(refused > 30, "{refused}");
}

/// Which error a block too long has, from its symbols alone: as the scalar front says, at bounds
/// about the block's rows and about those before a run of 20 to 23 symbols
#[test]
fn a_block_too_long_has_the_scalar_fronts_error() {
    let mut g = Rnd(0x4444_5678_9abc_def1);
    let mut r = Runs::default();
    let mut seen = [0; 3];
    for case in 0..3_000 {
        let mut m = Made::default();
        let mut bounds = vec![900_000, 5_000_000];
        for _ in 0..1 + g.below(4) {
            for _ in 0..g.below(40) {
                m.literal(1 + g.below(39));
                let digits = [0, 0, 1, g.below(9)][g.below(4)];
                m.digits(&mut g, digits);
            }
            m.literal(1);
            bounds.push(m.rows());
            if g.below(2) == 0 {
                let digits = 19 + g.below(5);
                m.digits(&mut g, digits);
                bounds.push(m.rows());
            }
        }
        if g.below(2) == 0 {
            m.literal(1);
        }
        bounds.push(m.rows());
        for bound in bounds {
            for max_len in [bound - 1, bound, bound + 1] {
                let b = CompactSymbols {
                    syms: SymBuf::default(),
                    ..compact(&[(1, 1), (2, 1)], 0, max_len)
                };
                let want = crate::runs::front_scalar_compact_with_syms(&b, &m.v, &[], &mut r);
                let got = crate::runs::too_long(&m.v, max_len);
                assert_eq!(got, want.err(), "case {case}, bound {max_len}");
                seen[match got {
                    None => 0,
                    Some(crate::ErrorKind::BlockTooLong) => 1,
                    _ => 2,
                }] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 1_000), "{seen:?}");
}

/// The `State` is nobody's to give back: a panic while a block has one takes nothing with it
#[test]
fn a_panic_leaves_the_buffer_as_it_was() {
    let mut g = Rnd(5);
    let b = compact(&text_runs(&mut g, 90, 90_000), 0, 900_000);
    let had = b.syms.bytes.clone();
    let mut bytes = b.syms.bytes;
    let ((), held, _) = counted(|| {
        let hit = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (syms, st) = state_behind(&mut bytes).unwrap();
            // SAFETY: it is a `State`, and nobody else's
            unsafe { (*st).x[0] = u32::from(syms[0]) };
            std::panic::resume_unwind(Box::new(0));
        }));
        drop(hit.unwrap_err());
    });
    assert_eq!(held, 0);
    assert!(bytes == had);
}

/// The shipped front, for the blocks that are left to it: its buffers are as large as the largest
/// block so far wanted them, and no larger. (With twice the room where there was too little, they
/// would go on from this front's requests, which are not those that they were doubled from before.)
#[test]
fn the_shipped_front_asks_for_what_it_needs() {
    let Some(k) = on() else { return };
    let (mut g, mut r) = (Rnd(0x3333_5678_9abc_def1), Runs::default());
    let mut most = (0, 0);
    for m in [2_000, LEAST - 6_000, 9_000, LEAST - 1] {
        let mut b = compact(&text_runs(&mut g, 90, 100_000), 0, 900_000);
        b.syms.bytes.truncate(m);
        b.syms.bytes[m - 1] = 2;
        assert!(crate::runs::front_compact(&mut b, &mut r, k).is_ok());
        let slack = 900_000 / CAP as usize + 1;
        most = (most.0.max(m + slack + 2), most.1.max(m / 64 + 3));
        let now = (r.runs.capacity(), r.lit.capacity(), r.one.capacity());
        assert_eq!(now, (most.0, most.1, most.1), "{m} symbols");
    }
}

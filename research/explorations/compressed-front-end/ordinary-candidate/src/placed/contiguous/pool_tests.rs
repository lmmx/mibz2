//! What the pool's workers hold together, whatever blocks fall to which of them, and what they make
//! once a block has been refused.
use super::worker_tests::{made, on, Made};
use super::*;
use crate::closed_pages::{counted, Rnd};
use crate::made_blocks;

/// A block of text's kind, or a binary's: about a record for three rows, and refused if it has more
/// rows than its level allows
fn textlike(g: &mut Rnd, level: u32, rows: usize) -> Made {
    let (mut runs, mut n, mut last) = (Vec::new(), 0, 0);
    while n < rows {
        last = (last + 1 + g.below(89)) % 90;
        let w = g.one_of(&[1, 1, 2, 3, 3, 6]).min(rows - n);
        runs.push((last as u8, w as u32));
        n += w;
    }
    let (file, raw) = made_blocks::file(level, &runs, g.below(rows) as u32);
    let refused = rows > level as usize * 100_000;
    Made {
        file,
        raw,
        level,
        refused,
    }
}

/// A level 1 block of long runs, which leaves a program
const RUNS: &[u8] = include_bytes!("../../open/out_tail_tour/program/fixtures/runs-185k.bz2");

/// The block's symbols
fn read(b: &Made) -> crate::block::CompactSymbols {
    let mut br = Bits::at(&b.file, 32);
    let (syms, mut scan) = (SymBuf::default(), Default::default());
    let read = crate::block::read_item_compact_with_scratch(&mut br, b.level, syms, &mut scan);
    match read.unwrap().0 {
        CompactItem::Block(b) => b,
        _ => panic!("it begins with a block"),
    }
}

/// `plan` by worker `me` of `pool`, its bytes checked
fn planned(pool: &Pool, me: usize, d: &mut Decoder, buf: &mut Buffer, b: &Made, k: Kernels) {
    let plan = d.plan(pool, me, &b.file, 32, b.level, buf, k);
    assert_eq!(plan.is_none(), b.refused);
    if let Some(plan) = plan {
        let mut out = vec![0; plan.len];
        assert_eq!(buf.finish(&mut out, k), Some(plan.crc));
        assert!(out == b.raw);
    }
}

/// Two workers that take turns have one table and one set of records between them; and a worker
/// that meets the larger blocks after the other did has what that one made
#[test]
fn workers_in_turn_make_one_table() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x1357_79b9_7f4a_7c15);
    let blocks: Vec<Made> = [500_000, 900_000, 880_000]
        .map(|rows| textlike(&mut g, 9, rows))
        .into();
    let pool = Pool::new(State::fresh(0), 2);
    let mut workers = [(); 2].map(|()| (Decoder::default(), Buffer::default()));
    let mut held = 0;
    for (me, block) in [(0, 0), (1, 1), (0, 1), (1, 2), (0, 2)] {
        let (d, buf) = &mut workers[me];
        held += counted(|| planned(&pool, me, d, buf, &blocks[block], k)).1;
        // the symbols and the scan's tables, the bytes and the list of runs: each has its own
        let own = 1_050_000 + 900_016 + 400_000;
        // the table, its walk's buffers, the records
        let shared = 4 * 900_008 + 2_300_000 + 2 * (900_100 + 900_000 / 127 + 162);
        assert!(
            held <= 2 * own + shared,
            "worker {me}, block {block}: {held}"
        );
    }
    let mut st = pool.state.lock().unwrap();
    let sizes = st.kept.iter_mut().flatten().map(|o| {
        let table = o.scratch.inverse.table().rows();
        (table, o.scratch.runs.room() > 0)
    });
    let mut sizes: Vec<_> = sizes.collect();
    sizes.sort_unstable();
    // (the first worker's, for 500,000 rows, was given up for one that has room for the second block)
    assert_eq!(sizes, [(0, false), (900_000, true)]);
}

/// The workers of a pool, one of them at a time, and what they hold. Where they do not `share`, each
/// block finds nothing of the others at rest: so the buffers and what lies between blocks stay as the
/// shipped decoder's do, each where it was made.
struct Turns<'b> {
    share: bool,
    pool: Pool<'static>,
    decoders: Vec<Decoder>,
    /// read and not yet written
    open: std::collections::VecDeque<(Buffer, Plan, &'b Made)>,
    held: isize,
    peak: isize,
}

impl<'b> Turns<'b> {
    fn new(workers: usize, share: bool) -> Self {
        Turns {
            share,
            pool: Pool::new(State::fresh(0), workers),
            decoders: (0..workers).map(|_| Decoder::default()).collect(),
            open: Default::default(),
            held: 0,
            peak: 0,
        }
    }

    /// Worker `me` reads a block with the buffer that came to rest last, while those that are `busy`
    /// invert one, so that what they do it with is not at rest
    fn read(&mut self, me: usize, busy: &[bool], b: &'b Made, k: Kernels) {
        let mut st = self.pool.state.lock().unwrap();
        let mut buf = st.free.pop().unwrap_or_default();
        let away: Vec<_> = (0..busy.len())
            .map(|i| st.kept[i].take_if(|_| busy[i] && i != me))
            .collect();
        let hidden = (!self.share).then(|| {
            let mine = st.kept[me].take();
            let none = (0..st.kept.len()).map(|_| None).collect();
            let others = mem::replace(&mut st.kept, none);
            st.kept[me] = mine;
            (mem::take(&mut st.free), others)
        });
        drop(st);
        let (pool, d) = (&self.pool, &mut self.decoders[me]);
        let (plan, more, most) =
            counted(|| d.plan(pool, me, &b.file, 32, b.level, &mut buf, k).unwrap());
        self.peak = self.peak.max(self.held + most);
        self.held += more;
        if let Some((free, mut others)) = hidden {
            let mut st = self.pool.state.lock().unwrap();
            others[me] = st.kept[me].take();
            (st.free, st.kept) = (free, others);
        }
        let mut st = self.pool.state.lock().unwrap();
        for (at, kept) in st.kept.iter_mut().zip(away) {
            *at = at.take().or(kept);
        }
        drop(st);
        self.open.push_back((buf, plan, b));
    }

    /// What all buffers of a kind have room for, in bytes (the programs: how many): those that change
    /// hands, and those that lie beside them
    fn kinds(&self) -> [(&'static str, usize); 7] {
        let st = self.pool.state.lock().unwrap();
        let mut kinds = [
            "ll", "tt", "seg.bufs", "records", "bytes", "lists", "programs",
        ]
        .map(|k| (k, 0));
        for o in st.kept.iter().flatten() {
            let s = &o.scratch;
            for b in s.inverse.buffers() {
                if let Some(kind) = kinds[..3].iter_mut().find(|kind| kind.0 == b.name) {
                    kind.1 += b.cap;
                }
            }
            kinds[0].1 += s.ll.capacity();
            kinds[3].1 += 2 * s.runs.room();
        }
        for buf in st.free.iter().chain(self.open.iter().map(|o| &o.0)) {
            kinds[4].1 += buf.pre.capacity();
            kinds[5].1 += buf.runs.capacity() * mem::size_of::<rle::Run>();
            #[cfg(feature = "out-scratch-flat")]
            {
                kinds[6].1 += usize::from(buf.program.is_some());
            }
        }
        kinds
    }

    /// The first block that was read is written
    fn write(&mut self, k: Kernels) {
        let Some((buf, plan, b)) = self.open.pop_front() else {
            return;
        };
        let mut out = vec![0; plan.len];
        assert_eq!(buf.finish(&mut out, k), Some(plan.crc));
        // (the program's file has more blocks than the first)
        assert!(b.raw.starts_with(&out) && !out.is_empty());
        self.pool.state.lock().unwrap().free.push(buf);
    }
}

/// A block of long runs, with a program
fn program() -> Made {
    Made {
        file: RUNS.into(),
        raw: crate::decode(RUNS).unwrap(),
        level: 1,
        refused: false,
    }
}

/// A block whose list of runs is as long as any of as many rows: a run of four every five rows
fn list(g: &mut Rnd, level: u32, rows: usize) -> Made {
    let (mut raw, mut last) = (Vec::with_capacity(2 * rows), 0);
    for _ in 0..rows / 5 {
        last = (last + 1 + g.below(39)) % 40;
        raw.resize(raw.len() + 4 + g.below(8), 48 + last as u8);
    }
    Made {
        file: crate::placed::tests::bzip2(&raw, &format!("-{level}")),
        raw,
        level,
        refused: false,
    }
}

/// A block whose walk has a segment of more than half of its rows and one of more than a quarter, at
/// places that hang on `turn`
fn walked(rows: usize, turn: usize) -> Made {
    let places = [10 + 7 * turn, 13 + 7 * turn];
    let (runs, p) = made_blocks::long_segments(rows, places, [rows / 100 * 51, rows / 100 * 26]);
    let (file, raw) = made_blocks::file(1, &runs, p);
    Made {
        file,
        raw,
        level: 1,
        refused: false,
    }
}

/// Blocks in any order fall to two to four workers, which read some ahead of the one that is written:
/// what they hold is no more than if each buffer had stayed where it was made, but for the part by
/// which a buffer may be larger than its block. Whatever a buffer has beside it: a list of runs, a
/// program, or segments that a walk made longer
#[test]
fn a_shared_pool_holds_no_more_than_one_for_each() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x2468_79b9_7f4a_7c15);
    let lists = [330_000, 341_000, 353_000, 366_000, 380_000, 395_000];
    let lists = lists.map(|rows| list(&mut g, 4, rows));
    // (each a little longer than the last six, whose long segments were at the same places)
    let walks: Vec<Made> = (0..36)
        .map(|i| walked(92_000 + 1_300 * (i / 6), i % 6))
        .collect();
    let program = program();
    let mut less = 0;
    for order in 0..48 {
        // (of any kind, of growing lists, of growing walks, and of these among others)
        let mut blocks: Vec<Made> = Vec::new();
        while order % 4 != 1 && order % 4 != 2 && blocks.len() < 10 {
            blocks.extend(Some(made(&mut g)).filter(|b| !b.refused));
        }
        let mut blocks: Vec<&Made> = blocks.iter().collect();
        if order % 4 == 1 || order % 8 == 3 {
            for b in &lists {
                blocks.insert(g.below(blocks.len() + 1), &program);
                blocks.push(b);
            }
        }
        if order % 4 == 2 || order % 8 == 7 {
            blocks.extend(&walks);
        }
        let n = 2 + order % 3;
        let (mut one, mut each) = (Turns::new(n, true), Turns::new(n, false));
        for (turn, block) in blocks.into_iter().enumerate() {
            // (as far ahead as the pool's workers read)
            while one.open.len() > g.below(2 * n) {
                one.write(k);
                each.write(k);
            }
            // (of the walks alone one worker reads the first of each six and one the others, which
            // only for the first of those finds the other's table at rest)
            let (me, busy) = if order % 4 == 2 {
                let rest = turn > 1 && turn % 6 == 1;
                (usize::from(turn % 6 == 0), [!rest; 4])
            } else {
                (g.below(n), [(); 4].map(|()| g.below(2) == 0))
            };
            one.read(me, &busy[..n], block, k);
            each.read(me, &busy[..n], block, k);
            let what = format!("order {order}, turn {turn}, {n} workers");
            for (one, each) in [(one.held, each.held), (one.peak, each.peak)] {
                assert!(one <= each + each / 32 + 1_000, "{what}: {one}, and {each}");
            }
            // (and of each kind: what is saved in one does not make up for another)
            for ((kind, one), (_, each)) in one.kinds().into_iter().zip(each.kinds()) {
                assert!(one <= each + each / 32, "{what}, {kind}: {one}, and {each}");
            }
        }
        less += usize::from(one.peak < each.peak - each.peak / 10);
    }
    assert!(less > 5, "{less}");
}

/// A worker's walks, of blocks whose long segments are never at the same places: what it keeps is one
/// table and the room that every segment is given at first, and what a walk needs beside that is its
/// long segments' bytes and a quarter of them
#[test]
fn a_walk_gives_back_what_its_long_segments_took() {
    use crate::bwt::InverseBwt;
    let mut walk = Segmented::default();
    let mut held = 0;
    for (turn, rows) in [
        70_000, 70_000, 70_000, 95_000, 95_000, 95_000, 80_000, 100_000,
    ]
    .into_iter()
    .enumerate()
    {
        // (just longer than a power of two times its first room)
        let long = 128 * (2 * rows / 512 + 64) + 200;
        let places = [100 + 9 * turn, 104 + 9 * turn];
        let (runs, p) = made_blocks::long_segments(rows, places, [long, 1]);
        let mut column = Vec::with_capacity(rows);
        for &(c, n) in &runs {
            column.resize(column.len() + n as usize, c);
        }
        let mut counts = [0; 256];
        column.iter().for_each(|&c| counts[usize::from(c)] += 1);
        let ((), more, most) = counted(|| assert!(walk.invert_in_place(&mut column, &counts, p)));
        let most = held + most;
        held += more;
        let largest = if turn < 3 { 70_000 } else { rows.max(95_000) } as isize;
        // the table; two mean segments and 64 bytes for each; and the lists of the starts, of the
        // buffers and of the segments' order, which may double (some hundred bytes more where two
        // starts fall on one row: the segments are longer then)
        let own = 4 * (largest + 8) + 2 * largest + 512 * (64 + 2 * (4 + 24 + 8)) + 1_000;
        assert!(held <= own, "{rows} rows: {held}, not {own}");
        let most_of_it = own + long as isize / 4 * 5 + 2_000;
        assert!(most <= most_of_it, "{rows} rows: {most}, not {most_of_it}");
    }
}

/// Once a block is refused, a worker makes nothing more for the one that it has: neither when it has
/// read it, nor before its table
#[test]
fn nothing_is_made_for_an_attempt_that_has_ended() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x3690_79b9_7f4a_7c15);
    let pool = Pool::new(State::fresh(0), 2);
    // (nor does a worker make what its buffers lie in: that is there before the threads are)
    let (kept, made, _) = counted(|| pool.kept(0));
    assert!(made == 0);
    pool.give(0, kept.unwrap());
    pool.cancel();
    // a block for the windows' front, and one for the ranks', which would need nothing of the pool's
    for made in [textlike(&mut g, 9, 900_000), pages(12_000, "", "")] {
        let (mut d, mut buf) = (Decoder::default(), Buffer::default());
        let (plan, _, most) =
            counted(|| d.plan(&pool, 0, &made.file, 32, 9, &mut buf, k).is_some());
        assert!(!plan && most < 1_100_000, "{most}");
    }
    let size = Vec::capacity;
    let mut mine: Vec<u8> = Vec::new();
    assert_eq!(
        pool.fit(&mut mine, |o| &mut o.scratch.ll, size, 900_000),
        None
    );
}

/// A block with a row too many is read once: the front that sees it says so, and the one behind it,
/// which begins with two bitmaps of the symbols, is not asked
#[test]
fn a_block_too_long_is_read_once() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x1470_79b9_7f4a_7c15);
    let block = textlike(&mut g, 1, 100_001);
    let held = |failed: bool| {
        let pool = Pool::new(State::fresh(0), 1);
        pool.state.lock().unwrap().failed = failed;
        let (mut d, mut buf) = (Decoder::default(), Buffer::default());
        let (plan, held, _) = counted(|| {
            d.plan(&pool, 0, &block.file, 32, block.level, &mut buf, k)
                .is_some()
        });
        assert!(!plan);
        held as usize
    };
    // (the reader's tables, which are made in both)
    let made = held(false) - held(true);
    let symbols = read(&block).syms.bytes.len();
    assert_eq!(made, 2 * runs::room_for_records(symbols, 100_000));
}

/// The best of the buffers at rest: the largest that is not much larger than the block; none that is
/// larger than that, and none for a block that has room
#[test]
fn a_buffer_is_changed_for_the_one_that_fits() {
    let of = |rest: &[usize], have: usize, need: usize| {
        let mut rest: Vec<usize> = rest.into();
        let mut mine = have;
        change(&mut mine, rest.iter_mut(), |&x| x, need);
        rest.push(mine);
        (mine, rest)
    };
    assert_eq!(
        of(&[320, 640, 330, 331], 0, 320),
        (330, vec![320, 640, 0, 331, 330])
    );
    assert_eq!(
        of(&[100, 200, 640], 150, 320),
        (200, vec![100, 150, 640, 200])
    );
    assert_eq!(of(&[100, 640], 150, 320).0, 150);
    assert_eq!(of(&[330], 320, 320).0, 320);
    assert_eq!(of(&[], 0, 320).0, 0);
}

/// Of a buffer at rest its bytes alone are changed: the list of runs and the program stay where they
/// are, at both ends
#[test]
fn a_list_and_a_program_stay_with_their_buffer() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x4812_79b9_7f4a_7c15);
    let rows = 90_000;
    let pool = Pool::new(State::fresh(0), 1);
    let mut d = Decoder::default();
    let mut used = Buffer::default();
    assert!(d.plan(&pool, 0, RUNS, 32, 1, &mut used, k).is_some());
    (used.pre, used.runs) = (Vec::with_capacity(rows + PAST), Vec::with_capacity(12_345));
    pool.state.lock().unwrap().free.push(used);
    let mut buf = Buffer {
        runs: Vec::with_capacity(54_321),
        ..Buffer::default()
    };
    let text = textlike(&mut g, 9, rows);
    planned(&pool, 0, &mut d, &mut buf, &text, k);
    let rest = &pool.state.lock().unwrap().free[0];
    assert_eq!(rest.pre.capacity(), 0);
    assert_eq!(
        (rest.runs.capacity(), buf.runs.capacity()),
        (12_345, 54_321)
    );
    #[cfg(feature = "out-scratch-flat")]
    assert!(rest.program.as_ref().is_some_and(|p| p.len != 0));
}

/// A dump's pages, their lines `deep` in, each with `more` after it
fn pages(n: usize, deep: &str, more: &str) -> Made {
    let page = |i: usize| {
        let id = (i * 7_919 + 611_953) % 999_983;
        format!("  <page>\n{deep}<ns>0</ns>\n{deep}<id>{id}</id>\n  </page>\n{more}")
    };
    let raw = (0..n).map(page).collect::<String>().into_bytes();
    Made {
        file: crate::placed::tests::bzip2(&raw, "-9"),
        raw,
        level: 9,
        refused: false,
    }
}

/// A block that the open kernel takes and gives up part way, its bytes being more than twice its
/// rows: the same worker inverts it from its records again, and the attempt goes on
#[cfg(feature = "out-scratch-flat")]
#[test]
fn a_block_given_up_part_way_is_planned() {
    let Some(k) = on() else { return };
    for n in [2_000, 3_000, 9_000] {
        let made = pages(n, "    ", &"X".repeat(259));
        let mut b = read(&made);
        let mut r = runs::Runs::default();
        let rows = runs::front_compact(&mut b, &mut r, k).unwrap();
        let mut cells = OpenCells::default();
        let asked = OpenCells::ask(&r, rows, b.orig_ptr, k);
        assert!(asked.perhaps());
        let done = cells.invert_and_unrle_asked(&asked, &mut Vec::new(), &mut Vec::new(), k);
        assert!(matches!(done, crate::bwt::RunsInvertResult::NotHandled));
        let pool = Pool::new(State::fresh(0), 1);
        let (mut d, mut buf) = (Decoder::default(), Buffer::default());
        planned(&pool, 0, &mut d, &mut buf, &made, k);
    }
}

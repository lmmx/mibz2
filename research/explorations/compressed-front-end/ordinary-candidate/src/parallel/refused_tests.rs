//! What the plain workers make for the blocks behind one that has been refused, and what is kept for
//! blocks that do not come: nothing.
use super::*;
use crate::bwt::{InverseBwt, Segmented};
use crate::closed_pages::{counted, Rnd};
use crate::made_blocks;
use std::cell::Cell;

/// A block at `place` whose runs have `widths` rows, which level 1 has no room for where it has more
/// than 100,000
fn job(g: &mut Rnd, place: u64, rows: usize, widths: &[usize]) -> Job {
    let (mut runs, mut n, mut last) = (Vec::new(), 0, 0);
    while n < rows {
        last = (last + 1 + g.below(89)) % 90;
        let w = g.one_of(widths).min(rows - n);
        runs.push((last as u8, w as u32));
        n += w;
    }
    let (p, max) = (g.below(rows.min(100_000)) as u32, 100_000);
    let mut b = made_blocks::compact(&runs, p, max);
    if rows <= max {
        let raw = made_blocks::file(1, &runs, p).1;
        b.crc = crate::crc::crc32(&raw, Kernels::detect());
    }
    (place, 0, b)
}

/// One worker over the jobs, all queued before it starts: the most that it holds more than before,
/// and each result's place and error
fn done<I: InverseBwt>(shared: &Shared, jobs: Vec<Job>) -> (isize, Vec<(u64, Option<ErrorKind>)>) {
    let queue = Jobs::default();
    jobs.into_iter().for_each(|job| queue.push(job));
    queue.close();
    let most = counted(|| worker::<I>(shared, &queue, Kernels::detect())).2;
    let st = shared.lock();
    let of = |place: u64| {
        st.ready
            .get(&place)
            .map(|r| r.as_ref().err().map(|e| e.kind.clone()))
    };
    (most, (0..8).filter_map(|p| of(p).map(|r| (p, r))).collect())
}

/// Runs as text has them, and long ones, whose block is inverted by its records
const TEXT: [usize; 4] = [1, 1, 2, 3];
const LONG: [usize; 4] = [1, 9, 20, 40];
/// The table of a block of 95,000 rows
const TABLE: isize = 4 * 95_000;

#[test]
fn a_block_behind_a_refused_one_is_left() {
    let mut g = Rnd(0x2143_79b9_7f4a_7c15);
    // (what comes before the refused one in the file is wanted, whenever its turn comes)
    let jobs = |g: &mut Rnd, places: &[(u64, usize)]| -> Vec<Job> {
        places
            .iter()
            .map(|&(place, rows)| job(g, place, rows, &TEXT))
            .collect()
    };
    let all = jobs(
        &mut g,
        &[
            (2, 100_001),
            (3, 95_000),
            (0, 9_000),
            (4, 95_000),
            (1, 9_000),
        ],
    );
    let (most, got) = done::<Segmented>(&Shared::new(8, None), all);
    let refused = Some(ErrorKind::BlockTooLong);
    assert_eq!(got, [(0, None), (1, None), (2, refused.clone())]);
    assert!(most < TABLE, "{most}");
    // (with nothing refused the last ones are inverted, and need a table)
    let all = jobs(&mut g, &[(3, 95_000), (0, 9_000), (4, 95_000)]);
    let (most, got) = done::<Segmented>(&Shared::new(8, None), all);
    assert_eq!(got, [(0, None), (3, None), (4, None)]);
    assert!(most > TABLE, "{most}");
    // (a second refused block, before the first)
    let all = jobs(
        &mut g,
        &[(4, 100_001), (2, 100_002), (3, 95_000), (1, 9_000)],
    );
    let (most, got) = done::<Segmented>(&Shared::new(8, None), all);
    assert_eq!(got, [(1, None), (2, refused.clone()), (4, refused)]);
    assert!(most < TABLE, "{most}");
}

thread_local! {
    static SHARED: Cell<Option<&'static Shared>> = const { Cell::new(None) };
}

/// A kernel that is asked for its way before a block's rows are known: then another worker refuses
/// block 0. It must not be asked to invert.
#[derive(Default)]
struct Meanwhile<const RUNS: bool>;

impl<const RUNS: bool> InverseBwt for Meanwhile<RUNS> {
    fn reads_runs(&self) -> bool {
        SHARED.get().unwrap().refused.store(0, Ordering::Release);
        RUNS
    }

    fn invert(&mut self, _: &[u8], _: &[u32; 256], _: u32, _: &mut Vec<u8>) {
        panic!("inverted")
    }

    fn invert_runs(
        &mut self,
        _: &crate::runs::Runs,
        _: usize,
        _: u32,
        _: &mut Vec<u8>,
        _: Kernels,
    ) -> bool {
        panic!("inverted")
    }
}

#[test]
fn a_block_is_left_once_one_before_it_is_refused() {
    let mut g = Rnd(0x3254_79b9_7f4a_7c15);
    let shared = || -> &'static Shared {
        let shared = Box::leak(Box::new(Shared::new(8, None)));
        SHARED.set(Some(shared));
        shared
    };
    let left = Some(ErrorKind::Cancelled);
    let block = job(&mut g, 3, 95_000, &LONG);
    assert!(crate::runs::takes_runs_compact(&block.2));
    let (_, got) = done::<Meanwhile<true>>(shared(), vec![block]);
    assert_eq!(got, [(3, left.clone())]);
    let (_, got) = done::<Meanwhile<false>>(shared(), vec![job(&mut g, 3, 95_000, &TEXT)]);
    assert_eq!(got, [(3, left)]);
}

/// The buffers of blocks' symbols are kept while the scanner reads, for its next blocks. Once it has
/// ended there are none: neither those that it had no use for, nor what a worker is done with later
#[test]
fn no_symbols_are_kept_once_the_scanner_has_ended() {
    let mut g = Rnd(0x4365_79b9_7f4a_7c15);
    let shared = Shared::new(8, None);
    let kept = || shared.lock().free_syms.len();
    // (behind the file's three blocks; and more of them than the scanner takes for those and the end)
    let before = [3, 4, 5, 6, 7, 8].map(|place| job(&mut g, place, 9_000, &TEXT));
    done::<Segmented>(&shared, before.into());
    assert_eq!(kept(), 6);
    let raw: Vec<u8> = (0..250_000).map(|_| g.below(200) as u8).collect();
    let (input, rx) = std::sync::mpsc::channel();
    input.send(crate::placed::tests::bzip2(&raw, "-1")).unwrap();
    drop(input);
    let queue = Arc::new(Jobs::default());
    scanner(&shared, rx, JobsTx(queue.clone()));
    assert_eq!((shared.lock().end, queue.lock().q.len()), (Some(3), 3));
    assert_eq!(kept(), 0);
    worker::<Segmented>(&shared, &queue, Kernels::detect());
    assert_eq!(kept(), 0);
    let st = shared.lock();
    let got: Vec<&[u8]> = (0..3)
        .map(|p| &st.ready.get(&p).unwrap().as_ref().unwrap()[..])
        .collect();
    assert!(got.concat() == raw);
}

//! Private instrumentation for the copied decoder. A process runs one arm.
//! The decoder still discovers every candidate bit and follows the CRC chain.
#![forbid(unsafe_code)]

use crate::ideal::{self, construction as c, mtf, rle1, Mode};
use crate::scan_oracle as scan;
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    OnceLock,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Tour,
    Lanes,
    Scalar,
    Supplied,
}

#[derive(Debug)]
struct Walk {
    route: Route,
    bytes: u64,
    ns: u64,
    edges: (u64, u64),
}

#[derive(Default)]
struct Block {
    bit: u64,
    level: u32,
    // One writer per ticket per pass. Compare routes by *ordinal*, not totals.
    ends: [OnceLock<u64>; 3],
    walks: [OnceLock<Walk>; 3],
    emitted: OnceLock<Box<[u8]>>,
}

struct Corpus {
    blocks: Vec<Block>,
    workers: usize,
    window: usize,
}

static CORPUS: OnceLock<Corpus> = OnceLock::new();
static PASS: AtomicU8 = AtomicU8::new(0);
static SUPPLY: AtomicBool = AtomicBool::new(false);

fn phase() -> usize {
    PASS.load(Ordering::Relaxed) as usize
}

fn corpus() -> &'static Corpus {
    CORPUS.get().expect("missing pool")
}

fn current() -> &'static Block {
    &corpus().blocks[ideal::current_block().expect("outside a block") as usize]
}

pub(crate) fn candidates(bits: &[u64], levels: &[u32], workers: usize, window: usize) {
    assert_eq!(bits.len(), levels.len());
    if phase() == 0 {
        let blocks = bits
            .iter()
            .zip(levels)
            .map(|(&bit, &level)| Block {
                bit,
                level,
                ..Default::default()
            })
            .collect();
        assert!(CORPUS
            .set(Corpus {
                blocks,
                workers,
                window
            })
            .is_ok());
    } else {
        let c = corpus();
        assert_eq!(
            (workers, window, bits.len()),
            (c.workers, c.window, c.blocks.len())
        );
        assert!(c
            .blocks
            .iter()
            .zip(bits)
            .zip(levels)
            .all(|((b, &bit), &level)| (b.bit, b.level) == (bit, level)));
    }
}

pub(crate) fn scanned(i: usize, end: u64) {
    corpus().blocks[i].ends[phase()]
        .set(end)
        .expect("second scan");
}

pub(crate) fn end(i: usize) -> u64 {
    *corpus().blocks[i].ends[0].get().expect("no recorded end")
}

pub(crate) fn reject_fallback() {
    panic!("candidate chain rejected the diagnostic corpus");
}

pub(crate) fn supply(n: usize, out: &mut Vec<u8>) -> bool {
    if !SUPPLY.load(Ordering::Relaxed) {
        return false;
    }
    let b = current();
    let recorded = b.emitted.get().expect("no emission for block");
    assert_eq!(recorded.len(), n);
    let start = std::time::Instant::now();
    out.clear();
    out.extend_from_slice(recorded);
    walked(
        Route::Supplied,
        n,
        out,
        start.elapsed().as_nanos() as u64,
        (0, 0),
    );
    true
}

pub(crate) fn walked(route: Route, n: usize, out: &[u8], ns: u64, edges: (u64, u64)) {
    let b = current();
    assert_eq!(out.len(), n);
    if phase() == 0 {
        assert!(b.emitted.set(out.into()).is_ok());
    }
    b.walks[phase()]
        .set(Walk {
            route,
            bytes: n as u64,
            ns,
            edges,
        })
        .expect("second walk");
}

pub fn begin(pass: u8, arm: &str) {
    let mode = |p| {
        if pass == 0 {
            Mode::Record
        } else if arm.contains(p) {
            Mode::Replay
        } else {
            Mode::Real
        }
    };
    scan::set_mode(if pass == 0 {
        scan::Mode::Record
    } else if arm.contains('S') {
        scan::Mode::Replay
    } else {
        scan::Mode::Scan
    });
    mtf::set_mode(mode('M'));
    c::set_mode(mode('C'));
    rle1::set_mode(mode('R'));
    SUPPLY.store(pass != 0 && arm.contains('E'), Ordering::Relaxed);
    PASS.store(pass, Ordering::Relaxed);
    scan::take_lock_acquires();
    mtf::take_lock_acquires();
    c::take_lock_acquires();
}

#[derive(Debug, PartialEq)]
pub struct Observation {
    pub blocks: u64,
    pub workers: usize,
    pub window: usize,
    pub stores: [u64; 5],
    pub distinct: [u64; 4],
    pub real: [u64; 3],
    pub replay: [u64; 3],
    pub construction: [u64; 5],
    pub walks: [u64; 4],
    pub emitted_bytes: u64,
    pub edge_bytes: u64,
    pub locks: [u64; 3],
}

pub fn finish(arm: &str) -> (Observation, [u64; 4]) {
    let c = corpus();
    let blocks = c.blocks.len() as u64;
    let pass = phase();
    let ideal = |p| pass != 0 && arm.contains(p);
    let mut walks = [0; 4];
    let (mut emitted_bytes, mut edge_bytes, mut edge_ns, mut walk_ns) = (0, 0, 0, 0);
    for (i, block) in c.blocks.iter().enumerate() {
        let end = *block.ends[pass].get().expect("missing candidate");
        assert!(block.bit < end);
        assert_eq!(end, self::end(i));
        let original = block.walks[0].get();
        let observed = block.walks[pass].get();
        assert_eq!(
            observed.is_some(),
            original.is_some(),
            "Open admission changed"
        );
        if let Some(w) = observed {
            let real = original.unwrap();
            assert_ne!(real.route, Route::Supplied);
            assert_eq!(
                w.route,
                if ideal('E') {
                    Route::Supplied
                } else {
                    real.route
                }
            );
            assert_eq!(w.bytes, real.bytes);
            assert_eq!(w.edges.1 > 0, ideal('C') && !ideal('E'));
            walks[w.route as usize] += 1;
            emitted_bytes += w.bytes;
            edge_bytes += w.edges.1;
            edge_ns += w.edges.0;
            walk_ns += w.ns;
        }
    }
    let mut stores = [0; 5];
    let mut distinct = [0; 4];
    for (i, (indexed, kinds, bytes, conflicts, missing)) in [
        scan::store_size(),
        c::store_size(),
        mtf::store_size(),
        rle1::store_size(),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(indexed <= blocks && conflicts == 0 && kinds > 0 && bytes > 0);
        assert!(missing <= indexed);
        if i != 1 {
            assert_eq!((indexed, missing), (blocks, 0));
        }
        stores[i] = bytes;
        distinct[i] = kinds;
    }
    stores[4] = emitted_bytes;
    let real = [
        scan::take_scanned(),
        mtf::take_executed(),
        rle1::take_executed(),
    ];
    let replay = [
        scan::take_replayed(),
        mtf::take_replayed(),
        rle1::take_replayed(),
    ];
    for (i, p) in ['S', 'M', 'R'].into_iter().enumerate() {
        assert_eq!(
            (real[i], replay[i]),
            if ideal(p) { (0, blocks) } else { (blocks, 0) }
        );
    }
    let count = c::take_constructed();
    let repeated = c::take_replayed();
    let refused = c::take_refused_replayed();
    let s = c::take_phase_stats();
    let (indexed, _, _, _, missing) = c::store_size();
    let covered = indexed - missing;
    let open = walks.iter().sum::<u64>();
    assert!(open > 0 && open <= covered);
    let construction = [
        count,
        repeated,
        refused,
        s.construct_admitted,
        s.construct_refused,
    ];
    assert_eq!(
        construction,
        if ideal('C') {
            assert_eq!((s.construct_admitted_ns, s.construct_refused_ns), (0, 0));
            [0, open, covered - open, 0, 0]
        } else {
            [covered, 0, 0, open, covered - open]
        }
    );
    let locks = [
        scan::take_lock_acquires(),
        c::take_lock_acquires(),
        mtf::take_lock_acquires(),
    ];
    let fast = [
        scan::is_frozen_lock_free(),
        c::is_frozen_lock_free(),
        mtf::is_frozen_lock_free(),
    ];
    for (i, p) in ['S', 'C', 'M'].into_iter().enumerate() {
        if ideal(p) {
            assert!(fast[i] && locks[i] == 0);
        }
    }
    (
        Observation {
            blocks,
            workers: c.workers,
            window: c.window,
            stores,
            distinct,
            real,
            replay,
            construction,
            walks,
            emitted_bytes,
            edge_bytes,
            locks,
        },
        [
            s.construct_admitted_ns,
            s.construct_refused_ns,
            walk_ns,
            edge_ns,
        ],
    )
}

//! Matched OpenCells / LazyCells runs on the same outright-admitted blocks.
//! Compile as an example of the pinned, default-feature crate. No decoder patch.
//! Timestamps use CLOCK_REALTIME (perf record -k CLOCK_REALTIME), unlike recal_driver.
use mibz2::bwt::{InverseBwt, LazyCells, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::sync::Barrier;
use std::time::{SystemTime, UNIX_EPOCH};

struct Block {
    r: Runs,
    n: usize,
    p: u32,
    expected: Vec<u8>,
    m: usize,
    records: usize,
    letters: usize,
}

fn load(data: &[u8]) -> Vec<Block> {
    let mut scan = Scanner::new(SliceSource(data));
    let mut selected = Vec::new();
    let k = Kernels::detect();
    while let Event::Block { symbols: s, .. } = scan.next(Vec::new()).unwrap() {
        if !runs::takes_runs(&s) {
            continue;
        }
        let mut r = Runs::default();
        let n = runs::front(&s, &mut r, k).unwrap();
        let p = s.orig_ptr;
        // Reconstruct the public column outside the window. Runs::records is private.
        let mut ll = Vec::new();
        assert_eq!(mibz2::mtf::mtf(&s, &mut ll, &mut [0; 256], k).unwrap(), n);
        let widths = ll.chunk_by(|a, b| a == b).map(|x| x.len());
        let records: usize = widths.clone().map(|w| w.div_ceil(127)).sum();
        // OpenCells::cap, v0.5.42. Avoid the dense gate and tiny tail blocks.
        if n < 800_000 || records * 64 < n || records * 10 >= n {
            continue;
        }
        let (mut expected, mut out) = (Vec::new(), Vec::new());
        assert!(Segmented::default().invert_runs(&r, n, p, &mut expected, k));
        let mut lazy = LazyCells::default();
        assert!(lazy.invert_runs(&r, n, p, &mut out, k));
        if lazy.counts().admitted != 1 {
            continue;
        }
        assert_eq!(out, expected);
        assert!(OpenCells::default().invert_runs(&r, n, p, &mut out, k));
        assert_eq!(out, expected);
        let m = widths.filter(|&w| w <= 16).sum();
        selected.push(Block {
            r,
            n,
            p,
            expected,
            m,
            records,
            letters: lazy.pool().1,
        });
        if selected.len() == 24 {
            break;
        }
    }
    assert_eq!(selected.len(), 24, "need 24 matched blocks");
    selected
}

fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn run<I: InverseBwt>(blocks: &[Block], workers: usize, repeats: usize) {
    let barrier = Barrier::new(workers);
    let spans = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..workers)
            .map(|id| {
                let gate = &barrier;
                s.spawn(move || {
                    let mut kernel = I::default();
                    let k = Kernels::detect();
                    let mut out = Vec::new();
                    let mut invert = |i: usize, verify: bool| {
                        let b = &blocks[(i + id * 7) % blocks.len()];
                        assert!(kernel.invert_runs(&b.r, b.n, b.p, &mut out, k));
                        if verify {
                            assert_eq!(out, b.expected);
                        }
                        std::hint::black_box(&out);
                    };
                    for i in 0..blocks.len() {
                        invert(i, true);
                    }
                    gate.wait();
                    let t0 = now();
                    for i in 0..blocks.len() * repeats {
                        invert(i, false);
                    }
                    let t1 = now();
                    gate.wait();
                    (t0, t1)
                })
            })
            .collect();
        jobs.into_iter()
            .map(|j| j.join().unwrap())
            .collect::<Vec<_>>()
    });
    let t0 = spans.iter().map(|x| x.0).min().unwrap();
    let t1 = spans.iter().map(|x| x.1).max().unwrap();
    let count = |f: fn(&Block) -> usize| blocks.iter().map(f).sum::<usize>() * workers * repeats;
    println!(
        r#"{{"t0":{t0},"t1":{t1},"ms":{},"blocks":{},"records":{},"m":{},"letters":{},"rows":{}}}"#,
        (t1 - t0) as f64 / 1e6,
        count(|_| 1),
        count(|b| b.records),
        count(|b| b.m),
        count(|b| b.letters),
        count(|b| b.n)
    );
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let blocks = load(&data);
    let (workers, repeats) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    match a[2].as_str() {
        "open" => run::<OpenCells>(&blocks, workers, repeats),
        "lazy" => run::<LazyCells>(&blocks, workers, repeats),
        _ => panic!("kernel FILE open|lazy WORKERS REPEATS"),
    }
}

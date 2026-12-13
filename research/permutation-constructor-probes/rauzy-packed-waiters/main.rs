#![forbid(unsafe_code)]
#![allow(dead_code)] // Retain the reference g1/stripe geometry for provenance.
include!("scheduler.rs");
include!("waiters.rs");

type Trace = (u32, u32, u32, u64, bool);
fn runs(col: &[u8]) -> (Vec<u32>, Vec<u8>) {
    let (mut lengths, mut bytes) = (Vec::new(), Vec::new());
    for &b in col {
        if bytes.last() == Some(&b) {
            *lengths.last_mut().unwrap() += 1;
        } else {
            bytes.push(b);
            lengths.push(1);
        }
    }
    (lengths, bytes)
}
fn exact(col: &[u8], lanes: usize) -> (Out, usize, usize) {
    let (lam, byte) = runs(col);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let (oa, ma) = run::<Dense>(
        &lam,
        &byte,
        col.len(),
        Policy::G2,
        lanes,
        true,
        Some(&mut a),
    );
    let (ob, mb) = run::<Packed>(
        &lam,
        &byte,
        col.len(),
        Policy::G2,
        lanes,
        true,
        Some(&mut b),
    );
    assert_eq!(oa, ob, "summary mismatch {col:?}");
    assert_eq!(a, b, "trace mismatch {col:?}");
    (oa, ma, mb)
}
fn waiter_test<W: Waiters>() {
    let mut w = W::new(3);
    let mut empty = w.detach(0);
    assert_eq!(w.pop(&mut empty), None);
    w.finish(empty);
    w.add(0, 7);
    w.add(0, 7);
    w.add(0, 9);
    w.add(1, 31);
    let mut old = w.detach(0);
    assert_eq!(w.pop(&mut old), Some(7));
    w.add(0, 17); // reuse popped node without altering old list's next link
    w.add(2, 42);
    assert_eq!(w.pop(&mut old), Some(7));
    assert_eq!(w.pop(&mut old), Some(9));
    assert_eq!(w.pop(&mut old), None);
    w.finish(old);
    for (row, expected) in [(0, 17), (1, 31), (2, 42)] {
        let mut d = w.detach(row);
        assert_eq!(w.pop(&mut d), Some(expected));
        assert_eq!(w.pop(&mut d), None);
        w.finish(d);
    }
    for i in 0..1000 {
        w.add(0, i);
        let mut d = w.detach(0);
        assert_eq!(w.pop(&mut d), Some(i));
        w.finish(d);
    }
}
fn check_small() {
    waiter_test::<Dense>();
    waiter_test::<Packed>();
    exact(&[], 8);
    for (sigma, max) in [(2usize, 12usize), (3, 8)] {
        let mut cases = 0;
        for n in 1..=max {
            for mut value in 0..sigma.pow(n as u32) {
                let col: Vec<u8> = (0..n)
                    .map(|_| {
                        let b = (value % sigma) as u8;
                        value /= sigma;
                        b
                    })
                    .collect();
                for lanes in [1, 4, 8, 16] {
                    exact(&col, lanes);
                }
                cases += 1;
            }
        }
        println!("exact sigma={sigma} max={max} cases={cases} lanes=1,4,8,16 all_columns=true");
    }
}
fn timed<W: Waiters>(lam: &[u32], byte: &[u8], n: usize) -> u128 {
    let start = std::time::Instant::now();
    std::hint::black_box(run::<W>(lam, byte, n, Policy::G2, 8, false, None));
    start.elapsed().as_nanos()
}
fn bench(path: &str) {
    let data = std::fs::read(path).expect("read fixture");
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts, mut syms) = (Vec::new(), [0; 256], Vec::new());
    let mut cols = Vec::new();
    loop {
        match sc
            .next(std::mem::take(&mut syms))
            .expect("invalid compressed fixture")
        {
            Event::Block { symbols, .. } => {
                mtf::mtf(&symbols, &mut ll, &mut counts, Kernels::detect()).unwrap();
                cols.push(ll.clone());
                syms = symbols.syms;
            }
            Event::Done => break,
        }
    }
    assert!(!cols.is_empty(), "no blocks");
    let mut inputs = Vec::new();
    for (block, col) in cols.iter().enumerate() {
        let (out, dense, packed) = exact(col, 8);
        println!("{{\"kind\":\"exact\",\"fixture\":{path:?},\"block\":{block},\"rows\":{},\"steps\":{},\"dense_bytes\":{dense},\"packed_bytes\":{packed}}}", col.len(), out.steps);
        inputs.push((runs(col), col.len()));
    }
    for ((lam, byte), n) in &inputs {
        timed::<Dense>(lam, byte, *n);
        timed::<Packed>(lam, byte, *n);
    }
    for repeat in 0..7 {
        let (mut a, mut b) = (0, 0);
        for ((lam, byte), n) in &inputs {
            if repeat % 2 == 0 {
                a += timed::<Dense>(lam, byte, *n);
                b += timed::<Packed>(lam, byte, *n);
            } else {
                b += timed::<Packed>(lam, byte, *n);
                a += timed::<Dense>(lam, byte, *n);
            }
        }
        println!("{{\"kind\":\"time\",\"fixture\":{path:?},\"repeat\":{repeat},\"dense_ns\":{a},\"packed_ns\":{b}}}");
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("check") if args.len() == 2 => check_small(),
        Some("bench") if args.len() >= 3 => {
            for path in &args[2..] {
                bench(path);
            }
        }
        _ => {
            eprintln!("usage: rauzy-packed-waiters check | bench FIXTURE.bz2 ...");
            std::process::exit(2);
        }
    }
}

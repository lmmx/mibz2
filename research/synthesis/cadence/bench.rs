#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod lap;
mod loan;
mod ribbon;
mod schedule;
mod tape;
use cursor::Cursor;
use mibz2::{Kernels, Sheet, Snapshots};
use ribbon::Ribbon;
use std::time::{Duration, Instant};
use tape::Tape;

#[derive(Clone)]
enum Form {
    Stock(Sheet),
    Edit(Sheet),
    Cursor(Tape, Cursor),
    Variable(Ribbon),
    A(Ribbon),
    B(Ribbon),
    C(Ribbon),
    D(Ribbon),
    Bytes(Vec<u8>),
}
impl Form {
    fn size(&self) -> (usize, usize) {
        match self {
            Self::Stock(x) | Self::Edit(x) => (
                x.resident(),
                x.slots.capacity() * 16
                    + x.lens.capacity()
                    + x.raw.capacity()
                    + 2 * x.ids.capacity(),
            ),
            Self::Cursor(t, c) => (
                t.pool.len() + 4 * t.ops.len() + 8 * c.stops.len(),
                t.pool.capacity() + 4 * t.ops.capacity() + 8 * c.stops.capacity(),
            ),
            Self::Variable(t) | Self::A(t) | Self::B(t) | Self::C(t) | Self::D(t) => (
                t.pool.len() + 4 * t.plan.len(),
                t.pool.capacity() + 4 * t.plan.capacity(),
            ),
            Self::Bytes(t) => (t.len(), t.capacity()),
        }
    }
}
#[derive(Clone)]
struct Item {
    form: Form,
    crc: u32,
    end: Option<u32>,
    encoded: usize,
    decoded: usize,
}
const N: usize = 9;
const NAMES: [&str; N] = [
    "codes", "edits", "cursor", "variable", "16x32", "24x32", "24x48", "32x64", "bytes",
];

fn prepare(data: &[u8], copies: usize) -> [Vec<Item>; N] {
    let whole = Instant::now();
    let mut snapshot = Snapshots::default();
    let mut arms: [Vec<Item>; N] = std::array::from_fn(|_| vec![]);
    let mut costs = [Duration::ZERO; N];
    let k = Kernels::detect();
    let count = std::cell::Cell::new(0usize);
    let mut ends = vec![];
    let (mut projected, mut tiny, mut small, mut visit) = (0, 0, 0, 0usize);
    let mut actual = Duration::ZERO;
    let mut csv = String::from(
        "i,arm,n,donorBytes,donorUses,donorVolume,gaps,padded,donated,shifted,pool,commands,ns\n",
    );
    lap::scan(
        data,
        |b| {
            let index = count.get();
            let t = Instant::now();
            let opt = snapshot.read(b, k);
            actual += t.elapsed();
            let t = Instant::now();
            let dense = lap::Lap::new(b);
            let mut d = Tape::from(&dense, 2, b.crc);
            let cur = Cursor::attach(&mut d, &Cursor::classify(&dense.bytes));
            costs[2] += t.elapsed();
            let n = dense.bytes.len();
            let mut a: Vec<u8> = vec![];
            mibz2::rle::unrle(&dense.bytes, &mut a, k).unwrap();
            let m = a.len();
            assert_eq!(mibz2::crc::crc32(&a, k), b.crc);
            let mut add = |i: usize, form: Form| {
                arms[i].push(Item {
                    form,
                    crc: b.crc,
                    end: None,
                    encoded: n,
                    decoded: m,
                });
            };
            if let Some((raw, pre)) = opt {
                projected += 1;
                assert_eq!(raw.n, n);
                assert_eq!(pre.n, m);
                let mut out = vec![];
                raw.render(&mut out, 0);
                assert!(out == dense.bytes);
                pre.render(&mut out, 0);
                assert!(out == a);
                visit += pre.ids.len();
                for (j, (w, r)) in [(16, 32), (16, 32), (24, 32), (24, 48), (32, 64)]
                    .into_iter()
                    .enumerate()
                {
                    let arm = j + 3;
                    let before = Instant::now();
                    let (cell, f) = Ribbon::new(&pre, w, r, j == 0);
                    let delta = before.elapsed();
                    costs[arm] += delta;
                    csv.push_str(&format!(
                        "{index},{},{m},{},{},{},{},{},{},{},{},{},{}\n",
                        NAMES[arm],
                        f.donor_bytes,
                        f.donor_uses,
                        f.donor_volume,
                        f.gaps,
                        f.padded,
                        f.donated,
                        f.displaced,
                        cell.pool.len(),
                        cell.plan.len(),
                        delta.as_nanos()
                    ));
                    add(
                        arm,
                        match j {
                            0 => Form::Variable(cell),
                            1 => Form::A(cell),
                            2 => Form::B(cell),
                            3 => Form::C(cell),
                            _ => Form::D(cell),
                        },
                    );
                }
                add(0, Form::Stock(raw));
                add(1, Form::Edit(pre));
            } else {
                assert!(n < 65536);
                tiny += 1;
                small += m;
                for j in [0, 1, 3, 4, 5, 6, 7] {
                    add(j, Form::Bytes(a.clone()));
                }
            }
            add(8, Form::Bytes(a));
            add(2, Form::Cursor(d, cur));
            count.set(index + 1);
        },
        |crc| ends.push((count.get(), crc)),
    );
    assert_eq!(
        (count.get(), projected, tiny, visit),
        (431, 233, 198, 26567581)
    );
    eprintln!(
        "x1 prepared {} blocks including {tiny} direct residual blocks, {small} residual bytes",
        count.get()
    );
    eprintln!("Both Open projections (runs, construction, capture, edits, second capture, snapshot copies) {:?} including tiny probes. Total setup before cloning {:?}",actual,whole.elapsed());
    std::fs::write("cells.csv", csv).unwrap();
    for (i, a) in arms.iter_mut().enumerate() {
        for &(n, crc) in &ends {
            a[n - 1].end = Some(crc);
        }
        let n = a.len();
        for _ in 1..copies {
            a.extend_from_within(..n);
        }
        let payload: usize = a.iter().map(|x| x.form.size().0).sum();
        let cap: usize = a.iter().map(|x| x.form.size().1).sum();
        eprintln!(
            "arm {} source bytes {} capacity {} headers {} x1 extra measured {:?}",
            NAMES[i],
            payload,
            cap,
            std::mem::size_of::<Item>() * a.len(),
            costs[i]
        );
    }
    arms
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let raw = std::fs::read(&args[2]).unwrap();
    let copies: usize = args[3].parse().unwrap();
    let rounds: usize = args[4].parse().unwrap();
    let arms = prepare(&data, copies);
    let mut jobs = vec![];
    for workers in [0, 3] {
        for i in 0..N {
            jobs.push((i, workers, loan::Pool::new(workers)));
        }
    }
    println!("round,arm,workers,ms,wait,batches,bytes,blocks,fold");
    let mut state = 12121043u64;
    for r in 0..=rounds {
        for j in (1..jobs.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            jobs.swap(j, state as usize % (j + 1));
        }
        for (i, w, pool) in &mut jobs {
            let before = Instant::now();
            let (v, n, z, waited, g) =
                pool.run(&arms[*i], *w, if r == 0 { Some(&raw) } else { None });
            let ms = 1e3 * before.elapsed().as_secs_f64();
            assert_eq!(v, 9775254206421024466u64.wrapping_mul(copies as u64));
            assert_eq!(n, raw.len() * copies);
            assert_eq!(z, 431 * copies);
            println!(
                "{r},{},{w},{ms:.4},{:.4},{g},{n},{z},{v}",
                NAMES[*i],
                1e3 * waited.as_secs_f64()
            );
        }
    }
}

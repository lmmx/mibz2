#![forbid(unsafe_code)]
#![allow(dead_code)]
mod atlas;
mod chronicle;
mod edgeburst;
mod leap;
mod survivors;
use atlas::{next_width, Atlas, Flow};
use chronicle::{Diary, Protect, Scheme};
use edgeburst::Program;
use survivors::Edits;
mod cursor;
mod keep;
mod lap;
mod tape;
use cursor::Cursor;
use mibz2::Kernels;
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use tape::Tape;
#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
    p: [Program; 3],
    supplied: Vec<(usize, usize)>,
    crc: u32,
    end: Option<u32>,
}
type Scratch = Edits;
#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        let mut from = 0;
        for e in batch {
            let out = &mut self.out;
            let stop = match mode {
                0 => keep::retained(&e.t, &e.c, out, from),
                1 => e.p[0].play(out, from, &e.supplied),
                2 => {
                    let a = &e.p[0];
                    a.edits::<false>(k, tmp);
                    a.play(out, from, &tmp.map)
                }
                3..=5 => {
                    let a = &e.p[mode - 3];
                    a.edits::<true>(k, tmp);
                    a.play(out, from, &tmp.map)
                }
                _ => unreachable!(),
            };
            assert_eq!(mibz2::crc::crc32(&out[from..stop], k), e.crc);
            from = stop;
            self.ends.push(stop);
        }
    }
}
include!("service.rs");
fn tally() -> (u64, u64) {
    let st = std::fs::read_to_string("/proc/self/stat").unwrap();
    let mut z = st.rsplit_once(')').unwrap().1.split_whitespace().skip(11);
    let user: u64 = z.next().unwrap().parse().unwrap();
    let sys: u64 = z.next().unwrap().parse().unwrap();
    let all = std::fs::read_to_string("/proc/stat").unwrap();
    let steal = all
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(8)
        .unwrap()
        .parse::<u64>()
        .unwrap();
    (user + sys, steal)
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let (mut items, mut ends) = (vec![], vec![]);
    let cnt = std::cell::Cell::new(0);
    let shape = std::fs::read(&a[4]).unwrap();
    let mass = std::fs::read(&a[5]).unwrap();
    let mut diary = &shape[..];
    let mut widths = &mass[..];
    let mut cost = [[0usize; 7]; 3];
    let mut baseline = 0;
    let mut tc = [Duration::ZERO; 4];
    let mut e = Edits::default();
    let gates = [8, 6, 16];
    let k = Kernels::detect();
    let mut base_ops = 0;
    lap::scan(
        &data,
        |b| {
            let record = Diary::read(&mut diary);
            let w = next_width(&mut widths, record.bytes.len());
            let l = lap::Lap::new(b);
            assert_eq!(l.bytes, record.bytes);
            let mut t = Tape::from(&l, 2, b.crc);
            let c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            baseline += t.pool.len() + 4 * t.ops.len() + 8 * c.stops.len();
            base_ops += t.ops.len();
            let start = Instant::now();
            let protect = Protect::build(record.bytes);
            let scheme = Scheme::compile(record.bytes, &record.act[0], &protect, 16, false);
            let flow = Flow::new(&scheme, w);
            tc[3] += start.elapsed();
            for j in 0..w.len() {
                if flow.parent[j] != atlas::NONE {
                    assert_eq!(w[j], flow.mass[j]);
                }
            }
            let mut supplied = vec![];
            let p = std::array::from_fn(|i| {
                let t = Instant::now();
                let z = Atlas::from(record.bytes, &flow, w, gates[i]);
                let pads = z.pads;
                let tape = leap::Tape::new::<256, 32>(&z);
                let data = z.packed(32);
                let x = Program { tape, src: data };
                tc[i] += t.elapsed();
                x.edits::<true>(k, &mut e);
                if i == 0 {
                    supplied = e.map.clone();
                }
                assert_eq!(e.map.len(), c.stops.len());
                for (r, s) in cost[i].iter_mut().zip([
                    x.src.seed.len(),
                    x.tape.ops.len(),
                    x.tape.starts.len(),
                    x.tape.size() + x.src.seed.len(),
                    e.inspections,
                    pads,
                    x.tape.ops.capacity() * 4
                        + x.tape.starts.capacity() * 4
                        + x.src.seed.capacity(),
                ]) {
                    *r += s;
                }
                x
            });
            items.push(Item {
                t,
                c,
                p,
                supplied,
                crc: b.crc,
                end: None,
            });
            cnt.set(cnt.get() + 1);
        },
        |e| ends.push((cnt.get(), e)),
    );
    assert!(diary.is_empty() && widths.is_empty());
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }
    let clock: usize = items.iter().map(|x| x.supplied.len() * 16).sum();
    eprintln!("D B {baseline} ops {base_ops} extra supplied-count B {clock} mixed header {} x 431 programming common ns {}",std::mem::size_of::<Item>(),tc[3].as_nanos());
    for (i, [pool, ops, pages, b, find, pads, cap]) in cost.into_iter().enumerate() {
        eprintln!("gate {} seed {pool} ops {ops} pages {pages} bytes {b} inspections {find} pads {pads} capacity {cap} programming gate ns {}",gates[i],tc[i].as_nanos());
    }
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..6 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 202612121438u64;
    let mut want = None;
    println!("round\tmode\tworkers\tms\tbytes\tfold\twait_ms\tgroups\tcpu_ticks\tsteal_ticks");
    let rounds: usize = a[3].parse().unwrap();
    for r in 0..=rounds {
        for j in (1..jobs.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            jobs.swap(j, rng as usize % (j + 1));
        }
        for (mode, w, a) in &mut jobs {
            let (ct, st) = tally();
            let start = Instant::now();
            let (n, s, wait, g) = a.run(
                &items,
                *mode,
                true,
                *w,
                if r == 0 { Some(&raw) } else { None },
            );
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            let (ct1, st1) = tally();
            assert_eq!(n, raw.len() * 4);
            assert_eq!((n, s, g), (838800784, 2207528678264994632, 933));
            assert_eq!(*want.get_or_insert((n, s)), (n, s));
            if r > 0 {
                println!(
                    "{r}\t{mode}\t{w}\t{elapsed:.4}\t{n}\t{s}\t{:.4}\t{g}\t{}\t{}",
                    wait.as_secs_f64() * 1000.,
                    ct1 - ct,
                    st1 - st
                );
            }
        }
    }
}

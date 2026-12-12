#![forbid(unsafe_code)]
#![allow(unused_imports, dead_code)]
mod erase;
mod lap;
mod order;
mod splices;
#[path = "../../target/dual/tour.rs"]
mod tour;
use mibz2::{Kernels, Rename, Supply, View};
use std::time::Instant;
include!("fold.rs");
fn short(t: &View, m: usize, tmp: &mut Vec<u32>, out: &mut Vec<u8>) {
    tmp.clear();
    out.clear();
    let mut x = t.mark;
    let mask = (1 << t.bits) - 1;
    loop {
        let e = t.edges[x as usize];
        tmp.push(e >> t.bits);
        x = e & mask;
        assert!(tmp.len() <= m);
        if x == t.mark {
            break;
        }
    }
    'all: loop {
        for &id in tmp.iter().rev() {
            let w = t.word(id as usize);
            assert!(!w.is_empty());
            out.extend_from_slice(w);
            if out.len() >= t.n {
                break 'all;
            }
        }
    }
    out.truncate(t.n);
}
#[derive(Default)]
struct Bench {
    s: Supply,
    names: Rename,
    normal: order::Segments,
    dual: tour::Segments,
    codes: Vec<u32>,
    lap: Vec<u8>,
    out: Vec<u8>,
    direct: Supply,
}
impl Bench {
    #[cfg(test)]
    fn check<const K: u32>(&mut self, l: &[u8], p: usize) -> usize {
        self.direct.arbitrary(l, p as u32, 16);
        let reference = self.direct.walk();
        if let Some((m, cuts)) = self.s.reverse_test::<K>(&mut self.names, l, p as u32) {
            let before = self.s.view().edges.to_vec();
            let ordered = self.dual.build(&mut self.s, m, cuts);
            assert_eq!(before, self.s.view().edges);
            short(&self.s.view(), m, &mut self.codes, &mut self.lap);
            assert_eq!(reference, self.lap);
            if ordered {
                let okay = self.dual.direct(&self.s.view(), &mut self.lap);
                // A full retained cycle may omit a closed thick component.
                // In this case the packed tour lacks a full n bytes.
                if okay {
                    assert_eq!(reference, self.lap);
                } else {
                    assert!(self.lap.len() < l.len());
                }
            }
            usize::from(ordered)
        } else {
            0
        }
    }
    fn run(&mut self, round: usize, mode: usize, data: &[u8], raw: &[u8]) -> u64 {
        let mut times = [0u128; 9];
        let k = Kernels::detect();
        let mut stat = [0usize; 9];
        let mut total = 0;
        let mut sum = 0;
        let combined = std::cell::Cell::new(0u32);
        let start = Instant::now();
        let mut now = start;
        let mut split = |i: usize, times: &mut [u128; 9]| {
            let then = Instant::now();
            times[i] += (then - now).as_nanos();
            now = then;
        };
        lap::scan(
            data,
            |b| {
                split(0, &mut times);
                self.s.front(b, k);
                split(1, &mut times);
                let p = b.orig_ptr;
                let dual = match mode {
                    0 => None,
                    1 => self.s.reverse::<0>(&mut self.names, p),
                    2 => self.s.reverse::<64>(&mut self.names, p),
                    3 => self.s.reverse::<128>(&mut self.names, p),
                    4 => self.s.reverse::<256>(&mut self.names, p),
                    5 => self.s.reverse::<512>(&mut self.names, p),
                    _ => unreachable!(),
                };
                let m = if let Some((m, _)) = dual {
                    m
                } else {
                    self.s.construct(p, 16);
                    if mode != 0 {
                        stat[5] += 1;
                    }
                    self.s.view().edges.len()
                };
                split(2, &mut times);
                let [ind, wire] = self.s.price();
                times[2] -= ind + wire;
                times[3] += ind;
                times[4] += wire;
                stat[0] += 1;
                stat[1] += m;
                let v = self.s.view();
                stat[6] = stat[6].max(v.edges.len() * 4);
                let ordered = if let Some((_, cuts)) = dual {
                    let z = self.dual.build(&mut self.s, m, cuts);
                    stat[3] += self.dual.advances;
                    z
                } else {
                    let z = self.normal.build(&mut self.s);
                    stat[3] += self.normal.advances;
                    z
                };
                if ordered {
                    stat[2] += m;
                }
                split(5, &mut times);
                let t = self.s.view();
                let ok = ordered
                    && if dual.is_some() {
                        self.dual.direct(&t, &mut self.lap)
                    } else {
                        self.normal.direct(&t, &mut self.lap)
                    };
                let bytes = if ok {
                    &self.lap[..]
                } else if dual.is_some() {
                    if m >= 96 {
                        stat[4] += m;
                    }
                    short(&t, m, &mut self.codes, &mut self.lap);
                    &self.lap[..]
                } else {
                    self.s.walk()
                };
                split(6, &mut times);
                if round == 0 {
                    self.direct.front(b, k);
                    self.direct.construct(p, 16);
                    assert!(bytes == self.direct.walk());
                }
                self.out.clear();
                mibz2::rle::unrle(bytes, &mut self.out, k).unwrap();
                split(7, &mut times);
                let crc = mibz2::crc::crc32(&self.out, k);
                assert_eq!(crc, b.crc);
                combined.set(combined.get().rotate_left(1) ^ crc);
                if round == 0 {
                    assert!(self.out == raw[total..total + self.out.len()]);
                }
                sum = fold(sum, std::hint::black_box(&self.out));
                total += self.out.len();
                split(8, &mut times);
            },
            |e| assert_eq!(combined.replace(0), e),
        );
        let ms = start.elapsed().as_secs_f64() * 1e3;
        assert_eq!(total, raw.len());
        if round > 0 {
            let (live, alloc) = self.names.bytes();
            stat[7] = live;
            stat[8] = alloc;
            print!("{round}\t{mode}\t{ms:.4}");
            for a in times {
                print!("\t{:.4}", a as f64 * 1e-6);
            }
            for q in stat {
                print!("\t{q}");
            }
            println!("\t{total}\t{sum}");
        } else {
            eprintln!("mode {mode} {stat:?} names {:?}", self.names.bytes());
        }
        sum
    }
}
#[test]
fn reverse_short() {
    let mut b = Bench::default();
    for n in 1..=11 {
        for mask in 0..(1 << n) {
            let l: Vec<_> = (0..n)
                .map(|i| if mask >> i & 1 == 0 { 0 } else { 255 })
                .collect();
            for p in 0..n {
                b.check::<0>(&l, p);
                b.check::<64>(&l, p);
            }
        }
    }
}
#[test]
fn reverse_stop() {
    let mut b = Bench::default();
    let mut x = 67243u64;
    let mut hits = 0;
    for n in [95, 96, 97, 101, 127, 128, 257, 513, 2051, 4096, 16384] {
        for _ in 0..5 {
            for q in 0..5 {
                let l: Vec<_> = (0..n)
                    .map(|i| {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        match q {
                            0 => {
                                if i == 0 {
                                    1
                                } else {
                                    0
                                }
                            }
                            1 => x as u8,
                            2 => i as u8 % 2,
                            3 => (i / 17) as u8,
                            _ => u8::from(i > n / 2),
                        }
                    })
                    .collect();
                for p in [0, 1, n / 2, n - 1] {
                    hits += b.check::<0>(&l, p);
                    hits += b.check::<64>(&l, p);
                    hits += b.check::<128>(&l, p);
                    hits += b.check::<256>(&l, p);
                    hits += b.check::<512>(&l, p);
                }
            }
        }
    }
    assert!(hits > 0);
    eprintln!("successful sentinel cycles {hits}");
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let mut jobs: Vec<_> = (0..6).map(|mode| (mode, Bench::default())).collect();
    let mut rng = 9912122026u64;
    let mut want = None;
    println!("round\tmode\tms\tscan\tfront\tfirst\tinduce\twire\torder\tproduce\tfinish\tcrc_fold\tblocks\tm\tordered\tadvances\tshort_m\tdeclines\tmax_edge_bytes\tresident\tallocated\tbytes\tfold");
    for r in 0..=a[3].parse::<usize>().unwrap() {
        for i in (1..jobs.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            jobs.swap(i, rng as usize % (i + 1));
        }
        for (mode, b) in &mut jobs {
            let x = b.run(r, *mode, &data, &raw);
            assert_eq!(*want.get_or_insert(x), x);
        }
    }
}

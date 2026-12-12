#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cursor;
mod keep;
mod lap;
mod lengths;
mod tape;
use cursor::Cursor;
use lengths::*;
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
    b: Book,
    f: [Vec<u32>; 2],
    layers: [Schedule; 4],
    crc: u32,
    end: Option<u32>,
}
fn prepare(data: &[u8], mut s: &[u8]) -> Vec<Item> {
    let mut items = vec![];
    let mut ends = vec![];
    let count = std::cell::Cell::new(0);
    let mut nanos = [0u128; 8];
    let mut bytes = [0usize; 8];
    let mut held = [0usize; 8];
    lap::scan(
        data,
        |blk| {
            let l = lap::Lap::new(blk);
            let mut t = Tape::from(&l, 2, blk.crc);
            let mut c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            t.pool.shrink_to_fit();
            t.ops.shrink_to_fit();
            c.stops.shrink_to_fit();
            let now = Instant::now();
            let b = Book::load(&mut s, items.len());
            nanos[0] += now.elapsed().as_nanos();
            assert_eq!(b.raw, t.n);
            let now = Instant::now();
            let forms = b.forms();
            nanos[1] += now.elapsed().as_nanos();
            let f = std::array::from_fn(|k| {
                let now = Instant::now();
                let mut q = forms.fresh(32 >> k);
                q.shrink_to_fit();
                nanos[2 + k] += now.elapsed().as_nanos();
                q
            });
            let layers: [Schedule; 4] = std::array::from_fn(|k| {
                let now = Instant::now();
                let q = Schedule::from(&forms, Width::ALL[k]);
                nanos[4 + k] += now.elapsed().as_nanos();
                q
            });
            bytes[0] += t.ops.len() * 4 + t.pool.len() + c.stops.len() * 8;
            bytes[1] += b.bytes();
            held[0] += t.ops.capacity() * 4 + t.pool.capacity() + c.stops.capacity() * 8;
            held[1] += b.literal.capacity() + 4 * b.code.capacity() + 4;
            for k in 0..2 {
                bytes[2 + k] += 4 * f[k].len() + b.literal.len() + 4;
                held[2 + k] += 4 * f[k].capacity() + b.literal.capacity() + 4;
            }
            for k in 0..4 {
                bytes[4 + k] += layers[k].bytes();
                held[4 + k] += layers[k].ops.capacity() * 8 + layers[k].stop.capacity() * 4;
            }
            items.push(Item {
                t,
                c,
                b,
                f,
                layers,
                crc: blk.crc,
                end: None,
            });
            count.set(count.get() + 1)
        },
        |z| ends.push((count.get(), z)),
    );
    assert!(s.is_empty());
    for (n, z) in ends {
        items[n - 1].end = Some(z)
    }
    eprintln!("x1 ns reverse/load parse fresh32 fresh16 all dyadic hybrid few {nanos:?}");
    eprintln!("x1 Dkeep Book fresh32 fresh16 all dyadic hybrid few bytes {bytes:?} capacity {held:?} shared header {} B per block",std::mem::size_of::<Item>());
    assert_eq!(bytes[0], 75291579);
    assert_eq!(bytes[1], 33386139);
    assert_eq!(bytes[2] + bytes[5], 46264235);
    assert_eq!(bytes[3] + bytes[5], 48525511);
    let n = items.len();
    for _ in 1..4 {
        items.extend_from_within(..n)
    }
    items
}
#[inline(never)]
fn chronology(b: &Book, buf: &mut [u8]) {
    let mut k = 0;
    let mut left = b.size;
    let mut seed = b.literal.len();
    while k < b.code.len() {
        let v = b.code[k];
        k += 1;
        let mut n = (v & 63) as usize;
        let mut gap = (v >> 6 & 63) as usize;
        if n == 0 {
            if gap == 0 {
                let x = b.code[k];
                k += 1;
                n = (x & 65535) as usize;
                gap = (x >> 16) as usize
            } else {
                gap = b.code[k] as usize;
                n = b.code[k + 1] as usize;
                k += 2
            }
        }
        let src = b.size - (v >> 12) as usize;
        n += 8;
        buf[left - gap..left].copy_from_slice(&b.literal[seed - gap..seed]);
        seed -= gap;
        left -= gap;
        left -= n;
        buf.copy_within(src - n..src, left);
    }
    assert_eq!(seed, left + GUARD);
    buf[..left].copy_from_slice(&b.literal[GUARD..seed]);
}
#[inline(never)]
fn spread<const W: usize>(gaps: &[u32], seed: &[u8], buf: &mut [u8]) {
    let mut f = seed.len();
    for &op in gaps {
        let end = GUARD + (op >> 6) as usize;
        buf[end - W..end].copy_from_slice(&seed[f - W..f]);
        f -= (op & 63) as usize;
    }
    assert_eq!(f, GUARD);
}
#[inline(always)]
fn fixed<const L: usize, const R: usize>(v: &mut [u8], ops: &[u64]) {
    for &op in ops {
        let r = Request::unpack(op);
        v.copy_within(r.src..r.src + L, r.dst);
        v.copy_within(r.src + r.n - R..r.src + r.n, r.dst + r.n - R);
    }
}
#[inline(never)]
fn ordered<const M: usize>(buf: &mut [u8], p: &Schedule) {
    let mut prior = 0;
    macro_rules! group {
        ($j:literal,$a:literal,$b:literal) => {{
            let end = p.stop[$j] as usize;
            fixed::<$a, $b>(buf, &p.ops[prior..end]);
            prior = end;
        }};
    }
    if M != 0 {
        group!(0, 8, 8);
        group!(1, 16, 16);
        group!(2, 32, 32);
        if M == 1 {
            group!(3, 64, 64);
            group!(4, 128, 128);
            group!(5, 256, 256);
        }
        if M == 2 {
            group!(3, 64, 32);
            group!(4, 96, 32);
            group!(5, 128, 32);
        }
    }
    for &op in &p.ops[prior..] {
        let r = Request::unpack(op);
        buf.copy_within(r.src..r.src + r.n, r.dst);
    }
}
#[derive(Default)]
struct Window(Vec<u8>);
impl std::ops::Index<std::ops::Range<usize>> for Window {
    type Output = [u8];
    fn index(&self, r: std::ops::Range<usize>) -> &[u8] {
        &self.0[GUARD + r.start..GUARD + r.end]
    }
}
#[derive(Default)]
struct Scratch;
#[derive(Default)]
struct Loan {
    out: Window,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, _tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        let out = &mut self.out.0;
        let mut from = GUARD;
        for e in batch {
            let stop = from + e.b.size;
            if mode == 0 {
                assert_eq!(keep::retained(&e.t, &e.c, out, from), stop);
            } else {
                if out.len() < stop {
                    out.resize(stop, 0)
                }
                if matches!(mode, 1 | 8) {
                    chronology(&e.b, &mut out[from..stop]);
                } else {
                    let region = &mut out[from - GUARD..stop];
                    let old: [u8; GUARD] = region[..GUARD].try_into().unwrap();
                    if matches!(mode, 6 | 7) {
                        spread::<16>(&e.f[1], &e.b.literal, region);
                    } else {
                        spread::<32>(&e.f[0], &e.b.literal, region);
                    }
                    region[..GUARD].copy_from_slice(&old);
                    let dest = &mut region[GUARD..];
                    match mode {
                        2 => ordered::<0>(dest, &e.layers[0]),
                        3 | 6 | 9 => ordered::<1>(dest, &e.layers[1]),
                        4 | 7 | 10 => ordered::<2>(dest, &e.layers[2]),
                        5 => ordered::<3>(dest, &e.layers[3]),
                        _ => unreachable!(),
                    }
                }
            }
            if mode < 8 {
                assert_eq!(mibz2::crc::crc32(&out[from..stop], k), e.crc);
            }
            self.ends.push(stop - GUARD);
            from = stop;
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
    let items = prepare(&data, &std::fs::read(&a[4]).unwrap());
    for mode in [1, 3, 4] {
        let (n, f, _, _) = Arena::new(3).run(&items, mode, true, 3, Some(&raw));
        assert_eq!((n, f), (838800784, 2207528678264994632));
    }
    let mut jobs = vec![];
    for mode in 0usize..11 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 202612121834u64;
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

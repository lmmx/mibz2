// Trusted projection and full block observations only. No new parser.
#![forbid(unsafe_code)]
#![allow(dead_code)]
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
fn take(s: &mut &[u8]) -> u32 {
    let (a, b) = s.split_at(4);
    *s = b;
    u32::from_le_bytes(a.try_into().unwrap())
}
fn long(s: &mut &[u8]) -> u64 {
    let (a, b) = s.split_at(8);
    *s = b;
    u64::from_le_bytes(a.try_into().unwrap())
}
#[derive(Clone)]
struct Guard {
    at: u32,
    lo: u64,
    hi: u64,
}
impl Guard {
    fn from_word(&self, word: u64) -> Option<u32> {
        let n = self.at >> 26;
        let v = (word >> ((self.at >> 20) & 63)) & ((1 << n) - 1);
        let value = (v == self.hi) as u32;
        if (value != 0) | (v == self.lo) {
            Some(value)
        } else {
            None
        }
    }
    fn word(&self, src: &[u8]) -> u64 {
        let a = (self.at & 0xfffff) as usize;
        u64::from_be_bytes(src[a..a + 8].try_into().unwrap())
    }
    fn pick(&self, src: &[u8]) -> u32 {
        self.from_word(self.word(src))
            .expect("outside granted fibre")
    }
    fn test(&self, src: &[u8]) {
        let x = self.word(src);
        let v = self.from_word(x).unwrap();
        let w = self.at >> 26;
        let shift = (self.at >> 20) & 63;
        let d = self.hi ^ self.lo;
        assert_ne!(d, 0);
        for k in 0..w {
            let bit = 1u64 << k;
            let expect = (bit == d).then_some(v ^ 1);
            assert_eq!(self.from_word(x ^ (bit << shift)), expect);
        }
        assert_eq!(self.from_word(x ^ (d << shift)), Some(v ^ 1));
    }
}
#[derive(Clone)]
struct Open {
    t: Tape,
    c: Cursor,
    ends: Vec<(u32, u32)>,
    pivot: usize,
    proof: Vec<Guard>,
    probe: Vec<u32>,
    side: [u32; 3],
    payload: Vec<u8>,
}
impl Open {
    fn load(s: &mut &[u8], index: usize, src: &[u8]) -> Self {
        assert_eq!(take(s) as usize, index);
        let n = take(s) as usize;
        let p = take(s) as usize;
        let (data, rest) = s.split_at(p);
        *s = rest;
        let t = Tape {
            n,
            pool: data.to_vec(),
            ops: (0..take(s)).map(|_| take(s)).collect(),
            ..Tape::default()
        };
        let c = Cursor {
            stops: (0..take(s)).map(|_| (take(s), take(s))).collect(),
        };
        let pivot = take(s) as usize;
        let ends: Vec<_> = (0..take(s)).map(|_| (take(s), take(s))).collect();
        let a = take(s) as usize;
        let b = take(s) as usize;
        let k = take(s);
        assert!(k == 0 || k == 96);
        assert_eq!(ends.len(), 2 + 2 * k as usize);
        let mut payload = Vec::with_capacity(b - a + 7);
        payload.extend_from_slice(&src[a..b]);
        payload.resize(payload.capacity(), 0);
        let mut proof = Vec::with_capacity(k as usize);
        let mut probe = Vec::with_capacity(k as usize);
        let mut side = [0; 3];
        for j in 0..k as usize {
            let g = Guard {
                at: take(s),
                lo: long(s),
                hi: long(s),
            };
            g.test(&payload);
            side[j / 32] |= g.pick(&payload) << (j & 31);
            proof.push(g);
            probe.push(take(s));
        }
        let v = Self {
            t,
            c,
            ends,
            pivot,
            proof,
            probe,
            side,
            payload,
        };
        for j in 0..k as usize {
            assert_eq!(v.get::<1>(j), v.get::<2>(j));
            assert_eq!(v.get::<2>(j), v.get::<3>(j));
        }
        v
    }
    #[inline(always)]
    fn get<const M: usize>(&self, k: usize) -> u32 {
        if M == 1 {
            return self.side[k / 32] >> (k & 31) & 1;
        }
        if M == 2 {
            let code = self.probe[k];
            let j = (code >> 1) as usize;
            return (u32::from(self.payload[j >> 3]) >> (7 - (j & 7)) ^ code) & 1;
        }
        self.proof[k].pick(&self.payload)
    }
    #[inline]
    fn write<const M: usize>(&self, buf: &mut Vec<u8>, from: usize) -> usize {
        let mut need = from + self.t.n + 32;
        if buf.len() < need {
            buf.resize(need, 0)
        }
        let mut x = from;
        let mut j = self.pivot;
        let mut left = self.ends.len() - 1;
        loop {
            let (start, prev) = self.ends[j];
            let (stop, after) = self.ends[j + 1];
            let mut i = start as usize;
            for &(op, pos) in &self.c.stops[(prev >> 10) as usize..(after >> 10) as usize] {
                x = send(&self.t.ops[i..op as usize], &self.t.pool, buf, x);
                let v = buf[x - 1];
                let count = self.t.pool[pos as usize] as usize;
                need = need - 1 + count;
                if buf.len() < need {
                    buf.resize(need, 0)
                }
                buf[x..x + count].fill(v);
                x += count;
                i = op as usize;
            }
            x = send(&self.t.ops[i..stop as usize], &self.t.pool, buf, x);
            assert_ne!(left, 0);
            left -= 1;
            let s = (after & 1023) as usize;
            if s == 0 {
                break;
            }
            let k = s - 1;
            let q = k ^ self.get::<M>(k >> 1) as usize;
            j = q + usize::from(q >= self.pivot);
        }
        assert_eq!(left, 0);
        assert_eq!(x + 32, need);
        x
    }
}
#[inline]
fn send(ops: &[u32], pool: &[u8], buf: &mut [u8], mut pos: usize) -> usize {
    for &op in ops {
        let p = (op >> 6) as usize;
        buf[pos..pos + 32].copy_from_slice(&pool[p..p + 32]);
        pos += (op & 63) as usize;
    }
    pos
}
#[cfg(crossing)]
include!("cross.rs");
#[cfg(displace)]
include!("displace.rs");
#[cfg(crossing)]
const MODES: usize = 9;
#[cfg(not(any(crossing, displace)))]
const MODES: usize = 4;
#[derive(Clone)]
struct Item {
    t: Tape,
    c: Cursor,
    s: Open,
    #[cfg(displace)]
    mass: Mass,
    #[cfg(crossing)]
    programs: [Plan; 4],
    crc: u32,
    end: Option<u32>,
}
fn prepare(data: &[u8], mut programs: &[u8]) -> Vec<Item> {
    let mut items = vec![];
    let mut ends = vec![];
    let count = std::cell::Cell::new(0);
    lap::scan(
        data,
        |b| {
            let l = lap::Lap::new(b);
            let mut t = Tape::from(&l, 2, b.crc);
            let mut c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));
            t.pool.shrink_to_fit();
            t.ops.shrink_to_fit();
            c.stops.shrink_to_fit();
            let s = Open::load(&mut programs, items.len(), data);
            assert_eq!(s.t.n, t.n);
            assert_eq!(s.c.stops.len(), c.stops.len());
            items.push(Item {
                #[cfg(displace)]
                mass: Mass::measure(&s),
                #[cfg(crossing)]
                programs: Plan::four(&s, &t),
                t,
                c,
                s,
                crc: b.crc,
                end: None,
            });
            count.set(count.get() + 1)
        },
        |v| ends.push((count.get(), v)),
    );
    for (n, v) in ends {
        items[n - 1].end = Some(v)
    }
    assert!(programs.is_empty());
    let mut size = [0; 6];
    for i in &items {
        let s = &i.s;
        for (a, z) in size.iter_mut().zip([
            i.t.pool.capacity() + 4 * i.t.ops.capacity() + 8 * i.c.stops.capacity(),
            s.t.pool.capacity() + 4 * s.t.ops.capacity() + 8 * s.c.stops.capacity(),
            s.ends.capacity() * 8,
            s.payload.capacity(),
            s.probe.capacity() * 4,
            s.proof.capacity() * std::mem::size_of::<Guard>(),
        ]) {
            *a += z
        }
    }
    eprintln!(
        "x1 caps Dkeep, open, ends, payload, probes, guard {:?} mixed header {} × {}",
        size,
        std::mem::size_of::<Item>(),
        items.len()
    );
    let n = items.len();
    for _ in 1..4 {
        items.extend_from_within(..n)
    }
    items
}
#[cfg(not(displace))]
#[derive(Default)]
struct Scratch;
#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
impl Loan {
    fn render(&mut self, batch: &[Item], mode: usize, _tmp: &mut Scratch, k: Kernels) {
        self.ends.clear();
        let mut from = 0;
        for e in batch {
            let out = &mut self.out;
            let stop = match mode {
                0 => keep::retained(&e.t, &e.c, out, from),
                1 => e.s.write::<1>(out, from),
                #[cfg(not(any(crossing, displace)))]
                2 => e.s.write::<2>(out, from),
                #[cfg(not(any(crossing, displace)))]
                3 => e.s.write::<3>(out, from),
                #[cfg(crossing)]
                2 => e.s.write::<3>(out, from),
                #[cfg(crossing)]
                3..=6 => e.programs[mode - 3].run(out, from),
                #[cfg(crossing)]
                7..=8 => {
                    let p = &e.programs[mode - 5];
                    keep::retained(&p.t, &p.c, out, from)
                }
                #[cfg(displace)]
                2 => e.s.write::<3>(out, from),
                #[cfg(displace)]
                3 => _tmp.run::<1, false>(&e.s, &e.mass, out, from),
                #[cfg(displace)]
                4 => _tmp.run::<1, true>(&e.s, &e.mass, out, from),
                #[cfg(displace)]
                5 => _tmp.run::<3, false>(&e.s, &e.mass, out, from),
                #[cfg(displace)]
                6 => _tmp.run::<3, true>(&e.s, &e.mass, out, from),
                _ => unreachable!(),
            };
            assert_eq!(mibz2::crc::crc32(&out[from..stop], k), e.crc);
            self.ends.push(stop);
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
    let books = std::fs::read(&a[4]).unwrap();
    {
        let alt = prepare(&std::fs::read(&a[5]).unwrap(), &books);
        let decoded = std::fs::read(&a[6]).unwrap();
        for mode in 0..MODES {
            let (n, s, _, g) = Arena::new(3).run(&alt, mode, true, 3, Some(&decoded));
            assert_eq!((n, s, g), (838800784, 12245547841548739912u64, 933));
        }
        eprintln!("all {MODES} alternative preflights verified, fold 12245547841548739912");
    }
    let items = prepare(&data, &books);
    let mut jobs = vec![];
    for mode in 0usize..MODES {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = if cfg!(displace) {
        202612121801u64
    } else if cfg!(crossing) {
        202612121758u64
    } else {
        202612121753u64
    };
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

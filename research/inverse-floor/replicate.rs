#![forbid(unsafe_code)]
#![allow(dead_code)]
mod alarm_clock;
mod cursor;
mod erase;
mod lap;
mod local_program;
mod suspect;
mod tape;
use cursor::Cursor;
use local_program::layout::Layout;
use local_program::{Linear, Program, Scratch};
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
    layouts: [Layout; 4],
    f: Linear,
    crc: u32,
    end: Option<u32>,
}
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
            if mode == 0 {
                e.c.direct_into(&e.t, &mut self.out, from);
            } else {
                let s = &e.layouts[mode.saturating_sub(2) / 2];
                if s.p.ring() {
                    s.p.rotate(&mut tmp.aux);
                    self.out.truncate(from);
                    mibz2::rle::unrle(&tmp.aux, &mut self.out, k).unwrap();
                } else if mode == 1 {
                    assert!(alarm_clock::write::<false, true>(
                        &e.f.tape,
                        &e.f.alarms,
                        &mut self.out,
                        from
                    ));
                } else {
                    assert!(s.run(tmp, &mut self.out, from, mode & 1 != 0));
                }
            }
            assert_eq!(mibz2::crc::crc32(&self.out[from..], k), e.crc);
            from = self.out.len();
            self.ends.push(from);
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
    let source = std::fs::read(&a[4]).unwrap();
    let mut pf = source.as_slice();
    let (mut items, mut ends) = (vec![], vec![]);
    let cnt = std::cell::Cell::new(0);

    let mut elapsed = [Duration::ZERO; 4];
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let mut t = Tape::from(&l, 2, b.crc);
            let c = Cursor::attach(&mut t, &Cursor::classify(&l.bytes));

            drop(Program::parse(&mut pf));
            let p = Program::parse(&mut pf);
            let f = p.linear(&l.bytes);
            let layouts = std::array::from_fn(|i| {
                let t = Instant::now();
                let u = Layout::new(&p, i & 1 != 0, i & 2 != 0);
                elapsed[i] += t.elapsed();
                u
            });
            items.push(Item {
                t,
                c,
                f,
                layouts,
                crc: b.crc,
                end: None,
            });
            cnt.set(cnt.get() + 1);
        },
        |e| ends.push((cnt.get(), e)),
    );
    assert!(pf.is_empty());
    drop(source);
    for (n, e) in ends {
        items[n - 1].end = Some(e);
    }

    eprintln!(
        "layout preparation (including copies, building queue) {elapsed:?}, header {} x 431",
        std::mem::size_of::<Item>()
    );
    let len = items.len();
    for _ in 1..4 {
        items.extend_from_within(..len);
    }
    let mut jobs = vec![];
    for mode in 0usize..10 {
        for w in [0, 3] {
            jobs.push((mode, w, Arena::new(w)));
        }
    }
    let mut rng = 2026121207u64;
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

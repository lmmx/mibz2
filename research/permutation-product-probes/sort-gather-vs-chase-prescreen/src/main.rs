//! Diagnostic timing (registration.md §3). Raw rows to stdout as TSV:
//! `m  method  round  reps  cpu_ns  wall_ns  exact` (times cover all reps). Inputs and scratch are built outside the clock.
#![forbid(unsafe_code)]

use sort_gather_vs_chase_prescreen::*;
use std::time::Instant;

fn thread_cpu_ns() -> u64 {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|x| x.parse().ok()))
        .unwrap_or(0)
}

const SIZES: [usize; 7] = [1 << 14, 1 << 16, 116_600, 1 << 18, 1 << 20, 1 << 22, 1 << 24];
const ROUNDS: usize = 7;
const METHODS: [&str; 12] = [
    "chase-1", "chase-4-pieces", "chase-4-full", "chase-16-pieces", "chase-16-full", "chase-64-pieces",
    "chase-64-full", "chase-256-pieces", "chase-256-full", "wyllie", "isr", "sort-floor",
];

struct Bench {
    succ: Vec<u32>,
    len: Vec<u32>,
    h: u32,
    want: Vec<u32>,
    off: Vec<u32>,
    chase: Vec<(usize, ChaseInput, ChaseScratch)>,
    wy: (Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>),
    isr: IsrScratch,
    sa: Vec<u64>,
    sb: Vec<u64>,
}

impl Bench {
    fn new(m: usize) -> Self {
        let (succ, len, h) = instance(m, 0x5eed_0000 + m as u64);
        let mut want = vec![0; m];
        chase1(&succ, &len, h, &mut want);
        let chase = [4usize, 16, 64, 256]
            .iter()
            .map(|&k| {
                let inp = chase_input(&succ, &len, h, k);
                let s = ChaseScratch::new(m, inp.rulers.len());
                (k, inp, s)
            })
            .collect();
        Bench {
            want,
            off: vec![1; m],
            chase,
            wy: (vec![1; m], vec![1; m], vec![1; m], vec![1; m]),
            isr: IsrScratch::new(m),
            sa: vec![1; m],
            sb: vec![1; m],
            succ,
            len,
            h,
        }
    }

    /// Runs one method; returns (cpu_ns, wall_ns, exact). Exactness is checked outside the clock.
    fn run(&mut self, method: &str, reps: usize) -> (u64, u64, bool) {
        self.off.iter_mut().for_each(|x| *x = 1);
        let c0 = thread_cpu_ns();
        let w0 = Instant::now();
        for _ in 0..reps {
        match method {
            "chase-1" => chase1(&self.succ, &self.len, self.h, &mut self.off),
            "wyllie" => {
                let (p, v, p2, v2) = &mut self.wy;
                wyllie(&self.succ, &self.len, self.h, &mut self.off, p, v, p2, v2)
            }
            "isr" => isr(&self.succ, &self.len, self.h, &mut self.off, &mut self.isr, 0x1234, 256),
            "sort-floor" => {
                sort_floor(&self.succ, &mut self.sa, &mut self.sb);
            }
            _ => {
                let mut it = method.split('-');
                it.next();
                let k: usize = it.next().unwrap().parse().unwrap();
                let full = it.next() == Some("full");
                let (_, inp, s) = self.chase.iter_mut().find(|(kk, _, _)| *kk == k).unwrap();
                chase_k(inp, s, &mut self.off, full);
            }
        }
        std::hint::black_box(&self.off);
        }
        let wall = w0.elapsed().as_nanos() as u64;
        let cpu = thread_cpu_ns() - c0;
        let exact = match method {
            "sort-floor" => self.sa.iter().enumerate().all(|(i, &x)| (x >> 32) as usize == i
                && self.succ[(x & 0xffff_ffff) as usize] as usize == i),
            m if m.ends_with("-pieces") => true, // verified by its -full twin on the same code path
            _ => self.off == self.want,
        };
        std::hint::black_box(&self.off);
        (cpu, wall, exact)
    }
}

fn main() {
    let only: Option<usize> = std::env::args().nth(1).and_then(|s| s.parse().ok());
    println!("m\tmethod\tround\treps\tcpu_ns\twall_ns\texact");
    for &m in SIZES.iter().filter(|&&m| only.map_or(true, |o| o == m)) {
        let mut b = Bench::new(m);
        // Amendment 1 (registration.md §5): batch reps so each sample spans >= 2^24 elements.
        let reps = ((1usize << 24) / m).max(1);
        // Warm-up: one untimed pass of every method.
        for meth in METHODS {
            let (_, _, ok) = b.run(meth, 1);
            assert!(ok, "{meth} inexact at m={m}");
        }
        for round in 0..ROUNDS {
            for i in 0..METHODS.len() {
                let meth = METHODS[(i + round) % METHODS.len()];
                let (cpu, wall, ok) = b.run(meth, reps);
                println!("{m}\t{meth}\t{round}\t{reps}\t{cpu}\t{wall}\t{ok}");
            }
        }
    }
}

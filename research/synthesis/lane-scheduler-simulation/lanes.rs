//! T3 of docs/journal/2026-12-08-routing-and-spelling: an L-lane scheduler for one-cell
//! right-handed Rauzy steps, simulated on every Wikidata block of at least 65,536 rows.
//!
//! The geometry is MONODROMY 7's "cartesian" simulator
//! (docs/journal/monodromy/2026-11-15-width-orders/free_closure.rs.txt): letters in fixed row
//! coordinates, rows never renumbered, a step at any coincidence (a row where the top interval
//! of A and the image of B != A both end). A step is free ("reducing") when it is an equal
//! step or its loser lands on a boundary of the other tiling; otherwise it is paid. Steps =
//! floor + paid, with floor = r2 - 1.
//!
//! A tick issues up to L steps whose participant letters are pairwise disjoint (disjoint steps
//! commute). Inside a tick the steps are applied in issue order, so two paid-looking steps
//! that share a landing are charged as ChatGPT's batch price says (the second becomes free).
//! Idle slots I = L*T - S; ChatGPT's accounting L*T = (r2 - 1) + U + I.
//!
//! Policies (the paid choice is always the largest ready cell, min(width A, width B)):
//!   g1  global free-first: fill the tick with free steps; pay only at global quiescence
//!       (no free step anywhere), one paid step, then free steps it made ready (shared landings)
//!   g2  free-first, fill: free steps first, then fill the remaining slots with the largest
//!       disjoint paid cells (lanes never idle while any step is ready)
//!   s   lane-local: L row stripes, lane i owns coincidences in stripe i; a lane takes its own
//!       free step, else steals any free step, else pays its own largest cell, else idles
//!   rp  replay: g1 at L = 1 gives a sequence; pack it in order, a tick taking consecutive steps
//!       while their participants are disjoint (same steps, same count)
//!
//! Not built by the crate. To run:
//!   cp THIS examples/lanes_t3.rs
//!   cargo run --release --example lanes_t3 -- corpora/wikidata.bz2 [EVERY] [--check]
//! --check brute-forces global quiescence before every g1 paid step (slow; use EVERY >= 24).
//!   lanes_t3 --small SIGMA MAX   every column over SIGMA letters up to length MAX, with --check

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BinaryHeap;

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Ev {
    a: u32,
    b: u32,
    free: bool,
    cell: u32,
    landing: u32,
}

struct Geo {
    ts: Vec<u32>,
    bs: Vec<u32>,
    lam: Vec<u32>,
    len: Vec<u32>,
    alive: Vec<bool>,
    top_end: Vec<u32>,
    bot_end: Vec<u32>,
    left: usize,
    steps: u64,
    paid: u64,
    fresh: Vec<u32>,
}

impl Geo {
    fn new(lam: &[u32], byte: &[u8], n: usize) -> Geo {
        let r = lam.len();
        let mut cnt = [0u32; 257];
        for (i, &b) in byte.iter().enumerate() {
            cnt[b as usize + 1] += lam[i];
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let mut g = Geo {
            ts: vec![0; r],
            bs: vec![0; r],
            lam: lam.to_vec(),
            len: vec![1; r],
            alive: vec![true; r],
            top_end: vec![NONE; n + 1],
            bot_end: vec![NONE; n + 1],
            left: r,
            steps: 0,
            paid: 0,
            fresh: Vec::new(),
        };
        let mut x = 0u32;
        for i in 0..r {
            g.ts[i] = x;
            x += lam[i];
            g.top_end[x as usize] = i as u32;
            let c = byte[i] as usize;
            g.bs[i] = cnt[c];
            cnt[c] += lam[i];
            g.bot_end[cnt[c] as usize] = i as u32;
        }
        g
    }

    fn eval(&self, c: u32) -> Option<Ev> {
        let (a, b) = (self.top_end[c as usize], self.bot_end[c as usize]);
        if a == NONE || b == NONE || a == b {
            return None;
        }
        let (ai, bi) = (a as usize, b as usize);
        let (la, lb) = (self.lam[ai], self.lam[bi]);
        Some(if la > lb {
            let p = self.bs[ai] + la - lb;
            Ev { a, b, free: self.top_end[p as usize] != NONE, cell: lb, landing: p }
        } else if la < lb {
            let p = self.ts[bi] + lb - la;
            Ev { a, b, free: self.bot_end[p as usize] != NONE, cell: la, landing: p }
        } else {
            Ev { a, b, free: true, cell: la, landing: NONE }
        })
    }

    fn step(&mut self, c: u32) -> Ev {
        let e = self.eval(c).unwrap();
        let (a, b) = (e.a, e.b);
        let (ai, bi) = (a as usize, b as usize);
        let (la, lb) = (self.lam[ai], self.lam[bi]);
        let ln = self.len[ai] + self.len[bi];
        self.steps += 1;
        self.paid += !e.free as u64;
        self.fresh.clear();
        let cu = c as usize;
        if la > lb {
            self.len[bi] = ln;
            self.top_end[cu] = NONE;
            self.bot_end[cu] = NONE;
            self.top_end[(c - lb) as usize] = a;
            let p = self.bs[ai] + la - lb;
            self.lam[ai] = la - lb;
            self.bs[bi] = p;
            self.bot_end[(p + lb) as usize] = b;
            self.bot_end[p as usize] = a;
            self.fresh.extend_from_slice(&[c - lb, p, p + lb]);
        } else if la < lb {
            self.len[ai] = ln;
            self.top_end[cu] = NONE;
            self.bot_end[cu] = NONE;
            self.bot_end[(c - la) as usize] = b;
            let p = self.ts[bi] + lb - la;
            self.lam[bi] = lb - la;
            self.ts[ai] = p;
            self.top_end[(p + la) as usize] = a;
            self.top_end[p as usize] = b;
            self.fresh.extend_from_slice(&[c - la, p, p + la]);
        } else {
            self.len[bi] = ln;
            self.alive[ai] = false;
            self.left -= 1;
            self.top_end[cu] = NONE;
            self.bot_end[cu] = NONE;
            self.bs[bi] = self.bs[ai];
            self.bot_end[(self.bs[ai] + la) as usize] = b;
            self.fresh.extend_from_slice(&[c - la, self.bs[ai] + la]);
        }
        e
    }

    fn any_free(&self) -> bool {
        (0..self.top_end.len() as u32).any(|c| matches!(self.eval(c), Some(e) if e.free))
    }
}

/// The ready sets: per pool a free stack and a paid heap (lazily validated), and the paid
/// coincidences parked on each landing row.
struct Ready {
    pools: usize,
    n: u32,
    free: Vec<Vec<u32>>,
    paid: Vec<BinaryHeap<(u32, u32)>>,
    waiters: Vec<Vec<u32>>,
}

impl Ready {
    fn pool(&self, c: u32) -> usize {
        (c as u64 * self.pools as u64 / (self.n as u64 + 1)) as usize
    }
    fn note(&mut self, g: &Geo, c: u32) {
        if let Some(e) = g.eval(c) {
            let p = self.pool(c);
            if e.free {
                self.free[p].push(c);
            } else {
                self.paid[p].push((e.cell, c));
                self.waiters[e.landing as usize].push(c);
            }
        }
    }
    /// after a step with participants (a, b): re-test the ends of both, the fresh rows and
    /// everything parked on a fresh row
    fn after(&mut self, g: &Geo, e: Ev) {
        for x in [e.a, e.b] {
            let xi = x as usize;
            if g.alive[xi] {
                self.note(g, g.ts[xi] + g.lam[xi]);
                self.note(g, g.bs[xi] + g.lam[xi]);
            }
        }
        for i in 0..g.fresh.len() {
            let f = g.fresh[i];
            self.note(g, f);
            let w = std::mem::take(&mut self.waiters[f as usize]);
            for c in w {
                self.note(g, c);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Policy {
    G1,
    G2,
    S,
}

#[derive(Default, Clone, Copy)]
struct Out {
    steps: u64,
    paid: u64,
    ticks: u64,
    idle: u64,
    initial_free: u64,
    final_len: u32,
    left: usize,
}

struct Sim<'a> {
    g: Geo,
    rd: Ready,
    used: Vec<u64>,
    tick: u64,
    check: bool,
    seq: Option<&'a mut Vec<(u32, u32)>>,
}

impl<'a> Sim<'a> {
    fn issue(&mut self, c: u32) -> Ev {
        let e = self.g.step(c);
        self.used[e.a as usize] = self.tick;
        self.used[e.b as usize] = self.tick;
        if let Some(s) = self.seq.as_mut() {
            s.push((e.a, e.b));
        }
        self.rd.after(&self.g, e);
        e
    }
    fn conflict(&self, e: &Ev) -> bool {
        self.used[e.a as usize] == self.tick || self.used[e.b as usize] == self.tick
    }
    /// pop a valid free step from pool p that is disjoint from this tick's steps
    fn take_free(&mut self, p: usize, deferred: &mut Vec<u32>) -> bool {
        while let Some(c) = self.rd.free[p].pop() {
            match self.g.eval(c) {
                Some(e) if e.free => {
                    if self.conflict(&e) {
                        deferred.push(c);
                    } else {
                        self.issue(c);
                        return true;
                    }
                }
                Some(_) => self.rd.note(&self.g, c),
                None => {}
            }
        }
        false
    }
    /// pop the largest valid paid cell from pool p disjoint from this tick's steps; a step found
    /// free is moved to the free stack and reported as `Err`
    fn take_paid(&mut self, p: usize, deferred: &mut Vec<(u32, u32)>) -> Result<bool, ()> {
        while let Some((k, c)) = self.rd.paid[p].pop() {
            match self.g.eval(c) {
                Some(e) if e.free => {
                    self.rd.free[p].push(c);
                    return Err(());
                }
                Some(e) => {
                    if e.cell != k {
                        self.rd.paid[p].push((e.cell, c));
                    } else if self.conflict(&e) {
                        deferred.push((k, c));
                    } else {
                        self.issue(c);
                        return Ok(true);
                    }
                }
                None => {}
            }
        }
        Ok(false)
    }
}

fn run(lam: &[u32], byte: &[u8], n: usize, policy: Policy, lanes: usize, check: bool, seq: Option<&mut Vec<(u32, u32)>>) -> Out {
    let g = Geo::new(lam, byte, n);
    let pools = if policy == Policy::S { lanes } else { 1 };
    let rd = Ready { pools, n: n as u32, free: vec![Vec::new(); pools], paid: vec![BinaryHeap::new(); pools], waiters: vec![Vec::new(); n + 1] };
    let r = lam.len();
    let mut s = Sim { g, rd, used: vec![0; r], tick: 0, check, seq };
    for c in 0..=n as u32 {
        if s.g.top_end[c as usize] != NONE {
            s.rd.note(&s.g, c);
        }
    }
    let mut out = Out::default();
    let mut seen_paid = false;
    let mut dfree: Vec<u32> = Vec::new();
    let mut dpaid: Vec<(u32, u32)> = Vec::new();
    loop {
        s.tick += 1;
        let before = s.g.steps;
        let mut slots = lanes;
        match policy {
            Policy::G1 | Policy::G2 => {
                let mut paid_this_tick = 0;
                'fill: while slots > 0 {
                    if s.take_free(0, &mut dfree) {
                        slots -= 1;
                        continue;
                    }
                    // no free step disjoint from this tick's steps
                    let quiescent = dfree.is_empty() && s.g.steps == before;
                    let may_pay = match policy {
                        Policy::G1 => quiescent && paid_this_tick == 0,
                        _ => true,
                    };
                    if !may_pay {
                        break;
                    }
                    if policy == Policy::G1 && s.check && s.g.any_free() {
                        panic!("g1 would pay while a free step is ready");
                    }
                    loop {
                        match s.take_paid(0, &mut dpaid) {
                            Ok(true) => {
                                if !seen_paid {
                                    seen_paid = true;
                                    out.initial_free = s.g.steps - 1;
                                }
                                paid_this_tick += 1;
                                slots -= 1;
                                continue 'fill;
                            }
                            Ok(false) => break 'fill,
                            Err(()) => continue 'fill,
                        }
                    }
                }
            }
            Policy::S => {
                for lane in 0..lanes {
                    if s.take_free(lane, &mut dfree) {
                        continue;
                    }
                    let mut done = false;
                    for k in 1..lanes {
                        if s.take_free((lane + k) % lanes, &mut dfree) {
                            done = true;
                            break;
                        }
                    }
                    if done {
                        continue;
                    }
                    loop {
                        match s.take_paid(lane, &mut dpaid) {
                            Ok(true) => {
                                if !seen_paid {
                                    seen_paid = true;
                                    out.initial_free = s.g.steps - 1;
                                }
                                break;
                            }
                            Ok(false) => break,
                            Err(()) => {
                                if s.take_free(lane, &mut dfree) {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
        for c in dfree.drain(..) {
            let p = s.rd.pool(c);
            s.rd.free[p].push(c);
        }
        for (k, c) in dpaid.drain(..) {
            let p = s.rd.pool(c);
            s.rd.paid[p].push((k, c));
        }
        let issued = s.g.steps - before;
        if issued == 0 {
            // a tick with no step: every lane tried every pool's free work and every pool's
            // paid heap was tried by its lane (or the one global pool), so nothing is ready
            break;
        }
        out.ticks += 1;
        out.idle += lanes as u64 - issued;
    }
    if check {
        assert!(!s.g.any_free() && (0..=n as u32).all(|c| s.g.eval(c).is_none()), "stopped with a ready step");
    }
    if !seen_paid {
        out.initial_free = s.g.steps;
    }
    out.steps = s.g.steps;
    out.paid = s.g.paid;
    out.left = s.g.left;
    out.final_len = (0..r).filter(|&i| s.g.alive[i]).map(|i| s.g.len[i]).max().unwrap_or(0);
    out
}

/// in-order packing of a recorded sequence into ticks of up to L disjoint steps
fn replay(seq: &[(u32, u32)], r: usize, lanes: usize) -> (u64, u64) {
    let mut used = vec![0u64; r];
    let (mut tick, mut i, mut idle) = (0u64, 0usize, 0u64);
    while i < seq.len() {
        tick += 1;
        let mut k = 0;
        while k < lanes && i < seq.len() {
            let (a, b) = seq[i];
            if used[a as usize] == tick || used[b as usize] == tick {
                break;
            }
            used[a as usize] = tick;
            used[b as usize] = tick;
            i += 1;
            k += 1;
        }
        idle += (lanes - k) as u64;
    }
    (tick, idle)
}

fn runs(col: &[u8]) -> (Vec<u32>, Vec<u8>) {
    let (mut lam, mut byte) = (Vec::new(), Vec::new());
    let mut x = 0;
    while x < col.len() {
        let mut y = x + 1;
        while y < col.len() && col[y] == col[x] {
            y += 1;
        }
        lam.push((y - x) as u32);
        byte.push(col[x]);
        x = y;
    }
    (lam, byte)
}

/// r2 - 1: interior boundaries of the common refinement of the two tilings
fn floor(lam: &[u32], byte: &[u8], n: usize) -> u64 {
    let mut cut = vec![0u8; n + 1];
    let mut cnt = [0u32; 257];
    for (i, &b) in byte.iter().enumerate() {
        cnt[b as usize + 1] += lam[i];
    }
    for k in 0..256 {
        cnt[k + 1] += cnt[k];
    }
    let mut x = 0u32;
    for i in 0..lam.len() {
        x += lam[i];
        cut[x as usize] |= 1;
        let c = byte[i] as usize;
        cnt[c] += lam[i];
        cut[cnt[c] as usize] |= 2;
    }
    cut[n] = 0;
    cut.iter().filter(|&&v| v != 0).count() as u64
}

const LANES: [usize; 5] = [1, 4, 8, 16, 32];

fn block_line(i: usize, n: usize, lam: &[u32], byte: &[u8], check: bool) -> String {
    let r = lam.len();
    let fl = floor(lam, byte, n);
    let mut parts = vec![format!("\"block\":{i},\"n\":{n},\"r\":{r},\"floor\":{fl}")];
    let mut seq = Vec::new();
    for (name, pol) in [("g1", Policy::G1), ("g2", Policy::G2), ("s", Policy::S)] {
        for &l in &LANES {
            if l == 1 && pol != Policy::G1 {
                continue;
            }
            let o = if pol == Policy::G1 && l == 1 { run(lam, byte, n, pol, l, check, Some(&mut seq)) } else { run(lam, byte, n, pol, l, check, None) };
            assert_eq!(o.steps, fl + o.paid, "steps != floor + paid, block {i} {name} L{l}");
            assert_eq!(o.steps + o.idle, l as u64 * o.ticks);
            parts.push(format!(
                "\"{name}{l}\":{{\"steps\":{},\"paid\":{},\"ticks\":{},\"idle\":{},\"initial_free\":{},\"left\":{},\"final_len\":{}}}",
                o.steps, o.paid, o.ticks, o.idle, o.initial_free, o.left, o.final_len
            ));
        }
    }
    for &l in &LANES[1..] {
        let (t, idle) = replay(&seq, r, l);
        parts.push(format!("\"rp{l}\":{{\"ticks\":{t},\"idle\":{idle}}}"));
    }
    format!("{{{}}}", parts.join(","))
}

/// the column's standard permutation (LF) is one cycle (a primitive text's BWT)
fn one_cycle(col: &[u8]) -> bool {
    let mut idx: Vec<usize> = (0..col.len()).collect();
    idx.sort_by_key(|&i| col[i]);
    let mut lf = vec![0usize; col.len()];
    for (k, &i) in idx.iter().enumerate() {
        lf[i] = k;
    }
    let (mut x, mut len) = (lf[0], 1);
    while x != 0 {
        x = lf[x];
        len += 1;
    }
    len == col.len()
}

fn small(sigma: usize, max: usize) {
    let mut cases = 0u64;
    for n in 2..=max {
        for mut d in 0..sigma.pow(n as u32) {
            let col: Vec<u8> = (0..n)
                .map(|_| {
                    let b = (d % sigma) as u8;
                    d /= sigma;
                    b
                })
                .collect();
            let (lam, byte) = runs(&col);
            if lam.len() < 2 || !one_cycle(&col) {
                continue;
            }
            let fl = floor(&lam, &byte, n);
            for pol in [Policy::G1, Policy::G2, Policy::S] {
                for &l in &LANES {
                    let o = run(&lam, &byte, n, pol, l, true, None);
                    assert_eq!(o.steps, fl + o.paid, "{col:?}");
                    assert_eq!(o.steps + o.idle, l as u64 * o.ticks, "{col:?}");
                    assert!(o.left == 1 && o.final_len as usize == n, "{col:?}: {} letters left", o.left);
                }
            }
            cases += 1;
        }
    }
    eprintln!("small sigma {sigma} up to {max}: {cases} columns, every policy and lane count checked");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "--small" {
        small(args[2].parse().unwrap(), args[3].parse().unwrap());
        return;
    }
    let data = std::fs::read(&args[1]).expect("read");
    let every: usize = args.get(2).map_or(1, |s| s.parse().unwrap());
    let check = args.iter().any(|a| a == "--check");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts) = (Vec::new(), [0u32; 256]);
    let mut syms = Vec::new();
    let mut i = 0;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        if n >= 65536 {
            if i % every == 0 {
                let (lam, byte) = runs(&ll);
                println!("{}", block_line(i, n, &lam, &byte, check));
            }
            i += 1;
        }
        syms = b.syms;
    }
}

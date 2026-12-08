// Adapted from reference.rs; only generic waiter storage and trace/peak reporting differ.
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
            Ev {
                a,
                b,
                free: self.top_end[p as usize] != NONE,
                cell: lb,
                landing: p,
            }
        } else if la < lb {
            let p = self.ts[bi] + lb - la;
            Ev {
                a,
                b,
                free: self.bot_end[p as usize] != NONE,
                cell: la,
                landing: p,
            }
        } else {
            Ev {
                a,
                b,
                free: true,
                cell: la,
                landing: NONE,
            }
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
struct Ready<W: Waiters> {
    pools: usize,
    n: u32,
    free: Vec<Vec<u32>>,
    paid: Vec<BinaryHeap<(u32, u32)>>,
    waiters: W,
}

impl<W: Waiters> Ready<W> {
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
                self.waiters.add(e.landing as usize, c);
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
            let mut w = self.waiters.detach(f as usize);
            while let Some(c) = self.waiters.pop(&mut w) {
                self.note(g, c);
            }
            self.waiters.finish(w);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Policy {
    G1,
    G2,
    S,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
struct Out {
    steps: u64,
    paid: u64,
    ticks: u64,
    idle: u64,
    initial_free: u64,
    final_len: u32,
    left: usize,
}

struct Sim<'a, W: Waiters> {
    g: Geo,
    rd: Ready<W>,
    used: Vec<u64>,
    tick: u64,
    check: bool,
    seq: Option<&'a mut Vec<Trace>>,
}

impl<W: Waiters> Sim<'_, W> {
    fn issue(&mut self, c: u32) -> Ev {
        let e = self.g.step(c);
        self.used[e.a as usize] = self.tick;
        self.used[e.b as usize] = self.tick;
        if let Some(s) = self.seq.as_mut() {
            s.push((c, e.a, e.b, self.tick, e.free));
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

fn run<W: Waiters>(
    lam: &[u32],
    byte: &[u8],
    n: usize,
    policy: Policy,
    lanes: usize,
    check: bool,
    seq: Option<&mut Vec<Trace>>,
) -> (Out, usize) {
    let g = Geo::new(lam, byte, n);
    let pools = if policy == Policy::S { lanes } else { 1 };
    let rd = Ready {
        pools,
        n: n as u32,
        free: vec![Vec::new(); pools],
        paid: vec![BinaryHeap::new(); pools],
        waiters: W::new(n + 1),
    };
    let r = lam.len();
    let mut s = Sim {
        g,
        rd,
        used: vec![0; r],
        tick: 0,
        check,
        seq,
    };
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
        assert!(
            !s.g.any_free() && (0..=n as u32).all(|c| s.g.eval(c).is_none()),
            "stopped with a ready step"
        );
    }
    out.steps = s.g.steps;
    out.paid = s.g.paid;
    out.left = s.g.left;
    out.final_len = (0..r)
        .filter(|&i| s.g.alive[i])
        .map(|i| s.g.len[i])
        .max()
        .unwrap_or(0);
    (out, s.rd.waiters.peak())
}

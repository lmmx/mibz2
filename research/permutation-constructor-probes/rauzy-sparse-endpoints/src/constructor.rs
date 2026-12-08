#![forbid(unsafe_code)]
// Geometry/scheduler adapted from #2898 at cf4f1e83; see PROTOCOL.md.
use crate::index::Endpoint;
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

struct Geo<I: Endpoint> {
    roots: Vec<u32>,
    rules: Vec<(u32, u32)>,
    marker: u32,
    offset: u32,
    ts: Vec<u32>,
    bs: Vec<u32>,
    lam: Vec<u32>,
    len: Vec<u32>,
    alive: Vec<bool>,
    top_end: I,
    bot_end: I,
    left: usize,
    steps: u64,
    paid: u64,
    fresh: Vec<u32>,
}

impl<I: Endpoint> Geo<I> {
    fn new(lam: &[u32], byte: &[u8], n: usize, marker: u32) -> Geo<I> {
        let r = lam.len();
        let mut cnt = [0u32; 257];
        for (i, &b) in byte.iter().enumerate() {
            cnt[b as usize + 1] += lam[i];
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let mut g = Geo {
            roots: byte.iter().map(|&b| b as u32).collect(),
            rules: Vec::new(),
            marker,
            offset: 0,
            ts: vec![0; r],
            bs: vec![0; r],
            lam: lam.to_vec(),
            len: vec![1; r],
            alive: vec![true; r],
            top_end: I::new(n + 1, r),
            bot_end: I::new(n + 1, r),
            left: r,
            steps: 0,
            paid: 0,
            fresh: Vec::new(),
        };
        let mut x = 0u32;
        for i in 0..r {
            g.ts[i] = x;
            x += lam[i];
            g.top_end.set(x as usize, i as u32);
            let c = byte[i] as usize;
            g.bs[i] = cnt[c];
            cnt[c] += lam[i];
            g.bot_end.set(cnt[c] as usize, i as u32);
        }
        g
    }

    fn eval(&self, c: u32) -> Option<Ev> {
        let (a, b) = (self.top_end.get(c as usize), self.bot_end.get(c as usize));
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
                free: self.top_end.get(p as usize) != NONE,
                cell: lb,
                landing: p,
            }
        } else if la < lb {
            let p = self.ts[bi] + lb - la;
            Ev {
                a,
                b,
                free: self.bot_end.get(p as usize) != NONE,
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
        let root = 256 + self.rules.len() as u32;
        self.rules.push((self.roots[bi], self.roots[ai]));
        // A's rightmost min(la,lb) rows leave the domain. Their predecessor
        // under the old B translation becomes the new representative.
        let removed_start = c - la.min(lb);
        if self.marker >= removed_start && self.marker < c {
            self.marker = self.ts[bi] + self.marker - self.bs[bi];
            self.offset += self.len[bi];
        }
        if la < lb {
            self.roots[ai] = root;
        } else {
            self.roots[bi] = root;
        }
        self.steps += 1;
        self.paid += !e.free as u64;
        self.fresh.clear();
        let cu = c as usize;
        if la > lb {
            self.len[bi] = ln;
            self.top_end.set(cu, NONE);
            self.bot_end.set(cu, NONE);
            self.top_end.set((c - lb) as usize, a);
            let p = self.bs[ai] + la - lb;
            self.lam[ai] = la - lb;
            self.bs[bi] = p;
            self.bot_end.set((p + lb) as usize, b);
            self.bot_end.set(p as usize, a);
            self.fresh.extend_from_slice(&[c - lb, p, p + lb]);
        } else if la < lb {
            self.len[ai] = ln;
            self.top_end.set(cu, NONE);
            self.bot_end.set(cu, NONE);
            self.bot_end.set((c - la) as usize, b);
            let p = self.ts[bi] + lb - la;
            self.lam[bi] = lb - la;
            self.ts[ai] = p;
            self.top_end.set((p + la) as usize, a);
            self.top_end.set(p as usize, b);
            self.fresh.extend_from_slice(&[c - la, p, p + la]);
        } else {
            self.len[bi] = ln;
            self.alive[ai] = false;
            self.left -= 1;
            self.top_end.set(cu, NONE);
            self.bot_end.set(cu, NONE);
            self.bs[bi] = self.bs[ai];
            self.bot_end.set((self.bs[ai] + la) as usize, b);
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
    fn note<I: Endpoint>(&mut self, g: &Geo<I>, c: u32) {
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
    fn after<I: Endpoint>(&mut self, g: &Geo<I>, e: Ev) {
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

struct Sim<'a, I: Endpoint> {
    g: Geo<I>,
    rd: Ready,
    used: Vec<u64>,
    tick: u64,
    check: bool,
    seq: Option<&'a mut Vec<(u64, u32, u32, u32, bool, u32)>>,
}

impl<'a, I: Endpoint> Sim<'a, I> {
    fn issue(&mut self, c: u32) -> Ev {
        let e = self.g.step(c);
        self.used[e.a as usize] = self.tick;
        self.used[e.b as usize] = self.tick;
        if let Some(s) = self.seq.as_mut() {
            s.push((self.tick, c, e.a, e.b, e.free, e.landing));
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

fn run<I: Endpoint>(
    lam: &[u32],
    byte: &[u8],
    n: usize,
    marker: u32,
    policy: Policy,
    lanes: usize,
    check: bool,
    seq: Option<&mut Vec<(u64, u32, u32, u32, bool, u32)>>,
) -> Product {
    let g = Geo::<I>::new(lam, byte, n, marker);
    let pools = if policy == Policy::S { lanes } else { 1 };
    let rd = Ready {
        pools,
        n: n as u32,
        free: vec![Vec::new(); pools],
        paid: vec![BinaryHeap::new(); pools],
        waiters: vec![Vec::new(); n + 1],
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
    let mut c = 0;
    for &width in lam {
        c += width;
        s.rd.note(&s.g, c);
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
    let i = (0..r)
        .find(|&i| s.g.alive[i] && s.g.ts[i] <= s.g.marker && s.g.marker < s.g.ts[i] + s.g.lam[i])
        .expect("marker in live band");
    assert_eq!(
        s.g.ts[i], s.g.bs[i],
        "terminal marked band must map to itself"
    );
    assert!(s.g.offset < s.g.len[i]);
    let terminal_capacity = s.capacity_bytes() + lam.len() * 5;
    Product {
        endpoint_bytes: s.g.top_end.bytes() + s.g.bot_end.bytes(),
        rules: s.g.rules,
        root: s.g.roots[i],
        offset: s.g.offset as usize,
        period: s.g.len[i] as usize,
        n,
        steps: out.steps,
        ticks: out.ticks,
        paid: out.paid,
        terminal_capacity,
    }
}

/// A labelled orbit grammar; construction does not store decoded text.
pub struct Product {
    rules: Vec<(u32, u32)>,
    root: u32,
    offset: usize,
    period: usize,
    n: usize,
    pub endpoint_bytes: usize,
    pub steps: u64,
    pub ticks: u64,
    pub paid: u64,
    pub terminal_capacity: usize,
}
impl Product {
    pub fn same_grammar(&self, other: &Self) -> bool {
        self.rules == other.rules
            && self.root == other.root
            && self.offset == other.offset
            && self.period == other.period
            && self.n == other.n
    }
    pub fn representation_bytes(&self) -> usize {
        self.rules.capacity() * 8 + std::mem::size_of::<Self>()
    }
    pub fn period(&self) -> usize {
        self.period
    }
    /// Materialize one orbit, then repeat backwards from the marked offset.
    /// Iterative expansion avoids call-stack depth proportional to the grammar.
    pub fn emit(&self) -> Vec<u8> {
        let mut word = Vec::with_capacity(self.period);
        let mut stack = vec![self.root];
        while let Some(x) = stack.pop() {
            if x < 256 {
                word.push(x as u8);
            } else {
                let (a, b) = self.rules[(x - 256) as usize];
                stack.push(b);
                stack.push(a);
            }
        }
        assert_eq!(word.len(), self.period);
        let mut out = Vec::with_capacity(self.n);
        let mut j = self.offset;
        for _ in 0..self.n {
            if j == 0 {
                j = self.period;
            }
            j -= 1;
            out.push(word[j]);
        }
        out
    }
}
impl<I: Endpoint> Sim<'_, I> {
    fn capacity_bytes(&self) -> usize {
        let g = &self.g;
        4 * (g.ts.capacity()
            + g.bs.capacity()
            + g.lam.capacity()
            + g.len.capacity()
            + g.roots.capacity()
            + g.fresh.capacity())
            + g.top_end.bytes()
            + g.bot_end.bytes()
            + g.alive.capacity()
            + g.rules.capacity() * 8
            + self.used.capacity() * 8
            + self.rd.free.capacity() * std::mem::size_of::<Vec<u32>>()
            + self.rd.paid.capacity() * std::mem::size_of::<BinaryHeap<(u32, u32)>>()
            + self.rd.waiters.capacity() * std::mem::size_of::<Vec<u32>>()
            + self.rd.free.iter().map(|x| x.capacity() * 4).sum::<usize>()
            + self.rd.paid.iter().map(|x| x.capacity() * 8).sum::<usize>()
            + self
                .rd
                .waiters
                .iter()
                .map(|x| x.capacity() * 4)
                .sum::<usize>()
    }
}

pub fn construct<I: Endpoint>(
    col: &[u8],
    primary: usize,
    lanes: usize,
) -> Result<Product, &'static str> {
    if col.is_empty() {
        return Err("empty column");
    }
    if primary >= col.len() {
        return Err("primary outside column");
    }
    if lanes == 0 {
        return Err("zero lanes");
    }
    if col.len() > u32::MAX as usize / 4 {
        return Err("column too large");
    }
    let (mut lam, mut byte) = (Vec::new(), Vec::new());
    for &b in col {
        if byte.last() == Some(&b) {
            *lam.last_mut().unwrap() += 1;
        } else {
            byte.push(b);
            lam.push(1);
        }
    }
    Ok(run::<I>(
        &lam,
        &byte,
        col.len(),
        primary as u32,
        Policy::G2,
        lanes,
        false,
        None,
    ))
}

pub type Trace = Vec<(u64, u32, u32, u32, bool, u32)>;
pub fn traced<I: Endpoint>(col: &[u8], primary: usize, lanes: usize) -> (Product, Trace) {
    let (mut lam, mut byte) = (Vec::new(), Vec::new());
    for &b in col {
        if byte.last() == Some(&b) {
            *lam.last_mut().unwrap() += 1;
        } else {
            byte.push(b);
            lam.push(1);
        }
    }
    let mut trace = Vec::new();
    let p = run::<I>(
        &lam,
        &byte,
        col.len(),
        primary as u32,
        Policy::G2,
        lanes,
        false,
        Some(&mut trace),
    );
    (p, trace)
}

/// Choose once from exact backing capacity; no per-lookup enum dispatch.
pub fn uses_sparse(n: usize, runs: usize) -> bool {
    (2 * runs).max(4).next_power_of_two() * 8 <= 3 * (n + 1)
}
pub fn construct_auto(col: &[u8], primary: usize, lanes: usize) -> Result<Product, &'static str> {
    if col.is_empty() {
        return Err("empty column");
    }
    if primary >= col.len() {
        return Err("primary outside column");
    }
    if lanes == 0 {
        return Err("zero lanes");
    }
    if col.len() > u32::MAX as usize / 4 {
        return Err("column too large");
    }
    let (mut lam, mut byte) = (Vec::new(), Vec::new());
    for &b in col {
        if byte.last() == Some(&b) {
            *lam.last_mut().unwrap() += 1;
        } else {
            byte.push(b);
            lam.push(1);
        }
    }
    if uses_sparse(col.len(), lam.len()) {
        Ok(run::<crate::index::Sparse>(
            &lam,
            &byte,
            col.len(),
            primary as u32,
            Policy::G2,
            lanes,
            false,
            None,
        ))
    } else {
        Ok(run::<crate::index::Dense>(
            &lam,
            &byte,
            col.len(),
            primary as u32,
            Policy::G2,
            lanes,
            false,
            None,
        ))
    }
}

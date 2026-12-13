#![forbid(unsafe_code)]
// Geometry/scheduler adapted from #2898 at cf4f1e83; see PROTOCOL.md.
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
    roots: Vec<u32>,
    rules: Vec<(u32, u32)>,
    marker: u32,
    offset: u32,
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
    fn new(lam: &[u32], byte: &[u8], n: usize, marker: u32) -> Geo {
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

    fn step(&mut self, c: u32, e: Ev) -> Ev {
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
struct Ready<const DEDUP: bool> {
    pools: usize,
    n: u32,
    free: Vec<Vec<u32>>,
    paid: Vec<BinaryHeap<(u32, u32)>>,
    waiters: Vec<Vec<u32>>,
}

impl<const DEDUP: bool> Ready<DEDUP> {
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
        // At most four participant ends and three fresh endpoints. A landing
        // wake may refer to one of these, so use the same stack-local set there.
        // The geometry stays unchanged throughout notification.
        let mut noted = [NONE; 7];
        let mut count = 0;
        for x in [e.a, e.b] {
            let xi = x as usize;
            if g.alive[xi] {
                for c in [g.ts[xi] + g.lam[xi], g.bs[xi] + g.lam[xi]] {
                    if !DEDUP || !noted[..count].contains(&c) {
                        self.note(g, c);
                        if DEDUP {
                            noted[count] = c;
                            count += 1;
                        }
                    }
                }
            }
        }
        for &f in &g.fresh {
            if !DEDUP || !noted[..count].contains(&f) {
                self.note(g, f);
                if DEDUP {
                    noted[count] = f;
                    count += 1;
                }
            }
            let w = std::mem::take(&mut self.waiters[f as usize]);
            for c in w {
                if !DEDUP || !noted[..count].contains(&c) {
                    self.note(g, c);
                }
                #[cfg(test)]
                if let Some(ev) = g.eval(c) {
                    assert!(
                        ev.free || self.waiters[ev.landing as usize].contains(&c),
                        "a paid coincidence must remain registered after a landing wake"
                    );
                }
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

struct Sim<'a, const DEDUP: bool> {
    g: Geo,
    rd: Ready<DEDUP>,
    used: Vec<u64>,
    tick: u64,
    check: bool,
    seq: Option<&'a mut Vec<(u32, u32)>>,
}

impl<'a, const DEDUP: bool> Sim<'a, DEDUP> {
    fn issue(&mut self, c: u32, e: Ev) -> Ev {
        let e = self.g.step(c, e);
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
                        self.issue(c, e);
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
                        self.issue(c, e);
                        return Ok(true);
                    }
                }
                None => {}
            }
        }
        Ok(false)
    }
}

fn run<const DEDUP: bool>(
    lam: &[u32],
    byte: &[u8],
    n: usize,
    marker: u32,
    policy: Policy,
    lanes: usize,
    check: bool,
    seq: Option<&mut Vec<(u32, u32)>>,
) -> Product {
    let g = Geo::new(lam, byte, n, marker);
    let pools = if policy == Policy::S { lanes } else { 1 };
    let rd = Ready::<DEDUP> {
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
    pub steps: u64,
    pub ticks: u64,
    pub paid: u64,
    pub terminal_capacity: usize,
}
impl Product {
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
impl<const DEDUP: bool> Sim<'_, DEDUP> {
    fn capacity_bytes(&self) -> usize {
        let g = &self.g;
        4 * (g.ts.capacity()
            + g.bs.capacity()
            + g.lam.capacity()
            + g.len.capacity()
            + g.roots.capacity()
            + g.top_end.capacity()
            + g.bot_end.capacity()
            + g.fresh.capacity())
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

pub fn construct<const DEDUP: bool>(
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
    Ok(run::<DEDUP>(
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

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::bwt::{InverseBwt, Plain};
    fn check(col: &[u8], p: usize, lanes: usize) {
        let mut counts = [0; 256];
        for &b in col {
            counts[b as usize] += 1;
        }
        let mut want = Vec::new();
        Plain::default().invert(col, &counts, p as u32, &mut want);
        let got = construct::<true>(col, p, lanes).unwrap();
        let base = crate::reference::construct(col, p, lanes).unwrap();
        let eval = construct::<false>(col, p, lanes).unwrap();
        assert_eq!(eval.emit(), want);
        assert_eq!(
            (eval.steps, eval.paid, eval.ticks),
            (base.steps, base.paid, base.ticks)
        );
        assert_eq!(base.emit(), want);
        assert_eq!(got.emit(), want, "col={col:?} primary={p} lanes={lanes}");
    }
    #[test]
    fn exhaustive_all_columns_and_marks() {
        let mut cases = 0;
        for (sigma, max) in [(2usize, 10), (3, 7)] {
            for n in 1..=max {
                for mut code in 0..sigma.pow(n as u32) {
                    let col: Vec<u8> = (0..n)
                        .map(|_| {
                            let b = (code % sigma) as u8;
                            code /= sigma;
                            b
                        })
                        .collect();
                    for p in 0..n {
                        for lanes in [1, 8] {
                            check(&col, p, lanes);
                            cases += 1;
                        }
                    }
                }
            }
        }
        eprintln!("exhaustive checks={cases}");
    }
    #[test]
    fn deterministic_guards() {
        let mut seed = 0x123456789abcdefu64;
        for n in [1, 2, 3, 16, 255, 1024, 8192] {
            for mode in 0..4 {
                let col: Vec<u8> = (0..n)
                    .map(|i| {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        match mode {
                            0 => 0,
                            1 => (i % 3) as u8,
                            2 => ((i / 31) % 7) as u8,
                            _ => seed as u8,
                        }
                    })
                    .collect();
                for p in [0, n / 2, n - 1] {
                    for lanes in [1, 8] {
                        check(&col, p, lanes);
                    }
                }
            }
        }
    }
    #[test]
    fn rejected_inputs() {
        assert!(construct::<true>(&[], 0, 8).is_err());
        assert!(construct::<true>(&[1], 1, 8).is_err());
        assert!(construct::<true>(&[1], 0, 0).is_err());
    }
    #[test]
    fn wake_registration_survives_deduplication() {
        for n in 1..=10 {
            for code in 0..(1usize << n) {
                let col: Vec<u8> = (0..n).map(|i| ((code >> i) & 1) as u8).collect();
                let (mut lam, mut byte) = (Vec::new(), Vec::new());
                for &b in &col {
                    if byte.last() == Some(&b) {
                        *lam.last_mut().unwrap() += 1;
                    } else {
                        byte.push(b);
                        lam.push(1);
                    }
                }
                let mut g = Geo::new(&lam, &byte, n, 0);
                let mut rd = Ready::<true> {
                    pools: 1,
                    n: n as u32,
                    free: vec![Vec::new()],
                    paid: vec![BinaryHeap::new()],
                    waiters: vec![Vec::new(); n + 1],
                };
                for c in 0..=n as u32 {
                    rd.note(&g, c);
                }
                while let Some((c, e)) = (0..=n as u32).find_map(|c| g.eval(c).map(|e| (c, e))) {
                    g.step(c, e);
                    rd.after(&g, e);
                    for c in 0..=n as u32 {
                        if let Some(ev) = g.eval(c) {
                            if !ev.free {
                                assert!(
                                    rd.waiters[ev.landing as usize].contains(&c),
                                    "lost waiter: col={col:?} step={} c={c} landing={}",
                                    g.steps,
                                    ev.landing
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

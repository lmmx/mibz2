//! msim TRACE [name=value ...] : the lookup loop of a block and the dense front over it, one after the other or merged statement by statement, on the model core
mod model;
use cfe_sim::trace::{mem_ops, Trace, MARK};
use iced_x86::{Instruction, InstructionInfoFactory, Mnemonic, OpKind, Register};
use model::{Config, Merged};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    /// one lookup and all that comes of it (its place in the batch of four)
    Look(usize),
    /// what stands before the first statement of a region, or behind its last
    Other,
    /// a turn's widths; a literal; a turn's end
    Head,
    Lit(usize),
    Tail,
    /// a turn of the loop of `structure`, of `strips`
    Turn,
}
#[derive(Clone, Copy, Debug)]
struct Stmt {
    what: What,
    from: usize,
    to: usize,
    /// for a lookup: the address its symbols were stored at
    at: u64,
}
struct Region {
    mark: u32,
    s: Vec<Stmt>,
}

struct Source {
    t: Trace,
    next: Vec<u64>,
    addr: Vec<u32>,
    lanes: Lanes,
    marks: BTreeMap<u64, What>,
    turns: [u64; 2],
}
struct Lanes {
    looks: Vec<u64>,
    /// the branch that closes the loop, and the jump behind it
    close: u64,
    odd: u64,
    odd_to: u64,
}

impl Source {
    fn new(t: Trace) -> Source {
        let mut f = InstructionInfoFactory::new();
        let ops: Vec<usize> = t.insts.iter().map(|i| mem_ops(&mut f, i).len()).collect();
        let mut addr = Vec::with_capacity(t.ids.len() + 1);
        let mut n = 0u32;
        let mut next = vec![0u64; t.ids.len()];
        for &id in &t.ids {
            addr.push(n);
            if id & MARK != MARK {
                n += ops[id as usize] as u32;
            }
        }
        addr.push(n);
        let mut ip = 0;
        for k in (0..t.ids.len()).rev() {
            next[k] = ip;
            if t.ids[k] & MARK != MARK {
                ip = t.insts[t.ids[k] as usize].ip();
            }
        }
        // the lane's four lookups
        let mut looks: Vec<u64> = t.insts.iter().filter(|i| i.mnemonic() == Mnemonic::Shrx && i.op0_register() == Register::RAX && i.op1_register() == Register::R8 && i.op2_register() == Register::R10).map(|i| i.ip()).collect();
        looks.sort();
        assert_eq!(looks.len(), 4, "{looks:x?}");
        assert!(looks[3] - looks[0] < 256);
        let close = t.insts.iter().find(|i| i.mnemonic() == Mnemonic::Jne && i.near_branch64() == looks[0]).expect("the loop's end");
        let odd = t.insts.iter().find(|i| i.ip() == close.next_ip());
        let lanes = Lanes { looks, close: close.ip(), odd: close.next_ip(), odd_to: odd.map_or(0, |o| o.near_branch64()) };
        // the append loops
        let mut marks = BTreeMap::new();
        let mut in11 = false;
        let mut seen = vec![false; t.insts.len()];
        let mut count = [BTreeMap::<u64, u32>::new(), BTreeMap::new()];
        let mut region = 0;
        for &id in &t.ids {
            if id & MARK == MARK {
                region = (id & 0xffff) % 100;
                in11 = region == 11;
                continue;
            }
            if in11 {
                seen[id as usize] = true;
            }
            // backward taken branches' targets
            if region == 10 || region == 12 {
                let i = &t.insts[id as usize];
                if i.is_jcc_short_or_near() && i.near_branch64() < i.ip() {
                    *count[(region == 12) as usize].entry(i.near_branch64()).or_default() += 1;
                }
            }
        }
        for (k, i) in t.insts.iter().enumerate() {
            if !seen[k] {
                continue;
            }
            let base = i.memory_base() == Register::R9 && i.memory_index() == Register::None;
            let w = match i.mnemonic() {
                Mnemonic::Vpbroadcastb if base => What::Lit(i.memory_displacement64() as usize / 2),
                Mnemonic::Vpand if base && i.memory_displacement64() == 0 => What::Head,
                Mnemonic::Add if i.op0_register() == Register::R9 && i.op1_kind() != OpKind::Register && i.immediate(1) == 32 => What::Tail,
                Mnemonic::Mov if i.op0_register() == Register::R11D && i.op1_kind() == OpKind::Immediate32 && i.immediate(1) == 16 => What::Other,
                _ => continue,
            };
            marks.insert(i.ip(), w);
        }
        let turns = count.map(|c| c.into_iter().max_by_key(|x| x.1).map_or(0, |x| x.0));
        Source { t, next, addr, lanes, marks, turns }
    }

    /// The statements of the marks from `k` on up to mark 0
    fn block(&self, mut k: usize) -> (Vec<Region>, usize) {
        let mut out: Vec<Region> = Vec::new();
        loop {
            let id = self.t.ids[k];
            assert!(id & MARK == MARK);
            if id == MARK {
                return (out, k + 1);
            }
            let mark = (id & 0xffff) % 100;
            k += 1;
            let mut s: Vec<Stmt> = vec![Stmt { what: What::Other, from: k, to: k, at: 0 }];
            while k < self.t.ids.len() && self.t.ids[k] & MARK != MARK {
                let ip = self.t.insts[self.t.ids[k] as usize].ip();
                let w = match mark {
                    6 => self.lanes.looks.iter().position(|&x| x == ip).map(What::Look),
                    11 => self.marks.get(&ip).copied(),
                    10 | 12 if ip == self.turns[(mark == 12) as usize] => Some(What::Turn),
                    _ => None,
                };
                if let Some(what) = w {
                    s.last_mut().unwrap().to = k;
                    s.push(Stmt { what, from: k, to: k, at: 0 });
                }
                let x = s.last_mut().unwrap();
                if let What::Look(_) = x.what {
                    let i = &self.t.insts[self.t.ids[k] as usize];
                    if i.mnemonic() == Mnemonic::Mov && i.op0_kind() == OpKind::Memory && i.memory_base() == Register::R11 && i.memory_index() == Register::RBX && x.at == 0 {
                        x.at = self.t.addrs[self.addr[k] as usize];
                    }
                }
                k += 1;
            }
            s.last_mut().unwrap().to = k;
            // a turn's last piece: what follows the loop is cut off at the first instruction that is not in it
            out.push(Region { mark, s });
            if k >= self.t.ids.len() {
                return (out, k);
            }
        }
    }
}

struct Out<'a> {
    s: &'a Source,
    m: Merged,
    n: u32,
    warm: bool,
    phase: u32,
    /// slots at a change of loop
    change: usize,
    frame: Vec<(u32, u64)>,
    /// of each static instruction: the traced one it is, and whether the measured block runs it
    origin: Vec<(u32, bool)>,
    /// the merged loop's own code: (warm, place in the turn, traced instruction) -> static instruction
    moved: HashMap<(bool, usize, u32), u32>,
    /// for each place of a turn: where its code stood (first, length) and where it stands
    places: Vec<(u64, u64, u64)>,
}
/// Lookups' places in a turn come first, then a turn's head, its literals, its end
const HEAD: usize = 100;
const CODE: u64 = 0x5000_0000;

impl<'a> Out<'a> {
    fn mark(&mut self, id: u32) {
        if self.phase != id {
            if self.change > 0 && id != 0 && self.phase != 0 && ![1, 7].contains(&id) && ([6, 20, 21, 22].contains(&id) || [6, 20, 21, 22].contains(&self.phase)) {
                self.spills(self.change);
            }
            self.phase = id;
            let id = if id == 0 { 0 } else { id + 100 * self.warm as u32 };
            self.m.ids.push(MARK | id);
            self.m.next.push(0);
        }
    }
    /// `turned`: the lane's loop closes with a branch that is not taken
    /// `place`: in the merged loop's own code
    fn put_at(&mut self, x: &Stmt, second: bool, turned: bool, place: usize) {
        let (first, len, to) = self.places.get(place).copied().unwrap_or_default();
        if len == 0 {
            return self.put(x, second, turned);
        }
        let start = self.m.ids.len();
        self.put(x, second, turned);
        for k in start..self.m.ids.len() {
            let id = self.m.ids[k];
            let i = self.m.insts[id as usize];
            let ip = i.ip();
            let new = if ip >= first && ip < first + len {
                to + ip - first
            } else if !second {
                // (the paths out of line are written once for each batch of four)
                ip + 0x100_0000 * (1 + place as u64 / 4)
            } else {
                continue;
            };
            let key = (self.warm, place, id);
            let at = self.moved.get(&key).copied().unwrap_or_else(|| {
                let mut i = i;
                i.set_ip(new);
                self.m.insts.push(i);
                self.m.second.push(second);
                self.origin.push(self.origin[id as usize]);
                let at = self.m.insts.len() as u32 - 1;
                self.moved.insert(key, at);
                at
            });
            self.m.ids[k] = at;
            self.m.next[k] = if self.m.next[k] == ip + i.len() as u64 { new + i.len() as u64 } else { self.m.next[k] ^ 1 << 40 };
        }
    }
    /// The turn's code in the order that `rate` lookups a literal give it
    fn lay(&mut self, rate: f64, grain: usize, piece: usize) {
        let s = self.s;
        self.places = vec![(0, 0, 0); HEAD + 20];
        let at = |w: What| s.marks.iter().find(|x| *x.1 == w).map(|x| *x.0).unwrap();
        let mut to = CODE;
        let mut add = |p: &mut Vec<(u64, u64, u64)>, k: usize, first: u64, end: u64| {
            assert!(end > first && end - first < 200);
            p[k] = (first, end - first, to);
            to += end - first;
        };
        add(&mut self.places, HEAD, at(What::Head), at(What::Lit(0)));
        let (mut due, mut l) = (grain as f64, 0);
        for u in 0..16 {
            if u % piece == 0 {
                while due >= grain as f64 {
                    for _ in 0..grain {
                        let k = l % 4;
                        add(&mut self.places, l, s.lanes.looks[k], if k == 3 { s.lanes.odd } else { s.lanes.looks[k + 1] });
                        l += 1;
                    }
                    due -= grain as f64;
                }
            }
            add(&mut self.places, HEAD + 1 + u, at(What::Lit(u)), if u == 15 { at(What::Tail) } else { at(What::Lit(u + 1)) });
            due += rate;
        }
        assert!(l as f64 == rate * 16.0 && l % 4 == 0, "{l}");
        add(&mut self.places, HEAD + 17, at(What::Tail), at(What::Tail) + 16);
    }
    fn put(&mut self, x: &Stmt, second: bool, turned: bool) {
        let add = self.n * (second as u32 + 2 * self.warm as u32);
        let s = self.s;
        let mut k = x.from;
        while k < x.to {
            let id = s.t.ids[k];
            debug_assert!(id & MARK != MARK);
            let ip = s.t.insts[id as usize].ip();
            let mut next = s.next[k];
            if turned && !second && ip == s.lanes.close {
                next = if next == s.lanes.odd { s.lanes.odd_to } else { s.lanes.odd };
            }
            if !(turned && !second && ip == s.lanes.odd) {
                self.m.ids.push(id + add);
                self.m.next.push(next);
                self.m.addrs.extend_from_slice(&s.t.addrs[s.addr[k] as usize..s.addr[k + 1] as usize]);
            }
            k += 1;
        }
    }
    /// `n` instructions of a register's way to the frame and back: what a grain of the merge would cost with that many values too many
    fn spills(&mut self, n: usize) {
        for k in 0..n {
            let (id, a) = self.frame[k % self.frame.len()];
            self.m.ids.push(id);
            self.m.next.push(0);
            self.m.addrs.push(a);
        }
    }
}

#[derive(Clone, Debug)]
struct Plan {
    /// 0 apart, 1 merged
    merge: bool,
    only: u32,
    /// lookups beside 16 literals: a number, or 0: matched to the batch; then times `by`
    fixed: f64,
    /// of these numbers the one nearest to what the batch wants
    of: Vec<f64>,
    by: f64,
    /// lookups that go together
    grain: usize,
    lag: usize,
    /// lookups for each turn of structure, of strips (0: alone)
    beside: [f64; 2],
    /// slots of saves and restores for each group of lookups, beside append / beside structure and strips
    spill: [usize; 2],
    /// literals that go together
    piece: usize,
    /// the merged turn's code laid out as it would be written, each statement at a place of its own
    laid: bool,
    guess: bool,
    /// symbols a batch
    size: usize,
    /// slots for what the merged loop would save and fetch again: at a literal with the routine for deep ranks; at one that takes a chunk; at each change between
    /// the merged loop, the lone loops and compiled code
    real: [usize; 3],
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut c = Config::default();
    let mut p = Plan { merge: true, only: 0, fixed: 0.0, of: vec![], by: 1.0, grain: 1, lag: 1, beside: [0.0; 2], spill: [0; 2], piece: 1, laid: false, guess: true, size: 2048, real: [0; 3] };
    let mut full = false;
    let mut census = false;
    let mut misses = false;
    let mut live = false;
    let (mut pair, mut pair_apart) = (false, false);
    let mut name = String::new();
    for x in &a[1..] {
        let (k, v) = x.split_once('=').expect("name=value");
        let n = || v.parse::<u64>().unwrap();
        let r = || v.parse::<f64>().unwrap();
        match k {
            "name" => name = v.into(),
            "merge" => p.merge = n() != 0,
            "only" => p.only = n() as u32,
            "fixed" => p.fixed = r(),
            "of" => p.of = v.split(',').map(|x| x.parse().unwrap()).collect(),
            "by" => p.by = r(),
            "grain" => p.grain = n() as usize,
            "piece" => p.piece = n() as usize,
            "size" => p.size = n() as usize,
            "guess" => p.guess = n() != 0,
            "laid" => p.laid = n() != 0,
            "real" => p.real = if n() != 0 { [8, 24, 12] } else { [0; 3] },
            "lag" => p.lag = n() as usize,
            "structure" => p.beside[0] = r(),
            "strips" => p.beside[1] = r(),
            "spill" => p.spill[0] = n() as usize,
            "spill2" => p.spill[1] = n() as usize,
            "full" => full = n() != 0,
            "census" => census = n() != 0,
            "misses" => misses = n() != 0,
            "pair" => (pair, pair_apart) = (n() != 0, n() == 2),
            "live" => live = n() != 0,
            "rob" => c.rob = n() as usize,
            "rs" => c.rs = n() as usize,
            "restart" => c.restart = n(),
            "l1" => c.l1 = n(),
            "l2" => c.l2 = n(),
            "l3" => c.l3 = n(),
            "jcc" => c.jcc = n() != 0,
            "oracle" => c.oracle = n() != 0,
            "right" => c.right = n() as u8,
            "flat" => c.flat = n() != 0,
            "bind" => c.bind = n() != 0,
            "way" => c.way = n() != 0,
            "alias" => c.alias = n(),
            "share" => c.share = n() as usize,
            _ => panic!("{k}"),
        }
    }
    let s = Source::new(Trace::load(&a[0]).unwrap());
    let mut blocks = Vec::new();
    let mut k = 0;
    while k < s.t.ids.len() {
        let warm = s.t.ids[k] & 0xffff >= 100;
        let (b, e) = s.block(k);
        blocks.push((warm, b));
        k = e;
        // (what stands between a block's end and the next mark)
        while k < s.t.ids.len() && s.t.ids[k] & MARK != MARK {
            k += 1;
        }
    }
    if live {
        registers(&s, &blocks[blocks.len() - 1].1);
        return;
    }
    let n = s.t.insts.len() as u32;
    let mut m = Merged::default();
    for w in 0..4 {
        m.insts.extend(s.t.insts.iter().copied());
        m.second.extend(std::iter::repeat(w & 1 == 1).take(n as usize));
    }
    // saves and restores, in a frame of their own, by registers that the lane's code leaves alone (r12 to r15, rdi): they cost slots and ports and hold nothing up
    let mut origin: Vec<(u32, bool)> = (0..4 * n).map(|k| (k % n, k / n < 2)).collect();
    let mut frame = Vec::new();
    for (k, b) in [[0x4c, 0x89, 0x64, 0x24], [0x4c, 0x8b, 0x64, 0x24], [0x4c, 0x89, 0x6c, 0x24], [0x4c, 0x8b, 0x6c, 0x24], [0x4c, 0x89, 0x74, 0x24], [0x4c, 0x8b, 0x74, 0x24], [0x4c, 0x89, 0x7c, 0x24], [0x4c, 0x8b, 0x7c, 0x24], [0x48, 0x89, 0x7c, 0x24], [0x48, 0x8b, 0x7c, 0x24]].iter().enumerate() {
        let bytes = [b[0], b[1], b[2], b[3], 8 * (k as u8 / 2) + 16];
        let mut d = iced_x86::Decoder::with_ip(64, &bytes, 0x7000_0000 + 5 * k as u64, 0);
        frame.push((m.insts.len() as u32, 0x7fff_0000_0100 + 8 * (k as u64 / 2)));
        m.insts.push(d.decode());
        m.second.push(false);
        origin.push((u32::MAX, true));
    }
    let mut o = Out { s: &s, m, n, warm: false, phase: 0, change: if p.merge { p.real[2] } else { 0 }, frame, origin, moved: Default::default(), places: Vec::new() };
    if p.laid {
        assert!(p.fixed > 0.0);
        o.lay(p.fixed * p.by / 16.0, p.grain, p.piece);
    }
    for (warm, b) in &blocks {
        o.warm = *warm;
        one(&mut o, b, &p, census && !*warm);
        o.mark(0);
    }
    if pair {
        // the control of the method: the lookups of the last two blocks by turns, against the two-lane loop that exists
        o = Out { s: &s, m: Merged { insts: o.m.insts, second: o.m.second, ..Default::default() }, n, warm: false, phase: 0, change: 0, frame: o.frame, origin: o.origin, moved: Default::default(), places: Vec::new() };
        let looks = |b: &[Region]| -> Vec<Stmt> { b.iter().filter(|r| r.mark == 6).flat_map(|r| r.s.iter().copied()).filter(|x| matches!(x.what, What::Look(_))).collect() };
        let k = blocks.len();
        for w in [k - 3, k - 2] {
            // (the first of the three, and the second alone, warm the predictor and the tables)
            o.warm = true;
            o.mark(6);
            if w == k - 3 {
                looks(&blocks[w].1).iter().for_each(|x| o.put(x, false, false));
            }
        }
        o.warm = false;
        let (a, b) = (looks(&blocks[k - 2].1), looks(&blocks[k - 1].1));
        o.phase = 0;
        if pair_apart {
            o.mark(6);
            a.iter().for_each(|x| o.put(x, false, false));
            o.mark(22);
            b.iter().for_each(|x| o.put(x, true, false));
        } else {
            o.mark(20);
            for (i, _) in o.m.insts.iter_mut().zip(&o.m.second).filter(|x| *x.1) {
                i.set_ip(i.ip() + (1 << 33));
            }
            for j in 0..a.len().max(b.len()) {
                if j < a.len() {
                    o.put(&a[j], false, true);
                }
                if j < b.len() {
                    let (from, at) = (o.m.addrs.len(), o.m.next.len());
                    o.put(&b[j], true, false);
                    // (its buffers are others)
                    o.m.addrs[from..].iter_mut().for_each(|a| *a += (1 << 40) + 4096 * 37);
                    // (and its code)
                    o.m.next[at..].iter_mut().for_each(|a| *a += 1 << 33);
                }
            }
        }
        o.mark(0);
    }
    let r = model::run(&o.m, &c);
    if full {
        print!("{}", r.table());
    }
    // mispredicts by place, of the measured block: ends of runs, odd entries, the rest of the lanes; a literal's carry, a turn's end, the rest of the front
    let mut by = [0u64; 6];
    for (k, x) in r.per.iter().enumerate() {
        if x.2 == 0 || !o.origin[k].1 {
            continue;
        }
        let i: &Instruction = &s.t.insts[o.origin[k].0 as usize];
        let q = if !o.m.second[k] {
            if i.ip() == s.lanes.close { 1 } else if i.mnemonic() == Mnemonic::Jb && i.ip() > s.lanes.looks[0] && i.ip() < s.lanes.close { 0 } else { 2 }
        } else {
            let lit = s.marks.range(..=i.ip()).next_back().is_some_and(|(&at, w)| matches!(w, What::Lit(_)) && i.ip() - at < 96);
            if lit && i.mnemonic() == Mnemonic::Jb { 3 } else if i.mnemonic() == Mnemonic::Jb && s.marks.range(..=i.ip()).next_back().is_some_and(|(&at, w)| *w == What::Tail && i.ip() - at < 16) { 4 } else { 5 }
        };
        by[q] += x.2;
    }
    if misses {
        let mut k: Vec<usize> = (0..2 * n as usize).filter(|&k| r.far[k] > 40).collect();
        k.sort_by_key(|&k| std::cmp::Reverse(r.far[k]));
        for k in k {
            println!("    {:6} misses of {:7}  {}  {}", r.far[k], r.per[k].0, if k < n as usize { "lane " } else { "front" }, o.m.insts[k]);
        }
    }
    let sum = |f: &dyn Fn(&model::Totals) -> u64, of: &dyn Fn(u32) -> bool| r.regions.iter().filter(|x| of(*x.0)).map(|x| f(x.1)).sum::<u64>() as f64 / 1000.0;
    let main = |k: u32| k < 100 && k != 1 && k != 7;
    let c = |k: u32| sum(&|t| t.cycles, &|q| q == k);
    println!(
        "{name:34} {:7.1} k | looks {:6.1} beside {:6.1} {:5.1} {:5.1} structure {:5.1} append {:6.1} strips {:5.1} rest {:4.1} | slots {:7.1} misp {:5.2} l1 {:5.2} l2 {:5.2} alias {:5.1} | end {} odd {} lane {} carry {} turn {} front {}",
        sum(&|t| t.cycles, &main), c(6), c(20), c(21), c(22), c(10), c(11), c(12), c(2),
        sum(&|t| t.slots, &main), sum(&|t| t.missed, &main), sum(&|t| t.miss1, &main), sum(&|t| t.miss2, &main), sum(&|t| t.aliased, &main), by[0], by[1], by[2], by[3], by[4], by[5]
    );
}

fn one(o: &mut Out, b: &[Region], p: &Plan, census: bool) {
    // ---- the lane: its set-up, its lookups
    let mut looks: Vec<Stmt> = Vec::new();
    let front = b.iter().position(|r| r.mark == 2).unwrap();
    for r in &b[..front] {
        for x in &r.s {
            if let What::Look(_) = x.what {
                looks.push(*x);
            } else if looks.is_empty() {
                o.mark(r.mark);
                o.put(x, false, false);
            }
        }
    }
    let base = looks[0].at;
    let nl = looks.len();
    // symbols there are once lookup k is done
    let done: Vec<usize> = (0..nl).map(|k| if k + 1 < nl { (looks[k + 1].at - base) as usize } else { usize::MAX }).collect();
    let len = (looks[nl - 1].at - base) as usize;
    let need = |b: usize| if p.size * b + 128 > len { usize::MAX } else { p.size * b + 128 };
    let mut l = 0;
    // lookups alone, whole batches of four, until so many symbols are there
    let alone = |o: &mut Out, l: &mut usize, want: usize| {
        while *l < nl && (*l == 0 || done[*l - 1] < want || !matches!(looks[*l].what, What::Look(0))) {
            if p.only != 2 {
                o.mark(6);
                o.put(&looks[*l], false, false);
            }
            *l += 1;
        }
    };
    if !p.merge {
        alone(o, &mut l, usize::MAX);
    }
    for r in &b[..front] {
        if r.mark == 1 && looks[nl - 1].from < r.s[0].from {
            o.mark(1);
            r.s.iter().for_each(|x| o.put(x, false, false));
        }
    }
    let mut batch = 0;
    let mut solo = 0usize;
    let mut lits = 0usize;
    let mut want_ratio = Vec::new();
    for r in &b[front..] {
        let quiet = p.only == 1;
        match r.mark {
            10 | 12 | 2 | 11 => {
                if r.mark == 10 {
                    batch += 1;
                    let before = l;
                    alone(o, &mut l, need(if batch == 1 { p.lag } else { batch }));
                    solo += l - before;
                }
                let turns = r.s.iter().filter(|x| if r.mark == 11 { matches!(x.what, What::Lit(_)) } else { x.what == What::Turn }).count();
                if r.mark == 11 {
                    lits += turns;
                }
                if r.mark == 2 && batch == 0 && p.merge {
                    // the front's set-up reads the first symbols
                    alone(o, &mut l, need(p.lag));
                }
                let k = (r.mark == 12) as usize;
                let beside = p.merge && l < nl && match r.mark { 11 => true, 10 | 12 => p.beside[k] > 0.0, _ => false } && turns > 0;
                if !beside {
                    if !quiet {
                        o.mark(r.mark);
                        r.s.iter().for_each(|x| o.put(x, true, false));
                    }
                    continue;
                }
                // ---- lookups for each unit
                let rate = if r.mark == 11 {
                    let target = need(batch + p.lag);
                    let left = (l..nl).find(|&k| done[k] >= target).unwrap_or(nl - 1) + 1 - l;
                    let q = left as f64 / turns as f64 * 16.0;
                    want_ratio.push(q);
                    let q = if !p.of.is_empty() && p.guess {
                        // what can be known: the symbols still wanted, by the lookups they have taken so far
                        let pos = done[l - 1].min(len);
                        let q = (target.min(len) - pos.min(target.min(len))) as f64 * l as f64 / pos as f64 / turns as f64 * 16.0;
                        *p.of.iter().min_by(|a, b| (*a - q).abs().total_cmp(&(*b - q).abs())).unwrap()
                    } else if !p.of.is_empty() { *p.of.iter().min_by(|a, b| (*a - q).abs().total_cmp(&(*b - q).abs())).unwrap() } else if p.fixed > 0.0 { p.fixed } else { q };
                    q * p.by / 16.0
                } else {
                    p.beside[k]
                };
                let phase = if r.mark == 11 { 20 } else { 21 + k as u32 };
                o.mark(phase);
                let (mut due, mut units, mut sent) = (p.grain as f64, 0usize, 0usize);
                let spill = p.spill[(r.mark != 11) as usize];
                for x in &r.s {
                    let unit = if r.mark == 11 { matches!(x.what, What::Lit(_)) } else { x.what == What::Turn };
                    if unit {
                        if units % p.piece == 0 {
                            while due >= p.grain as f64 && l < nl {
                                for _ in 0..p.grain {
                                    if l < nl {
                                        if p.only != 2 {
                                            if r.mark == 11 {
                                                o.put_at(&looks[l], false, true, sent % (p.fixed * p.by).max(4.0) as usize);
                                                sent += 1;
                                            } else {
                                                o.put(&looks[l], false, true);
                                            }
                                        }
                                        l += 1;
                                    }
                                }
                                due -= p.grain as f64;
                                o.spills(spill);
                            }
                        }
                        units += 1;
                        due += rate;
                    }
                    if !quiet {
                        match x.what {
                            What::Head => o.put_at(x, true, false, HEAD),
                            What::Lit(k) => o.put_at(x, true, false, HEAD + 1 + k),
                            What::Tail => o.put_at(x, true, false, HEAD + 17),
                            _ => o.put(x, true, false),
                        }
                        if let (What::Lit(_), 40..) = (x.what, x.to - x.from) {
                            o.spills(p.real[0]);
                            // (a chunk's end leaves the assembly)
                            if x.to - x.from > 90 {
                                o.spills(p.real[1]);
                            }
                        }
                    }
                }
                // (a batch of four is finished)
                while l < nl && l % 4 != 0 && !matches!(looks[l].what, What::Look(0)) {
                    if p.only != 2 {
                        o.put(&looks[l], false, true);
                    }
                    l += 1;
                }
            }
            _ => panic!("mark {}", r.mark),
        }
    }
    assert!(l == nl);
    if census {
        let k = want_ratio.len() as f64;
        let mean = want_ratio.iter().sum::<f64>() / k;
        let sd = (want_ratio.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / k).sqrt();
        println!("symbols {len} lookups {nl} literals {lits} (with the ends of turns) batches {batch}; alone {solo} lookups; lookups wanted for 16 literals: {mean:.2} +- {sd:.2}, {:.1} to {:.1}", want_ratio.iter().copied().fold(99.0, f64::min), want_ratio.iter().copied().fold(0.0, f64::max));
    }
}

/// The registers that each kind of statement reads before it writes them, and those it writes, from every execution of the block
fn registers(s: &Source, b: &[Region]) {
    use iced_x86::OpAccess::*;
    let mut f = InstructionInfoFactory::new();
    let mut all: BTreeMap<String, (BTreeMap<String, usize>, BTreeMap<String, usize>, usize)> = BTreeMap::new();
    for r in b.iter().filter(|r| [6, 10, 11, 12].contains(&r.mark)) {
        let end = r.s.len() - 1;
        for (q, x) in r.s.iter().enumerate() {
            let calls = s.t.ids[x.from..x.to].iter().any(|&i| matches!(s.t.insts[i as usize].mnemonic(), Mnemonic::Ret | Mnemonic::Call));
            let plain = s.t.ids[x.from..x.to].iter().all(|&i| !s.t.insts[i as usize].is_jcc_short_or_near() || true);
            let long = x.to - x.from;
            let hot = match x.what { What::Look(_) => long <= 18, What::Lit(_) => long <= 18, What::Other => continue, _ => true };
            if q == end || !plain {
                continue;
            }
            let name = format!("{} {}{}", r.mark, match x.what { What::Look(_) => "look".into(), What::Lit(_) => "literal".into(), w => format!("{w:?}") }, if hot { "" } else if calls { ", with a call" } else { ", out of line" });
            let e = all.entry(name).or_default();
            e.2 += 1;
            let mut w: Vec<Register> = Vec::new();
            let mut l: Vec<Register> = Vec::new();
            for &i in &s.t.ids[x.from..x.to] {
                let i = &s.t.insts[i as usize];
                let info = f.info(i);
                for u in info.used_registers() {
                    let g = u.register().full_register();
                    if !g.is_gpr() && !g.is_vector_register() {
                        continue;
                    }
                    if matches!(u.access(), Read | ReadWrite | CondRead | ReadCondWrite | CondWrite) && !w.contains(&g) && !l.contains(&g) {
                        l.push(g);
                    }
                }
                for u in info.used_registers() {
                    let g = u.register().full_register();
                    if matches!(u.access(), Write | ReadWrite | CondWrite | ReadCondWrite) && (g.is_gpr() || g.is_vector_register()) && !w.contains(&g) {
                        w.push(g);
                    }
                }
            }
            for g in l {
                *e.0.entry(format!("{g:?}")).or_default() += 1;
            }
            for g in w {
                *e.1.entry(format!("{g:?}")).or_default() += 1;
            }
        }
    }
    for (k, (l, w, n)) in all {
        println!("{k}: {n} times\n   live in: {l:?}\n   written: {w:?}");
    }
}

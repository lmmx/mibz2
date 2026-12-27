//! A second core, stepped cycle by cycle (the first is one pass in program order): delivery, issue, a scheduler that picks each cycle by age or not,
//! wrong paths that take slots, ports and buffers, memory-order clears, limits on physical registers, a finite cache of decoded instructions.
//! It takes from the first only the table of forms, the caches and the branch predictor.
use crate::model::{build, fuse, Caches, Config, Flow, Op};
use crate::predict::Predictor;
use crate::table::Table;
use crate::trace::{Trace, MARK};
use iced_x86::InstructionInfoFactory;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

#[derive(Clone, Debug)]
pub struct Rules {
    pub c: Config,
    /// 0 oldest ready first, 1 any ready one, 2 youngest first
    pub pick: u8,
    /// a wrong path is fetched and run (the instructions after the branch stand for it); 2: it also touches the caches
    pub wrong: u8,
    /// a load that ran before an older store to its bytes had its address: the pipe is cleared from the load on
    pub order: bool,
    /// scheduler entries for loads and store addresses, apart from the others (0: one pool)
    pub memrs: usize,
    pub ints: usize,
    pub vecs: usize,
    /// the cache of decoded instructions has 32 sets of 8 lines
    pub dsb: bool,
    /// cycles between a clear and the first instruction again
    pub clear: u64,
    /// ports are bound at issue (else a ready one takes any free port)
    pub bind: bool,
    /// at the first traced block: caches, decoded instructions and predictor empty
    pub cold: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Sum {
    pub cycles: u64,
    pub slots: u64,
    pub missed: u64,
    pub miss1: u64,
    pub miss2: u64,
    pub clears: u64,
    pub wrong: u64,
    /// cycles without an issue, or with less than four, by what stopped it: nothing delivered, restart, rob, scheduler, buffers, registers
    pub stall: [u64; 6],
}

const NONE: u32 = u32::MAX;
const NEVER: u32 = u32::MAX;

struct Dyn {
    op: u32,
    addr: u32,
    deps: u32,
    slots: u8,
    ndeps: u8,
    pair: bool,
    missed: bool,
    taken: bool,
    rep: bool,
}

#[derive(Clone, Copy)]
struct Uop {
    id: u32,
    /// 0 alu, 1 load, 2 store address, 3 store data
    kind: u8,
    port: u8,
    mask: u16,
    mem: u8,
    first: bool,
    not_before: u32,
}

#[derive(Clone, Copy)]
struct St {
    id: u32,
    at: u64,
    size: u32,
    sta: u32,
    std: u32,
    commit: u32,
}

pub fn run(tr: &Trace, r: &Rules) -> BTreeMap<u32, Sum> {
    let c = &r.c;
    let table = Table::load();
    let mut f = InstructionInfoFactory::new();
    let mut unknown = Vec::new();
    let ops: Vec<Op> = tr.insts.iter().map(|i| build(&table, i, &mut f, &mut unknown, false)).collect();
    // ---- jump erratum and the ways of a window
    let mut legacy: HashSet<u64> = HashSet::new();
    let mut ways: HashMap<u64, u64> = HashMap::new();
    for o in &ops {
        *ways.entry(o.ip >> 5).or_default() += o.slots;
    }
    if c.jcc {
        let at: HashMap<u64, usize> = ops.iter().enumerate().map(|(k, o)| (o.ip + o.len, k)).collect();
        for o in ops.iter().filter(|o| o.flow != Flow::Next) {
            let mut from = o.ip;
            if o.flow == Flow::Cond {
                if let Some(&h) = at.get(&o.ip) {
                    if fuse(&ops[h], o) {
                        from = ops[h].ip;
                    }
                }
            }
            let end = o.ip + o.len;
            if from >> 5 != (end - 1) >> 5 || end % 32 == 0 {
                legacy.insert(from >> 5);
                legacy.insert((end - 1) >> 5);
            }
        }
    }
    // ---- the instructions that ran, with where each value comes from
    let mut p = Predictor::default();
    let mut d: Vec<Dyn> = Vec::with_capacity(tr.ids.len());
    let mut deps: Vec<u32> = Vec::with_capacity(tr.ids.len() * 3);
    let mut marks: Vec<(u32, u32)> = Vec::new();
    let mut from = [NONE; 40];
    let (mut k, mut addr) = (0usize, 0usize);
    let mut chill = u32::MAX;
    let ids = &tr.ids;
    while k < ids.len() {
        let id = ids[k];
        if id & MARK == MARK {
            marks.push((d.len() as u32, id & 0xffff));
            if r.cold && chill == u32::MAX && (1..100).contains(&(id & 0xffff)) {
                chill = d.len() as u32;
                p = Predictor::default();
            }
            k += 1;
            continue;
        }
        let o = &ops[id as usize];
        if o.rep && k > 0 && ids[k - 1] == id {
            if tr.addrs[addr] % 32 == 0 {
                d.push(Dyn { op: id, addr: addr as u32, deps: deps.len() as u32, slots: 1, ndeps: 0, pair: false, missed: false, taken: false, rep: true });
            }
            addr += o.mems.len();
            k += 1;
            continue;
        }
        let pair = o.head != 0 && k + 1 < ids.len() && ids[k + 1] & MARK != MARK && {
            let b = &ops[ids[k + 1] as usize];
            b.flow == Flow::Cond && b.ip == o.ip + o.len && fuse(o, b)
        };
        let at = deps.len() as u32;
        // data first, then each access's address
        let me = d.len() as u32;
        let src = |x: u8, from: &[u32; 40]| from[x as usize];
        if !o.zero {
            for &x in &o.reads {
                deps.push(src(x, &from));
            }
            for m in &o.mems {
                for q in 0..2 {
                    deps.push(m.regs.get(q).map_or(NONE, |&x| src(x, &from)));
                }
            }
        }
        let moved = o.moved && !o.zero;
        let maker = if moved { from[o.reads[0] as usize] } else { me };
        for &x in &o.writes {
            from[x as usize] = maker;
        }
        let b = if pair { &ops[ids[k + 1] as usize] } else { o };
        let (mut missed, mut taken) = (false, false);
        if b.flow != Flow::Next {
            if let Some(x) = ids[k + 1 + pair as usize..].iter().find(|&&x| x & MARK != MARK) {
                let to = ops[*x as usize].ip;
                taken = to != b.ip + b.len;
                let ok = match b.flow {
                    Flow::Cond => p.branch(b.ip, to, taken),
                    Flow::Indirect => p.indirect(b.ip, to),
                    Flow::Ret => true,
                    _ => {
                        p.direct(b.ip, to);
                        true
                    }
                };
                missed = !ok && !c.oracle;
            }
        }
        d.push(Dyn { op: id, addr: addr as u32, deps: at, slots: o.slots as u8, ndeps: if o.zero { 0 } else { o.reads.len() as u8 }, pair, missed, taken, rep: false });
        addr += o.mems.len();
        k += 1 + pair as usize;
    }
    let n = d.len();

    // ---- the machine
    let mut m = Caches::new(false);
    m.l1.plru = c.plru;
    let mut res = vec![NEVER; n]; // when a value can be used
    let mut left = vec![0u8; n]; // micro-operations not yet begun
    let mut done = vec![0u32; n]; // when the last begun one ends
    let mut loaded = vec![0u32; n]; // when its loads are there
    let mut loads_left = vec![0u8; n];
    let mut rs: Vec<Uop> = Vec::with_capacity(256);
    let mut idq: VecDeque<(u32, u32)> = VecDeque::new(); // instruction, first cycle for issue
    let mut idq_slots = 0usize;
    let mut rob: VecDeque<u32> = VecDeque::new();
    let (mut rob_slots, mut lb, mut ints, mut vecs) = (0usize, 0usize, 0usize, 0usize);
    let mut sq: VecDeque<St> = VecDeque::new();
    let mut done_loads: VecDeque<(u32, u64, u32, u32)> = VecDeque::new(); // instruction, address, bytes, when run: for the order of memory
    let mut trust: Vec<u8> = vec![15; ops.len()];
    let (mut fetch, mut fetch_at) = (0usize, 0u64);
    let mut wrong: Option<u32> = None; // the branch whose wrong path is being fetched
    let mut held = false; // delivery waits for a branch (wrong = 0)
    let (mut window, mut way, mut slow_left) = (u64::MAX, 0u64, false);
    let mut dsb: Vec<VecDeque<(u64, u64)>> = vec![VecDeque::new(); 32];
    let mut part = 0u8; // slots of the first instruction in the queue that are issued
    let mut commit_last = 0u32;
    let mut out: BTreeMap<u32, Sum> = BTreeMap::new();
    let mut now = 0u64;
    let (mut region, mut mk, mut retired) = (0u32, 0usize, 0usize);
    let mut tot = Sum::default();
    let mut start = Sum::default();
    let mut waiting = [0usize; 8];
    let mut rnd = 0x9E37_79B9_7F4A_7C15u64;
    let mut turn = 0usize;
    let mut part_gone = 0u8;
    let int_w: Vec<(u8, u8)> = ops
        .iter()
        .map(|o| {
            let g = o.writes.iter().filter(|&&x| x < 16).count();
            let fl = o.writes.iter().any(|&x| x >= 32);
            let v = o.writes.iter().filter(|&&x| (16..32).contains(&x)).count();
            if o.moved || o.zero { (0, 0) } else { (g.max(fl as usize) as u8, v as u8) }
        })
        .collect();
    // uops of memory kind and of the other kind in the scheduler
    let mut occ = [0usize; 2];
    let mut stuck = 0u64;
    let mut restarting = false;
    while retired < n {
        now += 1;
        let t = now as u32;
        if chill != u32::MAX && retired as u32 >= chill {
            chill = u32::MAX;
            m = Caches::new(false);
            dsb.iter_mut().for_each(|x| x.clear());
        }
        // ---- retire
        let mut room = c.gone;
        while room > 0 {
            while mk < marks.len() && marks[mk].0 as usize == retired {
                tot.cycles = now;
                (tot.miss1, tot.miss2) = (m.miss1, m.miss2);
                if region != 0 {
                    let e = out.entry(region).or_default();
                    e.cycles += tot.cycles - start.cycles;
                    e.slots += tot.slots - start.slots;
                    e.missed += tot.missed - start.missed;
                    e.miss1 += tot.miss1 - start.miss1;
                    e.miss2 += tot.miss2 - start.miss2;
                    e.clears += tot.clears - start.clears;
                    e.wrong += tot.wrong - start.wrong;
                    for q in 0..6 {
                        e.stall[q] += tot.stall[q] - start.stall[q];
                    }
                }
                region = marks[mk].1;
                start = tot.clone();
                mk += 1;
            }
            let Some(&i) = rob.front() else { break };
            let i = i as usize;
            if left[i] != 0 || done[i] >= t || part > 0 && idq.front().is_some_and(|x| x.0 as usize == i) {
                break;
            }
            let x = &d[i];
            let need = x.slots as u64 - part_gone as u64;
            if need > room {
                part_gone += room as u8;
                break;
            }
            part_gone = 0;
            room -= need;
            rob.pop_front();
            if wrong == Some(i as u32) {
                panic!("a wrong path without end: {} uops {:?} left {}", tr.insts[x.op as usize], ops[x.op as usize].alu, left[i]);
            }
            rob_slots -= x.slots as usize;
            tot.slots += x.slots as u64;
            tot.missed += x.missed as u64;
            stuck = 0;
            if !x.rep {
                let o = &ops[x.op as usize];
                for (j, me) in o.mems.iter().enumerate() {
                    if me.read {
                        lb -= 1;
                        if trust[x.op as usize] < 15 {
                            trust[x.op as usize] += 1;
                        }
                    }
                    if me.write {
                        let a = tr.addrs[x.addr as usize + j];
                        let mut q = m.line(c, a >> 6, now);
                        if (a + me.size as u64 - 1) >> 6 != a >> 6 {
                            q = q.max(m.line(c, (a + me.size as u64 - 1) >> 6, now)) + 1;
                        }
                        commit_last = (q as u32).max(commit_last + 1);
                        let s = sq.iter_mut().find(|s| s.id == i as u32 && s.at == a && s.commit == NEVER).unwrap();
                        s.commit = commit_last;
                    }
                }
                ints -= int_w[x.op as usize].0 as usize;
                vecs -= int_w[x.op as usize].1 as usize;
                while done_loads.front().is_some_and(|l| l.0 <= i as u32) {
                    done_loads.pop_front();
                }
            }
            retired += 1;
        }
        while sq.front().is_some_and(|s| s.commit <= t) {
            sq.pop_front();
        }
        // ---- pick and run
        let mut squash: Option<(u32, u64)> = None; // from which instruction, and the cycle at which delivery begins again
        let mut chosen: [Option<usize>; 8] = [None; 8];
        let mut seen = [0u32; 8];
        let mut busy = [false; 8];
        for (q, u) in rs.iter().enumerate() {
            if r.bind && r.pick == 0 && chosen[u.port as usize].is_some() {
                continue;
            }
            if u.not_before > t {
                continue;
            }
            let x = &d[u.id as usize];
            let o = &ops[x.op as usize];
            let is = |z: u32| z == NONE || res[z as usize] <= t;
            let base = x.deps as usize;
            let nr = x.ndeps as usize;
            let ready = match u.kind {
                0 => loads_left[u.id as usize] == 0 && loaded[u.id as usize] <= t && deps[base..base + nr].iter().all(|&z| is(z)),
                3 => {
                    if o.alu.is_empty() {
                        loads_left[u.id as usize] == 0 && loaded[u.id as usize] <= t && deps[base..base + nr].iter().all(|&z| is(z))
                    } else {
                        res[u.id as usize] <= t
                    }
                }
                _ => {
                    let g = base + nr + 2 * u.mem as usize;
                    is(deps[g]) && is(deps[g + 1]) && (u.kind == 2 || load_may(u, x, o, tr, &sq, &trust, r.order, t))
                }
            };
            if !ready {
                continue;
            }
            let mut take = |port: usize| {
                seen[port] += 1;
                let want = match r.pick {
                    0 => chosen[port].is_none(),
                    1 => {
                        rnd ^= rnd << 13;
                        rnd ^= rnd >> 7;
                        rnd ^= rnd << 17;
                        rnd % seen[port] as u64 == 0
                    }
                    _ => true,
                };
                if want {
                    chosen[port] = Some(q);
                }
                want
            };
            if r.bind {
                take(u.port as usize);
            } else {
                // the free port that fewest others could use
                let free = [7usize, 4, 5, 1, 0, 6, 3, 2].into_iter().find(|&port| u.mask >> port & 1 == 1 && !busy[port]);
                if let Some(port) = free {
                    busy[port] = true;
                    take(port);
                }
            }
        }
        let mut gone: Vec<usize> = chosen.iter().flatten().copied().collect();
        gone.sort_unstable();
        for &q in &gone {
            let u = rs[q];
            let i = u.id as usize;
            let x = &d[i];
            let o = &ops[x.op as usize];
            let ghost = wrong.is_some_and(|w| u.id > w);
            match u.kind {
                1 => {
                    let me = &o.mems[u.mem as usize];
                    let a = tr.addrs[x.addr as usize + u.mem as usize];
                    let hit = c.l1 + me.vector as u64;
                    let (l0, l1) = (a >> 6, (a + me.size as u64 - 1) >> 6);
                    let look = !ghost || r.wrong == 2;
                    let mut e = if look { m.line(c, l0, now) } else { now } + hit;
                    if o.pre {
                        e = now + 1;
                    }
                    if l1 != l0 {
                        e = e.max(if look { m.line(c, l1, now + 1) } else { now + 1 } + hit + 4);
                    }
                    let mut far = false;
                    for s in sq.iter().rev() {
                        if s.id >= u.id || s.commit <= t {
                            continue;
                        }
                        if s.at < a + me.size as u64 && a < s.at + s.size as u64 {
                            e = now + hit + (s.at > a || a + me.size as u64 > s.at + s.size as u64) as u64;
                            break;
                        }
                        if c.alias > 0 && !far && (s.at ^ a) >> 12 != 0 {
                            let (y, z) = (s.at & 4095, a & 4095);
                            if y < z + me.size as u64 && z < y + s.size as u64 {
                                far = true;
                                e += c.alias;
                            }
                        }
                    }
                    let e = e as u32;
                    loaded[i] = loaded[i].max(e);
                    loads_left[i] -= 1;
                    done[i] = done[i].max(e);
                    if loads_left[i] == 0 && o.alu.is_empty() && !x.pair {
                        // (its other operands, if any, were ready or are waited for by its readers)
                        res[i] = loaded[i].max(deps[x.deps as usize..x.deps as usize + x.ndeps as usize].iter().map(|&z| if z == NONE || res[z as usize] == NEVER { 0 } else { res[z as usize] }).max().unwrap_or(0));
                    }
                    if r.order {
                        done_loads.push_back((u.id, a, me.size, t));
                    }
                }
                0 => {
                    let e = t + if u.first && !x.pair { o.lat as u32 } else { 1 };
                    done[i] = done[i].max(e);
                    // the value when all of its micro-operations have run
                    let others = rs.iter().enumerate().any(|(z, w)| w.id == u.id && w.kind == 0 && z != q && !gone.iter().any(|&g| g == z && g < q));
                    if !others {
                        res[i] = done[i];
                    }
                    let b = x.missed && !others;
                    if b && !ghost {
                        // the branch is known: what came after it goes
                        squash = Some((u.id + 1, now + c.restart - 1));
                    }
                }
                2 => {
                    let a = tr.addrs[x.addr as usize + u.mem as usize];
                    let s = sq.iter_mut().find(|s| s.id == u.id && s.at == a && s.sta == NEVER).unwrap();
                    s.sta = t + 1;
                    done[i] = done[i].max(t + 1);
                    if r.order && !ghost {
                        let size = s.size;
                        let hurt = done_loads.iter().filter(|l| l.0 > u.id && l.1 < a + size as u64 && a < l.1 + l.2 as u64)
                            // (not if a younger store than this one gave the load its bytes)
                            .filter(|l| !sq.iter().any(|s| s.id > u.id && s.id < l.0 && s.at <= l.1 && l.1 + l.2 as u64 <= s.at + s.size as u64 && s.sta <= l.3))
                            .map(|l| l.0).min();
                        if let Some(h) = hurt {
                            trust[d[h as usize].op as usize] = 0;
                            tot.clears += 1;
                            if squash.is_none_or(|s| h < s.0) {
                                squash = Some((h, now + r.clear));
                            }
                        }
                    }
                }
                _ => {
                    let a = tr.addrs[x.addr as usize + u.mem as usize];
                    let s = sq.iter_mut().find(|s| s.id == u.id && s.at == a && s.std == NEVER).unwrap();
                    s.std = t + 1;
                    done[i] = done[i].max(t + 1);
                }
            }
            left[i] -= 1;
            waiting[u.port as usize] -= 1;
            occ[(u.kind == 1 || u.kind == 2) as usize] -= 1;
        }
        for &q in gone.iter().rev() {
            rs.remove(q);
        }
        if let Some((to, at)) = squash {
            // everything from `to` on leaves the machine and is fetched again
            for u in rs.iter().filter(|u| u.id >= to) {
                waiting[u.port as usize] -= 1;
                occ[(u.kind == 1 || u.kind == 2) as usize] -= 1;
            }
            rs.retain(|u| u.id < to);
            while rob.back().is_some_and(|&i| i >= to) {
                let i = rob.pop_back().unwrap() as usize;
                let x = &d[i];
                rob_slots -= x.slots as usize;
                tot.wrong += x.slots as u64;
                if !x.rep {
                    lb -= ops[x.op as usize].mems.iter().filter(|m| m.read).count();
                    ints -= int_w[x.op as usize].0 as usize;
                    vecs -= int_w[x.op as usize].1 as usize;
                }
                (res[i], left[i], done[i], loaded[i], loads_left[i]) = (NEVER, 0, 0, 0, 0);
            }
            sq.retain(|s| s.id < to);
            done_loads.retain(|l| l.0 < to);
            if idq.front().is_some_and(|x| x.0 >= to) {
                part = 0;
            }
            while idq.back().is_some_and(|x| x.0 >= to) {
                let (i, _) = idq.pop_back().unwrap();
                idq_slots -= d[i as usize].slots as usize;
            }
            fetch = to as usize;
            fetch_at = at;
            if wrong.is_some_and(|w| w >= to.saturating_sub(1)) {
                wrong = None;
                held = false;
            }
            window = u64::MAX;
            restarting = true;
        }
        // ---- issue
        let mut room = c.issue as u8;
        let mut why = usize::MAX;
        let snap = waiting;
        while room > 0 {
            let Some(&(i, at)) = idq.front() else {
                why = if restarting { 1 } else { 0 };
                break;
            };
            if at > t {
                why = if restarting { 1 } else { 0 };
                break;
            }
            restarting = false;
            let x = &d[i as usize];
            let o = &ops[x.op as usize];
            if part == 0 {
                let us = if x.rep || o.zero || o.moved { 0 } else { o.alu.len().max(x.pair as usize) };
                let (nl, ns) = if x.rep { (0, 0) } else { (o.mems.iter().filter(|m| m.read).count(), o.mems.iter().filter(|m| m.write).count()) };
                if rob_slots + x.slots as usize > c.rob {
                    why = 2;
                    break;
                }
                let full = if r.memrs > 0 { occ[1] + nl + ns > r.memrs || occ[0] + us + ns > c.rs - r.memrs } else { occ[0] + occ[1] + us + nl + 2 * ns > c.rs };
                if full {
                    why = 3;
                    break;
                }
                if lb + nl > c.loads || sq.len() + ns > c.stores {
                    why = 4;
                    break;
                }
                let (wi, wv) = if x.rep { (0, 0) } else { int_w[x.op as usize] };
                if ints + wi as usize > r.ints || vecs + wv as usize > r.vecs {
                    why = 5;
                    break;
                }
                // enters
                rob.push_back(i);
                rob_slots += x.slots as usize;
                lb += nl;
                ints += wi as usize;
                vecs += wv as usize;
                let id = i as usize;
                left[id] = (us + nl + 2 * ns) as u8;
                loads_left[id] = nl as u8;
                done[id] = t;
                if us + nl == 0 {
                    res[id] = t; // (a push's new stack pointer)
                }
                if x.rep {
                    for j in 0..o.mems.len() {
                        m.line(c, tr.addrs[x.addr as usize + j] >> 6, now);
                    }
                }
                let slot = c.issue as u8 - room;
                let mut bind = |mask: u16, turn: &mut usize| -> u8 {
                    if mask == 0b1100 {
                        *turn ^= 1;
                        return 2 + *turn as u8;
                    }
                    let mut least = [(usize::MAX, 99usize); 2];
                    for q in (0..8).rev().filter(|q| mask >> q & 1 == 1) {
                        if snap[q] < least[0].0 {
                            least = [(snap[q], q), least[0]];
                        } else if snap[q] < least[1].0 {
                            least[1] = (snap[q], q);
                        }
                    }
                    if slot & 1 == 1 && least[1].1 != 99 && least[1].0 < least[0].0 + 3 { least[1].1 as u8 } else { least[0].1 as u8 }
                };
                let mut add = |kind: u8, mask: u16, mem: u8, first: bool, turn: &mut usize| {
                    let port = bind(mask, turn);
                    waiting[port as usize] += 1;
                    occ[(kind == 1 || kind == 2) as usize] += 1;
                    rs.push(Uop { id: i, kind, port, mask, mem, first, not_before: t + 1 });
                };
                if us + nl + ns > 0 {
                    for (j, me) in o.mems.iter().enumerate() {
                        if me.read {
                            add(1, 0b1100, j as u8, false, &mut turn);
                        }
                    }
                    if x.pair {
                        add(0, 0b100_0001, 0, true, &mut turn);
                    } else if us > 0 {
                        for (j, &mask) in o.alu.iter().enumerate() {
                            add(0, mask, 0, j == 0, &mut turn);
                        }
                    }
                    for (j, me) in o.mems.iter().enumerate() {
                        if me.write {
                            add(2, o.sta, j as u8, false, &mut turn);
                            add(3, 0b1_0000, j as u8, false, &mut turn);
                            sq.push_back(St { id: i, at: tr.addrs[x.addr as usize + j], size: me.size, sta: NEVER, std: NEVER, commit: NEVER });
                        }
                    }
                }
            }
            let take = room.min(x.slots - part);
            part += take;
            room -= take;
            if part == x.slots {
                part = 0;
                idq.pop_front();
                idq_slots -= x.slots as usize;
            } else {
                break;
            }
        }
        if why != usize::MAX {
            tot.stall[why] += room as u64;
        }
        // ---- delivery
        if now >= fetch_at && !held {
            let (mut got, mut lines, mut bytes) = (0u64, 0u64, 0u64);
            let fresh = window == u64::MAX;
            let mut new = fresh;
            while fetch < n && idq_slots < c.idq {
                let x = &d[fetch];
                let o = &ops[x.op as usize];
                let s = x.slots as u64;
                let w = o.ip >> 5;
                if w != window || new {
                    // another window: from the cache of decoded instructions, or not
                    let mut slow = legacy.contains(&w);
                    if r.dsb && !slow {
                        let set = &mut dsb[(w % 32) as usize];
                        if let Some(q) = set.iter().position(|e| e.0 == w) {
                            let e = set.remove(q).unwrap();
                            set.push_front(e);
                        } else {
                            slow = true;
                            let need = ways[&w].div_ceil(6).max(1);
                            if need <= 3 {
                                set.push_front((w, need));
                                while set.iter().map(|e| e.1).sum::<u64>() > 8 {
                                    set.pop_back();
                                }
                            }
                        }
                    }
                    if slow != slow_left && (got > 0 || slow) {
                        // the two ways of delivery do not share a cycle, and the change costs two
                        slow_left = slow;
                        window = w;
                        new = false;
                        way = 0;
                        fetch_at = now + if slow { 2 } else { 1 };
                        if got > 0 || slow {
                            break;
                        }
                    }
                    slow_left = slow;
                    if !slow && lines == 2 {
                        break;
                    }
                    lines += 1;
                    window = w;
                    new = false;
                    way = 0;
                } else if got == 0 {
                    lines = 1; // the rest of a window from the cycle before
                    if way + s > 6 {
                        way = 0;
                    }
                } else if !slow_left && way + s > 6 {
                    if lines == 2 {
                        break;
                    }
                    lines += 1;
                    way = 0;
                }
                let most = if slow_left { 4 } else { c.width.max(s) };
                bytes += o.len;
                if got + s > most && got > 0 || slow_left && bytes > 16 && got > 0 {
                    break;
                }
                got += s;
                way += s;
                idq.push_back((fetch as u32, t + 1));
                idq_slots += s as usize;
                fetch += 1;
                if x.missed && wrong.is_none() {
                    wrong = Some(fetch as u32 - 1);
                    window = u64::MAX;
                    if r.wrong == 0 {
                        held = true;
                    }
                    break;
                }
                if x.taken {
                    window = u64::MAX;
                    break;
                }
            }
        }
        stuck += 1;
        if stuck > 5000 {
            let i = *rob.front().unwrap_or(&0) as usize;
            panic!("stuck at {retired} of {n}, cycle {now}: left {} done {} rs {} idq {} fetch {} at {} held {held} wrong {wrong:?} {:?}", left[i], done[i], rs.len(), idq.len(), fetch, fetch_at, tr.insts[d[i].op as usize].to_string());
        }
    }
    while mk < marks.len() {
        if region != 0 {
            let e = out.entry(region).or_default();
            e.cycles += now - start.cycles;
            e.slots += tot.slots - start.slots;
            e.missed += tot.missed - start.missed;
            e.miss1 += m.miss1 - start.miss1;
            e.clears += tot.clears - start.clears;
            e.wrong += tot.wrong - start.wrong;
        }
        (tot.cycles, tot.miss1, tot.miss2) = (now, m.miss1, m.miss2);
        start = tot.clone();
        region = marks[mk].1;
        mk += 1;
    }
    out
}

/// Whether the stores before it let a load run
#[allow(clippy::too_many_arguments)]
fn load_may(u: &Uop, x: &Dyn, o: &Op, tr: &Trace, sq: &VecDeque<St>, trust: &[u8], order: bool, t: u32) -> bool {
    let me = &o.mems[u.mem as usize];
    let a = tr.addrs[x.addr as usize + u.mem as usize];
    let careful = order && trust[x.op as usize] < 15;
    for s in sq.iter().rev() {
        if s.id >= u.id || s.commit <= t {
            continue;
        }
        if s.sta > t {
            if careful {
                return false;
            }
            if order {
                continue; // unknown: the load goes on, and may be wrong
            }
        }
        if s.at < a + me.size as u64 && a < s.at + s.size as u64 {
            return if s.at <= a && a + me.size as u64 <= s.at + s.size as u64 { s.std <= t } else { false };
        }
    }
    true
}

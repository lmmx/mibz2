//! The core: one pass over the trace in program order, each micro-operation given the times it is
//! delivered, issued, dispatched and retired under the machine's widths, queues, ports, caches and
//! branch predictor. (Older operations take ports first, as the scheduler does.)
use crate::predict::Predictor;
use crate::table::Table;
use crate::trace::{mem_ops, Trace, MARK};
use iced_x86::{
    FlowControl, Instruction, InstructionInfoFactory, InstructionInfoOptions, Mnemonic, OpAccess,
    OpKind, Register, RflagsBits,
};
use std::collections::BinaryHeap;

#[derive(Clone, Debug)]
pub struct Config {
    pub issue: u64,
    pub rob: usize,
    pub rs: usize,
    pub idq: usize,
    pub loads: usize,
    pub stores: usize,
    pub fills: usize,
    /// from a mispredicted branch's dispatch to the first right instruction's issue
    pub restart: u64,
    pub l1: u64,
    pub l2: u64,
    pub l3: u64,
    pub tlb: u64,
    /// windows with a jump touching their end go through the slow decoders (over-priced: see README)
    pub jcc: bool,
    pub prefetch: bool,
    /// perfect branch prediction (a what-if)
    pub oracle: bool,
    /// every load hits L1 (a what-if)
    pub flat: bool,
    /// delivery takes from two windows a cycle
    pub two: bool,
    /// delivery by ways of six, two a cycle, as uiCA has it for Skylake
    pub way: bool,
    /// Golden Cove-like ports and caches
    pub glc: bool,
    pub width: u64,
    /// a micro-operation's port is chosen when it is issued, by the ports' queues, as the renamer does
    pub bind: bool,
    pub shift: u32,
    /// values that several integer registers may share before a move is executed (99: any number)
    pub share: usize,
    /// slots retired a cycle
    pub gone: u64,
    /// a shared value is let go when one holder is left (else when none is)
    pub loose: bool,
    /// cycles more for a load whose low 12 address bits overlap an older store that is still in the buffer, at another address
    pub alias: u64,
    pub plru: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            issue: 4,
            rob: 224,
            rs: 97,
            idq: 64,
            loads: 72,
            stores: 56,
            fills: 12,
            restart: 15,
            l1: 5,
            l2: 14,
            l3: 55,
            tlb: 7,
            jcc: false,
            prefetch: true,
            oracle: false,
            flat: false,
            two: false,
            way: true,
            glc: false,
            width: 6,
            bind: true,
            shift: 5,
            share: 4,
            gone: 4,
            loose: false,
            alias: 0,
            plru: false,
        }
    }
}

impl Config {
    fn lports(&self) -> u16 {
        if self.glc { 0b1000_0000_1100 } else { 0b1100 }
    }
}

const NREG: usize = 40;
const CF: u8 = 32;
const ZF: u8 = 33;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flow {
    Next,
    Cond,
    Direct,
    Indirect,
    Call,
    Ret,
}

pub struct Mem {
    pub regs: Vec<u8>,
    pub size: u32,
    pub read: bool,
    pub write: bool,
    pub vector: u32,
}

pub struct Op {
    pub slots: u64,
    pub reads: Vec<u8>,
    pub writes: Vec<u8>,
    pub mems: Vec<Mem>,
    pub alu: Vec<u16>,
    pub sta: u16,
    pub lat: u64,
    pub pre: bool,
    pub moved: bool,
    pub zero: bool,
    pub flow: Flow,
    /// may fuse with a following conditional branch: 1 = test/and, 2 = cmp/add/sub, 3 = inc/dec
    pub head: u8,
    pub cond: u8,
    pub rep: bool,
    pub ip: u64,
    pub len: u64,
}

fn canon(r: Register) -> Option<u8> {
    if r.is_gpr() {
        return Some(r.full_register().number() as u8);
    }
    if r.is_vector_register() {
        return Some(16 + r.number() as u8 % 16);
    }
    None
}

pub fn build(t: &Table, i: &Instruction, f: &mut InstructionInfoFactory, miss: &mut Vec<String>, glc: bool) -> Op {
    let mops = mem_ops(f, i);
    let indexed = mops.iter().any(|m| m.index != Register::None);
    let form = t.find(i);
    if form.is_none() && !matches!(i.mnemonic(), Mnemonic::Nop | Mnemonic::Endbr64) {
        let k = Table::key(i);
        if !miss.contains(&k) {
            miss.push(k);
        }
    }
    let info = f.info_options(i, InstructionInfoOptions::NONE);
    let (mut reads, mut writes) = (Vec::new(), Vec::new());
    let read = |a: OpAccess| {
        matches!(a, OpAccess::Read | OpAccess::ReadWrite | OpAccess::CondRead | OpAccess::ReadCondWrite | OpAccess::CondWrite)
    };
    let write = |a: OpAccess| {
        matches!(a, OpAccess::Write | OpAccess::ReadWrite | OpAccess::CondWrite | OpAccess::ReadCondWrite)
    };
    let explicit: Vec<(Register, OpAccess)> = (0..i.op_count())
        .filter(|&k| i.op_kind(k) == OpKind::Register)
        .map(|k| (i.op_register(k), info.op_access(k)))
        .collect();
    for &(r, a) in &explicit {
        if let Some(c) = canon(r) {
            // an 8- or 16-bit write merges with the rest of the register
            if read(a) || write(a) && r.is_gpr() && r.size() < 4 {
                reads.push(c);
            }
            if write(a) {
                writes.push(c);
            }
        }
    }
    for u in info.used_registers() {
        let Some(c) = canon(u.register()) else { continue };
        let addr = mops.iter().any(|m| canon(m.base) == Some(c) || canon(m.index) == Some(c));
        if read(u.access()) && !addr && !reads.contains(&c) {
            reads.push(c);
        }
        if write(u.access()) && !writes.contains(&c) {
            writes.push(c);
        }
    }
    let bits = |b: u32| {
        let mut v = Vec::new();
        if b & RflagsBits::CF != 0 {
            v.push(CF);
        }
        if b & !(RflagsBits::CF | RflagsBits::AF) != 0 {
            v.push(ZF);
        }
        v
    };
    reads.extend(bits(i.rflags_read()));
    writes.extend(bits(i.rflags_modified()));
    let same = explicit.len() >= 2 && {
        let s = &explicit[explicit.len() - 2..];
        s[0].0 == s[1].0
    };
    use Mnemonic::*;
    let zero = same
        && mops.is_empty()
        && matches!(i.mnemonic(), Xor | Sub | Vpxor | Vxorps | Pxor | Xorps | Vpsubb | Vpsubw | Vpsubd | Vpsubq | Vpcmpgtb | Vpcmpgtd)
        && explicit.iter().all(|e| e.0.size() >= 4);
    let regs_only = mops.is_empty() && explicit.len() == 2 && explicit[0].0 != explicit[1].0;
    let moved = regs_only
        && match i.mnemonic() {
            Mov => explicit[0].0.size() >= 4 && i.op1_kind() == OpKind::Register,
            Movzx => explicit[1].0.is_gpr8() && explicit[1].0.number() < 100 && !matches!(explicit[1].0, Register::AH | Register::BH | Register::CH | Register::DH),
            Vmovdqa | Vmovdqu | Vmovaps | Vmovups | Movdqa | Movaps | Movups | Movdqu | Vmovapd | Movapd => true,
            _ => false,
        };
    let flow = match i.flow_control() {
        FlowControl::ConditionalBranch => Flow::Cond,
        FlowControl::UnconditionalBranch => Flow::Direct,
        FlowControl::IndirectBranch => Flow::Indirect,
        FlowControl::Call | FlowControl::IndirectCall => Flow::Call,
        FlowControl::Return => Flow::Ret,
        _ => Flow::Next,
    };
    let (mut alu, mut sta): (Vec<u16>, u16) = (Vec::new(), 0b1000_1100);
    let (slots, lat, fuses) = match &form {
        Some(fm) => {
            let ports = if indexed { &fm.ports_indexed } else { &fm.ports };
            let nr = mops.iter().filter(|m| m.read).count() as u32;
            let nw = mops.iter().filter(|m| m.write).count() as u32;
            let (mut lr, mut lw) = (nr, nw);
            for &(n, m) in ports {
                for _ in 0..n {
                    match m {
                        0b1100 if lr > 0 => lr -= 1,
                        0b1100 | 0b1000_1100 if lw > 0 => {
                            lw -= 1;
                            sta = m as u16;
                        }
                        0b1_0000 => {}
                        _ => alu.push(m as u16),
                    }
                }
            }
            if indexed {
                sta = 0b1100;
            }
            (if indexed { fm.slots_indexed } else { fm.slots } as u64, fm.latency.max(1) as u64, fm.fuses)
        }
        None if matches!(i.mnemonic(), Nop | Endbr64) => (1, 1, false),
        None => {
            alu.push(if explicit.iter().any(|e| e.0.is_vector_register()) { 0b10_0011 } else { 0b110_0011 });
            (1, 1, false)
        }
    };
    if glc {
        let v = explicit.iter().any(|e| e.0.is_vector_register());
        for m in &mut alu {
            *m = match *m {
                0b110_0011 => 0b100_0110_0011, // integer: p0 1 5 6 10
                0b10_0010 if !v => 0b100_0010_0010,
                0b10_0000 if matches!(i.mnemonic(), Vpshufb | Vpalignr | Vpshufd | Vpunpcklbw | Vpunpcklqdq | Vpunpckhbw | Pshufb | Vpslldq | Vpsrldq) => 0b10_0010,
                x => x,
            };
        }
        sta = 0b1_1000_0000;
    }
    let head = if !fuses {
        0
    } else {
        match i.mnemonic() {
            Test | And => 1,
            Cmp | Add | Sub => 2,
            Inc | Dec => 3,
            _ => 0,
        }
    };
    let cond = match i.mnemonic() {
        Js | Jns | Jo | Jno | Jp | Jnp => 1,
        Jb | Jae | Ja | Jbe => 2,
        _ => 0,
    };
    Op {
        slots: slots.max(1),
        reads,
        writes,
        mems: mops
            .iter()
            .map(|m| Mem {
                regs: [m.base, m.index].iter().filter_map(|&r| canon(r)).collect(),
                size: m.size.max(1),
                read: m.read,
                write: m.write,
                vector: match m.size {
                    32 => 2,
                    _ if explicit.iter().any(|e| e.0.is_vector_register()) => 1,
                    _ => 0,
                },
            })
            .collect(),
        alu,
        sta,
        lat,
        moved,
        zero,
        flow,
        head,
        cond,
        pre: i.mnemonic() == Mnemonic::Prefetcht0,
        rep: i.has_rep_prefix() && matches!(i.mnemonic(), Movsb | Stosb | Movsq | Stosq | Movsd | Stosd),
        ip: i.ip(),
        len: i.len() as u64,
    }
}

pub struct Level {
    sets: usize,
    ways: usize,
    tag: Vec<u64>,
    ready: Vec<u64>,
    used: Vec<u64>,
    tick: u64,
    pub plru: bool,
    tree: Vec<u8>,
}

impl Level {
    fn new(sets: usize, ways: usize) -> Level {
        Level { sets, ways, tag: vec![u64::MAX; sets * ways], ready: vec![0; sets * ways], used: vec![0; sets * ways], tick: 0, plru: false, tree: vec![0; sets] }
    }
    fn touch(&mut self, s: usize, w: usize) {
        // tree of eight ways: bits point away from the way just used
        let t = &mut self.tree[s];
        let (a, b, c) = (w >> 2 & 1, w >> 1 & 1, w & 1);
        let set = |t: &mut u8, k: usize, v: usize| *t = *t & !(1 << k) | ((v as u8 ^ 1) << k);
        set(t, 0, a);
        set(t, 1 + a, b);
        set(t, 3 + 2 * a + b, c);
    }
    fn victim(&self, s: usize) -> usize {
        let t = self.tree[s] as usize;
        let a = t & 1;
        let b = t >> (1 + a) & 1;
        let c = t >> (3 + 2 * a + b) & 1;
        a << 2 | b << 1 | c
    }
    fn find(&mut self, line: u64) -> Option<u64> {
        let s = (line as usize % self.sets) * self.ways;
        self.tick += 1;
        for w in s..s + self.ways {
            if self.tag[w] == line {
                self.used[w] = self.tick;
                if self.plru {
                    self.touch(s / self.ways, w - s);
                }
                return Some(self.ready[w]);
            }
        }
        None
    }
    fn put(&mut self, line: u64, ready: u64) {
        let s = (line as usize % self.sets) * self.ways;
        self.tick += 1;
        let w = if self.plru {
            let w = (s..s + self.ways).find(|&w| self.tag[w] == u64::MAX).unwrap_or(s + self.victim(s / self.ways));
            self.touch(s / self.ways, w - s);
            w
        } else {
            (s..s + self.ways).min_by_key(|&w| self.used[w]).unwrap()
        };
        (self.tag[w], self.ready[w], self.used[w]) = (line, ready, self.tick);
    }
}

pub struct Caches {
    pub l1: Level,
    pub l2: Level,
    pub l3: Level,
    pub tlb: Level,
    /// page -> last line within it, for the two prefetchers
    pub recent: Vec<(u64, u64, u32)>,
    pub fills: BinaryHeap<std::cmp::Reverse<u64>>,
    pub miss1: u64,
    pub miss2: u64,
    pub misst: u64,
}

fn physical(line: u64) -> u64 {
    let page = line >> 6;
    let mut h = page.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 32;
    (h & 0xff_ffff) << 6 | line & 63
}

impl Caches {
    pub fn new(glc: bool) -> Caches {
        Caches {
            l1: Level::new(64, if glc { 12 } else { 8 }),
            l2: if glc { Level::new(2048, 16) } else { Level::new(1024, 4) },
            l3: Level::new(20480, 16),
            tlb: Level::new(16, 4),
            recent: vec![(u64::MAX, 0, 0); 32],
            fills: BinaryHeap::new(),
            miss1: 0,
            miss2: 0,
            misst: 0,
        }
    }

    /// When a line asked for at `now` can be read, beyond the hit latency
    pub fn line(&mut self, c: &Config, line: u64, now: u64) -> u64 {
        if c.flat {
            return now;
        }
        let mut at = now;
        if self.tlb.find(line >> 6).is_none() {
            self.tlb.put(line >> 6, 0);
            self.misst += 1;
            at += c.tlb;
        }
        let hit = self.l1.find(line);
        let done = match hit {
            Some(r) => at.max(r),
            None => {
                self.miss1 += 1;
                while self.fills.len() >= c.fills {
                    let std::cmp::Reverse(t) = self.fills.pop().unwrap();
                    at = at.max(t);
                }
                let r = self.below(c, line, at);
                self.fills.push(std::cmp::Reverse(r));
                self.l1.put(line, r);
                r
            }
        };
        if c.prefetch {
            self.ahead(c, line, at, hit.is_none());
        }
        done
    }

    fn below(&mut self, c: &Config, line: u64, at: u64) -> u64 {
        let p = physical(line);
        match self.l2.find(p) {
            Some(r) => (at + c.l2 - c.l1).max(r),
            None => {
                self.miss2 += 1;
                // everything a stage reads was in the shared cache or was brought there
                let r = at + c.l3 - c.l1;
                if self.l3.find(p).is_none() {
                    self.l3.put(p, 0);
                }
                self.l2.put(p, r);
                r
            }
        }
    }

    fn ahead(&mut self, c: &Config, line: u64, at: u64, missed: bool) {
        let page = line >> 6;
        let k = match self.recent.iter().position(|r| r.0 == page) {
            Some(k) => k,
            None => {
                self.recent.pop();
                self.recent.insert(0, (page, line, 0));
                return;
            }
        };
        let (_, last, n) = self.recent.remove(k);
        let n = if line == last + 1 { (n + 1).min(8) } else if line == last { n } else { 0 };
        self.recent.insert(0, (page, line, n));
        if line == last {
            return;
        }
        if n >= 1 && (line + 1) >> 6 == page && self.l1.find(line + 1).is_none() {
            let r = self.below(c, line + 1, at);
            self.l1.put(line + 1, r);
        }
        if missed && n >= 2 {
            for d in 2..2 + n as u64 {
                if (line + d) >> 6 != page {
                    break;
                }
                let p = physical(line + d);
                if self.l2.find(p).is_none() {
                    self.l2.put(p, at + c.l3 - c.l1);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Stored {
    at: u64,
    size: u32,
    data: u64,
    commit: u64,
}

#[derive(Clone, Default, Debug)]
pub struct Totals {
    pub cycles: u64,
    pub insts: u64,
    pub slots: u64,
    pub branches: u64,
    pub missed: u64,
    pub miss1: u64,
    pub miss2: u64,
    pub misst: u64,
    pub alias: u64,
    pub moves: u64,
    /// cycles lost waiting for: delivery, a restart, the reorder buffer, the scheduler, load or store buffers
    pub stall: [u64; 5],
}

pub struct Report {
    pub regions: std::collections::BTreeMap<u32, Totals>,
    /// per static instruction: executions, retirement cycles, mispredicts
    pub per: Vec<(u64, u64, u64)>,
    pub unknown: Vec<String>,
    /// first-level misses per static instruction
    pub l1: Vec<u64>,
}

struct Ring {
    at: Vec<u64>,
    k: usize,
}
impl Ring {
    fn new(n: usize) -> Ring {
        Ring { at: vec![0; n], k: 0 }
    }
    fn oldest(&self) -> u64 {
        self.at[self.k]
    }
    fn push(&mut self, t: u64) {
        self.at[self.k] = t;
        self.k = (self.k + 1) % self.at.len();
    }
}

const SPAN: usize = 1 << 14;

struct Ports {
    /// cycle at which each cell was taken, plus one
    taken: Vec<[u64; 12]>,
    load: [f64; 12],
    stamp: u64,
    bind: bool,
    /// dispatch times of the micro-operations bound to each port and not yet gone
    queue: [BinaryHeap<std::cmp::Reverse<u64>>; 12],
    now: u64,
    snap: [usize; 12],
    snap_at: u64,
    turn: usize,
    slot: u64,
}

impl Ports {
    fn dispatch(&mut self, mask: u16, from: u64) -> u64 {
        // the least used port of late, then the earliest free cycle on it or on a better one
        if self.bind {
            if self.snap_at != self.now {
                self.snap_at = self.now;
                for q in 0..12 {
                    while self.queue[q].peek().is_some_and(|x| x.0 < self.now) {
                        self.queue[q].pop();
                    }
                    self.snap[q] = self.queue[q].len();
                }
            }
            let mut least = [(usize::MAX, 99usize); 2];
            for q in (0..12).rev() {
                if mask >> q & 1 == 0 {
                    continue;
                }
                let u = self.snap[q];
                if u < least[0].0 {
                    least = [(u, q), least[0]];
                } else if u < least[1].0 {
                    least[1] = (u, q);
                }
            }
            let p = if mask == 0b1100 {
                self.turn ^= 1;
                2 + self.turn
            } else if self.slot & 1 == 1 && least[1].1 != 99 && least[1].0 < least[0].0 + 3 {
                least[1].1
            } else {
                least[0].1
            };
            let mut t = from;
            while self.taken[t as usize % SPAN][p] == t + 1 {
                t += 1;
            }
            self.taken[t as usize % SPAN][p] = t + 1;
            self.queue[p].push(std::cmp::Reverse(t));
            return t;
        }
        let mut best = (u64::MAX, f64::MAX, 0);
        for p in 0..12 {
            if mask >> p & 1 == 0 {
                continue;
            }
            let mut t = from;
            while self.taken[t as usize % SPAN][p] == t + 1 {
                t += 1;
            }
            if (t, self.load[p]) < (best.0, best.1) {
                best = (t, self.load[p], p);
            }
        }
        let (t, _, p) = best;
        self.taken[t as usize % SPAN][p] = t + 1;
        if from > self.stamp {
            let k = 0.9f64.powi((from - self.stamp).min(64) as i32);
            self.load.iter_mut().for_each(|x| *x *= k);
            self.stamp = from;
        }
        self.load[p] += 1.0;
        t
    }
}

pub fn run(tr: &Trace, c: &Config) -> Report {
    let table = Table::load();
    let mut f = InstructionInfoFactory::new();
    let mut unknown = Vec::new();
    let ops: Vec<Op> = tr.insts.iter().map(|i| build(&table, i, &mut f, &mut unknown, c.glc)).collect();
    // windows of 32 bytes the micro-op cache may not hold (a jump touching their end)
    let mut legacy = std::collections::HashSet::new();
    if c.jcc {
        let at: std::collections::HashMap<u64, usize> = ops.iter().enumerate().map(|(k, o)| (o.ip + o.len, k)).collect();
        for o in &ops {
            if o.flow == Flow::Next {
                continue;
            }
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

    let mut ready = [0u64; NREG];
    // for `share`: the value each integer register holds, and the shared values' remaining holders
    let mut holds: [u64; 16] = std::array::from_fn(|k| k as u64);
    let mut fresh = 16u64;
    let mut shared: Vec<(u64, u32)> = Vec::new();
    let mut let_go: Vec<u64> = Vec::new();
    let mut p = Predictor::default();
    let mut m = Caches::new(c.glc);
    m.l1.plru = c.plru;
    let mut ports = Ports { taken: vec![[0; 12]; SPAN], load: [0.0; 12], stamp: 0, bind: c.bind, queue: Default::default(), now: 0, snap: [0; 12], snap_at: u64::MAX, turn: 0, slot: 0 };
    let (mut fe, mut fe_n, mut window, mut fe_legacy) = (0u64, 0u64, u64::MAX, false);
    let mut fe_bytes = 0u64;
    let mut second = false;
    let (mut rem, mut got, mut way, mut start) = (0u64, 0u64, 0u64, true);
    let mut slot = 0u64;
    let mut idq = Ring::new(c.idq);
    let mut rob = Ring::new(c.rob);
    let mut lbuf = Ring::new(c.loads);
    let mut sbuf = Ring::new(c.stores);
    let mut rs: BinaryHeap<std::cmp::Reverse<u64>> = BinaryHeap::new();
    let mut retire = 0u64; // in quarter cycles
    let mut commit = 0u64;
    let mut stores = [Stored::default(); 64];
    let mut sk = 0usize;
    let mut restart = 0u64;
    let mut report = Report { regions: Default::default(), per: vec![(0, 0, 0); ops.len()], unknown, l1: vec![0; ops.len()] };
    let mut region = 0u32;
    let mut entered = (0u64, Totals::default());
    let mut tot = Totals::default();
    let mut addr = 0usize;
    let mut k = 0usize;
    let n = tr.ids.len();
    while k < n {
        let id = tr.ids[k];
        if id & MARK == MARK {
            let now = retire / c.gone;
            tot.miss1 = m.miss1;
            tot.miss2 = m.miss2;
            tot.misst = m.misst;
            if region != 0 {
                let r = report.regions.entry(region).or_default();
                let e = &entered.1;
                r.cycles += now - entered.0;
                r.insts += tot.insts - e.insts;
                r.slots += tot.slots - e.slots;
                r.branches += tot.branches - e.branches;
                r.missed += tot.missed - e.missed;
                r.miss1 += tot.miss1 - e.miss1;
                r.miss2 += tot.miss2 - e.miss2;
                r.misst += tot.misst - e.misst;
                r.moves += tot.moves - e.moves;
                r.alias += tot.alias - e.alias;
                for s in 0..5 {
                    r.stall[s] += tot.stall[s] - e.stall[s];
                }
            }
            region = id & 0xffff;
            entered = (now, tot.clone());
            k += 1;
            continue;
        }
        let o = &ops[id as usize];
        let miss_before = m.miss1;
        // `rep movsb` and `rep stosb` come as an instruction a byte: 32 of them are one move
        if o.rep && k > 0 && tr.ids[k - 1] == id {
            let a = tr.addrs[addr];
            if a % 32 == 0 {
                slot += 1;
                tot.slots += 1;
                for j in 0..o.mems.len() {
                    let b = tr.addrs[addr + j];
                    m.line(c, b >> 6, slot / c.issue);
                }
                let before = retire;
                retire = retire.max((slot / c.issue + 1) * c.gone);
                report.per[id as usize].1 += retire - before;
            }
            report.per[id as usize].0 += 1;
            addr += o.mems.len();
            k += 1;
            continue;
        }
        let next = tr.ids[k + 1..].iter().find(|&&x| x & MARK != MARK).copied();
        // a compare and its branch are one micro-operation
        let pair = o.head != 0 && k + 1 < n && tr.ids[k + 1] & MARK != MARK && {
            let b = &ops[tr.ids[k + 1] as usize];
            b.flow == Flow::Cond && b.ip == o.ip + o.len && fuse(o, b)
        };
        tot.insts += 1 + pair as u64;
        tot.slots += o.slots;

        // ---- delivery
        let w = o.ip >> c.shift;
        let slow = legacy.contains(&w);
        if c.way && !slow {
            let far = window == u64::MAX;
            if far || w != window || way + o.slots > c.width {
                if far || second || rem == 0 {
                    fe += 1;
                    (rem, got, second, start) = (c.width, 0, false, true);
                } else {
                    second = true;
                    if w != window && start {
                        rem = match got {
                            0 => rem,
                            1 | 2 => 4,
                            3 | 4 => 2,
                            _ => 1,
                        };
                    }
                }
                way = 0;
            }
            if o.slots > rem {
                fe += 1;
                (rem, got, second, start) = (c.width.max(o.slots), 0, false, way == 0);
            }
            rem -= o.slots;
            got += o.slots;
            way += o.slots;
        } else if w != window || slow != fe_legacy {
            if c.two && !slow && !fe_legacy && window != u64::MAX && !second {
                second = true; // the next window's line in the same cycle
            } else {
                fe += 1 + if slow && !fe_legacy { 2 } else { 0 };
                fe_n = 0;
                fe_bytes = 0;
                second = false;
            }
        }
        (window, fe_legacy) = (w, slow);
        let width = if slow { 4 } else { c.width };
        fe_bytes += o.len;
        if !c.way && fe_n + o.slots > width || slow && fe_bytes > 16 {
            fe += 1;
            fe_n = 0;
            fe_bytes = o.len;
            second = false;
        }
        fe_n += o.slots;
        fe = fe.max(idq.oldest());

        // ---- issue
        let was = slot;
        let mut t = fe + 1;
        let mut why = 0;
        if restart > t {
            t = restart;
            why = 1;
        }
        for _ in 0..o.slots {
            let r = rob.at[(rob.k + o.slots as usize - 1) % c.rob];
            if r > t {
                t = r;
                why = 2;
            }
        }
        let uops = o.alu.len() + o.mems.iter().map(|m| m.read as usize + 2 * m.write as usize).sum::<usize>();
        let now = t.max(slot / c.issue);
        while rs.peek().is_some_and(|x| x.0 <= now) {
            rs.pop();
        }
        while rs.len() + uops > c.rs {
            let std::cmp::Reverse(x) = rs.pop().unwrap();
            if x > t {
                t = x;
                why = 3;
            }
        }
        for me in &o.mems {
            if me.read && lbuf.oldest() > t {
                t = lbuf.oldest();
                why = 4;
            }
            if me.write && sbuf.oldest() > t {
                t = sbuf.oldest();
                why = 4;
            }
        }
        slot = slot.max(t * c.issue);
        if slot > was {
            tot.stall[why] += slot - was;
        }
        slot += o.slots;
        let issued = (slot - 1) / c.issue;
        ports.now = issued;
        ports.slot = (slot - o.slots) % c.issue;
        for _ in 0..o.slots {
            idq.push(issued);
        }

        // ---- execution
        let e = issued + 1;
        let mut done = issued;
        let mut result = 0u64;
        let mut kept = false;
        let at = |r: &[u8], ready: &[u64; NREG]| r.iter().map(|&x| ready[x as usize]).max().unwrap_or(0);
        if o.zero {
            result = issued;
        } else if o.moved && (c.share == 99 || o.writes[0] >= 16 || {
            let v = holds[o.reads[0] as usize];
            let_go.retain(|&t| t + 2 > issued);
            let _ = v;
            shared.len() + let_go.len() < c.share
        }) {
            result = at(&o.reads, &ready);
            if o.writes[0] < 16 && c.share != 99 {
                let v = holds[o.reads[0] as usize];
                match shared.iter_mut().find(|x| x.0 == v) {
                    Some(x) => x.1 += 1,
                    None => shared.push((v, 2)),
                }
            }
            kept = true;
        } else if o.moved {
            let d = ports.dispatch(if c.glc { 0b100_0110_0011 } else { 0b110_0011 }, at(&o.reads, &ready).max(e));
            rs.push(std::cmp::Reverse(d));
            result = d + 1;
            done = done.max(result);
            tot.moves += 1;
        } else {
            let mut operands = at(&o.reads, &ready).max(e);
            let mut loaded = 0;
            for (j, me) in o.mems.iter().enumerate() {
                if !me.read {
                    continue;
                }
                let a = tr.addrs[addr + j];
                let d = ports.dispatch(c.lports(), at(&me.regs, &ready).max(e));
                rs.push(std::cmp::Reverse(d));
                let hit = c.l1 + me.vector as u64;
                let (l0, l1) = (a >> 6, (a + me.size as u64 - 1) >> 6);
                let mut r = m.line(c, l0, d) + hit;
                if o.pre {
                    r = d + 1;
                }
                if l1 != l0 {
                    let d2 = ports.dispatch(c.lports(), d + 1);
                    r = r.max(m.line(c, l1, d2) + hit + 4);
                }
                // an older store still in the buffer
                let mut aliased = false;
                for b in 1..=stores.len().min(sk) {
                    let s = &stores[(sk - b) % stores.len()];
                    if s.commit <= d {
                        break;
                    }
                    if c.alias > 0 && !aliased && (s.at ^ a) >> 12 != 0 {
                        let (x, y) = (s.at & 4095, a & 4095);
                        if x < y + me.size as u64 && y < x + s.size as u64 {
                            aliased = true;
                            tot.alias += 1;
                            r += c.alias;
                        }
                    }
                    if s.at < a + me.size as u64 && a < s.at + s.size as u64 {
                        r = if s.at <= a && a + me.size as u64 <= s.at + s.size as u64 {
                            (d + hit).max(s.data + hit)
                        } else {
                            r.max(s.commit + hit + 1)
                        };
                        break;
                    }
                }
                loaded = loaded.max(r);
            }
            operands = operands.max(loaded);
            if pair {
                let d = ports.dispatch(0b100_0001, operands);
                rs.push(std::cmp::Reverse(d));
                result = d + 1;
            } else if !o.alu.is_empty() {
                let mut first = u64::MAX;
                for &mask in &o.alu {
                    let d = ports.dispatch(mask, operands);
                    rs.push(std::cmp::Reverse(d));
                    first = first.min(d);
                    result = result.max(d + 1);
                }
                result = result.max(first + o.lat);
            } else {
                result = operands;
            }
            done = done.max(result).max(loaded);
            for (j, me) in o.mems.iter().enumerate() {
                if !me.write {
                    continue;
                }
                let a = tr.addrs[addr + j];
                let d = ports.dispatch(o.sta, at(&me.regs, &ready).max(e));
                let q = if o.alu.is_empty() { operands } else { result };
                let v = ports.dispatch(if c.glc { 0b10_0001_0000 } else { 0b1_0000 }, q);
                rs.push(std::cmp::Reverse(d));
                rs.push(std::cmp::Reverse(v));
                done = done.max(d + 1).max(v + 1);
                stores[sk % 64] = Stored { at: a, size: me.size, data: v, commit: u64::MAX };
                sk += 1;
            }
        }
        for &r in &o.writes {
            ready[r as usize] = result;
            if c.share != 99 && r < 16 {
                let v = holds[r as usize];
                if let Some(k) = shared.iter().position(|x| x.0 == v) {
                    shared[k].1 -= 1;
                    if shared[k].1 == 0 || c.loose && shared[k].1 == 1 {
                        shared.remove(k);
                        let_go.push(issued);
                    }
                }
                holds[r as usize] = if kept { holds[o.reads[0] as usize] } else { fresh += 1; fresh };
            }
        }

        // ---- retirement
        let before = retire;
        retire = retire.max((done + 1) * c.gone) + o.slots;
        let gone = retire / c.gone;
        for _ in 0..o.slots {
            rob.push(gone);
        }
        let mut wrote = 0;
        for (j, me) in o.mems.iter().enumerate() {
            if me.read {
                lbuf.push(gone);
            }
            if me.write {
                let a = tr.addrs[addr + j];
                let mut r = m.line(c, a >> 6, gone);
                if (a + me.size as u64 - 1) >> 6 != a >> 6 {
                    r = r.max(m.line(c, (a + me.size as u64 - 1) >> 6, gone)) + 1;
                }
                commit = r.max(commit + 1);
                sbuf.push(commit);
                wrote += 1;
                stores[(sk - wrote) % 64].commit = commit;
            }
        }
        addr += o.mems.len();
        if region < 100 {
            let per = &mut report.per[id as usize];
            per.0 += 1;
            per.1 += retire - before;
        }

        if region < 100 {
            report.l1[id as usize] += m.miss1 - miss_before;
        }
        // ---- the branch
        let b = if pair { &ops[tr.ids[k + 1] as usize] } else { o };
        if pair {
            report.per[tr.ids[k + 1] as usize].0 += (region < 100) as u64;
        }
        let after = if pair { tr.ids[k + 2..].iter().find(|&&x| x & MARK != MARK).copied() } else { next };
        if b.flow != Flow::Next {
            if let Some(x) = after {
                let to = ops[x as usize].ip;
                let taken = to != b.ip + b.len;
                let ok = match b.flow {
                    Flow::Cond => {
                        tot.branches += 1;
                        p.branch(b.ip, to, taken) || c.oracle
                    }
                    Flow::Indirect => {
                        tot.branches += 1;
                        p.indirect(b.ip, to) || c.oracle
                    }
                    Flow::Ret => true,
                    _ => {
                        p.direct(b.ip, to);
                        true
                    }
                };
                if !ok {
                    tot.missed += 1;
                    restart = result.saturating_sub(1).max(e) + c.restart;
                    fe = fe.max(restart - 1);
                    window = u64::MAX;
                    let q = if pair { tr.ids[k + 1] } else { id };
                    report.per[q as usize].2 += (region < 100) as u64;
                } else if taken {
                    window = u64::MAX;
                }
            }
        }
        k += 1 + pair as usize;
    }
    report
}

pub fn fuse(h: &Op, b: &Op) -> bool {
    match h.head {
        1 => true,
        2 => b.cond != 1,
        3 => b.cond == 0,
        _ => false,
    }
}

impl Report {
    pub fn table(&self) -> String {
        let mut s = String::from("region       cycles      insts      slots   ipc  misp   l1miss   l2miss  tlbmiss | stall slots: deliver restart rob rs buffers\n");
        for (k, r) in &self.regions {
            s += &format!(
                "{k:6} {:12} {:10} {:10} {:5.2} {:6} {:8} {:8} {:7} | {:?}\n",
                r.cycles, r.insts, r.slots, r.insts as f64 / r.cycles.max(1) as f64, r.missed, r.miss1, r.miss2, r.misst, r.stall
            );
        }
        s
    }
}

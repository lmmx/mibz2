//! Paper prices: instruction lists written by hand, walked over a real block's lookups and links,
//! replayed through the pack's model of the i9 core. Nothing here decodes: the lists are never run.
use cfe::bz::{blocks, Block, Canon};
use cfe_sim::model::{self, Config};
use cfe_sim::trace::{Trace, MARK};
use iced_x86::code_asm::*;
use iced_x86::{Decoder, DecoderOptions, Instruction};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
struct Look { tab: u8, idx: u16, c: u8, len: u8, slow: bool, end: bool, natural: u8, runlast: bool, pos: usize }

/// a block's lookups with a root of `w[t]` bits for table t, clipped at run ends
fn looks(d: &[u8], b: &Block, w: &[u32; 6]) -> Vec<Look> {
    let alpha = b.alpha();
    let codes: Vec<_> = b.lens.iter().map(|l| Canon::new(l).codes(alpha)).collect();
    let peek = |at: usize, n: u32| -> u32 {
        let mut v = 0u64;
        for k in 0..8 { v = v << 8 | *d.get((at >> 3) + k).unwrap_or(&0) as u64; }
        ((v << (at & 7)) >> (64 - n)) as u32
    };
    // root entries: natural count and bits
    let mut root: Vec<Vec<(u8, u8)>> = Vec::new();
    for (t, cds) in codes.iter().enumerate() {
        let r = w[t];
        let mut one = vec![(0u16, 0u8); 1 << r];
        for (s, &(c, l)) in cds.iter().enumerate() {
            if l as u32 <= r && l > 0 && s != alpha - 1 {
                let sh = r - l as u32;
                for x in 0..1u32 << sh { one[((c << sh) | x) as usize] = (s as u16, l); }
            }
        }
        let mask = (1u32 << r) - 1;
        root.push((0..1u32 << r).map(|i| {
            let (mut used, mut c) = (0u32, 0u8);
            while c < 3 {
                let e = one[((i << used) & mask) as usize];
                if e.1 == 0 || used + e.1 as u32 > r { break; }
                used += e.1 as u32; c += 1;
            }
            (c, used as u8)
        }).collect());
    }
    let mut out = Vec::new();
    let mut at = b.data_bit;
    let (mut i, mut g) = (0usize, 0usize);
    while g * 50 < b.bits.len() {
        let mut h = g;
        while h < b.sel.len() && b.sel[h] == b.sel[g] { h += 1; }
        let stop = (h * 50).min(b.syms.len());
        let t = b.sel[g] as usize;
        while i < stop {
            let idx = peek(at, w[t]);
            let (c, len) = root[t][idx as usize];
            let (take, bits, slow) = if c == 0 { (1u8, b.bits[i] as usize, true) } else {
                let k = (c as usize).min(stop - i);
                (k as u8, b.bits[i..i + k].iter().map(|&x| x as usize).sum(), false)
            };
            if !slow && take == c { assert_eq!(bits, len as usize); }
            out.push(Look { tab: t as u8, idx: idx as u16, c: take, len: bits as u8, slow, end: i + take as usize == stop, natural: c, runlast: false, pos: at });
            at += bits; i += take as usize;
        }
        g = h;
    }
    out
}

struct Code { insts: Vec<Instruction>, at: BTreeMap<String, (usize, usize)> }
struct B { a: CodeAssembler, marks: Vec<(String, usize)> }
impl B {
    fn new() -> B { B { a: CodeAssembler::new(64).unwrap(), marks: vec![] } }
    fn name(&mut self, s: &str) { let n = self.a.instructions().len(); self.marks.push((s.into(), n)); }
    fn done(mut self, ip: u64) -> Code {
        let n = self.a.instructions().len();
        let bytes = self.a.assemble(ip).unwrap();
        let mut d = Decoder::with_ip(64, &bytes, ip, DecoderOptions::NONE);
        let mut insts = Vec::new();
        while d.can_decode() { insts.push(d.decode()); }
        assert_eq!(insts.len(), n);
        let mut at = BTreeMap::new();
        for k in 0..self.marks.len() {
            let e = self.marks.get(k + 1).map_or(n, |m| m.1);
            assert!(at.insert(self.marks[k].0.clone(), (self.marks[k].1, e)).is_none(), "{}", self.marks[k].0);
        }
        Code { insts, at }
    }
}
struct Em<'a> { c: &'a Code, nmem: Vec<usize>, t: Trace }
impl<'a> Em<'a> {
    fn new(c: &'a Code) -> Self {
        let mut f = iced_x86::InstructionInfoFactory::new();
        let nmem = c.insts.iter().map(|i| cfe_sim::trace::mem_ops(&mut f, i).len()).collect();
        let mut t = Trace::default();
        t.insts = c.insts.clone();
        Em { c, nmem, t }
    }
    /// run a block; `take`: whether its last branch leaves before the block's later instructions
    fn go(&mut self, name: &str, addrs: &[u64]) { let r = self.c.at[name]; self.range(r, addrs, name) }
    fn range(&mut self, r: (usize, usize), addrs: &[u64], name: &str) {
        let mut k = 0;
        for i in r.0..r.1 {
            self.t.ids.push(i as u32);
            for _ in 0..self.nmem[i] { self.t.addrs.push(*addrs.get(k).unwrap_or_else(|| panic!("{name}: needs more than {k}"))); k += 1; }
        }
        assert_eq!(k, addrs.len(), "{name}");
    }
    fn mark(&mut self, id: u32) { self.t.ids.push(MARK | id); }
}

const STK: u64 = 0x7f00_0000_0000;
const ROWS: u64 = STK + 0x1000; // chase rows
#[derive(Clone)]
struct Lane { looks: Vec<Look>, k: usize, out: u64, input: u64, tabs: [u64; 6], rem_k: u32, refills: Vec<u64>, runs: u64, sub: u64, ord: u64 }
impl Lane {
    fn new(l: Vec<Look>, id: u64, w: &[u32; 6], data: u64) -> Lane {
        let mut tabs = [0; 6];
        let mut at = 0x1000_0000 + id * 0x10_0000;
        for t in 0..6 { tabs[t] = at; at += 4u64 << w[t]; }
        Lane { input: data, looks: l, k: 0, out: 0x2000_0000 + id * 0x100_0000, tabs, rem_k: 0, refills: vec![], runs: 0x3000_0000 + id * 0x10000, sub: 0x1008_0000 + id * 0x10_0000, ord: id }
    }
    fn left(&self) -> bool { self.k < self.looks.len() }
}

#[derive(Clone, Copy)]
struct R { buf: AsmRegister64, acc: AsmRegister64, tab: AsmRegister64, stop: AsmRegister64, inp: AsmRegister64 }
fn lo(r: AsmRegister64) -> AsmRegister32 {
    let m = [(rax, eax), (rbx, ebx), (rcx, ecx), (rdx, edx), (rsi, esi), (rdi, edi), (rbp, ebp), (r8, r8d), (r9, r9d), (r10, r10d), (r11, r11d), (r12, r12d), (r13, r13d), (r14, r14d), (r15, r15d)];
    m.iter().find(|x| x.0 == r).unwrap().1
}
/// one lookup: k54 = rdx, k6 = rcx; temporaries rax rbx rbp
fn step(b: &mut B, r: R, refill: bool, end: CodeLabel, slow: Option<CodeLabel>) {
    let a = &mut b.a;
    a.shrx(rax, r.buf, rdx).unwrap();
    a.mov(eax, dword_ptr(r.tab + rax * 4)).unwrap();
    if refill { refill_(a, r); }
    a.movzx(ebp, al).unwrap();
    a.shlx(r.buf, r.buf, rax).unwrap();
    a.shrx(rbx, r.acc, rcx).unwrap();
    a.shr(eax, 8).unwrap();
    a.mov(dword_ptr(rbx), eax).unwrap();
    a.add(r.acc, rbp).unwrap();
    a.cmp(r.acc, r.stop).unwrap();
    a.ja(end).unwrap();
    let _ = slow;
}
fn refill_(a: &mut CodeAssembler, r: R) {
    a.mov(rbp, qword_ptr(r.inp)).unwrap();
    a.bswap(rbp).unwrap();
    a.andn(rbx, r.acc, r.stop).unwrap();
    a.shrx(rbp, rbp, rbx).unwrap();
    a.or(r.buf, rbp).unwrap();
    a.rorx(ebx, lo(r.acc), 3).unwrap();
    a.and(ebx, 7).unwrap();
    a.add(r.inp, rbx).unwrap();
    a.and(r.acc, -57).unwrap();
}
/// the run's end: give back the symbols past it, reload at the exact bit, next table (temporaries and k54, k6)
fn finish_run(b: &mut B, r: R, ret: CodeLabel) {
    let a = &mut b.a;
    let s = rsp;
    a.shrx(rax, r.acc, rcx).unwrap();
    a.lea(rbx, qword_ptr(r.stop + 1)).unwrap();
    a.shrx(rbx, rbx, rcx).unwrap();
    a.sub(rax, rbx).unwrap();
    a.mov(rcx, qword_ptr(s + 8)).unwrap(); // the table's code lengths
    a.movzx(edx, byte_ptr(rbx + 1)).unwrap();
    a.movzx(ebx, byte_ptr(rbx)).unwrap();
    a.movzx(edx, byte_ptr(rcx + rdx)).unwrap();
    a.movzx(ebx, byte_ptr(rcx + rbx)).unwrap();
    a.add(edx, ebx).unwrap();
    a.shl(ebx, 8).unwrap();
    a.shl(edx, 16).unwrap();
    a.or(ebx, edx).unwrap();
    a.shl(eax, 3).unwrap();
    a.shrx(ebx, ebx, eax).unwrap();
    a.movzx(ebx, bl).unwrap();
    // the bit after the run
    a.mov(eax, lo(r.acc)).unwrap();
    a.and(eax, 63).unwrap();
    a.sub(rax, rbx).unwrap();
    a.lea(rax, qword_ptr(rax + r.inp * 8 - 63)).unwrap();
    a.mov(r.inp, rax).unwrap();
    a.shr(r.inp, 3).unwrap();
    a.mov(r.buf, qword_ptr(r.inp)).unwrap();
    a.bswap(r.buf).unwrap();
    a.and(eax, 7).unwrap();
    a.shlx(r.buf, r.buf, rax).unwrap();
    a.add(r.inp, 7).unwrap();
    a.lea(r.acc, qword_ptr(r.stop + rax + 8)).unwrap();
    // the next run
    a.mov(rbp, qword_ptr(s + 16)).unwrap();
    a.movzx(ebx, word_ptr(rbp)).unwrap(); // the table's offset in 256-byte steps
    a.movzx(eax, word_ptr(rbp + 2)).unwrap(); // its symbols
    a.add(rbp, 4).unwrap();
    a.mov(qword_ptr(s + 16), rbp).unwrap();
    a.shl(ebx, 8).unwrap();
    a.mov(r.tab, qword_ptr(s + 24)).unwrap();
    a.add(r.tab, rbx).unwrap();
    a.lea(rcx, qword_ptr(r.tab + 0x6000)).unwrap(); // (lengths beside the root)
    a.mov(qword_ptr(s + 8), rcx).unwrap();
    a.shl(eax, 6).unwrap();
    a.add(r.stop, rax).unwrap();
    a.mov(ecx, 6).unwrap();
    a.mov(edx, 54).unwrap();
    a.jmp(ret).unwrap();
}
/// a code past the root: one symbol through the second table, then a refill
fn slow_code(b: &mut B, r: R, ret: CodeLabel) {
    let a = &mut b.a;
    a.shrx(rax, r.buf, rdx).unwrap();
    a.mov(eax, dword_ptr(r.tab + rax * 4)).unwrap();
    a.mov(ebx, eax).unwrap();
    a.shr(ebx, 24).unwrap();
    a.shrx(rbp, r.buf, rbx).unwrap(); // (kind and shift in the top byte)
    a.and(ebp, 1023).unwrap();
    a.shr(eax, 8).unwrap();
    a.movzx(eax, ax).unwrap();
    a.add(eax, ebp).unwrap();
    a.movzx(eax, word_ptr(r.tab + rax * 2 + 0x7000)).unwrap();
    a.cmp(eax, 0xffff).unwrap();
    let bad = b.a.create_label();
    b.a.je(ret).unwrap(); let _ = bad;
    let a = &mut b.a;
    a.movzx(ebp, al).unwrap();
    a.shlx(r.buf, r.buf, rax).unwrap();
    a.shrx(rbx, r.acc, rcx).unwrap();
    a.shr(eax, 8).unwrap();
    a.mov(byte_ptr(rbx), al).unwrap();
    a.add(r.acc, rbp).unwrap();
    refill_(a, r);
    a.cmp(r.acc, r.stop).unwrap();
    a.ja(ret).unwrap();
    a.jmp(ret).unwrap();
}

struct Out { name: String, cycles: u64, slots: u64, misp: u64, miss1: u64, stall: [u64; 5] }
fn price(name: &str, t: &Trace, c: &Config) -> Out {
    let r = model::run(t, c);
    if !r.unknown.is_empty() { println!("unknown: {:?}", r.unknown); }
    let x = &r.regions[&1];
    let o = Out { name: name.into(), cycles: x.cycles, slots: x.slots, misp: x.missed, miss1: x.miss1, stall: x.stall };
    println!("{:44} cycles {:8} slots {:8} misp {:6} l1miss {:7} l2miss {:6} stall {:?}", o.name, o.cycles, o.slots, o.misp, o.miss1, x.miss2, o.stall);
    o
}


/// drive one lookup of lane `l`; `site` names the code copy. Returns whether it met a slow entry.
fn look(e: &mut Em, l: &mut Lane, site: &str, refill: bool, test: bool) { look_with(e, l, site, refill, test, None) }
/// (`hops`: so many of the chase's hops go in before the lookup's compare and branch)
fn look_with(e: &mut Em, l: &mut Lane, site: &str, refill: bool, test: bool, hops: Option<(&mut Hops, usize)>) {
    let x = l.looks[l.k];
    let mut ad = vec![l.tabs[x.tab as usize] + 4 * x.idx as u64];
    if refill { ad.push(l.input + (x.pos as u64 + 60) / 8); }
    ad.push(l.out);
    let r = e.c.at[site];
    e.range((r.0, r.1 - 2), &ad, site);
    if let Some((h, k)) = hops { h.some(&mut e.t, k); }
    e.range((r.1 - 2, r.1), &[], site);
    if x.slow {
        if test { e.go(&format!("{site}.test"), &[]); slow_at(e, l, site); }
        return;
    }
    l.k += 1;
    l.out += x.c as u64;
    if x.end { end_run(e, l, site, x) } else if test { e.go(&format!("{site}.test"), &[]); }
}
fn end_run(e: &mut Em, l: &mut Lane, site: &str, x: Look) {
    l.runs += 4;
    if l.k >= l.looks.len() { return; }
    let np = l.looks[l.k].pos as u64;
    let sk = STK + 64 * l.ord;
    let lens = l.tabs[0] + 0x6000 + 256 * x.tab as u64;
    e.go(&format!("{site}.end"), &[sk + 8, l.out + 1, l.out, lens + 7, lens + 3, l.input + np / 8, sk + 16, l.runs, l.runs + 2, sk + 16, sk + 24, sk + 8]);
}
fn slow_at(e: &mut Em, l: &mut Lane, site: &str) {
    let x = l.looks[l.k];
    assert!(x.slow);
    e.go(&format!("{site}.slow"), &[l.tabs[x.tab as usize] + 4 * x.idx as u64, l.tabs[0] + 0x7000 + 512 * x.tab as u64 + 2 * (x.idx as u64 & 63), l.out, l.input + (x.pos as u64 + 80) / 8]);
    l.k += 1; l.out += 1;
    if x.end { end_run(e, l, site, x) }
}

/// lanes = 1 or 2, four lookups between refills; all steps written out
fn huff_code(lanes: usize) -> Code {
    let rs = [R { buf: r8, acc: r9, tab: r10, stop: r11, inp: rsi }, R { buf: r12, acc: r13, tab: r14, stop: r15, inp: rdi }];
    let mut b = B::new();
    let mut top = b.a.create_label();
    let mut later = vec![];
    b.a.set_label(&mut top).unwrap();
    for k in 0..4 { for l in 0..lanes {
        one(&mut b, &format!("{}{}", ["A", "B"][l], k), rs[l], k == 3, k == 3, &mut later);
    } }
    b.name("loop");
    b.a.jmp(top).unwrap();
    tails(&mut b, later);
    b.done(0x40_0000)
}
type Later = Vec<(String, R, CodeLabel, CodeLabel, bool)>;
/// one lookup's code at a site of its own, with its two ways out
fn one(b: &mut B, site: &str, r: R, refill: bool, test: bool, later: &mut Later) {
    b.name(site);
    let end = b.a.create_label();
    step(b, r, refill, end, None);
    let mut ret = b.a.create_label();
    if test {
        b.name(&format!("{site}.test"));
        b.a.test(ebp, ebp).unwrap();
        let sl = b.a.create_label();
        b.a.je(sl).unwrap();
        later.push((format!("{site}.slow"), r, sl, ret, true));
    }
    b.a.set_label(&mut ret).unwrap();
    later.push((format!("{site}.end"), r, end, ret, false));
}
fn tails(b: &mut B, later: Later) {
    for (n, r, mut at, ret, slow) in later {
        b.name(&n);
        b.a.set_label(&mut at).unwrap();
        if slow { slow_code(b, r, ret) } else { finish_run(b, r, ret) }
    }
}

fn huff(c: &Code, mut ls: Vec<Lane>) -> (Trace, usize) {
    let mut e = Em::new(c);
    let (warm, mut inside, mut from) = (2000, false, 0);
    let used = |ls: &[Lane]| ls.iter().map(|l| l.k).sum::<usize>();
    loop {
        if !inside && used(&ls) >= warm { e.mark(1); inside = true; from = used(&ls); }
        for k in 0..4 { for j in 0..ls.len() {
            let site = format!("{}{}", ["A", "B"][j], k);
            look(&mut e, &mut ls[j], &site, k == 3, k == 3);
            if !ls[j].left() { e.mark(0); return (e.t, used(&ls) - from); }
        } }
        e.go("loop", &[]);
    }
}

/// a hop of the chase, the lane's state in memory: rows rdi, links rsi, bits r15
fn hop(a: &mut CodeAssembler, l: usize, u: usize) {
    let d = (l * 136 + 4 * u) as i32;
    a.bzhi(ebp, dword_ptr(rdi + d), r15d).unwrap();
    a.mov(ebp, dword_ptr(rsi + rbp * 4)).unwrap();
    a.mov(dword_ptr(rdi + d + 4), ebp).unwrap();
}
const LANES: usize = 12;
const UN: usize = 4; // rounds written out
/// the chase with `nl` lookups of another block among the hops of every `UN` rounds
fn chase_code(nl: usize) -> Code {
    let r = R { buf: r8, acc: r9, tab: r10, stop: r11, inp: r12 };
    let mut b = B::new();
    let mut later = vec![];
    let mut top = b.a.create_label();
    b.a.set_label(&mut top).unwrap();
    let hops = LANES * UN;
    let mut h = 0;
    for k in 0..nl.max(1) {
        if nl > 0 { one(&mut b, &format!("H{k}"), r, k % 4 == 3, k % 4 == 3, &mut later); }
        b.name(&format!("hops{k}"));
        while h < (k + 1) * hops / nl.max(1) { hop(&mut b.a, h % LANES, h / LANES); h += 1; }
    }
    b.name("round");
    b.a.add(rdi, 16).unwrap();
    b.a.test(edi, 127).unwrap();
    b.a.jne(top).unwrap();
    b.name("flush0");
    b.a.sub(rdi, 128).unwrap();
    for l in 0..LANES {
        b.name(&format!("flush{}", l + 1));
        let a = &mut b.a;
        let d = (l * 136) as i32;
        a.mov(rax, qword_ptr(rsp + 256 + 8 * l as i32)).unwrap();
        for (k, y) in [ymm0, ymm1, ymm2, ymm3].into_iter().enumerate() {
            a.vmovdqu(y, ymmword_ptr(rdi + d + 32 * k as i32)).unwrap();
            a.vpsrld(y, y, 17).unwrap();
        }
        a.vpackusdw(ymm0, ymm0, ymm1).unwrap();
        a.vpackusdw(ymm2, ymm2, ymm3).unwrap();
        a.vpermq(ymm0, ymm0, 0xd8).unwrap();
        a.vpermq(ymm2, ymm2, 0xd8).unwrap();
        a.vmovdqu(ymmword_ptr(rax), ymm0).unwrap();
        a.vmovdqu(ymmword_ptr(rax + 32), ymm2).unwrap();
        a.mov(ebx, dword_ptr(rdi + d + 128)).unwrap();
        a.mov(dword_ptr(rdi + d), ebx).unwrap();
        a.shr(ebx, 17).unwrap();
        let mut skip = a.create_label();
        a.cmp(ebx, dword_ptr(rsp + 240)).unwrap();
        a.je(skip).unwrap();
        a.add(rax, 64).unwrap();
        a.mov(qword_ptr(rsp + 256 + 8 * l as i32), rax).unwrap();
        a.set_label(&mut skip).unwrap();
        // the page's end and the walk's bound: once a lane and quantum
        a.mov(ebx, dword_ptr(rsp + 244)).unwrap();
        a.test(eax, 511).unwrap();
        let mut s2 = a.create_label();
        a.je(s2).unwrap();
        a.nop().unwrap();
        a.set_label(&mut s2).unwrap();
        a.nop().unwrap();
    }
    b.name("again");
    b.a.jmp(top).unwrap();
    tails(&mut b, later);
    b.done(0x50_0000)
}
/// `links`: the addresses of the hops in the order the shipped chase made them, 12 a round
fn chase(c: &Code, nl: usize, links: &[u64], mut lane: Option<Lane>) -> (Trace, usize, usize) {
    let mut e = Em::new(c);
    let mut it = links.chunks_exact(LANES);
    let mut q = 0u64;
    let hops = LANES * UN;
    let mut hopno = 0usize;
    let mut from = 0;
    loop {
        // a quantum: 32 rounds
        if q == 4 { e.mark(1); from = lane.as_ref().map_or(0, |l| l.k); hopno = 0; }
        for body in 0..32 / UN {
            let rows: Vec<&[u64]> = (0..UN).filter_map(|_| it.next()).collect();
            if rows.len() < UN || lane.as_ref().is_some_and(|l| l.looks.len() - l.k < 40) {
                e.mark(0);
                let k = lane.as_ref().map_or(0, |l| l.k) - from;
                return (e.t, hopno, k);
            }
            let mut h = 0;
            for k in 0..nl.max(1) {
                if nl > 0 { look(&mut e, lane.as_mut().unwrap(), &format!("H{k}"), k % 4 == 3, k % 4 == 3); }
                let mut ad = vec![];
                while h < (k + 1) * hops / nl.max(1) {
                    let at = ROWS + (h % LANES * 136 + 4 * (h / LANES) + 16 * body) as u64;
                    ad.extend([at, rows[h / LANES][h % LANES], at + 4]);
                    h += 1; hopno += 1;
                }
                e.go(&format!("hops{k}"), &ad);
            }
            e.go("round", &[]);
        }
        e.go("flush0", &[]);
        for l in 0..LANES as u64 {
            let r = ROWS + 136 * l;
            let pg = 0x6000_0000 + 0x10000 * l + 64 * q;
            let p = STK + 256 + 8 * l;
            e.go(&format!("flush{}", l + 1), &[p, r, r + 32, r + 64, r + 96, pg, pg + 32, r + 128, r, STK + 240, p, STK + 244]);
        }
        e.go("again", &[]);
        q += 1;
    }
}

/// the pack's trace with its marks replaced by marks around one function's work in the last block
fn cut(t: &Trace, lo: u64, hi: u64, region: u32) -> Trace {
    let mut o = Trace { insts: t.insts.clone(), ids: Vec::with_capacity(t.ids.len()), addrs: t.addrs.clone() };
    let inr = |id: u32| { let ip = t.insts[id as usize].ip(); lo <= ip && ip < hi };
    let mut now = 0;
    let (mut first, mut last) = (usize::MAX, 0);
    for (k, &id) in t.ids.iter().enumerate() {
        if id & MARK == MARK { now = id & 0xffff; continue; }
        if now == region && inr(id) { first = first.min(k); last = k; }
    }
    for (k, &id) in t.ids.iter().enumerate() {
        if k == first { o.ids.push(MARK | 1); }
        if id & MARK != MARK { o.ids.push(id); }
        if k == last { o.ids.push(MARK); }
    }
    o
}
/// addresses of the loads at these places in one region
fn loads(t: &Trace, ips: &[u64], region: u32) -> Vec<u64> {
    let mut f = iced_x86::InstructionInfoFactory::new();
    let n: Vec<usize> = t.insts.iter().map(|i| cfe_sim::trace::mem_ops(&mut f, i).len()).collect();
    let want: Vec<bool> = t.insts.iter().map(|i| ips.contains(&i.ip())).collect();
    let (mut now, mut a, mut out) = (0, 0, vec![]);
    for &id in &t.ids {
        if id & MARK == MARK { now = id & 0xffff; continue; }
        if now == region && want[id as usize] { out.push(t.addrs[a]); }
        a += n[id as usize];
    }
    out
}


/// one region's instructions with their addresses: (id, first address, count)
fn region(t: &Trace, n: &[usize], want: u32) -> Vec<(u32, usize)> {
    let (mut now, mut a, mut out) = (0, 0, vec![]);
    for &id in &t.ids {
        if id & MARK == MARK { now = id & 0xffff; continue; }
        if now == want { out.push((id, a)); }
        a += n[id as usize];
    }
    out
}
struct Join { t: Trace, n: Vec<usize> }
impl Join {
    fn put(&mut self, src: &Trace, x: &(u32, usize), shift: u32) {
        self.t.ids.push(x.0 + shift);
        let k = self.n[(x.0 + shift) as usize];
        self.t.addrs.extend_from_slice(&src.addrs[x.1..x.1 + k]);
    }
}

/// the hops of `n` lanes in the order of rounds, from the shipped twelve
fn relane(l: &[u64], n: usize) -> Vec<u64> {
    if n % 12 != 0 {
        // the twelve streams end to end, cut again into `n` equal lanes
        let r = l.len() / 12;
        let flat: Vec<u64> = (0..12).flat_map(|k| (0..r).map(move |i| l[12 * i + k])).collect();
        let q = flat.len() / n;
        return (0..q).flat_map(|i| (0..n).map(|k| flat[k * q + i]).collect::<Vec<_>>()).collect();
    }
    let m = n / 12;
    let rounds = l.len() / 12 / m;
    let mut o = Vec::new();
    for r in 0..rounds { for k in 0..m { o.extend_from_slice(&l[12 * (r + k * rounds)..12 * (r + k * rounds) + 12]); } }
    o
}
#[derive(Clone, Copy)]
struct Plan { n: usize, pre: usize, per: usize, num: usize, den: usize }
/// hop code on a tape in time order: `[rp - 4n]` is the lane's last state, `[rp]` its next
fn hop_code(plan: Plan) -> Code {
    let mut b = B::new();
    for p in 0..plan.per {
        b.name(&format!("hop{p}"));
        let d = 4 * p as i32;
        if plan.pre > 0 {
            b.a.bzhi(ebp, dword_ptr(rsp + d + 4), esp).unwrap();
            b.a.prefetcht0(byte_ptr(rsp + rbp * 4)).unwrap();
        }
        b.a.bzhi(ebp, dword_ptr(rsp + 40 + d), esp).unwrap();
        b.a.mov(ebp, dword_ptr(rsp + rbp * 4)).unwrap();
        b.a.mov(dword_ptr(rsp + 88 + d), ebp).unwrap();
    }
    b.name("step");
    b.a.add(r13, 8).unwrap();
    b.name("fl");
    let a = &mut b.a;
    a.mov(rax, qword_ptr(rsp + 256)).unwrap();
    for (k, y) in [ymm12, ymm13, ymm14, ymm15].into_iter().enumerate() {
        a.vmovdqu(y, ymmword_ptr(rsp + 1024 + 32 * k as i32)).unwrap();
        a.vpsrld(y, y, 17).unwrap();
    }
    a.vpackusdw(ymm12, ymm12, ymm13).unwrap();
    a.vpackusdw(ymm14, ymm14, ymm15).unwrap();
    for _ in 0..4 { a.vpunpcklwd(ymm13, ymm12, ymm14).unwrap(); a.vpunpckhwd(ymm15, ymm12, ymm14).unwrap(); }
    a.vpermq(ymm12, ymm13, 0xd8).unwrap();
    a.vpermq(ymm14, ymm15, 0xd8).unwrap();
    a.vmovdqu(ymmword_ptr(rax), ymm12).unwrap();
    a.vmovdqu(ymmword_ptr(rax + 32), ymm14).unwrap();
    a.mov(ebp, dword_ptr(rsp + 128)).unwrap();
    a.shr(ebp, 17).unwrap();
    a.cmp(ebp, dword_ptr(rsp + 240)).unwrap();
    a.add(rax, 64).unwrap();
    a.mov(qword_ptr(rsp + 256), rax).unwrap();
    a.test(eax, 511).unwrap();
    a.mov(ebp, dword_ptr(rsp + 244)).unwrap();
    a.add(ebp, 32).unwrap();
    a.mov(dword_ptr(rsp + 244), ebp).unwrap();
    b.done(0x70_0000)
}
struct Hops<'a> { c: &'a Code, base: u32, links: Vec<u64>, h: usize, plan: Plan }
const TAPE: u64 = STK - 0x20_0000;
impl Hops<'_> {
    fn left(&self) -> bool { self.h < self.links.len() }
    fn code(&self, j: &mut Trace, name: &str) { let r = self.c.at[name]; for i in r.0..r.1 { j.ids.push(self.base + i as u32); } }
    fn hop(&mut self, j: &mut Trace, p: usize) {
        if !self.left() { return; }
        let ring = 32 * self.plan.n;
        let h = self.h;
        self.code(j, &format!("hop{p}"));
        let at = |h: usize| TAPE + 4 * (h % ring) as u64;
        if self.plan.pre > 0 { let q = (h + self.plan.pre).min(self.links.len() - 1); j.addrs.extend([at(q + ring - self.plan.n), self.links[q]]); }
        j.addrs.extend([at(h + ring - self.plan.n), self.links[h], at(h)]);
        self.h += 1;
        if self.h % ring == 0 {
            for l in 0..self.plan.n as u64 {
                let r = TAPE + 128 * l;
                let pg = 0x6000_0000 + 0x10000 * l + 64 * (self.h / ring) as u64;
                self.code(j, "fl");
                let p = STK + 256 + 8 * l;
                j.addrs.extend([p, r, r + 32, r + 64, r + 96, pg, pg + 32, r + 128 - 4, STK + 240, p, STK + 244, STK + 244]);
            }
        }
    }
    fn some(&mut self, j: &mut Trace, k: usize) { if !self.left() { return; } for p in 0..k { self.hop(j, p); } self.code(j, "step"); }
}
/// the pack's trace up to block 71's chase, then (order "between") block 73's Huffman, then
/// block 73's front with the chase's hops after each literal's list move, then what is left of the chase
fn front_chase(t: &Trace, links: &[u64], plan: Plan, order: &str) -> (Trace, usize, usize) {
    let c = hop_code(plan);
    let mut f = iced_x86::InstructionInfoFactory::new();
    let mut o = Trace::default();
    o.insts = t.insts.clone();
    let base = o.insts.len() as u32;
    o.insts.extend(c.insts.iter().cloned());
    let n: Vec<usize> = o.insts.iter().map(|i| cfe_sim::trace::mem_ops(&mut f, i).len()).collect();
    let mut j = Join { t: o, n };
    let ip = |id: u32| t.insts[id as usize].ip();
    let chase = 0x154d80..0x156480u64;
    let r103 = region(t, &j.n, 103);
    for x in &r103 { if chase.contains(&ip(x.0)) { break; } j.put(t, x, 0); }
    if order == "between" { for x in region(t, &j.n, 1) { j.put(t, &x, 0); } }
    j.t.ids.push(MARK | 1);
    let mut hs = Hops { c: &c, base, links: links.to_vec(), h: 0, plan };
    let mut lit = 0usize;
    for x in region(t, &j.n, 2) {
        if order == "solo" { break; }
        j.put(t, &x, 0);
        if ip(x.0) == 0x169698 && plan.per > 0 {
            lit += 1;
            if lit * plan.num % plan.den < plan.num { hs.some(&mut j.t, plan.per); }
        }
    }
    let within = hs.h;
    if order == "apart" { for x in r103.iter().filter(|x| chase.contains(&ip(x.0))) { j.put(t, x, 0); } }
    while hs.left() { hs.some(&mut j.t, plan.per); }
    j.t.ids.push(MARK);
    (j.t, within, lit)
}
/// one lean Huffman lane of block `lane` among the hops of a chase, on the time-order tape; the
/// lookups' places are written out for 4 lookups, `per` hops after each
fn huff_chase(hc: &Code, links: Vec<u64>, plan: Plan, mut lanes: Vec<Lane>, before: Option<(&Trace, u64, u64)>) -> (Trace, usize, usize) {
    let mut e = Em::new(hc);
    let c = hop_code(plan);
    let base = e.t.insts.len() as u32;
    e.t.insts.extend(c.insts.iter().cloned());
    let _ = before;
    let mut hs = Hops { c: &c, base, links, h: 0, plan };
    let mut kfrom = 0;
    let mut inside = false;
    let used = |l: &[Lane]| l.iter().map(|l| l.k).sum::<usize>();
    loop {
        if !inside && hs.h > 6000 { e.mark(1); inside = true; kfrom = used(&lanes); hs.links.drain(..0); }
        for k in 0..4 { for j in 0..lanes.len() {
            if lanes[j].looks.len() - lanes[j].k < 8 || !hs.left() { e.mark(0); let u = used(&lanes); return (e.t, hs.h - 6000, u - kfrom); }
            let site = format!("{}{}", ["A", "B"][j], k);
            look_with(&mut e, &mut lanes[j], &site, k == 3, k == 3, Some((&mut hs, plan.per)));
        } }
        e.go("loop", &[]);
    }
}


/// the lane's code with 5 registers (buffer r13, account r14, temporaries rax rbx rbp); table, stop,
/// input in memory, shifts by immediates. rsp stands for every register the front holds unchanged.
fn rider_code() -> Code {
    let mut b = B::new();
    let mut later = vec![];
    for k in 0..4 {
        let site = format!("H{k}");
        b.name(&site);
        let mut end = b.a.create_label();
        let a = &mut b.a;
        a.mov(rbx, qword_ptr(rsp + 24)).unwrap();       // the table
        a.mov(rax, r13).unwrap();
        a.shr(rax, 54).unwrap();
        a.mov(eax, dword_ptr(rbx + rax * 4)).unwrap();
        if k == 3 {
            a.mov(rbp, qword_ptr(rsp + 32)).unwrap();   // the input
            a.mov(rbp, qword_ptr(rbp)).unwrap();
            a.bswap(rbp).unwrap();
            a.mov(rbx, r14).unwrap();
            a.not(rbx).unwrap();
            a.shrx(rbp, rbp, rbx).unwrap();
            a.or(r13, rbp).unwrap();
            a.rorx(ebx, r14d, 3).unwrap();
            a.and(ebx, 7).unwrap();
            a.add(qword_ptr(rsp + 32), rbx).unwrap();
            a.and(r14, -57).unwrap();
        }
        a.movzx(ebp, al).unwrap();
        a.shlx(r13, r13, rax).unwrap();
        a.mov(rbx, r14).unwrap();
        a.shr(rbx, 6).unwrap();
        a.shr(eax, 8).unwrap();
        a.mov(dword_ptr(rbx), eax).unwrap();
        a.add(r14, rbp).unwrap();
        a.cmp(r14, qword_ptr(rsp + 40)).unwrap();
        a.ja(end).unwrap();
        let mut ret = a.create_label();
        if k == 3 {
            b.name("H3.test");
            b.a.test(ebp, ebp).unwrap();
            let sl = b.a.create_label();
            b.a.je(sl).unwrap();
            later.push((format!("{site}.slow"), sl, ret, true));
        }
        if k != 3 { b.name(&format!("{site}.on")); b.a.nop().unwrap(); }
        b.a.set_label(&mut ret).unwrap();
        later.push((format!("{site}.end"), end, ret, false));
        let _ = &mut end;
    }
    b.name("pad");
    b.a.nop().unwrap();
    let r = R { buf: r13, acc: r14, tab: rsp, stop: rsp, inp: rsp };
    for (n, mut at, ret, slow) in later {
        b.name(&n);
        b.a.set_label(&mut at).unwrap();
        // (saves and restores of four of the front's registers around the shared tails)
        for i in 0..4 { b.a.mov(qword_ptr(rsp + 64 + 8 * i), rsp).unwrap(); }
        if slow { slow_rider(&mut b, r, ret) } else { finish_rider(&mut b, r, ret) }
    }
    b.done(0x60_0000)
}
fn finish_rider(b: &mut B, r: R, ret: CodeLabel) {
    // as `finish_run`, in the front's saved registers (named rax rbx rbp here: the counts are the same)
    let a = &mut b.a;
    a.mov(rax, r.acc).unwrap(); a.shr(rax, 6).unwrap();
    a.mov(rbx, qword_ptr(rsp + 40)).unwrap(); a.add(rbx, 1).unwrap(); a.shr(rbx, 6).unwrap();
    a.sub(rax, rbx).unwrap();
    a.movzx(ebp, byte_ptr(rbx + 1)).unwrap();
    a.movzx(ebx, byte_ptr(rbx)).unwrap();
    a.movzx(ebp, byte_ptr(rsp + rbp)).unwrap();
    a.movzx(ebx, byte_ptr(rsp + rbx)).unwrap();
    a.add(ebp, ebx).unwrap(); a.shl(ebx, 8).unwrap(); a.shl(ebp, 16).unwrap(); a.or(ebx, ebp).unwrap();
    a.shl(eax, 3).unwrap(); a.shrx(ebx, ebx, eax).unwrap(); a.movzx(ebx, bl).unwrap();
    a.mov(eax, r14d).unwrap(); a.and(eax, 63).unwrap(); a.sub(rax, rbx).unwrap();
    a.mov(rbp, qword_ptr(rsp + 32)).unwrap();
    a.lea(rax, qword_ptr(rax + rbp * 8 - 63)).unwrap();
    a.mov(rbp, rax).unwrap(); a.shr(rbp, 3).unwrap();
    a.mov(r.buf, qword_ptr(rbp)).unwrap(); a.bswap(r.buf).unwrap();
    a.and(eax, 7).unwrap(); a.shlx(r.buf, r.buf, rax).unwrap();
    a.add(rbp, 7).unwrap(); a.mov(qword_ptr(rsp + 32), rbp).unwrap();
    a.mov(rbx, qword_ptr(rsp + 40)).unwrap(); a.lea(r.acc, qword_ptr(rbx + rax + 8)).unwrap();
    a.mov(rbp, qword_ptr(rsp + 16)).unwrap();
    a.movzx(eax, word_ptr(rbp + 2)).unwrap(); a.movzx(ebp, word_ptr(rbp)).unwrap();
    a.add(qword_ptr(rsp + 16), 4).unwrap();
    a.shl(ebp, 8).unwrap(); a.add(rbp, qword_ptr(rsp + 48)).unwrap(); a.mov(qword_ptr(rsp + 24), rbp).unwrap();
    a.lea(rbp, qword_ptr(rbp + 0x6000)).unwrap(); a.mov(qword_ptr(rsp + 8), rbp).unwrap();
    a.shl(eax, 6).unwrap(); a.add(rbx, rax).unwrap(); a.mov(qword_ptr(rsp + 40), rbx).unwrap();
    a.jmp(ret).unwrap();
}
fn slow_rider(b: &mut B, r: R, ret: CodeLabel) {
    let a = &mut b.a;
    a.mov(rbx, qword_ptr(rsp + 24)).unwrap();
    a.mov(rax, r.buf).unwrap(); a.shr(rax, 54).unwrap();
    a.mov(eax, dword_ptr(rbx + rax * 4)).unwrap();
    a.mov(ebx, eax).unwrap(); a.shr(ebx, 24).unwrap(); a.shrx(rbp, r.buf, rbx).unwrap(); a.and(ebp, 1023).unwrap();
    a.shr(eax, 8).unwrap(); a.movzx(eax, ax).unwrap(); a.add(eax, ebp).unwrap();
    a.movzx(eax, word_ptr(rsp + rax * 2)).unwrap();
    a.cmp(eax, 0xffff).unwrap(); a.je(ret).unwrap();
    a.movzx(ebp, al).unwrap(); a.shlx(r.buf, r.buf, rax).unwrap();
    a.mov(rbx, r.acc).unwrap(); a.shr(rbx, 6).unwrap(); a.shr(eax, 8).unwrap();
    a.mov(byte_ptr(rbx), al).unwrap(); a.add(r.acc, rbp).unwrap();
    a.mov(rbp, qword_ptr(rsp + 32)).unwrap(); a.mov(rbp, qword_ptr(rbp)).unwrap(); a.bswap(rbp).unwrap();
    a.mov(rbx, r.acc).unwrap(); a.not(rbx).unwrap(); a.shrx(rbp, rbp, rbx).unwrap(); a.or(r.buf, rbp).unwrap();
    a.rorx(ebx, r14d, 3).unwrap(); a.and(ebx, 7).unwrap(); a.add(qword_ptr(rsp + 32), rbx).unwrap(); a.and(r.acc, -57).unwrap();
    a.cmp(r.acc, qword_ptr(rsp + 40)).unwrap(); a.ja(ret).unwrap(); a.jmp(ret).unwrap();
}
fn front_huff(t: &Trace, mut l: Lane, num: usize, den: usize) -> (Trace, usize, usize) {
    let c = rider_code();
    let mut f = iced_x86::InstructionInfoFactory::new();
    let mut o = Trace::default();
    o.insts = t.insts.clone();
    let base = o.insts.len() as u32;
    o.insts.extend(c.insts.iter().cloned());
    let n: Vec<usize> = o.insts.iter().map(|i| cfe_sim::trace::mem_ops(&mut f, i).len()).collect();
    let mut j = Join { t: o, n };
    let code = |j: &mut Join, name: &str, cutr: i32, ad: Vec<u64>| {
        let mut r = c.at[name];
        if cutr == 1 { r.1 -= 2; } else if cutr == 2 { r.0 = r.1 - 2; }
        let want: usize = (r.0..r.1).map(|i| j.n[base as usize + i]).sum();
        assert_eq!(want, ad.len(), "{name}");
        for i in r.0..r.1 { j.t.ids.push(base + i as u32); }
        j.t.addrs.extend(ad);
    };
    let ip = |id: u32| t.insts[id as usize].ip();
    for x in region(t, &j.n, 1) { j.put(t, &x, 0); }
    // the rider's tables come into the caches as they would have been built: touched once
    j.t.ids.push(MARK | 1);
    let (mut lit, mut k) = (0usize, 0usize);
    let s = STK + 64;
    for x in region(t, &j.n, 2) {
        j.put(t, &x, 0);
        if ip(x.0) != 0x169698 { continue; }
        lit += 1;
        if lit * num % den >= num || l.looks.len() - l.k < 4 { continue; }
        let q = l.looks[l.k];
        let site = format!("H{k}");
        let mut ad = vec![s + 24, l.tabs[q.tab as usize] + 4 * q.idx as u64];
        let inp = l.input + (q.pos as u64 + 60) / 8;
        if k == 3 { ad.extend([s + 32, inp, s + 32]); }
        ad.push(l.out);
        code(&mut j, &site, 1, ad);
        code(&mut j, &site, 2, vec![s + 40]);
        let lens = l.tabs[0] + 0x6000 + 256 * q.tab as u64;
        let end = |j: &mut Join, l: &mut Lane| {
            l.runs += 4;
            let np = l.looks[l.k].pos as u64;
            code(j, &format!("{site}.end"), 0, vec![s + 64, s + 72, s + 80, s + 88, s + 40, l.out + 1, l.out, lens + 7, lens + 3, s + 32, l.input + np / 8, s + 32, s + 40, s + 16, l.runs + 2, l.runs, s + 16, s + 48, s + 24, s + 8, s + 40]);
        };
        if !q.slow {
            l.k += 1; l.out += q.c as u64;
            if q.end { end(&mut j, &mut l) } else if k == 3 { code(&mut j, "H3.test", 0, vec![]) } else { code(&mut j, &format!("H{k}.on"), 0, vec![]) }
        } else if k == 3 {
            code(&mut j, "H3.test", 0, vec![]);
            code(&mut j, "H3.slow", 0, vec![s + 64, s + 72, s + 80, s + 88, s + 24, l.tabs[q.tab as usize] + 4 * q.idx as u64, l.tabs[0] + 0x7000 + 2 * (q.idx as u64 & 63), l.out, s + 32, inp + 1, s + 32, s + 40]);
            l.k += 1; l.out += 1;
            if q.end { end(&mut j, &mut l) }
        }
        else { code(&mut j, &format!("H{k}.on"), 0, vec![]) }
        k = (k + 1) % 4;
    }
    j.t.ids.push(MARK);
    (j.t, l.k, lit)
}

/// lanes whose stop and input live in memory (three registers a lane: buffer, account, table)
fn lean_mem_code(lanes: usize) -> Code {
    let rs = [(r8, r9, r10), (r12, r13, r14), (r11, r15, rsi), (rdi, rdi, rdi)];
    let mut b = B::new();
    let mut top = b.a.create_label();
    b.a.set_label(&mut top).unwrap();
    let mut later = vec![];
    for k in 0..4 { for l in 0..lanes {
        let (buf, acc, tab) = rs[l];
        let m = 64 * l as i32;
        let site = format!("{}{}", ["A", "B", "C"][l], k);
        b.name(&site);
        let end = b.a.create_label();
        let a = &mut b.a;
        a.shrx(rax, buf, rdx).unwrap();
        a.mov(eax, dword_ptr(tab + rax * 4)).unwrap();
        if k == 3 {
            a.mov(rbp, qword_ptr(rsp + m + 32)).unwrap();
            a.mov(rbp, qword_ptr(rbp)).unwrap();
            a.bswap(rbp).unwrap();
            a.andn(rbx, acc, qword_ptr(rsp + m + 40)).unwrap();
            a.shrx(rbp, rbp, rbx).unwrap();
            a.or(buf, rbp).unwrap();
            a.rorx(ebx, lo(acc), 3).unwrap();
            a.and(ebx, 7).unwrap();
            a.add(qword_ptr(rsp + m + 32), rbx).unwrap();
            a.and(acc, -57).unwrap();
        }
        a.movzx(ebp, al).unwrap();
        a.shlx(buf, buf, rax).unwrap();
        a.shrx(rbx, acc, rcx).unwrap();
        a.shr(eax, 8).unwrap();
        a.mov(dword_ptr(rbx), eax).unwrap();
        a.add(acc, rbp).unwrap();
        a.cmp(acc, qword_ptr(rsp + m + 40)).unwrap();
        a.ja(end).unwrap();
        let mut ret = a.create_label();
        let r = R { buf, acc, tab, stop: rdi, inp: tab };
        if k == 3 {
            b.name(&format!("{site}.test"));
            b.a.test(ebp, ebp).unwrap();
            let sl = b.a.create_label();
            b.a.je(sl).unwrap();
            later.push((format!("{site}.slow"), r, sl, ret, true));
        }
        b.a.set_label(&mut ret).unwrap();
        later.push((format!("{site}.end"), r, end, ret, false));
    } }
    b.name("loop");
    b.a.jmp(top).unwrap();
    for (n, r, mut at, ret, slow) in later {
        b.name(&n);
        b.a.set_label(&mut at).unwrap();
        // (stop and input in and out of registers around the shared tails: five moves)
        b.a.mov(rdi, qword_ptr(rsp + 40)).unwrap();
        if !slow { b.a.mov(r.tab, qword_ptr(rsp + 32)).unwrap(); } else { b.a.mov(rbp, qword_ptr(rsp + 32)).unwrap(); }
        b.a.mov(qword_ptr(rsp + 32), rbp).unwrap();
        b.a.mov(qword_ptr(rsp + 40), rdi).unwrap();
        if slow { slow_code(&mut b, R { inp: rdi, ..r }, ret) } else { finish_run(&mut b, r, ret) }
    }
    b.done(0x40_0000)
}
fn lean_mem(c: &Code, mut ls: Vec<Lane>) -> (Trace, usize) {
    let mut e = Em::new(c);
    let (mut inside, mut from) = (false, 0);
    let used = |ls: &[Lane]| ls.iter().map(|l| l.k).sum::<usize>();
    loop {
        if !inside && used(&ls) >= 3000 { e.mark(1); inside = true; from = used(&ls); }
        for k in 0..4 { for j in 0..ls.len() {
            let site = format!("{}{}", ["A", "B", "C"][j], k);
            let s = STK + 64 * j as u64;
            let l = &mut ls[j];
            let x = l.looks[l.k];
            let mut ad = vec![l.tabs[x.tab as usize] + 4 * x.idx as u64];
            if k == 3 { ad.extend([s + 32, l.input + (x.pos as u64 + 60) / 8, s + 40, s + 32]); }
            ad.extend([l.out, s + 40]);
            e.go(&site, &ad);
            let lens = l.tabs[0] + 0x6000 + 256 * x.tab as u64;
            let end = |e: &mut Em, l: &mut Lane| {
                l.runs += 4;
                if l.k >= l.looks.len() { return; }
                let np = l.looks[l.k].pos as u64;
                e.go(&format!("{site}.end"), &[s + 40, s + 32, s + 32, s + 40, s + 8, l.out + 1, l.out, lens + 7, lens + 3, l.input + np / 8, s + 16, l.runs, l.runs + 2, s + 16, s + 24, s + 8]);
            };
            if x.slow {
                if k == 3 {
                    e.go(&format!("{site}.test"), &[]);
                    e.go(&format!("{site}.slow"), &[s + 40, s + 32, s + 32, s + 40, l.tabs[x.tab as usize] + 4 * x.idx as u64, l.tabs[0] + 0x7000 + 512 * x.tab as u64 + 2 * (x.idx as u64 & 63), l.out, l.input + (x.pos as u64 + 80) / 8]);
                    l.k += 1; l.out += 1;
                    if x.end { end(&mut e, l) }
                }
            } else {
                l.k += 1; l.out += x.c as u64;
                if x.end { end(&mut e, l) } else if k == 3 { e.go(&format!("{site}.test"), &[]); }
            }
            if !l.left() { e.mark(0); return (e.t, used(&ls) - from); }
        } }
        e.go("loop", &[]);
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = Trace::load(&a[2]).unwrap();
    let cfg = |l3: u64| Config { l3, ..Config::default() };
    let ips = [0x1550d4u64, 0x1550ef, 0x15510a, 0x155122, 0x15513b, 0x155154, 0x15516d, 0x155186, 0x1551a1, 0x1551bc, 0x1551d7, 0x1551f2];
    if a[3] == "fc" {
        let l71 = loads(&t, &ips, 103);
        for l3 in [55, 75, 95] {
            let none = Plan { n: 12, pre: 0, per: 0, num: 1, den: 1 };
            let alone = price(&format!("front 73 alone, l3={l3}"), &front_chase(&t, &[], none, "none").0, &cfg(l3)).cycles;
            let both = price(&format!("front 73 then shipped chase 71, l3={l3}"), &front_chase(&t, &[], none, "apart").0, &cfg(l3)).cycles;
            for (n, pre, per) in [(8, 0, 2), (12, 0, 2), (16, 0, 2), (16, 8, 2), (18, 0, 2), (24, 12, 2)] {
                let plan = Plan { n, pre, per, num: 1, den: 1 };
                let l = relane(&l71, n);
                let (tr, w, _) = front_chase(&t, &l, plan, "between");
                let o = price(&format!("front 73 + {per} hops/literal, {n} lanes, ahead {pre}, l3={l3}"), &tr, &cfg(l3));
                println!("      {w} of {} hops within; saves {} (chase left at {})", l.len(), both as i64 - o.cycles as i64, o.cycles as i64 - alone as i64);
            }
        }
        return;
    }
    if a[3] == "fh" {
        let d = std::fs::read(&a[1]).unwrap();
        let bs = blocks(&d);
        let ww = [10u32; 6];
        let c = cfg(55);
        for (num, den) in [(3, 4), (4, 5), (1, 1)] {
            let l = Lane::new(looks(&d, &bs[75], &ww), 0, &ww, 0x4000_0000);
            let all = l.looks.len();
            let (tr, k, lit) = front_huff(&t, l, num, den);
            for (n, c) in [("", c.clone()), (" oracle", Config { oracle: true, ..c.clone() }), (" flat", Config { flat: true, ..c.clone() })] {
                let o = price(&format!("front 73 + {num} lookups of 75 / {den} literals{n}"), &tr, &c);
                println!("      {k} of {all} lookups within {lit} literals: {:.2} cycles a lookup over the front alone", (o.cycles as f64 - 806198.) / k as f64);
            }
        }
        return;
    }
    if a[3] == "lanes" {
        let d = std::fs::read(&a[1]).unwrap();
        let bs = blocks(&d);
        let widths = |i: usize, wide: usize, w1: u32, w2: u32| -> [u32; 6] {
            let mut n = [0usize; 6];
            for &s in &bs[i].sel { n[s as usize] += 1; }
            let mut o: Vec<usize> = (0..6).collect();
            o.sort_by_key(|&t| std::cmp::Reverse(n[t]));
            let mut w = [w2; 6];
            for &t in &o[..wide] { w[t] = w1; }
            w
        };
        for i in [71, 73, 75] { let mut n = [0usize; 6]; for &s in &bs[i].sel { n[s as usize] += 1; } println!("selectors of {i}: {n:?}"); }
        for (wide, w1, w2) in [(6, 10, 10), (6, 9, 9), (3, 10, 9), (4, 10, 9), (2, 10, 9), (3, 10, 8), (6, 8, 8)] {
            let lane = |i: usize, id| { let ww = widths(i, wide, w1, w2); Lane::new(looks(&d, &bs[i], &ww), id, &ww, 0x4000_0000 + id * 0x1000_0000) };
            for set in [vec![73usize], vec![73, 75], vec![71, 73], vec![73, 75, 77]] {
                let ls: Vec<Lane> = set.iter().enumerate().map(|(j, &i)| lane(i, j as u64)).collect();
                let per: f64 = ls.iter().map(|l| l.looks.len() as f64).sum::<f64>() / ls.len() as f64;
                let syms: f64 = set.iter().map(|&i| bs[i].syms.len() as f64).sum::<f64>() / set.len() as f64;
                let (tr, k) = if set.len() < 3 { huff(&huff_code(set.len()), ls) } else { lean_mem(&lean_mem_code(3), ls) };
                let o = price(&format!("lanes {set:?} roots {wide} at {w1}, others {w2}"), &tr, &cfg(55));
                let a = o.cycles as f64 / k as f64;
                println!("      {:.2} cycles, {:.1} slots a lookup; {:.0} k cycles a block, {:.0} k at 104,353 symbols", a, o.slots as f64 / k as f64, a * per / 1000., a * per / 1000. * 104353. / syms);
            }
        }
        return;
    }
    if a[3] == "tail" {
        // the shipped front with named instructions of the queue step taken out of the trace
        let mut f = iced_x86::InstructionInfoFactory::new();
        let n: Vec<usize> = t.insts.iter().map(|i| cfe_sim::trace::mem_ops(&mut f, i).len()).collect();
        for (what, drop) in [("whole", vec![]), ("no base reload", vec![0x169480u64]), ("no low, no carry test", vec![0x169496, 0x16949a]), ("no vmovd", vec![0x1696d7]),
            ("no vmovd, low, carry test", vec![0x1696d7, 0x169496, 0x16949a]), ("all of these", vec![0x169480, 0x1696d7, 0x169496, 0x16949a])] {
            let mut o = Trace::default(); o.insts = t.insts.clone();
            let mut j = Join { t: o, n: n.clone() };
            for x in region(&t, &n, 1) { j.put(&t, &x, 0); }
            j.t.ids.push(MARK | 1);
            for x in region(&t, &n, 2) { if !drop.contains(&t.insts[x.0 as usize].ip()) { j.put(&t, &x, 0); } }
            j.t.ids.push(MARK);
            price(what, &j.t, &cfg(55));
        }
        return;
    }
    if a[3] == "x" {
        let d = std::fs::read(&a[1]).unwrap();
        let bs = blocks(&d);
        let ww = [10u32; 6];
        let lane = |i: usize, id: u64| Lane::new(looks(&d, &bs[i], &ww), id, &ww, 0x4000_0000 + id * 0x1000_0000);
        let h: Vec<u64> = a[4..8].iter().map(|x| u64::from_str_radix(x, 16).unwrap()).collect();
        for (n, c) in [("", cfg(55)), (" jcc", Config { jcc: true, ..cfg(55) }), (" oracle", Config { oracle: true, ..cfg(55) }), (" restart 25", Config { restart: 25, ..cfg(55) }), (" l2 l3 +50%", Config { l2: 21, l3: 80, ..cfg(55) })] {
            price(&format!("shipped decode_runs 73{n}"), &cut(&t, h[0], h[1], 1), &c);
            for (w, tr, k) in [("two lanes in registers", huff(&huff_code(2), vec![lane(73, 0), lane(75, 1)])), ("two lanes, stop and input in memory", lean_mem(&lean_mem_code(2), vec![lane(73, 0), lane(75, 1)])), ("one lane", huff(&huff_code(1), vec![lane(73, 0)]))].map(|(w, (tr, k))| (w, tr, k)) {
                let o = price(&format!("{w}{n}"), &tr, &c);
                println!("      {:.2} cycles, {:.1} slots a lookup; {:.0} k a block of 47,891 lookups", o.cycles as f64 / k as f64, o.slots as f64 / k as f64, o.cycles as f64 / k as f64 * 47.891);
            }
        }
        for l3 in [55, 75] {
            price(&format!("shipped chase 71 where it stands, l3={l3}"), &cut(&t, h[2], h[3], 103), &cfg(l3));
            price(&format!("shipped chase 73 where it stands, l3={l3}"), &cut(&t, h[2], h[3], 3), &cfg(l3));
        }
        return;
    }
    if a[3] == "m" {
        let d = std::fs::read(&a[1]).unwrap();
        let bs = blocks(&d);
        for i in [71, 73, 75] { let r = cfe::bz::runs(&bs[i]); println!("block {i}: retained {}", r.iter().filter(|x| x.1 <= 16).map(|x| x.1 as u64).sum::<u64>()); }
        // pairs of neighbouring full blocks: share of lookups with both lanes busy; excess clipped, stops
        let ww = [10u32; 6];
        let n: Vec<usize> = bs.iter().filter(|b| b.syms.len() > 30000).map(|b| looks(&d, b, &ww).len()).collect();
        let (mut both, mut all) = (0usize, 0usize);
        for c in n.chunks(2) { all += c.iter().sum::<usize>(); if c.len() == 2 { both += 2 * c[0].min(c[1]); } }
        println!("{} full blocks, {} lookups a block, overlap of static pairs {:.3}", n.len(), all / n.len(), both as f64 / all as f64);
        let (mut ends, mut clip, mut slow, mut x1, mut x2) = (0, 0, 0, 0, 0);
        for b in bs.iter().filter(|b| b.syms.len() > 30000) { for l in looks(&d, b, &ww) { ends += l.end as usize; slow += l.slow as usize; if !l.slow && l.natural > l.c { clip += 1; if l.natural - l.c == 1 { x1 += 1 } else { x2 += 1 } } } }
        println!("a block: ends {} clipped {} (1: {} 2: {}) slow {}", ends / n.len(), clip / n.len(), x1 / n.len(), x2 / n.len(), slow / n.len());
        return;
    }
    if a[3] == "solo" {
        let l71 = loads(&t, &ips, 103);
        for l3 in [45, 55, 65, 75, 95] {
            for (n, pre, per) in [(8, 0, 2), (12, 0, 2), (16, 0, 2), (24, 0, 2), (24, 12, 2)] {
                let l = relane(&l71, n);
                let o = price(&format!("chase alone on the tape: {n} lanes, ahead {pre}, l3={l3}"), &front_chase(&t, &l, Plan { n, pre, per, num: 1, den: 1 }, "solo").0, &cfg(l3));
                println!("      {:.2} cycles a hop", o.cycles as f64 / l.len() as f64);
            }
        }
        return;
    }
    if a[3] == "hc" {
        let d = std::fs::read(&a[1]).unwrap();
        let bs = blocks(&d);
        let l73 = loads(&t, &ips, 3);
        for l3 in [55, 75, 95] {
            for w in [10u32, 9] {
                let ww = [w; 6];
                let lane = |i: usize, id| Lane::new(looks(&d, &bs[i], &ww), id, &ww, 0x4000_0000 + id * 0x1000_0000);
                for (nlane, n, pre, per) in [(1, 12, 0, 2), (1, 24, 0, 2), (1, 24, 12, 2), (1, 36, 0, 3), (1, 36, 24, 3), (2, 24, 0, 1), (2, 24, 12, 1), (2, 36, 24, 1)] {
                    let hc = huff_code(nlane);
                    let ls = (0..nlane as u64).map(|j| lane(75 + 2 * j as usize, j)).collect();
                    let plan = Plan { n, pre, per, num: 1, den: 1 };
                    let (tr, h, k) = huff_chase(&hc, relane(&l73, n), plan, ls, None);
                    let o = price(&format!("{nlane} lane(s) root {w} + {per} hops/lookup, {n} lanes, ahead {pre}, l3={l3}"), &tr, &cfg(l3));
                    println!("      {h} hops {k} lookups: {:.2} cycles a lookup, {:.2} a hop, {:.1} slots a lookup", o.cycles as f64 / k as f64, o.cycles as f64 / h as f64, o.slots as f64 / k as f64);
                }
            }
        }
        return;
    }

    let d = std::fs::read(&a[1]).unwrap();
    let bs = blocks(&d);
    let w10 = [10u32; 6];
    for (i, n) in [(71usize, "71"), (73, "73"), (75, "75")] {
        let l = looks(&d, &bs[i], &w10);
        let c: usize = l.iter().map(|x| x.c as usize).sum();
        println!("block {n}: symbols {} lookups {} slow {} run ends {} clipped {}", c, l.len(), l.iter().filter(|x| x.slow).count(), l.iter().filter(|x| x.end).count(), l.iter().filter(|x| x.natural > x.c).count());
    }
    // the shipped code's price for the parts replaced
    let h: Vec<u64> = a[3..7].iter().map(|x| u64::from_str_radix(x, 16).unwrap()).collect();
    for l3 in [55, 75] {
        price(&format!("shipped decode_runs, block 73, l3={l3}"), &cut(&t, h[0], h[1], 1), &cfg(l3));
        price(&format!("shipped chase, block 73, l3={l3}"), &cut(&t, h[2], h[3], 3), &cfg(l3));
    }
    let ips: Vec<u64> = ips.iter().map(|x| if t.insts.iter().any(|i| i.ip() == *x) { *x } else { panic!("{x:x}") }).collect();
    let l71 = loads(&t, &ips, 103);
    let l73 = loads(&t, &ips, 3);
    println!("hops 71: {} 73: {}", l71.len(), l73.len());
    for w in [10u32, 9] {
        let ww = [w; 6];
        let lane = |i: usize, id| Lane::new(looks(&d, &bs[i], &ww), id, &ww, 0x4000_0000 + id * 0x1000_0000);
        for (n, ls) in [("one lane, 73", vec![lane(73, 0)]), ("two lanes, 73+75", vec![lane(73, 0), lane(75, 1)]), ("two lanes, 71+73", vec![lane(71, 0), lane(73, 1)])] {
            let c = huff_code(ls.len());
            let (tr, k) = huff(&c, ls);
            for (what, cf) in [("", cfg(55)), (" flat", Config { flat: true, ..cfg(55) }), (" oracle", Config { oracle: true, ..cfg(55) })] {
                let o = price(&format!("lean {n} root {w}{what}"), &tr, &cf);
                println!("      {k} lookups: {:.2} cycles, {:.1} slots a lookup", o.cycles as f64 / k as f64, o.slots as f64 / k as f64);
            }
        }
        for l3 in [55, 75] {
            for nl in [0usize, 16, 20, 24] {
                if nl == 0 && w == 9 { continue; }
                let c = chase_code(nl);
                let (tr, hops, k) = chase(&c, nl, &l73, (nl > 0).then(|| lane(75, 0)));
                let o = price(&format!("chase 73 + {nl} lookups of 75 / 4 rounds, root {w}, l3={l3}"), &tr, &cfg(l3));
                println!("      {hops} hops, {k} lookups: {:.2} cycles a round, {:.1} slots a round, {:.2} lookups a round", o.cycles as f64 / hops as f64 * 12., o.slots as f64 / hops as f64 * 12., k as f64 / hops as f64 * 12.);
            }
        }
    }
}

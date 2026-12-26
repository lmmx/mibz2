#![allow(unused)]


use cfe::bz::{blocks, Block, Canon};
use cfe_sim::model::{self, Config};
use cfe_sim::trace::{Trace, MARK};
use iced_x86::code_asm::*;
use iced_x86::{Decoder, DecoderOptions, Instruction};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
struct Look { tab: u8, idx: u16, c: u8, len: u8, slow: bool, far: bool, end: bool, natural: u8, runlast: bool, pos: usize }

/// a block's lookups with a root of `w[t]` bits for table t, clipped at run ends
fn looks(d: &[u8], b: &Block, w: &[u32; 6]) -> Vec<Look> {
    let alpha = b.alpha();
    let codes: Vec<_> = b.lens.iter().map(|l| Canon::new(l).codes(alpha)).collect();
    let peek = |at: usize, n: u32| -> u32 {
        let mut v = 0u64;
        for k in 0..8 { v = v << 8 | *d.get((at >> 3) + k).unwrap_or(&0) as u64; }
        ((v << (at & 7)) >> (64 - n)) as u32
    };
    let g_ = mode() & 8 != 0;
    let uniq: Vec<Vec<u8>> = codes.iter().zip(w.iter()).map(|(cd, &r)| { let mut m = vec![0u32; 1 << r]; for &(c, l) in cd { if l as u32 > r { m[(c >> (l as u32 - r)) as usize] |= 1 << l; } } cd.iter().map(|&(c, l)| (l as u32 > r && m[(c >> (l as u32 - r)) as usize].count_ones() == 1) as u8).collect() }).collect();
    // root entries: natural count and bits
    let mut root: Vec<Vec<(u8, u8)>> = Vec::new();
    for (t, cds) in codes.iter().enumerate() {
        let r = w[t];
        let mut one = vec![(0u16, 0u8); 1 << r];
        for (s, &(c, l)) in cds.iter().enumerate() {
            if l as u32 <= r && l > 0 && s != alpha - 1 && s != 256 {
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
        while h < b.sel.len() && b.sel[h] == b.sel[g] && !(g_ && h - g == 4) { h += 1; }
        let stop = (h * 50).min(b.syms.len());
        let t = b.sel[g] as usize;
        while i < stop {
            let idx = peek(at, w[t]);
            let (c, len) = root[t][idx as usize];
            let (take, bits, slow) = if c == 0 { (1u8, b.bits[i] as usize, true) } else {
                let k = (c as usize).min(stop - i);
                (k as u8, b.bits[i..i + k].iter().map(|&x| x as usize).sum(), false)
            };
            let far = g_ && slow && b.syms[i] != 256 && uniq[t][b.syms[i] as usize] == 1; let slow = slow && !far;
            if !slow && !far && take == c { assert_eq!(bits, len as usize); }
            out.push(Look { tab: t as u8, idx: idx as u16, c: take, len: bits as u8, slow, far, end: i + take as usize == stop, natural: c, runlast: false, pos: at });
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
static MODE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn mode() -> u32 { MODE.load(std::sync::atomic::Ordering::Relaxed) }
/// mode bit 0: the symbols by a second load; bit 1: least significant bit first (bzhi in place of shrx, no bswap)
fn step(b: &mut B, r: R, refill: bool, end: CodeLabel, slow: Option<CodeLabel>) {
    let a = &mut b.a;
    if mode() & 2 != 0 { a.bzhi(rax, r.buf, rdx).unwrap(); } else { a.shrx(rax, r.buf, rdx).unwrap(); }
    if mode() & 1 != 0 {
        a.mov(ebp, dword_ptr(r.tab + rax * 4)).unwrap();
        a.mov(eax, dword_ptr(r.tab + rax * 4 + 1)).unwrap();
        if refill { a.mov(qword_ptr(rsp + 120), rbp).unwrap(); refill_(a, r); a.mov(rbp, qword_ptr(rsp + 120)).unwrap(); }
        if mode() & 2 != 0 { a.shrx(r.buf, r.buf, rbp).unwrap(); } else { a.shlx(r.buf, r.buf, rbp).unwrap(); }
        a.movzx(ebp, bpl).unwrap();
        a.shrx(rbx, r.acc, rcx).unwrap();
    } else {
        a.mov(eax, dword_ptr(r.tab + rax * 4)).unwrap();
        if refill { refill_(a, r); }
        if mode() & 8 != 0 {
            a.shrx(rbx, r.acc, rcx).unwrap();
            a.movzx(ebp, bl).unwrap();
            a.mov(dword_ptr(rsp + rbp * 4 + 0x800), lo(r.buf)).unwrap();
        }
        a.movzx(ebp, al).unwrap();
        if mode() & 2 != 0 { a.shrx(r.buf, r.buf, rax).unwrap(); } else { a.shlx(r.buf, r.buf, rax).unwrap(); }
        if mode() & 8 == 0 { a.shrx(rbx, r.acc, rcx).unwrap(); }
        if mode() & 4 == 0 { a.shr(eax, 8).unwrap(); }
    }
    a.mov(dword_ptr(rbx), eax).unwrap();
    a.add(r.acc, rbp).unwrap();
    a.cmp(r.acc, r.stop).unwrap();
    a.ja(end).unwrap();
    let _ = slow;
}
fn refill_(a: &mut CodeAssembler, r: R) {
    a.mov(rbp, qword_ptr(r.inp)).unwrap();
    if mode() & 2 == 0 { a.bswap(rbp).unwrap(); }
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
    if mode() & 8 != 0 {
        // [the run's first symbol] r8.. stay; four more registers by the stack
        for (i, q) in [rsi, rdi, r8].into_iter().enumerate() { a.mov(qword_ptr(s + 128 + 8 * i as i32), q).unwrap(); }
        a.mov(rsi, qword_ptr(s + 160)).unwrap(); // where the run began
        a.mov(rdi, qword_ptr(s + 168)).unwrap(); // its table
        a.mov(r8d, dword_ptr(s + 176)).unwrap(); // its symbols
        let mut top = a.create_label();
        let nm = format!("{}w", b.marks.last().unwrap().0);
        b.name(&nm);
        let a = &mut b.a;
        a.set_label(&mut top).unwrap();
        a.vpcmpeqb(ymm0, ymm7, ymmword_ptr(rsi)).unwrap();
        a.vpcmpeqb(ymm1, ymm7, ymmword_ptr(rsi + 32)).unwrap();
        a.vpmovmskb(eax, ymm0).unwrap(); a.vpmovmskb(ebx, ymm1).unwrap();
        a.shl(rbx, 32).unwrap(); a.or(rax, rbx).unwrap();
        a.bzhi(rax, rax, r8).unwrap();
        let mut none = a.create_label();
        a.test(rax, rax).unwrap(); a.je(none).unwrap();
        b.name(&format!("{nm}i"));
        let a = &mut b.a;
        let mut it = a.create_label(); a.set_label(&mut it).unwrap();
        a.tzcnt(rbx, rax).unwrap();
        a.lea(ecx, dword_ptr(rbx + rsi)).unwrap();
        a.movzx(ecx, cl).unwrap();
        a.mov(ecx, dword_ptr(rsp + rcx * 4 + 0x800)).unwrap();  // the bits at the code
        a.mov(edx, ecx).unwrap(); a.and(edx, 1023).unwrap();
        a.mov(edx, dword_ptr(rdi + rdx * 4)).unwrap();           // its entry: the place of its symbols, their number
        a.shr(ecx, 10).unwrap();
        a.shr(edx, 16).unwrap();
        a.bzhi(ecx, ecx, edx).unwrap();
        a.shr(edx, 8).unwrap();
        a.add(ecx, edx).unwrap();
        a.movzx(ecx, byte_ptr(rdi + rcx + 0x7000)).unwrap();
        a.mov(byte_ptr(rsi + rbx), cl).unwrap();
        a.blsr(rax, rax).unwrap();
        a.jne(it).unwrap();
        b.name(&format!("{nm}e"));
        let a = &mut b.a;
        a.set_label(&mut none).unwrap();
        a.add(rsi, 64).unwrap();
        a.sub(r8d, 64).unwrap();
        a.ja(top).unwrap();
        b.name(&format!("{nm}z"));
        let a = &mut b.a;
        for (i, q) in [rsi, rdi, r8].into_iter().enumerate() { a.mov(q, qword_ptr(s + 128 + 8 * i as i32)).unwrap(); }
        a.mov(ecx, 6).unwrap(); a.mov(edx, 54).unwrap();
        a.jmp(ret).unwrap();
        return;
    }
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
    if mode() & 1 != 0 { ad.push(l.tabs[x.tab as usize] + 4 * x.idx as u64 + 1); if refill { ad.push(STK + 120); } }
    if refill { ad.push(l.input + (x.pos as u64 + 60) / 8); if mode() & 1 != 0 { ad.push(STK + 120); } }
    if mode() & 8 != 0 { ad.push(STK + 0x800 + 0x400 * l.ord + 4 * (l.out & 255)); }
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
    let mut ad = vec![sk + 8, l.out + 1, l.out, lens + 7, lens + 3, l.input + np / 8, sk + 16, l.runs, l.runs + 2, sk + 16, sk + 24, sk + 8];
    if mode() & 8 == 0 { e.go(&format!("{site}.end"), &ad); return; }
    let t = STK + 128;
    ad.extend([t, t + 8, t + 16, t + 32, t + 40, t + 48]);
    e.go(&format!("{site}.end"), &ad);
    // the run's symbols, from the lookups before this one
    let mut j = l.k; let mut n = 0usize; let mut far = vec![];
    loop { j -= 1; n += l.looks[j].c as usize; if l.looks[j].far { far.push((n, l.looks[j])); } if j == 0 || l.looks[j - 1].end { break; } }
    let o = l.out - n as u64;
    let mut w = 0;
    while w < n {
        e.go(&format!("{site}.endw"), &[o + w as u64, o + w as u64 + 32]);
        for &(back, q) in far.iter().rev().filter(|f| (n - f.0) / 64 * 64 == w) {
            let at = o + (n - back) as u64;
            e.go(&format!("{site}.endwi"), &[STK + 0x800 + 0x400 * l.ord + 4 * (at & 255), l.tabs[q.tab as usize] + 4 * q.idx as u64, l.tabs[0] + 0x7000 + 512 * q.tab as u64 + (q.pos as u64 & 63), at]);
        }
        e.go(&format!("{site}.endwe"), &[]);
        w += 64;
    }
    e.go(&format!("{site}.endwz"), &[t, t + 8, t + 16]);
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


fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let bs = blocks(&d);
    let set: Vec<usize> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
    let cap: usize = a[3].parse().unwrap();
    for spec in &a[4..] {
        MODE.store(spec.contains('l') as u32 + 2 * spec.contains('b') as u32 + 4 * spec.contains('x') as u32 + 8 * spec.contains('g') as u32, std::sync::atomic::Ordering::Relaxed);
        let w = [spec.trim_end_matches(|c: char| c.is_alphabetic()).parse::<u32>().unwrap(); 6];
        let mut syms = 0f64; let mut looksn = 0f64;
        let ls: Vec<Lane> = set.iter().enumerate().map(|(j, &i)| { let mut l = looks(&d, &bs[i], &w); let sy: usize = l.iter().map(|x| x.c as usize).sum(); syms += sy as f64; looksn += l.len() as f64;
            let sl = l.iter().filter(|x| x.slow).count(); print!("[far {}] ", l.iter().filter(|x| x.far).count()); let en = l.iter().filter(|x| x.end).count();
            println!("block {i}: {sy} symbols {} lookups, {:.3} symbols each, slow {sl}, run ends {en}", l.len(), sy as f64 / l.len() as f64);
            l.truncate(cap); Lane::new(l, j as u64, &w, 0x4000_0000 + j as u64 * 0x1000_0000) }).collect();
        let c = huff_code(ls.len());
        let (tr, k) = huff(&c, ls);
        let mut cf = Config { l3: 55, ..Config::default() };
        if spec.contains('o') { cf.oracle = true; } if spec.contains('f') { cf.flat = true; } if spec.contains('w') { cf.way = false; } if spec.contains('d') { cf.bind = false; } if spec.contains('q') { cf = Config { oracle: cf.oracle, ..cf }; cf.restart = 25; }
        let o = price(&format!("lean {} lanes root {spec}", set.len()), &tr, &cf);
        let r = syms / looksn;
        println!("      {:.2} cycles, {:.1} slots a lookup; {:.3} cycles, {:.2} slots a symbol", o.cycles as f64 / k as f64, o.slots as f64 / k as f64, o.cycles as f64 / k as f64 / r, o.slots as f64 / k as f64 / r);
    }
}
struct Hops<'a>(&'a u8);
impl Hops<'_> { fn some(&mut self, _: &mut Trace, _: usize) {} }

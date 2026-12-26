#[path = "../emu.rs"] mod emu;
use emu::*;
use cfe::bz::{blocks, Block, Canon};
use cfe_sim::model::Config;
use iced_x86::code_asm::*;
const STK: u64 = 0x7f00_0000_0000;
const STAGE: u64 = STK + 0x1000;
const SCH: u64 = 0x800; // the schedule, 100 bytes a group
#[derive(Clone, Copy)]
struct P { l: usize, n: usize, g: usize, bare: bool }
impl P {
    fn nb(&self) -> usize { 50 / self.n }
    fn span(&self) -> usize { (100 * self.g + 63) / 64 * 64 + 64 }
    fn log(&self) -> usize { self.span() * self.l }
}
struct Lane { idx: Vec<u16>, bits: Vec<u8>, cls: Vec<u8>, sel: Vec<u8>, pos: Vec<usize>, sub: Vec<u16>, r: [u32; 6], at: [u64; 6], long: u64, inp: u64, out: u64, over: usize }
/// `kib` over 8: the roots' bytes a lane, spread by gain; else the width of every root
fn lane(d: &[u8], b: &Block, w: u32, id: u64) -> Lane {
    let nt = b.lens.len();
    let codes: Vec<_> = b.lens.iter().map(|l| Canon::new(l).codes(b.alpha())).collect();
    let class = |t: usize, r: u32| -> Vec<u8> {
        let mut lens = vec![0u32; 1 << r];
        for &(c, l) in &codes[t] { if l as u32 > r { lens[(c >> (l as u32 - r)) as usize] |= 1 << l; } }
        codes[t].iter().enumerate().map(|(s, &(c, l))| if s == b.alpha() - 1 { 2u8 } else if l as u32 <= r { (s == 256) as u8 } else if lens[(c >> (l as u32 - r)) as usize].count_ones() == 1 { 1 } else { 2 }).collect()
    };
    let mut r = [if w > 13 { 9 } else { w }; 6];
    if w > 13 {
        // by code lengths alone, as a builder would: 2^-len a symbol, the table's share of the selectors
        let mut u = [0f64; 6]; for &s in &b.sel { u[s as usize] += 50.; }
        let cost = |t: usize, r: u32| { let c = class(t, r); codes[t].iter().zip(&c).map(|(&(_, l), &k)| u[t] * 0.5f64.powi(l as i32) * [0., 6., 100.][k as usize]).sum::<f64>() };
        let budget = w as usize * 1024 - if w > 100 { 0 } else { 0 };
        let bytes = |r: &[u32; 6]| (0..nt).map(|t| 2usize << r[t]).sum::<usize>();
        loop {
            let mut best = (0f64, 0, 0);
            for t in 0..nt { for up in 1..=2 { if r[t] + up <= 12 { let mut q = r; q[t] += up; if bytes(&q) <= budget { let g = (cost(t, r[t]) - cost(t, q[t])) / (bytes(&q) - bytes(&r)) as f64; if g > best.0 { best = (g, t, up); } } } } }
            if best.0 == 0. { break; } r[best.1] += best.2;
        }
    }
    let mut at = [0u64; 6]; let mut a = 0x1000_0000 + id * 0x10_0000 + id * 0x1040;
    for t in 0..nt { at[t] = a; a += 2 << r[t]; }
    let peek = |at: usize, n: u32| -> u32 { let mut v = 0u64; for k in 0..8 { v = v << 8 | *d.get((at >> 3) + k).unwrap_or(&0) as u64; } ((v << (at & 7)) >> (64 - n)) as u32 };
    let cll: Vec<_> = (0..nt).map(|t| class(t, r[t])).collect();
    // a long code's place in its table's list of long symbols
    let subs: Vec<Vec<u16>> = (0..nt).map(|t| { let mut v = vec![0u16; b.alpha()]; let mut o: Vec<usize> = (0..b.alpha()).filter(|&s| codes[t][s].1 as u32 > r[t]).collect(); o.sort_by_key(|&s| (codes[t][s].0 as u64) << (20 - codes[t][s].1)); for (k, s) in o.into_iter().enumerate() { v[s] = k as u16; } v }).collect();
    let (mut idx, mut cls, mut pos, mut sub) = (vec![], vec![], vec![], vec![]);
    let mut q = b.data_bit;
    for (i, &n) in b.bits.iter().enumerate() {
        let t = b.sel[i / 50] as usize;
        let s = b.syms.get(i).copied().unwrap_or(b.alpha() as u16 - 1) as usize;
        idx.push((peek(q, r[t]).reverse_bits() >> (32 - r[t])) as u16); cls.push(cll[t][s]); pos.push(q); sub.push(subs[t][s]); q += n as usize;
    }
    Lane { idx, bits: b.bits.clone(), cls, sel: b.sel.clone(), pos, sub, r, at, long: a, inp: 0x4000_0000 + id * 0x2_0000, out: 0x2000_0000 + id * 0x100_0000, over: 0 }
}
fn code(p: P) -> Code {
    let bf: Vec<AsmRegister64> = [r8, r9, r10, r11, rsi, rbx][..p.l].to_vec();
    let tb: Vec<AsmRegister64> = [r12, r13, r14, r15, rdi, rdx][..p.l].to_vec();
    let mut b = B::new();
    let mut later = vec![];
    let (ssz, lg) = (p.span() as i32, p.log() as i32);
    let look = |a: &mut CodeAssembler, l: usize| { a.bzhi(rax, bf[l], tb[l]).unwrap(); a.movzx(eax, word_ptr(tb[l] + rax * 2 - 10)).unwrap(); };
    let mut top = b.a.create_label();
    b.name("pre"); b.a.nop().unwrap();
    b.a.set_label(&mut top).unwrap();
    for j in 0..p.n - 1 { for l in 0..p.l {
        b.name(&format!("s{j}.{l}"));
        look(&mut b.a, l); b.a.shrx(bf[l], bf[l], rax).unwrap();
        b.a.mov(word_ptr(rbp + l as i32 * ssz + 2 * j as i32), ax).unwrap();
    } }
    for l in 0..p.l {
        b.name(&format!("r.{l}"));
        look(&mut b.a, l);
        let slow = b.a.create_label();
        let a = &mut b.a;
        a.lzcnt(rcx, bf[l]).unwrap();
        a.cmp(ecx, 53).unwrap();
        a.ja(slow).unwrap();
        b.name(&format!("r2.{l}"));
        let a = &mut b.a;
        if p.l < 6 { a.shrx(bf[l], rcx, rbx).unwrap(); } else { a.mov(bf[l], rcx).unwrap(); a.shr(bf[l], 3).unwrap(); }
        a.add(bf[l], qword_ptr(rsp + 8 * l as i32)).unwrap();
        a.mov(qword_ptr(rsp + 8 * l as i32), bf[l]).unwrap();
        a.mov(bf[l], qword_ptr(bf[l])).unwrap();
        if p.l < 6 { a.or(bf[l], rdx).unwrap(); } else { a.bts(bf[l], 63).unwrap(); }
        a.and(ecx, 7).unwrap();
        a.shrx(bf[l], bf[l], rcx).unwrap();
        a.mov(qword_ptr(rbp + lg + l as i32 * ssz), bf[l]).unwrap();
        a.shrx(bf[l], bf[l], rax).unwrap();
        a.mov(word_ptr(rbp + l as i32 * ssz + 2 * (p.n as i32 - 1)), ax).unwrap();
        let mut ret = b.a.create_label();
        b.a.set_label(&mut ret).unwrap();
        later.push((l, slow, ret));
    }
    b.name("batch");
    b.a.add(rbp, 2 * p.n as i32).unwrap();
    b.a.cmp(rbp, qword_ptr(rsp + 64)).unwrap();
    b.a.jne(top).unwrap();
    b.name("group");
    let k = STAGE - STK - SCH;
    for l in 0..p.l { b.a.mov(tb[l], qword_ptr(rbp - k as i32 + 8 * l as i32)).unwrap(); }
    b.a.add(qword_ptr(rsp + 64), 100).unwrap();
    b.a.cmp(rbp, qword_ptr(rsp + 72)).unwrap();
    b.a.jne(top).unwrap();
    b.name("strip");
    for (k, r) in bf.iter().enumerate() { b.a.mov(qword_ptr(rsp + 128 + 8 * k as i32), *r).unwrap(); }
    {
        let a = &mut b.a;
        a.vmovdqu(ymm5, ymmword_ptr(rsp + 256)).unwrap();
        a.lea(rdi, qword_ptr(rsp + 0x300)).unwrap(); // the list
        a.xor(r9d, r9d).unwrap();
        a.mov(rbx, qword_ptr(rsp + 0x1f8)).unwrap();
    }
    // a lane's strip: rounds of 64 symbols, the last ones past its end harmless
    let mut lane_ = b.a.create_label();
    b.a.set_label(&mut lane_).unwrap();
    b.name("lane"); b.a.mov(r10, qword_ptr(rbx)).unwrap();
    let words = (50 * p.g).div_ceil(64);
    let mut backs = vec![];
    for w in 0..words {
        b.name(&format!("pack{w}"));
        let a = &mut b.a;
        let st = |x: i32| ymmword_ptr(rsp + r9 * 2 + 0x1000 + 128 * w as i32 + x);
        // (the stage address in a register of its own: r8)
        if w == 0 { a.lea(r8, qword_ptr(rsp + r9 * 2 + 0x1000)).unwrap(); }
        let _ = st;
        for h in 0..2 {
            let o = 128 * w as i32 + 64 * h;
            a.vmovdqa(ymm0, ymmword_ptr(r8 + o)).unwrap();
            a.vmovdqa(ymm1, ymmword_ptr(r8 + o + 32)).unwrap();
            a.vpsrlw(ymm2, ymm0, 8).unwrap(); a.vpsrlw(ymm3, ymm1, 8).unwrap();
            a.vpackuswb(ymm2, ymm2, ymm3).unwrap();
            a.vpermq(ymm2, ymm2, 0xd8).unwrap();
            a.vmovdqu(ymmword_ptr(r10 + 64 * w as i32 + 32 * h), ymm2).unwrap();
            a.vpsllw(ymm0, ymm0, 8).unwrap(); a.vpsllw(ymm1, ymm1, 8).unwrap();
            a.vpacksswb(ymm0, ymm0, ymm1).unwrap();
            a.vpermq(ymm0, ymm0, 0xd8).unwrap();
            a.vpmovmskb(if h == 0 { eax } else { ecx }, ymm0).unwrap();
        }
        a.shl(rcx, 32).unwrap(); a.or(rax, rcx).unwrap();
        if w + 1 == words && 50 * p.g % 64 != 0 { a.bzhi(rax, rax, r15).unwrap(); }
        a.popcnt(rdx, rax).unwrap();
        for k in 0..4 {
            a.tzcnt(rcx, rax).unwrap();
            a.lea(ecx, dword_ptr(rcx + r9 + 64 * w as i32)).unwrap();
            a.mov(dword_ptr(rdi + 4 * k), ecx).unwrap();
            if k < 3 { a.blsr(rax, rax).unwrap(); }
        }
        a.lea(rdi, qword_ptr(rdi + rdx * 4)).unwrap();
        a.cmp(edx, 4).unwrap();
        let many = a.create_label();
        a.ja(many).unwrap();
        let mut back = a.create_label();
        b.name(&format!("on{w}")); b.a.set_label(&mut back).unwrap();
        b.a.nop().unwrap();
        backs.push((many, back));
    }
    b.name("lane2");
    b.a.add(r9, p.span() as i32 / 2).unwrap();
    b.a.add(rbx, 8).unwrap();
    b.a.cmp(rbx, qword_ptr(rsp + 0x1f0)).unwrap();
    b.a.jne(lane_).unwrap();
    b.name("fixpre");
    {
        let a = &mut b.a;
        a.lea(rsi, qword_ptr(rsp + 0x300)).unwrap();
        a.cmp(rsi, rdi).unwrap();
        let mut none = a.create_label();
        a.je(none).unwrap();
        b.name("fix");
        let a = &mut b.a;
        let mut fx = a.create_label();
        a.set_label(&mut fx).unwrap();
        a.mov(eax, dword_ptr(rsi)).unwrap();
        a.movzx(edx, word_ptr(r14 + rax * 4)).unwrap();        // its batch's first place
        a.movzx(r10d, byte_ptr(r14 + rax * 4 + 2)).unwrap();   // its group of the strip
        a.mov(ecx, eax).unwrap(); a.sub(ecx, edx).unwrap(); a.shl(ecx, 4).unwrap();
        a.bzhi(rcx, qword_ptr(rsp + rdx * 2 + 0x1000), rcx).unwrap();
        a.and(rcx, r12).unwrap();
        a.imul_2(rcx, r13).unwrap();
        a.shr(rcx, 48).unwrap();
        a.shrx(rdx, qword_ptr(rsp + rdx * 2 + 0x1000 + lg), rcx).unwrap(); // its code, lowest
        a.mov(rbx, qword_ptr(rsp + r10 * 8 + 0x280)).unwrap(); // its table's long symbols and its root's width
        a.mov(r11, qword_ptr(rsp + r10 * 8 + 0x200)).unwrap(); // out, less the place
        a.shrx(rdx, rdx, rbx).unwrap();
        a.movzx(ecx, word_ptr(rsp + rax * 2 + 0x1000)).unwrap();
        a.movzx(ebp, ch).unwrap();
        a.test(cl, 64).unwrap();                               // a 256: by hand
        a.jne(none).unwrap();
        b.name("fix2");
        let a = &mut b.a;
        a.sub(ecx, ebx).unwrap();                              // the bits past the root
        a.bzhi(rdx, rdx, rcx).unwrap();
        a.lea(rdx, qword_ptr(rdx + rbp * 2)).unwrap();
        a.movzx(edx, byte_ptr(rbx + rdx)).unwrap();
        a.mov(byte_ptr(r11 + rax), dl).unwrap();
        a.add(rsi, 4).unwrap();
        a.cmp(rsi, rdi).unwrap();
        a.jne(fx).unwrap();
        b.name("next");
        b.a.set_label(&mut none).unwrap();
        for l in 0..p.l {
            let a = &mut b.a; let m = 8 * l as i32;
            a.mov(rax, qword_ptr(rsp + 0x380 + m)).unwrap();
            for g in 0..p.g as i32 {
                a.mov(rcx, qword_ptr(rax + 8 * g)).unwrap();
                a.mov(qword_ptr(rsp + SCH as i32 + 100 * g + m), rcx).unwrap();
            }
            a.add(rax, 8 * p.g as i32).unwrap();
            a.mov(qword_ptr(rsp + 0x380 + m), rax).unwrap();
            a.cmp(rax, qword_ptr(rsp + 0x3c0 + m)).unwrap();
            a.jae(none).unwrap();
            a.mov(rcx, qword_ptr(rsp + m)).unwrap();
            a.cmp(rcx, qword_ptr(rsp + 0x400 + m)).unwrap();
            a.ja(none).unwrap();
            a.add(qword_ptr(rsp + 0x440 + m), 50 * p.g as i32).unwrap();
        }
        for (k, r) in bf.iter().enumerate() { b.a.mov(*r, qword_ptr(rsp + 128 + 8 * k as i32)).unwrap(); }
        for r in &tb { b.a.mov(*r, qword_ptr(rsp + 160)).unwrap(); }
        b.a.lea(rbp, qword_ptr(rsp + 0x1000)).unwrap();
        b.a.lea(rax, qword_ptr(rbp + 100)).unwrap();
        b.a.mov(qword_ptr(rsp + 64), rax).unwrap();
        b.a.mov(ebx, 3).unwrap(); b.a.mov(rdx, qword_ptr(rsp + 168)).unwrap();
        b.a.jmp(top).unwrap();
        for (w, (mut many, back)) in backs.into_iter().enumerate() {
            b.name(&format!("many{w}"));
            b.a.set_label(&mut many).unwrap();
            b.a.blsr(rax, rax).unwrap();
            b.a.lea(rdx, qword_ptr(rdi)).unwrap();
            let mut m2 = b.a.create_label();
            b.name(&format!("manyb{w}"));
            let a = &mut b.a;
            a.set_label(&mut m2).unwrap();
            a.tzcnt(rcx, rax).unwrap(); a.lea(ecx, dword_ptr(rcx + r9 + 64 * w as i32)).unwrap(); a.mov(dword_ptr(rdx), ecx).unwrap(); a.add(rdx, 4).unwrap();
            a.blsr(rax, rax).unwrap();
            a.jne(m2).unwrap();
            b.name(&format!("manyc{w}"));
            b.a.jmp(back).unwrap();
        }
    }
    // a batch by hand: the place of the first entry without a length, its code by the second level, and the batch again
    for (l, mut slow, ret) in later {
        b.a.set_label(&mut slow).unwrap();
        b.name(&format!("w.{l}"));
        let a = &mut b.a; let o = l as i32 * ssz;
        a.mov(qword_ptr(rsp + 104), rdx).unwrap(); a.mov(qword_ptr(rsp + 112), rsi).unwrap();
        a.vmovdqu(xmm0, xmmword_ptr(rbp + o - 2)).unwrap();
        a.vpand(xmm0, xmm0, xmm7).unwrap();
        a.vpcmpeqw(xmm1, xmm0, xmm6).unwrap();
        a.vpmovmskb(ecx, xmm1).unwrap();
        a.or(ecx, 0x10000).unwrap();
        a.tzcnt(ecx, ecx).unwrap();
        a.vpand(xmm0, xmm0, xmmword_ptr(rsp + rcx * 8 + 0x500)).unwrap(); // the entries before it
        a.vpsadbw(xmm0, xmm0, xmm8).unwrap();
        a.vpshufd(xmm1, xmm0, 0x4e).unwrap(); a.vpaddd(xmm0, xmm0, xmm1).unwrap();
        a.vmovd(edx, xmm0).unwrap();
        a.mov(rax, qword_ptr(rbp + lg + o - 2 * p.n as i32)).unwrap(); // the last refill's bits
        a.shrx(rsi, rax, rdx).unwrap();
        a.bzhi(rcx, rsi, tb[l]).unwrap();
        a.movzx(ecx, word_ptr(tb[l] + rcx * 2 - 10)).unwrap();
        a.shr(ecx, 6).unwrap();
        a.shrx(rsi, rsi, tb[l]).unwrap(); a.and(esi, 1023).unwrap();
        a.add(rcx, qword_ptr(rsp + 0x588)).unwrap();
        a.movzx(ecx, word_ptr(rcx + rsi * 2)).unwrap();
        a.mov(qword_ptr(rsp + 120), rcx).unwrap();
        // the last entry of the batch before, and this one's
        a.lzcnt(rdx, rax).unwrap();
        for j in 0..=p.n as i32 {
            a.bzhi(rsi, rax, tb[l]).unwrap();
            a.movzx(esi, word_ptr(tb[l] + rsi * 2 - 10)).unwrap();
            a.cmp(sil, 63).unwrap();
            a.cmove(esi, ecx).unwrap();
            if j < p.n as i32 { a.shrx(rax, rax, rsi).unwrap(); }
            a.mov(word_ptr(rbp + o - 2 + 2 * j), si).unwrap();
        }
        a.lzcnt(rcx, rax).unwrap();
        a.cmp(ecx, 53).unwrap();
        a.ja(ret).unwrap();
        b.name(&format!("w3.{l}"));
        let a = &mut b.a;
        a.mov(rax, rsi).unwrap();
        a.mov(rdx, qword_ptr(rsp + 104)).unwrap(); a.mov(rsi, qword_ptr(rsp + 112)).unwrap();
        a.shrx(bf[l], rcx, rbx).unwrap();
        a.add(bf[l], qword_ptr(rsp + 8 * l as i32)).unwrap();
        a.mov(qword_ptr(rsp + 8 * l as i32), bf[l]).unwrap();
        a.mov(bf[l], qword_ptr(bf[l])).unwrap();
        a.or(bf[l], rdx).unwrap(); a.and(ecx, 7).unwrap(); a.shrx(bf[l], bf[l], rcx).unwrap();
        a.mov(qword_ptr(rbp + lg + o), bf[l]).unwrap();
        a.shrx(bf[l], bf[l], rax).unwrap();
        a.jmp(ret).unwrap();
    }
    b.done(0x40_0000)
}
struct Sum { syms: usize, events: usize, flagged: usize }
fn run(c: &Code, p: P, ls: &mut [Lane], groups: usize, warm: usize) -> (cfe_sim::trace::Trace, Sum) {
    let mut e = Em::new(c);
    let ngr = ls.iter().map(|l| l.idx.len() / 50).min().unwrap().min(groups) / p.g * p.g;
    let mut s = Sum { syms: 0, events: 0, flagged: 0 };
    let (ssz, lg) = (p.span() as u64, p.log() as u64);
    let words = (50 * p.g).div_ceil(64);
    let mut carry = vec![(false, 0u32); p.l];
    e.go("pre", &[]);
    let mut g = 0;
    while g < ngr {
        if g == warm { e.mark(1); }
        let counted = g >= warm;
        for q in 0..p.g {
            let base = STAGE + 100 * q as u64;
            for b in 0..p.nb() {
                let at = (g + q) * 50 + b * p.n;
                let rb = base + 2 * (b * p.n) as u64;
                for j in 0..p.n - 1 { for (l, x) in ls.iter().enumerate() {
                    e.go(&format!("s{j}.{l}"), &[x.at[x.sel[g + q] as usize] + 2 * x.idx[at + j] as u64, rb + l as u64 * ssz + 2 * j as u64]);
                } }
                for l in 0..p.l {
                    let x = &mut ls[l];
                    let t = x.sel[g + q] as usize;
                    let k = at + p.n - 1;
                    for j in at..k { carry[l].0 |= x.cls[j] == 2; carry[l].1 += x.bits[j] as u32; }
                    let bad = carry[l].0 || carry[l].1 > 53;
                    e.go(&format!("r.{l}"), &[x.at[t] + 2 * x.idx[k] as u64]);
                    let is = STK + 8 * l as u64;
                    let sb = rb + l as u64 * ssz;
                    let win = x.inp + (x.pos[k] as u64 / 8) % 0x1_0000;
                    if !bad {
                        e.go(&format!("r2.{l}"), &[is, is, win, sb + lg, sb + 2 * (p.n as u64 - 1)]);
                    } else {
                        if counted { s.events += 1; if !carry[l].0 { x.over += 1; } }
                        let ent = |j: usize| x.at[t] + 2 * x.idx[j] as u64;
                        let from = if at % 50 == 0 { at } else { at - 1 };
                        let u = (from..k).find(|&j| x.cls[j] == 2).unwrap_or(from);
                        let mut ad = vec![STK + 104, STK + 112, sb - 2, STK + 0x500, sb + lg - 2 * p.n as u64, ent(u), STK + 0x588, x.long + 0x800 + 2 * (x.sub[u] as u64), STK + 120];
                        for j in 0..=p.n { let i = (from + j).min(k); ad.extend([ent(i), sb - 2 + 2 * j as u64]); }
                        e.go(&format!("w.{l}"), &ad);
                        e.go(&format!("w3.{l}"), &[STK + 104, STK + 112, is, is, win, sb + lg]);
                    }
                    carry[l] = (x.cls[k] == 2, (x.pos[k] & 7) as u32 + x.bits[k] as u32);
                }
                e.go("batch", &[STK + 64]);
            }
            let mut ad: Vec<u64> = (0..p.l as u64).map(|l| STK + SCH + 100 * (q as u64 + 1) + 8 * l).collect();
            ad.extend([STK + 64, STK + 72]);
            e.go("group", &ad);
            if counted { s.syms += 50 * p.l; }
        }
        if p.bare { g += p.g; continue; }
        let mut ad: Vec<u64> = (0..p.l as u64).map(|k| STK + 128 + 8 * k).collect();
        ad.extend([STK + 256, STK + 0x1f8]);
        e.go("strip", &ad);
        let mut list = vec![];
        let nl = STK + 0x300;
        for l in 0..p.l {
            let o = ls[l].out + 50 * g as u64; let y = STAGE + ssz * l as u64;
            e.go("lane", &[STK + 0x440 + 8 * l as u64]);
            for w in 0..words {
                let f: Vec<usize> = (64 * w..(64 * w + 64).min(50 * p.g)).filter(|j| ls[l].cls[g * 50 + j] != 0).collect();
                let z = nl + 4 * list.len() as u64; let yy = y + 128 * w as u64; let oo = o + 64 * w as u64;
                e.go(&format!("pack{w}"), &[yy, yy + 32, oo, yy + 64, yy + 96, oo + 32, z, z + 4, z + 8, z + 12]);
                if f.len() > 4 { e.go(&format!("many{w}"), &[]); for k in 4..f.len() { e.go(&format!("manyb{w}"), &[z + 4 * k as u64]); } e.go(&format!("manyc{w}"), &[]); }
                e.go(&format!("on{w}"), &[]);
                for j in f { list.push((l, j)); }
            }
            e.go("lane2", &[STK + 0x1f0]);
        }
        e.go("fixpre", &[]);
        if !list.is_empty() { for (k, &(l, j)) in list.iter().enumerate() {
            let x = &ls[l]; let i = g * 50 + j; let t = x.sel[g + j / 50] as u64;
            let y = STAGE + ssz * l as u64; let f = (j - j % p.n) as u64; let gl = (l * p.g + j / 50) as u64;
            let q2 = 0x3700_0000 + 4 * (l as u64 * ssz / 2 + j as u64);
            e.go("fix", &[nl + 4 * k as u64, q2, q2 + 2, y + 2 * f, y + lg + 2 * f, STK + 0x280 + 8 * gl, STK + 0x200 + 8 * gl, y + 2 * j as u64]); e.go("fix2", &[x.long + 256 * t + x.sub[i] as u64, x.out + i as u64]);
            if counted { s.flagged += 1; }
        } }
        let mut ad = vec![];
        for l in 0..p.l as u64 {
            let sl = 0x3000_0000 + l * 0x10_0000 + 8 * g as u64;
            ad.push(STK + 0x380 + 8 * l);
            for q in 0..p.g as u64 { ad.extend([sl + 8 * q, STK + SCH + 100 * q + 8 * l]); }
            ad.extend([STK + 0x380 + 8 * l, STK + 0x3c0 + 8 * l, STK + 8 * l, STK + 0x400 + 8 * l, STK + 0x440 + 8 * l]);
        }
        for k in 0..p.l as u64 { ad.push(STK + 128 + 8 * k); }
        for _ in 0..p.l { ad.push(STK + 160); }
        ad.push(STK + 64); ad.push(STK + 168);
        e.go("next", &ad);
        g += p.g;
    }
    e.mark(0);
    (e.t, s)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let bs = blocks(&d);
    let set: Vec<usize> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
    let groups: usize = a[3].parse().unwrap();
    // LANES,STEPS,ROOTS,GROUPS and letters: n no strip end, o oracle, f flat, d no port binding
    for spec in &a[4..] {
        let v: Vec<usize> = spec.trim_end_matches(|c: char| c.is_alphabetic()).split(',').map(|x| x.parse().unwrap()).collect();
        let p = P { l: v[0], n: v[1], g: v[3], bare: spec.contains('n') };
        let mut ls: Vec<Lane> = (0..p.l).map(|k| lane(&d, &bs[set[k]], v[2] as u32, k as u64)).collect();
        let c = code(p);
        let (t, s) = run(&c, p, &mut ls, groups, 160);
        let mut cf = Config { l3: 55, ..Config::default() };
        if spec.contains('o') { cf.oracle = true; } if spec.contains('f') { cf.flat = true; } if spec.contains('d') { cf.bind = false; } if spec.contains('p') { cf.restart = 25; } if spec.contains('s') { cf.l2 = 18; cf.l3 = 75; } if spec.contains('j') { cf.jcc = true; } if spec.contains('v') { cf.rs = 64; }
        let o = price(&format!("lanes {} steps {} roots {} strip {} {}", p.l, p.n, v[2], p.g, &spec[spec.trim_end_matches(|c: char| c.is_alphabetic()).len()..]), &t, &cf);
        let y = s.syms as f64;
        println!("      {:.3} cycles, {:.2} slots a symbol; events {:.3}% (over {:?}), flagged {:.2}%; misp {:.4} l1 {:.3} a symbol; widths {:?}", o.cycles as f64 / y, o.slots as f64 / y, 100. * s.events as f64 / y, ls.iter().map(|x| x.over).collect::<Vec<_>>(), 100. * s.flagged as f64 / y, o.misp as f64 / y, o.m1 as f64 / y, ls.iter().map(|x| x.r.map(|q| char::from_digit(q, 16).unwrap()).iter().collect::<String>()).collect::<Vec<_>>());
    }
}

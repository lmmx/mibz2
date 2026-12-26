//! Prices group-synchronous lanes: L blocks, one symbol a lookup, n lookups between refills.
#[path = "../emu.rs"] mod emu;
use emu::*;
use cfe::bz::{blocks, Block, Canon};
use cfe_sim::model::Config;
use iced_x86::code_asm::*;
const STK: u64 = 0x7f00_0000_0000;
const STAGE: u64 = STK + 0x1000;
#[derive(Clone, Copy)]
struct P { l: usize, n: usize, r: u32, g: usize, lsb: bool, bare: bool }
impl P {
    fn nb(&self) -> usize { 50 / self.n }
    fn extra(&self) -> usize { 50 % self.n }
    fn span(&self) -> usize { 128 * self.g }      // a lane's stage
    fn log(&self) -> usize { self.span() * self.l } // the logs lie behind the stages
}
struct Lane { idx: Vec<u16>, bits: Vec<u8>, cls: Vec<u8>, sel: Vec<u8>, pos: Vec<usize>, tab: u64, inp: u64, out: u64, over: usize }
fn lane(d: &[u8], b: &Block, r: u32, id: u64) -> Lane {
    let peek = |at: usize, n: u32| -> u32 { let mut v = 0u64; for k in 0..8 { v = v << 8 | *d.get((at >> 3) + k).unwrap_or(&0) as u64; } ((v << (at & 7)) >> (64 - n)) as u32 };
    let mut cll = vec![];
    for l in &b.lens {
        let cd = Canon::new(l).codes(b.alpha());
        let mut lens = vec![0u32; 1 << r];
        for &(c, l) in &cd { if l as u32 > r { lens[(c >> (l as u32 - r)) as usize] |= 1 << l; } }
        cll.push(cd.iter().enumerate().map(|(s, &(c, l))| if s == b.alpha() - 1 { 2u8 } else if l as u32 <= r { (s == 255 || s == 256) as u8 } else if lens[(c >> (l as u32 - r)) as usize].count_ones() == 1 { 1 } else { 2 }).collect::<Vec<_>>());
    }
    let (mut idx, mut cls, mut pos) = (vec![], vec![], vec![]);
    let mut at = b.data_bit;
    for (i, &n) in b.bits.iter().enumerate() {
        let t = b.sel[i / 50] as usize;
        let s = b.syms.get(i).copied().unwrap_or(b.alpha() as u16 - 1);
        idx.push(peek(at, r) as u16); cls.push(cll[t][s as usize]); pos.push(at); at += n as usize;
    }
    Lane { idx, bits: b.bits.clone(), cls, sel: b.sel.clone(), pos, tab: 0x1000_0000 + id * 0x10_0000, inp: 0x4000_0000, out: 0x2000_0000 + id * 0x100_0000, over: 0 }
}
fn regs(l: usize) -> (Vec<AsmRegister64>, Vec<AsmRegister64>) {
    let b = [r8, r9, r10, r11, rsi, rbx]; let t = [r12, r13, r14, r15, rdi, rdx];
    (b[..l].to_vec(), t[..l].to_vec())
}
// rax the entry, rcx the bit count, rbp the stage pointer, rdx an address (when free)
fn code(p: P) -> Code {
    let (bf, tb) = regs(p.l);
    let mut b = B::new();
    let mut later = vec![];
    let (ssz, lg) = (p.span() as i32, p.log() as i32);
    let look = |a: &mut CodeAssembler, l: usize| {
        if p.lsb { a.bzhi(rax, bf[l], tb[l]).unwrap(); } else { a.shrx(rax, bf[l], tb[l]).unwrap(); }
        a.movzx(eax, word_ptr(tb[l] + rax * 2 - 54)).unwrap();
    };
    let take = |a: &mut CodeAssembler, l: usize| { if p.lsb { a.shrx(bf[l], bf[l], rax).unwrap(); } else { a.shlx(bf[l], bf[l], rax).unwrap(); } };
    let mut top = b.a.create_label();
    b.name("pre"); b.a.nop().unwrap();
    b.a.set_label(&mut top).unwrap();
    for j in 0..p.n - 1 { for l in 0..p.l {
        b.name(&format!("s{j}.{l}"));
        look(&mut b.a, l); take(&mut b.a, l);
        b.a.mov(word_ptr(rbp + l as i32 * ssz + 2 * j as i32), ax).unwrap();
    } }
    for l in 0..p.l {
        b.name(&format!("r.{l}"));
        look(&mut b.a, l);
        let slow = b.a.create_label();
        let a = &mut b.a;
        if p.lsb { a.lzcnt(rcx, bf[l]).unwrap(); } else { a.tzcnt(rcx, bf[l]).unwrap(); }
        a.cmp(ecx, 63 - p.r as i32).unwrap();
        a.ja(slow).unwrap();
        b.name(&format!("r2.{l}"));
        let a = &mut b.a;
        a.mov(bf[l], rcx).unwrap(); a.shr(bf[l], 3).unwrap();
        a.add(bf[l], qword_ptr(rsp + 8 * l as i32)).unwrap();
        a.mov(qword_ptr(rsp + 8 * l as i32), bf[l]).unwrap();
        a.mov(bf[l], qword_ptr(bf[l])).unwrap();
        if !p.lsb { a.bswap(bf[l]).unwrap(); a.or(bf[l], 1).unwrap(); } else { a.bts(bf[l], 63).unwrap(); }
        a.and(ecx, 7).unwrap();
        if p.lsb { a.shrx(bf[l], bf[l], rcx).unwrap(); } else { a.shlx(bf[l], bf[l], rcx).unwrap(); }
        a.mov(qword_ptr(rbp + lg + l as i32 * ssz), bf[l]).unwrap();
        take(a, l);
        a.mov(word_ptr(rbp + l as i32 * ssz + 2 * (p.n as i32 - 1)), ax).unwrap();
        let mut ret = b.a.create_label();
        b.a.set_label(&mut ret).unwrap();
        later.push((l, slow, ret));
    }
    b.name("batch");
    b.a.add(rbp, 2 * p.n as i32).unwrap();
    b.a.cmp(rbp, qword_ptr(rsp + 64)).unwrap();
    b.a.jne(top).unwrap();
    for j in 0..p.extra() { for l in 0..p.l {
        b.name(&format!("x{j}.{l}"));
        look(&mut b.a, l); take(&mut b.a, l);
        b.a.mov(word_ptr(rbp + l as i32 * ssz + 2 * j as i32), ax).unwrap();
    } }
    b.name("group");
    for l in 0..p.l { b.a.mov(tb[l], qword_ptr(rbp + l as i32 * ssz + 4 + 2 * p.extra() as i32)).unwrap(); }
    b.a.add(rbp, 28 + 2 * p.extra() as i32).unwrap();
    b.a.sub(qword_ptr(rsp + 64), -128).unwrap();
    b.a.cmp(rbp, qword_ptr(rsp + 72)).unwrap();
    b.a.jne(top).unwrap();
    // the strip's end: bytes out, masks to a list, the flagged symbols
    b.name("strip");
    for (k, r) in bf.iter().enumerate() { b.a.mov(qword_ptr(rsp + 128 + 8 * k as i32), *r).unwrap(); }
    b.a.vmovdqu(ymm5, ymmword_ptr(rsp + 256)).unwrap();
    b.a.vpcmpeqd(ymm4, ymm4, ymm4).unwrap();
    b.a.mov(r8d, dword_ptr(rsp + 80)).unwrap();
    b.a.lea(rsi, qword_ptr(rsp + 0x1000)).unwrap();
    b.a.lea(rdi, qword_ptr(rsp + 0x300)).unwrap();
    b.a.xor(r9d, r9d).unwrap();
    let mut pk = b.a.create_label();
    b.a.set_label(&mut pk).unwrap();
    b.name("pack");
    {
        let a = &mut b.a;
        a.mov(r10, qword_ptr(rsp + r9 * 8 + 0x200)).unwrap(); // where this group goes
        a.vpand(ymm0, ymm5, ymmword_ptr(rsi + 1)).unwrap();
        a.vpand(ymm1, ymm5, ymmword_ptr(rsi + 33)).unwrap();
        a.vpackuswb(ymm0, ymm0, ymm1).unwrap();
        a.vpermq(ymm0, ymm0, 0xd8).unwrap();
        a.vmovdqu(ymmword_ptr(r10), ymm0).unwrap();
        a.vpcmpeqb(ymm1, ymm0, ymm4).unwrap();
        a.vpmovmskb(eax, ymm1).unwrap();
        a.vpand(ymm0, ymm5, ymmword_ptr(rsi + 65)).unwrap();
        a.vpand(ymm1, ymm5, ymmword_ptr(rsi + 97)).unwrap();
        a.vpackuswb(ymm0, ymm0, ymm1).unwrap();
        a.vpermq(ymm0, ymm0, 0xd8).unwrap();
        a.vmovdqu(ymmword_ptr(r10 + 32), ymm0).unwrap();
        a.vpcmpeqb(ymm1, ymm0, ymm4).unwrap();
        a.vpmovmskb(ecx, ymm1).unwrap();
        a.and(ecx, 0x3ffff).unwrap();
        a.shl(rcx, 32).unwrap();
        a.or(rax, rcx).unwrap();
        a.popcnt(rdx, rax).unwrap();
        a.mov(r11d, r9d).unwrap(); a.shl(r11d, 6).unwrap();
        for k in 0..4 {
            a.tzcnt(rcx, rax).unwrap();
            a.add(ecx, r11d).unwrap();
            a.mov(dword_ptr(rdi + 4 * k), ecx).unwrap();
            if k < 3 { a.blsr(rax, rax).unwrap(); }
        }
        a.lea(rdi, qword_ptr(rdi + rdx * 4)).unwrap();
        a.cmp(edx, 4).unwrap();
        let mut many = a.create_label();
        a.ja(many).unwrap();
        b.name("pack2");
        let a = &mut b.a;
        let mut back = a.create_label();
        a.set_label(&mut back).unwrap();
        a.sub(rsi, -128).unwrap();
        a.add(r9d, 1).unwrap();
        a.cmp(r9d, r8d).unwrap();
        a.jne(pk).unwrap();
        b.name("fixpre");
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
        a.movzx(r10d, word_ptr(rsp + rax * 2 + 0x1000)).unwrap(); // its entry
        a.mov(ecx, eax).unwrap(); a.and(ecx, 63).unwrap();
        a.mov(edx, eax).unwrap(); a.shr(edx, 6).unwrap();
        a.mov(r11, qword_ptr(rsp + rdx * 8 + 0x200)).unwrap();
        a.add(r11, rcx).unwrap();                                  // its place
        a.mov(rdx, qword_ptr(rsp + rdx * 8 + 0x280)).unwrap();    // its table's lists
        a.movzx(ecx, byte_ptr(rsp + rcx + 0x140)).unwrap();       // its place in the batch
        a.sub(eax, ecx).unwrap();
        a.shl(ecx, 4).unwrap();
        a.bzhi(rcx, qword_ptr(rsp + rax * 2 + 0x1000), rcx).unwrap();
        a.and(rcx, r12).unwrap();
        a.imul_2(rcx, r13).unwrap();
        a.shr(rcx, 48).unwrap();
        a.shlx(rax, qword_ptr(rsp + rax * 2 + 0x1000 + lg), rcx).unwrap();
        a.and(r10d, 63).unwrap();
        a.mov(ecx, r10d).unwrap(); a.neg(ecx).unwrap();
        a.shrx(rax, rax, rcx).unwrap();
        a.add(eax, dword_ptr(rdx + r10 * 4)).unwrap();
        a.movzx(eax, word_ptr(rdx + rax * 2 + 128)).unwrap();
        a.mov(byte_ptr(r11), al).unwrap();
        a.mov(dword_ptr(r14), r11d).unwrap();                     // a 256: its place
        a.shr(eax, 8).unwrap();
        a.lea(r14, qword_ptr(r14 + rax * 4)).unwrap();
        a.add(rsi, 4).unwrap();
        a.cmp(rsi, rdi).unwrap();
        a.jne(fx).unwrap();
        b.name("next");
        b.a.set_label(&mut none).unwrap();
        // guards and the next strip's tables: a lane's list of table addresses, its input's end, its place
        for l in 0..p.l {
            let a = &mut b.a; let m = 8 * l as i32;
            a.mov(rax, qword_ptr(rsp + 0x380 + m)).unwrap();
            for g in 0..p.g as i32 {
                a.mov(rcx, qword_ptr(rax + 8 * g)).unwrap();
                a.mov(qword_ptr(rsp + 0x1000 + 128 * g + 104 + l as i32 * ssz), rcx).unwrap();
                a.mov(qword_ptr(rsp + 0x280 + 8 * g + 64 * l as i32), rcx).unwrap();
            }
            a.add(rax, 8 * p.g as i32).unwrap();
            a.mov(qword_ptr(rsp + 0x380 + m), rax).unwrap();
            a.cmp(rax, qword_ptr(rsp + 0x3c0 + m)).unwrap();
            let no = a.create_label(); a.jae(none).unwrap(); let _ = no;
            a.mov(rcx, qword_ptr(rsp + m)).unwrap();
            a.cmp(rcx, qword_ptr(rsp + 0x400 + m)).unwrap();
            a.ja(none).unwrap();
            a.mov(rcx, qword_ptr(rsp + 0x440 + m)).unwrap();
            for g in 0..p.g as i32 { a.mov(qword_ptr(rsp + 0x200 + 8 * g + 32 * l as i32), rcx).unwrap(); a.add(rcx, 50).unwrap(); }
            a.mov(qword_ptr(rsp + 0x440 + m), rcx).unwrap();
        }
        for (k, r) in bf.iter().enumerate() { b.a.mov(*r, qword_ptr(rsp + 128 + 8 * k as i32)).unwrap(); }
        for r in &tb { b.a.mov(*r, qword_ptr(rsp + 160)).unwrap(); }
        b.a.lea(rbp, qword_ptr(rsp + 0x1000)).unwrap();
        b.a.lea(rax, qword_ptr(rbp + 100)).unwrap();
        b.a.mov(qword_ptr(rsp + 64), rax).unwrap();
        b.a.jmp(top).unwrap();
        b.name("many");
        let a = &mut b.a;
        a.set_label(&mut many).unwrap();
        a.blsr(rax, rax).unwrap();
        let mut m2 = a.create_label();
        b.name("many2");
        let a = &mut b.a;
        a.set_label(&mut m2).unwrap();
        a.tzcnt(rcx, rax).unwrap(); a.add(ecx, r11d).unwrap(); a.mov(dword_ptr(rdi), ecx).unwrap(); a.add(rdi, 4).unwrap();
        a.blsr(rax, rax).unwrap();
        a.jne(m2).unwrap();
        b.name("many3");
        b.a.jmp(back).unwrap();
    }
    // a batch by hand
    for (l, mut slow, ret) in later {
        b.a.set_label(&mut slow).unwrap();
        b.name(&format!("w.{l}"));
        let a = &mut b.a;
        // the bits skipped at the last refill: the stage's lengths of this group, mod 8, from the group's start
        for (k, y) in [ymm0, ymm1, ymm2].into_iter().enumerate() { a.vmovdqu(y, ymmword_ptr(rbp + l as i32 * ssz - 96 + 32 * k as i32)).unwrap(); a.vpand(y, y, ymm5).unwrap(); }
        a.vpaddw(ymm0, ymm0, ymm1).unwrap(); a.vpaddw(ymm0, ymm0, ymm2).unwrap();
        a.vpsadbw(ymm0, ymm0, ymm6).unwrap();
        a.vextracti128(xmm1, ymm0, 1).unwrap(); a.vpaddd(xmm0, xmm0, xmm1).unwrap();
        a.vpshufd(xmm1, xmm0, 0x4e).unwrap(); a.vpaddd(xmm0, xmm0, xmm1).unwrap();
        a.vmovd(ecx, xmm0).unwrap();
        a.and(ecx, 7).unwrap();
        a.mov(rax, qword_ptr(rsp + 8 * l as i32)).unwrap();
        a.lea(rax, qword_ptr(rcx + rax * 8)).unwrap();              // the bit
        a.mov(qword_ptr(rsp + 104), rdx).unwrap(); a.mov(qword_ptr(rsp + 112), rbx).unwrap();
        a.lea(rbx, qword_ptr(rbp + l as i32 * ssz - 2)).unwrap();
        a.mov(qword_ptr(rsp + 120), rbx).unwrap();
        let mut lp = a.create_label();
        b.name(&format!("w1.{l}"));
        let a = &mut b.a;
        a.set_label(&mut lp).unwrap();
        a.mov(rcx, rax).unwrap(); a.shr(rcx, 3).unwrap();
        a.mov(rcx, qword_ptr(rcx)).unwrap(); a.bswap(rcx).unwrap();
        a.shlx(rcx, rcx, rax).unwrap();
        a.shrx(rdx, rcx, tb[l]).unwrap();
        a.movzx(edx, word_ptr(tb[l] + rdx * 2 - 54)).unwrap();
        a.cmp(dl, 63).unwrap();
        let far = a.create_label();
        a.je(far).unwrap();
        b.name(&format!("w2.{l}"));
        let a = &mut b.a;
        let mut on = a.create_label();
        a.set_label(&mut on).unwrap();
        a.mov(word_ptr(rbx), dx).unwrap();
        a.movzx(edx, dl).unwrap();
        a.add(rax, rdx).unwrap();
        a.add(rbx, 2).unwrap();
        a.cmp(rbx, qword_ptr(rsp + 120)).unwrap();
        a.jne(lp).unwrap();
        b.name(&format!("w3.{l}"));
        let a = &mut b.a;
        a.mov(rbx, qword_ptr(rsp + 112)).unwrap(); a.mov(rdx, qword_ptr(rsp + 104)).unwrap();
        a.mov(rcx, rax).unwrap(); a.shr(rcx, 3).unwrap(); a.mov(qword_ptr(rsp + 8 * l as i32), rcx).unwrap();
        a.mov(bf[l], qword_ptr(rcx)).unwrap(); a.bswap(bf[l]).unwrap(); a.or(bf[l], 1).unwrap(); a.and(eax, 7).unwrap(); a.shlx(bf[l], bf[l], rax).unwrap();
        a.mov(qword_ptr(rbp + lg + l as i32 * ssz), bf[l]).unwrap();
        a.jmp(ret).unwrap();
        b.name(&format!("f.{l}"));
        let a = &mut b.a;
        let mut far = far; a.set_label(&mut far).unwrap();
        a.shr(rcx, 44).unwrap();
        a.mov(edx, p.r as i32).unwrap();
        let mut f1 = a.create_label();
        b.name(&format!("f1.{l}"));
        let a = &mut b.a;
        a.set_label(&mut f1).unwrap();
        a.add(edx, 1).unwrap();
        a.cmp(ecx, dword_ptr(tb[l] + rdx * 4)).unwrap();
        a.jae(f1).unwrap();
        b.name(&format!("f2.{l}"));
        let a = &mut b.a;
        a.cmp(edx, 20).unwrap();
        a.ja(ret).unwrap();
        b.name(&format!("f3.{l}"));
        let a = &mut b.a;
        a.or(edx, 0xff00u32 as i32).unwrap();
        a.jmp(on).unwrap();
    }
    b.done(0x40_0000)
}
struct Sum { syms: usize, events: usize, flagged: usize }
fn run(c: &Code, p: P, ls: &mut [Lane], groups: usize, warm: usize) -> (cfe_sim::trace::Trace, Sum) {
    let mut e = Em::new(c);
    let ngr = ls.iter().map(|l| l.idx.len() / 50).min().unwrap().min(groups) / p.g * p.g;
    let mut s = Sum { syms: 0, events: 0, flagged: 0 };
    let tsz = (2u64 << p.r) + 0; // a root; the lists behind all roots
    let lists = 6 * tsz;
    let tabx = |l: &Lane, t: u8| l.tab + t as u64 * tsz;
    let lst = |l: &Lane, t: u8| l.tab + lists + t as u64 * 704;
    let (ssz, lg) = (p.span() as u64, p.log() as u64);
    // which refill first sees trouble: per lane, the batches needing a hand
    let mut carry = vec![(false, 0u32); p.l]; // unresolved since the last refill, bits since then (with the skip)
    e.go("pre", &[]);
    let mut g = 0;
    while g < ngr {
        if g == warm { e.mark(1); }
        let counted = g >= warm;
        for q in 0..p.g {
            let base = STAGE + 128 * q as u64;
            for b in 0..p.nb() {
                let at = (g + q) * 50 + b * p.n;
                let rb = base + 2 * (b * p.n) as u64;
                for j in 0..p.n - 1 { for (l, x) in ls.iter().enumerate() {
                    let t = x.sel[g + q];
                    e.go(&format!("s{j}.{l}"), &[tabx(x, t) + 2 * x.idx[at + j] as u64, rb + l as u64 * ssz + 2 * j as u64]);
                } }
                for l in 0..p.l {
                    let x = &mut ls[l];
                    let t = x.sel[g + q];
                    let k = at + p.n - 1;
                    for j in at..k { carry[l].0 |= x.cls[j] == 2; carry[l].1 += x.bits[j] as u32; }
                    let bad = carry[l].0 || carry[l].1 > 63 - p.r;
                    e.go(&format!("r.{l}"), &[tabx(x, t) + 2 * x.idx[k] as u64]);
                    let is = STK + 8 * l as u64;
                    if !bad {
                        e.go(&format!("r2.{l}"), &[is, is, x.inp + x.pos[k] as u64 / 8, rb + lg + l as u64 * ssz, rb + l as u64 * ssz + 2 * (p.n as u64 - 1)]);
                        carry[l] = (x.cls[k] == 2, (x.pos[k] & 7) as u32 + x.bits[k] as u32);
                    } else {
                        if counted { s.events += 1; if !carry[l].0 { x.over += 1; } }
                        let sb = rb + l as u64 * ssz;
                        e.go(&format!("w.{l}"), &[sb - 96, sb - 64, sb - 32, is, STK + 104, STK + 112, STK + 120]);
                        let from = if at % 50 == 0 { at } else { at - 1 };
                        for j in from..=k {
                            e.go(&format!("w1.{l}"), &[x.inp + x.pos[j] as u64 / 8, tabx(x, t) + 2 * x.idx[j] as u64]);
                            if x.cls[j] == 2 {
                                e.go(&format!("f.{l}"), &[]);
                                for n in p.r + 1..=(x.bits[j] as u32).max(p.r + 1) { e.go(&format!("f1.{l}"), &[lst(x, t) + 4 * n as u64]); }
                                e.go(&format!("f2.{l}"), &[]); e.go(&format!("f3.{l}"), &[]);
                            }
                            e.go(&format!("w2.{l}"), &[rb + l as u64 * ssz + 2 * (j - from) as u64, STK + 120]);
                        }
                        e.go(&format!("w3.{l}"), &[STK + 112, STK + 104, is, x.inp + x.pos[k] as u64 / 8, rb + lg + l as u64 * ssz]);
                        carry[l] = (false, ((x.pos[k] + x.bits[k] as usize) & 7) as u32);
                    }
                }
                e.go("batch", &[STK + 64]);
            }
            for j in 0..p.extra() { for l in 0..p.l {
                let x = &ls[l]; let k = (g + q) * 50 + p.nb() * p.n + j;
                e.go(&format!("x{j}.{l}"), &[tabx(x, x.sel[g + q]) + 2 * x.idx[k] as u64, base + 100 - 2 * p.extra() as u64 + l as u64 * ssz + 2 * j as u64]);
                carry[l].0 |= x.cls[k] == 2; carry[l].1 += x.bits[k] as u32;
            } }
            let mut ad: Vec<u64> = (0..p.l as u64).map(|l| base + 104 + l * ssz).collect();
            ad.extend([STK + 64, STK + 72]);
            e.go("group", &ad);
            if counted { s.syms += 50 * p.l; }
        }
        if p.bare { g += p.g; continue; }
        let mut ad: Vec<u64> = (0..p.l as u64).map(|k| STK + 128 + 8 * k).collect();
        ad.extend([STK + 256, STK + 80]);
        e.go("strip", &ad);
        let mut list = vec![];
        let nl = STK + 0x300;
        let mut slot = 0u64;
        for l in 0..p.l { for q in 0..p.g {
            let y = STAGE + 128 * slot; let o = ls[l].out + 50 * (g + q) as u64;
            let f: Vec<usize> = (0..50).filter(|j| ls[l].cls[(g + q) * 50 + j] != 0).collect();
            let w = nl + 4 * list.len() as u64;
            e.go("pack", &[STK + 0x200 + 8 * slot, y + 1, y + 33, o, y + 65, y + 97, o + 32, w, w + 4, w + 8, w + 12]);
            if f.len() > 4 { e.go("many", &[]); for k in 4..f.len() { e.go("many2", &[w + 4 * k as u64]); } e.go("many3", &[]); }
            e.go("pack2", &[]);
            for j in f { list.push((l, q, j, slot)); }
            slot += 1;
        } }
        e.go("fixpre", &[]);
        for (k, &(l, q, j, slot)) in list.iter().enumerate() {
            let x = &ls[l]; let i = (g + q) * 50 + j; let t = lst(x, x.sel[g + q]);
            let y = STAGE + 128 * slot; let r = (j % p.n) as u64;
            // (in the overlapped order a batch's log is taken before its last lookup: the same distance, one step on)
            e.go("fix", &[nl + 4 * k as u64, y + 2 * j as u64, STK + 0x200 + 8 * slot, STK + 0x280 + 8 * slot, STK + 0x140 + j as u64, y + 2 * (j as u64 - r), y + lg + 2 * (j as u64 - r), t + 4 * x.bits[i] as u64, t + 128 + 2 * (x.idx[i] as u64 & 255), x.out + i as u64, 0x3800_0000]);
            if counted { s.flagged += 1; }
        }
        let mut ad = vec![];
        for l in 0..p.l as u64 {
            let sl = 0x3000_0000 + l * 0x10_0000 + 8 * g as u64;
            ad.push(STK + 0x380 + 8 * l);
            for q in 0..p.g as u64 { ad.extend([sl + 8 * q, STAGE + 128 * q + 104 + l * ssz, STK + 0x280 + 8 * q + 64 * l]); }
            ad.extend([STK + 0x380 + 8 * l, STK + 0x3c0 + 8 * l, STK + 8 * l, STK + 0x400 + 8 * l, STK + 0x440 + 8 * l]);
            for q in 0..p.g as u64 { ad.push(STK + 0x200 + 8 * q + 32 * l); }
            ad.push(STK + 0x440 + 8 * l);
        }
        for k in 0..p.l as u64 { ad.push(STK + 128 + 8 * k); }
        for _ in 0..p.l { ad.push(STK + 160); }
        ad.push(STK + 64);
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
    let first: usize = a[2].parse().unwrap();
    let groups: usize = a[3].parse().unwrap();
    for spec in &a[4..] {
        let v: Vec<usize> = spec.trim_end_matches(|c: char| c.is_alphabetic()).split(',').map(|x| x.parse().unwrap()).collect();
        let lsb = spec.contains('b');
        let p = P { l: v[0], n: v[1], r: v[2] as u32, g: v[3], lsb, bare: spec.contains('n') };
        let mut ls: Vec<Lane> = (0..p.l).map(|k| lane(&d, &bs[first + k], p.r, k as u64)).collect();
        let c = code(p);
        let (t, s) = run(&c, p, &mut ls, groups, 160);
        let mut cf = Config { l3: 55, ..Config::default() };
        if spec.contains('o') { cf.oracle = true; } if spec.contains('f') { cf.flat = true; } if spec.contains('r') { cf.rs = 400; } if spec.contains('w') { cf.way = false; } if spec.contains('d') { cf.bind = false; }
        let o = price(&format!("lanes {} steps {} root {} strip {} {}", p.l, p.n, p.r, p.g, &spec[spec.trim_end_matches(|c: char| c.is_alphabetic()).len()..]), &t, &cf);
        let y = s.syms as f64;
        println!("      [over {:?}] {:.3} cycles, {:.2} slots a symbol; events {:.4}%, flagged {:.2}%, {:.2} misp an event; l1 misses {:.3} a symbol", ls.iter().map(|x| x.over).collect::<Vec<_>>(), o.cycles as f64 / y, o.slots as f64 / y, 100. * s.events as f64 / y, 100. * s.flagged as f64 / y, o.misp as f64 / (s.events as f64), o.m1 as f64 / y);
    }
}

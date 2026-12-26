//! Prices instruction lists in the repository's core model. The lists are never executed.
use cfe::bz::{blocks, Block, Canon};
use cfe_sim::{model, trace::{mem_ops, MemOp, Trace, MARK}};
use iced_x86::{Decoder, DecoderOptions, InstructionInfoFactory, Register};
use std::collections::HashMap;
const D: &str = env!("CARGO_MANIFEST_DIR");
const SP: u64 = 0x7ffe_0001_0000;
const STAGE: u64 = 0x7f10_0000_0000;
const LIST: u64 = 0x7f10_0001_0000;
const PERM: u64 = 0x7f10_0002_0000;
const TAB: u64 = 0x7f20_0000_0000;
const TAB2: u64 = 0x7f28_0000_0000;
const DIR: u64 = 0x7f30_0000_0000;
const TILE: u64 = 0x7f40_0000_0000;
struct Asm { t: Trace, at: HashMap<String, (u32, u32)>, ops: Vec<Vec<MemOp>>, tag: String, w: Option<Walk>, hops: u64, part: u8, nxt: u32, max: u64 }
impl Asm {
    fn load() -> Asm {
        let b = std::fs::read(format!("{D}/k.bin")).unwrap();
        let s = std::fs::read_to_string(format!("{D}/k.sym")).unwrap();
        let base = 0x4000_0000u64;
        let mut syms: Vec<(u64, String)> = s.lines().map(|l| { let c: Vec<&str> = l.split_whitespace().collect(); (u64::from_str_radix(c[0], 16).unwrap(), c[2][2..].to_string()) }).collect();
        syms.sort();
        let mut t = Trace::default(); let mut at = HashMap::new();
        let mut d = Decoder::with_ip(64, &b, base, DecoderOptions::NONE);
        while d.can_decode() { let i = d.decode(); assert!(!i.is_invalid()); at.insert(i.ip() - base, t.insts.len() as u32); t.insts.push(i); }
        let mut f = InstructionInfoFactory::new();
        let ops = t.insts.iter().map(|i| mem_ops(&mut f, i)).collect();
        let mut m = HashMap::new();
        for k in 0..syms.len() {
            let a = at[&syms[k].0];
            let mut j = k + 1; while j < syms.len() && syms[j].0 == syms[k].0 { j += 1; }
            let mut e = if j < syms.len() { at[&syms[j].0] } else { t.insts.len() as u32 };
            while e > a + 1 && format!("{:?}", t.insts[e as usize - 1].mnemonic()) == "Nop" { e -= 1; }
            m.insert(syms[k].1.clone(), (a, e));
        }
        Asm { t, at: m, ops, tag: String::new(), w: None, hops: 0, part: 0, nxt: 0, max: u64::MAX }
    }
    fn run(&mut self, name: &str, a: &[u64]) {
        let woven = format!("{}{name}", self.tag);
        let on = !self.tag.is_empty() && self.hops < self.max && self.at.contains_key(&woven);
        let (x, y) = *self.at.get(if on { woven.as_str() } else { name }).unwrap_or_else(|| panic!("no list {name}"));
        let mut k = 0;
        for i in x..y {
            self.t.ids.push(i);
            for m in &self.ops[i as usize] {
                let v = if on && (m.index == Register::RBP || m.base == Register::R13 || m.index == Register::R12) {
                    let w = self.w.as_mut().unwrap(); let l = (self.hops % 32) as usize; let r = w.rows[l] as u64; let h = self.hops % 1024;
                    let p = self.part; self.part = (p + 1) % 6;
                    match p {
                        0 => SP + 0x10000 + 4 * ((h + 1024 - 32) % 1024),
                        1 => { self.nxt = w.lf[r as usize]; TAB2 + 4 * r }
                        2 => SP + 0x12000 + h,
                        3 => SP + 0x13000 + 4 * w.col[r as usize] as u64,
                        4 => { w.rows[l] = self.nxt; SP + 0x10000 + 4 * h }
                        _ => { self.hops += 1; TAB2 + 4 * self.nxt as u64 }
                    }
                } else if m.base == Register::RSP && m.index == Register::None { SP + (m.disp & 0xffff_ffff) }
                    else { let v = *a.get(k).unwrap_or_else(|| panic!("{name}: address {k} missing")); k += 1; v };
                self.t.addrs.push(v);
            }
        }
        assert_eq!(k, a.len(), "{name}: {} given, {k} used", a.len());
    }
    fn mark(&mut self, id: u32) { self.t.ids.push(MARK | id); }
    fn price(&self, what: &str, l3: u64, per: f64) -> f64 {
        let r = model::run(&self.t, &model::Config { l3, oracle: std::env::var("ORACLE").is_ok(), ..Default::default() });
        if !r.unknown.is_empty() { println!("unknown {:?}", r.unknown); }
        let mut c = 0;
        for (k, x) in &r.regions { c += x.cycles; println!("{what} l3={l3} part {k}: {:8} cycles ({:.2} each) {:8} slots ({:.2}) misp {:6} l1miss {:7} l2miss {:7} stalls {:?}", x.cycles, x.cycles as f64 / per, x.slots, x.slots as f64 / per, x.missed, x.miss1, x.miss2, x.stall); }
        if r.regions.len() > 1 { println!("{what} l3={l3} sum {c} cycles, {:.2} each", c as f64 / per); }
        c as f64
    }
}
/// ranks, widths, the leading run
fn lits(b: &Block) -> (Vec<u16>, Vec<u32>, u32) {
    let (mut r, mut w) = (Vec::new(), Vec::new());
    let (mut place, mut acc, mut lead) = (1u32, 0u32, 0u32);
    for &s in &b.syms {
        if s < 2 { acc += place << s; place <<= 1; } else {
            if let Some(x) = w.last_mut() { *x += acc } else { lead = acc }
            (place, acc) = (1, 0);
            r.push(s - 1); w.push(1);
        }
    }
    if let Some(x) = w.last_mut() { *x += acc } else { lead = acc }
    (r, w, lead)
}
const N: usize = 64;
fn structure(a: &mut Asm, b: &Block) {
    let n = b.syms.len();
    let (sy, v, u, lit, one, cnt, sl, spill) = (0x7f50_0000_0000u64, STAGE + 0x7000, STAGE + 0x7a00, STAGE + 0x8400, STAGE + 0x8600, STAGE + 0x8800, STAGE + 0x8c00, STAGE + 0x6000);
    let comp = PERM + 0x1000;
    let (rk, w8) = (STAGE, STAGE + 0x5000);
    let bat = 2048;
    for lo in (0..n - n % bat).step_by(bat) {
        a.mark(1);
        for t in 0..(bat / 64) as u64 { let mut v_ = vec![]; for k in 0..2 { v_.extend([sy + lo as u64 + 64 * t + 32 * k, v + 64 * t + 32 * k, lit + 8 * t + 4 * k, one + 8 * t + 4 * k]); } a.run("S1", &v_); }
        for t in 0..(bat / 64) as u64 { let mut v_ = vec![]; for k in 0..2 { v_.extend([v + 64 * t + 32 * k, v + 64 * t + 32 * k + 1, u + 64 * t + 32 * k]); } a.run("S2", &v_); }
        let (mut c, mut ns) = (0u64, 0u64);
        let mut strips = vec![];
        for t in 0..(bat / 32) as u64 {
            let at = lo + 32 * t as usize;
            let mut v_ = vec![u + 32 * t + 1, u + 32 * t + 3, v + 32 * t + 5, lit + 4 * t, cnt + 8 * t];
            for k in 0..4u64 {
                let m = (0..8).filter(|&i| b.syms[at + 8 * k as usize + i] > 1).fold(0u64, |m, i| m | 1 << i);
                v_.extend([lit + 4 * t + k, sy + at as u64 + 8 * k, comp + 16 * m, rk + c, w8 + c]);
                c = (c + m.count_ones() as u64) % 2048;
            }
            let here: Vec<usize> = (0..32).filter(|&i| b.syms[at + i] > 1 && at + i + 6 < n && b.syms[at + i + 1..at + i + 5].iter().all(|&s| s < 2) && { let mut w = 1u32; let mut j = 0; while at + i + 1 + j < n && b.syms[at + i + 1 + j] < 2 { w += (1 + b.syms[at + i + 1 + j] as u32) << j; j += 1; } w > 16 }).map(|i| at - lo + i).collect();
            v_.extend([sl + 4 * ns, sl + 4 * ns + 4]);
            ns += here.len() as u64; strips.extend(here);
            a.run("S3", &v_);
        }
        a.mark(6);
        for (k, &q) in strips.iter().enumerate() { let q = q as u64; a.run("S4", &[sl + 4 * k as u64, lit + q / 8, one + q / 8, lit + q / 32 * 4, cnt + q / 32 * 8, spill + 8 * k as u64, spill + 8 * k as u64 + 4]); }
    }
    a.mark(0);
}
fn log_front(a: &mut Asm, b: &Block, whole: bool) -> usize {
    let list_long = std::env::var("LISTED").is_ok();
    let mut batch_long: Vec<(u64, u64, u64)> = vec![];
    let (r, w, lead) = lits(b);
    let wide = b.seq.len() > 192;
    let asz = b.seq.len();
    let groups = (asz + N).div_ceil(32); // quads of 8 entries
    let mut dead = vec![false; 512];
    let mut out = TAB + 4 * lead as u64;
    let (rk, tr, hl, hh, gl, back, idx, w8) = (STAGE, STAGE + 0x800, STAGE + 0x1000, STAGE + 0x1800, STAGE + 0x2000, STAGE + 0x3000, STAGE + 0x4000, STAGE + 0x5000);
    let mut done = 0;
    let _ = whole;
    let mut spill = STAGE + 0x6000;
    for (bi, (rb, wb)) in r.chunks(2048).zip(w.chunks(2048)).enumerate() {
        if bi == 1 { done = 0; }
        a.mark(1);
        let tr_ = |a: &mut Asm, from: u64, to: u64| for t in 0..2u64 {
            let (f, o) = (from + 1024 * t, to + 1024 * t);
            let mut v: Vec<u64> = (0..16).map(|k| f + 32 * k).collect();
            v.extend((0..16).map(|k| f + 32 * (16 + k)));
            v.extend((0..32).map(|k| o + 32 * k));
            a.run("TR", &v); a.run("TRE", &[]);
        };
        tr_(a, rk, tr);
        let hl_ = |a: &mut Asm, to: u64| for t in 0..16u64 { let mut v = vec![]; for k in 0..4 { v.push(tr + 128 * t + 32 * k); v.push(to + 128 * t + 32 * k); } a.run("HL", &v); };
        let trace = |a: &mut Asm, p: &str, h: u64, high: bool| for t in 0..8u64 {
            let mut v: Vec<u64> = (0..8).map(|k| h + 256 * t + 32 * k).collect();
            for i in (0..7u64).rev() { for _ in i + 1..8 { v.push(h + 256 * t + 32 * i); } }
            a.run(&format!("{p}0"), &v);
            for q in (0..2 * t).rev() { let mut v = vec![]; for i in (0..4u64).rev() { for _ in 0..8 { v.push(h + 128 * q + 32 * i); } } a.run(&format!("{p}1"), &v); }
            let mut v = vec![];
            for k in 0..8 { if high { v.push(tr + 256 * t + 32 * k); v.push(gl + 256 * t + 32 * k); } v.push(gl + 256 * t + 32 * k); }
            a.run(&format!("{p}2"), &v);
        };
        hl_(a, hl); trace(a, "TL", hl, false);
        if wide { hl_(a, hh); trace(a, "TH", hh, true); }
        tr_(a, gl, if wide { back } else { idx });
        if wide { for t in 0..64u64 { a.run("WD", &[back + 32 * t, rk + 32 * t, idx + 64 * t, idx + 64 * t + 32]); } }
        if std::env::var("PRE").is_ok() { continue }
        for (wi, (rw, ww)) in rb.chunks(N).zip(wb.chunks(N)).enumerate() {
            let wi = wi as u64;
            a.mark(2);
            let mut v = vec![];
            for k in 0..8 { v.push(w8 + 64 * wi + 8 * k); }
            a.run("WX", &v); a.run("WXE", &[]);
            for (j, &x) in ww.iter().enumerate() { if x > 15 { a.run("SP", &[spill, spill + 4, SP + 0x400 + 4 * j as u64, SP + 0x600 + 4 * j as u64]); spill = STAGE + 0x6000 + (spill + 8) % 0x800; } }
            a.mark(3);
            // where each run's entry is
            let mut p = vec![0i64; rw.len()];
            for j in 0..rw.len() { let mut x = rw[j] as i64; for i in (0..j).rev() { if x <= rw[i] as i64 { x -= 1 } } p[j] = x; }
            let mut outs = vec![];
            for (c, pp) in p.chunks(8).enumerate() {
                let mut v = vec![SP + 0x900 + 8 * c as u64];
                for k in 0..8 {
                    let j = (c * 8 + k) as u64;
                    let x = pp.get(k).copied().unwrap_or(0);
                    let e = (LIST as i64 + 4 * x) as u64;
                    v.extend([idx + (64 * wi + j) * if wide { 2 } else { 1 }, e, e, SP + 0x400 + 4 * j, out, SP + 0x600 + 4 * j, LIST - 4 * j - 4]);
                    outs.push(out);
                    if let Some(&q) = ww.get(c * 8 + k) { out += 4 * q as u64; }
                    dead[(x + 64) as usize] = true;
                }
                a.run(if wide { "MW" } else { "MN" }, &v);
            }
            a.mark(4);
            let top = LIST + 4 * asz as u64;
            let mut killed = 0u64;
            for g in 0..groups as u64 {
                let mut v = vec![];
                for k in 0..4u64 {
                    let from = top - 128 * g - 32 * k - 32;
                    let mut m = 0u64;
                    for i in 0..8 { let q = (from as i64 - LIST as i64) / 4 + i + 64; if (0..512).contains(&q) && dead[q as usize] { m |= 1 << i; } }
                    v.extend([from, PERM + 8 * m, from + 4 * killed]);
                    killed += m.count_ones() as u64;
                }
                a.run("Q", &v);
            }
            dead.iter_mut().for_each(|x| *x = false);
            if list_long { for j in 0..ww.len() { if ww[j] > 8 { batch_long.push((64 * wi + j as u64, outs[j], ww[j] as u64)); } } continue }
            a.mark(5);
            a.run("G0", &[w8 + 64 * wi, w8 + 64 * wi + 32]);
            let long: Vec<usize> = (0..ww.len()).filter(|&j| ww[j] > 8).collect();
            for (q, &j) in long.iter().enumerate() {
                let o = outs[j]; let wj = ww[j] as u64;
                a.run("G1", &[SP + 0x900 + (j as u64 / 8) * 8, w8 + 64 * wi + (j as u64 & !7), SP + 0x600 + 4 * j as u64, o, o + 32, o + 4 * wj - 32]);
                if wj > 24 {
                    a.run("G3", &[]);
                    let (mut at, mut left) = (o + 64, 4 * wj as i64 - 64);
                    loop { a.run("G4", &[at]); at += 32; left -= 32; if left <= 32 { break } }
                    a.run("G5", &[]);
                }
                a.run("G2", &[]);
                let _ = q;
            }
            a.run("G9", &[]);
        }
        if list_long {
            a.mark(5);
            let (l8, l24) = (STAGE + 0x9000, STAGE + 0x9800);
            let (mut x, mut y) = (0u64, 0u64);
            for wi in 0..rb.len().div_ceil(64) as u64 {
                let mut v = vec![w8 + 64 * wi, w8 + 64 * wi + 32];
                for k in 0..8 { v.push(l8 + 4 * (x + k)); } for k in 0..4 { v.push(l24 + 4 * (y + k)); }
                a.run("P0", &v); a.run("P0E", &[]);
                x += batch_long.iter().filter(|q| q.0 / 64 == wi).count() as u64; y += batch_long.iter().filter(|q| q.0 / 64 == wi && q.2 > 24).count() as u64;
            }
            for (k, &(j, o, wj)) in batch_long.iter().enumerate() { a.run("P1", &[l8 + 4 * k as u64, SP + 0x900 + (j / 8 % 8) * 8, w8 + (j & !7), SP + 0x600 + 4 * (j % 64), o, o + 32, o + 4 * wj - 32]); }
            for (k, &(j, o, wj)) in batch_long.iter().filter(|q| q.2 > 24).enumerate() {
                a.run("P3", &[l24 + 4 * k as u64, SP + 0x900 + (j / 8 % 8) * 8, w8 + (j & !7), SP + 0x600 + 4 * (j % 64), o]);
                let (mut at, mut left) = (o + 64, 4 * wj as i64 - 64);
                loop { a.run("P4", &[at]); at += 32; left -= 32; if left <= 32 { break } }
                a.run("P5", &[]);
            }
            batch_long.clear();
        }
        done += rb.len();
        if !whole && bi == 60 { break }
    }
    a.mark(0);
    done
}
#[derive(Clone, Copy, Debug)]
struct Look { tab: u8, idx: u16, c: u8, slow: bool, end: bool, pos: usize }
/// a block's lookups with 10-bit roots, clipped at run ends
fn looks(d: &[u8], b: &Block) -> Vec<Look> {
    let alpha = b.alpha();
    let codes: Vec<_> = b.lens.iter().map(|l| Canon::new(l).codes(alpha)).collect();
    let peek = |at: usize, n: u32| -> u32 { let mut v = 0u64; for k in 0..8 { v = v << 8 | *d.get((at >> 3) + k).unwrap_or(&0) as u64; } ((v << (at & 7)) >> (64 - n)) as u32 };
    let mut root: Vec<Vec<u8>> = Vec::new();
    for cds in &codes {
        let mut one = vec![0u8; 1024];
        for (s, &(c, l)) in cds.iter().enumerate() { if l > 0 && l <= 10 && s != alpha - 1 && s != 256 { let sh = 10 - l; for x in 0..1u32 << sh { one[((c << sh) | x) as usize] = l; } } }
        root.push((0..1024u32).map(|i| { let (mut used, mut c) = (0u32, 0u8); while c < 3 { let e = one[((i << used) & 1023) as usize] as u32; if e == 0 || used + e > 10 { break } used += e; c += 1; } c }).collect());
    }
    let mut out = Vec::new();
    let (mut at, mut i, mut g) = (b.data_bit, 0usize, 0usize);
    while g * 50 < b.bits.len() {
        let mut h = g; while h < b.sel.len() && b.sel[h] == b.sel[g] { h += 1; }
        let stop = (h * 50).min(b.syms.len());
        let t = b.sel[g] as usize;
        while i < stop {
            let idx = peek(at, 10); let c = root[t][idx as usize];
            let (take, slow) = if c == 0 { (1, true) } else { ((c as usize).min(stop - i), false) };
            let bits: usize = b.bits[i..i + take].iter().map(|&x| x as usize).sum();
            out.push(Look { tab: t as u8, idx: idx as u16, c: take as u8, slow, end: i + take == stop, pos: at });
            at += bits; i += take;
        }
        g = h;
    }
    out
}
struct Lane { l: Vec<Look>, k: usize, out: u64, inp: u64, tab: u64, runs: u64 }
impl Lane {
    fn new(l: Vec<Look>) -> Lane { Lane { l, k: 0, out: 0x7f50_0000_0000, inp: 0x7f60_0000_0000, tab: 0x7f70_0000_0000, runs: 0x7f71_0000_0000 } }
    fn left(&self) -> usize { self.l.len() - self.k }
}
fn look(a: &mut Asm, l: &mut Lane, site: &str, test: bool) {
    let x = l.l[l.k];
    let t = l.tab + 4096 * x.tab as u64;
    let mut v = vec![t + 4 * x.idx as u64];
    if test { v.push(l.inp + (x.pos as u64 + 60) / 8); }
    v.push(l.out);
    a.run(&format!("{site}a"), &v);
    a.run(&format!("{site}b"), &[]);
    if x.slow { if test { a.run(&format!("{site}t"), &[]); slow(a, l, site); } return }
    l.k += 1; l.out += x.c as u64;
    if x.end { end(a, l, site, x); } else if test { a.run(&format!("{site}t"), &[]); }
}
fn end(a: &mut Asm, l: &mut Lane, site: &str, x: Look) {
    l.runs += 4;
    if l.left() == 0 { return }
    let np = l.l[l.k].pos as u64;
    let lens = l.tab + 0x6000 + 256 * x.tab as u64;
    a.run(&format!("{site}e"), &[l.out + 1, l.out, lens + 7, lens + 3, l.inp + np / 8, l.runs, l.runs + 2]);
}
fn slow(a: &mut Asm, l: &mut Lane, site: &str) {
    let x = l.l[l.k];
    a.run(&format!("{site}s"), &[l.tab + 4096 * x.tab as u64 + 4 * x.idx as u64, l.tab + 0x7000 + 512 * x.tab as u64 + 2 * (x.idx as u64 & 255)]);
    a.run(&format!("{site}s2"), &[l.out, l.inp + (x.pos as u64 + 80) / 8]);
    l.k += 1; l.out += 1;
    if x.end { end(a, l, site, x); } else { a.run(&format!("{site}s3"), &[]); }
}
struct Walk { lf: Vec<u32>, col: Vec<u8>, rows: [u32; 32], tag: Vec<u16>, ends: Vec<u32> }
impl Walk {
    fn new(b: &Block) -> Walk {
        let rr = cfe::bz::runs(b);
        let mut cnt = [0u32; 256]; for x in &rr { cnt[x.0 as usize] += x.1; }
        let mut next = [0u32; 256]; let mut c = 0; for k in 0..256 { next[k] = c; c += cnt[k]; }
        let (mut lf, mut col, mut run) = (vec![], vec![], vec![]);
        let base = next;
        for (i, x) in rr.iter().enumerate() { for _ in 0..x.1 { lf.push(next[x.0 as usize]); next[x.0 as usize] += 1; col.push(x.0); run.push(i as u32); } }
        // pages of 128 ordinals in each 32,768 rows
        let mut tag = vec![0u16; lf.len()];
        for t in 0..lf.len().div_ceil(32768) { let mut m: HashMap<(u8, u32), u16> = HashMap::new(); let mut first: HashMap<u8, u32> = HashMap::new();
            for i in t * 32768..((t + 1) * 32768).min(lf.len()) { let c = col[i]; let o = lf[i] - base[c as usize]; let f = *first.entry(c).or_insert(o); let n = m.len() as u16; let g = *m.entry((c, (o - f) / 128)).or_insert(n); tag[i] = g; } assert!(m.len() <= 512, "{}", m.len()); }
        let mut x = 0x9E3779B97F4A7C15u64;
        let n = lf.len() as u64;
        let rows = std::array::from_fn(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n) as u32 });
        Walk { lf, col, rows, tag, ends: run }
    }
    fn hop(&mut self, a: &mut Asm, kind: &str, k: usize, j: u64) {
        let r = self.rows[k] as usize; let n = self.lf[r]; self.rows[k] = n;
        let tile = TILE + 256 * k as u64 + j;
        match kind {
            "WA" => a.run(&format!("WA{k}"), &[TAB + 4 * r as u64, tile, TAB + 4 * n as u64]),
            "WC" => a.run(&format!("WC{k}"), &[TAB + 2 * r as u64, DIR + 4 * ((r as u64 >> 15) * 512 + self.tag[r] as u64), tile, TAB + 2 * n as u64]),
            "WR" => { let w = DIR + 16 * (r as u64 >> 6); a.run(&format!("WR{k}"), &[w, w + 8, TAB + 4 * self.ends[r] as u64, tile, DIR + 16 * (n as u64 >> 6)]) }
            _ => a.run(&format!("{kind}{k}"), &[TAB + 4 * r as u64, tile, SP + 0x200 + 4 * self.col[r] as u64, TAB + 4 * n as u64]),
        }
    }
}
fn walk(a: &mut Asm, w: &mut Walk, kind: &str, hops: usize, warm: usize) {
    for j in 0..(hops + warm) / 32 {
        if j == warm / 32 { a.mark(1); }
        for k in 0..32 { w.hop(a, kind, k, j as u64 % 256); }
        a.run(&format!("{kind}E"), &[]);
    }
    a.mark(0);
}
fn main() {
    let g: Vec<String> = std::env::args().collect();
    let d = std::fs::read(format!("/home/user/mibz2/corpora/other/{}.bz2", g[1])).unwrap();
    let bi: usize = g[2].parse().unwrap();
    let l3s: Vec<u64> = g[4].split(',').map(|x| x.parse().unwrap()).collect();
    // only as much of the file as is needed
    let bs = blocks(&d);
    let b = &bs[bi];
    for what in g[3].split(',') {
        let mut a = Asm::load();
        let (mut per, warm) = (b.syms.iter().filter(|&&s| s > 1).count() as f64, 32 * 2000);
        let mut note = String::new();
        match what {
            "Z" => { let mut l = Lane::new(looks(&d, &bs[bi])); let mut q = Lane::new(looks(&d, &bs[bi + 1])); for x in [&mut q.out, &mut q.inp, &mut q.tab, &mut q.runs] { *x += 0x40_0000 + 0x9000; } q.tab += 0x5000;
                a.mark(1); while l.left() > 8 && q.left() > 8 { for m in 0..4 { look(&mut a, &mut l, &format!("ZA{m}"), m == 3); look(&mut a, &mut q, &format!("ZB{m}"), m == 3); } a.run("ZE", &[]); } a.mark(0); per = (l.k + q.k) as f64; note = format!("{} and {} lookups", l.k, q.k); }
            x if x.starts_with('u') || x == "PRE" => { // only the passes that write no table: structure and places of block bi + 1
                if x != "PRE" { a.tag = x.into(); a.w = Some(Walk::new(b)); } a.max = 899_000;
                std::env::set_var("PRE", "1");
                structure(&mut a, &bs[bi + 1]); log_front(&mut a, &bs[bi + 1], true); per = 1000.0; note = format!("{} hops", a.hops); std::env::remove_var("PRE");
            }
            "ALL" => { structure(&mut a, b); per = log_front(&mut a, b, true) as f64 + 2048.0; }
            "S" => { structure(&mut a, b); per = b.syms.len() as f64; }
            "log" => { let n = log_front(&mut a, b, true); per = n as f64; let _ = n; per += 2048.0; }
            x if x.starts_with('v') => { // the front of block bi + 1 with the walk of block bi woven in
                a.tag = x.into(); a.w = Some(Walk::new(b)); a.max = 899_000;
                structure(&mut a, &bs[bi + 1]); let n = log_front(&mut a, &bs[bi + 1], true); per = n as f64 + 2048.0; note = format!("{} hops of {} under {} literals", a.hops, b.syms.len(), per);
            }
            "WA" | "WB" | "WC" | "WR" => { let mut w = Walk::new(b); walk(&mut a, &mut w, what, 400_000, warm); per = 400_000.0; }
            "Y" => { let mut l = Lane::new(looks(&d, &bs[bi + 1])); per = l.l.len() as f64; note = format!("slow {} ends {}", l.l.iter().filter(|x| x.slow).count(), l.l.iter().filter(|x| x.end).count()); a.mark(1); while l.left() > 8 { for m in 0..4 { look(&mut a, &mut l, &format!("Yl{m}"), m == 3); } a.run("YE", &[]); } a.mark(0); }
            x => {
                let p: usize = x[1..].parse().unwrap();
                let mut w = Walk::new(b); let mut l = Lane::new(looks(&d, &bs[bi + 1]));
                walk(&mut a, &mut w, "WB", 0, warm); a.mark(1);
                let n = l.l.len(); let mut hops = 0; let mut j = 0u64;
                while l.left() > 40 && hops < 900_000 { let mut m = 0; for k in 0..32 { w.hop(&mut a, &format!("X{p}h"), k, j % 256); if k % p == p - 1 { look(&mut a, &mut l, &format!("X{p}l{m}"), m % 4 == 3); m += 1; } } a.run(&format!("X{p}E"), &[]); j += 1; hops += 32; }
                a.mark(0); per = hops as f64; note = format!("{} of {n} lookups under {hops} hops of {}", l.k, w.lf.len());
            }
        }
        for &l3 in &l3s { a.price(&format!("{} {bi} {what}", g[1]), l3, per); }
        if !note.is_empty() { println!("   {note}"); }
    }
}

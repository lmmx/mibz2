//! Prices instruction lists in the repository's core model. The lists are never executed: the
//! algorithm is worked out on arrays and only which list runs, with which addresses, is written down.
use cfe_sim::{model, trace::{mem_ops, Trace, MARK, MemOp}};
use iced_x86::{Decoder, DecoderOptions, InstructionInfoFactory, Register};
use std::collections::HashMap;
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
const D: &str = "/tmp/cfe/wave1/check-1/price";
const SP: u64 = 0x7ffe_0001_0000;
const SYMS: u64 = 0x7f10_0000_0000;
const OUT: u64 = 0x7f20_0000_0010;
const STRIPS: u64 = 0x7f30_0000_0010;
const LIT: u64 = 0x7f31_0000_0000;
const ONE: u64 = 0x7f31_0000_8000;
const STEPS: u64 = 0x5555_0000_0000;
const T0: u64 = 0x5555_1000_0000;
const COMP: u64 = 0x7f40_0000_0000;
const SEL: u64 = 0x7f41_0000_0000;
const SCHED: u64 = 0x7ffe_0002_0000;
const LINK: u64 = 0x7f42_0000_0000;
struct Asm { t: Trace, at: HashMap<String, (u32, u32)>, ops: Vec<Vec<MemOp>>, off: bool }
impl Asm {
    fn load() -> Asm {
        let b = std::fs::read(format!("{D}/k.bin")).unwrap();
        let s = std::fs::read_to_string(format!("{D}/k.sym")).unwrap();
        let base = 0x4000_0000u64;
        let mut syms: Vec<(u64, String)> = s.lines().map(|l| { let c: Vec<&str> = l.split_whitespace().collect(); (u64::from_str_radix(c[0], 16).unwrap(), c[2].to_string()) }).collect();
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
        Asm { t, at: m, ops, off: false }
    }
    /// addresses of rsp+displacement and rip operands are worked out; the others are given in order
    fn run(&mut self, name: &str, a: &[u64]) {
        let (x, y) = *self.at.get(name).unwrap_or_else(|| panic!("no list {name}"));
        let mut k = 0;
        for i in x..y {
            self.t.ids.push(i);
            for m in &self.ops[i as usize] {
                let v = if m.base == Register::RSP && m.index == Register::None { SP + (m.disp & 0xffff_ffff) }
                    else if m.base == Register::RIP || m.base == Register::None { STEPS + 0x3000 }
                    else { let v = *a.get(k).unwrap_or_else(|| panic!("{name}: address {k} missing")); k += 1; v };
                self.t.addrs.push(v);
            }
        }
        assert_eq!(k, a.len(), "{name}: {} given, {k} used", a.len());
    }
    fn mark(&mut self, id: u32) { if !self.off { self.t.ids.push(MARK | id); } }
}
const SL: u64 = SP + 0x540;
static BATCH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1024);
static RING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1024);
fn bn() -> usize { BATCH.load(std::sync::atomic::Ordering::Relaxed) }
fn rn() -> usize { RING.load(std::sync::atomic::Ordering::Relaxed) }
#[derive(Clone, Default)]
struct Lit { q: usize, s: u8, w: u32, digits: usize, byte: u8, slot: u8, evb: u8, cur: u32, split: Option<(u32, u32, u32)>, epoch: bool, before: u32 }
struct Blk { b: bz::Block, lits: Vec<Lit>, lead: usize, chunks: u32 }
fn prep(b: bz::Block) -> Blk {
    let n = b.syms.len();
    let mut lits: Vec<Lit> = vec![];
    let lead = b.syms.iter().take_while(|&&s| s < 2).count();
    let mut i = lead;
    let mut list: Vec<u8> = (0..=255).collect(); // names are places in the first list
    let mut slot_of = [255u8; 256]; let mut name = [0u8; 32];
    for k in 0..32 { slot_of[k] = k as u8; name[k] = k as u8; }
    let mut cur = [0u32; 256]; let mut end = [0u32; 256]; let mut r = 0u32; let mut chunks = 0u32; let mut cnt = [0u32; 256];
    while i < n {
        let s = b.syms[i] as u8; let mut l = Lit { q: i, s, ..Default::default() };
        let rk = s as usize - 1;
        let c = list.remove(rk);
        list.insert(0, c);
        if rk >= 32 { let e = list[32]; let sl = slot_of[e as usize]; assert!(sl < 32); slot_of[e as usize] = 255; slot_of[c as usize] = sl; name[sl as usize] = c; l.evb = e; }
        l.byte = c; l.slot = slot_of[c as usize]; assert!(l.slot < 32 && name[l.slot as usize] == c);
        let mut w = 1u64; let mut j = 0;
        while i + 1 + j < n && b.syms[i + 1 + j] < 2 { w += (1 + b.syms[i + 1 + j] as u64) << j; j += 1; }
        l.digits = j; l.before = cnt[c as usize];
        if w <= 16 {
            let w = w as u32; l.w = w; let c = c as usize; l.cur = cur[c]; cnt[c] += w;
            if cur[c] + w > end[c] { let k = end[c] - cur[c]; let base = chunks * 1024; chunks += 1; l.split = Some((k, base, chunks - 1)); cur[c] = base + w - k; end[c] = base + 1008; } else { cur[c] += w; }
            l.epoch = (r >> 16) != ((r + w) >> 16); r += w;
        } else { l.w = w as u32; l.cur = cur[c as usize]; }
        i += 1 + j; lits.push(l);
    }
    Blk { b, lits, lead, chunks }
}
fn thin(l: &Lit) -> bool { l.w <= 16 }
/// the shipped walker (slotted = false) or candidate A on it
fn walk(a: &mut Asm, k: &Blk, p: &str, slotted: bool, from: usize, to: usize) {
    let mut ns = 0u64;
    for i in from..to {
        let l = &k.lits[i];
        let rk = l.s as u64 - 1;
        a.run(&format!("{p}L"), &[SYMS + l.q as u64]);
        let key = if slotted { l.slot as u64 } else { l.byte as u64 };
        if slotted {
            if rk >= 32 { farrun(a, p, l, k, i, 0x540); }
            a.run(&format!("{p}B"), &[]);
        } else {
            if rk >= 32 { a.run("S0F", &[SP + 0x1D40 + rk - 32]); a.run("S0F1", &[]); }
            else { let m = STEPS + 64 * rk; a.run("S0M", &[m, m + 16, m + 48, m + 32]); }
            a.run("S0B", &[]);
        }
        a.run(&format!("{p}X"), &[]);
        let last = i + 1 == k.lits.len();
        let nq = if last { k.b.syms.len() } else { k.lits[i + 1].q };
        let mut viae = false;
        if !last && nq / 64 == l.q / 64 { a.run(&format!("{p}W"), &[]); }
        else {
            viae = true;
            a.run(&format!("{p}E"), &[]);
            let mut wi = l.q / 64; let t = nq / 64;
            loop { a.run(&format!("{p}E0"), &[]); wi += 1; a.run(&format!("{p}E1"), &[LIT + 8 * wi as u64]); if wi >= t { break; } }
            a.run(&format!("{p}E2"), &[]);
            a.run(&format!("{p}E3"), &[ONE + (l.q as u64 + 1) / 8, ONE + 8 * t as u64]);
        }
        let c = SL + 8 * key;
        if !thin(l) {
            striprun(a, p, slotted, l, key, &mut ns);
            a.run(&format!("{p}N"), &[]);
            continue;
        }
        if viae { a.run(&format!("{p}E4"), &[]); }
        a.run(&format!("{p}Q"), &[c, c + 4]);
        if let Some((kk, base, id)) = l.split {
            a.run(&format!("{p}C"), &[]);
            if kk > 0 { a.run(&format!("{p}C0"), &[OUT + 2 * l.cur as u64]); }
            a.run(&format!("{p}C1"), &[]);
            a.run(&format!("{p}C2"), &[LINK + 4 * id as u64, SP + 0x2100 + 4 * key]);
            a.run(&format!("{p}C3"), &[LINK + 4 * (id as u64).saturating_sub(40), SP + 0x2100 + 4 * key, SP + 0x2500 + 4 * key, OUT + 2 * base as u64, c, c + 4]);
        } else { a.run(&format!("{p}S"), &[OUT + 2 * l.cur as u64, c]); }
        if l.epoch { a.run(&format!("{p}P"), &(0..32).map(|x| LINK + 0x8000 + 32 * x).collect::<Vec<_>>()); }
    }
}
fn farrun(a: &mut Asm, p: &str, l: &Lit, _k: &Blk, i: usize, cur: u64) {
    let rk = l.s as u64 - 1; let sl = l.slot as u64;
    let s = SP + 0x1D40;
    let mut v = vec![SYMS + l.q as u64]; if "BJKS".contains(&p[..1]) && !p.starts_with("S0") && !p.starts_with("KA") { v[0] = SP + 0x5400 + (i % rn()) as u64; }
    v.extend([s + rk - 32, SP + 0x1D00 + sl, SP + 0x1D00 + sl, SP + cur + 8 * sl, SP + 0xE00 + 8 * l.evb as u64, SP + 0xE00 + 8 * l.byte as u64, SP + cur + 8 * sl]);
    a.run(&format!("{p}F"), &v);
    a.run(&format!("{p}F1"), &[]);
}
fn striprun(a: &mut Asm, p: &str, slotted: bool, l: &Lit, key: u64, ns: &mut u64) {
    let b = l.byte as u64; let o = STRIPS + 12 * *ns; *ns += 1;
    a.run(&format!("{p}T"), &if slotted { vec![SP + 0x1D00 + key] } else { vec![] });
    a.run(&format!("{p}T1"), &[]); a.run(&format!("{p}T2"), &[]); a.run(&format!("{p}T3"), &[]);
    a.run(&format!("{p}T4"), &[o, SL + 8 * key, SP + 0x2500 + 4 * b, o + 4, o + 8, SP + 0x2900 + 4 * b, SP + 0x2D00 + 4 * b]);
}
/// candidate "literal-counted windows" with A's list
fn windows(a: &mut Asm, k: &Blk, kk: usize) -> (usize, usize) {
    let p = format!("W{kk}"); let mut i = 0; let n = k.lits.len(); let mut ns = 0; let (mut wins, mut short) = (0, 0);
    while i + 1 < n {
        let q = k.lits[i].q; let seen = 64 - (q & 7);
        let vis = k.lits[i + 1..(i + 1 + kk).min(n)].iter().filter(|l| l.q - q < seen).count();
        a.run(&format!("{p}0"), &[LIT + q as u64 / 8, ONE + q as u64 / 8]);
        wins += 1;
        if vis < kk { short += 1; a.run(&format!("{p}Z"), &[]); let e = (i + kk).min(n); walk(a, k, "KA", true, i, e); i = e; continue; }
        for x in 0..kk {
            let l = &k.lits[i + x]; let pp = format!("{p}_{x}");
            a.run(&format!("{pp}L"), &[SYMS + l.q as u64]);
            if l.s >= 33 { farrun(a, &pp, l, k, i, 0x540); }
            a.run(&format!("{pp}B"), &[]);
            let c = SL + 8 * l.slot as u64;
            if !thin(l) { striprun(a, &pp, true, l, l.slot as u64, &mut ns); continue; }
            a.run(&format!("{pp}Q"), &[c, c + 4]);
            if let Some((kx, base, id)) = l.split {
                a.run(&format!("{pp}C"), &[]); if kx > 0 { a.run(&format!("{pp}C0"), &[OUT + 2 * l.cur as u64]); } a.run(&format!("{pp}C1"), &[]);
                let b = l.byte as u64;
                a.run(&format!("{pp}C3"), &[LINK + 4 * id as u64, SP + 0x1D00 + l.slot as u64, SP + 0x2100 + 4 * b, LINK, SP + 0x2100 + 4 * b, SP + 0x2500 + 4 * b, OUT + 2 * base as u64, c, c + 4]);
            } else { a.run(&format!("{pp}S"), &[OUT + 2 * l.cur as u64, c]); }
        }
        a.run(&format!("{p}9"), &[]);
        i += kk;
    }
    (wins, short)
}
struct Fr(HashMap<String, u64>);
impl Fr { fn g(&self, n: &str) -> u64 { SP + self.0[n] } }
fn frame() -> Fr { let s = std::fs::read_to_string(format!("{D}/frame.json")).unwrap(); Fr(s.trim_matches(|c| c == '{' || c == '}').split(',').map(|kv| { let (k, v) = kv.split_once(':').unwrap(); (k.trim().trim_matches('"').to_string(), v.trim().parse().unwrap()) }).collect()) }
/// B's passes over one batch of symbols; dense arrays start at place `d0`
fn bpass(a: &mut Asm, f: &Fr, k: &Blk, s0: usize, s1: usize, d0: usize, _m: u32) {
    let nv = (s1 - s0).div_ceil(32) as u64; let sy = SYMS + s0 as u64;
    let lit = |q: usize| q < k.b.syms.len() && k.b.syms[q] >= 2;
    for v in 0..nv { let y = 32 * v; a.run("BV1", &[sy + y, f.g("M") + y, f.g("V") + y, f.g("LITW") + 4 * v, f.g("LITW") + 256 + 4 * v]); }
    for v in 0..nv { let y = f.g("V") + 32 * v; a.run("BV2", &[y, y + 1, y + 1280]); }
    let mut c = d0 as u64;
    for v in 0..nv {
        let y = 32 * v; let u = f.g("U") + y; let m = f.g("M") + y;
        let mut ad = vec![u + 1, u + 3, u - 1280 + 5, u + 1280, m, f.g("STW") + 4 * v];
        for g in 0..4u64 { let z = 8 * g; ad.extend([sy + y + z, m + z, f.g("R8") + c % rn() as u64, u + 1280 + z, m + z, f.g("W8") + c % rn() as u64, m + z]);
            c += (0..8).filter(|&x| lit(s0 + (y + z) as usize + x)).count() as u64; }
        a.run("BV3", &ad);
    }
    let n = c - d0 as u64;
    for g in 0..n.div_ceil(16) { let y = d0 as u64 + 16 * g; a.run("BV4", &[f.g("W8") + y % rn() as u64, f.g("W32") + 4 * (y % rn() as u64), f.g("W32") + 4 * (y % rn() as u64) + 32, f.g("SUM") + y % rn() as u64]); }
}
fn stripwords(a: &mut Asm, f: &Fr, ls: &[Lit], s0: usize, s1: usize) {
    let mut o = 0u64;
    for wd in 0..(s1 - s0).div_ceil(64) {
        let n = ls.iter().filter(|l| !thin(l) && (l.q - s0) / 64 == wd).count() as u64;
        let w = f.g("STW") + 8 * wd as u64; let l = f.g("LIST") + 2 * o;
        a.run("BW", &[w, l, l + 2, l + 4, l + 6, w, w + 0x8900 - 0x8B00, f.g("CNT") + 4 * wd as u64]);
        o += n;
        if n > 4 { for _ in 4..n { a.run("BWX", &[f.g("LIST") + 2 * o]); } a.run("BWY", &[]); }
        a.run("BW2", &[]);
    }
}
fn strippass(a: &mut Asm, f: &Fr, k: &Blk, i0: usize, i1: usize, s0: usize, ns: &mut u64) {
    let mut o = 0u64;
    for i in i0..i1 { let l = &k.lits[i]; if thin(l) { continue; }
        let q = (l.q - s0) as u64; let d = (i % rn()) as u64; let b = l.byte as u64; let st = STRIPS + 12 * *ns; *ns += 1;
        a.run("BS", &[f.g("LIST") + 2 * o, f.g("LITW") + (q + 1) / 8, f.g("ONEW") + (q + 1) / 8, f.g("CNT") + 4 * (q / 64), f.g("LITW") + 8 * (q / 64), f.g("W8") + d / 8 * 8, f.g("SUM") + d / 8 * 8,
            f.g("LOG") + 4 * d, f.g("OWN") + (l.cur as u64 >> 10), f.g("BASE") + 4 * (l.cur as u64 >> 10), st, st + 4, st + 8, SP + 0x2900 + 4 * b, SP + 0x2D00 + 4 * b]);
        o += 1;
        a.run("BS2", &[]); }
}
fn growrun(a: &mut Asm, f: &Fr, p: &str, l: &Lit) {
    let (_, base, id) = l.split.unwrap(); let b = l.byte as u64; let c = SL + 8 * l.slot as u64; let id = id as u64;
    a.run(p, &[]);
    a.run(&format!("{p}1"), &[SP + 0x9400 + 4 * id, SP + 0x1D00 + l.slot as u64, SP + 0x2100 + 4 * b, SP + 0x9400 + 4 * id.saturating_sub(40), SP + 0x2100 + 4 * b, f.g("OWN") + id, c + 4, SP + 0x2500 + 4 * b, SP + 0x2500 + 4 * b, f.g("BASE") + 4 * id, OUT + 2 * base as u64, c, c + 4]);
}
fn appendone(a: &mut Asm, f: &Fr, k: &Blk, p: &str, i: usize, room: bool, merged: bool) {
    let l = &k.lits[i]; let d = (i % rn()) as u64; let c = SL + 8 * l.slot as u64; let w = f.g("W32") + 4 * d; let lg = f.g("LOG") + 4 * d;
    a.run(&format!("{p}L"), &[f.g("R8") + d]);
    if l.s >= 33 { farrun(a, p, l, k, i, 0x540); }
    let mut v = vec![c, OUT + 2 * l.cur as u64, w, w, c, lg]; if room { v.push(c + 4); }
    let _ = merged;
    a.run(&format!("{p}B"), &v);
    if room && thin(l) && l.split.is_some() { growrun(a, f, &format!("{p}G"), l); }
}
fn batches(k: &Blk) -> Vec<(usize, usize, usize, usize)> { // symbols and literals
    let n = k.b.syms.len(); let mut v = vec![]; let mut s = 0; let mut i = 0;
    while s < n { let e = (s + bn()).min(n); let i0 = i; while i < k.lits.len() && k.lits[i].q < e { i += 1; } v.push((s, e, i0, i)); s = e; } v
}
fn denseb(a: &mut Asm, f: &Fr, k: &Blk, o: u32, room: bool) {
    let p = if room { "BA" } else { "BC" }; let mut ns = 0; let mut done = 0;
    for (s0, s1, i0, i1) in batches(k) {
        a.mark(o + 1); bpass(a, f, k, s0, s1, i0, o); stripwords(a, f, &k.lits[i0..i1], s0, s1);
        a.mark(o + 2);
        let lastb = s1 == k.b.syms.len();
        while done + 8 <= i1 || lastb && done < i1 {
            if !room && done / 64 != (done + 8) / 64 || done == 0 { if !room { let mut v = vec![f.g("W8"), f.g("W8") + 32]; v.truncate(2); a.run("CR", &v); } }
            for x in 0..8 { let i = (done + x).min(k.lits.len() - 1); appendone(a, f, k, &format!("{p}_{x}"), i, room, false); }
            a.run(&format!("{p}9"), &[]); done += 8;
        }
        a.mark(o + 3); strippass(a, f, k, i0, i1, s0, &mut ns);
        a.run("BB", &[]); a.run("BBX", &[]);
    }
    a.mark(0);
}
// ---- Huffman
struct Tab { code: Vec<u32>, len: Vec<u8> }
fn tabs(b: &bz::Block) -> Vec<Tab> { b.lens.iter().map(|l| { let mut c = 0u32; let mut code = vec![0; l.len()]; for n in 1..=20 { for (s, &x) in l.iter().enumerate() { if x == n { code[s] = c; c += 1; } } c <<= 1; } Tab { code, len: l.clone() } }).collect() }
struct Look { t: usize, one: bool, idx: u64, o: usize, c: usize, bit: u64, slow: bool }
fn lookups(k: &Blk) -> Vec<Look> {
    let b = &k.b; let tb = tabs(b); let n = b.syms.len(); let ng = b.sel.len();
    let eob = b.seq.len() + 1;
    let mut end = vec![usize::MAX / 2; ng]; let mut e = usize::MAX / 2;
    for g in (0..ng).rev() { if g + 1 < ng && b.sel[g + 1] != b.sel[g] { e = (g + 1) * 50; } end[g] = e; }
    let (mut o, mut one, mut bit) = (0, false, 0u64); let mut v = vec![];
    while o <= n {
        let t = b.sel[o / 50] as usize; let l = end[o / 50] - o;
        let w = if one { 8 } else { 10 };
        // the next bits, from the codes that follow (across the run's end with the next table's)
        let (mut x, mut have, mut j) = (0u64, 0u32, o);
        while have < 24 && j <= n { let s = if j == n { eob } else { b.syms[j] as usize }; let tt = &tb[b.sel[j / 50] as usize]; x = x << tt.len[s] | tt.code[s] as u64; have += tt.len[s] as u32; j += 1; }
        let idx = if have >= w { x >> (have - w) & ((1 << w) - 1) } else { x << (w - have) & ((1 << w) - 1) };
        let (mut used, mut c) = (0u32, 0); let most = if one { 1 } else { 3 };
        while c < most && o + c < n { let ln = tb[t].len[b.syms[o + c] as usize] as u32; if used + ln > w { break; } used += ln; c += 1; }
        assert!(c <= l);
        let slow = c == 0; if slow { c = 1; used = if o < n { tb[t].len[b.syms[o] as usize] as u32 } else { 0 }; }
        v.push(Look { t, one, idx, o, c, bit, slow });
        bit += used as u64; o += c; one = (2..=6).contains(&l);
    }
    v
}
fn lookrun(a: &mut Asm, k: &Look, p: &str, j: usize, stage: bool) {
    let tab = if k.one { T0 + 24576 + 1024 * k.t as u64 + 4 * k.idx } else { T0 + 4096 * k.t as u64 + 4 * k.idx };
    let sch = SCHED + 2 * (k.o % 1600) as u64; let inn = COMP + k.bit / 8;
    let mut v = vec![tab]; if j == 3 { v.push(inn); } v.push(sch);
    a.run(&format!("{p}{j}L"), &v);
    if k.slow { a.run(&format!("{p}{j}S"), &[T0 + 0x8000 + 2048 * k.t as u64 + (k.idx * 2 & 2047)]); a.run(&format!("{p}{j}S1"), &[inn]); a.run(&format!("{p}{j}S2"), &[SYMS + k.o as u64]); }
    else { a.run(&format!("{p}{j}B"), &[if stage { SYMS + k.o as u64 } else { SYMS + k.o as u64 }]); }
}
fn sched(a: &mut Asm, k: &Blk, g0: usize) {
    for g in g0..(g0 + 32).min(k.b.sel.len()) { let d = SCHED + 100 * (g - g0) as u64; let t = T0 + 0x10000 + 32 * k.b.sel[g] as u64;
        a.run("HS", &[SEL + g as u64, t, d - 2, d + 30, d + 62, d + 66, t, SEL + g as u64 + 1, t, d + 88]); }
    a.run("HC", &[]);
}
fn huffman(a: &mut Asm, k: &Blk, o: u32) -> usize {
    let lk = lookups(k); let mut i = 0; let mut g = 0; a.mark(o + 1);
    while i < lk.len() {
        a.mark(o + 1); sched(a, k, g); g += 32; a.mark(o + 2);
        while i < lk.len() && lk[i].o < 50 * g { for j in 0..4 { if i + j < lk.len() { lookrun(a, &lk[i + j], "H_", j, false); } } a.run("H9", &[]); i += 4; }
    }
    a.mark(0); lk.len()
}
/// Huffman and B's append in one loop
fn joint(a: &mut Asm, f: &Fr, k: &Blk, o: u32, v: &str) -> [usize; 6] {
    let lk = lookups(k); let bt = batches(k); let n = k.b.syms.len(); let mut st = [0usize; 6];
    let (mut i, mut done, mut avail, mut g) = (0, 0usize, 0usize, 0); let mut ready = 0; let mut stripd = 0; let mut ns = 0;
    a.mark(o + 1);
    loop {
        // passes over every batch whose symbols (and the next few) are decoded
        let have = if i < lk.len() { lk[i].o } else { n + 64 };
        while ready < bt.len() && (bt[ready].1 + 32 <= have || have >= n) && (avail - done < rn() - bn() * 5 / 8 + 200 && avail - done + bt[ready].3 - bt[ready].2 < rn()) { let (s0, s1, i0, i1) = bt[ready]; a.mark(o + 1); bpass(a, f, k, s0, s1, i0, o); stripwords(a, f, &k.lits[i0..i1], s0, s1); avail = i1; ready += 1; st[0] += 1; }
        while stripd < ready && done >= bt[stripd].3 { let (s0, _, i0, i1) = bt[stripd]; a.mark(o + 3); strippass(a, f, k, i0, i1, s0, &mut ns); a.run("BB", &[]); a.run("BBX", &[]); stripd += 1; }
        if i >= lk.len() && done >= k.lits.len() { break; }
        a.mark(o + 2);
        // the next stop of the lookups: where the next batch's symbols are complete
        let stop = if ready < bt.len() { (bt[ready].1 + 32).min(n) } else { n + 1 };
        let nl = avail - done;
        if i < lk.len() && nl >= 8 {
            let left = (stop.saturating_sub(lk[i].o)) as f64 / 2.09; let r = nl as f64 / (left / 4.0).max(0.5);
            let gg = if r < 4.0 { 3 } else if r < 6.5 { 5 } else { 8 };
            let p = format!("{v}{gg}"); st[1] += 1;
            while i < lk.len() && lk[i].o < stop && done + gg <= avail {
                if lk[i].o >= 50 * g { a.mark(o + 4); sched(a, k, g); g += 32; a.mark(o + 2); }
                for j in 0..4 { if i + j < lk.len() { lookrun(a, &lk[i + j], &format!("{p}h"), j, true); } } i += 4;
                for x in 0..gg { appendone(a, f, k, &format!("{p}a{x}"), done + x, v != "K", true); } done += gg; st[2] += 1;
                a.run(&format!("{p}9"), &[]); a.run(&format!("{p}8"), &[]);
            }
            a.run(&format!("{p}X"), &[]);
        }
        if i < lk.len() && avail - done < 8 && ready < bt.len() { // lookups alone
            while i < lk.len() && lk[i].o < stop { if lk[i].o >= 50 * g { sched(a, k, g); g += 32; } for j in 0..4 { if i + j < lk.len() { lookrun(a, &lk[i + j], "H_", j, false); } } a.run("H9", &[]); i += 4; st[3] += 1; }
        } else if i < lk.len() && ready == bt.len() && avail - done < 8 { while i < lk.len() { for j in 0..4 { if i + j < lk.len() { lookrun(a, &lk[i + j], "H_", j, false); } } a.run("H9", &[]); i += 4; } }
        // literals alone: the lookups wait for room, or are done
        if avail > done && (i >= lk.len() || lk[i].o >= stop) {
            let upto = if i >= lk.len() { avail } else { { let nx = if ready < bt.len() { bt[ready].3 - bt[ready].2 } else { 0 }; let keep = 400usize.min(rn().saturating_sub(nx + 9)); avail.min(done + ((avail - done).saturating_sub(keep) + 7) / 8 * 8) } };
            while done + 8 <= upto || (i >= lk.len() && done < upto) { for x in 0..8 { appendone(a, f, k, &format!("BA_{x}"), (done + x).min(k.lits.len() - 1), true, false); } a.run("BA9", &[]); done = (done + 8).min(k.lits.len()); st[4] += 1; }
            if i >= lk.len() { done = avail; }
        }
    }
    a.mark(0); st
}
fn main() {
    let mut what = String::from("s0"); let mut blocks = vec![72usize, 73]; let mut c = model::Config::default(); let mut show = 0;
    for x in std::env::args().skip(1) { let (k, v) = x.split_once('=').unwrap(); match k { "k" => what = v.into(), "b" => blocks = v.split(',').map(|x| x.parse().unwrap()).collect(), "batch" => BATCH.store(v.parse().unwrap(), std::sync::atomic::Ordering::Relaxed), "ring" => RING.store(v.parse().unwrap(), std::sync::atomic::Ordering::Relaxed), "oracle" => c.oracle = v == "1", "flat" => c.flat = v == "1", "rs" => c.rs = v.parse().unwrap(), "rob" => c.rob = v.parse().unwrap(), "annotate" => show = v.parse().unwrap(), "l2" => c.l2 = v.parse().unwrap(), _ => panic!() } }
    let d = std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap();
    let mut all = bz::blocks(&d); let f = frame(); let mut a = Asm::load();
    if what == "census" { census(all); return; }
    let nb = blocks.len(); let mut lits = 0; let mut note = String::new();
    for (i, &bi) in blocks.iter().enumerate() {
        let k = prep(std::mem::take(&mut all[bi])); lits = k.lits.len();
        // what other stages leave: L1 and L2 full of other lines, then the stage's input near
        for x in 0..(1u64 << 19) / 64 { a.run("BBX", &[]); let _ = x; let l = a.t.addrs.len(); a.t.addrs[l - 1] = 0x7f60_0000_0000 + 64 * x; a.t.addrs[l - 2] = 0x7f60_0000_0000 + 64 * x; }
        if !what.starts_with('h') && !what.starts_with("j") && !what.starts_with("i") && what != "z" { for x in 0..k.b.syms.len() as u64 / 64 { a.run("BBX", &[]); let l = a.t.addrs.len(); a.t.addrs[l - 1] = SYMS + 64 * x; a.t.addrs[l - 2] = SYMS + 64 * x; } }
        let o = if i + 1 == nb { 100 } else { 200 };
        note = match what.as_str() {
            "s0" => { a.mark(o + 1); walk(&mut a, &k, "S0", false, 0, k.lits.len()); a.mark(0); String::new() }
            "a" => { a.mark(o + 1); walk(&mut a, &k, "KA", true, 0, k.lits.len()); a.mark(0); String::new() }
            "w8" => { a.mark(o + 1); let r = windows(&mut a, &k, 8); a.mark(0); format!("{r:?}") }
            "w12" => { a.mark(o + 1); let r = windows(&mut a, &k, 12); a.mark(0); format!("{r:?}") }
            "b" => { denseb(&mut a, &f, &k, o, true); String::new() }
            "bc" => { denseb(&mut a, &f, &k, o, false); String::new() }
            "h" => { let n = huffman(&mut a, &k, o); format!("lookups {n}") }
            "j" | "jc" | "js" => { let r = joint(&mut a, &f, &k, o, match what.as_str() { "j" => "J", "jc" => "K", _ => "S" }); format!("batches, stretches, turns, alone h, alone b {r:?}") }
            "i" | "z" | "i5" => { let r = inter(&mut a, &k, o, if what == "z" { "Z" } else { "I" }, what == "i5"); format!("turns, mode changes, alone h, alone w {r:?}") }
            _ => panic!(),
        };
        note += &format!(" block {bi}: symbols {} literals {} strips {} far {} chunks {} lead {}", k.b.syms.len(), k.lits.len(), k.lits.iter().filter(|l| !thin(l)).count(), k.lits.iter().filter(|l| l.s >= 33).count(), k.chunks, k.lead);
    }
    let r = model::run(&a.t, &c);
    if !r.unknown.is_empty() { println!("no form: {:?}", r.unknown); }
    println!("{what}: {note}");
    let (mut cy, mut sl, mut ms) = (0, 0, 0);
    for (k, t) in &r.regions { if *k > 100 && *k < 200 { println!("  {:3} cycles {:8} ({:5.2}/lit) slots {:8} ({:5.2}/lit) misp {:5} l1 {:5} l2 {:5} stalls {:?}", k - 100, t.cycles, t.cycles as f64 / lits as f64, t.slots, t.slots as f64 / lits as f64, t.missed, t.miss1, t.miss2, t.stall); cy += t.cycles; sl += t.slots; ms += t.missed; } }
    println!("  sum cycles {cy} ({:.2}/lit) slots {sl} ({:.2}/lit) misp {ms}", cy as f64 / lits as f64, sl as f64 / lits as f64);
    if show > 0 { use iced_x86::{Formatter, IntelFormatter}; let mut f = IntelFormatter::new(); for (k, i) in a.t.insts.iter().enumerate() { if r.per[k].0 >= show { let mut s = String::new(); f.format(i, &mut s); println!("{:6x} {:8} {:5.2} {:6} {s}", i.ip() - 0x4000_0000, r.per[k].0, r.per[k].1 as f64 / 4.0 / r.per[k].0 as f64, r.per[k].2); } } }
}

/// Huffman and windows of A in one loop (the inventor's third candidate with A's list)
fn inter(a: &mut Asm, k: &Blk, o: u32, v: &str, small: bool) -> [usize; 4] {
    let lk = lookups(k); let n = k.b.syms.len(); let mut st = [0usize; 4]; let (mut i, mut w, mut g) = (0, 0usize, 0); let mut ns = 0u64; let mut mode = 2;
    a.mark(o + 1);
    while i < lk.len() || w + 12 < k.lits.len() {
        let q = if w < k.lits.len() { k.lits[w].q } else { n }; let at = if i < lk.len() { lk[i].o } else { n + 1000 };
        let back = at.saturating_sub(q);
        if i < lk.len() && lk[i].o + 40 >= 50 * g { a.mark(o + 4); sched(a, k, g); g += 32; a.mark(o + 1); }
        if i < lk.len() && back < 192 || w + 12 >= k.lits.len() && i < lk.len() { for _ in 0..8 { for j in 0..4 { if i + j < lk.len() { lookrun(a, &lk[i + j], "H_", j, false); } } a.run("H9", &[]); i += 4; st[2] += 1; } continue; }
        let was = mode; if back > 2048 { mode = if small { 1 } else { 2 } } else if back < 1100 { mode = if small { 2 } else { 3 } } if was != mode { st[1] += 1; }
        let nb = mode; let kk = if nb == 1 { 5 } else { 10 }; let p = format!("{v}{nb}");
        if i < lk.len() { for h in 0..nb { for j in 0..4 { if i + j < lk.len() { lookrun(a, &lk[i + j], &format!("{p}h{h}"), j, false); } } a.run(&format!("{p}h{h}Y"), &[]); i += 4; } st[0] += 1; } else { st[3] += 1; }
        a.run(&format!("{p}0"), &[SYMS + q as u64, SYMS + q as u64 + 32]);
        for x in 0..kk {
            let l = &k.lits[w + x]; let pp = format!("{p}_{x}"); let c = SL + 8 * l.slot as u64;
            a.run(&format!("{pp}L"), &[SYMS + l.q as u64]);
            if l.s >= 33 { farrun(a, &pp, l, k, w, 0x540); }
            a.run(&format!("{pp}B"), &[]);
            if !thin(l) { striprun(a, &pp, true, l, l.slot as u64, &mut ns); continue; }
            a.run(&format!("{pp}Q"), &[c, OUT + 2 * l.cur as u64, c + 0x100]);
            if let Some((_, base, id)) = l.split { let b = l.byte as u64; a.run(&format!("{pp}C"), &[]);
                a.run(&format!("{pp}C3"), &[LINK + 4 * id as u64, SP + 0x1D00 + l.slot as u64, SP + 0x2100 + 4 * b, LINK, SP + 0x2100 + 4 * b, SP + 0x2500 + 4 * b, OUT + 2 * base as u64, c, c + 0x100]);
            } else { a.run(&format!("{pp}S"), &[c]); }
        }
        a.run(&format!("{p}9"), &[]); a.run(&format!("{p}8"), &[]);
        w += kk;
    }
    a.mark(0); st
}
fn census(all: Vec<bz::Block>) {
    let (mut nb, mut looks, mut ones, mut slow, mut lit, mut short, mut ext, mut ch, mut maxch) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u32);
    let mut est = (0f64, 0f64); let mut dens: Vec<usize> = vec![];
    for b in all {
        let max = 100_000 * b.level as usize; let l = b.syms.iter().filter(|&&s| s > 1).count();
        if b.syms.len() * 25 < max || l * 100 > max * 16 || b.syms.iter().any(|&s| s > 255) { continue; }
        // the header's estimate of the literals
        let e: f64 = b.sel.iter().map(|&t| { let x = &b.lens[t as usize]; 50.0 * (1.0 - 0.5f64.powi(x[0] as i32) - 0.5f64.powi(x[1] as i32)) }).sum();
        let r = e / l as f64; est.0 = est.0.max(1.0 - r); est.1 = est.1.max(r - 1.0);
        let k = prep(b); nb += 1; lit += k.lits.len() as u64; ch += k.chunks as u64; maxch = maxch.max(k.chunks);
        let lk = lookups(&k); looks += lk.len() as u64; ones += lk.iter().filter(|x| x.one).count() as u64; slow += lk.iter().filter(|x| x.slow).count() as u64;
        // candidate A's register, lane by lane, against the list
        let mut p: Vec<u8> = (1..=32).collect();
        for x in &k.lits { let s = x.s.min(33);
            if s <= 32 { let hit: Vec<usize> = (0..32).filter(|&i| p[i] == s).collect(); assert_eq!(hit, vec![x.slot as usize]); }
            else { let e = p.iter().position(|&v| v == 32).unwrap(); assert_eq!(e, x.slot as usize); }
            let s = s.min(32); for v in p.iter_mut() { if *v == s { *v = 0; } if s > *v { *v += 1; } } assert_eq!(p[x.slot as usize], 1); }
        // candidate C: rooms over slots before each 64 literals
        let mut cur = [0u32; 256]; let mut end = [0u32; 256]; let mut c = 0u32; let mut i = 0;
        while i < k.lits.len() { let e = (i + 64).min(k.lits.len()); let t: u32 = k.lits[i..e].iter().filter(|x| thin(x)).map(|x| x.w).sum();
            let mut seen = [false; 256];
            for x in &k.lits[i..e] { let a = x.byte as usize; if !seen[a] { seen[a] = true; if cur[a] + t > end[a] { short += 1; cur[a] = c * 1024; end[a] = cur[a] + 1008; c += 1; } } if thin(x) { cur[a] += x.w; assert!(cur[a] <= end[a]); } }
            i = e; }
        ext += c as u64; maxch = maxch.max(c);
        for (_, _, a, b) in batches(&k) { dens.push(b - a); }
    }
    dens.sort();
    let n = nb as f64;
    println!("blocks {nb}: lookups {:.0} single {:.0} slow {:.0}; literals {:.0}; chunks {:.0}, with C {:.0} (most {maxch}); room short {:.0}; estimate of literals off by -{:.1}% +{:.1}%; literals a batch 1%/50%/99% {} {} {}", looks as f64 / n, ones as f64 / n, slow as f64 / n, lit as f64 / n, ch as f64 / n, ext as f64 / n, short as f64 / n, 100.0 * est.0, 100.0 * est.1, dens[dens.len() / 100], dens[dens.len() / 2], dens[dens.len() * 99 / 100]);
}

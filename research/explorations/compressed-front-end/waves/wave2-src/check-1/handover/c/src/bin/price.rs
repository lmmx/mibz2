use cfe_sim::{model, trace::{mem_ops, MemOp, Trace, MARK}};
use iced_x86::{Decoder, DecoderOptions, InstructionInfoFactory, Register};
use std::collections::HashMap;
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
const D: &str = "/tmp/cfe/wave2/check-1/handover/c/asm";
const SP: u64 = 0x7ffe_0001_0000;
const RECS: u64 = 0x7f10_0000_0010;
const TT0: u64 = 0x7f20_0000_0000;
#[allow(non_snake_case)]
fn tt() -> u64 { TT0 + std::env::var("OFF").map_or(0, |v| v.parse::<u64>().unwrap()) }
const DV: u64 = 0x7f30_0000_0010;
const BITS: u64 = 0x7f38_0000_0010;
const TILE: u64 = 0x7ffe_0002_0000;
const CNT: u64 = SP + 0x2000;
const PERM: u64 = 0x5555_1000_0000;
const OUTB: u64 = 0x7ffe_0004_0000;
struct Asm { t: Trace, at: HashMap<String, (u32, u32)>, ops: Vec<Vec<MemOp>> }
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
        Asm { t, at: m, ops }
    }
    /// every memory operand's address is given, in order
    fn run(&mut self, name: &str, a: &[u64]) {
        let (x, y) = self.at[name]; let mut k = 0;
        for i in x..y { self.t.ids.push(i); for m in &self.ops[i as usize] {
            let v = if m.base == Register::RIP { PERM + 0x4000 } else { let v = *a.get(k).unwrap_or_else(|| panic!("{name}: address {k}")); k += 1; v };
            self.t.addrs.push(v); } }
        assert_eq!(k, a.len(), "{name}");
    }
    fn mark(&mut self, id: u32) { self.t.ids.push(MARK | id); }
}
fn ga(i: u64) -> u64 { PERM + 32 * i }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let what = a[2].clone(); let blk: usize = a[3].parse().unwrap();
    let mut cfg = model::Config::default();
    for x in &a[4..] { let (k, v) = x.split_once('=').unwrap(); let v: u64 = v.parse().unwrap(); match k { "l3" => cfg.l3 = v, "l2" => cfg.l2 = v, "oracle" => cfg.oracle = v != 0, "fills" => cfg.fills = v as usize, _ => panic!() } }
    let d = std::fs::read(&a[1]).unwrap();
    let b = &bz::blocks(&d)[blk];
    let whole = bz::runs(b);
    let mut runs: Vec<(u8, u32)> = vec![];
    for &(c, w) in &whole { let mut l = w; while l > 0 { let x = l.min(127); runs.push((c, x)); l -= x; } }
    let n: usize = whole.iter().map(|r| r.1 as usize).sum();
    let mut s = Asm::load();
    for rep in 0..2u32 {
        s.mark(if rep == 1 { 1 } else { 9 });
        match what.as_str() {
            "F" => { let mut p = 0u64; for (i, &(c, w)) in runs.iter().enumerate() {
                let k = CNT + 4 * c as u64; s.run("F0", &[RECS + 2 * i as u64, k, k]);
                let e = p + w as u64; let mut q = p; loop { s.run("F1", &[tt() + 0x10 + 4 * q]); q += 8; if q >= e { break; } } s.run("F2", &[]); p = e; } }
            "S" => { // one store a run into an L1 tile, then 16 rows a step
                const R: usize = 2048; let mut i = 0; let mut p = 0usize; let mut done = 0usize; // rows written
                let mut head = vec![false; n + 1024]; { let mut q = 0; for &(_, w) in &runs { head[q] = true; q += w as usize; } }
                while i < runs.len() {
                    let lim = done + R;
                    while p < lim && i < runs.len() {
                        let mut v = vec![]; for k in 0..4 { let (c, w) = *runs.get(i + k).unwrap_or(&(0, 0)); let r = RECS + 2 * (i + k) as u64; let q = CNT + 4 * c as u64;
                            v.extend([r, r + 1, q, q, TILE + 4 * (p - done) as u64]); p += w as usize; }
                        s.run("S0", &v); s.run("S1", &[]); i += 4;
                    }
                    let half = (p - done) / 16 * 8;
                    let (h0, h1) = (TILE, TILE + 4 * half as u64); let (o0, o1) = (tt() + 4 * done as u64, tt() + 4 * (done + half) as u64);
                    s.run("S2", &[]);
                    let mut g = half as i64 / 8 - 1; loop { s.run("S3", &[TILE + 32 * g as u64]); let any = (0..8).any(|x| head[done + 8 * g as usize + x]); if any || g == 0 { break; } g -= 1; }
                    s.run("S4", &[TILE + 32 * g as u64]);
                    for g in 0..half / 8 { let o = 32 * g as u64;
                        let m = |at: usize| (0..8).map(|x| (head[at + x] as u64) << x).sum::<u64>();
                        let (m0, m1) = (m(done + 8 * g), m(done + half + 8 * g));
                        s.run("SG", &[h0 + o, h1 + o, ga(m0), ga(m1), h0 + o, h1 + o, h0 + o, h1 + o, o0 + o, o1 + o]); }
                    let e = TILE + 8 * half as u64; s.run("S5", &[e, e + 32, e, e + 32, TILE, TILE + 32, SP + 8]);
                    done += 2 * half;
                } }
            "R" => { let mut i = 0; while i < runs.len() { let mut v = vec![]; for k in 0..8 { let c = runs.get(i + k).map_or(0, |r| r.0) as u64; let q = DV + 4 * (i + k) as u64; v.extend([q, CNT + 4 * c, q]); } s.run("R0", &v); s.run("R1", &[]); i += 8; } }
            "Q" => { let mut i = 0; while i < whole.len() { let mut v = vec![]; for k in 0..4 { let c = |x: usize| whole.get(x).map_or(0, |r| r.0) as u64; let q = DV + 4 * (i + 2 * k) as u64; v.extend([q, q + 3, CNT + 8 * c(i + 2 * k), CNT + 0x800 + 8 * c(i + 2 * k + 1), q]); } s.run("Q0", &v); s.run("Q1", &[]); i += 8; } }
            "QG" => { let mut i = 0; while i < whole.len() { let mut v = vec![]; for k in 0..4 { let c = |x: usize| whole.get(x).map_or(0, |r| r.0) as u64; let q = tt() + 4 * (900_000 - whole.len() + i + 2 * k) as u64; v.extend([q, q + 3, CNT + 8 * c(i + 2 * k), CNT + 0x800 + 8 * c(i + 2 * k + 1), q]); } s.run("Q0", &v); s.run("Q1", &[]); i += 8; }
                let mut head = vec![0u64; n + 256]; { let mut q = 0; for &(_, w) in &whole { head[q] = 1; q += w as usize; } } let dv = tt() + 4 * (900_000 - whole.len()) as u64;
                let mut r = 0u64; let mut p = 0usize; while p < n { let mut v = vec![]; for k in 0..4 { let m: u64 = (0..8).map(|x| head[p + 1 + 8 * k + x] << x).sum(); v.extend([BITS + (p / 8 + k) as u64, ga(m), dv + 4 * r, tt() + 4 * (p + 8 * k) as u64]); r += m.count_ones() as u64; } s.run("G0", &v); s.run("G1", &[]); p += 32; } }
            "QC" => { // relocate 1,024 values, then expand the rows they cover
                let base = tt() + 4 * (900_000 - whole.len()) as u64; let c = |x: usize| whole.get(x).map_or(0, |r| r.0) as u64;
                let mut head = vec![0u64; n + 256]; { let mut q = 0; for &(_, w) in &whole { head[q] = 1; q += w as usize; } }
                let (mut i, mut r, mut p) = (0usize, 0u64, 0usize);
                while p < n {
                    let to = i + 1024; while i < to && i < whole.len() + 8 { let mut v = vec![]; for k in 0..4 { let q = base + 4 * (i + 2 * k) as u64; v.extend([q, q + 3, CNT + 8 * c(i + 2 * k), CNT + 0x800 + 8 * c(i + 2 * k + 1), q]); } s.run("Q0", &v); s.run("Q1", &[]); i += 8; }
                    while p < n && r as usize + 40 <= i.max(if i >= whole.len() { usize::MAX } else { 0 }) { let mut v = vec![]; for k in 0..4 { let m: u64 = (0..8).map(|x| head[p + 1 + 8 * k + x] << x).sum(); v.extend([BITS + (p / 8 + k) as u64, ga(m), base + 4 * r, tt() + 4 * (p + 8 * k) as u64]); r += m.count_ones() as u64; } s.run("G0", &v); s.run("G1", &[]); p += 32; }
                } }
            "CV" => { // R1's entries and widths of a window -> offsets in the table's top and marks, then bits
                let base = tt() + 4 * (900_000 - whole.len()) as u64; let (e, wb, pf) = (SP + 0x3000, SP + 0x3400, SP + 0x3500);
                let mut p = 0u64; let mut fl = 0u64;
                for (z, ws) in whole.chunks(64).enumerate() {
                    for g in 0..8u64 { s.run("C0", &[wb + 8 * g + 64 * (z as u64 % 32) , pf + 32 * g, e + 32 * g + 256 * (z as u64 % 2), base + 256 * z as u64 + 32 * g]); }
                    s.run("C1", &[]);
                    for h in ws.chunks(8) { let mut v = vec![]; for k in 0..8 { v.extend([pf + 4 * k, TILE + (p % 16384)]); p += h.get(k as usize).map_or(0, |x| x.1 as u64); } s.run("C2", &v); s.run("C3", &[]); }
                    if p - fl >= 8192 { while p - fl >= 32 { let o = TILE + fl % 16384; s.run("B0", &[o, o, BITS + fl / 8]); fl += 32; } } } }
            "G" => { let mut head = vec![0u64; n + 256]; { let mut q = 0; for &(_, w) in &whole { head[q] = 1; q += w as usize; } }
                let mut r = 0u64; let mut p = 0usize; while p < n { let mut v = vec![]; for k in 0..4 { let m: u64 = (0..8).map(|x| head[p + 1 + 8 * k + x] << x).sum(); v.extend([BITS + (p / 8 + k) as u64, ga(m), DV + 4 * r, tt() + 4 * (p + 8 * k) as u64]); r += m.count_ones() as u64; } s.run("G0", &v); s.run("G1", &[]); p += 32; } }
            "E0" => for (i, &(c, _)) in whole.iter().enumerate() { let k = CNT + 4 * c as u64; let o = RECS + 2 * i as u64; s.run("E0", &[o, o + 1, k, k][..s.ops_of("E0")].to_vec().as_slice()); },
            "E1" => { let mut p = 0u64; for (i, &(c, w)) in whole.iter().enumerate() { let k = CNT + 4 * c as u64; s.run("E1", &[k, k, DV + 4 * i as u64, TILE + (p % 8192)]); p += w as u64; } }
            "B" => { let mut p = 0u64; while p < n as u64 { let o = TILE + p % 8192; s.run("B0", &[o, o, BITS + p / 8]); p += 32; } }
            "W" | "V" => { // the walk itself, 32 lanes from spread places of the text's order
                let mut t = vec![0u32; n]; let mut c0 = [0u32; 256]; for &(c, w) in &whole { c0[c as usize] += w; } let mut x = 0; for c in c0.iter_mut() { let y = *c; *c = x; x += y; }
                let mut run_of = vec![0u32; n]; let mut q = 0; for (i, &(c, w)) in whole.iter().enumerate() { for _ in 0..w { t[q] = c0[c as usize]; run_of[q] = i as u32; c0[c as usize] += 1; q += 1; } }
                let mut order = Vec::with_capacity(n); let mut r = b.orig_ptr; for _ in 0..n { order.push(r); r = t[r as usize]; }
                let l = 32; let st = 40_000usize / 1; let gap = n / l; let steps = st.min(gap - 1) / 2; let off = rep as usize * steps;
                for j in 0..steps { 
                    if what == "W" { for k in 0..l { let r = order[k * gap + off + j] as u64; let r2 = order[k * gap + off + j + 1] as u64; let y = SP + 0x40 + 4 * k as u64; s.run("W0", &[y, tt() + 0x10 + 4 * r, OUTB + 256 * k as u64 + (j % 256) as u64, y, tt() + 0x10 + 4 * r2]); } s.run("W1", &[]); }
                    else { for k in 0..l { let r = order[k * gap + off + j] as usize; let y = SP + 0x40 + 4 * k as u64; let bb = BITS + 16 * (r as u64 / 64); s.run("V0", &[y, bb, bb + 8, y + 0x100, DV + 4 * run_of[r] as u64]); }
                        for k in 0..l { let r = order[k * gap + off + j] as usize; let r2 = order[k * gap + off + j + 1] as u64; let y = SP + 0x40 + 4 * k as u64; s.run("V1", &[y + 0x100, DV + 4 * run_of[r] as u64, y, OUTB + 256 * k as u64 + (j % 256) as u64, y, BITS + 16 * (r2 / 64)]); } s.run("V2", &[]); }
                }
                if rep == 1 { eprintln!("bytes {}", steps * l); }
            }
            _ => panic!(),
        }
    }
    s.mark(0);
    let r = model::run(&s.t, &cfg);
    if !r.unknown.is_empty() { println!("unknown {:?}", r.unknown); }
    let t = &r.regions[&1];
    println!("{what} runs {} whole {} n {n}: cycles {} slots {} insts {} missed {} | per run {:.2} per 8 rows {:.2} per row {:.3}", runs.len(), whole.len(), t.cycles, t.slots, t.insts, t.missed, t.cycles as f64 / runs.len() as f64, t.cycles as f64 / (n as f64 / 8.0), t.cycles as f64 / n as f64);
}
impl Asm { fn ops_of(&self, n: &str) -> usize { let (x, y) = self.at[n]; (x..y).map(|i| self.ops[i as usize].len()).sum() } }

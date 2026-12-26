//! Prices the traced-window front in the repository's core model. The lists are never executed: the algorithm is worked
//! out on arrays, and which list runs, with which addresses, is written down.
use cfe_sim::{model, trace::{mem_ops, Trace, MARK, MemOp}};
use iced_x86::{Decoder, DecoderOptions, InstructionInfoFactory, Register};
use std::collections::HashMap;
#[path = "/home/user/mibz2/research/explorations/compressed-front-end/cfe/src/bz.rs"]
#[allow(dead_code)]
mod bz;
const D: &str = env!("CARGO_MANIFEST_DIR");
const SP: u64 = 0x7ffe_0001_0000;
const SYMS: u64 = 0x7f10_0000_0000;
const REC: u64 = 0x7f20_0000_0010;
const T: u64 = 0x5555_0000_0000; // 3 tables of 2 KiB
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
    fn run(&mut self, name: &str, a: &[u64]) {
        let (x, y) = *self.at.get(name).unwrap_or_else(|| panic!("no list {name}"));
        let mut k = 0;
        for i in x..y {
            self.t.ids.push(i);
            for m in &self.ops[i as usize] {
                let v = if m.base == Register::RSP && m.index == Register::None { SP + (m.disp & 0xffff_ffff) }
                    else { let v = *a.get(k).unwrap_or_else(|| panic!("{name}: address {k} missing")); k += 1; v };
                self.t.addrs.push(v);
            }
        }
        assert_eq!(k, a.len(), "{name}: {} given, {k} used", a.len());
    }
    fn mark(&mut self, id: u32) { self.t.ids.push(MARK | id); }
}
struct Fr(HashMap<String, u64>);
impl Fr { fn g(&self, n: &str) -> u64 { SP + self.0[n] } }
fn frame() -> Fr { let s = std::fs::read_to_string(format!("{D}/frame.json")).unwrap(); Fr(s.trim_matches(|c| c == '{' || c == '}').split(',').map(|kv| { let (k, v) = kv.split_once(':').unwrap(); (k.trim().trim_matches('"').to_string(), v.trim().parse().unwrap()) }).collect()) }

struct X1<'a> { o: u32, k: usize, w0: u64, eb: u64, eo: u64, kb: u64, cl: usize, la: usize, m: usize, out: usize, fused: bool, v3: u32, rects: &'a [(u64, u64)] }
#[allow(clippy::too_many_arguments)]
fn x1(a: &mut Asm, f: &Fr, z: X1, c: &[usize], w: &[u64], x: &mut [u8], dead: &mut [bool], rows: &mut u64, tab: &dyn Fn(u64, usize) -> u64) {
    let tt = 0x7f80_0000_0040u64; let (k, w0) = (z.k, z.w0);
    let mut v: Vec<u64> = (0..4).map(|j| w0 + 16 * j).collect(); v.push(f.g("EX")); a.run("WV", &v);
    for i in 0..64 { if w[z.out + i] > 127 { a.run("WP", &[f.g("EX"), f.g("EX") + 8, f.g("WQ") + 4 * i as u64, f.g("WS") + 4 * i as u64, f.g("EX") + 12]); } }
    let (t, s) = if k < 28 { z.rects[k] } else { (7, 0) };
    if z.fused { let v = f.g("V") + 256 * t as u64; a.run("FL", &(0..14).map(|j| v + 32 * (j % 8)).collect::<Vec<_>>()); }
    let mut outs = [0u64; 64]; let mut ad = vec![];
    for i in 0..64usize { let y = x[c[i]]; x[z.la + i] = y; assert!(!dead[c[i]]); dead[c[i]] = true; let q = i as u64 + 64 * k as u64; let o = tt + 4 * *rows; outs[i] = o;
        if i % 8 == 0 { ad.push(f.g("OL") + i as u64); }
        ad.extend([f.g("CODE") + q * z.cl as u64, z.eb + 4 * c[i] as u64, z.kb + c[i] as u64, o, f.g("WS") + 4 * i as u64, f.g("WQ") + 4 * i as u64, z.eb + 4 * (z.la + i) as u64]);
        *rows += w[z.out + i];
        if z.fused && i % 8 == 0 { ad.push(f.g("TR") + 256 * s as u64 + 224 - 4 * i as u64); }
        if i % 8 == 7 { a.run(&format!("{}{}", if z.fused { "XF" } else { "XG" }, z.cl), &ad); ad.clear(); } }
    if z.fused { let v = f.g("V"); a.run("FS", &(0..8).map(|j| v + 32 * j).collect::<Vec<_>>()); }
    a.mark(z.o + 5);
    let long: Vec<usize> = (0..64).filter(|&i| z.out + i < z.m && w[z.out + i] > 8).collect();
    a.run("H0", &[w0, w0 + 32]); let g = if z.v3 == 4 { "H" } else { "I" };
    for &i in &long { let o = outs[i]; let wi = w[z.out + i]; let mut v = vec![SP + 0x900 + (i as u64 / 8) * 8, w0 + (i as u64 & !7), SP + 0x600 + 4 * i as u64, o]; if g == "I" { v.push(o + 4 * (wi - 8).min(8)); } v.push(o + 4 * wi - 32); a.run(&format!("{g}1"), &v);
        let lim = if g == "H" { 16 } else { 24 };
        if wi > lim { a.run(&format!("{g}3"), &[]); let mut at = lim - 8; while wi - at > 8 { a.run(&format!("{g}4"), &[o + 4 * at]); at += 8; } a.run(&format!("{g}5"), &[]); } a.run(&format!("{g}2"), &[]); }
    a.mark(z.o + 6);
    let tot = z.la + 64; let mut op = 0usize; let mut j = 0;
    while j < tot { let two = j + 32 <= tot; let mut ad = vec![z.kb + j as u64];
        for h in 0..if two { 4 } else { 2 } { let zz = j + 8 * h; let mm = (0..8).filter(|&q| dead[zz + q]).map(|q| 1usize << q).sum::<usize>(); ad.extend([T + 0x1800 + 4 * mm as u64, z.eb + 4 * zz as u64, z.eo + 4 * op as u64, tab(2, mm)]); op += 8 - mm.count_ones() as usize; }
        a.run(if two { "Q32" } else { "Q16" }, &ad); j += if two { 32 } else { 16 }; }
    assert_eq!(op, z.la);
}
fn block(a: &mut Asm, f: &Fr, b: &bz::Block, o: u32, cv: &str, fused: bool, v2: bool, v3: u32) -> (usize, usize) {
    let n = b.syms.len(); let la0 = b.seq.len(); let la = la0.div_ceil(16) * 16;
    let cl = if la <= 192 { 1 } else { 2 };
    // dense arrays: rank, width, place in the symbols, digits
    let i0 = b.syms.iter().take_while(|&&s| s < 2).count();
    let (mut r, mut w, mut dg) = (vec![], vec![], vec![0u8; n]);
    let mut i = i0;
    while i < n { r.push((b.syms[i] - 1) as u8); let (mut x, mut j) = (1u64, 0); while i + 1 + j < n && b.syms[i + 1 + j] < 2 { x += (1 + b.syms[i + 1 + j] as u64) << j; j += 1; } dg[i] = j.min(30) as u8; w.push(x); i += 1 + j; }
    let m = r.len();
    if v3 == 3 { for i in 0..m { if w[i] > 16 { w[i] = 0; } } for d in dg.iter_mut() { *d = 0; } } let long: Vec<usize> = (0..m).filter(|&i| w[i] > 127).collect(); let mut qc = vec![(0u64, 0u64); 256]; let mut chunks = 0u64; let mut shorts = 0u64; let mut nl = 0;
    let mut x = vec![0u8; la + 64]; for p in 0..la0 { x[la - 1 - p] = b.seq[p]; }
    let batches = m.div_ceil(2048); r.resize(batches * 2048, 0); w.resize(batches * 2048, 0);
    let codes = |k: usize| -> Vec<usize> { // of one window
        let q = &r[64 * k..64 * k + 64]; let mut v = vec![];
        for i in 0..64 { let mut p = q[i] as i32; for u in (0..i).rev() { if p <= q[u] as i32 { p -= 1; } } v.push((la as i32 - 1 - p) as usize); } v };
    let tab = |k: u64, m: usize| T + 2048 * k + 8 * m as u64;
    let mut rows = b.syms[..i0].iter().enumerate().map(|(k, &s)| (1 + s as u64) << k).sum::<u64>();
    let (mut sy, mut fill) = (0usize, 0usize); let mut rec = REC; let mut out = 0usize; let mut pend = 0usize; let mut turn = 0usize; let mut last: Option<(u64, u64, u64)> = None;
    // the trace's rectangles in order, for the fused form
    let mut rects = vec![]; for t in 0..8 { for s in (0..t).rev() { rects.push((t, s)); } }
    let trace = |a: &mut Asm, tri: bool| {
        for t in 0..8u64 {
            let (tr, v) = (f.g("TR") + 256 * t, f.g("V") + 256 * t);
            if cl == 1 { a.run("T1L", &(0..8).map(|k| tr + 32 * k).collect::<Vec<_>>()); }
            else { a.run("T2L", &(0..8).flat_map(|k| [tr + 32 * k, tr + 32 * k]).collect::<Vec<_>>()); }
            a.run(&format!("T{cl}T"), &(0..7).rev().map(|u| tr + 32 * u).collect::<Vec<_>>());
            if !tri { for s in (0..t).rev() { a.run(&format!("T{cl}R"), &(0..8).rev().map(|u| f.g("TR") + 256 * s + 32 * u).collect::<Vec<_>>()); } }
            a.run(&format!("T{cl}S"), &(0..8).map(|k| v + 32 * k).collect::<Vec<_>>());
        }
    };
    while out < m {
        let (rb, wb) = if fused && pend % 2 == 1 { (f.g("R2_"), f.g("W82")) } else { (f.g("R"), f.g("W8")) };
        // ---- structure until a batch's literals are there
        a.mark(o + 1);
        while fill < 2048 && sy < n {
            let e = (sy + 1024).min(n); let nv = (e - sy).div_ceil(32);
            a.run("SC", &[]);
            for v in 0..nv as u64 { let p = SYMS + sy as u64 + 32 * v; a.run("S1", &[p, p + 1, f.g("Q") + 32 * v, f.g("MK") + 4 * v]); }
            for v in 0..nv as u64 {
                let s0 = sy + 32 * v as usize; let p = SYMS + s0 as u64; let q = f.g("Q") + 32 * v; let wr = f.g("WR") + 32 * v; let mk = f.g("MK") + 4 * v;
                a.run(if v2 { "S3" } else { "S2" }, &[q + 1, q + 3, q + 5, wr]);
                let hit = (s0..(s0 + 32).min(n)).filter(|&j| dg[j] >= 6).count();
                for h in 0..hit.min(1) { let _ = h; a.run(if v2 { "S3X" } else { "S2X" }, &[p, mk, f.g("EX"), f.g("EX") + 8]); a.run(if v2 { "S3Y" } else { "S2Y" }, &[]); }
                let mut ad = vec![];
                let bt = |g: usize| -> usize { (0..8).filter(|&j| s0 + 8 * g + j < n && b.syms[s0 + 8 * g + j] >= 2).map(|j| 1 << j).sum() };
                if v2 { for g in 0..2usize { let (b0, b1) = (bt(2 * g), bt(2 * g + 1)); let z = 16 * g as u64;
                    ad.extend([mk + 2 * g as u64, mk + 2 * g as u64 + 1, tab(0, b0), tab(1, b1), p + z, wr + z, rb + fill as u64, wb + fill as u64, tab(2, b0)]); fill += b0.count_ones() as usize;
                    ad.extend([rb + fill as u64, wb + fill as u64, tab(2, b1)]); fill += b1.count_ones() as usize; }
                    a.run("S3B", &ad); continue; }
                for g in 0..4usize { let bits: usize = (0..8).filter(|&j| s0 + 8 * g + j < n && b.syms[s0 + 8 * g + j] >= 2).map(|j| 1 << j).sum(); let g8 = 8 * g as u64;
                    ad.extend([mk + g as u64, p + g8, wr + g8, tab(0, bits), rb + fill as u64, wb + fill as u64, tab(2, bits)]);
                    fill += bits.count_ones() as usize; }
                a.run("S2B", &ad);
            }
            sy = e;
        }
        let n255 = r[out..out + 2048].iter().filter(|&&x| x == 255).count();
        for k in 0..n255 as u64 { a.run("P255", &[SYMS + 0x100_0000 + 4 * k, SP + 0x4000, SP + 0x4000, SP + 0x1800]); }
        if v3 > 0 { for k in 0..32u64 { a.run("SU", &[wb + 64 * k, wb + 64 * k + 32]); } }
        // ---- places
        a.mark(o + 2);
        for c in 0..4u64 { let mut ad = vec![];
            for h in [1u64, 0] { for k in 0..8 { let z = rb + 64 * (k + 8 * h) + 16 * c; ad.extend([z, z + 1024]); } }
            let z = f.g("TR") + 512 * c; for k in 0..8 { ad.extend([z + 64 * k, z + 64 * k + 32]); }
            a.run("TI", &ad); }
        a.mark(o + 3);
        trace(a, fused);
        a.mark(o + 2);
        let zz = if cl == 1 { "CODE" } else { "Z" };
        for c in 0..4u64 { let mut ad = vec![]; let y = f.g("V") + 512 * c;
            for h in [1u64, 0] { for k in 0..8 { ad.push(y + 32 * (k + 8 * h)); }
                if h == 0 { for k in 0..8 { let z = f.g(zz) + 128 * k + 16 * c; ad.extend([z, z + 1024, z + 64, z + 1024 + 64]); } } }
            a.run("TO", &ad); }
        if cl == 2 { for k in 0..32u64 { a.run("WD", &(0..4).flat_map(|j| [rb + 64 * k + 16 * j, f.g("Z") + 64 * k + 16 * j, f.g("CODE") + 128 * k + 32 * j]).collect::<Vec<_>>()); } }
        // ---- windows
        for k in 0..32usize { if out >= m { break; }
            a.mark(o + 4); let xb = if v2 && turn == 1 { f.g("X2") } else { f.g("X") }; let xo = if v2 && turn == 0 { f.g("X2") } else { f.g("X") }; let mb = xb + f.g("M") - f.g("X"); turn ^= 1;
            let c = codes(out / 64); let mut dead = vec![false; la + 64];
            let w0 = wb + 64 * k as u64;
            if v3 > 0 {
                let (eb, eo) = if turn == 1 { (f.g("E0"), f.g("E1")) } else { (f.g("E1"), f.g("E0")) }; let (kb, _) = if turn == 1 { (f.g("K0"), 0) } else { (f.g("K1"), 0) };
                if v3 >= 4 { x1(a, f, X1 { o, k, w0, eb, eo, kb, cl, la, m, out, fused, v3, rects: &rects }, &c, &w, &mut x, &mut dead, &mut rows, &tab); 
                    let keep: Vec<u8> = (0..la + 64).filter(|&i| !dead[i]).map(|i| x[i]).collect(); x[..la].copy_from_slice(&keep); a.run("WN3", &[]); out += 64; continue; }
                a.run("WS", &(0..4).map(|j| w0 + 16 * j).collect::<Vec<_>>());
                if v3 == 3 { // room for the window's rows in every byte's chunk
                    let tw: u64 = w[out..out + 64].iter().sum(); a.run("RM", &[w0, w0 + 32]); for j in 0..(la as u64).div_ceil(8) { a.run("RM1", &[eb + 32 * j]); } a.run("RM2", &[]);
                    let mut nx = 0;
                    for z in 0..la { let y = x[z] as usize;
                        if (qc[y].1 == 0 || qc[y].0 + tw > qc[y].1) && z >= la - la0 {
                            a.run("RMX", &[]); a.run("RMY", &[eb + 4 * z as u64, SP + 0x7000 + 4 * chunks, SP + 0x7800 + 4 * chunks, eb + 4 * z as u64, eb + 4 * z as u64 / 32 * 32]);
                            qc[y] = (chunks * 1024, chunks * 1024 + 1008); chunks += 1; nx += 1; } }
                    if nx > 0 { a.run("RMZ", &[]); shorts += nx; } }
                let per = if fused { 8 } else { 16 }; let mut ad = vec![]; let (t, s) = if k < 28 { rects[k] } else { (7, 0) };
                if fused { let v = f.g("V") + 256 * t; a.run("FL", &(0..16).map(|j| v + 32 * (j % 8)).take(14).collect::<Vec<_>>()); }
                for i in 0..64usize { let y = x[c[i]]; x[la + i] = y; assert!(!dead[c[i]]); dead[c[i]] = true; let q = i as u64 + 64 * k as u64;
                    if v3 == 3 { let u = qc[y as usize].0; qc[y as usize].0 += w[out + i]; ad.extend([f.g("CODE") + q, eb + 4 * c[i] as u64, 0x7f90_0000_0000 + 2 * u, f.g("WS") + 4 * i as u64, f.g("WS") + 4 * i as u64, kb + c[i] as u64, eb + 4 * (la + i) as u64]); if fused && i % 8 == 0 { ad.push(f.g("TR") + 256 * s + 224 - 4 * i as u64); } if i % per == per - 1 { a.run(if fused { "HG" } else { "HP" }, &ad); ad.clear(); } continue; }
                    ad.extend([f.g("CODE") + q * cl as u64, eb + 4 * c[i] as u64, f.g("WS") + 4 * i as u64, kb + c[i] as u64, eb + 4 * (la + i) as u64]);
                    if fused && i % 8 == 0 { ad.push(f.g("TR") + 256 * s + 224 - 4 * i as u64); }
                    if i % per == per - 1 { a.run(&format!("{}{cl}", if fused { "G" } else { "D" }), &ad); ad.clear(); } }
                if fused { let v = f.g("V"); a.run("FS", &(0..8).map(|j| v + 32 * j).collect::<Vec<_>>()); }
                a.mark(o + 5);
                let l0 = eb + 4 * la as u64;
                let copy = |l: u64, w: u64, r: u64| -> Vec<u64> { if v3 != 2 { (0..8u64).flat_map(|j| [l + 32 * j, r + 32 * j]).collect() } else { (0..2u64).flat_map(|h| [l + 128 * h, l + 128 * h + 32, l + 128 * h + 64, l + 128 * h + 96, w + 32 * h, r + 64 * h, r + 64 * h + 32]).collect() } };
                let sz = if v3 != 2 { 4u64 } else { 2 };
                let mut v = if let Some((l, w, r)) = last { copy(l, w, r) } else { copy(l0, w0, rec) }; last = Some((l0, w0, rec)); v.push(f.g("EX")); a.run(if v3 != 2 { "RC" } else { "RR" }, &v); rec += 64 * sz;
                while nl < long.len() && long[nl] < out + 64 { let i = long[nl]; nl += 1; let p = 4 * (i - out) as u64;
                    a.run("RLX", &[f.g("EX"), l0 + p, f.g("EX") + 8]); let pieces = (w[i] - 1) / 127; let at = rec - 64 * sz + sz * (i - out) as u64;
                    for z in 0..pieces.div_ceil(8) { a.run("RCP", &[at + 32 * z]); }
                    let nr = at + sz * pieces + sz; let mut v = vec![l0 + p]; v.extend((0..8u64).flat_map(|j| [l0 + 32 * j, nr + 32 * j])); v.push(f.g("EX")); a.run("RCQ", &v); rec += sz * pieces; }
                a.run(if v3 != 2 { "RC2" } else { "RR2" }, &[]);
                a.mark(o + 6);
                let tot = la + 64; let mut op = 0usize; let mut j = 0;
                while j < tot { let two = j + 32 <= tot; let mut ad = vec![kb + j as u64];
                    for h in 0..if two { 4 } else { 2 } { let z = j + 8 * h; let mm = (0..8).filter(|&q| dead[z + q]).map(|q| 1usize << q).sum::<usize>(); ad.extend([T + 0x1800 + 4 * mm as u64, eb + 4 * z as u64, eo + 4 * op as u64, tab(2, mm)]); op += 8 - mm.count_ones() as usize; }
                    a.run(if two { "Q32" } else { "Q16" }, &ad); j += if two { 32 } else { 16 }; }
                assert_eq!(op, la);
                let keep: Vec<u8> = (0..tot).filter(|&i| !dead[i]).map(|i| x[i]).collect(); x[..la].copy_from_slice(&keep);
                a.run("WN3", &[]); out += 64; continue;
            }
            if cv == "b" { a.run("W4", &(0..8).map(|j| w0 + 8 * j).collect::<Vec<_>>()); }
            let mut ad = vec![]; let per = if fused { 8 } else { 16 };
            if fused { let (t, _) = if k < 28 { rects[k] } else { (7, 0) }; let v = f.g("V") + 256 * t; a.run("FL", &(0..16).map(|j| v + 32 * (j % 8)).take(14).collect::<Vec<_>>()); }
            for i in 0..64 {
                let y = x[c[i]]; x[la + i] = y; assert!(!dead[c[i]]); dead[c[i]] = true;
                let q = i as u64 + 64 * k as u64; let cn = f.g("CNT") + 4 * y as u64;
                ad.extend([f.g("CODE") + q * cl as u64, xb + c[i] as u64, mb + c[i] as u64, xb + (la + i) as u64]);
                if fused && i % 8 == 0 { let (_, s) = if k < 28 { rects[k] } else { (7, 0) }; ad.push(f.g("TR") + 256 * s + 224 - 4 * i as u64); }
                if cv == "a" { ad.extend([w0 + i as u64, cn]); } else { ad.extend([cn, f.g("W32") + 4 * i as u64, cn]); }
                if i % per == per - 1 { a.run(&format!("{}{cl}{cv}", if fused { "F" } else { "C" }), &ad); ad.clear(); }
            }
            if fused { let v = f.g("V") + 0; a.run("FS", &(0..8).map(|j| v + 32 * j).collect::<Vec<_>>()); }
            a.mark(o + 5);
            let l0 = xb + la as u64;
            let recad = |rec: u64| (0..2u64).flat_map(|h| [l0 + 32 * h, w0 + 32 * h, rec + 64 * h, rec + 64 * h + 32]).collect::<Vec<_>>();
            let mut v = recad(rec); if v2 { if let Some((l, w, r)) = last { v = (0..2u64).flat_map(|h| [l + 32 * h, w + 32 * h, r + 64 * h, r + 64 * h + 32]).collect(); } last = Some((l0, w0, rec)); } v.push(f.g("EX")); a.run("REC", &v); rec += 128;
            while nl < long.len() && long[nl] < out + 64 {
                let i = long[nl]; let y = x[la + i - out] as u64; nl += 1;
                a.run("RECX", &[f.g("EX"), l0 + (i - out) as u64, f.g("EX") + 8, f.g("CNT") + 4 * y]);
                let pieces = (w[i] - 1) / 127; let at = rec - 128 + 2 * (i - out) as u64; let _ = y;
                for z in 0..pieces.div_ceil(16) { a.run("RECP", &[at + 32 * z]); }
                let nr = at + 2 * pieces + 2; let mut v = recad(nr); v.extend([nr, f.g("EX")]); a.run("RECQ", &v); rec += 2 * pieces;
            }
            a.run("REC2", &[]);
            // the list
            a.mark(o + 6);
            let tot = la + 64; let mut op = 0usize; let mut j = 0;
            let mk = |g: usize| (0..8).filter(|&z| dead[8 * g + z]).map(|z| 1usize << z).sum::<usize>();
            while j < tot {
                let two = j + 32 <= tot; let xj = xb + j as u64; let mj = mb + j as u64; let mut ad = if v2 { vec![mj] } else { vec![mj, mj] };
                for h in 0..if two { 2 } else { 1 } { let (m0, m1) = (mk(j / 8 + 2 * h), mk(j / 8 + 2 * h + 1)); let (p0, p1) = (8 - m0.count_ones() as usize, 8 - m1.count_ones() as usize);
                    ad.extend([tab(0, m0), tab(1, m1), xj + 16 * h as u64, xo + op as u64, tab(2, m0), xo + (op + p0) as u64, tab(2, m1)]); op += p0 + p1; }
                a.run(match (v2, two) { (false, true) => "B32", (false, false) => "B16", (true, true) => "N32", _ => "N16" }, &ad); j += if two { 32 } else { 16 };
            }
            assert_eq!(op, la);
            let keep: Vec<u8> = (0..tot).filter(|&i| !dead[i]).map(|i| x[i]).collect(); x[..la].copy_from_slice(&keep);
            a.run("WN", &[]);
            out += 64;
        }
        a.mark(o + 7);
        a.run("BT", &[]);
        let left = fill.saturating_sub(2048); for z in 0..left.div_ceil(32) as u64 { let (p, q) = (rb + 2048 + 32 * z, rb + 32 * z); a.run("MV", &[p, p + 3136, q, q + 3136]); }
        fill = left; pend += 1;
    }
    let _ = pend; a.mark(0); if v3 == 3 { println!("chunks {chunks} short {shorts}"); }
    (m, cl)
}
fn main() {
    let mut c = model::Config::default(); let mut show = 0; let mut file = String::from("cargo"); let mut bs = vec![10usize, 11]; let mut cv = "a".to_string(); let mut fused = false; let mut v2 = false; let mut v3 = 0u32; let mut fill = 0u32; let mut add = [0u64; 3]; let _ = &mut add;
    for x in std::env::args().skip(1) { let (k, v) = x.split_once('=').unwrap(); match k { "f" => file = v.into(), "b" => bs = v.split(',').map(|x| x.parse().unwrap()).collect(), "cv" => cv = v.into(), "fused" => fused = v == "1", "v2" => v2 = v == "1", "v3" => v3 = v.parse().unwrap(), "fill" => fill = v.parse().unwrap(), "oracle" => c.oracle = v == "1", "l3" => c.l3 = v.parse().unwrap(), "fills" => c.fills = v.parse().unwrap(), "bind" => c.bind = v == "1", "flat" => c.flat = v == "1", "annotate" => show = v.parse().unwrap(), "first" => { c.way = false; c.bind = false; } _ => panic!() } }
    let d = std::fs::read(if file == "wikidata" { "/home/user/mibz2/corpora/wikidata.bz2".to_string() } else { format!("/home/user/mibz2/corpora/other/{file}.bz2") }).unwrap();
    let all = bz::blocks(&d); let f = frame(); let mut a = Asm::load();
    let nb = bs.len(); let mut lits = 0; let mut note = String::new();
    for (i, &bi) in bs.iter().enumerate() {
        for x in 0..(1u64 << 19) / 64 { a.run("BBX", &[]); let l = a.t.addrs.len(); a.t.addrs[l - 1] = 0x7f60_0000_0000 + 64 * x; a.t.addrs[l - 2] = 0x7f60_0000_0000 + 64 * x; }
        let sn = all[bi].syms.len() as u64;
        for x in 0..sn / 64 { a.run("BBX", &[]); let l = a.t.addrs.len(); a.t.addrs[l - 1] = SYMS + 64 * x; a.t.addrs[l - 2] = SYMS + 64 * x; }
        let o = if i + 1 == nb { 100 } else { 200 };
        let (m, cl) = block(&mut a, &f, &all[bi], o, &cv, fused, v2 || v3 > 0, v3); lits = m;
        note += &format!(" block {bi}: symbols {} literals {m} classes {cl} alphabet {};", all[bi].syms.len(), all[bi].seq.len());
    }
    if fill > 0 { a.t.ids.clear(); a.t.addrs.clear(); note.clear();
        for (i, &bi) in bs.iter().enumerate() { let b = &all[bi]; let n = b.syms.len(); let mut recs: Vec<(u8, u64)> = vec![]; let mut list = b.seq.clone(); let mut j = 0; let mut cur = list[0]; let mut open = 0u64;
            while j < n { if b.syms[j] >= 2 { let mut q = open; while q > 0 { let z = q.min(127); recs.push((cur, z)); q -= z; } let c = list.remove(b.syms[j] as usize - 1); list.insert(0, c); cur = c; open = 1; j += 1; let mut k = 0; while j < n && b.syms[j] < 2 { open += (1 + b.syms[j] as u64) << k; k += 1; j += 1; } } else { let mut k = 0; while j < n && b.syms[j] < 2 { open += (1 + b.syms[j] as u64) << k; k += 1; j += 1; } } }
            let mut q = open; while q > 0 { let z = q.min(127); recs.push((cur, z)); q -= z; }
            lits = recs.len(); let rows: u64 = recs.iter().map(|x| x.1).sum(); note += &format!(" block {bi}: records {} rows {rows}, over 8 {:.1}%, over 16 {:.1}%;", recs.len(), 100.0 * recs.iter().filter(|x| x.1 > 8).count() as f64 / lits as f64, 100.0 * recs.iter().filter(|x| x.1 > 16).count() as f64 / lits as f64);
            for x in 0..(1u64 << 19) / 64 { a.run("BBX", &[]); let l = a.t.addrs.len(); a.t.addrs[l - 1] = 0x7f60_0000_0000 + 64 * x; a.t.addrs[l - 2] = 0x7f60_0000_0000 + 64 * x; }
            a.mark(if i + 1 == bs.len() { 108 } else { 208 });
            let pt = 0x7f80_0000_0040u64; let cn = SP + 0x1000; let nr = recs.len() as u64;
            if fill == 1 { let mut at = 0u64; for (z, r) in recs.iter().enumerate() { let q = cn + 4 * r.0 as u64; a.run("FO", &[REC + 2 * z as u64, q, q]); let mut k = 0; while k < r.1 { a.run("FO1", &[pt + 4 * (at + k)]); k += 8; } a.run("FO2", &[]); at += r.1; } }
            else if fill == 6 { let mut at = 0u64; for (z, r) in recs.iter().enumerate() { let q = cn + 4 * r.0 as u64; a.run("FW", &[REC + 2 * z as u64, q, q, pt + 4 * at, pt + 4 * at + 32]); if r.1 > 16 { a.run("FWX", &[]); let mut k = 16; while k < r.1 { a.run("FWY", &[pt + 4 * (at + k)]); k += 8; } a.run("FWZ", &[]); } a.run("FW2", &[]); at += r.1; } }
            else if fill >= 4 { let wide = if fill == 4 { 8u64 } else { 16 }; let p = format!("M{wide}_"); let mut at = 0; let wb = REC + 0x100_0000;
                for z in 0..nr { let r = recs[z as usize]; let l = z % 4;
                    let mut ad = vec![wb + z, REC + 4 * z, REC + 4 * z, cn + 4 * r.0 as u64, pt + 4 * at]; if wide == 16 { ad.push(pt + 4 * at + 32); }
                    a.run(&format!("{p}{l}"), &ad);
                    if r.1 > wide { a.run(&format!("{p}{l}X"), &[]); let mut k = wide; while k < r.1 { a.run(&format!("{p}{l}Y"), &[pt + 4 * (at + k)]); k += 8; } a.run(&format!("{p}{l}Z"), &[]); }
                    at += r.1; if l == 3 { a.run(&format!("{p}9"), &[]); } } }
            else { let wide = if fill == 2 { 8u64 } else { 16 }; let p = format!("N{wide}_"); let mut at = rows; let wb = REC + 0x100_0000;
                for z in 0..nr { let r = recs[(nr - 1 - z) as usize]; let l = z % 4; let e = nr - 1 - z;
                    let mut ad = vec![wb + e, REC + 4 * e, REC + 4 * e, cn + 4 * r.0 as u64, (pt + 4 * at) - 32]; if wide == 16 { ad.push((pt + 4 * at) - 64); }
                    a.run(&format!("{p}{l}"), &ad);
                    if r.1 > wide { a.run(&format!("{p}{l}X"), &[]); let mut k = wide; while k < r.1 { a.run(&format!("{p}{l}Y"), &[(pt + 4 * (at - k)) - 32]); k += 8; } a.run(&format!("{p}{l}Z"), &[]); }
                    at -= r.1; if l == 3 { a.run(&format!("{p}9"), &[]); } } }
            a.mark(0); } }
    let r = model::run(&a.t, &c);
    if !r.unknown.is_empty() { println!("no form: {:?}", r.unknown); }
    println!("{file} count={cv} fused={fused} v2={v2} v3={v3} fill={fill}: {note}");
    let names = ["", "structure", "transpose, widen", "trace", "windows", "records", "list", "batch", "fill"];
    let (mut cy, mut sl, mut ms) = (0, 0, 0);
    for (k, t) in &r.regions { if *k > 100 && *k < 200 { println!("  {:16} cycles {:8} ({:5.2}/lit) slots {:8} ({:5.2}/lit) misp {:5} l1 {:5} l2 {:5}", names[*k as usize - 100], t.cycles, t.cycles as f64 / lits as f64, t.slots, t.slots as f64 / lits as f64, t.missed, t.miss1, t.miss2); cy += t.cycles; sl += t.slots; ms += t.missed; } }
    println!("  sum cycles {cy} ({:.2}/lit) slots {sl} ({:.2}/lit) misp {ms}", cy as f64 / lits as f64, sl as f64 / lits as f64);
    if show > 0 { use iced_x86::{Formatter, IntelFormatter}; let mut f = IntelFormatter::new(); for (k, i) in a.t.insts.iter().enumerate() { if r.per[k].0 >= show { let mut s = String::new(); f.format(i, &mut s); println!("{:6x} {:8} {:5.2} {:6} {s}", i.ip() - 0x4000_0000, r.per[k].0, r.per[k].1 as f64 / 4.0 / r.per[k].0 as f64, r.per[k].2); } } }
}

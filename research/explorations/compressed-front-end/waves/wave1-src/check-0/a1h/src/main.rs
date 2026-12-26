//! Prices A1's instruction lists in the repository's core model. The lists are never executed: this
//! program works the algorithm out on arrays in Rust, checks it against a plain move-to-front and a
//! plain queue, and writes down which list runs when and what each memory operand's address is.
use cfe_sim::{model, trace::{mem_ops, Trace, MARK}};
use iced_x86::{Decoder, DecoderOptions, InstructionInfoFactory};
use std::collections::{BTreeMap, HashMap};

const D: &str = "/tmp/cfe/wave1/check-0";
struct Hop { links: Vec<u64>, h: usize, n: usize, pre: usize, inside: usize }
const TAPE: u64 = 0x7ffd_0000_0000;
struct Asm { hop: Option<Hop>, t: Trace, blocks: HashMap<String, (u32, u32, usize)>, slots_by: BTreeMap<String, u64> }
impl Asm {
    fn load() -> Asm {
        let b = std::fs::read(format!("{D}/a1h/a1.bin")).unwrap();
        let s = std::fs::read_to_string(format!("{D}/a1h/a1.sym")).unwrap();
        let base = 0x4000_0000u64;
        let mut syms: Vec<(u64, String)> = s.lines().map(|l| { let c: Vec<&str> = l.split_whitespace().collect(); (u64::from_str_radix(c[0], 16).unwrap(), c[2].to_string()) }).collect();
        syms.sort();
        let mut t = Trace::default();
        let mut at = HashMap::new();
        let mut d = Decoder::with_ip(64, &b, base, DecoderOptions::NONE);
        while d.can_decode() { let i = d.decode(); assert!(!i.is_invalid()); at.insert(i.ip() - base, t.insts.len() as u32); t.insts.push(i); }
        let mut f = InstructionInfoFactory::new();
        let nm: Vec<usize> = t.insts.iter().map(|i| mem_ops(&mut f, i).len()).collect();
        let mut blocks = HashMap::new();
        for k in 0..syms.len() {
            let a = at[&syms[k].0];
            let mut e = if k + 1 < syms.len() { at[&syms[k + 1].0] } else { t.insts.len() as u32 };
            // padding between lists is not part of them
            while e > a + 1 && format!("{:?}", t.insts[e as usize - 1].mnemonic()) == "Nop" { e -= 1; }
            blocks.insert(syms[k].1.clone(), (a, e, nm[a as usize..e as usize].iter().sum()));
        }
        Asm { hop: None, t, blocks, slots_by: BTreeMap::new() }
    }
    fn run(&mut self, name: &str, a: &[u64]) {
        let (x, y, n) = *self.blocks.get(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(n, a.len(), "{name}: {n} memory operands, {} addresses", a.len());
        self.t.ids.extend(x..y);
        self.t.addrs.extend_from_slice(a);
        *self.slots_by.entry(name.to_string()).or_default() += 1;
    }
    fn mark(&mut self, id: u32) { self.t.ids.push(MARK | id); }
}

fn frame() -> HashMap<String, u64> {
    let s = std::fs::read_to_string(format!("{D}/a1h/frame.json")).unwrap();
    s.trim_matches(|c| c == '{' || c == '}').split(',').map(|kv| { let (k, v) = kv.split_once(':').unwrap(); (k.trim().trim_matches('"').to_string(), v.trim().parse().unwrap()) }).collect()
}
const SP: u64 = 0x7ffe_0001_0000;
const CT: u64 = 0x5555_0000_0000; // compaction table, S's constants after it
const PC: u64 = 0x5555_0001_0000; // PREP's constants: fall-off offsets at +0x200, tokens at +0x400
const PT: u64 = 0x5555_0002_0000; // pair table
const KM: u64 = 0x5555_0003_0000; // the max form's token rows
const MT: u64 = 0x5555_0004_0000; // one move of 16
const LP: u64 = 0x5555_0005_0000;
const ST: u64 = 0x5555_0006_0000; // the shipped list move's masks
const TAIL: u64 = 0x7ffe_0000_f000;
const SYMS: u64 = 0x7f10_0000_0010;
const OUT: u64 = 0x7f20_0000_0010;
const STRIPS: u64 = 0x7f30_0000_0010;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Lform { Max, Or, Draft }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Qform { Byte, Pack, Lab, NoLog, Ptr }
#[derive(Clone, Copy, Debug)]
struct Plan { w: usize, l: Lform, q: Qform, plain: bool, chunk: usize, nostrips: bool }

struct Blk { s: Vec<u8>, p: u32, seq: Vec<u8> }
fn block(i: usize) -> Blk {
    let idx = std::fs::read_to_string(format!("{D}/data/index.txt")).unwrap();
    let l = idx.lines().nth(i).unwrap();
    let c: Vec<&str> = l.split(' ').collect();
    let (at, n): (usize, usize) = (c[1].parse().unwrap(), c[2].parse().unwrap());
    let raw = std::fs::read(format!("{D}/data/syms.bin")).unwrap();
    let mut s = raw[at..at + n].to_vec();
    s.extend([255u8; 64]);
    Blk { s, p: c[3].parse().unwrap(), seq: c[7].split(',').map(|x| x.parse().unwrap()).collect() }
}

#[derive(Default, Debug)]
struct Seen { lits: usize, deep: usize, slow: usize, strips: usize, windows: usize, relinks: usize, epochs: usize, chunks: usize }

fn emit(a: &mut Asm, b: &Blk, pl: Plan, o: u32) -> Seen {
    let f = frame();
    let g = |n: &str| SP + f[n];
    let mut n = Seen::default();
    let m = b.s.len() - 64;
    // ---- reference, plain
    let mut list: Vec<u8> = (0..=255).collect();
    let mut want: Vec<(u8, u64)> = Vec::new();
    let mut k = 0;
    let lead = b.s[..m].iter().take_while(|&&s| s < 2).count();
    for &s in &b.s[lead..m] {
        if s < 2 { let x: &mut (u8, u64) = want.last_mut().unwrap(); x.1 += (1 + s as u64) << k; k += 1; }
        else { let c = list.remove(s as usize - 1); list.insert(0, c); want.push((c, 1)); k = 0; }
    }
    let mut wantq: Vec<Vec<u16>> = vec![vec![]; 256];
    let mut wants: Vec<(u32, u32, u32, u8)> = vec![];
    {
        let (mut r, mut sr) = (0u32, 0u32);
        for &(c, w) in &want {
            if w <= 16 { for i in 0..w as u32 { wantq[c as usize].push((r + i) as u16); } r += w as u32; }
            else { wants.push((r + sr, wantq[c as usize].len() as u32, w as u32, c)); sr += w as u32; }
        }
    }
    // ---- A1
    let ns = b.seq.len();
    let mut q = vec![0u16; 1 << 21];
    let mut cur = vec![0u32; 256];
    let mut end = vec![0u32; 256];
    let mut done = vec![0u32; 256];
    let mut pieces: Vec<Vec<(u32, u32)>> = vec![vec![]; 256];
    let mut nextc = 0u32;
    let mut take = |x: usize, cur: &mut Vec<u32>, end: &mut Vec<u32>, done: &mut Vec<u32>, pieces: &mut Vec<Vec<(u32, u32)>>, first: bool| {
        let (cs, room) = (pl.chunk as u32, pl.chunk as u32 - 16);
        if !first { let from = pieces[x].last().unwrap().0; pieces[x].last_mut().unwrap().1 = cur[x]; done[x] += cur[x] - from; }
        let base = nextc * cs; nextc += 1;
        let start = base + if first { (x as u32 * 5 % 16) * 32 } else { 0 };
        assert!((nextc * cs) as usize <= 1 << 21);
        cur[x] = start; end[x] = base + room;
        pieces[x].push((start, 0));
    };
    for x in 0..ns { take(x, &mut cur, &mut end, &mut done, &mut pieces, true); }
    // the lists: V holds indices
    let w = pl.w;
    let mut v = [0u8; 256];
    for i in 0..16 { v[tok0(pl.l, i)] = i as u8; }
    let mut rest: Vec<u8> = (16..=255).collect();
    let mut plist: Vec<u8> = (0..=255).collect();
    let (mut r, mut sr) = (0u32, 0u32);
    let mut gots: Vec<(u32, u32, u32, u8)> = vec![];
    let mut labels: Vec<u8> = vec![];
    let mut fifo: std::collections::VecDeque<u32> = Default::default();
    let mut fifo_w = 0usize; let mut fifo_r = 0usize;
    let c16 = g("C16");
    let mut c: Vec<u16> = vec![0; 8192];
    let mut have = 0usize; // literals in c
    let mut at = lead;
    let mut rprev = 0u32; let mut prev: (u32, u32) = (0, 0);
    let per_chunk = 32usize;
    loop {
        let more = at < m;
        if more {
            // ---- S: 32 turns of 32 symbols
            a.mark(o + 1);
            n.chunks += 1;
            a.run("S_SETUP", &[CT + 0x1000, CT + 0x1020, CT + 0x1040, CT + 0x1060, CT + 0x1080, CT + 0x10a0, CT + 0x10c0]);
            let mut words: Vec<(u32, usize)> = vec![];
            let mut cnt = 0;
            let mut swp = 0u64;
            for _ in 0..per_chunk {
                if at >= m { break; }
                let s = &b.s;
                let sa = SYMS + at as u64;
                let mut masks = [0u32; 4]; let mut sm = 0u32;
                let mut outp = [0u64; 4];
                for grp in 0..4 {
                    outp[grp] = c16 + 2 * have as u64;
                    for i in 0..8 {
                        let q0 = at + 8 * grp + i;
                        if q0 < m && s[q0] >= 2 {
                            masks[grp] |= 1 << i;
                            let mut wd = 1u64; let mut j = 0;
                            while s[q0 + 1 + j] < 2 { wd += (1 + s[q0 + 1 + j] as u64) << j; j += 1; }
                            let t = if wd <= 16 { wd as u16 } else { sm |= 1 << (8 * grp + i); 0 };
                            c[have] = t | (s[q0] as u16) << 8; have += 1;
                        }
                    }
                }
                let tmp = g("TMP");
                a.run("S_ITER", &[sa + 1, sa + 2, sa + 3, sa + 4, sa + 5, sa, sa, sa, tmp, tmp, tmp + 2, tmp + 4, tmp + 6,
                    CT + 16 * masks[0] as u64, CT + 16 * masks[2] as u64, CT + 16 * masks[1] as u64, CT + 16 * masks[3] as u64,
                    outp[0], outp[1], outp[2], outp[3], g("SW") + swp, g("SW") + swp + 8]);
                if sm != 0 { words.push((sm, at)); swp += 16; cnt += sm.count_ones(); }
                at += 32;
            }
            // ---- strips' widths
            if !pl.nostrips {
            a.mark(o + 5);
            // (test, jump out if there are none; the rest of the setup otherwise)
            a.run("SY_SETUP", &[g("SW"), g("SW") + 8]);
            if cnt == 0 { let k = a.t.ids.len(); a.t.ids.truncate(k - 3); let k = a.t.addrs.len(); a.t.addrs.truncate(k - 2); }
            let mut wp = 0u64;
            for (wi, &(mask, base)) in words.iter().enumerate() {
                let mut mm = mask;
                while mm != 0 {
                    let q0 = base + mm.trailing_zeros() as usize; mm &= mm - 1;
                    let mut wd = 1u64; let mut j = 0;
                    while b.s[q0 + 1 + j] < 2 { wd += (1 + b.s[q0 + 1 + j] as u64) << j; j += 1; }
                    // the vector form's arithmetic
                    let (mut lm, mut bm) = (0u32, 0u32);
                    for i in 0..32 { let x = b.s[q0 + 1 + i].min(2); lm |= ((x == 2) as u32) << i; bm |= ((x == 1) as u32) << i; }
                    let kd = lm.trailing_zeros(); let got = (bm & ((1u32 << kd) - 1)) | 1 << kd;
                    assert_eq!(got as u64, wd);
                    fifo.push_back(got);
                    let nx = g("SW") + 16 * (wi as u64 + 1);
                    a.run("SY_ITER", &[SYMS + q0 as u64 + 1, nx, nx + 8, g("FIFO") + 4 * (fifo_w % 500) as u64]);
                    fifo_w += 1; wp += 1;
                }
            }
            let _ = wp;
            a.run("SY_END", &[]);
            }
        }
        // ---- whole windows (the last one padded with one-place moves of no width)
        let mut pos = 0usize;
        loop {
            a.mark(o + 6);
            a.run("W_TEST", &[]);
            let left = have - pos;
            if left < w && (more && at < m || left == 0) { break; }
            let nl = left.min(w);
            for j in nl..w { c[pos + j] = 2 << 8; }
            if left < w { have = pos + w; }
            n.windows += 1;
            let cw = c16 + 2 * pos as u64;
            let win: Vec<u16> = c[pos..pos + w].to_vec();
            let rank = |j: usize| (win[j] >> 8) as usize - 1;
            let wd = |j: usize| (win[j] & 0xff) as u32;
            // ---- PREP
            a.mark(o + 2);
            a.run("P_SETUP", &[PC, PC + 32, PC + 64, PC + 96, PC + 128]);
            let (of, fo, w16, tk) = (g("OFFS"), g("FO"), g("W16"), g("TOK"));
            for q0 in 0..w as u64 / 32 {
                let (y, d) = (64 * q0, 4 * q0);
                let cc = cw + y;
                if pl.plain { a.run("PP_ITER", &[cc, cc + 32, w16 + y, w16 + y + 32, g("SM") + d]); }
                else if pl.q == Qform::Ptr { let w2 = g("W2");
                    a.run("P2_ITER", &[cc, cc + 32, of + y, of + y + 32, g("DM") + d, PC + 0x200 + y, PC + 0x220 + y, fo + y, fo + y + 32, w16 + y, w16 + y + 32, g("SM") + d, cc, cc + 32, w2 + y, w2 + y + 32]);
                } else if pl.l == Lform::Max {
                    a.run("P_ITER", &[cc, cc + 32, of + y, of + y + 32, g("DM") + d, PC + 0x200 + y, PC + 0x220 + y, fo + y, fo + y + 32, w16 + y, w16 + y + 32, g("SM") + d]);
                } else {
                    a.run("PT_ITER", &[cc, cc + 32, of + y, of + y + 32, PC + 0x400 + y, PC + 0x420 + y, tk + y, tk + y + 32, g("DM") + d, PC + 0x200 + y, PC + 0x220 + y, fo + y, fo + y + 32, w16 + y, w16 + y + 32, g("SM") + d]);
                }
            }
            let t: u32 = (0..w).map(|j| wd(j)).sum();
            a.mark(o + 7);
            a.run("G_SETUP", &[g("MISC"), g("MISC")]);
            if (r & 0xffff) + t >= 65536 { n.epochs += 1; }
            let mut again = true;
            while again {
                again = false;
                for q0 in 0..ns.div_ceil(16) as u64 {
                    let y = 64 * q0;
                    let hit = (0..16).any(|i| { let x = 16 * q0 as usize + i; x < ns && cur[x] + t > end[x] });
                    if pl.q == Qform::Ptr {
                        let y = 2 * y; let mut ad = vec![]; for k in 0..4 { ad.extend([g("CUR8") + y + 32 * k, g("END8") + y + 32 * k]); }
                        a.run("G8_ITER", &ad);
                    } else { a.run("G_ITER", &[g("CUR") + y, g("CUR") + y + 32, g("END") + y, g("END") + y + 32]); }
                    if hit {
                        let k = a.t.ids.len(); a.t.ids.truncate(k - 3);
                        for x in 0..ns { if cur[x] + t > end[x] { take(x, &mut cur, &mut end, &mut done, &mut pieces, false); n.relinks += 1; } }
                        let e: Vec<u64> = (0..24).map(|_| g("CUR")).collect();
                        a.run("RELINK", &e);
                        assert!(t <= pl.chunk as u32 - 16);
                        break;
                    }
                }
            }
            let r0 = r;
            let mut log = vec![0u32; w];
            let mut lab = vec![0u8; w];
            let mut laddr = vec![0u64; w]; // where Q reads literal j's token
            if !pl.plain {
                // ---- L
                a.mark(o + 3);
                let ls = g("LISTS");
                a.run("L_SETUP", &[ls - 16]);
                let mut x: [u8; 16] = std::array::from_fn(|i| tok0(pl.l, i) as u8);
                let mut lists = vec![x];
                let mut j = 0;
                while j < w {
                    let mut ad = vec![];
                    for p in 0..8usize {
                        let (r1, r2) = (rank(j), rank(j + 1));
                        let (c1, c2) = (r1.min(16) - 1, r2.min(16) - 1);
                        let mut y = [0u8; 16];
                        let once = |x: [u8; 16], c: usize| -> [u8; 16] { let mut z = [0u8; 16]; if c == 15 { z[1..].copy_from_slice(&x[..15]); } else { z = x; z[..=c + 1].rotate_right(1); } z };
                        y.copy_from_slice(&once(once(x, c1), c2));
                        let (t1, t2) = (tokj(pl.l, j) as u8, tokj(pl.l, j + 1) as u8);
                        if pl.l == Lform::Max { y[0] = y[0].max(t2); y[1] = y[1].max(t1); }
                        else { if c2 == 15 { y[0] |= t2; } if c1 == 15 { y[1] |= t1; } }
                        x = y; lists.push(x);
                        let gp = (j / 2) as u64;
                        let row = ls + 16 * gp;
                        ad.push(of + 4 * gp); ad.push(PT + 16 * (c1 + 16 * c2) as u64);
                        if pl.l == Lform::Max { ad.push(KM + 16 * gp) } else { ad.push(tk + 4 * gp) }
                        ad.push(row);
                        if pl.l == Lform::Draft { ad.push(g("LAB") + 2 * gp); }
                        laddr[j] = if pl.l == Lform::Draft { g("LAB") + j as u64 } else { row + 1 };
                        laddr[j + 1] = if pl.l == Lform::Draft { g("LAB") + j as u64 + 1 } else { row + 2 };
                        j += 2;
                        let _ = p;
                    }
                    a.run(match pl.l { Lform::Max => "LM_ITER", Lform::Or => "LO_ITER", Lform::Draft => "LD_ITER" }, &ad);
                }
                // ---- deep literals
                a.mark(o + 4);
                words(a, &g, if w == 64 { "D1_SETUP" } else { "D_SETUP" }, "DM", w);
                let ds: Vec<usize> = (0..w).filter(|&j| rank(j) >= 16).collect();
                for (i, &j) in ds.iter().enumerate() {
                    n.deep += 1;
                    let rk = rank(j);
                    let e = if j & 1 == 0 || rank(j - 1) < 15 { 15 } else { 14 };
                    let t = lists[j / 2][e] as usize;
                    let bb = v[t];
                    let got = rest.remove(rk - 16); rest.insert(0, bb);
                    v[tokj(pl.l, j)] = got;
                    let nx = g("WL") + 16; // (which entry does not matter to the model)
                    a.run("D_ITER", &[nx, nx + 8, cw + 2 * j as u64 + 1, fo + 2 * j as u64, ls - 16 + 16 * (j as u64 / 2) + e as u64, g("V") + t as u64]);
                    let vt = g("V") + tokj(pl.l, j) as u64;
                    if rk >= 32 {
                        n.slow += 1;
                        let mut ad = vec![TAIL + rk as u64 - 32, MT + 512, TAIL];
                        if rk < 64 { ad.push(TAIL); a.run("D_SLOW", &ad); }
                        else {
                            a.run("D_SLOW", &{ ad.push(TAIL); ad });
                            let k = a.t.ids.len(); a.t.ids.truncate(k - 5); let k = a.t.addrs.len(); a.t.addrs.truncate(k - 1);
                            let e: Vec<u64> = (0..14).map(|i| TAIL + 32 * (i / 2) as u64).collect();
                            a.run("D_SLOWER", &e);
                        }
                    } else {
                        a.run("D_REST", &[g("REST"), g("REST") + rk as u64 - 16, MT + 16 * (rk as u64 - 16)]);
                    }
                    a.run("D_TAIL", &[vt]);
                    let _ = i;
                }
                if ds.is_empty() { /* the setup's jump is taken */ }
                a.run("D_END", &[]);
                for j in 0..w { lab[j] = v[lists[j / 2 + 1][1 - (j & 1)] as usize]; }
                // ---- the next window's sixteen: worked out here, priced below, after Q
                let mut nv = [0u8; 16];
                for i in 0..16 { nv[i] = v[lists[w / 2][i] as usize]; }
                if pl.l == Lform::Draft {
                    a.mark(o + 8);
                    for q0 in 0..w as u64 / 32 { let l = g("LAB") + 32 * q0; a.run("TB_ITER", &[l, l]); }
                }
                let toks: Vec<usize> = (0..w).map(|j| lists[j / 2 + 1][1 - (j & 1)] as usize).collect();
                qphase(a, &g, pl, o, w, w16, &laddr, &toks, &lab, &win, &mut cur, &mut log, &mut q, &mut r);
                strips(a, &g, pl, o, w, w16, &laddr, &toks, &lab, &win, &log, &q, &done, &pieces, r0, &mut sr, &mut fifo, &mut fifo_r, &mut gots, &mut rprev, &mut prev, &mut n, nl);
                a.mark(o + 9);
                let mut ad = vec![];
                for i in 0..16 { ad.extend([ls + 8 * w as u64 - 16 + i, g("V") + lists[w / 2][i as usize] as u64, g("TMP") + i]); }
                ad.extend([g("TMP"), g("V") + 240, g("LOG") + 4 * (w as u64 - 1), g("LOG") - 4, w16 + 2 * (w as u64 - 1), w16 - 2]);
                a.run("N_ALL", &ad);
                for i in 0..16 { v[tok0(pl.l, i)] = nv[i]; }
            } else {
                a.mark(o + 3);
                a.run("Q_SETUP", &[]);
                for j in (0..w).step_by(8) {
                    for i in 0..8 {
                        let rk = rank(j + i);
                        let x = plist.remove(rk); plist.insert(0, x); lab[j + i] = x;
                        a.run(&if i == 0 { "PL".to_string() } else { format!("PL_{i}") }, &plhead(i, cw, j));
                        if rk >= 32 { n.slow += 1; let e: Vec<u64> = (0..8).map(|_| TAIL).collect(); a.run(&format!("PSLOW{i}"), &e); }
                        else { a.run_tail(i, ST + 64 * rk as u64); }
                        let cc = cur[x as usize];
                        log[j + i] = cc;
                        let jj = (j + i) as u64;
                        a.run_q(i, &[g("CUR") + 4 * x as u64, OUT + 2 * cc as u64, g("LOG") + 4 * jj, g("LAB") + jj, w16 + 2 * jj, g("CUR") + 4 * x as u64, w16 + 2 * jj]);
                        for e in 0..16 { q[cc as usize + e] = (r + e as u32) as u16; }
                        cur[x as usize] += wd(j + i); r += wd(j + i);
                    }
                    a.run("PL_E", &[]);
                }
                for j in 0..w { laddr[j] = g("LAB") + j as u64; }
                let toks: Vec<usize> = lab.iter().map(|&x| x as usize).collect();
                strips(a, &g, pl, o, w, w16, &laddr, &toks, &lab, &win, &log, &q, &done, &pieces, r0, &mut sr, &mut fifo, &mut fifo_r, &mut gots, &mut rprev, &mut prev, &mut n, nl);
            }
            labels.extend_from_slice(&lab[..nl]);
            n.lits += nl;
            pos += w;
        }
        a.run("W_DONE", &[]);
        if pos > 0 {
            let mut x = pos;
            while x < have { a.run("CARRY", &[c16 + 2 * x as u64, c16 + 2 * (x - pos) as u64]); x += 16; }
            c.copy_within(pos..have.max(pos), 0); have -= pos.min(have);
        }
        if !(more && at < m) { break; }
    }
    a.mark(0);
    // ---- against the reference
    assert_eq!(labels.len(), want.len());
    assert!(labels.iter().zip(&want).all(|(x, y)| *x == y.0), "labels");
    for x in 0..ns {
        let mut got = vec![];
        let np = pieces[x].len();
        for (i, &(s, e)) in pieces[x].iter().enumerate() { let e = if i + 1 == np { cur[x] } else { e }; got.extend_from_slice(&q[s as usize..e as usize]); }
        assert_eq!(got, wantq[x], "queue {x}");
    }
    if !pl.nostrips { assert_eq!(gots, wants, "strips"); }
    n
}
fn plhead(i: usize, cw: u64, j: usize) -> Vec<u64> { vec![cw + 2 * (j + i) as u64 + 1] }
impl Asm {
    fn run_tail(&mut self, i: usize, m: u64) { self.run(&format!("PLT_{i}"), &[m, m + 16, m + 32, m + 48]); }
    fn run_q(&mut self, i: usize, a: &[u64]) { self.run(&format!("PLQ_{i}"), a); }
}
fn tok0(l: Lform, i: usize) -> usize { if l == Lform::Max { 240 + i } else { i } }
fn tokj(l: Lform, j: usize) -> usize { if l == Lform::Max { 239 - j } else { 16 + j } }
fn words(a: &mut Asm, g: &dyn Fn(&str) -> u64, name: &str, src: &str, w: usize) {
    let mut ad = vec![];
    let nw = if w == 64 { 1 } else { 4 };
    for k in 0..nw as u64 { ad.extend([g(src) + 8 * k, g("WL") + 16 * k, g("WL") + 16 * k + 8]); }
    ad.extend([g("WL"), g("WL") + 8]);
    a.run(name, &ad);
}
fn flush(a: &mut Asm, n: usize, turn: usize) {
    for l in 0..n as u64 {
        let r = TAPE + 128 * l; let pg = 0x6000_0000 + 0x10000 * l + 64 * turn as u64; let s = SP + 0x28d0;
        a.run("FL_LANE", &[s, r, r + 32, r + 64, r + 96, pg, pg + 32, r + 124, s + 8, s, s + 12, s + 12]);
    }
}
#[allow(clippy::too_many_arguments)]
fn qphase(a: &mut Asm, g: &dyn Fn(&str) -> u64, pl: Plan, o: u32, w: usize, w16: u64, laddr: &[u64], toks: &[usize], lab: &[u8], win: &[u16], cur: &mut [u32], log: &mut [u32], q: &mut [u16], r: &mut u32) {
    a.mark(o + 10);
    a.run("Q_SETUP", &[]);
    for j0 in (0..w).step_by(16) {
        let mut ad = vec![];
        let mut one = |j: usize, cur: &mut [u32]| -> (u64, u64) {
            let (x, wd) = (lab[j] as usize, (win[j] & 0xff) as u32);
            let c = cur[x]; log[j] = c;
            for e in 0..16 { q[c as usize + e] = (*r + e as u32) as u16; }
            cur[x] += wd; *r += wd;
            (g("CUR") + 4 * x as u64, OUT + 2 * c as u64)
        };
        let v = |j: usize| g("V") + toks[j] as u64;
        let wa = |j: usize| w16 + 2 * j as u64;
        let la = |j: usize| g("LOG") + 4 * j as u64;
        match pl.q {
            Qform::Pack => for j in (j0..j0 + 16).step_by(2) {
                let (c1, q1) = one(j, cur); let (c2, q2) = one(j + 1, cur);
                ad.extend([laddr[j], laddr[j + 1], v(j), v(j + 1), c1, c2, la(j), q1, wa(j), c1, wa(j), q2, wa(j + 1), c2, wa(j + 1)]);
            },
            Qform::Ptr => for j in (j0..j0 + 16).step_by(2) {
                let (c1, q1) = one(j, cur); let (c2, q2) = one(j + 1, cur);
                let (c1, c2) = (2 * (c1 - g("CUR")) + g("CUR8"), 2 * (c2 - g("CUR")) + g("CUR8"));
                let w2 = |j: usize| g("W2") + 2 * j as u64;
                ad.extend([laddr[j], v(j), v(j + 1), c1, c2, g("LOG2") + 2 * j as u64, q1, w2(j), c1, wa(j), q2, w2(j + 1), c2, wa(j + 1)]);
            },
            f => for j in j0..j0 + 16 {
                let (c, qa) = one(j, cur);
                ad.push(laddr[j]);
                if f != Qform::Lab { ad.push(v(j)); }
                ad.push(c); ad.push(qa);
                if f != Qform::NoLog { ad.push(la(j)); }
                ad.extend([wa(j), c, wa(j)]);
            },
        }
        if a.hop.as_ref().is_some_and(|h| h.h + 32 <= h.links.len()) && matches!(pl.q, Qform::Byte | Qform::Ptr) {
            let mut h = a.hop.take().unwrap();
            let ring = 32 * h.n;
            let per = if pl.q == Qform::Byte { 8 } else { 7 };
            assert_eq!(ad.len(), 16 * per);
            let at = |x: usize| TAPE + 4 * (x % ring) as u64;
            let mut full = vec![];
            for k in 0..16 {
                if pl.q == Qform::Byte { full.extend_from_slice(&ad[8 * k..8 * k + 8]); }
                else { let b = 14 * (k / 2); if k % 2 == 0 { full.extend_from_slice(&ad[b..b + 10]); } else { full.extend_from_slice(&ad[b + 10..b + 14]); } }
                for _ in 0..2 {
                    if h.pre > 0 { let q0 = (h.h + h.pre).min(h.links.len() - 1); full.extend([at(q0 + ring - h.n), h.links[q0]]); }
                    full.extend([at(h.h + ring - h.n), h.links[h.h], at(h.h)]);
                    h.h += 1;
                }
            }
            h.inside = h.h;
            let nm = format!("QH_{}_{}_{}", h.n, h.pre, if pl.q == Qform::Byte { "byte" } else { "ptr" });
            a.run(&nm, &full);
            if h.h / ring != (h.h - 32) / ring { flush(a, h.n, h.h / ring); }
            a.hop = Some(h);
            continue;
        }
        a.run(match pl.q { Qform::Byte => "QB_ITER", Qform::Pack => "QP_ITER", Qform::Lab => "QL_ITER", Qform::NoLog => "QN_ITER", Qform::Ptr => "QX_ITER" }, &ad);
    }
}
#[allow(clippy::too_many_arguments)]
fn strips(a: &mut Asm, g: &dyn Fn(&str) -> u64, pl: Plan, o: u32, w: usize, w16: u64, laddr: &[u64], toks: &[usize], lab: &[u8], win: &[u16], log: &[u32], q: &[u16], done: &[u32], pieces: &[Vec<(u32, u32)>], r0: u32, sr: &mut u32, fifo: &mut std::collections::VecDeque<u32>, fifo_r: &mut usize, gots: &mut Vec<(u32, u32, u32, u8)>, rprev: &mut u32, prev: &mut (u32, u32), n: &mut Seen, nl: usize) {
    if pl.nostrips { return; }
    a.mark(o + 11);
    words(a, g, if w == 64 { "T1_SETUP" } else { "T_SETUP" }, "SM", w);
    let mut base = r0 & !0xffff;
    let mut last = r0 & 0xffff;
    *rprev = r0 & 0xffff;
    for j in (0..nl).filter(|&j| win[j] & 0xff == 0) {
        n.strips += 1;
        // R from the literal before: its first rank, still in its queue, and its width; or, if it is a strip, that strip's
        let (pw, pc) = if j == 0 { *prev } else { ((win[j - 1] & 0xff) as u32, log[j - 1]) };
        let mut rr = if pw != 0 { q[pc as usize] as u32 + pw & 0xffff } else { *rprev };
        *rprev = rr;
        if rr < last { base += 65536; } // (a crossing window takes the slow path)
        last = rr; rr += base;
        let x = lab[j] as usize;
        let wd = fifo.pop_front().unwrap();
        let before = log[j] - pieces[x].last().unwrap().0 + done[x];
        gots.push((rr + *sr, before, wd, lab[j]));
        *sr += wd;
        let jj = j as u64;
        let k = gots.len() as u64 - 1;
        let nx = g("WL") + 16;
        let vv = if pl.plain { laddr[j] } else { g("V") + toks[j] as u64 };
        if pl.q == Qform::Ptr { let i = j.max(1) - 1; a.run("TX_PRE", &[LP + 2 * i as u64, laddr[i], g("V") + toks[i] as u64, g("CUR8") + 8 * lab[i] as u64]); }
        a.run("T_ITER", &[nx, nx + 8, w16 + 2 * jj - if j == 0 { 2 } else { 2 }, g("LOG") + 4 * jj - 4, OUT + 2 * pc as u64, LP + 2 * jj, laddr[j], vv, g("LOG") + 4 * jj,
            g("FIFO") + 4 * (*fifo_r % 500) as u64, STRIPS + 12 * k, g("DONE") + 4 * x as u64, STRIPS + 12 * k + 4, g("MISC") + 8, g("THICK") + 4 * x as u64, g("TR") + 4 * x as u64, LP + 0x200 + x as u64, STRIPS + 12 * k + 8]);
        *fifo_r += 1;
    }
    *prev = ((win[w - 1] & 0xff) as u32, log[w - 1]);
    a.run("T_END", &[]);
}

fn links() -> Vec<u64> {
    let t = Trace::load("/home/user/mibz2/target/cfe-traces/head-73.t").unwrap();
    let ips = [0x1550d4u64, 0x1550ef, 0x15510a, 0x155122, 0x15513b, 0x155154, 0x15516d, 0x155186, 0x1551a1, 0x1551bc, 0x1551d7, 0x1551f2];
    let mut f = InstructionInfoFactory::new();
    let n: Vec<usize> = t.insts.iter().map(|i| mem_ops(&mut f, i).len()).collect();
    let want: Vec<bool> = t.insts.iter().map(|i| ips.contains(&i.ip())).collect();
    let (mut now, mut a, mut out) = (0, 0, vec![]);
    for &id in &t.ids { if id & MARK == MARK { now = id & 0xffff; continue; } if now == 103 && want[id as usize] { out.push(t.addrs[a]); } a += n[id as usize]; }
    out
}
fn relane(l: &[u64], n: usize) -> Vec<u64> {
    let r = l.len() / 12;
    let flat: Vec<u64> = (0..12).flat_map(|k| (0..r).map(move |i| l[12 * i + k])).collect();
    let q = flat.len() / n;
    (0..q).flat_map(|i| (0..n).map(|k| flat[k * q + i]).collect::<Vec<_>>()).collect()
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut pl = Plan { w: 224, l: Lform::Max, q: Qform::Byte, plain: false, chunk: 2048, nostrips: false };
    let mut blocks = vec![72usize, 73];
    let mut check = false; let mut show = 0u64; let (mut lanes, mut pre) = (0usize, 0usize);
    let mut c = model::Config::default();
    for x in &args {
        let (k, v) = x.split_once('=').unwrap();
        match k {
            "w" => pl.w = v.parse().unwrap(),
            "l" => pl.l = match v { "max" => Lform::Max, "or" => Lform::Or, _ => Lform::Draft },
            "q" => pl.q = match v { "byte" => Qform::Byte, "pack" => Qform::Pack, "lab" => Qform::Lab, "ptr" => Qform::Ptr, _ => Qform::NoLog },
            "plain" => pl.plain = v == "1",
            "chunk" => pl.chunk = v.parse().unwrap(),
            "nostrips" => pl.nostrips = v == "1",
            "blocks" => blocks = v.split(',').map(|x| x.parse().unwrap()).collect(),
            "check" => check = v == "1",
            "oracle" => c.oracle = v == "1",
            "flat" => c.flat = v == "1",
            "lanes" => lanes = v.parse().unwrap(),
            "pre" => pre = v.parse().unwrap(),
            "l3" => c.l3 = v.parse().unwrap(),
            "annotate" => show = v.parse().unwrap(),
            _ => panic!("{k}"),
        }
    }
    let mut a = Asm::load();
    let nb = blocks.len();
    for (i, &bi) in blocks.iter().enumerate() {
        let b = block(bi);
        if !check {
            // other stages' lines push these out; then Huffman leaves the symbols near
            for k in 0..(1 << 20) / 64 { a.run("CARRY", &[0x7f40_0000_0000 + 64 * k, 0x7f40_0000_0000 + 64 * k]); }
            if lanes > 0 && i + 1 == nb {
                let l = links();
                let (lo, hi) = (*l.iter().min().unwrap() & !63, *l.iter().max().unwrap());
                println!("links {:#x}..{:#x} {} KB, {} hops", lo, hi, (hi - lo) / 1024, l.len());
                let mut x = lo; while x < hi { a.run("CARRY", &[x, x]); x += 64; }
                a.hop = Some(Hop { links: relane(&l, lanes), h: 0, n: lanes, pre, inside: 0 });
            }
            for k in 0..b.s.len() as u64 / 64 { a.run("CARRY", &[SYMS + 64 * k, SYMS + 64 * k]); }
            a.slots_by.clear();
        }
        let s = emit(&mut a, &b, pl, if i + 1 == nb { 100 } else { 200 });
        if check { a.t.ids.clear(); a.t.addrs.clear(); }
        if i + 1 == nb || check && i % 40 == 0 { println!("block {bi}: {s:?}"); }
    }
    if let Some(h) = &a.hop { println!("hops inside the queue phase: {} of {}", h.inside, h.links.len()); }
    if check { println!("{nb} blocks: labels, queues and strips equal the plain ones ({pl:?})"); return; }
    let r = model::run(&a.t, &c);
    if !r.unknown.is_empty() { println!("no form: {:?}", r.unknown); }
    let names = ["", "S structure", "PREP arrays", "L two moves", "deep literals", "strip widths", "window tests", "guard", "tokens to bytes", "next sixteen", "Q queues", "strips, records"];
    let lits = want_lits(blocks[nb - 1]) as f64;
    let (mut cy, mut sl, mut ms) = (0, 0, 0);
    for (k, t) in &r.regions {
        if *k > 100 && *k < 200 {
            println!("{:18} cycles {:8} ({:5.2}/lit)  slots {:8} ({:5.2}/lit)  insts {:8} misp {:5}  l1 {:5} l2 {:5} | {:?}", names[*k as usize - 100], t.cycles, t.cycles as f64 / lits, t.slots, t.slots as f64 / lits, t.insts, t.missed, t.miss1, t.miss2, (t.misst, t.stall));
            cy += t.cycles; sl += t.slots; ms += t.missed;
        }
    }
    println!("{:18} cycles {cy:8} ({:5.2}/lit)  slots {sl:8} ({:5.2}/lit)  misp {ms}   literals {lits}", "TOTAL", cy as f64 / lits, sl as f64 / lits);
    if show > 0 {
        use iced_x86::{Formatter, IntelFormatter};
        let mut f = IntelFormatter::new();
        for (k, i) in a.t.insts.iter().enumerate() { if r.per[k].0 >= show { let mut s = String::new(); f.format(i, &mut s); println!("{:6x} {:8} {:5.2} {:6} {s}", i.ip() - 0x4000_0000, r.per[k].0, r.per[k].1 as f64 / 4.0 / r.per[k].0 as f64, r.per[k].2); } }
    }
}
fn want_lits(i: usize) -> usize { let b = block(i); let m = b.s.len() - 64; let l = b.s[..m].iter().take_while(|&&s| s < 2).count(); b.s[l..m].iter().filter(|&&s| s > 1).count() }

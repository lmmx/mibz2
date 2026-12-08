//! Census for II-T1: RUNA/RUNB streaks against selector groups and table code lengths,
//! read straight from the bzip2 bitstream (no mibz2 code), with an emulation of the
//! scanner's root-LUT packing (up to 3 whole codes <= 10 bits a lookup; pairs if
//! 2*min_len <= 10, triples if 3*min_len <= 10; no symbol 256 or EOB in a packed entry).
use std::collections::BTreeMap;

struct Bits<'a> { d: &'a [u8], pos: usize }
impl<'a> Bits<'a> {
    fn bit(&mut self) -> u32 { let b = (self.d[self.pos >> 3] >> (7 - (self.pos & 7))) & 1; self.pos += 1; b as u32 }
    fn get(&mut self, n: u32) -> u64 { let mut v = 0u64; for _ in 0..n { v = (v << 1) | self.bit() as u64; } v }
}

#[derive(Default)]
struct Tally {
    blocks: u64, groups: u64, syms: u64, run_digits: u64, streaks: u64,
    // RUN digits by class of (len RUNA, len RUNB) in their group
    digits_eq: u64, digits_d1: u64, digits_other: u64,
    // groups by class
    groups_eq: u64, groups_d1: u64, groups_other: u64,
    streak_len: BTreeMap<u32, u64>,
    // streaks whose digits span more than one selector group, and those whose groups differ in table
    streaks_cross: u64, streaks_cross_table: u64,
    // streaks entirely in eq-length groups whose length all equal l (single l)
    streaks_eq_single: u64, digits_in_eq_streaks: u64,
    lens_pair: BTreeMap<(u8, u8), u64>, // RUN digits by (la, lb)
    // LUT emulation
    lookups: u64, lookups_pure_run: u64, lookups_mixed: u64, lookups_slow: u64,
    // per streak: lookups touched (any symbol of the streak) summed
    streak_lookups: u64,
    // fields that fit a 56-bit live window at the streak start, eq groups: streaks longer than that
    eq_streaks_over_window: u64,
    // literals (MTF moves, not run digits, not EOB)
    moves: u64,
    // bit length of RUN digits total
    run_bits: u64,
    // mispredict proxy: transitions RUN<->nonRUN in the symbol stream
    transitions: u64,
    // run weight distribution of streak value (run length)
    run_len_le64: u64,
    steps_b: u64, swar_steps: u64, pure_run_eq: u64, pure_run_noneq: u64, digits_swar: u64, swar_steps_multi: u64,
    steps_c: u64, steps_d: u64,
    per_block_run: Vec<u64>, per_block_syms: Vec<u64>,
}

fn main() {
    let path = std::env::args().nth(1).expect("corpus");
    let data = std::fs::read(&path).unwrap();
    let mut data2 = data.clone(); data2.extend_from_slice(&[0u8; 16]);
    let mut b = Bits { d: &data2, pos: 0 };
    let mut t = Tally::default();
    let nbits = data.len() * 8;
    'streams: while b.pos + 32 < nbits {
        // stream header
        assert_eq!(b.get(24), 0x425a68, "BZh at {}", b.pos);
        let _lvl = b.get(8);
        loop {
            let magic = b.get(48);
            if magic == 0x177245385090 { b.get(32); let r = b.pos % 8; if r != 0 { b.pos += 8 - r; } continue 'streams; }
            assert_eq!(magic, 0x314159265359);
            b.get(32); assert_eq!(b.get(1), 0); b.get(24);
            let used = b.get(16);
            let mut n_in_use = 0usize;
            for i in 0..16 { if used >> (15 - i) & 1 == 1 { let m = b.get(16); n_in_use += m.count_ones() as usize; } }
            let alpha = n_in_use + 2;
            let ng = b.get(3) as usize; let ns = b.get(15) as usize;
            let mut mtf: Vec<u8> = (0..ng as u8).collect();
            let mut sel = Vec::with_capacity(ns);
            for _ in 0..ns { let mut j = 0; while b.bit() == 1 { j += 1; } let v = mtf.remove(j); mtf.insert(0, v); sel.push(v); }
            let mut tables: Vec<Vec<u8>> = Vec::new();
            for _ in 0..ng {
                let mut l = b.get(5) as i32; let mut lens = vec![0u8; alpha];
                for s in 0..alpha { while b.bit() == 1 { if b.bit() == 0 { l += 1 } else { l -= 1 } } lens[s] = l as u8; }
                tables.push(lens);
            }
            // canonical decode tables
            struct T { lens: Vec<u8>, code: Vec<u32>, map: std::collections::HashMap<(u8, u32), u16>, min: u8, max: u8 }
            let ts: Vec<T> = tables.iter().map(|lens| {
                let min = *lens.iter().min().unwrap(); let max = *lens.iter().max().unwrap();
                let mut code = vec![0u32; lens.len()]; let mut c = 0u32; let mut map = std::collections::HashMap::new();
                for l in min..=max { for s in 0..lens.len() { if lens[s] == l { code[s] = c; map.insert((l, c), s as u16); c += 1; } } c <<= 1; }
                T { lens: lens.clone(), code, map, min, max }
            }).collect();
            let eob = (alpha - 1) as u16;
            t.blocks += 1;
            // decode all symbols, remember group index of each
            let mut syms: Vec<(u16, u32)> = Vec::new(); // (sym, group idx)
            let mut gi = 0u32; let mut left = 0usize; let mut tb = 0usize;
            loop {
                if left == 0 { tb = sel[gi as usize] as usize; gi += 1; left = 50; t.groups += 1;
                    let la = ts[tb].lens[0]; let lb = ts[tb].lens[1];
                    if la == lb { t.groups_eq += 1 } else if (la as i32 - lb as i32).abs() == 1 { t.groups_d1 += 1 } else { t.groups_other += 1 } }
                left -= 1;
                let tt = &ts[tb]; let mut l = 0u8; let mut c = 0u32; let s;
                loop { c = (c << 1) | b.bit(); l += 1; if l >= tt.min { if let Some(&x) = tt.map.get(&(l, c)) { s = x; break; } } assert!(l <= tt.max); }
                syms.push((s, gi - 1));
                if s == eob { break; }
            }
            t.syms += syms.len() as u64;
            t.per_block_syms.push(syms.len() as u64); t.per_block_run.push(syms.iter().filter(|x| x.0 <= 1).count() as u64);
            // streak and class census
            let mut i = 0usize; let mut prev_run = false;
            while i < syms.len() {
                let (s, g) = syms[i];
                let is_run = s <= 1;
                if is_run != prev_run && i > 0 { t.transitions += 1; }
                prev_run = is_run;
                if !is_run { if s != eob { t.moves += 1; } i += 1; continue; }
                let st = i; let mut val: u64 = 0; let mut w: u64 = 1;
                while i < syms.len() && syms[i].0 <= 1 { val += (syms[i].0 as u64 + 1) * w; w <<= 1; i += 1; }
                let m = (i - st) as u32;
                t.streaks += 1; t.run_digits += m as u64; *t.streak_len.entry(m).or_default() += 1;
                if val <= 64 { t.run_len_le64 += 1; }
                let g0 = g; let g1 = syms[i - 1].1;
                if g1 != g0 { t.streaks_cross += 1; let tb0 = sel[g0 as usize]; if (g0..=g1).any(|x| sel[x as usize] != tb0) { t.streaks_cross_table += 1; } }
                let mut all_eq = true; let mut l0 = None;
                for k in st..i { let tbk = sel[syms[k].1 as usize] as usize; let la = ts[tbk].lens[0]; let lb = ts[tbk].lens[1];
                    t.run_bits += ts[tbk].lens[syms[k].0 as usize] as u64;
                    *t.lens_pair.entry((la, lb)).or_default() += 1;
                    if la == lb { t.digits_eq += 1 } else if (la as i32 - lb as i32).abs() == 1 { t.digits_d1 += 1 } else { t.digits_other += 1 }
                    if la != lb { all_eq = false } else { match l0 { None => l0 = Some(la), Some(x) if x != la => all_eq = false, _ => {} } } }
                if all_eq { t.streaks_eq_single += 1; t.digits_in_eq_streaks += m as u64; if m > 56 / l0.unwrap() as u32 { t.eq_streaks_over_window += 1; } }
            }
            // LUT emulation: greedy over each maximal span of same-table groups
            let mut k = 0usize;
            while k < syms.len() {
                let tb = sel[syms[k].1 as usize] as usize; let tt = &ts[tb];
                let mut e = k; while e < syms.len() && sel[syms[e].1 as usize] as usize == tb { e += 1; }
                let multi = 2 * tt.min <= 10; let triples = 3 * tt.min <= 10;
                let maxc = if triples { 3 } else if multi { 2 } else { 1 };
                let mut p = k;
                while p < e {
                    let s0 = syms[p].0; let l0 = tt.lens[s0 as usize] as u32;
                    t.lookups += 1;
                    if l0 > 10 || s0 >= 256 { t.lookups_slow += 1; if s0 <= 1 { t.lookups_pure_run += 1; t.streak_lookups += 1; } p += 1; continue; }
                    let mut tot = l0; let mut c = 1;
                    while c < maxc && p + c < e { let s = syms[p + c].0; if s >= 256 { break; } let l = tt.lens[s as usize] as u32; if tot + l > 10 { break; } tot += l; c += 1; }
                    let nrun = (p..p + c).filter(|&q| syms[q].0 <= 1).count();
                    if nrun == c { t.lookups_pure_run += 1; if tt.lens[0] == tt.lens[1] { t.pure_run_eq += 1 } else { t.pure_run_noneq += 1 } } else if nrun > 0 { t.lookups_mixed += 1 }
                    if nrun > 0 { t.streak_lookups += 1; }
                    p += c;
                }
                // variant B: a RUN digit in an equal-length table starts one broadword step that takes
                // the whole streak (to the table span's end); everything else greedy as above
                let mut p = k;
                while p < e {
                    let s0 = syms[p].0;
                    if s0 <= 1 && tt.lens[0] == tt.lens[1] {
                        let mut q = p; while q < e && syms[q].0 <= 1 { q += 1; }
                        t.steps_b += 1; t.swar_steps += 1; t.digits_swar += (q - p) as u64; if q - p > 1 { t.swar_steps_multi += 1; }
                        p = q; continue;
                    }
                    let l0 = tt.lens[s0 as usize] as u32;
                    t.steps_b += 1;
                    if l0 > 10 || s0 >= 256 { p += 1; continue; }
                    let mut tot = l0; let mut c = 1;
                    while c < maxc && p + c < e { let s = syms[p + c].0; if s >= 256 { break; } let l = tt.lens[s as usize] as u32; if tot + l > 10 { break; } tot += l; c += 1; }
                    p += c;
                }
                // variants C (eq tables) and D (every table, the family's ceiling): every streak one
                // step, and a packed entry stops before a RUN digit
                for (eqonly, out) in [(true, 0usize), (false, 1usize)] {
                    let elig = |tt: &T| !eqonly || tt.lens[0] == tt.lens[1];
                    let mut p = k; let mut n = 0u64;
                    while p < e {
                        let s0 = syms[p].0;
                        if s0 <= 1 && elig(tt) { let mut q = p; while q < e && syms[q].0 <= 1 { q += 1; } n += 1; p = q; continue; }
                        let l0 = tt.lens[s0 as usize] as u32; n += 1;
                        if l0 > 10 || s0 >= 256 { p += 1; continue; }
                        let mut tot = l0; let mut c = 1;
                        while c < maxc && p + c < e { let s = syms[p + c].0; if s >= 256 || (s <= 1 && elig(tt)) { break; } let l = tt.lens[s as usize] as u32; if tot + l > 10 { break; } tot += l; c += 1; }
                        p += c;
                    }
                    if out == 0 { t.steps_c += n } else { t.steps_d += n }
                }
                k = e;
                let _ = tt.code.len();
            }
        }
    }
    let f = |x: u64, y: u64| 100.0 * x as f64 / y.max(1) as f64;
    println!("blocks\t{}\ngroups\t{}\nsymbols\t{}\nmoves\t{}\nrun_digits\t{} ({:.2}% of symbols)\nstreaks\t{}\ndigits_per_streak\t{:.3}", t.blocks, t.groups, t.syms, t.moves, t.run_digits, f(t.run_digits, t.syms), t.streaks, t.run_digits as f64 / t.streaks as f64);
    println!("groups eq/d1/other\t{} / {} / {} ({:.1}% / {:.1}% / {:.1}%)", t.groups_eq, t.groups_d1, t.groups_other, f(t.groups_eq, t.groups), f(t.groups_d1, t.groups), f(t.groups_other, t.groups));
    println!("run digits in eq/d1/other groups\t{} / {} / {} ({:.1}% / {:.1}% / {:.1}%)", t.digits_eq, t.digits_d1, t.digits_other, f(t.digits_eq, t.run_digits), f(t.digits_d1, t.run_digits), f(t.digits_other, t.run_digits));
    println!("streaks entirely in eq groups of one length\t{} ({:.1}%), digits {} ({:.1}%)", t.streaks_eq_single, f(t.streaks_eq_single, t.streaks), t.digits_in_eq_streaks, f(t.digits_in_eq_streaks, t.run_digits));
    println!("eq streaks longer than one 56-bit window\t{}", t.eq_streaks_over_window);
    println!("streaks crossing a group boundary\t{} ({:.2}%); of which the table changes\t{}", t.streaks_cross, f(t.streaks_cross, t.streaks), t.streaks_cross_table);
    println!("mean RUN digit code length\t{:.3} bits", t.run_bits as f64 / t.run_digits as f64);
    println!("runs of length <= 64\t{:.1}%", f(t.run_len_le64, t.streaks));
    println!("RUN/non-RUN transitions in symbol order\t{}", t.transitions);
    println!("lookups (emulated)\t{}\n  pure RUN\t{} ({:.1}%)\n  mixed\t{} ({:.1}%)\n  slow (>10 bits or 256)\t{}\n  lookups touching a streak\t{} ({:.2} a streak)", t.lookups, t.lookups_pure_run, f(t.lookups_pure_run, t.lookups), t.lookups_mixed, f(t.lookups_mixed, t.lookups), t.lookups_slow, t.streak_lookups, t.streak_lookups as f64 / t.streaks as f64);
    println!("pure RUN lookups in eq tables / other\t{} / {}", t.pure_run_eq, t.pure_run_noneq);
    println!("variant B (eq-table streaks as one broadword step): steps\t{} vs lookups {} ({:+.2}%); broadword steps {} taking {} digits ({:.2} a step); steps taking >1 digit {}", t.steps_b, t.lookups, 100.0*(t.steps_b as f64 / t.lookups as f64 - 1.0), t.swar_steps, t.digits_swar, t.digits_swar as f64 / t.swar_steps as f64, t.swar_steps_multi);
    println!("variant C (every eq-table streak one step, entries stop before RUN): steps {} ({:+.2}%)\nvariant D (every streak in every table one step: the family ceiling): steps {} ({:+.2}%)", t.steps_c, 100.0*(t.steps_c as f64/t.lookups as f64-1.0), t.steps_d, 100.0*(t.steps_d as f64/t.lookups as f64-1.0));
    { let mut r = t.per_block_run.clone(); r.sort(); let mut sy = t.per_block_syms.clone(); sy.sort(); let n = r.len();
      println!("per block RUN digits median/p90/max\t{} / {} / {}; u16 symbol-buffer bytes they occupy median/max\t{} / {}; all symbols median/max\t{} / {}", r[n/2], r[n*9/10], r[n-1], 2*r[n/2], 2*r[n-1], sy[n/2], sy[n-1]); }
    println!("RUN digits by (len RUNA, len RUNB):");
    let mut v: Vec<_> = t.lens_pair.iter().collect(); v.sort_by(|a, b| b.1.cmp(a.1));
    for ((a, b2), n) in v.iter().take(12) { println!("  ({a},{b2})\t{n}\t{:.1}%", f(**n, t.run_digits)); }
    println!("streak length histogram (digits: streaks):");
    for (m, n) in t.streak_len.iter() { if *m <= 12 || *n > 1000 { println!("  {m}\t{n}\t{:.1}%", f(*n, t.streaks)); } }
}

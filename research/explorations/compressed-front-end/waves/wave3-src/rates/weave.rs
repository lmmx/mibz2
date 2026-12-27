//! weave TRACE [name=value ...]: the trace of `base-parts` with the front's parts woven between the lookups, priced by `model`.
//! mode: 0 as it was; bits 1 structure, 2 append, 4 strips beside the lookups. h: quads of lookups a structure step (32 symbols); q: quads for 16 literals;
//! s: strips a quad if positive, quads a strip if negative; lag: symbols the front stays behind; ahead: symbols the lookups may run ahead (0: locked to the batch);
//! glue=0: no cost for giving the lane's registers up and taking them again.
use cfe_sim::{model, trace::{mem_ops, Trace, MARK}};
use iced_x86::{FlowControl, Instruction, InstructionInfoFactory, Mnemonic, Register};
use std::collections::HashMap;
use std::ops::Range;

const BB: u64 = 2048;

struct W<'a> {
    t: &'a Trace,
    n: usize,
    at: Vec<u32>,
    out: Trace,
    /// (kind, slot, order, original) -> new static
    made: HashMap<(u32, u32, u32, u32), u32>,
    /// (kind, slot, order) -> ip, and cold ones
    ips: HashMap<(u32, u32, u32), u64>,
    hot: u64,
    cold: u64,
    /// addresses from .. to move by so much
    moved: Vec<(u64, u64, u64)>,
    fetch: u32,
}

impl W<'_> {
    fn put(&mut self, i: usize, id: u32) {
        self.out.ids.push(id);
        let (a, b) = (self.at[i] as usize, self.at[i + 1] as usize);
        for &x in &self.t.addrs[a..b] {
            let by = self.moved.iter().find(|m| m.0 <= x && x < m.1).map_or(0, |m| m.2);
            self.out.addrs.push(x.wrapping_add(by));
        }
    }
    /// as it stands in its own loop
    fn solo(&mut self, r: Range<usize>, front: bool) {
        for i in r {
            let id = self.t.ids[i];
            if id & MARK == MARK { continue; }
            self.put(i, if front { id + self.n as u32 } else { id });
        }
    }
    /// at a place of a woven loop: hot instructions in the order of the turn, the others elsewhere
    fn woven(&mut self, r: Range<usize>, front: bool, kind: u32, slot: u32, from: u32, is_cold: &dyn Fn(&Instruction) -> bool) -> u32 {
        let mut j = from;
        for i in r {
            let id = self.t.ids[i];
            if id & MARK == MARK { continue; }
            let x = &self.t.insts[id as usize];
            let c = is_cold(x);
            let key = if c { (kind, slot, 10_000 + id) } else { j += 1; (kind, slot, j) };
            let (hot, cold) = (&mut self.hot, &mut self.cold);
            let ip = *self.ips.entry(key).or_insert_with(|| {
                let p = if c { cold } else { hot };
                let v = *p;
                *p += x.len() as u64;
                v
            });
            let out = &mut self.out;
            let new = *self.made.entry((kind, slot, key.2, id)).or_insert_with(|| {
                let mut y = *x;
                y.set_ip(ip);
                y.set_next_ip(ip + x.len() as u64);
                y.set_len(x.len());
                out.insts.push(y);
                out.other.push(front);
                out.insts.len() as u32 - 1
            });
            self.put(i, new);
        }
        j
    }
}

/// a batch of the front
#[derive(Default, Debug, Clone)]
struct Batch {
    pre: Vec<Range<usize>>,
    st: Vec<Range<usize>>,
    mid: Vec<Range<usize>>,
    ap: Vec<Range<usize>>,
    late: Vec<Range<usize>>,
    sp: Vec<Range<usize>>,
    post: Vec<Range<usize>>,
}

/// the target of the backward branch that is taken most among `r`
fn head(t: &Trace, rs: &[Range<usize>]) -> u64 {
    let mut n: HashMap<u64, usize> = HashMap::new();
    for r in rs {
        for i in r.clone() {
            if i + 1 >= r.end { break; }
            let (a, b) = (t.ids[i], t.ids[i + 1]);
            if a & MARK == MARK || b & MARK == MARK { continue; }
            let (x, y) = (&t.insts[a as usize], &t.insts[b as usize]);
            if x.flow_control() == FlowControl::ConditionalBranch && y.ip() < x.ip() { *n.entry(y.ip()).or_default() += 1; }
        }
    }
    n.into_iter().max_by_key(|x| x.1).map_or(0, |x| x.0)
}

fn split(t: &Trace, r: Range<usize>, is: &dyn Fn(&Instruction) -> bool) -> Vec<Range<usize>> {
    let mut v = vec![];
    let mut from = r.start;
    for i in r.clone() {
        let id = t.ids[i];
        if id & MARK == MARK { continue; }
        if is(&t.insts[id as usize]) && i > from { v.push(from..i); from = i; }
        else if is(&t.insts[id as usize]) && i == from && v.is_empty() { v.push(from..from); }
    }
    v.push(from..r.end);
    v
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    // chase=FILE:ADDRESS,ADDRESS: the first and the last instruction of the loop of a chase in another trace, whose first chase goes beside the last block's lookups
    let far: Option<String> = a[1..].iter().find_map(|x| x.strip_prefix("chase=")).map(|x| x.to_string());
    let mut o: HashMap<String, i64> = [("mode", 0), ("h", 2), ("q", 3), ("s", 1), ("lag", 128), ("ahead", 1_000_000), ("glue", 1), ("l1", 5), ("oracle", 0), ("flat", 0), ("jcc", 0), ("pieces", 4), ("rs", 97), ("show", 0), ("dump", 0), ("b", 2048), ("defer", 0), ("beside", 1), ("pf", 0), ("pfmin", 1)].map(|(k, v)| (k.to_string(), v)).into();
    for x in a[1..].iter().filter(|x| !x.starts_with("chase=")) { let (k, v) = x.split_once('=').unwrap(); assert!(o.contains_key(k), "{k}"); o.insert(k.into(), v.parse().unwrap()); }
    #[allow(non_snake_case)] let B = o["b"] as u64;
    let _ = BB;
    let mut t = Trace::load(&a[0]).unwrap();
    let mut f = InstructionInfoFactory::new();
    let n = t.insts.len();
    let ops: Vec<u32> = t.insts.iter().map(|i| mem_ops(&mut f, i).len() as u32).collect();
    let mut at = Vec::with_capacity(t.ids.len() + 1);
    let mut s = 0u32;
    for &id in &t.ids { at.push(s); if id & MARK != MARK { s += ops[id as usize]; } }
    at.push(s);
    assert_eq!(s as usize, t.addrs.len());
    t.other = vec![false; n];
    let mut w = W { n, at, out: Trace { insts: [&t.insts[..], &t.insts[..]].concat(), other: [vec![false; n], vec![true; n]].concat(), ..Default::default() }, t: &t, made: HashMap::new(), ips: HashMap::new(), hot: 0x7000_0000, cold: 0x7100_0000, moved: vec![], fetch: 0 };
    // ---- the other trace's chase: rounds and what comes between them, with its instructions as a second stream of new ones and its memory elsewhere
    struct Far { t: Trace, at: Vec<u32>, first: u32, rounds: Vec<(Range<usize>, bool)>, ops: Vec<u32> }
    let far = far.map(|x| {
        let (p, r) = x.split_once(':').unwrap();
        let (lo, hi) = r.split_once(',').unwrap();
        let h = |s: &str| u64::from_str_radix(s, 16).unwrap();
        let (lo, hi) = (h(lo), h(hi));
        let u = Trace::load(p).unwrap();
        let ops: Vec<u32> = u.insts.iter().map(|i| mem_ops(&mut f, i).len() as u32).collect();
        let mut at = vec![]; let mut s = 0u32;
        for &id in &u.ids { at.push(s); if id & MARK != MARK { s += ops[id as usize]; } }
        at.push(s);
        let is = |k: usize, p: u64| u.ids[k] & MARK != MARK && u.insts[u.ids[k] as usize].ip() == p;
        let from = (0..u.ids.len()).find(|&k| is(k, lo)).unwrap();
        // (the first chase: up to the next mark)
        let end = (from..u.ids.len()).find(|&k| u.ids[k] & MARK == MARK).unwrap();
        let mut rounds = vec![]; let mut k = from;
        while k < end { let e = if is(k, lo) { (k..end).find(|&j| is(j, hi)).unwrap() + 1 } else { (k..end).find(|&j| is(j, lo)).unwrap_or(end) }; rounds.push((k..e, is(k, lo))); k = e; }
        // (what follows the last round is not the chase)
        while rounds.last().is_some_and(|x| !x.1) { rounds.pop(); }
        let first = w.out.insts.len() as u32;
        for i in &u.insts { w.out.insts.push(*i); w.out.other.push(true); }
        Far { t: u, at, first, rounds, ops }
    });
    let far_put = |w: &mut W, u: &Far, r: Range<usize>, slot: Option<(u32, u32)>| -> u32 {
        let mut j = slot.map_or(0, |x| x.1);
        for i in r {
            let id = u.t.ids[i];
            let new = if let Some((s, _)) = slot {
                j += 1;
                let x = &u.t.insts[id as usize];
                let hot = &mut w.hot;
                let ip = *w.ips.entry((9, s, j)).or_insert_with(|| { let v = *hot; *hot += x.len() as u64; v });
                let out = &mut w.out;
                *w.made.entry((9, s, j, id)).or_insert_with(|| { let mut y = *x; y.set_ip(ip); y.set_next_ip(ip + x.len() as u64); out.insts.push(y); out.other.push(true); out.insts.len() as u32 - 1 })
            } else { u.first + id };
            w.out.ids.push(new);
            for a in u.at[i]..u.at[i] + u.ops[id as usize] { w.out.addrs.push(u.t.addrs[a as usize].wrapping_add(1 << 44)); }
        }
        j
    };
    // ---- blocks: from the first mark 1 (or 101) to mark 0
    let mut i = 0;
    let (mode, glue) = (o["mode"], o["glue"] != 0);
    let mut stats = String::new();
    while i < t.ids.len() {
        // (a block: marks 1 7 1 6 6 1 2 [10 2 11 12 2]* 0)
        let end = i + t.ids[i..].iter().position(|&x| x == MARK).unwrap() + 1;
        let marks: Vec<usize> = (i..end).filter(|&k| t.ids[k] & MARK == MARK).collect();
        let id = |k: usize| t.ids[k] & 0xffff;
        let plus = id(marks[0]) - 1;
        let six: Vec<usize> = marks.iter().copied().filter(|&k| id(k) == 6 + plus).collect();
        let two = marks.iter().copied().find(|&k| id(k) == 2 + plus).unwrap();
        let after6 = marks.iter().copied().find(|&k| k > six[six.len() - 1]).unwrap();
        // header and tables, and what comes between lookups and front, as they were
        for k in i..six[0] { if t.ids[k] & MARK == MARK { w.out.ids.push(t.ids[k]); } else { w.solo(k..k + 1, false); } }
        // ---- the lookups' units
        let is_step = |x: &Instruction| x.mnemonic() == Mnemonic::Shrx && x.op0_register() == Register::RAX && x.op1_register() == Register::R8 && x.op2_register() == Register::R10;
        let us = split(&t, six[0]..after6, &is_step);
        let enter = us[0].clone();
        let look = &us[1..];
        let ip0 = t.insts[t.ids[look[0].start] as usize].ip();
        let quad: Vec<bool> = look.iter().map(|r| t.insts[t.ids[r.start] as usize].ip() == ip0).collect();
        // where each stores
        let sym: Vec<u64> = look.iter().map(|r| {
            r.clone().find(|&k| { let id = t.ids[k]; id & MARK != MARK && { let x = &t.insts[id as usize]; x.mnemonic() == Mnemonic::Mov && x.memory_base() == Register::R11 && x.memory_index() == Register::RBX && x.op1_register() == Register::EAX } }).map(|k| t.addrs[w.at[k] as usize]).unwrap()
        }).collect();
        let base = sym[0];
        // the hot part of the loop of lookups
        let hi = look.iter().flat_map(|r| r.clone()).filter(|&k| t.ids[k] & MARK != MARK).map(|k| &t.insts[t.ids[k] as usize]).filter(|x| x.mnemonic() == Mnemonic::Jne).map(|x| x.ip()).filter(|&p| p > ip0).min().unwrap();
        let cold_l = move |x: &Instruction| x.ip() < ip0 || x.ip() > hi;
        // ---- the front's batches
        let fm: Vec<usize> = marks.iter().copied().filter(|&k| k >= two).chain([end]).collect();
        let mut bs: Vec<Batch> = vec![];
        let mut pend: Vec<Range<usize>> = vec![];
        let regions = |want: u32| -> Vec<Range<usize>> { fm.windows(2).filter(|x| id(x[0]) == want + plus).map(|x| x[0]..x[1]).collect() };
        let (h10, h11, h12) = (head(&t, &regions(10)), head(&t, &regions(11)), head(&t, &regions(12)));
        let _ = h11;
        for x in fm.windows(2) {
            let r = x[0]..x[1];
            match id(x[0]).wrapping_sub(plus) {
                10 => {
                    bs.push(Batch { pre: std::mem::take(&mut pend), ..Default::default() });
                    let b = bs.last_mut().unwrap();
                    // (the loop closes with `cmp` and `jb`: what comes after the last of them is the function's end)
                    let v = split(&t, r, &|x| x.ip() == h10);
                    b.pre.push(v[0].clone());
                    b.st = v[1..].to_vec();
                    let len = |r: &Range<usize>| r.end - r.start;
                    let l = len(&b.st[0]);
                    let last = b.st.last_mut().unwrap();
                    if len(last) > l { b.mid.push(last.start + l..last.end); *last = last.start..last.start + l; }
                }
                11 => {
                    let b = bs.last_mut().unwrap();
                    b.mid.append(&mut pend);
                    let is_h = |x: &Instruction| x.mnemonic() == Mnemonic::Vpand && x.memory_base() == Register::R9 && x.memory_index() == Register::None && x.memory_displacement64() == 0;
                    let is_l = |x: &Instruction| x.mnemonic() == Mnemonic::Vpbroadcastb && x.memory_base() == Register::R9 && x.memory_index() == Register::None;
                    let v = split(&t, r, &|x| is_h(x) || is_l(x));
                    b.mid.push(v[0].clone());
                    b.ap = v[1..].to_vec();
                    // the last literal's end: after its `jb` (not taken)
                    let last = b.ap.last_mut().unwrap();
                    let cut = last.clone().rev().find(|&k| t.insts[t.ids[k] as usize].mnemonic() == Mnemonic::Jb && t.insts[t.ids[k - 1] as usize].mnemonic() == Mnemonic::Cmp).map_or(last.end, |k| k + 1);
                    b.late.push(cut..last.end);
                    *last = last.start..cut;
                }
                12 => {
                    let b = bs.last_mut().unwrap();
                    b.late.append(&mut pend);
                    let v = split(&t, r.clone(), &|x| x.ip() == h12);
                    b.late.push(v[0].clone());
                    if v.len() > 1 {
                        b.sp = v[1..].to_vec();
                        let last = b.sp.last_mut().unwrap();
                        let cut = last.clone().rev().find(|&k| t.insts[t.ids[k] as usize].mnemonic() == Mnemonic::Jns).map_or(last.end, |k| k + 1);
                        b.post.push(cut..last.end);
                        *last = last.start..cut;
                    }
                }
                _ => pend.push(r),
            }
        }
        let nb = bs.len();
        // ---- the weaving
        let q = |k: usize| k < look.len();
        let mut li = 0usize;
        let mut away = false;
        let where_ = |li: usize| if li < look.len() { sym[li] - base } else { u64::MAX };
        let leave = look[look.len() - 1].clone();
        // (the lane's way in and out again: what the first entry and the last exit ran, about)
        let give = {
            let r = leave.clone();
            let k = r.clone().find(|&k| { let x = &t.insts[t.ids[k] as usize]; x.mnemonic() == Mnemonic::Mov && x.op0_register() == Register::RBX && x.memory_base() == Register::RSP && x.memory_displacement64() == 0 }).unwrap();
            let e = (k..r.end).find(|&k| t.insts[t.ids[k] as usize].mnemonic() == Mnemonic::Ret).unwrap();
            k..e
        };
        let take = {
            let r = enter.clone();
            let k = r.clone().rev().find(|&k| t.ids[k] & MARK != MARK && t.insts[t.ids[k] as usize].mnemonic() == Mnemonic::Push).unwrap();
            k - 5..r.end
        };
        let (mut glues, mut turns, mut solo_q, mut stretches) = (0, 0, 0, 0);
        w.out.ids.push(MARK | (50 + plus));
        if mode == 0 { w.out.ids.pop(); w.out.ids.push(MARK | (6 + plus)); }
        let mut fr = 0;
        let last_block = plus == 0;
        if let (Some(u), true) = (&far, last_block) {
            w.out.ids.pop();
            w.out.ids.push(MARK | 60);
            if o["beside"] == 0 { for (r, _) in &u.rounds { far_put(&mut w, u, r.clone(), None); } fr = u.rounds.len(); }
        }
        w.solo(enter.clone(), false);
        if let (Some(u), true) = (&far, last_block) {
            stats += &format!("chase: {} rounds\n", u.rounds.iter().filter(|x| x.1).count());
            // `beside`: rounds for each quad of lookups, in quarters: 4 is one
            let mut part = 0; let mut from = 0;
            while fr < u.rounds.len() && q(li) {
                for y in 0..4 {
                    if q(li) { w.woven(look[li].clone(), false, 9, 100 + (part * 8 + y) as u32, 0, &cold_l); li += 1; }
                    for _ in 0..o["beside"] {
                        if fr < u.rounds.len() && !u.rounds[fr].1 { far_put(&mut w, u, u.rounds[fr].0.clone(), None); fr += 1; }
                        if fr >= u.rounds.len() { continue; }
                        // (a round in 16 parts)
                        let r = u.rounds[fr].0.clone();
                        let len = r.end - r.start;
                        let to = len * (part + 1) / 16;
                        from = far_put(&mut w, u, r.start + from as usize..r.start + to, Some((part as u32, from)));
                        part += 1;
                        if part == 16 { (part, from) = (0, 0); fr += 1; }
                    }
                }
            }
            stats += &format!("chase: {} rounds beside {} of {} lookups\n", fr, li, look.len());
            while fr < u.rounds.len() { let r = u.rounds[fr].0.clone(); far_put(&mut w, u, r.start + from as usize..r.end, None); from = 0; fr += 1; }
        }
        // ---- the roots' lines that this block's lookups touch, to be fetched after the front has run alone
        let mut hits: HashMap<u64, u32> = HashMap::new();
        for r in look { for i in r.clone() { let x = &t.insts[t.ids[i] as usize]; if x.mnemonic() == Mnemonic::Movzx && x.memory_base() == Register::R10 && x.memory_index() == Register::RAX && x.op0_register() == Register::EBP { *hits.entry(t.addrs[w.at[i] as usize] >> 6).or_default() += 1; } } }
        let mut lines: Vec<u64> = hits.iter().filter(|x| *x.1 >= o["pfmin"] as u32).map(|x| *x.0).collect();
        lines.sort();
        if o["pf"] != 0 { stats += &format!("roots: {} lines touched, {} fetched each time\n", hits.len(), lines.len()); }
        if w.fetch == 0 {
            let mut d = iced_x86::Decoder::with_ip(64, &[0x0f, 0x18, 0x09], 0x7300_0000, iced_x86::DecoderOptions::NONE);
            w.out.insts.push(d.decode()); w.out.other.push(false);
            w.fetch = w.out.insts.len() as u32 - 1;
        }
        let mut due = lines.len();
        macro_rules! fetch { ($n:expr) => { for _ in 0..$n { if due < lines.len() { w.out.ids.push(w.fetch); w.out.addrs.push(lines[due] << 6); due += 1; } } } }
        macro_rules! lane { () => { if away { if o["pf"] != 0 { due = 0; if o["pf"] >= 64 { fetch!(9999); } } if glue { w.solo(give.clone(), false); w.solo(take.clone(), false); glues += 1; } away = false; } } }
        macro_rules! quads { ($until:expr) => {
            if q(li) && where_(li) < $until { stretches += 1; }
            while q(li) && where_(li) < $until { lane!(); loop { w.solo(look[li].clone(), false); li += 1; fetch!(o["pf"]); if !q(li) || quad[li] { break; } } solo_q += 1; }
        } }
        macro_rules! front { ($v:expr) => { for r in $v { if r.end > r.start { w.solo(r.clone(), true); away = true; } } } }
        let none = |_: &Instruction| false;
        let lag = o["lag"] as u64;
        if mode == 0 || (far.is_some() && last_block) { while q(li) { w.solo(look[li].clone(), false); li += 1; } }
        // ---- the state's arrays, to be moved for each batch where structure runs ahead of append
        let words = bs[0].st[0].clone().find(|&k| { let x = &t.insts[t.ids[k] as usize]; x.mnemonic() == Mnemonic::Mov && x.memory_displacement64() == 0x34e0 }).map(|k| t.addrs[w.at[k] as usize]).unwrap_or_else(|| { assert!(o["defer"] == 0); 0x34e0 });
        let state = words - 0x34e0;
        let mut kept = vec![];
        let (mut p0, mut p1) = (0u64, 0u64);
        for b in &bs {
            let lits = b.ap.len() as u64 * 16 / 17;
            kept.push((p0, p1));
            p0 += 2 * lits;
            p1 += 512 + b.sp.len() as u64 * 6;
        }
        let defer = o["defer"] != 0;
        let shift = |k: usize| -> Vec<(u64, u64, u64)> { if !defer { return vec![]; } vec![(state + 0x300, state + 0x13a0, (1u64 << 40).wrapping_add(kept[k].0).wrapping_sub(state).wrapping_add(state)), (state + 0x34e0, state + 0x3900, (1u64 << 41) + kept[k].1)] };
        if defer {
            stats += &format!("kept for a block: pairs {p0}, words and sets {p1} bytes\n");
            let (h, pieces) = (o["h"] as usize, o["pieces"] as usize);
            w.solo(bs[0].pre.last().unwrap().clone(), true);
            for k in 0..nb {
                w.moved = shift(k);
                // (no call between batches)
                for (j, r) in bs[k].st.iter().enumerate() {
                    let need = k as u64 * B + 32 * (j as u64 + 1) + lag + 64;
                    if q(li) && where_(li) < need { quads!(need + if o["ahead"] < 2048 { o["ahead"] as u64 } else { 0 }); }
                    if !q(li) { front!(std::slice::from_ref(r)); continue; }
                    turns += 1;
                    let len = r.end - r.start;
                    let parts = h * pieces;
                    let mut from = 0;
                    for p in 0..parts {
                        for x in 0..4 / pieces { if q(li) { w.woven(look[li].clone(), false, 1, (p * 8 + x) as u32, 0, &cold_l); li += 1; } }
                        let to = len * (p + 1) / parts;
                        from = w.woven(r.start + from as usize..r.start + to, true, 1, (p * 8 + 7) as u32, from, &none);
                    }
                }
            }
            quads!(u64::MAX);
        }
        for k in 0..nb {
            w.moved = shift(k);
            let done = (k as u64 + 1) * B + lag;
            let limit = done.saturating_add(o["ahead"] as u64).saturating_add(B);
            if mode != 0 && !defer { quads!(done); }
            let mark_ = |w: &mut W, x: u32| if mode == 0 { w.out.ids.push(MARK | (x + plus)); };
            // ---- structure
            mark_(&mut w, 2);
            front!(&bs[k].pre);
            mark_(&mut w, 10);
            let (h, pieces) = (o["h"] as usize, o["pieces"] as usize);
            let mut j = if defer { bs[k].st.len() } else { 0 };
            if mode & 1 != 0 && !defer {
                lane!();
                while j < bs[k].st.len() && q(li) && where_(li) < limit {
                    turns += 1;
                    let r = bs[k].st[j].clone();
                    let len = r.end - r.start;
                    let parts = h * pieces;
                    let mut from = 0;
                    for p in 0..parts {
                        // (`pieces` to a quad: 4 is one after each lookup, 2 after every second)
                        for x in 0..4 / pieces { if q(li) { w.woven(look[li].clone(), false, 1, (p * 8 + x) as u32, 0, &cold_l); li += 1; fetch!(o["pf"]); } }
                        let to = len * (p + 1) / parts;
                        from = w.woven(r.start + from as usize..r.start + to, true, 1, (p * 8 + 7) as u32, from, &none);
                    }
                    j += 1;
                }
            }
            front!(&bs[k].st[j..]);
            // ---- append
            mark_(&mut w, 2);
            front!(&bs[k].mid);
            mark_(&mut w, 11);
            let mut j = 0;
            let ap = &bs[k].ap;
            if mode & 2 != 0 {
                lane!();
                let q4 = 4 * o["q"] as usize;
                let head = |r: &Range<usize>| t.insts[t.ids[r.start] as usize].mnemonic() == Mnemonic::Vpand;
                let l0 = ap.iter().flat_map(|r| r.clone()).map(|k| t.insts[t.ids[k] as usize].ip()).next().unwrap();
                // (the loop: from the turn's first instruction to its `jb`)
                let jb = ap.iter().flat_map(|r| r.clone()).map(|k| &t.insts[t.ids[k] as usize]).filter(|x| x.mnemonic() == Mnemonic::Jb && x.near_branch64() == l0).map(|x| x.ip()).next().unwrap_or(l0 + 1100);
                let cold_a = move |x: &Instruction| x.ip() < l0 || x.ip() > jb;
                while j < ap.len() && q(li) && where_(li) < limit {
                    turns += 1;
                    let mut e = 0;
                    if head(&ap[j]) { w.woven(ap[j].clone(), true, 2, 900, 0, &cold_a); j += 1; }
                    for y in 0..q4 {
                        if q(li) { w.woven(look[li].clone(), false, 2, y as u32, 0, &cold_l); li += 1; fetch!(o["pf"]); }
                        let to = 16 * (y + 1) / q4;
                        while e < to {
                            if j < ap.len() && head(&ap[j]) && e > 0 { w.woven(ap[j].clone(), true, 2, 901 + e as u32, 0, &cold_a); j += 1; }
                            if j < ap.len() { w.woven(ap[j].clone(), true, 2, 100 + e as u32, 0, &cold_a); j += 1; }
                            e += 1;
                        }
                    }
                }
            }
            front!(&ap[j..]);
            // ---- strips
            mark_(&mut w, 2);
            front!(&bs[k].late);
            mark_(&mut w, 12);
            let mut j = 0;
            let sp = &bs[k].sp;
            if mode & 4 != 0 && !sp.is_empty() {
                lane!();
                let s = o["s"];
                let (per, qs) = if s > 0 { (s as usize, 1) } else { (1, -s as usize) };
                while j < sp.len() && q(li) {
                    turns += 1;
                    // `per` strips over `qs` quads, a piece after each lookup
                    let all = 4 * qs;
                    let mut from = 0;
                    let mut u = 0;
                    for p in 0..all {
                        if q(li) { w.woven(look[li].clone(), false, 4, p as u32, 0, &cold_l); li += 1; fetch!(o["pf"]); }
                        let to = per * 1000 * (p + 1) / all;
                        while u * 1000 < to && j < sp.len() {
                            let r = sp[j].clone();
                            let len = r.end - r.start;
                            let e = (len * (to - u * 1000).min(1000)) / 1000;
                            from = w.woven(r.start + from as usize..r.start + e, true, 4, 100 + (p * 8 + u) as u32, from, &none);
                            if e == len { u += 1; j += 1; from = 0; } else { break; }
                        }
                    }
                }
            }
            front!(&sp[j..]);
            mark_(&mut w, 2);
            front!(&bs[k].post);
        }
        if mode != 0 { quads!(u64::MAX); }
        w.moved.clear();
        let _ = due;
        front!(&pend);
        w.out.ids.push(MARK);
        let _ = marks;
        stats += &format!("block: {nb} batches, {} quads, {turns} turns, {solo_q} quads alone in {stretches} stretches, {glues} glues\n", quad.iter().filter(|x| **x).count());
        i = end;
    }
    if o["dump"] > 0 {
        let k = w.out.ids.iter().position(|&x| x != MARK && x as usize >= 2 * n && x & MARK != MARK).unwrap() + 20000;
        for &x in w.out.ids[k..].iter().take(o["dump"] as usize) { if x & MARK == MARK { println!("mark"); continue; } let y = &w.out.insts[x as usize]; println!("{:x} {} {}", y.ip(), if w.out.other[x as usize] { "     F" } else { "L" }, y); }
    }
    let mut c = model::Config::default();
    (c.l1, c.oracle, c.flat, c.jcc, c.rs) = (o["l1"] as u64, o["oracle"] != 0, o["flat"] != 0, o["jcc"] != 0, o["rs"] as usize);
    let r = model::run(&w.out, &c);
    print!("{stats}{}", r.table());
    if o["show"] > 0 {
        // misses by instruction as it stood in the trace: text of the instruction, and which stream
        let mut v: HashMap<(bool, String), (u64, u64, u64)> = HashMap::new();
        for (k, &m) in r.miss.iter().enumerate() { let e = v.entry((w.out.other[k], format!("{}", w.out.insts[k]))).or_default(); e.0 += m; e.1 += r.per[k].0; e.2 += r.per[k].2; }
        let mut v: Vec<_> = v.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1.0));
        for x in v.iter().take(o["show"] as usize) { println!("{:7} {:7} {:6} {} {}", x.1.0, x.1.1, x.1.2, if x.0.0 { "front " } else { "lookup" }, x.0.1); }
        // mispredicts: by stream and the branch's kind (and the instruction before it, which says what is tested)
        let mut b: HashMap<String, (u64, u64)> = HashMap::new();
        for (k, &m) in r.wrong.iter().enumerate() { let x = &w.out.insts[k]; if x.flow_control() == FlowControl::Next { continue; }
            let hot = if x.ip() >= 0x7100_0000 && x.ip() < 0x7200_0000 { "cold" } else if x.ip() >= 0x7000_0000 && x.ip() < 0x7100_0000 { "woven" } else { "alone" };
            let e = b.entry(format!("{} {hot} {:?}", if w.out.other[k] { "front " } else { "lookup" }, x.mnemonic())).or_default(); e.0 += m; e.1 += r.per[k].0; }
        let mut b: Vec<_> = b.into_iter().filter(|x| x.1.0 > 9).collect(); b.sort_by_key(|x| std::cmp::Reverse(x.1.0));
        for x in b { println!("  wrong {:5} of {:7} (both blocks) {}", x.1.0, x.1.1, x.0); }
        for s in [false, true] { println!("{} misses {}", if s { "front" } else { "lookup" }, v.iter().filter(|x| x.0.0 == s).map(|x| x.1.0).sum::<u64>()); }
    }
    let g: Vec<(u32, &model::Totals)> = r.regions.iter().filter(|x| *x.0 < 100 && ![1, 7].contains(x.0)).map(|x| (*x.0, x.1)).collect();
    println!("SUM {} {} {} {} {} {}", a[1..].join(","), g.iter().map(|x| x.1.cycles).sum::<u64>(), g.iter().map(|x| x.1.slots).sum::<u64>(), g.iter().map(|x| x.1.missed).sum::<u64>(), g.iter().map(|x| x.1.miss1).sum::<u64>(), g.iter().map(|x| x.1.miss2).sum::<u64>());
}

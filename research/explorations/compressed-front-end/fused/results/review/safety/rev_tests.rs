//! review harness: one decoder with the lane, one without, over sequences of made blocks, every buffer of theirs between closed pages
use super::*;
use crate::joined::closed::{closed, FILL, START};
use std::sync::atomic::Ordering::Relaxed;

pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub(crate) fn one(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

#[derive(Default, Clone)]
struct W {
    b: Vec<u8>,
    n: usize,
}
impl W {
    fn put(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            if self.n % 8 == 0 {
                self.b.push(0);
            }
            *self.b.last_mut().unwrap() |= ((v >> i & 1) as u8) << (7 - self.n % 8);
            self.n += 1;
        }
    }
    fn lens(&mut self, l: &[u8], rng: &mut Rng, wander: bool) {
        let mut at = l[0];
        self.put(at.into(), 5);
        for &x in l {
            if wander && rng.one(20) {
                for _ in 0..rng.below(60) {
                    let up = at == 1 || at < 20 && rng.one(2);
                    self.put(if up { 2 } else { 3 }, 2);
                    at = if up { at + 1 } else { at - 1 };
                }
            }
            while at != x {
                self.put(if at < x { 2 } else { 3 }, 2);
                at = if at < x { at + 1 } else { at - 1 };
            }
            self.put(0, 1);
        }
    }
}

/// Lengths of `alpha` symbols: a complete tree of random shape; or that with some changed at random (too many codes, too few)
pub(crate) fn tree(rng: &mut Rng, alpha: usize) -> Vec<u8> {
    let kind = rng.below(6);
    let mut l = vec![0u8];
    let low = [0, 0, 6, 9, 0, 3][kind];
    while l.len() < alpha {
        let i = match kind {
            // long chains
            1 => l.len() - 1 - rng.below(2.min(l.len())),
            _ => rng.below(l.len()),
        };
        if l[i] >= 20 {
            if l.iter().all(|&x| x >= 20) {
                break;
            }
            let i = l.iter().position(|&x| x < 20).unwrap();
            l[i] += 1;
            let x = l[i];
            l.push(x);
            continue;
        }
        if l[i] > low && kind > 1 && rng.one(2) && l.iter().any(|&x| x < l[i]) {
            continue;
        }
        l[i] += 1;
        let x = l[i];
        l.push(x);
    }
    // shuffled, the shortest first for the run symbols, the longest to the end symbol
    for i in (1..l.len()).rev() {
        l.swap(i, rng.below(i + 1));
    }
    if !rng.one(4) {
        for to in 0..2 {
            let i = (to..alpha).min_by_key(|&i| l[i]).unwrap();
            l.swap(i, to);
        }
        let i = (2..alpha).max_by_key(|&i| l[i]).unwrap();
        l.swap(i, alpha - 1);
    }
    if rng.one(4) {
        for _ in 0..1 + rng.below(8) {
            l[rng.below(alpha)] = 1 + rng.below(20) as u8;
        }
    }
    l
}

/// Every code that can be met: from, to (20 bits), symbol, code, length; in order
fn codes(l: &[u8]) -> Vec<(u32, u32, usize)> {
    let (mut v, mut code) = (Vec::new(), 0u64);
    for n in 1..=20u32 {
        for (s, _) in l.iter().enumerate().filter(|x| u32::from(*x.1) == n) {
            if code < 1 << n {
                v.push(((code as u32) << (20 - n), ((code + 1) as u32) << (20 - n), s));
            }
            code += 1;
        }
        code <<= 1;
    }
    v
}

struct Made {
    d: Vec<u8>,
    bit: u64,
    end: u64,
    /// where the header ends
    head: u64,
    syms: usize,
}

std::thread_local! { static FORCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

fn block(rng: &mut Rng, level: usize) -> Made {
    let max = 100_000 * level;
    let kinds = match rng.below(8) {
        0 => 1 + rng.below(4),
        1 => 250 + rng.below(7),
        2 => 255,
        3 => 28 + rng.below(8),
        4 => 60 + rng.below(10),
        5 => 92 + rng.below(8),
        _ => 1 + rng.below(255),
    }
    .min(256);
    let kinds = if FORCE.get() { 256 } else { kinds };
    let mut used: Vec<u8> = (0..=255).collect();
    while used.len() > kinds {
        used.remove(rng.below(used.len()));
    }
    let mut w = W::default();
    let bit = 64 + rng.below(9);
    (0..bit).for_each(|_| w.put(rng.next() & 1, 1));
    w.put(0x3141_5926_5359, 48);
    w.put(rng.next() & 0xffff_ffff, 32);
    let target = match rng.below(5) {
        0 => rng.below(max / 2) + 1,
        1 => max + rng.below(3) - 1,
        _ => max * (75 + rng.below(25)) / 100,
    };
    let p = if rng.one(30) { rng.below(max + 12) } else { rng.below(target) };
    w.put(p as u64, 25);
    let mut rows = [0u16; 16];
    used.iter().for_each(|&b| rows[usize::from(b >> 4)] |= 0x8000 >> (b & 15));
    w.put(rows.iter().fold(0, |v, r| v << 1 | u64::from(*r != 0)), 16);
    rows.iter().filter(|r| **r != 0).for_each(|r| w.put((*r).into(), 16));
    let tables = 2 + rng.below(5);
    let all: Vec<Vec<u8>> = (0..tables).map(|_| tree(rng, kinds + 2)).collect();
    let of: Vec<_> = all.iter().map(|l| codes(l)).collect();
    let all_of: Vec<Vec<bool>> = of.iter().map(|o| (0..kinds + 2).map(|s| o.iter().any(|c| c.2 == s)).collect()).collect();
    // ---- symbols, by a deck of ways
    let most_syms = match rng.below(4) {
        0 => rng.below(max / 3) + 1,
        _ => max * 32 / 100 - rng.below(4000).min(max / 100),
    };
    let stay = [1, 1, 2, 40][rng.below(4)];
    let deep = rng.below(3);
    let lits = [2, 3, 5, 1][rng.below(4)];
    let long = 1 + rng.below(19);
    let (mut sel, mut t, mut syms, mut n) = (Vec::new(), 0, Vec::<(usize, usize)>::new(), 0usize);
    let mut digits = 0u32;
    let mut turn = 0;
    // ---- blocks that the front may take: runs of widths, each a literal and its digits
    let good = !rng.one(4);
    let mut queue: Vec<usize> = Vec::new(); // (reversed)
    let far = [30, 300][rng.below(2)];
    let (wide, narrow) = (20 + rng.below(far), rng.below(4));
    let share = [5, 20, 60, 100][rng.below(4)];
    while good && n < target && syms.len() < 299_000 * level {
        if queue.is_empty() {
            let w = match rng.below(20) {
                0..=6 => [1, 1, 2, 16][narrow],
                7..=11 => 1 + rng.below(16),
                12..=14 => 14 + rng.below(6),
                _ if rng.one(50) => 1 + rng.below(3000),
                _ => 1 + rng.below(wide),
            }
            .min(target - n);
            n += w;
            let lit = if kinds < 2 {
                None
            } else if rng.below(100) < share && of[t].len() > 3 {
                let x = rng.below(1 << 20) as u32;
                let i = of[t].partition_point(|c| c.0 <= x);
                Some(if i > 0 && (2..=kinds).contains(&of[t][i - 1].2) { of[t][i - 1].2 } else { 2 + rng.below(kinds - 1) })
            } else {
                Some(2 + rng.below((kinds - 1).min(14)))
            };
            let mut left = w;
            let mut q = Vec::new();
            if let (Some(l), false) = (lit, syms.is_empty() && rng.one(2)) {
                q.push(l);
                left -= 1;
            }
            while left > 0 {
                let d = 2 - left % 2;
                q.push(d - 1);
                left = (left - d) / 2;
            }
            q.reverse();
            queue = q;
        }
        while let Some(s) = queue.pop() {
            if syms.len() % 50 == 0 {
                if rng.one(stay) {
                    t = (t + 1 + rng.below(tables - 1)) % tables;
                }
                sel.push(t);
            }
            syms.push((t, s));
        }
    }
    if good {
        // what a table has no code for becomes what it has
        for (t, s) in &mut syms {
            if all_of[*t][*s] { continue }
            *s = (2..=kinds).find(|&x| all_of[*t][x]).or((0..2).find(|&x| all_of[*t][x])).unwrap_or(*s);
        }
        if let Some(i) = syms.iter().position(|&(t, s)| !all_of[t][s]) { syms.truncate(i); sel.truncate(i.div_ceil(50)); if sel.is_empty() { sel.push(0) } }
    }
    while !good && n < target && syms.len() < most_syms {
        if syms.len() % 50 == 0 {
            if rng.one(stay) {
                t = (t + 1 + rng.below(tables - 1)) % tables;
            }
            sel.push(t);
        }
        if rng.one(4000) {
            turn = rng.below(4);
        }
        let mut s = 0;
        for _ in 0..40 {
            let want = match turn {
                1 => rng.below(2),
                _ if rng.one(lits) && deep > 0 => 2 + rng.below(kinds.min(40 * deep * deep)),
                _ => {
                    let x = rng.below(1 << 20) as u32;
                    let i = of[t].partition_point(|c| c.0 <= x);
                    if i == 0 || of[t][i - 1].1 <= x { continue }
                    of[t][i - 1].2
                }
            };
            if want <= kinds && of[t].iter().any(|c| c.2 == want) && !(want < 2 && digits >= long as u32) {
                s = want + 1;
                break;
            }
        }
        if s == 0 {
            // whatever there is but the end
            match of[t].iter().find(|c| c.2 <= kinds && (c.2 > 1 || digits < 20)) {
                Some(c) => s = c.2 + 1,
                None => break,
            }
        }
        let s = s - 1;
        if s < 2 {
            n += (1 + s) << digits;
            digits += 1;
        } else {
            n += 1;
            digits = 0;
        }
        syms.push((t, s));
    }
    if syms.len() % 50 == 0 && sel.len() * 50 == syms.len() {
        sel.push(t);
    }
    let last = *sel.last().unwrap();
    // (as many again as anybody may claim)
    let more = match rng.below(8) {
        0 => rng.below(40),
        1 if rng.one(3) => 18_002usize.saturating_sub(sel.len()),
        2 if rng.one(3) => rng.below(32_767 - sel.len().min(32_000)),
        _ => 0,
    }
    .min(32_767 - sel.len());
    let claim = sel.len() + more;
    (0..more).for_each(|_| sel.push(rng.below(tables)));
    w.put(tables as u64, 3);
    w.put(claim as u64, 15);
    let mut order: Vec<usize> = (0..tables).collect();
    for &t in &sel {
        let j = order.iter().position(|&x| x == t).unwrap();
        order[..=j].rotate_right(1);
        w.put((2 << j) - 2, j as u32 + 1);
    }
    let wander = rng.one(8);
    all.iter().for_each(|l| w.lens(l, rng, wander));
    let (head, count) = (w.n as u64, syms.len());
    let by: Vec<Vec<Option<(u32, u8)>>> = (0..tables)
        .map(|t| {
            (0..kinds + 2)
                .map(|s| of[t].iter().find(|c| c.2 == s).map(|c| (c.0 >> (20 - all[t][s]), all[t][s])))
                .collect()
        })
        .collect();
    for (t, s) in syms {
        let (c, l) = by[t][s].unwrap();
        w.put(c.into(), l.into());
    }
    if let Some((c, l)) = by[last][kinds + 1] {
        w.put(c.into(), l.into());
    }
    let end = w.n as u64;
    let tail = match rng.below(4) {
        0 => 0,
        1 => rng.below(20),
        2 => rng.below(300),
        _ => 3000,
    };
    (0..tail).for_each(|_| w.put(rng.next() & 255, 8));
    Made { d: w.b, bit: bit as u64, end, head, syms: count }
}

fn output(plan: &Option<Plan>, buf: &Buffer, k: Kernels) -> Option<(u64, u32, usize, u32, Option<u32>, Vec<u8>)> {
    let p = plan.as_ref()?;
    let mut dst = vec![0; p.len];
    let crc = buf.finish(&mut dst, k);
    Some((p.end, p.level, p.len, p.crc, crc, dst))
}

pub(crate) fn env(n: &str, d: u64) -> u64 {
    std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// Blocks at the borders: codes of 17 to 20 bits only, a table's change each group or never, all the selectors there may be, chunks used up; no end
/// symbol or one at the last place
fn worst(rng: &mut Rng, level: usize) -> Made {
    let max = 100_000 * level;
    let shape = if level == 1 { rng.below(6) } else { 1 + rng.below(4) };
    let kinds = if shape % 5 == 0 { 250 + rng.below(6) } else { [255, 254, 250, 200, 33, 65, 97, 3][rng.below(8)] };
    let mut w = W::default();
    let bit = 64 + rng.below(9);
    (0..bit).for_each(|_| w.put(1, 1));
    w.put(0x3141_5926_5359, 48);
    w.put(rng.next() & 0xffff_ffff, 32);
    w.put(rng.below(5000) as u64, 25);
    let mut rows = [0u16; 16];
    (0..kinds).for_each(|b| rows[b >> 4] |= 0x8000 >> (b & 15));
    w.put(rows.iter().fold(0, |v, r| v << 1 | u64::from(*r != 0)), 16);
    rows.iter().filter(|r| **r != 0).for_each(|r| w.put((*r).into(), 16));
    let tables = 2 + rng.below(5);
    let deep = [20, 20, 19, 17, 9, 10][rng.below(6)];
    let runs = [deep, 2, 3, 0][rng.below(4)];
    let all: Vec<Vec<u8>> = (0..tables).map(|t| (0..kinds + 2).map(|s| if s >= 2 { deep } else if runs == 0 { [2, 3, 4][t % 3] } else { runs }).collect()).collect();
    let of: Vec<_> = all.iter().map(|l| codes(l)).collect();
    let mut syms: Vec<usize> = Vec::new();
    match shape {
        // chunks used up beside the lane
        0 | 5 => {
            (0..4100 + rng.below(1000)).for_each(|_| syms.push(2 + rng.below(kinds - 1)));
            let wide = 2 + rng.below(3);
            while syms.len() < max / 3 { syms.push(if rng.one(4000) { 2 + rng.below(kinds - 1) } else { 2 + rng.below(wide) }.min(kinds)); (0..4).for_each(|_| syms.push(0)); }
        }
        1 => while syms.len() < max * 9 / 10 { syms.push(2 + rng.below(kinds - 1)) },
        2 => while syms.len() < max * 9 / 10 { syms.push(kinds) },
        3 => while syms.len() < max / 2 { syms.push(2 + rng.below(kinds - 1)); if rng.one(4) { syms.push(rng.below(2)) } },
        _ => while syms.len() < max / 3 { syms.push(2 + rng.below(kinds.min(20) - 1)); if rng.one(2) { syms.push(rng.below(2)); syms.push(rng.below(2)) } },
    }
    // (few enough for a front beside the lane)
    if shape % 5 == 0 { syms.truncate(max * 31 / 100 - 60 - rng.below(3000)) } else if !rng.one(4) { syms.truncate(max * (5 + rng.below(27)) / 100 - 60) }
    let turn = [1, 1, 2, 30, 60, 5000][rng.below(6)];
    let mut sel: Vec<usize> = (0..syms.len().div_ceil(50)).map(|i| i / turn % tables).collect();
    let closes = rng.one(2) && syms.len() % 50 != 0;
    let more = [0, 0, 1, 0, 1, 18_002usize.saturating_sub(sel.len())][rng.below(6)];
    (0..more).for_each(|i| sel.push((i / turn + 1) % tables));
    w.put(tables as u64, 3);
    w.put(sel.len() as u64, 15);
    let mut order: Vec<usize> = (0..tables).collect();
    for &t in &sel {
        let j = order.iter().position(|&x| x == t).unwrap();
        order[..=j].rotate_right(1);
        w.put((2 << j) - 2, j as u32 + 1);
    }
    all.iter().for_each(|l| w.lens(l, rng, false));
    let (head, count) = (w.n as u64, syms.len());
    let by: Vec<Vec<(u32, u8)>> = (0..tables).map(|t| (0..kinds + 2).map(|s| of[t].iter().find(|c| c.2 == s).map(|c| (c.0 >> (20 - all[t][s]), all[t][s])).unwrap()).collect()).collect();
    for (i, s) in syms.iter().enumerate() {
        let (c, l) = by[sel[i / 50]][*s];
        w.put(c.into(), l.into());
    }
    if closes {
        let (c, l) = by[sel[syms.len() / 50]][kinds + 1];
        w.put(c.into(), l.into());
    }
    let end = w.n as u64;
    Made { d: w.b, bit: bit as u64, end, head, syms: count }
}

#[test]
fn review_borders() {
    let k = Kernels::detect();
    let (seed, cases) = (env("SEED", 1), env("CASES", 40));
    START.store(env("AT_START", 0) as usize, Relaxed);
    FILL.store(env("FILLED", 0) as usize, Relaxed);
    crate::joined::closed::CHECK.store(env("CHECK", 0) as usize, Relaxed);
    crate::joined::closed::FAULT.store(env("FAULT", 0) as usize, Relaxed);
    crate::joined::closed::OFF.store(env("OFF", 0) as usize, Relaxed);
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut a = Decoder::default();
    closed(|| a.joined = Front::new(k).map(Box::new));
    let mut b = Decoder::default();
    b.stock = true;
    let (mut ba, mut bb) = (Buffer::default(), Buffer::default());
    let (mut taken, mut none, mut begun, mut handed, mut out, mut bad) = (0, 0, 0, 0, 0, 0);
    for case in 0..cases {
        let level = [1, 1, 1, 2, 9][rng.below(5)];
        let m = worst(&mut rng, level);
        for turn in 0..8 {
            let mut d = m.d.clone();
            match turn {
                0 => {}
                1..=4 => d.truncate(d.len() - rng.below(300)),
                _ => d.truncate(((m.head / 8) as usize + rng.below(d.len() - (m.head / 8) as usize)).max(1)),
            }
            let until = d.len() as u64 * 8;
            let what = format!("borders seed {seed} case {case}.{turn} level {level} of {} head {} end {}", d.len(), m.head, m.end);
            if turn % 2 == 0 {
                a.syms = SymBuf::default();
            }
            closed(|| a.scratch.rle = Vec::new());
            if turn % 4 != 3 {
                let junk = rng.below(256) as u8;
                closed(|| a.scratch.rle = vec![junk; 100_000 * level + 16 + 256 * 2048]);
            }
            let pb = b.plan(&d, m.bit, until, level as u32, &mut bb, k);
            let pa = closed(|| {
                let d = d.clone().into_boxed_slice();
                a.plan(&d, m.bit, until, level as u32, &mut ba, k)
            });
            if let Some(f) = &mut a.joined {
                begun += std::mem::take(&mut f.begun);
                handed += std::mem::take(&mut f.handed);
                out += usize::from(f.spent());
            }
            if std::env::var("SAY").is_ok() { eprintln!("{what}: {} begun, most {}, spent {}, {:?}", begun, m.syms, a.joined.as_ref().is_some_and(|f| f.spent()), pb.as_ref().map(|p| p.len)); }
            let (x, y) = (output(&pa, &ba, k), output(&pb, &bb, k));
            assert!(x == y, "{what}: differs");
            if x.is_some() { taken += 1 } else { none += 1 }
            bad += usize::from(m.d.is_empty());
        }
    }
    eprintln!("seed {seed}: {taken} the same, {none} refused by both, {bad}; {begun} begun, {handed} handed over; {out} ran out of chunks");
    closed(|| drop(a));
}

#[test]
fn review_sequences() {
    let k = Kernels::detect();
    let (seed, cases) = (env("SEED", 1), env("CASES", 60));
    START.store(env("AT_START", 0) as usize, Relaxed);
    FILL.store(env("FILLED", 0) as usize, Relaxed);
    crate::joined::closed::CHECK.store(env("CHECK", 0) as usize, Relaxed);
    crate::joined::closed::FAULT.store(env("FAULT", 0) as usize, Relaxed);
    crate::joined::closed::OFF.store(env("OFF", 0) as usize, Relaxed);
    let top = env("TOP", 3) as usize;
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let new = |stock| {
        let mut d = Decoder::default();
        d.stock = stock;
        if !stock {
            d.joined = Front::new(k).map(Box::new);
        }
        d
    };
    let mut a = closed(|| new(false));
    let mut b = new(true);
    let (mut ba, mut bb) = (Buffer::default(), Buffer::default());
    let (mut taken, mut none, mut lost, mut by_lane) = (0, 0, 0, 0);
    let (mut begun, mut handed, mut first) = (0, 0, 0);
    for case in 0..cases {
        let level = [2, 2, 3, 1, 1 + rng.below(top)][rng.below(5)];
        let m = block(&mut rng, level);
        for turn in 0..3 {
            let mut d = m.d.clone();
            let mut until = if rng.one(2) { m.end } else { d.len() as u64 * 8 };
            let mut lies = false;
            if turn > 0 {
                match rng.below(7) {
                    0 => d.truncate((m.end / 8) as usize - rng.below(400).min((m.end - m.bit) as usize / 8)),
                    1 => d.truncate(((m.head / 8) as usize + rng.below(300)).min(d.len())),
                    2 => d.truncate((m.bit / 8) as usize + rng.below(((m.head - m.bit) / 8) as usize)),
                    3 => {
                        until = m.bit + rng.below((m.end - m.bit) as usize) as u64;
                        lies = true;
                    }
                    4 => (0..1 + rng.below(3)).for_each(|_| {
                        let i = (m.bit + rng.below((m.head - m.bit) as usize) as u64) as usize;
                        d[i / 8] ^= 128 >> (i % 8);
                    }),
                    _ => (0..1 + rng.below(3)).for_each(|_| {
                        let i = (m.head + rng.below((m.end - m.head) as usize) as u64) as usize;
                        d[i / 8] ^= 128 >> (i % 8);
                    }),
                }
            }
            let level = if rng.one(12) { 1 + rng.below(9) } else { level } as u32;
            let what = format!("seed {seed} case {case}.{turn} level {level} bits {}..{} {} of {}", m.bit, m.end, until, d.len());
            let pb = b.plan(&d, m.bit, until, level, &mut bb, k);
            // buffers with not a byte to spare, and full of junk
            if rng.one(3) {
                a.syms = SymBuf::default();
            }
            if rng.one(2) {
                let n = 100_000 * level as usize + 16 + 256 * 2048;
                let junk = rng.below(256) as u8;
                closed(|| a.scratch.rle = Vec::new());
                closed(|| a.scratch.rle = vec![junk; n]);
            }
            let pa = closed(|| {
                let d = d.clone().into_boxed_slice();
                a.plan(&d, m.bit, until, level, &mut ba, k)
            });
            by_lane += usize::from(a.joined.is_some());
            if let Some(f) = &mut a.joined {
                begun += std::mem::take(&mut f.begun);
                handed += std::mem::take(&mut f.handed);
            }
            first += usize::from(turn == 0 && pb.is_some());
            if turn == 0 && std::env::var("SAY").is_ok() { eprintln!("{what}: {:?} {:?}", pb.as_ref().map(|p| p.len), a.joined.as_ref().map(|f| f.handed)); }
            let (x, y) = (output(&pa, &ba, k), output(&pb, &bb, k));
            match (&x, &y) {
                (None, None) => none += 1,
                (None, Some(_)) if lies => lost += 1,
                (None, Some(_)) => panic!("{what}: a block that the shipped one takes"),
                (Some(_), None) => panic!("{what}: taken for nothing"),
                (Some(p), Some(q)) => {
                    assert!(p == q, "{what}: differs");
                    taken += 1;
                }
            }
            if pa.is_none() && rng.one(30) {
                a = closed(|| new(false));
                ba = Buffer::default();
            }
        }
    }
    eprintln!("seed {seed}: {taken} the same, {none} refused by both, {lost} lost by a false candidate, {by_lane} with the lane; {begun} begun, {handed} handed over; {first} of {cases} as made");
    closed(|| drop(a));
}

/// A buffer that the shipped reader made, 19 bytes too short for the most groups, and then a block at level 9 that claims them all or more
#[test]
fn review_handoff() {
    let k = Kernels::detect();
    let (seed, cases) = (env("SEED", 1), env("CASES", 10));
    START.store(env("AT_START", 0) as usize, Relaxed);
    FILL.store(env("FILLED", 0) as usize, Relaxed);
    crate::joined::closed::FAULT.store(env("FAULT", 0) as usize, Relaxed);
    crate::joined::closed::OFF.store(env("OFF", 0) as usize, Relaxed);
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut a = Decoder::default();
    closed(|| a.joined = Front::new(k).map(Box::new));
    let mut b = Decoder::default();
    b.stock = true;
    let (mut ba, mut bb) = (Buffer::default(), Buffer::default());
    let (mut taken, mut none, mut from) = (0, 0, [0; 3]);
    for case in 0..cases {
        for groups in [17_999, 18_000, 18_001, 18_002, 18_003, 18_050, 32_767] {
            FORCE.set(true);
            let first = block(&mut rng, 1);
            FORCE.set(false);
            let _ = closed(|| {
                let d = first.d.clone().into_boxed_slice();
                a.plan(&d, first.bit, first.end, 1, &mut ba, k)
            });
            from[0] += usize::from(a.joined.is_none());
            from[1] += usize::from(a.syms.bytes.capacity() == MAX_SYMS);
            // ---- 899,999 literals or a few more or fewer, a run for every group, no end symbol or one in the last group
            let kinds = 3 + rng.below(6);
            let mut w = W::default();
            let bit = 64 + rng.below(8);
            (0..bit).for_each(|_| w.put(0, 1));
            w.put(0x3141_5926_5359, 48);
            w.put(rng.next() & 0xffff_ffff, 32);
            w.put(rng.below(900_000) as u64, 25);
            w.put(0x8000, 16);
            w.put(0xffff ^ (0xffff >> kinds), 16);
            w.put(3, 3);
            w.put(groups as u64, 15);
            let same = rng.below(3);
            let mut order = [0usize, 1, 2];
            let sel: Vec<usize> = (0..groups).map(|i| match same { 0 => i % 3, 1 => i % 2, _ => i / 7 % 3 }).collect();
            for &t in &sel {
                let j = order.iter().position(|&x| x == t).unwrap();
                order[..=j].rotate_right(1);
                w.put((2 << j) - 2, j as u32 + 1);
            }
            let all: Vec<Vec<u8>> = (0..3).map(|t| (0..kinds + 2).map(|s| if s == kinds + 1 { 4 } else { 4 - u8::from(s % 3 == t && s < 9) }).collect()).collect();
            all.iter().for_each(|l| w.lens(l, &mut rng, false));
            let of: Vec<Vec<(u64, u32)>> = all.iter().map(|l| { let c = codes(l); (0..kinds + 2).map(|s| { let x = c.iter().find(|c| c.2 == s).unwrap(); (u64::from(x.0) >> (20 - l[s]), u32::from(l[s])) }).collect() }).collect();
            let n = [900_000, 899_999, 899_950, 899_949, 900_049, 900_050, 900_099, 900_100, 900_200][rng.below(9)].min(groups * 50);
            for i in 0..n {
                let (c, l) = of[sel[i / 50]][2 + rng.below(kinds - 1)];
                w.put(c, l);
            }
            if n < groups * 50 && !rng.one(3) {
                let (c, l) = of[sel[n / 50]][kinds + 1];
                w.put(c, l);
            }
            let mut d = w.b;
            if rng.one(3) { d.truncate(d.len() - rng.below(400)) }
            let until = d.len() as u64 * 8;
            let pb = b.plan(&d, bit as u64, until, 9, &mut bb, k);
            let pa = closed(|| {
                let d = d.clone().into_boxed_slice();
                a.plan(&d, bit as u64, until, 9, &mut ba, k)
            });
            from[2] += usize::from(a.joined.is_some());
            let (x, y) = (output(&pa, &ba, k), output(&pb, &bb, k));
            assert!(x == y, "seed {seed} case {case} groups {groups} symbols {n}: {} {}", x.is_some(), y.is_some());
            if x.is_some() { taken += 1 } else { none += 1 }
        }
    }
    eprintln!("seed {seed}: {taken} the same, {none} refused by both; {from:?} shipped reader first, its buffer kept, the lane next");
    closed(|| drop(a));
}

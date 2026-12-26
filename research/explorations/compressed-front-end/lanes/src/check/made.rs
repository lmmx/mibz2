//! Made blocks, for what files hold rarely or never. Each kind aims at one seam of the lanes or of the header reader.
use super::fence::Fence;
use super::{Check, Rnd};
use crate::tree::Build;
use crate::{GROUP, LANES};
use std::iter::repeat_n;

/// The most selectors that count
const MOST: usize = 18_002;

#[derive(Default)]
struct Put {
    b: Vec<u8>,
    n: u64,
}

impl Put {
    fn put(&mut self, v: u64, n: u32) {
        for k in (0..n).rev() {
            if self.n % 8 == 0 {
                self.b.push(0);
            }
            *self.b.last_mut().unwrap() |= ((v >> k & 1) as u8) << (7 - self.n % 8);
            self.n += 1;
        }
    }
    /// `first` bits of anything, then a block's header up to the number of selectors, with `n` bytes in use
    fn front(r: &mut Rnd, first: u32, n: usize, origin: u64, tables: usize, sels: usize) -> Put {
        let mut w = Put::default();
        w.put(r.next(), first);
        w.put(0x3141_5926_5359, 48);
        w.put(r.next() & 0xffff_ffff, 32);
        w.put(origin, 25);
        let mut used = [false; 256];
        let mut left = n;
        while left > 0 {
            let k = r.below(256);
            left -= usize::from(!used[k]);
            used[k] = true;
        }
        w.put(used.chunks(16).fold(0, |v, q| v << 1 | u64::from(q.contains(&true))), 16);
        for q in used.chunks(16).filter(|q| q.contains(&true)) {
            w.put(q.iter().fold(0, |v, &x| v << 1 | u64::from(x)), 16);
        }
        w.put(tables as u64, 3);
        w.put(sels as u64, 15);
        w
    }
    /// The selectors that name these tables; before number `wrong`, as many ones as there are tables
    fn selectors(&mut self, tables: usize, sel: &[usize], wrong: usize) {
        let mut order: Vec<usize> = (0..tables).collect();
        for (i, &t) in sel.iter().enumerate() {
            if i == wrong {
                self.put((1 << tables) - 1, tables as u32);
            }
            let j = order.iter().position(|&x| x == t).unwrap();
            self.put((1 << j) - 1, j as u32);
            self.put(0, 1);
            order[..=j].rotate_right(1);
        }
    }
    /// One table's code lengths: 5 bits to start from, then the shortest way to each; now and then, if `astray`, a step the other way first
    fn lengths(&mut self, r: &mut Rnd, start: u8, l: &[u8], astray: bool) {
        let mut now = start;
        self.put(u64::from(now), 5);
        for &x in l {
            while now != x {
                let up = if astray && r.below(300) == 0 && (2..20).contains(&now) { now > x } else { now < x };
                self.put(if up { 2 } else { 3 }, 2);
                now = if up { now + 1 } else { now - 1 };
            }
            self.put(0, 1);
        }
    }
    /// These symbols, group by group with the tables of `sel`
    fn symbols(&mut self, sel: &[usize], lens: &[Vec<u8>], syms: &[usize]) {
        let codes: Vec<Vec<u64>> = lens.iter().map(|l| codes(l)).collect();
        for (group, &t) in syms.chunks(GROUP).zip(sel) {
            group.iter().for_each(|&s| self.put(codes[t][s], u32::from(lens[t][s])));
        }
    }
}

/// Each symbol's code
fn codes(l: &[u8]) -> Vec<u64> {
    let mut code = 0u64;
    let mut k = vec![0; l.len()];
    for b in 1..=20u8 {
        for (k, _) in k.iter_mut().zip(l).filter(|x| *x.1 == b) {
            *k = code & ((1 << b) - 1);
            code += 1;
        }
        code <<= 1;
    }
    k
}

fn shuffle<T>(r: &mut Rnd, v: &mut [T]) {
    (1..v.len()).rev().for_each(|k| v.swap(k, r.below(k + 1)));
}

/// A block made: input, first bit
type Made = (Vec<u8>, u64);

/// Lengths of a kind: complete by halving, all the same, incomplete, over-subscribed, long
fn any_lengths(r: &mut Rnd, alpha: usize) -> Vec<u8> {
    let mut v: Vec<u8> = match r.below(8) {
        // a complete tree: leaves split at random, the longest codes up to 20 bits
        0..=2 => {
            let mut v = vec![1u8, 1];
            let deep = r.below(3) == 0;
            while v.len() < alpha {
                let k = if deep { v.len() - 1 } else { r.below(v.len()) };
                let k = if v[k] >= 20 { (0..v.len()).min_by_key(|&k| v[k]).unwrap() } else { k };
                v[k] += 1;
                v.push(v[k]);
            }
            v
        }
        3 => vec![1 + r.below(20) as u8; alpha],
        // one short code and the rest long: the most room for repeats, and most second levels
        4 => (0..alpha).map(|k| if k == 0 { 1 } else { 11 + r.below(10) as u8 }).collect(),
        5 => (0..alpha).map(|_| 1 + r.below(20) as u8).collect(),
        6 => (0..alpha).map(|_| 8 + r.below(4) as u8).collect(),
        _ => vec![20; alpha],
    };
    shuffle(r, &mut v);
    if r.below(6) == 0 {
        let k = r.below(alpha);
        v[k] = 1 + r.below(20) as u8;
    }
    v
}

/// Random codebooks, sound and not, two to six of them, 1 to 18,900 selectors, a start length or a step now and then that is off the shortest way
fn odd(r: &mut Rnd) -> Made {
    let alpha = match r.below(5) { 0 => 3, 1 => 258, 2 => 257, 3 => 3 + r.below(20), _ => 3 + r.below(256) };
    let tables = 2 + r.below(5);
    let sels = match r.below(12) { 0 => 1, 1 => MOST, 2 => MOST + 1 + r.below(900), 3..=5 => 1 + r.below(20), _ => 1 + r.below(1500) };
    let (first, origin) = (r.below(8) as u32, r.below(900_000) as u64);
    let mut w = Put::front(r, first, alpha - 2, origin, tables, sels);
    let (lone, mut t) = (r.below(4), 0);
    let sel: Vec<usize> = (0..sels)
        .map(|_| {
            t = if r.below(4) < lone { t } else { r.below(tables) };
            t
        })
        .collect();
    w.selectors(tables, &sel, usize::MAX);
    let lens: Vec<Vec<u8>> = (0..tables).map(|_| any_lengths(r, alpha)).collect();
    for l in &lens {
        let start = if r.below(4) == 0 { 1 + r.below(20) as u8 } else { l[0] };
        w.lengths(r, start, l, true);
    }
    // some symbols, then the end of block or none
    let most = sels.min(MOST) * GROUP;
    let count = match r.below(5) { 0 => most, 1 => most - 1, 2 => r.below(most), _ => r.below(most.min(20_000)) };
    let few = 1 + r.below(alpha - 1);
    let mut syms: Vec<usize> = (0..count).map(|_| if r.below(20) == 0 { r.below(alpha - 1) } else { r.below(few) }).collect();
    if r.below(6) != 0 && count < most {
        syms.push(alpha - 1);
    }
    w.symbols(&sel, &lens, &syms);
    if r.below(3) == 0 {
        (0..r.below(40)).for_each(|_| w.put(r.next() & 255, 8));
    }
    (w.b, u64::from(first))
}

/// Run ends: codes of 1 to 3 bits, so that lookups go 0, 1 and 2 symbols past a run at each place of a batch, and a next run that starts with a code of
/// 10, 11, 16, 17 or 20 bits, symbol 256, the end or no code; 0 to 420 bytes after the block
fn ends(r: &mut Rnd) -> Made {
    let alpha = r.of(&[3, 4, 5, 6, 8, 20, 66, 100, 256, 257, 258, 258]);
    let tables = 2 + r.below(5);
    // short codes first, then random lengths while each still leaves a code for every symbol to come
    let lens: Vec<Vec<u8>> = (0..tables)
        .map(|_| {
            let mut room = 1u64 << 20;
            let mut v: Vec<u8> = Vec::new();
            for &l in r.of(&[&[1u8, 2, 3][..], &[1, 3, 3], &[2, 2, 2, 3], &[2, 2, 3, 3, 4], &[3, 3, 3, 3, 3], &[1, 2, 4], &[1, 2], &[2, 2, 2], &[1]]).iter().take(alpha - 1) {
                v.push(l);
                room -= 1 << (20 - l);
            }
            while v.len() < alpha {
                let left = (alpha - v.len() - 1) as u64;
                let l = r.of(&[4u8, 5, 6, 7, 8, 9, 10, 10, 11, 11, 12, 13, 14, 15, 16, 16, 17, 17, 18, 19, 20, 20]);
                let l = (l..20).find(|l| room >= (1 << (20 - l)) + left).unwrap_or(20);
                room = room.saturating_sub(1 << (20 - l));
                v.push(l);
            }
            shuffle(r, &mut v);
            v
        })
        .collect();
    let sels = 1 + if r.below(4) == 0 { r.below(60) } else { r.below(9) };
    let mut t = r.below(tables);
    let sel: Vec<usize> = (0..sels)
        .map(|_| {
            t = if r.below(3) == 0 { t } else { r.below(tables) };
            t
        })
        .collect();
    // a symbol of table `t` with a code of `lo` to `hi` bits, if it has one
    let pick = |r: &mut Rnd, t: usize, (lo, hi): (u8, u8)| {
        let k = r.below(alpha - 1);
        (0..alpha - 1).map(|x| (k + x) % (alpha - 1)).find(|&s| (lo..=hi).contains(&lens[t][s])).unwrap_or(k)
    };
    let most = sels * GROUP;
    let count = if r.below(8) == 0 { most } else { r.below(most) };
    let near = r.below(4);
    let mut syms: Vec<usize> = Vec::new();
    for k in 0..count {
        let (t, at) = (sel[k / GROUP], k % GROUP);
        syms.push(match near {
            0 | 1 if at >= 44 => pick(r, t, (1, 3)),
            0 | 1 if at == 0 => match r.of(&[(1, 4), (10, 10), (11, 11), (16, 16), (17, 17), (20, 20), (0, 0)]) {
                (0, 0) => if alpha == 258 { 256 } else { 0 },
                x => pick(r, t, x),
            },
            2 => pick(r, t, (1, 2)),
            3 if r.below(4) == 0 => pick(r, t, (11, 20)),
            _ if r.below(3) == 0 => r.below(alpha - 1),
            _ => pick(r, t, (1, 5)),
        });
    }
    if count < most {
        syms.push(alpha - 1);
    }
    let (first, origin) = (r.below(8) as u32, r.below(900_011) as u64);
    let mut w = Put::front(r, first, alpha - 2, origin, tables, sels);
    w.selectors(tables, &sel, usize::MAX);
    lens.iter().for_each(|l| w.lengths(r, l[0], l, false));
    w.symbols(&sel, &lens, &syms);
    let mut b = w.b;
    let (few, many) = (r.below(24), r.below(420));
    let more = r.of(&[0, few, many]);
    b.extend((0..more).map(|_| {
        let x = r.next() as u8;
        r.of(&[0, 255, x])
    }));
    if r.below(3) == 0 {
        b.truncate(b.len() - r.below(180).min(b.len()));
    }
    if r.below(6) == 0 && !b.is_empty() {
        let k = r.below(b.len());
        b[k] ^= 1 << r.below(8);
    }
    (b, u64::from(first))
}

/// The format's limits: 18,001 to 18,003 and 32,767 selectors, one run or as many as there are; the usual symbol 256, or with a code of 1 to 20 bits; an end
/// as the very last symbol, or none
fn wide(r: &mut Rnd) -> Made {
    let sels = r.of(&[MOST - 1, MOST, MOST, MOST + 1, 32_767, 1, 2]);
    let tables = 2 + r.below(5);
    let alpha = r.of(&[258, 258, 257, 3]);
    let hot = if alpha == 258 { r.of(&[256, 256, 5]) } else { 1 };
    let style = r.below(4);
    let lens: Vec<Vec<u8>> = (0..tables)
        .map(|_| {
            let l = [1, 11, 20, r.of(&[1, 2, 10, 11, 16, 17, 20])][style];
            let mut v = vec![if l == 1 { r.of(&[10, 20]) } else { 9 }; alpha];
            if l != 1 {
                v[0] = 1;
            }
            v[hot] = l;
            v
        })
        .collect();
    let lone = r.below(2) == 0;
    let sel: Vec<usize> = (0..sels).map(|k| if lone { 0 } else { k % tables }).collect();
    let most = sels.min(MOST) * GROUP;
    let count = most.saturating_sub(r.of(&[0, 1, 1, 2, 3, 50, 51, 100]));
    let mix = r.below(3);
    let mut syms: Vec<usize> = (0..count).map(|k| if mix == 0 || mix == 1 && k % GROUP < 47 || r.below(4) == 0 { hot } else { r.below(alpha - 1) }).collect();
    if count < most {
        syms.push(alpha - 1);
    }
    let first = r.below(8) as u32;
    let mut w = Put::front(r, first, alpha - 2, 0, tables, sels);
    w.selectors(tables, &sel, usize::MAX);
    lens.iter().for_each(|l| w.lengths(r, l[0], l, false));
    w.symbols(&sel, &lens, &syms);
    let mut b = w.b;
    b.extend(repeat_n(0x5a, r.of(&[0, 0, 100, 3_700_000])));
    if r.below(4) == 0 {
        b.truncate(b.len() - r.below(100));
    }
    (b, u64::from(first))
}

/// A header, and what a plain reading makes of its lengths where every one on the way is 1 to 20
struct Header {
    made: Made,
    /// the lengths of each table that a selector names, in order; `None` where the header is not sound
    lens: Option<Vec<Vec<u8>>>,
}

/// Selectors laid round the reader's windows of 57 bits (long runs of ones, of zeros, a last one at every place, one `1` too many), lengths by raw steps that turn back,
/// leave 1 to 20 and return, climb across the reader's 8 bits, start at 0 or 21 to 31; then anything
fn heads(r: &mut Rnd) -> Header {
    let any = 3 + r.below(256);
    let alpha = r.of(&[3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 257, 258, any]);
    let tables = 2 + r.below(5);
    let sels = match r.below(8) { 0 => 1 + r.below(4), 1 => 50 + r.below(16), 2 => 107 + r.below(14), 3 => 1 + r.below(2000), 4 if r.below(20) == 0 => 17_990 + r.below(30), _ => 1 + r.below(130) };
    let first = r.below(8) as u32;
    let origin = u64::from(r.below(500) == 0) << 24 | if r.below(40) == 0 { 900_005 + r.below(12) as u64 } else { r.below(900_000) as u64 };
    let mut w = Put::front(r, first, alpha - 2, origin, tables, sels);
    let style = r.below(6);
    let wrong = if r.below(12) == 0 { r.below(sels) } else { usize::MAX };
    let mut order: Vec<usize> = (0..tables).collect();
    let sel: Vec<usize> = (0..sels)
        .map(|_| {
            let j = match style {
                0 => 0,
                1 => tables - 1,
                2 if r.below(60) != 0 => 0,
                3 if r.below(10) == 0 => 0,
                2 | 3 => tables - 1,
                _ if r.below(2) == 0 => 0,
                _ => r.below(tables),
            };
            order[..=j].rotate_right(1);
            order[0]
        })
        .collect();
    w.selectors(tables, &sel, wrong);
    let wild = r.below(5) == 0;
    let mut sound = wrong == usize::MAX && origin <= 900_010;
    let mut lens = Vec::new();
    for t in 0..tables {
        let mut now = if r.below(if wild { 4 } else { 1000 }) == 0 { r.of(&[0, 21, 22, 31]) } else { 1 + r.below(20) as i32 };
        w.put(now as u64, 5);
        let calm = r.below(4);
        let mut l = Vec::new();
        for _ in 0..alpha {
            sound &= (1..=20).contains(&now);
            let steps = match calm { 0 => 0, 1 => r.below(2), 2 => r.below(4), _ if r.below(8) == 0 => r.below(34), _ => 0 };
            let (mut down, turns) = (r.below(2) == 0, r.below(3) == 0);
            for _ in 0..steps {
                down ^= turns && r.below(3) == 0;
                if !wild || r.below(200) != 0 {
                    down = (down || now >= 20) && now > 1;
                }
                w.put(2 + u64::from(down), 2);
                now += if down { -1 } else { 1 };
                sound &= (1..=20).contains(&now);
            }
            w.put(0, 1);
            l.push(now as u8);
        }
        if sel.iter().take(MOST).any(|&x| x == t) {
            lens.push(l);
        }
    }
    for _ in 0..r.of(&[0, 3, 20, 200, 2000]) {
        w.put(r.next() & 255, 8);
    }
    Header { made: (w.b, u64::from(first)), lens: sound.then_some(lens) }
}

/// Every place of a climb of 28 steps and more, `10` over and over, in the lengths. `case` counts the 8 first bits, the 20 heights that the climb starts from, and
/// climbs of 26 to 40 steps up and down. (Such a climb once took the header reader's count of bits below zero.)
fn climb(r: &mut Rnd, case: usize) -> Made {
    let (first, height, steps, down) = ((case % 8) as u32, case / 8 % 20, 26 + case / 160 % 15, case / 2400 % 2 == 1);
    let mut w = Put::front(r, first, 1, 0, 2, 1);
    w.put(0, 1);
    w.put(if down { 20 } else { 1 }, 5);
    for n in [height, steps] {
        (0..n).for_each(|_| w.put(if down { 3 } else { 2 }, 2));
        w.put(0, 1);
    }
    let mut b = w.b;
    b.extend(repeat_n(0, r.below(70)));
    (b, u64::from(first))
}

pub fn run<B: Build + Default>(kind: &str, cases: usize, seed: u64) {
    let mut r = Rnd(seed << 8 ^ kind.len() as u64);
    let mut c = Check::<B>::new();
    let mut pool: Vec<(Fence, u64, usize)> = Vec::new();
    let (mut equal, mut prefixes) = (0, 0);
    // big blocks: fewer in the pool, for a pool's blocks are read many times
    let keep = if kind == "wide" { 4 } else { 100 };
    for i in 0..cases {
        let mut lens = None;
        let (b, bit) = match kind {
            "odd" => odd(&mut r),
            "ends" => ends(&mut r),
            "wide" => wide(&mut r),
            "climb" => climb(&mut r, i),
            "heads" => {
                let h = heads(&mut r);
                lens = h.lens;
                h.made
            }
            x => panic!("no kind {x}"),
        };
        let name = format!("{kind} {seed} case {i}");
        let f = Fence::at(&b, r.below(4) == 0);
        c.one(f.bytes(), bit, 9, false, &name);
        // (the tables are built whatever becomes of the block)
        if let Some(l) = &lens {
            assert_eq!(&c.s.build.seen, l, "{name}: lengths");
            equal += l.len();
        }
        if !pool.is_empty() {
            // among others, in any place, in one to three lanes
            let mut jobs: Vec<(&[u8], u64, usize)> = (0..1 + r.below(4)).map(|_| r.below(pool.len())).map(|k| (pool[k].0.bytes(), pool[k].1, pool[k].2)).collect();
            jobs.insert(r.below(jobs.len() + 1), (f.bytes(), bit, i));
            let who: Vec<usize> = jobs.iter().map(|j| j.2).collect();
            let jobs: Vec<(&[u8], u64)> = jobs.into_iter().map(|j| (j.0, j.1)).collect();
            c.some(1 + r.below(LANES), &jobs, 9, false, &format!("{name} among {who:?}"));
        }
        // cut: headers at every place now and then, else near the end
        let cuts: Vec<usize> = match kind {
            "heads" if b.len() < 700 && i % 6 == 0 => (0..b.len()).collect(),
            "heads" => (0..3).map(|_| r.below(b.len())).collect(),
            "odd" => (0..4).map(|_| b.len() - r.below(300).min(b.len())).collect(),
            _ => Vec::new(),
        };
        for n in cuts {
            c.one(Fence::new(&b[..n]).bytes(), bit, 9, true, &format!("{name} cut to {n}"));
            prefixes += 1;
        }
        if pool.len() < keep {
            pool.push((f, bit, i));
        } else {
            let k = r.below(keep);
            pool[k] = (f, bit, i);
        }
    }
    println!("{kind} {seed}: {cases} blocks, {prefixes} cut ones; {equal} tables' lengths equal to a plain reading");
    c.say();
}

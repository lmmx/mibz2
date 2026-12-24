use super::*;
use std::time::Instant;

#[derive(Default, Clone, Copy, Debug)]
pub struct Counts {
    pub steps: u64,
    pub bot: u64,
    pub top: u64,
    pub eq: u64,
    pub selfc: u64,
    pub puts: u64,
    pub put_bytes: u64,
    pub puts_gt32: u64,
    /// bot/top/eq steps that write a word (both words nonempty)
    pub bot_put: u64,
    pub top_put: u64,
    pub eq_put: u64,
}

fn set(a: &mut [u32], id: u32, side: usize, prev: u32, next: u32) {
    a[id as usize * 4 + side] = prev | (next << 16);
}
fn set_prev(a: &mut [u32], id: u32, side: usize, p: u32) {
    let w = &mut a[id as usize * 4 + side];
    *w = (*w & 0xFFFF_0000) | p;
}
fn set_next(a: &mut [u32], id: u32, side: usize, n: u32) {
    let w = &mut a[id as usize * 4 + side];
    *w = (*w & 0xFFFF) | (n << 16);
}
fn unlink(a: &mut [u32], x: u32, side: usize) {
    let (p, n) = (prev(a, x, side), next(a, x, side));
    set_next(a, p, side, n);
    set_prev(a, n, side, p);
}
fn insert_after(a: &mut [u32], x: u32, after: u32, side: usize) {
    let n = next(a, after, side);
    set(a, x, side, after, n);
    set_next(a, after, side, x);
    set_prev(a, n, side, x);
}

/// Safe right-end elimination over word lengths only (the general loop's control flow).
pub fn counts(a0: &[u32], n: u32) -> Counts {
    let mut a = a0.to_vec();
    let nodes = a.len() / 4;
    let mut len: Vec<u64> = (0..nodes as u32).map(|i| (word(&a, i) >> 19) as u64).collect();
    let mut c = Counts::default();
    let mut left = n;
    while left != 0 {
        let (x, y) = (prev(&a, 0, 0), prev(&a, 0, 1));
        let (aw, bw) = (width(&a, x), width(&a, y));
        let w = aw.min(bw);
        assert!(w > 0 && w <= left);
        left -= w;
        c.steps += 1;
        if x == y {
            c.selfc += 1;
            unlink(&mut a, x, 0);
            unlink(&mut a, x, 1);
            continue;
        }
        let (lx, ly) = (len[x as usize], len[y as usize]);
        let put = lx > 0 && ly > 0;
        if put {
            c.puts += 1;
            c.put_bytes += lx + ly;
            if lx > 32 || ly > 32 {
                c.puts_gt32 += 1;
            }
        }
        let l = lx + ly;
        if aw < bw {
            c.bot += 1;
            c.bot_put += put as u64;
            unlink(&mut a, x, 0);
            insert_after(&mut a, x, y, 0);
            a[y as usize * 4 + 2] = bw - aw;
            len[x as usize] = l;
        } else if aw > bw {
            c.top += 1;
            c.top_put += put as u64;
            unlink(&mut a, y, 1);
            insert_after(&mut a, y, x, 1);
            a[x as usize * 4 + 2] = aw - bw;
            len[y as usize] = l;
        } else {
            c.eq += 1;
            c.eq_put += put as u64;
            unlink(&mut a, x, 0);
            insert_after(&mut a, x, y, 0);
            unlink(&mut a, y, 0);
            unlink(&mut a, y, 1);
            len[x as usize] = l;
        }
    }
    c
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let k = v.len();
    if k % 2 == 1 { v[k / 2] } else { 0.5 * (v[k / 2 - 1] + v[k / 2]) }
}

pub fn prices(path: &str, rounds: usize) {
    let bs = load(path);
    let mut tape = Vec::new();
    fresh_tape(&mut tape);
    let mut work = Vec::new();
    let mut t = vec![[Vec::new(), Vec::new()]; bs.len()];
    for r in 0..rounds {
        for (i, b) in bs.iter().enumerate() {
            for k in 0..2 {
                let bm8 = (k + r + i) % 2 == 1;
                work.clear();
                work.extend_from_slice(&b.a);
                let t0 = Instant::now();
                let (s, _, f) = kernel(bm8, &mut work, b.nodes, b.n, &mut tape);
                let dt = t0.elapsed().as_nanos() as f64;
                assert!(!f && s > 0);
                t[i][bm8 as usize].push(dt);
            }
        }
    }
    println!("block\tsteps\tbot\ttop\teq\tself\tputs\tput_bytes\tputs_gt32\tbot_put\ttop_put\teq_put\tv6b_ns\tbm8_ns");
    for (i, b) in bs.iter().enumerate() {
        let c = counts(&b.a, b.n);
        let (v6, b8) = (median(&mut t[i][0]), median(&mut t[i][1]));
        println!(
            "{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{v6:.0}\t{b8:.0}",
            c.steps, c.bot, c.top, c.eq, c.selfc, c.puts, c.put_bytes, c.puts_gt32, c.bot_put, c.top_put, c.eq_put
        );
    }
}

/// The retained prefix and the E-blocks: both lists cut at every common boundary >= m.
pub struct Blocks {
    pub r: (Vec<u32>, Vec<u32>),
    pub e: Vec<(Vec<u32>, Vec<u32>)>,
}

pub fn blocks(a: &[u32], m: u32) -> Blocks {
    let (t, b) = (seq(a, 0), seq(a, 1));
    let cum = |s: &[u32]| {
        let mut acc = 0u32;
        s.iter().map(|&x| { acc += width(a, x); acc }).collect::<Vec<u32>>()
    };
    let (tc, bc) = (cum(&t), cum(&b));
    // common cut points >= m, merge of two sorted lists
    let (mut i, mut j) = (0, 0);
    let mut cuts = Vec::new();
    while i < tc.len() && j < bc.len() {
        if tc[i] == bc[j] {
            if tc[i] >= m { cuts.push(tc[i]); }
            i += 1; j += 1;
        } else if tc[i] < bc[j] { i += 1 } else { j += 1 }
    }
    assert_eq!(cuts[0], m);
    let split = |s: &[u32], c: &[u32]| {
        let mut out = vec![Vec::new()];
        let mut k = 0;
        for (idx, &x) in s.iter().enumerate() {
            out.last_mut().unwrap().push(x);
            if k < cuts.len() && c[idx] == cuts[k] { out.push(Vec::new()); k += 1; }
        }
        assert!(out.last().unwrap().is_empty());
        out.pop();
        out
    };
    let (mut ts, mut bs) = (split(&t, &tc), split(&b, &bc));
    assert_eq!(ts.len(), bs.len());
    let e: Vec<_> = ts.drain(1..).zip(bs.drain(1..)).collect();
    Blocks { r: (ts.pop().unwrap(), bs.pop().unwrap()), e }
}

/// Relink a copy of the arena so that its lists are R then the E-blocks in `order`,
/// every list segment reversed when `reflect` (R included).
pub fn relink(a: &[u32], bl: &Blocks, order: &[u32], reflect: bool, out: &mut Vec<u32>) {
    out.clear();
    out.extend_from_slice(a);
    for side in 0..2 {
        let mut p = 0u32;
        let mut link = |x: u32, out: &mut Vec<u32>| {
            set_next(out, p, side, x);
            set_prev(out, x, side, p);
            p = x;
        };
        let rs = if side == 0 { &bl.r.0 } else { &bl.r.1 };
        if reflect { for &x in rs.iter().rev() { link(x, out) } } else { for &x in rs { link(x, out) } }
        for &k in order {
            let s = if side == 0 { &bl.e[k as usize].0 } else { &bl.e[k as usize].1 };
            if reflect { for &x in s.iter().rev() { link(x, out) } } else { for &x in s { link(x, out) } }
        }
        set_next(out, p, side, 0);
        set_prev(out, 0, side, p);
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
}

/// Block graph: each node's domain block (top) and image block (bot); u32::MAX = R.
pub fn block_of(a: &[u32], bl: &Blocks) -> (Vec<u32>, Vec<u32>) {
    let nodes = a.len() / 4;
    let (mut d, mut im) = (vec![u32::MAX; nodes], vec![u32::MAX; nodes]);
    for (k, (ts, bs)) in bl.e.iter().enumerate() {
        for &x in ts { d[x as usize] = k as u32 }
        for &x in bs { im[x as usize] = k as u32 }
    }
    (d, im)
}

/// Exact relabeling of node ids: `new[old]` (node 0 stays 0).
pub fn relabel(a: &[u32], new: &[u32]) -> Vec<u32> {
    let nodes = a.len() / 4;
    let mut out = vec![0u32; a.len()];
    for old in 0..nodes {
        let n = new[old] as usize;
        for side in 0..2 {
            let (p, q) = (prev(a, old as u32, side), next(a, old as u32, side));
            out[4 * n + side] = new[p as usize] | (new[q as usize] << 16);
        }
        out[4 * n + 2] = a[4 * old + 2];
        out[4 * n + 3] = a[4 * old + 3];
    }
    out
}

/// First-touch order of the shipped elimination (an oracle for locality): ids in the order
/// the walk first makes a node its current x or y.
pub fn touch_order(a0: &[u32], n: u32) -> Vec<u32> {
    let mut a = a0.to_vec();
    let nodes = a.len() / 4;
    let mut seen = vec![false; nodes];
    let mut order = vec![0u32];
    seen[0] = true;
    let mut left = n;
    let mut touch = |x: u32, order: &mut Vec<u32>| if !seen[x as usize] { seen[x as usize] = true; order.push(x) };
    while left != 0 {
        let (x, y) = (prev(&a, 0, 0), prev(&a, 0, 1));
        touch(x, &mut order); touch(y, &mut order);
        let (aw, bw) = (width(&a, x), width(&a, y));
        let w = aw.min(bw);
        left -= w;
        if x == y { unlink(&mut a, x, 0); unlink(&mut a, x, 1); continue }
        if aw < bw { unlink(&mut a, x, 0); insert_after(&mut a, x, y, 0); a[y as usize * 4 + 2] = bw - aw; }
        else if aw > bw { unlink(&mut a, y, 1); insert_after(&mut a, y, x, 1); a[x as usize * 4 + 2] = aw - bw; }
        else { unlink(&mut a, x, 0); insert_after(&mut a, x, y, 0); unlink(&mut a, y, 0); unlink(&mut a, y, 1); }
    }
    for x in 0..nodes as u32 { touch(x, &mut order) }
    order
}

/// Labelling arms: the permutation old -> new.
pub fn arm_labels(arm: &str, a: &[u32], n: u32, m: u32) -> Option<Vec<u32>> {
    let nodes = a.len() / 4;
    let from_seq = |s: Vec<u32>| {
        let mut new = vec![u32::MAX; nodes];
        new[0] = 0;
        let mut k = 1u32;
        for x in s { if new[x as usize] == u32::MAX { new[x as usize] = k; k += 1 } }
        for x in 0..nodes { if new[x] == u32::MAX { new[x] = k; k += 1 } }
        new
    };
    // coordinates: start of each node's domain (top) and image (bot)
    let starts = |side: usize| {
        let mut st = vec![0u32; nodes];
        let mut acc = 0u32;
        for x in seq(a, side) { st[x as usize] = acc; acc += width(a, x) }
        st
    };
    let _ = m;
    match arm {
        "ids_top" => Some(from_seq(seq(a, 0))),
        "ids_bot" => Some(from_seq(seq(a, 1))),
        "ids_touch" => Some(from_seq(touch_order(a, n)[1..].to_vec())),
        "ids_max" | "ids_min" | "ids_mid" => {
            let (d, i) = (starts(0), starts(1));
            let mut v: Vec<u32> = (1..nodes as u32).collect();
            let key = |x: u32| {
                let (p, q) = (d[x as usize] as u64 + width(a, x) as u64, i[x as usize] as u64 + width(a, x) as u64);
                match arm { "ids_max" => p.max(q), "ids_min" => p.min(q), _ => p + q }
            };
            // descending end coordinate: the walk reaches larger coordinates first
            v.sort_by_key(|&x| std::cmp::Reverse(key(x)));
            Some(from_seq(v))
        }
        _ => None,
    }
}

pub fn arm_order(arm: &str, a: &[u32], bl: &Blocks) -> (Vec<u32>, bool) {
    let ne = bl.e.len() as u32;
    let id: Vec<u32> = (0..ne).collect();
    if arm == "orig" { return (id, false) }
    if arm == "reflect" { return (id, true) }
    if arm == "rev" { return (id.into_iter().rev().collect(), false) }
    if arm == "revreflect" { return (id.into_iter().rev().collect(), true) }
    if let Some(seed) = arm.strip_prefix("rand") {
        let mut r = Rng(0x9E3779B97F4A7C15 ^ seed.parse::<u64>().unwrap());
        let mut o = id;
        for i in (1..o.len()).rev() { let j = (r.next() % (i as u64 + 1)) as usize; o.swap(i, j); }
        return (o, false);
    }
    // BFS distance from R along domain -> image edges
    let (d, im) = block_of(a, bl);
    let mut succ = vec![Vec::new(); ne as usize + 1];
    for x in 1..d.len() {
        let (u, v) = (d[x], im[x]);
        let u = if u == u32::MAX { ne } else { u };
        if v != u32::MAX { succ[u as usize].push(v) }
    }
    let mut dist = vec![u32::MAX; ne as usize];
    let mut q = std::collections::VecDeque::new();
    let mut seen = Vec::new();
    for &v in &succ[ne as usize] { if dist[v as usize] == u32::MAX { dist[v as usize] = 1; q.push_back(v); seen.push(v) } }
    while let Some(u) = q.pop_front() {
        for &v in &succ[u as usize] { if dist[v as usize] == u32::MAX { dist[v as usize] = dist[u as usize] + 1; q.push_back(v); seen.push(v) } }
    }
    let rest: Vec<u32> = (0..ne).filter(|&k| dist[k as usize] == u32::MAX).collect();
    // backward distance: blocks to R along domain -> image edges, BFS from R on reversed edges
    let mut pred = vec![Vec::new(); ne as usize + 1];
    for x in 1..d.len() {
        let (u, v) = (d[x], im[x]);
        let v = if v == u32::MAX { ne } else { v };
        if u != u32::MAX { pred[v as usize].push(u) }
    }
    let mut back = vec![u32::MAX; ne as usize];
    let mut q = std::collections::VecDeque::new();
    for &v in &pred[ne as usize] { if back[v as usize] == u32::MAX { back[v as usize] = 1; q.push_back(v) } }
    while let Some(u) = q.pop_front() {
        for &v in &pred[u as usize] { if back[v as usize] == u32::MAX { back[v as usize] = back[u as usize] + 1; q.push_back(v) } }
    }
    // sort keys: left to right ascending, so the LARGEST key is eliminated first; ties keep
    // the shipped order (locality)
    let keyed = |f: &dyn Fn(u32) -> i64| {
        let mut o: Vec<u32> = (0..ne).collect();
        o.sort_by_key(|&k| f(k));
        o
    };
    let df = |k: u32| dist[k as usize] as i64;
    let db = |k: u32| back[k as usize] as i64;
    match arm {
        "dfasc" => return (keyed(&|k| -df(k)), false), // nearest (forward) eliminated first
        "dfdesc" => return (keyed(&|k| df(k)), false), // farthest (forward) eliminated first
        "dbasc" => return (keyed(&|k| -db(k)), false),
        "dbdesc" => return (keyed(&|k| db(k)), false),
        "dfmdb" => return (keyed(&|k| df(k) - db(k)), false),
        "dbmdf" => return (keyed(&|k| db(k) - df(k)), false),
        "dfpdb" => return (keyed(&|k| df(k) + db(k)), false),
        // shape groups: (1,1) gap/gap, then (1,1) strip/strip, then other (1,1), then the rest
        // by atoms; each group eliminated contiguously, shipped order inside a group
        "sig" | "sig2" | "sig3" => {
            let cls: Vec<i64> = bl.e.iter().map(|(ts, bs)| {
                if ts.len() == 1 && bs.len() == 1 {
                    let (g0, g1) = (word(a, ts[0]) == 0, word(a, bs[0]) == 0);
                    match (g0, g1) { (true, true) => 0, (false, false) => 1, _ => 2 }
                } else if arm == "sig" { 3 } else if arm == "sig2" { 3 + (ts.len() + bs.len()) as i64 } else { 3 }
            }).collect();
            if arm == "sig3" {
                // the (1,1) groups eliminated LAST instead (leftmost)
                return (keyed(&|k| cls[k as usize]), false);
            }
            return (keyed(&|k| -cls[k as usize]), false);
        }
        // full shape signature groups (piece counts and gap/strip pattern of both lists),
        // most frequent group eliminated first; `sigf11` keeps the non-(1,1) rest in shipped order
        "sigf" | "sigf11" | "sigr" => {
            let sig = |k: usize| {
                let (ts, bs) = &bl.e[k];
                let mut h: u64 = (ts.len() as u64) << 32 | bs.len() as u64;
                for &x in ts.iter().chain(bs.iter()) { h = h.wrapping_mul(31).wrapping_add((word(a, x) == 0) as u64 + 1) }
                h
            };
            let mut freq: std::collections::HashMap<u64, i64> = Default::default();
            for k in 0..bl.e.len() { *freq.entry(sig(k)).or_default() += 1 }
            let mut ranked: Vec<(i64, u64)> = freq.iter().map(|(&h, &c)| (-c, h)).collect();
            ranked.sort();
            let rank: std::collections::HashMap<u64, i64> = ranked.iter().enumerate().map(|(i, &(_, h))| (h, i as i64)).collect();
            let key: Vec<i64> = (0..bl.e.len()).map(|k| {
                let r = rank[&sig(k)];
                let (ts, bs) = &bl.e[k];
                if arm == "sigf11" && !(ts.len() == 1 && bs.len() == 1) { 1000 } else { r }
            }).collect();
            if arm == "sigr" { return (keyed(&|k| key[k as usize]), false) }
            return (keyed(&|k| -key[k as usize]), false);
        }
        // minimum degree (static): fewest atoms eliminated first (= rightmost)
        "mindeg" => {
            let at: Vec<i64> = bl.e.iter().map(|(ts, bs)| (ts.len() + bs.len()) as i64).collect();
            return (keyed(&|k| -at[k as usize]), false);
        }
        "maxdeg" => {
            let at: Vec<i64> = bl.e.iter().map(|(ts, bs)| (ts.len() + bs.len()) as i64).collect();
            return (keyed(&|k| at[k as usize]), false);
        }
        // free-split degree: pieces of the block whose other end is in E (R ends are free)
        "minfree" => {
            let at: Vec<i64> = bl.e.iter().map(|(ts, bs)| {
                (ts.iter().filter(|&&x| im[x as usize] != u32::MAX).count() + bs.iter().filter(|&&x| d[x as usize] != u32::MAX).count()) as i64
            }).collect();
            return (keyed(&|k| -at[k as usize]), false);
        }
        _ => {}
    }
    match arm {
        // left to right; the rightmost block is eliminated first
        "bfsnearlast" => (seen.iter().chain(rest.iter()).copied().collect(), false),
        "bfsnearfirst" => (rest.iter().chain(seen.iter().rev()).copied().collect(), false),
        _ => panic!("arm {arm}"),
    }
}

/// Arena for two fronts: R on sentinel 0, segment (m, c] on sentinel `nodes`, (c, M] on
/// sentinel `nodes + 1`, the cut c the common cut nearest the middle of E by piece count.
pub fn two_front_arena(a: &[u32], bl: &Blocks) -> (Vec<u32>, u32, u32, u32, u32) {
    let nodes = (a.len() / 4) as u32;
    let mut out = a.to_vec();
    out.extend_from_slice(&[0; 8]);
    let total: usize = bl.e.iter().map(|(t, b)| t.len() + b.len()).sum();
    let mut acc = 0;
    let mut k = 0;
    while k < bl.e.len() && 2 * acc < total { acc += bl.e[k].0.len() + bl.e[k].1.len(); k += 1 }
    let (sb, sa) = (nodes, nodes + 1);
    let mut rows = [0u32; 2];
    for side in 0..2 {
        let segs: [(u32, Vec<u32>); 3] = [
            (0, if side == 0 { bl.r.0.clone() } else { bl.r.1.clone() }),
            (sb, bl.e[..k].iter().flat_map(|(t, b)| if side == 0 { t.clone() } else { b.clone() }).collect()),
            (sa, bl.e[k..].iter().flat_map(|(t, b)| if side == 0 { t.clone() } else { b.clone() }).collect()),
        ];
        for (si, (s, list)) in segs.iter().enumerate() {
            let mut p = *s;
            for &x in list { set_next(&mut out, p, side, x); set_prev(&mut out, x, side, p); p = x; }
            set_next(&mut out, p, side, *s);
            set_prev(&mut out, *s, side, p);
            if si > 0 && side == 0 { rows[si - 1] = list.iter().map(|&x| width(a, x)).sum() }
        }
    }
    (out, sa, rows[1], sb, rows[0])
}

pub fn orders(path: &str, rounds: usize, arms: &str) {
    let bs = load(path);
    let arms: Vec<&str> = arms.split(',').collect();
    let mut tape = Vec::new();
    fresh_tape(&mut tape);
    let (mut work, mut relinked) = (Vec::new(), Vec::new());
    // prepare: orders, exactness, counts
    let mut prepared = Vec::new();
    for (i, b) in bs.iter().enumerate() {
        work.clear(); work.extend_from_slice(&b.a);
        kernel(true, &mut work, b.nodes, b.n, &mut tape);
        let reference = signature(&work, &tape);
        let bl = blocks(&b.a, b.m);
        let mut per = Vec::new();
        for &arm in &arms {
            let t0 = Instant::now();
            let lab = arm_labels(arm, &b.a, b.n, b.m);
            let (order, refl) = if lab.is_some() { arm_order("orig", &b.a, &bl) } else { arm_order(arm, &b.a, &bl) };
            let sel = t0.elapsed().as_nanos() as f64;
            relink(&b.a, &bl, &order, refl, &mut relinked);
            if let Some(l) = &lab { relinked = relabel(&relinked, l) }
            for bm8 in [false, true] {
                work.clear(); work.extend_from_slice(&relinked);
                fresh_tape(&mut tape);
                let (_, _, failed) = kernel(bm8, &mut work, b.nodes, b.n, &mut tape);
                if failed {
                    eprintln!("block {i} arm {arm}: tape overflow (production falls back)");
                    continue;
                }
                let mut got = signature(&work, &tape);
                if refl {
                    // reflected prefix: read both final lists backwards
                    got.0.reverse();
                    let k = got.0.len() as u32;
                    got.1 = got.1.iter().rev().map(|&p| k - 1 - p).collect();
                }
                assert!(got == reference, "block {i} arm {arm} bm8 {bm8}: not exact");
            }
            per.push((order, refl, counts(&relinked, b.n), sel));
        }
        let labs: Vec<Option<Vec<u32>>> = arms.iter().map(|arm| arm_labels(arm, &b.a, b.n, b.m)).collect();
        prepared.push((bl, per, labs));
    }
    eprintln!("exact: {} blocks x {} arms x 2 kernels", bs.len(), arms.len());
    let na = arms.len();
    let mut t = vec![vec![[Vec::new(), Vec::new(), Vec::new()]; na]; bs.len()];
    for r in 0..rounds {
        for (i, b) in bs.iter().enumerate() {
            let (bl, per, labs) = &prepared[i];
            for kk in 0..na {
                let k = (kk + r + i) % na;
                let (order, refl, _, _) = &per[k];
                let t0 = Instant::now();
                relink(&b.a, bl, order, *refl, &mut relinked);
                if let Some(l) = &labs[k] { relinked = relabel(&relinked, l) }
                t[i][k][2].push(t0.elapsed().as_nanos() as f64);
                for bm8 in [(r + i) % 2 == 0, (r + i) % 2 == 1] {
                    work.clear(); work.extend_from_slice(&relinked);
                    let t0 = Instant::now();
                    kernel(bm8, &mut work, b.nodes, b.n, &mut tape);
                    t[i][k][bm8 as usize].push(t0.elapsed().as_nanos() as f64);
                }
            }
        }
    }
    println!("block\tarm\tblocks\tsteps\tbot\ttop\teq\tself\tputs\tput_bytes\tbot_put\ttop_put\teq_put\tsel_ns\trelink_ns\tv6b_ns\tbm8_ns");
    for (i, _) in bs.iter().enumerate() {
        for (k, arm) in arms.iter().enumerate() {
            let (_, _, c, sel) = &prepared[i].1[k];
            let v6 = median(&mut t[i][k][0]);
            let b8 = median(&mut t[i][k][1]);
            let rl = median(&mut t[i][k][2]);
            println!("{i}\t{arm}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{sel:.0}\t{rl:.0}\t{v6:.0}\t{b8:.0}",
                prepared[i].0.e.len(), c.steps, c.bot, c.top, c.eq, c.selfc, c.puts, c.put_bytes, c.bot_put, c.top_put, c.eq_put);
        }
    }
}

pub fn fronts_mode(path: &str, rounds: usize) {
    let bs = load(path);
    let mut tape = Vec::new();
    fresh_tape(&mut tape);
    let mut work = Vec::new();
    let mut prepared = Vec::new();
    let mut bad = 0;
    for (i, b) in bs.iter().enumerate() {
        work.clear(); work.extend_from_slice(&b.a);
        kernel(true, &mut work, b.nodes, b.n, &mut tape);
        let reference = signature(&work, &tape);
        let bl = blocks(&b.a, b.m);
        let t0 = Instant::now();
        let (arena, sa, la, sb, lb) = two_front_arena(&b.a, &bl);
        let build = t0.elapsed().as_nanos() as f64;
        assert_eq!(la + lb, b.n);
        let mut w2 = arena.clone();
        fresh_tape(&mut tape);
        let (steps, _, failed) = unsafe { fronts::eliminate2(&mut w2, &mut tape, sa, la, sb, lb) };
        assert!(!failed);
        let got = signature(&w2[..4 * b.nodes as usize], &tape);
        if got != reference { bad += 1; eprintln!("block {i}: NOT EXACT (bands {} vs {})", got.0.len(), reference.0.len()); }
        prepared.push((arena, sa, la, sb, lb, steps, build));
    }
    eprintln!("two fronts: {} of {} blocks exact", bs.len() - bad, bs.len());
    // exactness of the sequential control too
    for (i, b) in bs.iter().enumerate() {
        let (arena, sa, la, sb, lb, _, _) = &prepared[i];
        work.clear(); work.extend_from_slice(&b.a);
        kernel(true, &mut work, b.nodes, b.n, &mut tape);
        let reference = signature(&work, &tape);
        let mut w2 = arena.clone();
        unsafe { fronts::eliminate2_seq(&mut w2, &mut tape, *sa, *la, *sb, *lb) };
        assert!(signature(&w2[..4 * b.nodes as usize], &tape) == reference, "seq {i}");
    }
    let mut t = vec![[Vec::new(), Vec::new(), Vec::new()]; bs.len()];
    for r in 0..rounds {
        for (i, b) in bs.iter().enumerate() {
            let (arena, sa, la, sb, lb, _, _) = &prepared[i];
            for k in 0..3 {
                let arm = (k + r + i) % 3;
                if arm == 2 {
                    work.clear(); work.extend_from_slice(arena);
                    let t0 = Instant::now();
                    unsafe { fronts::eliminate2_seq(&mut work, &mut tape, *sa, *la, *sb, *lb) };
                    t[i][2].push(t0.elapsed().as_nanos() as f64);
                } else if arm == 1 {
                    work.clear(); work.extend_from_slice(arena);
                    let t0 = Instant::now();
                    unsafe { fronts::eliminate2(&mut work, &mut tape, *sa, *la, *sb, *lb) };
                    t[i][1].push(t0.elapsed().as_nanos() as f64);
                } else {
                    work.clear(); work.extend_from_slice(&b.a);
                    let t0 = Instant::now();
                    kernel(true, &mut work, b.nodes, b.n, &mut tape);
                    t[i][0].push(t0.elapsed().as_nanos() as f64);
                }
            }
        }
    }
    println!("block\tsteps1\tsteps2\tbuild_ns\tbm8_ns\ttwo_ns\tseq_ns");
    for (i, b) in bs.iter().enumerate() {
        let c = counts(&b.a, b.n);
        let (b8, two, sq) = (median(&mut t[i][0]), median(&mut t[i][1]), median(&mut t[i][2]));
        println!("{i}\t{}\t{}\t{:.0}\t{b8:.0}\t{two:.0}\t{sq:.0}", c.steps, prepared[i].5, prepared[i].6);
    }
}

/// One arm's kernel over every block, for Callgrind (`--toggle-collect='*measured*'`).
#[inline(never)]
pub fn measured(arm: &str, prepared: &mut [(Vec<u32>, u32, u32, u32, u32, u32)], tape: &mut [u8]) -> usize {
    let mut steps = 0;
    for (a, nodes, n, sa_la, sb, lb) in prepared.iter_mut() {
        steps += match arm {
            "two" => unsafe { fronts::eliminate2(a, tape, *nodes + 1, *sa_la, *sb, *lb).0 },
            "seq" => unsafe { fronts::eliminate2_seq(a, tape, *nodes + 1, *sa_la, *sb, *lb).0 },
            "v6b" => kernel(false, a, *nodes, *n, tape).0,
            _ => kernel(true, a, *nodes, *n, tape).0,
        };
    }
    steps
}

pub fn one(path: &str, arm: &str) {
    let bs = load(path);
    let mut tape = Vec::new();
    fresh_tape(&mut tape);
    let mut prep = Vec::new();
    for b in &bs {
        let bl = blocks(&b.a, b.m);
        if arm == "two" || arm == "seq" {
            let (arena, _sa, la, sb, lb) = two_front_arena(&b.a, &bl);
            prep.push((arena, b.nodes, b.n, la, sb, lb));
        } else {
            let (order, refl) = arm_order(arm.split('.').nth(1).unwrap_or("orig"), &b.a, &bl);
            let mut out = Vec::new();
            relink(&b.a, &bl, &order, refl, &mut out);
            prep.push((out, b.nodes, b.n, 0, 0, 0));
        }
    }
    let k = if arm.starts_with("v6b") { "v6b" } else { arm.split('.').next().unwrap() };
    let s = measured(k, &mut prep, &mut tape);
    eprintln!("{arm}: {s} steps");
}

/// The (1,1) pre-contraction then the copied BM8 loop, every phase charged.
pub fn prepass_mode(path: &str, rounds: usize) {
    let bs = load(path);
    let mut tape = Vec::new();
    fresh_tape(&mut tape);
    let mut work = Vec::new();
    let mut sc = prepass::Scratch::default();
    let run = |b: &Block, work: &mut Vec<u32>, tape: &mut Vec<u8>, sc: &mut prepass::Scratch, t: &mut [f64; 3]| {
        work.clear(); work.extend_from_slice(&b.a);
        let t0 = Instant::now();
        prepass::detect(work, b.m, &mut sc.pairs);
        let t1 = Instant::now();
        let mut stop = 256usize;
        let rows = unsafe { prepass::contract(work, tape, &mut stop, sc) };
        let t2 = Instant::now();
        // main loop: the copied BM8 kernel, started on the tape where the pre-pass stopped
        let limit = tape.len().saturating_sub(32).min(FLAT_SPACE);
        let mut e = FlatSliceElim::<Narrow> { a: &mut work[..], tape: FlatSlice { v: &mut tape[..], limit, stop, failed: false }, nodes: b.nodes, _links: std::marker::PhantomData };
        let (mut rem, mut steps) = (b.n - rows, 0usize);
        if rem > 0 { unsafe { e.eliminate_narrow_bm8_avx2(&mut rem, &mut steps) } }
        let t3 = Instant::now();
        assert!(rem == 0 && !e.tape.failed);
        t[0] = (t1 - t0).as_nanos() as f64; t[1] = (t2 - t1).as_nanos() as f64; t[2] = (t3 - t2).as_nanos() as f64;
        (sc.pairs.len(), steps)
    };
    let mut info = Vec::new();
    for (i, b) in bs.iter().enumerate() {
        work.clear(); work.extend_from_slice(&b.a);
        kernel(true, &mut work, b.nodes, b.n, &mut tape);
        let reference = signature(&work, &tape);
        let mut tt = [0.0; 3];
        let (pairs, steps) = run(b, &mut work, &mut tape, &mut sc, &mut tt);
        assert!(signature(&work, &tape) == reference, "block {i}: pre-pass not exact");
        info.push((pairs, steps));
    }
    eprintln!("pre-pass exact on {} blocks", bs.len());
    let mut t = vec![[Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()]; bs.len()];
    for r in 0..rounds {
        for (i, b) in bs.iter().enumerate() {
            for k in 0..2 {
                if (k + r + i) % 2 == 1 {
                    let mut tt = [0.0; 3];
                    run(b, &mut work, &mut tape, &mut sc, &mut tt);
                    for j in 0..3 { t[i][1 + j].push(tt[j]) }
                    t[i][4].push(tt.iter().sum());
                } else {
                    work.clear(); work.extend_from_slice(&b.a);
                    let t0 = Instant::now();
                    kernel(true, &mut work, b.nodes, b.n, &mut tape);
                    t[i][0].push(t0.elapsed().as_nanos() as f64);
                }
            }
        }
    }
    println!("block\tsteps\tpairs\tmain_steps\tbm8_ns\tdetect_ns\tcontract_ns\tmain_ns\ttotal_ns");
    for (i, b) in bs.iter().enumerate() {
        let c = counts(&b.a, b.n);
        let md: Vec<f64> = (0..5).map(|j| median(&mut t[i][j])).collect();
        println!("{i}\t{}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}", c.steps, info[i].0, info[i].1, md[0], md[1], md[2], md[3], md[4]);
    }
}

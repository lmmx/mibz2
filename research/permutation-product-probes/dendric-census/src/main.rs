//! Dendric census of maximal repeats on the held-out Wikidata blocks, weighted by current Open
//! edge work. Frozen question: the lease of
//! `permutation-product-discovery--dendric-census` and `registration.md` beside this crate.
//!
//! For every block: the stable LF of the last column gives the rotation order and the text; a
//! cyclic Kasai pass gives adjacent LCPs; a bottom-up LCP-interval traversal visits every
//! internal node of the rotation trie (every right-special factor, including the empty word).
//! A node is a maximal repeat when its rows carry at least two preceding bytes. Its extension
//! graph joins a preceding byte `a` to a following byte `b` when `a m b` occurs; for each child
//! subtree the edges are its preceding-byte set times its branching byte. Each Open retained
//! row (a row in a last-column run of at most LIMIT = 16 rows, or the marked row) is attributed
//! to the deepest maximal repeat whose section contains it.
//!
//! Standalone diagnostic: `#![forbid(unsafe_code)]`, public `mibz2` API only, no timing.

#![forbid(unsafe_code)]

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const OPEN_LIMIT: usize = 16;

type Bits = [u64; 4];

fn pop(b: &Bits) -> u32 {
    b.iter().map(|w| w.count_ones()).sum()
}

fn or(a: &mut Bits, b: &Bits) {
    for i in 0..4 {
        a[i] |= b[i];
    }
}

fn find(p: &mut [u16; 512], mut x: usize) -> usize {
    while p[x] as usize != x {
        p[x] = p[p[x] as usize];
        x = p[x] as usize;
    }
    x
}

/// Extension-graph invariants of one node from its children (branching byte, preceding set).
fn graph(kids: &[(u8, Bits)]) -> (u32, u32, u32, u32) {
    let mut p = [0u16; 512];
    for (i, v) in p.iter_mut().enumerate() {
        *v = i as u16;
    }
    let mut left: Bits = [0; 4];
    let mut e = 0u32;
    for (b, bits) in kids {
        e += pop(bits);
        or(&mut left, bits);
        let rb = 256 + *b as usize;
        for w in 0..4 {
            let mut x = bits[w];
            while x != 0 {
                let a = w * 64 + x.trailing_zeros() as usize;
                x &= x - 1;
                let (ra, rr) = (find(&mut p, a), find(&mut p, rb));
                if ra != rr {
                    p[ra] = rr as u16;
                }
            }
        }
    }
    let l = pop(&left);
    let r = kids.len() as u32;
    let mut roots = 0u32;
    for w in 0..4 {
        let mut x = left[w];
        while x != 0 {
            let a = w * 64 + x.trailing_zeros() as usize;
            x &= x - 1;
            roots += (find(&mut p, a) == a) as u32;
        }
    }
    for (b, _) in kids {
        let rb = 256 + *b as usize;
        roots += (find(&mut p, rb) == rb) as u32;
    }
    (l, r, e, roots)
}

#[derive(Default)]
struct Tally {
    nodes: u64,
    weight: u64,
}

#[derive(Default)]
struct Census {
    blocks: usize,
    bytes: u64,
    retained: u64,
    unattributed: u64,
    maximal_repeats: u64,
    by_shape: BTreeMap<(u32, u32), Tally>,
    by_mu: BTreeMap<i64, Tally>,
    by_depth: BTreeMap<u32, (Tally, Tally)>,
    per_block: String,
}

fn depth_bucket(l: u32) -> u32 {
    match l {
        0..=4 => l,
        5..=8 => 8,
        9..=16 => 16,
        17..=32 => 32,
        33..=64 => 64,
        _ => 65,
    }
}

fn census_block(lc: &[u8], orig: usize, expected: &[u8], limit: usize, c: &mut Census) {
    let n = lc.len();
    // Stable LF and the rotation order.
    let mut cnt = [0usize; 257];
    for &b in lc {
        cnt[b as usize + 1] += 1;
    }
    for i in 0..256 {
        cnt[i + 1] += cnt[i];
    }
    let first_of = cnt;
    let mut lf = vec![0u32; n];
    for (r, &b) in lc.iter().enumerate() {
        lf[r] = cnt[b as usize] as u32;
        cnt[b as usize] += 1;
    }
    let mut sa = vec![u32::MAX; n];
    let mut r = orig;
    for k in 0..n {
        assert_eq!(sa[r], u32::MAX, "block is not one LF cycle");
        sa[r] = ((n - k) % n) as u32;
        r = lf[r] as usize;
    }
    assert_eq!(r, orig);
    let mut text = vec![0u8; n];
    for (rr, &p) in sa.iter().enumerate() {
        let f = (0..256).rev().find(|&b| first_of[b] <= rr).unwrap() as u8;
        text[p as usize] = f;
    }
    assert_eq!(&text[..], expected, "text differs from mibz2::bwt::walk");
    let mut rank = vec![0u32; n];
    for (rr, &p) in sa.iter().enumerate() {
        rank[p as usize] = rr as u32;
    }
    // Cyclic Kasai: lcp[r] between rows r - 1 and r.
    let mut lcp = vec![0u32; n];
    let mut h = 0usize;
    for p in 0..n {
        let rr = rank[p] as usize;
        if rr == 0 {
            h = 0;
            continue;
        }
        let q = sa[rr - 1] as usize;
        while h < n && text[(p + h) % n] == text[(q + h) % n] {
            h += 1;
        }
        assert!(h < n);
        lcp[rr] = h as u32;
        h = h.saturating_sub(1);
    }
    // Open retained rows.
    let mut retained = vec![false; n];
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && lc[j] == lc[i] {
            j += 1;
        }
        if j - i <= limit {
            retained[i..j].iter_mut().for_each(|x| *x = true);
        }
        i = j;
    }
    retained[orig] = true;
    let total: u64 = retained.iter().filter(|&&x| x).count() as u64;
    // Skip pointers over unattributed retained rows.
    let mut next: Vec<u32> = (0..=n as u32).collect();
    fn nxt(next: &mut [u32], mut x: usize) -> usize {
        let mut root = x;
        while next[root] as usize != root {
            root = next[root] as usize;
        }
        while next[x] as usize != root {
            let t = next[x] as usize;
            next[x] = root as u32;
            x = t;
        }
        root
    }
    for k in 0..n {
        if !retained[k] {
            next[k] = k as u32 + 1;
        }
    }
    let mut attributed = 0u64;
    let mut mr = 0u64;
    // Bottom-up LCP intervals.
    struct Frame {
        lcp: u32,
        lb: usize,
        kids: Vec<(u8, Bits)>,
        bits: Bits,
    }
    let leaf = |k: usize| -> Bits {
        let mut b = [0u64; 4];
        b[lc[k] as usize / 64] |= 1 << (lc[k] % 64);
        b
    };
    let label = |row: usize, depth: u32| text[(sa[row] as usize + depth as usize) % n];
    let mut stack: Vec<Frame> = vec![Frame { lcp: 0, lb: 0, kids: Vec::new(), bits: [0; 4] }];
    // pending child: (first row, bits) of the subtree just completed or the current leaf
    let mut finish = |f: Frame, rb: usize, c: &mut Census, next: &mut Vec<u32>| -> Bits {
        let mut bits = f.bits;
        for (_, b) in &f.kids {
            or(&mut bits, b);
        }
        let (l, r, e, b0) = graph(&f.kids);
        if l >= 2 && r >= 2 {
            mr += 1;
            let v = l + r;
            let b1 = e + b0 - v;
            let mu = e as i64 - v as i64 + 1;
            let mut w = 0u64;
            let mut x = nxt(next, f.lb);
            while x <= rb {
                w += 1;
                next[x] = x as u32 + 1;
                x = nxt(next, x);
            }
            attributed += w;
            let t = c.by_shape.entry((b0, b1)).or_default();
            t.nodes += 1;
            t.weight += w;
            let t = c.by_mu.entry(mu).or_default();
            t.nodes += 1;
            t.weight += w;
            let d = c.by_depth.entry(depth_bucket(f.lcp)).or_default();
            let tree = b0 == 1 && b1 == 0;
            let slot = if tree { &mut d.0 } else { &mut d.1 };
            slot.nodes += 1;
            slot.weight += w;
        }
        bits
    };
    let mut last: Option<(usize, Bits)> = None; // completed subtree waiting for its parent
    for k in 0..=n {
        let cur = if k < n { lcp[k] } else { 0 };
        let lb_leaf = k.wrapping_sub(1);
        // the leaf k - 1 is complete once we read lcp[k]
        if k > 0 {
            let lf_bits = leaf(lb_leaf);
            last = Some((lb_leaf, lf_bits));
        }
        let mut lb = lb_leaf;
        while k > 0 && stack.last().unwrap().lcp > cur {
            let mut f = stack.pop().unwrap();
            if let Some((row, b)) = last.take() {
                f.kids.push((label(row, f.lcp), b));
            }
            lb = f.lb;
            let first_row = f.lb;
            let bits = finish(f, k - 1, c, &mut next);
            last = Some((first_row, bits));
        }
        if k == n {
            break;
        }
        if k > 0 && stack.last().unwrap().lcp < cur {
            let mut f = Frame { lcp: cur, lb, kids: Vec::new(), bits: [0; 4] };
            if let Some((row, b)) = last.take() {
                f.kids.push((label(row, cur), b));
            }
            stack.push(f);
        } else if k > 0 {
            let top = stack.last_mut().unwrap();
            if let Some((row, b)) = last.take() {
                let d = top.lcp;
                top.kids.push((label(row, d), b));
            }
        }
    }
    // root (empty word): remaining frame(s)
    while let Some(mut f) = stack.pop() {
        if let Some((row, b)) = last.take() {
            f.kids.push((label(row, f.lcp), b));
        }
        let first_row = f.lb;
        let bits = finish(f, n - 1, c, &mut next);
        last = Some((first_row, bits));
    }
    c.blocks += 1;
    c.bytes += n as u64;
    c.retained += total;
    c.unattributed += total - attributed;
    c.maximal_repeats += mr;
    let _ = writeln!(c.per_block, "{}\t{}\t{}\t{}\t{}", c.blocks, n, total, attributed, mr);
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: dendric-census (wikidata.bz2 | --selftest)");
    if path == "--selftest" {
        selftest();
        return;
    }
    let raw = std::fs::read(&path).expect("read corpus");
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let (mut syms, mut l_buf, mut counts, mut tv) = (Vec::new(), Vec::new(), [0u32; 256], TVector::default());
    let mut admitted = Vec::new();
    let mut total_blocks = 0;
    while let Event::Block { symbols: blk, .. } = scanner.next(std::mem::take(&mut syms)).expect("scan") {
        total_blocks += 1;
        mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        let n = l_buf.len();
        let mut r = usize::from(n > 0);
        for i in 1..n {
            r += (l_buf[i] != l_buf[i - 1]) as usize;
        }
        if r * 64 >= n && r * 100 < n * 21 {
            let mut expected = Vec::with_capacity(n);
            build(&l_buf, &counts, &mut tv);
            walk(&tv, blk.orig_ptr, &mut expected);
            admitted.push((l_buf.clone(), blk.orig_ptr as usize, expected));
        }
        syms = blk.syms;
    }
    assert_eq!(total_blocks, 431);
    assert_eq!(admitted.len(), 233);
    let held = admitted.split_off(TRAIN_SPLIT_BLOCKS);
    assert_eq!(held.len(), 116);
    assert_eq!(held.iter().map(|b| b.0.len()).sum::<usize>(), 104_398_845);
    let mut c = Census::default();
    for (lc, orig, expected) in &held {
        census_block(lc, *orig, expected, OPEN_LIMIT, &mut c);
        eprintln!("block {} n={} retained={} maximal_repeats={}", c.blocks, lc.len(), c.retained, c.maximal_repeats);
    }
    report(&c);
}

fn report(c: &Census) {
    let w = c.retained as f64;
    let attributed: u64 = c.by_shape.values().map(|t| t.weight).sum();
    let tree = c.by_shape.get(&(1, 0)).map_or(0, |t| t.weight);
    let far: u64 = c.by_shape.iter().filter(|((b0, b1), _)| *b1 >= 2 || *b0 >= 3).map(|(_, t)| t.weight).sum();
    let nodes: u64 = c.by_shape.values().map(|t| t.nodes).sum();
    let tree_nodes = c.by_shape.get(&(1, 0)).map_or(0, |t| t.nodes);
    println!("blocks\t{}\nbytes\t{}\nopen_retained_rows\t{}\nunattributed\t{}\nmaximal_repeats\t{}", c.blocks, c.bytes, c.retained, c.unattributed, c.maximal_repeats);
    println!("share_tree\t{:.4}\nshare_nontree\t{:.4}\nshare_far\t{:.4}\nnode_share_tree\t{:.4}", tree as f64 / w, (attributed - tree) as f64 / w, far as f64 / w, tree_nodes as f64 / nodes as f64);
    let verdict = if (attributed - tree) as f64 >= 0.5 * w && far as f64 >= 0.25 * w {
        "DEAD_END (scoped): >=50% non-tree and >=25% far-from-tree"
    } else if tree as f64 >= 0.75 * w {
        "POSITIVE LEAD: >=75% tree"
    } else {
        "INCONCLUSIVE"
    };
    println!("verdict\t{verdict}");
    println!("\n# shape b0 b1: nodes weight share");
    for ((b0, b1), t) in &c.by_shape {
        println!("shape\t{b0}\t{b1}\t{}\t{}\t{:.5}", t.nodes, t.weight, t.weight as f64 / w);
    }
    println!("\n# mu = E - V + 1: nodes weight share");
    for (mu, t) in &c.by_mu {
        println!("mu\t{mu}\t{}\t{}\t{:.5}", t.nodes, t.weight, t.weight as f64 / w);
    }
    println!("\n# depth bucket (65 = >64): tree nodes, tree weight, nontree nodes, nontree weight");
    for (d, (a, b)) in &c.by_depth {
        println!("depth\t{d}\t{}\t{}\t{}\t{}", a.nodes, a.weight, b.nodes, b.weight);
    }
    println!("\n# per block: index n retained attributed maximal_repeats");
    print!("{}", c.per_block);
}

/// Brute force over every factor of small random cyclic texts against `census_block`.
fn selftest() {
    let mut seed = 0x2026_1206u64;
    let mut rnd = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let mut checked = 0;
    for trial in 0..3000 {
        let n = 2 + rnd(40) as usize;
        let sigma = 2 + rnd(3) as u8;
        let mut text: Vec<u8> = (0..n).map(|_| b'a' + rnd(sigma as u64) as u8).collect();
        if trial % 5 == 0 {
            let run = rnd(n as u64) as usize; // long runs exercise thin/thick splitting
            for t in text.iter_mut().take(run) {
                *t = b'a';
            }
        }
        let rot = |p: usize| -> Vec<u8> { (0..n).map(|t| text[(p + t) % n]).collect() };
        if (1..n).any(|d| n % d == 0 && (0..n).all(|t| text[t] == text[t % d])) {
            continue; // primitive blocks only (the held-out blocks are)
        }
        let mut sa: Vec<usize> = (0..n).collect();
        sa.sort_by_key(|&p| rot(p));
        let lc: Vec<u8> = sa.iter().map(|&p| text[(p + n - 1) % n]).collect();
        let orig = sa.iter().position(|&p| p == 0).unwrap();
        let limit = 1 + rnd(4) as usize;
        let mut fast = Census::default();
        census_block(&lc, orig, &text, limit, &mut fast);
        // brute force
        let mut retained = vec![false; n];
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && lc[j] == lc[i] {
                j += 1;
            }
            if j - i <= limit {
                retained[i..j].iter_mut().for_each(|x| *x = true);
            }
            i = j;
        }
        retained[orig] = true;
        let mut shapes: BTreeMap<Vec<u8>, (u32, u32)> = BTreeMap::new();
        for len in 0..n {
            for p in 0..n {
                let m: Vec<u8> = (0..len).map(|t| text[(p + t) % n]).collect();
                if shapes.contains_key(&m) {
                    continue;
                }
                let occ: Vec<usize> = (0..n).filter(|&q| (0..len).all(|t| text[(q + t) % n] == m[t])).collect();
                let mut edges = std::collections::BTreeSet::new();
                for &q in &occ {
                    edges.insert((text[(q + n - 1) % n], text[(q + len) % n]));
                }
                let left: std::collections::BTreeSet<u8> = edges.iter().map(|e| e.0).collect();
                let right: std::collections::BTreeSet<u8> = edges.iter().map(|e| e.1).collect();
                if left.len() < 2 || right.len() < 2 {
                    continue;
                }
                let mut par = [0u16; 512];
                for (k, v) in par.iter_mut().enumerate() {
                    *v = k as u16;
                }
                for &(a, b) in &edges {
                    let (x, y) = (find(&mut par, a as usize), find(&mut par, 256 + b as usize));
                    if x != y {
                        par[x] = y as u16;
                    }
                }
                let b0 = left.iter().filter(|&&a| find(&mut par, a as usize) == a as usize).count()
                    + right.iter().filter(|&&b| find(&mut par, 256 + b as usize) == 256 + b as usize).count();
                let v = left.len() + right.len();
                shapes.insert(m, (b0 as u32, (edges.len() + b0 - v) as u32));
            }
        }
        let mut by_shape: BTreeMap<(u32, u32), (u64, u64)> = BTreeMap::new();
        for s in shapes.values() {
            by_shape.entry(*s).or_default().0 += 1;
        }
        for (r, &p) in sa.iter().enumerate() {
            if !retained[r] {
                continue;
            }
            let rp = rot(p);
            let deepest = (0..n).rev().find(|&l| shapes.contains_key(&rp[..l]));
            if let Some(l) = deepest {
                by_shape.get_mut(&shapes[&rp[..l]]).unwrap().1 += 1;
            }
        }
        let got: BTreeMap<(u32, u32), (u64, u64)> =
            fast.by_shape.iter().map(|(k, t)| (*k, (t.nodes, t.weight))).collect();
        assert_eq!(got, by_shape, "text {:?} limit {limit}", String::from_utf8_lossy(&text));
        checked += 1;
    }
    println!("selftest: {checked} primitive texts agree with brute force");
}

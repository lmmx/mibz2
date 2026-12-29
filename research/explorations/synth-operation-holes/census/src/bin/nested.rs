#![forbid(unsafe_code)]
//! Nested composition. A node is an interval of rows and a displacement. A node whose image lies in
//! one node is composed with it; one that straddles is cut into child nodes, which are composed in
//! turn. An entry interval then follows composed nodes and is cut only where its rows part.
//! Counts the nodes of each level and the hops of all entries; checks every band row by row.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
const LIMIT: u32 = 16;
const NO: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Strip { from: u32, to: u32, w: u32 }

fn strips(l: &[u8], p: u32, c0: &[u32; 256]) -> Vec<Strip> {
    let mut at = *c0;
    let (mut v, mut i) = (Vec::new(), 0);
    while i < l.len() {
        let c = l[i] as usize;
        let mut j = i + 1;
        while j < l.len() && l[j] == l[i] { j += 1; }
        let (from, w, to) = (i as u32, (j - i) as u32, at[c]);
        at[c] += w;
        if w > LIMIT {
            if p >= from && p < from + w {
                let k = p - from;
                if k > 0 { v.push(Strip { from, to, w: k }); }
                if k + 1 < w { v.push(Strip { from: p + 1, to: to + k + 1, w: w - k - 1 }); }
            } else { v.push(Strip { from, to, w }); }
        }
        i = j;
    }
    v
}


/// `[at, at + w)` goes to `[at + disp, ..)` in `len` steps of LF, inside strip rows until then
#[derive(Clone, Copy)]
struct Node { at: u32, w: u32, disp: i64, len: u32, kids: (u32, u32), state: u8 }
const NEW: u8 = 0; const BUSY: u8 = 1; const DONE: u8 = 2; // DONE: kids cover the image

struct Forest { nodes: Vec<Node>, strips: Vec<Strip>, n: u32, compose: u64, look: u64, depth: Vec<u64>, scan: u64 }
const THIN: u32 = u32::MAX - 1;
#[derive(Clone, Copy)]
struct Kid { at: u32, w: u32, node: u32 } // `node` THIN: the rows are retained

impl Forest {
    fn find(&mut self, x: u32) -> usize { self.look += 1; self.strips.partition_point(|q| q.from + q.w <= x) }
}

fn solve(f: &mut Forest, kids: &mut Vec<Kid>, i: usize, level: usize) {
    if f.nodes[i].state == DONE { return; }
    assert!(f.nodes[i].state == NEW, "cycle without a retained row");
    f.nodes[i].state = BUSY;
    if f.depth.len() <= level { f.depth.resize(level + 1, 0); }
    f.depth[level] += 1;
    // the image lies in rows covered by strips and gaps; then, inside a done node, by its kids
    loop {
        let nd = f.nodes[i];
        let y = (nd.at as i64 + nd.disp) as u32;
        let k = f.find(y);
        let (kf, ke) = if k < f.strips.len() { (f.strips[k].from, f.strips[k].from + f.strips[k].w) } else { (f.n, f.n) };
        if kf <= y && y + nd.w <= ke {
            // wholly in strip k: take k's composed step
            solve(f, kids, k, 0);
            let q = f.nodes[k];
            f.nodes[i].disp += q.disp; f.nodes[i].len += q.len; f.compose += 1;
            // now the rows are in the image of k, which k's kids cut
            let mut at = (nd.at as i64 + f.nodes[i].disp) as u32;
            let mut host = q;
            loop {
                let (a, b) = host.kids;
                let ks = &kids[a as usize..b as usize];
                let h = ks.partition_point(|c| c.at + c.w <= at);
                f.scan += 1;
                let c = ks[h];
                if at + nd.w <= c.at + c.w {
                    if c.node == THIN { // one retained interval
                        let s = kids.len() as u32;
                        kids.push(Kid { at, w: nd.w, node: THIN });
                        f.nodes[i].kids = (s, s + 1); f.nodes[i].state = DONE; return;
                    }
                    solve(f, kids, c.node as usize, level + 1);
                    let q = f.nodes[c.node as usize];
                    f.nodes[i].disp += q.disp; f.nodes[i].len += q.len; f.compose += 1;
                    at = (nd.at as i64 + f.nodes[i].disp) as u32;
                    host = q;
                } else {
                    // straddles kids of the host: cut there
                    let list: Vec<Kid> = ks[h..].iter().take_while(|c| c.at < at + nd.w).copied().collect();
                    cut(f, kids, i, at, nd.w, &list);
                    return;
                }
            }
        }
        let mut list = Vec::new();
        let (mut u, mut k) = (y, k);
        while u < y + nd.w {
            let (kf, ke) = if k < f.strips.len() { (f.strips[k].from, f.strips[k].from + f.strips[k].w) } else { (f.n, f.n) };
            if u < kf { list.push(Kid { at: u, w: kf - u, node: THIN }); u = kf; }
            else { list.push(Kid { at: u, w: ke - u, node: k as u32 }); u = ke; k += 1; }
        }
        cut(f, kids, i, y, nd.w, &list);
        return;
    }
}

/// Node `i`'s image `[at, at + w)` is covered by `list`: its kids are the overlaps
fn cut(f: &mut Forest, kids: &mut Vec<Kid>, i: usize, at: u32, w: u32, list: &[Kid]) {
    let mut mine = Vec::new();
    for c in list {
        let (lo, hi) = (c.at.max(at), (c.at + c.w).min(at + w));
        if c.node == THIN { mine.push(Kid { at: lo, w: hi - lo, node: THIN }); continue; }
        let q = f.nodes[c.node as usize];
        if q.at == lo && q.w == hi - lo { mine.push(Kid { at: lo, w: hi - lo, node: c.node }); continue; }
        // part of node c: a new node with c's own first step
        let (disp, len) = if (c.node as usize) < f.strips.len() { let s = f.strips[c.node as usize]; (s.to as i64 - s.from as i64, 1) } else { (q.disp, q.len) };
        f.nodes.push(Node { at: lo, w: hi - lo, disp, len, kids: (0, 0), state: NEW });
        mine.push(Kid { at: lo, w: hi - lo, node: f.nodes.len() as u32 - 1 });
    }
    let s = kids.len() as u32;
    kids.extend(mine);
    f.nodes[i].kids = (s, kids.len() as u32);
    f.nodes[i].state = DONE;
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let tsv = std::fs::read_to_string("research/cost-map/results/block-costs.tsv").unwrap();
    let open: Vec<bool> = tsv.lines().skip(1).map(|r| r.split('\t').nth(1) == Some("1")).collect();
    let data = std::fs::read(path).unwrap();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    let mut z = [0u64; 12];
    let mut depth = vec![0u64; 64];
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, Kernels::detect()).unwrap();
        if open.get(idx) == Some(&true) {
            let n = l.len() as u32;
            let (mut c0, mut acc) = ([0u32; 256], 0);
            for a in 0..256 { c0[a] = acc; acc += counts[a]; }
            let s = strips(&l, b.orig_ptr, &c0);
            let mut lf = vec![0u32; n as usize];
            let mut at = c0;
            for (i, &c) in l.iter().enumerate() { lf[i] = at[c as usize]; at[c as usize] += 1; }
            let mut thin = vec![true; n as usize];
            for a in &s { for r in a.from..a.from + a.w { thin[r as usize] = false; } }
            // entries: strip rows that no strip maps to
            let mut hit = vec![false; n as usize];
            for a in &s { for r in a.to..a.to + a.w { hit[r as usize] = true; } }
            let mut work = Vec::new();
            for (j, a) in s.iter().enumerate() {
                let mut x = a.from;
                while x < a.from + a.w {
                    if hit[x as usize] { x += 1; continue; }
                    let e = (x..a.from + a.w).find(|&r| hit[r as usize]).unwrap_or(a.from + a.w);
                    work.push((x, e - x, x, 0u32, j as u32));
                    x = e;
                }
            }
            let entries = work.len() as u64;
            let mut f = Forest { nodes: s.iter().map(|a| Node { at: a.from, w: a.w, disp: a.to as i64 - a.from as i64, len: 1, kids: (0, 0), state: NEW }).collect(), strips: s, n, compose: 0, look: 0, depth: Vec::new(), scan: 0 };
            let mut kids = Vec::new();
            let (mut hops, mut bands, mut rows) = (0u64, 0u64, 0u64);
            while let Some((x, w, first, ln, node)) = work.pop() {
                solve(&mut f, &mut kids, node as usize, 0);
                hops += 1;
                let q = f.nodes[node as usize];
                let y = (x as i64 + q.disp) as u32;
                let ln = ln + q.len;
                for c in &kids[q.kids.0 as usize..q.kids.1 as usize] {
                    let (lo, hi) = (c.at.max(y), (c.at + c.w).min(y + w));
                    if lo >= hi { continue; }
                    if c.node == THIN {
                        for r0 in lo..hi {
                            let (mut r, mut t) = (first + (r0 - y), 0);
                            while !thin[r as usize] { r = lf[r as usize]; t += 1; }
                            assert!(r == r0 && t == ln, "band wrong");
                        }
                        bands += 1; rows += (hi - lo) as u64;
                    } else { work.push((lo, hi - lo, first + (lo - y), ln, c.node)); }
                }
            }
            for (a, v) in z.iter_mut().zip([1, f.strips.len() as u64, entries, f.nodes.len() as u64, f.compose, f.look, f.scan, hops, bands, rows]) { *a += v; }
            for (a, v) in depth.iter_mut().zip(&f.depth) { *a += v; }
        }
        idx += 1;
        syms = b.syms;
    }
    for (k, v) in ["blocks", "strips", "entries", "nodes", "compositions", "strip_lookups", "kid_lookups", "entry_hops", "nonliteral_bands", "nonliteral_rows"].iter().zip(z) { println!("{k}\t{v}"); }
    println!("nodes solved by nesting level\t{:?}", depth.iter().take_while(|&&x| x > 0).collect::<Vec<_>>());
}

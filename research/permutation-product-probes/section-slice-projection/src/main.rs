//! Slice-projection supply of the derived column L_D on A = I(top_3gram).
//! Counts and exact identity checks only (registration.md). No timing.
#![forbid(unsafe_code)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const DEPTHS: [usize; 6] = [1, 2, 3, 4, 8, 16];

struct Geom {
    lf: Vec<u32>,
    fl: Vec<u32>,
    f_byte: Vec<u8>,
}

fn geom(l: &[u8]) -> Geom {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        f_byte[starts[c]..starts[c] + counts[c]].fill(c as u8);
    }
    let mut fl = vec![0u32; n];
    let mut lf = vec![0u32; n];
    let mut pos = starts;
    for (y, &b) in l.iter().enumerate() {
        let x = pos[b as usize];
        fl[x] = y as u32;
        lf[y] = x as u32;
        pos[b as usize] = x + 1;
    }
    Geom { lf, fl, f_byte }
}

/// Same rule as derived-column-routing's `find_top_kgram_interval` (first maximal on ties).
fn top_kgram(g: &Geom, k: usize) -> (usize, usize) {
    let n = g.f_byte.len();
    let mut best = (0usize, 0usize);
    let mut best_len = 0usize;
    let mut prev: Option<[u8; 4]> = None;
    let mut run_lo = 0usize;
    for x in 0..=n {
        let key = if x < n {
            let mut buf = [0u8; 4];
            let mut y = x;
            for slot in buf.iter_mut().take(k) {
                *slot = g.f_byte[y];
                y = g.fl[y] as usize;
            }
            Some(buf)
        } else {
            None
        };
        if key != prev {
            if prev.is_some() && x - run_lo > best_len {
                best_len = x - run_lo;
                best = (run_lo, x);
            }
            run_lo = x;
            prev = key;
        }
    }
    best
}

#[derive(Default, Clone, Debug)]
struct Stats {
    blocks: usize,
    n: u64,
    k: u64,
    r_d: u64,
    sigma_d: u64,
    unvisited_rows: u64,
    slice_runs_root: u64,
    q: u64,
    t: u64,
    b: u64,
    q_b: u64,
    max_depth: u64,
    /// post-hoc (not frozen): unary nodes whose parent is branching or that are the root
    chains: u64,
    /// boundaries whose first difference is at depth <= DEPTHS[i]
    depth_le: [u64; 6],
    boundaries: u64,
    lemma_failures: u64,
    partition_failures: u64,
}

impl Stats {
    fn add(&mut self, o: &Stats) {
        self.blocks += o.blocks;
        self.n += o.n;
        self.k += o.k;
        self.r_d += o.r_d;
        self.sigma_d += o.sigma_d;
        self.unvisited_rows += o.unvisited_rows;
        self.slice_runs_root += o.slice_runs_root;
        self.q += o.q;
        self.t += o.t;
        self.b += o.b;
        self.q_b += o.q_b;
        self.max_depth = self.max_depth.max(o.max_depth);
        self.chains += o.chains;
        for i in 0..6 {
            self.depth_le[i] += o.depth_le[i];
        }
        self.boundaries += o.boundaries;
        self.lemma_failures += o.lemma_failures;
        self.partition_failures += o.partition_failures;
    }
}

/// Analyse one block: reference walk, slice-projection construction, checks, counts.
fn analyse(l: &[u8]) -> Stats {
    let n = l.len();
    let g = geom(l);
    let (lo, hi) = top_kgram(&g, 3);
    let in_a = |x: usize| x >= lo && x < hi;
    let k = hi - lo;
    let mut st = Stats {
        blocks: 1,
        n: n as u64,
        k: k as u64,
        ..Default::default()
    };
    if k == 0 {
        return st;
    }

    // ---- Reference: direct per-anchor backward walk. ----
    let mut off = Vec::with_capacity(k + 1);
    let mut arena: Vec<u8> = Vec::with_capacity(n);
    let mut visited = 0u64;
    off.push(0usize);
    for j in lo..hi {
        let mut x = j;
        loop {
            arena.push(l[x]);
            visited += 1;
            x = g.lf[x] as usize;
            if in_a(x) {
                break;
            }
        }
        off.push(arena.len());
    }
    st.unvisited_rows = n as u64 - visited;
    let label = |i: usize| &arena[off[i]..off[i + 1]];
    let mut ids: HashMap<&[u8], u32> = HashMap::new();
    let mut ref_id = Vec::with_capacity(k);
    for i in 0..k {
        let nid = ids.len() as u32;
        ref_id.push(*ids.entry(label(i)).or_insert(nid));
    }
    st.sigma_d = ids.len() as u64;
    st.r_d = 1;
    for i in 1..k {
        if ref_id[i] != ref_id[i - 1] {
            st.r_d += 1;
            st.boundaries += 1;
            let (a, b) = (label(i - 1), label(i));
            let mut d = 0;
            while d < a.len() && d < b.len() && a[d] == b[d] {
                d += 1;
            }
            // prefix-free: d < min(len); first difference at 0-based d => depth d+1
            if d >= a.len() || d >= b.len() {
                st.lemma_failures += 1; // prefix-freeness violated
            }
            for (t, &dd) in DEPTHS.iter().enumerate() {
                if d < dd {
                    st.depth_le[t] += 1;
                }
            }
        }
    }

    // ---- Slice-projection construction over the backward context trie. ----
    // A node is (row interval [a,b), depth d, anchors in row order).  Anchors are
    // carried only for verification (E1); the counted operations are the L-run pieces.
    let mut cons_class = vec![u32::MAX; k];
    let mut next_class = 0u32;
    let mut stack: Vec<(usize, usize, usize, Vec<u32>, bool)> =
        vec![(lo, hi, 0, (0..k as u32).collect(), false)];
    while let Some((a, b, d, anchors, parent_unary)) = stack.pop() {
        st.t += 1;
        st.max_depth = st.max_depth.max(d as u64);
        // Lemma: L[N(s)] is the projection of L_D (label byte at index d).
        for (r, &an) in (a..b).zip(anchors.iter()) {
            let lab = label(an as usize);
            if lab.len() <= d || lab[d] != l[r] {
                st.lemma_failures += 1;
            }
        }
        // Pieces: maximal L-runs within the slice, grouped by byte (children).
        let mut pieces = 0u64;
        // child byte -> (start row in child, next expected row, terminal flag, anchors)
        let mut groups: Vec<(u8, usize, usize, bool, Vec<u32>)> = Vec::new();
        let mut slot: [u16; 256] = [u16::MAX; 256];
        let mut p = a;
        while p < b {
            let c = l[p];
            let mut q = p + 1;
            while q < b && l[q] == c {
                q += 1;
            }
            pieces += 1;
            let img = g.lf[p] as usize;
            // order/contiguity of the image piece (one LF of the start, move arithmetic)
            for (o, r) in (p..q).enumerate() {
                if g.lf[r] as usize != img + o {
                    st.lemma_failures += 1;
                }
            }
            let term = in_a(img);
            if term != in_a(img + (q - p) - 1) {
                st.lemma_failures += 1;
            }
            let s = slot[c as usize];
            if s == u16::MAX {
                slot[c as usize] = groups.len() as u16;
                groups.push((c, img, img + (q - p), term, anchors[p - a..q - a].to_vec()));
            } else {
                let gr = &mut groups[s as usize];
                if gr.2 != img || gr.3 != term {
                    st.lemma_failures += 1; // child not contiguous / mixed terminality
                }
                gr.2 = img + (q - p);
                gr.4.extend_from_slice(&anchors[p - a..q - a]);
            }
            p = q;
        }
        st.q += pieces;
        if pieces >= 2 {
            st.b += 1;
            st.q_b += pieces;
        } else if !parent_unary {
            st.chains += 1;
        }
        if d == 0 {
            st.slice_runs_root = pieces;
        }
        for (_c, s0, e0, term, ans) in groups {
            if ans.windows(2).any(|w| w[0] >= w[1]) {
                st.lemma_failures += 1; // order not preserved
            }
            if term {
                for &an in &ans {
                    cons_class[an as usize] = next_class;
                    if label(an as usize).len() != d + 1 {
                        st.lemma_failures += 1;
                    }
                }
                next_class += 1;
            } else {
                stack.push((s0, e0, d + 1, ans, pieces < 2));
            }
        }
    }
    // E1: constructed classes equal reference classes (bijection) and same boundaries.
    let mut c2r: HashMap<u32, u32> = HashMap::new();
    let mut r2c: HashMap<u32, u32> = HashMap::new();
    for i in 0..k {
        let c = cons_class[i];
        let r = ref_id[i];
        if c == u32::MAX || *c2r.entry(c).or_insert(r) != r || *r2c.entry(r).or_insert(c) != c {
            st.partition_failures += 1;
        }
    }
    st
}

fn bwt_naive(text: &[u8]) -> Vec<u8> {
    let n = text.len();
    let mut rot: Vec<usize> = (0..n).collect();
    rot.sort_by(|&x, &y| {
        for t in 0..n {
            let (a, b) = (text[(x + t) % n], text[(y + t) % n]);
            if a != b {
                return a.cmp(&b);
            }
        }
        std::cmp::Ordering::Equal
    });
    rot.iter().map(|&x| text[(x + n - 1) % n]).collect()
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

fn synthetic() -> Stats {
    let mut tot = Stats::default();
    let mut rng = Lcg(0x5eed_51ce);
    let mut cases = 0;
    for len in [8usize, 16, 40, 100, 300, 1000, 2000] {
        for sigma in [2u64, 3, 4, 6] {
            for rep in 0..8 {
                let text: Vec<u8> = match rep % 4 {
                    3 => {
                        // non-primitive: u^m (multi-cycle LF)
                        let ul = 1 + (rng.next() % 7) as usize;
                        let u: Vec<u8> =
                            (0..ul).map(|_| b'a' + (rng.next() % sigma) as u8).collect();
                        let m = (len / ul).max(2);
                        u.iter().cycle().take(ul * m).copied().collect()
                    }
                    0 => (0..len)
                        .map(|_| b'a' + (rng.next() % sigma) as u8)
                        .collect(),
                    1 => {
                        // run-heavy
                        let mut t = Vec::new();
                        while t.len() < len {
                            let c = b'a' + (rng.next() % sigma) as u8;
                            let r = 1 + (rng.next() % 9) as usize;
                            t.extend(std::iter::repeat_n(c, r));
                        }
                        t.truncate(len);
                        t
                    }
                    _ => {
                        // word-like: small vocabulary of words, possibly periodic
                        let vocab: Vec<Vec<u8>> = (0..(2 + rng.next() % 5))
                            .map(|_| {
                                (0..(1 + rng.next() % 6))
                                    .map(|_| b'a' + (rng.next() % sigma) as u8)
                                    .collect()
                            })
                            .collect();
                        let mut t = Vec::new();
                        while t.len() < len {
                            t.extend_from_slice(&vocab[(rng.next() % vocab.len() as u64) as usize]);
                        }
                        t.truncate(len);
                        t
                    }
                };
                let l = bwt_naive(&text);
                let s = analyse(&l);
                if s.lemma_failures + s.partition_failures > 0 {
                    eprintln!(
                        "COUNTEREXAMPLE text={:?} lemma={} partition={}",
                        String::from_utf8_lossy(&text),
                        s.lemma_failures,
                        s.partition_failures
                    );
                }
                tot.add(&s);
                cases += 1;
            }
        }
    }
    eprintln!(
        "synthetic: {cases} texts, lemma_failures={}, partition_failures={}, unvisited_rows={}",
        tot.lemma_failures, tot.partition_failures, tot.unvisited_rows
    );
    tot
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let syn = synthetic();
    if args.len() < 2 {
        std::process::exit(if syn.lemma_failures + syn.partition_failures == 0 {
            0
        } else {
            1
        });
    }
    let raw = std::fs::read(&args[1]).expect("read corpus");
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut primary = 0usize;
    let mut total_blocks = 0usize;
    let mut tot = Stats::default();
    println!("block\tn\tk\tr_D\tsigma_D\tr_slice\tQ\tT\tB\tQ_B\tmax_depth\tboundaries\tle1\tle2\tle3\tle4\tle8\tle16\tunvisited\tlemma_fail\tpart_fail");
    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan")
    {
        total_blocks += 1;
        mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        let n = l_buf.len();
        let mut r = usize::from(n > 0);
        for i in 1..n {
            if l_buf[i] != l_buf[i - 1] {
                r += 1;
            }
        }
        if r * 64 >= n && r * 100 < n * 21 {
            primary += 1;
            if primary > TRAIN_SPLIT_BLOCKS {
                let s = analyse(&l_buf);
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    primary - 1 - TRAIN_SPLIT_BLOCKS,
                    s.n, s.k, s.r_d, s.sigma_d, s.slice_runs_root, s.q, s.t, s.b, s.q_b,
                    s.max_depth, s.boundaries, s.depth_le[0], s.depth_le[1], s.depth_le[2],
                    s.depth_le[3], s.depth_le[4], s.depth_le[5], s.unvisited_rows,
                    s.lemma_failures, s.partition_failures
                );
                tot.add(&s);
            }
        }
        syms = blk.syms;
    }
    assert_eq!(total_blocks, 431);
    assert_eq!(primary, 233);
    eprintln!("heldout totals: {tot:?}");
}

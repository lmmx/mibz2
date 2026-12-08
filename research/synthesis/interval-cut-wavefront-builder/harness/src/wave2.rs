//! W2: as W1 (`wave.rs`), with Open's construction on D done as a second wavefront.
//! W1: a residual builder for `fixed:GF:1:4` whose level-1 induction is the clock-fibre
//! wavefront (floors in row order by a stable partition by letter over the run records).
//! Level 2 (Open's construction on D) and the dictionary follow F1 (`fast.rs`). It must return
//! exactly what `reference::residual` returns. Research only; see ../README.md.

use mibz2::ideal::construction;

const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
/// Rows per sample of the row -> run index.

/// The census grid point k/16 snapped to the nearest F-bucket boundary (ties to the lower);
/// identical to the reference.
fn snapped(counts: &[u32; 256], n: usize, k: usize) -> usize {
    let target = (k * n / 16) as i64;
    let mut best = 0i64;
    let mut acc = 0i64;
    for &c in counts {
        if c > 0 {
            acc += i64::from(c);
            if (acc - target).abs() < (best - target).abs() {
                best = acc;
            }
        }
    }
    best as usize
}

/// Reusable scratch, one per worker thread.
#[derive(Default)]
pub struct Scratch {
    // maximal runs of L
    start: Vec<u32>,
    lfs: Vec<u32>,
    byte: Vec<u8>,
    // level-1 groups
    g_first: Vec<u32>,
    g_width: Vec<u32>,
    g_exit: Vec<u32>,
    g_spell: Vec<(u32, u32)>,
    g_lit: Vec<u16>,
    pool: Vec<u8>,
    // D segments (maximal D-runs) in row order
    s_start: Vec<u32>,
    s_tok: Vec<u32>,
    s_lfd: Vec<u32>,
    s_kbase: Vec<u32>,
    s_kend: Vec<u32>,
    // segments grouped by byte (stable), hence by token in row order
    by_byte: Vec<u32>,
    s_byte: Vec<u8>,
    // level 2
    chain: Vec<u32>,
    token_code: Vec<u32>,
    next: Vec<u32>,
    code: Vec<u32>,
    // wavefront: current floor, sub-pieces, tree
    fx: Vec<u32>,
    fw: Vec<u32>,
    fo: Vec<u32>,
    fnode: Vec<u32>,
    tx: Vec<u32>,
    tw: Vec<u32>,
    to: Vec<u32>,
    tnode: Vec<u32>,
    tletter: Vec<u8>,
    tree: Vec<u32>,
    rr: Vec<[u32; 2]>,
    px: Vec<u32>,
    pw: Vec<u32>,
    po: Vec<u32>,
    pn: Vec<u32>,
    pj: Vec<u32>,
    order2: Vec<u64>,
    // level-2 wavefront: pieces [y, w, element offset, token, node], chunks, path nodes
    l2cur: Vec<[u32; 5]>,
    l2nxt: Vec<[u32; 5]>,
    l2exit: Vec<[u32; 5]>,
    l2node: Vec<[u32; 3]>,
    l2slot: Vec<u32>,
    // exits: (o, w, e, node, h) and the token order
    e_o: Vec<u32>,
    e_w: Vec<u32>,
    e_e: Vec<u32>,
    e_node: Vec<u32>,
    e_h: Vec<u32>,
    order: Vec<u64>,
    rank: RankBits,
    srank: RankBits,
}

/// Run starts as a bitvector with per-word cumulative counts: the run holding row x is
/// rank(x) - 1, branch-free.
#[derive(Default)]
pub struct RankBits {
    w: Vec<(u64, u32)>,
}

impl RankBits {
    pub fn build(&mut self, starts: &[u32], n: u32) {
        let words = (n as usize >> 6) + 1;
        self.w.clear();
        self.w.resize(words, (0, 0));
        for &x in starts {
            self.w[(x >> 6) as usize].0 |= 1u64 << (x & 63);
        }
        let mut acc = 0u32;
        for e in self.w.iter_mut() {
            e.1 = acc;
            acc += e.0.count_ones();
        }
    }
    #[inline(always)]
    pub fn run(&self, x: u32) -> usize {
        let (bits, cum) = self.w[(x >> 6) as usize];
        let m = bits & (u64::MAX >> (63 - (x & 63)));
        (cum + m.count_ones()) as usize - 1
    }
}

pub static STATS: [std::sync::atomic::AtomicU64; 8] = // pieces subpieces passes groups spellbytes segs m
    [const { std::sync::atomic::AtomicU64::new(0) }; 8];
fn stat(i: usize, v: u64) {
    if !PHASES_ON.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    STATS[i].fetch_add(v, std::sync::atomic::Ordering::Relaxed);
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch::default());
}

/// Diagnostic only (README section 5): stop after level 1 and its spellings.
pub static L1_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn residual(records: &[u16], n: u32, p: u32) -> Option<construction::Substitute> {
    SCRATCH.with(|s| build(&mut s.borrow_mut(), records, n, p))
}

/// Exploratory per-phase time (ns), summed over blocks: runs, level 1, spelling+order, D, level 2.
pub static PHASE: [std::sync::atomic::AtomicU64; 10] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 10];
/// Exploratory ablation (bench only): skip the stable partition (floors left unsorted).
pub static UNSORTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Per-phase timing is on only in the single-threaded bench.
pub static PHASES_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[inline(always)]
fn phase(i: usize, t: &mut std::time::Instant) {
    if !PHASES_ON.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let now = std::time::Instant::now();
    PHASE[i].fetch_add((now - *t).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
    *t = now;
}
pub fn phases_reset() {
    for a in PHASE.iter().chain(STATS.iter()) {
        a.store(0, std::sync::atomic::Ordering::SeqCst);
    }
}
pub fn phases_report(blocks: usize) -> String {
    let v: Vec<f64> = PHASE
        .iter()
        .map(|a| a.load(std::sync::atomic::Ordering::SeqCst) as f64 / blocks as f64 / 1e3)
        .collect();
    let st: Vec<f64> = STATS
        .iter()
        .map(|a| a.load(std::sync::atomic::Ordering::SeqCst) as f64 / blocks as f64)
        .collect();
    format!(
        "phases us/block: runs {:.1} rank {:.1} scatter {:.1} mark {:.1} level1 {:.1} spell+order {:.1} D {:.1} level2 {:.1} mark {:.1}; per block: pieces {:.0} subpieces {:.0} passes {:.1} dictbytes {:.0} l2visits {:.0} segs {:.0} m {:.0} chunks {:.0}",
        v[6], v[7], v[8], v[0], v[1], v[2], v[3], v[4], v[5], st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7]
    )
}


fn build(s: &mut Scratch, records: &[u16], n32: u32, p32: u32) -> Option<construction::Substitute> {
    let mut tm = std::time::Instant::now();
    let n = n32 as usize;
    if p32 >= n32 {
        return None;
    }
    // ---- maximal runs, histogram, LF bases
    let mut counts = [0u32; 256];
    // maximal runs by branch-free compaction of the capped records
    s.start.clear();
    s.byte.clear();
    s.start.resize(records.len() + 1, 0);
    s.byte.resize(records.len() + 1, 0);
    let mut row = 0u32;
    let mut prev: u32 = u32::MAX;
    let mut k = 0usize;
    {
        let (st, by) = (&mut s.start[..], &mut s.byte[..]);
        for &r in records {
            let (c, w) = (u32::from(r >> 8), u32::from(r & 255));
            st[k] = row;
            by[k] = c as u8;
            k += usize::from(c != prev && w != 0);
            prev = if w != 0 { c } else { prev };
            counts[c as usize] += w;
            row += w;
        }
    }
    if row as usize != n {
        return None;
    }
    let runs = k;
    s.start.truncate(runs);
    s.byte.truncate(runs);
    s.start.push(n32);
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut nextf = base;
    s.lfs.clear();
    s.lfs.reserve(runs);
    for j in 0..runs {
        let c = usize::from(s.byte[j]);
        s.lfs.push(nextf[c]);
        nextf[c] += s.start[j + 1] - s.start[j];
    }
    phase(6, &mut tm);
    s.rank.build(&s.start[..runs], n32);
    s.rr.clear();
    s.rr.extend((0..runs).map(|j| [s.start[j], s.lfs[j]]));
    s.rr.push([n32, 0]);
    let (start, lfs, byte, rk) = (&s.start[..], &s.lfs[..], &s.byte[..], &s.rank);
    let lf = |x: u32| -> (u32, usize) {
        let j = rk.run(x);
        (lfs[j] + (x - start[j]), j)
    };
    let (lo, hi) = (snapped(&counts, n, 1) as u32, snapped(&counts, n, 4) as u32);
    if lo >= hi {
        return None;
    }
    let inside = |x: u32| lo <= x && x < hi;
    phase(7, &mut tm);
    // ---- mark transport
    let (mut mk, mut d) = (p32, 0usize);
    while !inside(mk) {
        mk = lf(mk).0;
        d += 1;
        if d > n {
            return None;
        }
    }
    phase(0, &mut tm);
    // ---- level 1: first/stop per byte over I
    let mut first = [u32::MAX; 256];
    let mut stop = [0u32; 256];
    let j0 = rk.run(lo);
    let mut j = j0;
    while start[j] < hi {
        let (a, b) = (start[j].max(lo), start[j + 1].min(hi));
        let c = usize::from(byte[j]);
        if first[c] == u32::MAX {
            first[c] = lfs[j] + (a - start[j]);
        }
        stop[c] = lfs[j] + (b - start[j]);
        j += 1;
    }
    let mut group_begin = [0u32; 257];
    {
        let fx = &mut s.fx;
        let fw = &mut s.fw;
        let fo = &mut s.fo;
        let fnode = &mut s.fnode;
        let tx = &mut s.tx;
        let tw = &mut s.tw;
        let to = &mut s.to;
        let tnode = &mut s.tnode;
        let tletter = &mut s.tletter;
        let tree = &mut s.tree;
        let rr = &s.rr;
        let (px, pw, po, pn, pj) = (&mut s.px, &mut s.pw, &mut s.po, &mut s.pn, &mut s.pj);
        let order2 = &mut s.order2;
        let e_o = &mut s.e_o;
        let e_w = &mut s.e_w;
        let e_e = &mut s.e_e;
        let e_node = &mut s.e_node;
        let e_h = &mut s.e_h;
        let order = &mut s.order;
        let g_first = &mut s.g_first;
        let g_width = &mut s.g_width;
        let g_exit = &mut s.g_exit;
        let g_spell = &mut s.g_spell;
        let g_lit = &mut s.g_lit;
        let pool = &mut s.pool;
        fx.clear();
        fw.clear();
        fo.clear();
        fnode.clear();
        tree.clear();
        e_o.clear();
        e_w.clear();
        e_e.clear();
        e_node.clear();
        e_h.clear();
        // floor 0: the LF image of I by letter, in row order (buckets are ordered by letter)
        for c in 0..256 {
            if first[c] == u32::MAX {
                continue;
            }
            fx.push(first[c]);
            fw.push(stop[c] - first[c]);
            fo.push(first[c]);
            let root = tree.len() as u32;
            fnode.push(root);
            tree.push((root << 8) | c as u32);
        }
        let mut h = 0u32;
        let mut nf = fx.len();
        let mut cnt = [0u32; 256];
        let (mut pieces, mut subs) = (0u64, 0u64);
        let rr = &rr[..];
        loop {
            // (a) cut the floor at lo and hi; inside parts leave as groups; exterior parts get
            // their run index by rank (independent loads). Buffers are pre-sized and written by
            // index (at most two exterior parts per piece).
            for v in [&mut *px, &mut *pw, &mut *po, &mut *pn, &mut *pj] {
                if v.len() < 2 * nf + 1 {
                    v.resize(2 * nf + 1, 0);
                }
            }
            let mut np = 0usize;
            for i in 0..nf {
                let (x0, w0, o0, nd) = (fx[i], fw[i], fo[i], fnode[i]);
                let end0 = x0 + w0;
                if end0 <= lo || x0 >= hi {
                    px[np] = x0;
                    pw[np] = w0;
                    po[np] = o0;
                    pn[np] = nd;
                    pj[np] = rk.run(x0) as u32;
                    np += 1;
                    continue;
                }
                let a = x0.max(lo);
                let b = end0.min(hi);
                e_o.push(o0 + (a - x0));
                e_w.push(b - a);
                e_e.push(a);
                e_node.push(nd);
                e_h.push(h);
                if x0 < a {
                    px[np] = x0;
                    pw[np] = a - x0;
                    po[np] = o0;
                    pn[np] = nd;
                    pj[np] = rk.run(x0) as u32;
                    np += 1;
                }
                if b < end0 {
                    px[np] = b;
                    pw[np] = end0 - b;
                    po[np] = o0 + (b - x0);
                    pn[np] = nd;
                    pj[np] = rk.run(b) as u32;
                    np += 1;
                }
            }
            if np == 0 {
                break;
            }
            pieces += np as u64;
            // (b) split at run boundaries; each sub-piece maps by LF into its letter's bucket
            tx.clear();
            tw.clear();
            to.clear();
            tnode.clear();
            tletter.clear();
            for i in 0..np {
                let (mut x, end, mut o, nd) = (px[i], px[i] + pw[i], po[i], pn[i]);
                let mut j = pj[i] as usize;
                loop {
                    let [st, lf0] = rr[j];
                    let e = rr[j + 1][0].min(end);
                    let len = e - x;
                    let c = byte[j];
                    tx.push(lf0 + (x - st));
                    tw.push(len);
                    to.push(o);
                    tnode.push(tree.len() as u32);
                    tletter.push(c);
                    tree.push((nd << 8) | u32::from(c));
                    cnt[usize::from(c)] += 1;
                    if e == end {
                        break;
                    }
                    x = e;
                    o += len;
                    j += 1;
                }
            }
            let ns = tx.len();
            phase(1, &mut tm);
            subs += ns as u64;
            h += 1;
            if h as usize > n {
                return None;
            }
            // (c) stable partition by letter: the next floor, in row order
            if UNSORTED.load(std::sync::atomic::Ordering::Relaxed) {
                fx.clear();
                fx.extend_from_slice(&tx[..ns]);
                fw.clear();
                fw.extend_from_slice(&tw[..ns]);
                fo.clear();
                fo.extend_from_slice(&to[..ns]);
                fnode.clear();
                fnode.extend_from_slice(&tnode[..ns]);
                nf = ns;
                cnt = [0u32; 256];
                phase(8, &mut tm);
                continue;
            }
            let mut acc = 0u32;
            for c in cnt.iter_mut() {
                let k = *c;
                *c = acc;
                acc += k;
            }
            for v in [&mut *fx, &mut *fw, &mut *fo, &mut *fnode] {
                if v.len() < ns {
                    v.resize(ns, 0);
                }
            }
            nf = ns;
            for i in 0..ns {
                let c = usize::from(tletter[i]);
                let d = cnt[c] as usize;
                cnt[c] += 1;
                fx[d] = tx[i];
                fw[d] = tw[i];
                fo[d] = to[i];
                fnode[d] = tnode[i];
            }
            cnt = [0u32; 256];
            phase(8, &mut tm);
        }
        stat(0, pieces);
        stat(1, subs);
        stat(2, u64::from(h));
        phase(1, &mut tm);
        // ---- token order (by first target): two-pass LSD radix sort of (o, g)
        let ng = e_o.len();
        order.clear();
        order.extend((0..ng).map(|g| (u64::from(e_o[g]) << 32) | g as u64));
        radix_by_o(order, order2);
        g_first.clear();
        g_width.clear();
        g_exit.clear();
        g_spell.clear();
        g_lit.clear();
        let mut c = 0usize;
        let mut total = 0u32;
        for (gi, &key) in order.iter().enumerate() {
            let g = (key & 0xffff_ffff) as usize;
            let o = e_o[g];
            while c < 256 && base[c] + counts[c] <= o {
                c += 1;
                group_begin[c] = gi as u32;
            }
            g_first.push(o);
            g_width.push(e_w[g]);
            g_exit.push(e_e[g]);
            let len = e_h[g] + 1;
            g_spell.push((total, len));
            total += len;
            g_lit.push(if e_h[g] == 0 { c as u16 } else { u16::MAX });
        }
        while c < 256 {
            c += 1;
            group_begin[c] = ng as u32;
        }
        // ---- spellings: eight interleaved chases up the piece tree (roots point to themselves)
        pool.clear();
        pool.resize(total as usize + 1, 0);
        let dummy = total as usize;
        const LANES: usize = 8;
        let mut lnd = [0u32; LANES];
        let mut lpos = [0usize; LANES];
        let mut lend = [0usize; LANES];
        let mut next = 0usize;
        let mut live = 0usize;
        for l in 0..LANES {
            if next < ng {
                let g = (order[next] & 0xffff_ffff) as usize;
                let (ps, len) = g_spell[next];
                lnd[l] = e_node[g];
                lpos[l] = ps as usize;
                lend[l] = (ps + len) as usize;
                next += 1;
                live += 1;
            }
        }
        while live > 0 {
            for l in 0..LANES {
                if lpos[l] < lend[l] {
                    let v = tree[lnd[l] as usize];
                    pool[lpos[l]] = v as u8;
                    lnd[l] = v >> 8;
                    lpos[l] += 1;
                } else if lend[l] != usize::MAX {
                    if next < ng {
                        let g = (order[next] & 0xffff_ffff) as usize;
                        let (ps, len) = g_spell[next];
                        lnd[l] = e_node[g];
                        lpos[l] = ps as usize;
                        lend[l] = (ps + len) as usize;
                        next += 1;
                    } else {
                        lend[l] = usize::MAX;
                        lpos[l] = usize::MAX;
                        live -= 1;
                    }
                }
            }
        }
        pool.truncate(dummy);
    }
    phase(2, &mut tm);
    if L1_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let ngroups = s.g_first.len();
    // ---- D as segments
    let k = hi - lo;
    let mkd = mk - lo;
    s.s_start.clear();
    s.s_tok.clear();
    s.s_lfd.clear();
    s.s_byte.clear();
    let mut cursor = group_begin;
    let mut j = j0;
    while start[j] < hi {
        let (a, b) = (start[j].max(lo), start[j + 1].min(hi));
        let c = usize::from(byte[j]);
        let mut t = lfs[j] + (a - start[j]);
        let tend = lfs[j] + (b - start[j]);
        let mut row = a - lo;
        while t < tend {
            let mut g = cursor[c] as usize;
            while t >= s.g_first[g] + s.g_width[g] {
                g += 1;
            }
            cursor[c] = g as u32;
            let gend = s.g_first[g] + s.g_width[g];
            let len = gend.min(tend) - t;
            s.s_start.push(row);
            s.s_tok.push(g as u32);
            s.s_lfd.push(s.g_exit[g] + (t - s.g_first[g]) - lo);
            s.s_byte.push(c as u8);
            row += len;
            t += len;
        }
        j += 1;
    }
    let nseg = s.s_start.len();
    stat(5, nseg as u64);
    s.s_start.push(k);
    // kept-rank base per segment, and the segment holding the mark
    s.s_kbase.clear();
    let mut m = 0u32;
    let mut mseg = usize::MAX;
    for q in 0..nseg {
        s.s_kbase.push(m);
        let (a, b) = (s.s_start[q], s.s_start[q + 1]);
        if b - a <= 16 {
            m += b - a;
        } else if a <= mkd && mkd < b {
            m += 1;
        }
        if a <= mkd && mkd < b {
            mseg = q;
        }
    }
    if mseg == usize::MAX {
        return None;
    }
    // kept_end from a segment's first row, when that row is kept
    s.s_kend.clear();
    s.s_kend.resize(nseg + 1, 0);
    for q in (0..nseg).rev() {
        let (a, b) = (s.s_start[q], s.s_start[q + 1]);
        s.s_kend[q] = if b - a <= 16 {
            if q + 1 < nseg && first_kept_at(&s.s_start, q + 1, mkd) {
                s.s_kend[q + 1]
            } else {
                b
            }
        } else {
            a + 1
        };
    }
    s.srank.build(&s.s_start[..nseg], k);
    // ---- segments by byte (stable), i.e. by token in row order
    let mut bcount = [0u32; 257];
    for &c in &s.s_byte {
        bcount[usize::from(c) + 1] += 1;
    }
    for c in 0..256 {
        bcount[c + 1] += bcount[c];
    }
    s.by_byte.clear();
    s.by_byte.resize(nseg, 0);
    for q in 0..nseg {
        let c = usize::from(s.s_byte[q]);
        s.by_byte[bcount[c] as usize] = q as u32;
        bcount[c] += 1;
    }
    phase(3, &mut tm);
    // ---- dictionary and level 2, by a wavefront over D's segments (W2)
    let mut inline16: Vec<[u8; INLINE]> = Vec::with_capacity(256 + 2 * ngroups);
    let mut lens: Vec<u8> = Vec::with_capacity(256 + 2 * ngroups);
    for c in 0..=255u8 {
        let mut v = [0; INLINE];
        v[0] = c;
        inline16.push(v);
        lens.push(1);
    }
    let mut spelling: Vec<u8> = Vec::new();
    s.token_code.clear();
    s.token_code.resize(ngroups, u32::MAX);
    s.next.clear();
    s.next.resize(m as usize, u32::MAX);
    s.code.clear();
    s.code.resize(m as usize, 0);
    let Scratch {
        s_start,
        s_tok,
        s_lfd,
        s_kbase,
        s_kend,
        srank,
        by_byte,
        chain,
        token_code,
        next,
        code,
        g_spell,
        g_lit,
        pool,
        l2cur,
        l2nxt,
        l2exit,
        l2node,
        l2slot,
        ..
    } = s;
    let s_start = &s_start[..];
    let rank_in = |q: usize, y: u32| -> u32 {
        if s_start[q + 1] - s_start[q] <= 16 {
            s_kbase[q] + (y - s_start[q])
        } else {
            s_kbase[q]
        }
    };
    let kept_at = |q: usize, y: u32| -> bool { s_start[q + 1] - s_start[q] <= 16 || y == mkd };
    let kept_end = |q: usize, y: u32| -> u32 {
        if s_start[q + 1] - s_start[q] <= 16 {
            s_kend[q]
        } else if y + 1 == s_start[q + 1] && q + 1 < nseg && first_kept_at(s_start, q + 1, mkd) {
            s_kend[q + 1]
        } else {
            y + 1
        }
    };
    let strip_end = |q: usize, y: u32| -> u32 {
        if y < mkd && mkd < s_start[q + 1] {
            mkd
        } else {
            s_start[q + 1]
        }
    };
    // (1) chains of each token's kept rows (consecutive LF_D targets), in the reference's
    // processing order; their elements (source ranks) are laid out in that order, so an
    // element's index orders the chunks exactly as the reference assigns codes.
    chain.clear();
    l2cur.clear();
    l2node.clear();
    {
        let mut bi = 0usize;
        for t in 0..ngroups as u32 {
            let mut cstart = chain.len();
            let mut clfd = 0u32;
            let mut expect = u32::MAX;
            macro_rules! flush {
                () => {
                    if chain.len() > cstart {
                        l2cur.push([clfd, (chain.len() - cstart) as u32, cstart as u32, t, u32::MAX]);
                    }
                    cstart = chain.len();
                };
            }
            while bi < nseg && s_tok[by_byte[bi] as usize] == t {
                let q = by_byte[bi] as usize;
                let (a, b) = (s_start[q], s_start[q + 1]);
                let l0 = s_lfd[q];
                if b - a <= 16 {
                    if l0 != expect {
                        flush!();
                        clfd = l0;
                    }
                    for y in a..b {
                        chain.push(s_kbase[q] + (y - a));
                    }
                    expect = l0 + (b - a);
                } else if a <= mkd && mkd < b {
                    let lm = l0 + (mkd - a);
                    if lm != expect {
                        flush!();
                        clfd = lm;
                    }
                    chain.push(s_kbase[q]);
                    expect = if mkd + 1 == b { lm + 1 } else { u32::MAX };
                } else {
                    expect = u32::MAX;
                }
                bi += 1;
            }
            flush!();
        }
    }
    // (2) floors: split each piece at strip and kept-run boundaries; landings leave as chunks
    l2exit.clear();
    let mut floors = 0usize;
    let mut visits = 0u64;
    while !l2cur.is_empty() {
        l2nxt.clear();
        for &[y0, w0, a0, t, nd] in l2cur.iter() {
            let (mut y, mut w, mut a) = (y0, w0, a0);
            loop {
                let q = srank.run(y);
                if kept_at(q, y) {
                    let wd = w.min(kept_end(q, y) - y);
                    l2exit.push([a, wd, rank_in(q, y), t, nd]);
                    w -= wd;
                    if w == 0 {
                        break;
                    }
                    y += wd;
                    a += wd;
                } else {
                    let wd = w.min(strip_end(q, y) - y);
                    let tok = s_tok[q];
                    let plen = if nd == u32::MAX { 0 } else { l2node[nd as usize][2] };
                    l2node.push([tok, nd, plen + g_spell[tok as usize].1]);
                    l2nxt.push([s_lfd[q] + (y - s_start[q]), wd, a, t, (l2node.len() - 1) as u32]);
                    visits += 1;
                    w -= wd;
                    if w == 0 {
                        break;
                    }
                    y += wd;
                    a += wd;
                }
            }
        }
        std::mem::swap(l2cur, l2nxt);
        floors += 1;
        if floors > k as usize + 1 {
            return None;
        }
    }
    // (3) chunks in element order (direct placement: element offsets are unique)
    l2slot.clear();
    l2slot.resize(chain.len(), u32::MAX);
    for (i, e) in l2exit.iter().enumerate() {
        l2slot[e[0] as usize] = i as u32;
    }
    let spell = |t: u32| -> &[u8] {
        let (o, l) = g_spell[t as usize];
        &pool[o as usize..(o + l) as usize]
    };
    let mut wbuf: Vec<u8> = Vec::with_capacity(256);
    for &i in l2slot.iter() {
        if i == u32::MAX {
            continue;
        }
        let [a, wd, rz, t, nd] = l2exit[i as usize];
        let cd = if nd == u32::MAX {
            let lit = g_lit[t as usize];
            if lit != u16::MAX {
                u32::from(lit)
            } else {
                if token_code[t as usize] == u32::MAX {
                    let w = spell(t);
                    token_code[t as usize] =
                        put(w.len(), |o: &mut [u8]| o.copy_from_slice(w), &mut inline16, &mut lens, &mut spelling);
                }
                token_code[t as usize]
            }
        } else {
            // the path's words, last visited first, then the token's own word
            let len = l2node[nd as usize][2] as usize + g_spell[t as usize].1 as usize;
            wbuf.clear();
            let mut x = nd;
            while x != u32::MAX {
                let [tok, parent, _] = l2node[x as usize];
                wbuf.extend_from_slice(spell(tok));
                x = parent;
            }
            wbuf.extend_from_slice(spell(t));
            debug_assert_eq!(wbuf.len(), len);
            let wb = &wbuf[..];
            put(len, |o: &mut [u8]| o.copy_from_slice(wb), &mut inline16, &mut lens, &mut spelling)
        };
        for lane in 0..wd {
            let z = (rz + lane) as usize;
            next[z] = chain[(a + lane) as usize];
            code[z] = cd;
        }
    }
    stat(4, visits);
    stat(7, l2exit.len() as u64);
    stat(3, spelling.len() as u64);
    stat(6, u64::from(m));
    phase(4, &mut tm);
    if next.iter().any(|&nx| nx == u32::MAX) {
        return None;
    }
    // ---- mark: the walk must begin exactly at p, d forward bytes after the D-mark
    let word =
        |c: u32, inline16: &Vec<[u8; INLINE]>, lens: &Vec<u8>, spelling: &Vec<u8>| -> Vec<u8> {
            let c = c as usize;
            if lens[c] == LONG {
                let v = inline16[c];
                let a = u32::from_le_bytes(v[0..4].try_into().unwrap()) as usize;
                let b = u32::from_le_bytes(v[4..8].try_into().unwrap()) as usize;
                spelling[a..b].to_vec()
            } else {
                inline16[c][..usize::from(lens[c])].to_vec()
            }
        };
    let mut mark = rank_in(mseg, mkd);
    if d > 0 {
        let (mut at, mut j) = (0usize, mark);
        loop {
            let (nx, cd) = (next[j as usize], code[j as usize]);
            let w = word(cd, &inline16, &lens, &spelling);
            if at + w.len() > d {
                let o = d - at;
                if o == 0 {
                    mark = j;
                } else {
                    let v = m;
                    let (w1, w2) = (w[..o].to_vec(), w[o..].to_vec());
                    let c1 = add(
                        &mut |sp: &mut Vec<u8>| sp.extend_from_slice(&w1),
                        w1.len(),
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                    );
                    let c2 = add(
                        &mut |sp: &mut Vec<u8>| sp.extend_from_slice(&w2),
                        w2.len(),
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                    );
                    next[j as usize] = v;
                    code[j as usize] = c1;
                    next.push(nx);
                    code.push(c2);
                    m += 1;
                    mark = v;
                }
                break;
            }
            at += w.len();
            j = nx;
            if at > n {
                return None;
            }
        }
    }
    let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
    if m < 256 || inline16.len() - 1 > (((u32::MAX >> 1) >> bits) as usize) {
        return None;
    }
    let edges = next
        .iter()
        .zip(code.iter())
        .map(|(&nx, &cd)| nx | (cd << bits))
        .collect();
    phase(5, &mut tm);
    Some(construction::Substitute {
        m,
        mark,
        bits,
        edges,
        spelling,
        inline16,
        lens,
    })
}

/// Sort (o << 32 | g) keys by o (< 2^22 rows) with three 8-bit LSD passes (stable).
fn radix_by_o(v: &mut Vec<u64>, tmp: &mut Vec<u64>) {
    tmp.clear();
    tmp.resize(v.len(), 0);
    for pass in 0..3 {
        let sh = 32 + 8 * pass;
        let mut c = [0usize; 257];
        for &k in v.iter() {
            c[((k >> sh) & 255) as usize + 1] += 1;
        }
        for i in 0..256 {
            c[i + 1] += c[i];
        }
        for &k in v.iter() {
            let d = &mut c[((k >> sh) & 255) as usize];
            tmp[*d] = k;
            *d += 1;
        }
        std::mem::swap(v, tmp);
    }
    debug_assert!(v.iter().all(|&k| k >> 56 == 0));
}

/// Appends a dictionary word of `len` bytes, filled by `w`, exactly as `fast::add` does.
fn put(
    len: usize,
    w: impl FnOnce(&mut [u8]),
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let mut v = [0u8; INLINE];
    if len <= INLINE {
        w(&mut v[..len]);
        lens.push(len as u8);
    } else {
        let st = spelling.len();
        spelling.resize(st + len, 0);
        w(&mut spelling[st..]);
        v[..4].copy_from_slice(&(st as u32).to_le_bytes());
        v[4..8].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
        lens.push(LONG);
    }
    inline16.push(v);
    (inline16.len() - 1) as u32
}

#[inline(always)]
fn first_kept_at(s_start: &[u32], q: usize, mkd: u32) -> bool {
    s_start[q + 1] - s_start[q] <= 16 || s_start[q] == mkd
}

fn add(
    w: &mut dyn FnMut(&mut Vec<u8>),
    len: usize,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let mut v = [0u8; INLINE];
    if len <= INLINE {
        let at = spelling.len();
        w(spelling);
        v[..len].copy_from_slice(&spelling[at..]);
        spelling.truncate(at);
        lens.push(len as u8);
    } else {
        let st = spelling.len() as u32;
        w(spelling);
        v[..4].copy_from_slice(&st.to_le_bytes());
        v[4..8].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
        lens.push(LONG);
    }
    inline16.push(v);
    (inline16.len() - 1) as u32
}

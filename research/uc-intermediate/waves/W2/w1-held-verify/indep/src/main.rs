//! Independent re-implementation of the W1 interval-maps census (I1, I2, I3, I4, I6) for the W2
//! w1-held-verify checker. Safe Rust, std only.
//!
//! Inputs per block: L (u8) and the primary row p from the capture manifest. Nothing from the captured
//! sa / lcp / T is used to compute: psi is built from L by a stable counting sort, the tour is walked
//! from p (x_0 = p, x_{t+1} = psi[x_t], T'[t] = F[x_t]), sa' is the walk's own time of each row, and
//! lcp' is a cyclic Kasai over T' and sa'. The captured T is read once, only to report T' == T.
//!
//! Definitions (all exact; words compared byte for byte, no hashing):
//!   X        a retained set given by a byte class S: X = {y : L[y] in S} u {p}; also Open's R (LIMIT 16).
//!   word(t)  the bytes T'[t .. t') where t' > t is the first later time with x_{t'} in X (cyclic).
//!   Psi_X    X-rank k -> X-rank of the arrival row; self pieces break where the image stops being +1 or
//!            the word changes (I1 p_self).
//!   fragment u(y) = word(sa'(y)) for EVERY row y; N(y) = X-rank of its arrival row.
//!   cells    1 + #{y >= 1 : u(y) != u(y-1) or L[y] != L[y-1] or isX[y] != isX[y-1] or N(y) != N(y-1)+1}
//!            (the origin-tracked cells of a backward induction, I2).
//!   frag     number of DISTINCT fragment strings (I2), and fragment row intervals (oracle-style).
//!   fwd      each row y is the step-s entry (s = t - t0 + 1) of the X visit at time t0 = last X time <= t;
//!            forward events = 1 + #{y >= 1 : s differs, or origin X-rank not +1, or the prefixes
//!            T'[t0 .. t) differ, or y starts a psi piece (an LF-start interval), or psi(y) or psi(y-1) == p
//!            with p an extra X row} (I3).
//!   causes   cells_by / fwd_by: each boundary row (y >= 1) attributed to its FIRST cause in the order
//!            listed at the Fam fields (decomposition only; the totals are unchanged).
//!   trie     prefix-trie nodes of the distinct word set (I3).
//!   single   runs whose whole LF image lies inside one L run (I4), plain and with p's exclusions.
//!   lit law  Open R: maximal literal bands (bands criterion) vs the interval law (I6).
//!
//! usage: w1-held-indep DATA_DIR SSET ID [ID ...]   -> one JSON line per block on stdout
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{self, Write};

const CLASSES: &[(&str, &str)] = &[
    ("comma", ","),
    ("colon", ":"),
    ("commacolon", ",:"),
    ("quote", "\""),
    ("punct", ",:{}[]"),
];

struct Manifest {
    ord: Vec<u64>,
    n: Vec<u64>,
    primary: Vec<u64>,
}

fn read_manifest(path: &str) -> Manifest {
    let txt = fs::read_to_string(path).expect("manifest");
    let mut lines = txt.lines();
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let ci = |name: &str| head.iter().position(|h| *h == name).expect("column");
    let (io, inn, ip) = (ci("ord"), ci("n"), ci("primary"));
    let mut m = Manifest { ord: vec![], n: vec![], primary: vec![] };
    for l in lines {
        let f: Vec<u64> = l.split('\t').map(|v| v.parse().unwrap()).collect();
        m.ord.push(f[io]);
        m.n.push(f[inn]);
        m.primary.push(f[ip]);
    }
    m
}

/// Shared per-block state derived from L and p only.
struct Blk {
    n: usize,
    p: usize,
    l: Vec<u8>,
    f: Vec<u8>,
    psi: Vec<u32>,
    xs: Vec<u32>,  // row at time t
    sa: Vec<u32>,  // time of row y (walk-derived)
    tt2: Vec<u8>,  // T' doubled (cyclic windows)
    lcp: Vec<u32>, // lcp'[y] = lcp of rotations at rows y-1 and y (lcp[0] = 0), capped at n
    run_st: Vec<u32>,
    run_ln: Vec<u32>,
    run_by: Vec<u8>,
    rid: Vec<u32>,     // run id of row y
    lfst: Vec<u32>,    // LF start of run j
    qstart: Vec<bool>, // F-row y starts a psi piece (an LF-start interval)
    qid: Vec<u32>,     // psi piece (run id) containing F-row y
    single_cycle: bool,
}

fn build_blk(l: Vec<u8>, p: usize) -> Blk {
    let n = l.len();
    let mut cnt = [0usize; 256];
    for &b in &l {
        cnt[b as usize] += 1;
    }
    let mut c = [0usize; 256];
    let mut acc = 0;
    for b in 0..256 {
        c[b] = acc;
        acc += cnt[b];
    }
    let mut f = vec![0u8; n];
    for b in 0..256 {
        for j in c[b]..c[b] + cnt[b] {
            f[j] = b as u8;
        }
    }
    let mut psi = vec![0u32; n];
    let mut occ = c;
    for (i, &b) in l.iter().enumerate() {
        psi[occ[b as usize]] = i as u32;
        occ[b as usize] += 1;
    }
    // walk
    let mut xs = vec![0u32; n];
    let mut sa = vec![u32::MAX; n];
    let mut tt2 = vec![0u8; 2 * n];
    let mut x = p;
    let mut single_cycle = true;
    for t in 0..n {
        if sa[x] != u32::MAX {
            single_cycle = false;
            break;
        }
        xs[t] = x as u32;
        sa[x] = t as u32;
        tt2[t] = f[x];
        x = psi[x] as usize;
    }
    if x != p {
        single_cycle = false;
    }
    assert!(single_cycle, "walk from p is not a single cycle");
    let (a, b) = tt2.split_at_mut(n);
    b.copy_from_slice(a);
    // cyclic Kasai
    let mut lcp = vec![0u32; n];
    let mut h: usize = 0;
    for i in 0..n {
        let r = xs[i] as usize;
        if r == 0 {
            h = 0;
            continue;
        }
        let j = sa[r - 1] as usize;
        while h < n && tt2[i + h] == tt2[j + h] {
            h += 1;
        }
        lcp[r] = h as u32;
        h = h.saturating_sub(1);
    }
    // runs
    let mut run_st = vec![];
    let mut run_ln = vec![];
    let mut run_by = vec![];
    let mut rid = vec![0u32; n];
    let mut s = 0;
    for y in 1..=n {
        if y == n || l[y] != l[y - 1] {
            run_st.push(s as u32);
            run_ln.push((y - s) as u32);
            run_by.push(l[s]);
            let id = (run_st.len() - 1) as u32;
            for z in s..y {
                rid[z] = id;
            }
            s = y;
        }
    }
    let nr = run_st.len();
    let mut lfst = vec![0u32; nr];
    let mut occ2 = c;
    for j in 0..nr {
        let b = run_by[j] as usize;
        lfst[j] = occ2[b] as u32;
        occ2[b] += run_ln[j] as usize;
    }
    let mut qstart = vec![false; n];
    let mut qid = vec![0u32; n];
    for j in 0..nr {
        let a = lfst[j] as usize;
        qstart[a] = true;
        for z in a..a + run_ln[j] as usize {
            qid[z] = j as u32;
        }
    }
    Blk { n, p, l, f, psi, xs, sa, tt2, lcp, run_st, run_ln, run_by, rid, lfst, qstart, qid, single_cycle }
}

#[derive(Default)]
struct Fam {
    v: usize,
    p_self: usize,
    d: usize,
    lam: usize,
    long: usize,
    lit: usize,
    cells: usize,
    frag_distinct: usize,
    frag_intervals: usize,
    fwd_events: usize,
    trie_nodes: usize,
    max_word: usize,
    p_extra: bool,
    single_spi: usize,  // runs single with spi_build's p exclusions
    psi_single_fwd: usize,
    // first-cause decomposition (priority order as listed); the first row of the block is counted apart
    cells_by: [usize; 4], // [L-run start, fragment boundary, X-membership change, arrival rank not +1]
    fwd_by: [usize; 5],   // [psi-piece start, step differs, owner rank not +1, prefix differs, p adjacency]
}

fn family(bk: &Blk, is_x: &[bool], p_extra: bool) -> Fam {
    let n = bk.n;
    let p = bk.p;
    // X-rank (row order)
    let mut xrank = vec![u32::MAX; n];
    let mut xrows: Vec<u32> = Vec::new();
    for y in 0..n {
        if is_x[y] {
            xrank[y] = xrows.len() as u32;
            xrows.push(y as u32);
        }
    }
    let v = xrows.len();
    // next / previous X time
    let is_xt: Vec<bool> = (0..n).map(|t| is_x[bk.xs[t] as usize]).collect();
    let first = (0..n).find(|&t| is_xt[t]).unwrap();
    let last = (0..n).rev().find(|&t| is_xt[t]).unwrap();
    let mut nx = vec![0u32; n]; // next X time > t, may be >= n (cyclic, < 2n)
    let mut next = first + n;
    for t in (0..n).rev() {
        nx[t] = next as u32;
        if is_xt[t] {
            next = t;
        }
    }
    let mut px = vec![0i64; n]; // last X time <= t (may be negative: cyclic)
    let mut lst = last as i64 - n as i64;
    for t in 0..n {
        if is_xt[t] {
            lst = t as i64;
        }
        px[t] = lst;
    }
    let dlen = |t: usize| nx[t] as usize - t;
    let arr = |t: usize| xrank[bk.xs[nx[t] as usize % n] as usize];
    // lcpX[k] = lcp between X rows of rank k-1 and k (min of lcp' over the row range)
    let mut lcpx = vec![0u32; v];
    {
        let mut run_min = u32::MAX;
        for y in 0..n {
            if y > 0 {
                run_min = run_min.min(bk.lcp[y]);
            }
            if is_x[y] {
                let k = xrank[y] as usize;
                lcpx[k] = if k == 0 { 0 } else { run_min };
                run_min = u32::MAX;
            }
        }
    }
    let mut fam = Fam { v, p_extra, ..Default::default() };
    // ---- Psi_X self pieces, words, D, Lambda ----
    let mut words: HashSet<&[u8]> = HashSet::new();
    let mut prev_img = 0u32;
    let mut prev_len = 0usize;
    for k in 0..v {
        let x = xrows[k] as usize;
        let t = bk.sa[x] as usize;
        let len = dlen(t);
        let img = arr(t);
        let brk = k == 0 || img != prev_img.wrapping_add(1) || len != prev_len || (lcpx[k] as usize) < len;
        if brk {
            fam.p_self += 1;
        }
        prev_img = img;
        prev_len = len;
        if len > 16 {
            fam.long += 1;
        }
        if len == 1 {
            fam.lit += 1;
        }
        fam.max_word = fam.max_word.max(len);
        words.insert(&bk.tt2[t..t + len]);
    }
    fam.d = words.len();
    fam.lam = words.iter().map(|w| w.len()).sum();
    {
        let mut ws: Vec<&[u8]> = words.iter().copied().collect();
        ws.sort_unstable();
        let mut nodes = 0usize;
        for i in 0..ws.len() {
            let common = if i == 0 {
                0
            } else {
                ws[i].iter().zip(ws[i - 1].iter()).take_while(|(a, b)| a == b).count()
            };
            nodes += ws[i].len() - common;
        }
        fam.trie_nodes = nodes;
    }
    // ---- fragments and origin-tracked cells (backward), over every row ----
    let mut frags: HashSet<&[u8]> = HashSet::new();
    let mut prev_d = 0usize;
    let mut prev_n = 0u32;
    for y in 0..n {
        let t = bk.sa[y] as usize;
        let d = dlen(t);
        let nn = arr(t);
        let fb = y == 0 || d != prev_d || (bk.lcp[y] as usize) < d;
        if fb {
            fam.frag_intervals += 1;
            frags.insert(&bk.tt2[t..t + d]);
        }
        let cb = fb
            || bk.l[y] != bk.l[y - 1]
            || is_x[y] != is_x[y - 1]
            || nn != prev_n.wrapping_add(1);
        if cb {
            fam.cells += 1;
            if y > 0 {
                let c = if bk.l[y] != bk.l[y - 1] {
                    0
                } else if fb {
                    1
                } else if is_x[y] != is_x[y - 1] {
                    2
                } else {
                    3
                };
                fam.cells_by[c] += 1;
            }
        }
        prev_d = d;
        prev_n = nn;
    }
    fam.frag_distinct = frags.len();
    // ---- forward events, over every row ----
    let mut prev_s = 0i64;
    let mut prev_o = 0u32;
    for y in 0..n {
        let t = bk.sa[y] as i64;
        let t0 = px[t as usize];
        let s = t - t0 + 1;
        let t0r = if t0 < 0 { t0 + n as i64 } else { t0 } as usize;
        let o = xrank[bk.xs[t0r] as usize];
        let land_p = |z: usize| p_extra && bk.psi[z] as usize == p;
        let brk = y == 0
            || s != prev_s
            || o != prev_o.wrapping_add(1)
            || (lcpx[o as usize] as i64) < s - 1
            || bk.qstart[y]
            || land_p(y)
            || land_p(y - 1);
        if brk {
            fam.fwd_events += 1;
            if y > 0 {
                let c = if bk.qstart[y] {
                    0
                } else if s != prev_s {
                    1
                } else if o != prev_o.wrapping_add(1) {
                    2
                } else if (lcpx[o as usize] as i64) < s - 1 {
                    3
                } else {
                    4
                };
                fam.fwd_by[c] += 1;
            }
        }
        prev_s = s;
        prev_o = o;
    }
    // ---- run forest (I4) with spi_build's / fwd_build's p exclusions ----
    let nr = bk.run_st.len();
    let pr = bk.rid[p] as usize;
    for j in 0..nr {
        let a = bk.lfst[j] as usize;
        let e = a + bk.run_ln[j] as usize; // exclusive
        let mut single = bk.rid[a] == bk.rid[e - 1];
        if p_extra {
            if a <= p && p < e {
                single = false;
            }
            if j == pr {
                single = false;
            }
        }
        if single {
            fam.single_spi += 1;
        }
        // forward: psi piece j (F-rows [lfst, lfst+len)) maps onto rows [st, st+len) = run j
        let s0 = bk.run_st[j] as usize;
        let s1 = s0 + bk.run_ln[j] as usize;
        let mut fs = bk.qid[s0] == bk.qid[s1 - 1];
        if p_extra && s0 <= p && p < s1 {
            fs = false;
        }
        if fs {
            fam.psi_single_fwd += 1;
        }
    }
    fam
}

fn fam_json(name: &str, f: &Fam) -> String {
    format!(
        "\"{}\":{{\"V\":{},\"p_self\":{},\"D\":{},\"Lam\":{},\"long\":{},\"lit\":{},\"max_word\":{},\"cells\":{},\"frag_distinct\":{},\"frag_intervals\":{},\"fwd_events\":{},\"trie_nodes\":{},\"p_extra\":{},\"runs_single_spi\":{},\"psi_single_fwd\":{},\"cells_by\":{:?},\"fwd_by\":{:?}}}",
        name, f.v, f.p_self, f.d, f.lam, f.long, f.lit, f.max_word, f.cells, f.frag_distinct, f.frag_intervals,
        f.fwd_events, f.trie_nodes, f.p_extra, f.single_spi, f.psi_single_fwd, f.cells_by, f.fwd_by
    )
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let data = &args[1];
    let sset = &args[2];
    let man = read_manifest(&format!("{}/{}/manifest.tsv", data, sset));
    let out = io::stdout();
    for a in &args[3..] {
        let id: u64 = a.parse().unwrap();
        let k = man.ord.iter().position(|&o| o == id).expect("id in manifest");
        let l = fs::read(format!("{}/{}/b{:04}.L", data, sset, id)).expect("L");
        assert_eq!(l.len() as u64, man.n[k]);
        let p = man.primary[k] as usize;
        let bk = build_blk(l, p);
        let n = bk.n;
        // capture consistency only (not used to compute)
        let t_cap = fs::read(format!("{}/{}/b{:04}.T", data, sset, id)).ok();
        let t_equal = t_cap.map(|t| t[..] == bk.tt2[..n]);
        // plain single-run share (I4, no p exclusions)
        let nr = bk.run_st.len();
        let mut single_plain = 0usize;
        for j in 0..nr {
            let a0 = bk.lfst[j] as usize;
            let e = a0 + bk.run_ln[j] as usize;
            if bk.rid[a0] == bk.rid[e - 1] {
                single_plain += 1;
            }
        }
        // Open's R (LIMIT 16) + p
        let mut r_mask = vec![false; n];
        let mut thin_runs = 0usize;
        let mut strips = 0usize;
        for j in 0..nr {
            if bk.run_ln[j] <= 16 {
                thin_runs += 1;
                let s0 = bk.run_st[j] as usize;
                for z in s0..s0 + bk.run_ln[j] as usize {
                    r_mask[z] = true;
                }
            } else {
                strips += 1;
            }
        }
        r_mask[bk.p] = true;
        let m = r_mask.iter().filter(|&&b| b).count();
        // I6: literal-band law on Open's R
        let lit: Vec<bool> = (0..n).map(|y| r_mask[y] && r_mask[bk.psi[y] as usize]).collect();
        let u: Vec<bool> = (0..n).map(|y| r_mask[y] || r_mask[bk.psi[y] as usize]).collect();
        let mut lit_law = 0usize;
        let mut prev_u: Option<usize> = None;
        for y in 0..n {
            if !u[y] {
                continue;
            }
            if lit[y] {
                let st = match prev_u {
                    None => true,
                    Some(q) => !lit[q] || bk.f[y] != bk.f[q],
                };
                if st {
                    lit_law += 1;
                }
            }
            prev_u = Some(y);
        }
        // maximal literal bands (bands criterion): consecutive R-ranks, literal, same 1-byte word F,
        // image queue rank (rank among R rows of its L byte) +1
        let mut qrank = vec![u32::MAX; n];
        {
            let mut cntq = [0u32; 256];
            for y in 0..n {
                if r_mask[y] {
                    let b = bk.l[y] as usize;
                    qrank[y] = cntq[b];
                    cntq[b] += 1;
                }
            }
        }
        let mut lit_bands = 0usize;
        let mut prev: Option<usize> = None;
        for y in 0..n {
            if !r_mask[y] {
                continue;
            }
            if lit[y] {
                let img = qrank[bk.psi[y] as usize];
                let cont = match prev {
                    Some(q) if lit[q] => {
                        let imq = qrank[bk.psi[q] as usize];
                        bk.f[q] == bk.f[y] && img == imq.wrapping_add(1)
                    }
                    _ => false,
                };
                if !cont {
                    lit_bands += 1;
                }
            }
            prev = Some(y);
        }
        let mut parts = vec![];
        let open = family(&bk, &r_mask, !r_mask[bk.p]); // p_extra irrelevant here (p in R); flag recorded
        parts.push(fam_json("open", &open));
        for (tag, chars) in CLASSES {
            let mut cls = [false; 256];
            for ch in chars.bytes() {
                cls[ch as usize] = true;
            }
            let mut is_x: Vec<bool> = bk.l.iter().map(|&b| cls[b as usize]).collect();
            let p_extra = !is_x[bk.p];
            is_x[bk.p] = true;
            let f = family(&bk, &is_x, p_extra);
            parts.push(fam_json(tag, &f));
        }
        let line = format!(
            "{{\"sset\":\"{}\",\"id\":{},\"n\":{},\"p\":{},\"single_cycle\":{},\"T_equal\":{},\"r\":{},\"m\":{},\"thin_runs\":{},\"strips\":{},\"runs_single_plain\":{},\"lit_law\":{},\"lit_bands\":{},{}}}",
            sset,
            id,
            n,
            bk.p,
            bk.single_cycle,
            match t_equal { Some(b) => b.to_string(), None => "null".into() },
            nr,
            m,
            thin_runs,
            strips,
            single_plain,
            lit_law,
            lit_bands,
            parts.join(",")
        );
        let mut o = out.lock();
        writeln!(o, "{}", line).unwrap();
        o.flush().unwrap();
        let _ = (&bk.run_by, &bk.f);
    }
}

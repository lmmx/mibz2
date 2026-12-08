//! Checker and exact census for `decoder-composition--row-synchronous-near-copy`.
//!
//! Near-copies within 256 bytes of Open's walk, first as byte copies (unpriced ceiling) and then
//! as row-synchronous copies whose rows can be replayed from a ring of recent rows plus a
//! constant offset (priced at one random load per operation). Exact counts, exact optimum over
//! parses, zero timing. `reused.rs` is `research/synthesis/residual-square-tails/checker/src/
//! reused.rs` at `0cafb667` (PR #2783), unchanged.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, dead_code, unused_variables, unused_mut)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fs::File;
use std::io::{BufWriter, Write};

include!("reused.rs");

const TRAIN_SPLIT_WIKIDATA: usize = 117;
const PROD_TAU: usize = 16;
const EXPECTED_SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";
const DIST: usize = 256;
const NCLS: usize = 6;
const THIST: usize = 65;

// ---------------------------------------------------------------------------
// Visits of the induced walk
// ---------------------------------------------------------------------------

/// Visit sequence of the induced walk in text order: `k[i]` byte start (with `k[V] = n`),
/// `v[i]` kept index (the decoder's row coordinate `0..m`).
struct Walk {
    k: Vec<usize>,
    v: Vec<u32>,
}

impl Walk {
    fn len(&self) -> usize {
        self.v.len()
    }
}

fn walk_of(sys: &InducedSystem, pos_to_row: &[u32], n: usize, label: &str) -> Walk {
    let mut row_to_pos = vec![0u32; n];
    for (p, &r) in pos_to_row.iter().enumerate() {
        row_to_pos[r as usize] = p as u32;
    }
    let mut vis: Vec<(usize, u32)> = sys
        .kept
        .iter()
        .enumerate()
        .map(|(a, &r)| (row_to_pos[r as usize] as usize, a as u32))
        .collect();
    vis.sort_unstable();
    assert_eq!(vis[0].0, 0, "{label}: orig_ptr must be a visit start");
    let mut k: Vec<usize> = vis.iter().map(|x| x.0).collect();
    let v: Vec<u32> = vis.iter().map(|x| x.1).collect();
    k.push(n);
    let nv = v.len();
    for i in 0..nv {
        let a = v[i] as usize;
        assert_eq!(
            k[i] + sys.len_fl[a] as usize,
            k[i + 1],
            "{label}: visit words do not partition the text"
        );
        let nxt = v[(i + 1) % nv];
        assert_eq!(sys.g_fl[a], nxt, "{label}: g_fl is not the walk successor");
    }
    Walk { k, v }
}

// ---------------------------------------------------------------------------
// Maximum operation lengths per start visit
// ---------------------------------------------------------------------------

/// Byte copies: `T_N(i)` = max over `1 <= d <= D` of the largest `t` with
/// `x[k[i]..k[i+t]) == x[k[i]-d..k[i+t]-d)`. Returns `(T, best_d)`.
fn t_bytecopy(x: &[u8], w: &Walk, dmax: usize) -> (Vec<u32>, Vec<u16>) {
    let nv = w.len();
    let n = x.len();
    let mut t = vec![0u32; nv];
    let mut bd = vec![0u16; nv];
    for d in 1..=dmax {
        let mut e = 0usize; // x[p] == x[p-d] for every p in [current visit start, e)
        let mut q = 0usize; // largest visit index with k[q] <= e
        for i in 0..nv {
            let p = w.k[i];
            if p < d {
                continue;
            }
            if e < p {
                e = p;
            }
            while e < n && x[e] == x[e - d] {
                e += 1;
            }
            if q < i {
                q = i;
            }
            while q < nv && w.k[q + 1] <= e {
                q += 1;
            }
            let ti = (q - i) as u32;
            if ti > t[i] {
                t[i] = ti;
                bd[i] = d as u16;
            }
        }
    }
    (t, bd)
}

fn t_bytecopy_brute(x: &[u8], w: &Walk, dmax: usize) -> Vec<u32> {
    let nv = w.len();
    let mut t = vec![0u32; nv];
    for i in 0..nv {
        for d in 1..=dmax.min(w.k[i]) {
            let mut best = 0;
            for tt in 1..=(nv - i) {
                let (a, b) = (w.k[i], w.k[i + tt]);
                if (a..b).all(|p| x[p] == x[p - d]) {
                    best = tt;
                }
            }
            t[i] = t[i].max(best as u32);
        }
    }
    t
}

/// Row-synchronous copies: `T_P(i)` = max over source visits `j < i` with
/// `k[i] - k[j] <= D` of the largest `t` such that for `s < t` the words of visits `j+s` and `i+s`
/// have equal length and bytes, and for `s <= t`, `v[i+s] - v[j+s] = v[i] - v[j]`.
/// Returns `(T, best_j)`.
fn t_rowsync(x: &[u8], w: &Walk, dmax: usize) -> (Vec<u32>, Vec<u32>) {
    let nv = w.len();
    let mut t = vec![0u32; nv];
    let mut bj = vec![u32::MAX; nv];
    for i in 1..nv {
        let mut j = i;
        while j > 0 && w.k[i] - w.k[j - 1] <= dmax {
            j -= 1;
            let delta = w.v[i] as i64 - w.v[j] as i64;
            let mut s = 0usize;
            while i + s + 1 < nv {
                let (js, is) = (j + s, i + s);
                let (lj, li) = (w.k[js + 1] - w.k[js], w.k[is + 1] - w.k[is]);
                if lj != li || x[w.k[js]..w.k[js + 1]] != x[w.k[is]..w.k[is + 1]] {
                    break;
                }
                if w.v[is + 1] as i64 - w.v[js + 1] as i64 != delta {
                    break;
                }
                s += 1;
            }
            if s as u32 > t[i] {
                t[i] = s as u32;
                bj[i] = j as u32;
            }
        }
    }
    (t, bj)
}

fn t_rowsync_brute(x: &[u8], w: &Walk, dmax: usize) -> Vec<u32> {
    let nv = w.len();
    let mut t = vec![0u32; nv];
    for i in 0..nv {
        for j in 0..i {
            if w.k[i] - w.k[j] > dmax {
                continue;
            }
            let delta = w.v[i] as i64 - w.v[j] as i64;
            for tt in 1..nv - i {
                // tt + 1 rows must exist on the target side (destination row v[i+tt])
                let ok = (0..tt).all(|s| {
                    let a = &x[w.k[j + s]..w.k[j + s + 1]];
                    let b = &x[w.k[i + s]..w.k[i + s + 1]];
                    a == b
                }) && (0..=tt).all(|s| w.v[i + s] as i64 - w.v[j + s] as i64 == delta);
                if ok {
                    t[i] = t[i].max(tt as u32);
                }
            }
        }
    }
    t
}

/// Restrict to operations whose visits all start in `U_1`.
fn restrict(t: &[u32], u1v: &[bool]) -> Vec<u32> {
    let nv = t.len();
    let mut run = vec![0u32; nv + 1];
    for i in (0..nv).rev() {
        run[i] = if u1v[i] { run[i + 1] + 1 } else { 0 };
    }
    (0..nv).map(|i| t[i].min(run[i])).collect()
}

// ---------------------------------------------------------------------------
// Exact optimum over parses
// ---------------------------------------------------------------------------

/// Maximise `sum (t - c)` over non-overlapping operations `(i, t)` with `tmin <= t <= T(i)`.
/// `dp[i'] - i' >= dp[i] - i - c` for `i' in [i + tmin, i + T(i)]`, and `dp[i+1] >= dp[i]`.
/// Returns `(best, ops)` with ops as `(start, t)` in order.
fn optimum(tv: &[u32], tmin: u32, c: i64) -> (i64, Vec<(usize, usize)>) {
    let nv = tv.len();
    let mut dp = vec![i64::MIN; nv + 1];
    let mut from: Vec<(usize, usize)> = vec![(usize::MAX, 0); nv + 1]; // (origin, t) or (i-1, 0) = no-op
    dp[0] = 0;
    // offers keyed by (value h = dp[i] - i - c, origin i); valid while i' <= i + T(i)
    let mut heap: BinaryHeap<(i64, Reverse<usize>, usize)> = BinaryHeap::new(); // (h, Reverse(origin), end)
    let mut pending: Vec<Vec<(i64, usize, usize)>> = vec![Vec::new(); nv + 1];
    for ip in 0..=nv {
        if ip > 0 {
            // no-op from ip-1
            if dp[ip - 1] > dp[ip] {
                dp[ip] = dp[ip - 1];
                from[ip] = (ip - 1, 0);
            }
        }
        for &(h, o, end) in &pending[ip] {
            heap.push((h, Reverse(o), end));
        }
        while let Some(&(h, Reverse(o), end)) = heap.peek() {
            if end < ip {
                heap.pop();
                continue;
            }
            let val = h + ip as i64;
            if val > dp[ip] {
                dp[ip] = val;
                from[ip] = (o, ip - o);
            }
            break;
        }
        if ip < nv && tv[ip] >= tmin {
            let start = ip + tmin as usize;
            let end = ip + tv[ip] as usize;
            if start <= nv {
                pending[start].push((dp[ip] - ip as i64 - c, ip, end.min(nv)));
            }
        }
    }
    let mut ops = Vec::new();
    let mut ip = nv;
    while ip > 0 {
        let (o, t) = from[ip];
        if t > 0 {
            ops.push((o, t));
        }
        ip = o;
    }
    ops.reverse();
    let tot: i64 = ops.iter().map(|&(_, t)| t as i64 - c).sum();
    assert_eq!(tot, dp[nv], "optimum reconstruction");
    (dp[nv], ops)
}

fn optimum_brute(tv: &[u32], tmin: u32, c: i64) -> i64 {
    fn rec(i: usize, tv: &[u32], tmin: u32, c: i64, memo: &mut HashMap<usize, i64>) -> i64 {
        if i >= tv.len() {
            return 0;
        }
        if let Some(&m) = memo.get(&i) {
            return m;
        }
        let mut best = rec(i + 1, tv, tmin, c, memo);
        for t in tmin..=tv[i] {
            let t = t as usize;
            if i + t <= tv.len() {
                best = best.max(t as i64 - c + rec(i + t, tv, tmin, c, memo));
            }
        }
        memo.insert(i, best);
        best
    }
    // exhaustive enumeration of every parse (no memo) for small inputs, memo otherwise
    fn enumerate(i: usize, tv: &[u32], tmin: u32, c: i64) -> i64 {
        if i >= tv.len() {
            return 0;
        }
        let mut best = enumerate(i + 1, tv, tmin, c);
        for t in tmin..=tv[i] {
            let t = t as usize;
            if i + t <= tv.len() {
                best = best.max(t as i64 - c + enumerate(i + t, tv, tmin, c));
            }
        }
        best
    }
    if tv.len() <= 18 {
        enumerate(0, tv, tmin, c)
    } else {
        rec(0, tv, tmin, c, &mut HashMap::new())
    }
}

// ---------------------------------------------------------------------------
// Reference decoder with ring replay
// ---------------------------------------------------------------------------

/// Walks `g_fl` spelling each visit's word from its row, except at row-synchronous operations
/// `(i, t)` with source `j = bj[i]`: there the `t` words are copied byte by byte from the output at
/// distance `k[i] - k[j]` and the rows `v[i+1..=i+t]` are read from the row history (the ring)
/// plus `delta = v[i] - v[j]`, without consulting `g_fl` or the words. Returns
/// `(text, rows, max_ring_bytes)`.
fn replay(
    words: &dyn Fn(u32) -> Vec<u8>,
    g_fl: &[u32],
    v0: u32,
    nv: usize,
    ops: &[(usize, usize)],
    bj: &[u32],
    ring_of: &dyn Fn(usize) -> usize,
) -> (Vec<u8>, Vec<u32>, usize) {
    let mut out: Vec<u8> = Vec::new();
    let mut rows: Vec<u32> = Vec::with_capacity(nv);
    let mut starts: Vec<usize> = Vec::with_capacity(nv + 1);
    let mut r = v0;
    let mut oi = 0usize;
    let mut i = 0usize;
    let mut maxd = 0usize;
    while i < nv {
        if oi < ops.len() && ops[oi].0 == i {
            let t = ops[oi].1;
            let j = bj[i] as usize;
            rows.push(r);
            starts.push(out.len());
            let delta = r as i64 - rows[j] as i64;
            let d = starts[i] - starts[j];
            maxd = maxd.max(d);
            assert!(d <= ring_of(i), "copy reaches outside the ring");
            for s in 0..t {
                if s > 0 {
                    rows.push((rows[j + s] as i64 + delta) as u32);
                    starts.push(out.len());
                }
                // the word length of visit i+s is that of source visit j+s
                let wl = if j + s + 1 < starts.len() {
                    starts[j + s + 1] - starts[j + s]
                } else {
                    // source visit is the one just produced in this operation and not yet closed
                    unreachable!("source word must be closed before it is copied")
                };
                for _ in 0..wl {
                    let b = out[out.len() - d];
                    out.push(b);
                }
            }
            r = (rows[j + t] as i64 + delta) as u32;
            i += t;
            oi += 1;
        } else {
            rows.push(r);
            starts.push(out.len());
            out.extend_from_slice(&words(r));
            r = g_fl[r as usize];
            i += 1;
        }
    }
    (out, rows, maxd)
}

// ---------------------------------------------------------------------------
// Selftest (E0)
// ---------------------------------------------------------------------------

/// bzip2-style BWT of a primitive word by sorting rotations; returns `(L, orig_ptr)`.
fn bwt_rot(x: &[u8]) -> (Vec<u8>, usize) {
    let n = x.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for s in 0..n {
            let (ca, cb) = (x[(a + s) % n], x[(b + s) % n]);
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        std::cmp::Ordering::Equal
    });
    let l: Vec<u8> = rots.iter().map(|&r| x[(r + n - 1) % n]).collect();
    let p = rots.iter().position(|&r| r == 0).unwrap();
    (l, p)
}

fn is_primitive(x: &[u8]) -> bool {
    let n = x.len();
    (1..n)
        .filter(|p| n % p == 0)
        .all(|p| (p..n).any(|j| x[j] != x[j - p]))
}

#[derive(Default)]
struct SelfStats {
    cases: u64,
    t_checks: u64,
    dp_checks: u64,
    replays: u64,
    replay_visits: u64,
    ops_seen: u64,
}

fn selftest_word(x: &[u8], tau: usize, dmax: usize, seed: u64, st: &mut SelfStats) {
    let (l, p) = bwt_rot(x);
    let col = BwtColumn::from_l(&l, p);
    if col.num_cycles != 1 {
        return;
    }
    let n = col.n;
    let mut text = Vec::with_capacity(n);
    let mut pos_to_row = Vec::with_capacity(n);
    let mut r = col.orig_ptr;
    for _ in 0..n {
        text.push(col.f[r]);
        pos_to_row.push(r as u32);
        r = col.fl[r] as usize;
    }
    let sys = build_induced_system(&col, tau);
    let w = walk_of(&sys, &pos_to_row, n, "selftest");
    let nv = w.len();
    st.cases += 1;
    let (tn, _) = t_bytecopy(&text, &w, dmax);
    assert_eq!(
        tn,
        t_bytecopy_brute(&text, &w, dmax),
        "T_N mismatch on {x:?} tau={tau}"
    );
    let (tp, bj) = t_rowsync(&text, &w, dmax);
    assert_eq!(
        tp,
        t_rowsync_brute(&text, &w, dmax),
        "T_P mismatch on {x:?} tau={tau}"
    );
    st.t_checks += 2;
    let mut rng = XorShift64(seed | 1);
    let u1v: Vec<bool> = (0..nv).map(|_| rng.gen_range(4) != 0).collect();
    for tv in [
        tn.clone(),
        tp.clone(),
        restrict(&tn, &u1v),
        restrict(&tp, &u1v),
    ] {
        for (tmin, c) in [(2u32, 1i64), (3, 2)] {
            let (best, ops) = optimum(&tv, tmin, c);
            assert_eq!(
                best,
                optimum_brute(&tv, tmin, c),
                "DP mismatch on {x:?} tau={tau}"
            );
            for &(i, t) in &ops {
                assert!(t as u32 >= tmin && t as u32 <= tv[i]);
            }
            st.dp_checks += 1;
        }
    }
    // replay exactness of the P parses
    let words = |a: u32| -> Vec<u8> {
        let row = sys.kept[a as usize] as usize;
        let mut out = Vec::new();
        let mut rr = row;
        for _ in 0..sys.len_fl[a as usize] {
            out.push(col.f[rr]);
            rr = col.fl[rr] as usize;
        }
        out
    };
    for tv in [tp.clone(), restrict(&tp, &u1v)] {
        for (tmin, c) in [(2u32, 1i64), (3, 2)] {
            let (_, ops) = optimum(&tv, tmin, c);
            st.ops_seen += ops.len() as u64;
            let (out, rows, _) = replay(&words, &sys.g_fl, w.v[0], nv, &ops, &bj, &|_| dmax);
            assert_eq!(out, text, "replay text mismatch on {x:?} tau={tau}");
            assert_eq!(rows, w.v, "replay rows mismatch on {x:?} tau={tau}");
            st.replays += 1;
            st.replay_visits += nv as u64;
        }
    }
}

fn run_selftest() {
    let mut st = SelfStats::default();
    // exhaustive binary words n <= 10, tau in {1, 2, 3}, D in {2, 4, 256}
    for n in 2..=10usize {
        for bits in 0u32..(1 << n) {
            let x: Vec<u8> = (0..n).map(|i| b'a' + ((bits >> i) & 1) as u8).collect();
            if !is_primitive(&x) {
                continue;
            }
            for tau in 1..=3 {
                for dmax in [2usize, 4, 256] {
                    selftest_word(&x, tau, dmax, bits as u64 * 31 + n as u64, &mut st);
                }
            }
        }
    }
    eprintln!("E0 exhaustive binary n<=10: {} cases so far", st.cases);
    // seeded random words n <= 64 over alphabets 2..6, including repetitive constructions
    let mut rng = XorShift64(0x00C0_FFEE_D00D_0001);
    let mut extra = 0;
    while extra < 3000 {
        let q = 2 + rng.gen_range(5) as u8;
        let n = 8 + rng.gen_range(57);
        let x: Vec<u8> = if rng.gen_range(2) == 0 {
            (0..n)
                .map(|_| b'a' + rng.gen_range(q as usize) as u8)
                .collect()
        } else {
            // near-copies: a random seed word repeated with sparse mutations
            let base: Vec<u8> = (0..1 + rng.gen_range(8))
                .map(|_| b'a' + rng.gen_range(q as usize) as u8)
                .collect();
            let mut v: Vec<u8> = (0..n).map(|i| base[i % base.len()]).collect();
            for _ in 0..1 + rng.gen_range(4) {
                let pidx = rng.gen_range(n);
                v[pidx] = b'a' + rng.gen_range(q as usize) as u8;
            }
            v
        };
        if !is_primitive(&x) {
            continue;
        }
        let tau = 1 + rng.gen_range(4);
        let dmax = [3usize, 8, 16, 256][rng.gen_range(4)];
        selftest_word(&x, tau, dmax, rng.next(), &mut st);
        extra += 1;
    }
    println!(
        "E0 PASS: {} synthetic cases, {} T checks, {} DP-vs-enumeration checks, {} replays over {} visits ({} operations replayed), 0 mismatches",
        st.cases, st.t_checks, st.dp_checks, st.replays, st.replay_visits, st.ops_seen
    );
}

// ---------------------------------------------------------------------------
// Census (E1, E2, E3)
// ---------------------------------------------------------------------------

#[derive(Default, Clone)]
struct Obj {
    /// optimum value
    best: i64,
    ops: u64,
    /// hops removed = sum (t - 1)
    hops: u64,
    /// histogram of t (index min(t, 64))
    t_hist: Vec<u64>,
    /// per class (class of the operation's first byte): (ops, net gain, hops)
    cls: [[i64; 3]; NCLS],
    /// |delta| buckets for P: 1, 2, 3-4, 5-8, ..., >2^20 ; d buckets for both
    delta_hist: Vec<u64>,
    d_hist: Vec<u64>,
}

impl Obj {
    fn new() -> Self {
        Obj {
            t_hist: vec![0; THIST],
            delta_hist: vec![0; 24],
            d_hist: vec![0; 10],
            ..Default::default()
        }
    }
    fn add(&mut self, o: &Obj) {
        self.best += o.best;
        self.ops += o.ops;
        self.hops += o.hops;
        for i in 0..THIST {
            self.t_hist[i] += o.t_hist[i];
        }
        for i in 0..24 {
            self.delta_hist[i] += o.delta_hist[i];
        }
        for i in 0..10 {
            self.d_hist[i] += o.d_hist[i];
        }
        for c in 0..NCLS {
            for z in 0..3 {
                self.cls[c][z] += o.cls[c][z];
            }
        }
    }
}

fn log2_bucket(x: u64) -> usize {
    // 1 -> 0, 2 -> 1, 3..4 -> 2, 5..8 -> 3, ...
    if x <= 1 {
        0
    } else {
        (64 - (x - 1).leading_zeros()) as usize
    }
}

/// Objectives in order: G_N (byte copies gross), G_P (row-sync gross), F_P (row-sync net).
const OBJ_NAMES: [&str; 3] = ["G_N_bytecopy_gross", "G_P_rowsync_gross", "F_P_rowsync_net"];

struct BlockOut {
    /// [scope u1/all][objective]
    real: [[Obj; 3]; 2],
    /// G_N on the shuffled null, [scope]
    null: [Obj; 2],
    n: u64,
    visits: u64,
    u1_visits: u64,
    u1_bytes: u64,
    cls_u1_visits: [u64; NCLS],
    replay_ok: bool,
    replay_maxd: usize,
    /// Post-freeze observation on the priced U_1 parse: operations whose source and target rows
    /// share one L-run of the full column at the start step, and at every step `s < t`.
    same_run_start: u64,
    same_run_all: u64,
    priced_ops: u64,
}

fn eval_obj(
    tv: &[u32],
    tmin: u32,
    c: i64,
    w: &Walk,
    cls: &[u8],
    aux_d: &dyn Fn(usize) -> (usize, Option<i64>),
) -> (Obj, Vec<(usize, usize)>) {
    let (best, ops) = optimum(tv, tmin, c);
    let mut o = Obj::new();
    o.best = best;
    o.ops = ops.len() as u64;
    for &(i, t) in &ops {
        o.hops += (t - 1) as u64;
        o.t_hist[t.min(THIST - 1)] += 1;
        let cl = cls[w.k[i]] as usize;
        o.cls[cl][0] += 1;
        o.cls[cl][1] += t as i64 - c;
        o.cls[cl][2] += (t - 1) as i64;
        let (d, delta) = aux_d(i);
        o.d_hist[log2_bucket(d as u64).min(9)] += 1;
        if let Some(dl) = delta {
            o.delta_hist[log2_bucket(dl.unsigned_abs()).min(23)] += 1;
        }
    }
    (o, ops)
}

fn analyze_block(raw: &RawBlock) -> BlockOut {
    let col = BwtColumn::build(&raw.l, &raw.counts, raw.orig_ptr);
    let label = format!("wikidata[{}]", raw.idx);
    let (u1, u1_bytes, text, pos_to_row) = compute_top3_u1_mask(&col);
    let n = col.n;
    let sys = build_induced_system(&col, PROD_TAU);
    assert_induced_theorems(&col, PROD_TAU, &sys, &label);
    let w = walk_of(&sys, &pos_to_row, n, &label);
    let nv = w.len();
    let cls = classify_syntax(&text);
    let u1v: Vec<bool> = (0..nv).map(|i| u1[w.k[i]]).collect();
    let mut cls_u1_visits = [0u64; NCLS];
    for i in 0..nv {
        if u1v[i] {
            cls_u1_visits[cls[w.k[i]] as usize] += 1;
        }
    }

    let (tn, bd) = t_bytecopy(&text, &w, DIST);
    let (tp, bj) = t_rowsync(&text, &w, DIST);
    let dn = |i: usize| (bd[i] as usize, None);
    let dp = |i: usize| {
        let j = bj[i] as usize;
        (w.k[i] - w.k[j], Some(w.v[i] as i64 - w.v[j] as i64))
    };
    let mut real: [[Obj; 3]; 2] = Default::default();
    let mut replay_ok = true;
    let mut replay_maxd = 0usize;
    let (mut same_run_start, mut same_run_all, mut priced_ops) = (0u64, 0u64, 0u64);
    for (si, restricted) in [(0usize, true), (1, false)] {
        let tn_s = if restricted {
            restrict(&tn, &u1v)
        } else {
            tn.clone()
        };
        let tp_s = if restricted {
            restrict(&tp, &u1v)
        } else {
            tp.clone()
        };
        real[si][0] = eval_obj(&tn_s, 2, 1, &w, &cls, &dn).0;
        real[si][1] = eval_obj(&tp_s, 2, 1, &w, &cls, &dp).0;
        let (o, ops) = eval_obj(&tp_s, 3, 2, &w, &cls, &dp);
        real[si][2] = o;
        if restricted {
            let rid = |a: u32| col.row_run_id[sys.kept[a as usize] as usize];
            for &(i, t) in &ops {
                let j = bj[i] as usize;
                priced_ops += 1;
                same_run_start += u64::from(rid(w.v[i]) == rid(w.v[j]));
                same_run_all += u64::from((0..t).all(|s| rid(w.v[i + s]) == rid(w.v[j + s])));
            }
        }
        // E2: replay the priced parse exactly
        let (out, rows, maxd) = replay_fast(&text, &w, &sys.g_fl, &ops, &bj);
        replay_ok &= out == text && rows == w.v;
        replay_maxd = replay_maxd.max(maxd);
    }
    // E3: shuffled-U_1 null for byte copies (rule of #2783)
    let mut shuf = text.clone();
    let idx: Vec<usize> = (0..n).filter(|&j| u1[j]).collect();
    let mut vals: Vec<u8> = idx.iter().map(|&j| text[j]).collect();
    let mut rng =
        XorShift64(0x5EED_0000_0000_0001 ^ ((raw.idx as u64 + 1) * 0x9E37_79B9_7F4A_7C15));
    for i in (1..vals.len()).rev() {
        let kk = rng.gen_range(i + 1);
        vals.swap(i, kk);
    }
    for (t, &j) in idx.iter().enumerate() {
        shuf[j] = vals[t];
    }
    let (tnn, bdn) = t_bytecopy(&shuf, &w, DIST);
    let dnn = |i: usize| (bdn[i] as usize, None);
    let null = [
        eval_obj(&restrict(&tnn, &u1v), 2, 1, &w, &cls, &dnn).0,
        eval_obj(&tnn, 2, 1, &w, &cls, &dnn).0,
    ];
    BlockOut {
        real,
        null,
        n: n as u64,
        visits: nv as u64,
        u1_visits: u1v.iter().filter(|&&b| b).count() as u64,
        u1_bytes: u1_bytes as u64,
        cls_u1_visits,
        replay_ok,
        replay_maxd,
        same_run_start,
        same_run_all,
        priced_ops,
    }
}

/// Ring replay on a real block: rows and bytes of operations come from the history plus delta;
/// all other visits spell their word from `text` at the visit's true start (the walk's word) and
/// follow `g_fl`. Words for non-operation visits are looked up by row through `row_start`.
fn replay_fast(
    text: &[u8],
    w: &Walk,
    g_fl: &[u32],
    ops: &[(usize, usize)],
    bj: &[u32],
) -> (Vec<u8>, Vec<u32>, usize) {
    let nv = w.len();
    // word of each kept row (the walk's own spelling, located by row, not by visit index)
    let m = g_fl.len();
    let mut row_start = vec![0usize; m];
    let mut row_len = vec![0usize; m];
    for i in 0..nv {
        row_start[w.v[i] as usize] = w.k[i];
        row_len[w.v[i] as usize] = w.k[i + 1] - w.k[i];
    }
    let words = |a: u32| -> Vec<u8> {
        let s = row_start[a as usize];
        text[s..s + row_len[a as usize]].to_vec()
    };
    replay(&words, g_fl, w.v[0], nv, ops, bj, &|_| DIST)
}

fn process(blocks: &[&RawBlock]) -> Vec<BlockOut> {
    let n_threads = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(2)
        .min(blocks.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<Option<BlockOut>> = (0..blocks.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let mut hs = Vec::new();
        for _ in 0..n_threads {
            let next = &next;
            hs.push(scope.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= blocks.len() {
                        break;
                    }
                    local.push((i, analyze_block(blocks[i])));
                    eprint!(".");
                }
                local
            }));
        }
        for h in hs {
            for (i, r) in h.join().expect("worker panic") {
                out[i] = Some(r);
            }
        }
    });
    eprintln!();
    out.into_iter().map(|x| x.unwrap()).collect()
}

fn pct(a: i64, b: u64) -> f64 {
    if b == 0 {
        0.0
    } else {
        100.0 * a as f64 / b as f64
    }
}

fn run_census(wiki: &str, out_dir: &str) {
    std::fs::create_dir_all(out_dir).unwrap();
    let all = load_blocks(wiki, EXPECTED_SHA_WIKI);
    let open: Vec<&RawBlock> = all.iter().filter(|b| b.open_admitted).collect();
    assert_eq!(open.len(), 233, "expected 233 Open-admitted blocks");
    let splits: [(&str, &[&RawBlock]); 2] = [
        ("heldout", &open[TRAIN_SPLIT_WIKIDATA..]),
        ("train", &open[..TRAIN_SPLIT_WIKIDATA]),
    ];
    let mut f_sum = BufWriter::new(File::create(format!("{out_dir}/summary.tsv")).unwrap());
    writeln!(f_sum, "split\ttext\tscope\tobjective\toptimum\tops\thops_removed\tvisits_in_scope\toptimum_pct\thops_pct\tvisits_after\tbytes_per_visit_after").unwrap();
    let mut f_cls = BufWriter::new(File::create(format!("{out_dir}/by_class.tsv")).unwrap());
    writeln!(f_cls, "split\tscope\tobjective\tclass\tclass_u1_visits\tops\toptimum_share\thops\toptimum_pct_of_class_u1_visits").unwrap();
    let mut f_t = BufWriter::new(File::create(format!("{out_dir}/t_hist.tsv")).unwrap());
    writeln!(f_t, "split\ttext\tscope\tobjective\tt\tops").unwrap();
    let mut f_dd =
        BufWriter::new(File::create(format!("{out_dir}/distance_delta_hist.tsv")).unwrap());
    writeln!(
        f_dd,
        "split\ttext\tscope\tobjective\tquantity\tbucket_upper\tops"
    )
    .unwrap();
    let mut f_p = BufWriter::new(File::create(format!("{out_dir}/parity_and_replay.tsv")).unwrap());
    writeln!(f_p, "split\tblocks\tn\tvisits\tu1_bytes\tu1_visits\treplay_exact_blocks\tmax_copy_distance\tpriced_u1_ops\tsame_lrun_at_start\tsame_lrun_every_step").unwrap();

    for (name, blocks) in splits {
        eprintln!("census {name}: {} blocks", blocks.len());
        let outs = process(blocks);
        let mut real: [[Obj; 3]; 2] = [
            [Obj::new(), Obj::new(), Obj::new()],
            [Obj::new(), Obj::new(), Obj::new()],
        ];
        let mut null = [Obj::new(), Obj::new()];
        let (mut n, mut v, mut v1, mut b1) = (0u64, 0u64, 0u64, 0u64);
        let mut cls_v1 = [0u64; NCLS];
        let mut ok = 0u64;
        let mut maxd = 0usize;
        let (mut sr0, mut sra, mut pops) = (0u64, 0u64, 0u64);
        for o in &outs {
            sr0 += o.same_run_start;
            sra += o.same_run_all;
            pops += o.priced_ops;
            for s in 0..2 {
                for k in 0..3 {
                    real[s][k].add(&o.real[s][k]);
                }
                null[s].add(&o.null[s]);
            }
            n += o.n;
            v += o.visits;
            v1 += o.u1_visits;
            b1 += o.u1_bytes;
            for c in 0..NCLS {
                cls_v1[c] += o.cls_u1_visits[c];
            }
            ok += u64::from(o.replay_ok);
            maxd = maxd.max(o.replay_maxd);
        }
        if name == "heldout" {
            assert_eq!(b1, 17_720_930, "E1 parity: U_1 bytes");
            assert_eq!(v, 13_525_480, "E1 parity: total visits");
            assert_eq!(v1, 8_485_986, "E1 parity: U_1 visits");
            eprintln!("E1 parity OK: U_1 17,720,930 B; visits 13,525,480; U_1 visits 8,485,986");
        }
        assert_eq!(
            ok,
            blocks.len() as u64,
            "E2: ring replay not exact on every block"
        );
        writeln!(
            f_p,
            "{name}\t{}\t{n}\t{v}\t{b1}\t{v1}\t{ok}\t{maxd}\t{pops}\t{sr0}\t{sra}",
            blocks.len()
        )
        .unwrap();
        let scopes = [("u1_wholly", v1, b1), ("all_visits", v, n)];
        for (si, &(sname, vis, bytes)) in scopes.iter().enumerate() {
            let mut rows: Vec<(&str, usize, &Obj)> =
                (0..3).map(|k| ("real", k, &real[si][k])).collect();
            rows.push(("null", 0, &null[si]));
            for (tname, k, o) in rows {
                let after = vis as i64 - o.hops as i64;
                writeln!(
                    f_sum,
                    "{name}\t{tname}\t{sname}\t{}\t{}\t{}\t{}\t{vis}\t{:.4}\t{:.4}\t{after}\t{:.4}",
                    OBJ_NAMES[k],
                    o.best,
                    o.ops,
                    o.hops,
                    pct(o.best, vis),
                    pct(o.hops as i64, vis),
                    bytes as f64 / after as f64
                )
                .unwrap();
                for t in 2..THIST {
                    if o.t_hist[t] > 0 {
                        writeln!(
                            f_t,
                            "{name}\t{tname}\t{sname}\t{}\t{}{}\t{}",
                            OBJ_NAMES[k],
                            if t == THIST - 1 { ">=" } else { "" },
                            t,
                            o.t_hist[t]
                        )
                        .unwrap();
                    }
                }
                for (b, &c) in o.d_hist.iter().enumerate() {
                    if c > 0 {
                        writeln!(
                            f_dd,
                            "{name}\t{tname}\t{sname}\t{}\tdistance\t{}\t{c}",
                            OBJ_NAMES[k],
                            1u64 << b
                        )
                        .unwrap();
                    }
                }
                for (b, &c) in o.delta_hist.iter().enumerate() {
                    if c > 0 {
                        writeln!(
                            f_dd,
                            "{name}\t{tname}\t{sname}\t{}\tabs_delta\t{}\t{c}",
                            OBJ_NAMES[k],
                            1u64 << b
                        )
                        .unwrap();
                    }
                }
                if tname == "real" {
                    for c in 0..NCLS {
                        writeln!(
                            f_cls,
                            "{name}\t{sname}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}",
                            OBJ_NAMES[k],
                            SYN_NAMES[c],
                            cls_v1[c],
                            o.cls[c][0],
                            o.cls[c][1],
                            o.cls[c][2],
                            pct(o.cls[c][1], cls_v1[c])
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("selftest") => run_selftest(),
        Some("census") => run_census(&args[2], &args[3]),
        _ => eprintln!("usage: selftest | census WIKIDATA.bz2 OUT_DIR"),
    }
}

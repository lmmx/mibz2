//! Literal-chain collapse census for the Φ-copy scheme (registration.md).
//!
//! Usage: phi-literal-chain-units census WIKIDATA.bz2 OUT.tsv [A2|C|Cn]
//!        phi-literal-chain-units exhaustive
//!
//! The simulation is phi-copy-route-location's (#2772, `ee7c56da`) arm A2. Arm C counts one
//! dependent chain jump per maximal run of consecutive literal positions (`F_C`) with A2's
//! dynamics; arm Cn also skips the lookups at chain-internal positions.
//!
//! Admission (`open_core.rs`, `load_admitted`) and the top-3-gram interval are the
//! phi-copy-spelling probe's, byte for byte. Each `L_D` run head resolves its return word's rows
//! by literal `LF` steps at `L`-run starts and by copies from the SA-predecessor's reading
//! elsewhere; copy sources are located from a run-end location table that literals write. Every
//! copied row and every table entry is checked against the ground-truth walk.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::{BTreeSet, VecDeque};
use std::io::Write;

const TRAIN_SPLIT_BLOCKS: usize = 117;

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

/// Admitted (Open-regime) primary blocks: `(L, orig_ptr)`, same admission as the receipts' loader.
fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

/// LF of an extended-BWT column, and the top-3-gram interval (ties to smallest lo).
fn lf_and_interval(l: &[u8]) -> (Vec<u32>, usize, usize) {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c = [0usize; 256];
    let mut acc = 0;
    for b in 0..256 {
        c[b] = acc;
        acc += counts[b];
    }
    let mut lf = vec![0u32; n];
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    let mut cur = c;
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] += 1;
        lf[i] = j as u32;
        fl[j] = i as u32;
        f[j] = b;
    }
    let key = |i: usize| -> u32 {
        let a = f[i];
        let i1 = fl[i] as usize;
        let b = f[i1];
        let c2 = f[fl[i1] as usize];
        (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c2)
    };
    let (mut lo, mut hi) = (0usize, 0usize);
    let mut s = 0usize;
    let mut ks = key(0);
    for i in 1..=n {
        let ki = if i < n { key(i) } else { u32::MAX };
        if i == n || ki != ks {
            if i - s > hi - lo {
                lo = s;
                hi = i;
            }
            s = i;
            ks = ki;
        }
    }
    (lf, lo, hi)
}

const NONE: u32 = u32::MAX;

#[derive(Default, Debug, Clone, Copy)]
struct Counts {
    n: u64,
    r: u64,
    r_d: u64,
    c_word: u64,
    lits: u64,
    f: u64,
    t: u64,
    s: u64,
    o: u64,
    w: u64,
    c: u64,
    deadlocks: u64,
    wraps: u64,
    /// chain jumps: maximal runs of consecutive literal steps on a reading
    f_c: u64,
    /// independent count of the same from the ground-truth rows
    f_c_truth: u64,
    /// chain-length histogram: 1, 2, 3, 4, 5-8, 9+
    hist: [u64; 6],
    l_max: u64,
    /// batch work (not charged): r + lits + lits * ceil(log2 L_max), summed per block
    b: u64,
}

impl Counts {
    fn add(&mut self, o: &Counts) {
        self.n += o.n;
        self.r += o.r;
        self.r_d += o.r_d;
        self.c_word += o.c_word;
        self.lits += o.lits;
        self.f += o.f;
        self.t += o.t;
        self.s += o.s;
        self.o += o.o;
        self.w += o.w;
        self.c += o.c;
        self.deadlocks += o.deadlocks;
        self.wraps += o.wraps;
        self.f_c += o.f_c;
        self.f_c_truth += o.f_c_truth;
        for i in 0..6 {
            self.hist[i] += o.hist[i];
        }
        self.l_max = self.l_max.max(o.l_max);
        self.b += o.b;
    }
    fn d(&self) -> u64 {
        self.f + self.t + self.s + self.o
    }
    fn d_c(&self) -> u64 {
        self.f_c + self.t + self.s + self.o
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Table(u32),
    Source(usize, u32),
    Done,
}

struct Head {
    p: u32,
    /// location of the predecessor row of the current row, if known
    k: Option<(u32, u32)>,
    /// run end whose table entry would give `k` (set by a literal step)
    wait_w: u32,
    /// the head's previous advance was a literal step (it is inside a chain)
    in_chain: bool,
}

/// The simulation for interval `[lo, hi)` of column `l` (registration.md, "Model").
fn simulate(
    l: &[u8],
    lf: &[u32],
    lo: usize,
    hi: usize,
    prefer_source: bool,
    oracle_table: bool,
    i_ends: bool,
    skip_inner: bool,
) -> Counts {
    let n = l.len();
    let mut cnt = Counts {
        n: n as u64,
        r: 1 + (0..n - 1).filter(|&i| l[i] != l[i + 1]).count() as u64,
        ..Counts::default()
    };
    if hi <= lo {
        return cnt;
    }
    let in_i = |x: usize| lo <= x && x < hi;
    let mut inv = vec![0u32; n];
    for i in 0..n {
        inv[lf[i] as usize] = i as u32;
    }
    // ground truth: location of every row on a cycle meeting I, and each return's length
    let mut loc_y = vec![NONE; n];
    let mut loc_j = vec![NONE; n];
    let mut ret = vec![0u32; hi - lo];
    for y in lo..hi {
        let (mut z, mut j) = (y, 0u32);
        loop {
            loc_y[z] = y as u32;
            loc_j[z] = j;
            z = lf[z] as usize;
            j += 1;
            if in_i(z) {
                break;
            }
        }
        ret[y - lo] = j;
    }
    // heads (#2749: x is a head iff its return word differs from x-1's)
    let same_word = |a: usize, b: usize| -> bool {
        if ret[a - lo] != ret[b - lo] {
            return false;
        }
        let (mut za, mut zb) = (a, b);
        for _ in 0..ret[a - lo] {
            if l[za] != l[zb] {
                return false;
            }
            za = lf[za] as usize;
            zb = lf[zb] as usize;
        }
        true
    };
    let mut heads = vec![lo];
    let mut head_of = vec![0u32; hi - lo]; // index into heads
    for x in lo + 1..hi {
        if !same_word(x - 1, x) {
            heads.push(x);
        }
        head_of[x - lo] = (heads.len() - 1) as u32;
    }
    let nh = heads.len();
    cnt.r_d = nh as u64;
    // ground-truth rows of each head's reading, flattened
    let mut start = vec![0usize; nh + 1];
    for (h, &x) in heads.iter().enumerate() {
        start[h + 1] = start[h] + ret[x - lo] as usize;
    }
    cnt.c_word = start[nh] as u64;
    let mut rows = vec![0u32; start[nh]];
    for (h, &x) in heads.iter().enumerate() {
        let mut z = x;
        for k in start[h]..start[h + 1] {
            rows[k] = z as u32;
            z = lf[z] as usize;
        }
    }
    let lit = |z: usize| z == 0 || l[z] != l[z - 1];
    let pred_loc = |t: usize| -> Option<(u32, u32)> {
        if in_i(t) {
            Some((t as u32, 0))
        } else {
            None
        }
    };
    let mut st: Vec<Head> = heads
        .iter()
        .map(|&x| Head {
            p: 0,
            k: if x > lo {
                Some(((x - 1) as u32, 0))
            } else {
                None
            },
            wait_w: NONE,
            in_chain: false,
        })
        .collect();
    let mut table_y = vec![NONE; n];
    let mut table_j = vec![NONE; n];
    if oracle_table {
        // diagnostic: every run end's location supplied up front (the certificate, free)
        for z in 0..n.saturating_sub(1) {
            if l[z] != l[z + 1] && loc_y[z] != NONE && !in_i(z) {
                table_y[z] = loc_y[z];
                table_j[z] = loc_j[z];
            }
        }
    }
    let mut table_waiters: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut src_waiters: Vec<Vec<(u32, u32)>> = vec![Vec::new(); nh];
    let mut queue: VecDeque<u32> = (0..nh as u32).collect();
    let mut queued = vec![true; nh];
    let mut waiting: BTreeSet<u32> = BTreeSet::new();
    // the waiting heads blocked on a source reading (rescue B's preference)
    let mut src_blocked: BTreeSet<u32> = BTreeSet::new();
    let mut done = 0usize;
    let mut finished = vec![false; nh];
    for &x in &heads {
        // literal positions on head readings (#2749's N_pred)
        let mut z = x;
        for _ in 0..ret[x - lo] {
            if lit(z) {
                cnt.lits += 1;
            }
            z = lf[z] as usize;
        }
    }

    // ground truth: maximal runs of consecutive literal positions among the stepping positions
    // 0 ..= ret - 2 of each reading (the last position does not step)
    let lit_at = |z: u32| lit(z as usize);
    for h in 0..nh {
        let len = start[h + 1] - start[h];
        let mut run = 0u64;
        for k in 0..len.saturating_sub(1) {
            if lit_at(rows[start[h] + k]) {
                run += 1;
            } else if run > 0 {
                cnt.f_c_truth += 1;
                cnt.hist[bucket(run)] += 1;
                cnt.l_max = cnt.l_max.max(run);
                run = 0;
            }
        }
        if run > 0 {
            cnt.f_c_truth += 1;
            cnt.hist[bucket(run)] += 1;
            cnt.l_max = cnt.l_max.max(run);
        }
    }
    let rounds = if cnt.l_max <= 1 {
        0
    } else {
        64 - (cnt.l_max - 1).leading_zeros() as u64
    };
    cnt.b = cnt.r + cnt.lits + cnt.lits * rounds;

    // The predecessor location after an LF step to `zn`, and the run end to wait for if unknown.
    macro_rules! after_lf_k {
        ($znext:expr) => {{
            let zn: usize = $znext;
            if zn == 0 {
                (None, NONE)
            } else if let Some(k) = pred_loc(zn - 1) {
                (Some(k), NONE)
            } else {
                let w = inv[zn - 1] as usize;
                if i_ends && in_i(w) {
                    // correction: an I row's location is itself, so LF w sits at (w, 1)
                    let k = (w as u32, 1);
                    assert_eq!((loc_y[zn - 1], loc_j[zn - 1]), k, "I-row end");
                    (Some(k), NONE)
                } else if table_y[w] != NONE {
                    cnt.t += 1;
                    // w is not the last row of its return (else zn - 1 would be in I)
                    let k = (table_y[w], table_j[w] + 1);
                    assert_eq!((loc_y[zn - 1], loc_j[zn - 1]), k, "table+1 location");
                    (Some(k), NONE)
                } else {
                    (None, w as u32)
                }
            }
        }};
    }

    loop {
        while let Some(h) = queue.pop_front() {
            let h = h as usize;
            queued[h] = false;
            let len = start[h + 1] - start[h];
            let mut advanced = false;
            let blk = loop {
                let p = st[h].p as usize;
                if p + 1 == len {
                    break Block::Done;
                }
                let z = rows[start[h] + p] as usize;
                if lit(z) {
                    if let Some((ky, kj)) = st[h].k {
                        if z >= 1 && !in_i(z - 1) {
                            assert_eq!((loc_y[z - 1], loc_j[z - 1]), (ky, kj), "write");
                            if table_y[z - 1] == NONE {
                                table_y[z - 1] = ky;
                                table_j[z - 1] = kj;
                                cnt.w += 1;
                                for wh in std::mem::take(&mut table_waiters[z - 1]) {
                                    if !queued[wh as usize] {
                                        queued[wh as usize] = true;
                                        queue.push_back(wh);
                                    }
                                }
                            }
                        }
                    }
                    cnt.f += 1;
                    if !st[h].in_chain {
                        cnt.f_c += 1;
                        st[h].in_chain = true;
                    }
                    let zn = lf[z] as usize;
                    assert_eq!(zn, rows[start[h] + p + 1] as usize);
                    // arm Cn: inside a chain the jump skips the location entirely
                    let inner = skip_inner && p + 2 < len && lit(zn);
                    let (k, w) = if inner { (None, NONE) } else { after_lf_k!(zn) };
                    st[h].k = k;
                    st[h].wait_w = w;
                    st[h].p += 1;
                    advanced = true;
                    continue;
                }
                if st[h].k.is_none() {
                    let w = st[h].wait_w;
                    if w != NONE {
                        if table_y[w as usize] != NONE {
                            cnt.t += 1;
                            let k = (table_y[w as usize], table_j[w as usize] + 1);
                            assert_eq!((loc_y[z - 1], loc_j[z - 1]), k, "late table+1");
                            st[h].k = Some(k);
                            st[h].wait_w = NONE;
                        } else {
                            break Block::Table(w);
                        }
                    } else {
                        // orphan walk: no location and nothing to wait for
                        cnt.o += 1;
                        st[h].in_chain = false;
                        let zn = lf[z] as usize;
                        st[h].k = pred_loc(zn - 1);
                        st[h].p += 1;
                        advanced = true;
                        continue;
                    }
                }
                let (y, j) = st[h].k.unwrap();
                let (y, j) = (y as usize, j as usize);
                let hy = head_of[y - lo] as usize;
                let d = y - heads[hy];
                let ry = ret[y - lo] as usize;
                let (src, nk) = if j + 1 < ry {
                    if (st[hy].p as usize) < j + 1 {
                        break Block::Source(hy, (j + 2) as u32);
                    }
                    (
                        rows[start[hy] + j + 1] as usize + d,
                        (y as u32, (j + 1) as u32),
                    )
                } else {
                    // the source passes into the next I row: its head must be complete
                    if st[hy].p as usize + 1 < ry {
                        break Block::Source(hy, ry as u32);
                    }
                    cnt.wraps += 1;
                    let s = lf[rows[start[hy] + ry - 1] as usize + d] as usize;
                    assert!(in_i(s));
                    (s, (s as u32, 0))
                };
                let zn = src + 1;
                assert_eq!(zn, lf[z] as usize, "copy");
                assert_eq!(zn, rows[start[h] + p + 1] as usize, "copy row");
                assert_eq!((loc_y[src], loc_j[src]), nk, "copy location");
                cnt.c += 1;
                st[h].in_chain = false;
                st[h].k = Some(nk);
                st[h].p += 1;
                advanced = true;
            };
            if advanced {
                let now = st[h].p + 1;
                let ws = std::mem::take(&mut src_waiters[h]);
                let mut keep = Vec::new();
                for (wh, need) in ws {
                    if need <= now {
                        if !queued[wh as usize] {
                            queued[wh as usize] = true;
                            queue.push_back(wh);
                        }
                    } else {
                        keep.push((wh, need));
                    }
                }
                src_waiters[h] = keep;
            }
            match blk {
                Block::Done => {
                    if !finished[h] {
                        finished[h] = true;
                        done += 1;
                    }
                    src_blocked.remove(&(h as u32));
                    waiting.remove(&(h as u32));
                    // complete heads satisfy every source need
                    for (wh, _) in std::mem::take(&mut src_waiters[h]) {
                        if !queued[wh as usize] {
                            queued[wh as usize] = true;
                            queue.push_back(wh);
                        }
                    }
                }
                Block::Table(w) => {
                    table_waiters[w as usize].push(h as u32);
                    waiting.insert(h as u32);
                    src_blocked.remove(&(h as u32));
                }
                Block::Source(hy, need) => {
                    src_waiters[hy].push((h as u32, need));
                    waiting.insert(h as u32);
                    src_blocked.insert(h as u32);
                }
            }
        }
        if done == nh {
            break;
        }
        // deadlock: the waiting head with the smallest row index walks one step
        cnt.deadlocks += 1;
        let h = loop {
            let pick = if prefer_source {
                src_blocked.iter().next().or_else(|| waiting.iter().next())
            } else {
                waiting.iter().next()
            };
            let h = *pick.expect("deadlock with no waiting head") as usize;
            waiting.remove(&(h as u32));
            src_blocked.remove(&(h as u32));
            let len = start[h + 1] - start[h];
            if (st[h].p as usize) + 1 < len {
                break h;
            }
        };
        let p = st[h].p as usize;
        let z = rows[start[h] + p] as usize;
        let zn = lf[z] as usize;
        cnt.s += 1;
        st[h].in_chain = false;
        st[h].k = if st[h].k.is_some() {
            // the location carries: it is the source's next row
            Some((loc_y[zn - 1], loc_j[zn - 1]))
        } else {
            pred_loc(zn - 1)
        };
        st[h].wait_w = NONE;
        st[h].p += 1;
        if !queued[h] {
            queued[h] = true;
            queue.push_back(h as u32);
        }
        // its source waiters may now be satisfied
        let now = st[h].p + 1;
        let ws = std::mem::take(&mut src_waiters[h]);
        for (wh, need) in ws {
            if need <= now {
                if !queued[wh as usize] {
                    queued[wh as usize] = true;
                    queue.push_back(wh);
                }
            } else {
                src_waiters[h].push((wh, need));
            }
        }
    }
    let adv = cnt.f + cnt.c + cnt.s + cnt.o;
    assert_eq!(adv, cnt.c_word - cnt.r_d, "advances");
    assert_eq!(cnt.f_c, cnt.f_c_truth, "chain jumps");
    assert_eq!(cnt.hist.iter().sum::<u64>(), cnt.f_c);
    cnt
}

fn bucket(len: u64) -> usize {
    match len {
        1..=4 => (len - 1) as usize,
        5..=8 => 4,
        _ => 5,
    }
}

/// Every column over {a,b} (n <= 12) and {a,b,c} (n <= 8): the simulation's assertions hold and
/// every head completes, in arms C (A2 dynamics) and Cn. Returns (columns, totals C, totals Cn).
fn exhaustive() -> (u64, Counts, Counts) {
    let mut cols = 0u64;
    let mut t = Counts::default();
    let mut tn = Counts::default();
    for (sigma, nmax) in [(2u8, 12usize), (3u8, 8usize)] {
        for n in 2..=nmax {
            let total = (sigma as u64).pow(n as u32);
            for code in 0..total {
                let mut v = code;
                let l: Vec<u8> = (0..n)
                    .map(|_| {
                        let d = (v % sigma as u64) as u8;
                        v /= sigma as u64;
                        d
                    })
                    .collect();
                let (lf, lo, hi) = lf_and_interval(&l);
                t.add(&simulate(&l, &lf, lo, hi, false, false, true, false));
                tn.add(&simulate(&l, &lf, lo, hi, false, false, true, true));
                cols += 1;
            }
        }
    }
    (cols, t, tn)
}

fn fmt(c: &Counts) -> String {
    let n = c.n as f64;
    let h = &c.hist;
    format!(
        "n {}\nr {}\nr_d {}\nc_word {}\nliterals (N_pred) {}\nF literal LF steps (uncollapsed) {} ({:.4} n)\nF_C chain jumps {} ({:.4} n)\nF - F_C chain-internal steps {} ({:.4} n, {:.3} of F)\nT lookups {} ({:.4} n)\nS deadlock walk steps {} ({:.4} n)\nO orphan walk steps {} ({:.4} n)\nD = F+T+S+O {} ({:.4} n)\nD_C = F_C+T+S+O {} ({:.4} n)\nW table writes {}\nC copied positions {} ({:.4} n)\nwraps {}\ndeadlocks {}\nchain lengths 1/2/3/4/5-8/9+ {} {} {} {} {} {}\nL_max {}\nB batch work (uncharged) {} ({:.4} n)",
        c.n, c.r, c.r_d, c.c_word, c.lits,
        c.f, c.f as f64 / n, c.f_c, c.f_c as f64 / n,
        c.f - c.f_c, (c.f - c.f_c) as f64 / n, (c.f - c.f_c) as f64 / c.f.max(1) as f64,
        c.t, c.t as f64 / n, c.s, c.s as f64 / n, c.o, c.o as f64 / n,
        c.d(), c.d() as f64 / n, c.d_c(), c.d_c() as f64 / n,
        c.w, c.c, c.c as f64 / n, c.wraps, c.deadlocks,
        h[0], h[1], h[2], h[3], h[4], h[5], c.l_max, c.b, c.b as f64 / n
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("exhaustive") => {
            let (cols, t, tn) = exhaustive();
            println!(
                "exhaustive columns {cols}\n[arm C]\n{}\n[arm Cn]\n{}",
                fmt(&t),
                fmt(&tn)
            );
        }
        Some("census") => {
            // A2: #2772's corrected arm (parity); C: same dynamics, chain accounting; Cn: skip
            let arm = args.get(4).map(String::as_str).unwrap_or("C");
            assert!(matches!(arm, "A2" | "C" | "Cn"), "arm must be A2, C or Cn");
            let skip_inner = arm == "Cn";
            let (total, blocks) = load_admitted(&args[2]);
            let held = &blocks[TRAIN_SPLIT_BLOCKS.min(blocks.len())..];
            let mut out = std::fs::File::create(&args[3]).unwrap();
            writeln!(
                out,
                "block\tn\tr\tlo\thi\tr_d\tc_word\tliterals\tF\tF_C\tT\tS\tO\tD\tD_C\tW\tC\twraps\tdeadlocks\tl1\tl2\tl3\tl4\tl5_8\tl9p\tL_max\tB"
            )
            .unwrap();
            let mut t = Counts::default();
            for (bi, (l, _p)) in held.iter().enumerate() {
                let (lf, lo, hi) = lf_and_interval(l);
                let c = simulate(l, &lf, lo, hi, false, false, true, skip_inner);
                let h = c.hist;
                writeln!(
                    out,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    bi + TRAIN_SPLIT_BLOCKS,
                    c.n,
                    c.r,
                    lo,
                    hi,
                    c.r_d,
                    c.c_word,
                    c.lits,
                    c.f,
                    c.f_c,
                    c.t,
                    c.s,
                    c.o,
                    c.d(),
                    c.d_c(),
                    c.w,
                    c.c,
                    c.wraps,
                    c.deadlocks,
                    h[0],
                    h[1],
                    h[2],
                    h[3],
                    h[4],
                    h[5],
                    c.l_max,
                    c.b
                )
                .unwrap();
                t.add(&c);
            }
            println!(
                "arm {arm}\nblocks {total} admitted {} held-out {}\n{}",
                blocks.len(),
                held.len(),
                fmt(&t)
            );
        }
        _ => eprintln!("usage: census WIKIDATA.bz2 OUT.tsv [A2|C|Cn] | exhaustive"),
    }
}

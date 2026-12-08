//! Checker and exact census for `grothendieckian-synthesis--residual-square-tails`.
//!
//! Square tails, central local periods and autocorrelation inside Open's once-used residual
//! `U_1` on the pinned Wikidata corpus. Pure exact counts; zero timing.
//! `reused.rs` is the block loader, BWT column, induced system and U_1/syntax code of
//! `research/synthesis/open-residual-run-floor/checker/src/main.rs` (unchanged except that the
//! unused Kasai LCP pass is removed).
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, dead_code, unused_variables, unused_mut)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};

include!("reused.rs");

const TRAIN_SPLIT_WIKIDATA: usize = 117;
const PROD_TAU: usize = 16;
const EXPECTED_SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";
const QMAX: usize = 256;
const QS: &[usize] = &[1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 64, 128, 256];
/// Orders: index 0 = rho > 1 (any match run), 1 = 1.5, 2 = 2 (squares), 3 = 3 (cubes).
const RHO_NAMES: [&str; 4] = [">1", "1.5", "2", "3"];
const NRHO: usize = 4;
const PI_CAP: usize = 64;
const NCLS: usize = 6;
const GUID_LAGS: usize = 31;

/// Minimum match-run length for a period-p repetition of order >= rho.
/// A maximal match run [a, b) of m_p[j] = (x[j] == x[j-p]) is the tail of the maximal
/// repetition x[a-p .. b), whose length is (b - a) + p, so order >= rho iff b - a >= (rho - 1) p.
fn rho_threshold(ri: usize, p: usize) -> usize {
    match ri {
        0 => 1,
        1 => p.div_ceil(2),
        2 => p,
        3 => 2 * p,
        _ => unreachable!(),
    }
}

/// Linear-per-period tail computation: minp[ri][j] = least p <= qmax with j in T_p(rho_ri), else 0.
fn tails(x: &[u8], qmax: usize) -> [Vec<u16>; NRHO] {
    let n = x.len();
    let mut out: [Vec<u16>; NRHO] = std::array::from_fn(|_| vec![0u16; n]);
    for p in 1..=qmax.min(n.saturating_sub(1)) {
        let thr: [usize; NRHO] = std::array::from_fn(|ri| rho_threshold(ri, p));
        let mut j = p;
        while j < n {
            if x[j] != x[j - p] {
                j += 1;
                continue;
            }
            let a = j;
            while j < n && x[j] == x[j - p] {
                j += 1;
            }
            let len = j - a;
            for ri in 0..NRHO {
                if len >= thr[ri] {
                    for v in &mut out[ri][a..j] {
                        if *v == 0 {
                            *v = p as u16;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Brute-force definition: j in T_p(rho) iff some factor x[k..e) has period p, (e-k) >= rho*p
/// (rho > 1: e-k > p), and k + p <= j < e.
fn tails_brute(x: &[u8], qmax: usize) -> [Vec<u16>; NRHO] {
    let n = x.len();
    let mut out: [Vec<u16>; NRHO] = std::array::from_fn(|_| vec![0u16; n]);
    for p in 1..=qmax {
        for k in 0..n {
            for e in (k + p + 1)..=n {
                // x[k..e) has period p?
                if !(k..e - p).all(|i| x[i] == x[i + p]) {
                    break; // longer factors from k also fail
                }
                let len = e - k;
                let ok = [len > p, 2 * len >= 3 * p, len >= 2 * p, len >= 3 * p];
                for ri in 0..NRHO {
                    if ok[ri] {
                        for j in (k + p)..e {
                            if out[ri][j] == 0 || out[ri][j] as usize > p {
                                out[ri][j] = p as u16;
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// Central local period (order 2) at the cut before position k (1 <= k <= n-1), via the window
/// criterion of word-algebra `central-local-period`: least r with x[j] = x[j+r] for all
/// j in [k-r, k-1], j >= 0, j + r < n. Returns cap+1 when no r <= cap qualifies.
fn local_period(x: &[u8], k: usize, cap: usize) -> usize {
    let n = x.len();
    'r: for r in 1..=cap {
        let lo = k.saturating_sub(r);
        for j in lo..k {
            if j + r >= n {
                break;
            }
            if x[j] != x[j + r] {
                continue 'r;
            }
        }
        return r;
    }
    cap + 1
}

/// Brute force: least r such that a root y of length r exists that is suffix-comparable with
/// x[..k] and prefix-comparable with x[k..], constructed explicitly.
fn local_period_brute(x: &[u8], k: usize) -> usize {
    let n = x.len();
    for r in 1..=n {
        let mut y: Vec<Option<u8>> = vec![None; r];
        let mut ok = true;
        for t in 1..=r.min(k) {
            y[r - t] = Some(x[k - t]);
        }
        for i in 0..r.min(n - k) {
            match y[i] {
                Some(c) if c != x[k + i] => {
                    ok = false;
                    break;
                }
                _ => y[i] = Some(x[k + i]),
            }
        }
        if ok {
            return r;
        }
    }
    n
}

/// Least period via KMP failure function.
fn least_period(w: &[u8]) -> usize {
    let n = w.len();
    if n == 0 {
        return 0;
    }
    let mut fail = vec![0usize; n];
    let mut k = 0usize;
    for i in 1..n {
        while k > 0 && w[i] != w[k] {
            k = fail[k - 1];
        }
        if w[i] == w[k] {
            k += 1;
        }
        fail[i] = k;
    }
    n - fail[n - 1]
}

fn least_period_brute(w: &[u8]) -> usize {
    let n = w.len();
    (1..=n)
        .find(|&p| (0..n - p).all(|i| w[i] == w[i + p]))
        .unwrap_or(n)
}

/// Unbordered words of length n over q letters (Guibas–Odlyzko / Nielsen recurrence).
fn unbordered_count(q: u128, nmax: usize) -> Vec<u128> {
    let mut u = vec![0u128; nmax + 1];
    if nmax >= 1 {
        u[1] = q;
    }
    for n in 2..=nmax {
        u[n] = if n % 2 == 0 {
            q * u[n - 1] - u[n / 2]
        } else {
            q * u[n - 1]
        };
    }
    u
}

/// Proposition B: i.i.d. uniform tail density for order-2 squares at period p.
fn iid_square_tail_density(q: f64, p: usize) -> f64 {
    let th = 1.0 / q;
    let mut s = 0.0;
    for k in 0..p.saturating_sub(1) {
        s += (k as f64 + 1.0) * (1.0 - th) * (1.0 - th) * th.powi(k as i32);
    }
    th * (1.0 - s)
}

fn all_words(q: u8, n: usize) -> Vec<Vec<u8>> {
    let mut out = vec![vec![]];
    for _ in 0..n {
        let mut next = Vec::with_capacity(out.len() * q as usize);
        for w in &out {
            for c in 0..q {
                let mut v = w.clone();
                v.push(c);
                next.push(v);
            }
        }
        out = next;
    }
    out
}

fn run_selftest() {
    let mut words: Vec<Vec<u8>> = Vec::new();
    for n in 1..=12 {
        words.extend(all_words(2, n));
    }
    for n in 1..=8 {
        words.extend(all_words(3, n));
    }
    let mut rng = XorShift64(0x2026_1208_5157_7a11);
    for _ in 0..2000 {
        let n = 1 + rng.gen_range(64);
        let q = 2 + rng.gen_range(15);
        words.push((0..n).map(|_| rng.gen_range(q) as u8).collect());
    }
    let mut tail_checks = 0usize;
    let mut lp_checks = 0usize;
    let mut cft_checks = 0usize;
    for w in &words {
        let qm = w.len();
        let a = tails(w, qm);
        let b = tails_brute(w, qm);
        assert_eq!(a, b, "tail mismatch on {w:?}");
        tail_checks += 1;
        let n = w.len();
        if n >= 2 {
            let p = least_period_brute(w);
            assert_eq!(least_period(w), p, "least period mismatch on {w:?}");
            let mut maxpi = 0usize;
            for k in 1..n {
                let fast = local_period(w, k, n);
                let brute = local_period_brute(w, k);
                assert_eq!(fast, brute, "local period mismatch on {w:?} at {k}");
                assert!(fast <= p, "local period exceeds global period on {w:?}");
                maxpi = maxpi.max(fast);
                lp_checks += 1;
            }
            assert_eq!(maxpi, p, "critical factorisation theorem fails on {w:?}");
            cft_checks += 1;
        }
    }
    // Unbordered recurrence vs enumeration.
    let mut ub_checks = 0usize;
    for (q, nmax) in [(2u8, 14usize), (3, 9)] {
        let rec = unbordered_count(q as u128, nmax);
        for n in 1..=nmax {
            let cnt = all_words(q, n)
                .iter()
                .filter(|w| least_period(w) == n)
                .count() as u128;
            assert_eq!(cnt, rec[n], "unbordered count mismatch q={q} n={n}");
            ub_checks += 1;
        }
    }
    // Proposition B against simulation.
    let mut sim_checks = 0usize;
    let len = 1usize << 24;
    for q in [2usize, 4, 16] {
        let x: Vec<u8> = (0..len).map(|_| rng.gen_range(q) as u8).collect();
        let t = tails(&x, 8);
        // per-period exact membership: recompute per p separately
        for p in 1..=8usize {
            let mut cnt = 0usize;
            let mut j = p;
            while j < len {
                if x[j] != x[j - p] {
                    j += 1;
                    continue;
                }
                let a = j;
                while j < len && x[j] == x[j - p] {
                    j += 1;
                }
                if j - a >= p {
                    cnt += j - a;
                }
            }
            let emp = cnt as f64 / (len - p) as f64;
            let th = iid_square_tail_density(q as f64, p);
            // Conservative SE: membership is clustered in runs; inflate by mean cluster size bound.
            let se = (th * (1.0 - th) / (len as f64)).sqrt() * (2.0 * p as f64 + 2.0).sqrt();
            assert!(
                (emp - th).abs() <= 4.0 * se + 1e-12,
                "Prop B mismatch q={q} p={p}: emp {emp} th {th} se {se}"
            );
            sim_checks += 1;
        }
        drop(t);
    }
    println!(
        "selftest OK: {} words; tail arrays {tail_checks}; local-period cuts {lp_checks}; \
         critical-factorisation words {cft_checks}; unbordered counts {ub_checks}; Prop B cells {sim_checks}; 0 mismatches",
        words.len()
    );
}

// ---------------------------------------------------------------------------
// Corpus census
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Acc {
    n: u64,
    visits_total: u64,
    u1_bytes: u64,
    u1_visits: u64,
    cls_bytes: [u64; NCLS],
    cls_visits: [u64; NCLS],
    /// [rho][qi] U_1 bytes in T(Q, rho)
    t_bytes: [[u64; 13]; NRHO],
    /// [rho][qi][cls]
    t_bytes_cls: [[[u64; NCLS]; 13]; NRHO],
    /// [rho][qi] U_1 visits whose whole word lies in T(Q, rho)
    s_vis: [[u64; 13]; NRHO],
    s_vis_cls: [[[u64; NCLS]; 13]; NRHO],
    /// Same for all visits (not only U_1)
    s_vis_all: [[u64; 13]; NRHO],
    t_bytes_all: [[u64; 13]; NRHO],
    /// local period histogram at U_1 visit cuts, index 1..=PI_CAP+1
    pi_hist: [u64; PI_CAP + 2],
    pi_hist_cls: [[u64; PI_CAP + 2]; NCLS],
    /// maximal U_1 segments: count, bordered, sum len, sum period, by length bucket
    seg_count: u64,
    seg_bordered: u64,
    seg_len_sum: u64,
    seg_per_sum: u64,
    /// visit word length histogram for U_1 visits (1..=16, 17 = more)
    vlen_hist: [u64; 18],
}

impl Default for Acc {
    fn default() -> Self {
        Acc {
            n: 0,
            visits_total: 0,
            u1_bytes: 0,
            u1_visits: 0,
            cls_bytes: [0; NCLS],
            cls_visits: [0; NCLS],
            t_bytes: [[0; 13]; NRHO],
            t_bytes_cls: [[[0; NCLS]; 13]; NRHO],
            s_vis: [[0; 13]; NRHO],
            s_vis_cls: [[[0; NCLS]; 13]; NRHO],
            s_vis_all: [[0; 13]; NRHO],
            t_bytes_all: [[0; 13]; NRHO],
            pi_hist: [0; PI_CAP + 2],
            pi_hist_cls: [[0; PI_CAP + 2]; NCLS],
            seg_count: 0,
            seg_bordered: 0,
            seg_len_sum: 0,
            seg_per_sum: 0,
            vlen_hist: [0; 18],
        }
    }
}

impl Acc {
    fn add(&mut self, o: &Acc) {
        self.n += o.n;
        self.visits_total += o.visits_total;
        self.u1_bytes += o.u1_bytes;
        self.u1_visits += o.u1_visits;
        for c in 0..NCLS {
            self.cls_bytes[c] += o.cls_bytes[c];
            self.cls_visits[c] += o.cls_visits[c];
        }
        for r in 0..NRHO {
            for q in 0..13 {
                self.t_bytes[r][q] += o.t_bytes[r][q];
                self.s_vis[r][q] += o.s_vis[r][q];
                self.s_vis_all[r][q] += o.s_vis_all[r][q];
                self.t_bytes_all[r][q] += o.t_bytes_all[r][q];
                for c in 0..NCLS {
                    self.t_bytes_cls[r][q][c] += o.t_bytes_cls[r][q][c];
                    self.s_vis_cls[r][q][c] += o.s_vis_cls[r][q][c];
                }
            }
        }
        for i in 0..PI_CAP + 2 {
            self.pi_hist[i] += o.pi_hist[i];
            for c in 0..NCLS {
                self.pi_hist_cls[c][i] += o.pi_hist_cls[c][i];
            }
        }
        self.seg_count += o.seg_count;
        self.seg_bordered += o.seg_bordered;
        self.seg_len_sum += o.seg_len_sum;
        self.seg_per_sum += o.seg_per_sum;
        for i in 0..18 {
            self.vlen_hist[i] += o.vlen_hist[i];
        }
    }
}

/// GUID lag statistics: [lag][kind] (pairs, matches); kind 0 = all hex pairs, 1 = excluding the
/// version (index 12) and variant (index 16) digits.
#[derive(Clone, Default)]
struct GuidAcc {
    tokens: u64,
    tokens_u1: u64,
    pairs: Vec<[u64; 2]>,
    matches: Vec<[u64; 2]>,
    digit_hist: [u64; 16],
    version_digit: [u64; 16],
    variant_digit: [u64; 16],
}

impl GuidAcc {
    fn add(&mut self, o: &GuidAcc) {
        self.tokens += o.tokens;
        self.tokens_u1 += o.tokens_u1;
        for l in 0..=GUID_LAGS {
            for k in 0..2 {
                self.pairs[l][k] += o.pairs[l][k];
                self.matches[l][k] += o.matches[l][k];
            }
        }
        for d in 0..16 {
            self.digit_hist[d] += o.digit_hist[d];
            self.version_digit[d] += o.version_digit[d];
            self.variant_digit[d] += o.variant_digit[d];
        }
    }
}

fn hexval(b: u8) -> usize {
    match b {
        b'0'..=b'9' => (b - b'0') as usize,
        b'a'..=b'f' => (b - b'a' + 10) as usize,
        b'A'..=b'F' => (b - b'A' + 10) as usize,
        _ => 99,
    }
}

struct BlockOut {
    real: Acc,
    null: Acc,
    guid: GuidAcc,
    parity_u1_bytes: u64,
    parity_visits: u64,
    parity_u1_visits: u64,
}

fn census_text(
    x: &[u8],
    u1: &[bool],
    cls: &[u8],
    kept_pos: &[usize],
    seg_len: &[usize],
) -> Acc {
    let n = x.len();
    let mut acc = Acc {
        n: n as u64,
        visits_total: kept_pos.len() as u64,
        ..Default::default()
    };
    let t = tails(x, QMAX);
    // byte-level
    for j in 0..n {
        for ri in 0..NRHO {
            let mp = t[ri][j] as usize;
            if mp == 0 {
                continue;
            }
            for (qi, &q) in QS.iter().enumerate() {
                if mp <= q {
                    acc.t_bytes_all[ri][qi] += 1;
                    if u1[j] {
                        acc.t_bytes[ri][qi] += 1;
                        acc.t_bytes_cls[ri][qi][cls[j] as usize] += 1;
                    }
                }
            }
        }
        if u1[j] {
            acc.u1_bytes += 1;
            acc.cls_bytes[cls[j] as usize] += 1;
        }
    }
    // visit-level
    for (vi, &k) in kept_pos.iter().enumerate() {
        let len = seg_len[vi];
        let in_u1 = u1[k];
        let c = cls[k] as usize;
        for ri in 0..NRHO {
            let mut segmax = 0usize;
            for j in k..k + len {
                let mp = t[ri][j] as usize;
                if mp == 0 {
                    segmax = usize::MAX;
                    break;
                }
                segmax = segmax.max(mp);
            }
            if segmax == usize::MAX {
                continue;
            }
            for (qi, &q) in QS.iter().enumerate() {
                if segmax <= q {
                    acc.s_vis_all[ri][qi] += 1;
                    if in_u1 {
                        acc.s_vis[ri][qi] += 1;
                        acc.s_vis_cls[ri][qi][c] += 1;
                    }
                }
            }
        }
        if in_u1 {
            acc.u1_visits += 1;
            acc.cls_visits[c] += 1;
            acc.vlen_hist[len.min(17)] += 1;
            if k >= 1 {
                let pi = local_period(x, k, PI_CAP);
                acc.pi_hist[pi] += 1;
                acc.pi_hist_cls[c][pi] += 1;
            }
        }
    }
    // maximal U_1 segments: bordered rate
    let mut j = 0usize;
    while j < n {
        if !u1[j] {
            j += 1;
            continue;
        }
        let a = j;
        while j < n && u1[j] {
            j += 1;
        }
        let w = &x[a..j];
        let p = least_period(w);
        acc.seg_count += 1;
        acc.seg_len_sum += w.len() as u64;
        acc.seg_per_sum += p as u64;
        if p < w.len() {
            acc.seg_bordered += 1;
        }
    }
    acc
}

fn guid_stats(x: &[u8], u1: &[bool], cls: &[u8]) -> GuidAcc {
    let n = x.len();
    let mut g = GuidAcc { pairs: vec![[0; 2]; GUID_LAGS + 1], matches: vec![[0; 2]; GUID_LAGS + 1], ..Default::default() };
    let mut i = 0usize;
    while i + 36 <= n {
        if cls[i] == SynClass::GuidHex as u8 && is_uuid36(&x[i..]) {
            g.tokens += 1;
            if u1[i..i + 36].iter().all(|&b| b) {
                g.tokens_u1 += 1;
            }
            let digits: Vec<usize> = x[i..i + 36]
                .iter()
                .filter(|&&b| b != b'-')
                .map(|&b| hexval(b))
                .collect();
            debug_assert_eq!(digits.len(), 32);
            for (di, &d) in digits.iter().enumerate() {
                g.digit_hist[d] += 1;
                if di == 12 {
                    g.version_digit[d] += 1;
                }
                if di == 16 {
                    g.variant_digit[d] += 1;
                }
            }
            for lag in 1..=GUID_LAGS.min(31) {
                for b in lag..32 {
                    let a = b - lag;
                    let m = u64::from(digits[a] == digits[b]);
                    g.pairs[lag][0] += 1;
                    g.matches[lag][0] += m;
                    if !matches!(a, 12 | 16) && !matches!(b, 12 | 16) {
                        g.pairs[lag][1] += 1;
                        g.matches[lag][1] += m;
                    }
                }
            }
            i += 36;
            continue;
        }
        i += 1;
    }
    g
}

fn analyze_block(raw: &RawBlock) -> BlockOut {
    let col = BwtColumn::build(&raw.l, &raw.counts, raw.orig_ptr);
    let label = format!("wikidata[{}]", raw.idx);
    let (u1, u1_bytes, text, pos_to_row) = compute_top3_u1_mask(&col);
    let n = col.n;
    let sys = build_induced_system(&col, PROD_TAU);
    assert_induced_theorems(&col, PROD_TAU, &sys, &label);
    let mut row_to_pos = vec![0u32; n];
    for (p, &r) in pos_to_row.iter().enumerate() {
        row_to_pos[r as usize] = p as u32;
    }
    // kept positions with their emitted word length; check they partition the text
    let mut vis: Vec<(usize, usize)> = sys
        .kept
        .iter()
        .enumerate()
        .map(|(a, &r)| (row_to_pos[r as usize] as usize, sys.len_fl[a] as usize))
        .collect();
    vis.sort_unstable();
    assert_eq!(vis[0].0, 0, "{label}: orig_ptr must be a visit start");
    let total: usize = vis.iter().map(|v| v.1).sum();
    assert_eq!(total, n, "{label}: visit words do not partition the text");
    for w in vis.windows(2) {
        assert_eq!(w[0].0 + w[0].1, w[1].0, "{label}: visit words not contiguous");
    }
    let kept_pos: Vec<usize> = vis.iter().map(|v| v.0).collect();
    let seg_len: Vec<usize> = vis.iter().map(|v| v.1).collect();
    let cls = classify_syntax(&text);
    let parity_u1_visits = kept_pos.iter().filter(|&&k| u1[k]).count() as u64;

    let real = census_text(&text, &u1, &cls, &kept_pos, &seg_len);
    // shuffled null: permute U_1 bytes among U_1 positions
    let mut shuf = text.clone();
    let idx: Vec<usize> = (0..n).filter(|&j| u1[j]).collect();
    let mut vals: Vec<u8> = idx.iter().map(|&j| text[j]).collect();
    let mut rng = XorShift64(0x5EED_0000_0000_0001 ^ ((raw.idx as u64 + 1) * 0x9E37_79B9_7F4A_7C15));
    for i in (1..vals.len()).rev() {
        let k = rng.gen_range(i + 1);
        vals.swap(i, k);
    }
    for (t, &j) in idx.iter().enumerate() {
        shuf[j] = vals[t];
    }
    let null = census_text(&shuf, &u1, &cls, &kept_pos, &seg_len);
    let guid = guid_stats(&text, &u1, &cls);
    BlockOut {
        real,
        null,
        guid,
        parity_u1_bytes: u1_bytes as u64,
        parity_visits: kept_pos.len() as u64,
        parity_u1_visits,
    }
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

fn pct(a: u64, b: u64) -> f64 {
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
    let mut f_tail = BufWriter::new(File::create(format!("{out_dir}/tails.tsv")).unwrap());
    writeln!(f_tail, "split\ttext\trho\tQ\tu1_bytes_in_T\tu1_bytes\tu1_bytes_pct\tS_u1_visits\tV_u1\tS_pct\tu1_bpv_cap\tall_bytes_in_T_pct\tS_all_visits\tV_all\tS_all_pct").unwrap();
    let mut f_cls = BufWriter::new(File::create(format!("{out_dir}/tails_by_class.tsv")).unwrap());
    writeln!(f_cls, "split\ttext\trho\tQ\tclass\tclass_u1_bytes\tbytes_in_T\tbytes_pct\tclass_u1_visits\tS_visits\tS_pct").unwrap();
    let mut f_pi = BufWriter::new(File::create(format!("{out_dir}/local_period.tsv")).unwrap());
    writeln!(f_pi, "split\ttext\tclass\tpi\tcuts\tcuts_pct").unwrap();
    let mut f_g = BufWriter::new(File::create(format!("{out_dir}/guid_lag.tsv")).unwrap());
    writeln!(f_g, "split\tlag\tpairs_all\tmatch_rate_all\tpairs_excl_vv\tmatch_rate_excl_vv\tdev_from_1_16").unwrap();
    let mut f_s = BufWriter::new(File::create(format!("{out_dir}/segments_and_parity.tsv")).unwrap());
    writeln!(f_s, "split\ttext\tblocks\tn\tvisits_total\tu1_bytes\tu1_visits\tu1_bpv\tsegments\tbordered\tbordered_pct\tmean_seg_len\tmean_period_over_len\tguid_tokens\tguid_tokens_in_u1").unwrap();
    let mut f_v = BufWriter::new(File::create(format!("{out_dir}/u1_visit_lengths.tsv")).unwrap());
    writeln!(f_v, "split\tlen\tvisits\tpct").unwrap();

    for (name, blocks) in splits {
        eprintln!("census {name}: {} blocks", blocks.len());
        let outs = process(blocks);
        let mut real = Acc::default();
        let mut null = Acc::default();
        let mut guid = GuidAcc { pairs: vec![[0; 2]; GUID_LAGS + 1], matches: vec![[0; 2]; GUID_LAGS + 1], ..Default::default() };
        let (mut pu1, mut pv, mut pv1) = (0u64, 0u64, 0u64);
        for o in &outs {
            real.add(&o.real);
            null.add(&o.null);
            guid.add(&o.guid);
            pu1 += o.parity_u1_bytes;
            pv += o.parity_visits;
            pv1 += o.parity_u1_visits;
        }
        assert_eq!(pu1, real.u1_bytes);
        assert_eq!(pv1, real.u1_visits);
        if name == "heldout" {
            assert_eq!(pu1, 17_720_930, "E1 parity: U_1 bytes");
            assert_eq!(pv, 13_525_480, "E1 parity: total visits");
            assert_eq!(pv1, 8_485_986, "E1 parity: U_1 visits");
            eprintln!("E1 parity OK: U_1 17,720,930 B; visits 13,525,480; U_1 visits 8,485,986");
        }
        for (tname, a) in [("real", &real), ("null", &null)] {
            for ri in 0..NRHO {
                for (qi, &q) in QS.iter().enumerate() {
                    let s = a.s_vis[ri][qi];
                    let cap = a.u1_bytes as f64 / (a.u1_visits - s) as f64;
                    writeln!(
                        f_tail,
                        "{name}\t{tname}\t{}\t{q}\t{}\t{}\t{:.4}\t{s}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{:.4}",
                        RHO_NAMES[ri],
                        a.t_bytes[ri][qi],
                        a.u1_bytes,
                        pct(a.t_bytes[ri][qi], a.u1_bytes),
                        a.u1_visits,
                        pct(s, a.u1_visits),
                        cap,
                        pct(a.t_bytes_all[ri][qi], a.n),
                        a.s_vis_all[ri][qi],
                        a.visits_total,
                        pct(a.s_vis_all[ri][qi], a.visits_total),
                    )
                    .unwrap();
                    for c in 0..NCLS {
                        writeln!(
                            f_cls,
                            "{name}\t{tname}\t{}\t{q}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{:.4}",
                            RHO_NAMES[ri],
                            SYN_NAMES[c],
                            a.cls_bytes[c],
                            a.t_bytes_cls[ri][qi][c],
                            pct(a.t_bytes_cls[ri][qi][c], a.cls_bytes[c]),
                            a.cls_visits[c],
                            a.s_vis_cls[ri][qi][c],
                            pct(a.s_vis_cls[ri][qi][c], a.cls_visits[c]),
                        )
                        .unwrap();
                    }
                }
            }
            let tot: u64 = a.pi_hist.iter().sum();
            for pi in 1..=PI_CAP + 1 {
                writeln!(f_pi, "{name}\t{tname}\tall\t{pi}\t{}\t{:.4}", a.pi_hist[pi], pct(a.pi_hist[pi], tot)).unwrap();
            }
            for c in 0..NCLS {
                let tc: u64 = a.pi_hist_cls[c].iter().sum();
                for pi in 1..=PI_CAP + 1 {
                    writeln!(
                        f_pi,
                        "{name}\t{tname}\t{}\t{pi}\t{}\t{:.4}",
                        SYN_NAMES[c],
                        a.pi_hist_cls[c][pi],
                        pct(a.pi_hist_cls[c][pi], tc)
                    )
                    .unwrap();
                }
            }
            writeln!(
                f_s,
                "{name}\t{tname}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}",
                blocks.len(),
                a.n,
                a.visits_total,
                a.u1_bytes,
                a.u1_visits,
                a.u1_bytes as f64 / a.u1_visits as f64,
                a.seg_count,
                a.seg_bordered,
                pct(a.seg_bordered, a.seg_count),
                a.seg_len_sum as f64 / a.seg_count as f64,
                a.seg_per_sum as f64 / a.seg_len_sum as f64,
                guid.tokens,
                guid.tokens_u1,
            )
            .unwrap();
        }
        let vt: u64 = real.vlen_hist.iter().sum();
        for l in 1..=17 {
            writeln!(f_v, "{name}\t{}\t{}\t{:.4}", if l == 17 { ">16".to_string() } else { l.to_string() }, real.vlen_hist[l], pct(real.vlen_hist[l], vt)).unwrap();
        }
        for lag in 1..=GUID_LAGS.min(31) {
            let r0 = guid.matches[lag][0] as f64 / guid.pairs[lag][0].max(1) as f64;
            let r1 = guid.matches[lag][1] as f64 / guid.pairs[lag][1].max(1) as f64;
            writeln!(
                f_g,
                "{name}\t{lag}\t{}\t{:.6}\t{}\t{:.6}\t{:+.6}",
                guid.pairs[lag][0],
                r0,
                guid.pairs[lag][1],
                r1,
                r1 - 1.0 / 16.0
            )
            .unwrap();
        }
        let dtot: u64 = guid.digit_hist.iter().sum();
        writeln!(f_g, "# {name} digit histogram (all 32 digits): {:?} total {dtot}", guid.digit_hist).unwrap();
        writeln!(f_g, "# {name} version digit (index 12): {:?}", guid.version_digit).unwrap();
        writeln!(f_g, "# {name} variant digit (index 16): {:?}", guid.variant_digit).unwrap();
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

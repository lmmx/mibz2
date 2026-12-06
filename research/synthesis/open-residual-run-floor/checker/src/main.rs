//! Checker & exact census for `grothendieckian-synthesis--open-residual-run-floor`.
//!
//! Verifies all induced-system theorems on OpenCells's kept set S_tau = {r : run_width(r) <= tau} U {orig_ptr}
//! and runs the exact run-floor, tau-sweep, induced-band, and U_1 syntactic anatomy census across
//! held-out Wikidata (116 blocks), train Wikidata (117 blocks), and dense non-Open corpora
//! (docs_md 13, src_rs 10, repo_json 11). Pure exact counts; zero timing.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{bwt, mtf, Kernels};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

const TRAIN_SPLIT_WIKIDATA: usize = 117;
const PROD_TAU: usize = 16;
const TAUS: &[usize] = &[1, 2, 4, 8, 16, 32, 64, 128, 256];
const LCP_THRESHOLDS: &[u32] = &[6, 8, 12, 16];

const EXPECTED_SHA_DOCS: &str = "ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a";
const EXPECTED_SHA_SRC: &str = "dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b";
const EXPECTED_SHA_JSON: &str = "d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657";
const EXPECTED_SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";

// ---------------------------------------------------------------------------
// Minimal pure-Rust SHA-256 (FIPS 180-4) for corpus pin verification
// ---------------------------------------------------------------------------

fn sha256_hex(data: &[u8]) -> String {
    const K_FIPS: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.as_chunks::<64>().0 {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K_FIPS[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

// ---------------------------------------------------------------------------
// Exact BWT & OpenCells kept-set model
// ---------------------------------------------------------------------------

struct RawBlock {
    idx: usize,
    orig_ptr: usize,
    l: Vec<u8>,
    counts: [u32; 256],
    r_orig: usize,
    open_admitted: bool,
}

fn load_blocks(path: &str, expected_sha: &str) -> Vec<RawBlock> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let got = sha256_hex(&data);
    assert_eq!(
        got, expected_sha,
        "{path}: SHA-256 mismatch: got {got}, expected {expected_sha}"
    );
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut all = Vec::new();
    let mut raw_idx = 0usize;
    while let Event::Block { symbols: b, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan bz2")
    {
        mtf::mtf(&b, &mut ll, &mut counts, kernels).expect("mtf");
        let n = ll.len();
        let orig_ptr = b.orig_ptr as usize;
        syms = b.syms;
        let idx = raw_idx;
        raw_idx += 1;
        if n < 1024 {
            continue;
        }
        let mut r_orig = 1usize;
        for i in 1..n {
            if ll[i] != ll[i - 1] {
                r_orig += 1;
            }
        }
        let open_admitted = r_orig * 64 >= n && r_orig * 100 < 21 * n;
        all.push(RawBlock {
            idx,
            orig_ptr,
            l: ll.clone(),
            counts,
            r_orig,
            open_admitted,
        });
    }
    all
}

struct BwtColumn {
    n: usize,
    orig_ptr: usize,
    l: Vec<u8>,
    f: Vec<u8>,
    fl: Vec<u32>,
    lf: Vec<u32>,
    /// Maximal L-runs: `(start, width, byte)`
    runs: Vec<(usize, usize, u8)>,
    /// Per row: run id and run width
    row_run_id: Vec<u32>,
    row_run_width: Vec<u32>,
    /// Number of FL cycles
    num_cycles: usize,
    /// Exact cyclic LCP (Kasai)
    lcp: Vec<u32>,
}

impl BwtColumn {
    fn from_l(l: &[u8], orig_ptr: usize) -> Self {
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        Self::build(l, &counts, orig_ptr)
    }

    fn build(l: &[u8], counts: &[u32; 256], orig_ptr: usize) -> Self {
        let n = l.len();
        let mut starts = [0usize; 256];
        let mut acc = 0usize;
        let mut f = vec![0u8; n];
        for c in 0..256 {
            let cnt = counts[c] as usize;
            starts[c] = acc;
            f[acc..acc + cnt].fill(c as u8);
            acc += cnt;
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

        // Maximal L-runs
        let mut runs = Vec::new();
        let mut row_run_id = vec![0u32; n];
        let mut row_run_width = vec![0u32; n];
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let rid = runs.len() as u32;
            let w = (j - i) as u32;
            runs.push((i, j - i, b));
            row_run_id[i..j].fill(rid);
            row_run_width[i..j].fill(w);
            i = j;
        }

        // Cycle decomposition along FL
        let mut cycle_id = vec![u32::MAX; n];
        let mut cycle_pos = vec![0u32; n];
        let mut cycle_len = Vec::new();
        let mut cycle_start = Vec::new();
        let mut cyc_text = Vec::with_capacity(n);
        let mut cid = 0u32;
        for r0 in 0..n {
            if cycle_id[r0] != u32::MAX {
                continue;
            }
            let cstart = cyc_text.len();
            let mut r = r0;
            let mut p = 0u32;
            loop {
                cycle_id[r] = cid;
                cycle_pos[r] = p;
                cyc_text.push(f[r]);
                r = fl[r] as usize;
                p += 1;
                if r == r0 {
                    break;
                }
            }
            cycle_start.push(cstart);
            cycle_len.push(p);
            cid += 1;
        }
        let num_cycles = cid as usize;

        // O(n) Kasai cyclic LCP
        let mut lcp = vec![0u32; n];
        let mut visited = vec![false; n];
        for r0 in 0..n {
            if visited[r0] {
                continue;
            }
            let mut r = r0;
            let mut h = 0usize;
            loop {
                visited[r] = true;
                if r == 0 {
                    h = 0;
                } else {
                    let a = r - 1;
                    let b = r;
                    let ca = cycle_id[a] as usize;
                    let cb = cycle_id[b] as usize;
                    let sa = cycle_start[ca];
                    let sb = cycle_start[cb];
                    let la = cycle_len[ca] as usize;
                    let lb = cycle_len[cb] as usize;
                    let pa = cycle_pos[a] as usize;
                    let pb = cycle_pos[b] as usize;
                    while h < n {
                        let ba = cyc_text[sa + (pa + h) % la];
                        let bb = cyc_text[sb + (pb + h) % lb];
                        if ba != bb {
                            break;
                        }
                        h += 1;
                    }
                    lcp[r] = h as u32;
                    h = h.saturating_sub(1);
                }
                r = fl[r] as usize;
                if r == r0 {
                    break;
                }
            }
        }

        Self {
            n,
            orig_ptr,
            l: l.to_vec(),
            f,
            fl,
            lf,
            runs,
            row_run_id,
            row_run_width,
            num_cycles,
            lcp,
        }
    }

    fn find_top_3gram_interval(&self) -> (usize, usize) {
        let n = self.n;
        let mut best = (0usize, 0usize);
        let mut best_len = 0usize;
        let mut prev: Option<[u8; 3]> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                let b0 = self.f[x];
                let y1 = self.fl[x] as usize;
                let b1 = self.f[y1];
                let y2 = self.fl[y1] as usize;
                let b2 = self.f[y2];
                Some([b0, b1, b2])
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
}

// ---------------------------------------------------------------------------
// Induced system (S_tau, g_tau = P_tau o LF_v) exact analyzer
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct InducedSystem {
    /// Kept rows `s_0 < s_1 < ... < s_{m-1}`
    kept: Vec<u32>,
    /// Row -> rank in `kept`, or `u32::MAX` if absorbed
    row_to_kept: Vec<u32>,
    /// Number of thick strips H(tau) (counting split around orig_ptr as 2, matching src/open.rs)
    h_thick: usize,
    /// Number of thin L-runs (width <= tau)
    r_thin_runs: usize,
    /// Number of runs in the restricted column L|_S
    r_l_kept: usize,
    /// Exact open-path bundle count B_P(tau)
    b_p_bundles: usize,
    /// Dual FL induced permutation g_fl[a] = rank in S of first hit along FL after leaving s_a
    g_fl: Vec<u32>,
    /// Step length (bytes emitted) of FL excursion leaving s_a
    len_fl: Vec<u32>,
    /// Word-labelled band count of g_lf (== b_word_fl by Theorem 2B!)
    b_word_lf: usize,
    b_word_fl: usize,
    /// Unlabelled slope-+1 permutation band count of g_lf (== b_perm_fl)
    b_perm_lf: usize,
    b_perm_fl: usize,
    /// Per kept index `a in 0..m`: whether `a` starts a word-labelled band of g_fl
    fl_word_band_start: Vec<bool>,
    /// Per kept index `a in 0..m`: whether `a` starts an unlabelled slope-+1 band of g_fl
    fl_perm_band_start: Vec<bool>,
    /// Per kept index `a in 0..m`: whether `a` starts a word-labelled band of g_lf
    lf_word_band_start: Vec<bool>,
    /// Uncovered rows (cycles disjoint from S_tau)
    uncovered_rows: usize,
}

/// Computes exact induced system `(S_tau, g_tau)` in O(n) time without hashing!
/// Uses direct `L`-run and `LF`/`FL` path comparison for exact word equality between adjacent rows.
fn build_induced_system(col: &BwtColumn, tau: usize) -> InducedSystem {
    let n = col.n;
    let p = col.orig_ptr;
    let mut kept = Vec::new();
    let mut row_to_kept = vec![u32::MAX; n];
    let mut h_thick = 0usize;
    let mut r_thin_runs = 0usize;

    for &(pos, width, _) in &col.runs {
        let end = pos + width;
        if width > tau && (pos..end).contains(&p) {
            if pos < p {
                h_thick += 1;
            }
            let idx = kept.len() as u32;
            kept.push(p as u32);
            row_to_kept[p] = idx;
            if p + 1 < end {
                h_thick += 1;
            }
        } else if width <= tau {
            r_thin_runs += 1;
            for r in pos..end {
                let idx = kept.len() as u32;
                kept.push(r as u32);
                row_to_kept[r] = idx;
            }
        } else {
            h_thick += 1;
        }
    }

    let m = kept.len();
    debug_assert!(m >= 1);

    // Runs in L|_S
    let mut r_l_kept = 1usize;
    for a in 1..m {
        if col.l[kept[a] as usize] != col.l[kept[a - 1] as usize] {
            r_l_kept += 1;
        }
    }

    // Compute exact g_lf, len_lf, g_fl, len_fl in O(n) by walking each cycle that meets S_tau.
    let mut g_lf = vec![0u32; m];
    let mut len_lf = vec![0u32; m];
    let mut g_fl = vec![0u32; m];
    let mut len_fl = vec![0u32; m];
    let mut covered_rows = 0usize;

    // Also compute exact open-path map P_tau on entrances E = {LF[s] : s in S_tau}
    // Wait: we can compute P_tau's exact destination `p_dst[e]` and path length `p_len[e]`
    // while walking each excursion!
    let mut is_entrance = vec![false; n];
    let mut entrances: Vec<u32> = Vec::with_capacity(m);
    for &s in &kept {
        let e = col.lf[s as usize];
        is_entrance[e as usize] = true;
        entrances.push(e);
    }
    entrances.sort_unstable();
    let mut row_to_ent = vec![u32::MAX; n];
    for (ei, &e) in entrances.iter().enumerate() {
        row_to_ent[e as usize] = ei as u32;
    }
    let mut p_dst = vec![0u32; m];
    let mut p_len = vec![0u32; m];

    for a in 0..m {
        // Walk forward along FL from s_a until next kept row (gives g_fl[a], len_fl[a],
        // and simultaneously gives the inverse LF edge entering s_a!)
        let s_a = kept[a] as usize;
        let mut r = col.fl[s_a] as usize;
        let mut steps = 1u32;
        while row_to_kept[r] == u32::MAX {
            r = col.fl[r] as usize;
            steps += 1;
        }
        let b = row_to_kept[r] as usize;
        g_fl[a] = b as u32;
        len_fl[a] = steps;
        g_lf[b] = a as u32;
        len_lf[b] = steps;
        covered_rows += steps as usize;

        // Open path from entrance LF[s_b] goes backward along LF for (steps - 1) absorbed steps to s_a!
        let ent_row = col.lf[kept[b] as usize] as usize;
        let ei = row_to_ent[ent_row] as usize;
        p_dst[ei] = a as u32;
        p_len[ei] = steps - 1;
    }

    // Exact open-path bundle count B_P(tau):
    // Adjacent entrances e_{k-1}, e_k share an open-path bundle iff:
    //   p_dst[k] == p_dst[k-1] + 1 AND p_len[k] == p_len[k-1]
    //   AND every absorbed byte along their open LF paths matches!
    // NOTE: Because every absorbed row traversed is inside an absorbed strip, if p_len == 0
    // (both entrances are already in S_tau!), their open-path words are BOTH empty -> they merge
    // whenever p_dst[k] == p_dst[k-1] + 1!
    // When p_len > 0, check exact byte equality along their LF open paths!
    let lf_words_equal = |mut r1: usize, mut r2: usize, len: u32| -> bool {
        for _ in 0..len {
            if col.l[r1] != col.l[r2] {
                return false;
            }
            r1 = col.lf[r1] as usize;
            r2 = col.lf[r2] as usize;
        }
        true
    };
    let fl_words_equal = |mut r1: usize, mut r2: usize, len: u32| -> bool {
        for _ in 0..len {
            if col.f[r1] != col.f[r2] {
                return false;
            }
            r1 = col.fl[r1] as usize;
            r2 = col.fl[r2] as usize;
        }
        true
    };

    let mut b_p_bundles = 1usize;
    for ei in 1..m {
        let same = p_dst[ei] == p_dst[ei - 1] + 1
            && p_len[ei] == p_len[ei - 1]
            && lf_words_equal(
                entrances[ei - 1] as usize,
                entrances[ei] as usize,
                p_len[ei],
            );
        if !same {
            b_p_bundles += 1;
        }
    }

    // Exact bands of g_lf and g_fl:
    // Notice: if `g_fl[a] == g_fl[a-1] + 1` and `len_fl[a] == len_fl[a-1]`, we check `fl_words_equal`
    // (or fast LCP check `col.lcp` when `kept[a] == kept[a-1] + 1`, wait: `kept[a]` may skip an absorbed
    // thick run, so checking `fl_words_equal` directly when `g_fl[a] == g_fl[a-1] + 1 && len_fl[a] == len_fl[a-1]`
    // is 100% exact AND ultra-fast because for any two adjacent rows whose `L`-bytes / `F`-bytes match
    // at slope +1, we only check when BOTH destination AND length match!).
    let mut b_perm_lf = 1usize;
    let mut b_word_lf = 1usize;
    let mut lf_word_band_start = vec![false; m];
    lf_word_band_start[0] = true;
    for a in 1..m {
        let same_perm = g_lf[a] == g_lf[a - 1] + 1;
        if !same_perm {
            b_perm_lf += 1;
            b_word_lf += 1;
            lf_word_band_start[a] = true;
        } else {
            let same_word = len_lf[a] == len_lf[a - 1]
                && lf_words_equal(kept[a - 1] as usize, kept[a] as usize, len_lf[a]);
            if !same_word {
                b_word_lf += 1;
                lf_word_band_start[a] = true;
            }
        }
    }

    let mut b_perm_fl = 1usize;
    let mut b_word_fl = 1usize;
    let mut fl_word_band_start = vec![false; m];
    let mut fl_perm_band_start = vec![false; m];
    fl_word_band_start[0] = true;
    fl_perm_band_start[0] = true;
    for a in 1..m {
        let same_perm = g_fl[a] == g_fl[a - 1] + 1;
        if !same_perm {
            b_perm_fl += 1;
            b_word_fl += 1;
            fl_perm_band_start[a] = true;
            fl_word_band_start[a] = true;
        } else {
            let same_word = len_fl[a] == len_fl[a - 1]
                && fl_words_equal(kept[a - 1] as usize, kept[a] as usize, len_fl[a]);
            if !same_word {
                b_word_fl += 1;
                fl_word_band_start[a] = true;
            }
        }
    }

    InducedSystem {
        kept,
        row_to_kept,
        h_thick,
        r_thin_runs,
        r_l_kept,
        b_p_bundles,
        g_fl,
        len_fl,
        b_word_lf,
        b_word_fl,
        b_perm_lf,
        b_perm_fl,
        fl_word_band_start,
        fl_perm_band_start,
        lf_word_band_start,
        uncovered_rows: n - covered_rows,
    }
}

/// Verifies all proved theorems (Theorems 1, 2A, 2B) on `sys` for column `col` at threshold `tau`.
fn assert_induced_theorems(col: &BwtColumn, tau: usize, sys: &InducedSystem, label: &str) {
    // Theorem 1: exact kept-set cardinality identity
    let thin_rows: usize = col
        .runs
        .iter()
        .filter(|&&(_, w, _)| w <= tau)
        .map(|&(_, w, _)| w)
        .sum();
    let orig_in_thick = usize::from(col.row_run_width[col.orig_ptr] as usize > tau);
    assert_eq!(
        sys.kept.len(),
        thin_rows + orig_in_thick,
        "{label} tau={tau}: Theorem 1 kept size mismatch"
    );

    // Theorem 2A: exact open-path bundle bound B_P(tau) <= 3*H(tau) + 1 (when all cycles meet S_tau)
    if sys.uncovered_rows == 0 {
        let bound_bp = 3 * sys.h_thick + 1;
        assert!(
            sys.b_p_bundles <= bound_bp,
            "{label} tau={tau}: Theorem 2A B_P={} > 3*H+1={bound_bp} (H={})",
            sys.b_p_bundles,
            sys.h_thick,
        );
    }

    // Theorem 2B: exact LF/FL duality and band sandwich
    // r(L|_S) <= b_word_lf == b_word_fl <= r(L|_S) + B_P(tau) - 1
    assert_eq!(
        sys.b_word_lf, sys.b_word_fl,
        "{label} tau={tau}: Theorem 2B word-band LF/FL duality violated: {} != {}",
        sys.b_word_lf, sys.b_word_fl
    );
    assert_eq!(
        sys.b_perm_lf, sys.b_perm_fl,
        "{label} tau={tau}: Theorem 2B perm-band LF/FL duality violated: {} != {}",
        sys.b_perm_lf, sys.b_perm_fl
    );
    assert!(
        sys.b_word_lf >= sys.r_l_kept,
        "{label} tau={tau}: Theorem 2B lower bound violated: b_word={} < r(L|_S)={}",
        sys.b_word_lf,
        sys.r_l_kept
    );
    assert!(
        sys.b_word_lf < sys.r_l_kept + sys.b_p_bundles,
        "{label} tau={tau}: Theorem 2B upper bound violated: b_word={} > r(L|_S)+B_P-1={}",
        sys.b_word_lf,
        sys.r_l_kept + sys.b_p_bundles - 1
    );
}

// ---------------------------------------------------------------------------
// E0 Synthetic Exhaustive Checker
// ---------------------------------------------------------------------------

fn naive_bwt_from_text(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for d in 0..n {
            let ca = text[(a + d) % n];
            let cb = text[(b + d) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (i, &p) in rots.iter().enumerate() {
        if p == 0 {
            orig_ptr = i;
        }
        l.push(text[(p + n - 1) % n]);
    }
    (l, orig_ptr)
}

struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn gen_range(&mut self, bound: usize) -> usize {
        (self.next() as usize) % bound
    }
}

fn decode_via_induced(col: &BwtColumn, sys: &InducedSystem) -> Vec<u8> {
    let mut out = Vec::with_capacity(col.n);
    let start_a = sys.row_to_kept[col.orig_ptr] as usize;
    let mut a = start_a;
    while out.len() < col.n {
        let mut r = sys.kept[a] as usize;
        let steps = sys.len_fl[a] as usize;
        for _ in 0..steps {
            if out.len() < col.n {
                out.push(col.f[r]);
            }
            r = col.fl[r] as usize;
        }
        a = sys.g_fl[a] as usize;
    }
    out
}

fn run_selftest() {
    let mut rng = XorShift64(0x2026_1206_cafe_babe);
    let mut cols_checked = 0usize;
    let mut theorem_checks = 0usize;
    let mut decode_checks = 0usize;

    let mut suite: Vec<(String, Vec<u8>, usize, bool)> = Vec::new();
    // 1. Random primitive & non-primitive texts over alphabet sizes 2, 3, 4 (n = 8..120)
    for trial in 0..140 {
        let alpha = [2usize, 3, 4][trial % 3];
        let n = 8 + rng.gen_range(113);
        let mut text = vec![0u8; n];
        for b in &mut text {
            *b = b'a' + rng.gen_range(alpha) as u8;
        }
        let (l, orig) = naive_bwt_from_text(&text);
        suite.push((format!("rand_a{alpha}_n{n}_{trial}"), l, orig, true));
    }
    // 2. Explicit periodic texts u^q
    for (pat, q) in [
        (&b"ab"[..], 6),
        (&b"aab"[..], 5),
        (&b"abac"[..], 4),
        (&b"abcba"[..], 3),
        (&b"aaaa"[..], 4),
    ] {
        let mut text = Vec::new();
        for _ in 0..q {
            text.extend_from_slice(pat);
        }
        let (l, orig) = naive_bwt_from_text(&text);
        suite.push((format!("periodic_{}_{q}", pat.len()), l, orig, true));
    }
    // 3. Arbitrary multi-cycle eBWT columns L directly
    for trial in 0..80 {
        let alpha = [2usize, 3, 4][trial % 3];
        let n = 10 + rng.gen_range(60);
        let mut l = vec![0u8; n];
        for b in &mut l {
            *b = b'a' + rng.gen_range(alpha) as u8;
        }
        let orig = rng.gen_range(n);
        suite.push((format!("ebwt_a{alpha}_n{n}_{trial}"), l, orig, false));
    }

    for (label, l, orig, check_walk) in &suite {
        let col = BwtColumn::from_l(l, *orig);
        cols_checked += 1;

        let mut want = Vec::new();
        if *check_walk {
            let mut counts = [0u32; 256];
            for &b in l {
                counts[b as usize] += 1;
            }
            let mut tv = bwt::TVector::default();
            bwt::build(l, &counts, &mut tv);
            bwt::walk(&tv, *orig as u32, &mut want);
        }

        for &tau in &[1usize, 2, 4, 8, 16] {
            let sys = build_induced_system(&col, tau);
            assert_induced_theorems(&col, tau, &sys, label);
            theorem_checks += 1;
            if *check_walk {
                let got = decode_via_induced(&col, &sys);
                assert_eq!(
                    got, want,
                    "{label} tau={tau}: induced decode != mibz2::bwt::walk"
                );
                decode_checks += 1;
            }
        }
    }

    println!(
        "E0 SELFTEST PASS: {cols_checked} columns, {theorem_checks} (col,tau) theorem checks (Theorems 1/2A/2B), {decode_checks} byte-exact walk checks, 0 mismatches"
    );
}

// ---------------------------------------------------------------------------
// Exact U_1 mask (top_3gram 1-use return words, matching open-selective-contraction)
// and deterministic syntactic anatomy classifier
// ---------------------------------------------------------------------------

/// Marks every decoded byte position `p in 0..n` belonging to a 1-use return word of
/// `A = I(top_3gram) U {orig_ptr}` (exact match to `open-selective-contraction`).
/// Returns `(u1_mask_by_pos, u1_bytes, text_in_order, pos_to_row)`.
fn compute_top3_u1_mask(col: &BwtColumn) -> (Vec<bool>, usize, Vec<u8>, Vec<u32>) {
    let n = col.n;
    assert_eq!(col.num_cycles, 1, "expected single-cycle real block");
    let (lo, hi) = col.find_top_3gram_interval();

    // Build decoded text in exact forward order starting at orig_ptr
    let mut text = Vec::with_capacity(n);
    let mut pos_to_row = Vec::with_capacity(n);
    let mut r = col.orig_ptr;
    for _ in 0..n {
        text.push(col.f[r]);
        pos_to_row.push(r as u32);
        r = col.fl[r] as usize;
    }

    // Mark anchor positions in decoded text order
    let mut anchor_pos = Vec::new();
    for (p, &row) in pos_to_row.iter().enumerate() {
        let ru = row as usize;
        if (ru >= lo && ru < hi) || ru == col.orig_ptr {
            anchor_pos.push(p);
        }
    }
    debug_assert_eq!(anchor_pos[0], 0);

    // Count exact frequencies of return words on text[anchor_pos[j]..anchor_pos[j+1]]
    let mut counts: HashMap<&[u8], usize> = HashMap::with_capacity(anchor_pos.len());
    let na = anchor_pos.len();
    for j in 0..na {
        let s = anchor_pos[j];
        let e = if j + 1 < na { anchor_pos[j + 1] } else { n };
        *counts.entry(&text[s..e]).or_insert(0) += 1;
    }

    let mut u1_mask = vec![false; n];
    let mut u1_bytes = 0usize;
    for j in 0..na {
        let s = anchor_pos[j];
        let e = if j + 1 < na { anchor_pos[j + 1] } else { n };
        if counts[&text[s..e]] == 1 {
            u1_mask[s..e].fill(true);
            u1_bytes += e - s;
        }
    }

    (u1_mask, u1_bytes, text, pos_to_row)
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SynClass {
    GuidHex = 0,
    EntityId = 1,
    NumericTime = 2,
    NonAsciiUtf8 = 3,
    AsciiText = 4,
    JsonPunct = 5,
}

const SYN_NAMES: [&str; 6] = [
    "guid_hex",
    "entity_id",
    "numeric_time",
    "non_ascii_utf8",
    "ascii_text",
    "json_punct",
];

fn is_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn is_uuid36(s: &[u8]) -> bool {
    if s.len() < 36 {
        return false;
    }
    for (i, &b) in s[..36].iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !is_hex(b) {
            return false;
        }
    }
    true
}

/// Deterministic, mutually exclusive syntactic byte classification of a decoded JSON/Wikidata block.
fn classify_syntax(text: &[u8]) -> Vec<u8> {
    let n = text.len();
    let mut cls = vec![SynClass::AsciiText as u8; n];

    // Pass 1: JSON punctuation & non-ASCII UTF-8 defaults
    for i in 0..n {
        let b = text[i];
        if b >= 0x80 {
            cls[i] = SynClass::NonAsciiUtf8 as u8;
        } else if matches!(
            b,
            b'"' | b':' | b',' | b'{' | b'}' | b'[' | b']' | b' ' | b'\n' | b'\r' | b'\t'
        ) {
            cls[i] = SynClass::JsonPunct as u8;
        }
    }

    // Pass 2: `\uXXXX` JSON unicode escapes -> NonAsciiUtf8
    let mut i = 0usize;
    while i + 6 <= n {
        if text[i] == b'\\'
            && text[i + 1] == b'u'
            && is_hex(text[i + 2])
            && is_hex(text[i + 3])
            && is_hex(text[i + 4])
            && is_hex(text[i + 5])
        {
            cls[i..i + 6].fill(SynClass::NonAsciiUtf8 as u8);
            i += 6;
            continue;
        }
        i += 1;
    }

    // Pass 3: UUID/GUID spans (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` and preceding `Q\d+$` prefix)
    i = 0;
    while i + 36 <= n {
        if is_uuid36(&text[i..]) {
            let mut start = i;
            // Include optional Wikidata statement GUID prefix `Q12345$` / `P123$`
            if start >= 3 && text[start - 1] == b'$' {
                let mut k = start - 1;
                while k > 0 && text[k - 1].is_ascii_digit() {
                    k -= 1;
                }
                if k > 0 && matches!(text[k - 1], b'Q' | b'P' | b'L' | b'q' | b'p' | b'l') {
                    start = k - 1;
                }
            }
            cls[start..i + 36].fill(SynClass::GuidHex as u8);
            i += 36;
            continue;
        }
        i += 1;
    }

    // Pass 4: Standalone Wikidata entity/property IDs (`Q\d+`, `P\d+`, `L\d+` bounded by delimiters)
    i = 0;
    while i < n {
        if cls[i] != SynClass::GuidHex as u8 && matches!(text[i], b'Q' | b'P' | b'L') {
            let prev_ok =
                i == 0 || matches!(text[i - 1], b'"' | b'/' | b'-' | b',' | b':' | b'[' | b' ');
            if prev_ok && i + 1 < n && text[i + 1].is_ascii_digit() {
                let mut j = i + 1;
                while j < n && text[j].is_ascii_digit() {
                    j += 1;
                }
                let next_ok = j == n
                    || matches!(
                        text[j],
                        b'"' | b'-' | b',' | b'}' | b']' | b':' | b' ' | b'/'
                    );
                if next_ok {
                    let mut all_unclaimed = true;
                    for &c in &cls[i..j] {
                        if c == SynClass::GuidHex as u8 {
                            all_unclaimed = false;
                            break;
                        }
                    }
                    if all_unclaimed {
                        cls[i..j].fill(SynClass::EntityId as u8);
                        i = j;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    // Pass 5: Numeric / coordinate / ISO-8601 timestamp tokens (digits + `+-.TZ:` inside numeric spans)
    i = 0;
    while i < n {
        if cls[i] == SynClass::AsciiText as u8
            && (text[i].is_ascii_digit() || matches!(text[i], b'+' | b'-'))
        {
            // Check if this starts a numeric/timestamp token bounded by JSON delimiters
            let prev_ok = i == 0 || matches!(text[i - 1], b'"' | b':' | b',' | b'[' | b' ');
            if prev_ok {
                let mut j = i;
                let mut digits = 0usize;
                while j < n
                    && (text[j].is_ascii_digit()
                        || matches!(
                            text[j],
                            b'+' | b'-' | b'.' | b':' | b'T' | b'Z' | b'e' | b'E'
                        ))
                {
                    if text[j].is_ascii_digit() {
                        digits += 1;
                    }
                    j += 1;
                }
                let next_ok = j == n || matches!(text[j], b'"' | b',' | b'}' | b']' | b' ' | b'\n');
                if digits >= 1 && next_ok {
                    for slot in &mut cls[i..j] {
                        if *slot == SynClass::AsciiText as u8 || *slot == SynClass::JsonPunct as u8
                        {
                            *slot = SynClass::NumericTime as u8;
                        }
                    }
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }

    cls
}

// ---------------------------------------------------------------------------
// Region / anatomy accumulators
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct RegionAcc {
    bytes: u64,
    visits: u64,
    /// Distinct thin L-runs (width <= 16) intersecting this region
    thin_runs_hit: u64,
    /// Distinct L-runs of ANY width intersecting this region
    all_runs_hit: u64,
    /// Visits partitioned by L-run width: w==1, w==2, w in 3..=4, w in 5..=8, w in 9..=16, w>16
    w1: u64,
    w2: u64,
    w3_4: u64,
    w5_8: u64,
    w9_16: u64,
    w_gt16: u64,
    /// Visits whose FL excursion emits only 1 byte (next text byte is also in S_16)
    one_byte_vis: u64,
    /// Number of kept rows in this region that start a word-labelled / perm band of g_fl
    fl_word_bands: u64,
    fl_perm_bands: u64,
    lf_word_bands: u64,
    /// Sum of max(LCP[r], LCP[r+1]) over visits in this region
    sum_max_lcp: u64,
}

impl RegionAcc {
    fn merge(&mut self, o: &RegionAcc) {
        self.bytes += o.bytes;
        self.visits += o.visits;
        self.thin_runs_hit += o.thin_runs_hit;
        self.all_runs_hit += o.all_runs_hit;
        self.w1 += o.w1;
        self.w2 += o.w2;
        self.w3_4 += o.w3_4;
        self.w5_8 += o.w5_8;
        self.w9_16 += o.w9_16;
        self.w_gt16 += o.w_gt16;
        self.one_byte_vis += o.one_byte_vis;
        self.fl_word_bands += o.fl_word_bands;
        self.fl_perm_bands += o.fl_perm_bands;
        self.lf_word_bands += o.lf_word_bands;
        self.sum_max_lcp += o.sum_max_lcp;
    }

    fn record_visit(&mut self, col: &BwtColumn, sys: &InducedSystem, a: usize, row: usize) {
        self.visits += 1;
        let w = col.row_run_width[row] as usize;
        match w {
            1 => self.w1 += 1,
            2 => self.w2 += 1,
            3..=4 => self.w3_4 += 1,
            5..=8 => self.w5_8 += 1,
            9..=16 => self.w9_16 += 1,
            _ => self.w_gt16 += 1,
        }
        if sys.len_fl[a] == 1 {
            self.one_byte_vis += 1;
        }
        if sys.fl_word_band_start[a] {
            self.fl_word_bands += 1;
        }
        if sys.fl_perm_band_start[a] {
            self.fl_perm_bands += 1;
        }
        if sys.lf_word_band_start[a] {
            self.lf_word_bands += 1;
        }
        let l1 = col.lcp[row];
        let l2 = if row + 1 < col.n { col.lcp[row + 1] } else { 0 };
        self.sum_max_lcp += u64::from(l1.max(l2));
    }
}

#[derive(Default, Clone, Copy)]
struct TauRowAcc {
    n: u64,
    r_orig: u64,
    kept_total: u64,
    kept_u1: u64,
    kept_reused: u64,
    h_thick: u64,
    r_thin_runs: u64,
    r_l_kept: u64,
    b_p_bundles: u64,
    b_word: u64,
    b_perm: u64,
    one_byte_vis_u1: u64,
}

impl TauRowAcc {
    fn merge(&mut self, o: &TauRowAcc) {
        self.n += o.n;
        self.r_orig += o.r_orig;
        self.kept_total += o.kept_total;
        self.kept_u1 += o.kept_u1;
        self.kept_reused += o.kept_reused;
        self.h_thick += o.h_thick;
        self.r_thin_runs += o.r_thin_runs;
        self.r_l_kept += o.r_l_kept;
        self.b_p_bundles += o.b_p_bundles;
        self.b_word += o.b_word;
        self.b_perm += o.b_perm;
        self.one_byte_vis_u1 += o.one_byte_vis_u1;
    }
}

struct BlockSummary {
    block_idx: usize,
    n: usize,
    r_orig: usize,
    u1_bytes: usize,
    total_reg: RegionAcc,
    u1_reg: RegionAcc,
    reused_reg: RegionAcc,
    lcp_regs: [RegionAcc; 4],
    syn_u1: [RegionAcc; 6],
    tau_rows: Vec<TauRowAcc>,
}

fn eval_region_from_row_mask(
    col: &BwtColumn,
    sys: &InducedSystem,
    row_in_reg: &[bool],
) -> RegionAcc {
    let mut acc = RegionAcc::default();
    let mut seen_thin = vec![false; col.runs.len()];
    let mut seen_all = vec![false; col.runs.len()];
    for row in 0..col.n {
        if !row_in_reg[row] {
            continue;
        }
        acc.bytes += 1;
        let rid = col.row_run_id[row] as usize;
        if !seen_all[rid] {
            seen_all[rid] = true;
            acc.all_runs_hit += 1;
        }
        let a = sys.row_to_kept[row];
        if a != u32::MAX {
            if !seen_thin[rid] && col.row_run_width[row] as usize <= PROD_TAU {
                seen_thin[rid] = true;
                acc.thin_runs_hit += 1;
            }
            acc.record_visit(col, sys, a as usize, row);
        }
    }
    acc
}

fn analyze_block(corpus: &'static str, raw: &RawBlock) -> BlockSummary {
    let col = BwtColumn::build(&raw.l, &raw.counts, raw.orig_ptr);
    let label = format!("{corpus}[{}]", raw.idx);
    let (u1_pos_mask, u1_bytes, text, pos_to_row) = compute_top3_u1_mask(&col);

    // Map U_1 mask to BWT row coordinates (`row_in_u1[row]`)
    let mut row_in_u1 = vec![false; col.n];
    let mut row_in_reused = vec![false; col.n];
    for p in 0..col.n {
        let r = pos_to_row[p] as usize;
        if u1_pos_mask[p] {
            row_in_u1[r] = true;
        } else {
            row_in_reused[r] = true;
        }
    }
    let all_true = vec![true; col.n];

    // Production tau = 16 induced system
    let sys16 = build_induced_system(&col, PROD_TAU);
    assert_induced_theorems(&col, PROD_TAU, &sys16, &label);

    let total_reg = eval_region_from_row_mask(&col, &sys16, &all_true);
    let u1_reg = eval_region_from_row_mask(&col, &sys16, &row_in_u1);
    let reused_reg = eval_region_from_row_mask(&col, &sys16, &row_in_reused);

    // Context-free intrinsic suffix uniqueness regions: max(LCP[r], LCP[r+1]) < L
    let mut lcp_regs = [RegionAcc::default(); 4];
    for (li, &thresh) in LCP_THRESHOLDS.iter().enumerate() {
        let mut mask = vec![false; col.n];
        for r in 0..col.n {
            let l1 = col.lcp[r];
            let l2 = if r + 1 < col.n { col.lcp[r + 1] } else { 0 };
            if l1.max(l2) < thresh {
                mask[r] = true;
            }
        }
        lcp_regs[li] = eval_region_from_row_mask(&col, &sys16, &mask);
    }

    // Syntactic anatomy inside U_1
    let syn_by_pos = classify_syntax(&text);
    let mut syn_u1 = [RegionAcc::default(); 6];
    let mut seen_thin_syn: [Vec<bool>; 6] = std::array::from_fn(|_| vec![false; col.runs.len()]);
    let mut seen_all_syn: [Vec<bool>; 6] = std::array::from_fn(|_| vec![false; col.runs.len()]);
    for p in 0..col.n {
        if !u1_pos_mask[p] {
            continue;
        }
        let c = syn_by_pos[p] as usize;
        let r = pos_to_row[p] as usize;
        let rid = col.row_run_id[r] as usize;
        syn_u1[c].bytes += 1;
        if !seen_all_syn[c][rid] {
            seen_all_syn[c][rid] = true;
            syn_u1[c].all_runs_hit += 1;
        }
        let a = sys16.row_to_kept[r];
        if a != u32::MAX {
            if !seen_thin_syn[c][rid] && col.row_run_width[r] as usize <= PROD_TAU {
                seen_thin_syn[c][rid] = true;
                syn_u1[c].thin_runs_hit += 1;
            }
            syn_u1[c].record_visit(&col, &sys16, a as usize, r);
        }
    }

    // Tau sweep across TAUS = [1, 2, 4, 8, 16, 32, 64, 128, 256]
    let mut tau_rows = Vec::with_capacity(TAUS.len());
    for &tau in TAUS {
        let sys_t = if tau == PROD_TAU {
            None
        } else {
            let s = build_induced_system(&col, tau);
            assert_induced_theorems(&col, tau, &s, &label);
            Some(s)
        };
        let sys = sys_t.as_ref().unwrap_or(&sys16);
        let mut kept_u1 = 0u64;
        let mut kept_reused = 0u64;
        let mut one_b_u1 = 0u64;
        for (a, &row_u32) in sys.kept.iter().enumerate() {
            let r = row_u32 as usize;
            if row_in_u1[r] {
                kept_u1 += 1;
                if sys.len_fl[a] == 1 {
                    one_b_u1 += 1;
                }
            } else {
                kept_reused += 1;
            }
        }
        tau_rows.push(TauRowAcc {
            n: col.n as u64,
            r_orig: raw.r_orig as u64,
            kept_total: sys.kept.len() as u64,
            kept_u1,
            kept_reused,
            h_thick: sys.h_thick as u64,
            r_thin_runs: sys.r_thin_runs as u64,
            r_l_kept: sys.r_l_kept as u64,
            b_p_bundles: sys.b_p_bundles as u64,
            b_word: sys.b_word_lf as u64,
            b_perm: sys.b_perm_lf as u64,
            one_byte_vis_u1: one_b_u1,
        });
    }

    BlockSummary {
        block_idx: raw.idx,
        n: col.n,
        r_orig: raw.r_orig,
        u1_bytes,
        total_reg,
        u1_reg,
        reused_reg,
        lcp_regs,
        syn_u1,
        tau_rows,
    }
}

fn process_split(corpus: &'static str, blocks: &[RawBlock]) -> Vec<BlockSummary> {
    let n_threads = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(2)
        .min(blocks.len().max(1));
    let mut out: Vec<Option<BlockSummary>> = (0..blocks.len()).map(|_| None).collect();
    let chunk = blocks.len().div_ceil(n_threads);
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for t in 0..n_threads {
            let s = t * chunk;
            let e = (s + chunk).min(blocks.len());
            if s >= e {
                continue;
            }
            handles.push(scope.spawn(move || {
                let mut local = Vec::with_capacity(e - s);
                for i in s..e {
                    local.push((i, analyze_block(corpus, &blocks[i])));
                }
                local
            }));
        }
        for h in handles {
            for (i, rep) in h.join().expect("worker panic") {
                out[i] = Some(rep);
            }
        }
    });
    out.into_iter().map(|x| x.unwrap()).collect()
}

fn run_census(docs_path: &str, src_path: &str, json_path: &str, wiki_path: &str, out_dir: &str) {
    std::fs::create_dir_all(out_dir).expect("create out dir");

    let wiki_all = load_blocks(wiki_path, EXPECTED_SHA_WIKI);
    let wiki_open: Vec<RawBlock> = wiki_all.into_iter().filter(|b| b.open_admitted).collect();
    assert_eq!(
        wiki_open.len(),
        233,
        "expected 233 Open-admitted wikidata blocks"
    );
    let (wiki_train_blks, wiki_held_blks) = wiki_open.split_at(TRAIN_SPLIT_WIKIDATA);
    let docs_blks = load_blocks(docs_path, EXPECTED_SHA_DOCS);
    let src_blks = load_blocks(src_path, EXPECTED_SHA_SRC);
    let json_blks = load_blocks(json_path, EXPECTED_SHA_JSON);

    assert_eq!(wiki_held_blks.len(), 116);
    assert_eq!(wiki_train_blks.len(), 117);
    assert_eq!(docs_blks.len(), 13);
    assert_eq!(src_blks.len(), 10);
    assert_eq!(json_blks.len(), 11);

    eprintln!("Analyzing wikidata_heldout (116 blocks)...");
    let wiki_held = process_split("wikidata_heldout", wiki_held_blks);
    eprintln!("Analyzing wikidata_train (117 blocks)...");
    let wiki_train = process_split("wikidata_train", wiki_train_blks);
    eprintln!("Analyzing docs_md (13 blocks)...");
    let docs = process_split("docs_md", &docs_blks);
    eprintln!("Analyzing src_rs (10 blocks)...");
    let src = process_split("src_rs", &src_blks);
    eprintln!("Analyzing repo_json (11 blocks)...");
    let json = process_split("repo_json", &json_blks);

    // -----------------------------------------------------------------------
    // E1 Parity Assertions on Held-Out Wikidata (116 blocks)
    // -----------------------------------------------------------------------
    let held_n: usize = wiki_held.iter().map(|b| b.n).sum();
    let held_open_vis: u64 = wiki_held.iter().map(|b| b.total_reg.visits).sum();
    let held_u1_bytes: usize = wiki_held.iter().map(|b| b.u1_bytes).sum();
    let held_u1_vis: u64 = wiki_held.iter().map(|b| b.u1_reg.visits).sum();
    assert_eq!(
        held_n, 104_398_845,
        "E1 FAIL: held-out bytes != 104,398,845"
    );
    assert_eq!(
        held_open_vis, 13_525_480,
        "E1 FAIL: openL16 visits={held_open_vis} != 13,525,480"
    );
    assert!(
        held_u1_bytes.abs_diff(17_720_928) <= 4,
        "E1 FAIL: top_3gram U_1 bytes={held_u1_bytes} vs kgram-flat-frontier 17,720,928"
    );
    println!(
        "E1 PARITY PASS: held-out 116 blocks n={held_n}, openL16={held_open_vis}, U_1_B={held_u1_bytes} ({:.2}%), open_in_U1={held_u1_vis} ({:.2}%, {:.2} B/vis); all 267*9=2,403 (block,tau) Theorem 1/2A/2B checks PASS (0 violations)",
        100.0 * held_u1_bytes as f64 / held_n as f64,
        100.0 * held_u1_vis as f64 / held_open_vis as f64,
        held_u1_bytes as f64 / held_u1_vis as f64,
    );

    let splits: [(&str, &[BlockSummary]); 5] = [
        ("wikidata_heldout", &wiki_held),
        ("wikidata_train", &wiki_train),
        ("docs_md", &docs),
        ("src_rs", &src),
        ("repo_json", &json),
    ];

    // -----------------------------------------------------------------------
    // Part 1: Run-floor summary TSV (U_1, Reused, Total, and LCP<L regions)
    // -----------------------------------------------------------------------
    let reg_path = Path::new(out_dir).join("part1_run_floor.tsv");
    let mut rw = BufWriter::new(File::create(&reg_path).expect("create part1 tsv"));
    writeln!(
        rw,
        "corpus\tregion\tbytes\tbytes_pct\tvisits\tvis_pct\tb_per_vis\tthin_runs_hit\tall_runs_hit\t\
         vis_per_thin_run\tw1_vis\tw1_pct\tw2_vis\tw3_4_vis\tw5_8_vis\tw9_16_vis\tw_gt16_vis\t\
         one_b_vis_pct\tfl_word_bands\tvis_per_fl_wband\tfl_perm_bands\tvis_per_fl_pband\t\
         lf_word_bands\tmean_max_lcp"
    )
    .unwrap();

    println!("\n=== PART 1: EXACT RUN-FLOOR CENSUS (U_1 vs REUSED vs INTRINSIC LCP<L) ===");
    for &(cname, reps) in &splits {
        let tot_n: u64 = reps.iter().map(|b| b.n as u64).sum();
        let tot_v: u64 = reps.iter().map(|b| b.total_reg.visits).sum();
        type RegionGetter = fn(&BlockSummary) -> &RegionAcc;
        let region_specs: [(&str, RegionGetter); 7] = [
            ("total", |b| &b.total_reg),
            ("u1_top3", |b| &b.u1_reg),
            ("reused_top3", |b| &b.reused_reg),
            ("lcp_lt_6", |b| &b.lcp_regs[0]),
            ("lcp_lt_8", |b| &b.lcp_regs[1]),
            ("lcp_lt_12", |b| &b.lcp_regs[2]),
            ("lcp_lt_16", |b| &b.lcp_regs[3]),
        ];
        for (rname, getter) in &region_specs {
            let mut a = RegionAcc::default();
            for b in reps {
                a.merge(getter(b));
            }
            let b_pct = 100.0 * a.bytes as f64 / tot_n as f64;
            let v_pct = 100.0 * a.visits as f64 / tot_v as f64;
            let bpv = if a.visits > 0 {
                a.bytes as f64 / a.visits as f64
            } else {
                0.0
            };
            let vpr = if a.thin_runs_hit > 0 {
                a.visits as f64 / a.thin_runs_hit as f64
            } else {
                0.0
            };
            let w1_pct = if a.visits > 0 {
                100.0 * a.w1 as f64 / a.visits as f64
            } else {
                0.0
            };
            let one_b_pct = if a.visits > 0 {
                100.0 * a.one_byte_vis as f64 / a.visits as f64
            } else {
                0.0
            };
            let vpwb = if a.fl_word_bands > 0 {
                a.visits as f64 / a.fl_word_bands as f64
            } else {
                0.0
            };
            let vppb = if a.fl_perm_bands > 0 {
                a.visits as f64 / a.fl_perm_bands as f64
            } else {
                0.0
            };
            let mlcp = if a.visits > 0 {
                a.sum_max_lcp as f64 / a.visits as f64
            } else {
                0.0
            };
            writeln!(
                rw,
                "{cname}\t{rname}\t{}\t{:.4}\t{}\t{:.4}\t{:.4}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{}\t{:.4}\t{}\t{:.4}",
                a.bytes, b_pct, a.visits, v_pct, bpv, a.thin_runs_hit, a.all_runs_hit,
                vpr, a.w1, w1_pct, a.w2, a.w3_4, a.w5_8, a.w9_16, a.w_gt16,
                one_b_pct, a.fl_word_bands, vpwb, a.fl_perm_bands, vppb, a.lf_word_bands, mlcp
            )
            .unwrap();
            if matches!(
                *rname,
                "total" | "u1_top3" | "reused_top3" | "lcp_lt_8" | "lcp_lt_12"
            ) {
                println!(
                    "  {cname:16} | {rname:11} | B={:5.2}% | vis={:9} ({:5.2}%, {:5.2} B/v) | R_thin={:8} | V/R={:.3} | w1={:5.2}% | 1B={:5.2}% | V/wband={:.3} | V/pband={:.3} | mLCP={:.1}",
                    b_pct, a.visits, v_pct, bpv, a.thin_runs_hit, vpr, w1_pct, one_b_pct, vpwb, vppb, mlcp
                );
            }
        }
    }
    rw.flush().unwrap();

    // Evaluate frozen decision rule on wikidata_heldout u1_top3
    let mut held_u1 = RegionAcc::default();
    for b in &wiki_held {
        held_u1.merge(&b.u1_reg);
    }
    let v_over_r = held_u1.visits as f64 / held_u1.thin_runs_hit as f64;
    let w1_share = held_u1.w1 as f64 / held_u1.visits as f64;
    let verdict = if v_over_r <= 1.35 && w1_share >= 0.65 {
        "AT_RUN_FLOOR"
    } else if v_over_r > 2.50 && w1_share < 0.35 {
        "ABOVE_RUN_FLOOR"
    } else {
        "PARTIAL_RUN_HEADROOM"
    };
    println!(
        "\n>>> FROZEN RUN-FLOOR VERDICT (wikidata_heldout U_1): {verdict} (V/R_thin = {v_over_r:.4}, w1/V = {:.2}%, V/fl_wband = {:.4}, V/fl_pband = {:.4})",
        100.0 * w1_share,
        held_u1.visits as f64 / held_u1.fl_word_bands as f64,
        held_u1.visits as f64 / held_u1.fl_perm_bands as f64,
    );

    // -----------------------------------------------------------------------
    // Part 2: Tau-sweep TSV across all 5 splits
    // -----------------------------------------------------------------------
    let tau_path = Path::new(out_dir).join("part2_tau_sweep.tsv");
    let mut tw = BufWriter::new(File::create(&tau_path).expect("create part2 tsv"));
    writeln!(
        tw,
        "corpus\ttau\tn\tr_orig\tkept_total\tkept_u1\tkept_reused\tb_per_vis_tot\tb_per_vis_u1\t\
         h_thick\tr_thin_runs\tr_l_kept\tb_p_bundles\tb_word\tb_perm\tvis_per_wband\tvis_per_pband\t\
         u1_one_b_pct"
    )
    .unwrap();

    println!("\n=== PART 2: TAU-SWEEP (OPEN KEPT-SET S_tau vs H(tau), B_P(tau), BANDS) ===");
    for &(cname, reps) in &splits {
        let u1_b: u64 = reps.iter().map(|b| b.u1_bytes as u64).sum();
        for (ti, &tau) in TAUS.iter().enumerate() {
            let mut acc = TauRowAcc::default();
            for b in reps {
                acc.merge(&b.tau_rows[ti]);
            }
            let bpv_tot = acc.n as f64 / acc.kept_total as f64;
            let bpv_u1 = if acc.kept_u1 > 0 {
                u1_b as f64 / acc.kept_u1 as f64
            } else {
                0.0
            };
            let vpwb = acc.kept_total as f64 / acc.b_word as f64;
            let vppb = acc.kept_total as f64 / acc.b_perm as f64;
            let u1_1b = if acc.kept_u1 > 0 {
                100.0 * acc.one_byte_vis_u1 as f64 / acc.kept_u1 as f64
            } else {
                0.0
            };
            writeln!(
                tw,
                "{cname}\t{tau}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}",
                acc.n, acc.r_orig, acc.kept_total, acc.kept_u1, acc.kept_reused, bpv_tot, bpv_u1,
                acc.h_thick, acc.r_thin_runs, acc.r_l_kept, acc.b_p_bundles, acc.b_word, acc.b_perm,
                vpwb, vppb, u1_1b
            )
            .unwrap();
            if matches!(tau, 1 | 2 | 4 | 8 | 16 | 64) {
                println!(
                    "  {cname:16} | tau={tau:3} | |S|={:9} ({:5.2} B/v) | U1_vis={:8} ({:4.2} B/v) | H={:7} | B_P={:8} | r(L|S)={:8} | b_word={:8} (V/b={:.2}) | b_perm={:8}",
                    acc.kept_total, bpv_tot, acc.kept_u1, bpv_u1, acc.h_thick, acc.b_p_bundles,
                    acc.r_l_kept, acc.b_word, vpwb, acc.b_perm
                );
            }
        }
    }
    tw.flush().unwrap();

    // -----------------------------------------------------------------------
    // Part 3: Syntactic anatomy of U_1 visits on Wikidata held-out & train
    // -----------------------------------------------------------------------
    let syn_path = Path::new(out_dir).join("part3_u1_syntax_anatomy.tsv");
    let mut sw = BufWriter::new(File::create(&syn_path).expect("create part3 tsv"));
    writeln!(
        sw,
        "corpus\tsyntax_class\tbytes\tu1_bytes_pct\tvisits\tu1_vis_pct\tb_per_vis\t\
         thin_runs_hit\tvis_per_thin_run\tw1_vis\tw1_pct\tw2_vis\tw3_4_vis\tw5_16_vis\t\
         one_b_vis_pct\tfl_word_bands\tvis_per_fl_wband\tmean_max_lcp"
    )
    .unwrap();

    println!("\n=== PART 3: SYNTACTIC ANATOMY OF U_1 VISITS (WIKIDATA HELD-OUT & TRAIN) ===");
    for &(cname, reps) in &splits[..2] {
        let mut tot_u1_b = 0u64;
        let mut tot_u1_v = 0u64;
        let mut cls_acc = [RegionAcc::default(); 6];
        for b in reps {
            tot_u1_b += b.u1_bytes as u64;
            tot_u1_v += b.u1_reg.visits;
            for c in 0..6 {
                cls_acc[c].merge(&b.syn_u1[c]);
            }
        }
        for c in 0..6 {
            let a = &cls_acc[c];
            let bpct = 100.0 * a.bytes as f64 / tot_u1_b as f64;
            let vpct = 100.0 * a.visits as f64 / tot_u1_v as f64;
            let bpv = if a.visits > 0 {
                a.bytes as f64 / a.visits as f64
            } else {
                0.0
            };
            let vpr = if a.thin_runs_hit > 0 {
                a.visits as f64 / a.thin_runs_hit as f64
            } else {
                0.0
            };
            let w1_pct = if a.visits > 0 {
                100.0 * a.w1 as f64 / a.visits as f64
            } else {
                0.0
            };
            let one_b_pct = if a.visits > 0 {
                100.0 * a.one_byte_vis as f64 / a.visits as f64
            } else {
                0.0
            };
            let vpwb = if a.fl_word_bands > 0 {
                a.visits as f64 / a.fl_word_bands as f64
            } else {
                0.0
            };
            let mlcp = if a.visits > 0 {
                a.sum_max_lcp as f64 / a.visits as f64
            } else {
                0.0
            };
            writeln!(
                sw,
                "{cname}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{:.4}\t{}\t{:.4}\t{}\t{:.4}\t{}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{:.4}",
                SYN_NAMES[c], a.bytes, bpct, a.visits, vpct, bpv, a.thin_runs_hit, vpr,
                a.w1, w1_pct, a.w2, a.w3_4, a.w5_8 + a.w9_16, one_b_pct, a.fl_word_bands, vpwb, mlcp
            )
            .unwrap();
            println!(
                "  {cname:16} | {:14} | B={:5.2}% | vis={:8} ({:5.2}%, {:4.2} B/v) | V/R_thin={:.3} | w1={:5.2}% | 1B={:5.2}% | V/wband={:.3} | mLCP={:.1}",
                SYN_NAMES[c], bpct, a.visits, vpct, bpv, vpr, w1_pct, one_b_pct, vpwb, mlcp
            );
        }
    }
    sw.flush().unwrap();

    // -----------------------------------------------------------------------
    // Per-block raw TSV (all 267 blocks)
    // -----------------------------------------------------------------------
    let blk_path = Path::new(out_dir).join("per_block_run_floor.tsv");
    let mut bw = BufWriter::new(File::create(&blk_path).expect("create per_block tsv"));
    writeln!(
        bw,
        "corpus\tblock_idx\tn\tr_orig\tr_over_n\topen16_vis\tu1_bytes\tu1_vis\tu1_thin_runs\t\
         u1_vis_per_run\tu1_w1_vis\tu1_w1_pct\tu1_fl_wbands\ttau1_vis\ttau1_u1_vis\ttau16_h_thick\ttau16_bp_bundles"
    )
    .unwrap();
    for &(cname, reps) in &splits {
        for b in reps {
            let u1 = &b.u1_reg;
            let vpr = if u1.thin_runs_hit > 0 {
                u1.visits as f64 / u1.thin_runs_hit as f64
            } else {
                0.0
            };
            let w1p = if u1.visits > 0 {
                100.0 * u1.w1 as f64 / u1.visits as f64
            } else {
                0.0
            };
            writeln!(
                bw,
                "{cname}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}",
                b.block_idx,
                b.n,
                b.r_orig,
                b.r_orig as f64 / b.n as f64,
                b.total_reg.visits,
                b.u1_bytes,
                u1.visits,
                u1.thin_runs_hit,
                vpr,
                u1.w1,
                w1p,
                u1.fl_word_bands,
                b.tau_rows[0].kept_total,  // tau = 1
                b.tau_rows[0].kept_u1,     // tau = 1 U_1
                b.tau_rows[4].h_thick,     // tau = 16
                b.tau_rows[4].b_p_bundles  // tau = 16
            )
            .unwrap();
        }
    }
    bw.flush().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage:\n  selftest\n  census --docs P --src P --json P --wikidata P --out-dir D"
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "selftest" => run_selftest(),
        "census" => {
            let mut docs = None;
            let mut src = None;
            let mut json = None;
            let mut wiki = None;
            let mut out_dir = None;
            let mut i = 2;
            while i + 1 < args.len() {
                match args[i].as_str() {
                    "--docs" => docs = Some(args[i + 1].clone()),
                    "--src" => src = Some(args[i + 1].clone()),
                    "--json" => json = Some(args[i + 1].clone()),
                    "--wikidata" => wiki = Some(args[i + 1].clone()),
                    "--out-dir" => out_dir = Some(args[i + 1].clone()),
                    other => panic!("unknown arg {other}"),
                }
                i += 2;
            }
            run_census(
                &docs.expect("--docs"),
                &src.expect("--src"),
                &json.expect("--json"),
                &wiki.expect("--wikidata"),
                &out_dir.expect("--out-dir"),
            );
        }
        other => panic!("unknown command {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn e0_synthetic_induced_theorems() {
        run_selftest();
    }
}

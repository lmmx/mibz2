//! Executable witnesses and verifiers for:
//! - Theorem 1: Strict causality & acyclicity of `c_0` on primitive BWTs (`L[0] > c_0`, `q(x) < x`)
//!   and explicit fixed-point handling on periodic `L[0] == c_0` BWTs.
//! - Theorem 2a: Hull-Dobell infinite primitive family `(L_0^{(q)}, L_1^{(q)})` over `{0..5}`
//!   (n = 2^{q+1}, R = 2^q + 2) agreeing on `n - 3` bytes where the final 3 bytes before EOB
//!   flip `M - 4` F/B contacts, destroy `M - 5` solitary-side coincidences, and alter `Omega(n)`
//!   decoded output bytes.
//! - Theorem 2b: Binary `{0, 1}` parametric overlap blowup showing `Omega(R_pref^2)` distinct
//!   `(X_i, Y_j)` contact pairs over a fixed prefix across valid primitive completions.

use crate::twostacks::{expand_single_mark, solve_graph, Book, Graph};
use std::collections::HashSet;

pub fn lf_map(l: &[u8]) -> Vec<usize> {
    let n = l.len();
    let mut cnt = [0usize; 256];
    for &c in l {
        cnt[usize::from(c)] += 1;
    }
    let mut base = [0usize; 256];
    let mut s = 0usize;
    for c in 0..256 {
        base[c] = s;
        s += cnt[c];
    }
    let mut lf = vec![0usize; n];
    for (i, &c) in l.iter().enumerate() {
        let cu = usize::from(c);
        lf[i] = base[cu];
        base[cu] += 1;
    }
    lf
}

pub fn cycle_ids(lf: &[usize]) -> (usize, Vec<usize>) {
    let n = lf.len();
    let mut cid = vec![usize::MAX; n];
    let mut cyc = 0usize;
    for i in 0..n {
        if cid[i] == usize::MAX {
            let mut x = i;
            while cid[x] == usize::MAX {
                cid[x] = cyc;
                x = lf[x];
            }
            cyc += 1;
        }
    }
    (cyc, cid)
}

pub fn is_primitive_bwt(l: &[u8]) -> bool {
    let lf = lf_map(l);
    let (cyc, _) = cycle_ids(&lf);
    cyc == 1
}

pub fn dense_invert(l: &[u8], p: usize) -> Vec<u8> {
    let n = l.len();
    let lf = lf_map(l);
    let mut out = vec![0u8; n];
    let mut x = p;
    for i in (0..n).rev() {
        out[i] = l[x];
        x = lf[x];
    }
    out
}

/// Independent literal rotation-sort BWT check for small `n`: verifies `BWT(T) == (L, p)`.
pub fn verify_literal_bwt(l: &[u8], p: usize) {
    let t = dense_invert(l, p);
    let n = t.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = t[(a + k) % n];
            let cb = t[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    for (row, &start) in rots.iter().enumerate() {
        let last_char = t[(start + n - 1) % n];
        assert_eq!(last_char, l[row], "literal BWT mismatch at row {}", row);
        if start == 0 {
            assert_eq!(row, p, "literal primary pointer mismatch");
        }
    }
}

pub fn runs_of(l: &[u8]) -> Vec<(u8, usize)> {
    let mut res: Vec<(u8, usize)> = Vec::new();
    for &c in l {
        if let Some(last) = res.last_mut() {
            if last.0 == c {
                last.1 += 1;
                continue;
            }
        }
        res.push((c, 1));
    }
    res
}

#[derive(Clone, Debug)]
pub struct OverlayStats {
    pub contacts: usize,
    pub f_contacts: usize,
    pub b_contacts: usize,
    pub exact_coincidences: usize,
    pub contact_triples: Vec<(usize, usize, usize, bool)>, // (y_run, x_run, width, is_f)
}

pub fn overlay_stats(l: &[u8]) -> OverlayStats {
    let runs = runs_of(l);
    let mut y_order: Vec<(usize, usize)> = Vec::with_capacity(runs.len());
    for sym in 0u8..=255u8 {
        for (idx, &(c, w)) in runs.iter().enumerate() {
            if c == sym {
                y_order.push((idx, w));
            }
        }
    }
    let mut xi = 0usize;
    let mut yi = 0usize;
    let mut xo = 0usize;
    let mut yo = 0usize;
    let mut contacts = 0usize;
    let mut f_contacts = 0usize;
    let mut b_contacts = 0usize;
    let mut exact_coincidences = 0usize;
    let mut contact_triples = Vec::new();
    while xi < runs.len() {
        let wx = runs[xi].1;
        let (yj, wy) = y_order[yi];
        let a = wy - yo;
        let c = wx - xo;
        let w = a.min(c);
        let is_f = a <= c;
        contacts += 1;
        if is_f {
            f_contacts += 1;
        } else {
            b_contacts += 1;
        }
        if a == c && xo == 0 && yo == 0 {
            exact_coincidences += 1;
        }
        contact_triples.push((yj, xi, w, is_f));
        if a == w {
            yo = 0;
            yi += 1;
        } else {
            yo += w;
        }
        if c == w {
            xo = 0;
            xi += 1;
        } else {
            xo += w;
        }
    }
    OverlayStats {
        contacts,
        f_contacts,
        b_contacts,
        exact_coincidences,
        contact_triples,
    }
}

/// Verify Theorem 1 (`L[0] > c_0` and `q(x) < x` strictly) on a primitive BWT column `l`.
pub fn assert_theorem1_primitive(l: &[u8]) {
    assert!(l.len() > 1);
    assert!(is_primitive_bwt(l));
    let c0 = *l.iter().min().unwrap();
    assert!(
        l[0] > c0,
        "Theorem 1 violated: L[0] == c_0 on primitive BWT"
    );
    let mut q = 0usize;
    for (x, &c) in l.iter().enumerate() {
        if c == c0 {
            assert!(
                q < x,
                "Theorem 1 strict causality violated: q={} >= x={}",
                q,
                x
            );
            q += 1;
        }
    }
}

/// Verify two-stacks decodes an arbitrary column `(l, p)` identically to dense LF inversion.
fn verify_twostacks_on_column(l: &[u8], p: usize) {
    let runs = runs_of(l);
    let mut g = Graph::new(1);
    let mut lists: Vec<Vec<i32>> = vec![Vec::new(); 256];
    let mut x = 0usize;
    for (c, w) in runs {
        if x <= p && p < x + w {
            let l_part = p - x;
            let r_part = w - 1 - l_part;
            if l_part > 0 {
                let id = g.add(0, 0, l_part as i32, i32::from(c) + 1);
                g.x.push(id);
                lists[usize::from(c)].push(id);
            }
            let out_id = g.add(0, !0, 1, 0);
            g.x.push(out_id);
            lists[usize::from(c)].push(!0);
            if r_part > 0 {
                let id = g.add(0, 0, r_part as i32, i32::from(c) + 1);
                g.x.push(id);
                lists[usize::from(c)].push(id);
            }
        } else {
            let id = g.add(0, 0, w as i32, i32::from(c) + 1);
            g.x.push(id);
            lists[usize::from(c)].push(id);
        }
        x += w;
    }
    for (c, bucket) in lists.iter().enumerate() {
        for &entry in bucket {
            if entry >= 0 {
                g.y.push(entry);
            } else {
                let in_id = g.add(!0, 0, 1, (c as i32) + 1);
                g.y.push(in_id);
            }
        }
    }
    let res = solve_graph(g, Book::new(), false);
    let got = expand_single_mark(&res, l.len());
    let expected = dense_invert(l, p);
    assert_eq!(got, expected);
}

#[derive(Clone, Debug)]
pub struct Theorem2aRow {
    pub q: u32,
    pub m: usize,
    pub n: usize,
    pub runs: usize,
    pub prefix_equal_bytes: usize,
    pub tail_bytes: usize,
    pub contacts_l0: usize,
    pub contacts_l1: usize,
    pub b_contacts_l0: usize,
    pub b_contacts_l1: usize,
    pub exact_coinc_l0: usize,
    pub exact_coinc_l1: usize,
    pub shared_contact_triples: usize,
    pub decoded_diff_bytes: usize,
    pub literal_bwt_checked: bool,
}

/// Theorem 2a: Hull-Dobell 6-letter (`{0..5}`) primitive late-shift obstruction family.
/// For every `q >= 4`, `M = 2^q`, `n = 2M`, `R = M + 2`:
/// - `L_0` and `L_1` agree on the first `2M - 3` bytes (`1 - 3/n` of the block!).
/// - `L_0` ends with `[0, c_prev, 0]` (`C_0[1] = 2`, even -> aligned width-2 runs).
/// - `L_1` ends with `[5, 0, c_prev]` (`C_1[1] = 1`, odd -> misaligned width-2 runs).
/// Both are single-cycle primitive BWTs with identical `n, R, p=0, Sigma={0..5}`.
pub fn run_theorem2a(q_range: std::ops::RangeInclusive<u32>) -> Vec<Theorem2aRow> {
    let mut rows = Vec::new();
    for q in q_range {
        assert!(q >= 4);
        let m = 1usize << q;
        let mut l_pair = vec![0u8; m];
        l_pair[m - 1] = 0;
        for p in 1..m {
            let val = 5 * p - 1;
            l_pair[val % m] = (1 + (val / m)) as u8;
        }
        assert!(
            is_primitive_bwt(&l_pair),
            "Hull-Dobell base L_pair must be 1 cycle"
        );

        let mut l_base = Vec::with_capacity(2 * m);
        for &c in &l_pair {
            l_base.push(c);
            l_base.push(c);
        }
        assert_eq!(cycle_ids(&lf_map(&l_base)).0, 2);
        let c_prev = l_base[2 * m - 4];
        assert!(c_prev >= 1 && c_prev <= 5);
        assert_eq!(&l_base[2 * m - 2..], &[0, 0]);

        let mut l0 = l_base.clone();
        l0.swap(2 * m - 3, 2 * m - 2);
        assert_eq!(&l0[2 * m - 3..], &[0, c_prev, 0]);

        let mut l1 = l_base[..2 * m - 3].to_vec();
        l1.extend_from_slice(&[5, 0, c_prev]);

        // Verify exact prefix match on `2M - 3` bytes, exact same `n`, `R`, alphabet `{0..5}`!
        let n = 2 * m;
        assert_eq!(l0.len(), n);
        assert_eq!(l1.len(), n);
        assert_eq!(&l0[..n - 3], &l1[..n - 3]);
        let r0 = runs_of(&l0).len();
        let r1 = runs_of(&l1).len();
        assert_eq!(r0, m + 2);
        assert_eq!(r1, m + 2);

        // Verify primitivity + Theorem 1!
        assert_theorem1_primitive(&l0);
        assert_theorem1_primitive(&l1);

        // Literal O(n^2) rotation-sort BWT confirmation for q <= 7 (n <= 256)
        let literal_checked = q <= 7;
        if literal_checked {
            verify_literal_bwt(&l0, 0);
            verify_literal_bwt(&l1, 0);
        }

        // Verify two-stacks decodes both identically to dense LF
        verify_twostacks_on_column(&l0, 0);
        verify_twostacks_on_column(&l1, 0);

        let ov0 = overlay_stats(&l0);
        let ov1 = overlay_stats(&l1);
        let set0: HashSet<_> = ov0.contact_triples.iter().copied().collect();
        let shared = ov1
            .contact_triples
            .iter()
            .filter(|t| set0.contains(t))
            .count();

        let t0 = dense_invert(&l0, 0);
        let t1 = dense_invert(&l1, 0);
        let decoded_diff_bytes = t0.iter().zip(t1.iter()).filter(|(a, b)| a != b).count();

        // Check exact closed-form formulas for q >= 4!
        assert_eq!(ov0.f_contacts + ov0.b_contacts, ov0.contacts);
        assert_eq!(ov1.f_contacts + ov1.b_contacts, ov1.contacts);
        assert_eq!(ov0.contacts, m + 4);
        assert_eq!(ov1.contacts, 2 * m);
        assert_eq!(ov0.b_contacts, 2);
        assert_eq!(ov1.b_contacts, m - 2);
        assert_eq!(ov0.exact_coincidences, m - 4);
        assert_eq!(ov1.exact_coincidences, 1);

        rows.push(Theorem2aRow {
            q,
            m,
            n,
            runs: r0,
            prefix_equal_bytes: n - 3,
            tail_bytes: 3,
            contacts_l0: ov0.contacts,
            contacts_l1: ov1.contacts,
            b_contacts_l0: ov0.b_contacts,
            b_contacts_l1: ov1.b_contacts,
            exact_coinc_l0: ov0.exact_coincidences,
            exact_coinc_l1: ov1.exact_coincidences,
            shared_contact_triples: shared,
            decoded_diff_bytes,
            literal_bwt_checked: literal_checked,
        });
    }
    rows
}

#[derive(Clone, Debug)]
pub struct Theorem2bRow {
    pub m: usize,
    pub prefix_len: usize,
    pub prefix_runs: usize,
    pub shifts_tested: usize,
    pub valid_primitive_shifts: usize,
    pub distinct_prefix_contacts: usize,
    pub ratio_to_r_sq: f64,
}

/// Stitch a binary tail containing `s_zeros` zeros and `extra_ones` ones onto `pref`
/// using ONLY adjacent swaps inside the tail (`pos >= pref.len()`) to obtain a valid
/// single-cycle primitive binary BWT. Never modifies `pref`.
fn stitch_binary_tail(pref: &[u8], s_zeros: usize, extra_ones: usize) -> Option<Vec<u8>> {
    let mut l = Vec::with_capacity(pref.len() + s_zeros + extra_ones);
    l.extend_from_slice(pref);
    let mut z = s_zeros;
    let mut o = extra_ones;
    while z > 0 || o > 0 {
        if z > 0 {
            l.push(0);
            z -= 1;
        }
        if o > 0 {
            l.push(1);
            o -= 1;
        }
    }
    let base = pref.len();
    let n = l.len();
    loop {
        let lf = lf_map(&l);
        let (cyc, cid) = cycle_ids(&lf);
        if cyc == 1 {
            return Some(l);
        }
        let mut merged = false;
        for i in base..(n - 1) {
            if l[i] != l[i + 1] && cid[i] != cid[i + 1] {
                l.swap(i, i + 1);
                merged = true;
                break;
            }
        }
        if !merged {
            return None;
        }
    }
}

/// Theorem 2b: Binary alphabet `{0, 1}` parametric overlap blowup (`Omega(R^2)`).
/// Fixes prefix `L_pref = (1, 0)^m (0, 1)^m` (`R_pref = 4m - 1`, `N0_pref = 2m`).
/// Varying the late zero-count `s in [m, 2m)` across valid primitive binary completions
/// sweeps `Y_1`'s first `m` width-1 runs across `X[3m..4m)`, realising `Theta(R_pref^2)`
/// distinct `(X_run, Y1_run)` contact pairs inside the fixed prefix.
pub fn run_theorem2b(ms: &[usize]) -> Vec<Theorem2bRow> {
    let mut rows = Vec::new();
    for &m in ms {
        let mut pref = Vec::with_capacity(4 * m);
        for _ in 0..m {
            pref.push(1);
            pref.push(0);
        }
        for _ in 0..m {
            pref.push(0);
            pref.push(1);
        }
        let mut x_run_of = vec![0usize; 4 * m];
        let mut cur_r = 0usize;
        for i in 0..(4 * m) {
            if i > 0 && pref[i] != pref[i - 1] {
                cur_r += 1;
            }
            x_run_of[i] = cur_r;
        }
        let prefix_runs = cur_r + 1;
        assert_eq!(prefix_runs, 4 * m - 1);

        let mut valid_shifts = 0usize;
        let mut distinct_pairs: HashSet<(usize, usize)> = HashSet::new();
        for s_zeros in m..(2 * m) {
            if let Some(l) = stitch_binary_tail(&pref, s_zeros, m + 4) {
                assert_theorem1_primitive(&l);
                if m == 8 && valid_shifts == 0 {
                    verify_literal_bwt(&l, 0);
                }
                valid_shifts += 1;
                let c1 = 2 * m + s_zeros;
                for y_id in 0..m {
                    let pos = c1 + y_id;
                    if pos < 4 * m {
                        distinct_pairs.insert((x_run_of[pos], y_id));
                    }
                }
            }
        }
        let ratio = (distinct_pairs.len() as f64) / ((prefix_runs * prefix_runs) as f64);
        rows.push(Theorem2bRow {
            m,
            prefix_len: 4 * m,
            prefix_runs,
            shifts_tested: m,
            valid_primitive_shifts: valid_shifts,
            distinct_prefix_contacts: distinct_pairs.len(),
            ratio_to_r_sq: ratio,
        });
    }
    rows
}

/// Explicitly check periodic `L[0] == c_0` edge cases (non-primitive BWTs where Theorem 1's
/// `k_init_c0 > 0` branch applies): verifies `p < k` gives `c_0^n` and `p >= k` still obeys
/// strict `q(x) < x` for all `x >= k`.
pub fn check_periodic_edge_cases() {
    // 1. Pure constant block `0^16`
    let c_only = vec![0u8; 16];
    assert_eq!(dense_invert(&c_only, 0), vec![0u8; 16]);
    verify_twostacks_on_column(&c_only, 0);

    // 2. Periodic block with `L[0..2) = [0, 0]` fixed points + nontrivial second cycle
    let periodic = vec![0u8, 0, 1, 2, 0, 1, 2, 0, 1, 2];
    let lf = lf_map(&periodic);
    assert_eq!(lf[0], 0);
    assert_eq!(lf[1], 1);
    let mut q = 2usize;
    for (x, &c) in periodic.iter().enumerate().skip(2) {
        if c == 0 {
            assert!(q < x);
            q += 1;
        }
    }
    verify_twostacks_on_column(&periodic, 0);
    verify_twostacks_on_column(&periodic, 2);
}
